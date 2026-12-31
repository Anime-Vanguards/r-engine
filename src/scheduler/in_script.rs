//! What the crate `script` has of `scheduler`, which itself is in `engine`

use super::*;
use crate::luau::prelude::*;
use serde_json::Value as Json;
use std::rc::Rc;

/// math.random restarts from a recorded clock's seed (UseRecordedClock's math.randomseed).
fn reseed(engine: &Rc<Engine>) -> LuaResult<()> {
    let pending = std::mem::take(&mut engine.state.borrow_mut().sched.reseed_pending);
    if pending {
        super::super::lua::globals::randomseed(engine)?;
    }
    Ok(())
}

/// Scheduler.UseRecordedClock from a Lua context (tests, sessions): also reseeds math.random.
pub fn use_recorded_clock(engine: &Rc<Engine>, clock: Option<&Json>) -> LuaResult<()> {
    engine.state.borrow_mut().sched.use_recorded_clock(clock);
    reseed(engine)
}
