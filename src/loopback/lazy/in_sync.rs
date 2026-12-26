//! What the crate `sync` has of `loopback::lazy`, which itself is in `services`

use super::*;

/// A boundary of a pair that steps ahead: each side learns what the other made of the snapshot since the last one
pub(crate) fn exchange(server: &Endpoint, client: &Endpoint) {
    let from_server = std::mem::take(&mut server.lazy.borrow_mut().fresh);
    let from_client = std::mem::take(&mut client.lazy.borrow_mut().fresh);
    client.lazy.borrow_mut().other.extend(from_server);
    server.lazy.borrow_mut().other.extend(from_client);
}
