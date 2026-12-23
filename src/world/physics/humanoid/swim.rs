//! A Humanoid in Terrain water: "Swimming: The humanoid is swimming in Terrain water" (Enum.HumanoidStateType's reference page).
//! The numbers are read off rigs of both types in a deep pool and at its surface (tools/parity/probes/studio_humanoid_swim.luau).
//! Water weighs 1 a cubic stud: each part is carried by what its share under the surface displaces and is held back by [`DRAG`]
//! times the area it turns to its motion and its speed, and both act where the part is. The swimmer is driven towards WalkSpeed ×
//! MoveDirection on all three axes, so that the drag leaves an R6 rig at WalkSpeed 16 going 13.26 and an R15 one 11.12, and one with
//! no MoveDirection isn't driven: it rises until it floats.
use glam::{Mat3, Vec3};
use super::{Drive, Rig, frame};
use super::{Pose, rows::{BodyId, Row, Step}};
use crate::{InstanceId, K, NameId, State, world::gravity};

/// The water's hold on a part, for each square stud it turns to its motion and each stud a second of that motion.
const DRAG: f32 = 11.4;
/// The drive's acceleration for each stud a second the swimmer is short of what it asks for.
const DRIVE: f32 = 35.0;
/// The most force the drive has sideways and downwards (an R15 rig at WalkSpeed 100 goes 45.64 and no faster) …
const FORCE: f32 = 10_000.0;
/// … and upwards (one that swims up through the surface stops where it would have to carry more than this).
const LIFT: f32 = 1_000.0;
/// What one Jump gives a swimmer, up: 500 studs a second squared for one step, whatever it weighs, its JumpPower and the way it goes.
const PUSH: f32 = 500.0;
/// How hard a swimmer's body is turned, a radian a second squared, and how its spin is held back. On the move its head is pulled
/// along the way it goes and its front, half as hard, straight down: one going straight up or down leans by a slope of a half, one going
/// at 45 degrees lies at 30, and one that goes the way its back faces swims on its back.
const HEAD: f32 = 1000.0;
const FRONT: f32 = 500.0;
const MOVING_HOLD: f32 = 75.0;
/// With no MoveDirection it is turned upright.
const UPRIGHT: f32 = 500.0;
const STILL_HOLD: f32 = 50.0;

/// A part's Size.
fn size_of(state: &State, part: InstanceId) -> Vec3 {
    state.dom.raw_get(part, K::Size as NameId).and_then(frame::vector_of).unwrap_or(Vec3::ZERO)
}

/// The half extent of a box along each world axis.
fn extent(turn: Mat3, size: Vec3) -> Vec3 {
    (turn.x_axis.abs() * size.x + turn.y_axis.abs() * size.y + turn.z_axis.abs() * size.z) * 0.5
}

/// The share of a part's height that is under water, in the column of cells its middle is in.
fn wet(state: &State, at: Pose, size: Vec3) -> f32 {
    let half = extent(at.rot, size).y;
    if half > 0.0 { state.terrain.water_between(at.pos, half) / (2.0 * half) } else { 0.0 }
}

/// Whether a Humanoid whose torso is `torso` is in the water: some of the torso is. (A standing R6 rig walked down a step at a time
/// began to swim with its root 1.0 over the surface and an R15 one with its root 0.6 over it, the undersides of Torso and
/// UpperTorso; a Torso 1 high began at 0.5, and the root's own size changed nothing.)
pub(in crate::world) fn in_water(state: &State, cframe: NameId, torso: InstanceId) -> bool {
    let at = frame::affine_of(state.dom.raw_get(torso, cframe));
    wet(state, Pose { pos: at.translation.into(), rot: at.matrix3.into() }, size_of(state, torso)) > 0.0
}

/// Whether a swimmer whose root is `root` can jump out of the water: the Terrain cell over the one the root's middle is in has no water.
/// (Rigs of both types resting at 22 depths in seven pools, the surface on a cell's edge and 1, 2 and 3 studs up in one: each jumped
/// from the cell the surface is in and none from the one below, whatever its head, torso and root measured.)
pub(in crate::world) fn at_surface(state: &State, cframe: NameId, root: InstanceId) -> bool {
    const CELL: f32 = 4.0;
    let at = Vec3::from(frame::affine_of(state.dom.raw_get(root, cframe)).translation);
    state.terrain.water_between(at.with_y(((at.y / CELL).floor() + 1.5) * CELL), CELL / 2.0) <= 0.0
}

/// What the water does to a rig's body moving at `velocity` and turning at `spin`: the force, and the torque about the body's centre.
/// An R6 rig's root takes no part in it, an R15 one's does.
fn water(step: &Step<'_>, body: BodyId, drive: &Drive, velocity: Vec3, spin: Vec3) -> (Vec3, Vec3) {
    let (mut force, mut torque) = (Vec3::ZERO, Vec3::ZERO);
    let centre = step.centre(body);
    for &part in step.parts(body) {
        if part == drive.root && !drive.is_r15 { continue; }
        let Some(at) = step.part_pose(part) else { continue };
        let size = size_of(step.state, part);
        let share = wet(step.state, at, size);
        if share <= 0.0 { continue; }
        let arm = at.pos - centre;
        let along = at.rot.transpose() * (velocity + spin.cross(arm));
        let faces = Vec3::new(size.y * size.z, size.x * size.z, size.x * size.y);
        let push = (Vec3::Y * (gravity::volume(step.state, part) * drive.gravity) - at.rot * (along * faces) * DRAG) * share;
        force += push;
        torque += arm.cross(push);
    }
    (force, torque)
}

/// The angular acceleration a swimmer turns its body with.
fn turn(wanted: Vec3, at: Mat3, spin: Vec3) -> Vec3 {
    if wanted == Vec3::ZERO { return at.y_axis.cross(Vec3::Y) * UPRIGHT - spin * STILL_HOLD; }
    at.y_axis.cross(wanted.normalize()) * HEAD + at.z_axis.cross(Vec3::Y) * FRONT - spin * MOVING_HOLD
}

/// The rows of a rig that swims, in place of its walk's. `jumps`: the step a Jump pushes it in.
pub(super) fn emit(step: &Step<'_>, rows: &mut Vec<Row>, rig: &Rig, body: BodyId, pose: Pose, mass: f32, jumps: bool) {
    let drive = &rig.drive;
    let (velocity, _) = step.velocities(body);
    let (own, spin) = step.drive_velocities(body);
    let wanted = drive.walk.velocity(drive.speed);
    let (mut force, torque) = water(step, body, drive, own, spin);
    if wanted != Vec3::ZERO {
        let pull = (wanted - own) * (DRIVE * mass);
        force += pull.with_y(0.0).clamp_length_max(FORCE) + Vec3::Y * pull.y.clamp(-FORCE, LIFT);
    }
    if jumps { force.y += PUSH * mass; }
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        let push = force.dot(axis) * step.dt;
        rows.push(super::single_linear(body, axis, velocity.dot(axis) + push / mass, [push, push]));
    }
    super::torque(rows, step, body, (turn(wanted, pose.rot, spin) + step.inverse_inertia(body) * torque) * step.dt);
}
