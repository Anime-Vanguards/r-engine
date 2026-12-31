//! ControllerManager and the controllers it moves its RootPart with: GroundController, AirController, ClimbController and
//! SwimController (https://create.roblox.com/docs/reference/engine/classes/ControllerManager and beside it). Before each step the
//! manager's properties and its sensor (world/part_sensor.rs) are read once ([`before_step`]); each physical interval then gets
//! rows that bring the root's velocity to what they ask for, with at most the forces and torques they name.
//!
//! The reference gives each controller's goal, speeds and limits, not how quickly it closes in on its goal. The pace a turn closes
//! in at is measured in Studio ([`approach`]), and so is how a root under its GroundOffset is raised ([`RISE`]).
use std::{cell::RefCell, rc::Rc};
use glam::{Mat3, Vec3};
use crate::{ClassId, Engine, InstanceId, NameId, State, Value};
use crate::world::{frame, part_sensor, world_cframe, world_root_of};
use super::contact::Material;
use super::rows::{self, BodyId, Connection, Jacobian, Row, Source, Step};

#[doc(hidden)]
pub use r_engine_kinds::world::physics::controllers::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::world::physics::controllers::in_engine;
pub(crate) mod in_motion;
use in_kinds::{Kind, Turn};
pub(crate) use in_engine::{Registry, Shared};
use in_engine::{AirTurn, Control, Drive, Names, Surface};
use crate::world::physics::controllers::in_motion::DriveInMotion as _;

/// How fast a root under its GroundOffset is raised (studs a second), and the share of what is missing that is left after a 240th of
/// a second near the end. It is moved there without gaining speed: its velocity reads 0 all the way up, with gravity and without
/// (Studio 0.751, three sessions of our own automation tool, a client's roots under offsets 1, 3 and 6 with a sensor and without
/// one: every height to 0.0001 studs).
const RISE: f32 = 9.99;
const LEFT: f32 = 1.0 / 9.0;

/// The share of its GroundOffset a root comes to rest at.
const REST: f32 = 0.99;

/// How a root on the ground turns and comes upright, how one in the air turns and comes upright, and how a swimming one pitches and
/// rolls (Studio 0.751, recordings physics-probes/eng-phys/fit_turns/2026-12-17-071030-9ab69a and
/// fit_balance/2026-12-17-071030-17a653: these springs give every recorded step that no limit holds to 0.001 radians a second).
const GROUND_TURN: Pace = Pace { frequency: 50.0, foresees: 1.0, tips: false };
const GROUND_BALANCE: Pace = Pace { tips: true, ..GROUND_TURN };
const AIR_TURN: Pace = Pace { frequency: 20.0, foresees: 1.0, tips: false };
const AIR_BALANCE: Pace = Pace { foresees: -1.0, ..AIR_TURN };
const SWIM: Pace = Pace { frequency: 10.0, foresees: -1.0, tips: false };
/// A swimming root whose top is this near to its FacingDirection, in radians, turns the rest of the way at once (Studio 0.751,
/// recording automation/client/zz_turn_left: turns of 0.15 to 90 degrees, at BaseTurnSpeed 1 to 10, all close their last 0.1 degree so).
const SWIM_CLOSES: f32 = 0.1 * std::f32::consts::PI / 180.0;

struct Props<'a> { state: &'a State, id: InstanceId }

impl Props<'_> {
    fn number(&self, name: NameId) -> f32 {
        match self.state.dom.raw_get(self.id, name) {
            Some(Value::Number(n)) if !n.is_nan() => *n as f32,
            _ => 0.0,
        }
    }
    fn limit(&self, name: NameId) -> f32 { self.number(name).max(0.0) }
    fn on(&self, name: NameId) -> bool { self.state.dom.boolean(self.id, name) == Some(true) }
    fn vector(&self, name: NameId) -> Vec3 { self.state.dom.raw_get(self.id, name).and_then(frame::vector_of).filter(|v| v.is_finite()).unwrap_or(Vec3::ZERO) }
}

fn reference(state: &State, id: InstanceId, name: NameId) -> Option<InstanceId> {
    state.dom.raw_get(id, name).and_then(Value::as_instance).filter(|&target| state.dom.get(target).is_some())
}

