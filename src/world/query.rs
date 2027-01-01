//! Spatial queries of the Workspace's parts: `WorldRoot:Raycast`, `Blockcast`, `Spherecast`,
//! `Shapecast`, `GetPartBoundsInBox`, `GetPartBoundsInRadius`, `GetPartsInPart` and the legacy
//! `FindPartOnRay`, `FindPartOnRayWithIgnoreList`, `FindPartOnRayWithWhitelist` (the Region3 queries and
//! ArePartsTouchingOthers: region.rs).
//!
//! Fidelity: parts are their collision shapes where Roblox's are simple (Block a box, Ball a
//! sphere of the smallest axis, Cylinder along X, a wedge and a corner wedge their own: world/convex.rs; a TrussPart is its box,
//! measured). With physics enabled, casts use the scaled convex pieces of a MeshPart or union. No query meets the
//! Terrain's cells yet (terrain.rs). GetPartBoundsInBox, GetPartBoundsInRadius and the Region3 queries meet a wedge's box (measured). Casts follow Roblox's documented rules: nothing a ray starts inside
//! or a shape starts overlapping is hit, parts with CanQuery and CanCollide both off are skipped (CanQuery off alone hides
//! nothing: measured), RespectCanCollide skips parts with CanCollide off, and a part whose collision group does not collide with
//! the params' CollisionGroup is skipped ([`Filter::groups_pass`]). A
//! Blockcast against a ball or cylinder uses its bounding box; a Spherecast, a Blockcast and a Shapecast meet boxes, trusses and
//! wedges by a client's own cast ([`cast_shapes`], convex_cast.rs), whose Distance, Normal and Position they report; a cast touching
//! a part only at its start or its end misses it; a Blockcast's box with a negative side is flat at that side ([`block`]).
//! GetPartBoundsInBox
//! and GetPartBoundsInRadius test each part's oriented bounding box against the query box or sphere. A cast's shape is grown by
//! RaycastParams.Margin, and BruteForceAllSlow looks past the parts' collision properties (Roblox's reference).
//!
//! Filters ([`Filter`]): RaycastParams / OverlapParams carry FilterType with
//! FilterDescendantsInstances, and since April 2026 ExcludeInstances and IncludeInstances (Roblox's
//! announcement and reference); a part is seen when both admit it. Shapecast takes its documented
//! cframeOverride and sizeOverride.

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use glam::{Affine3A, Mat3, Vec2, Vec3};
use lune_roblox::datatypes::types as lune;
use crate::luau::prelude::*;
use rbx_dom_weak::types as dom;

use super::box_cast;
use super::broadphase::{self, Entry};
use super::convex;
use crate::spatial::meshes_collision::query::Sweep;
use super::grid::{self, Passed, Walked};
use super::round::{self, Rounded};
use super::{cframe_arg, cframe_name, frame, vector_arg};
use convex_cast::{Caster, Corners, Path, Touch};
use crate::spatial::{
    Engine, InstanceId, K, NameId, Reflection, State,
    lua::{Args, Flow, enum_item_value, instance_id, instance_value, raise, values}, reflection::EnumItemId,
    services::MethodFn, value::Value,
};

#[doc(hidden)]
pub use r_engine_kinds::world::query::in_kinds;
#[doc(hidden)]
pub use crate::world::query::in_engine;
pub(crate) mod in_physics;
pub(crate) use in_kinds::ShapeNames;
pub use in_kinds::{Shape, Solid};
pub use in_engine::{Filter, Listed};
use crate::spatial::world::query::in_physics::FilterInPhysics as _;
use crate::spatial::world::query::in_physics::SolidInPhysics as _;

#[doc(hidden)]
pub mod convex_cast;

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub part: InstanceId,
    pub position: Vec3,
    pub normal: Vec3,
    pub distance: f32,
    /// A Terrain cell's material; None: the part's own
    pub material: Option<EnumItemId>,
}

/// Where a ray meets a part: how far along the ray (0 to 1), the side's normal in the part's frame, and the Position a client writes
/// where that isn't the ray's point to the last digit: a box's ([`box_entry`]), and a mesh's, whose edge a ray can meet slightly
/// off its line (the convex target's witness).
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct RaySurface {
    #[doc(hidden)]
    pub time: f32,
    #[doc(hidden)]
    pub local_normal: Vec3,
    #[doc(hidden)]
    pub position: Option<Vec3>,
}

/// What a query pays for reading its params' lists (FilterDescendantsInstances, ExcludeInstances, IncludeInstances), as a client
/// reads them at every query: cost.rs PARAMS_LIST for each list that holds anything and PARAMS_LISTED for each entry it holds.
fn list_reads(lists: [usize; 3]) -> f64 {
    lists.into_iter().filter(|&entries| entries > 0).map(|entries| crate::spatial::cost::PARAMS_LIST + entries as f64 * crate::spatial::cost::PARAMS_LISTED).sum()
}

/// The shape `part` collides as (unit-scale frame; the size is in the shape), using pre-resolved reflection ids.
#[doc(hidden)]
pub fn solid_with(state: &State, reflection: &Reflection, names: &ShapeNames, part: InstanceId) -> Solid {
    let transform = frame::affine_of(state.dom.raw_get_of(state.dom.at(part), names.cframe));
    solid_at(state, reflection, names, part, &transform)
}

/// [`solid_with`], `part` standing at `transform`
#[doc(hidden)]
pub fn solid_at(state: &State, reflection: &Reflection, names: &ShapeNames, part: InstanceId, transform: &Affine3A) -> Solid {
    let instance = state.dom.at(part);
    let frame = unit_frame(transform);
    let size = match state.dom.raw_get_of(instance, K::Size as NameId) {
        Some(Value::Vector3(v)) => Vec3::new(v.x, v.y, v.z),
        _ => Vec3::ONE,
    };
    let half = (size * 0.5).max(Vec3::ZERO);
    let info = reflection.class(instance.class);
    let shape_item = names
        .shape
        .filter(|_| names.part.is_some_and(|p| info.is_a(p)))
        .and_then(|n| state.dom.raw_get_of(instance, n))
        .and_then(Value::as_enum);
    let shape = match shape_item {
        Some(item) if Some(item) == names.ball => Shape::Ball(half.min_element()),
        Some(item) if Some(item) == names.cylinder => Shape::Cylinder(half.x, half.y.min(half.z)),
        Some(item) if Some(item) == names.wedge => Shape::Wedge(half),
        Some(item) if Some(item) == names.corner_wedge => Shape::CornerWedge(half),
        Some(_) => Shape::Box(half),
        None if names.wedge_part.is_some_and(|c| info.is_a(c)) => Shape::Wedge(half),
        None if names.corner_wedge_part.is_some_and(|c| info.is_a(c)) => Shape::CornerWedge(half),
        None if names.truss_part.is_some_and(|c| info.is_a(c)) => Shape::Truss(half),
        None => Shape::Box(half),
    };
    Solid { part, frame, shape }
}

/// The shape `part` collides as (unit-scale frame; the size is in the shape).
pub fn solid(state: &State, engine: &Engine, part: InstanceId) -> Solid {
    let names = query_cache(engine).shapes.get_or_init(|| ShapeNames::resolve(&engine.reflection).expect("the reflection names CFrame"));
    solid_with(state, &engine.reflection, names, part)
}

/// The shape `part` collides as at `size`: a Block part a box, a Ball a sphere of the smallest axis,
/// a Cylinder a cylinder along X, a WedgePart and a Part whose Shape is Wedge a wedge, a CornerWedgePart and a Part whose Shape
/// is CornerWedge a corner wedge, anything else its bounding box.
#[doc(hidden)]
pub fn shape_of(state: &State, engine: &Engine, part: InstanceId, size: Vec3) -> Shape {
    let reflection = &engine.reflection;
    let half = (size * 0.5).max(Vec3::ZERO);
    let class = state.dom.at(part).class;
    let shape = reflection.name_id("Shape").filter(|_| reflection.is_a(class, "Part")).and_then(|n| state.dom.raw_get(part, n)).and_then(Value::as_enum).map(|item| &*reflection.enum_item_info(item).name);
    match shape {
        Some("Ball") => Shape::Ball(half.min_element()),
        Some("Cylinder") => Shape::Cylinder(half.x, half.y.min(half.z)),
        Some("Wedge") => Shape::Wedge(half),
        Some("CornerWedge") => Shape::CornerWedge(half),
        Some(_) => Shape::Box(half),
        None if reflection.is_a(class, "WedgePart") => Shape::Wedge(half),
        None if reflection.is_a(class, "CornerWedgePart") => Shape::CornerWedge(half),
        None if reflection.is_a(class, "TrussPart") => Shape::Truss(half),
        None => Shape::Box(half),
    }
}

/// What a spatial query reuses on an engine: the last query's filter, and the storage of the parts the last walk gave
/// (world/broadphase.rs holds each world's grid in the engine's state)
#[derive(Default)]
struct QueryCache {
    /// The last query's filter, whose lists the next query reads its params into ([`take_filter`])
    spare: RefCell<Filter>,
    /// The parts the last box walk gave, whose storage the next one fills ([`walk_box`])
    near: RefCell<Vec<(InstanceId, Entry)>>,
    /// Only filled for boundary profiles, reused across growing casts.
    growing: RefCell<Vec<GrowingContact>>,
    /// The parts and cells the last ray walk gave ([`walk_ray`])
    rays: RefCell<RayParts>,
    /// Pre-resolved reflection ids for [`solid`]
    shapes: OnceCell<ShapeNames>,
}

/// A ray walk's parts, each with its entry and the index of the first cell holding it, and the cells it passed
type RayParts = (Vec<(InstanceId, Entry, u32)>, Vec<Passed>);

impl crate::spatial::Extension for QueryCache {}

fn query_cache(engine: &Engine) -> &QueryCache {
    engine.extension_or_insert_with(QueryCache::default)
}

/// A query's filter, read from its params into the spare filter's storage; [`keep_filter`] hands it
/// back for the next query.
fn take_filter(engine: &Engine, world: InstanceId, kind: Params, params: &LuaValue) -> Filter {
    let mut filter = query_cache(engine).spare.take();
    filter.read(engine, world, kind, params);
    filter
}

fn keep_filter(engine: &Engine, filter: Filter) {
    *query_cache(engine).spare.borrow_mut() = filter;
}

/// What a spatial query of the Workspace does first ([`take_in_of`]); its world's index.
#[doc(hidden)]
pub fn take_in(engine: &Engine) -> Option<u32> {
    take_in_of(engine, engine.world().workspace)
}

/// What a spatial query of the WorldRoot `world` does first: the index of its world (the Workspace's, or a WorldModel's own)
/// takes in what came into it since a query of it or the physics step last took that world's in, in the order it came
/// (world/broadphase.rs take_in: GetLargestCutoffDistance and the PlayerMouse, which take nothing in, see it from then), which
/// the query pays for as a client's does (cost.rs QUERY_TAKE_IN and QUERY_TAKEN_PART for each part; moved and removed parts cost
/// it nothing). A client keeps an index for each world, and a WorldModel's query takes in its own world's new parts and leaves
/// the Workspace's waiting (and the other way round: measured, world/region.rs), at the same price. Its world's index, none for a
/// WorldModel outside the DataModel.
#[doc(hidden)]
pub fn take_in_of(engine: &Engine, world: InstanceId) -> Option<u32> {
    super::joints::unread::all_read(engine);
    let (index, waiting, opened) = broadphase::take_in(engine, world);
    if waiting > 0 {
        charge_query(engine, crate::spatial::cost::QUERY_TAKE_IN + waiting as f64 * crate::spatial::cost::QUERY_TAKEN_PART);
    }
    charge_query(engine, opened);
    index
}

/// [`take_in`] for a path search (world/navigation.rs), which a script's call pays for with its own price
#[doc(hidden)]
pub fn take_in_uncharged(engine: &Engine) -> Option<u32> {
    broadphase::take_in(engine, engine.world().workspace).0
}

/// The Workspace's index brought up to the dom's changes (world/broadphase.rs open), the spatial index's wait left as it is: the
/// PlayerMouse's reads and GetLargestCutoffDistance take nothing in (world/mouse.rs, world/camera_moves.rs).
#[doc(hidden)]
pub fn refresh(engine: &Engine) -> Option<u32> {
    broadphase::open(engine, engine.world().workspace).0
}

/// The Workspace's parts but Terrain, a WorldModel's in it included (world/broadphase.rs placed_parts), into `out` in no particular
/// order: what a collision-group change works out the ids of (services/physics.rs).
#[doc(hidden)]
pub fn placed_parts(engine: &Engine, out: &mut Vec<InstanceId>) {
    broadphase::placed_parts(engine, out);
}

/// `world`'s index files the parts that a walk of it has just read where they stand now ([`super::joints::unread::walked_by`]).
fn file_again(engine: &Engine, world: u32) {
    let root = engine.state.borrow().spatial.index(world).root;
    broadphase::open(engine, root);
}

/// The parts that a motor moved and a walk over `lo`..`hi` comes to are read, before a walk that stops where it likes (world/region.rs).
#[doc(hidden)]
pub fn read_near(engine: &Engine, world: u32, lo: Vec3, hi: Vec3, first: u8) {
    if engine.state.borrow().joints.unread.any_late() {
        walk_box(engine, world, lo, hi, first, |_, _| ());
    }
}

/// The parts of `world`'s box walk over `lo`..`hi` (the query's world box, clamped: [`clamped`]) in its order, a cell's `first`
/// list first, to `then` with what the walk did.
#[doc(hidden)]
pub fn walk_box<R>(engine: &Engine, world: u32, lo: Vec3, hi: Vec3, first: u8, then: impl FnOnce(&[(InstanceId, Entry)], Walked) -> R) -> R {
    let cache = query_cache(engine);
    let mut near = cache.near.take();
    near.clear();
    let mut walked = broadphase::walk_box(&mut engine.state.borrow_mut(), world, lo, hi, first, &mut near);
    if super::joints::unread::walked_by(engine, near.iter().map(|&(part, _)| part)) {
        file_again(engine, world);
        near.clear();
        walked = broadphase::walk_box(&mut engine.state.borrow_mut(), world, lo, hi, first, &mut near);
    }
    let result = then(&near, walked);
    near.clear();
    *cache.near.borrow_mut() = near;
    result
}

/// Every part of `world`'s index that is filed or loose, in no particular order, to `then` (a query whose geometry has no box)
fn every_part<R>(engine: &Engine, world: u32, then: impl FnOnce(&[(InstanceId, Entry)]) -> R) -> R {
    let cache = query_cache(engine);
    let mut near = cache.near.take();
    near.clear();
    broadphase::all_parts(&engine.state.borrow(), world, &mut near);
    let result = then(&near);
    near.clear();
    *cache.near.borrow_mut() = near;
    result
}

