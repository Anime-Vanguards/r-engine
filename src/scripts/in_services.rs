//! The `scripts` operations compiled in `r-engine-engine`.

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;

/// JobTarget::Start: the queued start of a script, at its turn in the deferred queue: its chunk (compiled in its Actor's VM when it
/// is under one) on a thread of its own, its owner tag and its environment as the thread's globals. A source that does not
/// compile logs the compiler's message once, with no stack (measured: a 0.747 client and server, as for a module).
pub fn run_start(lua: &Lua, engine: &Rc<Engine>, key: u32) -> LuaResult<()> {
    let pending = {
        let mut state = engine.state.borrow_mut();
        let Some(pending) = state.scripts.pending.remove(&key) else { return Ok(()) };
        if state.scripts.runs.get(&pending.script) != Some(&Run::Pending(key)) || state.dom.get(pending.script).is_none() {
            return Ok(());
        }
        let owner = state.scripts.tag();
        state.scripts.runs.insert(pending.script, Run::Running(owner));
        state.scripts.live.insert(owner);
        (pending, owner)
    };
    let (Pending { script, source }, owner) = pending;
    // (the text as the script or the process holds it: not copied)
    let source = match source {
        Some(source) => crate::dispatch::lua::modules::SourceText::Local(source),
        None => match crate::dispatch::lua::modules::source_rc(engine, script) {
            Some(source) => source,
            None => return Ok(()),
        },
    };
    let vm = crate::dispatch::lua::actors::actor_of(engine, script).map_or(crate::dispatch::lua::vms::Vm::Game, |actor| crate::dispatch::lua::vms::Vm::Actor(crate::dispatch::lua::vms::vm_key(actor)));
    match crate::dispatch::lua::modules::compile_in(lua, engine, script, &source, vm) {
        Ok(chunk) => {
            let globals = chunk.environment().ok();
            let thread = lua.create_thread(&chunk)?;
            set_thread(lua, &thread, globals.as_ref(), owner);
            crate::dispatch::lua::globals::memory_category_from(lua, &thread, None);
            // (its first run, up to its first yield, keeps subnormals on a client: lua/float_mode.rs first_run)
            let keep = crate::dispatch::lua::float_mode::first_run(lua, engine);
            crate::dispatch::scheduler::resume(lua, engine, &thread, LuaMultiValue::new());
            drop(keep);
        }
        Err(error) => engine.output_error_with_script(crate::dispatch::scheduler::error_message(&error), None, None, false),
    }
    Ok(())
}

/// A script the engine starts at once, outside the queue (a loopback side's boot): the same run as [`run_start`]'s
pub fn start_now(lua: &Lua, engine: &Rc<Engine>, script: InstanceId) -> LuaResult<()> {
    let key = {
        let mut state = engine.state.borrow_mut();
        if state.scripts.runs.contains_key(&script) {
            return Ok(());
        }
        let key = state.scripts.tag();
        state.scripts.pending.insert(key, Pending { script, source: None });
        state.scripts.runs.insert(script, Run::Pending(key));
        key
    };
    run_start(lua, engine, key)
}
