//! The `world::physics::constraints::distance` operations compiled in `r-engine-engine`.

use super::*;
use crate::scene::value::Value;

/// Brings the Length of every rope in a world whose winch runs towards its WinchTarget, before each step.
#[doc(hidden)]
pub fn reel(engine: &Engine, delta: f64) {
    let (length, mut written) = {
        let state = engine.state.borrow();
        let Some(Winches { rope, keys, written }) = state.physics.as_ref().and_then(|scene| scene.winches.as_ref()) else { return };
        if state.dom.tracked_count(*rope) == 0 { return; }
        let Some(slots) = state.dom.tracked_slots(*rope) else { return };
        let mut written = written.take();
        for id in slots.iter().filter_map(|&slot| state.dom.id_at_slot(slot)) {
            let input = Inputs { keys, state: &state, id };
            if !input.enabled(keys.winch_enabled) || !input.enabled(keys.enabled) { continue; }
            let (from, to) = (f64::from(input.number(keys.length)), f64::from(input.number(keys.winch_target).max(0.0)));
            let nearing = closing(f64::from(input.number(keys.winch_response).max(0.0))) * 60.0 * (to - from).abs();
            let most = nearing.min(f64::from(input.number(keys.winch_speed).max(0.0)) * REEL) * delta;
            if from == to || most <= 0.0 || keys.attachments(&state, id).is_none() || crate::scene::world::joints::world_root(&state, &engine.reflection, id).is_none() { continue; }
            written.push((id, f64::from((from + (to - from).clamp(-most, most)) as f32)));
        }
        (keys.length, written)
    };
    let mut state = engine.state.borrow_mut();
    let hooks = engine.hooks.borrow();
    for (id, value) in written.drain(..) { crate::scene::instance::raw_set(&mut state, &engine.reflection, &hooks, id, length, Value::Number(value)); }
    if let Some(winches) = state.physics.as_ref().and_then(|scene| scene.winches.as_ref()) { winches.written.replace(written); }
}
