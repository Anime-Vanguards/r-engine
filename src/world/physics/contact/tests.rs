use super::*;

#[test]
fn rigid_physics_warm_starts_reidentified_corners_only_once_on_both_surfaces() {
    use super::super::collide::ContactPoint;
    let patch = |ids: [u32; 4], xs: [f32; 4], shift: Vec3| Manifold {
        normal: Vec3::Y, len: 4, points: std::array::from_fn(|i| ContactPoint { id: ids[i], depth: 0.01, pos: shift + Vec3::X * xs[i] }),
    };
    let mut cache = Cache::default();
    let initial = patch([1, 2, 3, 4], [0.0, 1.0, 2.0, 3.0], Vec3::ZERO);
    cache.refresh(&initial, &Pose::IDENTITY, &Pose::IDENTITY, 0.05);
    for (i, p) in cache.points.iter_mut().enumerate() {
        p.normal = i as f32 + 1.0;
        p.tangent = Vec3::Z * p.normal;
    }
    let shift = Vec3::new(72.0, 11.0, 50.0);
    let pose = Pose { pos: shift, ..Pose::IDENTITY };
    let changed = patch([33, 2, 44, 11], [2.00001, 1.00001, 3.00001, 0.00001], shift);
    cache.refresh(&changed, &pose, &pose, 0.05);
    assert_eq!(cache.points.map(|p| p.normal), [3.0, 2.0, 4.0, 1.0]);
    assert_eq!(cache.points.map(|p| p.tangent.z), [3.0, 2.0, 4.0, 1.0]);
    let mut crowded = patch([100, 11, 33, 200], [0.0, 0.001, 2.0, 5.0], shift);
    cache.refresh(&crowded, &pose, &pose, 0.05);
    assert_eq!(cache.points.map(|p| p.normal), [0.0, 1.0, 3.0, 0.0]);
    crowded.points[1].id = 111;
    let other = Pose { pos: shift + Vec3::X * 0.2, ..Pose::IDENTITY };
    cache.refresh(&crowded, &pose, &other, 0.05);
    assert_eq!(cache.points[1].normal, 0.0);
    crowded.normal = Vec3::X;
    cache.refresh(&crowded, &pose, &other, 0.05);
    assert_eq!(cache.points.map(|p| p.normal), [0.0; 4]);
}

#[test]
fn rigid_physics_materials_use_their_own_friction_and_elasticity_weights() {
    let a = Material::from_properties([1.0, 0.25, 0.0, 1.0, 3.0, 0.0]);
    let b = Material::from_properties([1.0, 0.75, 1.0, 3.0, 1.0, 0.0]);
    assert_eq!(a.combine(b), (0.625, 0.25));
    assert_eq!(b.combine(a), a.combine(b));
    let zero = Material::from_properties([1.0, 1.0, 1.0, 0.0, 0.0, 0.0]);
    assert_eq!(zero.combine(zero), (0.0, 0.0));
    let invalid = Material::from_properties([1.0, f32::NAN, f32::INFINITY, 1.0, 1.0, 0.0]);
    assert_eq!(invalid.combine(zero), (0.0, 0.0));
}
