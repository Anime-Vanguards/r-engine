//! Routes for PathfindingService (services/pathfinding.rs): A* over a grid of the places an agent can stand on, as Roblox's reference
//! and its pathfinding guide state what a route is (creator-docs PathfindingService.yaml, Path.yaml, PathfindingModifier.yaml,
//! PathfindingLink.yaml, PathWaypoint.yaml, characters/pathfinding.md). The search is the textbook one; no client's routes were
//! recorded yet, so where the pages say nothing the rule here is r-engine's own and says so.
//!
//! - **Where an agent stands:** on the top of a part whose CanCollide is on, or of the Terrain's cells, with AgentRadius "horizontal
//!   space" and AgentHeight "vertical space" free of such parts. The parts of a character (a Model with a Humanoid) are no obstacles
//!   (own: an agent is one itself). The box test uses [`clearance_of`], fitted to 285 door widths and radii on a Studio 0.751
//!   client (studio_pathfinding_door_widths and studio_pathfinding_door_fine). At a 64-stud tile corner an opening's two edges
//!   and the floor on either side also count (studio_pathfinding_door_heldout and Studio 0.751 measurements with our automation
//!   tool: both axes, translations by 64, 128 and 256 studs, floor lengths 46 to 140 and 44 radius searches within 0.002 studs).
//!   [`Map::opening_width`] estimates whether the agent can turn through it. The route itself still follows the grid.
//! - **How it moves:** it walks to a place beside it at most [`STEP`] higher or lower (own). With AgentCanJump it jumps up or down
//!   [`JUMP_HEIGHT`] studs and across a gap of [`JUMP_REACH`] (own: what a default character can), which the search "attempts to avoid"
//!   ([`JUMP_COST`]). With AgentCanClimb it climbs a TrussPart, at the cost "Climb", 1 by default. A PathfindingLink takes it from one
//!   attachment to the other, and back when IsBidirectional, at its Label's cost.
//! - **Costs:** a stud costs the material's entry of Costs, 1 by default; in a PathfindingModifier's part, or on it, its Label's.
//!   math.huge is not traversable, except a part's material, which costs [`DEAREST_MATERIAL`] then: Studio 0.751 routes across a
//!   floor of a material whose cost is math.huge (r-engine's docs_pathfinding_routes probe, a client and a server). A modifier's
//!   PassThrough takes the parts its part encloses, and that part, out of the obstacles.
//! - **The answer:** waypoints from the start to the finish, WaypointSpacing apart at most between the turns, each on the floor. The
//!   waypoint a jump lands on has the action Jump and the label "Jump", a climb's end the label "Climb", a link's end the action
//!   Custom and the link's label; any other one Walk, and its area's label ("the name of the navigation area").
//! - **A point inside a solid part** is taken onto the lowest floor over it that has the agent's space (own: Studio 0.751 routes
//!   between two points inside one block, with four waypoints for points 11.3 studs apart, r-engine's docs_path probe, a client and
//!   a server, where the reference gives no route).
//! - **No route:** a point with no floor under it, a finish the moves do not reach, or a search past [`BUDGET`] places (the guide's
//!   20,000 nodes).

use std::collections::BinaryHeap;

use glam::{Affine3A, Vec3};
use rustc_hash::FxHashMap;

use super::{frame, query, query::{Shape, Solid}, terrain};
use crate::geometry::{Engine, InstanceId, NameId, reflection::EnumItemId, value::Value};

#[doc(hidden)]
pub use r_engine_kinds::world::navigation::in_kinds;
pub(crate) use in_kinds::{Action, Agent, Waypoint};

/// The most an agent walks up or down from one place to the next, in studs
const STEP: f32 = 2.0;
/// How far up or down a jump goes (a character's default CharacterJumpHeight)
const JUMP_HEIGHT: f32 = 7.2;
/// The widest gap a jump crosses
const JUMP_REACH: f32 = 8.0;
/// What a jump costs beyond its studs
const JUMP_COST: f32 = 12.0;
/// The places a search looks from before it gives up
const BUDGET: usize = 20_000;
/// How far above and below the two points a route may go
const RISE: f32 = 100.0;
/// The heights a route keeps between: "a bottom global Y coordinate less than -65,536 studs or greater than 65,536 studs are ignored"
const LIMIT: f32 = 65_536.0;
/// How far below a point its floor may be
const FALL: f32 = 20.0;
/// What a stud of a part's material costs when Costs gives it math.huge (own: a floor Studio still routes across, the module's notes)
const DEAREST_MATERIAL: f32 = 1e6;

/// A PathfindingModifier's part
struct Region {
    solid: Solid,
    label: String,
    pass: bool,
}

/// A PathfindingLink with both attachments
struct Link {
    ends: [Vec3; 2],
    /// The places at its ends, once found ([`Map::land`])
    places: [Option<Place>; 2],
    both: bool,
    label: String,
}

/// A place in a column an agent may stand on
#[derive(Clone, Debug)]
struct Floor {
    y: f32,
    /// What a stud on it costs (infinite: not traversable)
    cost: f32,
    /// The region it is in ([`Map::regions`]) that names it
    area: Option<usize>,
    /// Whether the agent has its space there
    clear: bool,
}