struct Controllers {
    registry: Shared,
    /// The roots standing on a body that can move, and that body
    links: Vec<(BodyId, BodyId)>,
    /// The roots still being raised to their GroundOffset
    rising: Vec<BodyId>,
    /// A change of active controller between steps on the same manager and body keeps
    /// the load. Idle momentum and zero turn torque drop it (api_air_roll_lifecycle).
    last: rustc_hash::FxHashMap<(InstanceId, InstanceId), LastTurn>,
    feedback: Vec<TurnRow>,
}

struct LastTurn {
    axis: Vec3,
    torque: f32,
    delayed: f32,
    between_slices: bool,
}

struct TurnRow {
    owner: (InstanceId, InstanceId),
    index: usize,
    dt: f32,
    delayed: f32,
}

/// The controller `manager` activates and the root it drives. "It does not guarantee that the specified ControllerBase is, in fact,
/// active": one outside the manager or the root's world, or on an anchored root, is not.
fn activated(state: &State, names: &Names, manager: InstanceId) -> Option<(InstanceId, Kind, InstanceId)> {
    engaged(state, names, manager).filter(|&(.., root)| state.dom.boolean(root, names.anchored) != Some(true))
}

/// [`activated`], on an anchored root too.
fn engaged(state: &State, names: &Names, manager: InstanceId) -> Option<(InstanceId, Kind, InstanceId)> {
    let root = reference(state, manager, names.root_part)?;
    let controller = reference(state, manager, names.active_controller)?;
    let kind = names.kind(state.dom.at(controller).class)?;
    let world = world_root_of(state, &names.r, names.world, root)?;
    (state.dom.parent_of(controller) == Some(manager) && world_root_of(state, &names.r, names.world, manager) == Some(world))
        .then_some((controller, kind, root))
}

/// What the manager's sensor finds for its active controller; a GroundController without one looks for a floor itself, further down
/// when it stood on one at the step before (`before`, that step's drives).
fn sensed(engine: &Engine, names: &Names, before: &[Drive], manager: InstanceId, controller: InstanceId, kind: Kind, root: InstanceId) -> Option<part_sensor::Sensed> {
    let (sensor, offset) = {
        let state = engine.state.borrow();
        let sensor = reference(&state, manager, if kind == Kind::Climb { names.climb_sensor } else { names.ground_sensor });
        if sensor.is_some_and(|sensor| state.dom.at(sensor).class != names.sensor.class()) { return None; }
        (sensor, Props { state: &state, id: controller }.number(names.offset))
    };
    match sensor {
        Some(sensor) => part_sensor::refresh(engine, &names.sensor, sensor),
        None => (kind == Kind::Ground).then(|| {
            let stood = before.iter().any(|drive| drive.manager == manager && drive.root == root && matches!(drive.control, Control::Ground { .. }));
            part_sensor::unaided(engine, &names.sensor, root, offset, stood)
        }).flatten(),
    }
}

