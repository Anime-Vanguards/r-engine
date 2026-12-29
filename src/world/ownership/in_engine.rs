//! What the crate `engine` has of `world::ownership`, which itself is in `motion`

use super::*;
use glam::Vec3;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;

#[derive(Default)]
pub struct Ownership {
    #[doc(hidden)]
    pub manual: FxHashMap<InstanceId, Option<InstanceId>>,
    // Bodies given back to automatic ownership this frame, with the owner they keep until the frame's end.
    #[doc(hidden)]
    pub held: FxHashMap<InstanceId, Option<InstanceId>>,
    // The server accepted a fall handoff. Its old grant keeps the body fixed until frame end.
    #[doc(hidden)]
    pub returning: FxHashSet<InstanceId>,
    #[doc(hidden)]
    pub characters: FxHashMap<InstanceId, InstanceId>,
    #[doc(hidden)]
    pub grants: FxHashMap<InstanceId, Grant>,
    #[doc(hidden)]
    pub desired: FxHashMap<InstanceId, InstanceId>,
    #[doc(hidden)]
    pub next: u64,
    // Client-side grants arrive in the server's id space, possibly before the assembly's tree.
    #[doc(hidden)]
    pub incoming: FxHashMap<InstanceId, u64>,
    #[doc(hidden)]
    pub local: FxHashMap<InstanceId, u64>,
    #[doc(hidden)]
    pub client: Option<std::rc::Weak<Bridge>>,
    #[doc(hidden)]
    pub writing_replica_property: bool,
    #[doc(hidden)]
    pub from_player: Option<InstanceId>,
    // Properties supplied by an owner this frame. Keep the final writer when the server also writes one.
    #[doc(hidden)]
    pub owner_writes: FxHashMap<(InstanceId, crate::NameId), (Option<InstanceId>, bool)>,
    #[doc(hidden)]
    pub corrections: FxHashSet<InstanceId>,
    // Server: a player gets a body the server still steps this frame at the frame's end.
    #[doc(hidden)]
    pub deferred: bool,
    // Client: revocations that apply at the end of the frame they arrived in (the server's id, the copy's).
    #[doc(hidden)]
    pub releasing: Vec<(InstanceId, Option<InstanceId>)>,
    #[doc(hidden)]
    pub transient_velocity: FxHashMap<InstanceId, (Vec3, Vec3)>,
    #[doc(hidden)]
    pub last: FxHashMap<InstanceId, Motion>,
    // Client: the first crossing under the current grant. Only this pose goes to the server.
    #[doc(hidden)]
    pub falling: FxHashMap<InstanceId, (u64, Motion)>,
    /// `--receive-buffer` ([`crate::loopback::Spec`])
    #[doc(hidden)]
    pub receive_buffer: bool,
    /// `--receive-buffer`: remote bodies' motion waiting to show, by root
    #[doc(hidden)]
    pub buffered: FxHashMap<InstanceId, Buffered>,
    /// Client, `--receive-buffer`: the bodies another player owns (the server's ids), whose motion the server relays late
    #[doc(hidden)]
    pub relayed: FxHashSet<InstanceId>,
    /// Server: the frame each connected player joined; its simulation radius grows from then ([`AUTO_RADIUS`])
    #[doc(hidden)]
    pub joined: FxHashMap<InstanceId, u64>,
    /// Server: the frame each free assembly root was first seen; a player can get it [`AUTO_DELAY`] frames on
    #[doc(hidden)]
    pub seen: FxHashMap<InstanceId, u64>,
    /// Server: automatic bodies a server script's motion write took back, with the frame they may go to a player again
    #[doc(hidden)]
    pub taken: FxHashMap<InstanceId, u64>,
}

