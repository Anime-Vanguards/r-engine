//! What the crate `guiserv` has of `loopback::replicate`, which itself is in `sync`

use super::*;

/// A client's own instance that its server makes a copy of (services/tools.rs grip_arrived: a player's RightGrip, which its client
/// makes), before it enters the server's tree: paired with the client's `copy` on `bridge` and flagged as sent, so that client is
/// sent no tree of it and takes the server's later changes to it; the session's other clients lack it, and take it whole as it
/// enters ([`route`])
#[doc(hidden)]
pub fn adopt(server: &Engine, bridge: &Bridge, id: InstanceId, copy: InstanceId) {
    bridge.ids.borrow_mut().pair_on_server(id, copy);
    let mut state = server.state.borrow_mut();
    state.dom.at_mut(id).flags |= flags::REPLICATED | flags::SENT;
    if let Some(endpoint) = server.loopback() {
        let others = endpoint.links.borrow().iter().fold(0, |bits, link| bits | link.bit.get()) & !bridge.bit.get();
        endpoint.hidden.borrow_mut().hide_tree(&state, id, others, Hidden::Lacks);
    }
}
