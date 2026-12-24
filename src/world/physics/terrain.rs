//! The Terrain's cells as solid ground: the surface of each chunk of cells near a moving body (world/terrain_surface.rs) is one fixed
//! body of convex pieces, each a face of the surface closed off inside the ground. A chunk is built once something comes near it and
//! again when a cell in or beside it changes, or the material a slot gives its cells, so an edit is felt on the next step, as in Studio
//! (0.751: a ray meets a fill after the next PostSimulation and not before). A chunk nothing is near any more, awake or asleep, is given up.
//!
//! The Terrain's `find` stays none: a part joined to it is held as before, and its Size box stops nothing.
use std::sync::Arc;
use glam::{IVec3, Mat3, Vec3};
use rustc_hash::{FxHashMap, FxHashSet};
use crate::{ClassId, Engine, InstanceId, Reflection, State, reflection::EnumItemId};
use crate::world::{gravity::{self, Body}, terrain::{CELL, CHUNK, MATERIALS, Voxels}, terrain_surface};
use super::{Physics, body::{BodyId, Collider, FloorGeometry}, collide::{Hull, Pose, Shape}, collision_filter, contact::Material, rows};

/// How far from a moving body the ground is built, in studs: past a character's reach for its floor
const NEAR: f32 = 16.0;
/// How much further from every body, a sleeping one too, ground that is built is kept: what walks to and fro builds nothing twice
const KEPT: f32 = CELL * CHUNK as f32;
/// The steps between two looks for ground to give up
const LOOK: u32 = 60;
const GRASS: usize = 2;

struct Built {
    body: Option<BodyId>,
    /// [`Voxels::surroundings`] when it was built
    cells: Option<u64>,
}

pub(super) struct Ground {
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
}

/// The boxes of chunks around bodies, each once however many bodies share it
#[derive(Default)]
struct Ranges {
    seen: FxHashSet<(IVec3, IVec3)>,
    order: Vec<(IVec3, IVec3)>,
}

impl Ranges {
    fn add(&mut self, lo: Vec3, hi: Vec3) {
        if !lo.is_finite() || !hi.is_finite() { return; }
        let chunk = |p: Vec3| (p / (CELL * CHUNK as f32)).floor().as_ivec3();
        let range = (chunk(lo), chunk(hi));
        if self.seen.insert(range) { self.order.push(range); }
    }

    /// Visits the chunks with a cell in the boxes added, and forgets the boxes. One that lies in a larger one is passed over.
    fn take(&mut self, voxels: &Voxels, mut visit: impl FnMut(IVec3)) {
        self.seen.clear();
        let size = |&(lo, hi): &(IVec3, IVec3)| (hi.as_dvec3() - lo.as_dvec3() + 1.0).element_product();
        self.order.sort_unstable_by(|a, b| size(b).total_cmp(&size(a)));
        for (i, &(lo, hi)) in self.order.iter().enumerate() {
            let within = |&(low, high): &(IVec3, IVec3)| low.cmple(lo).all() && high.cmpge(hi).all();
            if !self.order[..i.min(16)].iter().any(within) { voxels.chunks_within(lo, hi, &mut visit); }
        }
        self.order.clear();
    }
}

impl Ground {
    pub fn new(r: &Reflection) -> Self {
        Self { class: r.class_id("Terrain"), part: None, materials: MATERIALS.iter().map(|name| r.enum_item("Material", name)).collect(), built: FxHashMap::default(),
            version: 0, flags: Default::default(), steps: 0, ranges: Ranges::default() }
    }

    /// Whether a cell changed since what is built was last looked at. With nothing moving there is nothing built to change.
    pub fn changed(&self, voxels: &Voxels) -> bool { !self.built.is_empty() && self.version != voxels.version() }
}

