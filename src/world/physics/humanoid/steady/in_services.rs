//! What the crate `services` has of `world::physics::humanoid::steady`, which itself is in `kinds`

use super::*;
use glam::Mat3;
use glam::Vec3;
use super::super::super::broad::Broad;
use super::super::super::collide::Pose;
use super::super::super::collide::Shape;

#[doc(hidden)]
pub fn end_position(mut position: Vec3, velocity: Vec3, h: f32, count: usize) -> Vec3 {
    let increment = (velocity + Vec3::ZERO) * h;
    for _ in 0..count { position += increment; }
    position
}

/// Methods of `Rider` that need what only this crate and those above it have
#[doc(hidden)]
pub trait RiderInServices: ::core::marker::Sized {
    fn has_runway(self, b: &Bodies, broad: &Broad, h: f32, remaining: usize) -> bool;
}

impl RiderInServices for Rider {
    fn has_runway(self, b: &Bodies, broad: &Broad, h: f32, remaining: usize) -> bool {
        let Some((_, id, part)) = b.slot(self.root) else { return false };
        let here = Pose { pos: b.pos[id], rot: Mat3::from_quat(b.rot[id]) }.compose(b.part_pose[part]);
        let Some((body_lo, body_hi)) = broad.geometry_bounds(b, id) else { return false };
        // The sensing volume includes the widest possible front probe, the root's
        // footprint and every collidable piece, even on a rig with offset limbs.
        let radial = (self.size.x.max(self.size.z) + self.size.z).max(super::super::climb::reach(true, true));
        let lo = body_lo.min(here.pos - Vec3::new(radial, self.reach, radial));
        let hi = body_hi.max(here.pos + Vec3::new(radial, self.size.y * 0.5, radial));
        let displacement = end_position(b.pos[id], b.velocity.linear[id], h, remaining) - b.pos[id];
        let lo = lo + displacement.min(Vec3::ZERO);
        let hi = hi + displacement.max(Vec3::ZERO);
        let mut supported = false;
        let mut clear = true;
        broad.visit_floor_geometry(b, id, lo, hi, |piece| {
            if !matches!(piece.floor_geometry, super::super::super::body::FloorGeometry::Collider)
                || piece.part != self.floor || piece.pose.rot != Mat3::IDENTITY
                || b.inv_mass[piece.body] != 0.0 || b.velocity.linear[piece.body] != Vec3::ZERO || b.velocity.spin[piece.body] != Vec3::ZERO {
                clear = false;
                return;
            }
            if let Shape::Box { half } = &piece.shape {
                let min = piece.pose.pos - *half;
                let max = piece.pose.pos + *half;
                supported = min.x < lo.x && hi.x < max.x && min.z < lo.z && hi.z < max.z && max.y < body_lo.y;
            }
        });
        clear && supported
    }
}
