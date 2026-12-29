//! Seat and VehicleSeat attachment on the authoritative server. Studio 0.747
//! measure-humanoid/seats measures the weld and property signal ordering.
use std::rc::Rc;
use glam::{Affine3A, Mat3, Vec3};
use crate::{Engine, InstanceId, State, instance, loopback::replicate, lua::none, services::method, value::Value};
use crate::world::{frame, humanoid, joints, parts};

#[doc(hidden)]
pub use r_engine_kinds::world::physics::humanoid::seat::in_kinds;
pub(crate) use in_kinds::Seats;
use in_kinds::{Mount, Names};

pub(in crate::world) fn part(state: &State, humanoid: InstanceId) -> Option<InstanceId> {
    let n = state.humanoids.seats.as_ref()?.n;
    state.dom.raw_get(humanoid, n.seat_part)?.as_instance()
}

/// Server: the Humanoid's player jumped off its seat; whether it sits on one.
pub(in crate::world) fn leave(state: &mut State, humanoid: InstanceId) -> bool {
    let Some(seats) = &mut state.humanoids.seats else { return false };
    let Some(mount) = seats.mounted.iter_mut().find(|m| m.humanoid == humanoid) else { return false };
    mount.leaving = true;
    true
}

/// Client: the Humanoid that jumped off reads no SeatPart from now on. The seat itself lets go on the server.
pub(in crate::world) fn left(engine: &Engine, state: &mut State, humanoid: InstanceId) {
    let Some(seats) = &state.humanoids.seats else { return };
    let seat_part = seats.n.seat_part;
    instance::raw_set(state, &engine.reflection, &engine.hooks.borrow(), humanoid, seat_part, Value::Nil);
}

pub(in crate::world) fn install(engine: &Rc<Engine>) {
    let Some(n) = Names::new(&engine.reflection) else { return };
    engine.state.borrow_mut().humanoids.seats = Some(Seats { n, mounted: Vec::new(), cooldowns: Vec::new() });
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
            if name == n.disabled && state.dom.boolean(seat, name) == Some(true)
                && state.humanoids.seats.as_ref().is_some_and(|s| s.mounted.iter().any(|m| m.seat == seat))
                && let Some(engine) = weak.upgrade() {
                instance::raw_set(state, &engine.reflection, &engine.hooks.borrow(), seat, n.occupant, Value::Nil);
            }
        }));
    }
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

pub(in crate::world) fn attach(engine: &Engine, seat: InstanceId, humanoid: InstanceId, touch: bool) {
    if !engine.options.server() { return; }
    let reflection = &engine.reflection;
    let mut state = engine.state.borrow_mut();
    let Some(seats) = &state.humanoids.seats else { return };
    let n = seats.n;
    if !state.dom.get(seat).is_some_and(|part| part.class == n.seat || part.class == n.vehicle)
        || state.dom.get(humanoid).is_none_or(|h| h.class != n.humanoid)
        || state.dom.number(humanoid, n.health).is_some_and(|health| health <= 0.0)
        || touch && state.dom.boolean(seat, n.disabled) == Some(true)
        || state.dom.raw_get(seat, n.occupant).and_then(Value::as_instance).is_some() || part(&state, humanoid).is_some()
        || seats.cooldowns.iter().any(|&(s, h, until)| (s, h) == (seat, humanoid) && state.sched.now < until) {
        return;
    }
    let Some(root) = humanoid::root_part(&state, reflection, humanoid) else { return };
    let world = joints::world_root(&state, reflection, seat);
    if world != Some(engine.world().workspace) || world != joints::world_root(&state, reflection, root) { return; }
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
    if !seated { return; }
    state.humanoids.seats.as_mut().unwrap().mounted.push(Mount { seat, humanoid, root, weld, leaving: false });
}

pub(in crate::world) fn advance(engine: &Engine) {
    let mut state = engine.state.borrow_mut();
    let now = state.sched.now;
    let Some(seats) = &mut state.humanoids.seats else { return };
    seats.cooldowns.retain(|&(_, _, until)| until > now);
    let n = seats.n;
    for index in (0..seats.mounted.len()).rev() {
        let m = state.humanoids.seats.as_ref().unwrap().mounted[index];
        let gone = |id| state.dom.get(id).is_none_or(|instance| instance.parent.is_none());
        let vacated = state.dom.get(m.seat).is_none() || state.dom.raw_get(m.seat, n.occupant).and_then(Value::as_instance) != Some(m.humanoid);
        let release = m.leaving || vacated || gone(m.seat) || gone(m.humanoid) || gone(m.root) || gone(m.weld)
            || state.dom.at(m.weld).parent != Some(m.seat)
            || state.dom.raw_get(m.weld, n.part1).and_then(Value::as_instance) != Some(m.root)
            || state.dom.boolean(m.humanoid, n.sit) != Some(true)
            || state.dom.boolean(m.humanoid, n.jump) == Some(true)
            || state.dom.number(m.humanoid, n.health).is_some_and(|health| health <= 0.0)
            || joints::world_root(&state, &engine.reflection, m.root) != Some(engine.world().workspace)
            || joints::world_root(&state, &engine.reflection, m.seat) != Some(engine.world().workspace);
        if !release { continue; }
        let seats = state.humanoids.seats.as_mut().unwrap();
        seats.mounted.swap_remove(index);
        seats.cooldowns.push((m.seat, m.humanoid, now + 3.0));
        let reflection = &engine.reflection;
        let hooks = engine.hooks.borrow();
        // (a client standing up hears SeatPart, Sit, then the weld's removal and Occupant: the same probe, left by Jump)
        let heard = [
            (m.humanoid, Some(n.seat_part)),
            (m.humanoid, Some(n.sit)),
            (m.weld, None),
            (m.seat, Some(n.occupant)),
        ];
        replicate::in_order(&mut state, &heard, |state| {
            if state.dom.get(m.humanoid).is_some() { instance::raw_set(state, reflection, &hooks, m.humanoid, n.seat_part, Value::Nil); }
            if state.dom.get(m.seat).is_some() { instance::raw_set(state, reflection, &hooks, m.seat, n.occupant, Value::Nil); }
            if state.dom.get(m.weld).is_some() { crate::services::players::destroy_tree(state, reflection, &hooks, m.weld); }
            if state.dom.get(m.humanoid).is_some() { instance::raw_set(state, reflection, &hooks, m.humanoid, n.sit, Value::Bool(false)); }
        });
    }
}
