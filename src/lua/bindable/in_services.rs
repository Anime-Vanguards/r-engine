//! The `lua::bindable` operations compiled in `r-engine-engine`.

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;

/// R.RunOwn(Self, Callback, Finished, ...): a BindableFunction's callback run as a client runs it (measured, a 0.747 client and
/// server: tools/parity/probes/engine_threads.luau):
/// - on a thread of its own whose bottom it is, so `debug.info(2)` in it is nil, a traceback in it lists its own frames, and the
///   invoking thread is "normal" while it runs;
/// - on the thread its last run on this BindableFunction returned on, when that run returned without yielding or raising and no
///   write of the BindableFunction's callback came since that run began (a reused thread, rawequal to the one before), else a new
///   one: a run that replaced the callback, or set it again, keeps no thread, nor does a run after a write, the same function set
///   again included (measured, a 0.747 client and server: tools/parity/probes/callback_threads.luau);
/// - with the memory category of the thread that set the callback, as that thread has it now, at every run;
/// - an error it raises before it first yields is logged as an uncaught error is, with its own frames as the stack (scheduler.rs
///   report_callback_error_on, charged), and one raised after a yield is not.
///
/// Its outcome, packed as `table.pack(xpcall(...))` packs one, goes to `Finished`: now when it returns or raises without
/// yielding, else when its thread ends (scheduler.rs ThreadEnd::Invoke). A callback that coroutine.yields never ends, so its
/// caller waits for ever, as a client's does. A RemoteFunction's callback (OnServerInvoke, OnClientInvoke) runs by the same
/// rules, its `target` the remote (measured, a 0.747 play session's server and client:
/// tools/parity/probes/loopback/remote_callback_threads.luau); `nested`: run inside the resumption running now (an Invoke from a
/// script), else as a resumption of its own (a remote's call at the receive point); `current`: whether `target` still holds
/// `callback` when a run returns (a remote's run keeps its thread only then).
/// Acquires (reusing when possible) the thread for `callback` on `target`, prepares cross-VM arguments, and runs it.
fn start_own(
    lua: &Lua,
    engine: &Rc<Engine>,
    target: &LuaValue,
    callback: &LuaFunction,
    mut args: LuaMultiValue,
    nested: bool,
) -> LuaResult<(Option<LuaTable>, u64, LuaThread, bool, crate::dispatch::scheduler::Ran)> {
    ensure_callback_threads(lua)?;
    let (held, began, kept_thread) = {
        let threads = lua.app_data_ref::<CallbackThreads>().expect("callback threads");
        let began = threads.writes.get();
        let held: Option<LuaTable> = threads.kept.raw_read(callback)?;
        let kept_thread = match &held {
            Some(held) => match held.raw_read::<Option<LuaThread>>(target)? {
                Some(thread) => {
                    held.raw_put(target, LuaValue::Nil)?;
                    Some(thread)
                }
                None => None,
            },
            None => None,
        };
        (held, began, kept_thread)
    };
    let reused = kept_thread.and_then(|thread| super::super::globals::reuse_thread(lua, &thread, callback).then_some(thread));
    let categories_active = super::super::globals::memory_categories_set();
    let thread = match reused {
        Some(thread) => {
            if categories_active {
                let setter: Option<LuaThread> = lua.app_data_ref::<CallbackThreads>().expect("callback threads").setters.raw_read(callback)?;
                super::super::globals::memory_category_from(lua, &thread, setter.as_ref());
            }
            thread
        }
        None => {
            let setter: Option<LuaThread> = lua.app_data_ref::<CallbackThreads>().expect("callback threads").setters.raw_read(callback)?;
            let thread = lua.create_thread(callback)?;
            // (its setter's script globals and owner tag: a 0.747 client's OnInvoke reads the setting script's, scripts.rs)
            crate::dispatch::scripts::adopt_if(lua, &thread, setter.as_ref());
            if categories_active {
                super::super::globals::memory_category_from(lua, &thread, setter.as_ref());
            }
            thread
        }
    };
    // (an Invoke from a script whose callback runs in another VM: what crosses, lua/vms.rs; remotes' calls carry no functions)
    let crossed = nested
        && super::super::vms::split(engine)
        && super::super::vms::running_vm_for(engine, lua) != super::super::vms::thread_vm_for(engine, lua, &thread);
    if crossed {
        super::super::vms::cross_args(lua, engine, &mut args)?;
    }
    let ran = if nested {
        crate::dispatch::scheduler::resume_own(lua, engine, &thread, args, crate::dispatch::scheduler::Report::Callback)
    } else {
        crate::dispatch::scheduler::resume_apart(lua, engine, &thread, args, crate::dispatch::scheduler::Report::Callback)
    };
    Ok((held, began, thread, crossed, ran))
}

#[doc(hidden)]
pub fn run_own(lua: &Lua, engine: &Rc<Engine>, target: LuaValue, callback: LuaFunction, finished: LuaFunction, args: LuaMultiValue, current: &dyn Fn() -> bool) -> LuaResult<()> {
    let (held, began, thread, _, ran) = start_own(lua, engine, &target, &callback, args, false)?;
    match ran {
        crate::dispatch::scheduler::Ran::Yielded => {
            engine.state.borrow_mut().sched.await_end(&thread, crate::dispatch::scheduler::ThreadEnd::Invoke { finished });
            Ok(())
        }
        outcome => {
            if let crate::dispatch::scheduler::Ran::Returned(_) = outcome {
                if current() {
                    keep_returned_thread(lua, &target, &callback, held, began, &thread)?;
                } else {
                    // SAFETY: `thread` returned cleanly; clear its stack so it reads "dead".
                    unsafe { crate::luau::ffi::lua_settop(thread.state(), 0) };
                }
            }
            finished.call_void(&[crate::dispatch::scheduler::pack_outcome_for(lua, outcome)?.into()])
        }
    }
}

/// Direct `R.RunOwn(Self, Callback, Caller, ...)` for `BindableFunction:Invoke`: returns
/// `(true, true, ...values)` on sync return, `(true, false, err)` on sync error, or `(false)` on
/// yield (queueing `InvokeHop` -> `InvokeResume` directly to `caller` when the callback ends),
/// avoiding the per-call Luau closure, Outcome table, `finished.call` re-entry, and `table.unpack`.
#[doc(hidden)]
pub fn run_own_direct(
    lua: &Lua,
    engine: &Rc<Engine>,
    target: LuaValue,
    callback: LuaFunction,
    caller: Option<LuaThread>,
    args: LuaMultiValue,
) -> LuaResult<LuaMultiValue> {
    let (held, began, thread, crossed, ran) = start_own(lua, engine, &target, &callback, args, true)?;
    match ran {
        crate::dispatch::scheduler::Ran::Yielded => {
            engine.state.borrow_mut().sched.await_end(&thread, crate::dispatch::scheduler::ThreadEnd::InvokeCaller { caller, crossed });
            Ok(LuaMultiValue::from_iter([LuaValue::Boolean(false)]))
        }
        crate::dispatch::scheduler::Ran::Returned(mut values) => {
            keep_returned_thread(lua, &target, &callback, held, began, &thread)?;
            if crossed && values.iter().any(|value| matches!(value, LuaValue::Function(_) | LuaValue::Table(_))) {
                super::super::vms::cross_next();
            }
            values.prepend(LuaValue::Boolean(true));
            values.prepend(LuaValue::Boolean(true));
            Ok(values)
        }
        crate::dispatch::scheduler::Ran::Raised(err) => Ok(LuaMultiValue::from_iter([LuaValue::Boolean(true), LuaValue::Boolean(false), err])),
    }
}