#[derive(Default)]
struct Column {
    floors: Vec<Floor>,
    trusses: Vec<InstanceId>,
}

/// A place of the grid: its cell and its floor in the cell's column
type Place = (i32, i32, usize);

/// How a place is reached from the one before it
#[derive(Clone, Copy, Debug, PartialEq)]
enum Move {
    Walk,
    Jump,
    Climb,
    Link(usize),
}

struct Map<'a> {
    engine: &'a Engine,
    agent: &'a Agent,
    world: u32,
    /// Where cell (0, 0) is, and a cell's side
    origin: Vec3,
    cell: f32,
    finish: Vec3,
    low: f32,
    high: f32,
    step: f32,
    regions: Vec<Region>,
    links: Vec<Link>,
    columns: FxHashMap<(i32, i32), Column>,
    /// The places beside each truss
    climbs: FxHashMap<InstanceId, Vec<Place>>,
    /// Whether a part is no obstacle (a character's, or one a PassThrough region encloses)
    passed: FxHashMap<InstanceId, bool>,
    materials: FxHashMap<EnumItemId, f32>,
    material: Option<NameId>,
    near: Vec<(InstanceId, Solid)>,
}

impl<'a> Map<'a> {
    fn new(engine: &'a Engine, agent: &'a Agent, start: Vec3, finish: Vec3) -> Option<Map<'a>> {
        let world = query::take_in_uncharged(engine)?;
        let distance = (finish - start).length();
        let cell = if distance <= 256.0 { 1.0 } else if distance <= 1024.0 { 2.0 } else { 4.0 };
        let (regions, links) = modifiers(engine);
        Some(Map {
            engine,
            agent,
            world,
            origin: start,
            finish,
            cell,
            low: (start.y.min(finish.y) - RISE).max(-LIMIT),
            high: (start.y.max(finish.y) + RISE).min(LIMIT),
            step: STEP.max(cell * 1.2).min(agent.height.max(0.2) * 0.5),
            regions,
            links,
            columns: FxHashMap::default(),
            climbs: FxHashMap::default(),
            passed: FxHashMap::default(),
            materials: FxHashMap::default(),
            material: engine.reflection.name_id("Material"),
            near: Vec::new(),
        })
    }

    fn cell_of(&self, at: Vec3) -> (i32, i32) {
        (((at.x - self.origin.x) / self.cell).round() as i32, ((at.z - self.origin.z) / self.cell).round() as i32)
    }

    fn position(&self, (x, z, floor): Place) -> Vec3 {
        let y = self.columns.get(&(x, z)).and_then(|column| column.floors.get(floor)).map_or(self.origin.y, |floor| floor.y);
        Vec3::new(self.origin.x + x as f32 * self.cell, y, self.origin.z + z as f32 * self.cell)
    }

    /// The obstacles whose boxes reach the box about (x, z) of the half width, over the map's height, into [`Map::near`]
    fn gather(&mut self, x: f32, z: f32, half: f32) {
        let (lo, hi) = (Vec3::new(x - half, self.low, z - half), Vec3::new(x + half, self.high, z + half));
        let mut near = std::mem::take(&mut self.near);
        near.clear();
        query::walk_box(self.engine, self.world, lo, hi, 0, |entries, _| {
            near.extend(entries.iter().filter(|(_, entry)| entry.can_collide).map(|(part, entry)| (*part, entry.solid)));
        });
        near.retain(|(part, solid)| {
            let (center, reach) = query::world_reach(solid);
            let away = (center - Vec3::new(x, center.y, z)).abs();
            away.x < reach.x + half && away.z < reach.z + half && !self.passes(*part, solid)
        });
        self.near = near;
    }

    fn passes(&mut self, part: InstanceId, solid: &Solid) -> bool {
        if let Some(&known) = self.passed.get(&part) {
            return known;
        }
        let passes = self.regions.iter().any(|region| region.pass && (region.solid.part == part || encloses(&region.solid, solid))) || in_character(self.engine, part);
        self.passed.insert(part, passes);
        passes
    }

    /// The half width the agent needs free beside it ([`clearance_of`])
    fn clearance(&self, at: Vec3, top: f32) -> f32 {
        let half = clearance_of(self.agent.radius).max(0.05);
        self.opening_width(at, top).map_or(half, |width| half.min(width * 0.5))
    }

    /// Space through an opening across a navigation tile corner. A pair of aligned boxes splits a flat floor into two
    /// approaches. Other layouts, including another obstacle in the opening, keep the ordinary box test.
    fn opening_width(&self, at: Vec3, top: f32) -> Option<f32> {
        if self.near.len() < 3 || self.agent.radius <= 1.0 {
            return None;
        }
        let seam = (at / 64.0).round() * 64.0;
        let mut floor = None;
        let mut walls = [None; 2];
        for (_, solid) in &self.near {
            let (center, reach) = query::world_reach(solid);
            let (low, high) = (center - reach, center + reach);
            if high.y < at.y - 1e-3 || low.y >= top {
                continue;
            }
            let m = solid.frame.matrix3;
            if !matches!(solid.shape, Shape::Box(_)) || (m.x_axis.abs() + m.y_axis.abs() + m.z_axis.abs()).max_element() > 1.00001 {
                return None;
            }
            if (high.y - at.y).abs() <= 1e-3 {
                if floor.replace((low, high)).is_some() {
                    return None;
                }
            } else if high.y > at.y + self.step {
                *walls.iter_mut().find(|wall| wall.is_none())? = Some((low, high));
            }
        }
        let (base, end) = floor?;
        let [(mut lo, mut hi), (mut other_lo, mut other_hi)] = [walls[0]?, walls[1]?];
        let along = if lo.x == other_lo.x && hi.x == other_hi.x { 2 } else if lo.z == other_lo.z && hi.z == other_hi.z { 0 } else { return None };
        let across = 2 - along;
        if lo[along] > other_lo[along] {
            std::mem::swap(&mut lo, &mut other_lo);
            std::mem::swap(&mut hi, &mut other_hi);
        }
        let x = seam[across];
        let z = seam[along];
        if lo[across] >= x || hi[across] <= x || hi[along] > z || other_lo[along] < z || lo[along] > base[along] || other_hi[along] < end[along] {
            return None;
        }
        let mut far = (z - hi[along]).floor();
        let mut near = (other_lo[along] - z).floor();
        let start = self.origin[along] - z;
        let finish = self.finish[along] - z;
        if start * finish < 0.0 || (self.origin[across] - x) * (self.finish[across] - x) >= 0.0 {
            return None;
        }
        if start + finish < 0.0 {
            std::mem::swap(&mut far, &mut near);
        }
        let width = far + near;
        if width < 2.0 * self.cell {
            return None;
        }
        // The turning limit uses the distance from the middle of the approach to the nearer corner, plus the
        // opening on the other side of the seam. The full span also admits a diameter up to half its length.
        let span = (x - base[across]).min(end[across] - x).floor();
        let depth = (x - lo[across]).max(hi[across] - x).ceil();
        let run = span - depth;
        if run <= 0.0 {
            return None;
        }
        let diameter = (far + near.hypot(run * 0.5)).max(span * 0.5);
        let straight = |point: Vec3| (point[along] - z).abs() * run <= near * (span - (point[across] - x).abs());
        if near > 0.0 && far > 0.0 && self.agent.radius * 2.0 > diameter && !(straight(self.origin) && straight(self.finish)) {
            return Some(0.0);
        }
        Some((width / (2.0 * self.cell)).floor() * (2.0 * self.cell))
    }

    /// Whether the obstacles of [`Map::near`] leave the agent its space over a floor at `y`, up to `top`
    fn room(&self, x: f32, z: f32, y: f32, top: f32) -> bool {
        let low = y + self.step;
        let width = self.clearance(Vec3::new(x, y, z), top) * 2.0;
        if width == 0.0 {
            return false;
        }
        let size = Vec3::new(width, (top - low).max(0.05), width);
        let frame = Affine3A::from_translation(Vec3::new(x, low + size.y * 0.5, z));
        !self.near.iter().any(|(_, solid)| query::overlaps_box_by(solid, &frame, size, 1e-3))
    }

    fn column(&mut self, at: (i32, i32)) -> &Column {
        if !self.columns.contains_key(&at) {
            let column = self.read_column(self.origin.x + at.0 as f32 * self.cell, self.origin.z + at.1 as f32 * self.cell);
            self.columns.insert(at, column);
        }
        &self.columns[&at]
    }

    fn read_column(&mut self, x: f32, z: f32) -> Column {
        let beside = if self.agent.can_climb { 1.5 } else { 0.0 };
        self.gather(x, z, self.agent.radius.max(0.05) + beside);
        let mut tops: Vec<(f32, Option<InstanceId>, f32)> = Vec::new();
        let origin = Vec3::new(x, self.high, z);
        let down = Vec3::new(0.0, self.low - self.high, 0.0);
        let mut trusses = Vec::new();
        for index in 0..self.near.len() {
            let (part, solid) = self.near[index];
            if beside > 0.0 && matches!(solid.shape, Shape::Truss(_)) {
                trusses.push(part);
            }
            if let Some((share, _)) = query::ray_solid(&solid, origin, down, 0.0) {
                let cost = self.material_cost(part);
                tops.push((self.high + down.y * share, Some(part), cost));
            }
        }
        let ground = Ground::read(self.engine, x, z, self.low, self.high);
        for &(y, material) in &ground.tops {
            tops.push((y, None, self.cost_of(material)));
        }
        tops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut floors: Vec<Floor> = Vec::new();
        for (y, part, mut cost) in tops {
            let top = y + self.agent.height;
            let clear = self.room(x, z, y, top) && !ground.fills(y + self.step, top);
            let body = Affine3A::from_translation(Vec3::new(x, y + self.agent.height * 0.5, z));
            let mut area = None;
            for (index, region) in self.regions.iter().enumerate() {
                if region.label.is_empty() || !(Some(region.solid.part) == part || query::overlaps_box_by(&region.solid, &body, Vec3::new(0.1, self.agent.height.max(0.1), 0.1), 0.0)) {
                    continue;
                }
                area = Some(index);
                if let Some(&named) = self.agent.costs.get(&region.label) {
                    cost = named;
                    break;
                }
            }
            floors.push(Floor { y, cost: cost.max(0.0), area, clear });
        }
        Column { floors, trusses }
    }

    fn cost_of(&self, label: &str) -> f32 {
        self.agent.costs.get(label).copied().unwrap_or(1.0)
    }

    fn material_cost(&mut self, part: InstanceId) -> f32 {
        if self.agent.costs.is_empty() {
            return 1.0;
        }
        let Some(name) = self.material else { return 1.0 };
        let Some(Value::EnumItem(item)) = self.engine.state.borrow().dom.raw_get(part, name).cloned() else { return 1.0 };
        if let Some(&known) = self.materials.get(&item) {
            return known;
        }
        let cost = self.cost_of(&self.engine.reflection.enum_item_info(item).name);
        let cost = if cost == f32::INFINITY { DEAREST_MATERIAL } else { cost };
        self.materials.insert(item, cost);
        cost
    }

    /// The floor a point stands on: the highest one at most a step over it, not further under it than [`FALL`]
    fn stands(&mut self, at: (i32, i32), y: f32) -> Option<usize> {
        let reach = y + self.step + 0.01;
        self.column(at).floors.iter().rposition(|floor| floor.y <= reach).filter(|&index| y - self.columns[&at].floors[index].y <= FALL)
    }

    /// The place nearest `point` an agent can stand in: its own cell, else one around it, as near a wall an agent's space is not free
    fn place(&mut self, point: Vec3) -> Option<Place> {
        let (x, z) = self.cell_of(point);
        let own = self.stands((x, z), point.y)?;
        let level = self.columns[&(x, z)].floors[own].y;
        let rings = ((self.agent.radius + 1.0) / self.cell).ceil() as i32;
        let mut best: Option<(f32, Place)> = None;
        for ring in 0..=rings {
            for dx in -ring..=ring {
                for dz in -ring..=ring {
                    if dx.abs().max(dz.abs()) != ring {
                        continue;
                    }
                    let at = (x + dx, z + dz);
                    let step = self.step;
                    let Some(floor) = self.column(at).floors.iter().position(|floor| floor.clear && floor.cost.is_finite() && (floor.y - level).abs() <= step) else { continue };
                    let place = (at.0, at.1, floor);
                    let away = self.position(place).distance_squared(Vec3::new(point.x, level, point.z));
                    if best.is_none_or(|(least, _)| away < least) {
                        best = Some((away, place));
                    }
                }
            }
            if best.is_some() {
                break;
            }
        }
        best.map(|(_, place)| place)
    }

    /// Where a route takes a point from: a point inside an obstacle on the lowest floor over it with the agent's space (the module's
    /// notes), None without one; any other point as it is
    fn unburied(&mut self, point: Vec3) -> Option<Vec3> {
        if !self.buried(point) {
            return Some(point);
        }
        let y = self.column(self.cell_of(point)).floors.iter().find(|floor| floor.y > point.y && floor.clear)?.y;
        Some(Vec3::new(point.x, y, point.z))
    }

    /// Whether a point is inside an obstacle: a box 0.02 studs a side about it overlaps one by more than half its side, so a point on
    /// a face is not (an overlap is measured along the separating axes, at most the box's own side)
    fn buried(&mut self, point: Vec3) -> bool {
        self.gather(point.x, point.z, 0.05);
        let frame = Affine3A::from_translation(point);
        self.near.iter().any(|(_, solid)| query::overlaps_box_by(solid, &frame, Vec3::splat(0.02), 0.01))
    }

    /// The places one move from `from`, each with the move and its cost
    fn moves(&mut self, from: Place, out: &mut Vec<(Place, Move, f32)>) {
        out.clear();
        let here = self.columns[&(from.0, from.1)].floors[from.2].clone();
        let at = self.position(from);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let studs = self.cell * if dx != 0 && dz != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
            let mut walks = false;
            let beside = (from.0 + dx, from.1 + dz);
            for index in 0..self.column(beside).floors.len() {
                let floor = self.columns[&beside].floors[index].clone();
                let rise = floor.y - here.y;
                if floor.clear && rise.abs() <= self.step {
                    walks = true;
                }
                if !floor.clear || !floor.cost.is_finite() {
                    continue;
                }
                let place = (beside.0, beside.1, index);
                if rise.abs() <= self.step {
                    out.push((place, Move::Walk, studs * (here.cost + floor.cost) * 0.5));
                } else if self.agent.can_jump && rise.abs() <= JUMP_HEIGHT && self.jump_room(at, beside, floor.y) {
                    out.push((place, Move::Jump, JUMP_COST + (studs + rise.abs()) * floor.cost.max(1.0)));
                }
            }
            if walks || !self.agent.can_jump {
                continue;
            }
            // up to a ledge, down from one or across a gap: the first place on its own level, and the first on another
            let (mut level, mut other) = (false, false);
            for count in 2..=((JUMP_REACH / studs) as i32) {
                let over = (from.0 + dx * count, from.1 + dz * count);
                let flat = studs * count as f32;
                let near = flat <= self.agent.radius + self.cell * 2.0;
                for index in 0..self.column(over).floors.len() {
                    let floor = self.columns[&over].floors[index].clone();
                    let rise = floor.y - here.y;
                    let same = rise.abs() <= self.step;
                    if floor.clear && same && !floor.cost.is_finite() {
                        // (what is not traversable is not jumped over)
                        level = true;
                    }
                    if !floor.clear || !floor.cost.is_finite() || rise.abs() > JUMP_HEIGHT || (rise > JUMP_HEIGHT * 0.5 && !near) || (if same { level } else { other }) {
                        continue;
                    }
                    if !self.flies(from, (dx, dz), count, here.y.max(floor.y)) {
                        continue;
                    }
                    (level, other) = (level || same, other || !same);
                    out.push(((over.0, over.1, index), Move::Jump, JUMP_COST + (flat + rise.abs()) * floor.cost.max(1.0)));
                }
                if level {
                    break;
                }
            }
        }
        for index in 0..self.columns[&(from.0, from.1)].trusses.len() {
            let truss = self.columns[&(from.0, from.1)].trusses[index];
            let climb = self.cost_of("Climb").max(0.0);
            for place in self.beside_truss(truss) {
                let to = self.position(place);
                if (to.y - here.y).abs() > self.step && climb.is_finite() {
                    let flat = Vec3::new(to.x - at.x, 0.0, to.z - at.z).length();
                    out.push((place, Move::Climb, (flat + (to.y - here.y).abs()) * climb));
                }
            }
        }
        for index in 0..self.links.len() {
            let link = &self.links[index];
            let (places, both, cost) = (link.places, link.both, self.cost_of(&link.label).max(0.0));
            let studs = link.ends[0].distance(link.ends[1]);
            let [Some(first), Some(second)] = places else { continue };
            if !cost.is_finite() {
                continue;
            }
            if from == first {
                out.push((second, Move::Link(index), studs * cost));
            } else if both && from == second {
                out.push((first, Move::Link(index), studs * cost));
            }
        }
    }

    /// Finds the places at the links' ends
    fn land(&mut self) {
        for index in 0..self.links.len() {
            let ends = self.links[index].ends;
            self.links[index].places = [self.place(ends[0]), self.place(ends[1])];
        }
    }

    /// Whether the agent has room over every cell of a jump, at the height of its higher end
    fn flies(&mut self, from: Place, (dx, dz): (i32, i32), count: i32, level: f32) -> bool {
        (0..=count).all(|piece| {
            let (x, z) = (self.origin.x + (from.0 + dx * piece) as f32 * self.cell, self.origin.z + (from.1 + dz * piece) as f32 * self.cell);
            self.gather(x, z, self.agent.radius.max(0.05));
            self.room(x, z, level, level + self.agent.height)
        })
    }

    /// Whether the agent has room to go up from the lower of two places beside each other to the higher one
    fn jump_room(&mut self, from: Vec3, to: (i32, i32), level: f32) -> bool {
        let over = Vec3::new(self.origin.x + to.0 as f32 * self.cell, level, self.origin.z + to.1 as f32 * self.cell);
        let (low, high) = if level > from.y { (from, over) } else { (over, from) };
        self.gather(low.x, low.z, self.agent.radius.max(0.05));
        // (the ledge it goes up to is beside it, inside its radius: only what is over the ledge is in the way)
        self.room(low.x, low.z, high.y, high.y + self.agent.height)
    }

    /// The places beside a truss an agent gets on and off it at
    fn beside_truss(&mut self, truss: InstanceId) -> Vec<Place> {
        if let Some(known) = self.climbs.get(&truss) {
            return known.clone();
        }
        self.climbs.insert(truss, Vec::new());
        let Some(solid) = self.near_solid(truss) else { return Vec::new() };
        let (center, reach) = query::world_reach(&solid);
        let out = self.agent.radius + 1.5;
        let (lo, hi) = (self.cell_of(center - reach - Vec3::splat(out)), self.cell_of(center + reach + Vec3::splat(out)));
        let mut places = Vec::new();
        for x in lo.0..=hi.0 {
            for z in lo.1..=hi.1 {
                let (bottom, top) = (center.y - reach.y - self.step, center.y + reach.y + self.step);
                for (index, floor) in self.column((x, z)).floors.iter().enumerate() {
                    if floor.clear && floor.cost.is_finite() && (bottom..=top).contains(&floor.y) {
                        places.push((x, z, index));
                    }
                }
            }
        }
        self.climbs.insert(truss, places.clone());
        places
    }

    fn near_solid(&self, part: InstanceId) -> Option<Solid> {
        let state = self.engine.state.borrow();
        state.dom.get(part)?;
        Some(query::solid(&state, self.engine, part))
    }

    /// Whether an agent walks straight from one point to another: the floors under the line, each a step from the last, with room,
    /// all of one cost and area
    fn straight(&mut self, from: Vec3, to: Vec3, like: &Floor) -> bool {
        let flat = Vec3::new(to.x - from.x, 0.0, to.z - from.z);
        let count = (flat.length() / (self.cell * 0.5)).ceil().max(1.0) as i32;
        let mut y = from.y;
        for index in 1..=count {
            let at = self.cell_of(from + flat * (index as f32 / count as f32));
            let step = self.step;
            let Some(floor) = self.column(at).floors.iter().find(|floor| floor.clear && floor.cost == like.cost && floor.area == like.area && (floor.y - y).abs() <= step) else {
                return false;
            };
            y = floor.y;
        }
        (y - to.y).abs() <= self.step
    }

    fn search(&mut self, start: Place, goal: Place) -> Option<Vec<(Place, Move)>> {
        let least = self.agent.costs.values().copied().fold(1.0f32, f32::min).max(0.0);
        let finish = self.position(goal);
        let guess = |at: Vec3| {
            let (x, z) = ((finish.x - at.x).abs(), (finish.z - at.z).abs());
            x.hypot(z) * least
        };
        let mut open = BinaryHeap::new();
        let mut best: FxHashMap<Place, (f32, Place, Move)> = FxHashMap::default();
        let mut closed: rustc_hash::FxHashSet<Place> = rustc_hash::FxHashSet::default();
        let mut order = 0u32;
        best.insert(start, (0.0, start, Move::Walk));
        open.push(Open { total: guess(self.position(start)), order, place: start });
        let mut moves = Vec::new();
        while let Some(Open { place, .. }) = open.pop() {
            if place == goal {
                let mut steps = Vec::new();
                let mut at = goal;
                while at != start {
                    let (_, before, how) = best[&at];
                    steps.push((at, how));
                    at = before;
                }
                steps.push((start, Move::Walk));
                steps.reverse();
                return Some(steps);
            }
            if !closed.insert(place) {
                continue;
            }
            if closed.len() > BUDGET {
                return None;
            }
            let so_far = best[&place].0;
            self.moves(place, &mut moves);
            for &(next, how, cost) in &moves {
                let total = so_far + cost;
                if closed.contains(&next) || best.get(&next).is_some_and(|(known, _, _)| *known <= total) {
                    continue;
                }
                best.insert(next, (total, place, how));
                order += 1;
                open.push(Open { total: total + guess(self.position(next)), order, place: next });
            }
        }
        None
    }

    fn label(&self, place: Place) -> String {
        self.columns[&(place.0, place.1)].floors[place.2].area.map(|area| self.regions[area].label.clone()).unwrap_or_default()
    }

    /// The waypoints of a route: straight lines where the agent walks them, cut to the spacing, and the ends of its jumps, climbs and
    /// links
    fn waypoints(&mut self, steps: &[(Place, Move)], start: Vec3, finish: Vec3) -> Vec<Waypoint> {
        let last = steps.len() - 1;
        let mut points: Vec<Vec3> = steps.iter().map(|(place, _)| self.position(*place)).collect();
        // (the ends are the points asked for, on their floors)
        let close = |point: Vec3, asked: Vec3, cell: f32| (point.x - asked.x).hypot(point.z - asked.z) <= cell;
        if close(points[0], start, self.cell) {
            (points[0].x, points[0].z) = (start.x, start.z);
        }
        if close(points[last], finish, self.cell) {
            (points[last].x, points[last].z) = (finish.x, finish.z);
        }
        let mut out = vec![Waypoint { position: points[0], action: Action::Walk, label: self.label(steps[0].0) }];
        let mut at = 0;
        while at < last {
            let how = steps[at + 1].1;
            if how != Move::Walk {
                let (action, label) = match how {
                    Move::Jump => (Action::Jump, "Jump".to_string()),
                    Move::Link(index) => (Action::Custom, self.links[index].label.clone()),
                    _ => (Action::Walk, "Climb".to_string()),
                };
                out.push(Waypoint { position: points[at + 1], action, label });
                at += 1;
                continue;
            }
            let like = self.columns[&(steps[at].0.0, steps[at].0.1)].floors[steps[at].0.2].clone();
            let mut to = at + 1;
            while to < last && steps[to + 1].1 == Move::Walk && self.straight(points[at], points[to + 1], &like) {
                to += 1;
            }
            let (from, line) = (points[at], points[to] - points[at]);
            let studs = line.x.hypot(line.z);
            let pieces = if self.agent.spacing > 0.01 && self.agent.spacing.is_finite() { (studs / self.agent.spacing).ceil().max(1.0) as i32 } else { 1 };
            for piece in 1..pieces {
                let mut position = from + line * (piece as f32 / pieces as f32);
                let cell = self.cell_of(position);
                let expected = position.y;
                if let Some(floor) = self.column(cell).floors.iter().min_by(|a, b| (a.y - expected).abs().total_cmp(&(b.y - expected).abs())) {
                    position.y = floor.y;
                }
                out.push(Waypoint { position, action: Action::Walk, label: self.label(steps[at].0) });
            }
            out.push(Waypoint { position: points[to], action: Action::Walk, label: self.label(steps[to].0) });
            at = to;
        }
        out
    }
}

