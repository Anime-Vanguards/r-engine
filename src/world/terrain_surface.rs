//! The surface of the Terrain's solid cells, which parts and characters stand on (world/physics/terrain.rs).
//!
//! It is a surface net (Gibson, "Constrained elastic surface nets", 1998) over the cells' centres, as measured in Studio 0.751 with
//! rays from above and from six sides (tools/parity/probes/studio_terrain_surface.luau, two sessions alike):
//! - Every cell that is not empty is solid, one filled to a 256th too, but Water. The surface crosses the line from a solid cell's centre to an empty
//!   neighbour's at the solid cell's occupancy: over a full cell it lies half a cell above the cell's top, over a half full one at its top.
//! - Each cube of 8 centres the surface passes through has one vertex, the mean of the crossings on its edges (a lone full cell
//!   reaches 4/3 stud from its centre on each side), and the material of its fullest cell, the lower index of equals.
//! - A Brick or WoodPlanks vertex lies in the middle of its cube, so those two keep the cells' own faces.
//! - Water has the same surface towards the air, 2 studs lower, with the ground's cells counted in: it ends halfway to a shore's. It has
//!   none towards the ground.
//! - Each pair of a solid cell and an empty neighbour has a quad between the 4 vertices around it, split where the two vertices
//!   beside its first have one material, else from its first to its third.
//! - A ray that ends or starts on the surface to the bit meets it (one that ends or starts so on a part's top does not).
//! - A ray meets a face from outside only, and reads the material of the corner nearest to where it does (the largest barycentric weight).
//! - A cast shape meets the same triangles, also from outside only, and each by itself: one it touches at the start lets it through, while
//!   those further on still stop it (tools/parity/probes/studio_terrain_casts.luau).
//!
//! Not matched: Studio roughens some materials (Rock, Slate, Basalt, CrackedLava, Ice and Cobblestone read up to a stud lower than this),
//! and which material a vertex has where several meet: of the 1,202 rays that hit the probe's blob of random cells, 123 read another
//! material, and 60 another height, where the split of a quad follows from it. In Studio a ray meets a change of the cells only after
//! the next PostSimulation; here it does at once.
use glam::{DVec3, I64Vec3, IVec3, Vec3};

use super::terrain::{CELL, CHUNK, Cell, Voxels};

const WATER: u8 = 1;
/// How far under where a solid cell's would lie a Water cell's surface does, in studs
const WATER_DROP: f64 = 2.0;
/// The materials whose vertices keep to the cells' corners: Brick and WoodPlanks, by their index in [`super::terrain::MATERIALS`]
const BLOCKY: [u8; 2] = [5, 7];

/// How far past its ends a ray still meets the surface, as a share of it, for rounding: one that ends or starts on it to the bit does
/// (Studio; a part's top as high is missed there)
const ENDS: f64 = 1e-9;

/// A piece of the surface between a solid cell and an empty neighbour: 3 or 4 corners, counter-clockwise from outside
pub(super) struct Face {
    pub corners: [Vec3; 4],
    /// Each corner's material, as a cell holds it
    materials: [u8; 4],
    pub len: usize,
}

impl Face {
    pub fn corners(&self) -> &[Vec3] {
        &self.corners[..self.len]
    }
}

pub(super) fn solid(cell: Cell) -> bool {
    !cell.is_empty() && cell.material != WATER
}

/// The centre of a cell
pub(super) fn centre(cell: I64Vec3) -> Vec3 {
    (cell.as_vec3() + 0.5) * CELL
}

fn water(cell: Cell) -> bool {
    cell.material == WATER
}

/// The vertex of the cube of 8 cells from `cube` up, from the centre of `cube`, and its material: of the solid cells' surface, or of
/// the Water's (`wet`)
fn vertex(voxels: &Voxels, cube: I64Vec3, wet: bool) -> (Vec3, u8) {
    let offset = |i: usize| IVec3::new(i as i32 >> 2, i as i32 >> 1 & 1, i as i32 & 1);
    let cells: [Cell; 8] = std::array::from_fn(|i| voxels.at(cube + offset(i).as_i64vec3()));
    let (mut sum, mut crossings) = (Vec3::ZERO, 0);
    let mut fullest = Cell::default();
    let filled = |cell| solid(cell) || wet && water(cell);
    for (i, &cell) in cells.iter().enumerate() {
        if !filled(cell) {
            continue;
        }
        if cell.steps() > fullest.steps() || cell.steps() == fullest.steps() && cell.material < fullest.material {
            fullest = cell;
        }
        for bit in [4, 2, 1] {
            if !filled(cells[i ^ bit]) {
                let from = offset(i).as_vec3();
                sum += from.lerp(offset(i ^ bit).as_vec3(), cell.read() as f32);
                crossings += 1;
            }
        }
    }
    let base = voxels.slot(fullest.material).map_or(fullest.material, |slot| slot.base);
    let at = if BLOCKY.contains(&base) || crossings == 0 { Vec3::splat(0.5) } else { sum / crossings as f32 };
    (at * CELL, if wet { WATER } else { fullest.material })
}

