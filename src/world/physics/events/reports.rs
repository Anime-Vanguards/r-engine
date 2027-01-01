//! Touches of parts a player owns, in a loopback session. `BasePart.Touched` is tied to network ownership (Roblox's network
//! ownership documentation): the client that simulates a part finds its touches and sends them to the server, which fires them there
//! without looking itself.
//!
//! - **Who reports a pair.** A pair the server simulates an end of is the server's own to find, whoever owns the other end. The rest
//!   (each end anchored or a player's) is the owner's. With two owners both may see the touch, or one alone (the other's part rests
//!   asleep): the first to name it speaks for the pair until it ends and [`ECHO`] frames on, and the other is not heard meanwhile. So
//!   one side alone speaks for a pair at a time, and its Touched cannot come from both.
//! - **What a client watches.** Its copy of the TouchInterest a server's first listener makes ([`watch_copies`]): the copy of the part
//!   is watched as one a script of the client listens to.
//! - **A pair changing hands** keeps its touch. The server marks what was open as unknown until the new owner has stepped the body
//!   awake and said what it touches ([`Packet::TouchesKnown`]); what it did not name then ends. A body that comes back to the server
//!   is looked at by the server's own step. Neither fires Touched again for a touch that went on.
//! - **A body the server holds still** that stays its player's (by a weld to a part its client doesn't have, say) goes on touching. The
//!   server hears of its touches of another loose part of that player's as before. Of those of an anchored part it hears nothing
//!   meanwhile, as nobody moves either end there: one that was open stays open, and fires no second Touched once the body is loose. One
//!   that began meanwhile fires TouchEnded alone if it ends once the body is loose (Studio 0.751,
//!   tools/parity/probes/loopback/held_touches.luau).
//!
//! The documentation leaves the rest open; here a report takes effect as it arrives (with `--receive-buffer` too, where the pose it
//! belongs to shows later), and a part only one of the two sides has is in no report, as the other side could not name it.
use std::collections::BTreeMap;

use rustc_hash::{FxHashMap, FxHashSet};

use super::{BOTH_ENDS, InterestChange, PartPair, sync_interest};
use crate::{Engine, InstanceId, State, loopback::{Bridge, Side, bridge::Msg}, world::{joints, ownership::Packet}};

#[doc(hidden)]
pub use r_engine_kinds::world::physics::events::reports::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::world::physics::events::reports::in_engine;
pub(crate) use in_kinds::Reports;
use in_kinds::{Open, Told, keyed};
pub(crate) use in_engine::fire;

/// Frames after a touch between two players' parts ended in which the other player's word of the pair is taken for the same touch,
/// seen later (r-engine's choice: well over what a message and `--receive-buffer` take)
const ECHO: u64 = 60;

