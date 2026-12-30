//! What the crate `anim` has of `crate`, which itself is in the package

use super::*;

/// Methods of `Engine` that need what only this crate and those above it have
#[doc(hidden)]
pub trait EngineInAnim: ::core::marker::Sized {
    /// Sheds lazily rebuildable caches (file-backed decoded mesh collision hulls/ray trees,
    /// decoded asset meshes, and transient module/JSON compilation caches) and trims boot-spike
    /// vector capacities on `Dom` before an idle standby process parks.
    fn compact_for_standby(&self);
}

impl EngineInAnim for Engine {
    fn compact_for_standby(&self) {
        if !Self::standby_compact_enabled() {
            return;
        }
        {
            let mut state = self.state.borrow_mut();
            if let Some(meshes) = &state.mesh_collision {
                meshes.shed_decoded();
            }
            state.dom.compact_for_standby();
        }
        crate::members::meshes::compact_for_standby(self);
        self.modules.borrow_mut().compact_for_standby();
        crate::members::lua::modules::clear_standby_caches();
    }
}

/// The body of [`Engine::compact_for_standby`]: the linker binds the method to it
#[doc(hidden)]
#[unsafe(export_name = "r_engine_door_Engine_compact_for_standby")]
pub static ENGINE_COMPACT_FOR_STANDBY: crate::in_engine::EngineCompactForStandby = <Engine as EngineInAnim>::compact_for_standby;
