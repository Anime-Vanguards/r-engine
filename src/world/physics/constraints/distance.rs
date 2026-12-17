//! The constraints that act along the line between their attachments: a rod, a rope with its winch, a spring, and a plane, which
//! acts along Attachment0's X axis. What each holds comes from its reference page:
//! https://create.roblox.com/docs/reference/engine/classes/RodConstraint, RopeConstraint, SpringConstraint, PlaneConstraint.
use glam::Vec3;
use super::super::rows::{Jacobian, Row, Step};
use super::{Coordinate, Inputs, Limits, Pair, Rows, cross_axis, drive::servo_command};

/// How far (studs) a rope may be short of its length and still count as taut for its winch, the slack its own stop leaves
/// ([`Limits::stop`]).
const TAUT: f32 = 0.05;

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

/// The angle between one attachment's X axis and the rod, which points from Attachment0 to Attachment1 for both, and the row that
/// moves it. The rod turns with its ends: a point speed `v` across it turns it at `direction × v / length`.
fn lean(pair: &Pair, side: usize, length: f32) -> Coordinate {
    let direction = pair.gap() / length;
    let frame = pair.frames[side].rot;
    let (normal, value) = cross_axis(frame.x_axis, direction, 1e-6, || frame.y_axis);
    let mut row = pair.point_row(normal.cross(direction) / length);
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

/// "Prevents two attachments from separating further than a defined Length. The attachments can move closer together than this
/// length." With WinchEnabled a motor changes the rope's length to WinchTarget, at WinchSpeed with at most WinchForce. A rope only
/// pulls, so the motor reels its ends together and lets them apart no faster than its speed; the rope's own stop is then at
/// the longer of Length and WinchTarget (the reference names no other end to a winch that lets out past Length).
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
        let mut reach = self.length;
        if let Some(winch) = self.winch {
            reach = reach.max(winch.target);
            let budget = winch.force * pair.dt;
            if budget > 0.0 && along.value > self.length.min(winch.target) - TAUT {
                let mut row = along.row;
                row.target = servo_command(pair, pair.velocity(&row), winch.target - along.value, winch.speed, winch.response);
                row.min_impulse = -budget;
                row.max_impulse = 0.0;
                rows.push(row);
            }
        }
        if along.value >= reach { Limits::stop(&along, pair, along.value - reach, 1.0, self.restitution, rows); }
    }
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
