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
    // Recorded jumps from exact rest (studio_jump_values): mass, whether by JumpPower, the setting, whether the launch was made again
    for (mass, power, setting, again) in [
        (11.900001, true, 14.0, false), (11.900001, true, 50.0, true), (11.900001, true, 66.0, true), (11.900001, true, 90.0, false),
        (12.6, true, 12.0, false), (12.6, true, 44.0, true), (12.6, true, 50.0, false), (12.6, true, 60.0, true),
        (11.900001, false, 2.0, true), (11.900001, false, 4.0, false), (12.6, false, 5.0, true), (12.6, false, 7.2, false),
    ] {
        let launch = launch_speed(power, setting, 196.2);
        assert_eq!(launch_falls_short(launch, 0.0, mass, 196.2, 1.0 / 240.0), again, "{mass} {power} {setting}");
    }
    // The same at JumpPower 50 with a vertical speed before the jump (studio_jump_rest)
    for (v, again) in [(0.000004, true), (0.000008, false), (0.000014, false), (0.01, false), (-0.000001, true), (-0.000014, true), (-0.01, false)] {
        assert_eq!(launch_falls_short(launch_speed(true, 50.0, 196.2), v, 11.900001, 196.2, 1.0 / 240.0), again, "{v} studs/s");
    }
    let mut y = 37.512_676;
    let mut v = 60.815_5;
    for _ in 0..4 {
        v = support_speed(39.0 - y, v, 1.0 / 240.0);
        y += v / 240.0;
    }
    assert!((y - 38.19865).abs() < 0.00001 && (v - 31.916824).abs() < 0.0001);
}

/// Studio's heights after 8, 16, 24, 32 and 56 ticks from the header of tools/parity/probes/studio_character_movers.luau, for a
/// VectorForce and a BodyForce of so many weights up. The position goes by the speed at the end of a pair here, as Studio's. The rest is
/// from the same play tests: heights under a push down, and speeds sideways. Studio's numbers are rounded to 0.001, and the
/// heights are the difference of two: 0.0011 off at the most, and twice that for the speeds past the grip, whose mass of 11.9 is rounded too.
#[test]
fn a_pushed_humanoid_rises_and_slides_as_far_as_studios() {
    let (h, g, still) = (1.0_f32 / 240.0, 196.2_f32, Vec3::ZERO);
    for (body, weights, expected) in [
        (false, 1.1, [0.068, 0.091, 0.084, 0.079, 0.078]),
        (false, 1.3, [0.095, 0.178, 0.130, 0.108, 0.104]),
        (false, 1.4, [0.109, 0.266, 0.175, 0.126, 0.117]),
        (false, 1.7, [0.150, 0.452, 0.907, 1.515, 4.254]),
        (false, 3.0, [0.327, 1.090, 2.289, 3.924, 11.445]),
        (true, 1.5, [0.018, 0.026, 0.028, 0.029, 0.029]),
        (true, 3.0, [0.037, 0.052, 0.057, 0.058, 0.058]),
        (true, 10.0, [0.122, 0.173, 0.188, 0.193, 0.194]),
    ] {
        let (mut height, mut speed, force) = (0.0_f32, 0.0_f32, Vec3::Y * (weights * g * h));
        let mut seen = Vec::new();
        for tick in (2..=56).step_by(2) {
            let pair = pushed_change(Vec3::Y * speed, still, 1000.0, Some(-height), 3.0, g, if body { force } else { still }, 2, h);
            speed += 2.0 * (pair.change.y + if body { 0.0 } else { force.y });
            height += 2.0 * h * speed;
            if [8, 16, 24, 32, 56].contains(&tick) { seen.push(height); }
        }
        assert!(expected.iter().zip(&seen).all(|(a, b)| (a - b).abs() <= 0.0011 + 0.0005 * a), "{body} {weights}: {seen:?}");
    }
    // down: in pairs to a fifth of a stud, then tick by tick
    for (body, weights, single, expected) in [
        (false, 1.0, false, vec![(8, 0.053), (16, 0.076), (56, 0.085)]),
        (false, 2.0, false, vec![(6, 0.085), (10, 0.123), (18, 0.156), (22, 0.163), (32, 0.168), (56, 0.169)]),
        (true, 10.0, false, vec![(6, 0.098), (10, 0.141), (18, 0.179), (22, 0.186), (56, 0.194)]),
        (false, 4.0, true, vec![(200, 0.262)]),
        (false, 10.0, true, vec![(200, 0.654)]),
    ] {
        let (mut height, mut speed, force) = (0.0_f32, 0.0_f32, Vec3::NEG_Y * (weights * g * h));
        let (ticks, step) = if single { (1, 1.0) } else { (2, 2.0) };
        for tick in (usize::from(ticks)..=200).step_by(ticks.into()) {
            let pair = pushed_change(Vec3::Y * speed, still, 1000.0, Some(-height), 3.0, g, if body { force } else { still }, ticks, h);
            speed += step * (pair.change.y + if body { 0.0 } else { force.y });
            height += step * h * speed;
            let Some((_, studio)) = expected.iter().find(|at| at.0 == tick) else { continue };
            assert!((height + studio).abs() < 0.0011, "{weights} down, after {tick}: {height}");
        }
    }
    // sideways, with the grip the rig of the probe has on its floor: what it ends at...
    let grip = 0.3 * 11.9 * 196.2;
    let slide = |body: bool, force: f32, ticks: u8, pairs: usize| {
        let (mut speed, force) = (still, Vec3::X * (force / 11.9 * h));
        for _ in 0..pairs {
            let pair = pushed_change(speed, still, grip, Some(0.0), 3.0, g, if body { force } else { still }, ticks, h);
            speed += f32::from(ticks) * (pair.change + if body { still } else { force }).with_y(0.0);
        }
        speed.x
    };
    for (body, force, ticks, expected) in [
        (false, 3000.0, 2, 2.445), (false, 3000.0, 1, 1.681), (false, 8000.0, 2, 7.212), (false, 8000.0, 1, 4.482),
        (true, 3000.0, 2, 0.764), (true, 3000.0, 1, 0.0), (true, 8000.0, 2, 2.731), (true, 8000.0, 1, 0.0),
    ] {
        let speed = slide(body, force, ticks, 200);
        assert!((speed - expected).abs() < 0.0011, "{body} {force} {ticks}: {speed}");
    }
    // ...and how fast a force past it takes the rig along
    for (body, force, expected) in [
        (false, 20000.0, [14.006, 30.343, 46.680, 79.355, 95.692]),
        (true, 20000.0, [8.169, 24.506, 40.843, 73.518, 89.855]),
        (true, 12000.0, [3.107, 8.240, 13.373, 23.639, 28.771]),
    ] {
        for (pairs, studio) in [1, 3, 5, 9, 11].into_iter().zip(expected) {
            let speed = slide(body, force, 2, pairs);
            assert!((speed - studio).abs() < 0.0021, "{body} {force} after {pairs} pairs: {speed}, Studio {studio}");
        }
    }
}