/// Reads every manager's properties and sensor for the coming step, and wakes a root whose orders changed.
pub(super) fn before_step(engine: &Engine) {
    let Some(shared) = engine.state.borrow().physics.as_ref().and_then(|scene| scene.controllers.clone()) else { return };
    let sensor = shared.borrow().names.sensor.clone();
    part_sensor::before_step(engine, &sensor);
    if shared.borrow().drives.is_empty() && engine.state.borrow().dom.tracked_count(shared.borrow().names.manager) == 0 { return; }
    let mut registry = shared.borrow_mut();
    let Registry { names, managers, drives, previous, kept, turns } = &mut *registry;
    std::mem::swap(drives, previous);
    drives.clear();
    managers.clear();
    {
        let state = engine.state.borrow();
        if let Some(slots) = state.dom.tracked_slots(names.manager) { managers.extend(slots.iter().filter_map(|&slot| state.dom.id_at_slot(slot))); }
    }
    for &manager in managers.iter() {
        let (controller, kind, root) = {
            let state = engine.state.borrow();
            let Some((controller, kind, root)) = engaged(&state, names, manager) else { continue };
            // (an anchored root's AirController stays active for this: studio_physics_controller_turn_limit.luau, "TurnMaxTorque, then anchored, loose")
            if kind == Kind::Air { hold(&state, names, turns, manager, controller, root); }
            if state.dom.boolean(root, names.anchored) == Some(true) { continue; }
            (controller, kind, root)
        };
        // An AirController that has been active reads Active true from then on: with another controller or none active, with no
        // RootPart, and out of its manager (Studio 0.751, recording physics-probes/eng-phys/controller_rules/2026-12-17-085533-b4473f;
        // a GroundController's and a SwimController's go back to false there).
        if kind == Kind::Air && !kept.contains(&controller) { kept.push(controller); }
        let surface = if matches!(kind, Kind::Ground | Kind::Climb) {
            let Some(hit) = sensed(engine, names, previous, manager, controller, kind, root) else { continue };
            let at = world_cframe(&engine.state.borrow(), engine, hit.part).inverse();
            Some((hit, Surface { part: hit.part, point: at.transform_point3(hit.point), normal: at.transform_vector3(hit.normal) }))
        } else { None };
        let state = engine.state.borrow();
        let mut drive = read(&state, names, manager, controller, kind, root, surface);
        if let (Control::Air { turn, .. }, Some(held)) = (&mut drive.control, turns.get(&controller)) { turn.speed = held.speed; }
        drives.push(drive);
    }
    turns.retain(|_, turn| std::mem::take(&mut turn.now));
    let mut state = engine.state.borrow_mut();
    for drive in drives.iter() {
        // (a new FacingDirection doesn't wake a root at rest in the air: recording
        // physics-probes/eng-phys/controller_turns/2026-12-17-060246-8fd99c; nor does an AirController that starts with one:
        // controller_rules/2026-12-17-085533-b4473f. Both kept their angular momentum, which turns no root without a MovingDirection)
        let air = matches!(drive.control, Control::Air { spin: true, .. });
        let same = |before: &Drive| *before == if air { Drive { facing: before.facing, ..*drive } } else { *drive };
        let begins = air && !previous.iter().any(|before| before.root == drive.root);
        if drive.velocity != Vec3::ZERO || !begins && !previous.iter().any(same) { rows::wake(&mut state, drive.root); }
    }
    if !kept.is_empty() { kept.retain(|&controller| state.dom.get(controller).is_some()); }
    for drive in previous.iter() {
        if !drives.iter().any(|now| now.root == drive.root) { rows::wake(&mut state, drive.root); }
    }
}

/// Keeps how fast the active AirController `controller` may turn `root`, read as it becomes active ([`in_engine::AirTurn`]).
fn hold(state: &State, names: &Names, turns: &mut rustc_hash::FxHashMap<InstanceId, AirTurn>, manager: InstanceId, controller: InstanceId, root: InstanceId) {
    let begun = || AirTurn {
        manager, root, now: true,
        speed: Props { state, id: manager }.limit(names.turn_speed) * Props { state, id: controller }.limit(names.turn_factor),
    };
    let turn = turns.entry(controller).or_insert_with(begun);
    if (turn.manager, turn.root) != (manager, root) { *turn = begun(); }
    turn.now = true;
}

