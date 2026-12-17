//! The constraints that act along the line between their attachments: a rod, a rope with its winch, a spring, and a plane, which
//! acts along Attachment0's X axis. What each holds comes from its reference page:
//! https://create.roblox.com/docs/reference/engine/classes/RodConstraint, RopeConstraint, SpringConstraint, PlaneConstraint.
use std::{cell::RefCell, rc::Rc};
use glam::Vec3;
use crate::{Engine, InstanceId, Value};
use super::super::rows::{Jacobian, Row, Step};
use super::{Coordinate, Inputs, Keys, Limits, Pair, Rows, cross_axis, drive::servo_command};

/// "Keeps two attachments separated by its defined Length."
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Rod {
    length: f32,
    /// LimitAngle0 and LimitAngle1 in radians while LimitsEnabled: "the maximum angle between the rod and" each attachment
    lean: Option<[f32; 2]>,
}

impl Rod {
    pub fn read(input: &Inputs<'_>) -> Self {
        let keys = input.keys;
        Self { length: input.number(keys.length).max(0.0),
            lean: input.enabled(keys.hinge_stops.enabled).then(|| keys.rod_angles.map(|key| input.number(key).clamp(0.0, 180.0).to_radians())) }
    }

    pub fn emit(&self, pair: &Pair, rows: &mut Rows<'_>) {
        let along = Coordinate::between(pair);
        pair.lock_row(along.row, along.value - self.length, rows);
        let Some(angles) = self.lean else { return };
        if along.value <= 0.0 { return; }
        for (side, maximum) in angles.into_iter().enumerate() {
            if maximum >= std::f32::consts::PI { continue; }
            let at = lean(pair, side, along.value);
            if at.value >= maximum { Limits::stop(&at, pair, at.value - maximum, 1.0, 0.0, rows); }
        }
    }
}

/// The angle between one attachment's X axis and the rod as it leaves that attachment (Studio 0.751, recording
/// physics-probes/eng-phys/constraints/2026-12-17-053224-ac0319, for LimitAngle1), and the row that moves it. The rod turns with its ends: a point speed `v` across it turns it at `direction × v / length`.
fn lean(pair: &Pair, side: usize, length: f32) -> Coordinate {
    let sign = if side == 0 { 1.0 } else { -1.0 };
    let direction = pair.gap() * (sign / length);
    let frame = pair.frames[side].rot;
    let (normal, value) = cross_axis(frame.x_axis, direction, 1e-6, || frame.y_axis);
    let mut row = pair.point_row(normal.cross(direction) * (sign / length));
    row.jacobian[side] = Jacobian { linear: row.jacobian[side].linear, angular: row.jacobian[side].angular - normal };
    Coordinate { row, value, angular: true }
}

#[derive(Clone, Copy, PartialEq)]
struct Winch {
    target: f32,
    speed: f32,
    force: f32,
    response: f32,
}

/// How much of WinchSpeed a running winch changes the rope's Length by: one 240 Hz step's worth each 60 Hz frame (Studio 0.751,
/// recording physics-probes/eng-phys/constraints/2026-12-17-053224-ac0319: 0.00833 studs a frame at WinchSpeed 2).
const REEL: f64 = 0.25;

/// The share of what is left of its way that a winch covers in one such step, nearer its goal than WinchSpeed lets it go (recording
/// physics-probes/eng-phys/fit_winch/2026-12-17-071030-88bb7c: within 1% for WinchResponsiveness 5 to 200).
fn closing(responsiveness: f64) -> f64 {
    let y = responsiveness / 480.0;
    y * y / (1.0 + 2.0 * y + y * y / 3.0)
}

/// "Prevents two attachments from separating further than a defined Length. The attachments can move closer together than this
/// length." With WinchEnabled a motor changes the rope's length to WinchTarget, at WinchSpeed with at most WinchForce. In the
/// recording above a running winch changes Length slowly ([`reel`]), and moves its ends only while they are further apart than that:
/// reeling in, the load keeps up with Length; letting out, it sinks at WinchSpeed to WinchTarget, ahead of Length. Nothing else
/// holds the rope while the winch runs: a load too heavy for WinchForce falls (recording rope_winch/2026-12-17-060246-9c1162).
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Rope {
    length: f32,
    restitution: f32,
    winch: Option<Winch>,
}

impl Rope {
    pub fn read(input: &Inputs<'_>) -> Self {
        let keys = input.keys;
        let number = |key| input.number(key).max(0.0);
        Self { length: number(keys.length), restitution: input.number(keys.hinge_stops.bounce).clamp(0.0, 1.0),
            winch: input.enabled(keys.winch_enabled).then(|| Winch { target: number(keys.winch_target), speed: number(keys.winch_speed),
                force: number(keys.winch_force), response: number(keys.winch_response) }) }
    }

