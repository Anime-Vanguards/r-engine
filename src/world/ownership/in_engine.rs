//! What the crate `engine` has of `world::ownership`, which itself is in `motion`

use super::*;
use crate::dom::{StudioNode, flags};
use crate::project::StudioIndex;
use crate::value::Str;
use super::in_kinds::Moved;
use glam::Vec3;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::collections::hash_map::Entry;

#[derive(Default)]
pub struct Ownership {
    #[doc(hidden)]
    pub manual: FxHashMap<InstanceId, Option<InstanceId>>,
    // Bodies given back to automatic ownership this frame, with the owner they keep until the frame's end.
    #[doc(hidden)]
    pub held: FxHashMap<InstanceId, Option<InstanceId>>,
    // Bodies anchored in the frame a script gave them to a player, before that player got them, and let go of since or not: theirs from
    // the frame's end on.
    #[doc(hidden)]
    pub late: FxHashMap<InstanceId, InstanceId>,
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
    /// Client: the VehicleSeat inputs written this frame ([`end_frame`])
    #[doc(hidden)]
    pub driven: Driven,
    /// Client: how many of its writes to an input are still on the way to the server
    #[doc(hidden)]
    pub driving: FxHashMap<(InstanceId, Input), u32>,
    /// Client: the VehicleSeats whose inputs its server hears nothing of, and what has some of the place's Studio hierarchy below it that will be
    /// among them as they are made ([`super::taken_out`])
    #[doc(hidden)]
    pub unheard: FxHashSet<InstanceId>,
    /// VehicleSeat and its inputs' names, from the link on; none once a client is cut off
    #[doc(hidden)]
    pub inputs: Option<Inputs>,
    #[doc(hidden)]
    pub studio_seats: StudioSeats,
    // Server: the players' bodies a script wrote a CFrame of since the last update, and the held ones whose client has them otherwise. Those
    // stay in here until they are let go of ([`Ownership::look`]).
    #[doc(hidden)]
    pub corrections: FxHashMap<InstanceId, Moved>,
    /// Server: the bodies that joints alone moved, each `Loose` in `corrections`, a player's or not: where it stood before, and what was noted of
    /// it then. In here until it is back there, its place is read and a player has it with that, or the frame that read it is over. One that its
    /// player was told an unread place of is in here with that one, without the `Loose`, until something has read it.
    #[doc(hidden)]
    pub stood: FxHashMap<InstanceId, (glam::Affine3A, Option<Moved>)>,
    // Server: the parts a script had set an owner of that have their assembly's since they were linked, and its root.
    #[doc(hidden)]
    pub linked: FxHashMap<InstanceId, InstanceId>,
    // Server: a player gets a body the server still steps this frame at the frame's end.
    #[doc(hidden)]
    pub deferred: bool,
    /// Server: the bodies players keep that something was done to in this frame that may change what their clients have of them, for its end
    /// ([`Ownership::look`])
    #[doc(hidden)]
    pub changed: FxHashSet<InstanceId>,
    /// Server: a batch may have changed any of them
    #[doc(hidden)]
    pub changed_all: bool,
    /// How many parts `shown` (joints/in_world.rs) went through since then: no more than it has bodies to look at with all of them
    #[doc(hidden)]
    pub shown: usize,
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
    /// Server: the bodies players keep though they are anchored now, by themselves or by a joint, and those that were since the last update,
    /// noted as they were (joints/in_world.rs `bodies_held`)
    #[doc(hidden)]
    pub kept: FxHashSet<InstanceId>,
    /// Server: those of [`Ownership::kept`] that were loose when the frame's simulation was over. Automatic ownership decides about them as
    /// this frame ends, and about one let go of later (in Heartbeat) as the next one does (Studio 0.751:
    /// tools/parity/probes/loopback/released_owner.luau).
    #[doc(hidden)]
    pub free: FxHashSet<InstanceId>,
    /// Server: each player's character as it was last loose: its root part, and the root of its body ([`Ownership::characters`] has that one
    /// while a joint holds it)
    #[doc(hidden)]
    pub bodies: FxHashMap<InstanceId, (InstanceId, InstanceId)>,
    /// The root part of each connected player's character (a client: of its own), and the root of the assembly it was in as the last frame
    /// ended (a client: after the last step) ([`Ownership::let_go`])
    #[doc(hidden)]
    pub stepped: Vec<(InstanceId, InstanceId)>,
    /// Whether one of these hung on another part's assembly
    #[doc(hidden)]
    pub hung: bool,
    /// Client: the CFrame the server wrote to the player's character after letting go of it, before any anchoring, in the frame whose
    /// messages it takes now ([`stay`](crate::world::ownership))
    #[doc(hidden)]
    pub let_go_to: Option<crate::value::Value>,
    /// Client: the player's character, while the server holds it anchored elsewhere than here ([`stay`](crate::world::ownership))
    #[doc(hidden)]
    pub stays: Option<InstanceId>,
    /// Server: the characters whose CFrame a script wrote in the frame they were let go in, which their players' clients don't take, until
    /// the client tells the server where it has them
    #[doc(hidden)]
    pub refused: FxHashSet<InstanceId>,
    /// Client: the bodies the server moved itself with a grant or as it took them, in the frame whose messages it takes now, each with its
    /// place and motion ([`place`](crate::world::ownership))
    #[doc(hidden)]
    pub placed: Vec<(InstanceId, super::in_kinds::Motion)>,
    /// Server: the bodies whose place went out with a grant in this frame, each with the player it went to
    #[doc(hidden)]
    pub told: FxHashSet<(InstanceId, InstanceId)>,
    /// Server: what an update works with, kept so that the next one allocates nothing for it
    #[doc(hidden)]
    pub work: Work,
    /// Client: the Humanoid each body it moves carries, filled anew in every step. Only its storage is kept.
    #[doc(hidden)]
    pub humanoids: FxHashMap<InstanceId, InstanceId>,
}