/// The parts of `world`'s ray walk along the segment from `origin` along `direction` in its order (world/grid.rs walk_ray: level 0
/// first, each level's cells in the order the segment enters them, a cell's anchored parts first), each with the index of the
/// first cell of the walk's cells that holds it, to `then` with those cells.
#[doc(hidden)]
pub fn walk_ray<R>(engine: &Engine, world: u32, origin: Vec3, direction: Vec3, then: impl FnOnce(&[(InstanceId, Entry, u32)], &[Passed]) -> R) -> R {
    let cache = query_cache(engine);
    let (mut near, mut passed) = cache.rays.take();
    near.clear();
    passed.clear();
    broadphase::walk_ray(&mut engine.state.borrow_mut(), world, origin, direction, &mut near, &mut passed);
    if super::joints::unread::walked_by(engine, near.iter().map(|&(part, ..)| part)) {
        file_again(engine, world);
        near.clear();
        passed.clear();
        broadphase::walk_ray(&mut engine.state.borrow_mut(), world, origin, direction, &mut near, &mut passed);
    }
    let result = then(&near, &passed);
    near.clear();
    *cache.rays.borrow_mut() = (near, passed);
    result
}

/// How far about its centre a box query reaches on each axis: a client clamps the query's world box to its centre +- 7,500
/// studs, for its walk and its overlap test alike (measured, Studio 0.747, a playing client and a server: parts 7,500 studs out
/// along a 20,000-stud box found, 7,500.5 not; a 40,000-stud box turned 45 degrees about y finds parts out to 10,606 along its
/// own axis; a radius of 10,000 alike; tools/parity/probes/grid_limits.luau)
pub(crate) const CLAMP: f32 = 7500.0;

/// A Raycast's and FindPartOnRay's reach: a client cuts every ray 15,000 studs from its origin, whatever its length and
/// direction and wherever it starts (measured, Studio 0.747: a face 14,999.9 along a 1,000,000-stud ray hit, one at 15,000 not;
/// the same from 50,000 studs back; tools/parity/probes/grid_limits.luau)
pub(crate) const RAY_CUT: f32 = 15000.0;

/// A query's world box `center` +- `extent`, clamped to its centre +- [`CLAMP`] on each axis, and whether the clamp cut it
#[doc(hidden)]
pub fn clamped(center: Vec3, extent: Vec3) -> (Vec3, Vec3, bool) {
    let reach = extent.min(Vec3::splat(CLAMP));
    (center - reach, center + reach, reach != extent)
}

/// A ray's direction cut to [`RAY_CUT`] (a hair short of it, so a face at the cut is not hit: measured)
fn cut(direction: Vec3) -> Vec3 {
    let length = direction.length();
    if length > RAY_CUT { direction * ((RAY_CUT - 0.002) / length) } else { direction }
}

/// Whether a solid's world box meets the box `lo`..`hi` (touching counts): a clamped query's second test
fn meets(solid: &Solid, lo: Vec3, hi: Vec3) -> bool {
    let (center, reach) = world_reach(solid);
    (center - reach).cmple(hi).all() && (center + reach).cmpge(lo).all()
}

/// Whether the world's index holds what a walk of its world finds (tests; world/broadphase.rs check_world)
#[doc(hidden)]
pub fn index_matches_a_walk(engine: &Engine) -> Result<(), String> {
    broadphase::check_world(engine, engine.world().workspace)
}

/// [`index_matches_a_walk`] for the WorldModel `model`'s own index (tests)
#[doc(hidden)]
pub fn model_index_matches_a_walk(engine: &Engine, model: InstanceId) -> Result<(), String> {
    broadphase::check_world(engine, model)
}

/// How many parts the Workspace's index holds (tests)
#[doc(hidden)]
pub fn index_len(engine: &Engine) -> usize {
    let workspace = engine.world().workspace;
    let world = engine.state.borrow().spatial.world(workspace);
    world.map_or(0, |world| broadphase::held(&engine.state.borrow(), world))
}

/// Whether a ray or a shape cast's path from `origin` along `direction` can meet anything: both finite, and the direction's length
/// too. A playing client's Raycast and FindPartOnRay with a NaN or infinite origin or direction, or a direction whose length
/// overflows a float (1e20 studs), find nothing and test no part (Studio 0.747, client and server: 0.17 us beside 0 or 5,000
/// parts, cheaper than a miss; tools/parity/probes/query_finite.luau); a shape cast with a NaN direction alike.
fn finite_path(origin: Vec3, direction: Vec3) -> bool {
    origin.is_finite() && direction.is_finite() && direction.length().is_finite()
}

/// Whether every number of a frame is finite (its rotation and its position).
fn finite_frame(frame: &Affine3A) -> bool {
    frame.matrix3.x_axis.is_finite() && frame.matrix3.y_axis.is_finite() && frame.matrix3.z_axis.is_finite() && frame.translation.is_finite()
}

/// The largest radius a Spherecast takes, the largest side a Blockcast's or Shapecast's box takes and the longest path a shape cast
/// takes (measured, Studio 0.747, a playing client and a server: 256 and 512 pass, 256.001 and 512.001 raise; 1,024 studs pass,
/// 1,025 raise; a Raycast has no such limit, 1,000,000 studs hit)
const SPHERECAST_RADIUS: f32 = 256.0;
const SHAPECAST_SIDE: f32 = 512.0;
const SHAPECAST_DISTANCE: f32 = 1024.0;

/// A shape cast's direction as a client checks it: an infinite component raises (a NaN passes, and the cast then finds nothing),
/// and so does a path longer than [`SHAPECAST_DISTANCE`] (its length as a float32 written `%f`).
fn shapecast_direction(direction: Vec3) -> Result<(), Flow> {
    if direction.x.is_infinite() || direction.y.is_infinite() || direction.z.is_infinite() {
        return raise("Invalid direction. Must contain finite values.");
    }
    let distance = direction.length();
    if distance > SHAPECAST_DISTANCE {
        return raise(format!("Attempt to shapecast with distance {:.6}. The maximum distance is 1024.", f64::from(distance)));
    }
    Ok(())
}

/// A Blockcast's or Shapecast's box size as a client checks it: every component finite, none past [`SHAPECAST_SIDE`] (the first
/// such, x then y then z, written `%f`); a negative side passes.
fn shapecast_size(size: Vec3) -> Result<(), Flow> {
    if !size.is_finite() {
        return raise("Invalid size. Must contain finite values.");
    }
    match size.to_array().into_iter().find(|side| *side > SHAPECAST_SIDE) {
        Some(side) => raise(format!("Attempt to shapecast with side length {:.6}. The maximum side length is 512.000000.", f64::from(side))),
        None => Ok(()),
    }
}

/// A sphere cast's radius as a client checks it, RaycastParams.Margin in it: "the expanded shape is what the maximum-size limit is
/// checked against".
fn spherecast_radius(radius: f32) -> Result<(), Flow> {
    if radius > SPHERECAST_RADIUS {
        return raise(format!("Attempt to spherecast with radius {:.6}. The maximum radius is 256.000000.", f64::from(radius)));
    }
    Ok(())
}

/// A cast box's size with RaycastParams.Margin on every side.
fn grown(size: Vec3, margin: f32) -> Vec3 {
    if margin > 0.0 { size + Vec3::splat(2.0 * margin) } else { size }
}

/// A shape cast's frame as a client checks it, after its size and direction: every number finite.
fn shapecast_frame(frame: &Affine3A) -> Result<(), Flow> {
    if finite_frame(frame) { Ok(()) } else { raise("Invalid CFrame. Must contain finite values.") }
}

/// A GetPartBoundsInBox size as a client reads it: a NaN or negative side is 0 (measured: a box of size (NaN, 1, 1) or (-inf, 1, 1)
/// at a part's centre finds it and one beside it nothing, as a box of no width does; (-4, 1, 1) beside a face finds nothing where
/// (4, 1, 1) finds the part), and an infinite side reaches without end, held as [`UNBOUNDED`].
fn box_size(size: Vec3) -> Vec3 {
    Vec3::from_array(size.to_array().map(|side| if side > 0.0 { side.min(UNBOUNDED) } else { 0.0 }))
}

/// How far an infinite side of a GetPartBoundsInBox reaches: finite, so that a box's tests multiply it by an axis's zero
/// component to 0 (infinity's product is NaN)
const UNBOUNDED: f32 = 1e30;

/// The world box around an oriented box (its frame's axes as given, made unit, `size` its size): `|R| * size / 2`, which also
/// bounds a skewed frame's box; None when it is not finite.
fn box_extent(frame: &Affine3A, size: Vec3) -> Option<Vec3> {
    let unit = unit_frame(frame);
    let half = (size * 0.5).abs();
    let m = unit.matrix3;
    let extent = Vec3::from(m.x_axis).abs() * half.x + Vec3::from(m.y_axis).abs() * half.y + Vec3::from(m.z_axis).abs() * half.z;
    extent.is_finite().then_some(extent)
}

/// A solid's centre and the half size of its world-aligned box: its collision box turned into the world, `|R| * half` (float32).
#[doc(hidden)]
pub fn world_reach(solid: &Solid) -> (Vec3, Vec3) {
    let m = solid.frame.matrix3;
    let half = solid.half_extents();
    let reach = Vec3::new(
        m.x_axis.x.abs() * half.x + m.y_axis.x.abs() * half.y + m.z_axis.x.abs() * half.z,
        m.x_axis.y.abs() * half.x + m.y_axis.y.abs() * half.y + m.z_axis.y.abs() * half.z,
        m.x_axis.z.abs() * half.x + m.y_axis.z.abs() * half.y + m.z_axis.z.abs() * half.z,
    );
    (frame::translation(&solid.frame), reach)
}

/// In both 0.747 query-cross takes, a 128-stud tetrahedron was found at x=90 and missed
/// at x=-40 by both bounds queries. A same-size ApplyMesh moved an offset cube across x=0.
fn mesh_bounds(state: &State, solid: &Solid) -> Option<Solid> {
    let Shape::Box(half) = solid.shape else { return None };
    let (offset, size) = crate::spatial::meshes_collision::query_bounds(state, solid.part, half * 2.0)?;
    let mut bounds = *solid;
    bounds.frame.translation = solid.frame.transform_point3(offset).into();
    bounds.shape = Shape::Box(size * 0.5);
    Some(bounds)
}

pub(crate) fn mesh_reach(state: &State, solid: &Solid) -> Option<(Vec3, Vec3)> {
    let bounds = mesh_bounds(state, solid)?;
    Some((frame::translation(&bounds.frame), box_extent(&bounds.frame, bounds.half_extents() * 2.0)?))
}

#[doc(hidden)]
pub fn touch_reach(state: &State, solid: &Solid) -> (Vec3, Vec3) {
    mesh_reach(state, solid).unwrap_or_else(|| world_reach(solid))
}

/// Where a ray from `origin` along `direction` (its length the reach) first enters `solid`, or a sphere of radius `grow` swept along
/// it first touches it: (fraction of the direction, local normal), or None (a ray starting inside or on its surface does not hit,
/// nor one only reaching it at its end). A swept sphere meets a box, a truss or a wedge by a client's own cast (convex_cast.rs), a
/// ball or cylinder grown by its radius.
#[doc(hidden)]
#[inline]
pub fn ray_solid(solid: &Solid, origin: Vec3, direction: Vec3, grow: f32) -> Option<(f32, Vec3)> {
    // a ray passing beyond the solid's bounding sphere misses it, found before the frame's inverse (most of a map's solids)
    let center = frame::translation(&solid.frame);
    let reach = solid.half_extents().length() + grow;
    let length_squared = direction.length_squared();
    let along = if length_squared > 0.0 { ((center - origin).dot(direction) / length_squared).clamp(0.0, 1.0) } else { 0.0 };
    if (origin + direction * along - center).length_squared() > reach * reach {
        return None;
    }
    let inverse = solid.frame.inverse();
    if grow > 0.0 && let Some(corners) = solid.corners() {
        let touch = Caster::ball(origin, grow).meets(&solid.frame, &corners, &Path::of(direction))?;
        return Some((touch.time, inverse.transform_vector3(touch.normal)));
    }
    let o = inverse.transform_point3(origin);
    let d = inverse.transform_vector3(direction);
    match solid.shape {
        Shape::Box(half) => ray_box(o, d, half),
        Shape::Truss(half) => ray_truss(o, d, half),
        Shape::Ball(radius) => ray_sphere(o, d, radius + grow),
        Shape::Cylinder(half_length, radius) => ray_cylinder(o, d, half_length + grow, radius + grow),
        Shape::Wedge(_) | Shape::CornerWedge(_) => solid.hull()?.ray(o, d),
    }
}

/// Where a ray from `origin` along `direction` meets `solid` ([`ray_solid`]), with the Position a client writes for a box
pub(crate) fn ray_surface(solid: &Solid, origin: Vec3, direction: Vec3) -> Option<RaySurface> {
    let (time, local_normal) = ray_solid(solid, origin, direction, 0.0)?;
    let position = match solid.shape {
        Shape::Box(half) => Some(box_entry(&solid.frame, half, origin, direction, local_normal)),
        _ => None,
    };
    Some(RaySurface { time, local_normal, position })
}

/// The point of a box's side (its normal `side`, in the box's frame) a ray from `origin` along `direction` enters it by, as a client
/// writes it: in float32 in the box's frame, as far along the ray's unit direction as the side is, times 1 / that direction's
/// part across it (measured, Studio 0.751, client and server: 280 of 280 rays at boxes straight up, two takes; a turned box's
/// frame inferred from the balls cast at one, whose way is turned so: convex_cast.rs).
pub(crate) fn box_entry(frame: &Affine3A, half: Vec3, origin: Vec3, direction: Vec3, side: Vec3) -> Vec3 {
    let (axes, centre) = (convex_cast::axes(frame), frame::translation(frame));
    let (from, way) = (convex_cast::into(&axes, origin - centre), convex_cast::into(&axes, direction.normalize_or_zero()));
    let axis = side.abs().max_position();
    let along = (side[axis] * half[axis] - from[axis]) * (1.0 / way[axis]);
    centre + convex_cast::out_of(&axes, from + way * along)
}

/// Slab test against a box centred at the origin; the entry must be past the start and short of the end: a ray starting on a face
/// does not hit it, nor does one whose end is on it (measured, Studio 0.747, client and server: tools/parity/probes/query_edges.luau).
/// A ray along a face's plane or an edge hits the face it reaches.
pub fn ray_box(o: Vec3, d: Vec3, half: Vec3) -> Option<(f32, Vec3)> {
    let (mut enter, mut exit) = (f32::NEG_INFINITY, f32::INFINITY);
    let mut normal = Vec3::ZERO;
    for axis in 0..3 {
        let (origin, direction, extent) = (o[axis], d[axis], half[axis]);
        if direction.abs() < 1e-12 {
            if origin.abs() > extent {
                return None;
            }
            continue;
        }
        let (mut near, mut far) = ((-extent - origin) / direction, (extent - origin) / direction);
        let mut sign = -1.0;
        if near > far {
            std::mem::swap(&mut near, &mut far);
            sign = 1.0;
        }
        if near > enter {
            enter = near;
            normal = Vec3::ZERO;
            normal[axis] = sign;
        }
        exit = exit.min(far);
        if enter > exit {
            return None;
        }
    }
    (enter > 0.0 && enter < 1.0 && enter <= exit).then_some((enter, normal))
}

