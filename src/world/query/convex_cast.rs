//! How a client casts a ball, a box or a wedge against a box, a truss, a wedge or a corner wedge (Spherecast, Blockcast and
//! Shapecast): the GJK ray cast of G. van den Bergen, "Ray Casting against General Convex Objects with Application to Continuous
//! Collision Detection" (2004), in float32, in the frame of the part it meets. The nearest point of a simplex comes from the case
//! analysis of C. Ericson's "Real-Time Collision Detection" as Bullet's btVoronoiSimplexSolver has it (zlib licence).
//!
//! `x`, the caster's centre, moves along the path to `from + path * time`. Each step takes the corner of the part furthest along `v`
//! less the caster's furthest against it. While the plane there still parts the two shapes, `x` moves on to it and `v` is kept as
//! the contact's normal; then `v` is found again, from the nearest point of the corners' simplex to `x`. The cast ends when a step
//! neither moves `x` nor brings a new corner, or when `x` is on the shapes' difference ([`TOUCHING`]).
//!
//! What a client's answers settle (Studio 0.751, a client and a server alike, two takes each of 768 casts at one
//! part and 560 at two or three; tools/parity/probes/cast_shapes.luau holds a part of them, query_edges.luau and query_wedges.luau
//! the published ones):
//! - The path is a unit direction and a length ([`Path`]): the direction is turned into the part's frame, then made as long as the
//!   path. On a slanted path that is a last bit from the path as given, enough to pick another of two parts in one place.
//! - The hit's Position is the simplex's weights on the part's own corners, a sphere's too: a point on the part's surface that
//!   follows from the steps taken, not the middle of what touches.
//! - The Distance is the time as float32 times the path's length: a sphere's times the length itself, a box's or a wedge's times
//!   that of the path as turned into the part's frame. So a box 9 studs up can read 8.99999905.
//! - A box's or a wedge's centre comes into the part's frame as a product of two frames does: each centre turned by itself, then
//!   subtracted. A ball's is subtracted first. (Of 144 casts of boxes and wedges at a turned part, 133 Positions are then exact,
//!   and 17 the other way round.)
//! - Of corners equally far, the first in the shape's order counts ([`Corners`]), but on a wedge that is hit the corner of the step
//!   before counts only when no other is as far. Rule and orders are fitted. With them every one of the 559 recorded hits at one
//!   part has its Position to 0.001 studs; without the rule no order of a wedge's corners has, because two casts of a wedge onto a
//!   wedge's slope ask for opposite ones. A box that is hit doesn't follow it: a box cast onto one of its own size meets it at the
//!   first corner. A corner wedge is taken to follow it as a wedge does (inferred: its recorded casts answer alike either way).
//!   A box's + sides come first, and a wedge has one order as the part and one when it is cast. No cast of a corner wedge is
//!   recorded: it takes the order it has as a part (inferred).
//! - Which corner is the furthest is told without float32's rounding (fitted: with it a few Distances have another last digit in
//!   each order of adding the three products, and in the order x, y, z a wedge cast at a turned wedge's slope lands 0.2 studs along
//!   the edge of contact).
//! - From a triangle, `v` is the triangle's normal times its plane's distance, taken from the second corner (fitted: 427 of the 559
//!   Normals are then exact and 397 of the Distances, from the first corner 392 and 389).
//! - A cast that touches only at its start or only at its end misses.
//! - After a hit the path is as long as its Distance, and a later part of the walk counts only where it stops that path short:
//!   which of two parts in one place is hit follows from the rounding of the first one's Distance ([`super::cast_shapes`]). All 560
//!   casts at two or three parts hit the part a client hits, at its Distance.
//!
//! Not matched: the last bit of a Position, a Normal or a Distance in some casts, most of them on a slant.

use glam::{Affine3A, Vec3};

use crate::spatial::world::convex::{Hull, Kind};

/// The most steps of a cast: most end within 11, one that a last rounding keeps moving to and fro ends here
const STEPS: usize = 32;

/// How near the shapes' difference `x` counts as on it, so that the cast ends (fitted: the casts recorded answer alike from 4e-6
/// to 3e-4, and past either end some answer otherwise: below it a box 16 studs up or more, whose float steps are 2e-6 there,
/// takes a step a client doesn't; a ball's centre never comes so near)
const TOUCHING: f32 = 1e-5;