/// A place the search looks from next: the least total first, of equals the one found last
struct Open {
    total: f32,
    order: u32,
    place: Place,
}

impl PartialEq for Open {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == std::cmp::Ordering::Equal
    }
}

impl Eq for Open {}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Open {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.total.total_cmp(&self.total).then(self.order.cmp(&other.order))
    }
}

/// The Terrain's cells in a column: the heights its ground and water end at, with their materials, and what it fills
struct Ground {
    tops: Vec<(f32, &'static str)>,
    solid: Vec<(f32, f32)>,
}

impl Ground {
    fn read(engine: &Engine, x: f32, z: f32, low: f32, high: f32) -> Ground {
        let mut ground = Ground { tops: Vec::new(), solid: Vec::new() };
        let cells = terrain::column(engine, x, z, low, high);
        for (index, &(bottom, top, material)) in cells.iter().enumerate() {
            if material != "Water" {
                ground.solid.push((bottom, top));
            }
            // (no place under another cell: the bed under water, where the agent swims over it)
            if cells.get(index + 1).is_none_or(|(above, _, _)| *above > bottom + terrain::CELL + 0.01) {
                ground.tops.push((top, material));
            }
        }
        ground
    }

    fn fills(&self, low: f32, high: f32) -> bool {
        self.solid.iter().any(|&(bottom, top)| bottom >= low - 0.01 && bottom < high && top > low)
    }
}

/// Whether the region's box holds all of the solid's
fn encloses(region: &Solid, solid: &Solid) -> bool {
    let into = region.frame.inverse();
    let (own, half) = (solid.half_extents(), region.half_extents() + Vec3::splat(0.05));
    (0..8).all(|corner| {
        let sign = Vec3::new(if corner & 1 == 0 { 1.0 } else { -1.0 }, if corner & 2 == 0 { 1.0 } else { -1.0 }, if corner & 4 == 0 { 1.0 } else { -1.0 });
        let at = into.transform_point3(solid.frame.transform_point3(own * sign)).abs();
        at.x <= half.x && at.y <= half.y && at.z <= half.z
    })
}

/// Whether a part is a character's: under a Model that holds a Humanoid
fn in_character(engine: &Engine, part: InstanceId) -> bool {
    let state = engine.state.borrow();
    let Some(humanoid) = engine.reflection.class_id("Humanoid") else { return false };
    let mut at = state.dom.parent_of(part);
    while let Some(id) = at {
        if id == engine.world().workspace {
            return false;
        }
        if engine.reflection.is_a(state.dom.class_of(id), "Model") && state.dom.children_of(id).iter().any(|&child| state.dom.class_of(child) == humanoid) {
            return true;
        }
        at = state.dom.parent_of(id);
    }
    false
}

/// The Workspace's PathfindingModifiers on parts, and its PathfindingLinks with both attachments
fn modifiers(engine: &Engine) -> (Vec<Region>, Vec<Link>) {
    let reflection = &engine.reflection;
    let name = |text: &str| reflection.name_id(text);
    let workspace = engine.world().workspace;
    let all = |class: &str| reflection.class_id(class).map(|class| engine.state.borrow_mut().dom.instances_of_class(class)).unwrap_or_default();
    let (modifiers, links) = (all("PathfindingModifier"), all("PathfindingLink"));
    let state = engine.state.borrow();
    let text = |id: InstanceId, key: Option<NameId>| match key.and_then(|key| state.dom.raw_get(id, key)) {
        Some(Value::String(text)) => String::from_utf8_lossy(text.as_bytes()).into_owned(),
        _ => String::new(),
    };
    let on = |id: InstanceId, key: Option<NameId>, unset: bool| key.and_then(|key| state.dom.boolean(id, key)).unwrap_or(unset);
    let regions = modifiers
        .into_iter()
        .filter(|&id| state.dom.is_descendant_of(id, workspace))
        .filter_map(|id| {
            let part = state.dom.parent_of(id).filter(|&part| reflection.is_a(state.dom.class_of(part), "BasePart"))?;
            Some(Region { solid: query::solid(&state, engine, part), label: text(id, name("Label")), pass: on(id, name("PassThrough"), false) })
        })
        .collect();
    let links = links
        .into_iter()
        .filter(|&id| state.dom.is_descendant_of(id, workspace))
        .filter_map(|id| {
            let end = |key: &str| match state.dom.raw_get(id, name(key)?) {
                Some(Value::Instance(end)) if state.dom.get(*end).is_some() && state.dom.is_descendant_of(*end, workspace) => Some(frame::translation(&super::world_cframe(&state, engine, *end))),
                _ => None,
            };
            Some(Link { ends: [end("Attachment0")?, end("Attachment1")?], places: [None, None], both: on(id, name("IsBidirectional"), true), label: text(id, name("Label")) })
        })
        .collect();
    (regions, links)
}

/// The half width an agent of AgentRadius `radius` needs free beside it: max(min(r, 1), round(1.5 r - 10)), halves rounded up (a fit
/// of a Studio 0.751 play test's 285 answers). Openings at tile corners also use the floor and wall extents (module notes).
#[doc(hidden)]
pub fn clearance_of(radius: f32) -> f32 {
    radius.min(1.0).max((1.5 * radius - 10.0 + 0.5).floor())
}

/// The route an agent takes from one point to another, None without one
#[doc(hidden)]
pub fn find(engine: &Engine, agent: &Agent, start: Vec3, finish: Vec3) -> Option<Vec<Waypoint>> {
    if !start.is_finite() || !finish.is_finite() || !agent.radius.is_finite() || !agent.height.is_finite() || agent.radius > 64.0 {
        return None;
    }
    let mut map = Map::new(engine, agent, start, finish)?;
    let (start, finish) = (map.unburied(start)?, map.unburied(finish)?);
    let (from, to) = (map.place(start)?, map.place(finish)?);
    map.land();
    let steps = map.search(from, to)?;
    let mut waypoints = map.waypoints(&steps, start, finish);
    if waypoints.len() == 1 {
        let position = Vec3::new(finish.x, waypoints[0].position.y, finish.z);
        waypoints.push(Waypoint { position, ..waypoints[0].clone() });
    }
    Some(waypoints)
}

/// The first waypoint (from 0, at or after `from`) an agent no longer gets to: an obstacle stands at it or on the way to it, or its
/// floor is gone
#[doc(hidden)]
pub fn first_blocked(engine: &Engine, agent: &Agent, waypoints: &[Waypoint], from: usize) -> Option<usize> {
    let (first, last) = (waypoints.first()?, waypoints.last()?);
    let mut map = Map::new(engine, agent, first.position, last.position)?;
    for waypoint in waypoints {
        (map.low, map.high) = (map.low.min(waypoint.position.y - RISE), map.high.max(waypoint.position.y + RISE));
    }
    (from..waypoints.len()).find(|&index| {
        let to = &waypoints[index];
        // (the first and last points may be nearer a wall than the agent's radius, where the route began and ended)
        let ends = index == 0 || index + 1 == waypoints.len();
        if !map.open(to.position, ends) {
            return true;
        }
        if index == 0 || to.action != Action::Walk || to.label == "Climb" {
            return false;
        }
        let from = waypoints[index - 1].position;
        let studs = (to.position - from).length();
        let count = (studs / agent.radius.max(1.0)).ceil() as i32;
        (1..count).any(|piece| !map.open(from + (to.position - from) * (piece as f32 / count as f32), ends || index == 1))
    })
}

impl Map<'_> {
    /// Whether an agent can still be at a point of its route (`near_wall`: with only its middle free)
    fn open(&mut self, at: Vec3, near_wall: bool) -> bool {
        let agent = self.agent;
        self.gather(at.x, at.z, agent.radius.max(0.05));
        let clearance = self.clearance(at, at.y + agent.height);
        if !near_wall && clearance == 0.0 {
            return false;
        }
        let width = if near_wall { 0.2 } else { (clearance * 2.0 - self.cell).max(0.1) };
        let low = at.y + self.step;
        let size = Vec3::new(width, (at.y + agent.height - low).max(0.05), width);
        let frame = Affine3A::from_translation(Vec3::new(at.x, low + size.y * 0.5, at.z));
        if self.near.iter().any(|(_, solid)| query::overlaps_box_by(solid, &frame, size, 1e-3)) {
            return false;
        }
        let column = self.read_column(at.x, at.z);
        column.floors.iter().any(|floor| (floor.y - at.y).abs() <= self.step)
    }
}

/// What stands about a route, as a number that changes when a part there comes, goes, moves or changes what it collides with
#[doc(hidden)]
pub fn stamp(engine: &Engine, waypoints: &[Waypoint]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = rustc_hash::FxHasher::default();
    let Some(world) = query::take_in_uncharged(engine) else { return 0 };
    let (lo, hi) = waypoints.iter().fold((Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)), |(lo, hi), waypoint| (lo.min(waypoint.position), hi.max(waypoint.position)));
    if !lo.is_finite() || !hi.is_finite() {
        return 0;
    }
    let reach = Vec3::splat(16.0);
    query::walk_box(engine, world, lo - reach, hi + reach, 0, |entries, _| {
        for (part, entry) in entries {
            part.hash(&mut hash);
            entry.can_collide.hash(&mut hash);
            for value in entry.solid.frame.to_cols_array() {
                value.to_bits().hash(&mut hash);
            }
            for value in entry.solid.half_extents().to_array() {
                value.to_bits().hash(&mut hash);
            }
        }
    });
    terrain::version(engine).hash(&mut hash);
    hash.finish()
}
