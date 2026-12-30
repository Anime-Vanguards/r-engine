//! The `meshes_collision` operations compiled in `r-engine-engine`.

use super::*;
use crate::spatial::Engine;
use crate::spatial::InstanceId;
use crate::spatial::NameId;
use crate::spatial::State;
use crate::spatial::world::frame;
use crate::spatial::world::physics::collide::Pose;
use crate::spatial::world::physics::collide::Shape;
use glam::Vec3;
use std::cell::OnceCell;
use std::rc::Rc;

#[doc(hidden)]
pub fn binding(state: &State, part: InstanceId) -> Option<Binding> {
    let meshes = state.mesh_collision.as_ref()?;
    meshes.source(state, part).map(Binding)
}

#[doc(hidden)]
pub fn install(engine: &Engine) {
    let reflection = &engine.reflection;
    let (Some(class), Some(initial_size)) = (reflection.class_id("TriangleMeshPart"), reflection.name_id("InitialSize")) else { return };
    engine.state.borrow_mut().mesh_collision = Some(Box::new(Meshes {
        reflection: reflection.clone(), triangle_mesh: class, initial_size, mesh_id: reflection.name_id("MeshId"),
        parts: Default::default(), empty: OnceCell::new(), surfaces: Default::default(), created: Default::default(),
    }));
    engine.hooks.borrow_mut().instance_freed.push(Box::new(|state, id| {
        if let Some(meshes) = &state.mesh_collision && let Some(slot) = meshes.parts.borrow_mut().get_mut(id.index as usize) {
            *slot = None;
        }
    }));
}

/// The spatial index reads a mesh's stored header on its first filing. Until a mesh has
/// appeared, a world of primitive parts can keep its existing cast for the whole traversal.
pub(crate) fn has_indexed_meshes(state: &State) -> bool {
    state.mesh_collision.as_ref().is_some_and(|meshes| meshes.empty.get().is_some() || !meshes.parts.borrow().is_empty())
}

/// Conservative part-local `(centre, half)` for deferring convex hull decoding of an anchored
/// MeshPart/Union until its first broadphase overlap. Returns `None` for non-meshes, Box-fidelity
/// meshes, empty sources, or legacy thin sheets whose contact scale expands past saved bounds.
#[doc(hidden)]
pub fn deferred_bounds(state: &State, part: InstanceId, size: Vec3) -> Option<(Vec3, Vec3)> {
    let meshes = state.mesh_collision.as_ref()?;
    let source = meshes.source(state, part)?;
    let Bounds::Local { min, max } = source.collision_bounds()? else { return None };
    let (original, scale) = meshes.dimensions(state, part, &source, size)?;
    if original.min_element() <= 0.001 && fidelity_name(state, part) == Some("Hull") {
        return None;
    }
    let centre = (min * 0.5 + max * 0.5) * scale;
    let extent = (max - min) * scale;
    if !centre.is_finite() || !extent.is_finite() {
        return None;
    }
    // Enclose both the scaled hull bounds (+ small rounding pad) and the nominal fallback box so
    // any candidate pair that could overlap an expanded hull or fallback box overlaps this box first.
    let pad = Vec3::splat(0.01);
    let hull_lo = centre - extent * 0.5 - pad;
    let hull_hi = centre + extent * 0.5 + pad;
    let box_h = box_half(state, part, size * 0.5).max(Vec3::splat(0.025));
    let lo = hull_lo.min(-box_h);
    let hi = hull_hi.max(box_h);
    Some(((lo + hi) * 0.5, (hi - lo) * 0.5))
}

#[doc(hidden)]
pub fn geometry(state: &State, part: InstanceId, size: Vec3) -> Option<(Rc<[Piece]>, Vec3)> {
    let (_, pieces, scale) = surface_geometry(state, part, size)?;
    Some((pieces, scale))
}

/// A part's pieces, their box tree for rays and the scale ([`ray_geometry`])
type RayGeometry = (Rc<[Piece]>, Option<Rc<ray::PieceTree>>, Vec3);

/// [`geometry`] with its pieces' box tree for rays ([`ray::PieceTree`]: made at the first ray that asks and kept with the
/// surface; None for a few pieces)
#[doc(hidden)]
pub fn ray_geometry(state: &State, part: InstanceId, size: Vec3) -> Option<RayGeometry> {
    let (surface, pieces, scale) = surface_geometry(state, part, size)?;
    let tree = if let Some(cached) = surface.tree.borrow().as_ref() {
        cached.clone()
    } else {
        let built = ray::PieceTree::new(&pieces).map(Rc::new);
        *surface.tree.borrow_mut() = Some(built.clone());
        built
    };
    Some((pieces, tree, scale))
}

