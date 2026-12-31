//! Network authority for physics-enabled loopback sessions. Each sender names the assembly
//! root in its own DataModel. An ownership change invalidates in-flight motion from the previous grant.
//!
//! A side starts simulating a body at once and stops at the end of its frame: the server steps a body it gives to a
//! player in that frame and grants it at the frame's end ([`end_frame`]), in that frame's messages, and a client steps a
//! body the server takes back through the frame the revocation reaches it. Taking a body applies at once on both sides.
//! SetNetworkOwnershipAuto keeps the body's owner until the frame's end, where automatic ownership takes over.
//!
//! Automatic ownership gives each player its character, and any other free assembly to the player whose character is
//! nearest, within a radius that grows while the player stays ([`AUTO_RADIUS`]). A server script's write of such a body's
//! motion takes it back for three seconds ([`SERVER_WRITE_HOLD`]). The server takes a player's character back when its Humanoid
//! dies and steps the corpse itself, its loose parts too; an NPC's corpse stays with the owner a script gave it
//! (tools/parity/probes/loopback/dead_head_replication.luau, Studio 0.747).
//!
//! A new owner goes on from its own view of the body, and a former one keeps its own last state until the new owner's
//! poses reach it: a grant carries no motion, and a client
//! takes neither the server's stepped pose nor its velocity writes for a body it simulates ([`keeps_own_motion`]). A body
//! handed over at rest in the client's view stays at rest there. Only a CFrame the server writes (a teleport) reaches the
//! owner, with a fresh grant that carries it.
//!
//! With `--receive-buffer` (off by default) each side shows a body the other side owns late, a client behind the server
//! and the server behind the owning client. A side that gives a body away keeps its own last state for a while, and one
//! that takes a body over jumps to the newest motion that had reached it ([`show_buffered`]).
//!
//! Roblox's documentation (physics/network-ownership) gives the server's default ownership and automatic ownership by a
//! character's proximity. Studio 0.751 through our own automation tool (tools/parity/probes/loopback/studio_ownership_grants,
//! studio_ownership_auto and studio_ownership_motion, recordings automation/loopback/studio_ownership_*/20261219T10*)
//! shows the rest that r-engine does here, timed in game time: SetNetworkOwner reads back in the call's frame and
//! SetNetworkOwnershipAuto keeps the owner there; a character is its player's within half a second of LoadCharacter; a
//! server velocity or CFrame write takes an automatic part back in the write's frame for about three seconds, a Color write
//! not at all; a server-owned character ignores its client's Move ([`walk_reaches`]); each side sees the other's body move
//! within a quarter of a second. Not decided by those takes: how far automatic ownership reaches (it varied between
//! sessions), and the exact frame a grant takes effect and the server's awake parts follow it (the takes that count frames
//! are not paced as Studio's are). So [`AUTO_RADIUS`], [`AUTO_GROWTH`], [`AUTO_DELAY`], the frame counts and the buffer's
//! delays are r-engine's own and unverified.

use glam::Vec3;
use rustc_hash::FxHashMap;

use super::{frame, gravity, joints};
use crate::{
    Engine, InstanceId, NameId, State,
    loopback::{Bridge, Side, bridge::{Ids, Msg}, lazy},
    value::Value,
};

#[doc(hidden)]
pub use r_engine_kinds::world::ownership::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::world::ownership::in_engine;
#[doc(hidden)]
pub use r_engine_engine::dispatch::world::ownership::in_services;
use in_kinds::{Grant, Input, Inputs};
pub use in_kinds::{Motion, Packet};
pub use in_engine::Ownership;
pub(crate) use in_services::{keeps_own_motion, remote};

/// `--receive-buffer`: frames a side waits before it shows the other side's motion of a body that has arrived (r-engine's own
/// transit is a frame or less each way). Unverified, as the module notes say.
const CLIENT_DELAY: u64 = 9;
const SERVER_DELAY: u64 = 13;
/// A client shows another player's body about as late as the server does: the server relays it as it shows it
const RELAYED_DELAY: u64 = 3;
/// Frames old the motion is that a side jumps to when it takes a body over: the newest that had reached it then
const CLIENT_TRANSIT: u64 = 4;
const SERVER_TRANSIT: u64 = 5;
/// Frames a side keeps showing its own last state of a body it gave away
const CLIENT_HOLD: u64 = 11;
const SERVER_HOLD: u64 = 17;
/// Automatic ownership by distance: the server gives a free assembly to the player whose character root is nearest while it
/// lies within that player's simulation radius, and takes it back once it does not. The radius grows while the player stays,
/// AUTO_GROWTH studs a frame (about 4.3 a second) up to AUTO_RADIUS_MAX. The numbers are unverified, as the module notes say.
const AUTO_RADIUS: f32 = 15.0;
const AUTO_GROWTH: f32 = 0.0712;
const AUTO_RADIUS_MAX: f32 = 1000.0;
/// Frames a new assembly waits, from the frame the server's scene first lists it (the one after it was made), before a
/// player can get it at that frame's end
const AUTO_DELAY: u64 = 6;

pub(super) fn character(state: &State, engine: &Engine, player: InstanceId) -> Option<InstanceId> {
    state.dom.get(player)?.stored(engine.reflection.name_id("Character")?)?.as_instance()
}

fn humanoid(state: &State, engine: &Engine, model: InstanceId) -> Option<InstanceId> {
    state.dom.find_child_of_class(model, engine.reflection.class_id("Humanoid")?)
}

/// Server: whether a client's movement command reaches its character's Humanoid: only while that player simulates the
/// character's root. A character the server owns (SetNetworkOwner(nil)) ignores its client's Player:Move (Studio 0.751
/// through our own automation tool, three sessions alike: tools/parity/probes/loopback/studio_ownership_auto.luau, recording
/// automation/loopback/studio_ownership_auto/20261219T104414Z-1a19). R_ENGINE_MOVE_NEEDS_OWNER=0 lets it walk such a
/// character as before.
fn walk_reaches(engine: &Engine, state: &mut State, player: InstanceId) -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !crate::env_track::cached(crate::env_track::Key::R_ENGINE_MOVE_NEEDS_OWNER, &ON, |v| v != Some("0")) {
        return true;
    }
    character_body(state, engine, player).is_some_and(|(_, root)| state.ownership.owner(root) == Some(player))
}

