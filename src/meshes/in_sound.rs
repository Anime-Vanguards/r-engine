//! What the crate `sound` has of `meshes`, which itself is in `anim`

use glam::Vec3;

/// A mesh's triangles, each with its corners' UVs, and the size of their box ([`uv_triangles`])
#[doc(hidden)]
pub type UvTriangles = (Vec<([Vec3; 3], [[f32; 2]; 3])>, Vec3);