/// A cast's way, or what its hits left of it: a unit direction (zero for no way at all) and a length
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct Path {
    along: Vec3,
    #[doc(hidden)]
    pub length: f32,
}

impl Path {
    #[doc(hidden)]
    pub fn of(way: Vec3) -> Path {
        Path { along: way.normalize_or_zero(), length: way.length() }
    }

    fn whole(&self) -> Vec3 {
        self.along * self.length
    }
}

/// A convex shape's corners about its centre, and the orders they are tried in: of equally far ones the first counts (but see
/// [`Corners::furthest`])
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct Corners {
    at: [Vec3; 8],
    /// The order as the part a cast meets, and as the shape that is cast
    met: &'static [u8],
    cast: &'static [u8],
    /// Whether, as the part, the corner a step took gives way in the next to any other as far
    gives_way: bool,
}

impl Corners {
    #[doc(hidden)]
    pub fn of_box(half: Vec3) -> Corners {
        const ORDER: &[u8] = &[7, 6, 5, 4, 3, 2, 1, 0];
        let sign = |corner: usize, bit: usize| if corner & bit == 0 { -1.0 } else { 1.0 };
        Corners { at: std::array::from_fn(|corner| half * Vec3::new(sign(corner, 1), sign(corner, 2), sign(corner, 4))), met: ORDER, cast: ORDER, gives_way: false }
    }

    /// A wedge's or a corner wedge's, numbered as [`Hull::vertices`] are
    #[doc(hidden)]
    pub fn of_hull(hull: &Hull) -> Corners {
        let mut at = [Vec3::ZERO; 8];
        at[..hull.vertices().len()].copy_from_slice(hull.vertices());
        let (met, cast): (&[u8], &[u8]) = match hull.kind {
            Kind::Wedge => (&[0, 1, 2, 3, 5, 4], &[1, 5, 2, 0, 4, 3]),
            Kind::CornerWedge => (&[1, 2, 3, 0, 4], &[1, 2, 3, 0, 4]),
        };
        Corners { at, met, cast, gives_way: true }
    }

    /// The corner furthest along `along`: of equally far ones the first in `order`, and `last` only when no other is as far
    fn furthest(&self, order: &[u8], along: Vec3, last: Option<u8>) -> u8 {
        // (in float64, so that the products' sum rounds no two corners together)
        let along = along.as_dvec3();
        let far = order.iter().map(|&corner| (corner, self.at[usize::from(corner)].as_dvec3().dot(along)));
        far.reduce(|best, next| if next.1 > best.1 || (next.1 >= best.1 && last == Some(best.0)) { next } else { best }).map_or(0, |best| best.0)
    }
}

/// What is cast, in the world: where its centre starts, and a ball's radius or a shape's corners
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct Caster {
    centre: Vec3,
    radius: f32,
    corners: Option<Corners>,
    /// How far it reaches from its centre
    reach: f32,
}

/// Where a cast first touches a part: the share of its path, the Distance, and the Normal and Position in the world
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct Touch {
    pub(super) time: f32,
    #[doc(hidden)]
    pub distance: f32,
    #[doc(hidden)]
    pub normal: Vec3,
    #[doc(hidden)]
    pub position: Vec3,
}

impl Caster {
    #[doc(hidden)]
    pub fn ball(centre: Vec3, radius: f32) -> Caster {
        Caster { centre, radius, corners: None, reach: radius }
    }

    /// A ball's centre and radius
    pub(super) fn as_ball(&self) -> Option<(Vec3, f32)> {
        self.corners.is_none().then_some((self.centre, self.radius))
    }

    /// A shape in `frame` (unit axes)
    #[doc(hidden)]
    pub fn shape(frame: &Affine3A, corners: &Corners) -> Caster {
        let axes = axes(frame);
        let reach = corners.at.iter().fold(0.0f32, |most, corner| most.max(corner.length()));
        let corners = Corners { at: corners.at.map(|corner| out_of(&axes, corner)), ..*corners };
        Caster { centre: Vec3::from(frame.translation), radius: 0.0, corners: Some(corners), reach }
    }

