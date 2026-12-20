//! BasePart:UnionAsync, SubtractAsync and IntersectAsync: the solid the parts make together, as a new UnionOperation or
//! IntersectOperation whose collision geometry is that solid (its triangles, through meshes_collision's created meshes), so a
//! ray, a query or physics meets the shape the operation made rather than its box.
//!
//! What Roblox's reference states (creator-docs, BasePart): "Creates a new UnionOperation from the part, plus the geometry
//! occupied by the parts in the given array"; SubtractAsync is the part "minus the geometry occupied by the parts in the given
//! array", IntersectAsync "the intersecting geometry of the part and the other parts"; "Similar to Clone(), the returned object
//! has no set Parent"; the calling part's Color, Material, MaterialVariant, Reflectance, Transparency, CanCollide, Anchored and
//! physical properties go to the result; "The original parts remain intact"; the result's default name is Union (Intersect for
//! an intersection); collisionfidelity defaults to Default and renderFidelity to Automatic; "If the operation would result in
//! completely empty geometry, it will fail." The geometry follows the shapes of Block, Ball, Cylinder (along X), Wedge and
//! CornerWedge parts and of earlier results; "Only Parts are supported, not Terrain or MeshParts".
//!
//! Our own choices where the reference says nothing: the result keeps the calling part's rotation and sits at the centre of its
//! box in that frame (the reference's GeometryService section says the newer method keeps the main part's origin instead,
//! "the (0, 0, 0) of a returned part is not necessarily at the center of its body"); Terrain among the parts raises an error,
//! and a MeshPart takes part with the triangles of the mesh file its MeshId names (UVs and all), as stored, about the mesh's own
//! origin; a result over 20,000 triangles is not simplified (the reference simplifies it to 20,000).
//!
//! A ball's and a cylinder's facets are those Studio draws a Part of the shape with, and a result keeps them (the outlines of
//! results recorded in Studio): a ball is a cube whose faces are 6 by 6 grids pushed onto the sphere, a cylinder's ring a square
//! of 6 segments a side pushed onto the circle (24 corners, not a regular 24-gon's).
//!
//! The solid is computed with binary space partitioning trees (Thibault and Naylor, "Set operations on polyhedra using binary
//! space partitioning trees", SIGGRAPH 1987): each operand's boundary polygons build a tree, each tree clips away the other's
//! polygons on the wrong side of it, and what is left, inverted where the operation needs it, is the result's boundary. The
//! boundary is then welded (shared corners, and a corner lying on another polygon's edge splits that edge) and triangulated, so
//! the triangles form a closed surface that meshes_collision can take apart into convex pieces.

use std::rc::Rc;

use glam::{Affine3A, DMat3, DVec3, Vec3};
use mlua::prelude::*;
use rbx_dom_weak::types::Variant;
use rustc_hash::FxHashMap;

use crate::{
    Engine, InstanceId, NameId, ScriptError, State,
    instance as core,
    lua::{Args, Flow, Ret, convert},
    meshes::UvTriangles,
    services::{Behaviors, method},
    reflection::EnumItemId,
    value::{Str, Value},
    world::frame,
};

/// A point's side of a plane closer than this is on it
const EPSILON: f64 = 1e-5;
/// Points this close after an operation are the same point (welding)
const WELD: f64 = 1e-4;

#[derive(Clone, Copy, Debug)]
struct Plane {
    normal: DVec3,
    w: f64,
}

impl Plane {
    fn flipped(self) -> Self {
        Self { normal: -self.normal, w: -self.w }
    }
}

/// Where a piece of the boundary came from: its part's Color and the face of that part (its NormalId's Value + 1, 0 where the face
/// has no NormalId of its own), kept through every split for the result's mesh ([`mesh_bytes`]); its corners' normals where it lies
/// on a curved surface (a ball's, a cylinder's side); and its texture coordinates, a MeshPart's: the parts/solid-modeling page, "The
/// UVs of the main part's mesh are used ... the UVs of faces originating from the other parts are given UVs of (0, 0)"
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Tag {
    pub color: [u8; 3],
    pub face: u8,
    /// While an operation runs: the facet a piece lies on ([`Facet`], its index + 1), whose normals and UVs it takes; 0 for none
    pub source: u32,
    /// A triangle's corners' normals, where they are not its own flat one: a ball's and a cylinder's side's point out from the
    /// middle, so it shades round
    pub normals: Option<[Vec3; 3]>,
    /// A triangle's corners' UVs, where it has its own: a MeshPart's mesh, the main part's faces in a result of one
    pub uv: Option<[[f32; 2]; 3]>,
}

/// Triangles in a part's frame, each with the [`Tag`] of the part it came from
pub(crate) type Tagged = Vec<([Vec3; 3], Tag)>;

#[derive(Clone, Debug)]
struct Polygon {
    points: Vec<DVec3>,
    plane: Plane,
    tag: Tag,
}

impl Polygon {
    /// A convex polygon's plane by Newell's method (none for a degenerate one)
    fn new(points: Vec<DVec3>) -> Option<Self> {
        if points.len() < 3 {
            return None;
        }
        let mut normal = DVec3::ZERO;
        for (i, a) in points.iter().enumerate() {
            let b = points[(i + 1) % points.len()];
            normal += DVec3::new((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y));
        }
        let normal = normal.try_normalize()?;
        let centre = points.iter().copied().sum::<DVec3>() / points.len() as f64;
        Some(Self { plane: Plane { normal, w: normal.dot(centre) }, points, tag: Tag::default() })
    }

    fn flip(&mut self) {
        self.points.reverse();
        self.plane = self.plane.flipped();
    }
}

const COPLANAR: u8 = 0;
const FRONT: u8 = 1;
const BACK: u8 = 2;

/// Splits `polygon` by `plane`: the parts on its plane go to `coplanar_front` or `coplanar_back` by which way they face
fn split(plane: Plane, polygon: Polygon, coplanar_front: &mut Vec<Polygon>, coplanar_back: &mut Vec<Polygon>, front: &mut Vec<Polygon>, back: &mut Vec<Polygon>) {
    let mut kind = COPLANAR;
    let sides: Vec<u8> = polygon.points.iter().map(|p| {
        let t = plane.normal.dot(*p) - plane.w;
        let side = if t < -EPSILON { BACK } else if t > EPSILON { FRONT } else { COPLANAR };
        kind |= side;
        side
    }).collect();
    match kind {
        COPLANAR => {
            if plane.normal.dot(polygon.plane.normal) > 0.0 { coplanar_front.push(polygon) } else { coplanar_back.push(polygon) }
        }
        FRONT => front.push(polygon),
        BACK => back.push(polygon),
        _ => {
            let (mut f, mut b) = (Vec::new(), Vec::new());
            let count = polygon.points.len();
            for i in 0..count {
                let j = (i + 1) % count;
                let (si, sj) = (sides[i], sides[j]);
                let (vi, vj) = (polygon.points[i], polygon.points[j]);
                if si != BACK { f.push(vi); }
                if si != FRONT { b.push(vi); }
                if (si | sj) == (FRONT | BACK) {
                    let t = (plane.w - plane.normal.dot(vi)) / plane.normal.dot(vj - vi);
                    let v = vi.lerp(vj, t);
                    f.push(v);
                    b.push(v);
                }
            }
            // (each part keeps the polygon's plane: a sliver's own would be less exact)
            if f.len() >= 3 { front.push(Polygon { points: f, plane: polygon.plane, tag: polygon.tag }); }
            if b.len() >= 3 { back.push(Polygon { points: b, plane: polygon.plane, tag: polygon.tag }); }
        }
    }
}

#[derive(Default)]
struct Node {
    plane: Option<Plane>,
    front: Option<usize>,
    back: Option<usize>,
    polygons: Vec<Polygon>,
}

/// A BSP tree of a solid's boundary, its nodes in an arena (no recursion: a tree of many polygons can be deep)
#[derive(Default)]
struct Tree {
    nodes: Vec<Node>,
}

impl Tree {
    fn new(polygons: Vec<Polygon>) -> Self {
        let mut tree = Self { nodes: vec![Node::default()] };
        tree.build(polygons);
        tree
    }

    fn build(&mut self, polygons: Vec<Polygon>) {
        let mut work = vec![(0, polygons)];
        while let Some((at, polygons)) = work.pop() {
            if polygons.is_empty() { continue; }
            let plane = *self.nodes[at].plane.get_or_insert(polygons[0].plane);
            let (mut on_front, mut on_back, mut front, mut back) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            for polygon in polygons {
                split(plane, polygon, &mut on_front, &mut on_back, &mut front, &mut back);
            }
            self.nodes[at].polygons.append(&mut on_front);
            self.nodes[at].polygons.append(&mut on_back);
            if !front.is_empty() {
                let child = self.child(at, true);
                work.push((child, front));
            }
            if !back.is_empty() {
                let child = self.child(at, false);
                work.push((child, back));
            }
        }
    }

