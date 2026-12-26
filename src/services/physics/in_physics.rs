//! What the crate `physics` has of `services::physics`, which itself is in `guiserv`

use super::*;

/// Methods of `Groups` that need what only this crate and those above it have
#[doc(hidden)]
pub trait GroupsInPhysics: ::core::marker::Sized {
    /// The Workspace's parts (as a group change looks at them: [`Groups::resolve_placed`]) and how many of them are in a group of
    /// `groups` (bit i: the group with id i), by the CollisionGroupId each holds.
    fn parts_in(&self, engine: &Engine, groups: u32) -> (usize, usize);
}

impl GroupsInPhysics for Groups {
    fn parts_in(&self, engine: &Engine, groups: u32) -> (usize, usize) {
        let Some(data_model) = engine.world.get() else { return (0, 0) };
        let mut parts = Vec::new();
        crate::world::query::placed_parts(engine, &mut parts);
        let state = engine.state.borrow();
        let grouped = parts
            .iter()
            .filter(|&&part| state.dom.home(part) == Some(data_model.workspace))
            .filter(|&&part| {
                let id = state.dom.raw_get(part, self.group_id).and_then(Value::as_number).unwrap_or(-1.0);
                (0.0..32.0).contains(&id) && groups & (1 << id as u32) != 0
            })
            .count();
        (parts.len(), grouped)
    }
}
