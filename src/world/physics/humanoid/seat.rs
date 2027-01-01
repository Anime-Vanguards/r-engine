//! Seat and VehicleSeat attachment on the authoritative server. Studio 0.747
//! measure-humanoid/seats measures the weld and property signal ordering.
use std::rc::Rc;
use glam::{Affine3A, Mat3, Vec3};
use crate::{Engine, InstanceId, State, instance, loopback::replicate, lua::none, services::method, value::Value};
use crate::world::{frame, humanoid, joints, ownership, parts};

#[doc(hidden)]
pub use r_engine_kinds::world::physics::humanoid::seat::in_kinds;
pub(crate) use in_kinds::Seats;
pub(in crate::world) use in_kinds::{Asked, Told};
use in_kinds::{Boarding, Mount, Names, Riders, SEARCHES, WORDS};

pub(in crate::world) fn part(state: &State, humanoid: InstanceId) -> Option<InstanceId> {
    let n = state.humanoids.seats.as_ref()?.n;
    state.dom.raw_get(humanoid, n.seat_part)?.as_instance()
}

/// Server: whether the Humanoid is on the seat its `SeatPart` names. It can have kept the one it left (`release`).
pub(in crate::world) fn sits(state: &State, humanoid: InstanceId) -> bool {
    let (Some(seats), Some(seat)) = (&state.humanoids.seats, part(state, humanoid)) else { return false };
    state.dom.get(seat).is_some() && state.dom.raw_get(seat, seats.n.occupant).and_then(Value::as_instance) == Some(humanoid)
}

/// Server: the Humanoid goes into the state Seated (`on`) or out of it. Out of it a `SeatPart` it had kept is gone (`release`).
pub(in crate::world) fn turned(engine: &Engine, state: &mut State, humanoid: InstanceId, on: bool) {
    let Some(seats) = &mut state.humanoids.seats else { return };
    match seats.mounted.iter_mut().find(|m| m.humanoid == humanoid) {
        Some(mount) => mount.seated |= on,
        None if !on => left(engine, state, humanoid),
        None => {}
    }
}

/// Server: the Humanoid's player jumped off its seat; whether it sits on one.
pub(in crate::world) fn leave(state: &mut State, humanoid: InstanceId) -> bool {
    let Some(seats) = &mut state.humanoids.seats else { return false };
    let Some(mount) = seats.mounted.iter_mut().find(|m| m.humanoid == humanoid) else { return false };
    mount.leaving = true;
    true
}

/// The Humanoid reads no SeatPart from now on: on its client, where it jumped off (the seat itself lets go on the server), and in `turned`.
pub(in crate::world) fn left(engine: &Engine, state: &mut State, humanoid: InstanceId) {
    let Some(seats) = &state.humanoids.seats else { return };
    let seat_part = seats.n.seat_part;
    instance::raw_set(state, &engine.reflection, &engine.hooks.borrow(), humanoid, seat_part, Value::Nil);
}

pub(in crate::world) fn install(engine: &Rc<Engine>) {
    let Some(n) = Names::new(&engine.reflection) else { return };
    engine.state.borrow_mut().humanoids.seats = Some(Seats { n, mounted: Vec::new(), cooldowns: Vec::new(),
        boarding: Boarding::default(), told: std::collections::BTreeMap::new(), words: 0, riders: Riders::default(),
    });
    let enter = method(move |_, engine, seat, args| {
        let Some(h) = parts::object_argument(args, 1)? else { return crate::lua::raise("Argument 1 missing or nil") };
        attach(engine, seat, h, false);
        Ok(none())
    });
    let mut behaviors = engine.behaviors.borrow_mut();
    for class in [n.seat, n.vehicle] { behaviors.add_method(class, n.sit, enter.clone()); }
    if engine.options.server() {
        let weak = Rc::downgrade(engine);
        // Only Disabled can dismount a seat.
        engine.hooks.borrow_mut().add_non_motion_hook(&[n.disabled], Box::new(move |state, seat, name| {
            if name == n.disabled && state.dom.boolean(seat, name) == Some(true) && let Some(engine) = weak.upgrade() {
                throw_off(&engine, state, seat);
            }
        }));
    }
}