    fn child(&mut self, at: usize, front: bool) -> usize {
        let slot = if front { self.nodes[at].front } else { self.nodes[at].back };
        slot.unwrap_or_else(|| {
            self.nodes.push(Node::default());
            let made = self.nodes.len() - 1;
            if front { self.nodes[at].front = Some(made) } else { self.nodes[at].back = Some(made) }
            made
        })
    }

    /// The solid's complement: inside and outside swap
    fn invert(&mut self) {
        for node in &mut self.nodes {
            for polygon in &mut node.polygons { polygon.flip(); }
            node.plane = node.plane.map(Plane::flipped);
            std::mem::swap(&mut node.front, &mut node.back);
        }
    }

    /// `polygons` less their parts inside this solid
    fn clip_polygons(&self, polygons: Vec<Polygon>) -> Vec<Polygon> {
        let mut kept = Vec::new();
        let mut work = vec![(0, polygons)];
        while let Some((at, polygons)) = work.pop() {
            let node = &self.nodes[at];
            let Some(plane) = node.plane else {
                kept.extend(polygons);
                continue;
            };
            let (mut front, mut back) = (Vec::new(), Vec::new());
            let (mut on_front, mut on_back) = (Vec::new(), Vec::new());
            for polygon in polygons {
                split(plane, polygon, &mut on_front, &mut on_back, &mut front, &mut back);
            }
            front.append(&mut on_front);
            back.append(&mut on_back);
            match node.front {
                Some(child) => work.push((child, front)),
                None => kept.extend(front),
            }
            if let Some(child) = node.back {
                work.push((child, back));
            }
        }
        kept
    }

    /// Removes this tree's polygons inside `other`
    fn clip_to(&mut self, other: &Tree) {
        for node in &mut self.nodes {
            let polygons = std::mem::take(&mut node.polygons);
            node.polygons = other.clip_polygons(polygons);
        }
    }

    fn polygons(&self) -> Vec<Polygon> {
        self.nodes.iter().flat_map(|node| node.polygons.iter().cloned()).collect()
    }
}

/// What an operation makes of the calling part's solid and another's
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operation {
    Union,
    Subtract,
    Intersect,
}

/// The boundary of `a` and `b` combined by `operation`
fn combine(operation: Operation, a: Vec<Polygon>, b: Vec<Polygon>) -> Vec<Polygon> {
    let (mut a, mut b) = (Tree::new(a), Tree::new(b));
    match operation {
        Operation::Union => {
            a.clip_to(&b);
            b.clip_to(&a);
            b.invert();
            b.clip_to(&a);
            b.invert();
            a.build(b.polygons());
            a.polygons()
        }
        Operation::Subtract => {
            a.invert();
            a.clip_to(&b);
            b.clip_to(&a);
            b.invert();
            b.clip_to(&a);
            b.invert();
            a.build(b.polygons());
            a.invert();
            a.polygons()
        }
        Operation::Intersect => {
            a.invert();
            b.clip_to(&a);
            b.invert();
            a.clip_to(&b);
            b.clip_to(&a);
            a.build(b.polygons());
            a.invert();
            a.polygons()
        }
    }
}

/// A part's solid, as the reference's shapes are: Block, Ball, Cylinder along X, Wedge and CornerWedge
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    Block,
    Ball,
    Cylinder,
    Wedge,
    CornerWedge,
}

/// The faces of a shape's corners, each with its tag's face ([`Tag`]: a NormalId's Value + 1, or 0)
fn polygons_of(points: &[DVec3], faces: &[(&[usize], u8)], to_world: impl Fn(DVec3) -> DVec3) -> Vec<Polygon> {
    faces.iter().filter_map(|&(face, side)| Polygon::new(face.iter().map(|&i| to_world(points[i])).collect()).map(|mut polygon| {
        polygon.tag.face = side;
        polygon
    })).collect()
}

/// Segments along a side of the cube a ball, and of the square a cylinder's ring, are pushed from (the module's docs)
const GRID: usize = 6;

/// A facet of a curved surface about the shape's middle, counter-clockwise seen from outside: its first three corners' normals
/// (`out`: a corner's direction from the middle or the axis) go in its tag, as a triangle's do
fn round_facet(corners: &[DVec3], out: impl Fn(DVec3) -> DVec3, to_world: &impl Fn(DVec3) -> DVec3) -> Option<Polygon> {
    let mut corners = corners.to_vec();
    let middle = to_world(DVec3::ZERO);
    let mut facet = Polygon::new(corners.iter().map(|&p| to_world(p)).collect())?;
    if facet.plane.normal.dot(facet.points[0] - middle) < 0.0 {
        facet.flip();
        corners.reverse();
    }
    facet.tag.normals = Some([0, 1, 2].map(|k| (to_world(out(corners[k])) - middle).normalize_or_zero().as_vec3()));
    Some(facet)
}

/// The boundary of `shape` (half size `half`) through `to_world`, each face counter-clockwise seen from outside
fn shape_polygons(shape: Shape, half: DVec3, to_world: impl Fn(DVec3) -> DVec3) -> Vec<Polygon> {
    let (x, y, z) = (half.x, half.y, half.z);
    match shape {
        Shape::Block => {
            let p: Vec<DVec3> = (0..8).map(|i| DVec3::new(if i & 1 == 0 { -x } else { x }, if i & 2 == 0 { -y } else { y }, if i & 4 == 0 { -z } else { z })).collect();
            polygons_of(&p, &[(&[0, 4, 6, 2][..], 4), (&[1, 3, 7, 5][..], 1), (&[0, 1, 5, 4][..], 5), (&[2, 6, 7, 3][..], 2), (&[0, 2, 3, 1][..], 6), (&[4, 5, 7, 6][..], 3)], to_world)
        }
        // (the box without its top front edge: world/parts.rs's wedge)
        Shape::Wedge => {
            let p = [DVec3::new(-x, -y, -z), DVec3::new(x, -y, -z), DVec3::new(x, -y, z), DVec3::new(-x, -y, z), DVec3::new(-x, y, z), DVec3::new(x, y, z)];
            polygons_of(&p, &[(&[0, 1, 2, 3][..], 5), (&[3, 2, 5, 4][..], 3), (&[0, 4, 5, 1][..], 0), (&[0, 3, 4][..], 4), (&[1, 5, 2][..], 1)], to_world)
        }
        // (the bottom face and the top corner at +X, -Z: world/parts.rs's corner wedge)
        Shape::CornerWedge => {
            let p = [DVec3::new(-x, -y, -z), DVec3::new(x, -y, -z), DVec3::new(x, -y, z), DVec3::new(-x, -y, z), DVec3::new(x, y, -z)];
            polygons_of(&p, &[(&[0, 1, 2, 3][..], 5), (&[0, 4, 1][..], 6), (&[1, 4, 2][..], 1), (&[2, 4, 3][..], 0), (&[3, 4, 0][..], 0)], to_world)
        }
        Shape::Ball => {
            let r = half.min_element();
            let mut polygons = Vec::new();
            for axis in 0..3 {
                for side in [-1.0, 1.0] {
                    let at = |i: usize, j: usize| {
                        let mut p = [0.0; 3];
                        p[axis] = side;
                        p[(axis + 1) % 3] = i as f64 / GRID as f64 * 2.0 - 1.0;
                        p[(axis + 2) % 3] = j as f64 / GRID as f64 * 2.0 - 1.0;
                        DVec3::from_array(p).normalize() * r
                    };
                    for (i, j) in (0..GRID * GRID).map(|cell| (cell % GRID, cell / GRID)) {
                        let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                        // (a cell's four corners are not on one plane)
                        for corners in [[a, b, c], [a, c, d]] {
                            polygons.extend(round_facet(&corners, |p| p, &to_world));
                        }
                    }
                }
            }
            polygons
        }
        Shape::Cylinder => {
            let r = y.min(z);
            // (the square's corners in order round the axis, each side in GRID segments)
            let square = [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|(y, z)| DVec3::new(0.0, y, z));
            let around: Vec<DVec3> = (0..4 * GRID).map(|i| square[i / GRID].lerp(square[(i / GRID + 1) % 4], (i % GRID) as f64 / GRID as f64).normalize() * r).collect();
            let ring = |side: f64| -> Vec<DVec3> { around.iter().map(|p| DVec3::new(side, p.y, p.z)).collect() };
            let (left, right) = (ring(-x), ring(x));
            let mut polygons = Vec::new();
            for i in 0..4 * GRID {
                let j = (i + 1) % (4 * GRID);
                polygons.extend(round_facet(&[left[i], left[j], right[j], right[i]], |p| DVec3::new(0.0, p.y, p.z), &to_world));
            }
            polygons.extend(Polygon::new(right.iter().map(|&p| to_world(p)).collect()).map(|mut cap| { cap.tag.face = 1; cap }));
            polygons.extend(Polygon::new(left.iter().rev().map(|&p| to_world(p)).collect()).map(|mut cap| { cap.tag.face = 4; cap }));
            let centre = to_world(DVec3::ZERO);
            for polygon in &mut polygons {
                if polygon.plane.normal.dot(polygon.points.iter().copied().sum::<DVec3>() / polygon.points.len() as f64 - centre) < 0.0 { polygon.flip(); }
            }
            polygons
        }
    }
}

