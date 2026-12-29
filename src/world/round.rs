//! Whether a part that is round without being a sphere (a Cylinder) overlaps another: the distance between two convex shapes, each
//! given by its farthest point along a direction (the algorithm of Gilbert, Johnson and Keerthi, with a double-precision simplex).
//!
//! A client's cylinder has a rounded rim ([`RIM`]), measured by how far Model:MoveTo raises one off a floor, tilted from 0.05 to 1.5
//! and rolled about its axis (Studio 0.751, tools/parity/probes/model_move_lift_cylinder.luau): on its side or its end it is as high as its
//! size says, between them lower than a sharp-edged cylinder, by what a rim of that radius takes away.

use glam::{DMat3, DVec3, Vec3};

use super::convex::Polytope;

/// The radius a cylinder's rim is rounded by, in studs
pub const RIM: f64 = 0.05;

/// Two support points this close count as one. Inferred from where a cylinder stops on a floor
/// (model_move_lift_cylinder.luau) and where it ceases to overlap it (query_part_overlap.luau).
const SAME_POINT: f64 = 0.01;

/// A convex shape, the points within `margin` of its core
pub enum Rounded<'a> {
    /// A cylinder's core: its centre, its axis (unit), half its length and its radius
    Cylinder { center: DVec3, axis: DVec3, half_length: f64, radius: f64, margin: f64 },
    /// A sphere: a point with a margin
    Ball { center: DVec3, margin: f64 },
    /// A shape with flat faces, without a margin
    Flat(&'a Polytope),
}

impl Rounded<'_> {
    /// A cylinder of the given half length and radius
    pub fn cylinder(center: DVec3, axis: DVec3, half_length: f64, radius: f64) -> Self {
        let margin = RIM.min(half_length).min(radius);
        Rounded::Cylinder { center, axis, half_length: half_length - margin, radius: radius - margin, margin }
    }

    fn margin(&self) -> f64 {
        match self {
            Rounded::Cylinder { margin, .. } | Rounded::Ball { margin, .. } => *margin,
            Rounded::Flat(_) => 0.0,
        }
    }

    /// The core's farthest point along `d`
    fn farthest(&self, d: DVec3) -> DVec3 {
        match self {
            &Rounded::Cylinder { center, axis, half_length, radius, .. } => {
                let along = d.dot(axis);
                // In a tie take the negative end and a box's positive corner.
                let end = if along > 0.0 { half_length } else { -half_length };
                center + axis * end + (d - axis * along).normalize_or_zero() * radius
            }
            &Rounded::Ball { center, .. } => center,
            Rounded::Flat(shape) => {
                let mut far = (f64::NEG_INFINITY, DVec3::ZERO);
                for &vertex in shape.vertices() {
                    let at = vertex.dot(d);
                    if at >= far.0 {
                        far = (at, vertex);
                    }
                }
                far.1
            }
        }
    }
}

/// Whether two shapes overlap by more than `by` studs (by no more than their margins together: deeper than that, their cores meet)
pub fn overlap(a: &Rounded, b: &Rounded, by: f64) -> bool {
    let (round, other) = if matches!(a, Rounded::Flat(_)) { (b, a) } else { (a, b) };
    if let (&Rounded::Cylinder { center, axis, half_length, radius, margin }, Rounded::Flat(shape)) = (round, other)
        && shape.vertices().len() == 8
    {
        let rim = RIM.min(shape.half.min_element());
        let extent = shape.half - rim;
        let threshold = (margin + rim - by).max(1e-9);
        let [x, y, z] = shape.axes;
        let basis = DMat3::from_cols(x, y, z);
        let corner = |world: DVec3| {
            let positive = (basis.transpose() * world).cmpge(DVec3::ZERO);
            basis * DVec3::select(positive, extent, -extent)
        };
        // A core that collapses to a point, segment or disk at part precision has no
        // thickness to spare when projecting large box corners (400-stud floor).
        if (half_length.min(radius) + margin) as f32 == margin as f32 {
            let support = |v: DVec3| round.farthest(-v) - (shape.center + corner(v));
            return search(support(DVec3::Y), support) < threshold;
        }
        return cylinder_box(center - shape.center, axis, half_length, radius, corner) < threshold;
    }
    distance(a, b) < (a.margin() + b.margin() - by).max(1e-9)
}