fn read(state: &State, names: &Names, manager: InstanceId, controller: InstanceId, kind: Kind, root: InstanceId, surface: Option<(part_sensor::Sensed, Surface)>) -> Drive {
    let (m, c) = (Props { state, id: manager }, Props { state, id: controller });
    let speed = m.number(names.move_speed) * c.number(names.move_factor);
    let turning = m.limit(names.turn_speed);
    let rigid = c.on(names.rigid);
    let balance = || if rigid { Turn::RIGID } else { Turn { speed: c.limit(names.balance_speed), torque: c.limit(names.balance_torque) } };
    let control = match (kind, surface) {
        (Kind::Ground, Some((hit, surface))) => {
            let rate = |name| { let time = c.number(name); if time > 0.0 { speed.abs() / time } else { f32::INFINITY } };
            let walker = Material::from_properties([0.0, c.limit(names.friction), 0.0, c.limit(names.friction_weight), 0.0, 0.0]);
            let floor = state.gravity.setup.as_ref().map_or(walker, |setup| Material::from_properties(crate::world::gravity::physical_properties(state, setup, hit.part)));
            let world = world_root_of(state, &names.r, names.world, root);
            let gravity = world.map_or(0.0, |id| Props { state, id }.limit(names.gravity));
            Control::Ground { surface, offset: c.number(names.offset), half: Props { state, id: root }.vector(names.size) * 0.5, gain: rate(names.accelerate), loss: rate(names.decelerate),
                friction: walker.combine(floor).0, gravity, balance: balance(), turn: turning * c.limit(names.turn_factor) }
        }
        (Kind::Climb, Some((_, surface))) => Control::Climb { surface, force: c.limit(names.move_force), balance: balance() },
        (Kind::Swim, _) => {
            let turn = |torque, factor| if rigid { Turn::RIGID } else { Turn { speed: turning * c.limit(factor), torque: c.limit(torque) } };
            Control::Swim { pitch: turn(names.pitch_torque, names.pitch_factor), roll: turn(names.roll_torque, names.roll_factor) }
        }
        _ => Control::Air { force: c.limit(names.move_force), coast: c.on(names.keep_linear), balance: balance(),
            turn: Turn { speed: turning * c.limit(names.turn_factor), torque: c.limit(names.turn_torque) }, spin: c.on(names.keep_angular) },
    };
    Drive { manager, root, up: m.vector(names.up).try_normalize().unwrap_or(Vec3::Y), velocity: m.vector(names.moving).clamp_length_max(1.0) * speed,
        facing: m.vector(names.facing).try_normalize(), control }
}

/// The driven assembly at the start of an interval.
pub(crate) struct Body {
    id: BodyId,
    rot: Mat3,
    position: Vec3,
    linear: Vec3,
    spin: Vec3,
    mass: f32,
    dt: f32,
}

/// How a turn closes in on its goal: as a critically damped spring of this many radians a second, worked out in 240 Hz ticks. The
/// ticks of one step count the angle left down as the root turns; where the recordings show it counted up instead, `foresees` is -1.
/// With `tips` the distance between the tips of the two directions closes instead of their angle, and the limits hold for how fast and
/// how hard that changes.
#[derive(Clone, Copy)]
pub(crate) struct Pace { frequency: f32, foresees: f32, tips: bool }

/// The angular speed, of a body turning at `now` towards its goal `angle` away, that the coming interval asks for: at most
/// `turn.speed`, and one that closes it at once when that has no limit.
fn approach(angle: f32, now: f32, turn: Turn, pace: Pace, dt: f32) -> f32 {
    if turn.speed == f32::INFINITY { return angle / dt; }
    let Pace { frequency, foresees, .. } = pace;
    let ticks = (dt * 240.0).round().max(1.0);
    let h = dt / ticks;
    let (mut left, mut speed) = (angle, now);
    for _ in 0..ticks as u32 {
        let gain = frequency * (frequency * left - 2.0 * speed);
        left -= foresees * h * speed;
        speed += h * gain;
    }
    speed.clamp(-turn.speed, turn.speed)
}

/// Studio 0.751, api_air_ground_fast_late and api_air_opposed, on a client and a server. An air controller
/// asks for the same initial speed at 120 degrees as at 60. Facing nearly straight back, it asks for a
/// turn of almost -90 degrees on either side. The quarter turns below fit the measured speeds, including
/// the sign changes close to dead centre (sine -0.0001, 0, 0.00005 and 0.0003 give -45, 0, 90 and -135 degrees).
fn air_angle(sine: f32, cosine: f32) -> Option<f32> {
    if cosine >= 0.0 || sine.abs() >= 0.3 { return Some(sine.atan2(cosine.abs())); }
    const OFFSET: f32 = 0.0001;
    // At the pole only the speed and torque limits apply (api_air_opposed_limits, 0.25 to 1000 rad/s).
    if sine == OFFSET { return None; }
    let quarters = (sine / (OFFSET - sine)) % 4.0;
    let shortest = if quarters > 2.0 { quarters - 4.0 } else if quarters <= -2.0 { quarters + 4.0 } else { quarters };
    Some(shortest * std::f32::consts::FRAC_PI_2)
}

fn angular(body: &Body, axis: Vec3, speed: f32, torque: f32) -> Row {
    let cap = torque * body.dt;
    Row::single(body.id, Jacobian { linear: Vec3::ZERO, angular: axis }, speed, [-cap, cap])
}