/// The closed triangle surface of `polygons`: corners within [`WELD`] made one, every corner that lies on another polygon's
/// edge put into that edge, each polygon then cut into triangles that leave out no corner
fn triangles(polygons: &[Polygon]) -> Vec<([DVec3; 3], Tag)> {
    let key = |p: DVec3| ((p.x / WELD).round() as i64, (p.y / WELD).round() as i64, (p.z / WELD).round() as i64);
    let mut corners: Vec<DVec3> = Vec::new();
    let mut index: FxHashMap<(i64, i64, i64), usize> = FxHashMap::default();
    let mut loops: Vec<(Vec<usize>, Tag)> = Vec::with_capacity(polygons.len());
    for polygon in polygons {
        let mut ring: Vec<usize> = Vec::with_capacity(polygon.points.len());
        for &p in &polygon.points {
            let at = *index.entry(key(p)).or_insert_with(|| { corners.push(p); corners.len() - 1 });
            if ring.last() != Some(&at) && ring.first() != Some(&at) { ring.push(at); }
        }
        if ring.len() >= 3 { loops.push((ring, polygon.tag)); }
    }
    // (a corner of one polygon on the edge of another: the edge passes through it; the corners by x, so an edge looks only at those
    // within its own span of x)
    let mut by_x: Vec<usize> = (0..corners.len()).collect();
    by_x.sort_by(|&i, &j| corners[i].x.total_cmp(&corners[j].x));
    let xs: Vec<f64> = by_x.iter().map(|&i| corners[i].x).collect();
    let mut out = Vec::new();
    for (ring, tag) in &loops {
        let mut full: Vec<usize> = Vec::with_capacity(ring.len());
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            full.push(a);
            let (pa, pb) = (corners[a], corners[b]);
            let along = pb - pa;
            let length2 = along.length_squared();
            if length2 == 0.0 { continue; }
            let (from, to) = (xs.partition_point(|&x| x < pa.x.min(pb.x) - WELD), xs.partition_point(|&x| x <= pa.x.max(pb.x) + WELD));
            let mut between: Vec<(f64, usize)> = by_x[from..to].iter().filter_map(|&c| {
                let p = corners[c];
                if c == a || c == b { return None; }
                let t = (p - pa).dot(along) / length2;
                if t <= 0.0 || t >= 1.0 { return None; }
                ((pa + along * t).distance_squared(p) <= WELD * WELD).then_some((t, c))
            }).collect();
            between.sort_by(|x, y| x.0.total_cmp(&y.0));
            full.extend(between.into_iter().map(|(_, c)| c));
        }
        out.extend(fan(&full, &corners).into_iter().map(|triangle| (triangle, *tag)));
    }
    out
}

/// A convex ring's triangles, corners on its edges kept: ears are cut off one at a time, the largest first, each with an area and
/// no other corner of the ring on it or in it (so no cut runs along an edge past a corner that lies on it)
fn fan(ring: &[usize], corners: &[DVec3]) -> Vec<[DVec3; 3]> {
    let mut ring = ring.to_vec();
    let mut out = Vec::with_capacity(ring.len().saturating_sub(2));
    let area = |a: usize, b: usize, c: usize| (corners[b] - corners[a]).cross(corners[c] - corners[a]).length();
    let holds = |[a, b, c]: [usize; 3], p: usize| {
        let normal = (corners[b] - corners[a]).cross(corners[c] - corners[a]);
        let slack = -WELD * WELD * normal.length();
        [(a, b), (b, c), (c, a)].iter().all(|&(u, v)| (corners[v] - corners[u]).cross(corners[p] - corners[u]).dot(normal) >= slack)
    };
    while ring.len() >= 3 {
        let count = ring.len();
        let mut best: Option<(f64, usize)> = None;
        for k in 0..count {
            let ear = [ring[(k + count - 1) % count], ring[k], ring[(k + 1) % count]];
            let size = area(ear[0], ear[1], ear[2]);
            if size <= WELD * WELD || best.is_some_and(|(largest, _)| size <= largest) { continue; }
            if ring.iter().any(|&p| !ear.contains(&p) && holds(ear, p)) { continue; }
            best = Some((size, k));
        }
        let Some((_, k)) = best else { break };
        out.push([ring[(k + count - 1) % count], ring[k], ring[(k + 1) % count]].map(|i| corners[i]));
        ring.remove(k);
    }
    out
}

/// One operand: its solid's shape and where it is
pub(crate) struct Solid {
    pub shape: Solidity,
    pub frame: Affine3A,
    pub size: Vec3,
    /// What its boundary's pieces carry: its Color (a shape's faces add their own sides)
    pub tag: Tag,
}

/// A part's solid: one of the shapes, or a mesh's or an earlier result's triangles (with their tags) in its own frame at the size they
/// were made
pub(crate) enum Solidity {
    Shape(Shape),
    Triangles { triangles: Vec<([Vec3; 3], Tag)>, made: Vec3 },
}

fn solid_polygons(solid: &Solid, into: &DMat3, origin: DVec3) -> Vec<Polygon> {
    let frame = solid.frame;
    let rotation = DMat3::from_cols(frame.matrix3.x_axis.as_dvec3(), frame.matrix3.y_axis.as_dvec3(), frame.matrix3.z_axis.as_dvec3());
    let at = DVec3::from(Vec3::from(frame.translation));
    // (in the calling part's frame: its rotation's transpose about its position)
    let local = |p: DVec3| *into * (rotation * p + at - origin);
    match &solid.shape {
        Solidity::Shape(shape) => {
            let mut polygons = shape_polygons(*shape, solid.size.as_dvec3() * 0.5, local);
            for polygon in &mut polygons { polygon.tag.color = solid.tag.color; }
            polygons
        }
        Solidity::Triangles { triangles, made } => {
            let made = made.as_dvec3();
            let scale = DVec3::select(made.cmpeq(DVec3::ZERO), DVec3::ONE, solid.size.as_dvec3() / made);
            triangles.iter().filter_map(|(t, tag)| Polygon::new(t.iter().map(|p| local(p.as_dvec3() * scale)).collect()).map(|mut polygon| {
                polygon.tag = *tag;
                polygon.tag.normals = tag.normals.map(|normals| normals.map(|n| (*into * (rotation * (n.as_dvec3() / scale))).normalize_or_zero().as_vec3()));
                polygon
            })).collect()
        }
    }
}

/// A facet of an operand that has normals or UVs of its own: three of its corners, as it lies when the operation starts, and theirs.
/// Every piece the operation leaves of it takes them at its own corners, by their weights on the three
struct Facet {
    on: [DVec3; 3],
    normals: Option<[Vec3; 3]>,
    uv: [[f32; 2]; 3],
}

/// Names each of `polygons` with normals of its own, or each one where `textured`, by its [`Facet`] in `facets`
fn name_facets(polygons: &mut [Polygon], textured: bool, facets: &mut Vec<Facet>) {
    for polygon in polygons {
        if !textured && polygon.tag.normals.is_none() { continue; }
        facets.push(Facet {
            on: [polygon.points[0], polygon.points[1], polygon.points[2]],
            normals: polygon.tag.normals,
            uv: polygon.tag.uv.filter(|_| textured).unwrap_or_default(),
        });
        polygon.tag.source = facets.len() as u32;
    }
}

