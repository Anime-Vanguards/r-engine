use super::*;

fn close(a: Vec3, b: Vec3) -> bool {
    (a - b).abs().max_element() < 1e-3
}

/// Studio 0.751, recording physics-probes/eng-phys/constraint_rules/2026-12-17-085533-1b58ff
#[test]
fn a_primary_axis_write_takes_the_worlds_up_for_the_secondary_axis() {
    let wanted = Affine3A::from_rotation_x(0.4) * Affine3A::from_rotation_y(0.8) * Affine3A::from_rotation_z(-0.3);
    let (x, y) = (Vec3::from(wanted.matrix3.x_axis), Vec3::from(wanted.matrix3.y_axis));
    // SecondaryAxis written first is lost
    let first = with_primary_axis(&with_goal_secondary_axis(&Affine3A::IDENTITY, y), x);
    assert!(close(first.matrix3.x_axis.into(), x) && close(first.matrix3.y_axis.into(), Vec3::new(0.0035, 1.0, -0.0040)), "{first:?}");
    // written after, it stays
    let second = with_goal_secondary_axis(&with_primary_axis(&Affine3A::IDENTITY, x), y);
    assert!(close(second.matrix3.x_axis.into(), x) && close(second.matrix3.y_axis.into(), y), "{second:?}");
    // its third column is the Y before it x its own, and what it turns to is square all the same
    assert!(close(second.matrix3.z_axis.into(), Vec3::new(0.1806, -0.0014, -0.2025)), "{second:?}");
    assert!(close(goal_rotation(&second).z_axis, wanted.matrix3.z_axis.into()), "{second:?}");
    assert!(close(with_goal_secondary_axis(&second, y * 2.0).matrix3.z_axis.into(), Vec3::ZERO));
    assert_eq!(with_goal_secondary_axis(&second, second.matrix3.y_axis.into()), second);
    assert_eq!(with_goal_secondary_axis(&second, x), second);
    let up = with_primary_axis(&Affine3A::IDENTITY, Vec3::new(0.0, 3.0, 0.0));
    assert!(close(up.matrix3.x_axis.into(), Vec3::Y) && close(up.matrix3.y_axis.into(), Vec3::NEG_X), "{up:?}");
    assert_eq!(with_primary_axis(&second, Vec3::ZERO), second);
    // the axis it has leaves SecondaryAxis alone at any length, and a short one is taken
    let kept = with_goal_secondary_axis(&Affine3A::IDENTITY, y);
    assert_eq!(with_primary_axis(&kept, Vec3::new(2.0, 0.0, 0.0)), kept);
    let back = with_primary_axis(&Affine3A::IDENTITY, Vec3::NEG_X);
    assert!(close(back.matrix3.x_axis.into(), Vec3::NEG_X) && close(back.matrix3.y_axis.into(), Vec3::NEG_Y), "{back:?}");
    let short = with_primary_axis(&Affine3A::IDENTITY, Vec3::new(0.0, 0.00005, 0.0));
    assert!(close(short.matrix3.x_axis.into(), Vec3::Y) && close(short.matrix3.y_axis.into(), Vec3::NEG_X), "{short:?}");
}

