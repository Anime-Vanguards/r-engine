//! BasePart:BindToCollisionSummaries, as Roblox's reference states it
//! (https://create.roblox.com/docs/reference/engine/classes/BasePart): "Once per frame, after the simulation has stepped",
//! each subscribed part's callbacks receive "an array of summaries describing every contact patch this part was involved in
//! during that frame", one per patch per substep. Recording runs only while a part is subscribed, and reads the contacts the
//! standard solver steps; it changes nothing the solver does.
use glam::Vec3;
use mlua::prelude::*;
use crate::{Engine, InstanceId, State, dom::flags, signal::SignalId, value::Value};

#[doc(hidden)]
pub use r_engine_kinds::world::physics::summaries::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::world::physics::summaries::in_engine;
#[doc(hidden)]
pub use in_kinds::patch_area;
pub(crate) use in_engine::Summaries;

/// The subscription signal of `part`, made with the first BindToCollisionSummaries (services.luau connects the callback to it). The
/// part keeps it among its own signals, under the method's name, so Destroy disconnects its connections at once and the part's
/// collection frees it, as with any event of the part ("Destroying the part disconnects its subscriptions").
#[doc(hidden)]
pub fn signal(engine: &Engine, part: InstanceId) -> SignalId {
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let name = engine.reflection.name_id("BindToCollisionSummaries").expect("BasePart:BindToCollisionSummaries in the API dump");
    let signal = crate::instance::event_signal(state, &engine.reflection, part, name);
    // (no simulation, no contacts: the connection never fires)
    if let Some(scene) = state.physics.as_mut() { scene.summaries.signals.insert(part, signal); }
    signal
}

/// After the simulation has stepped: each subscribed part involved in a contact this frame gets its array, once. Forgets the parts
/// destroyed since and those whose connections are all disconnected, so recording stops with the last one. Returns whether it
/// fired anything.
#[doc(hidden)]
pub fn deliver(lua: &Lua, engine: &Engine) -> LuaResult<bool> {
    let (found, fired) = {
        let mut state = engine.state.borrow_mut();
        let state = &mut *state;
        let Some(scene) = state.physics.as_mut() else { return Ok(false) };
        if !scene.summaries.recording() { return Ok(false); }
        let summaries = &mut scene.summaries;
        let (dom, signals) = (&state.dom, &state.signals);
        summaries.signals.retain(|&part, &mut signal| dom.get(part).is_some_and(|node| !node.has(flags::DESTROYED)) && signals.has_handlers(signal));
        if summaries.found.is_empty() { return Ok(false); }
        let found = std::mem::take(&mut summaries.found);
        let mut fired: Vec<(InstanceId, SignalId)> = Vec::new();
        for summary in &found {
            if let Some(&signal) = summaries.signals.get(&summary.part0) && !fired.iter().any(|(part, _)| *part == summary.part0) {
                fired.push((summary.part0, signal));
            }
        }
        (found, fired)
    };
    let vector = |v: Vec3| LuaValue::Vector(mlua::Vector::new(v.x, v.y, v.z));
    let mut arrays = Vec::with_capacity(fired.len());
    for &(part, signal) in &fired {
        let array = lua.create_table()?;
        for summary in found.iter().filter(|summary| summary.part0 == part) {
            let entry = lua.create_table_with_capacity(0, 7)?;
            entry.raw_set("Time", summary.time)?;
            entry.raw_set("Part0", crate::lua::convert::to_lua(lua, engine, &Value::Instance(summary.part0))?)?;
            entry.raw_set("Part1", crate::lua::convert::to_lua(lua, engine, &Value::Instance(summary.part1))?)?;
            entry.raw_set("Point", vector(summary.point))?;
            entry.raw_set("Normal", vector(summary.normal))?;
            entry.raw_set("RelativeVelocity", vector(summary.relative_velocity))?;
            entry.raw_set("Area", summary.area as f64)?;
            array.raw_push(entry)?;
        }
        arrays.push((signal, array));
    }
    let mut state = engine.state.borrow_mut();
    let state: &mut State = &mut state;
    for (signal, array) in arrays {
        crate::instance::fire(state, signal, vec![Value::Lua(Box::new(LuaValue::Table(array)))]);
    }
    // (the array's storage is kept for the next frame's patches)
    if let Some(scene) = state.physics.as_mut() && scene.summaries.found.is_empty() {
        let mut found = found;
        found.clear();
        scene.summaries.found = found;
    }
    Ok(!fired.is_empty())
}
