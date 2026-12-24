//! What the crate `motion` has of `world::physics::terrain`, which itself is in `engine`

use super::*;
use crate::Engine;
use crate::NameId;
use crate::State;
use crate::world::gravity::Body;
use crate::world::gravity;
use crate::world::terrain::CELL;
use crate::world::terrain::CHUNK;
use crate::world::terrain_surface;
use glam::IVec3;
use glam::Mat3;
use glam::Vec3;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::sync::Arc;
use super::super::body::Collider;
use super::super::body::FloorGeometry;
use super::super::broad::Bounds;
use super::super::broad::Broad;
use super::super::collide::Hull;
use super::super::collide::Pose;
use super::super::collide::Shape;
use super::super::collision_filter;
use super::super::contact::Material;
use super::super::humanoid;

/// Cells along a side of a unit, the part of a chunk that is built at a time, and the units along a chunk's
#[doc(hidden)]
pub const UNIT: i32 = 4;
#[doc(hidden)]
pub const UNITS: i32 = CHUNK / UNIT;
/// How far past its cells ground can lie (2 studs, over a full cell), and the reach of what wakes a neighbour, with room for rounding
#[doc(hidden)]
pub const REACH: f32 = 2.5;
/// How much further from every body, a sleeping one too, ground that is built is kept: what walks to and fro builds nothing twice
const KEPT: f32 = CELL * CHUNK as f32;
/// The most layers of cells behind a face that its piece of ground reaches into: the deeper it is, the faster what still comes out where
/// it went in
const BACKING: i32 = 3;
/// The steps between two looks for ground to give up
const LOOK: u32 = 60;
#[doc(hidden)]
pub const GRASS: usize = 2;

/// The place in [`Built::units`] of a unit of a chunk
#[doc(hidden)]
pub fn unit(at: IVec3) -> u32 { ((at.x * UNITS + at.y) * UNITS + at.z) as u32 }

/// The solid between a face and a point behind it; none when the point lies in or before the face's plane
fn pyramid(face: &[Vec3], tip: Vec3) -> Option<Hull> {
    let normal = (face[1] - face[0]).cross(face[2] - face[0]).normalize_or_zero();
    if normal.dot(face[0] - tip) < 0.01 { return None; }
    let n = face.len() as u32;
    let mut sides = vec![(0..n).collect::<Vec<_>>()];
    sides.extend((0..n).map(|i| vec![(i + 1) % n, i, n]));
    let mut vertices = face.to_vec();
    vertices.push(tip);
    Hull::new(vertices.clone(), sides).or_else(|| Hull::from_points(&vertices))
}

/// The solid between a face over `cells` cells and the same face deeper and half a cell wider on every side: down to the centres of the
/// last of the `backing` layers behind it
fn widening(face: &[Vec3], up: Vec3, cells: Vec3, backing: i32) -> Option<Hull> {
    let normal = (face[1] - face[0]).cross(face[2] - face[0]).normalize_or_zero();
    if normal.dot(up).abs() < 0.01 { return None; }
    let n = face.len() as u32;
    let middle = up * face.iter().map(|v| v.dot(up)).sum::<f32>() / n as f32;
    let depth = (face.iter().map(|v| v.dot(up)).fold(f32::INFINITY, f32::min) + CELL * backing as f32).max(CELL);
    let mut sides = vec![(0..n).collect::<Vec<_>>(), (n..n * 2).rev().collect()];
    sides.extend((0..n).map(|i| { let j = (i + 1) % n; vec![j, i, i + n, j + n] }));
    let vertices: Vec<_> = face.iter().copied().chain(face.iter().map(|&v| v + (v - middle) / cells - up * depth)).collect();
    Hull::new(vertices.clone(), sides).or_else(|| Hull::from_points(&vertices))
}

/// The solid between a level rectangle, `depth` from its cells' centres, and those: for ground with none behind it. Each side leans in by
/// a stud, so what slides over two of them meets no side.
fn closing(face: &[Vec3; 4], up: Vec3, depth: f32) -> Option<Hull> {
    if depth < 0.01 { return None; }
    let middle = up * depth;
    let sides = vec![vec![0, 1, 2, 3], vec![7, 6, 5, 4], vec![1, 0, 4, 5], vec![2, 1, 5, 6], vec![3, 2, 6, 7], vec![0, 3, 7, 4]];
    let vertices: Vec<_> = face.iter().copied().chain(face.iter().map(|&v| v - (v - middle).signum() * (v - middle).abs().min(Vec3::ONE) - middle)).collect();
    Hull::new(vertices.clone(), sides).or_else(|| Hull::from_points(&vertices))
}

