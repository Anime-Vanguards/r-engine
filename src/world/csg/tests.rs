#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInAnim as _;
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

/// The boundary a part whose CFrame mirrors it leaves is the one it leaves unmirrored: every shape and a mesh, as the main part or as
/// another. Rays meet a subtraction in which one of the two is mirrored as the whole main part (tools/parity/probes/
/// csg_part_shapes.luau)
#[test]
fn a_mirrored_operand_leaves_the_boundary_it_leaves_unmirrored() {
    let mirror = |solid: &Solid| {
        let mut turned = solid.clone();
        turned.frame.matrix3.x_axis = -turned.frame.matrix3.x_axis;
        turned
    };
    let whole = block(Vec3::ZERO, Vec3::splat(4.0));
    let part = |shape| Solid { shape, frame: Affine3A::from_translation(Vec3::new(2.0, 0.5, 0.25)), size: Vec3::splat(3.0), tag: Tag::default() };
    let three = block(Vec3::ZERO, Vec3::splat(3.0));
    let (made, (triangles, _)) = operate_in_place(Operation::Union, &three, std::slice::from_ref(&three), false).unwrap().remove(0);
    // (each the same on both sides of its middle along X)
    let mut others = [Shape::Block, Shape::Ball, Shape::Cylinder, Shape::Wedge].map(|shape| part(Solidity::Shape(shape))).to_vec();
    others.push(part(Solidity::Triangles { triangles, made }));
    let total = |operation, main: &Solid, with: &Solid| {
        operate_in_place(operation, main, std::slice::from_ref(with), false).unwrap().iter().map(|(_, (triangles, _))| volume(triangles)).sum::<f64>()
    };
    for (index, other) in others.iter().enumerate() {
        for operation in [Operation::Union, Operation::Subtract, Operation::Intersect] {
            for (main, with) in [(&whole, other), (other, &whole)] {
                let wanted = total(operation, main, with);
                assert!(wanted > 1.0, "{operation:?} {index}: {wanted}");
                for (case, one) in [("operand", total(operation, main, &mirror(with))), ("main part", total(operation, &mirror(main), with))] {
                    assert!((one - wanted).abs() < 1e-2, "{operation:?} {index} with a mirrored {case}: {one}, not {wanted}");
                }
            }
        }
    }
    // what rays meet: a mirrored part takes nothing away, a plain one beside it does, and both mirrored are as neither
    let corner = block(Vec3::new(-2.0, 2.0, 0.0), Vec3::splat(2.0));
    let solid = |main: &Solid, with: &[Solid]| {
        let (_, size, (triangles, solid)) = operate(Operation::Subtract, main, with).unwrap();
        (size, solid.as_ref().map(|solid| volume(solid)), volume(&triangles))
    };
    for other in &others {
        let (size, met, drawn) = solid(&whole, &[mirror(other)]);
        assert_eq!(size, Vec3::splat(4.0));
        assert!((met.unwrap() - 64.0).abs() < 1e-3 && drawn < 63.0, "{met:?} {drawn}");
        let (_, met, _) = solid(&whole, &[corner.clone(), mirror(other)]);
        assert!((met.unwrap() - 62.0).abs() < 1e-3, "{met:?}");
        let (size, met, _) = solid(&mirror(other), std::slice::from_ref(&whole));
        let alone = total(Operation::Union, other, other);
        assert!((size - Vec3::splat(3.0)).abs().max_element() < 1e-4 && (met.unwrap() - alone).abs() < 1e-2, "{size} {met:?}, not {alone}");
        assert_eq!(solid(&mirror(&whole), &[mirror(other)]).1, None);
    }
    // (a corner wedge is a third of its box)
    let own = total(Operation::Intersect, &block(Vec3::ZERO, Vec3::splat(40.0)), &mirror(&part(Solidity::Shape(Shape::CornerWedge))));
    assert!((own - 9.0).abs() < 1e-3, "a mirrored corner wedge's volume: {own}");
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
        let (made, (triangles, _)) = &bodies[0];
        let (round, flat) = assert_round(triangles, |p| p - at);
        assert!(round > 100 && flat > 4, "{operation:?}: {round} {flat}");
        assert_eq!(&mesh_of(&mesh_bytes(triangles)).unwrap(), triangles);
        // (the result again, turned a quarter about Y and cut: its ball's middle turns with it)
        let frame = Affine3A::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let again = Solid { shape: Solidity::Triangles { triangles: triangles.clone(), made: *made }, frame, size: *made, tag: Tag::default() };
        let cut = operate_in_place(Operation::Intersect, &block(Vec3::ZERO, Vec3::new(20.0, 2.5, 20.0)), &[again], false).unwrap();
        let (round, _) = assert_round(&cut[0].1.0, |p| p - frame.transform_point3(at));
        assert!(round > 20, "{operation:?} again: {round}");
    }
}

/// A cylinder in a result has the ring Studio draws a Cylinder part with: a square of 6 segments a side pushed onto the circle,
/// so corners at the directions of (3, k), k from -3 to 3, and round normals where a block cuts between them
#[test]
fn a_cylinder_in_a_result_keeps_its_parts_ring_and_round_normals() {
    let cylinder = Solid { shape: Solidity::Shape(Shape::Cylinder), frame: Affine3A::IDENTITY, size: Vec3::new(2.0, 3.0, 3.0), tag: Tag::default() };
    let (_, _, (whole, _)) = operate(Operation::Union, &cylinder, &[]).unwrap();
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
        let (round, flat) = assert_round(&bodies[0].1.0, |p| Vec3::new(0.0, p.y, p.z));
        assert!(round > 10 && flat > 4, "{operation:?}: {round} {flat}");
    }
}

