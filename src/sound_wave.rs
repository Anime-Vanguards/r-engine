//! A sound asset's samples on one channel, for AudioPlayer:GetWaveformAsync (services/audio.rs): the Ogg Vorbis or MP3 stream Roblox
//! delivers (sound_length.rs), decoded with Symphonia, each frame the mean of its channels, at the stream's rate.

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

/// `count` values of `wave` (at `rate`) over `start` to `end` seconds: the sample at the start of each of `count` equal parts, within
/// -1 and 1
pub fn sampled(wave: &[f32], rate: u32, start: f64, end: f64, count: usize) -> Vec<f64> {
    if wave.is_empty() {
        return vec![0.0; count];
    }
    (0..count)
        .map(|i| {
            let at = start + (end - start) * i as f64 / count as f64;
            let index = ((at * f64::from(rate)).floor().max(0.0) as usize).min(wave.len() - 1);
            f64::from(wave[index].clamp(-1.0, 1.0))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_waveform_takes_the_sample_at_the_start_of_each_part() {
        let wave: Vec<f32> = (0..100).map(|i| i as f32 / 100.0 - 0.5).collect();
        assert_eq!(sampled(&wave, 100, 0.0, 1.0, 4), vec![f64::from(-0.5f32), f64::from(-0.25f32), f64::from(0.0f32), f64::from(0.25f32)]);
        assert_eq!(sampled(&[2.0, -3.0], 2, 0.0, 1.0, 2), vec![1.0, -1.0], "within -1 and 1");
        assert_eq!(sampled(&[], 44100, 0.0, 1.0, 3), vec![0.0; 3], "a stream with no samples is silent");
    }
}