fn character_body(state: &mut State, engine: &Engine, player: InstanceId) -> Option<(InstanceId, InstanceId)> {
    let model = character(state, engine, player)?;
    let h = humanoid(state, engine, model)?;
    let part = super::humanoid::root_part(state, &engine.reflection, h)?;
    if !state.dom.is_descendant_of(part, engine.world().workspace) { return None; }
    Some((h, joints::grid_root(state, &engine.reflection, part)))
}

fn snapshot(state: &State, engine: &Engine, root: InstanceId, h: Option<InstanceId>) -> Option<Motion> {
    let obj = state.dom.get(root)?;
    let named = |name| engine.reflection.name_id(name).and_then(|n| obj.stored(n));
    Some(Motion {
        frame: frame::affine_of(named("CFrame")),
        linear: named("AssemblyLinearVelocity").and_then(frame::vector_of).unwrap_or(Vec3::ZERO),
        angular: named("AssemblyAngularVelocity").and_then(frame::vector_of).unwrap_or(Vec3::ZERO),
        state: h.and_then(|id| Some((id, super::humanoid::state_now(state, &engine.reflection, id)?))),
    })
}

fn notify(state: &mut State, root: InstanceId) {
    if let Some(scene) = &mut state.physics {
        scene.ownership_changed(root);
    }
}

fn send(bridge: &Bridge, from: Side, packet: Packet) {
    bridge.send(from, Msg::Physics(Box::new(packet)));
}

/// Server, `--receive-buffer`: tells every client but `owner`'s that `owner` owns `root` from now on (`on`) or no longer does
fn relay(links: &[std::rc::Rc<Bridge>], root: InstanceId, owner: InstanceId, on: bool) {
    for link in links.iter().filter(|b| connected_player(b).is_some_and(|player| player != owner)) {
        send(link, Side::Server, Packet::Relayed { root, on });
    }
}

fn connected_player(bridge: &Bridge) -> Option<InstanceId> {
    if bridge.joined.get() && !bridge.left.get() && !bridge.cut.get() {
        bridge.player.get().map(|(player, _)| player)
    } else {
        None
    }
}

#[doc(hidden)]
#[inline]
pub fn update(engine: &Engine) {
    assign(engine, false);
}

/// The end of a side's frame, after its Heartbeat and before its messages go out ([`crate::scheduler::step_one`]): automatic
/// ownership takes over the bodies given back to it, the server grants the bodies it stepped this frame for a player, a
/// client lets go of the bodies the server took back. A client's VehicleSeat inputs go out too.
#[doc(hidden)]
pub fn end_frame(engine: &Engine) {
    drive(engine);
    if !engine.options.physics {
        return;
    }
    {
        let mut state = engine.state.borrow_mut();
        let ownership = &mut state.ownership;
        if !ownership.deferred && ownership.held.is_empty() && ownership.releasing.is_empty() && ownership.returning.is_empty() {
            return;
        }
        for root in ownership.returning.drain() {
            // Reanchoring may already have cleared the manual assignment.
            if let Some(owner) = ownership.manual.get_mut(&root) { *owner = None; }
        }
        ownership.held.clear();
    }
    let Some(endpoint) = engine.loopback() else { return };
    if endpoint.side != Side::Client {
        assign(engine, true);
        return;
    }
    // (the former owner keeps its own last state: the server's poses take over from the next frame)
    let mut state = engine.state.borrow_mut();
    let releasing = std::mem::take(&mut state.ownership.releasing);
    let ids = endpoint.bridge.ids.borrow();
    for (root, _) in releasing {
        state.ownership.incoming.remove(&root);
        if let Some(copy) = ids.to_client.get(root).filter(|&p| state.dom.get(p).is_some()) {
            state.ownership.last.remove(&copy);
            state.ownership.falling.remove(&copy);
            state.ownership.transient_velocity.remove(&copy);
            state.ownership.local.remove(&copy);
            // (`--receive-buffer`: the server's motion shows CLIENT_HOLD frames on)
            if state.ownership.receive_buffer {
                let hold_until = state.sched.heartbeat_count + 1 + CLIENT_HOLD;
                state.ownership.buffered.entry(copy).or_default().hold_until = hold_until;
            }
            notify(&mut state, copy);
        }
    }
}

/// Both sides, as they are linked: what a VehicleSeat's inputs are called
#[doc(hidden)]
pub fn name_inputs(engine: &Engine) {
    let mut state = engine.state.borrow_mut();
    state.ownership.inputs = named_inputs(&engine.reflection);
    state.ownership.studio_seats = state.project.studio.as_ref().map(|studio| in_engine::StudioSeats::of(&studio.index)).unwrap_or_default();
}

/// Client, as it is linked: counts its VehicleSeats from now on, while it has next to nothing. In a place without one a removal then looks
/// for none ([`taken_out`]).
#[doc(hidden)]
pub fn count_seats(client: &Engine) {
    if let Some(class) = client.reflection.class_id("VehicleSeat") {
        client.state.borrow_mut().dom.count_of_class(class);
    }
}

fn named_inputs(reflection: &crate::Reflection) -> Option<Inputs> {
    let pair = |float, whole| Some([reflection.name_id(float)?, reflection.name_id(whole)?]);
    Some(Inputs {
        class: reflection.class_id("VehicleSeat")?,
        names: [pair("ThrottleFloat", "Throttle")?, pair("SteerFloat", "Steer")?],
    })
}

