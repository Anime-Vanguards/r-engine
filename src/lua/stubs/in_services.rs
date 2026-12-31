//! The `lua::stubs` operations compiled in `r-engine-engine`.

use super::*;
use crate::dispatch::dom::in_base::InstanceId;
use crate::luau::prelude::*;
use super::super::raw;

/// A clone copied instances the engine's Luau keeps something of (R.Kept): it gives each copy the values a script gave the template
/// (measured: tools/parity/probes/kept_values.luau), and one of whose properties showed an EditableImage shows it too, as a client's
/// copy does (measured in Roblox 0.747: tools/parity/probes/image_clone.luau). Muted: the clone's price is the call's.
#[doc(hidden)]
pub fn kept_cloned(engine: &Engine, pairs: &[(InstanceId, InstanceId)]) -> LuaResult<()> {
    let (hook, kept) = {
        let refs = engine.lua.borrow();
        if refs.keeps.is_empty() {
            return Ok(());
        }
        let Some(hook) = refs.kept_clone.clone() else { return Ok(()) };
        (hook, pairs.iter().filter(|(original, _)| refs.keeps.contains(original)).copied().collect::<Vec<_>>())
    };
    if kept.is_empty() {
        return Ok(());
    }
    let Some(lua) = raw::engine_lua(engine) else { return Ok(()) };
    let _muted = crate::dispatch::scheduler::Muted::raise(&engine.state.borrow().sched.muted);
    for (original, copy) in kept {
        hook.call_void(&[instance_value(&lua, engine, original)?, instance_value(&lua, engine, copy)?])?;
    }
    Ok(())
}

/// The CustomEvents and CustomEventReceivers of `id`'s subtree, which is about to leave the DataModel: each lets go of what it is
/// attached to ([`events_leave`]). None in a run that never attached a receiver, or for a tree outside the DataModel.
#[doc(hidden)]
pub fn leaving_events(engine: &Engine, id: InstanceId) -> Vec<InstanceId> {
    if engine.lua.borrow().event_leaves.is_none() {
        return Vec::new();
    }
    let state = engine.state.borrow();
    if state.dom.get(id).is_none() || !crate::dispatch::services::in_data_model(&state, id) {
        return Vec::new();
    }
    let classes = ["CustomEvent", "CustomEventReceiver"].map(|name| engine.reflection.class_id(name));
    let mut found: Vec<InstanceId> = classes.contains(&Some(state.dom.at(id).class)).then_some(id).into_iter().collect();
    found.extend(state.dom.descendants_where(id, |instance| classes.contains(&Some(instance.class))));
    found
}

/// services.luau `R.EventLeaves` of each of `events` ([`leaving_events`]). Muted: the leaving's price is the call's.
#[doc(hidden)]
pub fn events_leave(engine: &Engine, events: Vec<InstanceId>) {
    if events.is_empty() {
        return;
    }
    let Some(hook) = engine.lua.borrow().event_leaves.clone() else { return };
    let Some(lua) = raw::engine_lua(engine) else { return };
    let _muted = crate::dispatch::scheduler::Muted::raise(&engine.state.borrow().sched.muted);
    for id in events {
        if let Err(error) = instance_value(&lua, engine, id).and_then(|item| hook.call_void(&[item])) {
            engine.warn(format!("CustomEvent: {error}"));
        }
    }
}

/// server.luau's R.AutoLoad (a server run's only): the character load the engine makes itself, for Players.CharacterAutoLoads
/// (services/players.rs network_step)
pub fn auto_load(lua: &Lua) -> Option<LuaFunction> {
    lua.named().ok()?.raw_read::<LuaTable>(STUBS).ok()?.raw_read("AutoLoad").ok()
}

#[doc(hidden)]
pub fn resize_humanoid(lua: &Lua, engine: &Engine, h: InstanceId, initial: bool) -> LuaResult<()> {
    let stubs: LuaTable = lua.named()?.raw_read(STUBS)?;
    let rigs: LuaTable = stubs.raw_read::<LuaFunction>("Rigs")?.call_one(&[])?.read()?;
    let sized: Option<bool> = rigs.raw_read::<LuaFunction>("ChangeHeight")?.call_one(&[crate::lua::instance_value(lua, engine, h)?, initial.into()])?.read()?;
    if !initial && sized == Some(true) {
        crate::dispatch::services::accessories::fit(engine, h);
    }
    Ok(())
}
