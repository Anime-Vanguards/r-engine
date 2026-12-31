//! What the crate `script` has of `lua::globals`, which itself is in `lualib`

use super::*;
use crate::luau::prelude::*;

/// math.randomseed(Scheduler.RandomSeed), the game VM's and the Studio VM's (each its own stream: lua/vms.rs)
pub fn randomseed(engine: &Engine) -> LuaResult<()> {
    let seed = engine.state.borrow().sched.random_seed;
    let function = engine.lua.borrow().randomseed.clone();
    if let Some(function) = function {
        function.call(&[LuaValue::from(seed)])?;
    }
    super::super::vms::reseed(engine)
}
