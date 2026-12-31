//! What the crate `engine` has of `loopback::lazy`, which itself is in `services`

use super::*;
use crate::dom::StudioNode;
use crate::loopback::replicate::in_engine::{Change, Log};

/// A side on a thread of its own: what it made of the snapshot since the last boundary, for the other side ([`exchange`])
#[doc(hidden)]
pub fn take_fresh(end: &Endpoint) -> Vec<(InstanceId, (InstanceId, u32))> {
    std::mem::take(&mut end.lazy.borrow_mut().fresh)
}

/// What the other side made of the snapshot, taken at a boundary ([`take_fresh`])
#[doc(hidden)]
pub fn take_other(end: &Endpoint, fresh: Vec<(InstanceId, (InstanceId, u32))>) {
    end.lazy.borrow_mut().other.extend(fresh);
}

/// After `id`'s children were made (lua/instance.rs `materialize`) on a linked engine: the children past `before` are new.
/// A server's new children of a replicated instance replicate: a Studio-only one under a sent instance is the client's to
/// make (lazily paired), any other is sent as a new instance.
pub fn materialized(engine: &Engine, id: InstanceId, before: usize) {
    let Some(endpoint) = engine.loopback.borrow().clone() else { return };
    let mut state = engine.state.borrow_mut();
    // (what a client makes in what its server has taken out is out too, and a seat stays one of them whoever looks into it:
    // world/ownership.rs `taken_out`)
    let away = state.ownership.unheard.contains(&id);
    if away && !state.ownership.is_seat(&state.dom, id) { state.ownership.unheard.remove(&id); }
    let Some(instance) = state.dom.get(id) else { return };
    if instance.children.len() <= before {
        return;
    }
    let made: Vec<InstanceId> = instance.children.iter().skip(before).copied().collect();
    let parent_flags = instance.flags;
    let server = endpoint.side == Side::Server;
    if server && parent_flags & flags::REPLICATED == 0 {
        return;
    }
    let shared = !server || parent_flags & flags::SENT != 0;
    let ahead = endpoint.bridge.ahead();
    let filter = endpoint.bridge.filter.borrow();
    let mut lazy = endpoint.lazy.borrow_mut();
    // (VehicleSeats first looked at in the frame their folder comes back in came back with it: the client may have written its own)
    let back = server && state.loopback_log.as_ref().is_some_and(Log::has_back);
    for child in made {
        let seats = state.ownership.is_or_has_seats(state.dom.at(child));
        if away && seats { state.ownership.unheard.insert(child); }
        // (what stays on the server: the client makes none of its own either, project.rs materialize)
        if server && filter.as_ref().is_some_and(|filter| filter.withheld.holds(&state, &engine.reflection, child)) {
            continue;
        }
        let node = match state.dom.at(child).studio_node() {
            StudioNode::Node(node) if state.dom.at(child).flags & flags::STUDIO_ONLY != 0 => Some(node),
            _ => None,
        };
        match (shared, node) {
            (true, Some(node)) => {
                lazy.origin.insert(child, (id, node));
                lazy.made.insert((id, node), child);
                if ahead {
                    lazy.fresh.push((child, (id, node)));
                }
                if server {
                    state.dom.at_mut(child).flags |= flags::REPLICATED | flags::SENT;
                    if seats { endpoint.hidden.borrow_mut().made_under(id, child); }
                    if back && seats && let Some(log) = state.loopback_log.as_mut() { log.made_under(id, child); }
                }
            }
            // (a bundle's instance the client has a copy of already: copy_import sent it)
            _ if server && state.dom.at(child).flags & flags::SENT != 0 => {}
            _ if server => {
                // (a parent not sent yet takes it along; otherwise it goes as a new instance)
                if let Some(filter) = filter.as_ref() {
                    super::super::replicate::mark(&mut state, &engine.reflection, child, true, &filter.withheld);
                }
                if parent_flags & flags::SENT != 0
                    && let Some(log) = state.loopback_log.as_mut()
                {
                    log.push(Change::Moved { id: child, parent: Some(id), inside: true, was: false, held: false, gone: false, by: None });
                }
            }
            _ => {}
        }
    }
}
