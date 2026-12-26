//! What the crate `kinds` has of `world::query`, which itself is in `physics`

use super::*;
use crate::reflection::ClassId;
use glam::Affine3A;
use glam::Vec3;

/// A part's query geometry: its frame (unit axes, centre) and shape.
#[derive(Clone, Copy, Debug)]
pub enum Shape {
    /// Half extents along the part's axes
    Box(Vec3),
    Ball(f32),
    /// Along the part's X axis: half length, radius
    Cylinder(f32, f32),
    /// A wedge's or a corner wedge's own shape (world/convex.rs), its box's half extents
    Wedge(Vec3),
    CornerWedge(Vec3),
    /// A TrussPart: its box, but a ray entering it through an edge or touching it ([`ray_truss`])
    Truss(Vec3),
}

#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub part: InstanceId,
    pub frame: Affine3A,
    pub shape: Shape,
}

impl Solid {
    /// The oriented box that bounds it (its half extents).
    #[inline]
    pub fn half_extents(&self) -> Vec3 {
        match self.shape {
            Shape::Box(half) | Shape::Truss(half) => half,
            Shape::Ball(radius) => Vec3::splat(radius),
            Shape::Cylinder(half_length, radius) => Vec3::new(half_length, radius, radius),
            Shape::Wedge(half) | Shape::CornerWedge(half) => half,
        }
    }

    /// Its hull, for a wedge or a corner wedge
    #[doc(hidden)]
    #[inline]
    pub fn hull(&self) -> Option<convex::Hull> {
        match self.shape {
            Shape::Wedge(half) => Some(convex::Hull::new(convex::Kind::Wedge, half)),
            Shape::CornerWedge(half) => Some(convex::Hull::new(convex::Kind::CornerWedge, half)),
            _ => None,
        }
    }

    /// The convex shape a box query, a Blockcast or a Shapecast meets: a wedge's hull, else its box (a ball's and a cylinder's
    /// too, as a Blockcast meets them)
    #[doc(hidden)]
    pub fn polytope(&self) -> convex::Polytope {
        match self.hull() {
            Some(hull) => convex::Polytope::of_hull(&self.frame, &hull),
            None => convex::Polytope::of_box(&self.frame, self.half_extents()),
        }
    }
}

/// Interned reflection ids used by [`solid_with`], resolved once per engine so broadphase entry refreshes do zero string hashes.
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct ShapeNames {
    #[doc(hidden)]
    pub cframe: NameId,
    #[doc(hidden)]
    pub part: Option<ClassId>,
    #[doc(hidden)]
    pub shape: Option<NameId>,
    #[doc(hidden)]
    pub wedge_part: Option<ClassId>,
    #[doc(hidden)]
    pub corner_wedge_part: Option<ClassId>,
    #[doc(hidden)]
    pub truss_part: Option<ClassId>,
    #[doc(hidden)]
    pub ball: Option<EnumItemId>,
    #[doc(hidden)]
    pub cylinder: Option<EnumItemId>,
    #[doc(hidden)]
    pub wedge: Option<EnumItemId>,
    #[doc(hidden)]
    pub corner_wedge: Option<EnumItemId>,
}

impl ShapeNames {
    #[doc(hidden)]
    pub fn resolve(reflection: &Reflection) -> Option<Self> {
        Some(ShapeNames {
            cframe: reflection.name_id("CFrame")?,
            part: reflection.class_id("Part"),
            shape: reflection.name_id("Shape"),
            wedge_part: reflection.class_id("WedgePart"),
            corner_wedge_part: reflection.class_id("CornerWedgePart"),
            truss_part: reflection.class_id("TrussPart"),
            ball: reflection.enum_item("PartType", "Ball"),
            cylinder: reflection.enum_item("PartType", "Cylinder"),
            wedge: reflection.enum_item("PartType", "Wedge"),
            corner_wedge: reflection.enum_item("PartType", "CornerWedge"),
        })
    }
}