/// [`geometry`] and the surface holding its pieces
fn surface_geometry(state: &State, part: InstanceId, size: Vec3) -> Option<(Rc<Surface>, Rc<[Piece]>, Vec3)> {
    let meshes = state.mesh_collision.as_ref()?;
    let source = meshes.source(state, part)?;
    let (_, scale) = meshes.dimensions(state, part, &source, size)?;
    let surface = source.surface()?;
    let pieces = if let Some(cached) = surface.pieces.borrow().as_ref() {
        cached.clone()
    } else {
        let decoded = match &source.input {
            Input::File { data: file, .. } => match saved::decode(stream(file)?)? {
                saved::Geometry::Pieces(groups) => Some(groups.iter().filter_map(|v| Piece::new(v)).collect()),
                saved::Geometry::Box => None,
            },
            Input::Created { shape, .. } => shape.pieces(),
            Input::Empty => None,
        };
        *surface.pieces.borrow_mut() = Some(decoded.clone());
        decoded
    };
    Some((surface.clone(), pieces?, scale))
}

#[doc(hidden)]
pub fn colliders(state: &State, part: InstanceId, size: Vec3, mut emit: impl FnMut(Shape, Pose, Vec3, Vec3)) -> bool {
    let Some((pieces, mut scale)) = geometry(state, part, size) else { return false; };
    if let [piece] = &*pieces
        && let Some(meshes) = &state.mesh_collision
        && let Some(original) = state.dom.raw_get(part, meshes.initial_size).and_then(frame::vector_of)
        && original.min_element() <= 0.001 && fidelity_name(state, part) == Some("Hull") {
        scale = piece.sheet_contact_scale(size, original, scale);
    }
    for piece in pieces.iter() {
        emit(Shape::Hull { hull: piece.hull.clone(), scale }, Pose::IDENTITY, piece.centre * scale, piece.half * scale);
    }
    true
}

/// A playing Box sheet 0.001 studs high is hit at Y 0.025 on both sides of the part.
pub(crate) fn box_half(state: &State, part: InstanceId, half: Vec3) -> Vec3 {
    if half.min_element() < 0.025 && fidelity_name(state, part) == Some("Box") {
        half.max(Vec3::splat(0.025))
    } else {
        half
    }
}

#[doc(hidden)]
pub fn fidelity_name(state: &State, part: InstanceId) -> Option<&'static str> {
    let meshes = state.mesh_collision.as_ref()?;
    match &meshes.source(state, part)?.input {
        Input::Empty => Some("Box"),
        Input::File { data, .. } => saved::fidelity(stream(data)?),
        Input::Created { shape, .. } => Some(shape.fidelity_name()),
    }
}

/// [`created`] of triangles in the part's own frame, spanning its Size, that no mesh asset holds (a solid-modelling result:
/// world/csg.rs). Its key is the shape's own: a clone shares it.
#[doc(hidden)]
pub fn created_triangles(engine: &Engine, state: &State, part: InstanceId, key: &str, triangles: &[[Vec3; 3]], fidelity: NameId) {
    created_from(engine, state, part, key, fidelity, || triangles.iter().copied());
}

/// A part's triangles when they were made in the session ([`created_triangles`], [`created`]), in its frame, and the size of
/// their box: what a later solid-modelling operation on it starts from (a clone shares them)
#[doc(hidden)]
pub fn created_shape(state: &State, part: InstanceId) -> Option<(Vec<[Vec3; 3]>, Vec3)> {
    let meshes = state.mesh_collision.as_ref()?;
    let source = meshes.parts.borrow().get(part.index as usize).cloned().flatten()?;
    match &source.input {
        Input::Created { shape, .. } => Some((shape.triangles(), shape.extent())),
        _ => None,
    }
}

#[doc(hidden)]
pub fn created_from<I: Iterator<Item = [Vec3; 3]>>(engine: &Engine, state: &State, part: InstanceId, key: &str, fidelity: NameId, triangles: impl FnOnce() -> I) {
    let Some(meshes) = &state.mesh_collision else { return };
    let name = state.dom.at(part).props().get(fidelity).and_then(crate::spatial::value::Value::as_enum)
        .map(|item| engine.reflection.enum_item_info(item).name.as_ref());
    let fidelity = match name {
        Some("Box") => Fidelity::Box,
        Some("Hull") => Fidelity::Hull,
        Some("PreciseConvexDecomposition") => Fidelity::Precise,
        Some("Tunable") => Fidelity::Tunable,
        _ => Fidelity::Default,
    };
    let key = (Rc::<str>::from(key), fidelity);
    let source = {
        let pool = meshes.created.get_or_init(Rc::default);
        let mut created = pool.borrow_mut();
        let slot = created.entry(key.clone()).or_default();
        slot.upgrade().unwrap_or_else(|| {
            let source = Source::new(Input::Created { shape: Created::new(triangles(), fidelity),
                key, pool: Rc::downgrade(pool) });
            *slot = Rc::downgrade(&source);
            source
        })
    };
    meshes.put(part, source);
}

#[doc(hidden)]
pub fn apply(state: &mut State, source: InstanceId, target: InstanceId) {
    if let Some(meshes) = &state.mesh_collision {
        let source = meshes.source(state, source).unwrap_or_else(|| meshes.empty.get_or_init(|| Source::new(Input::Empty)).clone());
        meshes.put(target, source);
        changed(state, target);
        if let Some(log) = &mut state.loopback_log { log.push(crate::spatial::loopback::replicate::Change::Mesh(target, 1)); }
    }
}
