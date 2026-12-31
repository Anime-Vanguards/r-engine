//! The `emulator` operations compiled in `r-engine`.

use super::*;
use crate::behaviors::instance as core;
use crate::behaviors::lua::globals::in_services::call;
use crate::behaviors::lua::modules;
use crate::behaviors::reflection::K;
use crate::behaviors::reflection::NameId;
use crate::behaviors::value::Str;
use crate::behaviors::value::Value;
use crate::luau::prelude::*;
use std::rc::Rc;

/// Methods of `Emulator` that need what only this crate and those above it have
#[doc(hidden)]
pub trait EmulatorInServices: ::core::marker::Sized {
    /// Runs `source` as the code of a ModuleScript named `name` (a script environment: `script`,
    /// `require` and the engine's globals) on a scheduler thread, as Roblox runs a script: it may
    /// yield, and the deferred queue is flushed after it. The [`Call`] tells how it ended so far.
    fn run(&self, name: &str, source: &str) -> Result<Call, String>;
}

impl EmulatorInServices for Emulator {
    fn run(&self, name: &str, source: &str) -> Result<Call, String> {
        let (lua, engine) = (&*self.lua, &self.engine);
        let script = {
            let mut state = engine.state.borrow_mut();
            let class = engine.reflection.class_id("ModuleScript").ok_or("no ModuleScript class")?;
            let script = core::create(&mut state, &engine.reflection, class);
            core::raw_set_silent(&mut state, &engine.reflection, script, K::Name as NameId, Value::String(Str::from(name)));
            state.dom.at_mut(script).set_source(Some(Rc::from(source.as_bytes())));
            script
        };
        let env = modules::environment(lua, engine, script).map_err(lua_error)?;
        let function = lua.load(&format!("={name}"), source).and_then(|function| { function.set_environment(&env)?; Ok(function) }).map_err(lua_error)?;
        call(lua, engine, function, LuaMultiValue::new()).map_err(lua_error)
    }
}

/// The body of [`Emulator::run`]: the linker binds the method to it
#[doc(hidden)]
#[unsafe(export_name = "r_engine_door_Emulator_run")]
pub static EMULATOR_RUN: crate::behaviors::emulator::EmulatorRun = <Emulator as EmulatorInServices>::run;