/// The two axes across a direction
fn across(towards: IVec3) -> (IVec3, IVec3) {
    let IVec3 { x, y, z } = towards.abs();
    (IVec3::new(z, x, y), IVec3::new(y, z, x))
}

/// The level faces of one unit that lie in one plane, a bit for each cell. Joined into rectangles, they leave no seams for what slides
/// over them to catch on.
struct Level {
    towards: IVec3,
    layer: i32,
    height: f32,
    name: EnumItemId,
    /// How many layers of cells behind them are solid
    backing: i32,
    pub rows: [u8; UNIT as usize],
}

/// Takes the set bits out as rectangles, each given by its first and last row and bit
#[doc(hidden)]
pub fn rectangles(mut rows: [u8; UNIT as usize], mut visit: impl FnMut((i32, i32), (i32, i32))) {
    for row in 0..rows.len() {
        while rows[row] != 0 {
            let from = rows[row].trailing_zeros();
            let width = (rows[row] >> from).trailing_ones();
            let mask = (((1_u32 << width) - 1) << from) as u8;
            let mut end = row;
            while end < rows.len() && rows[end] & mask == mask {
                rows[end] &= !mask;
                end += 1;
            }
            visit((row as i32, from as i32), (end as i32 - 1, (from + width) as i32 - 1));
        }
    }
}

/// Methods of `Ranges` that need what only this crate and those above it have
#[doc(hidden)]
pub trait RangesInMotion: ::core::marker::Sized {
    /// Adds the units whose ground can lie between `lo` and `hi`
    fn add(&mut self, lo: Vec3, hi: Vec3);
    /// Visits the chunks with a cell in the boxes added, each with a bit for every unit of it that lies in one, and forgets the boxes.
    /// Boxes that overlap are joined along each row first: a chunk comes back only where they cut it differently, never once a box.
    fn take(&mut self, voxels: &Voxels, visit: impl FnMut(IVec3, u64));
}

impl RangesInMotion for Ranges {
    fn add(&mut self, lo: Vec3, hi: Vec3) {
        if !lo.is_finite() || !hi.is_finite() { return; }
        let most = i32::MAX / UNIT;
        let at = |p: Vec3| (p / (CELL * UNIT as f32)).floor().as_ivec3().clamp(IVec3::splat(-most - 1), IVec3::splat(most));
        let range = (at(lo - REACH), at(hi + REACH));
        if self.seen.insert(range) { self.boxes.push(range); }
    }

    fn take(&mut self, voxels: &Voxels, mut visit: impl FnMut(IVec3, u64)) {
        let chunks = |lo: i32, hi: i32| lo.div_euclid(UNITS)..=hi.div_euclid(UNITS);
        let many = |&(lo, hi): &(IVec3, IVec3)| (hi.as_dvec3() - lo.as_dvec3() + f64::from(UNITS)).element_product() > voxels.held().len() as f64 * f64::from(UNITS.pow(3));
        // (a box of more chunks than hold a cell goes by the rows of those)
        let mut held: FxHashMap<(i32, i32), Vec<i32>> = FxHashMap::default();
        if self.boxes.iter().any(many) { for at in voxels.held() { held.entry((at.y, at.z)).or_default().push(at.x); } }
        for range in &self.boxes {
            let &(lo, hi) = range;
            let bits = |chunk: i32, lo: i32, hi: i32| (0..UNITS).filter(|i| (lo..=hi).contains(&(chunk * UNITS + i))).fold(0_u16, |bits, i| bits | 1 << i);
            let mut row = |y: i32, z: i32| {
                let (up, along) = (bits(y, lo.y, hi.y), bits(z, lo.z, hi.z));
                let across = (0..UNITS).filter(|i| up >> i & 1 == 1).fold(0, |all, i| all | along << (i * UNITS));
                self.rows.push(Row { y, z, across, from: lo.x, to: hi.x });
            };
            if many(range) {
                for &(y, z) in held.keys() { if chunks(lo.y, hi.y).contains(&y) && chunks(lo.z, hi.z).contains(&z) { row(y, z); } }
            } else {
                for y in chunks(lo.y, hi.y) { for z in chunks(lo.z, hi.z) { row(y, z); } }
            }
        }
        self.seen.clear();
        self.boxes.clear();
        self.rows.sort_unstable();
        self.rows.dedup_by(|next, row| {
            let joined = (next.y, next.z, next.across) == (row.y, row.z, row.across) && next.from <= row.to + 1;
            if joined { row.to = row.to.max(next.to); }
            joined
        });
        for &Row { y, z, across, from, to } in &self.rows {
            let mut chunk = |x: i32| {
                let units = (0..UNITS).filter(|i| (from..=to).contains(&(x * UNITS + i))).fold(0, |all, i| all | u64::from(across) << (i * UNITS * UNITS));
                visit(IVec3::new(x, y, z), units);
            };
            if let Some(row) = held.get(&(y, z)) {
                for &x in row { if chunks(from, to).contains(&x) { chunk(x); } }
            } else if held.is_empty() {
                for x in chunks(from, to) { if voxels.holds(IVec3::new(x, y, z)) { chunk(x); } }
            }
        }
        self.rows.clear();
    }
}

