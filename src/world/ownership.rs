//! Network authority for physics-enabled loopback sessions. Each sender names the assembly
//! root in its own DataModel. An ownership change invalidates in-flight motion from the previous grant.
//!
//! A side starts simulating a body at once and stops at the end of its frame: the server steps a body it gives to a
//! player in that frame and grants it at the frame's end ([`end_frame`]), in that frame's messages, and a client steps a
//! body the server takes back through the frame the revocation reaches it. Taking a body applies at once on both sides.
//! SetNetworkOwnershipAuto keeps the body's owner until the frame's end, where automatic ownership takes over. A call decides
//! about the bodies it names alone ([`When`]), each with all that is linked to it: a loose assembly has one owner ([`Ownership::joins`]).
//!
//! Anchoring a body, itself or through a joint, doesn't take it from its owner: it loses the owner a script set, at once and however
//! short it is held (tools/parity/probes/loopback/held_briefly_owner.luau, Studio 0.751), and its player has it still once it is
//! loose, until automatic ownership decides. A client goes on simulating a body whose
//! copy is loose there: one the server welds to an anchored part the client doesn't get, such as one in a server's Camera,
//! while the server's copy stays (tools/parity/probes/loopback/anchored_keeps_owner.luau, Studio 0.751). The player's own
//! character doesn't take a CFrame written in the frame another part lets go of it ([`Ownership::let_go`]), nor one from that frame if
//! the server anchors it then, but for one written between the two ([`stay`]).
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
//! not at all; a second after a single Move a loose server-owned character's root is no more than 4 studs further that way and not at
//! WalkSpeed ([`walk_reaches`]); each side sees the other's body move within a quarter of a second. Not decided by those takes: how far
//! automatic ownership reaches (it varied between sessions), and the exact frame a grant takes effect and the server's awake parts follow it
//! (the takes that count frames are not paced as Studio's are). So [`AUTO_RADIUS`], [`AUTO_GROWTH`], [`AUTO_DELAY`], the frame counts and the buffer's
//! delays are r-engine's own and unverified.

use glam::Vec3;
use rustc_hash::{FxHashMap, FxHashSet};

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
use in_kinds::{Grant, Input, Inputs, Moved};
pub use in_kinds::{Motion, Packet};
pub use in_engine::{Ownership, Work};
pub(crate) use in_services::{keeps_own_motion, remote};

/// The serial of a grant that hasn't gone out ([`assign`])
const UNSENT: u64 = 0;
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
/// character's root. The recording this rests on has one Player:Move on a loose character the server owns (SetNetworkOwner(nil)),
/// and a second later the root is no more than 4 studs further that way and not at WalkSpeed (Studio 0.751 through our own automation tool, three sessions alike:
/// tools/parity/probes/loopback/studio_ownership_auto.luau, recording automation/loopback/studio_ownership_auto/20261219T104414Z-1a19).
/// It can't tell a command that is ignored from one that the next frame's replaces, and no recording has repeated ones for such a
/// character: here all are ignored. R_ENGINE_MOVE_NEEDS_OWNER=0 lets every command through. One the server holds still, by its own Anchored
/// or by a joint, hears its player whoever has the body: that player, another one or the server (tools/parity/probes/loopback/anchored_keeps_owner.luau, anchored_keeps_owner_players.luau).
fn walk_reaches(engine: &Engine, state: &mut State, player: InstanceId) -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !crate::env_track::cached(crate::env_track::Key::R_ENGINE_MOVE_NEEDS_OWNER, &ON, |v| v != Some("0")) {
        return true;
    }
    let Some((_, root)) = character_body(state, engine, player) else { return false };
    state.ownership.owner(root) == Some(player) || joints::is_anchored(state, root)
}

fn character_body(state: &mut State, engine: &Engine, player: InstanceId) -> Option<(InstanceId, InstanceId)> {
    let model = character(state, engine, player)?;
    model_body(state, engine, model)
}

/// The Humanoid of a character in the Workspace and the root of the assembly its root part is in
fn model_body(state: &mut State, engine: &Engine, model: InstanceId) -> Option<(InstanceId, InstanceId)> {
    let h = humanoid(state, engine, model)?;
    let part = super::humanoid::root_part(state, &engine.reflection, h)?;
    // (in a WorldModel there too: the Workspace's parts beside it are its player's all the same, Studio 0.751:
    // tools/parity/probes/loopback/owner_near_world_model.luau)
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
    assign(engine, When::Step);
}

/// Server: a script's call set the owner of the bodies of `roots`, or left them to automatic ownership.
#[doc(hidden)]
pub fn owner_set(engine: &Engine, roots: &[InstanceId]) {
    assign(engine, When::Call(roots));
}

/// Server, after a frame's simulation events and before its Heartbeat step: which bodies that were held are loose by now
/// ([`Ownership::free`]).
#[doc(hidden)]
pub fn simulated(engine: &Engine) {
    {
        let state = engine.state.borrow();
        if !engine.options.physics || state.ownership.kept.is_empty() && state.ownership.late.is_empty() {
            return;
        }
    }
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let (kept, late) = (std::mem::take(&mut state.ownership.kept), std::mem::take(&mut state.ownership.late));
    let mut free = std::mem::take(&mut state.ownership.free);
    free.clear();
    free.extend(kept.iter().chain(late.keys()).copied().filter(|&root| !held_still(state, engine, root)));
    (state.ownership.kept, state.ownership.late, state.ownership.free) = (kept, late, free);
}