impl Physics {
    /// Builds the ground near every moving body and what changed of the ground built before; whether any did.
    pub(super) fn update_terrain(&mut self, engine: &Engine, state: &State, setup: &gravity::Setup, dt: f32) -> bool {
        let voxels = &state.terrain;
        if voxels.count() == 0 && self.terrain.built.is_empty() { return false; }
        let workspace = engine.world().workspace;
        let class = self.terrain.class;
        let find = || state.dom.at(workspace).children.iter().copied().find(|&child| Some(state.dom.at(child).class) == class);
        let Some(part) = self.terrain.part.or_else(find) else { return false };
        self.terrain.part = Some(part);
        let mut stale = FxHashSet::default();
        let masks = crate::services::physics::contact_masks(engine, state, workspace);
        let (group, mask) = collision_filter(state, part, self.names.group, &masks);
        let (can_touch, interested) = self.events.flags(state, part);
        let flags = (group, mask, can_touch, interested);
        if flags != std::mem::replace(&mut self.terrain.flags, flags) {
            stale.extend(self.terrain.built.keys());
        } else if self.terrain.changed(voxels) {
            stale.extend(self.terrain.built.iter().filter(|(at, built)| voxels.surroundings(**at) != built.cells).map(|(at, _)| at));
        }
        self.terrain.version = voxels.version();
        let mut ranges = std::mem::take(&mut self.terrain.ranges);
        for &id in &self.bodies.awake { self.around(id, dt, NEAR, &mut ranges); }
        let built = &self.terrain.built;
        ranges.take(voxels, |at| if !built.contains_key(&at) { stale.insert(at); });
        let mut stale: Vec<_> = stale.into_iter().collect();
        stale.sort_unstable_by_key(|at| at.to_array());
        let mut changed = !stale.is_empty();
        for at in stale { self.build_chunk(state, setup, workspace, part, at); }
        self.terrain.steps += 1;
        if self.terrain.steps >= LOOK {
            self.terrain.steps = 0;
            for id in 0..self.bodies.meta.len() { self.around(id, dt, NEAR + KEPT, &mut ranges); }
            let mut kept = FxHashSet::default();
            ranges.take(voxels, |at| { kept.insert(at); });
            let mut left: Vec<_> = self.terrain.built.keys().copied().filter(|at| !kept.contains(at)).collect();
            left.sort_unstable_by_key(|at| at.to_array());
            changed |= !left.is_empty();
            for at in left {
                if let Some(id) = self.terrain.built.remove(&at).and_then(|built| built.body) { self.drop_ground(id); }
            }
        }
        self.terrain.ranges = ranges;
        if changed {
            self.contacts.finish_edits();
            self.sleep.reserve(self.bodies.meta.len());
            self.broad.reserve(self.bodies.shapes.len());
            self.broad.sleeping_changed(&self.bodies, &mut self.sleep);
        }
        changed
    }

    /// Adds the box a moving body passes through in this step, `reach` wider on every side
    fn around(&self, id: BodyId, dt: f32, reach: f32, ranges: &mut Ranges) {
        if !self.bodies.live(id) || self.bodies.inv_mass[id] == 0.0 { return; }
        let (at, moved) = (self.bodies.pos[id], self.bodies.velocity.linear[id] * dt);
        let reach = Vec3::splat(self.bodies.meta[id].radius + reach);
        ranges.add(at.min(at + moved) - reach, at.max(at + moved) + reach);
    }

    fn drop_ground(&mut self, id: BodyId) {
        let shapes = self.bodies.meta[id].shapes.clone();
        self.contacts.invalidate(shapes.clone());
        self.broad.remove(shapes);
        self.bodies.notice(id, rows::BodyChangeKind::Removed);
        self.bodies.retire(id, false);
    }

