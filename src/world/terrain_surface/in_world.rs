//! What the crate `world` has of `world::terrain_surface`, which itself is in `physics`

use super::*;
use glam::I64Vec3;
use glam::IVec3;
use glam::Vec3;

/// The centre of a cell
#[doc(hidden)]
pub fn centre(cell: I64Vec3) -> Vec3 {
    (cell.as_vec3() + 0.5) * CELL
}

/// The faces of one solid cell, each with the direction of the empty cell it lies towards, about the cell's [`centre`]. A quad that is
/// flat is one face, any other is two.
#[doc(hidden)]
pub fn faces(voxels: &Voxels, cell: I64Vec3, mut found: impl FnMut(IVec3, Face)) {
    if !solid(voxels.at(cell)) {
        return;
    }
    for axis in 0..3 {
        for sign in [1, -1] {
            let mut towards = IVec3::ZERO;
            towards[axis] = sign;
            if !solid(voxels.at(cell + towards.as_i64vec3())) {
                between(voxels, cell, axis, sign, false, |face| found(towards, face));
            }
        }
    }
}
