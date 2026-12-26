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

use std::{mem::ManuallyDrop, rc::Rc, time::Instant};

use mlua::prelude::*;

use crate::{
    Engine, K, NameId, instance as core,
    lua::{
        globals::{Call, CallOutcome, call},
        modules,
    },
    mount::{self, Project, ProjectSpec},
    output::Entry,
    scheduler,
    value::{Str, Value},
};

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

fn lua_error(error: LuaError) -> String {
    scheduler::error_message(&error)
}

impl Emulator {
    /// Engine.Start and the project mount of `spec` in `engine` (made by [`Engine::new`] or
    /// [`Engine::with_layers`]).
    pub fn start(engine: Rc<Engine>, spec: &ProjectSpec) -> Result<Emulator, String> {
        let place_roots = spec.place_roots();
        // Start listing layout and data roots while the Luau VM initializes.
        let prescan = crate::project::Prescan::start_for(&spec.roots, &place_roots, &engine.reflection);
        Self::start_with_prescan(engine, spec, prescan)
    }

    /// [`Emulator::start`] of a template's project ([`mount::DomTemplate`]): Engine.Start and the project mount, its
    /// files as the template holds them (listed and read by the template's first mount, not again by this one).
    pub fn from_template(engine: Rc<Engine>, template: &mount::DomTemplate) -> Result<Emulator, String> {
        let lua = Lua::new();
        match template.mount(&lua, &engine, Instant::now()) {
            Ok(project) => {
                crate::lua::light_keys::keys_registered();
                Ok(Emulator { engine, project, lua: ManuallyDrop::new(lua) })
            }
            Err(error) => {
                drop(lua);
                engine.teardown();
                Err(error)
            }
        }
    }

    pub(crate) fn start_with_prescan(
        engine: Rc<Engine>,
        spec: &ProjectSpec,
        prescan: crate::project::Prescan,
    ) -> Result<Emulator, String> {
        let lua = Lua::new();
        match mount::mount_project_with_prescan(&lua, &engine, spec, Instant::now(), prescan) {
            Ok(project) => {
                // (the light userdata keys its registry is keyed by, registered now: lua/light_keys.rs)
                crate::lua::light_keys::keys_registered();
                Ok(Emulator { engine, project, lua: ManuallyDrop::new(lua) })
            }
            Err(error) => {
                drop(lua);
                engine.teardown();
                Err(error)
            }
        }
    }

    /// Runs `source` as the code of a ModuleScript named `name` (a script environment: `script`,
    /// `require` and the engine's globals) on a scheduler thread, as Roblox runs a script: it may
    /// yield, and the deferred queue is flushed after it. The [`Call`] tells how it ended so far.
    pub fn run(&self, name: &str, source: &str) -> Result<Call, String> {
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
        let function = lua.load(source).set_name(format!("={name}")).set_environment(env).into_function().map_err(lua_error)?;
        call(lua, engine, function, LuaMultiValue::new()).map_err(lua_error)
    }

    /// One frame of `dt` seconds (Heartbeat, the render step and the deferred queue, as the mode runs
    /// them).
    pub fn step(&self, dt: f64) -> Result<(), String> {
        scheduler::step(&self.lua, &self.engine, Some(dt)).map_err(|error| lua_error(error))
    }

    /// Runs virtual time to `time` seconds at the default frame rate.
    pub fn run_until(&self, time: f64) -> Result<(), String> {
        scheduler::run_until(&self.lua, &self.engine, time).map_err(|error| lua_error(error))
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

impl Call {
    /// Whether the call returned (not failed, not still yielding).
    pub fn is_finished(&self) -> Result<bool, String> {
        Ok(matches!(self.outcome().map_err(|error| lua_error(error))?, CallOutcome::Finished(_)))
    }
}
