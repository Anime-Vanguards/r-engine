//! What the crate `motion` has of `mount`, which itself is in `motion`

use super::*;
use std::rc::Rc;
use std::time::Instant;

/// Methods of `DomTemplate` that need what only this crate and those above it have
#[doc(hidden)]
pub trait DomTemplateInMotion: ::core::marker::Sized {
    /// [`begin_project`] of the template's project, its files read through the template
    fn begin(&self, lua: &Lua, engine: &Rc<Engine>, started: Instant) -> Result<Mounting, String>;
    /// [`mount_project`] of the template's project: Engine.Start and the whole mount
    fn mount(&self, lua: &Lua, engine: &Rc<Engine>, started: Instant) -> Result<Project, String>;
}

impl DomTemplateInMotion for DomTemplate {
    fn begin(&self, lua: &Lua, engine: &Rc<Engine>, started: Instant) -> Result<Mounting, String> {
        self.files.using(|| begin_project_with_prescan(lua, engine, &self.spec, started, Some(project::Prescan::none())))
    }

    fn mount(&self, lua: &Lua, engine: &Rc<Engine>, started: Instant) -> Result<Project, String> {
        let mounting = self.begin(lua, engine, started)?;
        self.finish(mounting, engine)
    }
}

/// The body of [`DomTemplate::begin`]: the linker binds the method to it
#[doc(hidden)]
#[unsafe(export_name = "r_engine_door_DomTemplate_begin")]
pub static DOMTEMPLATE_BEGIN: r_engine_engine::mount::in_engine::DomTemplateBegin = <DomTemplate as DomTemplateInMotion>::begin;

/// The body of [`DomTemplate::mount`]: the linker binds the method to it
#[doc(hidden)]
#[unsafe(export_name = "r_engine_door_DomTemplate_mount")]
pub static DOMTEMPLATE_MOUNT: r_engine_engine::mount::in_engine::DomTemplateMount = <DomTemplate as DomTemplateInMotion>::mount;
