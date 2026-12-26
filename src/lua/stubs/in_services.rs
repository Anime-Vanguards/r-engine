//! What the crate `services` has of `lua::stubs`, which itself is in `motion`

use super::*;
use crate::dom::in_base::InstanceId;
use mlua::prelude::*;
use super::super::raw;

/// A clone copied instances one of whose properties showed an EditableImage (R.ShowsImage): the engine's Luau makes each copy show
/// it too (services.luau), as a client's copy does (measured in Roblox 0.747: tools/parity/probes/image_clone.luau). Muted: the
/// clone's price is the call's.
#[doc(hidden)]
pub fn image_cloned(engine: &Engine, pairs: &[(InstanceId, InstanceId)]) -> LuaResult<()> {
    let (hook, shown) = {
        let refs = engine.lua.borrow();
        if refs.shows_image.is_empty() {
            return Ok(());
        }
        let Some(hook) = refs.image_clone.clone() else { return Ok(()) };
        (hook, pairs.iter().filter(|(original, _)| refs.shows_image.contains(original)).copied().collect::<Vec<_>>())
    };
    if shown.is_empty() {
        return Ok(());
    }
    let Some(lua) = raw::engine_lua(engine) else { return Ok(()) };
    let _muted = crate::scheduler::Muted::raise(&engine.state.borrow().sched.muted);
    for (original, copy) in shown {
        hook.call::<()>((instance_value(&lua, engine, original)?, instance_value(&lua, engine, copy)?))?;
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
    if state.dom.get(id).is_none() || !crate::services::in_data_model(&state, id) {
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
    let _muted = crate::scheduler::Muted::raise(&engine.state.borrow().sched.muted);
    for id in events {
        if let Err(error) = instance_value(&lua, engine, id).and_then(|item| hook.call::<()>(item)) {
            engine.warn(format!("CustomEvent: {error}"));
        }
    }
}

/// server.luau's R.AutoLoad (a server run's only): the character load the engine makes itself, for Players.CharacterAutoLoads
/// (services/players.rs network_step)
pub fn auto_load(lua: &Lua) -> Option<LuaFunction> {
    lua.named_registry_value::<LuaTable>(STUBS).ok()?.raw_get("AutoLoad").ok()
}