/// Server: `Disabled` goes on, and the seat's rider is off it at once, though the Humanoid keeps its `SeatPart` until `release` at the next
/// step. `Sit()` puts another one on the seat meanwhile (Studio 0.751: tools/parity/probes/loopback/studio_seat_next_rider.luau).
fn throw_off(engine: &Engine, state: &mut State, seat: InstanceId) {
    let now = state.sched.now;
    let Some(seats) = &mut state.humanoids.seats else { return };
    let n = seats.n;
    let Some(rider) = state.dom.raw_get(seat, n.occupant).and_then(Value::as_instance) else { return };
    let Some(&mount) = seats.mounted.iter().find(|m| (m.seat, m.humanoid) == (seat, rider)) else { return };
    seats.pause(seat, now);
    let (reflection, hooks) = (&engine.reflection, engine.hooks.borrow());
    instance::raw_set(state, reflection, &hooks, rider, n.sit, Value::Bool(false));
    crate::services::players::destroy_tree(state, reflection, &hooks, mount.weld);
    instance::raw_set(state, reflection, &hooks, seat, n.occupant, Value::Nil);
}

fn size_of(state: &State, n: &Names, part: InstanceId) -> Vec3 {
    state.dom.raw_get(part, n.size).and_then(frame::vector_of).unwrap_or(Vec3::ZERO)
}

/// How far under the middle of its root a Humanoid touches the seat. R15: the height of its left hip, down the rig's attachments, and half
/// the thigh's depth, as the leg goes forward; of several children with one name the first counts, and what the rig lacks counts nothing.
/// R6: half the height of its assembly's root part and half a stud; its legs count only where one of them is that part. `HipHeight` plays
/// no part (Studio 0.751: tools/parity/probes/loopback/studio_seat_weld.luau).
fn sitting_height(state: &mut State, reflection: &crate::Reflection, n: &Names, humanoid: InstanceId, root: InstanceId) -> f32 {
    if !humanoid::has_r15(state, humanoid) {
        let part = joints::grid_root(state, reflection, root);
        return size_of(state, n, part).y * 0.5 + 0.5;
    }
    let child = |parent: InstanceId, name: &[u8], class| state.dom.children_of(parent).iter().copied()
        .find(|&child| state.dom.at(child).name.as_bytes() == name).filter(|&child| reflection.class(state.dom.at(child).class).is_a(class));
    let holder = state.dom.at(humanoid).parent;
    let [torso, thigh] = [b"LowerTorso".as_slice(), b"LeftUpperLeg".as_slice()].map(|name| holder.and_then(|holder| child(holder, name, n.part)));
    let at = |part: Option<InstanceId>, name: &[u8]| part.and_then(|part| child(part, name, n.attachment))
        .map_or(Vec3::ZERO, |attachment| frame::affine_of(state.dom.raw_get(attachment, n.cframe)).translation.into());
    let hip = at(Some(root), b"RootRigAttachment").y - at(torso, b"RootRigAttachment").y + at(torso, b"LeftHipRigAttachment").y;
    thigh.map_or(Vec3::ZERO, |part| size_of(state, n, part)).z * 0.5 - at(thigh, b"LeftHipRigAttachment").z - hip
}

