//! A live R15 exposes its new sizes, attachment positions and HipHeight before the
//! scale write returns. The avatar builder owns the saved dimensions and geometry.
use std::rc::Rc;
use mlua::prelude::*;
use crate::{Engine, InstanceId, State};

#[derive(Default)]
pub(in crate::world) struct Changes {
    pending: Vec<InstanceId>,
    slots: Vec<Option<(InstanceId, bool)>>,
    /// Model:ScaleTo writes the scale values of a body it sizes itself: they ask for no resize ([`write_sized`])
    sized: bool,
}

impl Changes {
    fn add(&mut self, humanoid: InstanceId, initial: bool) {
        if self.sized { return; }
        let i = humanoid.index as usize;
        if self.slots.len() <= i { self.slots.resize(i + 1, None); }
        if let Some((id, first)) = &mut self.slots[i] && *id == humanoid {
            *first &= initial;
            return;
        }
        self.slots[i] = Some((humanoid, initial));
        self.pending.push(humanoid);
    }

    fn next(&mut self) -> Option<(InstanceId, bool)> {
        while let Some(h) = self.pending.pop() {
            let slot = &mut self.slots[h.index as usize];
            if slot.is_some_and(|(id, _)| id == h) { return slot.take(); }
        }
        None
    }
}

/// The Humanoid's scale values a write of which resizes a live R15 (Roblox's reference, Humanoid.AutomaticScalingEnabled: "Changing the
/// value of any of these causes the character's body parts and accessories to change size, but only if AutomaticScalingEnabled is true")
const SCALES: [&[u8]; 6] = [b"BodyHeightScale", b"BodyWidthScale", b"BodyDepthScale", b"HeadScale", b"BodyTypeScale", b"BodyProportionScale"];

fn scaled(state: &State, h: InstanceId) -> bool {
    SCALES.iter().any(|name| state.dom.find_child(h, name).is_some())
}

/// Writes a scale value with its Changed and without the resize a script's write asks for. One asked for before stays.
pub(in crate::world) fn write_sized(engine: &Engine, value: InstanceId, scale: f64) {
    let Some(name) = engine.reflection.name_id("Value") else { return };
    engine.state.borrow_mut().humanoids.scales.sized = true;
    crate::lua::instance::set_property(engine, value, name, crate::Value::Number(scale));
    engine.state.borrow_mut().humanoids.scales.sized = false;
}

pub(super) fn placed(state: &mut State, h: InstanceId) {
    if scaled(state, h) { state.humanoids.scales.add(h, true); }
}

pub(super) fn install(engine: &Rc<Engine>) {
    let reflection = &engine.reflection;
    let (Some(humanoid), Some(number), Some(value), Some(name), Some(enabled), Some(rig_type)) = (
        reflection.class_id("Humanoid"), reflection.class_id("NumberValue"), reflection.name_id("Value"),
        reflection.name_id("Name"), reflection.name_id("AutomaticScalingEnabled"), reflection.name_id("RigType"),
    ) else { return };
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
            apply(lua, engine)?;
            Ok(())
        }));
    }
}

pub(in crate::world) fn apply(lua: &Lua, engine: &Engine) -> LuaResult<()> {
    loop {
        let item = engine.state.borrow_mut().humanoids.scales.next();
        let Some((h, initial)) = item else { return Ok(()) };
        let in_world = {
            let state = engine.state.borrow();
            state.dom.get(h).is_some() && state.dom.is_descendant_of(h, engine.world().workspace)
        };
        if in_world { crate::lua::stubs::resize_humanoid(lua, engine, h, initial)?; }
    }
}
