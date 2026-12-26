//! What the crate `anim` has of `loopback::replicate`, which itself is in `sync`

use super::*;

/// A track's change on a linked engine (animation/mod.rs replicate): on the server, logged in its place among the frame's changes
/// when its Animator is in the replicated containers (it goes to the clients that see the Animator, but the one it came from:
/// [`route`]); on a client, sent to the server when the Animator is in the client's own character and is the server's (one the
/// client made, or one of another rig, plays for the client alone). Measured, Studio 0.747 sessions of a server and two clients, two
/// takes: a server's track on any rig plays on both clients, a client's on its own character on the server and the other client,
/// a client's on the server's rig or on another player's character on no other side
/// (tools/parity/probes/loopback/animation_replication*.luau).
#[doc(hidden)]
pub fn track_changed(engine: &Engine, endpoint: &super::super::Endpoint, message: crate::animation::TrackMsg) {
    match endpoint.side {
        Side::Server => {
            let mut state = engine.state.borrow_mut();
            if state.dom.get(message.animator).is_none_or(|instance| instance.flags & flags::REPLICATED == 0) {
                return;
            }
            if let Some(log) = state.loopback_log.as_mut() {
                log.push(Change::Message(Msg::Track(Box::new(message)), To::View));
            }
        }
        Side::Client => {
            let bridge = &endpoint.bridge;
            if !bridge.joined.get() || bridge.ids.borrow().to_server.get(message.animator).is_none() {
                return;
            }
            let Some((_, me)) = bridge.player.get() else { return };
            let own = {
                let state = engine.state.borrow();
                let character = engine.reflection.name_id("Character").and_then(|name| state.dom.raw_get(me, name)).and_then(Value::as_instance);
                let mut at = state.dom.parent_of(message.animator);
                while let Some(node) = at.filter(|&node| Some(node) != character) {
                    at = state.dom.parent_of(node);
                }
                character.is_some() && at == character
            };
            if own {
                bridge.send(Side::Client, Msg::Track(Box::new(message)));
            }
        }
    }
}
