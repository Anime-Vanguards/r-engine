#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use super::*;

#[test]
fn rigid_physics_angular_impulse_uses_the_current_world_inertia() {
    let mut bodies = Bodies::default();
    let world = InstanceId { index: 0, generation: 1 };
    let part = InstanceId { index: 1, generation: 1 };
    let inertia = Mat3::from_diagonal(Vec3::new(2.0, 3.0, 5.0));
    let id = bodies.add(world, &[part], Body { mass: 2.0, centre: Vec3::ZERO, inertia }, false);
    bodies.orientation(id, Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
    let spin = Vec3::new(2.0, -3.0, 4.0);
    let impulse = bodies.angular_impulse(id, spin);
    assert!(impulse.abs_diff_eq(Vec3::new(6.0, -6.0, 20.0), 0.00001));
    bodies.velocity.spin[id] = spin;
    assert_eq!(bodies.momentum(id), impulse);
}

#[test]
fn rigid_physics_small_sphere_keeps_finite_angular_response() {
    // Studio 0.747 spring seed 173: the 0.2-stud Ice ball with an off-centre
    // attachment reached -3817.39111 rad/s around Y at PH1 in both native takes.
    let moment = 0.4 * 0.1_f32.powi(2) * (4.0 / 3.0 * std::f32::consts::PI * 0.1_f32.powi(3)) * 0.919;
    for scale in [moment, 1e-18, 1.0, 1e18] {
        let inertia = Mat3::from_diagonal(Vec3::splat(scale));
        let inverse = Bodies::inverse_inertia(1.0, inertia);
        assert!((inverse * (inertia * Vec3::Y)).abs_diff_eq(Vec3::Y, 2e-6));
        assert_eq!(Bodies::inverse_inertia(0.0, inertia), Mat3::ZERO);
    }
    for inertia in [Mat3::ZERO, Mat3::from_diagonal(Vec3::new(moment, 0.0, moment)), Mat3::NAN] {
        assert_eq!(Bodies::inverse_inertia(1.0, inertia), Mat3::ZERO);
    }
}

#[test]
fn rigid_physics_joint_pose_correction_carries_projected_spin() {
    let mut bodies = Bodies::default();
    let world = InstanceId { index: 0, generation: 1 };
    let part = InstanceId { index: 1, generation: 1 };
    let inertia = Mat3::from_diagonal(Vec3::splat(16.0 / 3.0));
    let id = bodies.add(world, &[part], Body { mass: 8.0, centre: Vec3::ZERO, inertia }, false);
    bodies.meta[id].constrained = true;
    // The parallel universal in two Studio 0.747 takes has adjacent samples at ticks 4 and 5.
    let first = Quat::from_xyzw(0.020854205, 0.014972163, -0.10257747, 0.9943937).normalize();
    let next = Quat::from_xyzw(0.029124992, 0.018326089, -0.12739718, 0.9912547).normalize();
    let before = Vec3::new(1.6206509, 1.5084229, 0.26097682);
    let expected = Vec3::new(1.6877705, 1.4202597, 0.31674507);
    let dt: f32 = 1.0 / 240.0;
    let blocked = Vec3::Y.cross(first * Vec3::Y).normalize();
    let projected = (before - blocked * before.dot(blocked)) * (-0.051295 * dt).exp();
    bodies.orientation(id, first);
    bodies.velocity.spin[id] = projected;
    bodies.correction.spin[id] = (next * first.conjugate()).normalize().to_scaled_axis() / dt - projected;
    bodies.integrate_pose(id, dt);
    assert!(bodies.rot[id].dot(next).abs() > 0.9999998);
    assert!(bodies.velocity.spin[id].abs_diff_eq(expected, 0.000003), "spin {:?}", bodies.velocity.spin[id]);
}

#[test]
fn rigid_physics_fast_wedge_matches_the_next_native_pose_at_fixed_angular_momentum() {
    let mut bodies = Bodies::default();
    let world = InstanceId { index: 0, generation: 1 };
    let part = InstanceId { index: 1, generation: 1 };
    let (volume, _, tensor) = crate::world::convex::mass_properties(crate::world::convex::Kind::Wedge, Vec3::new(0.5, 0.75, 0.1));
    let inertia = crate::world::convex::inertia_matrix(&tensor, 0.015 / volume);
    let id = bodies.add(world, &[part], Body { mass: 0.015, centre: Vec3::ZERO, inertia }, false);
    // Both Studio 0.747 seed-108 takes agree at f1 and f2. The torque is in world coordinates.
    let q1 = Quat::from_xyzw(-0.31192268, 0.2718215, 0.50904435, 0.7547789).normalize();
    bodies.orientation(id, q1);
    bodies.meta[id].constrained = true;
    bodies.velocity.spin[id] = Vec3::new(530.61945, -118.80778, 45.74881);
    let mut momentum = bodies.momentum(id);
    assert!(momentum.abs_diff_eq(Vec3::new(0.69967955, -0.08745993, 0.05830662), 0.000002));
    let dt: f32 = 1.0 / 240.0;
    let damping = (-0.051295 * dt).exp();
    let impulse = Vec3::new(24.0, -3.0, 2.0) * dt;
    for _ in 0..4 {
        momentum = momentum * damping + impulse;
        bodies.velocity.spin[id] = bodies.inv_inertia[id] * momentum;
        bodies.integrate_pose(id, dt);
        assert!(bodies.momentum(id).abs_diff_eq(momentum, 0.000002));
    }
    let q2 = Quat::from_xyzw(-0.40476647, 0.33313856, 0.46864334, 0.71102476).normalize();
    let spin2 = Vec3::new(833.83105, -171.39352, 104.19725);
    assert!(bodies.rot[id].angle_between(q2) < 0.002, "orientation {:?}", bodies.rot[id]);
    assert!(bodies.velocity.spin[id].distance(spin2) < 0.25, "angular velocity {:?}", bodies.velocity.spin[id]);
}

#[test]
fn rigid_physics_invalid_mass_has_no_active_or_static_collider() {
    let world = InstanceId { index: 0, generation: 1 };
    let part = InstanceId { index: 1, generation: 1 };
    for mass in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let mut bodies = Bodies::default();
        let id = bodies.add(world, &[part], Body { mass, centre: Vec3::ZERO, inertia: Mat3::IDENTITY }, false);
        assert!(!bodies.live(id));
        assert_eq!(bodies.inv_mass[id], 0.0);
        assert!(bodies.awake.is_empty());
        assert!(bodies.meta[id].shapes.is_empty());
        assert_eq!(bodies.find(part), Some(id));
    }
}