/// [`fire`] outside the physics step, for the server.
fn fire_now(engine: &Engine, state: &mut State, began: bool, pair: PartPair, ends: u8) -> bool {
    let Some(names) = state.physics.as_ref().and_then(|scene| scene.events.names) else { return false };
    let can = |part| state.dom.get(part).is_some() && state.dom.boolean(part, names.can_touch) != Some(false);
    if ends == 0 || !can(pair.0) || !can(pair.1) { return false; }
    let mut spent = Vec::new();
    let limbs = state.physics.as_ref().map_or([None; 2], |scene| super::limb_owners(&scene.events.limbs, pair));
    let fired = fire(state, &names, began, pair, ends, limbs, &mut spent);
    for part in spent { let _ = sync_interest(engine, state, part, InterestChange::Disconnect); }
    fired
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Speaker {
    /// The server simulates one of the ends and finds the pair's touches itself
    Server,
    /// The owner of each end a player has: the body's root and the grant its player has it under
    Players([Option<(InstanceId, u64)>; 2]),
    /// Nobody moves either end
    Nobody,
}

/// Server: who finds the touches of a pair.
fn speaker(engine: &Engine, state: &mut State, (a, b): PartPair) -> Speaker {
    let mut owners = [None; 2];
    for (owner, part) in owners.iter_mut().zip([a, b]) {
        let root = joints::grid_root(state, &engine.reflection, part);
        // (nobody moves an anchored one, a player's too)
        if joints::is_anchored(state, root) { continue; }
        let Some((_, serial)) = state.ownership.granted(root) else { return Speaker::Server };
        *owner = Some((root, serial));
    }
    if owners == [None; 2] { Speaker::Nobody } else { Speaker::Players(owners) }
}

/// Server: `root` is a player's from now on. The touches the server found of it and will see no more are that player's to go on with.
pub(in crate::world) fn hand_over(engine: &Engine, state: &mut State, root: InstanceId) {
    if state.physics.as_ref().is_none_or(|scene| scene.events.touches.edges.len() == scene.events.touches.free.len()) { return; }
    for &part in joints::assembly_parts(state, &engine.reflection, root).iter() {
        let touching: Vec<usize> = {
            let touches = &state.physics.as_ref().expect("installed physics state").events.touches;
            let Some(links) = touches.adjacent.get(part.index as usize) else { continue };
            links.iter().filter(|link| touches.edges[link.edge].open && touches.edges[link.edge].parts[link.end] == part).map(|link| link.edge).collect()
        };
        for at in touching {
            let [a, b] = state.physics.as_ref().expect("installed physics state").events.touches.edges[at].parts;
            if state.dom.get(a).is_none() || state.dom.get(b).is_none() { continue; }
            let Speaker::Players(_) = speaker(engine, state, (a, b)) else { continue };
            let Some((_, serial)) = state.ownership.granted(root) else { continue };
            let events = &mut state.physics.as_mut().expect("installed physics state").events;
            let touch = &mut events.touches.edges[at];
            let (key, reported) = keyed(touch.parts, touch.reported);
            (touch.open, touch.reported) = (false, 0);
            if !std::mem::replace(&mut touch.scheduled, true) { events.touches.check.push(at); }
            if reported != 0 { events.reports.open.insert(key, Open { root, serial, known: false, reported, unheard: false, other: None }); }
        }
    }
}

/// Server: the grants past `since` went out ([`carry`])
pub(in crate::world) fn given(state: &mut State, since: u64) {
    let Some(scene) = &mut state.physics else { return };
    if !scene.events.reports.open.is_empty() { scene.events.reports.since.get_or_insert(since); }
}

/// Server: after grants went out ([`given`]), those of any number of a script's calls at once, and before anything else looks at the open
/// touches. An open touch of a body given anew is its new owner's to go on with: at once where nobody else speaks for the pair any more, else
/// when the one that does lets go of it ([`pass_on`]).
pub(in crate::world) fn carry(engine: &Engine, state: &mut State) {
    let Some(since) = state.physics.as_mut().and_then(|scene| scene.events.reports.since.take()) else { return };
    let Some(keys) = open_pairs(state) else { return };
    for &key in &keys {
        if state.dom.get(key.0).is_none() || state.dom.get(key.1).is_none() { continue; }
        let Speaker::Players(owners) = speaker(engine, state, key) else { continue };
        let by = state.physics.as_ref().expect("installed physics state").events.reports.open[&key].root;
        // (the speaker's own body under a new grant: receive_known)
        let Some((root, serial)) = owners.into_iter().flatten().filter(|&(root, serial)| root != by && serial > since).max_by_key(|&(_, serial)| serial) else { continue };
        let speaks = speaks_on(engine, state, by, key, &owners);
        let touch = state.physics.as_mut().expect("installed physics state").events.reports.open.get_mut(&key).expect("an open touch");
        touch.other = Some((root, serial, false));
        if !speaks { pass_on(touch, &owners); }
    }
    state.physics.as_mut().expect("installed physics state").events.reports.looked = keys;
}

/// Server: the pairs of the reported touches under way, if any, in a list to give back to [`Reports::looked`] (one can stay open for as long
/// as the server holds a body, so looking at them each step makes no new one)
fn open_pairs(state: &mut State) -> Option<Vec<PartPair>> {
    let reports = &mut state.physics.as_mut()?.events.reports;
    if reports.open.is_empty() { return None; }
    let mut keys = std::mem::take(&mut reports.looked);
    keys.clear();
    keys.extend(reports.open.keys().copied());
    Some(keys)
}

/// Server: whether the owner of `by` still speaks for a pair of `owners`' bodies: one of them is `by`, or `by` is held still and its player's
/// other body is
fn speaks_on(engine: &Engine, state: &mut State, by: InstanceId, key: PartPair, owners: &[Option<(InstanceId, u64)>; 2]) -> bool {
    owners.iter().flatten().any(|&(root, _)| root == by) || of_held(engine, state, by, key) && shares_owner(state, by, owners)
}

/// Server: the pair's other owner speaks for it from now on, if it has one still that didn't say the touch is over
fn pass_on(touch: &mut Open, owners: &[Option<(InstanceId, u64)>; 2]) -> bool {
    let Some((root, serial, known)) = touch.other.take().filter(|&(root, serial, _)| owners.contains(&Some((root, serial)))) else { return false };
    (touch.root, touch.serial, touch.known) = (root, serial, known);
    true
}

/// Server: a touch that the owner of `root` found, under its grant `serial` (checked by the caller). The parts are the server's ids.
pub(in crate::world) fn receive(engine: &Engine, state: &mut State, [root, a, b]: [InstanceId; 3], serial: u64, began: bool, ends: u8) {
    carry(engine, state);
    let workspace = engine.world().workspace;
    if a == b || [a, b].into_iter().any(|part| state.dom.get(part).is_none() || !state.dom.is_descendant_of_home(part, workspace)) { return; }
    let (key, ends) = keyed([a, b], ends & BOTH_ENDS);
    if ends == 0 { return; }
    let owners = match speaker(engine, state, key) {
        Speaker::Players(owners) => owners,
        Speaker::Nobody => return unmoved(engine, state, root, key, serial, began, ends),
        Speaker::Server => return,
    };
    // (the client names the body it was given last, also one that only the server holds still: that one speaks on for a pair with
    // another body of its player's)
    if !(owners.contains(&Some((root, serial))) || of_held(engine, state, root, key) && shares_owner(state, root, &owners)) { return; }
    let now = state.sched.frame;
    // (two owners: the other one is heard when this one's word of the pair is out, or its grant is)
    let [one, other] = owners.map(|owner| owner.and_then(|(root, _)| state.ownership.granted(root)).map(|(player, _)| player));
    let both = one.is_some() && other.is_some() && one != other;
    let Some(scene) = &mut state.physics else { return };
    let Reports { open, spoke, .. } = &mut scene.events.reports;
    let holds = |by: InstanceId, under: Option<u64>| by != root && owners.iter().flatten().any(|&(other, serial)| other == by && under.is_none_or(|under| under == serial));
    if both {
        spoke.retain(|_, &mut (_, until)| now < until);
        let held = match open.get(&key) {
            Some(touch) => touch.known && holds(touch.root, Some(touch.serial)),
            None => spoke.get(&key).is_some_and(|&(by, _)| holds(by, None)),
        };
        if held {
            if let Some(touch) = open.get_mut(&key) { touch.other = began.then_some((root, serial, true)); }
            return;
        }
        if !began { spoke.insert(key, (root, now + ECHO)); }
    }
    let ends = if began {
        let touch = open.entry(key).or_insert(Open { root, serial, known: false, reported: 0, unheard: false, other: None });
        // (one that went on through a change of owner, or ended and began while the body was held still, was heard of already)
        let new = if std::mem::take(&mut touch.unheard) || touch.known && (touch.root, touch.serial) == (root, serial) { ends } else { ends & !touch.reported };
        (touch.root, touch.serial, touch.known) = (root, serial, true);
        touch.other = touch.other.filter(|&(by, ..)| by != root);
        touch.reported |= ends;
        new
    } else {
        open.remove(&key).map_or(0, |touch| touch.reported & ends)
    };
    fire_now(engine, state, began, key, ends);
}

/// Server: a touch of a body that nobody moves on the server now, though its player's client does: no event fires ([the module](self))
fn unmoved(engine: &Engine, state: &mut State, root: InstanceId, key: PartPair, serial: u64, began: bool, ends: u8) {
    if !of_held(engine, state, root, key) { return; }
    let Some(scene) = &mut state.physics else { return };
    let open = &mut scene.events.reports.open;
    if began {
        open.entry(key).or_insert(Open { root, serial, known: true, reported: ends, unheard: true, other: None });
    } else if open.get(&key).is_some_and(|touch| touch.unheard) {
        open.remove(&key);
    } else if let Some(touch) = open.get_mut(&key) {
        touch.known = false;
    }
}

/// Server: whether `root` is a body its player keeps while the server holds it still, and one of the pair's parts is in it
fn of_held(engine: &Engine, state: &mut State, root: InstanceId, (a, b): PartPair) -> bool {
    if state.ownership.granted(root).is_none() || state.dom.get(root).is_none() { return false; }
    let now = joints::grid_root(state, &engine.reflection, root);
    joints::is_anchored(state, now) && [a, b].into_iter().any(|part| joints::grid_root(state, &engine.reflection, part) == now)
}

/// Server: whether `root`'s player has one of the `owners`' bodies too
fn shares_owner(state: &State, root: InstanceId, owners: &[Option<(InstanceId, u64)>; 2]) -> bool {
    let player = |root| state.ownership.granted(root).map(|(player, _)| player);
    player(root).is_some_and(|of| owners.iter().flatten().any(|&(other, _)| player(other) == Some(of)))
}

/// Server: the owner of `root` has named all it touches under grant `serial`: the rest ended while the body changed hands.
pub(in crate::world) fn receive_known(engine: &Engine, state: &mut State, root: InstanceId, serial: u64) {
    carry(engine, state);
    let Some(scene) = &mut state.physics else { return };
    for touch in scene.events.reports.open.values_mut() {
        touch.other = touch.other.filter(|&(by, under, known)| by != root || known && under == serial);
    }
    let unknown: Vec<PartPair> = scene.events.reports.open.iter()
        .filter(|(_, open)| open.root == root && (!open.known || open.serial != serial)).map(|(&key, _)| key).collect();
    for key in unknown {
        let there = state.dom.get(key.0).is_some() && state.dom.get(key.1).is_some();
        // (one the server simulates an end of by now is its own step's to end: settle)
        if there && let Speaker::Players(owners) = speaker(engine, state, key) {
            let touch = state.physics.as_mut().and_then(|scene| scene.events.reports.open.get_mut(&key));
            if !touch.is_some_and(|touch| pass_on(touch, &owners)) { end(engine, state, key); }
        }
    }
}

fn end(engine: &Engine, state: &mut State, key: PartPair) -> bool {
    let ended = state.physics.as_mut().and_then(|scene| scene.events.reports.open.remove(&key));
    ended.is_some_and(|open| !open.unheard && fire_now(engine, state, false, key, open.reported))
}

/// Server, after its step: ends the reported touches whose parts left the Workspace or that nobody moves any more (but for a body its
/// player keeps), and those of a body the server simulates again that its own step did not find. Whether an event fired.
pub(in crate::world) fn settle(engine: &Engine) -> bool {
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    carry(engine, state);
    let Some(keys) = open_pairs(state) else { return false };
    let workspace = engine.world().workspace;
    let mut fired = false;
    for &key in &keys {
        let parts = [key.0, key.1];
        let there = parts.into_iter().all(|part| state.dom.get(part).is_some() && state.dom.is_descendant_of_home(part, workspace));
        let by = state.physics.as_ref().expect("installed physics state").events.reports.open[&key].root;
        let over = !there || match speaker(engine, state, key) {
            // (of two owners, the one that spoke for the pair moves neither end now: the other goes on, if it sees the touch)
            Speaker::Players(owners) => {
                !speaks_on(engine, state, by, key, &owners)
                    && !pass_on(state.physics.as_mut().expect("installed physics state").events.reports.open.get_mut(&key).expect("an open touch"), &owners)
            }
            Speaker::Nobody => !of_held(engine, state, by, key),
            Speaker::Server => {
                let scene = state.physics.as_ref().expect("installed physics state");
                let moves = |part| scene.bodies.find(part).is_some_and(|id| scene.bodies.inv_mass[id] > 0.0 && !scene.sleep.sleeping(id));
                parts.into_iter().any(moves) && !scene.events.touches.is_open(parts)
            }
        };
        if over { fired |= end(engine, state, key); }
    }
    if let Some(scene) = &mut state.physics { scene.events.reports.looked = keys; }
    fired
}

/// Client, before its step: the parts that hold a copy of the server's TouchInterest are watched, those that lost it are not.
pub(in crate::world) fn watch_copies(engine: &Engine) {
    let Some(endpoint) = engine.loopback() else { return };
    if endpoint.side != Side::Client { return; }
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let Some(names) = state.physics.as_ref().and_then(|scene| scene.events.names) else { return };
    let copies = state.dom.count_of_class(names.transmitter);
    {
        let reports = &mut state.physics.as_mut().expect("installed physics state").events.reports;
        if !std::mem::take(&mut reports.moved) && reports.copies == copies { return; }
        reports.copies = copies;
        if copies == 0 && reports.copied.is_empty() { return; }
    }
    let now: Vec<InstanceId> = {
        let ids = endpoint.bridge.ids.borrow();
        state.dom.instances_of_class(names.transmitter).into_iter()
            .filter(|&copy| ids.to_server.get(copy).is_some())
            .filter_map(|copy| state.dom.at(copy).parent)
            .collect()
    };
    let kept: FxHashSet<InstanceId> = now.iter().copied().collect();
    let reports = &mut state.physics.as_mut().expect("installed physics state").events.reports;
    let mut gone: Vec<InstanceId> = reports.copied.iter().copied().filter(|part| !kept.contains(part)).collect();
    gone.sort_unstable();
    let was = std::mem::replace(&mut reports.copied, kept);
    for part in gone { let _ = sync_interest(engine, state, part, InterestChange::Disconnect); }
    for part in now {
        if !was.contains(&part) { let _ = sync_interest(engine, state, part, InterestChange::Copied); }
    }
}

/// Client: names a touch that goes on to the server, unless the server has no such part.
fn tell(engine: &Engine, state: &mut State, bridge: &Bridge, roots: &FxHashMap<InstanceId, u64>, told: &mut BTreeMap<PartPair, Told>, pair: PartPair, ends: u8) {
    if state.dom.get(pair.0).is_none() || state.dom.get(pair.1).is_none() { return; }
    // (of two bodies of this client's, the one given to it last, of those it moves)
    let mut newest: Option<(InstanceId, u64)> = None;
    for part in [pair.0, pair.1] {
        let root = joints::grid_root(state, &engine.reflection, part);
        if let Some(&serial) = roots.get(&root) && newest.is_none_or(|(_, other)| serial > other) && !joints::is_anchored(state, root) { newest = Some((root, serial)); }
    }
    let Some((root, serial)) = newest else { return };
    let parts = {
        let ids = bridge.ids.borrow();
        let (Some(a), Some(b)) = (ids.to_server.get(pair.0), ids.to_server.get(pair.1)) else { return };
        [a, b]
    };
    told.insert(keyed([pair.0, pair.1], 0).0, Told { parts, root, serial });
    packet(bridge, Packet::Touch { root, serial, began: true, parts, ends });
}

fn packet(bridge: &Bridge, packet: Packet) {
    bridge.send(Side::Client, Msg::Physics(Box::new(packet)));
}

/// Client, after its step and its poses: tells the server what the bodies it simulates (`roots`, each with its grant) began and
/// stopped touching, and once per grant, when it has stepped the body awake, all that it touches.
pub(in crate::world) fn send(engine: &Engine, state: &mut State, bridge: &Bridge, roots: &FxHashMap<InstanceId, u64>) {
    let Some(scene) = &mut state.physics else { return };
    let listening = scene.events.listening();
    let reports = &mut scene.events.reports;
    if reports.found.is_empty() && reports.told.is_empty() && !listening { return; }
    let found = std::mem::take(&mut reports.found);
    let mut told = std::mem::take(&mut reports.told);
    let mut known = std::mem::take(&mut reports.known);
    // (one ended for the server: it knows which ends heard of it)
    let over = |told: &Told| packet(bridge, Packet::Touch { root: told.root, serial: told.serial, began: false, parts: told.parts, ends: BOTH_ENDS });
    told.retain(|_, told| roots.get(&told.root) == Some(&told.serial));
    for (began, pair, ends) in found {
        if began {
            tell(engine, state, bridge, roots, &mut told, pair, ends);
        } else if let Some(told) = told.remove(&keyed([pair.0, pair.1], 0).0) {
            over(&told);
        }
    }
    // (a part that left or was freed ends its touches without a word)
    let scene = state.physics.as_ref().expect("installed physics state");
    told.retain(|&(a, b), told| {
        let open = scene.events.touches.is_open([a, b]);
        if !open { over(&*told); }
        open
    });
    if listening {
        known.retain(|root, _| roots.contains_key(root));
        // (one held still or asleep waits, for as long as that lasts)
        let moves = |root| scene.bodies.find(root).is_some_and(|body| scene.bodies.inv_mass[body] != 0.0 && !scene.sleep.sleeping(body));
        let mut fresh: Vec<(InstanceId, u64)> = roots.iter().map(|(&root, &serial)| (root, serial)).filter(|&(root, serial)| known.get(&root) != Some(&serial) && moves(root)).collect();
        fresh.sort_unstable();
        for (root, serial) in fresh {
            let scene = state.physics.as_ref().expect("installed physics state");
            let Some(body) = scene.bodies.find(root) else { continue };
            let touches = &scene.events.touches;
            let mut open: Vec<(PartPair, u8)> = Vec::new();
            for &part in &scene.bodies.parts[scene.bodies.meta[body].parts.clone()] {
                for link in touches.adjacent.get(part.index as usize).into_iter().flatten() {
                    let touch = &touches.edges[link.edge];
                    if touch.open && touch.can_report && touch.parts[link.end] == part { open.push(((touch.parts[0], touch.parts[1]), touch.reported)); }
                }
            }
            // (a contact found in the frame's last sample is reported in the next: all is known then)
            if open.iter().any(|&(_, reported)| reported == 0) { continue; }
            for (pair, reported) in open {
                if !told.contains_key(&keyed([pair.0, pair.1], 0).0) { tell(engine, state, bridge, roots, &mut told, pair, reported); }
            }
            known.insert(root, serial);
            packet(bridge, Packet::TouchesKnown { root, serial });
        }
    }
    let reports = &mut state.physics.as_mut().expect("installed physics state").events.reports;
    (reports.told, reports.known) = (told, known);
}