/// Server: the lists one update of automatic ownership fills and is done with at its end. Only their storage is kept.
#[derive(Default)]
#[doc(hidden)]
pub struct Work {
    /// Each connected player's join frame
    pub players: FxHashMap<InstanceId, u64>,
    /// The players with a living character, anchored or not, and its root part
    pub living: Vec<(InstanceId, InstanceId)>,
    /// The players' dead characters
    pub corpses: Vec<InstanceId>,
    /// Where each living character is, and how far its player's automatic ownership reaches
    pub centres: Vec<(InstanceId, Vec3, f32)>,
    /// The storage [`Ownership::seen`] and [`Ownership::kept`] had an update ago, and have again after this one
    pub seen: FxHashMap<InstanceId, u64>,
    pub kept: FxHashSet<InstanceId>,
    /// The bodies a script set an owner for
    pub set: Vec<InstanceId>,
    /// At a frame's end: what [`Ownership::held`] had
    pub released: FxHashMap<InstanceId, Option<InstanceId>>,
    /// The bodies the frame's own update gave to a player and that the server still steps: they go as the frame ends
    pub going: FxHashSet<InstanceId>,
    /// Bodies the scene has loose, each with the player it would go to
    pub fresh: Vec<(InstanceId, InstanceId)>,
    /// Bodies their player still gets, or gets again, that aren't in the scene's list yet
    pub loose: Vec<InstanceId>,
    /// The bodies a script's call is about, each with the player it gives it to
    pub asked: FxHashMap<InstanceId, InstanceId>,
    /// The bodies whose grant ended, and the ones that got one
    pub moved: FxHashSet<InstanceId>,
    pub given: Vec<InstanceId>,
    /// The storage [`Ownership::refused`] had a frame ago
    pub refused: FxHashSet<InstanceId>,
}

/// The VehicleSeat inputs a client wrote in a frame, each once, in the order first written since its seat was last taken out
#[derive(Default)]
#[doc(hidden)]
pub struct Driven {
    /// With those that were dropped: only the one at the place `at` has counts
    order: Vec<(InstanceId, Input)>,
    at: FxHashMap<(InstanceId, Input), usize>,
}

