use super::*;

#[test]
fn humanoid_touchdown_braking_matches_a_moving_jump_and_a_vertical_drop() {
    let h = 1.0 / 240.0;
    // Position intervals from the two fixed-client R15 jumps and a normal-server R6 drop.
    for (mut y, mut v, groups, expected_y, expected_v) in [
        (2.696144, -54.092525, &[2, 2][..], 2.6770744, 4.900694),
        (2.7087593, -47.783726, &[1, 1, 1, 1, 1][..], 2.6773338, 7.5979023),
    ] {
        for &n in groups {
            for _ in 0..n { v = touchdown_speed(3.0 - y, v, h); }
            y += n as f32 * h * v;
        }
        assert!((y - expected_y).abs() < 0.000005);
        assert!((v - expected_v).abs() < 0.0001);
    }
}

#[test]
fn humanoid_straight_advance_preserves_the_next_turns_pair_phase() {
    let h = 1.0 / 240.0;
    let decay = [(-0.051295_f32 * h).exp(), (-0.051295_f32 * 2.0 * h).exp()];
    for leading in [1, 2] {
        for remaining in 1..=7 {
            let mut ordinary = Turning::default();
            let mut skipped = Turning::default();
            for t in [&mut ordinary, &mut skipped] {
                for _ in 0..leading { assert_eq!(t.speed(1, 0.0, 0.0, h, true, decay), 0.0); }
            }
            assert!(skipped.can_skip_straight());
            skipped.skip_straight(remaining);
            for _ in 0..remaining { ordinary.speed(1, 0.0, 0.0, h, true, decay); }
            assert_eq!(skipped.speed(2, 1.0, 0.0, h, true, decay).to_bits(), ordinary.speed(2, 1.0, 0.0, h, true, decay).to_bits());
        }
    }
}

#[test]
fn humanoid_motion_matches_the_measured_inputs_and_velocities() {
    assert_eq!(clearance(2.0, 1.0, [2.0, 3.0]), 5.0);
    assert_eq!(clearance(2.0, 1.0, [3.0, 2.0]), 5.0);
    assert_eq!(clearance(4.0, 2.0, [0.0; 2]), 4.0);
    let mut speed = Vec3::X * 16.0;
    for _ in 0..12 { speed = drive_speed(speed, Vec3::ZERO, AIR_ACCELERATION, 1.0 / 240.0); }
    assert!((speed.x - 8.849995).abs() < 0.00002);
    let n = Vec3::new(-0.5, 30_f32.to_radians().cos(), 0.0);
    let input = WalkInput { direction: Vec3::X, strength: 1.0, face: None };
    let walk = walk_velocity(input, 16.0, n, n.y);
    assert!((walk.x - 13.8564).abs() < 0.0001 && (walk.y - 8.0).abs() < 0.0001);
    assert_eq!(walk_velocity(input, 16.0, n, 29_f32.to_radians().cos()), Vec3::ZERO);
    let h: f32 = 1.0 / 240.0;
    let decay = [(-0.051295 * h).exp(), (-0.051295 * 2.0 * h).exp()];
    let (mut yaw, mut spin) = (-std::f32::consts::FRAC_PI_2, 0.0);
    let mut turn = Turning::default();
    for _ in 0..4 {
        spin = turn.speed(33, yaw, spin, h, true, decay);
        yaw -= h * spin;
    }
    assert!((yaw + 1.3817564).abs() < 0.000001 && (spin + 12.21283).abs() < 0.00001);
    let (mut yaw, mut spin) = (std::f32::consts::PI, 0.0);
    turn.reset();
    for _ in 0..4 {
        spin = turn.speed(15, yaw, spin, h, true, decay);
        yaw -= h * spin;
    }
    assert!((spin - 22.21552).abs() < 0.00002);
    assert_eq!(turn.fine_ticks, 56);
    assert!((launch_speed(true, 50.0, 196.2) - 53.0).abs() < 0.00001);
    let mut y = 37.512_676;
    let mut v = 60.815_5;
    for _ in 0..4 {
        v = support_speed(39.0 - y, v, 1.0 / 240.0);
        y += v / 240.0;
    }
    assert!((y - 38.19865).abs() < 0.00001 && (v - 31.916824).abs() < 0.0001);
}
