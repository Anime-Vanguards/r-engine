//! The surface of the Terrain's solid cells, which parts and characters stand on (world/physics/terrain.rs).
//!
//! It is a surface net (Gibson, "Constrained elastic surface nets", 1998) over the cells' centres, as measured in Studio 0.751 with
//! rays from above and from six sides (tools/parity/probes/studio_terrain_surface.luau, two sessions alike):
//! - Every cell that is not empty is solid, one filled to a 256th too, but Water. The surface crosses the line from a solid cell's centre to an empty
//!   neighbour's at the solid cell's occupancy: over a full cell it lies half a cell above the cell's top, over a half full one at its top.
//! - Each cube of 8 centres the surface passes through has one vertex, the mean of the crossings on its edges (a lone full cell
//!   reaches 4/3 stud from its centre on each side), and the material chosen in pairs by occupancy (see vertex).
//! - A Brick or WoodPlanks vertex lies in the middle of its cube, so those two keep the cells' own faces.
//! - Water has the same surface towards the air, 2 studs lower, with the ground's cells counted in: it ends halfway to a shore's. It has
//!   none towards the ground.
//! - Each pair of a solid cell and an empty neighbour has a quad between the 4 vertices around it, split from the second
//!   to the fourth when both of those and at least one other share a material, otherwise from the first to the third.
//! - A ray that ends or starts on the surface to the bit meets it (one that ends or starts so on a part's top does not).
//! - A ray meets a face from outside only, and reads the material of the corner nearest to the hit in space.
//! - A cast shape meets the same triangles, also from outside only, and each by itself: one it touches at the start lets it through, while
//!   those further on still stop it (tools/parity/probes/studio_terrain_casts.luau).
//!
//! Not matched: Studio roughens some materials (Rock, Slate, Basalt, CrackedLava, Ice and Cobblestone read up to a stud lower than this).
//! Play-mode casts see the last simulation step (world/terrain.rs), while ReadVoxels sees edits immediately.
use glam::{DVec3, I64Vec3, IVec3, Vec3};

use super::terrain::{CELL, CHUNK, Cell, Voxels};


#[doc(hidden)]
pub const WATER: u8 = 1;
/// How far under where a solid cell's would lie a Water cell's surface does, in studs
const WATER_DROP: f64 = 2.0;
/// The materials whose vertices keep to the cells' corners: Brick and WoodPlanks, by their index in [`super::terrain::MATERIALS`]
const BLOCKY: [u8; 2] = [5, 7];

/// How far past its ends a ray still meets the surface, as a share of it, for rounding: one that ends or starts on it to the bit does
/// (Studio; a part's top as high is missed there)
const ENDS: f64 = 1e-9;

/// A piece of the surface between a solid cell and an empty neighbour: 3 or 4 corners, counter-clockwise from outside
#[doc(hidden)]
pub struct Face {
    #[doc(hidden)]
    pub corners: [Vec3; 4],
    /// Each corner's material, as a cell holds it
    materials: [u8; 4],
    #[doc(hidden)]
    pub len: usize,
}

impl Face {
    // Studio's ray distances round with the vertices in world-space float32 (studio_terrain_surface, from -X
    // and +Z). At the ends of the grid even the cell centre would lose precision, so keep its local offsets.
    fn triangle(&self, at: DVec3, i: usize) -> [DVec3; 3] {
        let exact = at.as_vec3().as_dvec3() == at;
        [0, i, i + 1].map(|j| {
            let world = at + self.corners[j].as_dvec3();
            if exact { world.as_vec3().as_dvec3() } else { world }
        })
    }

    pub fn corners(&self) -> &[Vec3] {
        &self.corners[..self.len]
    }
}

