//! What the crate `sync` has of `loopback::sendable`, which itself is in `kinds`

use super::*;

// (the forms above cross between threads)
const _: () = {
    const fn send<T: Send>() {}
    send::<SValue>();
    send::<SWire>();
    send::<SMsg>();
};
