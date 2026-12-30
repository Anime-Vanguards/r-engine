//! The `world::physics` operations compiled in `r-engine-engine`.

use super::*;
use crate::spatial::world::physics::body::Collider;
use crate::spatial::world::physics::body::in_engine::MeshFloorInEngine as _;
use crate::spatial::world::physics::collide::Pose;
use crate::spatial::world::physics::collide::Shape;
use glam::Vec3;

/// Emit each convex piece with its pose relative to the part and its own local bounds centre and half extents.
#[doc(hidden)]
pub fn solver_colliders(state: &State, part: &query::Solid, mut emit: impl FnMut(Shape, Pose, Vec3, Vec3)) {
    if crate::spatial::meshes_collision::colliders(state, part.part, part.half_extents() * 2.0, &mut emit) {
        return;
    }
    let half = crate::spatial::meshes_collision::box_half(state, part.part, part.half_extents());
    let shape = match part.shape {
        query::Shape::Ball(r) => Shape::Ball { r },
        query::Shape::Box(_) | query::Shape::Truss(_) => Shape::Box { half },
        query::Shape::Cylinder(half_len, r) => Shape::Cylinder { half_len, r },
        query::Shape::Wedge(half) => Shape::Wedge { half },
        query::Shape::CornerWedge(half) => Shape::CornerWedge { half },
    };
    emit(shape, Pose::IDENTITY, Vec3::ZERO, half);
}

/// Methods of `Physics` that need what only this crate and those above it have
#[doc(hidden)]
pub trait PhysicsInPhysics: ::core::marker::Sized {
    /// Expands deferred anchored MeshPart bodies in place into their exact convex hull colliders
    /// and updates `Broad::fixed` and `Broad::moving_geometry.mesh_floors`.
    fn expand_deferred_bodies(
        &mut self,
        reflection: &crate::spatial::Reflection,
        state: &State,
        to_expand: &mut Vec<body::BodyId>,
    ) -> bool;
    fn expand_deferred_in_pairs(&mut self, reflection: &crate::spatial::Reflection, state: &State) -> bool;
    fn expand_deferred_in_touch_pairs(&mut self, reflection: &crate::spatial::Reflection, state: &State) -> bool;
}

impl PhysicsInPhysics for Physics {
    fn expand_deferred_bodies(&mut self, reflection: &crate::spatial::Reflection, state: &State, to_expand: &mut Vec<body::BodyId>) -> bool {
        if to_expand.is_empty() || self.bodies.deferred_count == 0 {
            return false;
        }
        to_expand.sort_unstable();
        to_expand.dedup();
        let mut expanded = false;
        for &id in to_expand.iter() {
            if !self.bodies.live(id) || !self.bodies.meta[id].has_deferred {
                continue;
            }
            let old_shapes = self.bodies.meta[id].shapes.clone();
            self.broad.remove(old_shapes);
            let part_range = self.bodies.meta[id].parts.clone();
            let body_pos = self.bodies.pos[id];
            let valid = self.bodies.meta[id].valid;
            let p = &mut self.pieces;
            p.clear();
            let mut radius = self.bodies.meta[id].radius;
            for (local_idx, part_idx) in part_range.enumerate() {
                let member = self.bodies.parts[part_idx];
                let existing_range = self.bodies.part_shapes[part_idx].clone();
                let start = p.colliders.len();
                if valid && !existing_range.is_empty() && state.dom.get(member).is_some() {
                    let old = &self.bodies.shapes[existing_range.start];
                    let (serial, entered, group, mask, material, collidable, can_touch, interested) = (
                        old.serial, old.entered, old.group, old.mask, old.material,
                        old.collidable, old.can_touch, old.interested,
                    );
                    let solid = query::solid_with(state, reflection, &self.names.shape, member);
                    let frame = self.bodies.part_pose[part_idx];
                    if frame.pos.is_finite() && frame.rot.is_finite() && solid.half_extents().is_finite() {
                        solver_colliders(state, &solid, |shape, local, centre, half| {
                            let at = frame.compose(local);
                            let extent = if let Shape::Ball { r } = &shape { *r } else { half.length() };
                            radius = radius.max((at.pos + at.rot * centre).length() + extent);
                            let pose = Pose { pos: body_pos + at.pos, rot: at.rot };
                            p.colliders.push(Collider {
                                body: id, part: member, serial, entered, part_index: local_idx,
                                shape, local, from_body: at, pose, centre, half,
                                group, mask, material, floor_geometry: body::FloorGeometry::Collider,
                                collidable, can_touch, interested, deferred_mesh: false,
                            });
                        });
                        body::MeshFloor::bind(state, &solid, &mut p.colliders[start..]);
                    }
                }
                p.ranges.push(start..p.colliders.len());
            }
            self.bodies.meta[id].radius = radius;
            self.bodies.replace_shapes(id, p);
            self.broad.reserve(self.bodies.shapes.len());
            self.broad.fixed_body(&self.bodies, id);
            expanded = true;
        }
        expanded
    }

    fn expand_deferred_in_pairs(&mut self, reflection: &crate::spatial::Reflection, state: &State) -> bool {
        if self.bodies.deferred_count == 0 {
            return false;
        }
        let mut to_expand = Vec::new();
        for pair in self.broad.pairs.iter().chain(&self.broad.held).chain(&self.broad.touch_pairs) {
            let a = &self.bodies.shapes[pair.0];
            let b = &self.bodies.shapes[pair.1];
            if a.deferred_mesh { to_expand.push(a.body); }
            if b.deferred_mesh { to_expand.push(b.body); }
        }
        self.expand_deferred_bodies(reflection, state, &mut to_expand)
    }

    fn expand_deferred_in_touch_pairs(&mut self, reflection: &crate::spatial::Reflection, state: &State) -> bool {
        if self.bodies.deferred_count == 0 {
            return false;
        }
        let mut to_expand = Vec::new();
        for pair in &self.broad.touch_pairs {
            let a = &self.bodies.shapes[pair.0];
            let b = &self.bodies.shapes[pair.1];
            if a.deferred_mesh { to_expand.push(a.body); }
            if b.deferred_mesh { to_expand.push(b.body); }
        }
        self.expand_deferred_bodies(reflection, state, &mut to_expand)
    }
}
