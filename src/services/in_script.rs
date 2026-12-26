//! What the crate `script` has of `services`, which itself is in `services`

use super::*;
use mlua::prelude::*;

/// Players:GetPlayers: the local player, then every other Player a harness parented to Players (r-engine has one
/// joined player of its own; a lobby harness adds the others), in child order.
#[doc(hidden)]
pub fn joined_players(engine: &Engine, players: InstanceId) -> Vec<InstanceId> {
    let local = engine.world().local_player;
    let state = engine.state.borrow();
    // (a loopback client's own player its server took out is no longer one: measured, a client counts the others only)
    let listed = local.filter(|&local| state.dom.get(local).is_some_and(|player| player.parent == Some(players)));
    let others = state
        .dom
        .children_of(players)
        .iter()
        .copied()
        .filter(|&child| Some(child) != local && engine.reflection.is_a(state.dom.at(child).class, "Player"));
    listed.into_iter().chain(others).collect()
}

/// Whether the player of that user id is in Players
#[doc(hidden)]
pub fn connected(engine: &Engine, user: f64) -> bool {
    let Some(players) = engine.world.get().and_then(|world| find_service(engine, world.game, "Players")) else { return false };
    let joined = joined_players(engine, players);
    let state = engine.state.borrow();
    joined.into_iter().any(|player| state.dom.number(player, K::UserId as NameId) == Some(user))
}
/// A script value's name in "Unable to cast X to Y" as a method's argument cast writes it: "double", "bool", "Array" or
/// "Dictionary" for a table, "Function", an enum item's enum (measured, 0.747: SetCoreGuiEnabled, GetPlayerByUserId,
/// GetAssetFetchStatus; tools/parity/probes/service_answers.luau).
#[doc(hidden)]
pub fn cast_name(engine: &Engine, value: &LuaValue) -> String {
    match value {
        LuaValue::Number(_) | LuaValue::Integer(_) => "double".into(),
        LuaValue::Boolean(_) => "bool".into(),
        LuaValue::Table(table) => if table.raw_len() > 0 || table.is_empty() { "Array" } else { "Dictionary" }.into(),
        LuaValue::Function(_) => "Function".into(),
        LuaValue::UserData(ud) if ud.is::<super::super::lua::types::LEnumItem>() => match ud.borrow::<super::super::lua::types::LEnumItem>() {
            Ok(item) => engine.reflection.enum_item_type_name(item.0).to_string(),
            Err(_) => "EnumItem".into(),
        },
        other => super::super::lua::typeof_value(engine, other),
    }
}