/// Client: hears its scripts write `ThrottleFloat` or `SteerFloat` (`Throttle` and `Steer` write them too), the only properties of a
/// VehicleSeat found to reach the server from a client, whoever sits there and whoever moves it, for [`drive`]
/// (Studio 0.751: tools/parity/probes/loopback/studio_vehicle_seat_input.luau).
#[doc(hidden)]
pub fn watch_inputs(client: &Engine) {
    name_inputs(client);
    let Some(inputs) = client.state.borrow().ownership.inputs else { return };
    let [[throttle, _], [steer, _]] = inputs.names;
    client.hooks.borrow_mut().add_non_motion_hook(&[throttle, steer], Box::new(move |state, seat, name| {
        let input = (seat, if name == steer { Input::Steer } else { Input::Throttle });
        let ownership = &mut state.ownership;
        if ownership.inputs.is_some() && !ownership.writing_replica_property && !ownership.unheard.contains(&seat) { ownership.driven.push(input); }
    }));
}

/// Client: the server has taken `copy` out of the containers. From now on it hears nothing of the inputs of the VehicleSeats that are in the
/// client's own copy of it at this moment, wherever the client puts them after it, until each comes back into the containers
/// (`Told::Back`); nor of a write of this frame that hasn't gone out yet (one made in a call that came
/// with it). It still hears those of one the client had moved out of there before, and of one the client moves in later (Studio 0.751:
/// tools/parity/probes/loopback/studio_vehicle_seat_input.luau). A seat of the place's Studio hierarchy is one of them whether a message has
/// named it or not, and as it is made if no script had looked at it yet (loopback/lazy.rs `materialized`); one the client's scripts made drives
/// nothing anyway.
#[doc(hidden)]
pub fn taken_out(state: &mut State, ids: &Ids, lazy: &lazy::Lazy, copy: InstanceId) {
    let Some(class) = state.ownership.inputs.map(|inputs| inputs.class) else { return };
    let unmade = state.ownership.studio_seats.unmade(state, copy);
    state.ownership.unheard.extend(unmade.into_iter().map(|(id, _)| id));
    if state.dom.count_of_class(class) == 0 { return }
    let mut seats = state.dom.descendants_where(copy, |instance| instance.class == class);
    if state.dom.at(copy).class == class { seats.push(copy) }
    for seat in seats.into_iter().filter(|&seat| ids.to_server.get(seat).is_some() || lazy.origin.contains_key(&seat)) {
        state.ownership.unheard.insert(seat);
        state.ownership.driven.drop_seat(seat);
    }
}

/// Client: `copy`, the place's Studio hierarchy's `node`, came back into the containers, and its server has made nothing of the hierarchy below it
/// yet. What the client makes there from now on is heard, and so are the VehicleSeats it has made there, wherever it put them and also if it has
/// destroyed the folder they were in since, once they have a new one's inputs (`Told::Back`): these.
#[doc(hidden)]
pub fn came_back(state: &mut State, lazy: &lazy::Lazy, copy: InstanceId, node: u32) -> Vec<InstanceId> {
    let Some(class) = state.ownership.inputs.map(|inputs| inputs.class) else { return Vec::new() };
    let (mut seats, mut stack) = (Vec::new(), vec![(copy, node)]);
    while let Some((id, node)) = stack.pop() {
        if let Some(class_of) = state.dom.get(id).filter(|instance| instance.flags & crate::dom::flags::DESTROYED == 0).map(|instance| instance.class) {
            state.ownership.unheard.remove(&id);
            if id != copy && class_of == class { seats.push(id) }
        }
        stack.extend(state.ownership.studio_seats.below(node).iter().rev().filter_map(|&child| Some((*lazy.made.get(&(id, child))?, child))));
    }
    seats
}

/// Sets an input's float, and the whole number that goes with it
fn set_input(engine: &Engine, state: &mut State, seat: InstanceId, names: [NameId; 2], float: f64) {
    let hooks = engine.hooks.borrow();
    for (name, value) in names.into_iter().zip([float, Input::whole(float)]) {
        crate::instance::raw_set(state, &engine.reflection, &hooks, seat, name, Value::Number(value));
    }
}

/// Server: takes a client's write to an input of its copy `copy` of a VehicleSeat, wherever the server has the seat by now: the client sends
/// none once it has heard that the server took the seat out ([`taken_out`]). The float it took.
fn receive_drive(engine: &Engine, bridge: &Bridge, copy: InstanceId, input: Input, value: f64) -> Option<f64> {
    let (player, _) = bridge.player.get().filter(|_| !bridge.cut.get() && !bridge.left.get())?;
    let endpoint = engine.loopback()?;
    let seat = match bridge.ahead() {
        true if !lazy::write_arrives(engine, &endpoint, copy) => return None,
        true => lazy::to_server_here(engine, &endpoint, copy),
        false => bridge.ids.borrow().to_server.get(copy),
    }?;
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let inputs = state.ownership.inputs?;
    if state.dom.get(seat).is_none_or(|instance| instance.class != inputs.class || instance.flags & crate::dom::flags::DESTROYED != 0) { return None }
    let value = value.clamp(-1.0, 1.0);
    // (its author hears no echo)
    state.ownership.from_player = Some(player);
    set_input(engine, state, seat, inputs.names[input as usize], value);
    state.ownership.from_player = None;
    Some(value)
}

/// Client: one of its writes to an input arrived. After the last one its copy has what the server took (its own write already, unless it
/// wrote the copy again while the server had it away). One the server hears nothing of by now keeps what the client wrote until it is put back.
fn drove(engine: &Engine, seat: InstanceId, input: Input, taken: Option<f64>) {
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    if !state.ownership.arrived(seat, input) || state.ownership.unheard.contains(&seat) { return }
    let (Some(taken), Some(inputs)) = (taken, state.ownership.inputs) else { return };
    let names = inputs.names[input as usize];
    if state.dom.get(seat).and_then(|_| state.dom.number(seat, names[0])).is_none_or(|own| own == taken || own.is_nan() && taken.is_nan()) { return }
    state.ownership.writing_replica_property = true;
    set_input(engine, state, seat, names, taken);
    state.ownership.writing_replica_property = false;
}

