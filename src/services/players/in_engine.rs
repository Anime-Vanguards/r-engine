//! What the crate `engine` has of `services::players`, which itself is in `services`

use super::*;

/// The Workspace and the local player, once the DataModel has them (Engine::set_world).
#[doc(hidden)]
pub fn set_world(state: &mut State, workspace: InstanceId, local: Option<InstanceId>) {
    state.collection.departures.workspace = Some(workspace);
    state.collection.departures.local = local;
    state.collection.departures.last_input = state.sched.now;
}

/// Whether `player` is in Players (a loopback run's check that its server took the player out)
#[doc(hidden)]
pub fn in_players(state: &State, player: InstanceId) -> bool {
    let Some(names) = state.collection.departures.names else { return true };
    state.dom.get(player).and_then(|instance| instance.parent).is_some_and(|parent| state.dom.at(parent).class == names.players)
}

/// A loopback client's Kick of its own player, on the server (loopback/mod.rs kicked_itself): the player leaves at the network step
/// [`OWN_KICK_FRAMES`] after the frame the closing reaches the server in, `latency` frames from now, or sooner when a
/// Kick of the server's own comes due first.
#[doc(hidden)]
pub fn kicked_itself(state: &mut State, player: InstanceId, latency: u32) {
    if state.collection.departures.names.is_none() || !in_players(state, player) {
        return;
    }
    let frames = latency + OWN_KICK_FRAMES - 1;
    let kicks = &mut state.collection.departures.kicks;
    match kicks.iter_mut().find(|kick| kick.player == player) {
        Some(kick) if kick.closed => {}
        Some(kick) => (kick.frames, kick.own) = (frames, true),
        None => kicks.push(Kick { player, due: f64::INFINITY, frames, own: true, closed: false, kicked: true }),
    }
}