#[test]
fn solid_modelling_makes_closed_surfaces_of_the_right_volume() {
    let main = block(Vec3::ZERO, Vec3::splat(4.0));
    let other = block(Vec3::new(2.0, 0.0, 0.0), Vec3::splat(4.0));
    let (frame, size, (union, _)) = operate(Operation::Union, &main, std::slice::from_ref(&other)).unwrap();
    assert_eq!((frame::translation(&frame), size), (Vec3::new(1.0, 0.0, 0.0), Vec3::new(6.0, 4.0, 4.0)));
    assert!((volume(&union) - 96.0).abs() < 1e-3 && closed(&union), "{}", volume(&union));
    let (_, size, (intersection, _)) = operate(Operation::Intersect, &main, std::slice::from_ref(&other)).unwrap();
    assert_eq!(size, Vec3::new(2.0, 4.0, 4.0));
    assert!((volume(&intersection) - 32.0).abs() < 1e-3 && closed(&intersection));
    let (_, size, (difference, _)) = operate(Operation::Subtract, &main, std::slice::from_ref(&other)).unwrap();
    assert_eq!(size, Vec3::new(2.0, 4.0, 4.0));
    assert!((volume(&difference) - 32.0).abs() < 1e-3 && closed(&difference));
    // a plate less a plug through it: a closed ring with the plug's volume gone
    let plate = block(Vec3::ZERO, Vec3::new(12.0, 2.0, 12.0));
    let plug = block(Vec3::ZERO, Vec3::splat(4.0));
    let (_, size, (ring, _)) = operate(Operation::Subtract, &plate, std::slice::from_ref(&plug)).unwrap();
    assert_eq!(size, Vec3::new(12.0, 2.0, 12.0));
    assert!((volume(&ring) - (288.0 - 32.0)).abs() < 1e-3 && closed(&ring), "{}", volume(&ring));
    // nothing left: no result
    assert!(operate(Operation::Subtract, &main, &[block(Vec3::ZERO, Vec3::splat(8.0))]).is_none());
    // a ball and a cylinder: their facets' volume, close to the round solid's
    let ball = Solid { shape: Solidity::Shape(Shape::Ball), frame: Affine3A::IDENTITY, size: Vec3::splat(2.0), tag: Tag::default() };
    let (_, _, (round, _)) = operate(Operation::Union, &ball, &[]).unwrap();
    assert!((volume(&round) - 4.0 / 3.0 * std::f64::consts::PI).abs() < 0.3 && closed(&round), "{}", volume(&round));
    let cylinder = Solid { shape: Solidity::Shape(Shape::Cylinder), frame: Affine3A::IDENTITY, size: Vec3::new(4.0, 2.0, 2.0), tag: Tag::default() };
    let (_, size, (cut, _)) = operate(Operation::Intersect, &cylinder, &[block(Vec3::new(1.5, 0.0, 0.0), Vec3::new(1.0, 4.0, 4.0))]).unwrap();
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
    let far = bodies.iter().flat_map(|(_, (t, _))| t.iter()).filter(|(_, tag)| tag.color == blue.color).flat_map(|(t, _)| t.iter()).map(|p| p.x).fold(f32::MIN, f32::max);
    assert_eq!(far, 11.0);
    let touching = Solid { tag: blue, ..block(Vec3::new(11.0, 0.0, 0.0), Vec3::splat(2.0)) };
    let (_, _, (union, _)) = operate(Operation::Union, &main, std::slice::from_ref(&touching)).unwrap();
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
    let [(_, (triangles, _))] = &bodies[..] else { panic!("one body: {}", bodies.len()) };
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
    assert!(plain[0].1.0.iter().all(|(_, tag)| tag.uv.is_none()));
    assert_eq!(u32::from_le_bytes(mesh_bytes(&plain[0].1.0)[8..12].try_into().unwrap()), 1);
}

/// Unions and intersections with a ball or a cylinder are closed and hold a convex piece for collision wherever the parts are: float32
/// positions put their cut faces' points a hair off each other
#[test]
fn a_round_part_leaves_a_closed_solid_anywhere() {
    for x in [0.0, 40.0, 199.9, 600.0, 1234.567] {
        for (y, z) in [(0.0, 0.0), (300.0, 0.0), (0.0, 0.1), (0.3, 0.1), (300.0, 0.1)] {
            let at = Vec3::new(x, y, z);
            for (shape, volumes) in [(Shape::Ball, [71.3214, 57.6484, 6.3516]), (Shape::Cylinder, [75.5960, 54.6585, 9.3415])] {
                let round = Solid { shape: Solidity::Shape(shape), frame: Affine3A::from_translation(at + Vec3::new(2.0, 1.0, 0.25)), size: Vec3::splat(3.0), tag: Tag::default() };
                for (operation, volume) in [Operation::Union, Operation::Subtract, Operation::Intersect].into_iter().zip(volumes) {
                    let (_, _, (triangles, _)) = operate(operation, &block(at, Vec3::splat(4.0)), std::slice::from_ref(&round)).unwrap();
                    assert!(closed(&triangles), "{operation:?} {shape:?} at {at}");
                    let made = crate::meshes_collision::created::Created::new(triangles.iter().map(|(t, _)| *t), crate::meshes_collision::created::Fidelity::Hull);
                    assert_eq!(made.pieces().map(|pieces| pieces.len()), Some(1), "{operation:?} {shape:?} at {at}");
                    // (its mass: a surface that isn't closed weighs as a sheet)
                    let whole = made.moments().unwrap().volume;
                    assert!((whole - volume).abs() < 1e-2, "{operation:?} {shape:?} at {at}: {whole}, not {volume}");
                }
            }
        }
    }
}
