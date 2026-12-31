//! What the crate `engine` has of `lua::shared_table`, which itself is in `lualib`

use crate::{Engine, cost};
use crate::luau::prelude::*;

/// Runs `work`, a call of the engine's own into the VM (a TweenInfo's copy locking its metatable through a C call, a prelude
/// proxy's copy calling into the prelude), taking back what the VM's counters priced of it as the script's work (cost.rs
/// [`cost::luau`]). They count it when the script's own frame made the call that copies, a loop's step or update (its old
/// value and its result), and not under the prelude's wrapper a read or a write runs in; a client's copy makes no such calls, so
/// the price of what is copied is its caller's alone (measured: a loop's step over TweenInfos or Path2DControlPoints cost a
/// client what one over CFrames does, cost.rs [`cost::SHARED_LOOP_MADE_VALUE`], where the VM's count put 0.012 and 0.015 us on
/// r-engine's).
#[doc(hidden)]
pub fn engine_work<T>(engine: &Engine, work: impl FnOnce() -> LuaResult<T>) -> LuaResult<T> {
    let counters = engine.state.borrow().sched.vm_counters;
    // SAFETY: the VM's own counters, alive as long as the VM, which is running this call
    let priced = || counters.map_or(0.0, |counters| cost::luau(unsafe { &*counters }));
    let before = priced();
    let result = work();
    let counted = priced() - before;
    if counted != 0.0 {
        let state = engine.state.borrow();
        state.sched.charge(-counted);
        if !state.sched.is_muted() {
            crate::boundary::add_cost(-counted);
        }
    }
    result
}
