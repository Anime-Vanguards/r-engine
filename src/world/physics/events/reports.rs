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
//!
//! The documentation leaves the rest open; here a report takes effect as it arrives (with `--receive-buffer` too, where the pose it
//! belongs to shows later), and a part only one of the two sides has is in no report, as the other side could not name it.
use std::collections::BTreeMap;

use rustc_hash::{FxHashMap, FxHashSet};

use super::{BOTH_ENDS, InterestChange, PartPair, TouchNames, sync_interest};
use crate::{
    Engine, InstanceId, State, instance,
    loopback::{Bridge, Side, bridge::Msg},
    value::Value,
    world::{joints, ownership::{self, Packet}},
};

/// Frames after a touch between two players' parts ended in which the other player's word of the pair is taken for the same touch,
/// seen later (r-engine's choice: well over what a message and `--receive-buffer` take)
const ECHO: u64 = 60;

#[derive(Default)]
pub(in crate::world) struct Reports {
    /// Client: the parts whose TouchInterest is a copy of the server's
    pub copied: FxHashSet<InstanceId>,
    /// Client: the tree changed since [`watch_copies`] last looked
    pub moved: bool,
    copies: usize,
    /// Client: the step's touches that began (true) or ended, with the ends they were reported to
    pub found: Vec<(bool, PartPair, u8)>,
    /// Client: the touches the server was told of and that go on
    told: BTreeMap<PartPair, Told>,
    /// Client: the grant under which the server was last told all that a body touches
    known: FxHashMap<InstanceId, u64>,
    /// Server: the touches under way that a player reported, or that the server found before it gave the body to one
    open: BTreeMap<PartPair, Open>,
    /// Server: who spoke for a pair of two players' parts last, and until when the other is not heard ([`ECHO`])
    spoke: BTreeMap<PartPair, (InstanceId, u64)>,
}

struct Told {
    /// The pair in the server's ids (a part freed here has no id there any more)
    parts: [InstanceId; 2],
    root: InstanceId,
    serial: u64,
}

struct Open {
    /// The body whose owner speaks for the pair, its grant, and whether that owner has named the pair under it
    root: InstanceId,
    serial: u64,
    known: bool,
    /// The ends whose Touched fired and whose TouchEnded has not
    reported: u8,
}

/// A pair by its parts' order, its ends' bits with it.
fn keyed(parts: [InstanceId; 2], ends: u8) -> (PartPair, u8) {
    let [a, b] = parts;
    if a <= b { ((a, b), ends) } else { ((b, a), (ends & 1) << 1 | ends >> 1) }
}

impl Reports {
    /// Server: the ends of a touch its own step found that have heard of it already, while the body was a player's.
    pub fn taken_over(&mut self, pair: PartPair) -> u8 {
        if self.open.is_empty() { return 0; }
        let (key, _) = keyed([pair.0, pair.1], 0);
        let Some(open) = self.open.remove(&key) else { return 0 };
        // (back in the caller's order)
        if key == pair { open.reported } else { (open.reported & 1) << 1 | open.reported >> 1 }
    }

    /// CanTouch went off on `part`: it hears no more of its touches, as of those its own side finds.
    pub fn mute(&mut self, part: InstanceId) {
        for (&(a, b), open) in &mut self.open {
            if a == part { open.reported &= !1; }
            if b == part { open.reported &= !2; }
        }
    }
}

/// Fires Touched or TouchEnded on the `ends` of a pair, and a Touched that begins on an end that is a part of a listening Humanoid's
/// character (`limbs`, [`super::sync_humanoid`]) on that Humanoid too, with the other part and the limb, unless the other part is of the
/// same character ("This event will not fire when limbs belonging to the Humanoid come into contact with themselves", Roblox's Humanoid
/// reference). A part or Humanoid that has no listener left after it is `spent`.
pub(super) fn fire(state: &mut State, names: &TouchNames, began: bool, (a, b): PartPair, ends: u8, limbs: [Option<InstanceId>; 2], spent: &mut Vec<InstanceId>) -> bool {
    let event = if began { names.begin } else { names.end };
    let mut fired = false;
    if state.dom.get(a).is_none() || state.dom.get(b).is_none() { return false; }
    for (end, (part, other)) in [(a, b), (b, a)].into_iter().enumerate() {
        if ends & (1 << end) == 0 { continue; }
        if instance::has_event_handlers(state, part, event) {
            instance::fire_event(state, part, event, vec![Value::Instance(other)]);
            fired = true;
            if !instance::has_event_handlers(state, part, names.begin) && !instance::has_event_handlers(state, part, names.end) {
                spent.push(part);
            }
        }
        let Some(humanoid) = limbs[end].filter(|&humanoid| began && state.dom.get(humanoid).is_some()) else { continue };
        let own = state.dom.at(humanoid).parent.is_some_and(|character| other == character || state.dom.is_descendant_of(other, character));
        if !own && instance::has_event_handlers(state, humanoid, names.begin) {
            instance::fire_event(state, humanoid, names.begin, vec![Value::Instance(other), Value::Instance(part)]);
            fired = true;
            if !instance::has_event_handlers(state, humanoid, names.begin) { spent.push(humanoid); }
        }
    }
    fired
}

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
        match state.ownership.granted(root) {
            Some((_, serial)) => *owner = Some((root, serial)),
            None if joints::is_anchored(state, root) => {}
            None => return Speaker::Server,
        }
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
            if reported != 0 { events.reports.open.insert(key, Open { root, serial, known: false, reported }); }
        }
    }
}