    /// Keep a negative side's offset in the corners so SizeGradient scales it about the original centre.
    pub(super) fn growing_block(frame: &Affine3A, size: Vec3) -> Caster {
        let mut corners = Corners::of_box(size.max(Vec3::ZERO) * 0.5);
        let offset = size.min(Vec3::ZERO) * 0.5;
        corners.at = corners.at.map(|corner| corner + offset);
        Self::shape(frame, &corners)
    }

    /// Whether `path` stays clear of all within `reach` of `centre`, as it does of most parts near it
    #[doc(hidden)]
    pub fn clears(&self, centre: Vec3, reach: f32, path: &Path) -> bool {
        let (to, path) = (centre - self.centre, path.whole());
        let whole = path.length_squared();
        let along = if whole > 0.0 { (to.dot(path) / whole).clamp(0.0, 1.0) } else { 0.0 };
        // (and a little, for the float steps of a long path)
        let near = self.reach + reach + 1e-3 + 1e-6 * whole.sqrt();
        (to - path * along).length_squared() > near * near
    }

    /// Its first touch along `path` with the part in `frame` (unit axes) whose corners are `target`; None when it misses or
    /// touches only at the start or the end
    #[doc(hidden)]
    pub fn meets(&self, frame: &Affine3A, target: &Corners, path: &Path) -> Option<Touch> {
        self.meets_scaled(frame, target, path, 0.0)
    }

    pub(super) fn meets_scaled(&self, frame: &Affine3A, target: &Corners, path: &Path, gradient: f32) -> Option<Touch> {
        let (axes, centre) = (axes(frame), Vec3::from(frame.translation));
        let mine = self.corners.map(|corners| Corners { at: corners.at.map(|corner| into(&axes, corner)), ..corners });
        // (a shape's frame is multiplied by the part's inverse, which rounds the two centres' products apart; a ball's is not)
        let from = if mine.is_some() { into(&axes, self.centre) - into(&axes, centre) } else { into(&axes, self.centre - centre) };
        let way = into(&axes, path.along) * path.length;
        let contact = if gradient == 0.0 {
            cast::<false>(mine.as_ref(), self.radius, target, from, way, 0.0)
        } else {
            cast::<true>(mine.as_ref(), self.radius, target, from, way, gradient)
        }?;
        let length = if mine.is_some() { way.length() } else { path.length };
        // (+ 0: no negative zero in a component, which a client's normal does not hold)
        Some(Touch { time: contact.time, distance: contact.time * length, normal: out_of(&axes, contact.normal) + Vec3::ZERO, position: centre + out_of(&axes, contact.at) })
    }
}

pub(super) fn axes(frame: &Affine3A) -> [Vec3; 3] {
    [frame.matrix3.x_axis, frame.matrix3.y_axis, frame.matrix3.z_axis].map(Vec3::from)
}

/// `v` along each of the axes
pub(super) fn into(axes: &[Vec3; 3], v: Vec3) -> Vec3 {
    Vec3::new(axes[0].dot(v), axes[1].dot(v), axes[2].dot(v))
}

pub(super) fn out_of(axes: &[Vec3; 3], v: Vec3) -> Vec3 {
    axes[0] * v.x + axes[1] * v.y + axes[2] * v.z
}

struct Contact {
    time: f32,
    /// From the target to the caster (unit)
    pub normal: Vec3,
    /// On the target
    at: Vec3,
}