impl Body {
    fn push(&self, rows: &mut Vec<Row>, row: Row) {
        if row.max_impulse > 0.0 && row.target.is_finite() { rows.push(row); }
    }

    /// Turns the root so that `from` comes to lie along `to`, both unit vectors, the shortest way.
    fn align(&self, step: &Step<'_>, rows: &mut Vec<Row>, from: Vec3, to: Vec3, turn: Turn, pace: Pace) {
        let cross = from.cross(to);
        let side = from.any_orthonormal_vector();
        let axis = cross.try_normalize().unwrap_or(side);
        let angle = cross.length().atan2(from.dot(to));
        let (left, lean) = if pace.tips && turn.speed.is_finite() { (2.0 * (angle * 0.5).sin(), axis * (angle * 0.5).cos()) } else { (angle, axis) };
        let speed = approach(left, self.spin.dot(lean), turn, pace, self.dt);
        let first = rows.len();
        self.push(rows, angular(self, lean, speed, turn.torque));
        self.push(rows, angular(self, axis.cross(to), 0.0, turn.torque));
        if turn.torque.is_finite() && rows.len() - first == 2 { step.limit_magnitude(rows, first, turn.torque * self.dt); }
    }

    /// An air controller turns about the normal to the root's right and its goal. With an upright
    /// root and a level goal that's UpDirection. A goal with some height on the right or left
    /// can roll the root instead (Studio 0.751, api_air_free_turn, with and without balance).
    #[allow(clippy::too_many_arguments)]
    fn turn(&self, step: &Step<'_>, rows: &mut Vec<Row>, first: usize, drive: &Drive, to: Vec3, turn: Turn, pace: Pace) -> Option<usize> {
        let (axis, angle) = match drive.control {
            Control::Air { .. } => {
                let right = self.rot.x_axis;
                let cross = right.cross(to);
                let behind = self.rot.z_axis.dot(to) > 0.0;
                let length = cross.length();
                // Below this length the goal lies along the right or left. The root yaws
                // instead of rolling about a nearly zero cross product (api_air_direction_input).
                let axis = if length < 1e-4 { self.rot.y_axis } else if behind { -cross / length } else { cross / length };
                let cosine = if behind { -length } else { length };
                (axis, air_angle(-right.dot(to), cosine))
            }
            _ => {
                let axis = drive.up;
                let from = (-self.rot.z_axis).reject_from_normalized(axis).try_normalize()?;
                let to = to.reject_from_normalized(axis).try_normalize()?;
                (axis, Some(axis.dot(from.cross(to)).atan2(from.dot(to))))
            }
        };
        let speed = match angle {
            Some(angle) => approach(angle, self.spin.dot(axis), turn, pace, self.dt),
            None if turn.speed < f32::MAX => turn.speed,
            None => approach(std::f32::consts::PI, self.spin.dot(axis), turn, pace, self.dt),
        };
        let index = rows.len();
        let mut row = angular(self, axis, speed, turn.torque);
        if matches!(drive.control, Control::Air { .. }) { self.balance_turn(step, &mut row, drive.up, &rows[first..]); }
        self.push(rows, row);
        (rows.len() > index).then_some(index)
    }

    /// With balance and turning on nearly the same axis the two motors oppose each other.
    /// Start the turn at the impulse that leaves the balance target intact. If that would
    /// take more balance torque than the motor has, it can only oppose up to its limit.
    /// Studio 0.751, api_air_roll_torque (balance 100 to 1,000,000) and api_air_free_turn.
    fn balance_turn(&self, step: &Step<'_>, row: &mut Row, up: Vec3, balance: &[Row]) {
        let [one, two] = balance else { return };
        let axis = row.jacobian[0].angular;
        let along = axis.dot(up);
        let cap = one.max_impulse;
        if !cap.is_finite() || along == 0.0 || along.abs() >= 1.0 { return; }
        let wanted = one.jacobian[0].angular * one.target + two.jacobian[0].angular * two.target;
        let free = row.target - axis.dot(wanted);
        let counter = if along.abs() > f32::EPSILON {
            let needed = step.angular_impulse(self.id, wanted + up * (free / along) - self.spin);
            let impulse = needed.dot(up) / along;
            let counter = needed - impulse * axis;
            if counter.length() <= cap {
                row.impulse = impulse.clamp(row.min_impulse, row.max_impulse);
                return;
            }
            counter.normalize_or_zero() * cap
        } else if free != 0.0 {
            -free.signum() * axis * cap
        } else { return };
        let inertia = step.inverse_inertia(self.id);
        let impulse = (row.target - axis.dot(self.spin + inertia * counter)) / axis.dot(inertia * axis);
        if impulse.is_finite() { row.impulse = impulse.clamp(row.min_impulse, row.max_impulse); }
    }

