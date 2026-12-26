//! What the crate `kinds` has of `world::physics::movers::velocity`, which itself is in `engine`

use glam::Vec2;
use glam::Vec3;

#[doc(hidden)]
pub enum Target {
    Vector(Vec3),
    Plane { axes: [Vec3; 2], speed: Vec2 },
    Line { axis: Vec3, speed: f32 },
}
