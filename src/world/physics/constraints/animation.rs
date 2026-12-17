//! An AnimationConstraint with IsKinematic off (https://create.roblox.com/docs/reference/engine/classes/AnimationConstraint): "the
//! connected parts follow the trajectory using forces and torques limited by MaxForce and MaxTorque". Its target is Attachment0's
//! frame moved by Transform; each part of it, linear and angular, is a spring of natural frequency Strength * 60 Hz and damping
//! ratio Damping over the mass that the row moves. A kinematic one is a rigid joint of world/joints.rs.
use glam::{Quat, Vec3};
use crate::world::frame;
use super::super::{collide::Pose, rows::Step};
use super::{Inputs, Keys, Pair, Rows, articulated::pose};

#[derive(Clone, Copy, PartialEq)]
struct Gains {
    strength: f32,
    damping: f32,
    limit: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Animation {
    /// Transform as the last property write left it: a new one wakes the parts. `emit` reads it again, as an Animator's poses
    /// arrive without a write
    transform: ([f32; 3], [f32; 9]),
    linear: Gains,
    angular: Gains,
}

fn transform(state: &crate::State, keys: &Keys, id: crate::InstanceId) -> Pose { pose(frame::affine_of(state.dom.raw_get(id, keys.transform))) }

impl Animation {
    pub fn read(input: &Inputs<'_>) -> Self {
        let keys = input.keys;
        let gains = |[strength, damping, limit]: [crate::reflection::NameId; 3]| Gains { strength: input.number(strength).max(0.0),
            damping: input.number(damping).max(0.0), limit: input.number(limit).max(0.0) };
        let target = transform(input.state, keys, input.id);
        Self { transform: (target.pos.to_array(), target.rot.to_cols_array()),
            linear: gains([keys.strengths[0], keys.ratios[0], keys.max_force]), angular: gains([keys.strengths[1], keys.ratios[1], keys.max_torque]) }
    }

    pub fn emit(&self, step: &Step<'_>, keys: &Keys, id: crate::InstanceId, pair: &Pair, rows: &mut Rows<'_>) {
        let goal = pair.frames[0].compose(transform(step.state, keys, id));
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        let miss = pair.frames[1].pos - goal.pos;
        pull(step, pair, self.linear, axes.map(|axis| (pair.rail_row(axis), miss.dot(axis))), rows);
        let mut turn = Quat::from_mat3(&(pair.frames[1].rot * goal.rot.transpose())).normalize();
        if turn.w < 0.0 { turn = -turn; }
        let turn = turn.to_scaled_axis();
        pull(step, pair, self.angular, axes.map(|axis| (pair.angular(axis), turn.dot(axis))), rows);
    }
}

/// Three rows of one spring, whose force or torque together stays within its limit.
fn pull(step: &Step<'_>, pair: &Pair, gains: Gains, axes: [(super::super::rows::Row, f32); 3], rows: &mut Rows<'_>) {
    let first = rows.output.len();
    let frequency = std::f32::consts::TAU * 60.0 * gains.strength;
    for (row, error) in axes {
        let response = pair.response(step, &row);
        if response <= 0.0 { continue; }
        let (stiffness, damping) = (frequency * frequency / response, 2.0 * gains.damping * frequency / response);
        if let Some(row) = pair.spring(step, row, error, stiffness, damping, gains.limit) { rows.push(row); }
    }
    let made = &rows.output[first..];
    // (a row that is a plain force keeps its own limit)
    if made.len() > 1 && made.iter().all(|row| row.min_impulse < row.max_impulse) { step.limit_magnitude(rows.output, first, gains.limit * pair.dt); }
}