/// A ray against a TrussPart (its box centred at the origin, half extents `half`): a client's ray meets a truss as its box, but one
/// entering it exactly through an edge or a corner is given the ray's own direction reversed as its normal, and one only touching
/// an edge misses (measured, Studio 0.747, client and server, tools/parity/probes/query_wedges.luau: a ray down and along +Z onto a
/// truss's top front edge reads Normal (0, 0.70711, -0.70711), one along (-25, -20, 25) onto a side edge (0.615, 0.492, -0.615),
/// rays grazing its bottom front and top back edges nil).
pub fn ray_truss(o: Vec3, d: Vec3, half: Vec3) -> Option<(f32, Vec3)> {
    let (mut enter, mut exit) = (f32::NEG_INFINITY, f32::INFINITY);
    let (mut normal, mut tied) = (Vec3::ZERO, false);
    for axis in 0..3 {
        let (origin, direction, extent) = (o[axis], d[axis], half[axis]);
        if direction.abs() < 1e-12 {
            if origin.abs() > extent {
                return None;
            }
            continue;
        }
        let (mut near, mut far) = ((-extent - origin) / direction, (extent - origin) / direction);
        let mut sign = -1.0;
        if near > far {
            std::mem::swap(&mut near, &mut far);
            sign = 1.0;
        }
        if near > enter {
            tied = enter.is_finite() && near - enter <= 1e-6 * near.abs().max(1.0);
            enter = near;
            normal = Vec3::ZERO;
            normal[axis] = sign;
        } else if enter - near <= 1e-6 * near.abs().max(1.0) {
            tied = true;
        }
        exit = exit.min(far);
    }
    if !(enter > 0.0 && enter < 1.0 && enter < exit) {
        return None;
    }
    Some((enter, if tied { -d.normalize_or(Vec3::Y) } else { normal }))
}

/// Whether a cast's entry fraction `t` hits: past the start and short of the end (a cast touching a part only at its start or only
/// at its end does not hit it: measured)
fn within<T: PartialOrd + From<u8>>(t: T) -> bool {
    t > T::from(0) && t < T::from(1)
}

pub fn ray_sphere(o: Vec3, d: Vec3, radius: f32) -> Option<(f32, Vec3)> {
    let a = d.length_squared();
    if a < 1e-24 {
        return None;
    }
    let b = o.dot(d);
    let c = o.length_squared() - radius * radius;
    if c < 0.0 {
        return None;
    }
    let discriminant = b * b - a * c;
    if discriminant < 0.0 {
        return None;
    }
    let t = (-b - discriminant.sqrt()) / a;
    within(t).then(|| (t, (o + d * t).normalize_or(Vec3::Y)))
}

/// A cylinder along X centred at the origin: its side or a cap.
pub fn ray_cylinder(o: Vec3, d: Vec3, half_length: f32, radius: f32) -> Option<(f32, Vec3)> {
    let inside = o.x.abs() <= half_length && o.y * o.y + o.z * o.z <= radius * radius;
    if inside {
        return None;
    }
    let mut best: Option<(f32, Vec3)> = None;
    let mut consider = |t: f32, normal: Vec3| {
        if within(t) && best.is_none_or(|(b, _)| t < b) {
            best = Some((t, normal));
        }
    };
    // side
    let a = d.y * d.y + d.z * d.z;
    if a > 1e-24 {
        let b = o.y * d.y + o.z * d.z;
        let c = o.y * o.y + o.z * o.z - radius * radius;
        let discriminant = b * b - a * c;
        if discriminant >= 0.0 {
            let t = (-b - discriminant.sqrt()) / a;
            let p = o + d * t;
            if p.x.abs() <= half_length {
                consider(t, Vec3::new(0.0, p.y, p.z).normalize_or(Vec3::Y));
            }
        }
    }
    // caps
    if d.x.abs() > 1e-12 {
        for sign in [-1.0f32, 1.0] {
            let t = (sign * half_length - o.x) / d.x;
            let p = o + d * t;
            if p.y * p.y + p.z * p.z <= radius * radius && o.x * sign > half_length {
                consider(t, Vec3::new(sign, 0.0, 0.0));
            }
        }
    }
    best
}

/// The closest hit of a ray among the parts of `near` that `sees` lets through: the parts it enters in the order its walk of the
/// grid gave them, the nearest kept, the first of equals (a client's cast takes the first of exact ties in its walk: measured,
/// tools/parity/probes/grid_order.luau "ties"). With the hit, its share of the way in studs, by which hits are told apart and
/// paid for: the Distance itself is read off the hit's float Position, as a client reads it (measured of boxes, wedges and
/// meshes, inferred of the others: 10.79999 for a wedge hit at z 296.79999 from 286).
fn cast_ray<'a>(
    near: impl IntoIterator<Item = (InstanceId, &'a Entry)>, sees: impl Fn(InstanceId, &Entry) -> bool,
    origin: Vec3, direction: Vec3, intersect: impl Fn(&Solid) -> Option<RaySurface>,
) -> Option<(Hit, f32)> {
    let mut best: Option<(Hit, f32)> = None;
    for (part, entry) in near {
        let Some(RaySurface { time, local_normal, position }) = intersect(&entry.solid) else { continue };
        let along = direction.length() * time;
        if best.is_some_and(|(_, nearest)| nearest <= along) || !sees(part, entry) {
            continue;
        }
        let normal = entry.solid.frame.transform_vector3(local_normal).normalize_or(Vec3::Y);
        let position = position.unwrap_or(origin + direction * time);
        best = Some((Hit { part, position, normal, distance: origin.distance(position), material: None }, along));
    }
    best
}

/// The hit of a ball, a box or a wedge cast along `direction` among the parts of `near` that `sees` lets through, `except` aside:
/// the parts in the order its walk of the grid gave them, each cast at along a path as long as the Distance of the hit before it,
/// so a part counts only where it stops the cast earlier still. Measured (tools/parity/probes/cast_shapes.luau "tie", Studio
/// 0.751): of two parts with the same top the second is hit now and then, with the Distance that casting along the first one's
/// gives (8.99999905 where the first alone reads 9). A ball meets a ball and a cylinder by [`ray_solid`], along the whole path
/// (inferred); a box and a wedge meet them as their boxes.
fn cast_shapes(near: &[(InstanceId, Entry)], sees: impl Fn(InstanceId, &Entry) -> bool, caster: &Caster, direction: Vec3, except: Option<InstanceId>) -> Option<Hit> {
    let (mut best, mut path): (Option<Hit>, Path) = (None, Path::of(direction));
    for (part, entry) in near {
        let solid = &entry.solid;
        if except == Some(*part) || caster.clears(frame::translation(&solid.frame), solid.half_extents().length(), &path) {
            continue;
        }
        let touch = match caster.as_ball().filter(|_| solid.corners().is_none()) {
            Some((centre, radius)) => {
                let Some((time, local)) = ray_solid(solid, centre, direction, radius) else { continue };
                let distance = direction.length() * time;
                if best.is_some_and(|hit| hit.distance <= distance) {
                    continue;
                }
                let normal = solid.frame.transform_vector3(local).normalize_or(Vec3::Y);
                Touch { time, distance, normal, position: centre + direction * time - normal * radius }
            }
            None => {
                let Some(touch) = caster.meets(&solid.frame, &solid.cast_corners(), &path) else { continue };
                touch
            }
        };
        if sees(*part, entry) {
            best = Some(Hit { part: *part, position: touch.position, normal: touch.normal, distance: touch.distance, material: None });
            path.length = touch.distance;
        }
    }
    best
}

/// The axes and half extents of an oriented box.
#[doc(hidden)]
pub struct Oriented {
    #[doc(hidden)]
    pub center: Vec3,
    axes: [Vec3; 3],
    half: Vec3,
}

impl Oriented {
    #[doc(hidden)]
    #[inline]
    pub fn of(frame: &Affine3A, half: Vec3) -> Self {
        Oriented {
            center: frame::translation(frame),
            axes: [Vec3::from(frame.matrix3.x_axis), Vec3::from(frame.matrix3.y_axis), Vec3::from(frame.matrix3.z_axis)],
            half,
        }
    }

    #[doc(hidden)]
    #[inline]
    pub fn radius(&self, axis: Vec3) -> f32 {
        (0..3).map(|i| self.axes[i].dot(axis).abs() * self.half[i]).sum()
    }
}

/// The separating axes of two boxes (their own and the cross products).
#[doc(hidden)]
#[inline]
pub fn sat_axes(a: &Oriented, b: &Oriented) -> Vec<Vec3> {
    let mut axes = Vec::with_capacity(15);
    axes.extend_from_slice(&a.axes);
    axes.extend_from_slice(&b.axes);
    for x in &a.axes {
        for y in &b.axes {
            let cross = x.cross(*y);
            if cross.length_squared() > 1e-10 {
                axes.push(cross.normalize());
            }
        }
    }
    axes
}

/// Whether two oriented boxes overlap (touching counts).
fn boxes_overlap(a: &Oriented, b: &Oriented) -> bool {
    let offset = b.center - a.center;
    sat_axes(a, b).into_iter().all(|axis| offset.dot(axis).abs() <= a.radius(axis) + b.radius(axis))
}

/// A Blockcast's (or a block Shapecast's) box as a client sweeps it: a negative side makes it flat at its centre plus that side's
/// half, along that side's axis (measured, Studio 0.747, client and server: query_edges.luau, 14 casts with negative sides: a
/// (-1, 1, 1) box cast sideways meets a wall 0.5 later than a 1-stud one, a (1, -2, 1) box passing a wall's top edge sideways
/// misses it from 1 stud below its centre, and one cast down with (1, -2, 1) still meets it as a 2-stud box would).
fn block(frame: &Affine3A, size: Vec3) -> Caster {
    let mut unit = unit_frame(frame);
    for (i, axis) in [unit.matrix3.x_axis, unit.matrix3.y_axis, unit.matrix3.z_axis].into_iter().enumerate() {
        if size[i] < 0.0 {
            unit.translation += axis * (size[i] * 0.5);
        }
    }
    Caster::shape(&unit, &Corners::of_box(size.max(Vec3::ZERO) * 0.5))
}

/// Where a box (`moving` at its contact, `signed` its half extents as given) touches the rectangular face of `other` across
/// `normal` when a cast meets a mesh's flat face ([`box_hit_position`]): along each of that face's axes at the point that
/// divides the two centres as the boxes' half extents do (`a + ha (b - a) / (ha + hb)`), at the face's edge when both boxes' far
/// edges coincide there, and at the box's centre plus its negative half where a side is negative. For two parts this is what a
/// client's cast (convex_cast.rs) gives when the box is aligned with the face (query_edges.luau, Studio 0.747). None when the normal
/// is no face axis of `other`.
fn box_contact(moving: &Oriented, signed: Vec3, normal: Vec3, other: &Oriented) -> Option<Vec3> {
    let face = (0..3).find(|&k| other.axes[k].dot(normal).abs() > 1.0 - 1e-5)?;
    let offset = moving.center - other.center;
    let mut position = other.center;
    for (j, axis) in other.axes.iter().enumerate() {
        let a = offset.dot(*axis);
        let hb = other.half[j];
        let along = if j == face {
            hb.copysign(axis.dot(normal))
        } else {
            let (mut ha, mut negative, mut inverted) = (0.0f32, 0.0f32, false);
            for (i, own) in moving.axes.iter().enumerate() {
                // (a negative side of an axis lying in the face puts the point at the box's centre plus that side, along the axis:
                // measured, turned boxes too; one across the face, tilted onto an edge, counts as its size)
                if signed[i] < 0.0 && own.dot(normal).abs() < 1e-5 && own.dot(*axis).abs() > 1e-5 {
                    negative += own.dot(*axis) * signed[i];
                    inverted = true;
                } else {
                    ha += own.dot(*axis).abs() * signed[i].abs();
                }
            }
            if inverted {
                a + negative
            } else if a + ha == hb {
                hb
            } else if ha + hb > 0.0 {
                a - ha * a / (ha + hb)
            } else {
                a
            }
        };
        position += *axis * along;
    }
    Some(position)
}

/// The same pair of rectangular faces gives the same contact position for a part or a mesh.
pub(crate) fn box_hit_position(moving: &Affine3A, signed: Vec3, normal: Vec3, target: &Affine3A, half: Vec3) -> Option<Vec3> {
    box_contact(&Oriented::of(moving, signed.abs()), signed, normal, &Oriented::of(target, half))
}

/// The closest part of `near` that `sees` lets through a flat level outline `moving` swept along `direction` touches: each part's
/// convex shape ([`Solid::polytope`]: a box for anything but a wedge) met by separating axes, the nearest kept, the first of equals.
fn cast_outline(near: &[(InstanceId, Entry)], sees: impl Fn(InstanceId, &Entry) -> bool, moving: &convex::Polytope, direction: Vec3) -> Option<Hit> {
    let mut best: Option<Hit> = None;
    let way = direction.as_dvec3();
    for (part, entry) in near {
        let other = entry.solid.polytope();
        let Some((t, normal)) = convex::sweep(moving, direction, &other) else { continue };
        let distance = (way.length() * t) as f32;
        if best.is_some_and(|hit| hit.distance <= distance) || !sees(*part, entry) {
            continue;
        }
        let position = convex::contact(&moving.moved(way * t), normal, &other);
        best = Some(Hit { part: *part, position, normal: normal.as_vec3(), distance, material: None });
    }
    best
}

/// A cast shape that RaycastParams.SizeGradient may scale on the way: "SizeGradient scales the shape's own size, not Margin", but for
/// a sphere, "radius and margin are one and the same", "so both scale together".
enum Growing {
    Sphere(Vec3, f32),
    /// The shape with its margin, and without
    Shape(Box<[convex::Polytope; 2]>),
}

impl Growing {
    /// Its centre at the start, and how far it reaches from there along each axis at its largest
    fn reach(&self, gradient: f32) -> (Vec3, Vec3) {
        match self {
            Growing::Sphere(center, radius) => (*center, Vec3::splat(radius * (1.0 + gradient).max(1.0))),
            Growing::Shape(shapes) => {
                let [shape, own] = &**shapes;
                // (as it starts and as it ends: it lies between the two on the way)
                let ends = [*shape, shape.grown(own, f64::from(gradient), glam::DVec3::ZERO)];
                let reach = |axis: glam::DVec3| {
                    let at = shape.center.dot(axis);
                    ends.iter().map(|end| { let (lo, hi) = end.interval(axis); (hi - at).max(at - lo) }).fold(0.0, f64::max) as f32
                };
                (shape.center.as_vec3(), Vec3::new(reach(glam::DVec3::X), reach(glam::DVec3::Y), reach(glam::DVec3::Z)))
            }
        }
    }
}

/// How far `point` is from `solid`, at most 0 inside.
fn solid_gap(solid: &Solid, point: Vec3) -> f32 {
    let local = solid.frame.inverse().transform_point3(point);
    let box_gap = |p: Vec3, half: Vec3| { let past = p.abs() - half; past.max(Vec3::ZERO).length() + past.max_element().min(0.0) };
    match solid.shape {
        Shape::Ball(radius) => local.length() - radius,
        Shape::Cylinder(half_length, radius) => box_gap(Vec3::new(local.x, Vec3::new(0.0, local.y, local.z).length(), 0.0), Vec3::new(half_length, radius, 1.0)),
        Shape::Box(half) | Shape::Truss(half) => box_gap(local, half),
        Shape::Wedge(_) | Shape::CornerWedge(_) => solid.hull().map_or(f32::INFINITY, |hull| hull.signed_distance(local)),
    }
}

