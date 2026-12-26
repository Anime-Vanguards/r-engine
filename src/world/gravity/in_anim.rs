//! What the crate `anim` has of `world::gravity`, which itself is in `motion`

use super::*;
use glam::Mat3;
use glam::Vec3;
use mlua::prelude::*;
use std::rc::Rc;

/// The motion of `id`'s assembly at `point` as GetVelocityAtPosition reads it: its velocity there (its root's velocity, the root's
/// Velocity, and its spin across the point's offset from the root, as a client keeps an assembly's motion) and its spin.
#[doc(hidden)]
pub fn motion_at(lua: &Lua, engine: &Rc<Engine>, setup: &Setup, id: InstanceId, point: Vec3) -> Result<(Vec3, Vec3), crate::lua::Flow> {
    let read = |text: &str, id: InstanceId| -> Result<Vec3, crate::lua::Flow> {
        let Some(property) = engine.reflection.name_id(text) else { return Ok(Vec3::ZERO) };
        let class = engine.state.borrow().dom.at(id).class;
        let getter = engine.behaviors.borrow().find_getter(&engine.reflection, class, property).cloned();
        // (a getter's answer, else the stored value scripts read)
        Ok(match getter {
            Some(getter) => super::super::vector_arg(&getter(lua, engine, id)?).unwrap_or(Vec3::ZERO),
            None => engine.state.borrow().dom.raw_get(id, property).and_then(frame::vector_of).unwrap_or(Vec3::ZERO),
        })
    };
    let root = joints::root_part(&mut engine.state.borrow_mut(), &engine.reflection, id).unwrap_or(id);
    let (velocity, spin) = (read("Velocity", root)?, read("AssemblyAngularVelocity", root)?);
    let pose = frame::affine_of(engine.state.borrow().dom.raw_get(root, setup.cframe));
    let offset = point - Vec3::from(pose.translation);
    // Both Studio 0.747 events/point-velocity takes round the displacement through
    // the root's axes. At (310, 60, 40) the common point reads X = 0.312244773.
    let offset = if engine.options.physics {
        let axes = Mat3::from(pose.matrix3);
        axes * (axes.transpose() * offset)
    } else { offset };
    Ok((velocity + spin.cross(offset), spin))
}

/// Where `part`'s assembly's centre of mass is (AssemblyCenterOfMass), for Animator:ApplyJointVelocities (animation/mod.rs
/// apply_joint_velocity); None before the world is installed.
#[doc(hidden)]
pub fn assembly_centre(engine: &Engine, part: InstanceId) -> Option<Vec3> {
    let setup = engine.state.borrow().gravity.setup.clone()?;
    let mut state = engine.state.borrow_mut();
    Some(joints::assembly_body(&mut state, &engine.reflection, part, true, |state, part| part_point(state, &setup, part)).1)
}

/// `part`'s assembly's motion at `point` ([`motion_at`]: the velocity there and the spin), for Animator:ApplyJointVelocities.
#[doc(hidden)]
pub fn assembly_motion_at(lua: &Lua, engine: &Rc<Engine>, part: InstanceId, point: Vec3) -> Result<(Vec3, Vec3), crate::lua::Flow> {
    let Some(setup) = engine.state.borrow().gravity.setup.clone() else { return Ok((Vec3::ZERO, Vec3::ZERO)) };
    motion_at(lua, engine, &setup, part, point)
}
