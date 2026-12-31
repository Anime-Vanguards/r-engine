//! What the crate `engine` has of `lua::refs`, which itself is in `luacore`

use super::*;
use crate::in_engine::Engine;
use super::super::Flow;
use super::super::raise_at_caller;

/// A call that will hold more for scripts (`call` names it in the error): a string error at the caller once the VM holds
/// its limit.
pub fn admit(engine: &Engine, hold: Hold, call: &str) -> Result<(), Flow> {
    let refs = engine.lua.borrow();
    let Some(admission) = refs.admission.as_ref() else { return Ok(()) };
    let held = admission.count();
    if held < admission.limit(hold) {
        return Ok(());
    }
    drop(refs);
    // (a task-library-style error: at the calling script line)
    raise_at_caller(format!("{call}: too many threads and values held for scripts ({held}; r-engine holds at most {SLOTS})"))
}

/// Whether the engine's live roots are within 1024 slots of the VM's limit.
pub fn at_capacity(engine: &Engine) -> bool {
    engine.lua.borrow().admission.as_ref().is_some_and(Admission::at_capacity)
}
