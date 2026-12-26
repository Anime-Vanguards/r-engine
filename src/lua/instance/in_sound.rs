//! What the crate `sound` has of `lua::instance`, which itself is in `lualib`

use super::*;

/// RawSet with notifications (signals queue; hooks run) on an engine handle.
pub fn set_property(engine: &Engine, id: InstanceId, name: NameId, value: Value) -> bool {
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    core::raw_set(&mut state, &engine.reflection, &hooks, id, name, value)
}