/// The faces of one solid cell, each with the direction of the empty cell it lies towards, about the cell's [`centre`]. A quad that is
/// flat is one face, any other is two.
pub(super) fn faces(voxels: &Voxels, cell: I64Vec3, mut found: impl FnMut(IVec3, Face)) {
    if !solid(voxels.at(cell)) {
        return;
    }
    for axis in 0..3 {
        for sign in [1, -1] {
            let mut towards = IVec3::ZERO;
            towards[axis] = sign;
            if !solid(voxels.at(cell + towards.as_i64vec3())) {
                between(voxels, cell, axis, sign, false, |face| found(towards, face));
            }
        }
    }
}

/// The faces between a cell and its empty neighbour along `axis` on the side of `sign`, about the cell's [`centre`]
fn between(voxels: &Voxels, cell: I64Vec3, axis: usize, sign: i32, wet: bool, mut found: impl FnMut(Face)) {
    let low = if sign > 0 { cell } else { cell - I64Vec3::AXES[axis] };
    let (b, c) = (I64Vec3::AXES[(axis + 1) % 3], I64Vec3::AXES[(axis + 2) % 3]);
    let mut quad = [low - b - c, low - c, low, low - b].map(|cube| {
        let (at, material) = vertex(voxels, cube, wet);
        (at + (cube - cell).as_vec3() * CELL, material)
    });
    if quad[1].1 == quad[3].1 {
        quad.rotate_left(1);
    }
    if sign < 0 {
        quad.swap(1, 3);
    }
    let ([p, q, r, s], [i, j, k, l]) = (quad.map(|(at, _)| at), quad.map(|(_, material)| material));
    let (first, second) = ((q - p).cross(r - p), (r - p).cross(s - p));
    if first.dot(second) > 0.0 && first.cross(second).length_squared() <= 1e-10 * first.length_squared() * second.length_squared() {
        found(Face { corners: [p, q, r, s], materials: [i, j, k, l], len: 4 });
    } else {
        found(Face { corners: [p, q, r, r], materials: [i, j, k, k], len: 3 });
        found(Face { corners: [p, r, s, s], materials: [i, k, l, l], len: 3 });
    }
}

/// Where a ray first meets the surface: the share of `direction` up to there, the surface's normal, and its material as a cell holds it
pub(super) fn ray(voxels: &Voxels, origin: Vec3, direction: Vec3, ignore_water: bool) -> Option<(f64, DVec3, u8)> {
    // (no cell lies past what an i32 counts)
    if voxels.is_empty() || origin.abs().max_element() > 1e9 {
        return None;
    }
    let (origin, direction) = (origin.as_dvec3(), direction.as_dvec3());
    let land = cast(voxels, origin, direction, false);
    if ignore_water {
        return land;
    }
    let water = cast(voxels, origin + DVec3::Y * WATER_DROP, direction, true);
    match (land, water) {
        (Some(land), Some(water)) => Some(if water.0 < land.0 { water } else { land }),
        (land, water) => land.or(water),
    }
}

