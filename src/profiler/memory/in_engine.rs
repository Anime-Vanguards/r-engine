//! What the crate `engine` has of `profiler::memory`, which itself is in `base`

use super::*;
use crate::in_engine::Engine;
use std::rc::Weak;

/// An instance's class from its slot and generation, while the engine's state can be read
pub fn resolver(engine: Weak<Engine>) -> Resolver {
    Box::new(move |index, generation| {
        let engine = engine.upgrade()?;
        let state = engine.state.try_borrow().ok()?;
        let instance = state.dom.get(crate::InstanceId { index, generation })?;
        Some(engine.reflection.class(instance.class).name.to_string())
    })
}