impl Driven {
    pub fn push(&mut self, input: (InstanceId, Input)) {
        if let Entry::Vacant(at) = self.at.entry(input) {
            at.insert(self.order.len());
            self.order.push(input);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.at.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (InstanceId, Input)> {
        self.order.iter().enumerate().filter(|(at, input)| self.at.get(input) == Some(at)).map(|(_, &input)| input)
    }

    /// Drops what was written to `seat`, without a look at the others
    pub fn drop_seat(&mut self, seat: InstanceId) {
        for input in [Input::Throttle, Input::Steer] { self.at.remove(&(seat, input)); }
        if self.at.is_empty() { self.order.clear() }
    }

    pub fn clear(&mut self) {
        self.order.clear();
        self.at.clear();
    }
}

impl Ownership {
    /// Client: nothing of what it wrote to a VehicleSeat is sent or answered any more.
    #[doc(hidden)]
    pub fn retire_inputs(&mut self) {
        (self.driven, self.driving, self.unheard, self.inputs, self.studio_seats) = Default::default();
    }

    /// Whether `id` is a VehicleSeat
    #[doc(hidden)]
    pub fn is_seat(&self, dom: &crate::dom::Dom, id: InstanceId) -> bool {
        self.inputs.is_some_and(|inputs| dom.get(id).is_some_and(|instance| instance.class == inputs.class))
    }

    /// Whether `instance`, just made of the place's Studio hierarchy, is a VehicleSeat or has some below it
    #[doc(hidden)]
    pub fn is_or_has_seats(&self, instance: &crate::dom::Instance) -> bool {
        self.inputs.is_some_and(|inputs| instance.class == inputs.class) || self.studio_seats.node(instance, None).is_some()
    }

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

    /// The bodies with an owner: one a script set, also until this frame's end alone, or (server) the player it was granted to or is about to
    /// be. One can come more than once.
    #[doc(hidden)]
    pub fn owned(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.manual.keys().chain(self.grants.keys()).chain(self.held.keys()).chain(self.late.keys()).chain(self.linked.keys()).copied()
    }

    /// How many [`Ownership::owned`] goes through
    #[doc(hidden)]
    pub fn owned_count(&self) -> usize {
        self.manual.len() + self.grants.len() + self.held.len() + self.late.len() + self.linked.len()
    }

    /// Whether some body has an owner ([`Ownership::owned`])
    #[doc(hidden)]
    pub fn has_bodies(&self) -> bool {
        self.owned_count() > 0
    }

    /// Server: whether some body is a player's or may be one's by the frame's end
    #[doc(hidden)]
    pub fn may_go(&self) -> bool {
        self.has_bodies() || !self.joined.is_empty()
    }

    /// Whether `root` is one of [`Ownership::owned`]
    #[doc(hidden)]
    pub fn is_owned(&self, root: InstanceId) -> bool {
        self.manual.contains_key(&root) || self.grants.contains_key(&root) || self.held.contains_key(&root) || self.late.contains_key(&root) || self.linked.contains_key(&root)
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
            self.loosened(root);
            self.deferred = true;
        }
        if let Some(owner) = mode {
            // (one that lost its set owner to an anchoring is automatic already: SetNetworkOwnershipAuto takes nothing more from it)
            self.late.remove(&root);
            self.held.remove(&root);
            // (given to a player after a write took it back, it stays that player's once the set owner goes, by an anchoring or
            // SetNetworkOwnershipAuto; kept by the server, it is held for the write's three seconds all the same: Studio 0.751,
            // tools/parity/probes/loopback/given_after_write.luau)
            // (a grant it still has from before the write is no longer good: a pose sent under it would undo the write)
            if owner.is_some() && self.taken.remove(&root).is_some() && self.grants.contains_key(&root) {
                self.loosened(root);
            }
            self.manual.insert(root, owner);
        } else if let Some(owner) = self.manual.remove(&root)
            && simulated {
            // (automatic ownership decides about it as this frame ends, held before or not; one its player kept or a script gave to a player is
            // no new assembly for it)
            if self.kept.remove(&root) || owner.is_some() { self.seen.insert(root, 0); }
            self.held.entry(root).or_insert(owner);
        }
    }

    /// Server: `root`'s assembly is anchored now, by itself or by a joint, and loses the owner a script set. A player it was set to gets it
    /// all the same ([`Ownership::late`]), also if a script left it to automatic ownership in between, which hasn't decided yet. `simulated`:
    /// it keeps the owner until the frame's end.
    #[doc(hidden)]
    pub fn set_owner_goes(&mut self, root: InstanceId, simulated: bool) {
        let Some(owner) = self.manual.remove(&root).or_else(|| self.held.get(&root).copied()) else { return };
        if let Some(player) = owner.filter(|&player| self.grants.get(&root).is_none_or(|grant| grant.player != player)) {
            self.late.insert(root, player);
        }
        if simulated {
            self.held.entry(root).or_insert(owner);
        }
    }

    /// Server: `root`'s body is part of the loose assembly of `of` now, which has one owner. If a script set another for `root` than for
    /// `of`, or for one of them alone, both are left to automatic ownership, together or alone again, with the owner `of` has until it
    /// decides (Studio 0.751: tools/parity/probes/loopback/linked_owner.luau). A body of a player's that no script gave to them is the
    /// server's then if `of` is. A player's character stays as it is, and so does what is linked to it (not measured). Whether that changed
    /// something.
    #[doc(hidden)]
    pub fn joins(&mut self, root: InstanceId, of: InstanceId, now: u64) -> bool {
        let (set, owner) = (self.manual.get(&root).copied(), self.owner(of));
        if self.characters.contains_key(&root) || self.characters.contains_key(&of) || set.is_some() && set == self.manual.get(&of).copied() || set.is_none() && (owner.is_some() || self.owner(root).is_none()) {
            return false;
        }
        if set.is_some() {
            self.set(of, None, true);
            self.linked.insert(root, of);
        }
        self.manual.remove(&root);
        self.held.remove(&root);
        self.late.remove(&root);
        self.kept.remove(&root);
        self.free.remove(&root);
        if owner.is_some() {
            self.held.insert(root, owner);
            self.seen.insert(root, 0);
        } else {
            self.taken.entry(root).or_insert(now + 1);
        }
        self.deferred = true;
        true
    }

    /// Server: `root` is held now, a player's body maybe. The frame's end looks whether its client sees that.
    #[doc(hidden)]
    pub fn is_held(&mut self, root: InstanceId) {
        if self.grants.contains_key(&root) && self.kept.insert(root) {
            self.corrections.entry(root).or_insert(Moved::Held);
            self.changes(root);
        }
    }

    /// Server: the frame's end looks what the client of the player's body `root` has of it
    #[doc(hidden)]
    pub fn changes(&mut self, root: InstanceId) {
        self.changed.insert(root);
        self.deferred = true;
    }

    /// The same for each body a player keeps
    #[doc(hidden)]
    pub fn all_change(&mut self) {
        if self.kept.is_empty() { return; }
        self.changed_all = true;
        self.deferred = true;
    }

    /// Server: a script or a joint put `part` elsewhere, a player's body that is held, or one that no player has.
    #[doc(hidden)]
    pub fn moved_held(&mut self, part: InstanceId) {
        if !self.grants.contains_key(&part) {
            // (it can be a player's from this frame's end on: from there, whoever's it was)
            if !self.joints_moved(part) { self.corrections.insert(part, Moved::Placed); }
            return;
        }
        // (one that has no entry and was held as the last frame ended is one its client sees held)
        let moved = if self.kept.contains(&part) { Moved::Seen } else { Moved::Placed };
        let entry = self.corrections.entry(part).or_insert(moved);
        if matches!(entry, Moved::Held | Moved::Past) { *entry = Moved::Placed; }
        if *entry == Moved::Placed { self.changes(part); }
    }

    /// [`Ownership::moved_held`] for a part that a joint of an anchored assembly took from `before` to `now`: more than the rounding of its
    /// joints
    #[inline]
    #[doc(hidden)]
    pub fn carried(&mut self, part: InstanceId, before: &glam::Affine3A, now: &glam::Affine3A) {
        if self.may_go() && !before.abs_diff_eq(*now, 0.01) { self.moved_held(part); }
    }

    /// Server: a write at another part of its assembly moved `held`: poses its player sent before count no more if it is a body of its own again.
    #[doc(hidden)]
    pub fn went_along(&mut self, held: InstanceId) {
        if self.grants.contains_key(&held) { self.loosened(held); }
    }

    /// Server: the grant `root` has is no longer good, whatever joints do.
    fn loosened(&mut self, root: InstanceId) {
        if let Some((_, noted)) = self.stood.get_mut(&root) { *noted = Some(Moved::Loose); }
        self.corrections.insert(root, Moved::Loose);
    }

    /// Server: joints took the loose body `root` from `before` to `after`. The player that has it gets a fresh grant with its place, as for a
    /// `CFrame` the server writes, and so does the next one it goes to, once something has read that; none gets one if it is back by then where
    /// the first of these moves found it, which leaves what was noted of it before.
    #[doc(hidden)]
    pub fn root_placed(&mut self, root: InstanceId, before: &glam::Affine3A, after: &glam::Affine3A) {
        /// How far off a pose may be and be taken all the same, in studs and in a rotation's entries
        const NEAR: f32 = 0.01;
        let (first, noted) = self.stood.get(&root).copied().unwrap_or_else(|| (*before, self.corrections.get(&root).copied()));
        if !first.abs_diff_eq(*after, NEAR) {
            self.stood.insert(root, (first, noted));
            self.corrections.insert(root, Moved::Loose);
        } else if self.stood.remove(&root).is_some() {
            match noted {
                Some(noted) => self.corrections.insert(root, noted),
                None => self.corrections.remove(&root),
            };
        }
    }

    /// Server, as it sends a frame: its clients hear of each move that joints made in it, so one that they undo later is another.
    #[doc(hidden)]
    pub fn moves_sent(&mut self) {
        for (_, noted) in self.stood.values_mut() { *noted = Some(Moved::Loose); }
    }

    /// Server: whether joints alone moved `root`, and no player has it from there yet
    #[doc(hidden)]
    pub fn joints_moved(&self, root: InstanceId) -> bool {
        !self.stood.is_empty() && self.stood.contains_key(&root) && self.corrections.get(&root) == Some(&Moved::Loose)
    }

    /// Server: whether the grant `root` has is no longer good for where it is: its player gets a fresh one
    #[doc(hidden)]
    pub fn corrected(&self, root: InstanceId) -> bool {
        matches!(self.corrections.get(&root), Some(Moved::Loose | Moved::Seen))
    }

    /// Server, as a frame ends in which something was held, let go of or shown to clients or hidden from them: what the client of the player's
    /// body `root` has of it from then on. What happened in between it never hears of. `told`: a grant of the frame told a player its place.
    #[doc(hidden)]
    pub fn look(state: &mut State, reflection: &crate::Reflection, root: InstanceId, told: bool) {
        let was = state.ownership.corrections.get(&root).copied();
        if was == Some(Moved::Loose) || state.dom.get(root).is_none() { return; }
        joints::in_kinds::step();
        let of = joints::root_part(state, reflection, root).unwrap_or(root);
        let now = if !joints::is_anchored(state, of) {
            // (held, moved and let go within the frame: a write like any other)
            was.filter(|&was| matches!(was, Moved::Seen | Moved::Placed)).map(|_| Moved::Seen)
        } else if was == Some(Moved::Seen) {
            was
        } else if joints::in_engine::held_on_clients(state, reflection, root) {
            was.filter(|&was| was != Moved::Held).map(|_| Moved::Seen)
        } else {
            // (a grant of this frame told it a place all the same)
            Some(if was == Some(Moved::Placed) && told { Moved::Seen } else { Moved::Unseen })
        };
        match now {
            Some(now) => { state.ownership.corrections.insert(root, now); }
            None => { state.ownership.corrections.remove(&root); }
        }
    }

    /// Server: `root` came off the assembly of `of` and is the root of its own loose one. It goes on with the owner that one has, automatic,
    /// until automatic ownership decides (Studio 0.751: tools/parity/probes/loopback/linked_owner.luau). If a script wrote to that assembly
    /// since they were linked and the server has it for that, it has this one as long.
    #[doc(hidden)]
    pub fn parts(&mut self, root: InstanceId, of: InstanceId) {
        if let Some(&until) = self.taken.get(&of) && self.held.remove(&root).is_some() { self.taken.insert(root, until); }
        let Some(owner) = self.owner(of) else { return };
        if self.manual.contains_key(&root) || self.grants.contains_key(&root) || self.held.contains_key(&root) { return; }
        self.held.insert(root, Some(owner));
        self.seen.insert(root, 0);
        self.deferred = true;
    }

    /// Whether `root` is a player's character (on a client, its own), which hung on another part's assembly as the last frame ended (a
    /// client: after the last step) and is its own now. Its player's client takes no CFrame the server writes until the next step and goes
    /// on from where it was, whether the other part was anchored or loose, and the server's copy follows it, unless the server takes the
    /// character in that frame; it does take one written before it was let go, a frame later, or where its root was its own all along, and
    /// so does any other body (Studio 0.751: tools/parity/probes/loopback/let_go_teleport.luau).
    #[doc(hidden)]
    pub fn let_go(&self, root: InstanceId) -> bool {
        self.hung && self.stepped.iter().any(|&(own, was)| own == root && was != own)
    }

    /// Client: whether the server takes `root`, a copy, back at this frame's end
    #[doc(hidden)]
    pub fn released(&self, root: InstanceId) -> bool {
        self.releasing.iter().any(|&(_, copy)| copy == Some(root))
    }

    /// As a frame ends without a client or without physics: no update takes up what the frame noted about owners, so it ends with the frame. A
    /// body left to automatic ownership is the server's.
    #[doc(hidden)]
    pub fn ends_unsettled(&mut self) {
        self.held.clear();
        self.late.clear();
        self.free.clear();
        self.taken.clear();
        self.seen.clear();
        self.corrections.clear();
        self.stood.clear();
        self.deferred = false;
    }

    #[doc(hidden)]
    pub fn forget(&mut self, id: InstanceId) {
        self.manual.remove(&id);
        self.held.remove(&id);
        self.late.remove(&id);
        self.returning.remove(&id);
        self.transient_velocity.remove(&id);
        self.last.remove(&id);
        self.falling.remove(&id);
        self.local.remove(&id);
        self.corrections.remove(&id);
        self.stood.remove(&id);
        self.buffered.remove(&id);
        self.joined.remove(&id);
        self.seen.remove(&id);
        self.taken.remove(&id);
        self.kept.remove(&id);
        self.linked.remove(&id);
        self.free.remove(&id);
        self.changed.remove(&id);
        self.refused.remove(&id);
        if self.stays == Some(id) {
            self.stays = None;
        }
    }

    /// Client: one of its writes to an input arrived at the server. Whether it was the last on its way there
    #[doc(hidden)]
    pub fn arrived(&mut self, seat: InstanceId, input: Input) -> bool {
        let Some(left) = self.driving.get_mut(&(seat, input)) else { return false };
        *left -= 1;
        let last = *left == 0;
        if last { self.driving.remove(&(seat, input)); }
        last
    }

    /// Client: whether a value the server sends for `name` is older than a write of this client's own that is still on its way there,
    /// which takes its place on the server: the client keeps its own, so both sides end on the same value
    #[inline]
    #[doc(hidden)]
    pub fn outdated_input(&self, id: InstanceId, name: crate::NameId) -> bool {
        !self.driving.is_empty() && self.inputs.is_some_and(|inputs| {
            [Input::Throttle, Input::Steer].into_iter().any(|input| inputs.names[input as usize].contains(&name) && self.driving.contains_key(&(id, input)))
        })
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
        let hung = state.ownership.hung;
        if !state.ownership.may_go() && !hung || state.quiet_write || state.ownership.from_player.is_some() { return; }
        let property = reflection.name(name);
        if !matches!(property, "CFrame" | "Velocity" | "RotVelocity" | "AssemblyLinearVelocity" | "AssemblyAngularVelocity") {
            return;
        }
        let root = joints::grid_root(state, reflection, id);
        if hung && property == "CFrame" && state.ownership.let_go(root) {
            state.ownership.refused.insert(root);
            return;
        }
        if state.ownership.returning.contains(&root) { return; }
        // (an automatic body of a player's goes back to the server for SERVER_WRITE_HOLD frames, and so does an anchored one, which has no
        // set owner any more; a character stays its player's. It is the server's at once, also where a script set that player as its
        // owner a moment before it became automatic, and one that is the server's already isn't held back from a player for that write.
        // Neither does a further write in those frames start them again, whatever else the player has: Studio 0.751,
        // tools/parity/probes/loopback/held_then_written.luau and written_again.luau)
        let set = state.ownership.manual.contains_key(&root) && !joints::is_anchored(state, root);
        if !set && !state.ownership.characters.contains_key(&root) {
            if state.ownership.owner(root).is_none() {
                if property == "CFrame" { state.ownership.moved_held(root); }
                return;
            }
            let until = state.sched.heartbeat_count + SERVER_WRITE_HOLD;
            state.ownership.taken.insert(root, until);
            state.ownership.held.remove(&root);
            state.ownership.late.remove(&root);
            state.ownership.deferred = true;
            return;
        }
        // (a velocity the server writes never reaches the owner: only a teleport is corrected)
        if property != "CFrame" { return; }
        if joints::is_anchored(state, root) || !state.ownership.grants.contains_key(&root) {
            state.ownership.stood.remove(&root);
            return state.ownership.moved_held(root);
        }
        state.ownership.loosened(root);
    }
}

/// The nodes of the place's Studio hierarchy that have a VehicleSeat somewhere below them, whose instances are made as a script looks at them:
/// each with its children that are one or have one
#[derive(Default)]
#[doc(hidden)]
pub struct StudioSeats(FxHashMap<u32, Seated>);

#[derive(Default)]
struct Seated {
    children: Vec<u32>,
    /// Those that are the first child of their name, as an instance the place's files made is found (project/state.rs `studio_node_of`)
    named: FxHashMap<Str, u32>,
}

impl StudioSeats {
    pub fn of(studio: &StudioIndex) -> Self {
        let (mut nodes, mut listed) = (FxHashMap::<u32, Seated>::default(), FxHashSet::default());
        for mut node in studio.nodes_of("VehicleSeat") {
            while listed.insert(node) && let parent @ 1.. = studio.parent(node) {
                nodes.entry(parent).or_default().children.push(node);
                node = parent;
            }
        }
        for (&parent, seated) in &mut nodes {
            let mut names = FxHashSet::default();
            let first = studio.children(parent).iter().filter(|&&child| names.insert(studio.name(child)) && listed.contains(&child));
            seated.named = first.map(|&child| (Str::new(studio.name(child)), child)).collect();
        }
        Self(nodes)
    }

