//! What the crate `anim` has of `world::camera_moves`, which itself is in `world`

use super::*;
use glam::Affine3A;
use std::rc::Rc;

/// Camera's deprecated CoordinateFrame and focus read and write CFrame and Focus; a CFrame change fires CoordinateFrame's
/// Changed after CFrame's, a Focus change none for focus (measured: PanUnits fires "CFrame, CoordinateFrame",
/// ZoomToExtents "CFrame, CoordinateFrame, Focus"). Called once the camera's behaviours are in (derived::add_view takes them).
#[doc(hidden)]
pub fn install_aliases(engine: &Rc<Engine>) {
    for (alias, source, events) in [("CoordinateFrame", "CFrame", crate::derived::ViewEvents::After), ("focus", "Focus", crate::derived::ViewEvents::None)] {
        let Some(target) = engine.reflection.name_id(source) else { continue };
        let read: crate::derived::ReadFn = Rc::new(|value| value.cloned().unwrap_or_else(|| frame::cframe_value(&Affine3A::IDENTITY)));
        // (CoordinateFrame refuses what CFrame refuses: camera.rs takes; focus takes anything, as Focus does)
        let refusing = source == "CFrame";
        let write: crate::derived::WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
            if !refusing || camera::takes(&value) {
                core::raw_set(state, reflection, hooks, id, target, value);
            }
        });
        crate::derived::add_view(engine, "Camera", alias, source, events, read, write);
    }
}
