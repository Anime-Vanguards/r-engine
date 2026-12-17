//! ControllerManager and the controllers it moves its RootPart with: GroundController, AirController, ClimbController and
//! SwimController (https://create.roblox.com/docs/reference/engine/classes/ControllerManager and beside it). Before each step the
//! manager's properties and its sensor (world/part_sensor.rs) are read once ([`before_step`]); each physical interval then gets
//! rows that bring the root's velocity to what they ask for, with at most the forces and torques they name.
//!
//! The reference gives each controller's goal, speeds and limits, not how quickly it closes in on its goal. The pace a turn closes
//! in at is measured in Studio ([`approach`]); that a root under its GroundOffset rises at [`RISE`] of what is missing each
//! second is r-engine's own.
use std::{cell::RefCell, rc::Rc};
use glam::{Mat3, Vec3};
use crate::{ClassId, Engine, InstanceId, NameId, Reflection, State, Value, lua::convert};
use crate::world::{frame, part_sensor, world_cframe, world_root_of};
use super::contact::Material;
use super::rows::{self, BodyId, Connection, Jacobian, Row, Source, Step};

/// How much of the missing height a root under its GroundOffset gains in a second.
const RISE: f32 = 12.0;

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind { Ground, Air, Climb, Swim }

struct Names {
    r: std::sync::Arc<Reflection>,
    manager: ClassId,
    base: ClassId,
    world: ClassId,
    kinds: [(ClassId, Kind); 4],
    root_part: NameId,
    active_controller: NameId,
    ground_sensor: NameId,
    climb_sensor: NameId,
    moving: NameId,
    facing: NameId,
    up: NameId,
    move_speed: NameId,
    turn_speed: NameId,
    move_factor: NameId,
    turn_factor: NameId,
    rigid: NameId,
    offset: NameId,
    accelerate: NameId,
    decelerate: NameId,
    friction: NameId,
    friction_weight: NameId,
    balance_torque: NameId,
    balance_speed: NameId,
    move_force: NameId,
    turn_torque: NameId,
    keep_linear: NameId,
    keep_angular: NameId,
    pitch_torque: NameId,
    pitch_factor: NameId,
    roll_torque: NameId,
    roll_factor: NameId,
    anchored: NameId,
    size: NameId,
    gravity: NameId,
    sensor: Rc<part_sensor::Names>,
}

impl Names {
    fn new(r: &std::sync::Arc<Reflection>, sensor: Rc<part_sensor::Names>) -> Option<Self> {
        let (name, class) = (|text| r.name_id(text), |text| r.class_id(text));
        Some(Self { manager: class("ControllerManager")?, base: class("ControllerBase")?, world: class("WorldRoot")?,
            kinds: [(class("GroundController")?, Kind::Ground), (class("AirController")?, Kind::Air),
                (class("ClimbController")?, Kind::Climb), (class("SwimController")?, Kind::Swim)],
            root_part: name("RootPart")?, active_controller: name("ActiveController")?, ground_sensor: name("GroundSensor")?,
            climb_sensor: name("ClimbSensor")?, moving: name("MovingDirection")?, facing: name("FacingDirection")?, up: name("UpDirection")?,
            move_speed: name("BaseMoveSpeed")?, turn_speed: name("BaseTurnSpeed")?, move_factor: name("MoveSpeedFactor")?,
            turn_factor: name("TurnSpeedFactor")?, rigid: name("BalanceRigidityEnabled")?, offset: name("GroundOffset")?,
            accelerate: name("AccelerationTime")?, decelerate: name("DecelerationTime")?, friction: name("Friction")?,
            friction_weight: name("FrictionWeight")?, balance_torque: name("BalanceMaxTorque")?, balance_speed: name("BalanceSpeed")?,
            move_force: name("MoveMaxForce")?, turn_torque: name("TurnMaxTorque")?, keep_linear: name("MaintainLinearMomentum")?,
            keep_angular: name("MaintainAngularMomentum")?, pitch_torque: name("PitchMaxTorque")?, pitch_factor: name("PitchSpeedFactor")?,
            roll_torque: name("RollMaxTorque")?, roll_factor: name("RollSpeedFactor")?, anchored: name("Anchored")?, size: name("Size")?, gravity: name("Gravity")?,
            r: r.clone(), sensor })
    }

    fn kind(&self, class: ClassId) -> Option<Kind> { self.kinds.iter().find(|(id, _)| *id == class).map(|&(_, kind)| kind) }
}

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

/// A turn's fastest speed and its torque.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Turn { speed: f32, torque: f32 }

impl Turn { const RIGID: Self = Self { speed: f32::INFINITY, torque: f32::INFINITY }; }

/// The sensed place, kept in its part's frame so that it goes where the part goes within the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Surface { part: InstanceId, point: Vec3, normal: Vec3 }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Control {
    /// The speed gained and lost in a second, and the friction that gives it
    Ground { surface: Surface, offset: f32, half: Vec3, gain: f32, loss: f32, friction: f32, gravity: f32, balance: Turn, turn: f32 },
    Air { force: f32, coast: bool, balance: Turn, turn: Turn, spin: bool },
    Climb { surface: Surface, force: f32, balance: Turn },
    Swim { pitch: Turn, roll: Turn },
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Drive {
    manager: InstanceId,
    root: InstanceId,
    up: Vec3,
    /// MovingDirection, "with a magnitude between 0 and 1", times the controller's speed
    velocity: Vec3,
    facing: Option<Vec3>,
    control: Control,
}

