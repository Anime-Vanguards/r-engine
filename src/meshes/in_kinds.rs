//! The geometry shared by mesh loading and solid modelling.

use glam::Vec3;

/// A mesh's triangles, each with its corners' UVs, and the size of their box.
#[doc(hidden)]
pub type UvTriangles = (Vec<([Vec3; 3], [[f32; 2]; 3])>, Vec3);
