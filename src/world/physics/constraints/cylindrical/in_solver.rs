//! What the crate `solver` has of `world::physics::constraints::cylindrical`, which itself is in `engine`

use glam::Mat3;

#[doc(hidden)]
pub fn inclination(angle: f32) -> Mat3 { Mat3::from_rotation_z(angle.to_radians()) }
