//! A live R15 exposes its new sizes, attachment positions and HipHeight before the
//! scale write returns. The avatar builder owns the saved dimensions and geometry.
use std::rc::Rc;
use mlua::prelude::*;
use crate::{Engine, InstanceId, State};

#[doc(hidden)]
pub use r_engine_kinds::world::physics::humanoid::scale::in_kinds;
#[doc(hidden)]
pub use r_engine_services::world::physics::humanoid::scale::in_services;
use in_services::{SCALES, scaled};

/// Writes a scale value with its Changed and without the resize a script's write asks for. One asked for before stays.
pub(in crate::world) fn write_sized(engine: &Engine, value: InstanceId, scale: f64) {
    let Some(name) = engine.reflection.name_id("Value") else { return };
    engine.state.borrow_mut().humanoids.scales.sized = true;
    crate::lua::instance::set_property(engine, value, name, crate::Value::Number(scale));
    engine.state.borrow_mut().humanoids.scales.sized = false;
}

/// Humanoid `h` came into the Workspace's own world (not a WorldModel's), itself or with what holds it. Studio resizes a rig that has
/// scales inside that write: the parts from their originals, and each joint held by its Part1 takes C0 and C1 from its rig attachments,
/// so offsets a script wrote before are gone and those it writes after stay (Studio 0.751, client and server:
/// tools/parity/probes/rig_entry_offsets.luau). A rig that arrives from a loopback client's server comes as it is there.
pub(in crate::world) fn entered(state: &mut State, h: InstanceId) {
    if !state.collection.tools.receiving() && scaled(state, h) {
        state.humanoids.scales.add(h, true);
        state.humanoids.scales.entered = true;
    }
}

pub(super) fn install(engine: &Rc<Engine>) {
    let reflection = &engine.reflection;
    let (Some(humanoid), Some(number), Some(value), Some(name), Some(enabled), Some(rig_type)) = (
        reflection.class_id("Humanoid"), reflection.class_id("NumberValue"), reflection.name_id("Value"),
        reflection.name_id("Name"), reflection.name_id("AutomaticScalingEnabled"), reflection.name_id("RigType"),
    ) else { return };
    {
        let humanoids = &mut engine.state.borrow_mut().humanoids;
        humanoids.scales.number = Some(number);
        humanoids.resize = Some(resize);
    }
    let mut hooks = engine.hooks.borrow_mut();
    // Only scale settings, Name and Value can queue a resize.
    hooks.add_non_motion_hook(&[value, name, enabled, rig_type], Box::new(move |state, id, prop| {
        let Some(obj) = state.dom.get(id) else { return };
        if obj.class == humanoid && (prop == enabled || prop == rig_type) && scaled(state, id) {
            state.humanoids.scales.add(id, false);
        } else if obj.class == number && (prop == value || prop == name) && let Some(h) = obj.parent
            && state.dom.at(h).class == humanoid && SCALES.iter().any(|name| state.dom.find_child(h, name) == Some(id)) {
            state.humanoids.scales.add(h, false);
        }
    }));
    hooks.hierarchy_changed.push(Box::new(move |state, id, old, new| {
        if !state.dom.get(id).is_some_and(|o| o.class == number && SCALES.contains(&o.name.as_bytes())) { return; }
        for h in [old, new].into_iter().flatten() {
            if state.dom.get(h).is_some_and(|o| o.class == humanoid) && scaled(state, h) {
                state.humanoids.scales.add(h, false);
            }
        }
    }));
    drop(hooks);

    // Let the usual setters perform validation, storage and change notification.
    // A class setter also covers compiled Luau writes to Name, Parent and Value.
    let Some(parent) = reflection.name_id("Parent") else { return };
    let mut behaviors = engine.behaviors.borrow_mut();
    for (class, prop) in [(number, value), (number, name), (number, parent), (humanoid, enabled), (humanoid, rig_type)] {
        let Some(info) = reflection.class_property(class, prop).cloned() else { continue };
        let previous = behaviors.find_setter(reflection, class, prop).cloned();
        behaviors.add_setter(class, prop, Rc::new(move |lua, engine, id, value| {
            if let Some(set) = &previous {
                set(lua, engine, id, value)?;
            } else {
                let value = crate::lua::convert::coerce(lua, engine, &info, &value)?;
                crate::lua::instance::set_property(engine, id, prop, value);
            }
            apply(lua, engine);
            Ok(())
        }));
    }
}

/// [`apply`] from where no Lua is at hand (`Humanoids::resize`)
fn resize(engine: &Engine) {
    if let Some(lua) = crate::lua::raw::engine_lua(engine) { apply(&lua, engine); }
}

/// Resizes the rigs asked for, each on its own: one that cannot be sized is reported and leaves the others theirs. A handler that asks
/// for another resize of a rig while one is under way (SignalBehavior Immediate) gets it at once, and the first then goes on with the
/// scales it read, C0 and C1 last, as Studio's does: the body ends with the sizes of both.
pub(in crate::world) fn apply(lua: &Lua, engine: &Engine) {
    loop {
        let item = engine.state.borrow_mut().humanoids.scales.next();
        let Some((h, initial)) = item else { return };
        let in_world = {
            let state = engine.state.borrow();
            state.dom.get(h).is_some() && crate::world::humanoid::in_its_world(engine, &state, h)
        };
        if !in_world { continue; }
        let _entering = initial.then(|| Entering::new(engine, h));
        if let Err(error) = crate::lua::stubs::resize_humanoid(lua, engine, h, initial) {
            engine.warn(format!("resizing a character: {error}"));
        }
    }
}

/// A rig is being resized as it comes into the Workspace (`Changes::entering`) until this drops, a panic's unwinding included.
struct Entering<'a>(&'a Engine);

impl<'a> Entering<'a> {
    fn new(engine: &'a Engine, h: InstanceId) -> Self {
        engine.state.borrow_mut().humanoids.scales.entering.push(h);
        Entering(engine)
    }
}

impl Drop for Entering<'_> {
    fn drop(&mut self) {
        // (a panic may unwind through here with the state borrowed)
        if let Ok(mut state) = self.0.state.try_borrow_mut() {
            state.humanoids.scales.entering.pop();
        }
    }
}
