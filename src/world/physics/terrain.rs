//! The Terrain's cells as solid ground: the surface of each unit of 4³ cells that something can reach (world/terrain_surface.rs) is one
//! fixed body of convex pieces, each a face of the surface closed off inside the ground. A unit is built once the sweep of a body's
//! shapes or a rig's floor sensor comes to it, before a step looks for contacts, and again when a cell in or beside its chunk changes,
//! or the material a slot gives its cells, so an edit is felt on the next step, as in Studio (0.751: a ray meets a fill after the next
//! PostSimulation and not before). One that nothing is near any more, awake or asleep, is given up.
//!
//! The Terrain's `find` stays none: a part joined to it is held as before, and its Size box stops nothing.
use std::sync::Arc;
use glam::{IVec3, Mat3, Vec3};
use rustc_hash::{FxHashMap, FxHashSet};
use crate::{ClassId, Engine, InstanceId, NameId, Reflection, State, reflection::EnumItemId};
use crate::world::{gravity::{self, Body}, terrain::{CELL, CHUNK, MATERIALS, Voxels}, terrain_surface};
use super::{Physics, body::{BodyId, Collider, FloorGeometry}, broad::{Bounds, Broad}, humanoid, collide::{Hull, Pose, Shape}, collision_filter, contact::Material, rows};

/// Cells along a side of a unit, the part of a chunk that is built at a time, and the units along a chunk's
const UNIT: i32 = 4;
const UNITS: i32 = CHUNK / UNIT;
/// How far past its cells ground can lie (2 studs, over a full cell), and the reach of what wakes a neighbour, with room for rounding
const REACH: f32 = 2.5;
/// How much further from every body, a sleeping one too, ground that is built is kept: what walks to and fro builds nothing twice
const KEPT: f32 = CELL * CHUNK as f32;
/// The most layers of cells behind a face that its piece of ground reaches into: the deeper it is, the faster what still comes out where
/// it went in
const BACKING: i32 = 3;
/// The steps between two looks for ground to give up
const LOOK: u32 = 60;
const GRASS: usize = 2;

/// What of a chunk is built
#[derive(Default)]
struct Built {
    /// [`Voxels::surroundings`] when it was
    cells: Option<u64>,
    /// A bit for each unit built, those with no surface too ([`unit`])
    units: u64,
    bodies: Vec<(u32, BodyId)>,
}

pub(in crate::world) struct Ground {
    class: Option<ClassId>,
    /// The Workspace's Terrain, once cells were found in it: it can't leave
    part: Option<InstanceId>,
    materials: Vec<Option<EnumItemId>>,
    built: FxHashMap<IVec3, Built>,
    /// [`Voxels::version`] at the last look at what is built
    version: u64,
    /// The Terrain's collision group and mask, and its CanTouch and Touched listener, as the pieces have them
    flags: (u32, u32, bool, bool),
    /// The steps since the last look for ground to give up
    steps: u32,
    ranges: Ranges,
    /// Where the rigs that no controller here drives look for a floor, by their roots, and whether ground there is still to build
    asked: FxHashMap<InstanceId, (Vec3, Vec3)>,
    wanted: bool,
}

/// The place in [`Built::units`] of a unit of a chunk
fn unit(at: IVec3) -> u32 { ((at.x * UNITS + at.y) * UNITS + at.z) as u32 }

/// A row of units along x through the chunks at `y` and `z`: which of their 4 by 4 rows, a bit for each, and from where to where
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Row { y: i32, z: i32, across: u16, from: i32, to: i32 }

/// The boxes of units around bodies, each once however many bodies share it
#[derive(Default)]
struct Ranges {
    seen: FxHashSet<(IVec3, IVec3)>,
    boxes: Vec<(IVec3, IVec3)>,
    rows: Vec<Row>,
}

impl Ranges {
    /// Adds the units whose ground can lie between `lo` and `hi`
    fn add(&mut self, lo: Vec3, hi: Vec3) {
        if !lo.is_finite() || !hi.is_finite() { return; }
        let most = i32::MAX / UNIT;
        let at = |p: Vec3| (p / (CELL * UNIT as f32)).floor().as_ivec3().clamp(IVec3::splat(-most - 1), IVec3::splat(most));
        let range = (at(lo - REACH), at(hi + REACH));
        if self.seen.insert(range) { self.boxes.push(range); }
    }