    fn build_chunk(&mut self, state: &State, setup: &gravity::Setup, workspace: InstanceId, part: InstanceId, at: IVec3) {
        if let Some(id) = self.terrain.built.remove(&at).and_then(|built| built.body) {
            self.events.woke(&[part]);
            self.wake_around(id);
            self.sleep_changed |= self.sleep.wake(&mut self.bodies, id, &mut self.events);
            self.drop_ground(id);
        }
        let voxels = &state.terrain;
        let cells = voxels.surroundings(at);
        if cells.is_none() { return; }
        let (group, mask, can_touch, interested) = self.terrain.flags;
        let serial = state.dom.at(part).serial;
        let entered = if can_touch { crate::world::broadphase::entered_at(state, part) } else { 0 };
        let middle = (at.as_vec3() + 0.5) * (CELL * CHUNK as f32);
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
        for x in 0..CHUNK { for y in 0..CHUNK { for z in 0..CHUNK {
            let local = IVec3::new(x, y, z);
            let cell = at * CHUNK + local;
            let held = voxels.get(cell).material;
            let base = voxels.slot(held).map_or(held, |slot| slot.base);
            // (a slot nothing set is Grass, as ReadVoxels has it)
            let Some(name) = self.terrain.materials.get(usize::from(base)).copied().flatten().or(grass) else { continue };
            terrain_surface::faces(voxels, cell, |towards, face| {
                let (side, other) = across(towards);
                let solid = |a: i32, b: i32| terrain_surface::solid(voxels.get(cell - towards + side * a + other * b));
                let corners = face.corners();
                let up = towards.as_vec3();
                let hull = if (-1..=1).all(|a| (-1..=1).all(|b| solid(a, b))) {
                    let height = corners[0].dot(up);
                    let square = |v: &Vec3| v.dot(up) == height && v.dot(side.as_vec3()).abs() == CELL * 0.5 && v.dot(other.as_vec3()).abs() == CELL * 0.5;
                    if corners.len() == 4 && corners.iter().all(square) {
                        let layer = cell.dot(towards);
                        let level = levels.iter().position(|l| (l.towards, l.layer, l.height, l.name) == (towards, layer, height, name)).unwrap_or_else(|| {
                            levels.push(Level { towards, layer, height, name, rows: [0; CHUNK as usize] });
                            levels.len() - 1
                        });
                        levels[level].rows[local.dot(side) as usize] |= 1 << local.dot(other);
                        return;
                    }
                    widening(corners, up, Vec3::ONE)
                } else {
                    pyramid(corners, if solid(0, 0) { up * -CELL } else { Vec3::ZERO })
                };
                if let Some(hull) = hull { push(name, terrain_surface::centre(cell), hull); }
            });
        } } }
        for Level { towards, layer, height, name, rows } in levels {
            let up = towards.as_vec3();
            let (side, other) = across(towards);
            let low = at * CHUNK * (side + other) + towards * layer;
            rectangles(rows, |from, to| {
                let (a, b) = (side.as_vec3(), other.as_vec3());
                let (lo, hi) = (terrain_surface::centre(low + side * from.0 + other * from.1), terrain_surface::centre(low + side * to.0 + other * to.1));
                let cells = side * (to.0 - from.0 + 1) + other * (to.1 - from.1 + 1) + towards.abs();
                let (a, b) = (a * a.dot(cells.as_vec3()) * CELL * 0.5, b * b.dot(cells.as_vec3()) * CELL * 0.5);
                let top = up * height;
                if let Some(hull) = widening(&[top - a - b, top + a - b, top + a + b, top - a + b], up, cells.as_vec3()) { push(name, (lo + hi) * 0.5, hull); }
            });
        }
        let mut body = None;
        if !pieces.is_empty() {
            let count = pieces.len();
            self.pieces.masses.push((1.0, Mat3::IDENTITY, Vec3::ZERO));
            self.pieces.poses.push(Pose::IDENTITY);
            self.pieces.ranges.push(0..count);
            let mass = Body { mass: 1.0, centre: middle, inertia: Mat3::IDENTITY };
            let id = self.bodies.install(None, workspace, &[part], mass, Some(part), &mut self.pieces);
            self.bodies.by_part[part.index as usize] = None;
            self.bodies.meta[id].radius = radius;
            self.bodies.notice(id, rows::BodyChangeKind::Added);
            if self.aero.len() <= id { self.aero.resize(id + 1, None); }
            self.aero[id] = None;
            self.sleep.reserve(self.bodies.meta.len());
            self.broad.reserve(self.bodies.shapes.len());
            self.broad.fixed_body(&self.bodies, id);
            self.wake_around(id);
            body = Some(id);
        }
        self.terrain.built.insert(at, Built { body, cells });
    }

