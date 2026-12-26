//! A live R15 exposes its new sizes, attachment positions and HipHeight before the
//! scale write returns. The avatar builder owns the saved dimensions and geometry.
use std::rc::Rc;
use mlua::prelude::*;
use crate::{instance as core, Engine, InstanceId, K, NameId, Reflection, State, Value};
use crate::world::humanoid::in_services::in_workspace;

#[doc(hidden)]
pub use r_engine_kinds::world::physics::humanoid::scale::in_kinds;
#[doc(hidden)]
pub use r_engine_services::world::physics::humanoid::scale::in_services;
use in_kinds::Join;
use in_services::{SCALES, newest, place_of, scaled};

/// The least height, width, depth and head scale. Studio writes it over a lower value (NaN isn't one) of every Humanoid that comes into the
/// Workspace, and from then on, in it or not, of a Model's R15, scaling off or not, as the value is written or comes to it; a client
/// leaves what it writes to a rig its server made (Studio 0.751: tools/parity/probes/live_body_scale_ends.luau, "out of its range").
const LEAST: f64 = 0.01_f32 as f64;

/// Whether a scale of Humanoid `h` is held at [`LEAST`] as it is written
fn holds(engine: &Engine, state: &State, h: InstanceId) -> bool {
    use crate::world::humanoid;
    humanoid::came(engine, state, h)
        && humanoid::has_r15(state, h)
        && state.dom.at(h).parent.is_some_and(|model| engine.reflection.is_a(state.dom.at(model).class, "Model"))
        && !crate::loopback::is_copy(engine, h)
}

/// Writes `value` to `scale`, a NumberValue, if it is one its Humanoid holds higher: the value is [`LEAST`] then, with that one's
/// Changed before its own, as Studio's. Returns whether it did.
#[inline]
pub(crate) fn write_held(engine: &Engine, scale: InstanceId, value: f64) -> bool {
    value < LEAST && write_low(engine, scale, value)
}

fn write_low(engine: &Engine, scale: InstanceId, value: f64) -> bool {
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let name = K::Value as NameId;
    let held = Some(state.dom.at(scale).class) == state.humanoids.scales.number
        && state.dom.at(scale).parent.is_some_and(|h| {
            Some(state.dom.at(h).class) == state.humanoids.class
                && SCALES[..4].iter().any(|name| state.dom.find_child(h, name) == Some(scale))
                && holds(engine, state, h)
        });
    if held {
        state.dom.exchange(scale, name, Value::Number(value));
        core::raw_set(state, &engine.reflection, &hooks, scale, name, Value::Number(LEAST));
        state.dom.exchange(scale, name, Value::Number(value));
        core::fire_computed_changed(state, &engine.reflection, scale, name);
        state.dom.exchange(scale, name, Value::Number(LEAST));
    }
    held
}

/// Raises the scales of Humanoid `h` that are under [`LEAST`] to it: the resize under way goes by them.
fn hold(engine: &Engine, h: InstanceId) {
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let (Some(number), name) = (state.humanoids.scales.number, K::Value as NameId) else { return };
    let outer = std::mem::replace(&mut state.humanoids.scales.sized, true);
    for scale in SCALES[..4].iter().filter_map(|name| state.dom.find_child(h, name)).collect::<Vec<_>>() {
        if state.dom.at(scale).class == number && state.dom.number(scale, name).is_some_and(|value| value < LEAST) {
            core::raw_set(state, &engine.reflection, &hooks, scale, name, Value::Number(LEAST));
        }
    }
    state.humanoids.scales.sized = outer;
}

/// Writes a scale value with its Changed and without the resize a script's write asks for. One asked for before stays.
pub(in crate::world) fn write_sized(engine: &Engine, value: InstanceId, scale: f64) {
    engine.state.borrow_mut().humanoids.scales.sized = true;
    if !write_held(engine, value, scale) {
        crate::lua::instance::set_property(engine, value, K::Value as NameId, Value::Number(scale));
    }
    engine.state.borrow_mut().humanoids.scales.sized = false;
}

/// A scale of Humanoid `h` changed, came or went, or its AutomaticScalingEnabled was turned on: it is resized, and the accessories its
/// character holds unjoined are joined. Out of the Workspace a change asks for no joints: one a character got as it was built joins
/// nothing after it is placed (humanoid_accessory_welds.luau). Nor does Model:ScaleTo's (not measured).
fn change(state: &mut State, h: InstanceId, join: Join) {
    let placed = state.collection.departures.workspace().is_some_and(|workspace| state.dom.is_descendant_of(h, workspace));
    state.humanoids.scales.add(h, false, if placed { join } else { Join::None });
}

/// Humanoid `h` came into the Workspace's own world (not a WorldModel's), itself or with what holds it. Studio resizes a rig that has
/// scales inside that write: the parts from their originals, and each joint held by its Part1 takes C0 and C1 from its rig attachments,
/// so offsets a script wrote before are gone and those it writes after stay (Studio 0.751, client and server:
/// tools/parity/probes/rig_entry_offsets.luau). A rig that arrives from a loopback client's server comes as it is there.
pub(in crate::world) fn entered(state: &mut State, h: InstanceId) {
    if !state.collection.tools.receiving() && scaled(state, h) {
        state.humanoids.scales.add(h, true, Join::None);
    }
}