/// When a sphere whose radius goes from `radius` to `radius * (1 + gradient)` first meets `solid`, and the normal there. Its gap to
/// a convex solid is a convex function of the way travelled, so steps along a slope measured backwards never pass the first
/// contact.
fn sweep_growing_sphere(solid: &Solid, center: Vec3, radius: f32, gradient: f32, direction: Vec3) -> Option<(f32, Vec3)> {
    const BACK: f32 = 1e-3;
    let gap = |t: f32| solid_gap(solid, center + direction * t) - radius * (1.0 + gradient * t);
    let mut t = 0.0;
    if gap(t) <= 0.0 { return None; }
    for _ in 0..64 {
        let left = gap(t);
        if left <= 1e-4 {
            let at = center + direction * t;
            let slope = |axis: Vec3| solid_gap(solid, at + axis * 0.01) - solid_gap(solid, at - axis * 0.01);
            let normal = Vec3::new(slope(Vec3::X), slope(Vec3::Y), slope(Vec3::Z)).try_normalize()?;
            return (t > 0.0 && t < 1.0).then_some((t, normal));
        }
        let slope = (left - gap(t - BACK)) / BACK;
        if slope >= 0.0 { return None; }
        t -= left / slope;
        if t >= 1.0 { return None; }
    }
    None
}

/// A scaled Blockcast's preliminary path test takes the larger signed size on each axis. A negative side therefore
/// contributes its smaller absolute extent, even though its offset moves in the actual cast. A client's cutoff is the
/// part's filed box expanded by 2% (Studio 0.751, automation/client/extent_cutoff/20261229T160118).
fn within_block_path(solid: &Solid, origin: Vec3, direction: Vec3, extent: Vec3) -> bool {
    let Some((lo, hi)) = grid::filed_box(&solid.frame, solid.half_extents() * 2.0) else { return true };
    let half = (hi - lo) * 0.51 + extent;
    let from = origin - frame::translation(&solid.frame);
    from.abs().cmple(half).all() || ray_box(from, direction, half).is_some()
}

/// One geometric intersection. A prior hit can short-circuit the visibility test, even on a tie.
struct GrowingContact {
    index: usize,
    distance: f32,
    visible: Option<bool>,
}

/// Count geometry up to the final winner, independent of traversal order. Count the original filter
/// calls separately, including ones made before a nearer hit was found. No second sweep.
fn profile_growing(state: &State, filter: &Filter, near: &[(InstanceId, Entry)], contacts: &[GrowingContact], ground: Option<Ground>, hit: Option<Hit>) {
    let before = |distance| hit.is_none_or(|winner| distance <= winner.distance);
    let mut met = 0u64;
    let mut tied = 0u64;
    let mut rejected = 0u64;
    let mut checks = 0u64;
    let mut list_checks = 0u64;
    let mut probes = 0u64;
    for contact in contacts {
        let (part, entry) = &near[contact.index];
        if contact.visible.is_some() {
            checks += 1;
            list_checks += u64::from(filter.flags_pass(entry) && filter.groups_pass(state, *part));
        }
        if !before(contact.distance) { continue; }
        met += 1;
        // A skipped tie can be excluded. Only the profiler needs its admission decision.
        let visible = contact.visible.unwrap_or_else(|| {
            probes += 1;
            filter.sees(state, *part, entry)
        });
        if !visible {
            rejected += 1;
        } else if hit.is_some_and(|winner| winner.part != *part && winner.distance == contact.distance) {
            tied += 1;
        }
    }
    if let Some(ground) = ground {
        checks += 1;
        list_checks += u64::from(filter.groups_pass(state, ground.hit.part));
        if before(ground.hit.distance) {
            met += 1;
            rejected += u64::from(!ground.admitted);
            tied += u64::from(ground.admitted && hit.is_some_and(|winner| winner.part != ground.hit.part && winner.distance == ground.hit.distance));
        }
    }
    crate::spatial::boundary::diagnostic_counts([
        ("growing_casts", 1),
        ("growing_hits", u64::from(hit.is_some())),
        ("growing_intersections", met),
        ("growing_ties", tied),
        ("growing_rejected", rejected),
        ("growing_filter_checks", checks),
        ("growing_list_checks", list_checks),
        ("growing_profile_probes", probes),
    ]);
}

/// The closest hit of a shape that grows or shrinks on the way; a MeshPart or union is its bounding box.
/// The clock still prices just the final hit as one block contact.
fn cast_growing(engine: &Engine, world: InstanceId, filter: &Filter, moving: &Growing, direction: Vec3, except: Option<InstanceId>, block: Option<(&Affine3A, Vec3)>) -> Option<Hit> {
    let index = take_in_of(engine, world)?;
    let ground = shape_on_terrain(engine, world, filter, moving, direction);
    let gradient = filter.gradient;
    let (center, extent) = moving.reach(gradient);
    let block = block.filter(|_| filter.margin == 0.0).map(|(frame, size)| {
        let bounds = if size.min_element() < 0.0 {
            box_extent(frame, size.max(size * (1.0 + gradient))).map(|half| (frame::translation(frame), half))
        } else {
            None
        };
        (Caster::growing_block(&unit_frame(frame), size), Path::of(direction), bounds)
    });
    let hit = walk_box(engine, index, center.min(center + direction) - extent, center.max(center + direction) + extent, grid::ANCHORED, |near, _| {
        let state = engine.state.borrow();
        let mut best: Option<Hit> = None;
        let mut contacts = (crate::spatial::boundary::active() && !state.sched.is_muted()).then(|| query_cache(engine).growing.borrow_mut());
        for (index, (part, entry)) in near.iter().enumerate() {
            if except == Some(*part) { continue; }
            let found = match (moving, &block) {
                (_, Some((caster, path, bounds))) => {
                    let solid = &entry.solid;
                    if bounds.is_some_and(|(origin, half)| !within_block_path(solid, origin, direction, half)) { continue; }
                    caster.meets_scaled(&solid.frame, &solid.cast_corners(), path, gradient).map(|touch| (touch.time, touch.normal, touch.position))
                }
                (Growing::Sphere(center, radius), None) => sweep_growing_sphere(&entry.solid, *center, *radius, gradient, direction)
                    .map(|(t, normal)| (t, normal, *center + direction * t - normal * (radius * (1.0 + gradient * t)))),
                (Growing::Shape(shapes), None) => {
                    let [shape, own] = &**shapes;
                    let other = entry.solid.polytope();
                    convex::sweep_growing(shape, own, f64::from(gradient), direction, &other).map(|(t, normal)| {
                        let at = shape.grown(own, f64::from(gradient) * t, direction.as_dvec3() * t);
                        (t as f32, normal.as_vec3(), convex::contact(&at, normal, &other))
                    })
                }
            };
            let Some((t, normal, position)) = found else { continue };
            let distance = direction.length() * t;
            let skipped = best.is_some_and(|hit| hit.distance <= distance);
            let visible = (!skipped).then(|| filter.sees(&state, *part, entry));
            if let Some(contacts) = &mut contacts {
                contacts.push(GrowingContact { index, distance, visible });
            }
            if visible != Some(true) { continue; }
            best = Some(Hit { part: *part, position, normal, distance, material: None });
        }
        let hit = nearer(best, ground);
        if let Some(mut contacts) = contacts {
            profile_growing(&state, filter, near, &contacts, ground, hit);
            contacts.clear();
        }
        hit
    });
    charge_cast(engine, (usize::from(hit.is_some()), usize::from(hit.is_some())), crate::spatial::cost::BLOCK_MET, crate::spatial::cost::BLOCK_CROSSED, 0);
    hit
}

fn unit_frame(frame: &Affine3A) -> Affine3A {
    let m: Mat3 = frame.matrix3.into();
    Affine3A::from_mat3_translation(Mat3::from_cols(m.x_axis.normalize_or(Vec3::X), m.y_axis.normalize_or(Vec3::Y), m.z_axis.normalize_or(Vec3::Z)), frame::translation(frame))
}

/// Whether `solid` overlaps the box (`frame`, `size`) by more than `by` studs: a ball's sphere by its distance past the box,
/// anything else by the least overlap along the separating axes of its convex shape ([`Solid::polytope`]) and the box. A touching
/// solid (overlap 0) never counts.
pub fn overlaps_box_by(solid: &Solid, frame: &Affine3A, size: Vec3, by: f32) -> bool {
    let unit = unit_frame(frame);
    let half = size * 0.5;
    match solid.shape {
        Shape::Ball(radius) => {
            let local = unit.inverse().transform_point3(frame::translation(&solid.frame));
            let closest = local.clamp(-half, half);
            local == closest || (local - closest).length() < radius - by
        }
        _ => convex::depth(&solid.polytope(), &convex::Polytope::of_box(&unit, half)) > by,
    }
}

/// Whether `solid`'s bounding box overlaps the box (`frame`, `size`).
pub fn overlaps_box(solid: &Solid, frame: &Affine3A, size: Vec3) -> bool {
    boxes_overlap(&Oriented::of(&solid.frame, solid.half_extents()), &Oriented::of(&unit_frame(frame), size * 0.5))
}

/// A solid as GetPartBoundsInBox and GetPartBoundsInRadius see it: "parts whose bounding boxes overlap", a ball's too ("this may be
/// important when considering cylinders, spheres, unions, and MeshParts which have non-block shapes": Roblox's reference)
fn bounding_box(solid: &Solid) -> Solid {
    Solid { shape: Shape::Box(solid.half_extents()), ..*solid }
}

/// Whether `solid`'s bounding box overlaps the sphere (`center`, `radius`).
#[doc(hidden)]
#[inline]
pub fn bounds_overlap_sphere(solid: &Solid, center: Vec3, radius: f32) -> bool {
    let local = solid.frame.inverse().transform_point3(center);
    let half = solid.half_extents();
    (local - local.clamp(-half, half)).length() <= radius
}

/// GetTouchingParts on two anchored 2-stud blocks or a block and a ball (release_checks,
/// Studio 0.751 server) missed at 0.000199914 studs and hit at 0.000200033.
/// Two balls compare centre distance with the reduced sum of radii, as in overlaps_by.
#[doc(hidden)]
pub const QUERY_OVERLAP: f32 = 2e-4;

/// How deep a part must overlap GetPartsInPart's for it to be listed, whatever the two shapes (Studio 0.751, a server and a client:
/// blocks, cylinders, balls, wedges and corner wedges of four sizes, turned six ways, tools/parity/probes/query_part_overlap.luau)
const PART_OVERLAP: f32 = 2e-4;

/// Whether `solid` overlaps the part `query` by more than [`PART_OVERLAP`], each as its own shape
pub fn overlaps_part(solid: &Solid, query: &Solid) -> bool {
    overlaps_by(solid, query, PART_OVERLAP)
}

/// Whether two parts overlap by more than `by` studs, each as its own shape
#[doc(hidden)]
pub fn overlaps_by(solid: &Solid, query: &Solid, by: f32) -> bool {
    let centre = |s: &Solid| frame::translation(&s.frame);
    match (&solid.shape, &query.shape) {
        (&Shape::Cylinder(..), _) | (_, &Shape::Cylinder(..)) => {
            let (a, b) = (solid.polytope(), query.polytope());
            round::overlap(&rounded(solid, &a), &rounded(query, &b), by.into())
        }
        (&Shape::Ball(a), &Shape::Ball(b)) => (centre(solid) - centre(query)).length() < a + b - by,
        (_, &Shape::Ball(radius)) => part_gap(solid, centre(query)) < radius - by,
        (&Shape::Ball(radius), _) => part_gap(query, centre(solid)) < radius - by,
        _ => convex::depth(&solid.polytope(), &query.polytope()) > by,
    }
}

/// `solid` for [`round::overlap`]; `flat` is its polytope
fn rounded<'a>(solid: &Solid, flat: &'a convex::Polytope) -> Rounded<'a> {
    match solid.shape {
        Shape::Cylinder(half_length, radius) => Rounded::cylinder(flat.center, flat.axes[0], half_length.into(), radius.into()),
        Shape::Ball(radius) => Rounded::Ball { center: flat.center, margin: radius.into() },
        _ => Rounded::Flat(flat),
    }
}

/// Whether a part of `world` that a part of the collision group `group` collides with, none of `without`'s own, is near `solid` (its
/// world box's walk) and passes `keep`
#[doc(hidden)]
pub fn any_collidable(engine: &Engine, world: InstanceId, without: &[InstanceId], group: &[u8], solid: &Solid, keep: impl Fn(&Solid) -> bool) -> bool {
    let (center, reach) = world_reach(solid);
    let mut filter = Filter { exclude_instances: Listed { given: true, ids: without.to_vec() }, ..Filter::default() };
    filter.collide_as(engine, world, group);
    !overlapping(engine, world, filter, center, Some(reach), OverlapTest::Geometry, |_, other| keep(other)).is_empty()
}

/// How far `point` is from `solid` as GetPartsInPart meets it: a wedge's or a corner wedge's hull (negative inside), else its box
/// (zero inside)
fn part_gap(solid: &Solid, point: Vec3) -> f32 {
    let local = solid.frame.inverse().transform_point3(point);
    match solid.hull() {
        Some(hull) => hull.signed_distance(local),
        None => {
            let half = solid.half_extents();
            (local - local.clamp(-half, half)).length()
        }
    }
}

// Script bindings

// (a query that raises costs what a client spends on the error where r-engine raises it: lua/cfunction.rs charge_raised)
fn method(f: impl Fn(&Lua, &Rc<Engine>, InstanceId, &Args) -> Result<LuaMultiValue, Flow> + 'static) -> MethodFn {
    Rc::new(f)
}

/// The fields of a RaycastParams / OverlapParams: what a prelude proxy of the type `kind` stores (the prelude's `ParamsData`,
/// one table for each type, read without the proxy's copies of its lists), None for any other value.
fn params_data(engine: &Engine, kind: Params, params: &LuaValue) -> Option<LuaTable> {
    let LuaValue::UserData(ud) = params else { return None };
    let stored: LuaTable = engine.prelude().exports.raw_read("ParamsData").ok()?;
    let stored: LuaTable = stored.raw_read(kind.name()).ok()?;
    stored.raw_read::<Option<LuaTable>>(ud.clone()).ok().flatten()
}

/// The params type a query takes
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Params {
    Raycast,
    Overlap,
}

impl Params {
    fn name(self) -> &'static str {
        match self {
            Params::Raycast => "RaycastParams",
            Params::Overlap => "OverlapParams",
        }
    }
}

// A query's arguments as a playing client casts them (measured, Studio 0.747, a client and a server alike:
// tools/parity/probes/query_args.luau): each value cast to its parameter's type, the casts' order the method's own: from the
// last to the first for the casts (Raycast, Blockcast, Spherecast, Shapecast) and the FindPartOnRay family, as the reflection's
// methods take them, from the first to the last for the overlap queries (GetPartBoundsInBox, GetPartBoundsInRadius,
// GetPartsInPart, whose part is checked before its params). A Vector3, CFrame, float, Ray or Instances
// parameter left out or nil raises "Argument <n> missing or nil"; a params parameter or a bool takes nil as its default; an
// Instance parameter takes nil as no instance (raising "Argument <n> missing or nil" only when the call leaves it out). A value of
// another type raises "Unable to cast <type> to <Type>", the type as camera.rs cast_name names it ("double", "Array",
// "CoordinateFrame", "OverlapParams"), "Unable to cast value to Object" for an Instance parameter. The method's own checks of the
// values (a part that is no BasePart, a shape cast's limits) come after every cast. A call that raises costs a client what an
// engine error costs (lua/cfunction.rs charge_raised).

