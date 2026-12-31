//! What the crate `engine` has of `lua::modules`, which itself is in `script`

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;

/// Whether this engine's module chunks stay interpreted ([`interpret_modules`] or [`interpret_all`]): their Luau is what the work
/// clock counts and charges (a natively compiled chunk's instructions are not counted)
pub fn interprets_scripts(engine: &Engine) -> bool {
    engine.modules.borrow().interpreted
}

/// Notes that the engine read source file `path` ([`read_files`]). File metadata noting for
/// prepared runs happens once on the actual stamp lookup (`files::note_stamp` / `files::note`).
#[doc(hidden)]
pub fn note_read(engine: &Engine, path: &str) {
    engine.modules.borrow_mut().read.insert(path.to_string());
}

/// Records a module's outcome and wakes the threads waiting for it at once, in the order they began to wait (the first requirer
/// first), before deferred work its chunk queued (measured, a 0.747 client and server: tools/parity/probes/engine_threads.luau)
#[doc(hidden)]
pub fn finish(lua: &Lua, engine: &Rc<Engine>, key: RecordKey, result: Result<LuaValue, &'static str>) {
    let waiting = {
        let mut refs = engine.modules.borrow_mut();
        let Some(record) = refs.records.get_mut(&key) else { return };
        match result {
            Ok(value) => {
                record.status = Status::Done;
                record.result = Some(value);
            }
            Err(failure) => {
                record.status = Status::Error;
                record.failure = failure;
            }
        }
        record.owner = None;
        std::mem::take(&mut record.waiting)
    };
    for thread in waiting {
        crate::scheduler::resume(lua, engine, &thread, LuaMultiValue::new());
    }
}

/// A module's chunk ended after it yielded (scheduler.rs ThreadEnd::Module): its outcome finishes the module
#[doc(hidden)]
pub fn chunk_ended(lua: &Lua, engine: &Rc<Engine>, key: RecordKey, ran: crate::scheduler::Ran) {
    let _ = chunk_outcome(lua, engine, key, ran);
}

/// What a module's chunk ended with makes the module's value, or its failure (one value returned, or [`NOT_ONE_VALUE`]; an error
/// it raised was logged as its thread's: [`LOAD_FAILED`]), and wakes the threads waiting for it
#[doc(hidden)]
pub fn chunk_outcome(lua: &Lua, engine: &Rc<Engine>, key: RecordKey, ran: crate::scheduler::Ran) -> Result<LuaValue, &'static str> {
    let outcome = match ran {
        crate::scheduler::Ran::Returned(values) if values.len() == 1 => Ok(values.into_iter().next().unwrap_or(LuaValue::Nil)),
        crate::scheduler::Ran::Returned(_) | crate::scheduler::Ran::Yielded => Err(NOT_ONE_VALUE),
        crate::scheduler::Ran::Raised(_) => {
            // (the error a client reports for the module: cost.rs REQUIRE_FAILED)
            engine.state.borrow().sched.charge(crate::cost::REQUIRE_FAILED[usize::from(engine.options.server())]);
            Err(LOAD_FAILED)
        }
    };
    finish(lua, engine, key, outcome.clone());
    outcome
}