/// Where a shape whose box is `lo`..`hi` (as large as it gets on the way) first meets the surface along `direction`: the share of it up
/// to there, the normal, the point, and the material as a cell holds it. `meet` gives the first three for a triangle of the surface met
/// before a share, its corners counter-clockwise from outside.
pub(super) fn sweep(voxels: &Voxels, lo: Vec3, hi: Vec3, direction: Vec3, ignore_water: bool, meet: impl Fn([DVec3; 3], f64) -> Option<(f64, DVec3, DVec3)>) -> Option<(f64, DVec3, DVec3, u8)> {
    if voxels.is_empty() || lo.min(hi).min_element() < -1e9 || lo.max(hi).max_element() > 1e9 {
        return None;
    }
    let (lo, hi, direction) = (lo.as_dvec3(), hi.as_dvec3(), direction.as_dvec3());
    let (from, to) = (lo.min(lo + direction), hi.max(hi + direction));
    let mut best: Option<(f64, DVec3, DVec3, u8)> = None;
    for wet in [false, true] {
        if wet && ignore_water {
            break;
        }
        let drop = if wet { DVec3::Y * WATER_DROP } else { DVec3::ZERO };
        // (a cell's faces reach the centres of the cells around it)
        let cells = |at: DVec3| (at + drop) / f64::from(CELL) - 0.5;
        let bounds = |cell: IVec3, by: f64| (cell.as_dvec3() + 0.5 + by) * f64::from(CELL) - drop;
        let enters = |low: IVec3, high: IVec3| meets_box(bounds(low, -1.0) - hi, bounds(high, 1.0) - lo, direction).map(|(enter, _)| enter);
        // (the chunks that hold cells, the one the shape comes to first last: however large the box, there are no more than those)
        let (first, last) = (cells(from).floor().as_ivec3(), cells(to).ceil().as_ivec3());
        let mut chunks = Vec::new();
        voxels.chunks_within(first.div_euclid(IVec3::splat(CHUNK)), last.div_euclid(IVec3::splat(CHUNK)), |chunk| {
            let (low, high) = ((chunk * CHUNK).max(first), (chunk * CHUNK + IVec3::splat(CHUNK - 1)).min(last));
            chunks.extend(enters(low, high).map(|enter| (enter, low, high)));
        });
        chunks.sort_unstable_by(|(a, low, _), (b, other, _)| b.total_cmp(a).then_with(|| other.to_array().cmp(&low.to_array())));
        let mut boxes: Vec<_> = chunks.into_iter().map(|(_, low, high)| (low, high)).collect();
        while let Some((low, high)) = boxes.pop() {
            #[cfg(test)]
            LOOKED.with(|looked| looked.set(looked.get() + 1));
            let Some(enter) = enters(low, high) else { continue };
            if best.is_some_and(|(time, ..)| time < enter) {
                continue;
            }
            let size = high - low;
            if size != IVec3::ZERO {
                // the half the shape comes to first is looked at first
                let axis = size.max_position();
                let middle = low[axis] + size[axis] / 2;
                let (mut first, mut second) = ((low, high), (low, high));
                (first.1[axis], second.0[axis]) = (middle, middle + 1);
                boxes.extend(if direction[axis] < 0.0 { [first, second] } else { [second, first] });
                continue;
            }
            let low = low.as_i64vec3();
            let held = voxels.at(low);
            if !if wet { water(held) } else { solid(held) } {
                continue;
            }
            let at = (low.as_dvec3() + 0.5) * f64::from(CELL) - drop;
            for (axis, sign) in (0..3).flat_map(|axis| [(axis, 1), (axis, -1)]) {
                let beside = voxels.at(low + I64Vec3::AXES[axis] * i64::from(sign));
                if solid(beside) || wet && water(beside) {
                    continue;
                }
                between(voxels, low, axis, sign, wet, |face| {
                    for i in 1..face.len - 1 {
                        let corners = [0, i, i + 1].map(|i| at + face.corners[i].as_dvec3());
                        if let Some((time, normal, point)) = meet(corners, best.map_or(1.0, |(time, ..)| time)) {
                            best = Some((time, normal, point, face.materials[nearest(weights(point, corners), i)]));
                        }
                    }
                });
            }
        }
    }
    best
}

/// When a point at the origin going along `direction` enters and leaves the box `lo`..`hi`, 0 and 1 where it starts and ends there; None
/// if it does not meet it in its whole way
fn meets_box(lo: DVec3, hi: DVec3, direction: DVec3) -> Option<(f64, f64)> {
    let (mut enter, mut leave) = (0.0f64, 1.0f64);
    for axis in 0..3 {
        if direction[axis] == 0.0 {
            if lo[axis] > 0.0 || hi[axis] < 0.0 {
                return None;
            }
            continue;
        }
        let (a, b) = (lo[axis] / direction[axis], hi[axis] / direction[axis]);
        enter = enter.max(a.min(b));
        leave = leave.min(a.max(b));
    }
    (enter <= leave).then_some((enter, leave))
}