/// A Vector3 argument.
fn vector3(engine: &Engine, args: &Args, at: usize) -> Result<Vec3, Flow> {
    let value = args.get(at);
    if value.is_nil() {
        return raise(format!("Argument {at} missing or nil"));
    }
    vector_arg(value).map_or_else(|| raise(format!("Unable to cast {} to Vector3", super::camera::cast_name(engine, value))), Ok)
}

/// A CFrame argument.
fn frame_argument(engine: &Engine, args: &Args, at: usize) -> Result<Affine3A, Flow> {
    let value = args.get(at);
    if value.is_nil() {
        return raise(format!("Argument {at} missing or nil"));
    }
    cframe_arg(value).map_or_else(|| raise(format!("Unable to cast {} to CoordinateFrame", super::camera::cast_name(engine, value))), Ok)
}

/// An optional argument of a type `cast` reads: nil is None (Shapecast's cframeOverride and sizeOverride).
fn optional<T>(engine: &Engine, args: &Args, at: usize, kind: &str, cast: impl Fn(&LuaValue) -> Option<T>) -> Result<Option<T>, Flow> {
    let value = args.get(at);
    if value.is_nil() {
        return Ok(None);
    }
    cast(value).map_or_else(|| raise(format!("Unable to cast {} to {kind}", super::camera::cast_name(engine, value))), |value| Ok(Some(value)))
}

/// A RaycastParams or OverlapParams argument: nil (the default params), or a params object of that type.
fn params_argument(engine: &Engine, args: &Args, at: usize, kind: Params) -> Result<LuaValue, Flow> {
    let value = args.get(at);
    if value.is_nil() || params_data(engine, kind, value).is_some() {
        return Ok(value.clone());
    }
    raise(format!("Unable to cast {} to {}", super::camera::cast_name(engine, value), kind.name()))
}

/// An Instance argument: nil or an Instance; one the call leaves out raises.
fn object_argument(args: &Args, at: usize) -> Result<Option<InstanceId>, Flow> {
    if args.len() <= at {
        return raise(format!("Argument {at} missing or nil"));
    }
    super::parts::object_argument(args, at)
}

/// A bool argument (FindPartOnRay's terrainCellsAreCubes, which r-engine's world has no use for, and ignoreWater): nil, a boolean, a
/// number, or the string "true" or "false" (measured: "1" raises "Unable to cast string to bool").
fn bool_argument(engine: &Engine, args: &Args, at: usize) -> Result<bool, Flow> {
    match args.get(at) {
        LuaValue::Nil => Ok(false),
        LuaValue::Boolean(value) => Ok(*value),
        LuaValue::Number(value) => Ok(*value != 0.0),
        LuaValue::String(text) if matches!(text.bytes().expect("live string").as_ref(), b"true" | b"false") => Ok(text.bytes().expect("live string").as_ref() == b"true"),
        value => raise(format!("Unable to cast {} to bool", super::camera::cast_name(engine, value))),
    }
}

/// A Ray argument: its origin and direction
fn ray_argument(engine: &Engine, args: &Args, at: usize) -> Result<(Vec3, Vec3), Flow> {
    let value = args.get(at);
    if value.is_nil() {
        return raise(format!("Argument {at} missing or nil"));
    }
    let converted = match value {
        LuaValue::UserData(ud) => ud.view::<lune::Ray>().ok().map(|ray| dom::Ray::from(*ray)),
        _ => None,
    };
    let Some(converted) = converted else { return raise(format!("Unable to cast {} to Ray", super::camera::cast_name(engine, value))) };
    let mut origin = Vec3::new(converted.origin.x, converted.origin.y, converted.origin.z);
    let mut direction = Vec3::new(converted.direction.x, converted.direction.y, converted.direction.z);
    // (the conversion rounds each component's fraction, which makes an infinity NaN: a ray that is not finite is read back
    // through its members, so its end keeps the infinity a client's does)
    if !(origin.is_finite() && direction.is_finite())
        && let LuaValue::UserData(ud) = value
        && let (Some(own_origin), Some(own_direction)) = (ud.field("Origin").ok().and_then(|v| vector_arg(&v)), ud.field("Direction").ok().and_then(|v| vector_arg(&v)))
    {
        (origin, direction) = (own_origin, own_direction);
    }
    Ok((origin, direction))
}

/// The part a Shapecast or GetPartsInPart is given, after the casts: a BasePart, else `message`
fn base_part(engine: &Engine, part: Option<InstanceId>, message: &str) -> Result<InstanceId, Flow> {
    let state = engine.state.borrow();
    match part.and_then(|id| state.dom.get(id).map(|instance| (id, instance.class))) {
        Some((id, class)) if engine.reflection.is_a(class, "BasePart") => Ok(id),
        _ => raise(message.to_string()),
    }
}

fn material_of(engine: &Engine, part: InstanceId) -> Option<EnumItemId> {
    let name = engine.reflection.name_id("Material")?;
    engine.state.borrow().dom.raw_get(part, name).and_then(Value::as_enum)
}

fn vector_lua(v: Vec3) -> LuaValue {
    LuaValue::Vector([v.x, v.y, v.z])
}

/// A RaycastResult (a read-only prelude proxy, typeof "RaycastResult": prelude.luau RaycastResult, its members, tostring and
/// equality).
fn result_value(lua: &Lua, engine: &Rc<Engine>, hit: &Hit) -> LuaResult<LuaValue> {
    let make: LuaFunction = engine.prelude().exports.raw_read("RaycastResult")?;
    let data = lua.create_table()?;
    data.put("Instance", instance_value(lua, engine, hit.part)?)?;
    data.put("Position", vector_lua(hit.position))?;
    data.put("Normal", vector_lua(hit.normal))?;
    data.put("Distance", hit.distance as f64)?;
    if let Some(material) = hit.material.or_else(|| material_of(engine, hit.part)) {
        data.put("Material", enum_item_value(lua, engine, material)?)?;
    }
    make.call_one(&[data.into()])
}

fn hit_values(lua: &Lua, engine: &Rc<Engine>, hit: Option<Hit>) -> Result<LuaMultiValue, Flow> {
    Ok(match hit {
        Some(hit) => values([result_value(lua, engine, &hit)?]),
        None => values([LuaValue::Nil]),
    })
}

/// A cast whose path can meet nothing ([`finite_path`]): nil, no part tested. It takes in what came into `world`'s world, as
/// any query does ([`take_in_of`]).
fn missed(lua: &Lua, engine: &Rc<Engine>, world: InstanceId, filter: Filter) -> Result<LuaMultiValue, Flow> {
    take_in_of(engine, world);
    keep_filter(engine, filter);
    hit_values(lua, engine, None)
}

/// An overlap query whose geometry can find nothing (not finite): an empty table, no part tested, what came into `world`'s
/// world taken in.
fn found_nothing(lua: &Lua, engine: &Rc<Engine>, world: InstanceId, filter: Filter) -> Result<LuaMultiValue, Flow> {
    take_in_of(engine, world);
    keep_filter(engine, filter);
    parts_table(lua, engine, std::iter::empty())
}

#[doc(hidden)]
pub fn parts_table(lua: &Lua, engine: &Rc<Engine>, parts: impl IntoIterator<Item = InstanceId>) -> Result<LuaMultiValue, Flow> {
    let table = lua.create_table()?;
    for part in parts {
        table.raw_push(&instance_value(lua, engine, part)?)?;
    }
    Ok(values([LuaValue::Table(table)]))
}

/// The legacy FindPartOnRay family: (part, position, normal, material); the ray's end, a zero
/// normal and Air when nothing is hit. The ray is cut at [`RAY_CUT`] as a Raycast's is (measured), and its end on a miss is the
/// ray's own. Its arguments, cast as a client casts them ([`vector3`] and the rest): FindPartOnRay(ray, ignoreDescendantsInstance?,
/// terrainCellsAreCubes?, ignoreWater?), FindPartOnRayWithIgnoreList(ray, ignoreDescendantsTable, terrainCellsAreCubes?,
/// ignoreWater?) and FindPartOnRayWithWhitelist(ray, whitelistDescendantsTable, ignoreWater?), a list read as world/mod.rs
/// objects_arg takes one (nil holes skipped, a table in it "Unable to cast value to Object": measured).
fn find_part_on_ray(lua: &Lua, engine: &Rc<Engine>, world: InstanceId, args: &Args, listed: bool, include: bool) -> Result<LuaMultiValue, Flow> {
    let bools = if include { 3 } else { 4 };
    let ignore_water = bool_argument(engine, args, bools)?;
    if bools > 3 {
        bool_argument(engine, args, 3)?;
    }
    let mut entries = None;
    let list = if listed {
        let table = super::objects_arg(args, 2)?;
        entries = Some(table.raw_len().unwrap_or(0));
        for index in 1..=table.raw_len().unwrap_or(0) {
            let entry: LuaValue = table.raw_lookup(index).map_err(Flow::from)?;
            if !entry.is_nil() && instance_id(&entry).is_none() {
                return raise("Unable to cast value to Object");
            }
        }
        LuaValue::Table(table)
    } else {
        super::parts::object_argument(args, 2)?;
        args.get(2).clone()
    };
    let (origin, direction) = ray_argument(engine, args, 1)?;
    let mut filter = query_cache(engine).spare.take();
    filter.read_list(engine, world, &list, include);
    filter.ignore_water = ignore_water;
    // (its call and its list cost a client more than a Raycast's; its walk, the parts it meets and its filter's checks as a
    // Raycast's: cost.rs FIND_PART_ON_RAY)
    charge_query(engine, crate::spatial::cost::FIND_PART_ON_RAY + entries.map_or(0.0, |entries| crate::spatial::cost::FIND_PART_ON_RAY_LIST + entries as f64 * crate::spatial::cost::FIND_PART_ON_RAY_LISTED));
    // (a ray that is not finite finds nothing and tests no part: its end is still origin + direction, an infinity kept)
    let hit = if finite_path(origin, direction) {
        raycast(engine, world, &filter, origin, direction)
    } else {
        take_in_of(engine, world);
        None
    };
    keep_filter(engine, filter);
    let air = engine.reflection.enum_item("Material", "Air");
    Ok(match hit {
        Some(hit) => {
            let material = match hit.material.or_else(|| material_of(engine, hit.part)) {
                Some(item) => enum_item_value(lua, engine, item)?,
                None => LuaValue::Nil,
            };
            values([instance_value(lua, engine, hit.part)?, vector_lua(hit.position), vector_lua(hit.normal), material])
        }
        None => values([
            LuaValue::Nil,
            vector_lua(origin + direction),
            vector_lua(Vec3::ZERO),
            match air {
                Some(item) => enum_item_value(lua, engine, item)?,
                None => LuaValue::Nil,
            },
        ]),
    })
}

/// What a cast pays for the parts on its path, as a playing client's does (cost.rs RAY_MET, RAY_CROSSED; Studio 0.747,
/// a headless client): the parts it meets up to its hit (`hit`, the distance along `direction`), whatever its filter admits, since
/// the engine's broadphase meets them before the filter is asked, and nothing for the parts behind the hit, where a client's cast
/// stops (24 walls 2 studs apart behind the hit cost a Raycast 0.05 us over the hit alone, a Spherecast or Blockcast 0.07, filtered
/// out or not; 10 studs apart nothing). The first part met pays RAY_MET; each other part the filter leaves out pays RAY_CROSSED,
/// whatever the cast's shape (23 excluded walls before the hit 0.027 to 0.031 us each for a Raycast, a Spherecast, a Blockcast and
/// a Shapecast alike); each other part it admits, one tied with the hit (a stack), pays `each`, the cast's own test (a Spherecast
/// 0.09 us, a Blockcast 0.12, a Raycast 0.023 a coincident wall). A miss pays for every part its path crosses. `met` is
/// [`cast_counts`]'. The first part met pays `first`: RAY_MET for a Raycast, SPHERE_MET and BLOCK_MET for the shapes (a shape's hit
/// costs a client more over its miss than a ray's).
fn charge_cast(engine: &Engine, (met, admitted): (usize, usize), first: f64, each: f64, kinds: u8) {
    if met > 0 {
        let tied = admitted.saturating_sub(1);
        let seconds = first + tied as f64 * each + (met - 1 - tied) as f64 * crate::spatial::cost::RAY_CROSSED;
        charge_query(engine, seconds);
        engine.state.borrow().sched.touched.borrow().book_kinds(kinds, seconds);
    }
}

/// How far past a cast's hit, or beside its path, a client's cast still asks its filter about a part: the part's bounds grown by
/// this much each way (measured, Studio 0.747, a headless playing client, two sessions: walls 200 folders deep behind an Exclude list
/// of 50 parts elsewhere, so each check is a long walk; a wall entered 0.30 or 0.31 studs past the hit is asked about, one at 0.32
/// or more is not, whatever the walls' thickness, the hit's distance (5 to 500 studs) or the cast's length (60 to 2,000), for a
/// Raycast, a Spherecast and a Blockcast alike; a bar beside the path 0.1 or 0.2 studs from it is asked about, at 0.4 not).
pub(crate) const FILTER_MARGIN: f32 = 0.315;

/// How often a client's ray asks its filter about a part it passes close to: once for every [`FILTER_STEP`] studs of its path
/// inside the part's bounds grown by [`FILTER_MARGIN`], rounded, and once more (measured as [`FILTER_MARGIN`]: a 1, 2 or 4-stud bar
/// along the ray 0.1 studs beside it asked about twice, an 8-stud one about four times wherever it lay along the path, 16 six times,
/// 32 nine, 64 seventeen; a 9 x 9 x 30 box as a 1 x 1 x 30 bar). A wall the path crosses is asked about once.
pub(crate) const FILTER_STEP: f32 = 4.0;

/// How many times a Raycast's filter is asked about the part of `entry` ([`FILTER_STEP`]), its path from `origin` along `direction`
/// up to `until` (0 to 1).
fn ray_checks(entry: &Entry, origin: Vec3, direction: Vec3, until: f32) -> u32 {
    let inverse = entry.solid.frame.inverse();
    let (o, d) = (inverse.transform_point3(origin), inverse.transform_vector3(direction));
    let half = entry.solid.half_extents() + Vec3::splat(FILTER_MARGIN);
    let (mut enter, mut exit) = (0.0f32, until);
    for axis in 0..3 {
        if d[axis].abs() < 1e-12 {
            if o[axis].abs() > half[axis] {
                return 1;
            }
            continue;
        }
        let (a, b) = ((-half[axis] - o[axis]) / d[axis], (half[axis] - o[axis]) / d[axis]);
        enter = enter.max(a.min(b));
        exit = exit.min(a.max(b));
    }
    let inside = (exit - enter).max(0.0) * direction.length();
    1 + (inside / FILTER_STEP).round() as u32
}