pub(super) struct Registry {
    names: Names,
    managers: Vec<InstanceId>,
    drives: Vec<Drive>,
    previous: Vec<Drive>,
    /// The AirControllers that have been active: their Active stays true ([`before_step`])
    kept: Vec<InstanceId>,
}

pub(super) type Shared = Rc<RefCell<Registry>>;

struct Controllers {
    registry: Shared,
    /// The roots standing on a body that can move, and that body
    links: Vec<(BodyId, BodyId)>,
}

/// The controller `manager` activates and the root it drives. "It does not guarantee that the specified ControllerBase is, in fact,
/// active": one outside the manager or the root's world, or on an anchored root, is not.
fn activated(state: &State, names: &Names, manager: InstanceId) -> Option<(InstanceId, Kind, InstanceId)> {
    let root = reference(state, manager, names.root_part)?;
    let controller = reference(state, manager, names.active_controller)?;
    let kind = names.kind(state.dom.at(controller).class)?;
    let world = world_root_of(state, &names.r, names.world, root)?;
    (state.dom.parent_of(controller) == Some(manager) && state.dom.boolean(root, names.anchored) != Some(true)
        && world_root_of(state, &names.r, names.world, manager) == Some(world)).then_some((controller, kind, root))
}

fn sensed(engine: &Engine, names: &Names, manager: InstanceId, kind: Kind) -> Option<part_sensor::Sensed> {
    let name = if kind == Kind::Climb { names.climb_sensor } else { names.ground_sensor };
    let sensor = {
        let state = engine.state.borrow();
        reference(&state, manager, name).filter(|&sensor| state.dom.at(sensor).class == names.sensor.class())?
    };
    part_sensor::refresh(engine, &names.sensor, sensor)
}

