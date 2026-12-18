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
//! "the (0, 0, 0) of a returned part is not necessarily at the center of its body"); a MeshPart or Terrain among the parts
//! raises an error; a ball is a sphere of 16 by 8 facets and a cylinder a prism of 24 sides; a result over 20,000 triangles is
//! not simplified (the reference simplifies it to 20,000).
//!
//! The solid is computed with binary space partitioning trees (Thibault and Naylor, "Set operations on polyhedra using binary
//! space partitioning trees", SIGGRAPH 1987): each operand's boundary polygons build a tree, each tree clips away the other's
//! polygons on the wrong side of it, and what is left, inverted where the operation needs it, is the result's boundary. The
//! boundary is then welded (shared corners, and a corner lying on another polygon's edge splits that edge) and triangulated, so
//! the triangles form a closed surface that meshes_collision can take apart into convex pieces.

use std::rc::Rc;

use glam::{Affine3A, DMat3, DVec3, Vec3};
use mlua::prelude::*;
use rustc_hash::FxHashMap;

use crate::{
    Engine, InstanceId, ScriptError,
    instance as core,
    lua::{Args, Flow, Ret, convert},
    services::{Behaviors, method},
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

#[derive(Clone, Debug)]
struct Polygon {
    points: Vec<DVec3>,
    plane: Plane,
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
        Some(Self { plane: Plane { normal, w: normal.dot(centre) }, points })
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
            if f.len() >= 3 { front.push(Polygon { points: f, plane: polygon.plane }); }
            if b.len() >= 3 { back.push(Polygon { points: b, plane: polygon.plane }); }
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

fn polygons_of(points: &[DVec3], faces: &[&[usize]], to_world: impl Fn(DVec3) -> DVec3) -> Vec<Polygon> {
    faces.iter().filter_map(|face| Polygon::new(face.iter().map(|&i| to_world(points[i])).collect())).collect()
}

/// The boundary of `shape` (half size `half`) through `to_world`, each face counter-clockwise seen from outside
fn shape_polygons(shape: Shape, half: DVec3, to_world: impl Fn(DVec3) -> DVec3) -> Vec<Polygon> {
    let (x, y, z) = (half.x, half.y, half.z);
    match shape {
        Shape::Block => {
            let p: Vec<DVec3> = (0..8).map(|i| DVec3::new(if i & 1 == 0 { -x } else { x }, if i & 2 == 0 { -y } else { y }, if i & 4 == 0 { -z } else { z })).collect();
            polygons_of(&p, &[&[0, 4, 6, 2], &[1, 3, 7, 5], &[0, 1, 5, 4], &[2, 6, 7, 3], &[0, 2, 3, 1], &[4, 5, 7, 6]], to_world)
        }
        // (the box without its top front edge: world/parts.rs's wedge)
        Shape::Wedge => {
            let p = [DVec3::new(-x, -y, -z), DVec3::new(x, -y, -z), DVec3::new(x, -y, z), DVec3::new(-x, -y, z), DVec3::new(-x, y, z), DVec3::new(x, y, z)];
            polygons_of(&p, &[&[0, 1, 2, 3][..], &[3, 2, 5, 4][..], &[0, 4, 5, 1][..], &[0, 3, 4][..], &[1, 5, 2][..]], to_world)
        }
        // (the bottom face and the top corner at +X, -Z: world/parts.rs's corner wedge)
        Shape::CornerWedge => {
            let p = [DVec3::new(-x, -y, -z), DVec3::new(x, -y, -z), DVec3::new(x, -y, z), DVec3::new(-x, -y, z), DVec3::new(x, y, -z)];
            polygons_of(&p, &[&[0, 1, 2, 3][..], &[0, 4, 1][..], &[1, 4, 2][..], &[2, 4, 3][..], &[3, 4, 0][..]], to_world)
        }
        Shape::Ball => {
            let r = half.min_element();
            let (around, down) = (16usize, 8usize);
            let at = |i: usize, j: usize| {
                let (theta, phi) = (std::f64::consts::TAU * i as f64 / around as f64, std::f64::consts::PI * j as f64 / down as f64);
                to_world(DVec3::new(r * phi.sin() * theta.cos(), r * phi.cos(), r * phi.sin() * theta.sin()))
            };
            let mut polygons = Vec::new();
            for j in 0..down {
                for i in 0..around {
                    let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                    let points = if j == 0 { vec![a, c, d] } else if j + 1 == down { vec![a, b, d] } else { vec![a, b, c, d] };
                    polygons.extend(Polygon::new(points).map(|mut polygon| {
                        // (wound outward whatever the angles' order: the normal agrees with the direction from the centre)
                        if polygon.plane.normal.dot(polygon.points[0] - to_world(DVec3::ZERO)) < 0.0 { polygon.flip(); }
                        polygon
                    }));
                }
            }
            polygons
        }
        Shape::Cylinder => {
            let r = y.min(z);
            let sides = 24usize;
            let ring = |side: f64| -> Vec<DVec3> {
                (0..sides).map(|i| {
                    let theta = std::f64::consts::TAU * i as f64 / sides as f64;
                    DVec3::new(side, r * theta.cos(), r * theta.sin())
                }).collect()
            };
            let (left, right) = (ring(-x), ring(x));
            let mut polygons = Vec::new();
            for i in 0..sides {
                let j = (i + 1) % sides;
                polygons.extend(Polygon::new(vec![to_world(left[i]), to_world(left[j]), to_world(right[j]), to_world(right[i])]));
            }
            polygons.extend(Polygon::new(right.iter().map(|&p| to_world(p)).collect()));
            polygons.extend(Polygon::new(left.iter().rev().map(|&p| to_world(p)).collect()));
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
fn triangles(polygons: &[Polygon]) -> Vec<[DVec3; 3]> {
    let key = |p: DVec3| ((p.x / WELD).round() as i64, (p.y / WELD).round() as i64, (p.z / WELD).round() as i64);
    let mut corners: Vec<DVec3> = Vec::new();
    let mut index: FxHashMap<(i64, i64, i64), usize> = FxHashMap::default();
    let mut loops: Vec<Vec<usize>> = Vec::with_capacity(polygons.len());
    for polygon in polygons {
        let mut ring: Vec<usize> = Vec::with_capacity(polygon.points.len());
        for &p in &polygon.points {
            let at = *index.entry(key(p)).or_insert_with(|| { corners.push(p); corners.len() - 1 });
            if ring.last() != Some(&at) && ring.first() != Some(&at) { ring.push(at); }
        }
        if ring.len() >= 3 { loops.push(ring); }
    }
    // (a corner of one polygon on the edge of another: the edge passes through it; the corners by x, so an edge looks only at those
    // within its own span of x)
    let mut by_x: Vec<usize> = (0..corners.len()).collect();
    by_x.sort_by(|&i, &j| corners[i].x.total_cmp(&corners[j].x));
    let xs: Vec<f64> = by_x.iter().map(|&i| corners[i].x).collect();
    let mut out = Vec::new();
    for ring in &loops {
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
        out.extend(fan(&full, &corners));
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
}

/// A part's solid: one of the shapes, or an earlier result's triangles in its own frame at the size they were made
pub(crate) enum Solidity {
    Shape(Shape),
    Triangles { triangles: Vec<[Vec3; 3]>, made: Vec3 },
}

fn solid_polygons(solid: &Solid, into: &DMat3, origin: DVec3) -> Vec<Polygon> {
    let frame = solid.frame;
    let rotation = DMat3::from_cols(frame.matrix3.x_axis.as_dvec3(), frame.matrix3.y_axis.as_dvec3(), frame.matrix3.z_axis.as_dvec3());
    let at = DVec3::from(Vec3::from(frame.translation));
    // (in the calling part's frame: its rotation's transpose about its position)
    let local = |p: DVec3| *into * (rotation * p + at - origin);
    match &solid.shape {
        Solidity::Shape(shape) => shape_polygons(*shape, solid.size.as_dvec3() * 0.5, local),
        Solidity::Triangles { triangles, made } => {
            let made = made.as_dvec3();
            let scale = DVec3::select(made.cmpeq(DVec3::ZERO), DVec3::ONE, solid.size.as_dvec3() / made);
            triangles.iter().filter_map(|t| Polygon::new(t.iter().map(|p| local(p.as_dvec3() * scale)).collect())).collect()
        }
    }
}

/// The result of `operation` on `main` and `others`, in `main`'s rotation: its frame, its size and its triangles about its
/// centre; none when it is empty
pub(crate) fn operate(operation: Operation, main: &Solid, others: &[Solid]) -> Option<(Affine3A, Vec3, Vec<[Vec3; 3]>)> {
    let m = main.frame.matrix3;
    let rotation = DMat3::from_cols(m.x_axis.as_dvec3(), m.y_axis.as_dvec3(), m.z_axis.as_dvec3());
    let into = rotation.transpose();
    let origin = DVec3::from(Vec3::from(main.frame.translation));
    let mut polygons = solid_polygons(main, &into, origin);
    for other in others {
        let next = solid_polygons(other, &into, origin);
        polygons = match operation {
            // (a union with nothing is the part; an intersection with nothing, or a subtraction of nothing, as the trees make it)
            Operation::Union if next.is_empty() => polygons,
            _ => combine(operation, polygons, next),
        };
        if polygons.is_empty() { return None; }
    }
    let triangles = triangles(&polygons);
    if triangles.is_empty() { return None; }
    let (mut low, mut high) = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    for p in triangles.iter().flatten() {
        low = low.min(*p);
        high = high.max(*p);
    }
    let centre = (low + high) * 0.5;
    let size = (high - low).as_vec3();
    if size.min_element() <= 0.0 { return None; }
    let frame = Affine3A::from_mat3_translation(m.into(), (origin + rotation * centre).as_vec3());
    let triangles = triangles.into_iter().map(|t| t.map(|p| (p - centre).as_vec3())).collect();
    Some((frame, size, triangles))
}

/// How many results have been made, in every engine of the process: each one's geometry key
static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn err(message: impl Into<String>) -> Flow {
    Flow::Error(ScriptError::plain(message))
}

/// The properties the reference names, the calling part's going to the result
const CARRIED: &[&str] = &["Color", "Material", "MaterialVariant", "Reflectance", "Transparency", "CanCollide", "Anchored", "CustomPhysicalProperties"];

fn run(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, args: &Args, operation: Operation) -> Ret {
    // (a Studio 0.751 play test's client refuses all three with these words; its server runs them: recordings of
    // studio_base_part_edges, 2026-12-18)
    if engine.options.run_context == crate::RunContext::Client {
        return Err(err("CSG API can only be called from the Server."));
    }
    let reflection = &engine.reflection;
    let name = |text: &str| reflection.name_id(text);
    let (Some(cframe), Some(size), Some(shape_name), Some(collision), Some(render), Some(triangle_count)) =
        (name("CFrame"), name("Size"), name("Shape"), name("CollisionFidelity"), name("RenderFidelity"), name("TriangleCount")) else {
        return Err(err("solid modelling is not available"));
    };
    let class_of = |state: &crate::State, part: InstanceId| reflection.class(state.dom.at(part).class).name.to_string();
    let mesh_id = name("MeshId");
    let solid_of = |state: &crate::State, part: InstanceId| -> Result<Solid, Flow> {
        let class = class_of(state, part);
        let placed = frame::affine_of(state.dom.raw_get(part, cframe));
        let size = state.dom.raw_get(part, size).and_then(frame::vector_of).unwrap_or(Vec3::ONE);
        let shape = if class == "Terrain" || !reflection.is_a(state.dom.at(part).class, "BasePart") {
            return Err(err(format!("{class} is not supported: only parts can be in a solid modelling operation")));
        } else if let Some((triangles, made)) = crate::meshes_collision::created_shape(state, part) {
            Solidity::Triangles { triangles, made }
        } else {
            // (a MeshPart whose mesh the engine holds no triangles of is its box, and says so; one with no mesh is its box)
            if reflection.is_a(state.dom.at(part).class, "MeshPart") && matches!(mesh_id.and_then(|n| state.dom.raw_get(part, n)), Some(Value::String(uri)) if !uri.is_empty()) {
                engine.missing(lua, "MeshPart", "a mesh's geometry in solid modelling").map_err(Flow::Error)?;
            }
            Solidity::Shape(match class.as_str() {
                "WedgePart" => Shape::Wedge,
                "CornerWedgePart" => Shape::CornerWedge,
                "Part" => match state.dom.raw_get(part, shape_name).and_then(Value::as_enum).map(|item| reflection.enum_item_info(item).name.to_string()).as_deref() {
                    Some("Ball") => Shape::Ball,
                    Some("Cylinder") => Shape::Cylinder,
                    Some("Wedge") => Shape::Wedge,
                    Some("CornerWedge") => Shape::CornerWedge,
                    _ => Shape::Block,
                },
                _ => Shape::Block,
            })
        };
        Ok(Solid { shape, frame: placed, size })
    };
    let others: Vec<InstanceId> = match args.get(1) {
        LuaValue::Table(table) => table.clone().sequence_values::<LuaValue>().filter_map(|value| value.ok().and_then(|value| crate::lua::raw::instance_id(&value))).collect(),
        _ => Vec::new(),
    };
    let fidelity = |index: usize, enum_name: &str, default: &str| match convert::from_lua(args.get(index)) {
        Value::EnumItem(item) => Some(item),
        _ => reflection.enum_item(enum_name, default),
    };
    let (collision_item, render_item) = (fidelity(2, "CollisionFidelity", "Default"), fidelity(3, "RenderFidelity", "Automatic"));
    let (main, rest) = {
        let state = engine.state.borrow();
        let main = solid_of(&state, id)?;
        let rest = others.iter().filter(|&&other| other != id).map(|&other| solid_of(&state, other)).collect::<Result<Vec<_>, _>>()?;
        (main, rest)
    };
    // (a MeshPart among the parts makes the result a MeshPart: a Studio 0.751 server's UnionAsync of a Part and a new MeshPart
    // answers one, studio_base_part_edges; GeometryService's page: "If the input contained any MeshParts, then the results will
    // always be MeshParts")
    let meshed = {
        let state = engine.state.borrow();
        std::iter::once(id).chain(others.iter().copied()).any(|part| reflection.is_a(state.dom.at(part).class, "MeshPart"))
    };
    let Some((frame_of, size_of, triangles)) = operate(operation, &main, &rest) else {
        // (a subtraction that leaves nothing answers nil, no error: a Studio 0.751 server, studio_base_part_edges; the page's
        // "it will fail")
        engine.state.borrow_mut().sched.schedule_task(crate::scheduler::TimerKind::Delay, 0.0, lua.current_thread(), vec![Value::Nil]);
        return Err(Flow::Yield);
    };
    let (class, label) = match operation {
        _ if meshed => ("MeshPart", "MeshPart"),
        // (an intersection keeps its class's name, Intersection, as a Studio 0.751 server's does: docs_base_part_csg's recording; the
        // page says Intersect)
        Operation::Intersect => ("IntersectOperation", "Intersection"),
        _ => ("UnionOperation", "Union"),
    };
    let class = engine.class_id(class).ok_or_else(|| err("solid modelling is not available"))?;
    if engine.state.borrow().mesh_collision.is_none() {
        // (an engine without physics keeps no mesh geometry until a result needs it: rays meet the result's shape)
        crate::meshes_collision::install(engine);
    }
    let result = {
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        let result = core::create(&mut state, reflection, class);
        for property in CARRIED {
            if let Some(property) = name(property) && let Some(value) = state.dom.raw_get(id, property).cloned() {
                core::raw_set(&mut state, reflection, &hooks, result, property, value);
            }
        }
        if let Some(name_id) = name("Name") {
            core::raw_set(&mut state, reflection, &hooks, result, name_id, Value::String(Str::from(label)));
        }
        core::raw_set(&mut state, reflection, &hooks, result, size, frame::vector_value(size_of));
        core::raw_set(&mut state, reflection, &hooks, result, cframe, frame::cframe_value(&frame_of));
        for (property, item) in [(collision, collision_item), (render, render_item)] {
            if let Some(item) = item { core::raw_set(&mut state, reflection, &hooks, result, property, Value::EnumItem(item)); }
        }
        if meshed {
            // (a MeshPart's geometry scales from its InitialSize, the size it was made at)
            if let Some(initial) = name("InitialSize") { core::raw_set(&mut state, reflection, &hooks, result, initial, frame::vector_value(size_of)); }
        } else {
            core::raw_set(&mut state, reflection, &hooks, result, triangle_count, Value::Number(triangles.len() as f64));
        }
        // (each result's own key: a clone shares its geometry, another result never does)
        let key = format!("solid {}", MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        crate::meshes_collision::created_triangles(engine, &state, result, &key, &triangles, collision);
        result
    };
    // (the reference's methods yield: the result comes back on the next resumption)
    engine.state.borrow_mut().sched.schedule_task(crate::scheduler::TimerKind::Delay, 0.0, lua.current_thread(), vec![Value::Instance(result)]);
    Err(Flow::Yield)
}

pub(crate) fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let reflection = engine.reflection.clone();
    let Some(base_part) = reflection.class_id("BasePart") else { return };
    for (method_name, operation) in [("UnionAsync", Operation::Union), ("SubtractAsync", Operation::Subtract), ("IntersectAsync", Operation::Intersect)] {
        if let Some(name) = reflection.name_id(method_name) {
            behaviors.add_method(base_part, name, method(move |lua, engine, id, args| run(lua, engine, id, args, operation)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(at: Vec3, size: Vec3) -> Solid {
        Solid { shape: Solidity::Shape(Shape::Block), frame: Affine3A::from_translation(at), size }
    }

    fn volume(triangles: &[[Vec3; 3]]) -> f64 {
        triangles.iter().map(|[a, b, c]| a.as_dvec3().dot(b.as_dvec3().cross(c.as_dvec3())) / 6.0).sum()
    }

    /// Every edge of a closed surface is used twice, once each way
    fn closed(triangles: &[[Vec3; 3]]) -> bool {
        let mut edges: FxHashMap<([u32; 3], [u32; 3]), i32> = FxHashMap::default();
        for t in triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (ka, kb) = (a.to_array().map(f32::to_bits), b.to_array().map(f32::to_bits));
                *edges.entry((ka, kb)).or_default() += 1;
                *edges.entry((kb, ka)).or_default() -= 1;
            }
        }
        edges.values().all(|&n| n == 0)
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
        let ball = Solid { shape: Solidity::Shape(Shape::Ball), frame: Affine3A::IDENTITY, size: Vec3::splat(2.0) };
        let (_, _, round) = operate(Operation::Union, &ball, &[]).unwrap();
        assert!((volume(&round) - 4.0 / 3.0 * std::f64::consts::PI).abs() < 0.3 && closed(&round), "{}", volume(&round));
        let cylinder = Solid { shape: Solidity::Shape(Shape::Cylinder), frame: Affine3A::IDENTITY, size: Vec3::new(4.0, 2.0, 2.0) };
        let (_, size, cut) = operate(Operation::Intersect, &cylinder, &[block(Vec3::new(1.5, 0.0, 0.0), Vec3::new(1.0, 4.0, 4.0))]).unwrap();
        assert!((size - Vec3::new(1.0, 2.0, 2.0)).length() < 1e-4 && closed(&cut), "{size}");
    }
}
