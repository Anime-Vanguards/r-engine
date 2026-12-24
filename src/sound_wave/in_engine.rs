//! What the crate `engine` has of `sound_wave`, which itself is in `base`

use super::*;

/// The samples of `bytes` on one channel and the stream's rate, or why they can't be read
pub fn mono(bytes: Vec<u8>) -> Result<(Vec<f32>, u32), String> {
    let mut wave = Wave::open(bytes)?;
    wave.decode_to(usize::MAX)?;
    Ok((wave.samples, wave.rate))
}

/// Methods of `Wave` that need what only this crate and those above it have
#[doc(hidden)]
pub trait WaveInEngine: ::core::marker::Sized {
    /// Decodes on until there are `count` samples, or to the end. A packet that does not decode is left out, as a player skips it.
    fn decode_to(&mut self, count: usize) -> Result<(), String>;
}

impl WaveInEngine for Wave {
    fn decode_to(&mut self, count: usize) -> Result<(), String> {
        let mut frame = Vec::<f32>::new();
        while self.samples.len() < count
            && let Some(rest) = &mut self.rest
        {
            let packet = match rest.reader.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => {
                    self.rest = None;
                    break;
                }
                Err(error) => {
                    self.rest = None;
                    return Err(format!("a sound that does not read to its end: {error}"));
                }
            };
            if packet.track_id != rest.track {
                continue;
            }
            let Ok(decoded) = rest.decoder.decode(&packet) else { continue };
            let channels = decoded.spec().channels().count().max(1);
            decoded.copy_to_vec_interleaved(&mut frame);
            self.samples.extend(frame.chunks(channels).map(|samples| samples.iter().sum::<f32>() / channels as f32));
        }
        Ok(())
    }
}
