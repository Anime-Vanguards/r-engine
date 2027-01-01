//! The `world::ownership` operations compiled in `r-engine-engine`.

use super::*;

#[doc(hidden)]
pub fn remote(engine: &Engine, state: &State, root: InstanceId) -> bool {
    if engine.options.server() {
        return state.ownership.grants.contains_key(&root);
    }
    !state.ownership.local.contains_key(&root) && crate::dispatch::loopback::is_copy(engine, root)
}

/// Client: whether a replicated write of `name` on `part` leaves the body alone because this client simulates it (not one it
/// is letting go of this frame): the server's stepped pose (a quiet write) and any velocity the server writes. A CFrame a
/// script writes (a teleport) still applies, but for one that comes as the player's character is let go ([`Ownership::let_go`];
/// `value` is kept for the case that the server anchors it next).
#[doc(hidden)]
pub fn keeps_own_motion(state: &mut State, reflection: &crate::dispatch::Reflection, part: InstanceId, name: crate::dispatch::NameId, value: &Value, quiet: bool) -> bool {
    if let Some(own) = state.ownership.stays
        && reflection.name(name) == "CFrame"
        && joints::grid_root(state, reflection, part) == own
    {
        // (where the server's copy stands, said a frame after a joint of its let go)
        if quiet {
            return true;
        }
        state.ownership.stays = None;
    }
    if state.ownership.hung && reflection.name(name) == "CFrame" {
        let root = joints::grid_root(state, reflection, part);
        if state.ownership.let_go(root) {
            if part == root && !quiet && !joints::is_anchored(state, root) {
                state.ownership.let_go_to = Some(value.clone());
            }
            if !state.ownership.released(root) {
                return true;
            }
        }
    }
    if state.ownership.local.is_empty() {
        return false;
    }
    match reflection.name(name) {
        "Velocity" | "RotVelocity" | "AssemblyLinearVelocity" | "AssemblyAngularVelocity" => {}
        "CFrame" if quiet => {}
        _ => return false,
    }
    let root = joints::grid_root(state, reflection, part);
    // (nothing steps a body it sees anchored; the player's own character isn't told where it stands there either)
    let own = reflection.name(name) == "CFrame" && state.ownership.stepped.iter().any(|&(own, _)| own == root);
    state.ownership.local.contains_key(&root) && (own || !joints::is_anchored(state, root))
        && !state.ownership.released(root)
}

/// Client, `--receive-buffer`: a physics move of a body this client does not simulate shows CLIENT_DELAY frames on
/// ([`show_buffered`]); any other write (`Some`) applies now. A script's write of a body's motion drops the older moves of
/// that property, which would undo it.
#[doc(hidden)]
pub fn buffer_write(state: &mut State, reflection: &crate::dispatch::Reflection, part: InstanceId, name: NameId, value: Value, quiet: bool) -> Option<Value> {
    if !state.ownership.receive_buffer
        || state.ownership.client.is_none()
        || !matches!(reflection.name(name), "CFrame" | "Velocity" | "RotVelocity" | "AssemblyLinearVelocity" | "AssemblyAngularVelocity")
    {
        return Some(value);
    }
    let root = joints::grid_root(state, reflection, part);
    if !quiet {
        if let Some(body) = state.ownership.buffered.get_mut(&root) {
            body.writes.retain(|&(_, moved, property, _)| (moved, property) != (part, name));
        }
        return Some(value);
    }
    if joints::is_anchored(state, root) {
        return Some(value);
    }
    let now = state.sched.heartbeat_count;
    state.ownership.buffered.entry(root).or_default().writes.push_back((now, part, name, value));
    None
}