/// The end of a side's frame, after its Heartbeat and before its messages go out ([`crate::scheduler::step_one`]): automatic
/// ownership takes over the bodies given back to it, the server grants the bodies it stepped this frame for a player, a
/// client lets go of the bodies the server took back. A client's VehicleSeat inputs go out too.
#[doc(hidden)]
pub fn end_frame(engine: &Engine) {
    drive(engine);
    if !engine.options.physics || engine.loopback().is_none() {
        engine.state.borrow_mut().ownership.ends_unsettled();
        return;
    }
    settle(engine);
    remember_characters(engine);
}

/// Server: the root part of each connected player's character and the root of the assembly it is in as the frame ends, which its client
/// has a frame on: what [`Ownership::let_go`] compares with in every callback of the next frame, before its physics step and after it
/// (Studio 0.751: tools/parity/probes/loopback/let_go_callbacks.luau)
fn remember_characters(engine: &Engine) {
    let Some(endpoint) = engine.loopback().filter(|endpoint| endpoint.side != Side::Client) else { return };
    let mut state = engine.state.borrow_mut();
    state.ownership.stepped.clear();
    state.ownership.hung = false;
    for player in endpoint.links.borrow().iter().filter_map(|b| connected_player(b)) {
        if let Some(model) = character(&state, engine, player) {
            remember_character(engine, &mut state, model);
        }
    }
}

fn remember_character(engine: &Engine, state: &mut State, model: InstanceId) -> Option<(InstanceId, InstanceId)> {
    let (h, body) = model_body(state, engine, model)?;
    let part = super::humanoid::root_part(state, &engine.reflection, h)?;
    state.ownership.stepped.push((part, body));
    state.ownership.hung |= part != body;
    Some((h, body))
}

/// Server: an assembly anchored on its own loses its set owner and is automatic once it is loose again; one of a mechanism keeps it for then
/// (Roblox's documentation, physics/network-ownership "Assembly ownership"). The write that anchors it does that already (joints/in_world.rs
/// `bodies_held`); left are those of a batch, and one that is alone now what it was a mechanism with is gone.
fn alone(state: &mut State, engine: &Engine) {
    let mut set = std::mem::take(&mut state.ownership.work.set);
    set.clear();
    set.extend(state.ownership.manual.keys().chain(state.joints.keepers.iter().filter(|&root| !state.ownership.manual.contains_key(root))));
    for &root in &set {
        let held = state.ownership.manual.contains_key(&root) && state.dom.get(root).is_some() && held_still(state, engine, root);
        let keeps = held && joints::in_engine::in_mechanism(state, &engine.reflection, root);
        state.joints.keeps_set_owner(root, keeps);
        if held && !keeps { state.ownership.set_owner_goes(root, false); }
    }
    state.ownership.work.set = set;
}