/// Methods of `Ground` that need what only this crate and those above it have
#[doc(hidden)]
pub trait GroundInMotion: ::core::marker::Sized {
    /// Whether the Terrain collides with other groups than its ground was built for
    fn refiltered(&self, engine: &Engine, state: &State, group: NameId) -> bool;
    /// A rig that no controller here drives looks for a floor `reach` below its root and `side` to every side of it. What is not built
    /// there is from the next step on.
    fn ask(&mut self, voxels: &Voxels, root: InstanceId, at: Vec3, reach: f32, side: f32);
}

impl GroundInMotion for Ground {
    fn refiltered(&self, engine: &Engine, state: &State, group: NameId) -> bool {
        let Some(part) = self.part.filter(|_| !self.built.is_empty()) else { return false };
        let masks = crate::services::physics::contact_masks(engine, state, engine.world().workspace);
        collision_filter(state, part, group, &masks) != (self.flags.0, self.flags.1)
    }

    fn ask(&mut self, voxels: &Voxels, root: InstanceId, at: Vec3, reach: f32, side: f32) {
        if voxels.is_empty() { return; }
        let (lo, hi) = (at - Vec3::new(side, reach, side), at + side);
        self.asked.insert(root, (lo, hi));
        self.ranges.add(lo, hi);
        let built = &self.built;
        let mut wanted = false;
        self.ranges.take(voxels, |at, units| wanted |= built.get(&at).map_or(0, |built| built.units) & units != units);
        self.wanted |= wanted;
    }
}

/// Methods of `Physics` that need what only this crate and those above it have
pub(crate) trait PhysicsInMotion: ::core::marker::Sized {
    /// Before a step moves anything: builds what changed of the ground built before, and new ground under what sleeps where cells
    /// changed, and gives up what nothing is near any more. Whether any did.
    fn update_terrain(&mut self, engine: &Engine, state: &State, setup: &gravity::Setup) -> bool;
    /// Builds the ground that what moves can reach in the next `dt` and is not there yet, from its velocity and `gravity` or as `prepare`
    /// predicted; whether there was any. It was there all along for what sleeps, so it wakes nothing.
    fn cover_ground(&mut self, state: &State, setup: &gravity::Setup, dt: f32, gravity: Option<Vec3>) -> bool;
    /// Adds what the shapes of a body that can move pass on their way, `reach` wider on every side
    fn around(&self, id: BodyId, moved: Vec3, reach: f32, ranges: &mut Ranges);
    /// Adds what the rigs' floor sensors reach in `dt`
    fn under_rigs(&self, state: &State, dt: f32, reach: f32, ranges: &mut Ranges);
    /// Builds the units named of each chunk, those that are there already again; whether there were any. `edited`: what they touch wakes.
    fn build(&mut self, state: &State, setup: &gravity::Setup, chunks: FxHashMap<IVec3, u64>, edited: bool) -> bool;
    /// The surface of a unit's cells as a fixed body; none when they have none
    fn build_unit(&mut self, state: &State, setup: &gravity::Setup, part: InstanceId, at: IVec3) -> Option<BodyId>;
}

