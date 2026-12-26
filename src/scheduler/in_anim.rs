//! What the crate `anim` has of `scheduler`, which itself is in `engine`

use super::*;
use mlua::prelude::*;
use std::rc::Rc;

/// A job's arguments as Luau values for the receiver whose VM `receiver` names (asked only when `sender_vm` marks a
/// BindableEvent:Fire carrying a function in a split DataModel, or when a caller wrapped a value in `FromVm`: lua/vms.rs)
#[doc(hidden)]
pub fn job_args(
    lua: &Lua,
    engine: &Rc<Engine>,
    args: &[Value],
    sender_vm: Option<super::super::lua::vms::Vm>,
    receiver: &dyn Fn() -> super::super::lua::vms::Vm,
) -> LuaResult<LuaMultiValue> {
    let mut values = LuaMultiValue::with_capacity(args.len());
    if args.is_empty() {
        return Ok(values);
    }
    if let Some(from) = sender_vm {
        if receiver() != from {
            for value in args {
                values.push_back(super::super::lua::vms::value_crossed(lua, engine, value)?);
            }
            return Ok(values);
        }
        for value in args {
            values.push_back(super::super::lua::convert::to_lua(lua, engine, value)?);
        }
        return Ok(values);
    }
    for value in args {
        values.push_back(super::super::lua::convert::to_lua(lua, engine, value)?);
    }
    Ok(values)
}

/// The waits for a child that ended since the last wait / delay / spawn resumptions resume, with the child or nil, before the timers
/// due there; one that ends meanwhile waits for the next ([`wait_for_child`]). A client resumes a parked thread at a price of its own:
/// a WaitForChild's is not measured, so it is task.wait's (cost.rs RESUMED_WAIT).
#[doc(hidden)]
pub fn child_answers(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let mut answers = {
        let mut state = engine.state.borrow_mut();
        if state.sched.child_answers.is_empty() {
            return Ok(());
        }
        std::mem::take(&mut state.sched.child_answers)
    };
    let result = (|| {
        for (thread, value) in answers.drain(..) {
            if !can_resume(engine, &thread) {
                continue;
            }
            charge_dispatch_to(lua, engine, &thread, crate::cost::RESUMED_WAIT, 0);
            if crate::profiler::attribution::on() {
                crate::profiler::attribution::resumed(crate::cost::RESUMED_WAIT);
            }
            let args = job_args(lua, engine, std::slice::from_ref(&value), None, &|| super::super::lua::vms::thread_vm_for(engine, lua, &thread))?;
            resume_ready(lua, engine, &thread, args);
        }
        Ok(())
    })();
    answers.clear();
    if answers.capacity() <= 256 {
        let mut state = engine.state.borrow_mut();
        if state.sched.child_answers.is_empty() && state.sched.child_answers.capacity() < answers.capacity() {
            state.sched.child_answers = answers;
        }
    }
    result
}