/// Right after a step, before PostSimulation: a Humanoid sits down on a seat when a part right in its character begins to touch it, from
/// any side, a seat it walks through too, with `EvaluateStateMachine` off too. One that is there already stays standing when `Disabled`
/// goes off, and sits down when `CanTouch` goes off and on, which begins the touch anew. One that stands on it also does when `CanCollide`
/// goes off, as another part of it touches the seat then. The side that moves the character decides, and of an anchored one the side that
/// moves the seat, by what it reads of the seat itself and by its own `Seated` switch. A side that takes the body over finds the touch anew
/// unless it moves the seat: then it has seen the touch all along. Of a player's client the server takes the word wherever its own seat is
/// and whatever that one's `Disabled` and `CanTouch` say (Studio 0.751: tools/parity/probes/loopback/studio_seat_touch.luau,
/// studio_seat_touch_sides.luau and studio_seat_touch_again.luau). That word counts here if the client still has the grant it moved the
/// body under when it arrives, not once the server took that body over, nor from the step on that follows its scripts moving it. Under a
/// new grant the client says again what the server hadn't heard, if the touch goes on (`again`). An owner that changes after the word
/// arrived, before the step it sits down at, changes nothing. None of that is measured. A Humanoid that kept its `SeatPart` from a seat it
/// left (`release`) isn't seated on its client's word, only on another seat, by its `Sit()` or where the server decides
/// (studio_seat_part_kept.luau there).
pub(in crate::world) fn touched(engine: &Engine) {
    again(engine);
    let mut boarded = match &mut engine.state.borrow_mut().physics {
        Some(scene) if !scene.events.boarded.is_empty() => std::mem::take(&mut scene.events.boarded),
        _ => return,
    };
    in_turn(engine, &mut boarded, |(seat, limb, landed), riders| met(engine, seat, limb, landed, riders));
    if let Some(scene) = &mut engine.state.borrow_mut().physics && scene.events.boarded.is_empty() { scene.events.boarded = boarded; }
}

/// Client: what it says of a touch doesn't count if a newer grant has replaced the one it said it under by the time it arrives, as one does
/// when the server's scripts move the character. So it says it again under that one while the touch goes on, as it does the touches scripts
/// hear of (events/reports.rs `send`). Not what the server heard: its answer to that is here before any later grant. Nor once `CanTouch` of
/// the seat or of that part is off: such a touch is over for a seat until it begins anew once that is on again. What began anew at this
/// step is said for that (`met`).
fn again(engine: &Engine) {
    let state = &mut *engine.state.borrow_mut();
    let Some(seats) = state.humanoids.seats.as_mut().filter(|seats| !seats.told.is_empty()) else { return };
    let (n, mut told, mut riders) = (seats.n, std::mem::take(&mut seats.told), std::mem::take(&mut seats.riders));
    let anew: rustc_hash::FxHashSet<_> = state.physics.iter().flat_map(|scene| scene.events.boarded.iter().copied()).collect();
    let mut repeated = Vec::new();
    told.retain(|_, one| {
        if anew.contains(&(one.seat, one.limb, one.landed)) { return false; }
        let touch = |part| state.dom.get(part).is_some() && state.dom.boolean(part, n.can_touch) != Some(false);
        if !touch(one.seat) || !touch(one.limb) { return false; }
        let Some(model) = state.dom.get(one.humanoid).and_then(|humanoid| humanoid.parent) else { return false };
        let Some((_, root)) = rider(engine, state, &n, model, &mut riders).filter(|&(humanoid, _)| humanoid == one.humanoid) else { return false };
        let mover = decider(engine, state, root, one.seat);
        let Some(under) = ownership::board_under(engine, state, mover, model, one.seat) else { return false };
        let goes_on = if one.landed {
            // (what landed is the root, and another part may be that by now)
            one.limb == root && state.humanoids.control.as_ref().is_some_and(|control| {
                let control = control.borrow();
                control.index(one.humanoid).is_some_and(|i| control.rigs[i].seat_below == Some(one.seat))
            })
        } else {
            state.physics.as_ref().is_some_and(|scene| scene.events.touches.is_open([one.seat, one.limb]))
        };
        if !goes_on { return false; }
        if under != one.under { repeated.push((one.seat, one.limb, one.landed)); }
        under == one.under
    });
    let held = riders.len();
    crate::dom::clear_map(&mut riders, held);
    if let Some(seats) = &mut state.humanoids.seats { (seats.told, seats.riders) = (told, riders); }
    if let Some(scene) = &mut state.physics { scene.events.boarded.append(&mut repeated); }
}

/// Client: the server heard what it asked for by that number.
pub(in crate::world) fn heard(state: &mut State, word: u64) {
    let Some(seats) = &mut state.humanoids.seats else { return };
    if seats.told.remove(&word).is_some() && crate::testing::on() { WORDS.set((WORDS.get().0, WORDS.get().1 + 1)); }
}

