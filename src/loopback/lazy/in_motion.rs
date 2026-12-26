//! What the crate `motion` has of `loopback::lazy`, which itself is in `services`

use super::*;
use std::rc::Rc;
use super::super::wire::Wire;

/// A client's message about to go: every instance it names that the client made of the snapshot is paired with the
/// server's now (the server's mapping reads only the pairs)
pub fn pair_sent(client: &Engine, endpoint: &Rc<Endpoint>, message: &Msg) {
    // (a pair that steps ahead pairs at the server's receive point: to_server_here)
    if endpoint.side != Side::Client || endpoint.bridge.ahead() || endpoint.lazy.borrow().origin.is_empty() {
        return;
    }
    let mut pair = |id: InstanceId| {
        let _ = to_server(client, endpoint, id);
    };
    match message {
        Msg::Event { remote, args } | Msg::Invoke { remote, args, .. } => {
            pair(*remote);
            args.iter().for_each(|wire| each_instance(wire, &mut pair));
        }
        Msg::Return { result: Ok(results), .. } => results.iter().for_each(|wire| each_instance(wire, &mut pair)),
        _ => {}
    }
}

fn each_instance(wire: &Wire, f: &mut dyn FnMut(InstanceId)) {
    match wire {
        Wire::Instance(id) => f(*id),
        Wire::Table(entries) => entries.iter().for_each(|(_, item)| each_instance(item, f)),
        _ => {}
    }
}