/// The boundary of `operation` on `main` and `others` as tagged triangles in `main`'s frame; none when it is empty. Where `main` has
/// UVs of its own (a MeshPart's mesh), each of its pieces takes them at its corners and every other piece (0, 0) ([`Tag`]'s uv); a
/// piece of a curved surface takes that surface's normals at its corners, turned round where the operation turned the piece
fn solid_triangles(operation: Operation, main: &Solid, others: &[Solid]) -> Option<Vec<([DVec3; 3], Tag)>> {
    let m = main.frame.matrix3;
    let rotation = DMat3::from_cols(m.x_axis.as_dvec3(), m.y_axis.as_dvec3(), m.z_axis.as_dvec3());
    let into = rotation.transpose();
    let origin = DVec3::from(Vec3::from(main.frame.translation));
    let mut polygons = solid_polygons(main, &into, origin);
    let textured = matches!(&main.shape, Solidity::Triangles { triangles, .. } if triangles.iter().any(|(_, tag)| tag.uv.is_some()));
    let mut facets = Vec::new();
    name_facets(&mut polygons, textured, &mut facets);
    for other in others {
        let mut next = solid_polygons(other, &into, origin);
        name_facets(&mut next, false, &mut facets);
        polygons = match operation {
            // (a union with nothing is the part; an intersection with nothing, or a subtraction of nothing, as the trees make it)
            Operation::Union if next.is_empty() => polygons,
            _ => combine(operation, polygons, next),
        };
        if polygons.is_empty() { return None; }
    }
    let mut triangles = triangles(&polygons);
    for (corners, tag) in &mut triangles {
        let facet = tag.source.checked_sub(1).and_then(|index| facets.get(index as usize));
        let weights = facet.map(|facet| corners.map(|p| weights_on(&facet.on, p)));
        let flat = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        tag.normals = facet.zip(weights).and_then(|(facet, weights)| {
            let own = facet.normals?.map(|n| n.as_dvec3());
            Some(weights.map(|[u, v, w]| {
                let normal = (own[0] * u + own[1] * v + own[2] * w).try_normalize().unwrap_or_else(|| flat.normalize_or_zero());
                (if normal.dot(flat) < 0.0 { -normal } else { normal }).as_vec3()
            }))
        });
        tag.uv = textured.then(|| facet.zip(weights).map_or([[0.0; 2]; 3], |(facet, weights)| {
            weights.map(|[u, v, w]| [0, 1].map(|k| (u * facet.uv[0][k] as f64 + v * facet.uv[1][k] as f64 + w * facet.uv[2][k] as f64) as f32))
        }));
        tag.source = 0;
    }
    (!triangles.is_empty()).then_some(triangles)
}

/// The weights of triangle `on`'s corners at `p` on its plane (barycentric; all on the first corner where it has no area)
fn weights_on(on: &[DVec3; 3], p: DVec3) -> [f64; 3] {
    let (b, c, at) = (on[1] - on[0], on[2] - on[0], p - on[0]);
    let (bb, bc, cc, ab, ac) = (b.dot(b), b.dot(c), c.dot(c), at.dot(b), at.dot(c));
    let area = bb * cc - bc * bc;
    if area.abs() <= f64::EPSILON * bb.max(cc).max(1.0) { return [1.0, 0.0, 0.0]; }
    let (v, w) = ((cc * ab - bc * ac) / area, (bb * ac - bc * ab) / area);
    [1.0 - v - w, v, w]
}

/// The box of `triangles`: its low and high corners
fn bounds<'a>(triangles: impl Iterator<Item = &'a ([DVec3; 3], Tag)>) -> (DVec3, DVec3) {
    let (mut low, mut high) = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    for p in triangles.flat_map(|(t, _)| t.iter()) {
        low = low.min(*p);
        high = high.max(*p);
    }
    (low, high)
}

/// BasePart's methods' result: in `main`'s rotation at the centre of its box (the module's docs): its frame, its size and its
/// tagged triangles about its centre; none when it is empty
pub(crate) fn operate(operation: Operation, main: &Solid, others: &[Solid]) -> Option<(Affine3A, Vec3, Tagged)> {
    let triangles = solid_triangles(operation, main, others)?;
    let (low, high) = bounds(triangles.iter());
    let centre = (low + high) * 0.5;
    let size = (high - low).as_vec3();
    if size.min_element() <= 0.0 { return None; }
    let m = main.frame.matrix3;
    let rotation = DMat3::from_cols(m.x_axis.as_dvec3(), m.y_axis.as_dvec3(), m.z_axis.as_dvec3());
    let origin = DVec3::from(Vec3::from(main.frame.translation));
    let frame = Affine3A::from_mat3_translation(m.into(), (origin + rotation * centre).as_vec3());
    let triangles = triangles.into_iter().map(|(t, tag)| (t.map(|p| (p - centre).as_vec3()), tag)).collect();
    Some((frame, size, triangles))
}

/// GeometryService's methods' results: each in `main`'s frame ("All the returned parts are in the coordinate space of the main
/// part"), with `split` one for each body (triangles joined by their edges), else one: each one's size and tagged triangles about
/// `main`'s origin; none when it is empty
pub(crate) fn operate_in_place(operation: Operation, main: &Solid, others: &[Solid], split: bool) -> Option<Vec<(Vec3, Tagged)>> {
    let triangles = solid_triangles(operation, main, others)?;
    let groups = if split { bodies(&triangles) } else { vec![(0..triangles.len()).collect()] };
    let parts: Vec<_> = groups.into_iter().filter_map(|group: Vec<usize>| {
        let (low, high) = bounds(group.iter().map(|&i| &triangles[i]));
        let size = (high - low).as_vec3();
        (size.min_element() > 0.0).then(|| (size, group.iter().map(|&i| (triangles[i].0.map(|p| p.as_vec3()), triangles[i].1)).collect()))
    }).collect();
    (!parts.is_empty()).then_some(parts)
}

fn root(parents: &mut [usize], mut at: usize) -> usize {
    while parents[at] != at {
        parents[at] = parents[parents[at]];
        at = parents[at];
    }
    at
}

/// The triangles of each body: those that share an edge, by their corners (welded, so equal corners are the same numbers)
fn bodies(triangles: &[([DVec3; 3], Tag)]) -> Vec<Vec<usize>> {
    let key = |p: DVec3| p.to_array().map(f64::to_bits);
    let mut parents: Vec<usize> = (0..triangles.len()).collect();
    let mut edges: FxHashMap<([u64; 3], [u64; 3]), usize> = FxHashMap::default();
    for (i, (t, _)) in triangles.iter().enumerate() {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (ka, kb) = (key(a), key(b));
            let edge = if ka < kb { (ka, kb) } else { (kb, ka) };
            if let Some(&other) = edges.get(&edge) {
                let (x, y) = (root(&mut parents, i), root(&mut parents, other));
                parents[x] = y;
            } else {
                edges.insert(edge, i);
            }
        }
    }
    let mut groups: FxHashMap<usize, Vec<usize>> = FxHashMap::default();
    let mut order = Vec::new();
    for i in 0..triangles.len() {
        let group = root(&mut parents, i);
        groups.entry(group).or_insert_with(|| { order.push(group); Vec::new() }).push(i);
    }
    order.into_iter().filter_map(|group| groups.remove(&group)).collect()
}

/// The result's mesh for a renderer, the property `REngineMesh` (a BinaryString of our own, little-endian, no padding): `RENGMESH`,
/// version 1 (u32), the vertex count V and triangle count T (u32 each), V positions and V normals (3 f32 each: the triangle's own
/// flat normal, or on a curved surface that surface's at the corner ([`Tag`]'s normals), so a ball or a cylinder's side in a result
/// shades round as its part did), V colours (RGBA u8, the source part's Color, alpha 255), V source faces (u8: [`Tag`]'s face), T triangles (3 u32
/// each, counter-clockwise seen from outside). Each triangle has its own three vertices. Positions are in the part's frame at its
/// size when made (the `InitialSize` beside it). Version 2, where some triangle has UVs ([`Tag`]'s uv: a MeshPart's result from a
/// main part with a mesh), is version 1 followed by V UVs (2 f32 each, as a mesh file stores them: (0, 0) the texture's top-left
/// pixel; (0, 0) for a triangle without).
pub(crate) fn mesh_bytes(triangles: &[([Vec3; 3], Tag)]) -> Vec<u8> {
    let count = triangles.len() as u32;
    let textured = triangles.iter().any(|(_, tag)| tag.uv.is_some());
    let mut out = Vec::with_capacity(20 + triangles.len() * (3 * 29 + 12 + if textured { 24 } else { 0 }));
    out.extend_from_slice(b"RENGMESH");
    for word in [if textured { 2 } else { 1 }, count * 3, count] { out.extend_from_slice(&u32::to_le_bytes(word)); }
    for (t, _) in triangles {
        for p in t { for v in p.to_array() { out.extend_from_slice(&v.to_le_bytes()); } }
    }
    for (t, tag) in triangles {
        for normal in tag.normals.unwrap_or([flat_normal(t); 3]) { for v in normal.to_array() { out.extend_from_slice(&v.to_le_bytes()); } }
    }
    for (_, tag) in triangles {
        for _ in 0..3 { out.extend_from_slice(&[tag.color[0], tag.color[1], tag.color[2], 255]); }
    }
    for (_, tag) in triangles { out.extend_from_slice(&[tag.face; 3]); }
    for index in 0..count * 3 { out.extend_from_slice(&index.to_le_bytes()); }
    if textured {
        for (_, tag) in triangles {
            for corner in tag.uv.unwrap_or_default() { for v in corner { out.extend_from_slice(&v.to_le_bytes()); } }
        }
    }
    out
}

