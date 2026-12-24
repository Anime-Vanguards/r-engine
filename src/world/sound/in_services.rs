//! What the crate `services` has of `world::sound`, which itself is in `sound`

use super::*;
use crate::sound_wave::Wave;
use crate::sound_wave::in_engine::WaveInEngine as _;
use std::cell::RefCell;
use std::rc::Rc;

/// PlaybackLoudness: 1,000 times the RMS of the mixer's last finished block of the Sound's own samples, before its Volume, group or
/// roll-off (sound_wave.rs `block_rms`). The blocks count from where the playhead last started; before the first one ends, and at
/// rest, 0. None: the samples of a playing Sound can't be read here.
#[doc(hidden)]
pub fn loudness(engine: &Engine, names: &Names, id: InstanceId) -> Option<f64> {
    let (uri, kept, now) = {
        let state = engine.state.borrow();
        let Some(kept) = state.sounds.kept.get(&id).filter(|kept| kept.advancing).copied() else { return Some(0.0) };
        (sound_id(&state, names, id), kept, state.sched.time())
    };
    let known = engine.state.borrow().sounds.waves.get(&uri).cloned();
    let wave = known.unwrap_or_else(|| {
        let read = asset_file(engine, &uri)
            .and_then(|file| std::fs::read(file).ok())
            .and_then(|bytes| Wave::open(bytes).ok())
            .map(|wave| Rc::new(RefCell::new(wave)));
        engine.state.borrow_mut().sounds.waves.insert(uri, read.clone());
        read
    })?;
    let blocks = ((now - kept.began) / crate::sound_wave::BLOCK_SECONDS).floor();
    if blocks < 1.0 {
        return Some(0.0);
    }
    let end = kept.position + (kept.began + blocks * crate::sound_wave::BLOCK_SECONDS - kept.at) * kept.speed;
    let turn = (kept.looped && kept.loops > 0).then_some((kept.loop_start, kept.active_end));
    let mut wave = wave.borrow_mut();
    // (the block's last place and the sample after it; past a loop's turn the block has the loop's end too, played by then. A file
    // that breaks off is silent from there on)
    let played = turn.map_or(end, |(_, to)| end.max(to)) * f64::from(wave.rate);
    let _ = wave.decode_to(played.ceil() as usize + 2);
    Some(crate::sound_wave::block_rms(&wave.samples, wave.rate, end, kept.speed, turn) * 1000.0)
}
