//! The built-in sources for boot packs and warmup, alongside the service stubs in Motion.

use crate::startup::loopback::remotes::in_kinds::LOOPBACK;
use crate::startup::lua::{globals::in_kinds::{PRELUDE, VECTOR3}, stubs::{RIGS_SOURCE, SERVER, SERVICES}};

#[doc(hidden)]
pub fn engine_luau_sources() -> [&'static str; 6] {
    [SERVICES, PRELUDE, VECTOR3, SERVER, RIGS_SOURCE, LOOPBACK]
}

/// Warm the common chunks, the server's stubs and avatar rigs for a server, and the remotes for a loopback pair.
#[doc(hidden)]
pub fn warm_engine_luau(repo: &std::path::Path, server: bool, loopback: bool) {
    let mut chunks = engine_luau_sources();
    let mut len = if server { 5 } else { 3 };
    if loopback {
        chunks[len] = LOOPBACK;
        len += 1;
    }
    super::warm_engine_chunks(repo, &chunks[..len]);
}
