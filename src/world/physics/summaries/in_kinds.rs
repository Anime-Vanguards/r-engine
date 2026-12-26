//! What the crate `kinds` has of `world::physics::summaries`, which itself is in `motion`

use super::*;
use glam::Vec3;

/// One contact patch of one substep, seen from the subscribed part (`part0`)
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct Summary {
    #[doc(hidden)]
    pub time: f64,
    #[doc(hidden)]
    pub part0: InstanceId,
    #[doc(hidden)]
    pub part1: InstanceId,
    #[doc(hidden)]
    pub point: Vec3,
    #[doc(hidden)]
    pub normal: Vec3,
    #[doc(hidden)]
    pub relative_velocity: Vec3,
    #[doc(hidden)]
    pub area: f32,
}

/// The area of the convex patch the points span, in the plane across `normal`: 0 for fewer than three points ("0 for a patch of
/// fewer than three points, such as an edge or corner contact")
#[doc(hidden)]
pub fn patch_area(points: impl Iterator<Item = Vec3>, normal: Vec3) -> f32 {
    let mut flat = [glam::Vec2::ZERO; 4];
    let (u, v) = normal.any_orthonormal_pair();
    let mut len = 0;
    for p in points.take(4) {
        flat[len] = glam::Vec2::new(p.dot(u), p.dot(v));
        len += 1;
    }
    if len < 3 { return 0.0; }
    let flat = &mut flat[..len];
    let centre = flat.iter().copied().sum::<glam::Vec2>() / len as f32;
    flat.sort_by(|a, b| (*a - centre).to_angle().total_cmp(&(*b - centre).to_angle()));
    let mut twice = 0.0;
    for k in 0..len {
        let (p, q) = (flat[k] - centre, flat[(k + 1) % len] - centre);
        twice += p.perp_dot(q);
    }
    (0.5 * twice).abs()
}