    #[doc(hidden)]
    pub fn is_empty(&self) -> bool { self.0.is_empty() }

    /// `instance`'s node if it has VehicleSeats below it; that of one the place's files made comes from its parent's, `above`.
    fn node(&self, instance: &crate::dom::Instance, above: Option<u32>) -> Option<u32> {
        let node = match instance.studio_node() {
            StudioNode::Node(node) => node,
            StudioNode::Unknown if instance.flags & flags::SCRIPT_CREATED == 0 => *self.0.get(&above?)?.named.get(&instance.name)?,
            _ => return None,
        };
        self.0.contains_key(&node).then_some(node)
    }

    /// [`Self::node`] of `id`, looked up from the nearest instance above it whose node is known
    #[doc(hidden)]
    pub fn node_of(&self, state: &State, id: InstanceId) -> Option<u32> {
        let game = state.project.studio.as_ref().filter(|_| !self.0.is_empty())?.game;
        let (mut at, mut under) = (id, Vec::new());
        let mut node = loop {
            let instance = state.dom.at(at);
            if at == game { break self.0.contains_key(&1).then_some(1) }
            match instance.parent.filter(|_| instance.studio_node() == StudioNode::Unknown && instance.flags & flags::SCRIPT_CREATED == 0) {
                Some(parent) => under.push(std::mem::replace(&mut at, parent)),
                None => break self.node(instance, None),
            }
        };
        while let Some(id) = under.pop() { node = self.node(state.dom.at(id), node) }
        node
    }

    /// What at or below `top` has VehicleSeats below it but not its children of the hierarchy yet, with its node
    #[doc(hidden)]
    pub fn unmade(&self, state: &State, top: InstanceId) -> Vec<(InstanceId, u32)> {
        let mut found = Vec::new();
        if self.is_empty() { return found }
        let mut stack = vec![(top, self.node_of(state, top))];
        while let Some((id, node)) = stack.pop() {
            let instance = state.dom.at(id);
            found.extend(node.filter(|_| instance.flags & flags::MATERIALIZED == 0).map(|node| (id, node)));
            stack.extend(instance.children.iter().rev().map(|&child| (child, self.node(state.dom.at(child), node))));
        }
        found
    }

    /// `node`'s children that are a VehicleSeat or have one below them
    #[doc(hidden)]
    pub fn below(&self, node: u32) -> &[u32] {
        self.0.get(&node).map_or(&[], |seated| &seated.children)
    }
}

/// Client: whether it simulates a body of its server's.
#[doc(hidden)]
pub fn simulates_for_server(state: &State) -> bool {
    state.ownership.client.is_some() && !state.ownership.local.is_empty()
}
