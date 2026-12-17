//! ControllerManager and the controllers it moves its RootPart with: GroundController, AirController, ClimbController and
//! SwimController (https://create.roblox.com/docs/reference/engine/classes/ControllerManager and beside it). Before each step the
//! manager's properties and its sensor (world/part_sensor.rs) are read once ([`before_step`]); each physical interval then gets
//! rows that bring the root's velocity to what they ask for, with at most the forces and torques they name.
//!
//! The reference gives each controller's goal, speeds and limits, not how quickly it closes in on its goal. Those are r-engine's
//! own: a turn slows down so that its torque can stop it at the goal ([`approach`]), and a root under its GroundOffset rises at
//! [`RISE`] of what is missing each second.
use std::{cell::RefCell, rc::Rc};
use glam::{Mat3, Vec3};
use crate::{ClassId, Engine, InstanceId, NameId, Reflection, State, Value, lua::convert};
use crate::world::{frame, part_sensor, world_cframe, world_root_of};
use super::contact::Material;
use super::rows::{self, BodyId, Connection, Jacobian, Row, Source, Step};

/// How much of the missing height a root under its GroundOffset gains in a second.
const RISE: f32 = 12.0;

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
            roll_torque: name("RollMaxTorque")?, roll_factor: name("RollSpeedFactor")?, anchored: name("Anchored")?, gravity: name("Gravity")?,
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
    Ground { surface: Surface, offset: f32, gain: f32, loss: f32, friction: f32, gravity: f32, balance: Turn, turn: f32 },
    Air { force: f32, coast: bool, balance: Turn, turn: Turn, spin: bool },
    Climb { surface: Surface, force: f32, balance: Turn },
    Swim { pitch: Turn, roll: Turn, yaw: f32 },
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
    if shared.borrow().drives.is_empty() && engine.state.borrow().dom.tracked_count(shared.borrow().names.manager) == 0 { return; }
    let mut registry = shared.borrow_mut();
    let Registry { names, managers, drives, previous, .. } = &mut *registry;
    std::mem::swap(drives, previous);
    drives.clear();
    managers.clear();
    {
        let state = engine.state.borrow();
        if let Some(slots) = state.dom.tracked_slots(names.manager) { managers.extend(slots.iter().filter_map(|&slot| state.dom.id_at_slot(slot))); }
    }
    for &manager in managers.iter() {
        let Some((controller, kind, root)) = activated(&engine.state.borrow(), names, manager) else { continue };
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
        if drive.velocity != Vec3::ZERO || !previous.contains(drive) { rows::wake(&mut state, drive.root); }
    }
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
            Control::Ground { surface, offset: c.number(names.offset), gain: rate(names.accelerate), loss: rate(names.decelerate),
                friction: walker.combine(floor).0, gravity, balance: balance(), turn: turning * c.limit(names.turn_factor) }
        }
        (Kind::Climb, Some((_, surface))) => Control::Climb { surface, force: c.limit(names.move_force), balance: balance() },
        (Kind::Swim, _) => {
            let turn = |torque, factor| if rigid { Turn::RIGID } else { Turn { speed: turning * c.limit(factor), torque: c.limit(torque) } };
            Control::Swim { pitch: turn(names.pitch_torque, names.pitch_factor), roll: turn(names.roll_torque, names.roll_factor), yaw: turning }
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
    mass: f32,
    /// Its inverse inertia, in the world's axes
    response: Mat3,
    dt: f32,
}

