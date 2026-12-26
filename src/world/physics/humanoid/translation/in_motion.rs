//! What the crate `motion` has of `world::physics::humanoid::translation`, which itself is in `engine`

use super::*;
use crate::in_engine::State;
use glam::Vec3;

pub(crate) fn enabled(state: &State) -> bool {
    state.humanoids.control.as_ref().is_some_and(|handle| handle.borrow().translation.enabled)
}

pub(crate) fn completed(state: &State, body: BodyId, tick: usize) -> Option<Vec3> {
    let c = state.humanoids.control.as_ref()?.borrow();
    if c.translation.qualified_tick != Some(tick) { return None; }
    let id = c.activity.only_rider(body)?;
    let index = c.slots[id.index as usize];
    let group = c.translation.riders.get(index)?.closed?;
    (group.closing_tick == tick && group.body == body).then_some(group.centre)
}