/// Reads every manager's properties and sensor for the coming step, and wakes a root whose orders changed.
pub(super) fn before_step(engine: &Engine) {
    let Some(shared) = engine.state.borrow().physics.as_ref().and_then(|scene| scene.controllers.clone()) else { return };
    let sensor = shared.borrow().names.sensor.clone();
    part_sensor::before_step(engine, &sensor);
    if shared.borrow().drives.is_empty() && engine.state.borrow().dom.tracked_count(shared.borrow().names.manager) == 0 { return; }
    let mut registry = shared.borrow_mut();
    let Registry { names, managers, drives, previous, kept } = &mut *registry;
    std::mem::swap(drives, previous);
    drives.clear();
    managers.clear();
    {
        let state = engine.state.borrow();
        if let Some(slots) = state.dom.tracked_slots(names.manager) { managers.extend(slots.iter().filter_map(|&slot| state.dom.id_at_slot(slot))); }
    }
    for &manager in managers.iter() {
        let Some((controller, kind, root)) = activated(&engine.state.borrow(), names, manager) else { continue };
        // An AirController that has been active reads Active true from then on: with another controller or none active, with no
        // RootPart, and out of its manager (Studio 0.751, recording physics-probes/eng-phys/controller_rules/2026-12-17-085533-b4473f;
        // a GroundController's and a SwimController's go back to false there).
        if kind == Kind::Air && !kept.contains(&controller) { kept.push(controller); }
        let surface = if matches!(kind, Kind::Ground | Kind::Climb) {
            let Some(hit) = sensed(engine, names, manager, kind) else { continue };
            let at = world_cframe(&engine.state.borrow(), engine, hit.part).inverse();
            Some((hit, Surface { part: hit.part, point: at.transform_point3(hit.point), normal: at.transform_vector3(hit.normal) }))
        } else { None };
        let state = engine.state.borrow();
        drives.push(read(&state, names, manager, controller, kind, root, surface));
    }
    let mut state = engine.state.borrow_mut();
    for drive in drives.iter() {
        // (a new FacingDirection doesn't wake a root at rest in the air: recording
        // physics-probes/eng-phys/controller_turns/2026-12-17-060246-8fd99c; nor does an AirController that starts with one, and a
        // root that is turning goes on to it when MovingDirection is cleared: controller_rules/2026-12-17-085533-b4473f)
        let air = matches!(drive.control, Control::Air { .. });
        let same = |before: &Drive| *before == if air { Drive { facing: before.facing, ..*drive } } else { *drive };
        let begins = air && !previous.iter().any(|before| before.root == drive.root);
        if drive.velocity != Vec3::ZERO || !begins && !previous.iter().any(same) { rows::wake(&mut state, drive.root); }
    }
    if !kept.is_empty() { kept.retain(|&controller| state.dom.get(controller).is_some()); }
    for drive in previous.iter() {
        if !drives.iter().any(|now| now.root == drive.root) { rows::wake(&mut state, drive.root); }
    }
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
struct Body {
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
struct Pace { frequency: f32, foresees: f32, tips: bool }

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

    /// Turns the root about `axis` so that `from` comes to face as `to` does.
    fn turn(&self, rows: &mut Vec<Row>, axis: Vec3, from: Vec3, to: Vec3, turn: Turn, pace: Pace) {
        let (Some(from), Some(to)) = (from.reject_from_normalized(axis).try_normalize(), to.reject_from_normalized(axis).try_normalize()) else { return };
        let angle = axis.dot(from.cross(to)).atan2(from.dot(to));
        self.push(rows, angular(self, axis, approach(angle, self.spin.dot(axis), turn, pace, self.dt), turn.torque));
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

impl Surface {
    /// Where it is now, its normal, how fast that place moves and the body it is on when that can move.
    fn now(&self, step: &Step<'_>) -> Option<(Vec3, Vec3, Vec3, Option<BodyId>)> {
        let pose = step.part_pose(self.part)?;
        let (point, normal) = (pose.pos + pose.rot * self.point, pose.rot * self.normal);
        let body = step.body(self.part)?;
        let (linear, spin) = step.velocities(body);
        let speed = step.fixed_endpoint_motion(self.part, point).map_or_else(|| linear + spin.cross(point - step.centre(body)), |(speed, _)| speed);
        Some((point, normal, speed, (step.inverse_mass(body) > 0.0).then_some(body)))
    }
}

impl Drive {
    fn emit(&self, step: &Step<'_>, rows: &mut Vec<Row>, body: &Body, links: &mut Vec<(BodyId, BodyId)>) {
        let (root_up, look) = (body.rot.y_axis, -body.rot.z_axis);
        let up = self.up;
        match self.control {
            Control::Ground { surface, offset, half, gain, loss, friction, gravity, balance, turn } => {
                let Some((point, normal, carried, floor)) = surface.now(step) else { return };
                let slope = normal.dot(up);
                if slope <= 0.0 { return; }
                // "If the root part is below this offset from the ground, a force is applied to raise up to this height. If it's
                // above, nothing happens": the push only stops a fall at the offset.
                // The offset counts from the root's bottom (Studio 0.751, recording physics-probes/eng-phys/controllers/2026-12-17-053224-a536fc).
                let height = (body.position - point).dot(normal) / slope - part_sensor::half_height(&body.rot, half, up);
                // It comes to rest a hundredth of the offset lower, but one at the offset already stays there (recording
                // physics-probes/eng-phys/ground_offset/2026-12-17-060246-6fdfaa).
                let missing = offset * REST - height;
                let rise = if height > offset { missing / body.dt } else { (missing * RISE).min(missing / body.dt).max(0.0) };
                let bounds = [0.0, f32::INFINITY];
                match floor {
                    Some(floor) => {
                        links.push((body.id, floor));
                        rows.push(Row::point([floor, body.id], [point - step.centre(floor), Vec3::ZERO], up, rise, bounds));
                    }
                    None => rows.push(Row::single(body.id, Jacobian { linear: up, angular: Vec3::ZERO }, rise + up.dot(carried), bounds)),
                }
                // (a root out of reach of its offset stands on nothing: no friction)
                if missing < -0.5 { return self.upright(step, rows, body, balance, GROUND_BALANCE, Turn { speed: turn, torque: f32::INFINITY }, GROUND_TURN, false); }
                // (as fast up or down a slope as on the level, and gaining speed with the square of the friction it stops with:
                // recording physics-probes/eng-phys/ground_speed/2026-12-17-063503-d4ce6e)
                let along = |v: Vec3| (v - up * (v.dot(normal) / slope)).normalize_or_zero() * v.length();
                let current = (body.linear - carried).reject_from_normalized(normal);
                let wanted = along(self.velocity);
                let rate = if self.velocity == Vec3::ZERO { loss } else { gain };
                let next = current + (wanted - current).clamp_length_max(if rate.is_finite() { rate * body.dt } else { f32::MAX });
                let side = normal.any_orthonormal_vector();
                let grip = if self.velocity == Vec3::ZERO { friction } else { friction * friction } * body.mass * gravity * normal.y.max(0.0);
                body.push_along(step, rows, &[side, normal.cross(side)], next + carried, grip);
                self.upright(step, rows, body, balance, GROUND_BALANCE, Turn { speed: turn, torque: f32::INFINITY }, GROUND_TURN, false);
            }
            Control::Air { force, coast, balance, turn, spin } => {
                let wanted = self.velocity.reject_from_normalized(up);
                if wanted != Vec3::ZERO || !coast {
                    let side = up.any_orthonormal_vector();
                    body.push_along(step, rows, &[side, up.cross(side)], wanted, force);
                }
                // A root at rest is not turned to FacingDirection: with no MovingDirection one that starts with a FacingDirection to
                // its side still looks ahead three seconds on, and with a MovingDirection 0.01 long it has turned (Studio 0.751,
                // recording physics-probes/eng-phys/controller_rules/2026-12-17-094229-e1d5e7).
                if self.velocity == Vec3::ZERO && body.linear.length_squared() < 1e-6 && body.spin.length_squared() < 1e-6 {
                    body.align(step, rows, body.rot.y_axis, up, balance, AIR_BALANCE);
                } else {
                    self.upright(step, rows, body, balance, AIR_BALANCE, turn, AIR_TURN, spin);
                }
            }
            Control::Climb { surface, force, balance } => {
                let Some((_, normal, carried, _)) = surface.now(step) else { return };
                // Moving level the way the root faces climbs, and the other way climbs down, as fast as MovingDirection is long with
                // its own height; across that goes sideways, and straight up or down goes nowhere (Studio 0.751, recording
                // physics-probes/eng-phys/climb_directions/2026-12-17-060246-cfac6b). It is the root's facing and not the surface's
                // that counts, and the root isn't turned to the surface: one turned 10 degrees from its truss climbs at
                // 1.4, 7.9, -0.2 and stays turned, and one set spinning is stopped (controller_rules/2026-12-17-085533-b4473f).
                let level = self.velocity.reject_from_normalized(up).normalize_or_zero() * self.velocity.length();
                let back = (-look).reject_from_normalized(up).try_normalize().unwrap_or(normal);
                let into = -level.dot(back);
                body.push_along(step, rows, &[Vec3::X, Vec3::Y, Vec3::Z], level + back * into + up * into + carried, force);
                body.align(step, rows, root_up, up, balance, GROUND_BALANCE);
                body.push(rows, angular(body, up, 0.0, balance.torque));
            }
            Control::Swim { pitch, roll } => {
                // (with no MovingDirection it sinks as it would: recording physics-probes/eng-phys/swim_controller/2026-12-17-063503-ec8a23)
                if self.velocity != Vec3::ZERO { body.push_along(step, rows, &[Vec3::X, Vec3::Y, Vec3::Z], self.velocity, f32::INFINITY); }
                // It swims head first. Pitching brings its top along FacingDirection about its own X axis, and its right side to the
                // right of that about its own Z axis. Either leaves alone a goal that lies along its axis, so an upright root told to
                // face sideways stays as it is (the same recording, and fit_turns above). Rolling is about its own length, and brings
                // its right side level with its front down; the Roll properties limit that turn and the Pitch ones the other two,
                // whatever the reference says of the Z axis (recording physics-probes/eng-phys/swim_turns/2026-12-17-101753-06f1e5).
                let own = |v: Vec3| body.rot.transpose() * v;
                // (nor one straight behind it: an upright root told to face +Z only pitches, recording
                // physics-probes/eng-phys/swim_turning/2026-12-17-075127-263303)
                let angle = |x: f32, y: f32| if y.abs() > 1e-3 { y.atan2(x) } else { 0.0 };
                let (pitched, rolled) = self.facing.map_or((0.0, 0.0), |facing| {
                    let (top, right) = (own(facing), own(facing.cross(up)));
                    (angle(top.y, top.z), angle(right.x, right.y))
                });
                let (tilted, back) = (body.rot.x_axis.dot(up), body.rot.z_axis.dot(up));
                let level = if tilted.abs() > 1e-3 { tilted.atan2(back) } else { 0.0 };
                let rolls = if level == 0.0 { Turn::RIGID } else { roll };
                for (axis, left, turn) in [(body.rot.x_axis, pitched, pitch), (body.rot.z_axis, rolled, pitch), (body.rot.y_axis, level, rolls)] {
                    body.push(rows, angular(body, axis, approach(left, body.spin.dot(axis), turn, SWIM, body.dt), turn.torque));
                }
            }
        }
    }

    /// Keeps the root's top along UpDirection and turns it to FacingDirection; with none, stops its turning unless it `spins` on.
    #[allow(clippy::too_many_arguments)]
    fn upright(&self, step: &Step<'_>, rows: &mut Vec<Row>, body: &Body, balance: Turn, balances: Pace, turn: Turn, turns: Pace, spins: bool) {
        body.align(step, rows, body.rot.y_axis, self.up, balance, balances);
        match self.facing {
            Some(facing) => body.turn(rows, self.up, -body.rot.z_axis, facing, turn, turns),
            None if !spins => body.push(rows, angular(body, self.up, 0.0, turn.torque)),
            None => {}
        }
    }
}

impl Source for Controllers {
    fn active(&self) -> bool { !self.registry.borrow().drives.is_empty() }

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
        let Self { registry, links } = self;
        links.clear();
        for drive in registry.borrow().drives.iter() {
            let Some(id) = step.body(drive.root).filter(|&id| step.awake(id) && step.inverse_mass(id) > 0.0) else { continue };
            let cadence = step.cadence(id);
            if !cadence.first_slice { continue; }
            let Some(pose) = step.part_pose(drive.root) else { continue };
            let (linear, spin) = step.velocities(id);
            let body = Body { id, rot: pose.rot, position: pose.pos, linear, spin, mass: step.inverse_mass(id).recip(), dt: cadence.dt };
            let first = rows.len();
            drive.emit(step, rows, &body, links);
            for row in &mut rows[first..] { row.mechanism = Some(drive.manager); }
        }
    }

    fn supports(&self) -> &[(BodyId, BodyId)] { &self.links }
}

/// "Any Vector3 assigned is automatically unitized", and for UpDirection "a zero, NaN, or infinite value is ignored".
fn unit_setter(engine: &Engine, manager: ClassId, name: NameId, ignores: bool) {
    engine.behaviors.borrow_mut().add_setter(manager, name, Rc::new(move |lua, engine, id, value| {
        let Some(info) = engine.reflection.class_property(manager, name).cloned() else { return Ok(()) };
        let value = convert::coerce(lua, engine, &info, &value)?;
        let unit = frame::vector_of(&value).and_then(Vec3::try_normalize);
        let value = match unit {
            Some(unit) => frame::vector_value(unit),
            None if ignores => return Ok(()),
            None => value,
        };
        crate::lua::instance::set_property(engine, id, name, value);
        Ok(())
    }));
}

pub(in crate::world) fn install_directions(engine: &Engine) {
    let r = &engine.reflection;
    let Some(manager) = r.class_id("ControllerManager") else { return };
    for (name, ignores) in [("FacingDirection", false), ("UpDirection", true)] {
        if let Some(name) = r.name_id(name) { unit_setter(engine, manager, name, ignores); }
    }
}

pub(super) fn install(engine: &Rc<Engine>, sensor: Rc<part_sensor::Names>) {
    let Some(names) = Names::new(&engine.reflection, sensor) else { return };
    let (manager, base) = (names.manager, names.base);
    let shared: Shared = Rc::new(RefCell::new(Registry { names, managers: Vec::new(), drives: Vec::new(), previous: Vec::new(), kept: Vec::new() }));
    {
        let mut state = engine.state.borrow_mut();
        state.dom.count_of_class(manager);
        if let Some(scene) = &mut state.physics { scene.controllers = Some(shared.clone()); }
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
                    if registry.kept.contains(&id) { return Ok(mlua::Value::Boolean(true)); }
                    let names = &registry.names;
                    let driven = {
                        let state = engine.state.borrow();
                        state.dom.parent_of(id).filter(|&parent| state.dom.at(parent).class == manager)
                            .and_then(|parent| activated(&state, names, parent).filter(|&(controller, ..)| controller == id).map(|(_, kind, _)| (parent, kind)))
                    };
                    (driven.is_some_and(|(parent, kind)| matches!(kind, Kind::Air | Kind::Swim) || sensed(engine, names, parent, kind).is_some()),
                        driven.is_some_and(|(_, kind)| kind == Kind::Air))
                };
                if on && air { shared.borrow_mut().kept.push(id); }
                Ok(mlua::Value::Boolean(on))
            }));
        }
    }
    rows::register(engine, Controllers { registry: shared, links: Vec::new() });
}

