#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
use super::*;

#[test]
fn plate_curve_hits_its_knots() {
    for (k, &c) in PLATE_C.iter().enumerate() {
        assert!((plate_c(k as f32 * 0.1) - c).abs() < 2e-6, "knot {k}");
    }
}

#[test]
fn face_on_plate_and_cube_drag() {
    // A 4x0.2x4 plate face-on at 10 stud/s takes ρ·v²·16; a 4-stud cube at any heading ρ·|v|·16·v (the model's rule; no
    // allowed recording backs it yet).
    let mut plate = AeroBody::default();
    plate.add_box(Vec3::ZERO, Mat3::IDENTITY, Vec3::new(2.0, 0.1, 2.0), true, 1.0);
    let (f, _) = plate.evaluate(Mat3::IDENTITY, Vec3::new(0.0, -10.0, 0.0), Vec3::ZERO, Vec3::ZERO, 0.0012);
    assert!((f.y - 0.0012 * 100.0 * 16.0).abs() < 1e-5, "{f}");
    let mut cube = AeroBody::default();
    cube.add_box(Vec3::ZERO, Mat3::IDENTITY, Vec3::splat(2.0), true, 1.0);
    let v = Vec3::new(3.0, -4.0, 5.0);
    let (f, _) = cube.evaluate(Mat3::IDENTITY, v, Vec3::ZERO, Vec3::ZERO, 0.0012);
    let expect = v * -(0.0012 * v.length() * 16.0);
    assert!((f - expect).length() < 1e-4, "{f} {expect}");
}

#[test]
fn partly_windward_faces_pinned() {
    // Pins the model's force and torque on a spinning 4-stud cube with partly windward faces; no allowed recording
    // backs them yet.
    let mut cube = AeroBody::default();
    cube.add_box(Vec3::ZERO, Mat3::IDENTITY, Vec3::splat(2.0), true, 1.0);
    let (f, t) = cube.evaluate(Mat3::IDENTITY, Vec3::new(30.0, 0.0, 0.0), Vec3::new(0.0, 5.0, 0.0), Vec3::ZERO, 1.0);
    assert!((f - Vec3::new(-15355.9, 0.0, 0.0)).length() < 0.5, "{f}");
    assert!((t - Vec3::new(353.2, -3209.9, 0.0)).length() < 1.0, "{t}");
    // With the flow oblique.
    let (f, t) = cube.evaluate(Mat3::IDENTITY, Vec3::new(30.0, 0.0, 10.0), Vec3::new(0.0, 5.0, 0.0), Vec3::ZERO, 1.0);
    assert!((f - Vec3::new(-16027.4, 0.0, -5174.4)).length() < 1.0, "{f}");
    assert!((t - Vec3::new(298.6, -3409.4, 17.9)).length() < 1.0, "{t}");
}

#[test]
fn wind_grows_with_height() {
    // Pins the model's wind scaling by height, the vertical part unscaled; no allowed recording backs it yet.
    let air = Air { density: 0.0012, wind: Vec3::new(0.0, 0.0, 20.0) };
    for (y, z) in [(0.0, 2.0087), (5.0, 20.0), (100.0, 37.2221), (1000.0, 60.0), (5000.0, 60.0), (-0.001, 0.0)] {
        assert!((air.wind_at(y).z - z).abs() < 2e-4, "y {y}: {}", air.wind_at(y));
    }
    let up = Air { density: 0.0012, wind: Vec3::new(0.0, 20.0, 0.0) };
    assert_eq!(up.wind_at(-10.0), up.wind);
    assert_eq!(up.wind_at(1000.0), up.wind);
}

#[test]
fn spinning_cube_torque_pinned() {
    // Pins the model's spin-down torque on a 4-stud cube spun at 10 rad/s about y; no allowed recording backs it yet.
    let mut cube = AeroBody::default();
    cube.add_box(Vec3::ZERO, Mat3::IDENTITY, Vec3::splat(2.0), true, 1.0);
    let (_, t) = cube.evaluate(Mat3::IDENTITY, Vec3::ZERO, Vec3::new(0.0, 10.0, 0.0), Vec3::ZERO, 0.0012);
    assert!((t.y / (0.0012 * 100.0) + 29.98308).abs() < 1e-3, "{t}");
}

fn pair(at: Vec3) -> AeroBody {
    // A 2-stud cube with a 0.02 cube (0.05, the minimum part size) welded at `at`, both fluid-forced.
    let mut body = AeroBody::default();
    body.add_box(Vec3::ZERO, Mat3::IDENTITY, Vec3::ONE, true, 1.0);
    body.add_box(at, Mat3::IDENTITY, Vec3::splat(0.01), true, 1.0);
    body.finish();
    body
}

#[test]
fn shield_rays_pinned() {
    // Pins which ray of a 2-stud cube's face triangle a small welded cube in front of or behind it blocks; no allowed
    // recording backs it yet.
    let one = |i: usize| -> [f32; 12] { std::array::from_fn(|k| if k == i { 0.95 } else { 1.0 }) };
    for (at, expect) in [(Vec3::new(1.11, -1.02, -0.86), one(1)), (Vec3::new(-1.04, -0.96, 0.04), one(3)), (Vec3::new(1.11, 0.0, 0.0), [1.0; 12])] {
        let got = pair(at).parts[0].shield;
        assert!(got.iter().zip(&expect).all(|(a, b)| (a - b).abs() < 1e-6), "{at}: {got:?}");
    }
}

#[test]
fn shielded_pair_force_pinned() {
    // Pins the model's force on a 2-stud cube with a small cube welded off its +x face: the cube's own force T0 and the
    // small cube's O0, with one ray of the face's 80 blocked; no allowed recording backs it yet.
    let body = pair(Vec3::new(1.11, -1.02, -0.86));
    let rho = Air { density: 0.0012, wind: Vec3::ZERO }.density_at(50.0);
    let (f, _) = body.evaluate(Mat3::IDENTITY, Vec3::new(30.0, 0.0, 0.0), Vec3::ZERO, Vec3::ZERO, rho);
    let (t0, o0) = (-4.313534f32, -0.002695959f32);
    let pinned = t0 + o0 - 1.010 * t0 / 80.0;
    assert!((f.x - pinned).abs() < 1e-4, "{f} vs {pinned}");
}