    /// Drives the centre's velocity along `axes` to `target`, with at most `force` in all.
    fn push_along(&self, step: &Step<'_>, rows: &mut Vec<Row>, axes: &[Vec3], target: Vec3, force: f32) {
        let first = rows.len();
        let cap = force * self.dt;
        for &axis in axes {
            self.push(rows, Row::single(self.id, Jacobian { linear: axis, angular: Vec3::ZERO }, axis.dot(target), [-cap, cap]));
        }
        if force.is_finite() && rows.len() - first > 1 { step.limit_magnitude(rows, first, cap); }
    }
}

/// A turn in the plane that balance drives can spend the whole interval opposing it, even
/// with the root almost still. When its axis changes, some of the torque is felt as yaw as
/// the root comes upright. Fit to Studio 0.751, api_air_roll_handoff and api_air_roll_sizes:
/// the free component first shows above 0.02, and the carry falls off with the squared
/// projection on the balance plane. Only a fresh torque can be delayed, for one interval.
fn resume_turn(row: &mut Row, last: &LastTurn, up: Vec3, dt: f32) -> f32 {
    let axis = row.jacobian[0].angular;
    let along = axis.dot(up).abs();
    let retained = (1.0 - along * along).max(0.0).powi(64);
    let parallel = last.axis.dot(axis).clamp(-1.0, 1.0);
    if along == 0.0 {
        // With no free component, keep only the previous load along this axis.
        row.impulse = (last.torque * parallel * dt).clamp(row.min_impulse, row.max_impulse);
        return 0.0;
    }
    let changing = last.torque * retained * (1.0 - parallel.abs());
    const BAND: f32 = 0.02;
    let delayed = changing * (BAND / along).min(1.0);
    let load = changing - delayed + last.delayed * retained;
    // The part of the last turn already opposed by balance does not start a fresh turn
    // about UpDirection. Project it out again when the next axis still lies in that plane.
    let supported = parallel.abs() * retained;
    let sustained = last.torque.abs() / (last.torque.abs() + last.delayed.abs());
    let held = axis.dot(up).clamp(-BAND, BAND) * supported * sustained;
    row.jacobian[0].angular = (axis - up * held).try_normalize().unwrap_or(axis);
    let impulse = (1.0 - supported) * row.impulse + load * dt;
    if impulse.is_finite() { row.impulse = impulse.clamp(row.min_impulse, row.max_impulse); }
    (delayed * dt).clamp(row.min_impulse, row.max_impulse) / dt
}

impl Source for Controllers {
    fn active(&self) -> bool { !self.last.is_empty() || !self.registry.borrow().drives.is_empty() }

    fn connections(&mut self, step: &Step<'_>, out: &mut Vec<Connection>) {
        out.extend(self.registry.borrow().drives.iter().filter_map(|drive| {
            let body = step.body(drive.root)?;
            let other = match drive.control {
                Control::Ground { surface, .. } => step.body(surface.part).filter(|&floor| step.inverse_mass(floor) > 0.0),
                _ => None,
            };
            Some(Connection { owner: drive.manager, bodies: [body, other.unwrap_or(body)] })
        }));
    }