/// Client: the inputs its scripts wrote this frame go to the server, each as it is now, but for those it hears nothing of ([`taken_out`]).
/// Those of a seat the client took out of its own Workspace go too (Studio 0.751: tools/parity/probes/loopback/studio_vehicle_seat_input.luau).
/// A client that is cut off (its player's Kick) or has left sends no more and forgets them: no answer comes.
fn drive(engine: &Engine) {
    if engine.state.borrow().ownership.inputs.is_none() { return }
    let Some(endpoint) = engine.loopback().filter(|endpoint| endpoint.side == Side::Client) else { return };
    let bridge = &endpoint.bridge;
    if bridge.cut.get() || bridge.left.get() { return engine.state.borrow_mut().ownership.retire_inputs() }
    if engine.state.borrow().ownership.driven.is_empty() { return }
    let mut driven = std::mem::take(&mut engine.state.borrow_mut().ownership.driven);
    for (seat, input) in driven.iter() {
        let named = bridge.ids.borrow().to_server.get(seat).is_some();
        let value = {
            let state = engine.state.borrow();
            let Some(inputs) = state.ownership.inputs.filter(|_| state.dom.get(seat).is_some()) else { continue };
            state.dom.number(seat, inputs.names[input as usize][0])
        };
        // (it may have no counterpart yet: it is paired now, or as the write arrives, as what a remote names is)
        let known = named || match bridge.ahead() {
            true => endpoint.lazy.borrow().origin.contains_key(&seat),
            false => engine.peer_server().is_some_and(|(_, server)| lazy::write_arrives(&server, &endpoint, seat)) && lazy::to_server(engine, &endpoint, seat).is_some(),
        };
        let Some(value) = value.filter(|_| known) else { continue };
        *engine.state.borrow_mut().ownership.driving.entry((seat, input)).or_default() += 1;
        send(bridge, Side::Client, Packet::Drive { seat, input, value });
    }
    driven.clear();
    engine.state.borrow_mut().ownership.driven = driven;
}

/// `--receive-buffer`, at a side's receive point: the remote bodies' motion that is due shows, a client's after CLIENT_DELAY
/// frames and the server's after SERVER_DELAY, unless the side still holds its own last state of the body.
#[doc(hidden)]
pub fn show_buffered(engine: &Engine) {
    if !engine.options.physics {
        return;
    }
    let mut state = engine.state.borrow_mut();
    if state.ownership.buffered.is_empty() {
        return;
    }
    let now = state.sched.heartbeat_count;
    let mut buffered = std::mem::take(&mut state.ownership.buffered);
    let hooks = engine.hooks.borrow();
    let link = state.ownership.client.as_ref().and_then(std::rc::Weak::upgrade).filter(|_| !state.ownership.relayed.is_empty());
    for (&root, body) in buffered.iter_mut() {
        if now < body.hold_until {
            continue;
        }
        let relayed = link.as_ref().is_some_and(|link| link.ids.borrow().to_server.get(root).is_some_and(|id| state.ownership.relayed.contains(&id)));
        let delay = if relayed { RELAYED_DELAY } else { CLIENT_DELAY };
        while body.writes.front().is_some_and(|&(at, ..)| at + delay <= now) {
            let (_, part, name, value) = body.writes.pop_front().expect("a due write");
            show_write(&mut state, &engine.reflection, &hooks, part, name, value);
        }
        while body.poses.front().is_some_and(|&(at, ..)| at + SERVER_DELAY <= now) {
            let (_, player, serial, motion) = body.poses.pop_front().expect("a due pose");
            if owns(&state, root, player, serial) {
                apply_pose(engine, &mut state, player, root, motion);
            }
        }
    }
    buffered.retain(|_, body| now < body.hold_until || !body.writes.is_empty() || !body.poses.is_empty());
    state.ownership.buffered = buffered;
}

/// Client: a buffered physics move of `part`, unless the part is gone or this client simulates its body by now
fn show_write(state: &mut State, reflection: &crate::Reflection, hooks: &crate::Hooks, part: InstanceId, name: NameId, value: Value) {
    if state.dom.get(part).is_none_or(|instance| instance.flags & crate::dom::flags::DESTROYED != 0)
        || keeps_own_motion(state, reflection, part, name, true)
    {
        return;
    }
    state.ownership.writing_replica_property = true;
    crate::instance::raw_set_unsignalled(state, reflection, hooks, part, name, value);
    state.ownership.writing_replica_property = false;
}

/// Server: whether `player` still holds grant `serial` of `root`, so its poses move the body
fn owns(state: &State, root: InstanceId, player: InstanceId, serial: u64) -> bool {
    state.ownership.grants.get(&root) == Some(&Grant { player, serial })
        && !state.ownership.corrections.contains(&root)
        && state.ownership.owner(root) == Some(player)
}

/// Server: an owner's pose of `root` (and the state of the Humanoid it carries), unless the body can take none
fn apply_pose(engine: &Engine, state: &mut State, player: InstanceId, root: InstanceId, motion: Motion) {
    if state.dom.get(root).is_none()
        || !state.dom.is_descendant_of(root, engine.world().workspace)
        || joints::root_part(state, &engine.reflection, root) != Some(root)
        || joints::is_anchored(state, root)
        || !motion.frame.is_finite()
        || !motion.linear.is_finite()
        || !motion.angular.is_finite()
    {
        return;
    }
    state.ownership.from_player = Some(player);
    gravity::receive_motion(engine, state, root, motion.frame, motion.linear, motion.angular);
    state.ownership.from_player = None;
    // A held body does not step here. Test the accepted pose against the server's own fall plane
    // and take out the server's assembly in its normal removal pass.
    if let Some(scene) = &state.physics
        && scene.fallen.height(state, engine.world().workspace).is_some_and(|height| motion.frame.translation.y < height) {
        let parts = joints::assembly_parts(state, &engine.reflection, root);
        state.physics.as_mut().expect("installed physics state").fallen.parts.extend_from_slice(&parts);
    }
    if let Some((h, to)) = motion.state
        && let Some(part) = super::humanoid::root_part(state, &engine.reflection, h)
        && joints::grid_root(state, &engine.reflection, part) == root {
        super::humanoid::receive_state(engine, state, h, to);
    }
}