/// The cast itself, in the target's frame: `caster`'s corners about its centre at `from` (none for a ball of `radius`)
fn cast<const GROW: bool>(caster: Option<&Corners>, radius: f32, target: &Corners, from: Vec3, path: Vec3, gradient: f32) -> Option<Contact> {
    // the target's furthest corner along `v` and, less the caster's furthest against it, the corner of the two shapes' difference
    let mut last = None;
    let mut pair = |v: Vec3| {
        let corner = target.furthest(target.met, v, last);
        last = target.gives_way.then_some(corner);
        let on = target.at[usize::from(corner)];
        let mine = caster.map_or(Vec3::ZERO, |caster| caster.at[usize::from(caster.furthest(caster.cast, -v, None))]);
        (on, mine)
    };
    let (on, mine) = pair(-path);
    let mut v = from - (on - mine);
    let (mut x, mut time, mut facing) = (from, 0.0f32, None);
    let mut simplex = Simplex::<GROW>::default();
    // With growth, the last step can be seen as a flat box moves across a face (extent_tiny, Studio 0.751).
    let touching = if GROW { f32::EPSILON.sqrt() } else { TOUCHING };
    for _ in 0..STEPS {
        let length = v.length();
        if length.is_nan() || length <= touching {
            break;
        }
        let (on, mine) = pair(v);
        let mut corner = if GROW { on - mine * (1.0 + gradient * time) } else { on - mine };
        let unit = v / length;
        let gap = unit.dot(x - corner) - radius;
        let moved = gap > 0.0;
        if moved {
            // The supporting plane moves with the caster's corner. Its velocity includes that corner's growth.
            let speed = unit.dot(if GROW { path + mine * gradient } else { path });
            if speed >= 0.0 {
                return None;
            }
            time -= gap / speed;
            if time > 1.0 {
                return None;
            }
            facing = Some(v);
            x = from + path * time;
            if GROW {
                // All pairs must describe the same instant, including the ones retained from earlier steps.
                let scale = 1.0 + gradient * time;
                for i in 0..simplex.count {
                    simplex.corner[i] = simplex.on[i] - simplex.mine[i] * scale;
                }
                corner = on - mine * scale;
            }
        }
        let known = simplex.corners().contains(&corner);
        if known && !moved {
            break;
        }
        if !known {
            simplex.push(corner, on, mine);
        }
        if !simplex.reduce(x) {
            // (no usable tetrahedron: drop the last corner and find the others' weights again for where x is now)
            simplex.count -= 1;
            simplex.reduce(x);
        }
        if GROW && simplex.count == 4 {
            break; // The four corners contain x, with its weights already found.
        }
        v = simplex.away(x);
    }
    let normal = facing?;
    (time > 0.0 && time < 1.0).then(|| Contact { time, normal: normal / normal.length(), at: simplex.touched() })
}

/// The corners found so far that hold the nearest point: of the two shapes' difference, the target's own, and their weights
#[derive(Default)]
struct Simplex<const GROW: bool> {
    corner: [Vec3; 4],
    mine: [Vec3; 4],
    on: [Vec3; 4],
    weight: [f32; 4],
    count: usize,
}

impl<const GROW: bool> Simplex<GROW> {
    fn corners(&self) -> &[Vec3] {
        &self.corner[..self.count]
    }

    fn push(&mut self, corner: Vec3, on: Vec3, mine: Vec3) {
        if GROW {
            self.mine[self.count] = mine;
        }
        (self.corner[self.count], self.on[self.count]) = (corner, on);
        self.count += 1;
    }

    /// Keeps the nearest point's corners and weights. False leaves the simplex unchanged (see `of_tetrahedron`).
    fn reduce(&mut self, x: Vec3) -> bool {
        let away = self.corner.map(|corner| x - corner);
        let nearest = match self.count {
            1 => Nearest { weight: [1.0, 0.0, 0.0, 0.0], holds: [true, false, false, false] },
            2 => of_segment(away[0], away[1]),
            3 => of_triangle([away[0], away[1], away[2]], [0, 1, 2]),
            _ => match of_tetrahedron::<GROW>(&away) {
                Some(nearest) => nearest,
                None => return false,
            },
        };
        let mut kept = 0;
        for i in 0..self.count {
            if nearest.holds[i] {
                if GROW {
                    self.mine[kept] = self.mine[i];
                }
                (self.corner[kept], self.on[kept], self.weight[kept]) = (self.corner[i], self.on[i], nearest.weight[i]);
                kept += 1;
            }
        }
        self.count = kept;
        true
    }

    /// From its nearest point to `x`
    fn away(&self, x: Vec3) -> Vec3 {
        let [a, b, c, _] = self.corner;
        match self.count {
            1 => x - a,
            2 => x - (a + (b - a) * self.weight[1]),
            _ => {
                let across = (b - a).cross(c - a);
                across * (across.dot(x - b) / across.dot(across))
            }
        }
    }

    /// Its nearest point on the target
    fn touched(&self) -> Vec3 {
        (1..self.count).fold(self.on[0] * self.weight[0], |sum, i| sum + self.on[i] * self.weight[i])
    }
}