impl PhysicsInMotion for Physics {
    fn update_terrain(&mut self, engine: &Engine, state: &State, setup: &gravity::Setup) -> bool {
        let voxels = &state.terrain;
        let last = std::mem::replace(&mut self.terrain.version, voxels.version());
        if voxels.is_empty() && self.terrain.built.is_empty() { return false; }
        let workspace = engine.world().workspace;
        let class = self.terrain.class;
        let find = || state.dom.at(workspace).children.iter().copied().find(|&child| Some(state.dom.at(child).class) == class);
        let Some(part) = self.terrain.part.or_else(find) else { return false };
        self.terrain.part = Some(part);
        let masks = crate::services::physics::contact_masks(engine, state, workspace);
        let (group, mask) = collision_filter(state, part, self.names.group, &masks);
        let (can_touch, interested) = self.events.flags(state, part);
        let flags = (group, mask, can_touch, interested);
        let mut stale: FxHashMap<IVec3, u64> = FxHashMap::default();
        let edited = last != voxels.version();
        if flags != std::mem::replace(&mut self.terrain.flags, flags) {
            stale.extend(self.terrain.built.iter().map(|(&at, built)| (at, built.units)));
        } else if edited {
            stale.extend(self.terrain.built.iter().filter(|(at, built)| voxels.surroundings(**at) != built.cells).map(|(&at, built)| (at, built.units)));
        }
        let mut ranges = std::mem::take(&mut self.terrain.ranges);
        if edited {
            for id in 0..self.bodies.meta.len() { if self.sleep.sleeping(id) { self.around(id, Vec3::ZERO, 0.0, &mut ranges); } }
            self.under_rigs(state, 0.0, 0.0, &mut ranges);
            ranges.take(voxels, |at, units| if voxels.surroundings(at).is_some_and(|version| version > last) { *stale.entry(at).or_default() |= units; });
        }
        if std::mem::take(&mut self.terrain.wanted) {
            for &(lo, hi) in self.terrain.asked.values() { ranges.add(lo, hi); }
            let built = &self.terrain.built;
            ranges.take(voxels, |at, units| {
                let missing = units & !built.get(&at).map_or(0, |built| built.units);
                if missing != 0 { *stale.entry(at).or_default() |= missing; }
            });
        }
        let mut changed = self.build(state, setup, stale, true);
        self.terrain.steps += 1;
        if self.terrain.steps >= LOOK {
            self.terrain.steps = 0;
            for id in 0..self.bodies.meta.len() { self.around(id, Vec3::ZERO, KEPT, &mut ranges); }
            self.under_rigs(state, 0.0, KEPT, &mut ranges);
            for (_, (lo, hi)) in self.terrain.asked.drain() { ranges.add(lo - KEPT, hi + KEPT); }
            let mut kept: FxHashMap<IVec3, u64> = FxHashMap::default();
            ranges.take(voxels, |at, units| *kept.entry(at).or_default() |= units);
            // (a rider keeps the ground it is linked to until it lets go)
            let linked: FxHashSet<BodyId> = self.bodies.meta.iter().filter(|m| m.valid).filter_map(|m| m.support).collect();
            let mut left = Vec::new();
            self.terrain.built.retain(|at, built| {
                let kept = kept.get(at).copied().unwrap_or(0);
                built.units &= kept | built.bodies.iter().filter(|(_, id)| linked.contains(id)).fold(0, |all, (unit, _)| all | 1 << unit);
                let units = built.units;
                built.bodies.retain(|&(unit, id)| { let stays = units >> unit & 1 == 1; if !stays { left.push(id); } stays });
                units != 0
            });
            left.sort_unstable();
            changed |= !left.is_empty();
            for id in left { self.drop_ground(id); }
        }
        self.terrain.ranges = ranges;
        if changed { self.ground_built(); }
        changed
    }

    fn cover_ground(&mut self, state: &State, setup: &gravity::Setup, dt: f32, gravity: Option<Vec3>) -> bool {
        let voxels = &state.terrain;
        if self.terrain.part.is_none() || voxels.is_empty() { return false; }
        let mut ranges = std::mem::take(&mut self.terrain.ranges);
        for &id in &self.bodies.awake {
            if let Some((moved, turned)) = Broad::motion(&self.bodies, id, dt, gravity) { self.around(id, moved, turned, &mut ranges); }
        }
        self.under_rigs(state, dt, 0.0, &mut ranges);
        let mut missing: FxHashMap<IVec3, u64> = FxHashMap::default();
        let built = &self.terrain.built;
        ranges.take(voxels, |at, units| {
            let units = units & !built.get(&at).map_or(0, |built| built.units);
            if units != 0 { *missing.entry(at).or_default() |= units; }
        });
        self.terrain.ranges = ranges;
        let changed = self.build(state, setup, missing, false);
        if changed { self.ground_built(); }
        changed
    }

