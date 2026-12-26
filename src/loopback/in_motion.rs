//! What the crate `motion` has of `loopback`, which itself is in `sync`

use super::*;

/// A client's Kick of its own player (services.luau; measured in sessions of one server and up to four clients in processes of
/// their own, kicking from a resumed thread, a Heartbeat and an OnClientEvent handler): its connection closes at the call. Nothing
/// it sent in the call's frame reaches the server, before the call or after, and it hears nothing more; its scripts and frames go
/// on, its player still in Players as it sees it. The server takes the player out a few frames on (services/players.rs
/// kicked_itself) and its InvokeClient calls waiting on it raise then ([`let_go`]). A client with no server loses
/// the same connection: its ClientReplicator goes, and what it fires reached nobody before either.
#[doc(hidden)]
pub fn kicked_itself(client: &Engine) {
    crate::services::starting::close_own_connection(&mut client.state.borrow_mut());
    let Some(endpoint) = client.loopback().filter(|endpoint| endpoint.side == Side::Client) else { return };
    let bridge = &endpoint.bridge;
    if !bridge.joined.get() || bridge.left.get() || bridge.cut.get() {
        return;
    }
    bridge.close();
    // (a split pair: the server takes it at the frame's end, [`boundary`])
    if bridge.split() {
        return;
    }
    if let (Some((player, _)), Some((_, server))) = (bridge.player.get(), client.peer_server()) {
        crate::services::players::kicked_itself(&mut server.state.borrow_mut(), player, bridge.latency);
    }
}