/// Server: automatic ownership by distance ([`AUTO_RADIUS`]). A free assembly in the Workspace that is no character, was
/// first seen [`AUTO_DELAY`] frames ago or more and is not one a server write took back goes to the player whose character
/// root is nearest, if it lies within that player's radius (`players`: each connected player's join frame). The parts of `corpses`,
/// the players' dead characters, go to no one.
fn by_distance(
    engine: &Engine,
    state: &mut State,
    players: &FxHashMap<InstanceId, u64>,
    corpses: &[InstanceId],
    wanted: &mut FxHashMap<InstanceId, InstanceId>,
) {
    let now = state.sched.heartbeat_count;
    let cframe = engine.reflection.name_id("CFrame");
    let centres: Vec<(InstanceId, Vec3, f32)> = state
        .ownership
        .characters
        .iter()
        .map(|(&root, &player)| {
            let at = Vec3::from(frame::affine_of(cframe.and_then(|name| state.dom.get(root)?.stored(name))).translation);
            let since = players.get(&player).copied().unwrap_or(now);
            (player, at, (AUTO_RADIUS + AUTO_GROWTH * now.saturating_sub(since) as f32).min(AUTO_RADIUS_MAX))
        })
        .collect();
    state.ownership.taken.retain(|_, until| *until > now);
    let before = std::mem::take(&mut state.ownership.seen);
    let mut seen = FxHashMap::with_capacity_and_hasher(before.len(), Default::default());
    if let Some(scene) = state.physics.as_ref() {
        // (a body a player has stays in the list: the server installs it fixed, but it is no anchored one)
        for (root, at) in scene.assembly_roots(engine.world().workspace) {
            if joints::is_anchored(state, root) {
                continue;
            }
            let first = *seen.entry(root).or_insert_with(|| before.get(&root).copied().unwrap_or(now));
            if now < first + AUTO_DELAY || state.ownership.characters.contains_key(&root) || state.ownership.taken.contains_key(&root) {
                continue;
            }
            if corpses.iter().any(|&model| state.dom.is_descendant_of(root, model)) {
                continue;
            }
            let nearest = centres
                .iter()
                .map(|&(player, centre, radius)| (player, centre.distance(at), radius))
                .filter(|&(_, distance, radius)| distance <= radius)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((player, _, _)) = nearest {
                wanted.insert(root, player);
            }
        }
    }
    state.ownership.seen = seen;
}

fn assign(engine: &Engine, frame_end: bool) {
    let Some(endpoint) = engine.loopback() else { return };
    let mut state = engine.state.borrow_mut();
    if endpoint.side == Side::Client {
        let ids = endpoint.bridge.ids.borrow();
        if state.ownership.incoming.len() == state.ownership.local.len()
            && state
                .ownership
                .incoming
                .iter()
                .all(|(root, serial)| ids.to_client.get(*root).is_some_and(|id| state.ownership.local.get(&id) == Some(serial)))
        {
            return;
        }
        let wanted = state
            .ownership
            .incoming
            .iter()
            .filter_map(|(&root, &serial)| Some((ids.to_client.get(root)?, serial)))
            .collect::<FxHashMap<_, _>>();
        if wanted != state.ownership.local {
            let previous = std::mem::replace(&mut state.ownership.local, wanted);
            let changed: Vec<_> = previous
                .keys()
                .chain(state.ownership.local.keys())
                .copied()
                .filter(|root| previous.get(root) != state.ownership.local.get(root))
                .collect();
            for root in changed {
                state.ownership.last.remove(&root);
                state.ownership.falling.remove(&root);
                notify(&mut state, root);
            }
        }
        return;
    }
    let links = endpoint.links.borrow();
    let now = state.sched.heartbeat_count;
    state.ownership.characters.clear();
    let mut players = FxHashMap::default();
    let mut corpses = Vec::new();
    for player in links.iter().filter_map(|b| connected_player(b)) {
        players.insert(player, *state.ownership.joined.entry(player).or_insert(now));
        if let Some((h, root)) = character_body(&mut state, engine, player) {
            if super::humanoid::is_dead(&state, h) {
                corpses.extend(character(&state, engine, player));
            } else if !joints::is_anchored(&state, root) {
                state.ownership.characters.insert(root, player);
            }
        }
    }
    state.ownership.joined.retain(|player, _| players.contains_key(player));
    // (an assembly anchored on its own loses its set owner and is automatic once it is loose again; one of a mechanism keeps it for
    // then: Roblox's documentation, physics/network-ownership "Assembly ownership")
    let set: Vec<InstanceId> = state.ownership.manual.keys().copied().collect();
    for root in set {
        if state.dom.get(root).is_none() {
            continue;
        }
        let now = joints::root_part(&mut state, &engine.reflection, root).unwrap_or(root);
        if joints::is_anchored(&state, now) && super::parts::mechanism_roots(&mut state, &engine.reflection, root).len() <= 1 {
            state.ownership.manual.remove(&root);
        }
    }
    let mut wanted = std::mem::take(&mut state.ownership.desired);
    wanted.clear();
    by_distance(engine, &mut state, &players, &corpses, &mut wanted);
    wanted.extend(&state.ownership.characters);
    for (&root, &owner) in state.ownership.manual.iter().chain(&state.ownership.held) {
        if let Some(player) = owner {
            wanted.insert(root, player);
        } else {
            wanted.remove(&root);
        }
    }
    wanted.retain(|root, player| {
        state.dom.get(*root).is_some()
            && state.dom.is_descendant_of(*root, engine.world().workspace)
            && !joints::is_anchored(&state, *root)
            && links.iter().any(|b| connected_player(b) == Some(*player))
    });
    let mut grants = std::mem::take(&mut state.ownership.grants);
    let mut moved = Vec::new();
    grants.retain(|&root, grant| {
        if wanted.get(&root) == Some(&grant.player) {
            return true;
        }
        // (`--receive-buffer`: the server goes on from the newest pose that had reached it SERVER_TRANSIT frames ago)
        if let Some(body) = state.ownership.buffered.remove(&root)
            && !state.ownership.corrections.contains(&root) {
            let now = state.sched.heartbeat_count;
            for (at, player, serial, motion) in body.poses {
                if at + SERVER_TRANSIT <= now && player == grant.player && serial == grant.serial {
                    apply_pose(engine, &mut state, player, root, motion);
                }
            }
        }
        if let Some(link) = links.iter().find(|b| connected_player(b) == Some(grant.player)) {
            send(link, Side::Server, Packet::Grant { root, serial: None, motion: None });
        }
        if state.ownership.receive_buffer {
            relay(&links, root, grant.player, false);
        }
        notify(&mut state, root);
        moved.push(root);
        false
    });
    state.ownership.deferred = false;
    let mut given = Vec::new();
    for (&root, &player) in &wanted {
        if grants.contains_key(&root) && !state.ownership.corrections.contains(&root) {
            continue;
        }
        // (a body the server steps goes to its player at the frame's end; one passing between players goes at once, and
        // so does one the server has not stepped yet, so it never counts in the server's awake parts. Source of the deferral:
        // two Studio 0.751 sessions of our own automation tool, the frame-counting first version of
        // tools/parity/probes/loopback/studio_ownership_grants.luau, recordings
        // automation/loopback/studio_ownership_grants/20261218T172549Z-3469 and 20261218T173057Z-ca2b: the server counted a
        // part it gave a player in GetNumAwakeParts through that frame and one Heartbeat more, where r-engine stops at the
        // next Heartbeat. The exact count is unverified: those takes count frames, which the simulator does not pace as Studio does.)
        if !frame_end && !grants.contains_key(&root) && !moved.contains(&root)
            && state.physics.as_ref().is_some_and(|scene| scene.stepped(root)) {
            state.ownership.deferred = true;
            continue;
        }
        // (a new owner goes on from its own view; a teleport the server wrote goes with the fresh grant)
        let motion = if grants.contains_key(&root) { snapshot(&state, engine, root, None) } else { None };
        // (`--receive-buffer`: a body the server gives away keeps the server's last state SERVER_HOLD frames)
        if state.ownership.receive_buffer && !grants.contains_key(&root) {
            if !moved.contains(&root) {
                let hold_until = state.sched.heartbeat_count + 1 + SERVER_HOLD;
                state.ownership.buffered.entry(root).or_default().hold_until = hold_until;
            }
            relay(&links, root, player, true);
        }
        state.ownership.next += 1;
        let serial = state.ownership.next;
        grants.insert(root, Grant { player, serial });
        given.push(root);
        let link = links.iter().find(|b| connected_player(b) == Some(player)).expect("connected owner");
        send(link, Side::Server, Packet::Grant { root, serial: Some(serial), motion });
        notify(&mut state, root);
    }
    state.ownership.corrections.clear();
    state.ownership.grants = grants;
    state.ownership.desired = wanted;
    for root in given {
        super::physics::events::reports::hand_over(engine, &mut state, root);
    }
}

