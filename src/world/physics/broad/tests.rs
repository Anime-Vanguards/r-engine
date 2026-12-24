#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use super::*;

#[test]
fn humanoid_mesh_floor_bounds_follow_the_moving_welded_member() {
    use glam::{Mat3, Quat};
    use crate::{InstanceId, world::gravity::Body};
    use super::super::{body::{MeshFloor, Pieces}, collide::Shape, contact::Material};

    let id = |index| InstanceId { index, generation: 1 };
    let (world, root, sheet) = (id(0), id(1), id(2));
    let offset = Pose { pos: Vec3::X * 3.0, rot: Mat3::IDENTITY };
    let half = Vec3::splat(0.5);
    let mut pieces = Pieces::default();
    pieces.poses.extend([Pose::IDENTITY, offset]);
    pieces.ranges.extend([0..0, 0..1]);
    pieces.colliders.push(Collider {
        part: sheet, serial: sheet.index, entered: 0, body: 0, part_index: 1, collidable: true, can_touch: true, interested: false,
        deferred_mesh: false,
        shape: Shape::Box { half }, local: Pose::IDENTITY,
        pose: offset, from_body: offset, centre: Vec3::ZERO, half, group: 0, mask: 0,
        material: Material::from_properties([0.0; 6]),
        floor_geometry: FloorGeometry::Mesh(Box::new(MeshFloor { size: 2.0 * half, centre: 15.0 * Vec3::Y, half })),
    });
    let mass = || Body { mass: 1.0, centre: Vec3::ZERO, inertia: Mat3::IDENTITY };
    let mut bodies = Bodies::default();
    let support = bodies.install(None, world, &[root, sheet], mass(), None, &mut pieces);
    let owner = bodies.add(world, &[id(3)], mass(), true);
    let other_world = bodies.add(id(4), &[id(5)], mass(), true);
    let mut broad = Broad::default();
    broad.topology(&bodies);
    broad.prepare_geometry(&bodies);

    let hits = |broad: &Broad, bodies: &Bodies, owner, point: Vec3| {
        let (mut physical, mut sensor) = (0, 0);
        let d = Vec3::splat(0.01);
        broad.visit_geometry(bodies, owner, point - d, point + d, |_| physical += 1);
        broad.visit_floor_geometry(bodies, owner, point - d, point + d, |_| sensor += 1);
        (physical, sensor)
    };
    let top = offset.pos + 15.0 * Vec3::Y;
    assert_eq!(hits(&broad, &bodies, owner, top), (0, 1));
    assert_eq!(hits(&broad, &bodies, owner, offset.pos), (1, 1));
    assert_eq!(hits(&broad, &bodies, support, top), (0, 0));
    assert_eq!(hits(&broad, &bodies, other_world, top), (0, 0));
    bodies.pos[support] = Vec3::X * 50.0;
    bodies.rot[support] = Quat::from_rotation_x(0.5);
    bodies.rot_mat[support] = Mat3::from_quat(bodies.rot[support]);
    bodies.place_shapes(support);
    broad.prepare_geometry(&bodies);
    let moved = bodies.pos[support] + bodies.rot_mat[support] * top;
    assert_eq!(hits(&broad, &bodies, owner, top), (0, 0));
    assert_eq!(hits(&broad, &bodies, owner, moved), (0, 1));
    broad.remove(bodies.meta[support].shapes.clone());
    bodies.retire(support, false);
    broad.prepare_geometry(&bodies);
    assert_eq!(hits(&broad, &bodies, owner, moved), (0, 0));
}

#[test]
fn rigid_physics_static_tree_tracks_local_edits_and_reuses_leaves() {
    let bounds = |x: f32, z: f32| Bounds { lo: Vec3::new(x, -1.0, z), hi: Vec3::new(x + 1.0, 1.0, z + 1.0) };
    let mut tree = Tree::default();
    let mut entries: Vec<_> = (0..256).map(|id| Some(bounds((id % 16) as f32 * 2.0, (id / 16) as f32 * 2.0))).collect();
    for (id, b) in entries.iter().enumerate() { tree.set(id, b.unwrap()); }
    let allocated = tree.nodes.len();
    for k in 0..180 {
        let id = (k * 73) % entries.len();
        if k % 5 == 0 { tree.remove(id); entries[id] = None; }
        else {
            let b = bounds((k * 3 % 30) as f32, (k * 11 % 31) as f32);
            tree.set(id, b);
            entries[id] = Some(b);
        }
        let region = bounds((k % 17) as f32, (k % 9) as f32).swept(Vec3::splat(4.0), 0.0);
        let mut found = Vec::new();
        tree.overlaps(region, |i| found.push(i));
        found.sort_unstable();
        let expected: Vec<_> = entries.iter().enumerate().filter_map(|(i, b)| b.filter(|b| b.overlaps(region)).map(|_| i)).collect();
        assert_eq!(found, expected);
    }
    assert_eq!(tree.nodes.len(), allocated);
    assert!(tree.nodes[tree.root].height < 16);
}
