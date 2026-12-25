//! What the crate `kinds` has of `world::convex`, which itself is in `solver`

use super::*;
use glam::DVec3;

/// A sphere swept from `o` along `d` against a flat triangle, its radius growing by `growth` on the way: the first contact's fraction,
/// normal (from the triangle to the sphere's centre) and point; None when it starts touching or overlapping, or touches only at the end.
pub fn sweep_sphere_triangle(o: DVec3, d: DVec3, radius: f64, growth: f64, corners: [DVec3; 3]) -> Option<(f64, DVec3, DVec3)> {
    let n = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or_zero();
    let edges = [0, 1, 2].map(|i| (corners[i], corners[(i + 1) % 3]));
    let closest = |p: DVec3| {
        let on = p - n * n.dot(p - corners[0]);
        if inside_face(&corners, &[0, 1, 2], n, on) {
            return on;
        }
        edges.map(|(a, b)| closest_on_segment(a, b, p)).into_iter().min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p))).unwrap_or(on)
    };
    if closest(o).distance_squared(o) <= radius * radius {
        return None;
    }
    let mut best = 1.0;
    // (when `from + along t` is as long as the radius is then)
    let mut round = |from: DVec3, along: DVec3, meets: &dyn Fn(f64) -> bool| {
        let (a, b, c) = (along.length_squared() - growth * growth, from.dot(along) - radius * growth, from.length_squared() - radius * radius);
        let root = (b * b - a * c).sqrt();
        for t in if a == 0.0 { [-c / (2.0 * b); 2] } else { [(-b - root) / a, (-b + root) / a] } {
            if t > 0.0 && t < best && radius + growth * t >= 0.0 && meets(t) {
                best = t;
            }
        }
    };
    for (a, b) in edges {
        let (axis, from) = ((b - a).normalize_or_zero(), o - a);
        round(from - axis * from.dot(axis), d - axis * d.dot(axis), &|t| (0.0..=(b - a).length()).contains(&(from + d * t).dot(axis)));
        round(from, d, &|_| true);
    }
    let side = n * n.dot(o - corners[0]).signum();
    let t = (radius - side.dot(o - corners[0])) / (side.dot(d) - growth);
    if t > 0.0 && t < best && inside_face(&corners, &[0, 1, 2], n, o + d * t - side * (radius + growth * t)) {
        best = t;
    }
    let center = o + d * best;
    let touch = closest(center);
    (best < 1.0).then(|| (best, (center - touch).normalize_or(side), touch))
}
