//! The `lua::actors` operations compiled in `r-engine-engine`.

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;

/// A frame event's parallel point, after its serial handlers and the flush of their deferred work: the parallel work waiting
/// ([`Work`]) in rounds until none is left, then the flush of what it left. Nothing at all when nothing waits.
pub fn parallel_point(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    if !parallel_waiting(engine) {
        return Ok(());
    }
    let mut rounds = 0;
    loop {
        let work = {
            let work = std::mem::take(&mut engine.modules.borrow_mut().parallel.pending);
            engine.has_parallel_pending.set(false);
            work
        };
        if work.is_empty() {
            break;
        }
        rounds += 1;
        if rounds > MAX_ROUNDS {
            engine.output("error", format!("r-engine: parallel work went on for {MAX_ROUNDS} rounds of one parallel phase (an Actor's message sending itself?); the rest waits for the next phase"), None);
            engine.modules.borrow_mut().parallel.pending.splice(0..0, work);
            engine.has_parallel_pending.set(true);
            break;
        }
        let mut threads = Vec::with_capacity(work.len());
        for item in work {
            match item {
                Work::Handler(thread, values) => threads.push((thread, values)),
                Work::Resume(thread) => threads.push((thread, LuaMultiValue::new())),
                Work::Message(connection, args) => {
                    if !crate::dispatch::scripts::handler_may_run(&mut engine.state.borrow_mut(), connection) {
                        continue;
                    }
                    let maker = crate::dispatch::scripts::maker(engine, connection);
                    let begun = engine.state.borrow_mut().signals.begin_labelled_handler(connection);
                    if let Some((callback, _, label)) = begun {
                        let mut values = LuaMultiValue::with_capacity(args.len());
                        for value in &args {
                            values.push(super::super::convert::to_lua(lua, engine, value)?);
                        }
                        let thread = lua.create_thread(&callback)?;
                        crate::dispatch::scripts::adopt_if(lua, &thread, maker.as_ref());
                        crate::dispatch::lua::globals::in_engine::Labels::apply(lua, &thread, label)?;
                        threads.push((thread, values));
                    }
                }
            }
        }
        if !threads.is_empty() {
            parallel_phase(lua, engine, threads);
        }
    }
    crate::dispatch::scheduler::flush_deferred(lua, engine)
}
