use super::*;

fn close(got: Vec3, expected: Vec3) {
    assert!((got - expected).length() < 1e-5, "{got} vs {expected}");
}

#[test]
fn projected_box_drag_uses_the_three_visible_faces() {
    let mut body = AeroBody::default();
    body.add_box(Vec3::ZERO, Mat3::IDENTITY, Vec3::new(1.0, 2.0, 3.0), true, 1.0);
    // Opposite faces project to the same area. Speed times area is 24|vx| + 12|vy| + 8|vz|.
    for v in [Vec3::new(1.0, -2.0, 3.0), Vec3::new(-1.0, 2.0, -3.0)] {
        let (f, t) = body.evaluate(Mat3::IDENTITY, v, Vec3::ZERO, Vec3::ZERO, 0.5);
        close(f, -18.0 * v);
        close(t, Vec3::ZERO);
    }
    let quarter = Mat3::from_cols(Vec3::Y, -Vec3::X, Vec3::Z);
    let mut turned = AeroBody::default();
    turned.add_box(Vec3::ZERO, quarter, Vec3::new(1.0, 2.0, 3.0), true, 1.0);
    for (body, rot) in [(&body, quarter), (&turned, Mat3::IDENTITY)] {
        close(body.evaluate(rot, 2.0 * Vec3::X, Vec3::ZERO, Vec3::ZERO, 1.0).0, -24.0 * Vec3::X);
    }
}

#[test]
fn ball_uses_disc_for_drag_and_sphere_for_buoyancy() {
    let mut body = AeroBody::default();
    body.add_ball(Vec3::ZERO, 2.0, true);
    let wind = Vec3::new(3.0, 4.0, 0.0);
    let pi = std::f32::consts::PI;
    let (force, torque) = body.evaluate(Mat3::IDENTITY, Vec3::ZERO, Vec3::Z, wind, 2.0);
    close(force, wind * (5.0 * pi));
    close(torque, Vec3::ZERO);
    close(body.buoyancy(Mat3::IDENTITY, -Vec3::Y, 3.0).0, Vec3::Y * (4.0 * pi));
    assert_eq!(body.evaluate(Mat3::IDENTITY, wind, Vec3::Z, wind, 1.0), (Vec3::ZERO, Vec3::ZERO));
    assert_eq!(body.evaluate(Mat3::IDENTITY, wind, Vec3::Z, Vec3::ZERO, 0.0), (Vec3::ZERO, Vec3::ZERO));
}

#[test]
fn opposite_parts_resist_spin_without_net_force() {
    let mut body = AeroBody::default();
    for x in [-Vec3::X, Vec3::X] { body.add_box(x, Mat3::IDENTITY, Vec3::ONE, true, 1.0); }
    body.finish();
    let (f, t) = body.evaluate(Mat3::IDENTITY, Vec3::ZERO, 2.0 * Vec3::Z, Vec3::ZERO, 1.0);
    close(f, Vec3::ZERO);
    close(t, -16.0 * Vec3::Z);
    assert!(!body.is_shielded());
    let (f, t) = body.evaluate(Mat3::IDENTITY, Vec3::X, Vec3::ZERO, Vec3::ZERO, 1.0);
    close(f, -4.0 * Vec3::X);
    close(t, Vec3::ZERO);
}

#[test]
fn buoyancy_uses_rotated_volume_moment_and_skips_disabled_parts() {
    let mut body = AeroBody::default();
    body.add_box(Vec3::X, Mat3::IDENTITY, Vec3::ONE, false, 1.0);
    body.add_ball(Vec3::Z, 5.0, false);
    assert!(body.is_empty());
    assert_eq!(body.buoyancy(Mat3::IDENTITY, -Vec3::Y, 1.0), (Vec3::ZERO, Vec3::ZERO));
    body.add_box(Vec3::X, Mat3::IDENTITY, Vec3::ONE, true, 0.5);
    body.add_box(-Vec3::X, Mat3::IDENTITY, Vec3::ONE, true, 1.0);
    let rot = Mat3::from_cols(Vec3::Z, Vec3::Y, -Vec3::X);
    let (f, t) = body.buoyancy(rot, -Vec3::Y * 10.0, 0.5);
    close(f, 60.0 * Vec3::Y);
    close(t, 20.0 * Vec3::X);
}

#[test]
fn thin_plate_uses_minimum_physical_size_and_relative_speed_squared() {
    let mut body = AeroBody::default();
    body.add_box(Vec3::ZERO, Mat3::IDENTITY, Vec3::new(2.0, 0.001, 2.0), true, 1.0);
    for speed in [1.0, 2.0] {
        let v = Vec3::X * speed;
        close(body.evaluate(Mat3::IDENTITY, v, Vec3::ZERO, Vec3::ZERO, 2.0).0, -v * (0.2 * speed));
    }
    close(body.evaluate(Mat3::IDENTITY, Vec3::Y, Vec3::ZERO, Vec3::ZERO, 2.0).0, -16.0 * Vec3::Y);
}

#[test]
fn air_uses_uniform_wind_and_the_documented_density_endpoints() {
    let air = Air { density: 1.0, wind: Vec3::new(1.0, 2.0, 3.0) };
    for y in [-100.0, 0.0, 100000.0] { assert_eq!(air.wind_at(y), air.wind); }
    assert_eq!(air.density_at(-100.0), 1.0);
    assert_eq!(air.density_at(0.0), 1.0);
    assert!((air.density_at(100000.0) - 0.05).abs() < 1e-7);
}
