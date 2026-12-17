//! TorsionSpringConstraint (https://create.roblox.com/docs/reference/engine/classes/TorsionSpringConstraint): a torque of Stiffness
//! for each radian between its attachments' secondary axes and of Damping for each radian/second that they part, at most
//! MaxTorque, that brings them together; LimitsEnabled holds them within a cone of MaxAngle.
use glam::{Mat3, Vec3};
use super::super::{collide::Pose, rows::Step};
use super::{Inputs, Pair, Rows, cross_axis};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Torsion {
    stiffness: f32,
    damping: f32,
    torque: f32,
    cone: Option<(f32, f32)>,
}

/// The angle in radians between the two secondary axes, the cone CurrentAngle reads.
pub(super) fn parting(frames: [Pose; 2]) -> f32 {
    let [a, b] = frames.map(|frame| frame.rot.y_axis);
    cross_axis(a, b, 1e-6, || a).1
}

impl Torsion {
    pub fn read(input: &Inputs<'_>) -> Self {
        let keys = input.keys;
        let number = |key| input.number(key).max(0.0);
        Self { stiffness: number(keys.stiffness), damping: number(keys.damping), torque: number(keys.max_torque), cone: input.cone(keys.max_angle) }
    }

    pub fn emit(&self, step: &Step<'_>, pair: &Pair, rows: &mut Rows<'_>) {
        let [a, b] = pair.frames.map(|frame| frame.rot);
        let (axis, angle) = cross_axis(a.y_axis, b.y_axis, 1e-6, || {
            // Axes that lie along each other part about whatever turns them: the part of the spin across them
            let spin: Vec3 = pair.relative_spin();
            (spin - a.y_axis * spin.dot(a.y_axis)).try_normalize().unwrap_or(a.x_axis)
        });
        if let Some(row) = pair.spring(step, pair.angular(axis), angle, self.stiffness, self.damping, self.torque) { rows.push(row); }
        if let Some((maximum, bounce)) = self.cone {
            // (a cone about the secondary axes: their frames turned so that they are the X axes)
            pair.cone([a, b].map(|rot| Mat3::from_cols(rot.y_axis, rot.z_axis, rot.x_axis)), maximum, bounce, rows);
        }
    }
}