pub(super) fn restore_velocities(state: &mut State, reflection: &crate::Reflection) {
    if state.ownership.transient_velocity.is_empty() {
        return;
    }
    let mut pending = std::mem::take(&mut state.ownership.transient_velocity);
    for (root, (linear, spin)) in pending.drain() {
        if state.dom.get(root).is_some() {
            gravity::restore_replica_velocity(state, reflection, root, linear, spin);
        }
    }
    state.ownership.transient_velocity = pending;
}

/// Client: the Humanoid each of the `bodies` it moves carries, whose state goes to the server with the body's pose: its own
/// character's, else an NPC's. So an NPC that dies on the client of a lost neck is dead on the server too, and the server's Health
/// 0 comes back (Studio 0.747: tools/parity/probes/loopback/neck_lost_replication.luau).
fn carried(state: &mut State, engine: &Engine, bodies: &FxHashMap<InstanceId, u64>) -> FxHashMap<InstanceId, InstanceId> {
    let mut found = FxHashMap::default();
    for (body, h) in super::humanoid::moved_by(state, &engine.reflection, bodies) {
        found.entry(body).or_insert(h);
    }
    if let Some(player) = engine.world().local_player
        && let Some((h, body)) = character_body(state, engine, player) {
        found.insert(body, h);
    }
    found
}

/// Studio 0.751, automation/paired/fall_crossing285/2026-12-29-190026-a144d3:
/// a player-owned root or loose part below the plane moved through one more PostSimulation,
/// then kept that pose until the server removed it. If the server cannot take over, it
/// still gets the first crossing after that last local step.
pub(crate) fn client_fall(engine: &Engine, state: &mut State, root: InstanceId, height: f32) -> bool {
    let Some(&serial) = state.ownership.local.get(&root) else { return false };
    let Some(link) = state.ownership.client.as_ref().and_then(std::rc::Weak::upgrade) else { return false };
    if link.cut.get() || link.left.get() { return false; }
    let Some(body) = link.ids.borrow().to_server.get(root) else { return false };
    if state.ownership.incoming.get(&body) != Some(&serial) { return false; }
    // A revocation already in flight ends local simulation at this frame's end.
    if state.ownership.releasing.iter().any(|&(id, _)| id == body) { return true; }
    let Some(current) = snapshot(state, engine, root, None) else { return false };
    if !current.frame.is_finite() || !current.linear.is_finite() || !current.angular.is_finite()
        || current.frame.translation.y >= height || current.linear.y >= 0.0 {
        return false;
    }
    if let Some(&(grant, motion)) = state.ownership.falling.get(&root)
        && grant == serial {
        send(&link, Side::Client, Packet::Pose { root, serial, motion, fallen: Some(body) });
        state.ownership.releasing.push((body, Some(root)));
    } else {
        send(&link, Side::Client, Packet::Crossing { root, serial, y: current.frame.translation.y });
        state.ownership.falling.insert(root, (serial, current));
    }
    true
}