/// The point of a simplex nearest to `x`: its corners' weights and which of them hold it
struct Nearest {
    weight: [f32; 4],
    holds: [bool; 4],
}

impl Nearest {
    /// Held by the corners `corners`, by `weights`
    fn on<const N: usize>(corners: [usize; N], weights: [f32; N]) -> Nearest {
        let mut nearest = Nearest { weight: [0.0; 4], holds: [false; 4] };
        for (corner, weight) in corners.into_iter().zip(weights) {
            (nearest.weight[corner], nearest.holds[corner]) = (weight, true);
        }
        nearest
    }
}

/// `a` and `b`: from each end to `x`, as for the others
fn of_segment(a: Vec3, b: Vec3) -> Nearest {
    // (from the first end to the second is a - b here)
    let along = a - b;
    let t = along.dot(a);
    if t > 0.0 {
        let whole = along.dot(along);
        if t < whole { Nearest::on([0, 1], [1.0 - t / whole, t / whole]) } else { Nearest::on([1], [1.0]) }
    } else {
        Nearest::on([0], [1.0])
    }
}

/// The triangle `[a, b, c]`, its corners numbered `[i, j, k]` in the simplex
fn of_triangle([a, b, c]: [Vec3; 3], [i, j, k]: [usize; 3]) -> Nearest {
    let (ab, ac) = (a - b, a - c);
    let (d1, d2) = (ab.dot(a), ac.dot(a));
    if d1 <= 0.0 && d2 <= 0.0 {
        return Nearest::on([i], [1.0]);
    }
    let (d3, d4) = (ab.dot(b), ac.dot(b));
    if d3 >= 0.0 && d4 <= d3 {
        return Nearest::on([j], [1.0]);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let t = d1 / (d1 - d3);
        return Nearest::on([i, j], [1.0 - t, t]);
    }
    let (d5, d6) = (ab.dot(c), ac.dot(c));
    if d6 >= 0.0 && d5 <= d6 {
        return Nearest::on([k], [1.0]);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let t = d2 / (d2 - d6);
        return Nearest::on([i, k], [1.0 - t, t]);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let t = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return Nearest::on([j, k], [1.0 - t, t]);
    }
    let whole = 1.0 / (va + vb + vc);
    let (t, u) = (vb * whole, vc * whole);
    Nearest::on([i, j, k], [1.0 - t - u, t, u])
}

/// None for a flat tetrahedron, or for a fixed-size cast surrounded by the four corners.
fn of_tetrahedron<const GROW: bool>(away: &[Vec3; 4]) -> Option<Nearest> {
    const FLAT: f32 = 1e-8;
    let mut best: Option<(f32, Nearest)> = None;
    let sides = [([0, 1, 2], 3), ([0, 2, 3], 1), ([0, 3, 1], 2), ([1, 3, 2], 0)].map(|(face, other): ([usize; 3], usize)| {
        let [a, b, c] = face.map(|corner| away[corner]);
        let normal = (a - b).cross(a - c);
        (face, other, a.dot(normal), (a - away[other]).dot(normal))
    });
    if sides.iter().any(|(_, _, _, inner)| inner * inner < FLAT) {
        return None;
    }
    // A scaled simplex can land right on a face containing the newest corner. Dropping that corner would put
    // the witness off the part. Each weight is the distance to the opposite face divided by the corner's height.
    if GROW && sides.iter().all(|&(_, _, outer, inner)| outer * inner >= 0.0) {
        return Some(Nearest::on(sides.map(|(_, other, _, _)| other), sides.map(|(_, _, outer, inner)| outer / inner)));
    }
    for (face, _, outer, inner) in sides {
        if outer * inner < 0.0 {
            let corners = face.map(|corner| away[corner]);
            let nearest = of_triangle(corners, face);
            let to = face.iter().zip(corners).skip(1).fold(corners[0] * nearest.weight[face[0]], |sum, (&corner, at)| sum + at * nearest.weight[corner]);
            let squared = to.dot(to);
            if best.as_ref().is_none_or(|(least, _)| squared < *least) {
                best = Some((squared, nearest));
            }
        }
    }
    best.map(|(_, nearest)| nearest)
}