    pub fn emit(&self, pair: &Pair, rows: &mut Rows<'_>) {
        let along = Coordinate::between(pair);
        if let Some(winch) = self.winch {
            let budget = winch.force * pair.dt;
            if budget > 0.0 && along.value > self.length {
                let mut row = along.row;
                row.target = servo_command(pair, pair.velocity(&row), winch.target - along.value, winch.speed, winch.response);
                row.min_impulse = -budget;
                row.max_impulse = 0.0;
                rows.push(row);
            }
        } else if along.value >= self.length { Limits::stop(&along, pair, along.value - self.length, 1.0, self.restitution, rows); }
    }
}

pub(in crate::world::physics) struct Winches {
    rope: crate::ClassId,
    keys: Rc<Keys>,
    /// The Lengths of the coming step
    written: RefCell<Vec<(InstanceId, f64)>>,
}

pub(super) fn install(engine: &Engine, keys: Rc<Keys>) {
    let Some(rope) = engine.reflection.class_id("RopeConstraint") else { return };
    let mut state = engine.state.borrow_mut();
    state.dom.count_of_class(rope);
    if let Some(scene) = &mut state.physics { scene.winches = Some(Winches { rope, keys, written: RefCell::default() }); }
}

/// Brings the Length of every rope in a world whose winch runs towards its WinchTarget, before each step.
pub(in crate::world::physics) fn reel(engine: &Engine, delta: f64) {
    let (length, mut written) = {
        let state = engine.state.borrow();
        let Some(Winches { rope, keys, written }) = state.physics.as_ref().and_then(|scene| scene.winches.as_ref()) else { return };
        if state.dom.tracked_count(*rope) == 0 { return; }
        let Some(slots) = state.dom.tracked_slots(*rope) else { return };
        let mut written = written.take();
        for id in slots.iter().filter_map(|&slot| state.dom.id_at_slot(slot)) {
            let input = Inputs { keys, state: &state, id };
            if !input.enabled(keys.winch_enabled) || !input.enabled(keys.enabled) { continue; }
            let (from, to) = (f64::from(input.number(keys.length)), f64::from(input.number(keys.winch_target).max(0.0)));
            let nearing = closing(f64::from(input.number(keys.winch_response).max(0.0))) * 60.0 * (to - from).abs();
            let most = nearing.min(f64::from(input.number(keys.winch_speed).max(0.0)) * REEL) * delta;
            if from == to || most <= 0.0 || keys.attachments(&state, id).is_none() || crate::world::joints::world_root(&state, &engine.reflection, id).is_none() { continue; }
            written.push((id, f64::from((from + (to - from).clamp(-most, most)) as f32)));
        }
        (keys.length, written)
    };
    let mut state = engine.state.borrow_mut();
    let hooks = engine.hooks.borrow();
    for (id, value) in written.drain(..) { crate::instance::raw_set(&mut state, &engine.reflection, &hooks, id, length, Value::Number(value)); }
    if let Some(winches) = state.physics.as_ref().and_then(|scene| scene.winches.as_ref()) { winches.written.replace(written); }
}

/// A force of Stiffness for each stud from FreeLength and of Damping for each stud/second, at most MaxForce; LimitsEnabled stops it
/// at MinLength and MaxLength "without restitution".
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Spring {
    rest: f32,
    stiffness: f32,
    damping: f32,
    force: f32,
    stops: Option<Limits>,
}

impl Spring {
    pub fn read(input: &Inputs<'_>) -> Self {
        let keys = input.keys;
        let number = |key| input.number(key).max(0.0);
        let stops = input.enabled(keys.hinge_stops.enabled).then(|| {
            let lower = number(keys.min_length);
            Limits { lower, upper: number(keys.max_length).max(lower), restitution: 0.0 }
        });
        Self { rest: input.number(keys.free_length), stiffness: number(keys.stiffness), damping: number(keys.damping),
            force: number(keys.max_force), stops }
    }

    pub fn emit(&self, step: &Step<'_>, pair: &Pair, rows: &mut Rows<'_>) {
        let along = Coordinate::between(pair);
        if let Some(row) = pair.spring(step, along.row, along.value - self.rest, self.stiffness, self.damping, self.force) { rows.push(row); }
        if let Some(stops) = self.stops { stops.emit(&along, pair, rows); }
    }
}

/// Attachment1 on the plane through Attachment0 "whose normal vector is the primary axis of Attachment0. Both parent assemblies
/// remain free to translate and rotate unless otherwise constrained."
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Plane;

impl Plane {
    pub fn emit(&self, pair: &Pair, rows: &mut Rows<'_>) {
        let normal: Vec3 = pair.frames[0].rot.x_axis;
        let row: Row = pair.rail_row(normal);
        pair.lock_row(row, pair.gap().dot(normal), rows);
    }
}