    fn around(&self, id: BodyId, moved: Vec3, reach: f32, ranges: &mut Ranges) {
        if !self.bodies.live(id) || self.bodies.inv_mass[id] == 0.0 { return; }
        for shape in &self.bodies.shapes[self.bodies.meta[id].shapes.clone()] {
            let Bounds { lo, hi } = Bounds::of_collider(shape).swept(moved, reach);
            ranges.add(lo, hi);
        }
    }

    fn under_rigs(&self, state: &State, dt: f32, reach: f32, ranges: &mut Ranges) {
        humanoid::sensors(state, |root, down, side, walk| {
            let (Some(pose), Some(id)) = (self.bodies.endpoint_pose(root), self.bodies.find(root)) else { return };
            let here = Bounds { lo: pose.pos - Vec3::new(side, down, side), hi: pose.pos + side };
            let moved = if dt > 0.0 { self.bodies.meta[id].predicted.moved } else { Vec3::ZERO };
            // (it can start to walk within the step)
            let Bounds { lo, hi } = here.swept(moved, reach).join(here.swept(walk * dt, reach));
            ranges.add(lo, hi);
        });
    }

    fn build(&mut self, state: &State, setup: &gravity::Setup, chunks: FxHashMap<IVec3, u64>, edited: bool) -> bool {
        let Some(part) = self.terrain.part else { return false };
        // (what fell asleep at the end of the last step is not filed as resting yet)
        if edited && !chunks.is_empty() { self.broad.sleeping_changed(&self.bodies, &mut self.sleep); }
        let mut chunks: Vec<_> = chunks.into_iter().collect();
        chunks.sort_unstable_by_key(|(at, _)| at.to_array());
        for &(at, units) in &chunks {
            let mut built = self.terrain.built.remove(&at).unwrap_or_default();
            for (_, id) in built.bodies.extract_if(.., |(unit, _)| units >> *unit & 1 == 1) {
                self.edited_around(id);
                self.sleep_changed |= self.sleep.wake(&mut self.bodies, id, &mut self.events);
                self.drop_ground(id);
            }
            built.cells = state.terrain.surroundings(at);
            if built.cells.is_none() { continue; }
            built.units |= units;
            for x in 0..UNITS { for y in 0..UNITS { for z in 0..UNITS {
                let place = unit(IVec3::new(x, y, z));
                if units >> place & 1 == 0 { continue; }
                let Some(id) = self.build_unit(state, setup, part, at * UNITS + IVec3::new(x, y, z)) else { continue };
                if edited { self.edited_around(id); }
                built.bodies.push((place, id));
            } } }
            self.terrain.built.insert(at, built);
        }
        self.events.changed_parts.sort_unstable();
        self.events.changed_parts.dedup();
        !chunks.is_empty()
    }