/// The last pose of a falling assembly must leave before the parts do. By finish_step
/// the root is outside the Workspace, and the server would keep the previous pose forever.
pub(crate) fn send_fallen(engine: &Engine, parts: &[InstanceId]) {
    let Some(endpoint) = engine.loopback() else { return };
    if endpoint.side != Side::Client { return; }
    let state = engine.state.borrow();
    for &root in parts {
        if let Some(&serial) = state.ownership.local.get(&root)
            && let Some(motion) = snapshot(&state, engine, root, None) {
            let fallen = endpoint.bridge.ids.borrow().to_server.get(root);
            send(&endpoint.bridge, Side::Client, Packet::Pose { root, serial, motion, fallen });
        }
    }
}

pub(crate) fn finish_step(engine: &Engine) {
    let Some(endpoint) = engine.loopback() else { return };
    if endpoint.side != Side::Client {
        return;
    }
    let mut state = engine.state.borrow_mut();
    if state.ownership.local.is_empty() {
        super::physics::events::reports::send(engine, &mut state, &endpoint.bridge, &FxHashMap::default());
        return;
    }
    let roots = std::mem::take(&mut state.ownership.local);
    let humanoids = carried(&mut state, engine, &roots);
    for (&root, &serial) in &roots {
        if state.dom.get(root).is_none() || !state.dom.is_descendant_of(root, engine.world().workspace) || joints::is_anchored(&state, root) {
            state.ownership.falling.remove(&root);
            continue;
        }
        let Some(current) = snapshot(&state, engine, root, humanoids.get(&root).copied()) else { continue };
        if state.ownership.falling.contains_key(&root) {
            // Neither the first crossing nor the client's extra motion is an ordinary pose.
            if state.physics.as_ref().and_then(|scene| scene.fallen.height(&state, engine.world().workspace))
                .is_some_and(|height| current.frame.translation.y < height) {
                continue;
            }
            state.ownership.falling.remove(&root);
        }
        if state.ownership.last.get(&root) != Some(&current) {
            send(&endpoint.bridge, Side::Client, Packet::Pose { root, serial, motion: current, fallen: None });
            state.ownership.last.insert(root, current);
        }
    }
    super::physics::events::reports::send(engine, &mut state, &endpoint.bridge, &roots);
    state.ownership.local = roots;
}

pub(super) fn walk(engine: &Engine, state: &State, id: InstanceId, direction: Vec3, strength: f32) {
    let Some(endpoint) = engine.loopback() else { return };
    if endpoint.side != Side::Client {
        return;
    }
    let Some(player) = engine.world().local_player else { return };
    if character(state, engine, player).and_then(|m| humanoid(state, engine, m)) == Some(id) {
        send(&endpoint.bridge, Side::Client, Packet::Walk { humanoid: id, direction, strength });
    }
}

/// Client: tells the server that Humanoid `id` jumped off its seat; whether it is the local player's.
pub(super) fn leave_seat(engine: &Engine, state: &State, id: InstanceId) -> bool {
    let Some(endpoint) = engine.loopback().filter(|endpoint| endpoint.side == Side::Client) else { return false };
    let Some(player) = engine.world().local_player else { return false };
    let own = character(state, engine, player).and_then(|m| humanoid(state, engine, m)) == Some(id);
    if own {
        send(&endpoint.bridge, Side::Client, Packet::LeaveSeat { humanoid: id });
    }
    own
}

/// Client: the grant under which it says that `model` touches `seat`, with the copy of the body's root, if `model` is the local player's
/// character. `mover` is the root here of the body that decides it, the character's or an anchored one's seat's.
pub(super) fn board_under(engine: &Engine, state: &mut State, mover: InstanceId, model: InstanceId, seat: InstanceId) -> Option<(InstanceId, u64)> {
    if engine.world().local_player.and_then(|player| character(state, engine, player)) != Some(model) { return None; }
    // (what only this client welded on can be the root here, or a body of another grant: the character's own part or the seat goes first)
    let parts = joints::assembly_parts(state, &engine.reflection, mover);
    let first = |part: &&InstanceId| state.dom.at(**part).parent == Some(model) || **part == seat;
    let local = &state.ownership.local;
    parts.iter().filter(first).chain([&mover]).chain(parts.iter()).find_map(|part| Some((*part, *local.get(part)?)))
}

/// Client: tells the server that its character `model` touched a seat. The server only goes by it under the grant of now.
pub(super) fn board(engine: &Engine, model: InstanceId, word: u64, told: &super::physics::humanoid::seat::Told) {
    let Some(endpoint) = engine.loopback().filter(|endpoint| endpoint.side == Side::Client) else { return };
    let (root, serial) = told.under;
    send(&endpoint.bridge, Side::Client, Packet::Board { root, serial, character: model, humanoid: told.humanoid, seat: told.seat, word });
}

