use super::*;

#[test]
fn a_wedges_mass_properties_are_a_wedges() {
    // a 2 x 4 x 6 wedge at the Plastic density (0.7): as a client reads them
    let (volume, centre, inertia) = mass_properties(Kind::Wedge, Vec3::new(1.0, 2.0, 3.0));
    let mass = volume * 0.7;
    assert!((mass - 16.8).abs() < 1e-9);
    assert!((centre - DVec3::new(0.0, -2.0 / 3.0, 1.0)).length() < 1e-9);
    let scaled = |i: usize, j: usize| inertia[i][j] * 0.7;
    assert!((scaled(0, 0) - 48.533333).abs() < 1e-5 && (scaled(1, 1) - 39.2).abs() < 1e-9 && (scaled(2, 2) - 20.533333).abs() < 1e-5);
    assert!((scaled(1, 2) + 11.2).abs() < 1e-9 && scaled(0, 1).abs() < 1e-9 && scaled(0, 2).abs() < 1e-9);
    // a corner wedge of the same size
    let (volume, centre, inertia) = mass_properties(Kind::CornerWedge, Vec3::new(1.0, 2.0, 3.0));
    assert!((volume * 0.7 - 11.2).abs() < 1e-9);
    assert!((centre - DVec3::new(0.25, -1.0, -0.75)).length() < 1e-9);
    let scaled = |i: usize, j: usize| inertia[i][j] * 0.7;
    for (i, j, want) in [(0, 0, 30.66), (1, 1, 26.6), (2, 2, 9.38), (0, 1, -1.68), (0, 2, 1.26), (1, 2, 5.04)] {
        assert!((scaled(i, j) - want).abs() < 1e-6, "{i}{j}: {} for {want}", scaled(i, j));
    }
}

#[test]
fn rays_meet_a_wedges_slope_and_miss_along_its_faces() {
    let hull = Hull::new(Kind::Wedge, Vec3::new(2.0, 3.0, 4.0));
    // down onto the slope at z = 2: y = 1.5
    let (t, n) = hull.ray(Vec3::new(0.0, 13.0, 2.0), Vec3::new(0.0, -40.0, 0.0)).unwrap();
    assert!((13.0 - 40.0 * t - 1.5).abs() < 1e-5 && (n - Vec3::new(0.0, 0.8, -0.6)).length() < 1e-6);
    // along the right face's plane, and touching only the bottom front edge
    assert!(hull.ray(Vec3::new(2.0, 10.0, 0.0), Vec3::new(0.0, -20.0, 0.0)).is_none());
    assert!(hull.ray(Vec3::new(0.0, -10.0, -4.0), Vec3::new(0.0, 20.0, 0.0)).is_none());
    // from inside the box but above the slope: the slope
    assert!(hull.ray(Vec3::new(0.0, 2.5, -3.0), Vec3::new(0.0, -10.0, 0.0)).is_some());
    // a corner wedge's ridge: the left slope
    let corner = Hull::new(Kind::CornerWedge, Vec3::new(2.0, 3.0, 4.0));
    let (_, n) = corner.ray(Vec3::new(0.0, 10.0, 0.0), Vec3::new(0.0, -20.0, 0.0)).unwrap();
    assert!(n.x < -0.8 && n.z == 0.0);
}

#[test]
fn a_sphere_meets_a_wedges_edge_rounded() {
    // a unit sphere along +x at y = 0, z = -1.2 past a 4 x 6 x 8 wedge's left slope edge: Distance 5.30601 and the edge's
    // normal (-0.694, 0.576, -0.432) (a client: 5.30603, its iteration's error)
    let hull = Hull::new(Kind::Wedge, Vec3::new(2.0, 3.0, 4.0));
    let (t, n) = hull.sweep_sphere(Vec3::new(-8.0, 0.0, -1.2), Vec3::new(20.0, 0.0, 0.0), 1.0).unwrap();
    assert!((20.0 * t - 5.30601).abs() < 2e-5, "{}", 20.0 * t);
    assert!((n - Vec3::new(-0.69399, 0.57599, -0.43199)).length() < 1e-4, "{n}");
}