/// The body whose side decides whether the character of `root` sits down on `seat`: the character's, or for an anchored one the seat's
fn decider(engine: &Engine, state: &mut State, root: InstanceId, seat: InstanceId) -> InstanceId {
    let mover = joints::grid_root(state, &engine.reflection, root);
    if joints::is_anchored(state, mover) { joints::grid_root(state, &engine.reflection, seat) } else { mover }
}

/// Goes through `list` in its order with one `Riders`, so that a parent is searched once however often it comes up. After a call that says
/// that somebody sat down they are searched again: that nothing else in the tree changed with it isn't relied on.
fn in_turn<T>(engine: &Engine, list: &mut Vec<T>, each: impl Fn(T, &mut Riders) -> bool) {
    let mut riders = engine.state.borrow_mut().humanoids.seats.as_mut().map(|seats| std::mem::take(&mut seats.riders)).unwrap_or_default();
    let mut held = 0;
    for one in list.drain(..) {
        let sat = each(one, &mut riders);
        held = held.max(riders.len());
        if sat { riders.clear(); }
    }
    crate::dom::clear_map(&mut riders, held);
    if let Some(seats) = &mut engine.state.borrow_mut().humanoids.seats { seats.riders = riders; }
}

/// The Humanoid right in `holder`, the first one, and its root
fn rider(engine: &Engine, state: &State, n: &Names, holder: InstanceId, riders: &mut Riders) -> Option<(InstanceId, InstanceId)> {
    *riders.entry(holder).or_insert_with(|| {
        if crate::testing::on() { SEARCHES.set(SEARCHES.get() + 1); }
        let humanoid = state.dom.find_child_of_class(holder, n.humanoid)?;
        Some((humanoid, humanoid::root_part(state, &engine.reflection, humanoid)?))
    })
}

/// `limb` began to touch `seat`, or the seat became the floor of its character (`landed`): the Humanoid it is of sits down there if this side
/// moves it and it may. Whether it sat down here.
fn met(engine: &Engine, seat: InstanceId, limb: InstanceId, landed: bool, riders: &mut Riders) -> bool {
    let mut state = engine.state.borrow_mut();
    let Some(n) = state.humanoids.seats.as_ref().map(|seats| seats.n) else { return false };
    let Some(holder) = state.dom.get(limb).and_then(|limb| limb.parent) else { return false };
    if state.dom.get(seat).is_none() || state.dom.boolean(seat, n.disabled) == Some(true) { return false; }
    let Some((humanoid, root)) = rider(engine, &state, &n, holder, riders) else { return false };
    let mover = decider(engine, &mut state, root, seat);
    if ownership::remote(engine, &state, mover) { return false; }
    let server = engine.options.server();
    if !humanoid::may_sit(&state, humanoid, !server) { return false; }
    if !server {
        let Some(under) = ownership::board_under(engine, &mut state, mover, holder, seat) else { return false };
        let seats = state.humanoids.seats.as_mut().unwrap();
        seats.words += 1;
        let (word, told) = (seats.words, Told { seat, limb, landed, humanoid, under });
        seats.told.insert(word, told);
        if crate::testing::on() { WORDS.set((WORDS.get().0 + 1, WORDS.get().1)); }
        ownership::board(engine, holder, word, &told);
        return false;
    }
    drop(state);
    attach(engine, seat, humanoid, true)
}

/// Server: the Humanoid sits down at the next step on the seat its player's client, which moved it then, says it touched.
pub(in crate::world) fn board(state: &mut State, asked: Asked) {
    if let Some(seats) = &mut state.humanoids.seats { seats.boarding.add(asked); }
}

