//! What the crate `services` has of `world::physics::humanoid::walk`, which itself is in `motion`

use super::*;
use glam::Mat3;
use glam::Vec3;
use super::super::climb;

#[doc(hidden)]
pub fn sensor_radius(d: &super::super::Drive) -> f32 {
    floor::Footprint::radius(d.size * 0.5).max(climb::reach(d.is_r15, true))
}

#[doc(hidden)]
pub fn eligible_body(b: &Bodies, i: BodyId, r: &Rig) -> bool {
    let m = &b.meta[i];
    let mass = b.inv_mass[i].recip();
    let bound = m.prepared && m.valid && !m.first && !m.held && !m.recheck && r.binding.body == Some(i);
    let joined = m.visual_parts == 0 && m.parts.len() > 1 && m.board.is_none();
    bound && joined && !m.invalid_rotation && mass.is_finite() && mass > 0.0
}

/// Methods of `Runner` that need what only this crate and those above it have
#[doc(hidden)]
pub trait RunnerInServices: ::core::marker::Sized {
    fn support(&self, pose: Pose) -> Option<(Vec3, f32)>;
}

impl RunnerInServices for Runner {
    #[inline]
    fn support(&self, pose: Pose) -> Option<(Vec3, f32)> {
        let p = pose.pos;
        let local = self.floor_local(p);
        // Footprint::sense takes the floor flat when the five rays' extent, turned with the root, lies inside its box: the same
        // sums here (`R_ENGINE_WALK_TILES=0`: the extent of every turn, which keeps walkers further from the floor's edges).
        let extent = if tiles() {
            let footprint = floor::Footprint::from_pose(pose, self.drive.size, self.reach, 0.0);
            let inverse = self.axes.unwrap_or(Mat3::IDENTITY).transpose();
            let x = inverse * (footprint.right * footprint.half.x);
            let z = inverse * (footprint.back * footprint.half.z);
            (x.abs() + z.abs()) * 0.8
        } else { Vec3::splat(self.radius) };
        if local.x.abs() + extent.x >= self.half.x || local.z.abs() + extent.z >= self.half.z { return None; }
        // Keep both subtractions from Footprint::sense. Substituting the
        // box top directly changes float32 rounding on high floors.
        let depth = local.y - self.half.y;
        let minimum = floor::Footprint::min_depth(self.drive.size.y * 0.5);
        if !floor::Footprint::within_box(depth, minimum, self.reach) || p.y - self.reach > self.origin.y + self.half.y {
            return None;
        }
        let point = p - Vec3::Y * depth;
        let lift = point.y + self.drive.clearance - p.y;
        let speed = self.motion.linear.y;
        let retained = speed <= REST_SPEED || speed <= self.motion.support + REST_SPEED;
        // (above its height the ordinary tick works out whether it is pulled down or falls)
        (retained && lift >= 0.0 && p.y - point.y <= self.drive.material_reach(true)).then_some((point, lift))
    }
}