/// The values Humanoid `h`'s body listens to ([`newest`]); none before its first time in the Workspace, when nothing sizes it. One that
/// is there without its entry seen (a level of a lazily made plan) listens from the first change on.
fn heard<'a>(state: &'a mut State, reflection: &Reflection, h: InstanceId) -> Option<&'a mut [Option<InstanceId>; 6]> {
    if !state.humanoids.kept.get(&h).is_some_and(|kept| kept.came) {
        if !state.humanoids.names.as_ref().is_some_and(|names| in_workspace(state, reflection, names, h)) { return None; }
        let now = newest(state, h);
        let kept = state.humanoids.kept.entry(h).or_default();
        (kept.came, kept.heard) = (true, now);
    }
    state.humanoids.kept.get_mut(&h).map(|kept| &mut kept.heard)
}

pub(in crate::world) fn install(engine: &Rc<Engine>) {
    let reflection = &engine.reflection;
    let (Some(humanoid), Some(number), Some(value), Some(name), Some(enabled)) = (
        reflection.class_id("Humanoid"), reflection.class_id("NumberValue"), reflection.name_id("Value"),
        reflection.name_id("Name"), reflection.name_id("AutomaticScalingEnabled"),
    ) else { return };
    {
        let humanoids = &mut engine.state.borrow_mut().humanoids;
        humanoids.scales.number = Some(number);
        humanoids.resize = Some(resize);
    }
    let mut hooks = engine.hooks.borrow_mut();
    // (a value that takes a scale's name resizes the body, one that gives it up and a write of RigType do not:
    // tools/parity/probes/live_body_scales.luau)
    let known = reflection.clone();
    hooks.add_non_motion_hook(&[value, name, enabled], Box::new(move |state, id, prop| {
        let Some(obj) = state.dom.get(id) else { return };
        if obj.class == humanoid && prop == enabled && scaled(state, id) {
            change(state, id, Join::Enabled);
        } else if obj.class == number && (prop == value || prop == name) && let Some(h) = obj.parent && state.dom.at(h).class == humanoid {
            let named = place_of(obj.name.as_bytes()).filter(|_| prop == name);
            let Some(heard) = heard(state, &known, h) else { return };
            if let Some(at) = named { heard[at] = Some(id); }
            // (one written keeps the body listening when it gave its name up, but sizes one that holds no scale any more no longer)
            if named.is_some() || prop == value && heard.contains(&Some(id)) && scaled(state, h) { change(state, h, Join::Scale); }
        }
    }));
    let known = reflection.clone();
    hooks.hierarchy_changed.push(Box::new(move |state, id, old, new| {
        let Some(at) = state.dom.get(id).filter(|o| o.class == number).and_then(|o| place_of(o.name.as_bytes())) else { return };
        for (h, came) in [(old, false), (new, true)] {
            let Some(h) = h.filter(|&h| state.dom.get(h).is_some_and(|o| o.class == humanoid && !o.has(crate::dom::flags::DESTROYED))) else { continue };
            let first = !state.humanoids.kept.get(&h).is_some_and(|kept| kept.came);
            let Some(heard) = heard(state, &known, h) else { continue };
            // (one that loses its last scale goes back to the size it had)
            let had = std::mem::replace(&mut heard[at], came.then_some(id));
            if came || first || had.is_some() { change(state, h, Join::Scale); }
        }
    }));
}

/// [`apply`] from where no Lua is at hand (`Humanoids::resize`)
fn resize(engine: &Engine) {
    if let Some(lua) = crate::lua::raw::engine_lua(engine) { apply(&lua, engine); }
}

/// Resizes the rigs asked for, each on its own: one that cannot be sized is reported and leaves the others theirs. A handler that asks
/// for another resize of a rig while one is under way (SignalBehavior Immediate) gets it at once, and the first then goes on with the
/// scales it read, C0 and C1 last, as Studio's does: the body ends with the sizes of both. The accessories a rig holds unjoined are joined
/// as its own resize ends, those of one that came in too (a handler can have added them: loopback/rig_resize_accessories.luau).
pub(in crate::world) fn apply(lua: &Lua, engine: &Engine) {
    loop {
        let item = engine.state.borrow_mut().humanoids.scales.next();
        let Some((h, asked)) = item else { break };
        // (asked before its Size handlers run: what they do to its scales changes nothing for its accessories)
        let brought = if asked.resize == Some(true) { crate::services::accessories::brought(&engine.state.borrow(), h) } else { None };
        if let Some(initial) = asked.resize { size(lua, engine, h, initial); }
        let placed = {
            let state = engine.state.borrow();
            state.dom.get(h).is_some() && state.dom.is_descendant_of(h, engine.world().workspace)
        };
        if placed && (asked.join != Join::None || brought.is_some()) {
            crate::services::accessories::scaled(engine, h, brought, asked.join == Join::Enabled);
        }
    }
}

/// Resizes one rig ([`apply`]), `initial` as one that came into the Workspace
fn size(lua: &Lua, engine: &Engine, h: InstanceId, initial: bool) {
    let sizes = {
        let state = engine.state.borrow();
        state.dom.get(h).is_some() && crate::world::humanoid::came(engine, &state, h)
    };
    // (a client leaves a rig its server made at the server's sizes, whichever side writes the scale)
    if !sizes || (!initial && crate::loopback::is_copy(engine, h)) { return; }
    if initial || holds(engine, &engine.state.borrow(), h) {
        hold(engine, h);
    }
    if initial { engine.state.borrow_mut().humanoids.scales.entering.push(h); }
    if let Err(error) = crate::lua::stubs::resize_humanoid(lua, engine, h, initial) {
        engine.warn(format!("resizing a character: {error}"));
    }
    if initial { engine.state.borrow_mut().humanoids.scales.entering.pop(); }
}
