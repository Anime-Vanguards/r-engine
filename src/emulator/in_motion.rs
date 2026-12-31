//! The `emulator` operations compiled in `r-engine`.

use super::*;
use crate::luau::prelude::*;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use std::time::Instant;

/// Methods of `Emulator` that need what only this crate and those above it have
#[doc(hidden)]
pub trait EmulatorInMotion: ::core::marker::Sized {
    /// Engine.Start and the project mount of `spec` in `engine` (made by [`Engine::new`] or
    /// [`Engine::with_layers`]).
    fn start(engine: Rc<Engine>, spec: &ProjectSpec) -> Result<Emulator, String>;
    /// [`Emulator::start`] of a template's project ([`mount::DomTemplate`]): Engine.Start and the project mount, its
    /// files as the template holds them (listed and read by the template's first mount, not again by this one).
    fn from_template(engine: Rc<Engine>, template: &mount::DomTemplate) -> Result<Emulator, String>;
    fn start_with_prescan(
        engine: Rc<Engine>,
        spec: &ProjectSpec,
        prescan: crate::startup::project::Prescan,
    ) -> Result<Emulator, String>;
}

impl EmulatorInMotion for Emulator {
    fn start(engine: Rc<Engine>, spec: &ProjectSpec) -> Result<Emulator, String> {
        let place_roots = spec.place_roots();
        // Start listing layout and data roots while the Luau VM initializes.
        let prescan = crate::startup::project::Prescan::start_for(&spec.roots, &place_roots, &engine.reflection);
        Self::start_with_prescan(engine, spec, prescan)
    }

    fn from_template(engine: Rc<Engine>, template: &mount::DomTemplate) -> Result<Emulator, String> {
        let lua = Lua::with_ref_limit(crate::startup::lua::refs::SLOTS as usize).map_err(|error| error.to_string())?;
        match template.mount(&lua, &engine, Instant::now()) {
            Ok(project) => {
                crate::startup::lua::light_keys::register_keys(&lua).map_err(|error| error.to_string())?;
                Ok(Emulator { engine, project, lua: ManuallyDrop::new(lua) })
            }
            Err(error) => {
                drop(lua);
                engine.teardown();
                Err(error)
            }
        }
    }

    fn start_with_prescan(
        engine: Rc<Engine>,
        spec: &ProjectSpec,
        prescan: crate::startup::project::Prescan,
    ) -> Result<Emulator, String> {
        let lua = Lua::with_ref_limit(crate::startup::lua::refs::SLOTS as usize).map_err(|error| error.to_string())?;
        match mount::mount_project_with_prescan(&lua, &engine, spec, Instant::now(), prescan) {
            Ok(project) => {
                // (the light userdata keys its registry is keyed by, registered now: lua/light_keys.rs)
                crate::startup::lua::light_keys::register_keys(&lua).map_err(|error| error.to_string())?;
                Ok(Emulator { engine, project, lua: ManuallyDrop::new(lua) })
            }
            Err(error) => {
                drop(lua);
                engine.teardown();
                Err(error)
            }
        }
    }
}

/// The body of [`Emulator::start`]: the linker binds the method to it
#[doc(hidden)]
#[unsafe(export_name = "r_engine_door_Emulator_start")]
pub static EMULATOR_START: crate::startup::emulator::EmulatorStart = <Emulator as EmulatorInMotion>::start;

/// The body of [`Emulator::from_template`]: the linker binds the method to it
#[doc(hidden)]
#[unsafe(export_name = "r_engine_door_Emulator_from_template")]
pub static EMULATOR_FROM_TEMPLATE: crate::startup::emulator::EmulatorFromTemplate = <Emulator as EmulatorInMotion>::from_template;
