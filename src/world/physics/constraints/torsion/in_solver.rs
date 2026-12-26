//! What the crate `solver` has of `world::physics::constraints::torsion`, which itself is in `engine`

use super::*;
use super::super::super::collide::Pose;

/// The angle in radians between the two secondary axes, the cone CurrentAngle reads.
#[doc(hidden)]
pub fn parting(frames: [Pose; 2]) -> f32 {
    let [a, b] = frames.map(|frame| frame.rot.y_axis);
    cross_axis(a, b, 1e-6, || a).1
}