/// Server: puts the Humanoid on the seat. By `touch` not within three seconds after anybody left that seat, and never on the one it kept
/// as it got off (`release`): Studio's `Sit()` doesn't (studio_seat_part_kept.luau), and here a touch that the server decides doesn't
/// either, which isn't measured. Whether it changed anything.
pub(in crate::world) fn attach(engine: &Engine, seat: InstanceId, humanoid: InstanceId, touch: bool) -> bool {
    if !engine.options.server() { return false; }
    let reflection = &engine.reflection;
    let mut state = engine.state.borrow_mut();
    let Some(seats) = &state.humanoids.seats else { return false };
    let n = seats.n;
    if !state.dom.get(seat).is_some_and(|part| part.class == n.seat || part.class == n.vehicle)
        || state.dom.get(humanoid).is_none_or(|h| h.class != n.humanoid)
        || state.dom.number(humanoid, n.health).is_some_and(|health| health <= 0.0)
        || state.dom.raw_get(seat, n.occupant).and_then(Value::as_instance).is_some() || seats.mounted.iter().any(|m| m.humanoid == humanoid)
        || part(&state, humanoid) == Some(seat)
        || touch && seats.cooldowns.iter().any(|&(left, until)| left == seat && state.sched.now < until) {
        return false;
    }
    let Some(root) = humanoid::root_part(&state, reflection, humanoid) else { return false };
    let world = joints::world_root(&state, reflection, seat);
    if world != Some(engine.world().workspace) || world != joints::world_root(&state, reflection, root) { return false; }
    let weld = instance::create_named(&mut state, reflection, n.weld, "SeatWeld");
    // (the middle of the seat's top against the point the Humanoid sits on, their Z axes up: the same probe)
    let top = size_of(&state, &n, seat).y * 0.5;
    let up = Mat3::from_cols(Vec3::X, Vec3::NEG_Z, Vec3::Y);
    for (end, y) in [(n.c0, top), (n.c1, -sitting_height(&mut state, reflection, &n, humanoid, root))] {
        // (a height that isn't finite, as from an attachment at an infinite Y or a NaN Z: no height, and no turn either)
        let frame = if y.is_finite() { Affine3A::from_mat3_translation(up, Vec3::Y * y) } else { Affine3A::IDENTITY };
        instance::raw_set_silent(&mut state, reflection, weld, end, frame::cframe_value(&frame));
    }
    instance::raw_set_silent(&mut state, reflection, weld, n.part0, Value::Instance(seat));
    instance::raw_set_silent(&mut state, reflection, weld, n.part1, Value::Instance(root));
    let hooks = engine.hooks.borrow();
    // (a client hears Sit, Occupant, SeatPart, then the SeatWeld: Studio 0.747, tools/parity/probes/loopback/seat_replication.luau)
    let heard = [
        (humanoid, Some(n.sit)),
        (seat, Some(n.occupant)),
        (humanoid, Some(n.seat_part)),
        (weld, None),
    ];
    let seated = replicate::in_order(&mut state, &heard, |state| {
        if instance::set_parent(state, reflection, &hooks, weld, Some(seat)).is_err() { return false; }
        instance::raw_set(state, reflection, &hooks, seat, n.occupant, Value::Instance(humanoid));
        instance::raw_set(state, reflection, &hooks, humanoid, n.seat_part, Value::Instance(seat));
        instance::raw_set(state, reflection, &hooks, humanoid, n.sit, Value::Bool(true));
        true
    });
    let mount = Mount { seat, humanoid, root, weld, leaving: false, seated: humanoid::seated(&state, humanoid).0 };
    if seated { state.humanoids.seats.as_mut().unwrap().mounted.push(mount); }
    true
}

/// Server, before the Humanoids' step: the seats let go, then the players whose clients said so sit down.
pub(in crate::world) fn advance(engine: &Engine) {
    release(engine);
    let Some(mut boarding) = engine.state.borrow_mut().humanoids.seats.as_mut().and_then(|seats| seats.boarding.take()) else { return };
    in_turn(engine, &mut boarding, |Asked { seat, humanoid, character, player }, riders| {
        // (since the client asked, a script may have put the Humanoid into another rig, given the player another character, or both:
        // only the character that touched the seat sits down)
        let still = {
            let state = engine.state.borrow();
            let Some(n) = state.humanoids.seats.as_ref().map(|seats| seats.n) else { return false };
            ownership::character(&state, engine, player) == Some(character) && state.dom.get(character).is_some()
                && rider(engine, &state, &n, character, riders).is_some_and(|(own, _)| own == humanoid) && part(&state, humanoid).is_none()
        };
        still && attach(engine, seat, humanoid, true)
    });
    if let Some(seats) = &mut engine.state.borrow_mut().humanoids.seats { seats.boarding.done(boarding); }
}