#[cfg(test)]
mod tests {
    use crate::{Options, world::tests::check_with};

    fn check(source: &str) {
        let setup = r#"
            local post = game:GetService("RunService").PostSimulation
            local function step(n) for _ = 1, n do post:Wait() end end
            local function near(actual, wanted, tolerance)
                assert(math.abs(actual - wanted) < tolerance, tostring(actual) .. " versus " .. tostring(wanted))
            end
            local function block(position, size, anchored)
                local p = Instance.new("Part")
                p.Size, p.CFrame, p.Anchored = size, CFrame.new(position), anchored
                p.CustomPhysicalProperties = PhysicalProperties.new(1, 1, 0)
                p.Parent = workspace
                return p
            end
            local function rig(kind, position)
                local root = block(position, Vector3.new(2, 2, 2), false)
                local manager, moves = Instance.new("ControllerManager"), Instance.new(kind)
                local sensor = Instance.new("ControllerPartSensor")
                sensor.SearchDistance, sensor.Parent = 10, root
                moves.Parent = manager
                manager.RootPart, manager.ActiveController, manager.GroundSensor = root, moves, sensor
                manager.FacingDirection = Vector3.new(0, 0, -1)
                manager.Parent = workspace
                return root, manager, moves
            end
        "#;
        check_with(Options { physics: true, mode: "play".into(), ..Options::default() }, &format!("{setup}\n{source}"), 10.0);
    }