impl Ownership {
    // (automatic ownership reads the grant: a body the server still steps reads the server until the frame's end)
    // (a body a server write took back reads the server at once; its grant goes at the frame's end)
    #[doc(hidden)]
    pub fn owner(&self, root: InstanceId) -> Option<InstanceId> {
        if self.returning.contains(&root) { return None; }
        self.manual.get(&root).or_else(|| self.held.get(&root)).copied().unwrap_or_else(|| {
            if self.taken.contains_key(&root) { None } else { self.grants.get(&root).map(|grant| grant.player) }
        })
    }

    /// Server: the player that simulates `root`, and its grant.
    #[doc(hidden)]
    pub fn granted(&self, root: InstanceId) -> Option<(InstanceId, u64)> {
        if self.returning.contains(&root) { return None; }
        self.grants.get(&root).map(|grant| (grant.player, grant.serial))
    }

    #[doc(hidden)]
    pub fn automatic(&self, root: InstanceId) -> bool {
        !self.manual.contains_key(&root)
    }

    /// `simulated`: physics runs, so automatic ownership takes over at the frame's end ([`end_frame`]).
    #[doc(hidden)]
    pub fn set(&mut self, root: InstanceId, mode: Option<Option<InstanceId>>, simulated: bool) {
        if self.returning.remove(&root) {
            // Giving the assembly straight back to the same player also needs a fresh grant.
            self.manual.insert(root, None);
            self.corrections.insert(root);
        }
        if let Some(owner) = mode {
            self.held.remove(&root);
            self.manual.insert(root, owner);
        } else if let Some(owner) = self.manual.remove(&root)
            && simulated {
            self.held.entry(root).or_insert(owner);
        }
    }

    #[doc(hidden)]
    pub fn forget(&mut self, id: InstanceId) {
        self.manual.remove(&id);
        self.held.remove(&id);
        self.returning.remove(&id);
        self.transient_velocity.remove(&id);
        self.last.remove(&id);
        self.falling.remove(&id);
        self.local.remove(&id);
        self.corrections.remove(&id);
        self.buffered.remove(&id);
        self.joined.remove(&id);
        self.seen.remove(&id);
        self.taken.remove(&id);
    }

    // A client write to another owner's assembly reads back inline. Restore the last authoritative
    // velocity before physics, or accept a newer server value if it arrives first.
    #[doc(hidden)]
    pub fn velocity_written(&mut self, root: InstanceId, before: (Vec3, Vec3)) {
        let Some(link) = self.client.as_ref().and_then(std::rc::Weak::upgrade) else { return };
        if self.writing_replica_property {
            self.transient_velocity.remove(&root);
        } else if !self.local.contains_key(&root) && link.ids.borrow().to_server.get(root).is_some() {
            self.transient_velocity.entry(root).or_insert(before);
        }
    }

    #[doc(hidden)]
    pub fn server_write(state: &mut State, reflection: &crate::Reflection, id: InstanceId, name: crate::NameId) {
        if state.ownership.grants.is_empty() || state.quiet_write || state.ownership.from_player.is_some() { return; }
        let property = reflection.name(name);
        if !matches!(property, "CFrame" | "Velocity" | "RotVelocity" | "AssemblyLinearVelocity" | "AssemblyAngularVelocity") {
            return;
        }
        let root = joints::grid_root(state, reflection, id);
        if !state.ownership.grants.contains_key(&root) || state.ownership.returning.contains(&root) { return; }
        // (an automatic body goes back to the server for SERVER_WRITE_HOLD frames; a character stays its player's)
        if !state.ownership.manual.contains_key(&root) && !state.ownership.characters.contains_key(&root) {
            let until = state.sched.heartbeat_count + SERVER_WRITE_HOLD;
            state.ownership.taken.insert(root, until);
            state.ownership.deferred = true;
            return;
        }
        // (a velocity the server writes never reaches the owner: only a teleport is corrected)
        if property == "CFrame" { state.ownership.corrections.insert(root); }
    }
}

/// Client: whether it simulates a body of its server's.
#[doc(hidden)]
pub fn simulates_for_server(state: &State) -> bool {
    state.ownership.client.is_some() && !state.ownership.local.is_empty()
}
