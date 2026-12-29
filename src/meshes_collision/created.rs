//! Geometry supplied directly to CreateMeshPartAsync, before a saved collision stream exists.
use std::cell::OnceCell;
use std::rc::Rc;

use glam::{DMat3, DVec3, Vec3};
use rustc_hash::FxHashMap;

use super::{Bounds, Moments, Piece};

#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
#[doc(hidden)]
pub enum Fidelity {
    Box,
    Hull,
    Default,
    Precise,
    Tunable,
}

/// [`Created::parts`]
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct CreatedParts {
    points: std::sync::Arc<[Vec3]>,
    faces: std::sync::Arc<[[usize; 3]]>,
    min: Vec3,
    max: Vec3,
    fidelity: Fidelity,
}

#[doc(hidden)]
pub struct Created {
    points: Vec<Vec3>,
    faces: Vec<[usize; 3]>,
    min: Vec3,
    max: Vec3,
    fidelity: Fidelity,
    topology: OnceCell<Vec<Component>>,
}

struct Component {
    faces: Vec<usize>,
    closed: bool,
}

fn root(parents: &mut [usize], mut at: usize) -> usize {
    while at != parents[at] {
        parents[at] = parents[parents[at]];
        at = parents[at];
    }
    at
}

impl Created {
    #[doc(hidden)]
    pub fn fidelity_name(&self) -> &'static str {
        match self.fidelity {
            Fidelity::Box if !self.offset_box() => "Box",
            Fidelity::Box | Fidelity::Hull => "Hull",
            Fidelity::Default => "Default",
            Fidelity::Precise => "PreciseConvexDecomposition",
            Fidelity::Tunable => "Tunable",
        }
    }

    #[doc(hidden)]
    pub fn new(triangles: impl Iterator<Item = [Vec3; 3]>, fidelity: Fidelity) -> Self {
        let mut points = Vec::new();
        let mut distinct = FxHashMap::default();
        let faces = triangles.filter(|face| face.iter().all(|p| p.is_finite())).map(|face| face.map(|p| {
            let key = p.to_array().map(|n| if n == 0.0 { 0 } else { n.to_bits() });
            *distinct.entry(key).or_insert_with(|| { points.push(p); points.len() - 1 })
        })).collect();
        let min = points.iter().copied().reduce(Vec3::min).unwrap_or_default();
        let max = points.iter().copied().reduce(Vec3::max).unwrap_or_default();
        Self { points, faces, min, max, fidelity, topology: OnceCell::new() }
    }

    /// Its geometry as plain parts another thread can own: points, faces, bounds and fidelity ([`Created::of_parts`])
    pub(super) fn parts(&self) -> CreatedParts {
        CreatedParts { points: self.points.clone().into(), faces: self.faces.clone().into(), min: self.min, max: self.max, fidelity: self.fidelity }
    }

    /// The same geometry made again of [`Created::parts`] (its topology worked out when first asked, as for any)
    #[doc(hidden)]
    pub fn of_parts(parts: &CreatedParts) -> Self {
        Self { points: parts.points.to_vec(), faces: parts.faces.to_vec(), min: parts.min, max: parts.max, fidelity: parts.fidelity, topology: OnceCell::new() }
    }

    fn offset_box(&self) -> bool { self.min != -self.max }

    /// The size of its points' box
    #[doc(hidden)]
    pub fn extent(&self) -> Vec3 { self.max - self.min }

    /// Its triangles' corners
    #[doc(hidden)]
    pub fn triangles(&self) -> Vec<[Vec3; 3]> {
        self.faces.iter().map(|face| face.map(|i| self.points[i])).collect()
    }

    fn thin_axis(&self) -> Option<usize> {
        let extent = self.max - self.min;
        (0..3).find(|&i| extent[i] == 0.0 && extent[(i + 1) % 3] > 0.0 && extent[(i + 2) % 3] > 0.0)
    }

    #[doc(hidden)]
    pub fn collision_bounds(&self) -> Option<Bounds> {
        if self.points.is_empty() { return None; }
        if matches!(self.fidelity, Fidelity::Box) && !self.offset_box() { return Some(Bounds::Part); }
        if matches!(self.fidelity, Fidelity::Hull) && let Some(i) = self.thin_axis() {
            // Studio's stored 6-by-3 Hull sheet spans 12 by 6 with 0.3 thickness. The perpendicular
            // sheet tests hit the same six faces, including the thin face after the part's scaling.
            let centre = (self.min + self.max) * 0.5;
            let mut half = self.max - self.min;
            half[i] = half[(i + 1) % 3].min(half[(i + 2) % 3]) * 0.05;
            return Some(Bounds::Local { min: centre - half, max: centre + half });
        }
        Some(Bounds::Local { min: self.min, max: self.max })
    }

    fn topology(&self) -> &[Component] {
        self.topology.get_or_init(|| {
            let mut parents: Vec<_> = (0..self.faces.len()).collect();
            let mut edges = FxHashMap::default();
            for (i, face) in self.faces.iter().enumerate() {
                for (a, b) in [(face[0], face[1]), (face[1], face[2]), (face[2], face[0])] {
                    let (first, count, winding) = edges.entry((a.min(b), a.max(b))).or_insert((i, 0usize, 0i64));
                    *count += 1;
                    *winding += if a < b { 1 } else { -1 };
                    let group = root(&mut parents, *first);
                    let current = root(&mut parents, i);
                    parents[current] = group;
                }
            }
            let mut group_ids = FxHashMap::default();
            let mut components: Vec<Component> = Vec::new();
            for i in 0..self.faces.len() {
                let group = *group_ids.entry(root(&mut parents, i)).or_insert_with(|| {
                    components.push(Component { faces: Vec::new(), closed: true });
                    components.len() - 1
                });
                components[group].faces.push(i);
            }
            for &(i, count, winding) in edges.values() {
                if count != 2 || winding != 0 { components[group_ids[&root(&mut parents, i)]].closed = false; }
            }
            components
        })
    }

    #[doc(hidden)]
    pub fn moments(&self) -> Option<Moments> {
        let origin = self.points.first()?.as_dvec3();
        let (mut volume, mut first, mut second) = (0.0, DVec3::ZERO, DMat3::ZERO);
        let outer = |v: DVec3| DMat3::from_cols(v * v.x, v * v.y, v * v.z);
        for component in self.topology() {
            for &index in &component.faces {
                let [a, b, c] = self.faces[index].map(|i| self.points[i].as_dvec3() - origin);
                let total = a + b + c;
                let squares = outer(total) + outer(a) + outer(b) + outer(c);
                if component.closed {
                    let weight = a.dot(b.cross(c)) / 6.0;
                    volume += weight;
                    first += total * (weight / 4.0);
                    second += squares * (weight / 20.0);
                } else {
                    // The single tilted triangle weighed 0.47434166 in Studio 0.747. Open
                    // triangles contribute their area times 0.05 with thickness along the normal.
                    let thickness = f64::from(0.05f32);
                    let area_vector = (b - a).cross(c - a);
                    let area_twice = area_vector.length();
                    if area_twice == 0.0 { continue; }
                    let weight = area_twice * 0.5 * thickness;
                    let normal = area_vector / area_twice;
                    volume += weight;
                    first += total * (weight / 3.0);
                    second += (squares + outer(normal) * (thickness * thickness)) * (weight / 12.0);
                }
            }
        }
        if !volume.is_finite() || volume.abs() < f64::MIN_POSITIVE { return None; }
        let centre = first / volume;
        let covariance = (second - outer(centre) * volume) * volume.signum();
        let diag = DVec3::new(covariance.x_axis.x, covariance.y_axis.y, covariance.z_axis.z);
        Some(Moments {
            volume: volume.abs() as f32, centre: (centre + origin).as_vec3(),
            diag: (DVec3::splat(diag.element_sum()) - diag).as_vec3(),
            cross: -DVec3::new(covariance.y_axis.x, covariance.z_axis.x, covariance.z_axis.y).as_vec3(),
        })
    }

    #[doc(hidden)]
    pub fn pieces(&self) -> Option<Rc<[Piece]>> {
        if (matches!(self.fidelity, Fidelity::Box) && self.offset_box())
            || (matches!(self.fidelity, Fidelity::Hull) && self.thin_axis().is_some()) {
            let Bounds::Local { min, max } = self.collision_bounds()? else { return None; };
            let corners: [Vec3; 8] = std::array::from_fn(|bits| Vec3::new(
                if bits & 1 == 0 { min.x } else { max.x },
                if bits & 2 == 0 { min.y } else { max.y },
                if bits & 4 == 0 { min.z } else { max.z }));
            return Some(Piece::new(&corners).into_iter().collect());
        }
        match self.fidelity {
            Fidelity::Box => None,
            Fidelity::Hull => Some(Piece::new(&self.points).into_iter().collect()),
            Fidelity::Default | Fidelity::Precise | Fidelity::Tunable => {
                let mut pieces = Vec::new();
                for component in self.topology() {
                    let mut vertices: Vec<_> = component.faces.iter().flat_map(|&f| self.faces[f]).collect();
                    vertices.sort_unstable();
                    vertices.dedup();
                    let points: Vec<_> = vertices.into_iter().map(|v| self.points[v]).collect();
                    let hull = Piece::new(&points);
                    let gap = hull.as_ref().map_or(1.0, |piece| self.hull_gap(component, piece));
                    // The default tuning bridges smaller cavities. Use the hull of each connected
                    // solid until more than a fifth of it would be empty (isolated_channels_1229).
                    let bridge = self.fidelity == Fidelity::Tunable && component.closed && gap <= 0.2;
                    if let Some(piece) = hull.filter(|_| gap <= 1e-7 || bridge) {
                        pieces.push(piece);
                    } else if let Some(prisms) = self.extruded_pieces(component, &points, gap) {
                        pieces.extend(prisms);
                    } else if let Some(tetrahedra) = self.star_pieces(component, &points) {
                        pieces.extend(tetrahedra);
                    } else {
                        pieces.extend(component.faces.iter().filter_map(|&f| Piece::new(&self.faces[f].map(|i| self.points[i]))));
                    }
                }
                Some(pieces.into())
            }
        }
    }

    /// Extruding the triangles of one cap preserves the solid arms and the empty corner of the
    /// measured L prism. A side face of an extrusion projects to a line in the cap plane.
    fn extruded_pieces(&self, component: &Component, vertices: &[Vec3], gap: f64) -> Option<Vec<Piece>> {
        if !component.closed { return None; }
        let min = vertices.iter().copied().reduce(Vec3::min)?;
        let max = vertices.iter().copied().reduce(Vec3::max)?;
        for axis in 0..3 {
            if min[axis] == max[axis] || vertices.iter().any(|v| v[axis] != min[axis] && v[axis] != max[axis]) { continue; }
            let face_points = |index: usize| self.faces[index].map(|v| self.points[v]);
            let is_cap = |[a, b, c]: [Vec3; 3]| a[axis] == b[axis] && b[axis] == c[axis];
            let straight = component.faces.iter().all(|&f| {
                let [a, b, c] = face_points(f);
                is_cap([a, b, c]) || (b.as_dvec3() - a.as_dvec3()).cross(c.as_dvec3() - a.as_dvec3())[axis] == 0.0
            });
            if !straight { continue; }
            if self.fidelity == Fidelity::Default {
                let caps = component.faces.iter().map(|&f| face_points(f)).filter(|cap| cap[0][axis] == min[axis] && is_cap(*cap));
                if let Some(pieces) = coarse_prisms(caps, axis, min, max, gap) { return Some(pieces); }
            }
            let mut pieces = Vec::new();
            for &f in &component.faces {
                let cap = face_points(f);
                if cap[0][axis] != min[axis] || !is_cap(cap) { continue; }
                let top = cap.map(|mut p| { p[axis] = max[axis]; p });
                let vertices = [cap[0], cap[1], cap[2], top[0], top[1], top[2]];
                if let Some(prism) = Piece::new(&vertices) { pieces.push(prism); }
            }
            if !pieces.is_empty() { return Some(pieces); }
        }
        None
    }

    /// A closed shell visible from an interior point is the union of the tetrahedra from
    /// that point to its boundary triangles. Testing each oriented plane keeps a hole or
    /// a reentrant corner out of the solid when the input has no such point.
    fn star_pieces(&self, component: &Component, vertices: &[Vec3]) -> Option<Vec<Piece>> {
        if !component.closed { return None; }
        let origin = vertices.first()?.as_dvec3();
        let mut min = DVec3::splat(f64::INFINITY);
        let mut max = DVec3::splat(f64::NEG_INFINITY);
        for &vertex in vertices {
            let local = vertex.as_dvec3() - origin;
            min = min.min(local);
            max = max.max(local);
        }
        let span = (max - min).max_element();
        let triangle = |i: usize| self.faces[i].map(|v| self.points[v].as_dvec3() - origin);
        let volume: f64 = component.faces.iter().map(|&i| {
            let [a, b, c] = triangle(i);
            a.dot(b.cross(c))
        }).sum();
        if volume == 0.0 || !volume.is_finite() { return None; }
        let mut planes = Vec::with_capacity(component.faces.len());
        for &i in &component.faces {
            let [a, b, c] = triangle(i);
            if let Some(normal) = (b - a).cross(c - a).try_normalize() {
                let outward = normal * volume.signum();
                planes.push((outward, outward.dot(a), i));
            }
        }
        // Project onto the half spaces with a small interior margin. Accept the float32
        // point that the hull constructor will use only after checking every plane again.
        for fraction in [0.02, 0.001, 1e-6] {
            let margin = span * fraction;
            let mut center = (min + max) * 0.5;
            for _ in 0..64 {
                for &(normal, offset, _) in &planes {
                    let excess = normal.dot(center) - offset + margin;
                    if excess > 0.0 { center -= normal * excess; }
                }
                let point = (center + origin).as_vec3();
                let rounded = point.as_dvec3() - origin;
                if planes.iter().all(|&(n, d, _)| n.dot(rounded) - d <= -margin * 0.25) {
                    return planes.iter().map(|&(_, _, i)| {
                        let [a, b, c] = self.faces[i].map(|v| self.points[v]);
                        let tetrahedron = Piece::new(&[point, a, b, c])?;
                        (tetrahedron.hull.faces().len() > 2).then_some(tetrahedron)
                    }).collect();
                }
            }
        }
        None
    }

    /// Fraction of the hull's volume (area for a sheet) missing from the original mesh.
    fn hull_gap(&self, component: &Component, piece: &Piece) -> f64 {
        let hull = &piece.hull;
        let planar = hull.faces().len() == 2;
        if !planar && !component.closed { return 1.0; }
        let origin = hull.vertices()[0].as_dvec3();
        let normal = hull.normals()[0];
        let measure = |a: DVec3, b: DVec3, c: DVec3| {
            if planar { (b - a).cross(c - a).dot(normal) } else { (a - origin).dot((b - origin).cross(c - origin)) }
        };
        let actual: f64 = component.faces.iter().map(|&f| {
            let [a, b, c] = self.faces[f].map(|i| self.points[i].as_dvec3());
            measure(a, b, c)
        }).sum();
        // A two-sided hull has the same polygon twice. Compare its area once.
        let count = if planar { 1 } else { hull.faces().len() };
        let vertex = |i: u32| hull.vertices()[i as usize].as_dvec3();
        let mut full = 0.0;
        for face in hull.faces().iter().take(count) {
            let a = vertex(face[0]);
            for edge in face[1..].windows(2) { full += measure(a, vertex(edge[0]), vertex(edge[1])); }
        }
        if full == 0.0 { return 1.0; }
        (actual.abs() - full.abs()).abs() / full.abs()
    }
}

