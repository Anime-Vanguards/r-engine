//! What the crate `motion` has of `world::physics::movers`, which itself is in `engine`

use super::*;
use crate::in_engine::Engine;
use std::rc::Rc;

/// These properties keep the same values and views even without a running simulation.
#[doc(hidden)]
pub fn install_properties(engine: &Rc<Engine>) {
    install_orientation(engine);
    install_tangents(engine);
}

pub(crate) fn install(engine: &Rc<Engine>) {
    let Some(movers) = registry::install(engine) else { return };
    install_reads(engine, &movers);
    if let Some(owner) = engine.reflection.class_id("RocketPropulsion") {
        let mut behaviors = engine.behaviors.borrow_mut();
        for (name, on) in [("Fire", true), ("fire", true), ("Abort", false)] {
            if let Some(method) = engine.reflection.name_id(name) {
                let movers = movers.clone();
                behaviors.add_method(owner, method, crate::services::method(move |_, engine, id, _| {
                    movers.borrow_mut().fire(&mut engine.state.borrow_mut(), id, on);
                    Ok(crate::lua::none())
                }));
            }
        }
    }
    rows::register(engine, movers);
}

fn install_reads(engine: &Engine, movers: &Movers) {
    use crate::{lua, services::{getter, method}, world::frame};
    let mut behaviors = engine.behaviors.borrow_mut();
    let r = &engine.reflection;
    for &(class, kind) in &Kind::CLASSES {
        let Some(owner) = r.class_id(class) else { continue };
        if kind.modern() {
            if let Some(name) = r.name_id("Active") {
                let movers = movers.clone();
                behaviors.add_getter(owner, name, getter(move |_, engine, id| {
                    let active = movers.borrow().layout.active(&mut engine.state.borrow_mut(), id, kind);
                    Ok(crate::luau::Value::Boolean(active))
                }));
            }
            // Studio 0.747 joint-membership, both body identifiers, ordinary game-script identity.
            for member in ["GetDebugAppliedForce", "GetDebugAppliedTorque"] {
                if let Some(name) = r.name_id(member) {
                    behaviors.add_method(owner, name, method(|lua, engine, _, args| {
                        crate::world::camera_moves::int_argument(lua, engine, args, 1)?;
                        lua::raise("Querying applied forces is not currently supported.")
                    }));
                }
            }
        }
        if matches!(kind, Kind::BodyVelocity | Kind::BodyPosition)
            && let (Some(name), Some(alias)) = (r.name_id("GetLastForce"), r.name_id("lastForce"))
        {
            // Studio 0.747 legacy-movers returned zero even on the force-limited, accelerating body.
            behaviors.add_method_and_alias(owner, name, alias, method(|lua, engine, _, _| {
                Ok(crate::lua::values([lua::convert::to_lua(lua, engine, &frame::vector_value(glam::Vec3::ZERO))?]))
            }));
        }
    }
}

/// A LinearVelocity's two tangent axes: a write of the first turns the second square to it (frame::with_tangent)
fn install_tangents(engine: &Rc<Engine>) {
    use crate::{instance, lua, world::frame};
    let r = &engine.reflection;
    let (Some(class), Some(first), Some(second)) = (r.class_id("LinearVelocity"), r.name_id("PrimaryTangentAxis"), r.name_id("SecondaryTangentAxis")) else { return };
    for name in [first, second] {
        engine.behaviors.borrow_mut().add_setter(class, name, Rc::new(move |lua_state, engine, id, value| {
            let r = &engine.reflection;
            let property = r.class_property(class, name).expect("a tangent axis");
            let Some(written) = frame::vector_of(&lua::convert::coerce(lua_state, engine, property, &value)?) else { return Ok(()) };
            let mut state = engine.state.borrow_mut();
            let hooks = engine.hooks.borrow();
            let held = [(first, glam::Vec3::X), (second, glam::Vec3::Y)].map(|(name, unset)| state.dom.raw_get(id, name).and_then(frame::vector_of).unwrap_or(unset));
            let next = if name == first { frame::with_tangent(held, written) } else { frame::with_second_tangent(held, written) };
            for (name, value) in [first, second].into_iter().zip(next) {
                instance::raw_set(&mut state, r, &hooks, id, name, frame::vector_value(value));
            }
            Ok(())
        }));
    }
}

fn install_orientation(engine: &Rc<Engine>) {
    use crate::{instance, lua, world, Value};
    let r = &engine.reflection;
    let (Some(class), Some(primary), Some(align), Some(parallel), Some(all)) = (r.class_id("AlignOrientation"),
        r.name_id("PrimaryAxisOnly"), r.name_id("AlignType"), r.enum_item("AlignType", "Parallel"), r.enum_item("AlignType", "AllAxes")) else { return };
    // In both 0.747 movers/look-at-goal captures the latest write set the translation for both getters.
    world::cframe_view(engine, "AlignOrientation", "LookAtPosition", world::read_position, world::write_position, false);
    world::cframe_view(engine, "AlignOrientation", "PrimaryAxis", world::read_axis, world::write_primary_axis, false);
    world::cframe_view(engine, "AlignOrientation", "SecondaryAxis", world::read_secondary_axis, world::write_goal_secondary_axis, false);
    let mut behaviors = engine.behaviors.borrow_mut();
    behaviors.add_setter(class, primary, Rc::new(move |_, engine, id, value| {
        let mut state = engine.state.borrow_mut();
        let hooks = engine.hooks.borrow();
        let only = !matches!(value, crate::luau::Value::Nil | crate::luau::Value::Boolean(false));
        instance::raw_set(&mut state, &engine.reflection, &hooks, id, primary, Value::Bool(only));
        instance::raw_set(&mut state, &engine.reflection, &hooks, id, align, Value::EnumItem(if only { parallel } else { all }));
        Ok(())
    }));
    behaviors.add_setter(class, align, Rc::new(move |lua_state, engine, id, value| {
        let r = &engine.reflection;
        let property = r.class_property(class, align).expect("AlignType property");
        let value = lua::convert::coerce(lua_state, engine, property, &value)?;
        let mut state = engine.state.borrow_mut();
        let hooks = engine.hooks.borrow();
        instance::raw_set(&mut state, r, &hooks, id, align, value);
        instance::raw_set(&mut state, r, &hooks, id, primary, Value::Bool(false));
        Ok(())
    }));
}
