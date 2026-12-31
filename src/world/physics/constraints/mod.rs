#[doc(hidden)]
pub mod animation {
    pub use r_engine_engine::world::physics::constraints::animation::*;
}
#[doc(hidden)]
pub mod articulated {
    pub use r_engine_engine::world::physics::constraints::articulated::*;
    pub use r_engine_engine::scene::world::physics::constraints::articulated::in_world;
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::scene::world::physics::constraints::articulated::in_world::install;
    #[allow(unused_imports)]
    pub(crate) use r_engine_solver::world::physics::constraints::articulated::in_solver::{CLASSES, Kind, pose};
}
#[doc(hidden)]
pub use r_engine_engine::world::physics::constraints::ball_socket;
#[doc(hidden)]
pub mod cylindrical {
    pub use r_engine_engine::world::physics::constraints::cylindrical::*;
    #[allow(unused_imports)]
    pub(crate) use r_engine_solver::world::physics::constraints::cylindrical::in_solver::inclination;
}
#[doc(hidden)]
pub mod distance {
    pub use r_engine_engine::world::physics::constraints::distance::*;
    pub use r_engine_engine::scene::world::physics::constraints::distance::in_world;
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::scene::world::physics::constraints::distance::in_world::reel;
}
#[doc(hidden)]
pub mod drive {
    pub use r_engine_engine::world::physics::constraints::drive::*;
    #[allow(unused_imports)]
    pub(crate) use r_engine_solver::world::physics::constraints::drive::in_solver::Drive;
}
#[doc(hidden)]
pub mod geometry {
    pub use r_engine_engine::world::physics::constraints::geometry::*;
    #[allow(unused_imports)]
    pub(crate) use r_engine_solver::world::physics::constraints::geometry::in_solver::{Rows, Warm, angle, cross_axis, position};
}
#[doc(hidden)]
pub use r_engine_engine::world::physics::constraints::hinge;
#[doc(hidden)]
pub mod inputs {
    pub use r_engine_engine::world::physics::constraints::inputs::*;
}
#[doc(hidden)]
pub use r_engine_solver::world::physics::constraints::pivot_pairs;
#[doc(hidden)]
pub use r_engine_engine::world::physics::constraints::prismatic;
#[doc(hidden)]
pub mod torsion {
    pub use r_engine_engine::world::physics::constraints::torsion::*;
    #[allow(unused_imports)]
    pub(crate) use r_engine_solver::world::physics::constraints::torsion::in_solver::parting;
}
#[doc(hidden)]
pub use r_engine_engine::world::physics::constraints::universal;

use std::rc::Rc;
use crate::luau::Value as LuaValue;
use crate::bindings::{Engine, lua::convert, services::{getter, method}, value::Value, world};
use articulated::{CLASSES, Kind, pose};
use geometry::{angle, position};
use inputs::{Inputs, Keys};

#[doc(hidden)]
pub fn install(engine: &Rc<Engine>) {
    let keys = Rc::new(Keys::new(&engine.reflection));
    articulated::install(engine, keys.clone());
    distance::install(engine, keys.clone());
    let r = &engine.reflection;
    let mut behaviors = engine.behaviors.borrow_mut();
    // "The unit vector direction of the rotation axis in world coordinates", InclinationAngle degrees from Attachment0's X axis in
    // its XY plane (Roblox's reference).
    if let (Some(class), Some(name)) = (r.class_id("CylindricalConstraint"), r.name_id("WorldRotationAxis")) {
        let keys = keys.clone();
        behaviors.add_getter(class, name, getter(move |lua, engine, id| {
            let state = engine.state.borrow();
            let Some([base, _]) = keys.attachments(&state, id) else {
                let stored = state.dom.raw_get(id, name).cloned().unwrap_or(Value::Nil);
                drop(state);
                return Ok(convert::to_lua(lua, engine, &stored)?);
            };
            let tilt = Inputs { keys: &keys, state: &state, id }.number(keys.inclination);
            let axis = (pose(world::world_cframe(&state, engine, base)).rot * cylindrical::inclination(tilt)).x_axis.normalize_or_zero();
            drop(state);
            Ok(convert::to_lua(lua, engine, &Value::Vector3(rbx_dom_weak::types::Vector3::new(axis.x, axis.y, axis.z)))?)
        }));
    }
    for &(name, kind) in CLASSES {
        let Some(class) = r.class_id(name) else { continue };
        let coordinates: &[&str] = match kind {
            Kind::Hinge => &["CurrentAngle"],
            Kind::Slider => &["CurrentPosition"],
            Kind::Cylinder => &["CurrentAngle", "CurrentPosition"],
            Kind::Socket | Kind::Universal => &[],
            Kind::Rod | Kind::Rope => &["CurrentDistance"],
            Kind::Spring => &["CurrentLength"],
            Kind::Torsion => &["CurrentAngle"],
            Kind::Plane => &[],
            Kind::Animation => &[],
            Kind::Rotate => &[],
            Kind::DrivenRotate => &[],
        };
        for &coordinate in coordinates {
            let Some(name) = r.name_id(coordinate) else { continue };
            let keys = keys.clone();
            let linear = coordinate == "CurrentPosition";
            behaviors.add_getter(class, name, getter(move |_, engine, id| {
                let state = engine.state.borrow();
                // Studio 0.747 joint-coordinate-reads: unparenting preserves both
                // Attachment properties, but resets all four readbacks to zero.
                if crate::bindings::world::joints::world_root(&state, &engine.reflection, id).is_none() {
                    return Ok(LuaValue::Number(0.0));
                }
                let Some(ends) = keys.attachments(&state, id) else { return Ok(LuaValue::Number(0.0)) };
                let frames = ends.map(|a| pose(world::world_cframe(&state, engine, a)));
                let value = if linear { position(frames) } else if matches!(kind, Kind::Rod | Kind::Rope | Kind::Spring) {
                    frames[0].pos.distance(frames[1].pos)
                } else if kind == Kind::Torsion { torsion::parting(frames).to_degrees() } else {
                    let mut reference = frames[0].rot;
                    if kind == Kind::Cylinder {
                        let input = Inputs { keys: &keys, state: &state, id };
                        reference *= cylindrical::inclination(input.number(keys.inclination));
                    }
                    angle(reference, frames[1].rot).to_degrees()
                };
                Ok(LuaValue::Number(f64::from(value)))
            }));
        }
        // Studio 0.747, joint-membership and driven-joints: both body IDs return
        // this error for both calls, including a running, torque-limited motor.
        if matches!(kind, Kind::Rod | Kind::Rope | Kind::Spring | Kind::Torsion | Kind::Plane) { continue; }
        for text in ["GetDebugAppliedForce", "GetDebugAppliedTorque"] {
            if let Some(name) = r.name_id(text) {
                behaviors.add_method(class, name, method(|lua, engine, _, args| {
                    crate::world::camera_moves::int_argument(lua, engine, args, 1)?;
                    crate::bindings::lua::raise("Querying applied forces is not currently supported.")
                }));
            }
        }
    }
}