fn settle(engine: &Engine) {
    let (settled, mut refused) = {
        let mut state = engine.state.borrow_mut();
        let ownership = &mut state.ownership;
        // (a body the server moved again after a grant said where it is goes out again in the same frame)
        let moved = ownership.told.iter().any(|&(root, _)| ownership.corrected(root));
        let settled = !ownership.deferred && ownership.held.is_empty() && ownership.releasing.is_empty() && ownership.returning.is_empty() && ownership.free.is_empty() && ownership.late.is_empty() && !moved;
        if settled && ownership.refused.is_empty() && ownership.told.is_empty() {
            return;
        }
        for root in ownership.returning.drain() {
            // Reanchoring may already have cleared the manual assignment.
            if let Some(owner) = ownership.manual.get_mut(&root) { *owner = None; }
        }
        (settled, std::mem::take(&mut ownership.refused))
    };
    let Some(endpoint) = engine.loopback() else { return };
    if endpoint.side != Side::Client {
        // (this runs only in a frame that gave it something to do, so it decides about the bodies that did and leaves the others to the
        // next frame's update)
        if !settled {
            assign(engine, When::FrameEnd);
            engine.state.borrow_mut().ownership.free.clear();
        }
        place_taken(engine, &endpoint.links.borrow(), &mut refused);
        // (left are those whose player goes on from where the client has them: until its first pose the server's place isn't theirs)
        engine.state.borrow_mut().ownership.refused = refused;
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

/// Client, before it takes a server frame's messages: the root part of the player's character, if it hung on another part's assembly after
/// the last step, and the CFrame it has now ([`stay`])
#[doc(hidden)]
pub fn hung(engine: &Engine) -> Option<(InstanceId, Value)> {
    let state = engine.state.borrow();
    let &(own, _) = state.ownership.stepped.iter().find(|&&(own, was)| own != was)?;
    Some((own, state.dom.get(own)?.stored(engine.reflection.name_id("CFrame")?)?.clone()))
}

/// Client, after it took all of a server frame's messages: the bodies the server moved itself go where it has them. A grant goes out ahead of
/// that frame's joint changes, so only now is a body that was let go alone in its assembly here: what it hung on stays where it is. The last
/// place of a body has what the server wrote to it after an earlier one ([`place_taken`], [`end_frame`]).
#[doc(hidden)]
pub fn place(engine: &Engine) {
    if !engine.options.physics {
        return;
    }
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let cframe = engine.reflection.name_id("CFrame");
    let placed = std::mem::take(&mut state.ownership.placed);
    let roots: FxHashSet<InstanceId> = placed.iter().map(|&(copy, _)| copy).collect();
    for (copy, m) in placed {
        if state.dom.get(copy).is_none() {
            continue;
        }
        let root = joints::grid_root(state, &engine.reflection, copy);
        let mut frame = m.frame;
        if root != copy {
            // (joined to another part's assembly in that frame: that goes along, but for an anchored one)
            if joints::is_anchored(state, root) || roots.contains(&root) {
                continue;
            }
            let at = |part: InstanceId| frame::affine_of(cframe.and_then(|name| state.dom.get(part)?.stored(name)));
            frame = frame * at(copy).inverse() * at(root);
        }
        gravity::receive_motion(engine, state, root, frame, m.linear, m.angular);
    }
}

/// Client, after it took them: a character that hung on another part and that the server anchored itself in that frame stays where the
/// client had it ([`hung`]), whatever the server wrote or moved it with, and the server's copy comes back there once it is loose. Only
/// a CFrame written after it was let go and before it was anchored moves it (Studio 0.751:
/// tools/parity/probes/loopback/let_go_anchored.luau).
#[doc(hidden)]
pub fn stay(engine: &Engine, hung: Option<(InstanceId, Value)>) {
    let Some((own, before)) = hung else { return };
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let written = state.ownership.let_go_to.take();
    // (those messages can have taken the character away)
    if state.dom.get(own).is_none() || !joints::is_anchored(state, own) || !state.dom.is_descendant_of(own, engine.world().workspace) { return; }
    let Some(cframe) = engine.reflection.name_id("CFrame") else { return };
    let hooks = engine.hooks.borrow();
    state.ownership.stays = written.is_none().then_some(own);
    state.ownership.writing_replica_property = true;
    match written {
        Some(value) => crate::instance::raw_set(state, &engine.reflection, &hooks, own, cframe, value),
        None => crate::instance::raw_set_unsignalled(state, &engine.reflection, &hooks, own, cframe, before),
    };
    state.ownership.writing_replica_property = false;
}

/// Server: what is no longer a player's at the end of the frame is on that player's client where the server has it, moving as it does there, if
/// the client would have it elsewhere: a character of `refused` that a script took in the frame of the CFrame, before or after it, or later,
/// before the client told the server where it has it, and a body that an earlier grant of the frame placed ([`Ownership::told`]), which the
/// server can have written to since. Leaves in `refused` the characters that no script took so far.
fn place_taken(engine: &Engine, links: &[std::rc::Rc<Bridge>], refused: &mut FxHashSet<InstanceId>) {
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    if refused.is_empty() && state.ownership.told.is_empty() {
        return;
    }
    let mut told = std::mem::take(&mut state.ownership.told);
    let mut left = std::mem::take(&mut state.ownership.work.refused);
    left.clear();
    for link in links {
        let Some(player) = connected_player(link) else { continue };
        let own = character_body(state, engine, player).map(|(_, root)| root).filter(|root| refused.contains(root));
        let own = match own {
            Some(root) if state.ownership.manual.get(&root).is_none_or(|&owner| owner == Some(player)) => {
                left.insert(root);
                None
            }
            own => own,
        };
        let taken = told.iter().filter(|&&(root, to)| to == player && state.ownership.grants.get(&root).is_none_or(|grant| grant.player != player));
        for root in own.into_iter().chain(taken.map(|&(root, _)| root)) {
            if let Some(motion) = snapshot(state, engine, root, None) {
                send(link, Side::Server, Packet::Grant { root, serial: None, motion: Some(motion) });
            }
        }
    }
    // (both keep their storage for the next frame: one whose character stays anchored tells the server nothing, and is in here till then)
    told.clear();
    state.ownership.told = told;
    state.ownership.work.refused = std::mem::replace(refused, left);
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
        || keeps_own_motion(state, reflection, part, name, &value, true)
    {
        return;
    }
    state.ownership.writing_replica_property = true;
    crate::instance::raw_set_unsignalled(state, reflection, hooks, part, name, value);
    state.ownership.writing_replica_property = false;
}

/// Server: `root` is no longer its player's under `grant`, which the caller took out: that player hears it, if they heard of the grant.
fn take_back(engine: &Engine, state: &mut State, links: &[std::rc::Rc<Bridge>], root: InstanceId, grant: Grant) {
    if grant.serial == UNSENT { return; }
    // (`--receive-buffer`: the server goes on from the newest pose that had reached it SERVER_TRANSIT frames ago)
    if let Some(body) = state.ownership.buffered.remove(&root)
        && !state.ownership.corrected(root) {
        let now = state.sched.heartbeat_count;
        for (at, player, serial, motion) in body.poses {
            if at + SERVER_TRANSIT <= now && player == grant.player && serial == grant.serial {
                apply_pose(engine, state, player, root, motion);
            }
        }
    }
    if let Some(link) = links.iter().find(|b| connected_player(b) == Some(grant.player)) {
        send(link, Side::Server, Packet::Grant { root, serial: None, motion: None });
    }
    if state.ownership.receive_buffer {
        relay(links, root, grant.player, false);
    }
    notify(state, root);
}

/// Server: whether `player` still holds grant `serial` of `root`, so its poses move the body
fn owns(state: &State, root: InstanceId, player: InstanceId, serial: u64) -> bool {
    state.ownership.grants.get(&root) == Some(&Grant { player, serial })
        && !state.ownership.corrected(root)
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
    state.ownership.refused.remove(&root);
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
    receive_state(engine, state, root, &motion);
}

/// Server: what a pose of the body `root` says of its Humanoid's state
fn receive_state(engine: &Engine, state: &mut State, root: InstanceId, motion: &Motion) {
    if let Some((h, to)) = motion.state
        && let Some(part) = super::humanoid::root_part(state, &engine.reflection, h)
        && joints::grid_root(state, &engine.reflection, part) == root {
        super::humanoid::receive_state(engine, state, h, to);
    }
}

/// Server: automatic ownership by distance ([`AUTO_RADIUS`]). A free assembly in the Workspace that is no character, was
/// first seen [`AUTO_DELAY`] frames ago or more and is not one a server write took back goes to the player whose character
/// root is nearest, if it lies within that player's radius ([`Work::players`], [`Work::living`]). The parts of [`Work::corpses`] go to
/// no one. Leaves in [`Work::loose`] the bodies their player still gets that are loose again but not in the scene's list yet, whether an
/// update saw them held or what held them came and went between two.
fn by_distance(engine: &Engine, state: &mut State, work: &mut Work, wanted: &mut FxHashMap<InstanceId, InstanceId>, frame_end: bool) {
    let Work { players, living, corpses, centres, seen, fresh, loose, released, .. } = work;
    let now = state.sched.heartbeat_count;
    let cframe = engine.reflection.name_id("CFrame");
    centres.clear();
    centres.extend(living.iter().map(|&(player, part)| {
        let at = Vec3::from(frame::affine_of(cframe.and_then(|name| state.dom.get(part)?.stored(name))).translation);
        let since = players.get(&player).copied().unwrap_or(now);
        (player, at, (AUTO_RADIUS + AUTO_GROWTH * now.saturating_sub(since) as f32).min(AUTO_RADIUS_MAX))
    }));
    let nearest = |at: Vec3| {
        centres
            .iter()
            .map(|&(player, centre, radius)| (player, centre.distance(at), radius))
            .filter(|&(_, distance, radius)| distance <= radius)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(player, _, _)| player)
    };
    let ownership = &mut state.ownership;
    ownership.taken.retain(|root, until| *until > now && !ownership.characters.contains_key(root));
    let before = std::mem::take(&mut ownership.seen);
    seen.clear();
    fresh.clear();
    if let Some(scene) = state.physics.as_ref() {
        // (a body a player has stays in the list: the server installs it fixed, but it is no anchored one)
        for (root, at) in scene.assembly_roots(engine.world().workspace) {
            if joints::is_anchored(state, root) {
                continue;
            }
            // (a new one, and one that isn't there any more, is noted by the frame's own update)
            if frame_end && !before.contains_key(&root) && !state.ownership.kept.contains(&root) {
                continue;
            }
            // (one a player kept while it was anchored is no new assembly)
            let first = *seen.entry(root).or_insert_with(|| if state.ownership.kept.contains(&root) { now.saturating_sub(AUTO_DELAY) } else { before.get(&root).copied().unwrap_or(now) });
            if now < first + AUTO_DELAY || state.ownership.characters.contains_key(&root) || state.ownership.taken.contains_key(&root) {
                continue;
            }
            if corpses.iter().any(|&model| state.dom.is_descendant_of(root, model)) {
                continue;
            }
            let Some(player) = nearest(at) else { continue };
            if state.ownership.grants.get(&root).is_some_and(|grant| grant.player == player) {
                wanted.insert(root, player);
            } else {
                fresh.push((root, player));
            }
        }
    }
    // (the scene is a step behind: a body it has loose can be anchored by a joint now, and one it has anchored loose again)
    for &(root, player) in &*fresh {
        if !held_still(state, engine, root) {
            wanted.insert(root, player);
        }
    }
    loose.clear();
    // (and one that came off an assembly in this frame isn't in it yet)
    let released = released.iter().filter(|(_, owner)| owner.is_some()).map(|(root, _)| root);
    loose.extend(state.ownership.grants.keys().chain(released).filter(|&root| !seen.contains_key(root) && (before.contains_key(root) || state.ownership.kept.contains(root))));
    loose.retain(|&root| {
        if state.dom.get(root).is_none()
            || joints::root_part(state, &engine.reflection, root) != Some(root)
            || joints::is_anchored(state, root)
            || !simulated_here(state, engine, root)
            || state.ownership.characters.contains_key(&root)
            || state.ownership.taken.contains_key(&root)
            || corpses.iter().any(|&model| state.dom.is_descendant_of(root, model))
        {
            return false;
        }
        let at = Vec3::from(frame::affine_of(cframe.and_then(|name| state.dom.get(root)?.stored(name))).translation);
        let player = nearest(at);
        if let Some(player) = player {
            wanted.insert(root, player);
        }
        player.is_some()
    });
    if frame_end {
        for (&root, &first) in &before { seen.entry(root).or_insert(first); }
    }
    state.ownership.seen = std::mem::replace(seen, before);
}

/// Server: whether the assembly `part` is in is an anchored one now, by `part` itself or by a part it is joined to
fn held_still(state: &mut State, engine: &Engine, part: InstanceId) -> bool {
    let root = joints::root_part(state, &engine.reflection, part).unwrap_or(part);
    joints::is_anchored(state, root)
}

/// Whether `part` is in the world the physics steps: the Workspace itself, and no `WorldModel` in it
fn simulated_here(state: &State, engine: &Engine, part: InstanceId) -> bool {
    joints::world_root(state, &engine.reflection, part) == Some(engine.world().workspace)
}

/// What an update of ownership comes from: the frame's own, before its simulation, a script's call about these bodies, or the frame's end.
/// A call decides about the bodies it names alone, and only where a script's owner isn't the one that has it or a moved one is given again:
/// automatic ownership, what is held or let go and what was moved wait for the next of the other two, or they would hang on calls about
/// other parts. The frame's end likewise decides about the bodies a script has set an owner of and those given back to automatic ownership,
/// let go, written to or taken in that frame, and hands over what the frame's own update gave to a player: whom the others go to, and from
/// when, is that one's to decide.
#[derive(Clone, Copy)]
enum When<'a> { Step, Call(&'a [InstanceId]), FrameEnd }

