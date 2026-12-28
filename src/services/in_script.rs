//! What the crate `script` has of `services`, which itself is in `services`

use super::*;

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

#[doc(hidden)]
pub use crate::world::camera::in_script::cast_name;