#[doc(hidden)]
pub fn receive(engine: &Engine, bridge: &Bridge, side: Side, msg: &Packet) {
    match *msg {
        Packet::Drive { seat, input, value } if side == Side::Server => {
            let taken = receive_drive(engine, bridge, seat, input, value);
            return send(bridge, Side::Server, Packet::Driven { seat, input, taken });
        }
        Packet::Driven { seat, input, taken } if side == Side::Client => return drove(engine, seat, input, taken),
        _ => {}
    }
    if !engine.options.physics || bridge.cut.get() || bridge.left.get() {
        return;
    }
    let mut state = engine.state.borrow_mut();
    if let Packet::Relayed { root, on } = *msg {
        if side == Side::Client && on {
            state.ownership.relayed.insert(root);
        } else if side == Side::Client {
            state.ownership.relayed.remove(&root);
        }
        return;
    }
    if let Packet::Heard { word } = *msg {
        if side == Side::Client { super::physics::humanoid::seat::heard(&mut state, word); }
        return;
    }
    if let Packet::Grant { root, serial, motion } = *msg {
        if side == Side::Client {
            // (a revocation waits for the frame's end: the client still steps the body in this frame)
            let Some(serial) = serial else {
                let copy = bridge.ids.borrow().to_client.get(root);
                state.ownership.releasing.push((root, copy));
                return;
            };
            state.ownership.releasing.retain(|&(released, _)| released != root);
            state.ownership.incoming.insert(root, serial);
            if let Some(copy) = bridge.ids.borrow().to_client.get(root).filter(|&p| state.dom.get(p).is_some()) {
                state.ownership.last.remove(&copy);
                state.ownership.falling.remove(&copy);
                state.ownership.transient_velocity.remove(&copy);
                // (`--receive-buffer`: the new owner jumps from its late view to the newest motion that had reached it
                // CLIENT_TRANSIT frames ago)
                if let Some(body) = state.ownership.buffered.remove(&copy) {
                    let now = state.sched.heartbeat_count;
                    let hooks = engine.hooks.borrow();
                    for (at, part, name, value) in body.writes {
                        if at + CLIENT_TRANSIT <= now {
                            show_write(&mut state, &engine.reflection, &hooks, part, name, value);
                        }
                    }
                }
                state.ownership.local.insert(copy, serial);
                if let Some(m) = motion {
                    gravity::receive_motion(engine, &mut state, copy, m.frame, m.linear, m.angular);
                }
                notify(&mut state, copy);
            }
        }
        return;
    }
    if side != Side::Server {
        return;
    }
    let Some((player, _)) = bridge.player.get() else { return };
    let ids = bridge.ids.borrow();
    match *msg {
        Packet::Crossing { root: copy, serial, y } => {
            // Studio 0.751, automation/paired/fall_higher295/2026-12-29-191907-cf2fc7:
            // by the first below-plane marker the explicitly assigned body belonged to the server,
            // still above the plane. Teleporting it then kept it alive and server-owned.
            let Some(root) = ids.to_server.get(copy) else { return };
            if ids.to_client.get(root) != Some(copy) || !owns(&state, root, player, serial)
                || state.ownership.manual.get(&root) != Some(&Some(player))
                || state.dom.get(root).is_none() || !state.dom.is_descendant_of(root, engine.world().workspace)
                || joints::root_part(&mut state, &engine.reflection, root) != Some(root)
                || joints::is_anchored(&state, root) {
                return;
            }
            let Some(plane) = state.physics.as_ref().and_then(|scene| scene.fallen.height(&state, engine.world().workspace)) else { return };
            if !y.is_finite() || y >= plane { return; }
            // The grant still fixes the body in the server's simulation this frame. At its
            // end assign revokes it, so the server steps from its last received pose next frame.
            if !state.ownership.receive_buffer
                && let Some(previous) = snapshot(&state, engine, root, None)
                && previous.frame.is_finite() && previous.linear.is_finite() && previous.angular.is_finite()
                && previous.frame.translation.y >= plane && previous.linear.y < 0.0 {
                state.ownership.returning.insert(root);
            }
        }
        Packet::Pose { root, serial, motion, fallen } => {
            // Collection forgets the client's mapping while the final pose is in flight.
            // The server still has its half of the same pair until it frees or replaces the copy.
            let Some(root) = ids.to_server.get(root).or_else(|| {
                fallen.filter(|&body| ids.to_client.get(body) == Some(root) && state.ownership.granted(body) == Some((player, serial)))
            }) else { return };
            let mut motion = motion;
            motion.state = motion.state.and_then(|(h, to)| Some((ids.to_server.get(h)?, to)));
            // (`--receive-buffer`: the pose shows SERVER_DELAY frames on, if the player still owns the body then)
            if state.ownership.receive_buffer {
                let now = state.sched.heartbeat_count;
                state.ownership.buffered.entry(root).or_default().poses.push_back((now, player, serial, motion));
            } else if owns(&state, root, player, serial) {
                apply_pose(engine, &mut state, player, root, motion);
            }
        }
        Packet::Walk { humanoid: id, direction, strength } => {
            let Some(h) = ids.to_server.get(id) else { return };
            if character(&state, engine, player).and_then(|m| humanoid(&state, engine, m)) == Some(h)
                && direction.is_finite()
                && strength.is_finite()
                && walk_reaches(engine, &mut state, player)
            {
                state.ownership.from_player = Some(player);
                super::humanoid::receive_walk(engine, &mut state, h, direction, strength);
                state.ownership.from_player = None;
            }
        }
        Packet::LeaveSeat { humanoid: id } => {
            let Some(h) = ids.to_server.get(id) else { return };
            if character(&state, engine, player).and_then(|m| humanoid(&state, engine, m)) == Some(h) {
                super::humanoid::receive_leave_seat(&mut state, h);
            }
        }
        Packet::Board { root, serial, character, humanoid: id, seat, word } => {
            let Some(root) = ids.to_server.get(root) else { return };
            // (it was the client's to decide only under the grant it still has. Under a new one it says it again if it still is so.)
            if state.ownership.granted(root) != Some((player, serial)) { return; }
            send(bridge, Side::Server, Packet::Heard { word });
            let (Some(character), Some(humanoid), Some(seat)) = (ids.to_server.get(character), ids.to_server.get(id), ids.to_server.get(seat)) else { return };
            super::physics::humanoid::seat::board(&mut state, super::physics::humanoid::seat::Asked { seat, humanoid, character, player });
        }
        Packet::Touch { root, serial, began, parts: [a, b], ends } => {
            let Some(root) = ids.to_server.get(root) else { return };
            if state.ownership.granted(root) == Some((player, serial)) {
                super::physics::events::reports::receive(engine, &mut state, [root, a, b], serial, began, ends);
            }
        }
        Packet::TouchesKnown { root, serial } => {
            let Some(root) = ids.to_server.get(root) else { return };
            if state.ownership.granted(root) == Some((player, serial)) {
                super::physics::events::reports::receive_known(engine, &mut state, root, serial);
            }
        }
        Packet::Grant { .. } | Packet::Relayed { .. } | Packet::Heard { .. } | Packet::Drive { .. } | Packet::Driven { .. } => {}
    }
}
