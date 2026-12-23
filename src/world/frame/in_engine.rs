//! What the crate `engine` has of `world::frame`, which itself is in `world`

use glam::Affine3A;
use glam::Mat3;
use glam::Vec3;

/// The rotation an AlignOrientation turns to: its CFrame's X and Y with the third axis square to them, which the CFrame itself
/// does not keep after a SecondaryAxis write ([`with_goal_secondary_axis`])
pub fn goal_rotation(goal: &Affine3A) -> Mat3 {
    let (x, y) = (Vec3::from(goal.matrix3.x_axis), Vec3::from(goal.matrix3.y_axis));
    Mat3::from_cols(x, y, x.cross(y))
}
