//! A sound asset's samples on one channel, for AudioPlayer:GetWaveformAsync (services/audio.rs) and Sound.PlaybackLoudness
//! (world/sound.rs): the Ogg Vorbis or MP3 stream Roblox delivers (sound_length.rs), decoded with Symphonia, each frame the mean of its channels, at the stream's rate.

use std::io::Cursor;

use symphonia::core::{
    codecs::{
        CodecParameters,
        audio::{AudioDecoder, AudioDecoderOptions},
    },
    formats::{FormatOptions, FormatReader, probe::Hint},
    io::{MediaSourceStream, MediaSourceStreamOptions},
    meta::MetadataOptions,
};

#[doc(hidden)]
pub mod in_engine;
#[doc(hidden)]
pub use in_engine::WaveInEngine;
pub use in_engine::mono;


/// A sound's samples on one channel, as far as they were asked for: a playing Sound's are decoded as it plays them (a track of 200 s
/// takes about half a second to decode, and 35 MB)
pub struct Wave {
    pub samples: Vec<f32>,
    pub rate: u32,
    #[doc(hidden)]
    pub rest: Option<Rest>,
}

/// What is left to decode
#[doc(hidden)]
pub struct Rest {
    #[doc(hidden)]
    pub reader: Box<dyn FormatReader>,
    #[doc(hidden)]
    pub decoder: Box<dyn AudioDecoder>,
    #[doc(hidden)]
    pub track: u32,
}

impl Wave {
    /// Nothing decoded yet
    pub fn open(bytes: Vec<u8>) -> Result<Self, String> {
        let source = MediaSourceStream::new(Box::new(Cursor::new(bytes)), MediaSourceStreamOptions::default());
        let reader = symphonia::default::get_probe()
            .probe(&Hint::new(), source, FormatOptions::default(), MetadataOptions::default())
            .map_err(|error| format!("a sound that does not read: {error}"))?;
        let (track, params) = reader
            .tracks()
            .iter()
            .find_map(|track| match &track.codec_params {
                Some(CodecParameters::Audio(audio)) => Some((track.id, audio.clone())),
                _ => None,
            })
            .ok_or("a sound with no audio stream")?;
        let rate = params.sample_rate.filter(|&rate| rate > 0).ok_or("a sound without a sample rate")?;
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(&params, &AudioDecoderOptions::default())
            .map_err(|error| format!("a sound that does not decode: {error}"))?;
        Ok(Self { samples: Vec::new(), rate, rest: Some(Rest { reader, decoder, track }) })
    }
}

/// The waveform a client gives of `wave` (at `rate`) over `start` to `end` seconds for `count` samples: places a `count`th of the
/// range's frames apart from its first frame on, each between its two neighbours by straight line, for as long as the neighbour after
/// it lies inside the range; so a range of 64 frames asked for 64 gives 63. The range's ends are its times by the rate, in 32-bit
/// floats, rounded down, and the samples are 16-bit ones over 32,767.
///
/// Measured on a Studio 0.751 play client, two sim sessions alike (r-interface's recording
/// automation/client/waveform_install/20261219T223255: 36 calls on three sounds of the install, 44.1 kHz Ogg Vorbis and MP3 and
/// 22.05 kHz Ogg Vorbis), against the files themselves: every count, and 1,313 values to 2.3 of a 16-bit step, 0.4 in the mean (the
/// decoders' own rounding). Not measured: how channels that differ are brought to one.
pub fn sampled(wave: &[f32], rate: u32, start: f32, end: f32, count: usize) -> Vec<f64> {
    let frame = |seconds: f32| f64::from((seconds * rate as f32).floor().max(0.0));
    let (first, last) = (frame(start), frame(end).min(wave.len() as f64));
    let step = (last - first) / count as f64;
    let sample = |at: usize| (f64::from(wave[at]) * 32767.0).round().clamp(-32767.0, 32767.0) / 32767.0;
    (0..count)
        .map(|i| first + i as f64 * step)
        .take_while(|at| at + 1.0 < last)
        .map(|at| {
            let (before, along) = (at.floor() as usize, at.fract());
            let value = sample(before);
            f64::from((value + (sample(before + 1) - value) * along) as f32)
        })
        .collect()
}

/// The mixer works in blocks of 1,024 frames at 48,000 a second.
const BLOCK_FRAMES: usize = 1024;
const MIX_RATE: f64 = 48_000.0;
pub const BLOCK_SECONDS: f64 = BLOCK_FRAMES as f64 / MIX_RATE;

/// The RMS of the mixer block that ends with the playhead at `end` seconds of `wave` (at `rate`), played at `speed`: 1,024 places a
/// 48,000th of a second of playing apart, each between its two neighbours by straight line, silent outside the sound. `turn`: the
/// loop the playhead has gone round, whose end comes before its start.
///
/// Measured on a Studio 0.751 play client (2026-12-23: the install's oof.ogg, 22.05 kHz, at
/// speeds 1, 2 and 0.5, and looped, at two volumes): the blocks agree to 0.003 of a loudness of up to 1,000.
pub fn block_rms(wave: &[f32], rate: u32, end: f64, speed: f64, turn: Option<(f64, f64)>) -> f64 {
    let sample = |at: f64| if at >= 0.0 { wave.get(at as usize).copied().map_or(0.0, f64::from) } else { 0.0 };
    let sum: f64 = (0..BLOCK_FRAMES)
        .map(|i| {
            let mut seconds = end - (BLOCK_FRAMES - i) as f64 * speed / MIX_RATE;
            if let Some((from, to)) = turn && seconds < from && to > from {
                seconds = to - (from - seconds) % (to - from);
            }
            let at = seconds * f64::from(rate);
            // (a place that is a frame to a rounding of the playhead is that frame)
            let at = if (at - at.round()).abs() < 1e-6 { at.round() } else { at };
            let before = at.floor();
            let value = sample(before);
            let value = value + (sample(before + 1.0) - value) * (at - before);
            value * value
        })
        .sum();
    (sum / BLOCK_FRAMES as f64).sqrt()
}