#[doc(hidden)]
pub fn solid(cell: Cell) -> bool {
    !cell.is_empty() && cell.material != WATER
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
    let mut votes = [(0u8, 0u16); 8];
    let mut count = 0;
    let filled = |cell| solid(cell) || wet && water(cell);
    // Round each XY square in turn, skipping empty cells before pairing (Studio 0.751, rays at 968
    // mixed corners and the six sides of studio_terrain_surface). Bits from high to low are X, Y, Z.
    for i in [0, 4, 6, 2, 1, 5, 7, 3] {
        let cell = cells[i];
        if !filled(cell) {
            continue;
        }
        votes[count] = (cell.material, cell.steps());
        count += 1;
        for bit in [4, 2, 1] {
            if !filled(cells[i ^ bit]) {
                let from = offset(i).as_vec3();
                sum += from.lerp(offset(i ^ bit).as_vec3(), cell.read() as f32);
                crossings += 1;
            }
        }
    }
    // Like materials add, otherwise the fuller one wins (lower slot on a tie). An odd last vote
    // carries over to the next round. Even eight full cells fit in a u16.
    while count > 1 {
        for i in 0..count / 2 {
            let ((a, left), (b, right)) = (votes[i * 2], votes[i * 2 + 1]);
            votes[i] = if a == b {
                (a, left + right)
            } else if left > right || left == right && a < b {
                (a, left)
            } else {
                (b, right)
            };
        }
        if count % 2 == 1 {
            votes[count / 2] = votes[count - 1];
        }
        count = count.div_ceil(2);
    }
    let material = votes[0].0;
    let base = voxels.slot(material).map_or(material, |slot| slot.base);
    let at = if BLOCKY.contains(&base) || crossings == 0 { Vec3::splat(0.5) } else { sum / crossings as f32 };
    (at * CELL, if wet { WATER } else { material })
}

/// The faces between a cell and its empty neighbour along `axis` on the side of `sign`, about the cell's [`centre`]
#[doc(hidden)]
pub fn between(voxels: &Voxels, cell: I64Vec3, axis: usize, sign: i32, wet: bool, mut found: impl FnMut(Face)) {
    let low = if sign > 0 { cell } else { cell - I64Vec3::AXES[axis] };
    let (b, c) = (I64Vec3::AXES[(axis + 1) % 3], I64Vec3::AXES[(axis + 2) % 3]);
    let mut quad = [low - b - c, low - c, low, low - b].map(|cube| {
        let (at, material) = vertex(voxels, cube, wet);
        (at + (cube - cell).as_vec3() * CELL, material)
    });
    if quad[1].1 == quad[3].1 && (quad[0].1 == quad[1].1 || quad[2].1 == quad[1].1) {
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
#[doc(hidden)]
pub fn ray(voxels: &Voxels, origin: Vec3, direction: Vec3, ignore_water: bool) -> Option<(f64, DVec3, u8)> {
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
#[doc(hidden)]
pub fn sweep(voxels: &Voxels, lo: Vec3, hi: Vec3, direction: Vec3, ignore_water: bool, meet: impl Fn([DVec3; 3], f64) -> Option<(f64, DVec3, DVec3)>) -> Option<(f64, DVec3, DVec3, u8)> {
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
            if crate::spatial::testing::on() {
                LOOKED.with(|looked| looked.set(looked.get() + 1));
            }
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
                        let corners = face.triangle(at, i);
                        if let Some((time, normal, point)) = meet(corners, best.map_or(1.0, |(time, ..)| time)) {
                            best = Some((time, normal, point, face.materials[nearest(point, corners, i)]));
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
                    let at = (cell.as_dvec3() + 0.5) * f64::from(CELL);
                    between(voxels, cell, axis, sign, wet, |face| {
                        for i in 1..face.len - 1 {
                            let corners = face.triangle(at, i);
                            if let Some((time, normal, point)) = meet(origin, direction, corners)
                                && best.is_none_or(|(best, ..)| time < best)
                            {
                                best = Some((time, normal, face.materials[nearest(point, corners, i)]));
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


thread_local! {
    /// The boxes of cells [`sweep`] looked at
    pub static LOOKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Where a ray meets a triangle's outer side: the share of `direction`, the normal, and the point of contact
fn meet(origin: DVec3, direction: DVec3, [a, b, c]: [DVec3; 3]) -> Option<(f64, DVec3, DVec3)> {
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
    let point = origin + direction * time;
    let weights = weights(point, [a, b, c]);
    // (corners are f32: a ray through an edge meets one of its two faces)
    weights.iter().all(|&weight| weight >= -1e-6).then(|| (time, normal.normalize(), point))
}

/// The barycentric weights of a point on a triangle's plane
fn weights(at: DVec3, [a, b, c]: [DVec3; 3]) -> [f64; 3] {
    let (u, v, at) = (b - a, c - a, at - a);
    let normal = u.cross(v);
    let area = normal.length_squared();
    let (second, third) = (at.cross(v).dot(normal) / area, u.cross(at).dot(normal) / area);
    [1.0 - second - third, second, third]
}

/// The closest corner of this triangle in space. On an uneven surface it need not have the largest barycentric weight.
fn nearest(point: DVec3, corners: [DVec3; 3], i: usize) -> usize {
    let [a, b, c] = corners.map(|corner| point.distance_squared(corner));
    if a <= b && a <= c { 0 } else if b <= c { i } else { i + 1 }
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