/// Server: a touch that the owner of `root` found, under its grant `serial` (checked by the caller). The parts are the server's ids.
pub(in crate::world) fn receive(engine: &Engine, state: &mut State, [root, a, b]: [InstanceId; 3], serial: u64, began: bool, ends: u8) {
    let workspace = engine.world().workspace;
    if a == b || [a, b].into_iter().any(|part| state.dom.get(part).is_none() || !state.dom.is_descendant_of_home(part, workspace)) { return; }
    let (key, ends) = keyed([a, b], ends & BOTH_ENDS);
    let Speaker::Players(owners) = speaker(engine, state, key) else { return };
    if ends == 0 || !owners.contains(&Some((root, serial))) { return; }
    let now = state.sched.frame;
    let Some(scene) = &mut state.physics else { return };
    let Reports { open, spoke, .. } = &mut scene.events.reports;
    // (two owners: the other one is heard when this one's word of the pair is out, or its grant is)
    let both = owners.iter().all(Option::is_some);
    let holds = |by: InstanceId, under: Option<u64>| by != root && owners.iter().flatten().any(|&(other, serial)| other == by && under.is_none_or(|under| under == serial));
    if both {
        spoke.retain(|_, &mut (_, until)| now < until);
        let held = match open.get(&key) {
            Some(touch) => touch.known && holds(touch.root, Some(touch.serial)),
            None => spoke.get(&key).is_some_and(|&(by, _)| holds(by, None)),
        };
        if held { return; }
        if !began { spoke.insert(key, (root, now + ECHO)); }
    }
    let ends = if began {
        let touch = open.entry(key).or_insert(Open { root, serial, known: false, reported: 0 });
        // (one that went on through a change of owner was heard of already)
        let new = if touch.known && (touch.root, touch.serial) == (root, serial) { ends } else { ends & !touch.reported };
        (touch.root, touch.serial, touch.known) = (root, serial, true);
        touch.reported |= ends;
        new
    } else {
        open.remove(&key).map_or(0, |touch| touch.reported & ends)
    };
    fire_now(engine, state, began, key, ends);
}

/// Server: the owner of `root` has named all it touches under grant `serial`: the rest ended while the body changed hands.
pub(in crate::world) fn receive_known(engine: &Engine, state: &mut State, root: InstanceId, serial: u64) {
    let Some(scene) = &state.physics else { return };
    let unknown: Vec<PartPair> = scene.events.reports.open.iter()
        .filter(|(_, open)| open.root == root && (!open.known || open.serial != serial)).map(|(&key, _)| key).collect();
    for key in unknown {
        let there = state.dom.get(key.0).is_some() && state.dom.get(key.1).is_some();
        // (one the server simulates an end of by now is its own step's to end: settle)
        if there && matches!(speaker(engine, state, key), Speaker::Players(_)) { end(engine, state, key); }
    }
}

fn end(engine: &Engine, state: &mut State, key: PartPair) -> bool {
    let ended = state.physics.as_mut().and_then(|scene| scene.events.reports.open.remove(&key));
    ended.is_some_and(|open| fire_now(engine, state, false, key, open.reported))
}

/// Server, after its step: ends the reported touches whose parts left the Workspace or that nobody moves any more, and those of a
/// body the server simulates again that its own step did not find. Whether an event fired.
pub(in crate::world) fn settle(engine: &Engine) -> bool {
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let keys: Vec<PartPair> = match &state.physics {
        Some(scene) if !scene.events.reports.open.is_empty() => scene.events.reports.open.keys().copied().collect(),
        _ => return false,
    };
    let workspace = engine.world().workspace;
    let mut fired = false;
    for key in keys {
        let parts = [key.0, key.1];
        let there = parts.into_iter().all(|part| state.dom.get(part).is_some() && state.dom.is_descendant_of_home(part, workspace));
        let over = !there || match speaker(engine, state, key) {
            // (of two owners, the one that spoke for the pair let go of a body that stands anchored now)
            Speaker::Players(owners) => {
                let by = state.physics.as_ref().expect("installed physics state").events.reports.open[&key].root;
                !owners.iter().flatten().any(|&(root, _)| root == by)
            }
            Speaker::Nobody => true,
            Speaker::Server => {
                let scene = state.physics.as_ref().expect("installed physics state");
                let moves = |part| scene.bodies.find(part).is_some_and(|id| scene.bodies.inv_mass[id] > 0.0 && !scene.sleep.sleeping(id));
                parts.into_iter().any(moves) && !scene.events.touches.is_open(parts)
            }
        };
        if over { fired |= end(engine, state, key); }
    }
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
    // (of two bodies of this client's, the one given to it last)
    let mut newest: Option<(InstanceId, u64)> = None;
    for part in [pair.0, pair.1] {
        let root = joints::grid_root(state, &engine.reflection, part);
        if let Some(&serial) = roots.get(&root) && newest.is_none_or(|(_, other)| serial > other) { newest = Some((root, serial)); }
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
        let mut fresh: Vec<(InstanceId, u64)> = roots.iter().map(|(&root, &serial)| (root, serial)).filter(|(root, serial)| known.get(root) != Some(serial)).collect();
        fresh.sort_unstable();
        for (root, serial) in fresh {
            let scene = state.physics.as_ref().expect("installed physics state");
            let Some(body) = scene.bodies.find(root) else { continue };
            if scene.bodies.inv_mass[body] == 0.0 || scene.sleep.sleeping(body) { continue; }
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

/// Client: whether the touches its step finds are kept for the server ([`Reports::found`]).
pub(super) fn reporting(state: &State) -> bool {
    ownership::simulates_for_server(state)
}