/// Studio 0.752, tools/parity/expected/align_orientation_frame.txt
#[test]
fn a_primary_axis_write_takes_the_worlds_up_or_back() {
    let diagonal = std::f32::consts::FRAC_1_SQRT_2;
    for (axis, y, z) in [
        ([-1.0, -2.0, -3.0], [-0.1690, 0.8452, -0.5071], [0.9487, 0.0, -0.3162]),
        ([3.0, -1.0, 0.5], [0.3162, 0.9487, 0.0], [-0.1482, 0.0494, 0.9877]),
        ([1.0, 1.0, 1.0], [-diagonal, diagonal, 0.0], [-0.4082, -0.4082, 0.8165]),
        ([1.0, 1.0, 1.2], [-0.3452, 0.8422, -0.4142], [-0.7682, 0.0, 0.6402]),
        ([-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
        ([-1.0, 0.0, 0.001], [0.0, 1.0, 0.0], [-0.001, 0.0, -1.0]),
        ([-3.0, -1.0, 2.5], [-0.1906, 0.9687, 0.1588], [-0.6402, 0.0, -0.7682]),
        ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ] {
        let made = with_primary_axis(&Affine3A::IDENTITY, Vec3::from_array(axis)).matrix3;
        assert!(close(made.y_axis.into(), Vec3::from_array(y)) && close(made.z_axis.into(), Vec3::from_array(z)), "{axis:?}: {made:?}");
    }
}

#[test]
fn euler_forms_round_trip() {
    // each form's middle angle within +-90 degrees, the others all round
    for degrees in [Vec3::new(10.0, 20.0, 30.0), Vec3::new(-45.0, 170.0, 5.0), Vec3::new(60.0, -120.0, 150.0)] {
        assert!(close(orientation(&from_orientation(degrees)), degrees), "{degrees}");
    }
    for degrees in [Vec3::new(10.0, 20.0, 30.0), Vec3::new(170.0, -45.0, 5.0), Vec3::new(-120.0, 60.0, 150.0)] {
        assert!(close(rotation_xyz(&from_rotation_xyz(degrees)), degrees), "{degrees}");
    }
    // gimbal lock: the last angle reads 0, the rotation is the same
    for degrees in [Vec3::new(30.0, 90.0, 0.0), Vec3::new(0.0, -90.0, 0.0)] {
        assert!(close(rotation_xyz(&from_rotation_xyz(degrees)), degrees), "{degrees}");
    }
    assert!(close(orientation(&from_orientation(Vec3::new(90.0, 40.0, 0.0))), Vec3::new(90.0, 40.0, 0.0)));
    // CFrame.Angles(0, math.rad(90), 0) turns -Z (the look vector) to -X
    let turned = from_rotation_xyz(Vec3::new(0.0, 90.0, 0.0)) * Vec3::NEG_Z;
    assert!(close(turned, Vec3::NEG_X), "{turned}");
}

/// The written-out Orientation and Rotation products give lune's Euler constructor's bits (the client's), signed zeros and
/// infinities included; any not-a-number for one (which NaN a product of two gives is the compiler's choice of operand order,
/// and a client's is not measured)
#[test]
fn degrees_match_the_euler_constructor() {
    use lune_roblox::datatypes::types::float32;
    let radians = |angle: f32| angle * std::f32::consts::PI / 180.0;
    let mut values = vec![0.0f32, -0.0, 90.0, -90.0, 180.0, -180.0, 45.0, 89.99, 90.01, 360.0, 720.0, 1e-5, -1e-5, 1e30, f32::INFINITY, f32::NAN];
    let mut seed = 0x9E37_79B9u32;
    for _ in 0..3000 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        values.push((seed % 800_000) as f32 / 1000.0 - 400.0);
    }
    let bits = |m: Mat3| m.to_cols_array().map(|value| if value.is_nan() { f32::NAN.to_bits() } else { value.to_bits() });
    for (i, &x) in values.iter().enumerate() {
        let (y, z) = (values[(i * 7 + 3) % values.len()], values[(i * 13 + 5) % values.len()]);
        let d = Vec3::new(x, y, z);
        for (order, ours) in [("YXZ", from_orientation(d)), ("XYZ", from_rotation_xyz(d))] {
            let theirs = mat3_of_rows(float32::from_euler(order, radians(x), radians(y), radians(z)));
            assert_eq!(bits(ours), bits(theirs), "{order} {d}");
        }
    }
}

#[test]
fn dom_cframes_keep_rows() {
    let transform = Affine3A::from_mat3_translation(from_orientation(Vec3::new(10.0, 40.0, -20.0)), Vec3::new(1.0, 2.0, 3.0));
    let back = to_affine(&from_affine(&transform));
    assert!(back.abs_diff_eq(transform, 1e-6));
    // rbx-dom rows: R00 R01 R02 is the first row
    let cframe = from_affine(&Affine3A::from_mat3(Mat3::from_rotation_z(std::f32::consts::FRAC_PI_2)));
    assert!((cframe.orientation.x.y - -1.0).abs() < 1e-6, "{:?}", cframe.orientation);
}
