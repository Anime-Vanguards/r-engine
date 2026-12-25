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
    Affine3A::from_mat3_translation(mat3_of_rows(stored), transform.translation.into())
}

/// A rotation of rows as glam's (column-major) matrix
#[doc(hidden)]
pub fn mat3_of_rows(rows: [[f32; 3]; 3]) -> Mat3 {
    Mat3::from_cols(Vec3::new(rows[0][0], rows[1][0], rows[2][0]), Vec3::new(rows[0][1], rows[1][1], rows[2][1]), Vec3::new(rows[0][2], rows[1][2], rows[2][2]))
}

#[inline]
pub fn translation(transform: &Affine3A) -> Vec3 {
    Vec3::from(transform.translation)
}