fn cast(voxels: &Voxels, origin: DVec3, direction: DVec3, wet: bool) -> Option<(f64, DVec3, u8)> {
    // In cubes between cells' centres: a face's corners lie one in each of the 4 cubes around the pair of centres it parts, and so
    // does every point of it.
    let from = origin / f64::from(CELL) - 0.5;
    let along = direction / f64::from(CELL);
    let mut best: Option<(f64, DVec3, u8)> = None;
    let mut within = |enter: f64, leave: f64| {
        walk(from, along, enter, leave, |cube, _, leave| {
            for corner in 0..8 {
                let cell = cube + I64Vec3::new(corner >> 2, corner >> 1 & 1, corner & 1);
                let held = voxels.at(cell);
                if !if wet { water(held) } else { solid(held) } {
                    continue;
                }
                for axis in 0..3 {
                    let sign = if cell[axis] == cube[axis] { 1 } else { -1 };
                    let beside = voxels.at(cell + I64Vec3::AXES[axis] * i64::from(sign));
                    if solid(beside) || wet && water(beside) {
                        continue;
                    }
                    let origin = origin - (cell.as_dvec3() + 0.5) * f64::from(CELL);
                    between(voxels, cell, axis, sign, wet, |face| {
                        for i in 1..face.len - 1 {
                            if let Some((time, normal, weights)) = meet(origin, direction, [0, i, i + 1].map(|i| face.corners[i].as_dvec3()))
                                && best.is_none_or(|(best, ..)| time < best)
                            {
                                best = Some((time, normal, face.materials[nearest(weights, i)]));
                            }
                        }
                    });
                }
            }
            best.is_none_or(|(time, ..)| time > leave)
        })
    };
    let (chunk_from, chunk_along) = (from / f64::from(CHUNK), along / f64::from(CHUNK));
    // (past as many chunks as hold cells, the ray looks for those instead: a scaled camera's is as long as a float is)
    if chunk_along.abs().element_sum() > voxels.held().len() as f64 {
        let mut chunks = Vec::new();
        for chunk in voxels.held() {
            // (a cube reaches one cell on: a chunk's cells are in cubes from one before its first)
            let low = (chunk * CHUNK).as_dvec3() - 1.0;
            chunks.extend(meets_box(low - from, low + f64::from(CHUNK) + 1.0 - from, along));
        }
        chunks.sort_unstable_by(|(a, _), (b, _)| a.total_cmp(b));
        for (enter, leave) in chunks {
            if !within(enter, leave) {
                break;
            }
        }
        return best;
    }
    walk(chunk_from, chunk_along, 0.0, 1.0, |chunk, enter, leave| {
        // (into the next chunk from a chunk's last)
        !(0..8).any(|i| voxels.holds(chunk.as_ivec3() + IVec3::new(i >> 2, i >> 1 & 1, i & 1))) || within(enter, leave)
    });
    best
}