#[test]
fn rigid_physics_place_shapes_propagates_non_finite_components_like_compose() {
    let world = InstanceId { index: 0, generation: 1 };
    let part = InstanceId { index: 1, generation: 1 };
    let mut bodies = Bodies::default();
    let id = bodies.add(world, &[part], Body { mass: 1.0, centre: Vec3::new(1.0, 2.0, 3.0), inertia: Mat3::IDENTITY }, false);
    bodies.shapes.push(Collider {
        part,
        serial: part.index,
        entered: 0,
        collidable: true,
        can_touch: true,
        interested: false,
        deferred_mesh: false,
        body: id,
        shape: Shape::Ball { r: 1.0 },
        floor_geometry: FloorGeometry::Collider,
        local: Pose::IDENTITY,
        from_body: Pose { pos: Vec3::new(f32::NAN, 128.0, 12.0), rot: Mat3::IDENTITY },
        pose: Pose::IDENTITY,
        part_index: 0,
        centre: Vec3::ZERO,
        half: Vec3::ONE,
        group: 0,
        mask: u32::MAX,
        material: Material::from_properties([1.0, 0.3, 0.5, 1.0, 1.0, 0.0]),
    });
    bodies.meta[id].shapes = 0..1;
    bodies.place_shapes(id);
    let expected = Pose { pos: bodies.pos[id], rot: Mat3::from_quat(bodies.rot[id]) }.compose(bodies.shapes[0].from_body);
    assert!(bodies.shapes[0].pose.pos.x.is_nan() && expected.pos.x.is_nan());
    assert!(bodies.shapes[0].pose.pos.y.is_nan() && expected.pos.y.is_nan());
    assert!(bodies.shapes[0].pose.pos.z.is_nan() && expected.pos.z.is_nan());

    bodies.shapes[0].from_body = Pose::IDENTITY;
    bodies.orientation(id, Quat::from_xyzw(f32::NAN, 0.0, 0.0, 1.0));
    bodies.place_shapes(id);
    assert!(bodies.shapes[0].pose.pos.x.is_nan() && bodies.shapes[0].pose.pos.y.is_nan() && bodies.shapes[0].pose.pos.z.is_nan());
}