/// The parts among `near` a query sees (CanQuery or CanCollide on, or any with BruteForceAllSlow, whatever else the cast's filter says) that a cast's path meets up to
/// its hit (`hit`, the distance along the path, `length` long), and how many of those its filter admits when it hit something: what
/// [`charge_cast`] charges for; and what its filter's checks cost. `enter(entry, grow)` is where along the path (0 to 1) the cast's
/// shape first meets the part grown by `grow` (exactly: a Blockcast's box sweep, not its bounding sphere). A client asks its filter
/// about each part the path meets up to the hit and about each part whose bounds grown by [`FILTER_MARGIN`] it enters before the hit
/// (a part close behind the hit, or close beside the path; anywhere on a miss): those are checked without being met. `checks`
/// says how often the filter is asked about a part, the path ending where its argument says ([`ray_checks`] for a ray, once for a
/// shape's: not measured).
fn cast_counts<'a>(state: &State, near: impl IntoIterator<Item = (InstanceId, &'a Entry)>, filter: &Filter, hit: Option<f32>, length: f32, enter: impl Fn(&Entry, f32) -> Option<f32>, checks: impl Fn(&Entry, f32) -> u32) -> (usize, usize, f64) {
    let (mut met, mut admitted, mut walks) = (0usize, 0usize, 0.0);
    let before = |t: f32| hit.is_none_or(|distance| length * t <= distance);
    for (part, entry) in near {
        // (the parts a query with no filter sees: CanQuery and CanCollide off left out, unless its params look past them)
        if !entry.can_query && !filter.unqueryable {
            continue;
        }
        // (the hit's own distance is reckoned the same way: the hit and the parts tied with it are met)
        let meets = enter(entry, 0.0).is_some_and(before);
        if !meets && !enter(entry, FILTER_MARGIN).is_some_and(before) {
            continue;
        }
        let collides = (!filter.respect_can_collide || entry.can_collide) && filter.groups_pass(state, part);
        // (a client's cast asks its filter of each part it meets or comes that close to, at what a client spends on it: Filter::check)
        let (admits, walk) = if collides { filter.check(state, part, true) } else { (false, 0.0) };
        // (a part along the path is asked about again every few studs: `checks`, given where the path stops)
        walks += if walk > 0.0 { walk * f64::from(checks(entry, hit.map_or(1.0, |distance| if length > 0.0 { distance / length } else { 0.0 }))) } else { 0.0 };
        if !meets {
            continue;
        }
        met += 1;
        if hit.is_some() && admits {
            admitted += 1;
        }
    }
    (met, admitted, walks)
}

/// The first part a ray meets in `world`, for the engine's own sensing (world/part_sensor.rs): a [`raycast`] that costs the work
/// clock nothing.
#[doc(hidden)]
pub fn probe_ray(engine: &Engine, world: InstanceId, filter: &Filter, origin: Vec3, direction: Vec3) -> Option<Hit> {
    if !finite_path(origin, direction) {
        return None;
    }
    let index = take_in_of(engine, world)?;
    let reach = cut(direction);
    walk_ray(engine, index, origin, reach, |near, _| {
        let state = engine.state.borrow();
        let meshes = crate::spatial::meshes_collision::has_indexed_meshes(&state);
        cast_ray(near.iter().map(|(part, entry, _)| (*part, entry)), |part, entry| filter.sees(&state, part, entry), origin, reach, |solid| {
            if meshes {
                crate::spatial::meshes_collision::ray::intersect(&state, solid, origin, reach)
            } else {
                ray_surface(solid, origin, reach)
            }
        })
    })
    .map(|(hit, _)| hit)
}

/// The first part a box meets in `world`, for the engine's own sensing: a Blockcast that costs the work clock nothing.
#[doc(hidden)]
pub fn probe_box(engine: &Engine, world: InstanceId, filter: &Filter, frame: &Affine3A, size: Vec3, direction: Vec3) -> Option<Hit> {
    if !finite_path(frame.translation.into(), direction) || !finite_frame(frame) {
        return None;
    }
    let index = take_in_of(engine, world)?;
    let (centre, extent) = (Vec3::from(frame.translation), box_extent(frame, size)?);
    let (lo, hi) = (centre.min(centre + direction) - extent, centre.max(centre + direction) + extent);
    walk_box(engine, index, lo, hi, grid::ANCHORED, |near, _| {
        let state = engine.state.borrow();
        Sweep::Block(frame, size).cast(&state, near, direction, |part, entry| filter.sees(&state, part, entry),
            |parts| cast_shapes(parts, |part, entry| filter.sees(&state, part, entry), &block(frame, size), direction, None))
            .map(|hit| Hit { position: near.iter().find(|(part, _)| *part == hit.part).and_then(|(_, entry)| nearest_on_face(&entry.solid, hit.normal, centre)).unwrap_or(hit.position), ..hit })
    })
}

/// The first part a level outline meets in `world`, for the engine's own sensing: its corners are in `frame`'s X and Z, in order
/// around it. A shape cast that costs the work clock nothing.
#[doc(hidden)]
pub fn probe_level(engine: &Engine, world: InstanceId, filter: &Filter, frame: &Affine3A, corners: &[Vec2; 5], direction: Vec3) -> Option<Hit> {
    if !finite_path(frame.translation.into(), direction) || !finite_frame(frame) || !corners.iter().all(|corner| corner.is_finite()) {
        return None;
    }
    let index = take_in_of(engine, world)?;
    let (centre, shape) = (Vec3::from(frame.translation), convex::Polytope::of_level(frame, corners));
    let reach = |axis: glam::DVec3| { let (lo, hi) = shape.interval(axis); (lo as f32, hi as f32) };
    let ((x0, x1), (y0, y1), (z0, z1)) = (reach(glam::DVec3::X), reach(glam::DVec3::Y), reach(glam::DVec3::Z));
    let (lo, hi) = (Vec3::new(x0, y0, z0), Vec3::new(x1, y1, z1));
    walk_box(engine, index, lo.min(lo + direction), hi.max(hi + direction), grid::ANCHORED, |near, _| {
        let state = engine.state.borrow();
        Sweep::Level(frame, corners).cast(&state, near, direction, |part, entry| filter.sees(&state, part, entry),
            |parts| cast_outline(parts, |part, entry| filter.sees(&state, part, entry), &shape, direction))
            .map(|hit| Hit { position: near.iter().find(|(part, _)| *part == hit.part).and_then(|(_, entry)| nearest_on_face(&entry.solid, hit.normal, centre)).unwrap_or(hit.position), ..hit })
    })
}

/// The place nearest `point` on the flat face of a block that faces along `normal`, when that is straight up.
fn nearest_on_face(solid: &Solid, normal: Vec3, point: Vec3) -> Option<Vec3> {
    let Shape::Box(half) = solid.shape else { return None };
    if normal.y < 1.0 - 1e-5 { return None; }
    let local = solid.frame.inverse().transform_point3(point).clamp(-half, half);
    let up = solid.frame.inverse().transform_vector3(normal);
    let side = up.abs().max_position();
    let mut on = local;
    on[side] = half[side].copysign(up[side]);
    Some(solid.frame.transform_point3(on))
}

/// A shape cast's hit and what it is charged for (Spherecast, Blockcast, Shapecast): the parts of its world's box walk over its
/// swept box `lo`..`hi` (every part of its world for none), a cell's anchored parts first (a client's shape casts take the first of
/// exact ties so: measured, grid_order "ties", where a Spherecast takes a level-1 part before a level-0 one with the same top, as
/// a box walk of its swept box starting on level 2 gives them; inferred, its walk not measured further), tested by `cast` for the
/// hit and by [`cast_counts`] for what its path (along `direction`, `enter` the shape's entry test) meets. It takes in
/// `world`'s parts ([`take_in_of`]); a WorldModel outside the DataModel has none. `ground` is where the shape meets the Terrain.
#[allow(clippy::too_many_arguments)]
fn cast_and_count(engine: &Engine, world: InstanceId, filter: &Filter, direction: Vec3, enter: impl Fn(&Entry, f32) -> Option<f32>, swept: Option<(Vec3, Vec3)>, moving: Sweep<'_>, ground: Option<Ground>, cast: impl Fn(&State, &[(InstanceId, Entry)]) -> Option<Hit>) -> (Option<Hit>, (usize, usize)) {
    let Some(index) = take_in_of(engine, world) else { return (None, (0, 0)) };
    let then = |near: &[(InstanceId, Entry)]| {
        let state = engine.state.borrow();
        let hit = moving.cast(&state, near, direction, |part, entry| filter.sees(&state, part, entry), |parts| cast(&state, parts));
        let hit = nearer(hit, ground);
        // (a part tied with the hit is a rounding or two off the Distance the hit was given along its cut path: [`cast_shapes`])
        let until = hit.map(|hit| hit.distance * (1.0 + 1e-6));
        let (met, admitted, walks) = cast_counts(&state, near.iter().map(|(part, entry)| (*part, entry)), filter, until, direction.length(), &enter, |_, _| 1);
        let (met, admitted, walks) = count_ground(ground, hit.map(|hit| hit.distance), (met, admitted, walks));
        drop(state);
        charge_query(engine, walks);
        (hit, (met, admitted))
    };
    match swept {
        Some((lo, hi)) => walk_box(engine, index, lo, hi, grid::ANCHORED, |near, _| then(near)),
        None => every_part(engine, index, then),
    }
}

/// A Spherecast's hit, charged as a client's cast is ([`cast_and_count`], [`charge_cast`]); a Raycast with a Margin casts one too.
fn spherecast(engine: &Engine, world: InstanceId, filter: &Filter, center: Vec3, radius: f32, direction: Vec3) -> Option<Hit> {
    if filter.gradient != 0.0 {
        return cast_growing(engine, world, filter, &Growing::Sphere(center, radius), direction, None, None);
    }
    let swept = (center.min(center + direction) - Vec3::splat(radius), center.max(center + direction) + Vec3::splat(radius));
    let enter = |entry: &Entry, extra: f32| ray_solid(&entry.solid, center, direction, radius + extra).map(|(t, _)| t);
    let ground = shape_on_terrain(engine, world, filter, &Growing::Sphere(center, radius), direction);
    let (hit, counts) = cast_and_count(engine, world, filter, direction, enter, Some(swept), Sweep::Sphere(center, radius), ground, |state, near| cast_shapes(near, |part, entry| filter.sees(state, part, entry), &Caster::ball(center, radius), direction, None));
    charge_cast(engine, counts, crate::spatial::cost::SPHERE_MET, crate::spatial::cost::SPHERE_CROSSED, 0);
    hit
}

/// A Raycast's hit and what it is charged for: its world's ray walk along its path cut at [`RAY_CUT`] ([`walk_ray`]), the first of
/// exact ties in the walk's order (measured: a level-0 part before a level-1 one with the same top, a cell's anchored parts before
/// its unanchored ones, each list in its order; the order across cells is inferred), and what its path meets up to its hit
/// ([`cast_counts`], [`charge_cast`]) plus what a client's walk spends on the way ([`charge_ray_walk`]). It takes in `world`'s
/// parts ([`take_in_of`]). A frame's first runs the engine's code for it cold (cost.rs Path::Ray).
fn raycast(engine: &Engine, world: InstanceId, filter: &Filter, origin: Vec3, direction: Vec3) -> Option<Hit> {
    let first = engine.state.borrow().sched.touched.borrow_mut().first_path(crate::spatial::cost::Path::Ray);
    charge_query(engine, first);
    let reach = cut(direction);
    let index = take_in_of(engine, world)?;
    let ground = on_terrain(engine, world, filter, origin, reach);
    let (hit, counts, walk) = walk_ray(engine, index, origin, reach, |near, passed| {
        let state = engine.state.borrow();
        let parts = || near.iter().map(|(part, entry, _)| (*part, entry));
        let meshes = crate::spatial::meshes_collision::has_indexed_meshes(&state);
        let surface = |solid: &Solid| {
            if meshes {
                crate::spatial::meshes_collision::ray::intersect(&state, solid, origin, reach)
            } else {
                ray_surface(solid, origin, reach)
            }
        };
        // (each part's surface on the ray is found once, the hit's search asking for every part's: the counts and the walk ask
        // for them again)
        let surfaces: Vec<Option<RaySurface>> = near.iter().map(|(_, entry, _)| surface(&entry.solid)).collect();
        let intersect = |solid: &Solid| match near_index(near, solid).and_then(|index| surfaces.get(index)) {
            Some(known) => {
                debug_assert!(same_surface(*known, surface(solid)), "a part's surface on a ray changed within the ray");
                *known
            }
            None => surface(solid),
        };
        let hit = cast_ray(parts(), |part, entry| filter.sees(&state, part, entry), origin, reach, intersect);
        // (by how far along the ray each is, not by the Distance answered: in Studio a part's top level with the ground gives way to it)
        let ground_met = ground.filter(|ground| ground.admitted).map(|ground| (ground.hit, ground.hit.distance));
        let hit = match (hit, ground_met) {
            (Some(hit), Some(ground)) => Some(if hit.1 < ground.1 { hit } else { ground }),
            (hit, ground) => hit.or(ground),
        };
        let along = hit.map(|(_, along)| along);
        let enter = |entry: &Entry, grow| {
            if grow == 0.0 { intersect(&entry.solid).map(|h| h.time) } else { ray_solid(&entry.solid, origin, reach, grow).map(|(t, _)| t) }
        };
        let (met, admitted, walks) = cast_counts(&state, parts(), filter, along, reach.length(), enter, |entry, until| ray_checks(entry, origin, reach, until));
        let (met, admitted, walks) = count_ground(ground, along, (met, admitted, walks));
        (hit.map(|(hit, _)| hit), (met, admitted, walks), ray_walk(near, passed, along, reach, intersect))
    });
    charge_query(engine, counts.2);
    charge_cast(engine, (counts.0, counts.1), crate::spatial::cost::RAY_MET, crate::spatial::cost::RAY_CROSSED, 0);
    charge_ray_walk(engine, walk);
    hit
}

/// The Terrain's surface where a cast meets it, whether its filter admits the Terrain, and what the filter's check costs
#[derive(Clone, Copy)]
struct Ground {
    hit: Hit,
    admitted: bool,
    walk: f64,
}

/// Whether a cast in `world` can meet the Terrain at all
fn has_ground(engine: &Engine, world: InstanceId) -> bool {
    world == engine.world().workspace && !engine.state.borrow().terrain.surface().is_empty()
}

/// Where `find` says a cast in `world` meets the Terrain, which its filter may leave out (measured:
/// tools/parity/probes/studio_terrain_surface.luau, and that the Terrain's CanQuery and CanCollide keep no ray off it)
fn met_ground(engine: &Engine, world: InstanceId, filter: &Filter, find: impl FnOnce(&State, InstanceId) -> Option<Hit>) -> Option<Ground> {
    if !has_ground(engine, world) {
        return None;
    }
    let part = super::terrain(engine, world)?;
    let state = engine.state.borrow();
    let hit = find(&state, part)?;
    let (admitted, walk) = if filter.groups_pass(&state, part) { filter.check(&state, part, true) } else { (false, 0.0) };
    Some(Ground { hit, admitted, walk })
}

