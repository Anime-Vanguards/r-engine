//! An engine, its Luau VM and a mounted project in one value: what a program embedding the
//! emulator holds. Dropping it drops the VM first, then the engine's own cycles
//! ([`Engine::teardown`]), so a process can run many in turn.
//!
//! ```no_run
//! use r_engine::{Emulator, Engine, Options, mount::ProjectSpec};
//! let engine = Engine::new(Options { mode: "play".into(), ..Options::default() })?;
//! let spec = ProjectSpec { roots: vec!["C:/game/shared".into(), "C:/game/src".into()], ..Default::default() };
//! let emulator = Emulator::start(engine, &spec)?;
//! let call = emulator.run("Probe", "print(workspace.Gravity) task.wait(1) print('a second later')")?;
//! emulator.run_until(2.0)?;
//! assert!(call.is_finished()?);
//! for line in emulator.output() {
//!     println!("{} {}", line.kind, line.message);
//! }
//! # Ok::<(), String>(())
//! ```

use std::{mem::ManuallyDrop, rc::Rc};

use mlua::prelude::*;

use crate::{Engine, lua::globals::{Call, CallOutcome}, mount::{self, Project, ProjectSpec}, output::Entry, scheduler};


pub struct Emulator {
    pub engine: Rc<Engine>,
    pub project: Project,
    pub lua: ManuallyDrop<Lua>,
}

impl Drop for Emulator {
    fn drop(&mut self) {
        // the script timeout's watchdog stops writing the VM's interrupt before the VM goes
        if let Some(timeout) = self.engine.state.try_borrow().ok().and_then(|state| state.sched.timeout.clone()) {
            timeout.detach();
        }
        // a loopback run's callers waiting on the other side, held for this VM, go before it
        crate::loopback::release(&self.engine);
        // SAFETY: the field is never used again (this is the Emulator's drop)
        unsafe { ManuallyDrop::drop(&mut self.lua) };
        self.engine.teardown();
    }
}

#[doc(hidden)]
pub fn lua_error(error: LuaError) -> String {
    scheduler::error_message(&error)
}

impl Emulator {
    /// Engine.Start and the project mount of `spec` in `engine` (made by [`Engine::new`] or
    /// [`Engine::with_layers`]).
    #[inline]
    pub fn start(engine: Rc<Engine>, spec: &ProjectSpec) -> Result<Emulator, String> {
        unsafe extern "Rust" {
            #[link_name = "r_engine_door_Emulator_start"]
            static DOOR: EmulatorStart;
        }
        // SAFETY: the static of this name in src/emulator/in_motion.rs has this type, and every program with r-engine links it
        (unsafe { DOOR })(engine, spec)
    }

    /// [`Emulator::start`] of a template's project ([`mount::DomTemplate`]): Engine.Start and the project mount, its
    /// files as the template holds them (listed and read by the template's first mount, not again by this one).
    #[inline]
    pub fn from_template(engine: Rc<Engine>, template: &mount::DomTemplate) -> Result<Emulator, String> {
        unsafe extern "Rust" {
            #[link_name = "r_engine_door_Emulator_from_template"]
            static DOOR: EmulatorFromTemplate;
        }
        // SAFETY: the static of this name in src/emulator/in_motion.rs has this type, and every program with r-engine links it
        (unsafe { DOOR })(engine, template)
    }

    /// Runs `source` as the code of a ModuleScript named `name` (a script environment: `script`,
    /// `require` and the engine's globals) on a scheduler thread, as Roblox runs a script: it may
    /// yield, and the deferred queue is flushed after it. The [`Call`] tells how it ended so far.
    #[inline]
    pub fn run(&self, name: &str, source: &str) -> Result<Call, String> {
        unsafe extern "Rust" {
            #[link_name = "r_engine_door_Emulator_run"]
            static DOOR: EmulatorRun;
        }
        // SAFETY: the static of this name in src/emulator/in_services.rs has this type, and every program with r-engine links it
        (unsafe { DOOR })(self, name, source)
    }

    /// One frame of `dt` seconds (Heartbeat, the render step and the deferred queue, as the mode runs
    /// them).
    #[inline]
    pub fn step(&self, dt: f64) -> Result<(), String> {
        unsafe extern "Rust" {
            #[link_name = "r_engine_door_Emulator_step"]
            static DOOR: EmulatorStep;
        }
        // SAFETY: the static of this name in src/emulator/in_sync.rs has this type, and every program with r-engine links it
        (unsafe { DOOR })(self, dt)
    }

    /// Runs virtual time to `time` seconds at the default frame rate.
    #[inline]
    pub fn run_until(&self, time: f64) -> Result<(), String> {
        unsafe extern "Rust" {
            #[link_name = "r_engine_door_Emulator_run_until"]
            static DOOR: EmulatorRunUntil;
        }
        // SAFETY: the static of this name in src/emulator/in_sync.rs has this type, and every program with r-engine links it
        (unsafe { DOOR })(self, time)
    }

    /// The virtual clock (seconds since the start).
    pub fn now(&self) -> f64 {
        self.engine.state.borrow().sched.now
    }

    /// Everything scripts printed, warned and raised so far.
    pub fn output(&self) -> Vec<Entry> {
        self.engine.state.borrow().output.entries.clone()
    }
}

/// What [`Emulator::start`] is behind its door (its body: src/emulator/in_motion.rs)
#[doc(hidden)]
pub type EmulatorStart = fn(Rc<Engine>, &ProjectSpec) -> Result<Emulator, String>;

/// What [`Emulator::from_template`] is behind its door (its body: src/emulator/in_motion.rs)
#[doc(hidden)]
pub type EmulatorFromTemplate = fn(Rc<Engine>, &mount::DomTemplate) -> Result<Emulator, String>;

/// What [`Emulator::run`] is behind its door (its body: src/emulator/in_services.rs)
#[doc(hidden)]
pub type EmulatorRun = fn(&Emulator, &str, &str) -> Result<Call, String>;

/// What [`Emulator::step`] is behind its door (its body: src/emulator/in_sync.rs)
#[doc(hidden)]
pub type EmulatorStep = fn(&Emulator, f64) -> Result<(), String>;

/// What [`Emulator::run_until`] is behind its door (its body: src/emulator/in_sync.rs)
#[doc(hidden)]
pub type EmulatorRunUntil = fn(&Emulator, f64) -> Result<(), String>;

impl Call {
    /// Whether the call returned (not failed, not still yielding).
    pub fn is_finished(&self) -> Result<bool, String> {
        Ok(matches!(self.outcome().map_err(|error| lua_error(error))?, CallOutcome::Finished(_)))
    }
}