/// A box meeting a cylinder also has a rounded rim (Studio 0.751, GetPartsInPart with the
/// cylinder over an edge). Inset only the eight-corner box, not wedges or triangles.
/// The cylinder frame follows its axis and world up, so a roll leaves the answer unchanged.
/// Round the support coordinates to part precision before reducing the simplex. Both the
/// floor width and the tilt affect the last overlapping position (query_part_overlap).
fn cylinder_box(offset: DVec3, axis: DVec3, half_length: f64, radius: f64, corner: impl Fn(DVec3) -> DVec3) -> f64 {
    let side = axis.cross(DVec3::Y).normalize_or(DVec3::Z);
    let up = side.cross(axis);
    let frame = DMat3::from_cols(axis, up.as_vec3().as_dvec3(), side.as_vec3().as_dvec3());
    let local = |v: Vec3| (frame.transpose() * v.as_dvec3()).as_vec3();
    let delta = local(offset.as_vec3());
    let support = |v: DVec3, world: DVec3| {
        let point = corner(world);
        let end = if v.x >= 0.0 { -half_length } else { half_length };
        let radial = DVec3::new(0.0, -v.y, -v.z).normalize_or_zero() * radius;
        let cap = Vec3::new(end as f32, radial.y as f32, radial.z as f32);
        (cap + (delta - local(point.as_vec3()))).as_dvec3()
    };
    // Use world up directly for the first corner so a round trip cannot break a tie.
    let first = support(local(Vec3::Y).as_dvec3(), DVec3::Y);
    search(first, |v| support(v, (frame * v).as_vec3().as_dvec3()))
}

/// How far the cores of `a` and `b` are apart, 0 where they meet
fn distance(a: &Rounded, b: &Rounded) -> f64 {
    // Take the first support downwards on the round part and upwards on the flat one,
    // whichever was queried. Between cylinders start downwards on the candidate
    // (query_part_overlap, the two cylinders turned about different axes).
    let up = if matches!(a, Rounded::Flat(_)) { DVec3::NEG_Y } else { DVec3::Y };
    search(a.farthest(-up) - b.farthest(up), |v| a.farthest(-v) - b.farthest(v))
}

fn search(mut nearest: DVec3, support: impl Fn(DVec3) -> DVec3) -> f64 {
    let mut simplex = Simplex { points: [nearest; 4], count: 1 };
    for _ in 0..64 {
        let square = nearest.length_squared();
        if square < 1e-24 {
            return 0.0;
        }
        let point = support(nearest);
        if square - nearest.dot(point) <= 1e-12 * square
            || simplex.points[..simplex.count].iter().any(|p| p.distance_squared(point) < SAME_POINT * SAME_POINT) {
            break;
        }
        simplex.points[simplex.count] = point;
        simplex.count += 1;
        match simplex.reduce() {
            Some(closest) => nearest = closest,
            None => return 0.0,
        }
    }
    nearest.length()
}

/// Up to four points of the difference of two shapes
struct Simplex {
    points: [DVec3; 4],
    count: usize,
}

impl Simplex {
    fn keep(&mut self, points: &[DVec3]) {
        self.points[..points.len()].copy_from_slice(points);
        self.count = points.len();
    }

    /// The point of this simplex nearest the origin, and only the corners it lies between kept; None with the origin inside
    fn reduce(&mut self) -> Option<DVec3> {
        let [a, b, c, d] = self.points;
        match self.count {
            1 => Some(a),
            2 => Some(self.segment(a, b)),
            3 => Some(self.triangle(a, b, c)),
            _ => {
                let mut best: Option<(f64, DVec3, Simplex)> = None;
                for (p, q, r, opposite) in [(a, b, c, d), (a, c, d, b), (a, d, b, c), (b, d, c, a)] {
                    let normal = (q - p).cross(r - p);
                    // (a flat tetrahedron holds nothing: each face is tried)
                    let (origin, inner) = (-p.dot(normal), (opposite - p).dot(normal));
                    if origin * inner > 0.0 {
                        continue;
                    }
                    let mut face = Simplex { points: [DVec3::ZERO; 4], count: 0 };
                    let at = face.triangle(p, q, r);
                    if best.as_ref().is_none_or(|(square, ..)| at.length_squared() < *square) {
                        best = Some((at.length_squared(), at, face));
                    }
                }
                let (_, at, face) = best?;
                *self = face;
                Some(at)
            }
        }
    }

    fn segment(&mut self, a: DVec3, b: DVec3) -> DVec3 {
        let along = b - a;
        let t = -a.dot(along);
        let length = along.length_squared();
        if t <= 0.0 || length == 0.0 {
            self.keep(&[a]);
            a
        } else if t >= length {
            self.keep(&[b]);
            b
        } else {
            self.keep(&[a, b]);
            a + along * (t / length)
        }
    }

    fn triangle(&mut self, a: DVec3, b: DVec3, c: DVec3) -> DVec3 {
        let normal = (b - a).cross(c - a);
        let square = normal.length_squared();
        // (inside all three edges: the plane's nearest point, else the nearest edge's)
        let within = |p: DVec3, q: DVec3| (q - p).cross(-p).dot(normal) >= 0.0;
        if square > 0.0 && within(a, b) && within(b, c) && within(c, a) {
            self.keep(&[a, b, c]);
            return normal * (a.dot(normal) / square);
        }
        let mut best = (f64::INFINITY, DVec3::ZERO, Simplex { points: [DVec3::ZERO; 4], count: 0 });
        for (p, q) in [(a, b), (b, c), (c, a)] {
            let mut edge = Simplex { points: [DVec3::ZERO; 4], count: 0 };
            let at = edge.segment(p, q);
            if at.length_squared() < best.0 {
                best = (at.length_squared(), at, edge);
            }
        }
        *self = best.2;
        best.1
    }
}
