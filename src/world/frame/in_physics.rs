//! What the crate `physics` has of `world::frame`, which itself is in `world`

use super::*;
use glam::Affine3A;
use glam::Mat3;
use glam::Vec3;

/// A transform's rotation as [`stored_rotation`] stores it
pub fn stored_transform(transform: &Affine3A) -> Affine3A {
    let m = transform.matrix3;
    let rows = [[m.x_axis.x, m.y_axis.x, m.z_axis.x], [m.x_axis.y, m.y_axis.y, m.z_axis.y], [m.x_axis.z, m.y_axis.z, m.z_axis.z]];
    let stored = stored_rotation(rows);
    if stored == rows {
        return *transform;
    }
    let matrix = Mat3::from_cols(
        Vec3::new(stored[0][0], stored[1][0], stored[2][0]),
        Vec3::new(stored[0][1], stored[1][1], stored[2][1]),
        Vec3::new(stored[0][2], stored[1][2], stored[2][2]),
    );
    Affine3A::from_mat3_translation(matrix, transform.translation.into())
}

#[inline]
pub fn translation(transform: &Affine3A) -> Vec3 {
    Vec3::from(transform.translation)
}
