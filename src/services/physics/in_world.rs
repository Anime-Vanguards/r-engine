//! The `services::physics` operations compiled in `r-engine-engine`.

use super::*;
use crate::scene::in_engine::Hooks;
use crate::scene::instance as core;
use crate::scene::reflection::Reflection;
use crate::scene::value::Str;

/// The longest group name, in bytes
#[doc(hidden)]
pub const MAX_NAME: usize = 100;

/// Methods of `Groups` that need what only this crate and those above it have
#[doc(hidden)]
pub trait GroupsInWorld: ::core::marker::Sized {
    /// The part takes the id its CollisionGroup has in `world`'s registry ([`Groups::group_id_of`]): as a write does (Changed
    /// fires when it differs), or `quiet`ly. Returns whether the id changed.
    fn resolve(
        &self,
        state: &mut State,
        reflection: &Reflection,
        hooks: &Hooks,
        world: Owner,
        part: InstanceId,
        quiet: bool,
    ) -> bool;
    /// A part's CollisionGroup written, by the property or SetPartCollisionGroup: "" is ignored and a longer name cut to
    /// 100 bytes; a change in a world works out its CollisionGroupId.
    fn write_name(&self, engine: &Engine, part: InstanceId, name: &[u8]);
}

impl GroupsInWorld for Groups {
    fn resolve(&self, state: &mut State, reflection: &Reflection, hooks: &Hooks, world: Owner, part: InstanceId, quiet: bool) -> bool {
        let value = self.read(world, |registry| self.group_id_of(state, registry, part));
        if quiet {
            core::raw_set_unsignalled(state, reflection, hooks, part, self.group_id, value)
        } else {
            core::raw_set(state, reflection, hooks, part, self.group_id, value)
        }
    }

    fn write_name(&self, engine: &Engine, part: InstanceId, name: &[u8]) {
        self.tracking.set(true);
        self.wrote_id.set(false);
        if name.is_empty() {
            return;
        }
        let name = &name[..name.len().min(MAX_NAME)];
        let reflection = &engine.reflection;
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        if !core::raw_set(&mut state, reflection, &hooks, part, self.group, Value::String(Str::new(name))) {
            return;
        }
        let Some(data_model) = engine.world.get() else { return };
        let parent = state.dom.at(part).parent;
        if let Some(world) = self.world_at(&state, reflection, data_model, parent, false) {
            let world = self.used(&state, world);
            self.wrote_id.set(self.resolve(&mut state, reflection, &hooks, world, part, false));
        }
    }
}
