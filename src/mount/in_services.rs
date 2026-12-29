//! What the crate `services` has of `mount`, which itself is in `motion`

use super::*;
use std::rc::Rc;

/// Methods of `Mounting` that need what only this crate and those above it have
#[doc(hidden)]
pub trait MountingInServices: ::core::marker::Sized {
    /// The rest of the mount: the place's Studio hierarchy and the manifest bundles.
    fn finish(self, engine: &Rc<Engine>, spec: &ProjectSpec) -> Result<Project, String>;
}

impl MountingInServices for Mounting {
    fn finish(mut self, engine: &Rc<Engine>, spec: &ProjectSpec) -> Result<Project, String> {
        let place_roots = spec.place_roots();
        let hierarchy = project::use_studio_hierarchy(engine, &place_roots);
        if let Some(path) = &hierarchy {
            project::mount_place_content(engine, path);
        }
        #[cfg(feature = "bundles")]
        project::model_assets::mount(engine, &place_roots, &spec.model_assets);
        // (last, so --http-enabled wins over the HttpEnabled a snapshot, a project file, or place content sets)
        if engine.options.http_enabled.is_some()
            && let Ok(http) = services::get_service(engine, engine.world().game, "HttpService")
        {
            project::mount_http(engine, http, engine.options.http_enabled);
        }
        if self.rigs.take().is_some() {
            crate::world::physics::humanoid::scale::in_services::rigs_mounted(engine);
            services::accessories::loose_saved(engine);
        }
        self.phase(engine, "studio hierarchy");
        if let Ok(path) = std::env::var("R_INTERFACE_ENGINE_DUMP") {
            let state = engine.state.borrow();
            let mut lines = Vec::new();
            for index in 0..state.dom.slot_count() {
                if let Some(id) = state.dom.id_at_slot(index as u32) {
                    let instance = state.dom.at(id);
                    lines.push(format!("{} {} {}", instance.serial, engine.reflection.class(instance.class).name, state.dom.full_name(&engine.reflection, id)));
                }
            }
            let _ = std::fs::write(path, lines.join("\n"));
        }
        Ok(Project { hierarchy, mount_time: self.started.elapsed().as_secs_f64(), started: self.started })
    }
}

/// The body of [`Mounting::finish`]: the linker binds the method to it
#[doc(hidden)]
#[unsafe(export_name = "r_engine_door_Mounting_finish")]
pub static MOUNTING_FINISH: r_engine_engine::mount::in_engine::MountingFinish = <Mounting as MountingInServices>::finish;

/// Methods of `DomTemplate` that need what only this crate and those above it have
#[doc(hidden)]
pub trait DomTemplateInServices: ::core::marker::Sized {
    /// [`Mounting::finish`] of a mount [`DomTemplate::begin`] began
    fn finish(&self, mounting: Mounting, engine: &Rc<Engine>) -> Result<Project, String>;
}

impl DomTemplateInServices for DomTemplate {
    fn finish(&self, mounting: Mounting, engine: &Rc<Engine>) -> Result<Project, String> {
        self.files.using(|| mounting.finish(engine, &self.spec))
    }
}

/// The body of [`DomTemplate::finish`]: the linker binds the method to it
#[doc(hidden)]
#[unsafe(export_name = "r_engine_door_DomTemplate_finish")]
pub static DOMTEMPLATE_FINISH: r_engine_engine::mount::in_engine::DomTemplateFinish = <DomTemplate as DomTemplateInServices>::finish;
