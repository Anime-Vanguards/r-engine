//! The `lua::stand_ins` operations compiled in `r-engine-engine`.

use super::*;
use crate::members::dom::flags;
use crate::luau::prelude::*;
use std::rc::Rc;
use super::super::Ret;
use super::super::convert;
use super::super::none;
use super::super::values;
use super::super::instance_value;

/// A frame's start (scheduler.rs heartbeat_timers): the calls made since the last one resume with their answers, in their order.
/// Nothing waiting: one compare.
#[doc(hidden)]
pub fn answer(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    if engine.state.borrow().sched.stand_ins.is_empty() {
        return Ok(());
    }
    let waiting = std::mem::take(&mut engine.state.borrow_mut().sched.stand_ins);
    for Waiting { thread, stand_in } in waiting {
        if !crate::members::scheduler::can_resume(engine, &thread) {
            continue;
        }
        let results = stand_in.values(lua, engine)?;
        crate::members::scheduler::charge_dispatch_to(lua, engine, &thread, crate::members::cost::RESUMED_DELAY, 0);
        crate::members::scheduler::resume_ready(lua, engine, &thread, results);
    }
    Ok(())
}

/// Methods of `StandIn` that need what only this crate and those above it have
#[doc(hidden)]
pub trait StandInInAnim: ::core::marker::Sized {
    /// Answers a call that passed [`Self::check`], now or at the next frame's start
    fn answer(self: &Rc<Self>, lua: &Lua, engine: &Engine) -> Ret;
    fn values(&self, lua: &Lua, engine: &Engine) -> LuaResult<LuaMultiValue>;
}

impl StandInInAnim for StandIn {
    fn answer(self: &Rc<Self>, lua: &Lua, engine: &Engine) -> Ret {
        if self.waits {
            engine.state.borrow_mut().sched.stand_ins.push(Waiting { thread: lua.current_thread()?, stand_in: self.clone() });
            return Err(Flow::Yield);
        }
        Ok(self.values(lua, engine)?)
    }

    fn values(&self, lua: &Lua, engine: &Engine) -> LuaResult<LuaMultiValue> {
        Ok(values([match &self.kind {
            Kind::Nothing => return Ok(none()),
            Kind::Nil => LuaValue::Nil,
            Kind::Held(value) => convert::to_lua(lua, engine, value)?,
            Kind::Table => LuaValue::Table(lua.create_table()?),
            Kind::Buffer => LuaValue::Buffer(lua.create_buffer([])?),
            &Kind::Instance(class) => {
                let id = {
                    let mut state = engine.state.borrow_mut();
                    let id = core::create(&mut state, &engine.reflection, class);
                    state.dom.at_mut(id).set_flag(flags::SCRIPT_CREATED, true);
                    id
                };
                instance_value(lua, engine, id)?
            }
            Kind::Connection => connection(lua, engine, self.signal(engine))?,
            Kind::Signal => super::super::signal_value(lua, engine, self.signal(engine))?,
        }]))
    }
}