/// A cast can reach a part level with the Terrain a float step early. Allow for rounding in both distances.
/// Two relative epsilons are an approximation. At 33 studs a lid raised by 0.00002 wins even for a turned box
/// (0.751, measured with our automation tool). Which hit wins at the same height still varies with the shape and the cast.
fn nearer(part: Option<Hit>, ground: Option<Ground>) -> Option<Hit> {
    match (part, ground.filter(|ground| ground.admitted).map(|ground| ground.hit)) {
        (Some(part), Some(ground)) => {
            let rounding = 2.0 * f32::EPSILON * part.distance;
            Some(if ground.distance - part.distance > rounding { part } else { ground })
        }
        (part, ground) => part.or(ground),
    }
}

/// [`cast_counts`]' counts with the ground's: it is met as a part whose face lies there is, admitted or not, and the filter asked about
/// it once (own: no client's cast on terrain was timed)
fn count_ground(ground: Option<Ground>, hit: Option<f32>, (met, admitted, walks): (usize, usize, f64)) -> (usize, usize, f64) {
    let Some(ground) = ground.filter(|ground| hit.is_none_or(|hit| ground.hit.distance - FILTER_MARGIN <= hit)) else { return (met, admitted, walks) };
    let crossed = hit.is_none_or(|hit| ground.hit.distance <= hit);
    (met + usize::from(crossed), admitted + usize::from(crossed && hit.is_some() && ground.admitted), walks + ground.walk)
}

/// The Terrain's surface where a ray meets it
fn on_terrain(engine: &Engine, world: InstanceId, filter: &Filter, origin: Vec3, direction: Vec3) -> Option<Ground> {
    met_ground(engine, world, filter, |state, part| {
        let (time, normal, material) = super::terrain::ray(state.terrain.surface(), origin, direction, filter.ignore_water)?;
        // (rounded as a part's is, so that one level with the ground is as far away to the bit)
        let distance = direction.length() * time as f32;
        let position = (origin.as_dvec3() + direction.as_dvec3() * time).as_vec3();
        Some(Hit { part, position, normal: normal.as_vec3(), distance, material: engine.reflection.enum_item("Material", material) })
    })
}

/// The Terrain's surface where a cast shape meets it (measured: tools/parity/probes/studio_terrain_casts.luau).
/// A box or a wedge touches a triangle where a GJK ray cast's witness lies (box_cast.rs); a cylinder is cast as its box, as against
/// parts.
fn shape_on_terrain(engine: &Engine, world: InstanceId, filter: &Filter, moving: &Growing, direction: Vec3) -> Option<Ground> {
    met_ground(engine, world, filter, |state, part| {
        let (gradient, along) = (f64::from(filter.gradient), direction.as_dvec3());
        let (center, reach) = moving.reach(filter.gradient);
        // (a triangle is met by what goes or grows towards its front: along the ground, or slowly off it, with a SizeGradient)
        let meets = |[a, b, c]: [glam::DVec3; 3]| {
            let normal = (b - a).cross(c - a).normalize_or_zero();
            let growth = gradient * match moving {
                Growing::Sphere(_, radius) => f64::from(*radius),
                Growing::Shape(shapes) => shapes[1].center.dot(normal) - shapes[1].interval(normal).0,
            };
            normal.dot(along) < growth
        };
        let found = super::terrain::sweep(state.terrain.surface(), center - reach, center + reach, direction, filter.ignore_water, |corners, before| match moving {
            _ if !meets(corners) => None,
            Growing::Sphere(center, radius) => convex::sweep_sphere_triangle(center.as_dvec3(), along, f64::from(*radius), f64::from(*radius) * gradient, corners).filter(|(time, ..)| *time < before),
            Growing::Shape(shapes) => {
                let [shape, own] = &**shapes;
                let triangle = convex::Polytope::of_triangle(corners);
                let (time, normal) = convex::sweep_growing(shape, own, gradient, direction, &triangle).filter(|(time, _)| *time < before)?;
                let grown = shape.grown(own, gradient * time, glam::DVec3::ZERO);
                let met = grown.moved(along * time);
                let point = met.corner_against(normal).or_else(|| box_cast::witness(&grown, along, &triangle));
                Some((time, normal, point.unwrap_or_else(|| convex::contact(&met, normal, &triangle).as_dvec3())))
            }
        });
        let (time, normal, point, material) = found?;
        let distance = (along.length() * time) as f32;
        Some(Hit { part, position: point.as_vec3(), normal: normal.as_vec3(), distance, material: engine.reflection.enum_item("Material", material) })
    })
}

/// The place in `near` of the entry whose solid `solid` is (that one, not an equal copy)
fn near_index(near: &[(InstanceId, Entry, u32)], solid: &Solid) -> Option<usize> {
    let first = &near.first()?.1.solid as *const Solid as usize;
    let size = std::mem::size_of::<(InstanceId, Entry, u32)>();
    let offset = (solid as *const Solid as usize).checked_sub(first)?;
    let index = offset / size;
    (offset % size == 0 && near.get(index).is_some_and(|(_, entry, _)| std::ptr::eq(&entry.solid, solid))).then_some(index)
}

/// Whether two surfaces on a ray are the same to the bit
fn same_surface(a: Option<RaySurface>, b: Option<RaySurface>) -> bool {
    let bits = |surface: Option<RaySurface>| surface.map(|s| (s.time.to_bits(), s.local_normal.to_array().map(f32::to_bits), s.position.map(|p| p.to_array().map(f32::to_bits))));
    bits(a) == bits(b)
}

/// What a client's ray walk passed up to the hit (all of its path on a miss): its length there, the cells it passed that first gave
/// it a part it tested and did not meet and none it met, and those parts (a cell whose parts were all given by an earlier cell is
/// not counted, nor is one of a part it met, whose price is the part's: cost.rs RAY_MET)
#[derive(Clone, Copy, Default)]
pub(crate) struct RayWalk {
    pub length: f32,
    pub cells: usize,
    pub missed: usize,
}

/// [`RayWalk`] for a ray walk's parts and cells ([`walk_ray`]) and how far along it its hit is: a part counts when the ray enters
/// the cell that first holds it before the hit
fn ray_walk(near: &[(InstanceId, Entry, u32)], passed: &[Passed], hit: Option<f32>, direction: Vec3, intersect: impl Fn(&Solid) -> Option<RaySurface>) -> RayWalk {
    let length = direction.length();
    let reach = hit.map_or(1.0, |along| if length > 0.0 { f64::from(along / length) } else { 0.0 });
    let before = |cell: u32| passed.get(cell as usize).is_some_and(|cell| cell.enter <= reach);
    let (mut missed, mut met_cells, mut missed_cells) = (0usize, rustc_hash::FxHashSet::default(), rustc_hash::FxHashSet::default());
    for (_, entry, cell) in near {
        if !before(*cell) {
            continue;
        }
        if intersect(&entry.solid).is_some_and(|h| f64::from(h.time) <= reach) {
            met_cells.insert(*cell);
        } else {
            missed += 1;
            missed_cells.insert(*cell);
        }
    }
    let cells = missed_cells.difference(&met_cells).count();
    RayWalk { length: hit.unwrap_or(length), cells, missed }
}

/// What a client's ray walk costs on its way (cost.rs RAY_LENGTH, RAY_CELL, RAY_TESTED; Studio 0.747, a headless client): its
/// length up to its hit, the cells holding parts it passes with none it meets, and the parts there it tests and misses.
pub(crate) fn charge_ray_walk(engine: &Engine, walk: RayWalk) {
    charge_query(engine, f64::from(walk.length) / 1000.0 * crate::spatial::cost::RAY_LENGTH + walk.cells as f64 * crate::spatial::cost::RAY_CELL + walk.missed as f64 * crate::spatial::cost::RAY_TESTED);
}

/// What a path that crossed `crossed` parts pays: [`crate::spatial::cost::RAY_MET`] when it met any, and `each` for every part after the
/// first (the PlayerMouse's ray: world/mouse.rs).
#[doc(hidden)]
pub fn charge_crossed(engine: &Engine, crossed: usize, each: f64) {
    if crossed > 0 {
        charge_query(engine, crate::spatial::cost::RAY_MET + (crossed - 1) as f64 * each);
    }
}

/// Whether `target` is `part` or an ancestor of it, and how many steps up a client's walk from `part` takes to find it: to it, or
/// to the top of the tree when it is not there (the part's ancestors). The PlayerMouse's TargetFilter and the ignore lists of
/// GetLargestCutoffDistance and GetPartsObscuringTarget are checked so (world/mouse.rs, camera_moves.rs, camera.rs).
#[doc(hidden)]
pub fn steps_up_to(state: &State, part: InstanceId, target: InstanceId) -> (bool, u32) {
    let (mut current, mut steps) = (Some(part), 0u32);
    while let Some(node) = current {
        if node == target {
            return (true, steps);
        }
        current = state.dom.at(node).parent;
        steps += u32::from(current.is_some());
    }
    (false, steps)
}

/// A spatial query's charge beyond its call's price (cost.rs QUERY_BOX_PART, RAY_CROSSED)
#[doc(hidden)]
#[inline]
pub fn charge_query(engine: &Engine, seconds: f64) {
    if seconds > 0.0 {
        engine.state.borrow().sched.charge(seconds);
        crate::spatial::boundary::add_cost(seconds);
    }
}