/// The seats whose rider got up, was thrown off or went let go. A Humanoid that was never in the state Seated on the server while it sat,
/// because that is switched off there, keeps its `SeatPart` on the server. No client reads that one (replicate.rs `kept_seat`). It is gone once the
/// Humanoid leaves the state Seated the next time (`turned`), and `Sit()` on another seat replaces it (Studio 0.751:
/// tools/parity/probes/loopback/studio_seat_part_kept.luau).
fn release(engine: &Engine) {
    let mut state = engine.state.borrow_mut();
    let now = state.sched.now;
    let Some(seats) = &mut state.humanoids.seats else { return };
    seats.cooldowns.retain(|&(_, until)| until > now);
    let n = seats.n;
    for index in (0..seats.mounted.len()).rev() {
        let m = state.humanoids.seats.as_ref().unwrap().mounted[index];
        let gone = |id| state.dom.get(id).is_none_or(|instance| instance.parent.is_none());
        // (`throw_off`: only the Humanoid's side is left, and the seat can have its next rider by now)
        let thrown_off = state.dom.get(m.seat).is_none() || state.dom.raw_get(m.seat, n.occupant).and_then(Value::as_instance) != Some(m.humanoid);
        let release = m.leaving || thrown_off || gone(m.seat) || gone(m.humanoid) || gone(m.root) || gone(m.weld)
            || state.dom.at(m.weld).parent != Some(m.seat)
            || state.dom.raw_get(m.weld, n.part1).and_then(Value::as_instance) != Some(m.root)
            || state.dom.boolean(m.humanoid, n.sit) != Some(true)
            // (but for a player's that is anchored itself: tools/parity/probes/loopback/studio_anchored_character_state.luau)
            || state.dom.boolean(m.humanoid, n.jump) == Some(true) && !(joints::is_anchored(&state, m.root) && state.ownership.granted(m.root).is_some())
            || state.dom.number(m.humanoid, n.health).is_some_and(|health| health <= 0.0)
            || joints::world_root(&state, &engine.reflection, m.root) != Some(engine.world().workspace)
            || joints::world_root(&state, &engine.reflection, m.seat) != Some(engine.world().workspace);
        if !release { continue; }
        let keeps = !m.seated && !humanoid::seated(&state, m.humanoid).1;
        let seats = state.humanoids.seats.as_mut().unwrap();
        seats.mounted.swap_remove(index);
        let reflection = &engine.reflection;
        let hooks = engine.hooks.borrow();
        let let_go = |state: &mut State| {
            if state.dom.get(m.humanoid).is_none() { return; }
            if keeps { replicate::tell(state, m.humanoid, n.seat_part, false); } else { instance::raw_set(state, reflection, &hooks, m.humanoid, n.seat_part, Value::Nil); }
        };
        if thrown_off {
            let_go(&mut state);
            continue;
        }
        seats.pause(m.seat, now);
        // (a client standing up hears SeatPart, Sit, then the weld's removal and Occupant: the same probe, left by Jump)
        let heard = [
            (m.humanoid, Some(n.seat_part)),
            (m.humanoid, Some(n.sit)),
            (m.weld, None),
            (m.seat, Some(n.occupant)),
        ];
        replicate::in_order(&mut state, &heard, |state| {
            let_go(state);
            instance::raw_set(state, reflection, &hooks, m.seat, n.occupant, Value::Nil);
            if state.dom.get(m.weld).is_some() { crate::services::players::destroy_tree(state, reflection, &hooks, m.weld); }
            if state.dom.get(m.humanoid).is_some() { instance::raw_set(state, reflection, &hooks, m.humanoid, n.sit, Value::Bool(false)); }
        });
    }
}
