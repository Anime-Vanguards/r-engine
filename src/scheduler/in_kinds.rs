//! What the crate `kinds` has of `scheduler`, which itself is in `engine`

use super::*;
use mlua::prelude::*;

/// A queued [`Job`] with the sender's VM when a BindableEvent:Fire carried a function in a split DataModel (lua/vms.rs),
/// avoiding per-argument `FromVm` userdata allocation while keeping `Job`'s layout unchanged.
#[doc(hidden)]
pub struct QueuedJob {
    #[doc(hidden)]
    pub job: Job,
    #[doc(hidden)]
    pub sender_vm: Option<super::super::lua::vms::Vm>,
}

/// What a thread's end goes to (Scheduler::await_end)
#[doc(hidden)]
pub enum ThreadEnd {
    /// A module's chunk (lua/modules.rs require_run): its outcome finishes the module and wakes its requirers; an error is reported
    /// as an uncaught one
    Module { key: super::super::lua::modules::RecordKey },
    /// A BindableFunction's or RemoteFunction's callback that yielded (lua/bindable.rs run_own): its outcome, packed as
    /// `table.pack(xpcall(...))` packs one, goes to the function; an error is not reported (measured, a 0.747 client and server:
    /// tools/parity/probes/engine_threads.luau)
    Invoke { finished: LuaFunction, crossed: bool },
    /// A BindableFunction's callback that yielded under direct `R.RunOwn` (lua/bindable.rs `run_own_direct`): avoids allocating
    /// a Luau closure and packed table, queuing `InvokeHop` -> `InvokeResume` directly to `caller` (None for `InvokeApart`).
    InvokeCaller { caller: Option<LuaThread>, crossed: bool },
}
