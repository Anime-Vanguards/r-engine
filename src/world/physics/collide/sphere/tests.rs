use super::*;
use crate::world::physics::collide::{Shape, collide};
use glam::Mat3;

#[test]
fn rigid_physics_sphere_measures_depth_from_the_near_face_of_a_thick_slab() {
    let slab = Pose { pos: Vec3::new(0.0, -24.0, 0.0), rot: Mat3::IDENTITY };
    let centre = Vec3::new(0.0, 1.947481, 0.0);
    let mut m = Manifold::default();
    assert!(ball_box(centre, 2.0, &slab, Vec3::new(8.0, 24.0, 8.0), 0.0, &mut m));
    assert_eq!(m.normal, Vec3::NEG_Y);
    assert_eq!(m.points[0].depth.to_bits(), (2.0 - centre.y).to_bits());
}

#[test]
fn reversed_sphere_box_preserves_witnesses_and_features() {
    let shape = Shape::Box { half: Vec3::ONE };
    let ball = Shape::Ball { r: 0.5 };
    let b = Pose { pos: Vec3::ZERO, rot: Mat3::from_rotation_z(0.7) };
    let mut m = Manifold::default();
    for (x, expected) in [(0.8, 0.7), (1.3, 0.2), (1.55, -0.05)] {
        let a = Pose { pos: b.rot * (Vec3::X * x), rot: Mat3::IDENTITY };
        assert!(collide(&ball, &a, &shape, &b, 0.06, &mut m));
        let (n, p) = (m.normal, m.points[0]);
        assert!((p.depth - expected).abs() < 1e-6);
        assert!((p.pos - n * p.depth * 0.5).distance(b.rot.x_axis) < 1e-6);
        assert!(collide(&shape, &b, &ball, &a, 0.06, &mut m));
        assert_eq!(m.normal, -n);
        assert_eq!((m.points[0].pos, m.points[0].id), (p.pos, p.id));
    }
    let away = Pose { pos: Vec3::splat(8.0), rot: Mat3::IDENTITY };
    assert!(!collide(&ball, &away, &shape, &b, 0.06, &mut m));
    assert_eq!(m.len, 0);
}