fn assign(engine: &Engine, when: When) {
    let frame_end = matches!(when, When::FrameEnd);
    let called = if let When::Call(roots) = when { Some(roots) } else { None };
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
    let told_any = |state: &State, root| links.iter().filter_map(|b| connected_player(b)).any(|player| state.ownership.told.contains(&(root, player)));
    let now = state.sched.heartbeat_count;
    let mut work = std::mem::take(&mut state.ownership.work);
    work.released.clear();
    if frame_end { std::mem::swap(&mut work.released, &mut state.ownership.held); }
    let mut wanted = std::mem::take(if called.is_some() { &mut work.asked } else { &mut state.ownership.desired });
    wanted.clear();
    if called.is_none() {
        if !frame_end { work.going.clear(); }
        state.ownership.characters.clear();
        work.players.clear();
        work.living.clear();
        work.corpses.clear();
        alone(&mut state, engine);
        // (a body that was anchored before the player a script gave it to had it is that player's all the same, from the frame's end on, loose
        // again by then or not: what comes next goes for it as for any body a player had. Till then it waits, whatever a script does to other
        // parts, so that nothing about it hangs on whether an update came while it was held. The grant itself goes out below, if it lasts)
        if frame_end && !state.ownership.late.is_empty() {
            let mut late = std::mem::take(&mut state.ownership.late);
            for (root, player) in late.drain() {
                if state.dom.get(root).is_none() || !links.iter().any(|b| connected_player(b) == Some(player)) {
                    continue;
                }
                if let Some(grant) = state.ownership.grants.insert(root, Grant { player, serial: UNSENT }) {
                    take_back(engine, &mut state, &links, root, grant);
                    work.moved.insert(root);
                }
                state.ownership.kept.insert(root);
            }
            state.ownership.late = late;
        }
        let mut bodies = std::mem::take(&mut state.ownership.bodies);
        for player in links.iter().filter_map(|b| connected_player(b)) {
            work.players.insert(player, if frame_end { state.ownership.joined.get(&player).copied().unwrap_or(now) } else { *state.ownership.joined.entry(player).or_insert(now) });
            if let Some((h, root)) = character_body(&mut state, engine, player) {
                if super::humanoid::is_dead(&state, h) {
                    work.corpses.extend(character(&state, engine, player));
                    continue;
                }
                let part = super::humanoid::root_part(&state, &engine.reflection, h).unwrap_or(root);
                work.living.push((player, part));
                // (one a joint holds is in the assembly of a part that isn't the character's: its body is the one it was while it was loose, if
                // its player keeps that; no other body of its model counts, as little as one its player had)
                let held = joints::is_anchored(&state, root);
                if !held {
                    bodies.insert(player, (part, root));
                }
                let kept = bodies.get(&player).filter(|&&(of, body)| {
                    held && of == part && state.ownership.kept.contains(&body) && state.ownership.owner(body) == Some(player)
                });
                if let Some(body) = kept.map(|&(_, body)| body).or((root == part || !held).then_some(root)) {
                    state.ownership.characters.insert(body, player);
                }
            }
        }
        bodies.retain(|player, _| work.players.contains_key(player));
        state.ownership.bodies = bodies;
        state.ownership.joined.retain(|player, _| work.players.contains_key(player));
        by_distance(engine, &mut state, &mut work, &mut wanted, frame_end);
        wanted.extend(&state.ownership.characters);
        for (&root, &owner) in state.ownership.manual.iter().chain(&state.ownership.held) {
            if let Some(player) = owner {
                wanted.insert(root, player);
            } else {
                wanted.remove(&root);
            }
        }
    }
    if called.is_some() { work.loose.clear(); }
    for &root in called.into_iter().flatten() {
        if let Some(&Some(player)) = state.ownership.manual.get(&root) { wanted.insert(root, player); }
    }
    wanted.retain(|root, player| {
        state.dom.get(*root).is_some()
            && state.dom.is_descendant_of(*root, engine.world().workspace)
            && !joints::is_anchored(&state, *root)
            && links.iter().any(|b| connected_player(b) == Some(*player))
    });
    let mut grants = std::mem::take(&mut state.ownership.grants);
    let Work { corpses, loose, kept: before, moved, given, released, going, .. } = &mut work;
    if let Some(roots) = called {
        // (of the rest it asks nothing and changes nothing: a script can set the owners of any number of parts one by one)
        for root in roots {
            if state.ownership.kept.remove(root) { before.insert(*root); } else { before.remove(root); }
        }
    } else {
        std::mem::swap(&mut state.ownership.kept, before);
        state.ownership.kept.clear();
    }
    let mut lasts = |root: InstanceId, grant: Grant| {
        joints::in_kinds::step();
        if called.is_some() && state.ownership.manual.get(&root).is_none_or(|&owner| owner == Some(grant.player)) {
            if before.contains(&root) { state.ownership.kept.insert(root); }
            return true;
        }
        if frame_end && !state.ownership.manual.contains_key(&root) && !released.contains_key(&root) && !state.ownership.free.contains(&root)
            && !state.ownership.taken.contains_key(&root) && grant.serial != UNSENT {
            if before.contains(&root) { state.ownership.kept.insert(root); }
            return true;
        }
        let stays = wanted.get(&root) == Some(&grant.player);
        if stays && !before.contains(&root) {
            return true;
        }
        let alive = state.dom.get(root).is_some();
        let held = alive && held_still(&mut state, engine, root);
        // (one that was held stays its owner's until automatic ownership decides at a frame's end, whatever a script sets for another part
        // before that: Studio 0.751, tools/parity/probes/loopback/released_owner.luau)
        let let_go = alive
            && !held
            && before.contains(&root)
            && !(frame_end && state.ownership.free.contains(&root))
            && joints::root_part(&mut state, &engine.reflection, root) == Some(root);
        // (an anchored body stays its owner's; a corpse is the server's, and so is one a server write took back, or one in a WorldModel)
        if (let_go || held && (stays || !wanted.contains_key(&root)))
            && !state.ownership.taken.contains_key(&root)
            && state.ownership.manual.get(&root).is_none_or(|&owner| owner == Some(grant.player))
            && simulated_here(&state, engine, root)
            && links.iter().any(|b| connected_player(b) == Some(grant.player))
            && !corpses.iter().any(|&model| state.dom.is_descendant_of(root, model))
        {
            state.ownership.kept.insert(root);
            // (held by a batch, which says so to nobody)
            if held && !before.contains(&root) {
                state.ownership.corrections.entry(root).or_insert(Moved::Held);
                state.ownership.changes(root);
            }
            // (`--receive-buffer`: no pose from meanwhile shows once it is loose)
            if let Some(body) = state.ownership.buffered.get_mut(&root) {
                body.poses.clear();
            }
            return true;
        }
        if stays {
            // (let go of before the simulation was over, so that nobody keeps it any more: moved while it was held, it goes out with its place)
            if frame_end && state.ownership.corrections.contains_key(&root) {
                let told = told_any(&state, root);
                Ownership::look(&mut state, &engine.reflection, root, told);
            }
            return true;
        }
        take_back(engine, &mut state, &links, root, grant);
        if grant.serial != UNSENT { moved.insert(root); }
        false
    };
    if let Some(roots) = called {
        for root in roots {
            if grants.get(root).is_some_and(|&grant| !lasts(*root, grant)) { grants.remove(root); }
        }
    } else {
        grants.retain(|&root, grant| lasts(root, *grant));
    }
    state.ownership.kept.extend(loose.iter().filter(|&root| grants.contains_key(root)));
    // (a kept one that the server moved while it was loose goes out anew with its place, like any other body: else a pose the client sent
    // before it heard of the move would put it back once it is loose again. So does one that an earlier grant of the frame placed, held or
    // not when it was moved: the client takes that place after everything else of the frame. And so does one that was moved while its client saw it
    // held, once it doesn't any more)
    // (what was held, let go of, shown or hidden before the frame's own update waits for its end like the rest)
    let looks = |state: &State, root: &InstanceId| frame_end && (state.ownership.changed_all || state.ownership.changed.contains(root));
    if called.is_none() {
        let kept = std::mem::take(&mut state.ownership.kept);
        for (&root, grant) in kept.iter().filter_map(|root| grants.get_key_value(root)) {
            joints::in_kinds::step();
            if looks(&state, &root) {
                let told = told_any(&state, root);
                Ownership::look(&mut state, &engine.reflection, root, told);
            }
            if grant.serial == UNSENT || state.ownership.corrected(root) { wanted.insert(root, grant.player); }
        }
        state.ownership.deferred &= !frame_end && !kept.is_empty();
        state.ownership.kept = kept;
    }
    given.clear();
    let since = state.ownership.next;
    for (&root, &player) in &wanted {
        let had = grants.get(&root).is_some_and(|grant| grant.serial != UNSENT);
        // (the place of one that a script moved goes out with the frame's own update, but for one of the frame's end)
        let by_joints = state.ownership.joints_moved(root);
        let waited = by_joints && going.contains(&root);
        if frame_end && had && !before.contains(&root) && !released.contains_key(&root) && !state.ownership.told.contains(&(root, player)) && !waited {
            continue;
        }
        // (one that was held before its player had it waits for the frame's end)
        // (nor does one go out from where joints put it in a script's call, or before anything has read that: they may move it again, or put it back.
        // That ends with the frame whose own update it waited in, whatever moved it since)
        let unread = by_joints && state.joints.unread.may_return(root);
        let waits = by_joints && (called.is_some() || unread && !frame_end);
        if had && (waits || !state.ownership.corrected(root)) || state.ownership.late.contains_key(&root) {
            if waits && called.is_none() {
                state.ownership.deferred = true;
                going.insert(root);
            }
            continue;
        }
        if frame_end && !grants.contains_key(&root) && !state.ownership.manual.contains_key(&root) && !released.contains_key(&root) && !going.contains(&root) {
            continue;
        }
        let player = grants.get(&root).filter(|_| frame_end || state.ownership.kept.contains(&root)).map_or(player, |grant| grant.player);
        let told = state.ownership.told.contains(&(root, player));
        let under_hold = had && state.ownership.corrections.get(&root) == Some(&Moved::Seen);
        if under_hold && !told && held_still(&mut state, engine, root) && (!looks(&state, &root) || joints::in_engine::held_on_clients(&mut state, &engine.reflection, root)) {
            continue;
        }
        // (a body the server steps goes to its player at the frame's end; one passing between players goes at once, and
        // so does one the server has not stepped yet, so it never counts in the server's awake parts. Source of the deferral:
        // two Studio 0.751 sessions of our own automation tool, the frame-counting first version of
        // tools/parity/probes/loopback/studio_ownership_grants.luau, recordings
        // automation/loopback/studio_ownership_grants/20261218T172549Z-3469 and 20261218T173057Z-ca2b: the server counted a
        // part it gave a player in GetNumAwakeParts through that frame and one Heartbeat more, where r-engine stops at the
        // next Heartbeat. The exact count is unverified: those takes count frames, which the simulator does not pace as Studio does.)
        if !frame_end && !had && !moved.contains(&root)
            && state.physics.as_ref().is_some_and(|scene| scene.stepped(root)) {
            state.ownership.deferred = true;
            if called.is_none() { going.insert(root); }
            continue;
        }
        // (a new owner goes on from its own view, but for one an earlier grant of the frame put elsewhere; a teleport the server wrote goes
        // with the fresh grant, and so does where one is that was moved while it was held. The player's own character goes on from where its
        // client has it then: [`Ownership::let_go`])
        // (one that joints moved goes from there, at once or, if they may put it back, with another grant at a later update)
        let own = state.ownership.characters.contains_key(&root);
        let noted = if by_joints { state.ownership.stood[&root].1 } else { state.ownership.corrections.get(&root).copied() };
        let carried = matches!(noted, Some(Moved::Placed | Moved::Past | Moved::Seen));
        // (and where the clients are told only with this frame that it stands: [`joints::unread::Loose::said`])
        let unsaid = state.joints.loose.as_ref().is_some_and(|loose| loose.said.contains(&root));
        let placed = told_any(&state, root) || unsaid || (had || carried) && !(carried && own);
        if waits && placed { state.ownership.stood.get_mut(&root).expect("moved by joints").1 = Some(Moved::Loose); }
        let motion = if (placed || by_joints) && !waits { snapshot(&state, engine, root, None) } else { None };
        if let Some(motion) = &motion {
            state.ownership.told.insert((root, player));
            // (if the joints put it back after all, it does so from here: another grant)
            if unread {
                state.ownership.corrections.remove(&root);
                state.ownership.stood.insert(root, (motion.frame, None));
            }
        }
        // (`--receive-buffer`: a body the server gives away keeps the server's last state SERVER_HOLD frames)
        if state.ownership.receive_buffer && !had {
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
    for root in &*given {
        joints::in_kinds::step();
        if state.ownership.stood.contains_key(root) && (called.is_some() || state.joints.unread.may_return(*root)) { continue; }
        state.ownership.corrections.remove(root);
        state.ownership.stood.remove(root);
    }
    // (one that joints moved stays until its place is read and its player has it. That of one that no player has is where it is for all then)
    let State { ownership: Ownership { corrections, stood, kept, held, late, .. }, joints: super::joints::Joints { unread, .. }, .. } = &mut *state;
    let mut by_joints = |root: &InstanceId, moved: &mut Moved| {
        if !stood.contains_key(root) { return false; }
        let stays = grants.contains_key(root) || unread.may_return(*root);
        if !stays {
            stood.remove(root);
            *moved = Moved::Placed;
        }
        stays
    };
    if frame_end {
        corrections.retain(|root, moved| {
            joints::in_kinds::step();
            by_joints(root, moved) || *moved != Moved::Loose && kept.contains(root) || !before.contains(root) && !released.contains_key(root)
                || *moved == Moved::Placed && !grants.contains_key(root)
        });
    } else if called.is_none() {
        // (one that goes to a player later, before the next of these updates, goes from where it was put before this one too)
        corrections.retain(|root, moved| {
            joints::in_kinds::step();
            if by_joints(root, moved) { return true; }
            if *moved == Moved::Loose { return false; }
            if kept.contains(root) || held.contains_key(root) || late.contains_key(root) || going.contains(root) { return true; }
            let keeps = *moved == Moved::Placed && !grants.contains_key(root);
            if keeps { *moved = Moved::Past; }
            keeps
        });
    }
    if called.is_none() { stood.retain(|root, _| corrections.get(root) == Some(&Moved::Loose) || unread.may_return(*root)); }
    state.ownership.grants = grants;
    // (a fresh grant is good until its client sees the body held again)
    if frame_end {
        for &root in &*given {
            if state.ownership.kept.contains(&root) {
                let told = told_any(&state, root);
                Ownership::look(&mut state, &engine.reflection, root, told);
            }
        }
    }
    if frame_end || state.ownership.kept.is_empty() {
        state.ownership.changed.clear();
        state.ownership.changed_all = false;
        state.ownership.shown = 0;
    }
    state.joints.owned = state.ownership.has_bodies();
    for &root in &*given {
        super::physics::events::reports::hand_over(engine, &mut state, root);
    }
    if state.ownership.next != since {
        super::physics::events::reports::given(&mut state, since);
    }
    if let Some(roots) = called {
        for root in roots {
            moved.remove(root);
            wanted.remove(root);
        }
        work.asked = wanted;
    } else {
        super::physics::events::reports::carry(engine, &mut state);
        moved.clear();
        state.ownership.desired = wanted;
    }
    state.ownership.work = work;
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
fn carried(state: &mut State, engine: &Engine, bodies: &FxHashMap<InstanceId, u64>, own: Option<(InstanceId, InstanceId)>, found: &mut FxHashMap<InstanceId, InstanceId>) {
    found.clear();
    super::humanoid::moved_by(state, &engine.reflection, bodies, found);
    if let Some((h, body)) = own {
        found.insert(body, h);
    }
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
    state.ownership.stepped.clear();
    state.ownership.hung = false;
    // (the character the server gave the player: what this client's scripts write to `LocalPlayer.Character` changes nothing about which body
    // the server lets go of as theirs, Studio 0.751: tools/parity/probes/loopback/let_go_local_character.luau; nor does it where the server
    // gave them none)
    let own = state.humanoids.given.filter(|&model| state.dom.get(model).is_some()).and_then(|model| remember_character(engine, &mut state, model));
    // (over once it is loose, out of the world or another character's turn: `stepped` has only the root of the one the player has now)
    if let Some(root) = state.ownership.stays
        && (!state.ownership.stepped.iter().any(|&(part, _)| part == root) || !joints::is_anchored(&state, root)) {
        state.ownership.stays = None;
    }
    if state.ownership.local.is_empty() {
        super::physics::events::reports::send(engine, &mut state, &endpoint.bridge, &FxHashMap::default());
        return;
    }
    let roots = std::mem::take(&mut state.ownership.local);
    let mut humanoids = std::mem::take(&mut state.ownership.humanoids);
    carried(&mut state, engine, &roots, own, &mut humanoids);
    for (&root, &serial) in &roots {
        if state.dom.get(root).is_none() || !state.dom.is_descendant_of(root, engine.world().workspace) {
            state.ownership.falling.remove(&root);
            continue;
        }
        // (one the server holds, anchored or joined to an anchored part of its own, has no pose of this client's, but for its Humanoid's
        // death while it is anchored itself; once loose it tells the server where it is, moved or not)
        let now = joints::root_part(&mut state, &engine.reflection, root).unwrap_or(root);
        if joints::is_anchored(&state, now) && (now == root || crate::loopback::is_copy(engine, now)) {
            state.ownership.falling.remove(&root);
            if now != root || !humanoids.get(&root).is_some_and(|&h| super::humanoid::is_dead(&state, h)) {
                state.ownership.last.remove(&root);
                continue;
            }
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
    (state.ownership.local, state.ownership.humanoids) = (roots, humanoids);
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

/// Client: tells the server that Humanoid `id` jumped off its seat, but for one that is `held` there; whether it is the local player's.
pub(super) fn leave_seat(engine: &Engine, state: &State, id: InstanceId, held: bool) -> bool {
    let Some(endpoint) = engine.loopback().filter(|endpoint| endpoint.side == Side::Client) else { return false };
    let Some(player) = engine.world().local_player else { return false };
    let own = character(state, engine, player).and_then(|m| humanoid(state, engine, m)) == Some(id);
    if own && !held {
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
                if let Some(m) = motion
                    && let Some(copy) = copy {
                    state.ownership.placed.push((copy, m));
                }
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
                if let Some(m) = motion
                    && !state.ownership.let_go(copy) {
                    state.ownership.placed.push((copy, m));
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
            // (of one that is anchored itself it is the death that counts, wherever the body was put since:
            // tools/parity/probes/loopback/studio_anchored_character_state.luau)
            if motion.state.is_some_and(|(_, to)| super::humanoid::is_death(to)) && joints::is_anchored(&state, root)
                && state.ownership.granted(root) == Some((player, serial)) {
                return receive_state(engine, &mut state, root, &motion);
            }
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