    /// Visits the chunks with a cell in the boxes added, each with a bit for every unit of it that lies in one, and forgets the boxes.
    /// Boxes that overlap are joined along each row first: a chunk comes back only where they cut it differently, never once a box.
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

impl Ground {
    pub fn new(r: &Reflection) -> Self {
        Self { class: r.class_id("Terrain"), part: None, materials: MATERIALS.iter().map(|name| r.enum_item("Material", name)).collect(), built: FxHashMap::default(),
            version: 0, flags: Default::default(), steps: 0, ranges: Ranges::default(), asked: FxHashMap::default(), wanted: false }
    }

    /// Whether a cell changed since the last look at the ground, or a rig asks for more of it: a step is due though nothing moves
    pub fn changed(&self, voxels: &Voxels) -> bool { self.version != voxels.version() || self.wanted }

    /// Whether the Terrain collides with other groups than its ground was built for
    pub fn refiltered(&self, engine: &Engine, state: &State, group: NameId) -> bool {
        let Some(part) = self.part.filter(|_| !self.built.is_empty()) else { return false };
        let masks = crate::services::physics::contact_masks(engine, state, engine.world().workspace);
        collision_filter(state, part, group, &masks) != (self.flags.0, self.flags.1)
    }

    /// A rig that no controller here drives looks for a floor `reach` below its root and `side` to every side of it. What is not built
    /// there is from the next step on.
    pub fn ask(&mut self, voxels: &Voxels, root: InstanceId, at: Vec3, reach: f32, side: f32) {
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

impl Physics {
    /// Before a step moves anything: builds what changed of the ground built before, and new ground under what sleeps where cells
    /// changed, and gives up what nothing is near any more. Whether any did.
    pub(super) fn update_terrain(&mut self, engine: &Engine, state: &State, setup: &gravity::Setup) -> bool {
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

    /// Builds the ground that what moves can reach in the next `dt` and is not there yet, from its velocity and `gravity` or as `prepare`
    /// predicted; whether there was any. It was there all along for what sleeps, so it wakes nothing.
    pub(super) fn cover_ground(&mut self, state: &State, setup: &gravity::Setup, dt: f32, gravity: Option<Vec3>) -> bool {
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

    /// Adds what the shapes of a body that can move pass on their way, `reach` wider on every side
    fn around(&self, id: BodyId, moved: Vec3, reach: f32, ranges: &mut Ranges) {
        if !self.bodies.live(id) || self.bodies.inv_mass[id] == 0.0 { return; }
        for shape in &self.bodies.shapes[self.bodies.meta[id].shapes.clone()] {
            let Bounds { lo, hi } = Bounds::of_collider(shape).swept(moved, reach);
            ranges.add(lo, hi);
        }
    }

    /// Adds what the rigs' floor sensors reach in `dt`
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

    fn ground_built(&mut self) {
        self.contacts.finish_edits();
        self.sleep.reserve(self.bodies.meta.len());
        self.broad.reserve(self.bodies.shapes.len());
        self.islands.begin(self.bodies.meta.len(), &[]);
        self.broad.sleeping_changed(&self.bodies, &mut self.sleep);
    }

    fn drop_ground(&mut self, id: BodyId) {
        let shapes = self.bodies.meta[id].shapes.clone();
        self.contacts.invalidate(shapes.clone());
        self.broad.remove(shapes);
        self.bodies.notice(id, rows::BodyChangeKind::Removed);
        self.bodies.retire(id, false);
    }

    /// Builds the units named of each chunk, those that are there already again; whether there were any. `edited`: what they touch wakes.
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

    /// The surface of a unit's cells as a fixed body; none when they have none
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

    /// Wakes what sleeps against ground that comes or goes. What only overlaps it sleeps on, and its touches are looked at again
    fn edited_around(&mut self, id: BodyId) {
        self.broad.wake.clear();
        self.broad.wake_neighbours(&self.bodies, id);
        for &other in &self.broad.wake { self.sleep_changed |= self.sleep.wake(&mut self.bodies, other, &mut self.events); }
        if !self.events.listening() { return; }
        let (bodies, sleep, events) = (&self.bodies, &self.sleep, &mut self.events);
        self.broad.resting_parts(bodies, id, |part| {
            if bodies.find(part).is_some_and(|body| sleep.sleeping(body)) && events.changed_parts.last() != Some(&part) {
                events.invalidate(part);
                events.changed_parts.push(part);
            }
        });
    }
}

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
    rows: [u8; UNIT as usize],
}

/// Takes the set bits out as rectangles, each given by its first and last row and bit
fn rectangles(mut rows: [u8; UNIT as usize], mut visit: impl FnMut((i32, i32), (i32, i32))) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Options, RunContext, lua, world::tests::run};

    fn check(case: &str) {
        check_on(&[RunContext::Server, RunContext::Client], case);
    }

    fn check_on(sides: &[RunContext], case: &str) {
        for &run_context in sides {
            let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context, local_player: false, ..Options::default() }).unwrap();
            let vm = mlua::Lua::new();
            lua::start(&vm, &engine).unwrap();
            run(&vm, &engine, &format!(r#"
                local terrain, V, M = workspace.Terrain, Vector3.new, Enum.Material
                local post = game:GetService("RunService").PostSimulation
                local function frames(n) for _ = 1, n do post:Wait() end end
                local function part(name, position, size, velocity)
                    local p = Instance.new("Part")
                    p.Name, p.Size, p.CFrame, p.Parent = name, size or V(2, 2, 2), CFrame.new(position), workspace
                    p.AssemblyLinearVelocity = velocity or Vector3.zero
                    return p
                end
                local function near(value, want, within, what)
                    assert(math.abs(value - want) < within, what .. ": " .. value .. ", not " .. want)
                end
                -- its top cells are full, so the ground is 2 studs above them: at 2
                local function ground(material) terrain:FillBlock(CFrame.new(0, -4, 0), V(160, 8, 160), material or M.Grass) end
                {case}
            "#));
        }
    }

    /// Studio 0.751: over ground at 10 a block comes to rest at 10.991 and a ball at 10.986, Touched names the Terrain, and Water holds nothing
    #[test]
    fn parts_rest_on_the_ground_and_not_on_water() {
        check(r#"
            ground()
            terrain:FillBlock(CFrame.new(200, -4, 0), V(40, 8, 40), M.Water)
            local block, ball, sunk = part("Block", V(0.5, 6, 0.5)), part("Ball", V(10.5, 6, 0.5)), part("Sunk", V(200, 6, 0))
            ball.Shape = Enum.PartType.Ball
            local touched = {}
            block.Touched:Connect(function(other) table.insert(touched, other) end)
            frames(180)
            near(block.Position.Y, 3, 0.02, "the block")
            near(ball.Position.Y, 3, 0.02, "the ball")
            assert(sunk.Position.Y < -20, "Water held a part at " .. sunk.Position.Y)
            assert(touched[1] == terrain, "Touched: " .. tostring(touched[1]))
        "#);
    }

    #[test]
    fn digging_the_ground_away_drops_what_slept_on_it_and_filling_it_holds_what_falls() {
        check(r#"
            ground()
            local block = part("Block", V(0.5, 4, 0.5))
            frames(180)
            assert(workspace:GetNumAwakeParts() == 0, "the block is awake")
            terrain:FillBlock(CFrame.new(0, -4, 0), V(24, 24, 24), M.Air)
            frames(20)
            assert(block.Position.Y < 1, "the block hangs at " .. block.Position.Y)
            terrain:FillBlock(CFrame.new(0, -44, 0), V(24, 8, 24), M.Grass)
            frames(180)
            near(block.Position.Y, -37, 0.02, "the block on the ground below")
        "#);
    }

    /// The same slab slides 26 studs over a Part
    #[test]
    fn what_slides_over_level_ground_catches_on_no_seam() {
        check(r#"
            ground()
            local slab = part("Slab", V(-60.3, 2.6, 20.7), V(6, 1, 6), V(60, 0, 3))
            local ice = part("Ice", V(-60.3, 3, -20.7), V(2, 2, 2), V(40, 0, 3))
            ice.CustomPhysicalProperties = PhysicalProperties.new(0.7, 0, 0, 100, 1)
            for _ = 1, 120 do
                frames(1)
                assert(ice.Position.Y < 3.01, "the ice hopped to " .. ice.Position.Y)
            end
            near(slab.Position.X, -34.4, 1.5, "the slab stopped")
            assert(ice.AssemblyLinearVelocity.X > 38, "the ice slowed to " .. ice.AssemblyLinearVelocity.X)
        "#);
    }

    #[test]
    fn nothing_fast_sinks_into_the_ground() {
        check(r#"
            ground()
            local fast = {}
            for i = 0, 15 do fast[i + 1] = part("Fast" .. i, V(-30 + 4 * i, 60, 48 + i % 5), V(1, 1, 1), V(0, -100 - 25 * i, 0)) end
            frames(180)
            for _, p in fast do near(p.Position.Y, 2.5, 0.06, p.Name) end
        "#);
    }

    #[test]
    fn the_ground_of_the_terrain_is_no_body_of_its_own() {
        let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }).unwrap();
        let vm = mlua::Lua::new();
        lua::start(&vm, &engine).unwrap();
        run(&vm, &engine, r#"
            workspace.Terrain:FillBlock(CFrame.new(0, -4, 0), Vector3.new(160, 8, 160), Enum.Material.Grass)
            local p = Instance.new("Part")
            p.Size, p.CFrame, p.Parent = Vector3.one * 2, CFrame.new(0, 60, 0), workspace
            local weld = Instance.new("WeldConstraint")
            weld.Part0, weld.Part1, weld.Parent = workspace.Terrain, p, p
            local loose = p:Clone()
            loose:ClearAllChildren()
            loose.CFrame, loose.Parent = CFrame.new(20, 10, 0), workspace
            for _ = 1, 60 do game:GetService("RunService").PostSimulation:Wait() end
            assert((p.Position - Vector3.new(0, 60, 0)).Magnitude < 0.001, "the welded part moved to " .. tostring(p.Position))
            assert(loose.Position.Y > 2.9, "the loose one is at " .. loose.Position.Y)
        "#);
        let terrain = engine.state.borrow_mut().dom.instances_of_class(engine.reflection.class_id("Terrain").unwrap());
        assert!(engine.state.borrow().physics.as_ref().unwrap().bodies.find(terrain[0]).is_none());
    }

    /// A slot's material is also its cells' shape: Grass lies 2 studs over a full cell, Brick on it
    #[test]
    fn a_material_slot_changes_the_ground_that_was_built() {
        check(r#"
            ground()
            terrain:FillBlock(CFrame.new(400, -4, 0), V(24, 8, 24), M.Sand)
            local block, other = part("Block", V(0.5, 4, 0.5)), part("Other", V(400.5, 4, 0.5))
            frames(180)
            near(block.Position.Y, 3, 0.02, "on Grass")
            assert(workspace:GetNumAwakeParts() == 0, "awake")
            terrain:SetMaterialSlot(2, M.Brick, "", Color3.new())
            frames(1)
            assert(workspace:GetNumAwakeParts() == 1, "the block on Grass wakes, the one on Sand sleeps on")
            frames(180)
            near(block.Position.Y, 1, 0.02, "on Brick")
            block:PivotTo(CFrame.new(0.5, 6, 0.5))
            terrain:ResetMaterialSlot(2)
            frames(180)
            near(block.Position.Y, 3, 0.02, "on Grass again")
            near(other.Position.Y, 3, 0.02, "on Sand")
        "#);
    }

    #[test]
    fn ground_far_behind_what_moves_is_given_up_and_kept_under_what_sleeps() {
        let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }).unwrap();
        let vm = mlua::Lua::new();
        lua::start(&vm, &engine).unwrap();
        run(&vm, &engine, r#"
            local V, M, terrain = Vector3.new, Enum.Material, workspace.Terrain
            shared.frames = function(n) for _ = 1, n do game:GetService("RunService").PostSimulation:Wait() end end
            terrain:FillBlock(CFrame.new(2000, -4, 0), V(4160, 8, 48), M.Grass)
            for x = 40, 4000, 24 do terrain:FillBall(V(x, 0, x % 32 - 16), 8, M.Rock) end
            local sleeper = Instance.new("Part")
            sleeper.Size, sleeper.Position, sleeper.Parent = V(2, 2, 2), V(0.5, 4, 0.5), workspace
            shared.sleeper, shared.walker = sleeper, sleeper:Clone()
            shared.walker.Position, shared.walker.Parent = V(12, 12, 0), workspace
            shared.frames(180)
            shared.at = sleeper.Position
            shared.walk = function(from, to, step)
                for x = from, to, step do
                    shared.walker.CFrame, shared.walker.AssemblyLinearVelocity = CFrame.new(x, 12, 0), Vector3.zero
                    shared.frames(1)
                    assert(sleeper.Position == shared.at and workspace:GetNumAwakeParts() <= 1, "the sleeper woke")
                end
            end
            shared.walk(20, 3980, 20)
            shared.frames(120)
            assert(shared.walker.Position.Y > 2.9, "the walker at the end: " .. shared.walker.Position.Y)
        "#);
        let ground = || {
            let state = engine.state.borrow();
            let scene = state.physics.as_ref().unwrap();
            assert_eq!(scene.terrain.built.values().map(|built| built.bodies.len()).sum::<usize>(), scene.bodies.meta.iter().filter(|m| m.valid && m.anchored).count());
            (scene.terrain.built.len(), scene.terrain.built.contains_key(&IVec3::new(0, -1, 0)), state.terrain.held().len(), scene.bodies.shapes.len())
        };
        let (built, kept, all, shapes) = ground();
        assert!(all > 240 && built < 40 && kept, "{built} of {all} chunks, the sleeper's {kept}");
        run(&vm, &engine, r#"
            shared.walk(3980, 20, -20)
            shared.frames(120)
            assert(shared.walker.Position.Y > 2.9, "the walker is back at " .. shared.walker.Position.Y)
            workspace.Terrain:FillBlock(CFrame.new(0, -4, 0), Vector3.new(16, 24, 16), Enum.Material.Air)
            shared.frames(20)
            assert(shared.sleeper.Position.Y < 1, "the sleeper hangs")
        "#);
        let back = ground();
        assert!(back.0 < 40 && back.3 < shapes * 2, "{} chunks, {} pieces after {shapes}", back.0, back.3);
    }

    /// Boxes of 25 chunks a side around a core of 16: one in another, then each shifted from the last so that none holds another.
    #[test]
    fn bodies_over_the_same_ground_ask_for_each_chunk_once() {
        let mut voxels = Voxels::default();
        for at in 0..4096 { voxels.set(IVec3::new(at / 256, at / 16 % 16, at % 16) * CHUNK, crate::world::terrain::Cell { material: GRASS as u8, occupancy: 255 }); }
        let chunk = CELL * CHUNK as f32;
        let nested = |i: i32| (Vec3::ZERO, Vec3::splat(24.0 - (i % 9) as f32) * chunk);
        let shifted = |i: i32| { let lo = IVec3::new(i % 10, i / 10 % 10, i / 100).as_vec3() * chunk - 9.0 * chunk; (lo, lo + 25.0 * chunk) };
        for boxes in [&nested as &dyn Fn(i32) -> (Vec3, Vec3), &shifted] {
            let mut ranges = Ranges::default();
            for i in 0..1000 { let (lo, hi) = boxes(i); ranges.add(lo + REACH, hi - REACH - 1.0); }
            let mut asked = FxHashMap::default();
            ranges.take(&voxels, |at, units| { assert_eq!(units, u64::MAX); *asked.entry(at).or_insert(0) += 1; });
            assert!(asked.len() == 4096 && asked.values().all(|&times| times == 1), "{} chunks, {} visits", asked.len(), asked.values().sum::<i32>());
            assert!(ranges.boxes.is_empty() && ranges.rows.is_empty() && ranges.seen.is_empty());
        }
    }

    /// The units that come out are those the boxes hold in chunks with a cell, for boxes smaller than a chunk and larger than all of them
    #[test]
    fn ranges_name_the_units_that_boxes_hold() {
        let mut voxels = Voxels::default();
        let mut next = 7_u32;
        let mut random = |below: i32| { next = next.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (next >> 12) as i32 % below };
        for _ in 0..40 { voxels.set(IVec3::new(random(6) - 3, random(4) - 2, random(6) - 3) * CHUNK, crate::world::terrain::Cell { material: GRASS as u8, occupancy: 255 }); }
        for round in 0..60 {
            let mut ranges = Ranges::default();
            let mut boxes = Vec::new();
            for _ in 0..=random(12) {
                let at = |random: &mut dyn FnMut(i32) -> i32| IVec3::new(random(30) - 15, random(20) - 10, random(30) - 15);
                let (a, b) = (at(&mut random), at(&mut random));
                boxes.push((a.min(b), a.max(b)));
            }
            if round % 3 == 0 { boxes.push((IVec3::splat(-1_000_000), IVec3::new(random(9), 1_000_000, 1_000_000))); }
            ranges.boxes.clone_from(&boxes);
            let mut found: FxHashMap<IVec3, u64> = FxHashMap::default();
            ranges.take(&voxels, |at, units| *found.entry(at).or_default() |= units);
            let mut wanted: FxHashMap<IVec3, u64> = FxHashMap::default();
            for chunk in voxels.held() { for i in 0..64 {
                let local = IVec3::new(i / 16, i / 4 % 4, i % 4);
                let at = chunk * UNITS + local;
                if boxes.iter().any(|(lo, hi)| at.cmpge(*lo).all() && at.cmple(*hi).all()) { *wanted.entry(chunk).or_default() |= 1 << unit(local); }
            } }
            assert_eq!(found, wanted, "round {round}");
        }
    }

    /// A 4-stud cube that falls 24 studs a frame from a speed it was just given, over ground of 10 studs: it meets it in that frame
    #[test]
    fn a_speed_just_written_finds_the_ground() {
        check(r#"
            ground()
            local thrown, pushed = part("Thrown", V(2, 20, 2), V(4, 4, 4), V(0, -1440, 0)), part("Pushed", V(22, 20, 2), V(4, 4, 4))
            pushed:ApplyImpulse(V(0, -1440 * pushed.AssemblyMass, 0))
            local late = part("Late", V(42, 20, 2), V(4, 4, 4))
            late.Anchored = true
            local function bounces(p)
                assert(p.AssemblyLinearVelocity.Y > 0, `{p.Name} goes on at {p.AssemblyLinearVelocity.Y}`)
            end
            frames(1)
            bounces(thrown)
            bounces(pushed)
            frames(100)
            thrown:Destroy()
            pushed:Destroy()
            late.Anchored = false
            late.AssemblyLinearVelocity = V(0, -1440, 0)
            frames(1)
            bounces(late)
        "#);
    }

    fn pieces(engine: &Engine) -> usize {
        let state = engine.state.borrow();
        let scene = state.physics.as_ref().unwrap();
        scene.terrain.built.values().flat_map(|built| &built.bodies).map(|&(_, id)| scene.bodies.meta[id].shapes.len()).sum()
    }

    /// Sheets a cell thick have no cells behind them: a wide part over a stack of them builds the top one alone
    #[test]
    fn ground_deep_under_what_moves_is_not_built() {
        let built = [1, 2, 12].map(|sheets| {
            let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }).unwrap();
            let vm = mlua::Lua::new();
            lua::start(&vm, &engine).unwrap();
            run(&vm, &engine, &format!(r#"
                for i = 0, {sheets} - 1 do workspace.Terrain:FillBlock(CFrame.new(0, 18 - 16 * i, 0), Vector3.new(256, 4, 256), Enum.Material.Brick) end
                local wide = Instance.new("Part")
                wide.Size, wide.CFrame, wide.Parent = Vector3.new(512, 1, 512), CFrame.new(0, 20.6, 0), workspace
                for _ = 1, 60 do game:GetService("RunService").PostSimulation:Wait() end
                assert(math.abs(wide.Position.Y - 20.5) < 0.05, wide.Position.Y)
            "#));
            pieces(&engine)
        });
        assert!(built[0] == built[1] && built[1] == built[2] && built[0] <= 16 * 16 * 6, "{built:?} pieces");
    }

    #[test]
    fn a_fill_wakes_what_sleeps_where_it_lands_though_no_ground_was_built() {
        check(r#"
            local under, far = part("Under", V(2, -1, 2), V(12, 2, 12)), part("FarUnder", V(202, -1, 2), V(12, 2, 12))
            under.Anchored, far.Anchored = true, true
            local block, other = part("Block", V(2, 2, 2), V(4, 4, 4)), part("Other", V(202, 2, 2), V(4, 4, 4))
            frames(180)
            assert(workspace:GetNumAwakeParts() == 0, "awake")
            local at = other.Position
            terrain:FillBlock(CFrame.new(10, 2, 2), V(4, 4, 4), M.Brick)
            frames(1)
            assert(workspace:GetNumAwakeParts() == 0, "a cell beside the block wakes it")
            terrain:FillBlock(CFrame.new(2, 2, 2), V(4, 4, 4), M.Brick)
            frames(1)
            assert(workspace:GetNumAwakeParts() == 1, "awake after the fill: " .. workspace:GetNumAwakeParts())
            frames(60)
            assert((block.Position - V(2, 2, 2)).Magnitude > 0.5, "the block stays in the ground")
            assert(other.Position == at, "the other one moved")
        "#);
    }

    /// The frame a block falls asleep in is the first that an edit finds it so
    #[test]
    fn an_edit_wakes_what_has_just_fallen_asleep() {
        for (floor, edit, moved) in [
            ("ground()", "terrain:Clear()", "block.Position.Y < at.Y - 1"),
            ("part('Floor', V(2, -1, 2), V(12, 2, 12)).Anchored = true", "terrain:FillBlock(CFrame.new(2, 2, 2), V(4, 4, 4), M.Brick)", "(block.Position - at).Magnitude > 0.3"),
        ] {
            check(&format!(r#"
                {floor}
                local block = part("Block", V(2, 6, 2))
                frames(2)
                assert(workspace:GetNumAwakeParts() == 1, "asleep at once")
                repeat frames(1) until workspace:GetNumAwakeParts() == 0
                local at = block.Position
                {edit}
                frames(40)
                assert({moved}, "the block stays at " .. tostring(block.Position))
            "#));
        }
    }

    #[test]
    fn digging_under_one_part_ends_no_touch_of_another() {
        check(r#"
            local log, blocks = {}, {}
            for i, x in {0, 400} do
                terrain:FillBlock(CFrame.new(x, -4, 0), V(24, 8, 24), M.Grass)
                blocks[i] = part("Block" .. i, V(x, 4, 0))
                blocks[i].TouchEnded:Connect(function(other) table.insert(log, i .. other.Name) end)
            end
            frames(180)
            assert(workspace:GetNumAwakeParts() == 0, "awake")
            table.clear(log)
            local at = blocks[2].Position
            terrain:FillBlock(CFrame.new(0, -4, 0), V(24, 8, 24), M.Air)
            frames(30)
            assert(table.concat(log, " ") == "1Terrain", "ended: " .. table.concat(log, " "))
            assert(blocks[1].Position.Y < 1 and blocks[2].Position == at, "which one fell")
        "#);
    }

    /// Two blocks sleep on Parts, each with a part that collides with nothing hanging into the ground beside it
    #[test]
    fn what_only_overlaps_the_ground_sleeps_on_as_its_touches_follow_the_edit() {
        check(r#"
            local log = {}
            for i, x in {0, 400} do
                terrain:FillBlock(CFrame.new(x + 12, -4, 0), V(8, 8, 24), M.Brick)
                part("Under", V(x, 1, 0), V(6, 2, 6)).Anchored = true
                local block, probe = part("Block", V(x, 3, 0)), part("Probe", V(x + 12, -1, 0))
                probe.CanCollide, probe.Massless = false, true
                local weld = Instance.new("WeldConstraint")
                weld.Part0, weld.Part1, weld.Parent = block, probe, block
                probe.Touched:Connect(function(other) table.insert(log, "+" .. i .. other.Name) end)
                probe.TouchEnded:Connect(function(other) table.insert(log, "-" .. i .. other.Name) end)
            end
            frames(180)
            local function since(want, what)
                assert(workspace:GetNumAwakeParts() == 0, what .. ": awake")
                assert(table.concat(log, " ") == want, what .. ": " .. table.concat(log, " "))
                table.clear(log)
            end
            table.sort(log)
            since("+1Terrain +2Terrain", "at first")
            terrain:FillBlock(CFrame.new(12, -4, 0), V(8, 8, 24), M.Air)
            frames(5)
            since("-1Terrain", "dug away")
            terrain:FillBlock(CFrame.new(12, -4, 0), V(8, 8, 24), M.Brick)
            frames(5)
            since("+1Terrain", "filled again")
        "#);
    }

    #[test]
    fn a_new_collision_group_of_the_terrain_drops_what_slept_on_it() {
        check_on(&[RunContext::Server], r#"
            local groups = game:GetService("PhysicsService")
            groups:RegisterCollisionGroup("Ghost")
            groups:CollisionGroupSetCollidable("Ghost", "Default", false)
            ground()
            local block = part("Block", V(0.5, 4, 0.5))
            frames(180)
            assert(workspace:GetNumAwakeParts() == 0, "awake")
            near(block.Position.Y, 3, 0.02, "the block")
            terrain.CollisionGroup = "Ghost"
            frames(30)
            assert(block.Position.Y < 0, "the block hangs at " .. block.Position.Y)
        "#);
    }

    /// Its root 17 studs over the ground, further than anything of the rig itself is from it, then further than ground is kept from a body
    #[test]
    fn a_tall_rig_finds_its_floor_and_keeps_it() {
        for hip in [16, 120] {
            check(&format!(r#"
                ground()
                local model, h, root = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("Part")
                root.Name, root.Size, root.CFrame, root.Parent = "HumanoidRootPart", V(2, 2, 1), CFrame.new(0.5, {hip} + 3.1, 0.5), model
                h.RigType, h.HipHeight, h.Parent = Enum.HumanoidRigType.R15, {hip}, model
                model.PrimaryPart, model.Parent = root, workspace
                local function stands(count, what)
                    for _ = 1, count do
                        frames(1)
                        near(root.Position.Y, {hip} + 3, 0.2, what)
                    end
                end
                stands(150, "alone")
                local other = part("Other", V(6, 4, 0.5))
                stands(60, "beside a part")
                other:PivotTo(CFrame.new(3000, 500, 0))
                stands(150, "after it left")
                h:Move(Vector3.xAxis)
                stands(90, "walking")
                assert(root.Position.X > 15, "it walks")
                assert(h.FloorMaterial == M.Grass, tostring(h.FloorMaterial))
            "#));
        }
    }

    /// At X = -2^33 the first cell is the lowest an i32 counts: what lies past it is empty, and not the grid's other end
    #[test]
    fn ground_at_the_edge_of_the_grid_is_built() {
        let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }).unwrap();
        let vm = mlua::Lua::new();
        lua::start(&vm, &engine).unwrap();
        run(&vm, &engine, r#"
            local part = Instance.new("Part")
            part.Size, part.CFrame, part.Parent = Vector3.new(8, 2, 8), CFrame.new(-8589934592, 5, 2), workspace
            workspace.Terrain:FillBlock(CFrame.new(-8589934592 + 512, 2, 2), Vector3.new(1024, 4, 4), Enum.Material.Brick)
            game:GetService("RunService").PostSimulation:Wait()
        "#);
        let first = IVec3::new(i32::MIN, 0, 0);
        assert_eq!(engine.state.borrow().terrain.held().len(), 16);
        assert!(engine.state.borrow().physics.as_ref().unwrap().terrain.built[&(first / CHUNK)].units & 1 == 1 && pieces(&engine) > 0);
        let mut voxels = Voxels::default();
        for x in [i32::MIN, i32::MAX] { voxels.set(IVec3::new(x, 0, 0), crate::world::terrain::Cell { material: 5, occupancy: 255 }); }
        for x in [i32::MIN, i32::MAX] {
            let mut sides = Vec::new();
            terrain_surface::faces(&voxels, IVec3::new(x, 0, 0).as_i64vec3(), |towards, _| sides.push(towards));
            assert_eq!(sides.len(), 6, "{x}: {sides:?}");
        }
    }

    #[test]
    fn rectangles_take_every_bit_once() {
        let mut rows = [0_u8; UNIT as usize];
        for (row, bits) in rows.iter_mut().enumerate() { *bits = (0x9e37_79b9_u32.wrapping_mul(row as u32 / 3 + 1) >> 11) as u8 & 15; }
        rows[2] = 15;
        let mut left = rows;
        rectangles(rows, |from, to| for row in from.0..=to.0 { for bit in from.1..=to.1 {
            assert!(left[row as usize] >> bit & 1 == 1, "{row} {bit} twice, or never set");
            left[row as usize] ^= 1 << bit;
        } });
        assert_eq!(left, [0; UNIT as usize]);
        let mut count = 0;
        rectangles([15; UNIT as usize], |_, _| count += 1);
        assert_eq!(count, 1);
    }
}
