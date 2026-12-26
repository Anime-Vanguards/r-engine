//! What the crate `engine` has of `world::physics::body`, which itself is in `solver`

use super::*;

/// Methods of `MeshFloor` that need what only this crate and those above it have
#[doc(hidden)]
pub trait MeshFloorInEngine: ::core::marker::Sized {
    fn bind(state: &crate::State, solid: &crate::world::query::Solid, pieces: &mut [Collider]);
}

impl MeshFloorInEngine for MeshFloor {
    fn bind(state: &crate::State, solid: &crate::world::query::Solid, pieces: &mut [Collider]) {
        let Some((first, rest)) = pieces.split_first_mut() else { return };
        let size = solid.half_extents() * 2.0;
        let Some((centre, extent)) = crate::meshes_collision::query_bounds(state, solid.part, size) else { return };
        first.floor_geometry = FloorGeometry::Mesh(Box::new(Self { size, centre, half: extent * 0.5 }));
        for piece in rest { piece.floor_geometry = FloorGeometry::OtherMeshPiece; }
    }
}

/// Methods of `Bodies` that need what only this crate and those above it have
#[doc(hidden)]
pub trait BodiesInEngine: ::core::marker::Sized {
    fn compact_awake(&mut self, sleep: &super::super::sleep::Sleep);
}

impl BodiesInEngine for Bodies {
    fn compact_awake(&mut self, sleep: &super::super::sleep::Sleep) {
        let mut i = 0;
        while i < self.awake.len() {
            let id = self.awake[i];
            if sleep.sleeping(id) { self.deactivate(id); } else { i += 1; }
        }
    }
}