/// The angular speed that closes `angle` within the interval at the soonest, no faster than `turn` allows nor than its torque can
/// stop in what is left.
fn approach(angle: f32, turn: Turn, response: f32, dt: f32) -> f32 {
    let stop = (2.0 * turn.torque * response * angle.abs()).sqrt();
    (angle.abs() / dt).min(turn.speed).min(if stop.is_nan() { 0.0 } else { stop }).copysign(angle)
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
    fn align(&self, step: &Step<'_>, rows: &mut Vec<Row>, from: Vec3, to: Vec3, turn: Turn) {
        let cross = from.cross(to);
        let side = from.any_orthonormal_vector();
        let axis = cross.try_normalize().unwrap_or(side);
        let angle = cross.length().atan2(from.dot(to));
        let speed = approach(angle, turn, axis.dot(self.response * axis), self.dt);
        let first = rows.len();
        self.push(rows, angular(self, axis, speed, turn.torque));
        self.push(rows, angular(self, axis.cross(to), 0.0, turn.torque));
        if turn.torque.is_finite() && rows.len() - first == 2 { step.limit_magnitude(rows, first, turn.torque * self.dt); }
    }

    /// Turns the root about `axis` so that `from` comes to face as `to` does.
    fn turn(&self, rows: &mut Vec<Row>, axis: Vec3, from: Vec3, to: Vec3, turn: Turn) {
        let (Some(from), Some(to)) = (from.reject_from_normalized(axis).try_normalize(), to.reject_from_normalized(axis).try_normalize()) else { return };
        let angle = axis.dot(from.cross(to)).atan2(from.dot(to));
        self.push(rows, angular(self, axis, approach(angle, turn, axis.dot(self.response * axis), self.dt), turn.torque));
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
            Control::Ground { surface, offset, gain, loss, friction, gravity, balance, turn } => {
                let Some((point, normal, carried, floor)) = surface.now(step) else { return };
                let slope = normal.dot(up);
                if slope <= 0.0 { return; }
                // "If the root part is below this offset from the ground, a force is applied to raise up to this height. If it's
                // above, nothing happens": the push only stops a fall at the offset.
                let height = (body.position - point).dot(normal) / slope;
                let missing = offset - height;
                let rise = if missing > 0.0 { (missing * RISE).min(missing / body.dt) } else { missing / body.dt };
                let bounds = [0.0, f32::INFINITY];
                match floor {
                    Some(floor) => {
                        links.push((body.id, floor));
                        rows.push(Row::point([floor, body.id], [point - step.centre(floor), Vec3::ZERO], up, rise, bounds));
                    }
                    None => rows.push(Row::single(body.id, Jacobian { linear: up, angular: Vec3::ZERO }, rise + up.dot(carried), bounds)),
                }
                // (a root out of reach of its offset stands on nothing: no friction)
                if missing < -0.5 { return self.upright(step, rows, body, balance, Turn { speed: turn, torque: f32::INFINITY }, false); }
                let along = |v: Vec3| v - up * (v.dot(normal) / slope);
                let current = (body.linear - carried).reject_from_normalized(normal);
                let wanted = along(self.velocity);
                let rate = if self.velocity == Vec3::ZERO { loss } else { gain };
                let next = current + (wanted - current).clamp_length_max(if rate.is_finite() { rate * body.dt } else { f32::MAX });
                let side = normal.any_orthonormal_vector();
                let grip = friction * body.mass * gravity * normal.y.max(0.0);
                body.push_along(step, rows, &[side, normal.cross(side)], next + carried, grip);
                self.upright(step, rows, body, balance, Turn { speed: turn, torque: f32::INFINITY }, false);
            }
            Control::Air { force, coast, balance, turn, spin } => {
                let wanted = self.velocity.reject_from_normalized(up);
                if wanted != Vec3::ZERO || !coast {
                    let side = up.any_orthonormal_vector();
                    body.push_along(step, rows, &[side, up.cross(side)], wanted, force);
                }
                self.upright(step, rows, body, balance, turn, spin);
            }
            Control::Climb { surface, force, balance } => {
                let Some((_, normal, carried, _)) = surface.now(step) else { return };
                body.push_along(step, rows, &[Vec3::X, Vec3::Y, Vec3::Z], self.velocity.reject_from_normalized(normal) + carried, force);
                body.align(step, rows, root_up, up, balance);
                body.turn(rows, up, look, -normal, balance);
            }
            Control::Swim { pitch, roll, yaw } => {
                body.push_along(step, rows, &[Vec3::X, Vec3::Y, Vec3::Z], self.velocity, f32::INFINITY);
                // The root's frame with its look along FacingDirection and its top as near UpDirection as that leaves it
                let facing = self.facing.unwrap_or(look);
                let right = facing.cross(up).try_normalize().unwrap_or(body.rot.x_axis);
                let goal = Mat3::from_cols(right, right.cross(facing), -facing);
                let (axis, angle) = glam::Quat::from_mat3(&(goal * body.rot.transpose())).to_axis_angle();
                let angle = if angle > std::f32::consts::PI { angle - std::f32::consts::TAU } else { angle };
                for (own, turn) in [(body.rot.x_axis, pitch), (body.rot.y_axis, Turn { speed: yaw, torque: f32::INFINITY }), (body.rot.z_axis, roll)] {
                    body.push(rows, angular(body, own, approach(angle * axis.dot(own), turn, own.dot(body.response * own), body.dt), turn.torque));
                }
            }
        }
    }

    /// Keeps the root's top along UpDirection and turns it to FacingDirection; with none, stops its turning unless it `spins` on.
    fn upright(&self, step: &Step<'_>, rows: &mut Vec<Row>, body: &Body, balance: Turn, turn: Turn, spins: bool) {
        body.align(step, rows, body.rot.y_axis, self.up, balance);
        match self.facing {
            Some(facing) => body.turn(rows, self.up, -body.rot.z_axis, facing, turn),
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
            let (linear, _) = step.velocities(id);
            let body = Body { id, rot: pose.rot, position: pose.pos, linear, mass: step.inverse_mass(id).recip(), response: step.inverse_inertia(id), dt: cadence.dt };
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
    let shared: Shared = Rc::new(RefCell::new(Registry { names, managers: Vec::new(), drives: Vec::new(), previous: Vec::new() }));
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
                let registry = shared.borrow();
                let names = &registry.names;
                let driven = {
                    let state = engine.state.borrow();
                    state.dom.parent_of(id).filter(|&parent| state.dom.at(parent).class == manager)
                        .and_then(|parent| activated(&state, names, parent).filter(|&(controller, ..)| controller == id).map(|(_, kind, _)| (parent, kind)))
                };
                let on = driven.is_some_and(|(parent, kind)| matches!(kind, Kind::Air | Kind::Swim) || sensed(engine, names, parent, kind).is_some());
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
            moves.GroundOffset = 4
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
            stands.GroundOffset = 4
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
            moves.GroundOffset = 4
            step(150)
            near(root.Position.Y, 105, 0.05)
            manager.ActiveController = nil
            step(30)
            assert(root.Position.Y < 103.5, "still held: " .. tostring(root.Position))
            manager.ActiveController = moves
            step(150)
            near(root.Position.Y, 105, 0.1)
            floor:Destroy()
            step(60)
            assert(root.Position.Y < 95, "held by nothing: " .. tostring(root.Position))
            assert(not moves.Active)
        "#);
    }
}
