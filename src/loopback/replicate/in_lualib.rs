//! What the crate `lualib` has of `loopback::replicate`, which itself is in `sync`

use super::*;

/// The services whose children reach the client (measured: a marker Folder in each service the server can parent to,
/// before and after the join, tools/parity/probes/loopback/replicated_services.luau). ReplicatedFirst's only at the join.
pub const CONTAINERS: [&str; 19] = [
    "Workspace",
    "ReplicatedStorage",
    "ReplicatedFirst",
    "Lighting",
    "Players",
    "StarterGui",
    "StarterPack",
    "StarterPlayer",
    "Teams",
    "SoundService",
    "Chat",
    "TextChatService",
    "LocalizationService",
    "MaterialService",
    "TestService",
    "InsertService",
    "MarketplaceService",
    "ProximityPromptService",
    "PolicyService",
];

/// Whether a server's changes of `id` reach clients, for what they cost it (cost.rs replicated_write): Some(whether a client is
/// connected) when `id` is in one of [`CONTAINERS`] (flags::REPLICATED once a client joined; before, found by its ancestors, as a
/// server prices it with no client too), else None. A client's or edit run's writes never do. Its ancestors walked only before a
/// client joins: a server with no client spends 0.1 us more on such a write all the same.
pub fn replication(engine: &Engine, state: &State, id: InstanceId) -> Option<bool> {
    if !engine.options.server() {
        return None;
    }
    let clients = state.loopback_log.is_some();
    let inside = if clients {
        state.dom.at(id).flags & flags::REPLICATED != 0
    } else {
        let game = engine.world().game;
        let mut node = id;
        loop {
            if stays_on_server(&engine.reflection, state.dom.at(node).class) {
                break false;
            }
            match state.dom.at(node).parent {
                None => break false,
                Some(parent) if parent == game => break CONTAINERS.contains(&&*engine.reflection.class(state.dom.at(node).class).name),
                Some(parent) => node = parent,
            }
        }
    };
    inside.then_some(clients)
}