/// What a box walk costs a client beyond the parts it lists (cost.rs QUERY_ROOT_CELL, QUERY_CELL, QUERY_MISSED_PART; Studio 0.747, a
/// headless client): each root cell in its range, each cell holding parts it visits and each part it tests and misses.
fn walk_cost(walked: Walked, missed: usize) -> f64 {
    walked.root_cells as f64 * crate::spatial::cost::QUERY_ROOT_CELL + walked.cells as f64 * crate::spatial::cost::QUERY_CELL + missed as f64 * crate::spatial::cost::QUERY_MISSED_PART
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OverlapTest {
    Geometry,
    Box,
    Radius,
}

/// The parts `filter` sees that `keep` holds for, in the order the walk of `world`'s grid gives them (a client's order: world/grid.rs
/// walk_box), at most MaxParts of them: those of the walk over the box `center` +- `extent` (every part for none), the box clamped
/// to its centre +- [`CLAMP`] for the walk and the test alike (a part kept must also meet the clamped box). What the walk cost a
/// client is charged with `bounds_query` ([`walk_cost`]: GetPartBoundsInBox, GetPartBoundsInRadius as a box of 2r), as is each part
/// the box meets but CanQuery and CanCollide leave out (cost.rs QUERY_UNQUERYABLE) and each the filter leaves out (QUERY_FILTERED_PART). It takes
/// in `world`'s parts ([`take_in_of`]).
fn overlapping(engine: &Engine, world: InstanceId, filter: Filter, center: Vec3, extent: Option<Vec3>, kind: OverlapTest, keep: impl Fn(&State, &Solid) -> bool) -> Vec<InstanceId> {
    let bounds_query = kind != OverlapTest::Geometry;
    let Some(index) = take_in_of(engine, world) else {
        keep_filter(engine, filter);
        return Vec::new();
    };
    let test = |near: &[(InstanceId, Entry)], clamp: Option<(Vec3, Vec3)>| {
        let state = engine.state.borrow();
        let (mut seconds, mut missed) = (0.0, 0usize);
        let mut parts = Vec::new();
        for (part, entry) in near {
            if !keep(&state, &entry.solid) || clamp.is_some_and(|(lo, hi)| {
                let bounds = if bounds_query { mesh_bounds(&state, &entry.solid) } else { None };
                !meets(&bounds.unwrap_or(entry.solid), lo, hi)
            }) {
                missed += 1;
                continue;
            }
            if !filter.flags_pass(entry) || !filter.groups_pass(&state, *part) {
                // (a part CanQuery and CanCollide leave out, or the params' group: each 0.45 to 0.53 of a listed part's cost on a
                // client and a server, measured)
                if !(filter.unqueryable || entry.can_query) || filter.flags_pass(entry) {
                    seconds += crate::spatial::cost::QUERY_UNQUERYABLE;
                }
                continue;
            }
            let (admitted, walk) = filter.check(&state, *part, true);
            seconds += walk + if admitted { 0.0 } else { crate::spatial::cost::QUERY_FILTERED_PART };
            if admitted {
                parts.push(*part);
            }
        }
        (parts, seconds, missed)
    };
    let (mut parts, seconds) = match extent.filter(|extent| (center + *extent).is_finite() && (center - *extent).is_finite()) {
        Some(extent) => {
            let (lo, hi, cut) = clamped(center, extent);
            walk_box(engine, index, lo, hi, grid::UNANCHORED, |near, walked| {
                let (parts, seconds, missed) = test(near, cut.then_some((lo, hi)));
                let traversal = match kind {
                    OverlapTest::Box => walk_cost(walked, missed) + walked.duplicate_cells as f64 * crate::spatial::cost::QUERY_DUPLICATE_CELL,
                    OverlapTest::Radius => walk_cost(walked, missed),
                    OverlapTest::Geometry => 0.0,
                };
                (parts, seconds + traversal)
            })
        }
        None => {
            // (an infinite radius takes every part, and costs a client the walk of a box clamped on every side, as a box that reaches
            // everywhere does: measured, cost.rs QUERY_WIDE_PART)
            let walked = match extent {
                Some(_) if bounds_query => {
                    let (lo, hi, _) = clamped(center, Vec3::splat(f32::INFINITY));
                    walk_box(engine, index, lo, hi, grid::UNANCHORED, |_, walked| walk_cost(walked, 0))
                }
                _ => 0.0,
            };
            every_part(engine, index, |near| {
                let (parts, seconds, _) = test(near, None);
                (parts, seconds + walked)
            })
        }
    };
    charge_query(engine, seconds);
    let max_parts = filter.max_parts;
    keep_filter(engine, filter);
    // (OverlapParams.MaxParts; 0: all)
    if max_parts > 0 { parts.truncate(max_parts); }
    parts
}

/// How much GetPartsInPart grows its part's world box for its walk: 0.01 studs a side (measured, Studio 0.747, a playing client
/// and a server: bisected, a rod or cube part of side 7.97998 starts the walk on level 0 and one a float32 step longer on level 1,
/// so 7.98 + 2 x 0.01 is the level's 8 studs; grid_levels "query GetPartsInPart": 7.5 on level 0, 8 on level 1)
const PART_QUERY_GROWTH: f32 = 0.01;

pub fn install(engine: &Rc<Engine>) {
    let Some(world_root) = engine.reflection.class_id("WorldRoot") else { return };
    let mut members: Vec<(&str, MethodFn)> = Vec::new();
    members.push(("Raycast", method(|lua, engine, world, args| {
        let params = params_argument(engine, args, 3, Params::Raycast)?;
        let direction = vector3(engine, args, 2)?;
        let origin = vector3(engine, args, 1)?;
        let filter = take_filter(engine, world, Params::Raycast, &params);
        if !finite_path(origin, direction) {
            return missed(lua, engine, world, filter);
        }
        // ("Setting a non-zero Margin on a Raycast makes the operation behave as a sphere cast of that radius")
        let hit = if filter.margin > 0.0 {
            spherecast_radius(filter.margin)?;
            shapecast_direction(direction)?;
            spherecast(engine, world, &filter, origin, filter.margin, direction)
        } else {
            raycast(engine, world, &filter, origin, direction)
        };
        keep_filter(engine, filter);
        hit_values(lua, engine, hit)
    })));
    members.push(("Spherecast", method(|lua, engine, world, args| {
        let params = params_argument(engine, args, 4, Params::Raycast)?;
        let direction = vector3(engine, args, 3)?;
        let radius = super::camera::float_argument(lua, engine, args, 2)?;
        let center = vector3(engine, args, 1)?;
        // (a client checks the radius, then the direction, then the position: measured, tools/parity/probes/query_finite.luau)
        if !radius.is_finite() {
            return raise("Invalid Radius. Must contain finite values.");
        } else if radius < 0.0 {
            return raise(format!("Invalid Radius. Must be greater than or equal to 0, got {:.6}.", f64::from(radius)));
        }
        let filter = take_filter(engine, world, Params::Raycast, &params);
        // ("radius and margin are one and the same for a sphere")
        let radius = radius + filter.margin;
        spherecast_radius(radius)?;
        shapecast_direction(direction)?;
        if !center.is_finite() {
            return raise("Invalid position. Must contain finite values.");
        }
        if !finite_path(center, direction) {
            return missed(lua, engine, world, filter);
        }
        let hit = spherecast(engine, world, &filter, center, radius, direction);
        keep_filter(engine, filter);
        hit_values(lua, engine, hit)
    })));
    members.push(("Blockcast", method(|lua, engine, world, args| {
        let params = params_argument(engine, args, 4, Params::Raycast)?;
        let direction = vector3(engine, args, 3)?;
        let size = vector3(engine, args, 2)?;
        let frame = frame_argument(engine, args, 1)?;
        // (the size, then the direction, then the frame: measured)
        let filter = take_filter(engine, world, Params::Raycast, &params);
        let own = size;
        let size = grown(size, filter.margin);
        shapecast_size(size)?;
        shapecast_direction(direction)?;
        shapecast_frame(&frame)?;
        // (a negative side past the largest finds nothing, where a positive one raises: measured, size (-600, 1, 1) found nothing and
        // sides of -1 to -20 hit; the bound is taken to be the positive one's, inferred)
        if !finite_path(frame::translation(&frame), direction) || size.min_element() < -SHAPECAST_SIDE {
            return missed(lua, engine, world, filter);
        }
        // (a negative side makes the box flat and moves it by that side's half, as [`block`] does, and the move grows with
        // the box: a (1, -2, 1) one cast down with a SizeGradient of 1 meets a slab 9 studs below at 8.5714; Studio 0.751,
        // tools/parity/probes/block_negative_growing.luau)
        let shape = |size: Vec3| convex::Polytope::of_box(&unit_frame(&frame), size.max(Vec3::ZERO) * 0.5).shifted(size.min(Vec3::ZERO).as_dvec3() * 0.5);
        let growing = || Growing::Shape(Box::new([shape(size), shape(own)]));
        if filter.gradient != 0.0 {
            let hit = cast_growing(engine, world, &filter, &growing(), direction, None, Some((&frame, size)));
            keep_filter(engine, filter);
            return hit_values(lua, engine, hit);
        }
        // (what a box's path meets counted by its own cast at each part's box; the walk over its swept box, every part when
        // that is not finite)
        let center = frame::translation(&frame);
        let swept = box_extent(&frame, size).map(|extent| (center.min(center + direction) - extent, center.max(center + direction) + extent));
        let moving = block(&frame, size);
        let path = Path::of(direction);
        let enter = |entry: &Entry, extra: f32| moving.meets(&entry.solid.frame, &Corners::of_box(entry.solid.half_extents() + Vec3::splat(extra)), &path).map(|touch| touch.time);
        let ground = has_ground(engine, world).then(|| shape_on_terrain(engine, world, &filter, &growing(), direction)).flatten();
        let (hit, counts) = cast_and_count(engine, world, &filter, direction, enter, swept, Sweep::Block(&unit_frame(&frame), size), ground, |state, near| cast_shapes(near, |part, entry| filter.sees(state, part, entry), &moving, direction, None));
        charge_cast(engine, counts, crate::spatial::cost::BLOCK_MET, crate::spatial::cost::BLOCK_CROSSED, 0);
        keep_filter(engine, filter);
        hit_values(lua, engine, hit)
    })));
    members.push(("Shapecast", method(|lua, engine, world, args| {
        let size_override = optional(engine, args, 5, "Vector3", vector_arg)?;
        let frame_override = optional(engine, args, 4, "CoordinateFrame", cframe_arg)?;
        let params = params_argument(engine, args, 3, Params::Raycast)?;
        let direction = vector3(engine, args, 2)?;
        let part = object_argument(args, 1)?;
        let part = base_part(engine, part, "Shapecast argument #1 expects a BasePart")?;
        // the part's shape where it is, or where cframeOverride puts it and at sizeOverride's size
        // (WorldRoot:Shapecast's optional parameters; Roblox's reference), checked as a client checks them: a negative side of
        // sizeOverride, then the size as a Blockcast's, the direction and the frame (measured)
        let (frame, size) = {
            let state = engine.state.borrow();
            let frame = frame_override.unwrap_or_else(|| frame::affine_of(state.dom.raw_get(part, cframe_name(engine))));
            let size = match size_override {
                Some(size) => {
                    if size.x < 0.0 || size.y < 0.0 || size.z < 0.0 {
                        return raise("Invalid sizeOverride. Must contain values greater than or equal to 0.");
                    }
                    size
                }
                None => match state.dom.raw_get(part, K::Size as NameId) {
                    Some(Value::Vector3(v)) => Vec3::new(v.x, v.y, v.z),
                    _ => Vec3::ONE,
                },
            };
            (frame, size)
        };
        let filter = take_filter(engine, world, Params::Raycast, &params);
        let own = size;
        let size = grown(size, filter.margin);
        shapecast_size(size)?;
        shapecast_direction(direction)?;
        shapecast_frame(&frame)?;
        if !finite_path(frame::translation(&frame), direction) {
            return missed(lua, engine, world, filter);
        }
        let (cast, mesh_bounds) = {
            let state = engine.state.borrow();
            let mut cast = solid(&state, engine, part);
            if let Some(frame) = frame_override {
                cast.frame = unit_frame(&frame);
            }
            if size_override.is_some() || filter.margin > 0.0 {
                cast.shape = shape_of(&state, engine, part, size);
            }
            (cast, mesh_reach(&state, &cast))
        };
        // the part being cast is never hit (documented); what it holds can be
        let center = frame::translation(&cast.frame);
        let growing = || match cast.shape {
            Shape::Ball(radius) => Growing::Sphere(center, radius),
            _ => {
                let own = Solid { shape: shape_of(&engine.state.borrow(), engine, part, own), ..cast };
                Growing::Shape(Box::new([cast.polytope(), own.polytope()]))
            }
        };
        if filter.gradient != 0.0 {
            charge_query(engine, crate::spatial::cost::SHAPECAST_CALL);
            let hit = cast_growing(engine, world, &filter, &growing(), direction, Some(part), None);
            keep_filter(engine, filter);
            return hit_values(lua, engine, hit);
        }
        // (it stops at its hit as the other casts do: measured; the parts tied with the hit at a Blockcast's price, borrowed; what its
        // path meets counted by its own sweep, a ball's or a box's, as its hit is found; the walk over its swept box)
        let (middle, reach) = mesh_bounds.unwrap_or_else(|| world_reach(&cast));
        let swept = (middle + reach).is_finite().then(|| (middle.min(middle + direction) - reach, middle.max(middle + direction) + reach));
        let (bounds, path) = (Caster::shape(&cast.frame, &Corners::of_box(cast.half_extents())), Path::of(direction));
        let enter = |entry: &Entry, extra: f32| {
            // With a frame override the path can cross the caster itself. Skip it as the hit test does.
            if entry.solid.part == part { return None; }
            match cast.shape {
                Shape::Ball(radius) => ray_solid(&entry.solid, center, direction, radius + extra).map(|(t, _)| t),
                _ => bounds.meets(&entry.solid.frame, &Corners::of_box(entry.solid.half_extents() + Vec3::splat(extra)), &path).map(|touch| touch.time),
            }
        };
        let ground = has_ground(engine, world).then(|| shape_on_terrain(engine, world, &filter, &growing(), direction)).flatten();
        let moving = match cast.shape {
            Shape::Ball(radius) => Caster::ball(center, radius),
            _ => Caster::shape(&cast.frame, &cast.cast_corners()),
        };
        let (hit, counts) = cast_and_count(engine, world, &filter, direction, enter, swept, Sweep::Part(&cast), ground, |state, near| cast_shapes(near, |part, entry| filter.sees(state, part, entry), &moving, direction, Some(part)));
        let first = if matches!(cast.shape, Shape::Ball(_)) { crate::spatial::cost::SPHERE_MET } else { crate::spatial::cost::BLOCK_MET };
        charge_query(engine, crate::spatial::cost::SHAPECAST_CALL);
        charge_cast(engine, counts, first, crate::spatial::cost::BLOCK_CROSSED, crate::spatial::cost::kind::DEFAULTED);
        keep_filter(engine, filter);
        hit_values(lua, engine, hit)
    })));
    members.push(("GetPartBoundsInBox", method(|lua, engine, world, args| {
        // (the overlap queries cast their arguments from the first to the last: measured)
        let frame = frame_argument(engine, args, 1)?;
        let size = vector3(engine, args, 2)?;
        let params = params_argument(engine, args, 3, Params::Overlap)?;
        let filter = take_filter(engine, world, Params::Overlap, &params);
        // (a frame that is not finite finds nothing, rotation or position: measured; it and a side that is not finite cost a
        // client what it spends on them, cost.rs QUERY_NOT_FINITE, QUERY_SIDE_NOT_FINITE)
        if !finite_frame(&frame) {
            charge_query(engine, crate::spatial::cost::QUERY_NOT_FINITE);
            return found_nothing(lua, engine, world, filter);
        }
        if !size.is_finite() {
            charge_query(engine, crate::spatial::cost::QUERY_SIDE_NOT_FINITE);
        }
        let size = box_size(size);
        let extent = box_extent(&frame, size);
        // (a box reaching the clamp on an axis reaches everywhere: each part it lists costs a client more, cost.rs QUERY_WIDE_PART)
        let wide = extent.is_none_or(|extent| extent.cmpge(Vec3::splat(CLAMP)).any());
        let parts = overlapping(engine, world, filter, frame::translation(&frame), extent, OverlapTest::Box, |state, s| overlaps_box(&mesh_bounds(state, s).unwrap_or_else(|| bounding_box(s)), &frame, size));
        charge_query(engine, parts.len() as f64 * (crate::spatial::cost::QUERY_BOX_PART + if wide { crate::spatial::cost::QUERY_WIDE_PART } else { 0.0 }));
        parts_table(lua, engine, parts)
    })));
    members.push(("GetPartBoundsInRadius", method(|lua, engine, world, args| {
        let center = vector3(engine, args, 1)?;
        let radius = f64::from(super::camera::float_argument(lua, engine, args, 2)?);
        let params = params_argument(engine, args, 3, Params::Overlap)?;
        let filter = take_filter(engine, world, Params::Overlap, &params);
        // (a NaN radius or a position that is not finite finds nothing: measured, at what a client spends on it; an infinite
        // radius every part)
        if radius.is_nan() || !center.is_finite() {
            charge_query(engine, if center.is_finite() { crate::spatial::cost::QUERY_SIDE_NOT_FINITE } else { crate::spatial::cost::QUERY_NOT_FINITE });
            return found_nothing(lua, engine, world, filter);
        }
        let parts = overlapping(engine, world, filter, center, Some(Vec3::splat((radius as f32).max(0.0))), OverlapTest::Radius, |state, s| bounds_overlap_sphere(&mesh_bounds(state, s).unwrap_or(*s), center, radius as f32));
        // (a radius reaching the clamp reaches everywhere, an infinite one too: cost.rs QUERY_WIDE_PART)
        let wide = !((radius as f32) < CLAMP);
        charge_query(engine, parts.len() as f64 * (crate::spatial::cost::QUERY_RADIUS_PART + if wide { crate::spatial::cost::QUERY_WIDE_PART } else { 0.0 }));
        parts_table(lua, engine, parts)
    })));
    members.push(("GetPartsInPart", method(|lua, engine, world, args| {
        // (its part checked before its params are cast: measured)
        let part = object_argument(args, 1)?;
        let part = base_part(engine, part, "Part parameter must be BasePart")?;
        let params = params_argument(engine, args, 2, Params::Overlap)?;
        if engine.reflection.is_a(engine.state.borrow().dom.at(part).class, "Terrain") {
            return raise("GetPartsInPart does not support Terrain.");
        }
        let filter = take_filter(engine, world, Params::Overlap, &params);
        let query = solid(&engine.state.borrow(), engine, part);
        // (its walk over the part's world box grown a little: PART_QUERY_GROWTH)
        let (center, extent) = match query.shape {
            Shape::Ball(radius) => (frame::translation(&query.frame), Some(Vec3::splat(radius))),
            _ => (frame::translation(&query.frame), box_extent(&query.frame, query.half_extents() * 2.0)),
        };
        let extent = extent.map(|extent| extent + Vec3::splat(PART_QUERY_GROWTH));
        // (its own fitted prices cover its walk: QUERY_PART_EXACT, QUERY_PART_SIZE; not measured apart; each part met as its own
        // shape, a wedge's too: overlaps_part)
        // The cylinder-box search normalizes the axis in double precision. Using the
        // float-normalized grid frame first moves the cutoff (query_part_overlap).
        let cylinder = |state: &State, mut solid: Solid| {
            let frame = frame::affine_of(state.dom.raw_get(solid.part, cframe_name(engine)));
            solid.frame.matrix3.x_axis = frame.matrix3.x_axis;
            solid
        };
        let exact = if matches!(query.shape, Shape::Cylinder(..)) { cylinder(&engine.state.borrow(), query) } else { query };
        let parts = overlapping(engine, world, filter, center, extent, OverlapTest::Geometry, |state, s| {
            if s.part == part { return false; }
            match (s.shape, query.shape) {
                (Shape::Cylinder(..), Shape::Box(_) | Shape::Truss(_)) => overlaps_part(&cylinder(state, *s), &query),
                (Shape::Box(_) | Shape::Truss(_), Shape::Cylinder(..)) => overlaps_part(s, &exact),
                _ => overlaps_part(s, &query),
            }
        });
        // (its own work grows with the query part's box: cost.rs QUERY_PART_SIZE)
        let box_size = query.half_extents() * 2.0;
        let area = 2.0 * (box_size.x * box_size.y + box_size.y * box_size.z + box_size.z * box_size.x);
        charge_query(engine, parts.len() as f64 * crate::spatial::cost::QUERY_PART_EXACT + f64::from(area.max(0.0)).sqrt() * crate::spatial::cost::QUERY_PART_SIZE);
        parts_table(lua, engine, parts)
    })));
    members.push(("FindPartOnRay", method(|lua, engine, world, args| find_part_on_ray(lua, engine, world, args, false, false))));
    members.push(("FindPartOnRayWithIgnoreList", method(|lua, engine, world, args| find_part_on_ray(lua, engine, world, args, true, false))));
    members.push(("FindPartOnRayWithWhitelist", method(|lua, engine, world, args| find_part_on_ray(lua, engine, world, args, true, true))));
    let mut behaviors = engine.behaviors.borrow_mut();
    for (member, function) in members {
        if let Some(name) = engine.reflection.name_id(member) {
            behaviors.add_method(world_root, name, function);
        }
    }
}