/// Default uses a coarse decomposition. Approximate it with hulls of cells cut through the middle
/// of the extrusion's cap. On eight channel sections (Studio 0.751, isolated_channels_1229), rays
/// saw ramps up to both lips, only the negative lip or neither as the missing fraction grew.
/// One cell per sixteenth of missing volume fits those transitions, with a two-cell minimum
/// and at most a 2 by 2 grid. Other concavities keep their triangle prisms.
fn coarse_prisms(caps: impl Iterator<Item = [Vec3; 3]>, axis: usize, min: Vec3, max: Vec3, gap: f64) -> Option<Vec<Piece>> {
    let mid = (min + max) * 0.5;
    let span = max - min;
    let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
    let (wide, narrow) = if span[a] >= span[b] { (a, b) } else { (b, a) };
    let mut cells: [Vec<Vec3>; 4] = Default::default();
    let mut low = [f32::INFINITY; 3];
    let mut high = [f32::NEG_INFINITY; 3];
    for cap in caps {
        for side in 0..2 {
            let half = clip_cap(&cap, wide, mid[wide], side == 1);
            if half.len() < 3 { continue; }
            for p in &half {
                let i = if p[wide] == mid[wide] { 2 } else { side };
                low[i] = low[i].min(p[narrow]);
                high[i] = high[i].max(p[narrow]);
            }
            let start = side * 2;
            if gap > (3 - side) as f64 / 16.0 {
                for part in 0..2 {
                    cells[start + part].extend(clip_cap(&half, narrow, mid[narrow], part == 1));
                }
            } else {
                cells[start].extend(half);
            }
        }
    }
    // The bisector must pass through an open recess with material on both sides.
    if low[2] > high[2] || (high[2] >= high[0].min(high[1]) && low[2] <= low[0].max(low[1])) { return None; }
    let mut pieces = Vec::new();
    for mut cell in cells {
        if cell.is_empty() { continue; }
        for i in 0..cell.len() {
            let mut p = cell[i];
            p[axis] = max[axis];
            cell.push(p);
        }
        let piece = Piece::new(&cell)?;
        if piece.hull.faces().len() <= 2 { return None; }
        pieces.push(piece);
    }
    (!pieces.is_empty()).then_some(pieces)
}

fn clip_cap(polygon: &[Vec3], axis: usize, cut: f32, positive: bool) -> Vec<Vec3> {
    let mut clipped = Vec::with_capacity(polygon.len() + 1);
    let mut a = polygon[polygon.len() - 1];
    for &b in polygon {
        if (a[axis] < cut && b[axis] > cut) || (a[axis] > cut && b[axis] < cut) {
            let mut at = a.lerp(b, (cut - a[axis]) / (b[axis] - a[axis]));
            at[axis] = cut;
            clipped.push(at);
        }
        if b[axis] == cut || (b[axis] > cut) == positive { clipped.push(b); }
        a = b;
    }
    clipped
}
