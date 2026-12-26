//! What the crate `engine` has of `world::physics::movers::axes`, which itself is in `kinds`

use super::*;
use glam::Vec3;
use super::super::super::rows::Step;

#[derive(Clone, Copy)]
pub(crate) enum Limit { Magnitude(f32), PerAxis(Vec3), Unlimited }

impl Limit {
    pub fn drive(self, step: &Step<'_>, rows: &mut Vec<Row>, motion: Axes, axes: &[Vec3], targets: Vec3, dt: f32) {
        let start = rows.len();
        for (i, &axis) in axes.iter().enumerate() {
            let force = match self {
                Self::Magnitude(x) => x,
                Self::PerAxis(v) => v[i],
                Self::Unlimited => f32::INFINITY,
            };
            let cap = force.max(0.0) * dt;
            if cap > 0.0 && axis.is_finite() && axis != Vec3::ZERO && targets[i].is_finite() {
                rows.push(motion.row(axis, targets[i], [-cap, cap]));
            }
        }
        if let Self::Magnitude(force) = self && force.is_finite() && rows.len() - start > 1 {
            step.limit_magnitude(rows, start, force * dt);
        }
    }
}