    fn build_unit(&mut self, state: &State, setup: &gravity::Setup, part: InstanceId, at: IVec3) -> Option<BodyId> {
        let voxels = &state.terrain;
        let (group, mask, can_touch, interested) = self.terrain.flags;
        let serial = state.dom.at(part).serial;
        let entered = if can_touch { crate::world::broadphase::entered_at(state, part) } else { 0 };
        let middle = (at.as_vec3() + 0.5) * (CELL * UNIT as f32);
        let mut radius = 0.0_f32;
        self.pieces.clear();
        let pieces = &mut self.pieces.colliders;
        let mut push = |name: EnumItemId, pos: Vec3, hull: Hull| {
            let (pose, from_body) = (Pose { pos, rot: Mat3::IDENTITY }, Pose { pos: pos - middle, rot: Mat3::IDENTITY });
            let (lo, hi) = hull.vertices().iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), &v| (lo.min(v), hi.max(v)));
            let (centre, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
            radius = radius.max((from_body.pos + centre).length() + half.length());
            pieces.push(Collider { body: 0, part, serial, entered, part_index: 0, shape: Shape::Hull { hull: Arc::new(hull), scale: Vec3::ONE },
                floor_geometry: FloorGeometry::Terrain(name), local: Pose::IDENTITY, from_body, pose, centre, half, group, mask,
                material: Material::from_properties(gravity::material_properties(setup, name)), collidable: true, can_touch, interested, deferred_mesh: false });
        };
        let mut levels: Vec<Level> = Vec::new();
        let grass = self.terrain.materials.get(GRASS).copied().flatten();
        for x in 0..UNIT { for y in 0..UNIT { for z in 0..UNIT {
            let local = IVec3::new(x, y, z);
            let cell = (at * UNIT + local).as_i64vec3();
            let held = voxels.at(cell).material;
            let base = voxels.slot(held).map_or(held, |slot| slot.base);
            // (a slot nothing set is Grass, as ReadVoxels has it)
            let Some(name) = self.terrain.materials.get(usize::from(base)).copied().flatten().or(grass) else { continue };
            terrain_surface::faces(voxels, cell, |towards, face| {
                let (side, other) = across(towards);
                let solid = |a: i32, b: i32, down: i32| terrain_surface::solid(voxels.at(cell + (side * a + other * b - towards * down).as_i64vec3()));
                let corners = face.corners();
                let up = towards.as_vec3();
                let backing = (1..=BACKING).take_while(|&down| (-1..=1).all(|a| (-1..=1).all(|b| solid(a, b, down)))).count() as i32;
                let height = corners[0].dot(up);
                let square = |v: &Vec3| v.dot(up) == height && v.dot(side.as_vec3()).abs() == CELL * 0.5 && v.dot(other.as_vec3()).abs() == CELL * 0.5;
                if corners.len() == 4 && corners.iter().all(square) {
                    let layer = local.dot(towards);
                    let level = levels.iter().position(|l| (l.towards, l.layer, l.height, l.name, l.backing) == (towards, layer, height, name, backing)).unwrap_or_else(|| {
                        levels.push(Level { towards, layer, height, name, backing, rows: [0; UNIT as usize] });
                        levels.len() - 1
                    });
                    levels[level].rows[local.dot(side) as usize] |= 1 << local.dot(other);
                    return;
                }
                let hull = if backing > 0 {
                    widening(corners, up, Vec3::ONE, backing)
                } else {
                    pyramid(corners, if solid(0, 0, 1) { up * -CELL } else { Vec3::ZERO })
                };
                if let Some(hull) = hull { push(name, terrain_surface::centre(cell), hull); }
            });
        } } }
        for Level { towards, layer, height, name, backing, rows } in levels {
            let up = towards.as_vec3();
            let (side, other) = across(towards);
            let low = at.as_i64vec3() * i64::from(UNIT) + (towards * layer).as_i64vec3();
            let place = |(a, b): (i32, i32)| terrain_surface::centre(low + (side * a + other * b).as_i64vec3());
            rectangles(rows, |from, to| {
                let (a, b) = (side.as_vec3(), other.as_vec3());
                let (lo, hi) = (place(from), place(to));
                let cells = side * (to.0 - from.0 + 1) + other * (to.1 - from.1 + 1) + towards.abs();
                let (a, b) = (a * a.dot(cells.as_vec3()) * CELL * 0.5, b * b.dot(cells.as_vec3()) * CELL * 0.5);
                let top = up * height;
                let face = [top - a - b, top + a - b, top + a + b, top - a + b];
                if let Some(hull) = if backing > 0 { widening(&face, up, cells.as_vec3(), backing) } else { closing(&face, up, height) } { push(name, (lo + hi) * 0.5, hull); }
            });
        }
        if pieces.is_empty() { return None; }
        let count = pieces.len();
        self.pieces.masses.push((1.0, Mat3::IDENTITY, Vec3::ZERO));
        self.pieces.poses.push(Pose::IDENTITY);
        self.pieces.ranges.push(0..count);
        let mass = Body { mass: 1.0, centre: middle, inertia: Mat3::IDENTITY };
        let id = self.bodies.install(None, state.dom.at(part).parent?, &[part], mass, Some(part), &mut self.pieces);
        self.bodies.by_part[part.index as usize] = None;
        self.bodies.meta[id].radius = radius;
        self.bodies.notice(id, rows::BodyChangeKind::Added);
        if self.aero.len() <= id { self.aero.resize(id + 1, None); }
        self.aero[id] = None;
        self.sleep.reserve(self.bodies.meta.len());
        self.broad.reserve(self.bodies.shapes.len());
        self.broad.fixed_body(&self.bodies, id);
        Some(id)
    }
}