    fn wake_around(&mut self, id: BodyId) {
        self.broad.wake.clear();
        self.broad.wake_neighbours(&self.bodies, id);
        for &other in &self.broad.wake { self.sleep_changed |= self.sleep.wake(&mut self.bodies, other, &mut self.events); }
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

/// The solid between a face over `cells` cells and the same face a cell deeper and half a cell wider on every side
fn widening(face: &[Vec3], up: Vec3, cells: Vec3) -> Option<Hull> {
    let normal = (face[1] - face[0]).cross(face[2] - face[0]).normalize_or_zero();
    if normal.dot(up).abs() < 0.01 { return None; }
    let n = face.len() as u32;
    let middle = up * face.iter().map(|v| v.dot(up)).sum::<f32>() / n as f32;
    let mut sides = vec![(0..n).collect::<Vec<_>>(), (n..n * 2).rev().collect()];
    sides.extend((0..n).map(|i| { let j = (i + 1) % n; vec![j, i, i + n, j + n] }));
    let vertices: Vec<_> = face.iter().copied().chain(face.iter().map(|&v| v + (v - middle) / cells - up * CELL)).collect();
    Hull::new(vertices.clone(), sides).or_else(|| Hull::from_points(&vertices))
}

/// The two axes across a direction
fn across(towards: IVec3) -> (IVec3, IVec3) {
    let IVec3 { x, y, z } = towards.abs();
    (IVec3::new(z, x, y), IVec3::new(y, z, x))
}

/// The level faces of one chunk that lie in one plane, a bit for each cell. Joined into rectangles, they leave no seams for what slides
/// over them to catch on.
struct Level {
    towards: IVec3,
    layer: i32,
    height: f32,
    name: EnumItemId,
    rows: [u16; CHUNK as usize],
}

/// Takes the set bits out as rectangles, each given by its first and last row and bit
fn rectangles(mut rows: [u16; CHUNK as usize], mut visit: impl FnMut((i32, i32), (i32, i32))) {
    for row in 0..rows.len() {
        while rows[row] != 0 {
            let from = rows[row].trailing_zeros();
            let width = (rows[row] >> from).trailing_ones();
            let mask = (((1_u32 << width) - 1) << from) as u16;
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
        for run_context in [RunContext::Server, RunContext::Client] {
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
            assert_eq!(scene.terrain.built.values().filter(|built| built.body.is_some()).count(), scene.bodies.meta.iter().filter(|m| m.valid && m.anchored).count());
            (scene.terrain.built.len(), scene.terrain.built.contains_key(&IVec3::new(0, -1, 0)), state.terrain.chunks_count(), scene.bodies.shapes.len())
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

    #[test]
    fn bodies_over_the_same_ground_ask_for_each_chunk_once() {
        let mut voxels = Voxels::default();
        for at in 0..4096 { voxels.set(IVec3::new(at / 256, at / 16 % 16, at % 16) * CHUNK, crate::world::terrain::Cell { material: GRASS as u8, occupancy: 255 }); }
        let mut ranges = Ranges::default();
        for i in 0..1000 { ranges.add(Vec3::ZERO, Vec3::splat(1023.0 - (i % 9) as f32 * 64.0)); }
        assert_eq!(ranges.order.len(), 9);
        let mut asked = FxHashMap::default();
        ranges.take(&voxels, |at| *asked.entry(at).or_insert(0) += 1);
        assert!(asked.len() == 4096 && asked.values().all(|&times| times == 1), "{} chunks", asked.len());
        assert!(ranges.order.is_empty() && ranges.order.capacity() < 64);
    }

    #[test]
    fn rectangles_take_every_bit_once() {
        let mut rows = [0_u16; CHUNK as usize];
        for (row, bits) in rows.iter_mut().enumerate() { *bits = (0x9e37_79b9_u32.wrapping_mul(row as u32 / 3 + 1) >> 11) as u16; }
        rows[4] = u16::MAX;
        let mut left = rows;
        rectangles(rows, |from, to| for row in from.0..=to.0 { for bit in from.1..=to.1 {
            assert!(left[row as usize] >> bit & 1 == 1, "{row} {bit} twice, or never set");
            left[row as usize] ^= 1 << bit;
        } });
        assert_eq!(left, [0; CHUNK as usize]);
        let mut count = 0;
        rectangles([u16::MAX; CHUNK as usize], |_, _| count += 1);
        assert_eq!(count, 1);
    }
}