/// A triangle's own normal (zero for one with no area)
fn flat_normal(t: &[Vec3; 3]) -> Vec3 {
    (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero()
}

/// [`mesh_bytes`] read back: each triangle with its first corner's colour and face, its corners' normals where they are not its flat
/// one, and its corners' UVs in version 2
pub(crate) fn mesh_of(bytes: &[u8]) -> Option<Vec<([Vec3; 3], Tag)>> {
    let word = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let version = word(8)?;
    if bytes.get(..8)? != b"RENGMESH" || !(1..=2).contains(&version) { return None; }
    let (vertices, count) = (word(12)? as usize, word(16)? as usize);
    let float = |at: usize| word(at).map(f32::from_bits);
    let (positions, colours) = (20, 20 + vertices * 24);
    let (faces, indices) = (colours + vertices * 4, colours + vertices * 5);
    let uvs = (version == 2).then_some(indices + count * 12);
    if bytes.len() < uvs.map_or(indices + count * 12, |uvs| uvs + vertices * 8) { return None; }
    (0..count).map(|t| {
        let corner = |k: usize| word(indices + t * 12 + k * 4).map(|v| v as usize).filter(|&v| v < vertices);
        let (a, b, c) = (corner(0)?, corner(1)?, corner(2)?);
        let point = |v: usize| Some(Vec3::new(float(positions + v * 12)?, float(positions + v * 12 + 4)?, float(positions + v * 12 + 8)?));
        let corners = [point(a)?, point(b)?, point(c)?];
        let normals = Some([point(a + vertices)?, point(b + vertices)?, point(c + vertices)?]).filter(|normals| *normals != [flat_normal(&corners); 3]);
        let rgb = bytes.get(colours + a * 4..colours + a * 4 + 3)?;
        let uv = match uvs {
            Some(uvs) => {
                let at = |v: usize| Some([float(uvs + v * 8)?, float(uvs + v * 8 + 4)?]);
                Some([at(a)?, at(b)?, at(c)?])
            }
            None => None,
        };
        Some((corners, Tag { color: [rgb[0], rgb[1], rgb[2]], face: *bytes.get(faces + a)?, uv, normals, ..Tag::default() }))
    }).collect()
}

/// How many results have been made, in every engine of the process: each one's geometry key
static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn err(message: impl Into<String>) -> Flow {
    Flow::Error(ScriptError::plain(message))
}

/// The properties the references name, the main part's going to each result (BasePart's methods; "Solid modeling results"
/// adds AudioCanCollide)
const CARRIED: &[&str] = &["Color", "Material", "MaterialVariant", "Reflectance", "Transparency", "AudioCanCollide", "CanCollide", "Anchored", "CustomPhysicalProperties"];

/// The ids a run reads, looked up once per call
struct Ids {
    cframe: NameId,
    size: NameId,
    shape: NameId,
    color: NameId,
    collision: NameId,
    render: NameId,
    fluid: Option<NameId>,
    triangle_count: NameId,
    name: NameId,
    mesh_id: Option<NameId>,
    initial_size: Option<NameId>,
    /// Whether a MeshPart takes part: the results are MeshParts then (set per call)
    meshed: bool,
}

fn ids(engine: &Engine) -> Result<Ids, Flow> {
    let n = |text: &str| engine.reflection.name_id(text).ok_or_else(|| err("solid modelling is not available"));
    Ok(Ids {
        cframe: n("CFrame")?,
        size: n("Size")?,
        shape: n("Shape")?,
        color: n("Color")?,
        collision: n("CollisionFidelity")?,
        render: n("RenderFidelity")?,
        fluid: engine.reflection.name_id("FluidFidelity"),
        triangle_count: n("TriangleCount")?,
        name: n("Name")?,
        mesh_id: engine.reflection.name_id("MeshId"),
        initial_size: engine.reflection.name_id("InitialSize"),
        meshed: false,
    })
}

fn color_of(state: &State, ids: &Ids, part: InstanceId) -> [u8; 3] {
    match state.dom.raw_get(part, ids.color) {
        Some(Value::Color3(c)) => [c.r, c.g, c.b].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8),
        _ => [255; 3],
    }
}

/// An earlier result's own triangles: its mesh ([`mesh_bytes`]) and the size it was made at, else its collision geometry's
fn made_triangles(state: &State, ids: &Ids, part: InstanceId) -> Option<(Tagged, Vec3)> {
    let kept = state.dom.at(part).cold().unmodeled.as_ref().and_then(|unmodeled| {
        let triangles = mesh_of(unmodeled.bytes("REngineMesh")?)?;
        match unmodeled.plain("InitialSize")? {
            Variant::Vector3(v) => Some((triangles, Vec3::new(v.x, v.y, v.z))),
            _ => None,
        }
    });
    kept.or_else(|| {
        let (triangles, made) = crate::meshes_collision::created_shape(state, part)?;
        let tag = Tag { color: color_of(state, ids, part), ..Tag::default() };
        Some((triangles.into_iter().map(|t| (t, tag)).collect(), made))
    })
}

/// A MeshPart's mesh content id (MeshId), when it has one
fn mesh_uri(engine: &Engine, state: &State, ids: &Ids, part: InstanceId) -> Option<String> {
    if !engine.reflection.is_a(state.dom.get(part)?.class, "MeshPart") { return None; }
    match ids.mesh_id.and_then(|n| state.dom.raw_get(part, n)) {
        Some(Value::String(uri)) if !uri.is_empty() => Some(uri.to_string()),
        _ => None,
    }
}

/// The operands of a call, `main` first: each MeshPart's mesh is read from its file before the engine's state is borrowed (an
/// asset's may be fetched), and what is not emulated is reported once the borrow ends
fn solids(lua: &Lua, engine: &Engine, ids: &Ids, main: InstanceId, others: &[InstanceId]) -> Result<(Solid, Vec<Solid>), Flow> {
    let parts: Vec<InstanceId> = std::iter::once(main).chain(others.iter().copied().filter(|&other| other != main)).collect();
    let uris: Vec<Option<String>> = {
        let state = engine.state.borrow();
        parts.iter().map(|&part| mesh_uri(engine, &state, ids, part)).collect()
    };
    let meshes: Vec<Option<UvTriangles>> = uris.iter().map(|uri| uri.as_deref().and_then(|uri| crate::meshes::uv_triangles(engine, uri))).collect();
    let mut missing = Vec::new();
    let solids = {
        let state = engine.state.borrow();
        parts.iter().zip(meshes).map(|(&part, mesh)| solid_of(engine, &state, ids, part, mesh, &mut missing)).collect::<Result<Vec<_>, _>>()?
    };
    for class in missing {
        engine.missing(lua, &class, "solid modelling with its own geometry").map_err(Flow::Error)?;
    }
    let mut solids = solids.into_iter();
    let main = solids.next().ok_or_else(|| err("Argument 1 missing or nil"))?;
    Ok((main, solids.collect()))
}

/// A part as an operand: a MeshPart's mesh (`mesh`, read from its file, with its UVs), else its own triangles where the engine holds
/// them, else its shape; a MeshPart with no mesh is its box, and a mesh or a union from a file that the engine holds no triangles of
/// is its box too, its class added to `missing`
fn solid_of(engine: &Engine, state: &State, ids: &Ids, part: InstanceId, mesh: Option<UvTriangles>, missing: &mut Vec<String>) -> Result<Solid, Flow> {
    let reflection = &engine.reflection;
    let class_id = state.dom.at(part).class;
    let class = reflection.class(class_id).name.to_string();
    let placed = frame::affine_of(state.dom.raw_get(part, ids.cframe));
    let size = state.dom.raw_get(part, ids.size).and_then(frame::vector_of).unwrap_or(Vec3::ONE);
    let tag = Tag { color: color_of(state, ids, part), ..Tag::default() };
    if class == "Terrain" || !reflection.is_a(class_id, "BasePart") {
        return Err(err(format!("{class} is not supported: only parts can be in a solid modelling operation")));
    }
    let shape = if let Some((triangles, made)) = mesh {
        Solidity::Triangles { triangles: triangles.into_iter().map(|(t, uv)| (t, Tag { uv: Some(uv), ..tag })).collect(), made }
    } else if let Some((triangles, made)) = made_triangles(state, ids, part) {
        Solidity::Triangles { triangles, made }
    } else {
        if mesh_uri(engine, state, ids, part).is_some() || reflection.is_a(class_id, "PartOperation") {
            // (a mesh, or a union from a file, whose triangles the engine does not hold: its box)
            missing.push(class.clone());
        }
        Solidity::Shape(match class.as_str() {
            "WedgePart" => Shape::Wedge,
            "CornerWedgePart" => Shape::CornerWedge,
            "Part" => match state.dom.raw_get(part, ids.shape).and_then(Value::as_enum).map(|item| reflection.enum_item_info(item).name.to_string()).as_deref() {
                Some("Ball") => Shape::Ball,
                Some("Cylinder") => Shape::Cylinder,
                Some("Wedge") => Shape::Wedge,
                Some("CornerWedge") => Shape::CornerWedge,
                _ => Shape::Block,
            },
            _ => Shape::Block,
        })
    };
    Ok(Solid { shape, frame: placed, size, tag })
}