/// A place file can hold a negative friction: such feet have no grip, and don't push away from where they should go.
#[test]
fn feet_with_a_negative_friction_give_nothing() {
    let speed = Vec3::X * 3.0;
    assert_eq!(drive_speed(speed, Vec3::ZERO, -500.0, 1.0 / 240.0), speed);
}

/// Studio's own readings of a character of the server's that rises to its standing height, R15 and R6, at every fourth tick of 1/240 s: the
/// recording of tools/parity/probes/loopback/studio_humanoid_rise.luau, whose header has the build, the settings and the frame rates.
#[test]
fn a_rising_humanoid_brakes_or_coasts_as_studios_does() {
    let h = 1.0 / 240.0;
    let (mut read, mut coasts, mut brakes) = (0, 0, 0);
    let recording = include_str!("../../../../../tools/parity/expected/loopback/studio_humanoid_rise.txt");
    'cases: for line in recording.lines().filter(|line| line.contains(" below, ")) {
        // "server: R15, gravity 24, height 3.1924, 0.06000 below, 1.6960 up: 4 -0.035/1.28, 8 ...": tick, height over the standing one / speed
        let numbers: Vec<f32> = line.split(|c: char| !c.is_ascii_digit() && !".-".contains(c)).filter_map(|n| n.parse().ok()).collect();
        let [_, gravity, height, mut depth, mut speed, ref readings @ ..] = numbers[..] else { panic!("{line}") };
        for (k, reading) in readings.chunks_exact(3).enumerate() {
            assert_eq!(reading[0], 4.0 * (k + 1) as f32, "{line}");
            let (mut spring, mut coasting) = ((depth, speed), (depth, speed));
            for _ in 0..4 {
                // (what the character does over its height is not this rule's)
                if depth < 0.0 { continue 'cases; }
                speed = rising_speed(depth, depth, speed, height, gravity, h);
                depth -= speed * h;
                spring.1 = support_speed(spring.0, spring.1, h);
                spring.0 -= spring.1 * h;
                coasting.1 = support_speed(coasting.0, coasting.1, h).max(coasting.1 - gravity * h);
                coasting.0 -= coasting.1 * h;
            }
            assert!((depth + reading[1]).abs() < 0.0006 && (speed - reading[2]).abs() < 0.006, "tick {}: {depth} below, {speed} up; {line}", reading[0]);
            read += 1;
            coasts += usize::from((speed - spring.1).abs() > 0.05);
            brakes += usize::from((speed - coasting.1).abs() > 0.05);
        }
    }
    // (so many readings tell the rule from a spring that always brakes, and so many from one that lets go as soon as gravity brakes less)
    assert_eq!((read, coasts, brakes), (150, 44, 62));
}
