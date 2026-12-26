//! What the crate `sync` has of `loopback::bridge`, which itself is in `engine`

use super::*;

const _: () = assert!(std::mem::size_of::<Msg>() <= 64);

const _: fn() = || {
    fn send<T: Send>() {}
    send::<SentDeparture>();
};

/// Whether a sealed batch crosses in the form another thread can own (sendable.rs; `R_ENGINE_LOOPBACK_THREADS=1`, off by
/// default). Off, a batch keeps its messages as they were sent, as before; both give the receiver the same messages (a whole
/// lobby recording replays the same either way, checkpoint for checkpoint).
/// Whether pairs made now step ahead (`R_ENGINE_LOOPBACK_CLIENT_LATENCY` above one frame) and their VMs hand out table keys' ids per
/// VM (loopback/mod.rs own_hash_ids; `R_ENGINE_LOOPBACK_OWN_HASH_IDS=0` turns that off)
pub(crate) fn own_hash_ids() -> bool {
    client_latency(1) > 1 && crate::env_track::var(crate::env_track::Key::R_ENGINE_LOOPBACK_OWN_HASH_IDS).as_deref() != Some("0")
}

pub(crate) fn threads_on() -> bool {
    crosses()
}