    fn emit(&mut self, step: &Step<'_>, rows: &mut Vec<Row>) {
        let Self { registry, links, rising, feedback, last } = self;
        let start = rows.len();
        feedback.clear();
        links.clear();
        for drive in registry.borrow().drives.iter() {
            let Some(id) = step.body(drive.root).filter(|&id| step.awake(id) && step.inverse_mass(id) > 0.0) else { continue };
            let owner = (drive.manager, drive.root);
            let cadence = step.cadence(id);
            if !cadence.first_slice {
                if let Some(turn) = last.get_mut(&owner) { turn.between_slices = true; }
                continue;
            }
            let Some(pose) = step.part_pose(drive.root) else { continue };
            let (linear, spin) = step.velocities(id);
            let body = Body { id, rot: pose.rot, position: pose.pos, linear, spin, mass: step.inverse_mass(id).recip(), dt: cadence.dt };
            let first = rows.len();
            if let Some(index) = drive.emit(step, rows, &body, links, rising)
                && let Control::Air { balance, .. } = drive.control
                && balance.torque > 0.0 && rows[index].jacobian[0].angular.dot(drive.up).abs() < 1.0
            {
                let row = &mut rows[index];
                let delayed = last.get(&owner).map_or(0.0, |previous| resume_turn(row, previous, drive.up, body.dt));
                feedback.push(TurnRow { owner, index: index - start, dt: body.dt, delayed });
            }
            for row in &mut rows[first..] { row.mechanism = Some(drive.manager); }
        }
        // Only the bodies between their own intervals still need the old load.
        last.retain(|_, turn| std::mem::take(&mut turn.between_slices));
    }

    fn solved(&mut self, rows: &[Row]) {
        if rows.is_empty() { return; }
        for TurnRow { owner, index, dt, delayed } in self.feedback.drain(..) {
            let row = &rows[index];
            let torque = row.impulse / dt;
            if torque.is_finite() && delayed.is_finite() && (torque != 0.0 || delayed != 0.0) {
                self.last.insert(owner, LastTurn { axis: row.jacobian[0].angular, torque, delayed, between_slices: false });
            }
        }
    }

    fn carried(&mut self, keep: &mut dyn FnMut(BodyId)) {
        for id in self.rising.drain(..) { keep(id); }
    }

    fn supports(&self) -> &[(BodyId, BodyId)] { &self.links }
}

pub(super) fn install(engine: &Rc<Engine>, sensor: Rc<part_sensor::Names>) {
    let Some(names) = Names::new(&engine.reflection, sensor) else { return };
    let (manager, base) = (names.manager, names.base);
    let shared: Shared = Rc::new(RefCell::new(Registry { names, managers: Vec::new(), drives: Vec::new(), previous: Vec::new(), kept: Vec::new(), turns: Default::default() }));
    {
        let mut state = engine.state.borrow_mut();
        state.dom.count_of_class(manager);
        if let Some(scene) = &mut state.physics { scene.controllers = Some(shared.clone()); }
    }
    {
        let watched = {
            let names = &shared.borrow().names;
            let mut watched = names.unlimits().to_vec();
            watched.extend([names.active_controller, names.root_part]);
            watched
        };
        let registry = shared.clone();
        engine.hooks.borrow_mut().add_non_motion_hook(&watched, Box::new(move |_, id, name| registry.borrow_mut().changed(id, name)));
    }
    {
        let r = engine.reflection.clone();
        let mut behaviors = engine.behaviors.borrow_mut();
        let Some(active) = r.name_id("Active") else { return };
        for class in r.classes.iter().enumerate().filter(|(_, class)| class.is_a(base)).map(|(id, _)| id as ClassId) {
            let shared = shared.clone();
            behaviors.add_getter(class, active, crate::services::getter(move |_, engine, id| {
                let (on, air) = {
                    let registry = shared.borrow();
                    if registry.kept.contains(&id) { return Ok(crate::luau::Value::Boolean(true)); }
                    let names = &registry.names;
                    let driven = {
                        let state = engine.state.borrow();
                        state.dom.parent_of(id).filter(|&parent| state.dom.at(parent).class == manager)
                            .and_then(|parent| activated(&state, names, parent).filter(|&(controller, ..)| controller == id).map(|(_, kind, root)| (parent, kind, root)))
                    };
                    (driven.is_some_and(|(parent, kind, root)| matches!(kind, Kind::Air | Kind::Swim) || sensed(engine, names, &registry.drives, parent, id, kind, root).is_some()),
                        driven.is_some_and(|(_, kind, _)| kind == Kind::Air))
                };
                if on && air { shared.borrow_mut().kept.push(id); }
                Ok(crate::luau::Value::Boolean(on))
            }));
        }
    }
    rows::register(engine, Controllers { registry: shared, links: Vec::new(), rising: Vec::new(), last: Default::default(), feedback: Vec::new() });
}
