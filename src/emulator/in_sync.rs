//! What the crate `sync` has of `emulator`, which itself is in `engine`

use super::*;

/// Methods of `Emulator` that need what only this crate and those above it have
#[doc(hidden)]
pub trait EmulatorInSync: ::core::marker::Sized {
    /// One frame of `dt` seconds (Heartbeat, the render step and the deferred queue, as the mode runs
    /// them).
    fn step(&self, dt: f64) -> Result<(), String>;
    /// Runs virtual time to `time` seconds at the default frame rate.
    fn run_until(&self, time: f64) -> Result<(), String>;
}

impl EmulatorInSync for Emulator {
    fn step(&self, dt: f64) -> Result<(), String> {
        scheduler::step(&self.lua, &self.engine, Some(dt)).map_err(|error| lua_error(error))
    }

    fn run_until(&self, time: f64) -> Result<(), String> {
        scheduler::run_until(&self.lua, &self.engine, time).map_err(|error| lua_error(error))
    }
}

/// The body of [`Emulator::step`]: the linker binds the method to it
#[doc(hidden)]
#[unsafe(export_name = "r_engine_door_Emulator_step")]
pub static EMULATOR_STEP: crate::emulator::EmulatorStep = <Emulator as EmulatorInSync>::step;

/// The body of [`Emulator::run_until`]: the linker binds the method to it
#[doc(hidden)]
#[unsafe(export_name = "r_engine_door_Emulator_run_until")]
pub static EMULATOR_RUN_UNTIL: crate::emulator::EmulatorRunUntil = <Emulator as EmulatorInSync>::run_until;
