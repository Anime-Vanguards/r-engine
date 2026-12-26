//! An AnimationConstraint with IsKinematic off (https://create.roblox.com/docs/reference/engine/classes/AnimationConstraint): "the
//! connected parts follow the trajectory using forces and torques limited by MaxForce and MaxTorque". Its target is Attachment0's
//! frame moved by Transform; each part of it, linear and angular, is a spring of natural frequency Strength * 60 Hz and damping
//! ratio Damping over the mass that the row moves. A kinematic one is a rigid joint of world/joints.rs.
//!
//! MaxForce limits the force along each of the world's axes by itself: a block of mass 8 pulled along 0.6, 0.8, 0 speeds up by
//! 2.8, 14.1 and 70.7 a second for MaxForce 16, 80 and 400, the square root of 2 times MaxForce over its mass (Studio 0.751,
//! recording physics-probes/eng-phys/constraint_rules/2026-12-17-085533-1b58ff). Whether the axes are the world's or
//! Attachment0's is not measured, nor a torque about more than one axis: MaxTorque limits the whole torque.
use glam::{Quat, Vec3};
use crate::world::frame;
use super::super::{collide::Pose, rows::Step};
use super::{Inputs, Keys, Pair, Rows, articulated::pose};

#[doc(hidden)]
pub use r_engine_solver::world::physics::constraints::animation::in_solver;
use in_solver::Gains;

#[derive(Clone, Copy, PartialEq)]
#[doc(hidden)]
pub struct Animation {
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
        // (MaxTorque holds for each of Attachment0's axes as MaxForce does for each of the world's: recording
        // physics-probes/eng-phys/constraint_motion/2026-12-17-094229-2ffbae)
        let own = pair.frames[0].rot;
        pull(step, pair, self.angular, [own.x_axis, own.y_axis, own.z_axis].map(|axis| (pair.angular(axis), turn.dot(axis))), rows);
    }
}

/// Three rows of one spring, each within its limit.
fn pull(step: &Step<'_>, pair: &Pair, gains: Gains, axes: [(super::super::rows::Row, f32); 3], rows: &mut Rows<'_>) {
    let frequency = std::f32::consts::TAU * 60.0 * gains.strength;
    for (row, error) in axes {
        let response = pair.response(step, &row);
        if response <= 0.0 { continue; }
        let (stiffness, damping) = (frequency * frequency / response, 2.0 * gains.damping * frequency / response);
        if let Some(row) = pair.spring(step, row, error, stiffness, damping, gains.limit) { rows.push(row); }
    }
}