    /// A walker on a floor that moves goes with it, and pushes a floor that is free down with its weight
    #[test]
    fn a_walker_stands_on_a_moving_and_on_a_free_floor() {
        check(r#"
            local belt = block(Vector3.new(0, 100, 0), Vector3.new(200, 2, 20), true)
            belt.AssemblyLinearVelocity = Vector3.new(6, 0, 0)
            local rider, _, moves = rig("GroundController", Vector3.new(0, 105, 0))
            moves.GroundOffset = 3
            step(90)
            near(rider.AssemblyLinearVelocity.X, 6, 0.2)
            near(rider.Position.Y, 105, 0.05)
            local raft = block(Vector3.new(0, 300, 0), Vector3.new(20, 1, 20), false)
            local hold = Instance.new("AlignPosition")
            hold.Mode, hold.Position, hold.MaxForce = Enum.PositionAlignmentMode.OneAttachment, raft.Position, 400 * 196.2 + 500
            hold.Attachment0, hold.Parent = Instance.new("Attachment", raft), raft
            step(60)
            near(raft.Position.Y, 300, 0.1)
            local _, _, stands = rig("GroundController", Vector3.new(0, 304.5, 0))
            stands.GroundOffset = 3
            step(60)
            assert(raft.Position.Y < 299, "the raft carries no weight: " .. tostring(raft.Position))
        "#);
    }

    /// A root that comes to rest sleeps, and one whose controller is taken away falls
    #[test]
    fn a_root_falls_when_its_controller_or_its_floor_goes() {
        check(r#"
            local floor = block(Vector3.new(0, 100, 0), Vector3.new(20, 2, 20), true)
            local root, manager, moves = rig("GroundController", Vector3.new(0, 105, 0))
            moves.GroundOffset = 3
            step(150)
            near(root.Position.Y, 105, 0.05)
            manager.ActiveController = nil
            -- (caught again in the air: a root that has landed rests a twentieth of a stud in its floor, right where its sensor
            -- starts, and whether the floor is found then is not measured)
            step(6)
            assert(root.Position.Y < 104.5, "still held: " .. tostring(root.Position))
            manager.ActiveController = moves
            step(150)
            near(root.Position.Y, 105, 0.1)
            floor:Destroy()
            step(60)
            assert(root.Position.Y < 95, "held by nothing: " .. tostring(root.Position))
            assert(not moves.Active)
        "#);
    }

    /// Studio 0.751 (recording physics-probes/eng-phys/controller_rules/2026-12-17-085533-b4473f): an AirController that has been
    /// active reads Active true from then on, and a SwimController's goes back to false
    #[test]
    fn an_air_controller_stays_active() {
        check(r#"
            workspace.Gravity = 0
            local root, manager, air = rig("AirController", Vector3.new(0, 300, 0))
            local swim = Instance.new("SwimController")
            swim.Parent = manager
            step(5)
            assert(air.Active and not swim.Active)
            manager.ActiveController = swim
            step(5)
            assert(air.Active and swim.Active)
            manager.ActiveController = nil
            step(5)
            assert(air.Active and not swim.Active)
            manager.RootPart = nil
            air.Parent = nil
            step(5)
            assert(air.Active)
            local never = Instance.new("AirController")
            never.Parent = manager
            step(5)
            assert(not never.Active)
        "#);
    }

    /// The same recording: a root turned 10 degrees from its truss climbs at 1.4, 7.9, -0.2 for a MovingDirection of 0, 0, -1 at
    /// BaseMoveSpeed 8, and stays turned
    #[test]
    fn a_climber_moves_the_way_its_root_faces() {
        check(r#"
            workspace.Gravity = 196.2
            local truss = Instance.new("TrussPart")
            truss.Size, truss.CFrame, truss.Anchored, truss.Parent = Vector3.new(2, 40, 2), CFrame.new(0, 300, -3.5), true, workspace
            local root, manager, moves = rig("ClimbController", Vector3.new(0, 300, 0))
            root.CFrame = CFrame.new(0, 300, 0) * CFrame.Angles(0, math.rad(10), 0)
            local sensor = root:FindFirstChildOfClass("ControllerPartSensor")
            sensor.SensorMode = Enum.SensorMode.Ladder
            manager.GroundSensor, manager.ClimbSensor = nil, sensor
            manager.BaseMoveSpeed, manager.MovingDirection = 8, Vector3.new(0, 0, -1)
            step(20)
            assert(moves.Active)
            local speed = root.AssemblyLinearVelocity
            near(speed.X, 1.37, 0.1)
            near(speed.Y, 7.88, 0.1)
            near(speed.Z, -0.24, 0.1)
            near(root.CFrame.LookVector.X, -math.sin(math.rad(10)), 0.01)
        "#);
    }

    /// Studio 0.751 (recordings physics-probes/eng-phys/sensor_ladder_reach/2026-12-17-084917-f623fc and fit_floors/2026-12-17-070010-157f15):
    /// a ladder sensor reaches 1.5 SearchDistances from its part's centre, and a floor sensor starts lower under a part that leans
    #[test]
    fn a_sensor_reaches_as_far_as_studio_s() {
        check(r#"
            local function ladder(x, face)
                local truss = Instance.new("TrussPart")
                truss.Size, truss.CFrame, truss.Anchored, truss.Parent = Vector3.new(2, 20, 2), CFrame.new(x, 300, -face - 1), true, workspace
                local sensor = Instance.new("ControllerPartSensor")
                sensor.SensorMode, sensor.SearchDistance = Enum.SensorMode.Ladder, 2
                sensor.Parent = block(Vector3.new(x, 300, 0), Vector3.new(2, 2, 1), true)
                return sensor.SensedPart == truss
            end
            assert(ladder(0, 2.9), "a truss 2.9 away is out of reach")
            assert(not ladder(40, 3.1), "a truss 3.1 away is in reach")
            local function floor(x, depth)
                local under = block(Vector3.new(x, 500 - depth - 0.5, 0), Vector3.new(16, 1, 16), true)
                local sensor = Instance.new("ControllerPartSensor")
                sensor.SearchDistance = 3
                local part = block(Vector3.new(x, 500, 0), Vector3.new(2, 2, 1), true)
                part.CFrame *= CFrame.Angles(0, 0, math.rad(60))
                sensor.Parent = part
                return sensor.SensedPart == under
            end
            assert(not floor(100, 1.15), "a floor 1.15 under a leaning part is found")
            assert(floor(140, 1.3), "a floor 1.3 under a leaning part is not found")
            assert(floor(180, 4.15), "a floor 4.15 under a leaning part is not found")
            assert(not floor(220, 4.3), "a floor 4.3 under a leaning part is found")
        "#);
    }

    /// Studio 0.751 (recording physics-probes/eng-phys/controller_rules/2026-12-17-094229-e1d5e7): an AirController leaves a root at
    /// rest facing as it does, and turns it to FacingDirection once MovingDirection moves it
    #[test]
    fn an_air_controller_turns_a_root_that_moves() {
        check(r#"
            workspace.Gravity = 0
            local root, manager = rig("AirController", Vector3.new(0, 300, 0))
            manager.FacingDirection = Vector3.new(1, 0, 0)
            step(120)
            assert(root.CFrame.LookVector.Z < -0.999, "a root at rest turned: " .. tostring(root.CFrame.LookVector))
            manager.MovingDirection = Vector3.new(0, 0.01, 0)
            step(180)
            assert(root.CFrame.LookVector.X > 0.99, "a moving root did not turn: " .. tostring(root.CFrame.LookVector))
        "#);
    }

    /// Studio 0.751 (recording physics-probes/eng-phys/sensor_floor_lean/2026-12-17-094229-5fd714): where a floor sensor starts under
    /// parts of two sizes that lean about Z and about X
    #[test]
    fn a_floor_sensor_starts_lower_under_a_part_that_leans() {
        check(r#"
            local x = 0
            local function floor(size, turn, depth)
                x += 40
                local under = block(Vector3.new(x, 500 - depth - 0.5, 0), Vector3.new(16, 1, 16), true)
                local sensor = Instance.new("ControllerPartSensor")
                sensor.SearchDistance = 3
                local part = block(Vector3.new(x, 500, 0), size, true)
                part.CFrame *= turn
                sensor.Parent = part
                return sensor.SensedPart == under
            end
            local function starts(size, turn, first)
                assert(not floor(size, turn, first - 0.05), "a floor found over " .. first)
                assert(floor(size, turn, first), "no floor found at " .. first)
            end
            local small, tall = Vector3.new(2, 2, 1), Vector3.new(2, 4, 1)
            local function z(degrees) return CFrame.Angles(0, 0, math.rad(degrees)) end
            local function about_x(degrees) return CFrame.Angles(math.rad(degrees), 0, 0) end
            starts(small, z(30), 1.15)
            starts(small, z(70), 1.2)
            starts(small, about_x(50), 0.85)
            starts(small, about_x(90), 0.5)
            starts(tall, z(50), 1.85)
            starts(tall, z(80), 1.25)
            starts(tall, about_x(30), 1.75)
            starts(tall, about_x(70), 1.05)
        "#);
    }

    /// Studio 0.751 (recording physics-probes/eng-phys/sensor_reads/2026-12-17-094229-780965): a sensor that has been read, or
    /// has seen a step, keeps its outputs until its own inputs change
    #[test]
    fn a_sensor_keeps_its_outputs_until_its_own_inputs_change() {
        check(r#"
            local function sensor(x)
                local made = Instance.new("ControllerPartSensor")
                made.SearchDistance = 5
                local part = block(Vector3.new(x, 300, 0), Vector3.new(2, 2, 1), true)
                made.Parent = part
                return made, part
            end
            local function floor(x) return block(Vector3.new(x, 297, 0), Vector3.new(8, 1, 8), true) end
            local new = sensor(0)
            local under = floor(0)
            assert(new.SensedPart == under, "a new sensor misses a floor made right after it")
            local late = sensor(40)
            step(2)
            floor(40)
            assert(late.SensedPart == nil, "a sensor found a floor made after a step")
            late.SearchDistance = 5
            assert(late.SensedPart == nil, "the same SearchDistance looked again")
            late.SearchDistance = 6
            assert(late.SensedPart ~= nil, "another SearchDistance did not look again")
            local moved, part = sensor(80)
            assert(moved.SensedPart == nil)
            local under = floor(80)
            step(2)
            assert(moved.SensedPart == nil, "a sensor that was read found a floor made later")
            part.CFrame += Vector3.new(0, 0.01, 0)
            assert(moved.SensedPart == under, "a moved part did not look again")
            under.CFrame -= Vector3.new(0, 50, 0)
            step(2)
            assert(moved.SensedPart == under, "a floor that moved away was noticed")
            local manual = sensor(120)
            manual.UpdateType = Enum.SensorUpdateType.Manual
            step(2)
            floor(120)
            step(2)
            assert(manual.SensedPart == nil)
            manual.UpdateType = Enum.SensorUpdateType.OnRead
            assert(manual.SensedPart ~= nil, "back on OnRead it did not look")
            -- (recording parity-server/docs_sensor_update_type/2026-12-17-111012-60e89f: one that was read before it went Manual
            -- keeps what a script wrote once it is OnRead again)
            local written, holder = sensor(160)
            local slab = floor(160)
            assert(written.SensedPart == slab)
            written.UpdateType = Enum.SensorUpdateType.Manual
            slab:Destroy()
            step(2)
            written.SensedPart = holder
            step(2)
            written.UpdateType = Enum.SensorUpdateType.OnRead
            assert(written.SensedPart == holder, "back on OnRead it looked again")
        "#);
    }

    /// Studio 0.751 (recording physics-probes/eng-phys/swim_turns/2026-12-17-101753-06f1e5): a swimming root lying on its side rolls
    /// about its length until its right side is level, which the Roll properties limit, and turns its top to a new FacingDirection
    /// about its own Z axis, which the Pitch properties limit
    #[test]
    fn a_swim_controller_rolls_about_its_length() {
        check(r#"
            workspace.Gravity = 0
            local function swimmer(x, turned, facing, change)
                local root = Instance.new("Part")
                root.Size = Vector3.new(2, 2, 2)
                root.CanCollide = false
                root.CFrame = CFrame.new(x, 300, 0) * turned
                root.Parent = workspace
                local manager = Instance.new("ControllerManager")
                manager.RootPart, manager.BaseTurnSpeed, manager.FacingDirection = root, 5, facing
                local swim = Instance.new("SwimController")
                swim.PitchMaxTorque, swim.PitchSpeedFactor, swim.RollMaxTorque, swim.RollSpeedFactor = 100000, 1, 100000, 1
                for name, value in change or {} do swim[name] = value end
                swim.Parent = manager
                manager.ActiveController = swim
                manager.Parent = workspace
                return root
            end
            -- lying with its top ahead, and turned a quarter about its length
            local side = CFrame.Angles(-math.pi / 2, 0, 0) * CFrame.Angles(0, math.pi / 2, 0)
            local ahead = Vector3.new(0, 0, -1)
            local rolls, held = swimmer(0, side, ahead), swimmer(20, side, ahead, { RollMaxTorque = 0 })
            -- lying with its top ahead, and told to face its right
            local lying = CFrame.Angles(-math.pi / 2, 0, 0)
            local turns, free, stays = swimmer(40, lying, Vector3.xAxis), swimmer(60, lying, Vector3.xAxis, { RollMaxTorque = 0 }), swimmer(80, lying, Vector3.xAxis, { PitchMaxTorque = 0 })
            step(150)
            assert(rolls.CFrame.LookVector.Y < -0.999 and rolls.CFrame.UpVector.Z < -0.999, `it did not roll level: {rolls.CFrame.LookVector}`)
            assert(math.abs(held.CFrame.RightVector.Y) > 0.999, `it rolled with no roll torque: {held.CFrame.RightVector}`)
            assert(turns.CFrame.UpVector.X > 0.999 and free.CFrame.UpVector.X > 0.999, `it did not turn its top: {turns.CFrame.UpVector} {free.CFrame.UpVector}`)
            assert(stays.CFrame.UpVector.Z < -0.999, `it turned its top with no pitch torque: {stays.CFrame.UpVector}`)
        "#);
    }

    /// Studio 0.751 (recording physics-probes/eng-phys/controller_rules/2026-12-17-094229-e1d5e7): a ladder sensor on a part turned
    /// 10 degrees from a truss finds it and reports the way back along its own look; turned 30 degrees its rays miss the truss
    #[test]
    fn a_ladder_sensor_turned_from_its_truss() {
        check(r#"
            local function ladder(x, degrees)
                local truss = Instance.new("TrussPart")
                truss.Size, truss.CFrame, truss.Anchored, truss.Parent = Vector3.new(2, 80, 2), CFrame.new(x, 300, -3), true, workspace
                local sensor = Instance.new("ControllerPartSensor")
                sensor.SensorMode, sensor.SearchDistance = Enum.SensorMode.Ladder, 10
                local part = block(Vector3.new(x, 300, 0), Vector3.new(2, 2, 1), true)
                part.CFrame *= CFrame.Angles(0, math.rad(degrees), 0)
                sensor.Parent = part
                return sensor, truss
            end
            local turned, truss = ladder(0, 10)
            assert(turned.SensedPart == truss, "a truss turned 10 degrees is not found")
            assert((turned.HitNormal - Vector3.new(0.174, 0, 0.985)).Magnitude < 0.002, tostring(turned.HitNormal))
            assert((turned.HitFrame.Position - Vector3.new(-0.35, 298.4, -2)).Magnitude < 0.02, tostring(turned.HitFrame.Position))
            assert(ladder(40, 20).SensedPart ~= nil, "a truss turned 20 degrees is not found")
            assert(ladder(80, 30).SensedPart == nil, "a truss turned 30 degrees is found")
        "#);
    }
}