/// Whether a MeshPart is among the parts
fn meshed(engine: &Engine, main: InstanceId, others: &[InstanceId]) -> bool {
    let state = engine.state.borrow();
    std::iter::once(&main).chain(others).any(|&part| state.dom.get(part).is_some_and(|instance| engine.reflection.is_a(instance.class, "MeshPart")))
}

fn instances_of(value: &LuaValue) -> Vec<InstanceId> {
    match value {
        LuaValue::Table(table) => table.clone().sequence_values::<LuaValue>().filter_map(|value| value.ok().and_then(|value| crate::lua::raw::instance_id(&value))).collect(),
        _ => Vec::new(),
    }
}

/// The fidelities a result takes, each its property and its item (none: the property's default)
type Fidelities = [(NameId, Option<EnumItemId>); 3];

/// A new result of `operation` from `main`, at `placed` and `size`, holding `triangles` (its collision geometry and its mesh)
fn make(engine: &Rc<Engine>, ids: &Ids, operation: Operation, main: InstanceId, (placed, size): (&Affine3A, Vec3), triangles: &[([Vec3; 3], Tag)], fidelities: &Fidelities) -> Result<InstanceId, Flow> {
    let reflection = &engine.reflection;
    let (class, label) = match operation {
        // (a MeshPart among the parts makes the results MeshParts: a Studio 0.751 server's union of a Part and a new MeshPart,
        // studio_base_part_edges; GeometryService's page: "If the input contained any MeshParts, then the results will always be
        // MeshParts")
        _ if ids.meshed => ("MeshPart", "MeshPart"),
        // (an intersection keeps its class's name, Intersection, as a Studio 0.751 server's does: docs_base_part_csg's recording;
        // the page says Intersect)
        Operation::Intersect => ("IntersectOperation", "Intersection"),
        _ => ("UnionOperation", "Union"),
    };
    let class = engine.class_id(class).ok_or_else(|| err("solid modelling is not available"))?;
    if engine.state.borrow().mesh_collision.is_none() {
        // (an engine without physics keeps no mesh geometry until a result needs it: rays meet the result's shape)
        crate::meshes_collision::install(engine);
    }
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    let result = core::create(&mut state, reflection, class);
    for property in CARRIED {
        if let Some(property) = reflection.name_id(property) && let Some(value) = state.dom.raw_get(main, property).cloned() {
            core::raw_set(&mut state, reflection, &hooks, result, property, value);
        }
    }
    core::raw_set(&mut state, reflection, &hooks, result, ids.name, Value::String(Str::from(label)));
    core::raw_set(&mut state, reflection, &hooks, result, ids.size, frame::vector_value(size));
    core::raw_set(&mut state, reflection, &hooks, result, ids.cframe, frame::cframe_value(placed));
    for &(property, item) in fidelities {
        if let Some(item) = item { core::raw_set(&mut state, reflection, &hooks, result, property, Value::EnumItem(item)); }
    }
    if ids.meshed {
        // (a MeshPart's geometry scales from its InitialSize, the size it was made at)
        if let Some(initial) = ids.initial_size { core::raw_set(&mut state, reflection, &hooks, result, initial, frame::vector_value(size)); }
    } else {
        core::raw_set(&mut state, reflection, &hooks, result, ids.triangle_count, Value::Number(triangles.len() as f64));
    }
    // (its mesh and the size it was made at, kept beside the properties the engine models: a recording writes them)
    let initial = rbx_dom_weak::types::Vector3::new(size.x, size.y, size.z);
    state.dom.at_mut(result).set_unmodeled(Some(crate::project::Unmodeled::of(&[
        ("REngineMesh".to_string(), Variant::BinaryString(mesh_bytes(triangles).into())),
        ("InitialSize".to_string(), Variant::Vector3(initial)),
    ])));
    // (each result's own key: a clone shares its geometry, another result never does)
    let key = format!("solid {}", MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let corners: Vec<[Vec3; 3]> = triangles.iter().map(|(t, _)| *t).collect();
    crate::meshes_collision::created_triangles(engine, &state, result, &key, &corners, ids.collision);
    Ok(result)
}

fn fidelity(engine: &Engine, value: &LuaValue, enum_name: &str, default: &str) -> Option<EnumItemId> {
    match convert::from_lua(value) {
        Value::EnumItem(item) => Some(item),
        _ => engine.reflection.enum_item(enum_name, default),
    }
}

/// BasePart:UnionAsync, SubtractAsync, IntersectAsync(parts, collisionfidelity?, renderFidelity?)
fn run(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, args: &Args, operation: Operation) -> Ret {
    // (a Studio 0.751 play test's client refuses all three with these words; its server runs them: recordings of
    // studio_base_part_edges, 2026-12-18)
    if engine.options.run_context == crate::RunContext::Client {
        return Err(err("CSG API can only be called from the Server."));
    }
    let mut ids = ids(engine)?;
    let others = instances_of(args.get(1));
    ids.meshed = meshed(engine, id, &others);
    let fidelities: Fidelities = [
        (ids.collision, fidelity(engine, args.get(2), "CollisionFidelity", "Default")),
        (ids.render, fidelity(engine, args.get(3), "RenderFidelity", "Automatic")),
        (ids.render, None),
    ];
    let (main, rest) = solids(lua, engine, &ids, id, &others)?;
    let Some((placed, size, triangles)) = operate(operation, &main, &rest) else {
        // (a subtraction that leaves nothing answers nil, no error: a Studio 0.751 server, studio_base_part_edges; the page's
        // "it will fail")
        engine.state.borrow_mut().sched.schedule_task(crate::scheduler::TimerKind::Delay, 0.0, lua.current_thread(), vec![Value::Nil]);
        return Err(Flow::Yield);
    };
    let result = make(engine, &ids, operation, id, (&placed, size), &triangles, &fidelities)?;
    // (the reference's methods yield: the result comes back on the next resumption)
    engine.state.borrow_mut().sched.schedule_task(crate::scheduler::TimerKind::Delay, 0.0, lua.current_thread(), vec![Value::Instance(result)]);
    Err(Flow::Yield)
}

/// GeometryService:UnionAsync, SubtractAsync, IntersectAsync(part, parts, options?): an array of results, each in the main part's
/// frame; the options' CollisionFidelity, RenderFidelity, FluidFidelity and SplitApart ("Default is true (split)")
fn run_service(lua: &Lua, engine: &Rc<Engine>, args: &Args, operation: Operation) -> Ret {
    let mut ids = ids(engine)?;
    let Some(id) = crate::lua::raw::instance_id(args.get(1)) else { return Err(err("Argument 1 missing or nil")) };
    let others = instances_of(args.get(2));
    ids.meshed = meshed(engine, id, &others);
    let option = |key: &str| match args.get(3) {
        LuaValue::Table(table) => table.get::<LuaValue>(key).unwrap_or(LuaValue::Nil),
        _ => LuaValue::Nil,
    };
    let split = !matches!(option("SplitApart"), LuaValue::Boolean(false));
    let fidelities: Fidelities = [
        (ids.collision, fidelity(engine, &option("CollisionFidelity"), "CollisionFidelity", "Default")),
        (ids.render, fidelity(engine, &option("RenderFidelity"), "RenderFidelity", "Automatic")),
        (ids.fluid.unwrap_or(ids.render), ids.fluid.and_then(|_| fidelity(engine, &option("FluidFidelity"), "FluidFidelity", "Automatic"))),
    ];
    let (main, rest) = solids(lua, engine, &ids, id, &others)?;
    let Some(bodies) = operate_in_place(operation, &main, &rest, split) else {
        return Err(err("The solid modelling operation made empty geometry"));
    };
    let mut results = Vec::with_capacity(bodies.len());
    for (size, triangles) in &bodies {
        results.push(make(engine, &ids, operation, id, (&main.frame, *size), triangles, &fidelities)?);
    }
    let list = lua.create_table()?;
    for (index, result) in results.into_iter().enumerate() {
        list.raw_set(index + 1, crate::lua::instance_value(lua, engine, result)?)?;
    }
    engine.state.borrow_mut().sched.schedule_task(crate::scheduler::TimerKind::Delay, 0.0, lua.current_thread(), vec![Value::Lua(Box::new(LuaValue::Table(list)))]);
    Err(Flow::Yield)
}

pub(crate) fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let reflection = engine.reflection.clone();
    let operations = [("UnionAsync", Operation::Union), ("SubtractAsync", Operation::Subtract), ("IntersectAsync", Operation::Intersect)];
    for (class, on_service) in [("BasePart", false), ("GeometryService", true)] {
        let Some(class) = reflection.class_id(class) else { continue };
        for (method_name, operation) in operations {
            let Some(name) = reflection.name_id(method_name) else { continue };
            if on_service {
                behaviors.add_method(class, name, method(move |lua, engine, _, args| run_service(lua, engine, args, operation)));
            } else {
                behaviors.add_method(class, name, method(move |lua, engine, id, args| run(lua, engine, id, args, operation)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(at: Vec3, size: Vec3) -> Solid {
        Solid { shape: Solidity::Shape(Shape::Block), frame: Affine3A::from_translation(at), size, tag: Tag::default() }
    }

    fn volume(triangles: &[([Vec3; 3], Tag)]) -> f64 {
        triangles.iter().map(|([a, b, c], _)| a.as_dvec3().dot(b.as_dvec3().cross(c.as_dvec3())) / 6.0).sum()
    }

    /// Every edge of a closed surface is used twice, once each way
    fn closed(triangles: &[([Vec3; 3], Tag)]) -> bool {
        let mut edges: FxHashMap<([u32; 3], [u32; 3]), i32> = FxHashMap::default();
        for (t, _) in triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (ka, kb) = (a.to_array().map(f32::to_bits), b.to_array().map(f32::to_bits));
                *edges.entry((ka, kb)).or_default() += 1;
                *edges.entry((kb, ka)).or_default() -= 1;
            }
        }
        edges.values().all(|&n| n == 0)
    }

    /// Each corner on a curved surface has the surface's normal there (`out`: its direction from the ball's middle, or the cylinder's
    /// axis, or the opposite where the result keeps the other side), and every other triangle none of its own, its flat one along an
    /// axis. Returns how many corners and triangles of each (slivers left out: their flat normal is not exact)
    fn assert_round(triangles: &[([Vec3; 3], Tag)], out: impl Fn(Vec3) -> Vec3) -> (usize, usize) {
        let (mut round, mut flat) = (0, 0);
        for (t, tag) in triangles {
            if (t[1] - t[0]).cross(t[2] - t[0]).length() < 1e-4 { continue; }
            let own = flat_normal(t);
            match tag.normals {
                Some(normals) => for (&p, normal) in t.iter().zip(normals) {
                    let radial = out(p).normalize();
                    assert!(normal.dot(radial).abs() > 0.9999 && normal.dot(own) > 0.9, "corner {p}: {normal} against {radial}, flat {own}");
                    round += 1;
                },
                None => {
                    assert!(own.abs().max_element() > 0.999, "{t:?}: {own}");
                    flat += 1;
                }
            }
        }
        (round, flat)
    }

    /// A block's union with a ball, the block less the ball and what both share shade the ball's surface round, as Studio draws them
    /// (audit-unions, Studio Edit), at a corner cut inside a facet too; the block's faces keep their own normals. The result's mesh
    /// keeps the normals, and so does an operation on the result
    #[test]
    fn a_ball_in_a_result_keeps_its_round_normals() {
        let cube = block(Vec3::ZERO, Vec3::splat(4.0));
        let at = Vec3::new(1.5, 1.0, 1.5);
        let ball = Solid { shape: Solidity::Shape(Shape::Ball), frame: Affine3A::from_translation(at), size: Vec3::splat(5.0), tag: Tag::default() };
        for operation in [Operation::Union, Operation::Subtract, Operation::Intersect] {
            let bodies = operate_in_place(operation, &cube, std::slice::from_ref(&ball), false).unwrap();
            let (made, triangles) = &bodies[0];
            let (round, flat) = assert_round(triangles, |p| p - at);
            assert!(round > 100 && flat > 4, "{operation:?}: {round} {flat}");
            assert_eq!(&mesh_of(&mesh_bytes(triangles)).unwrap(), triangles);
            // (the result again, turned a quarter about Y and cut: its ball's middle turns with it)
            let frame = Affine3A::from_rotation_y(std::f32::consts::FRAC_PI_2);
            let again = Solid { shape: Solidity::Triangles { triangles: triangles.clone(), made: *made }, frame, size: *made, tag: Tag::default() };
            let cut = operate_in_place(Operation::Intersect, &block(Vec3::ZERO, Vec3::new(20.0, 2.5, 20.0)), &[again], false).unwrap();
            let (round, _) = assert_round(&cut[0].1, |p| p - frame.transform_point3(at));
            assert!(round > 20, "{operation:?} again: {round}");
        }
    }

    /// A cylinder in a result has the ring Studio draws a Cylinder part with: a square of 6 segments a side pushed onto the circle,
    /// so corners at the directions of (3, k), k from -3 to 3, and round normals where a block cuts between them
    #[test]
    fn a_cylinder_in_a_result_keeps_its_parts_ring_and_round_normals() {
        let cylinder = Solid { shape: Solidity::Shape(Shape::Cylinder), frame: Affine3A::IDENTITY, size: Vec3::new(2.0, 3.0, 3.0), tag: Tag::default() };
        let (_, _, whole) = operate(Operation::Union, &cylinder, &[]).unwrap();
        // (the corners' angles about the axis, in tenths of a degree, -180 as 180)
        let tenths = |degrees: f64| {
            let angle = (degrees * 10.0).round() as i32;
            if angle <= -1800 { angle + 3600 } else if angle > 1800 { angle - 3600 } else { angle }
        };
        let mut corners: Vec<i32> = whole.iter().flat_map(|(t, _)| t.iter()).map(|p| {
            assert!((p.y.hypot(p.z) - 1.5).abs() < 1e-4, "{p}");
            tenths((p.z as f64).atan2(p.y as f64).to_degrees())
        }).collect();
        corners.sort_unstable();
        corners.dedup();
        let mut ring: Vec<i32> = (0..4).flat_map(|quarter| (-3..3).map(move |k| (f64::from(k) / 3.0).atan().to_degrees() + f64::from(quarter) * 90.0)).map(tenths).collect();
        ring.sort_unstable();
        assert_eq!(corners, ring);
        let cutter = block(Vec3::new(0.5, 0.7, 0.6), Vec3::splat(1.5));
        for operation in [Operation::Union, Operation::Subtract, Operation::Intersect] {
            let bodies = operate_in_place(operation, &cylinder, std::slice::from_ref(&cutter), false).unwrap();
            let (round, flat) = assert_round(&bodies[0].1, |p| Vec3::new(0.0, p.y, p.z));
            assert!(round > 10 && flat > 4, "{operation:?}: {round} {flat}");
        }
    }

    #[test]
    fn solid_modelling_makes_closed_surfaces_of_the_right_volume() {
        let main = block(Vec3::ZERO, Vec3::splat(4.0));
        let other = block(Vec3::new(2.0, 0.0, 0.0), Vec3::splat(4.0));
        let (frame, size, union) = operate(Operation::Union, &main, std::slice::from_ref(&other)).unwrap();
        assert_eq!((frame::translation(&frame), size), (Vec3::new(1.0, 0.0, 0.0), Vec3::new(6.0, 4.0, 4.0)));
        assert!((volume(&union) - 96.0).abs() < 1e-3 && closed(&union), "{}", volume(&union));
        let (_, size, intersection) = operate(Operation::Intersect, &main, std::slice::from_ref(&other)).unwrap();
        assert_eq!(size, Vec3::new(2.0, 4.0, 4.0));
        assert!((volume(&intersection) - 32.0).abs() < 1e-3 && closed(&intersection));
        let (_, size, difference) = operate(Operation::Subtract, &main, std::slice::from_ref(&other)).unwrap();
        assert_eq!(size, Vec3::new(2.0, 4.0, 4.0));
        assert!((volume(&difference) - 32.0).abs() < 1e-3 && closed(&difference));
        // a plate less a plug through it: a closed ring with the plug's volume gone
        let plate = block(Vec3::ZERO, Vec3::new(12.0, 2.0, 12.0));
        let plug = block(Vec3::ZERO, Vec3::splat(4.0));
        let (_, size, ring) = operate(Operation::Subtract, &plate, std::slice::from_ref(&plug)).unwrap();
        assert_eq!(size, Vec3::new(12.0, 2.0, 12.0));
        assert!((volume(&ring) - (288.0 - 32.0)).abs() < 1e-3 && closed(&ring), "{}", volume(&ring));
        // nothing left: no result
        assert!(operate(Operation::Subtract, &main, &[block(Vec3::ZERO, Vec3::splat(8.0))]).is_none());
        // a ball and a cylinder: their facets' volume, close to the round solid's
        let ball = Solid { shape: Solidity::Shape(Shape::Ball), frame: Affine3A::IDENTITY, size: Vec3::splat(2.0), tag: Tag::default() };
        let (_, _, round) = operate(Operation::Union, &ball, &[]).unwrap();
        assert!((volume(&round) - 4.0 / 3.0 * std::f64::consts::PI).abs() < 0.3 && closed(&round), "{}", volume(&round));
        let cylinder = Solid { shape: Solidity::Shape(Shape::Cylinder), frame: Affine3A::IDENTITY, size: Vec3::new(4.0, 2.0, 2.0), tag: Tag::default() };
        let (_, size, cut) = operate(Operation::Intersect, &cylinder, &[block(Vec3::new(1.5, 0.0, 0.0), Vec3::new(1.0, 4.0, 4.0))]).unwrap();
        assert!((size - Vec3::new(1.0, 2.0, 2.0)).length() < 1e-4 && closed(&cut), "{size}");
    }

    /// GeometryService's results: one for each body unless SplitApart is false, in the main part's frame; every piece keeps its
    /// part's colour and face; the mesh's bytes read back as written
    #[test]
    fn solid_modelling_splits_bodies_and_keeps_each_parts_colour() {
        let red = Tag { color: [255, 0, 0], ..Tag::default() };
        let blue = Tag { color: [0, 0, 255], ..Tag::default() };
        let main = Solid { tag: red, ..block(Vec3::new(10.0, 0.0, 0.0), Vec3::splat(2.0)) };
        let apart = Solid { tag: blue, ..block(Vec3::new(20.0, 0.0, 0.0), Vec3::splat(2.0)) };
        let bodies = operate_in_place(Operation::Union, &main, std::slice::from_ref(&apart), true).unwrap();
        assert_eq!(bodies.iter().map(|(size, _)| *size).collect::<Vec<_>>(), vec![Vec3::splat(2.0); 2]);
        let one = operate_in_place(Operation::Union, &main, std::slice::from_ref(&apart), false).unwrap();
        assert_eq!((one.len(), one[0].0), (1, Vec3::new(12.0, 2.0, 2.0)));
        // (about the main part's origin: the far box spans x 9 to 11 from it)
        let far = bodies.iter().flat_map(|(_, t)| t.iter()).filter(|(_, tag)| tag.color == blue.color).flat_map(|(t, _)| t.iter()).map(|p| p.x).fold(f32::MIN, f32::max);
        assert_eq!(far, 11.0);
        let touching = Solid { tag: blue, ..block(Vec3::new(11.0, 0.0, 0.0), Vec3::splat(2.0)) };
        let (_, _, union) = operate(Operation::Union, &main, std::slice::from_ref(&touching)).unwrap();
        assert!(union.iter().any(|(_, tag)| tag.color == red.color) && union.iter().any(|(_, tag)| tag.color == blue.color) && closed(&union));
        // a block's faces: the top's pieces are its Top (NormalId 1, so 2)
        assert!(union.iter().filter(|(t, _)| t.iter().all(|p| p.y == 1.0)).all(|(_, tag)| tag.face == 2));
        let read = mesh_of(&mesh_bytes(&union)).unwrap();
        assert_eq!(read, union);
        assert_eq!(&mesh_bytes(&union)[..8], b"RENGMESH");
    }

    /// A 4-stud mesh cube whose every face spans UVs 0.25 to 0.75 (the face's top-left corner at (0.25, 0.25)), as a MeshPart's
    /// mesh comes to an operation: each triangle with its corners' UVs
    fn uv_cube() -> Solid {
        let mut triangles = Vec::new();
        for (n, r, u) in [(Vec3::Z, Vec3::X, Vec3::Y), (-Vec3::Z, -Vec3::X, Vec3::Y), (Vec3::X, -Vec3::Z, Vec3::Y), (-Vec3::X, Vec3::Z, Vec3::Y), (Vec3::Y, Vec3::X, -Vec3::Z), (-Vec3::Y, Vec3::X, Vec3::Z)] {
            let c = n * 2.0;
            let (tl, tr, br, bl) = (c + (u - r) * 2.0, c + (u + r) * 2.0, c + (r - u) * 2.0, c - (r + u) * 2.0);
            let tag = |uv| Tag { color: [255; 3], uv: Some(uv), ..Tag::default() };
            triangles.push(([bl, br, tr], tag([[0.25, 0.75], [0.75, 0.75], [0.75, 0.25]])));
            triangles.push(([bl, tr, tl], tag([[0.25, 0.75], [0.75, 0.25], [0.25, 0.25]])));
        }
        Solid { shape: Solidity::Triangles { triangles, made: Vec3::splat(4.0) }, frame: Affine3A::IDENTITY, size: Vec3::splat(4.0), tag: Tag { color: [255; 3], ..Tag::default() } }
    }

    /// G:parts/solid-modeling: "MeshParts are not boxmapped. The UVs of the main part's mesh are used. Since Roblox does not currently
    /// have multi-material support, the UVs of faces originating from the other parts are given UVs of (0, 0)." The mesh cube minus
    /// its upper front quarter: the step's lower top and riser (the block's) take (0, 0); the cube's own top, cut to its back half,
    /// keeps its UVs where it is (u along x, v along z); its front face, cut to its lower three quarters, keeps them too. A result's
    /// mesh keeps them (version 2) and reads back the same.
    #[test]
    fn a_mesh_results_faces_keep_the_main_meshs_uvs_and_the_others_take_the_origin() {
        let cutter = block(Vec3::new(0.0, 2.0, 1.5), Vec3::new(6.0, 2.0, 3.0));
        let bodies = operate_in_place(Operation::Subtract, &uv_cube(), std::slice::from_ref(&cutter), true).unwrap();
        let [(_, triangles)] = &bodies[..] else { panic!("one body: {}", bodies.len()) };
        let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4;
        let at = |v: f32, w: f32| (v - w).abs() < 1e-4;
        let on = |test: &dyn Fn(Vec3) -> bool| -> Vec<&([Vec3; 3], Tag)> { triangles.iter().filter(|(t, _)| t.iter().all(|&p| test(p))).collect() };
        let step = [on(&|p| at(p.y, 1.0) && p.z > -1e-4), on(&|p| at(p.z, 0.0) && p.y > 1.0 - 1e-4)].concat();
        assert!(step.len() >= 4 && step.iter().all(|(_, tag)| tag.uv.is_some_and(|uv| uv.iter().all(|&c| near(c, [0.0, 0.0])))), "{step:?}");
        let top = on(&|p| at(p.y, 2.0));
        assert!(!top.is_empty());
        for (t, tag) in &top {
            for (p, uv) in t.iter().zip(tag.uv.unwrap()) {
                assert!(near(uv, [0.25 + (p.x + 2.0) / 8.0, 0.25 + (p.z + 2.0) / 8.0]), "top {p}: {uv:?}");
                assert!(p.z < 1e-4, "the top's front half is gone: {p}");
            }
        }
        let front = on(&|p| at(p.z, 2.0));
        assert!(!front.is_empty());
        for (t, tag) in &front {
            for (p, uv) in t.iter().zip(tag.uv.unwrap()) {
                assert!(near(uv, [0.25 + (p.x + 2.0) / 8.0, 0.25 + (2.0 - p.y) / 8.0]), "front {p}: {uv:?}");
            }
        }
        let bytes = mesh_bytes(triangles);
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 2);
        assert_eq!(&mesh_of(&bytes).unwrap(), triangles);
        // (a part without UVs of its own as the main part: no UVs, version 1)
        let plain = operate_in_place(Operation::Subtract, &block(Vec3::ZERO, Vec3::splat(4.0)), std::slice::from_ref(&cutter), true).unwrap();
        assert!(plain[0].1.iter().all(|(_, tag)| tag.uv.is_none()));
        assert_eq!(u32::from_le_bytes(mesh_bytes(&plain[0].1)[8..12].try_into().unwrap()), 1);
    }
}