#[cfg(test)]
thread_local! {
    /// The boxes of cells [`sweep`] looked at
    static LOOKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Where a ray meets a triangle's outer side: the share of `direction`, the normal, and the corners' weights there
fn meet(origin: DVec3, direction: DVec3, [a, b, c]: [DVec3; 3]) -> Option<(f64, DVec3, [f64; 3])> {
    let normal = (b - a).cross(c - a);
    let into = normal.dot(direction);
    if into >= 0.0 {
        return None;
    }
    let time = normal.dot(a - origin) / into;
    if !(-ENDS..=1.0 + ENDS).contains(&time) {
        return None;
    }
    let time = time.clamp(0.0, 1.0);
    let weights = weights(origin + direction * time, [a, b, c]);
    // (corners are f32: a ray through an edge meets one of its two faces)
    weights.iter().all(|&weight| weight >= -1e-6).then(|| (time, normal.normalize(), weights))
}

/// The barycentric weights of a point on a triangle's plane
fn weights(at: DVec3, [a, b, c]: [DVec3; 3]) -> [f64; 3] {
    let (u, v, at) = (b - a, c - a, at - a);
    let normal = u.cross(v);
    let area = normal.length_squared();
    let (second, third) = (at.cross(v).dot(normal) / area, u.cross(at).dot(normal) / area);
    [1.0 - second - third, second, third]
}

/// Which corner of a face a point is nearest to, by its weights in the triangle of the face's corners 0, `i` and `i + 1`
fn nearest(weights: [f64; 3], i: usize) -> usize {
    if weights[0] >= weights[1] && weights[0] >= weights[2] { 0 } else if weights[1] >= weights[2] { i } else { i + 1 }
}

/// Visits the unit cubes from `from` along `along`, each with when the ray enters and leaves it, between two shares of `along`, while
/// `visit` returns true; whether it always did. They go on past the ends of the grid.
fn walk(from: DVec3, along: DVec3, start: f64, end: f64, mut visit: impl FnMut(I64Vec3, f64, f64) -> bool) -> bool {
    let mut cube = (from + along * start).floor().as_i64vec3();
    let step = DVec3::select(along.cmplt(DVec3::ZERO), DVec3::NEG_ONE, DVec3::ONE);
    let mut enter = start;
    // (a cube for each whole number passed along an axis, and some to spare for rounding: never without end)
    let most = (along.abs() * (end - start)).ceil().element_sum() as u64 + 8;
    for _ in 0..most {
        let bounds = cube.as_dvec3() + step.max(DVec3::ZERO);
        let crossing = DVec3::select(along.cmpeq(DVec3::ZERO), DVec3::INFINITY, (bounds - from) / along);
        let axis = crossing.min_position();
        let leave = crossing[axis].max(enter);
        if !visit(cube, enter, leave.min(end)) {
            return false;
        }
        // (what ends on the side of a cube touches the next one too)
        if leave > end + ENDS {
            return true;
        }
        cube[axis] += step[axis] as i64;
        enter = leave;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::terrain::MATERIALS;

    fn index(name: &str) -> u8 {
        MATERIALS.iter().position(|&material| material == name).unwrap() as u8
    }

    fn top(voxels: &Voxels, cell: IVec3) -> f32 {
        let mut top = f32::NEG_INFINITY;
        faces(voxels, cell.as_i64vec3(), |towards, face| {
            if towards == IVec3::Y {
                top = face.corners().iter().fold(top, |top, corner| top.max(corner.y));
            }
        });
        top
    }

    /// studio_terrain_surface.luau "flat": over a slab 4 studs high, a top cell of occupancy 0.1 to 1 puts the ground at 6.41 to 10, and one of a 256th at 6.015625
    #[test]
    fn a_flat_top_lies_at_its_occupancy_above_the_cells_centre() {
        for (byte, height) in [(0, 6.015625), (25, 6.40625), (127, 8.0), (255, 10.0)] {
            let mut voxels = Voxels::default();
            for x in 0..5 {
                for z in 0..5 {
                    voxels.set(IVec3::new(x, 0, z), Cell { material: index("Grass"), occupancy: 255 });
                    voxels.set(IVec3::new(x, 1, z), Cell { material: index("Grass"), occupancy: byte });
                }
            }
            let cell = IVec3::new(2, 1, 2);
            assert_eq!(centre(cell.as_i64vec3()).y + top(&voxels, cell), height, "{byte}");
        }
    }

    /// "lone": a full cell reaches 4/3 stud from its centre, a half full one 2/3, a Brick one its own faces, and Water nothing
    #[test]
    fn a_lone_cell_keeps_its_measured_size() {
        for (material, byte, reach) in [("Grass", 255, 4.0 / 3.0), ("Grass", 127, 2.0 / 3.0), ("Brick", 255, 2.0), ("Brick", 127, 2.0)] {
            let mut voxels = Voxels::default();
            voxels.set(IVec3::ZERO, Cell { material: index(material), occupancy: byte });
            let mut found = 0;
            faces(&voxels, I64Vec3::ZERO, |towards, face| {
                found += 1;
                assert_eq!(face.len, 4);
                let [a, b, c, _] = face.corners;
                assert_eq!((b - a).cross(c - a).normalize(), towards.as_vec3(), "a face looks outwards");
                for corner in face.corners() {
                    assert!((corner.abs() - reach).abs().max_element() < 1e-5, "{material} {byte}: {corner}");
                }
            });
            assert_eq!(found, 6);
        }
        let mut voxels = Voxels::default();
        voxels.set(IVec3::ZERO, Cell { material: WATER, occupancy: 255 });
        faces(&voxels, I64Vec3::ZERO, |_, _| panic!("Water has a surface"));
    }

    /// One cell two million studs out, inside a box of 30 trillion chunks
    #[test]
    fn a_sweep_looks_at_the_chunks_that_hold_cells_alone() {
        let mut voxels = Voxels::default();
        voxels.set(IVec3::new(500_000, 0, 0), Cell { material: index("Grass"), occupancy: 255 });
        let looked = |reach: f32, voxels: &Voxels| {
            LOOKED.with(|looked| looked.set(0));
            assert!(sweep(voxels, Vec3::splat(-reach), Vec3::splat(reach), Vec3::NEG_Y, false, |_, _| None).is_none());
            LOOKED.with(std::cell::Cell::get)
        };
        assert_eq!(looked(1e6, &voxels), 0, "out of reach");
        let found = looked(3e6, &voxels);
        // (its chunk halved down to its cells, once for the ground and once for Water)
        assert!((1..=2 * (2 * 4096 - 1)).contains(&found), "{found} boxes for one cell");
        for at in 1..=9 {
            voxels.set(IVec3::new(500_000 - at * 50_000, 0, 0), Cell { material: index("Grass"), occupancy: 255 });
        }
        let ten = looked(3e6, &voxels);
        assert!(ten <= found * 10, "{ten} boxes for ten cells, {found} for one");
        let engine = crate::Engine::new(crate::Options { mode: "play".into(), run_context: crate::RunContext::Server, local_player: false, ..Default::default() }).unwrap();
        let vm = mlua::Lua::new();
        crate::lua::start(&vm, &engine).unwrap();
        crate::world::tests::run(&vm, &engine, r#"
            workspace.Terrain:FillBlock(CFrame.new(2000002, 2, 2), Vector3.one * 4, Enum.Material.Grass)
            local grow = RaycastParams.new()
            grow.SizeGradient = 1000000
            assert(workspace:Spherecast(Vector3.zero, 1, -Vector3.yAxis, grow) == nil)
        "#);
    }

    /// A ray of a trillion studs, past and through cells, finds what one of 200 does
    #[test]
    fn a_ray_however_long_ends() {
        let mut voxels = Voxels::default();
        for at in 0..4096 {
            voxels.set(IVec3::new(at / 64, -1, at % 64), Cell { material: index("Grass"), occupancy: 255 });
        }
        for along in [Vec3::new(0.4, -1.0, 0.3), Vec3::new(-0.2, -1.0, 0.1), Vec3::NEG_Y, Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0)] {
            for from in [Vec3::new(120.3, 40.0, 90.7), Vec3::new(9.0, 9.0, 9.0)] {
                let short = ray(&voxels, from, along * 200.0, false);
                let long = ray(&voxels, from, along * 1e12, false);
                assert_eq!(short.is_some(), long.is_some(), "{from} {along}");
                assert_eq!(short.is_some(), along.y < 0.0, "{from} {along}");
                if let (Some(short), Some(long)) = (short, long) {
                    assert!((short.0 * 200.0 - long.0 * 1e12).abs() < 1e-3 && short.1.abs_diff_eq(long.1, 1e-9) && short.2 == long.2);
                }
            }
        }
        assert!(ray(&voxels, Vec3::ZERO, Vec3::splat(f32::MAX / 4.0), false).is_none());
    }

    /// The first and the last cell of the grid: rays that pass them go on beyond it, and what looks there finds nothing more
    #[test]
    fn the_ends_of_the_grid_are_passed() {
        for (end, along) in [(i32::MIN, -1e10), (i32::MAX, 1e10)] {
            let cell = IVec3::new(end, 0, 0);
            let mut voxels = Voxels::default();
            voxels.set(cell, Cell { material: index("Grass"), occupancy: 255 });
            let along = Vec3::new(along, 0.0, 0.0);
            // (a lone cell reaches 4/3 stud from its centre)
            for (height, hit) in [(2.0, true), (3.9, false)] {
                assert_eq!(ray(&voxels, Vec3::new(0.0, height, 2.0), along, false).is_some(), hit, "{end} {height}");
            }
            let met = std::cell::Cell::new(0);
            sweep(&voxels, Vec3::ONE, Vec3::splat(3.0), along, false, |_, _| {
                met.set(met.get() + 1);
                None
            });
            assert!(met.get() > 0, "{end}");
            assert!(voxels.any_within(cell - IVec3::Y, cell + IVec3::Y), "{end}");
            assert!(!voxels.any_within(cell + IVec3::Y, cell + IVec3::Y * 2), "{end}");
        }
    }

    /// "water", "from" and the filters: a full Water cell's surface lies at its top, the ground's 2 studs over its own
    #[test]
    fn rays_meet_the_ground_and_its_water_from_outside() {
        let engine = crate::Engine::new(crate::Options { mode: "play".into(), run_context: crate::RunContext::Server, local_player: false, ..Default::default() }).unwrap();
        let vm = mlua::Lua::new();
        crate::lua::start(&vm, &engine).unwrap();
        crate::world::tests::run(&vm, &engine, r#"
            local V, M, terrain = Vector3.new, Enum.Material, workspace.Terrain
            terrain:FillBlock(CFrame.new(0, -4, 0), V(64, 8, 64), M.Sand)
            terrain:FillBlock(CFrame.new(-16, 4, 0), V(32, 8, 64), M.Water)
            local dry, without = RaycastParams.new(), RaycastParams.new()
            dry.IgnoreWater, without.FilterDescendantsInstances = true, { terrain }
            local function met(result, y, material)
                assert(result and result.Instance == terrain and result.Material == material, tostring(result))
                assert(math.abs(result.Position.Y - y) < 1e-4 and math.abs(result.Distance - math.abs(50 - y)) < 1e-4, tostring(result))
                assert(result.Normal == Vector3.yAxis, tostring(result.Normal))
            end
            local wet, down = V(-15.7, 50, 0.3), V(0, -100, 0)
            met(workspace:Raycast(wet, down), 8, M.Water)
            met(workspace:Raycast(wet, down, dry), 2, M.Sand)
            met(workspace:Raycast(V(15.7, 50, 0.3), down), 2, M.Sand)
            assert(workspace:Raycast(wet, down, without) == nil, "filtered out")
            assert(workspace:Raycast(V(15.7, 50, 0.3), V(0, -47, 0)) == nil, "too short")
            assert(workspace:Raycast(V(15.7, 0, 0.3), V(0, 50, 0)) == nil, "out of the ground")
            assert(workspace:Raycast(V(1e30, 50, 0), V(0, -100, 0)) == nil, "past every cell")
            -- on the ground to the bit at either end, short of it and past it: on Sand its top lies on the side of a cube, on Brick in the middle
            terrain:FillBlock(CFrame.new(100, -4, 0), V(64, 8, 64), M.Brick)
            for x, top in { [15.7] = 2, [100.3] = 0 } do
                for past, hit in { [-0.01] = false, [-1 / 1024] = false, [0] = true, [1 / 1024] = true, [0.01] = true } do
                    local ends = workspace:Raycast(V(x, top + 10, 0.3), V(0, -10 - past, 0))
                    assert((ends ~= nil) == hit and (not hit or math.abs(ends.Distance - 10) < 1e-4), `ends {past} past {top}: {ends}`)
                    local starts = workspace:Raycast(V(x, top - past, 0.3), V(0, -1, 0))
                    assert((starts ~= nil) == (past <= 0) and (not starts or math.abs(starts.Distance + past) < 1e-4), `starts {past} past {top}: {starts}`)
                end
                local side = workspace:Raycast(V(x, top - 20, 0.3), V(0, 20 - 8 - 2 * top, 0))
                assert(side and side.Normal == -Vector3.yAxis and math.abs(side.Distance - (12 - 2 * top)) < 1e-4, `up to {top}: {side}`)
            end
            local part, at, normal, material = workspace:FindPartOnRay(Ray.new(wet, down), nil, false, true)
            assert(part == terrain and math.abs(at.Y - 2) < 1e-4 and normal == Vector3.yAxis and material == M.Sand)
            for ignore, y in { ["true"] = 2, ["false"] = 8, [1] = 2, [0] = 8, [-0.5] = 2 } do
                local ray, seen = Ray.new(wet, down), {}
                seen[1], seen[2], seen[3] = select(2, workspace:FindPartOnRay(ray, nil, false, ignore)),
                    select(2, workspace:FindPartOnRayWithIgnoreList(ray, {}, false, ignore)), select(2, workspace:FindPartOnRayWithWhitelist(ray, { terrain }, ignore))
                for i = 1, 3 do assert(math.abs(seen[i].Y - y) < 1e-4, `ignoring water {ignore}: {seen[i]}`) end
            end
            local lid = Instance.new("Part")
            lid.Anchored, lid.Position, lid.Parent = true, V(15.7, 5, 0.3), workspace
            assert(workspace:Raycast(V(15.7, 50, 0.3), down).Instance == lid, "the part above")
            lid.Position = V(15.7, 2 - lid.Size.Y / 2, 0.3)
            met(workspace:Raycast(V(15.7, 50, 0.3), down), 2, M.Sand)
            lid.Position = V(15.7, -5, 0.3)
            met(workspace:Raycast(V(15.7, 50, 0.3), down), 2, M.Sand)
        "#);
    }

    /// studio_terrain_casts.luau: over a slab with the ground at 6 and its end at x 64, where a sphere, a box and a wedge stop
    #[test]
    fn cast_shapes_stop_on_the_ground() {
        let engine = crate::Engine::new(crate::Options { mode: "play".into(), run_context: crate::RunContext::Server, local_player: false, ..Default::default() }).unwrap();
        let vm = mlua::Lua::new();
        crate::lua::start(&vm, &engine).unwrap();
        crate::world::tests::run(&vm, &engine, r#"
            local V, M, terrain = Vector3.new, Enum.Material, workspace.Terrain
            terrain:FillBlock(CFrame.new(32, 2, 32), V(64, 4, 64), M.Grass)
            local down = V(0, -80, 0)
            local function met(result, distance, normal, at)
                assert(result and result.Instance == terrain and result.Material == M.Grass, tostring(result))
                assert(math.abs(result.Distance - distance) < 1e-3, `{result.Distance}, not {distance}`)
                assert((result.Normal - normal).Magnitude < 1e-3, `{result.Normal}, not {normal}`)
                assert(not at or (result.Position - at).Magnitude < 1e-2, `{result.Position}, not {at}`)
            end
            local over, up, slope = V(33.3, 40, 31.7), Vector3.yAxis, V(0.44721, 0.89443, 0)
            met(workspace:Spherecast(over, 1.5, down), 32.5, up, V(33.3, 6, 31.7))
            met(workspace:Spherecast(V(62.3, 40, 31.7), 1.5, down), 33.47295, slope, V(61.62918, 5.18541, 31.7))
            met(workspace:Spherecast(V(65.3, 40, 31.7), 1.5, down), 35.25167, V(0.86666, 0.49889, 0), V(64, 4, 31.7))
            assert(workspace:Spherecast(V(66.3, 40, 31.7), 1.5, down) == nil, "beside the slab")
            met(workspace:Spherecast(V(33.3, 7, 31.7), 1.5, V(0, -40, 0)), 0.25167, V(0.86660, 0.49900, 0), V(32, 6, 31.7))
            local size, turn = V(2, 1, 3), CFrame.Angles(math.rad(20), math.rad(35), math.rad(50))
            met(workspace:Blockcast(CFrame.new(over), size, down), 33.5, up, V(33.53333, 6, 30.97143))
            met(workspace:Blockcast(turn + over, size, down), 32.50693, up, V(33.94757, 6, 32.62271))
            met(workspace:Blockcast(turn + V(65.3, 40, 31.7), size, down), 35.51146, V(0.58595, 0.81035, 0), V(64, 4, 30.54220))
            assert(workspace:Blockcast(CFrame.new(65.3, 40, 31.7), size, down) == nil, "beside the slab")
            assert(workspace:Blockcast(CFrame.new(33.3, 3, 31.7), size, V(0, 40, 0)) == nil, "out of the ground")
            local wedge, margin, grow, without = Instance.new("WedgePart"), RaycastParams.new(), RaycastParams.new(), RaycastParams.new()
            wedge.Size, margin.Margin, grow.SizeGradient, without.FilterDescendantsInstances = V(2, 2, 3), 0.5, 1, { terrain }
            met(workspace:Shapecast(wedge, down, nil, CFrame.new(V(62.3, 40, 31.7))), 33.65, slope)
            met(workspace:Raycast(over, down, margin), 33.5, up, V(33.3, 6, 31.7))
            met(workspace:Spherecast(over, 1.5, down, grow), 31.90184, up, V(33.3, 6, 31.7))
            met(workspace:Blockcast(CFrame.new(over), V(6, 6, 6), down, grow), 29.87952, up)
            met(workspace:Spherecast(V(33.3, 8, 31.7), 1.5, V(1, 0, 0), grow), 0.33333, up, V(33.63333, 6, 31.7))
            met(workspace:Blockcast(CFrame.new(33.3, 6.9, 31.7), size, V(1, 0, 0), grow), 0.8, up)
            assert(workspace:Spherecast(V(33.3, 8, 31.7), 1.5, V(1, 4, 0), grow) == nil, "off the ground faster than it grows")
            met(workspace:Blockcast(turn + V(63.3, 40, 31.7), size, down), 34.46086, slope, V(62.22897, 4.88551, 30.30698))
            assert(workspace:Spherecast(over, 1.5, down, without) == nil, "filtered out")
            local lid = Instance.new("Part")
            lid.Anchored, lid.Size, lid.Position, lid.Parent = true, V(8, 2, 8), V(33, 5.5, 32), workspace
            assert(workspace:Spherecast(over, 1.5, down).Instance == lid, "the part above")
            lid.Position = V(33, 5, 32)
            met(workspace:Spherecast(over, 1.5, down), 32.5, up)
            met(workspace:Raycast(over, down), 34, up)
            terrain:FillBlock(CFrame.new(32, 8, 32), V(64, 8, 64), M.Water)
            assert(workspace:Spherecast(over, 1.5, down).Material == M.Water)
            -- (a negative side, over a Brick top at 4 with a part's top at 3 under it)
            terrain:FillBlock(CFrame.new(132, 2, 32), V(64, 4, 64), M.Brick)
            lid.Position = V(132, 2, 32)
            local result = workspace:Blockcast(CFrame.new(132, 10, 32), V(2, -4, 2), V(0, -10, 0))
            assert(result.Instance == terrain and math.abs(result.Distance - 4) < 1e-5, `{result.Instance} at {result.Distance}`)
        "#);
    }
}
