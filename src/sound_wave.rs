//! A sound asset's samples on one channel, for AudioPlayer:GetWaveformAsync (services/audio.rs) and Sound.PlaybackLoudness
//! (world/sound.rs): the Ogg Vorbis or MP3 stream Roblox delivers (sound_length.rs), decoded with Symphonia, each frame the mean of its channels, at the stream's rate.

use std::io::Cursor;

use symphonia::core::{
    codecs::{CodecParameters, audio::AudioDecoderOptions},
    formats::{FormatOptions, probe::Hint},
    io::{MediaSourceStream, MediaSourceStreamOptions},
    meta::MetadataOptions,
};

/// The samples of `bytes` on one channel and the stream's rate, or why they can't be read. A packet that does not decode is left
/// out, as a player skips it.
pub fn mono(bytes: Vec<u8>) -> Result<(Vec<f32>, u32), String> {
    let source = MediaSourceStream::new(Box::new(Cursor::new(bytes)), MediaSourceStreamOptions::default());
    let mut reader = symphonia::default::get_probe()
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
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .map_err(|error| format!("a sound that does not decode: {error}"))?;
    let (mut out, mut frame) = (Vec::new(), Vec::<f32>::new());
    loop {
        let packet = match reader.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(error) => return Err(format!("a sound that does not read to its end: {error}")),
        };
        if packet.track_id != track {
            continue;
        }
        let Ok(decoded) = decoder.decode(&packet) else { continue };
        let channels = decoded.spec().channels().count().max(1);
        decoded.copy_to_vec_interleaved(&mut frame);
        out.extend(frame.chunks(channels).map(|samples| samples.iter().sum::<f32>() / channels as f32));
    }
    Ok((out, rate))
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
