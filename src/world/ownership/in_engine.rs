//! What the crate `engine` has of `world::ownership`, which itself is in `motion`

use super::*;
use crate::dom::{StudioNode, flags};
use crate::project::StudioIndex;
use crate::value::Str;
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
