use super::*;

fn key(time: f32, x: f32, rotation: Quat, style: u32) -> Key {
    Key { time, translation: Vec3A::new(x, 0.0, 0.0), rotation, style, direction: IN }
}

// Studio 0.751, client and server: studio_anim_sequence_edges, first uneven and first even-eased at 0, 0.2, 0.45 and 0.5 s.
#[test]
fn a_time_before_the_first_key_mixes_that_key_with_itself() {
    let turn = |x, y, z| Quat::from_xyzw(x, y, z, 0.0);
    for style in [0, CUBIC_V2] {
        let keys = [key(0.5, 0.0, turn(-2.539_948_5, 0.418_495_83, 0.826_904_65), style), key(1.0, 0.0, turn(1.322_094_9, -0.480_760_2, 0.524_209_56), style)];
        let shown = [0.0, 0.2, 0.45, 0.5].map(|time| {
            let (rotation, _) = sample(&keys, time, false, false);
            glam::Mat3A::from_quat(turns::unit(turns::unit(rotation))).y_axis.x
        });
        assert_eq!(shown, [-0.406_767_9, -0.406_767_8, -0.406_767_9, -0.406_767_9]);
    }
}

// Studio 0.751 client and server, studio_anim_curve_clips. The single track's priority and
// the Motor6D write each normalize once more before the joint's Transform is read.
#[test]
fn curve_turns_on_and_between_samples_match_the_playing_joint() {
    let xzy = super::super::curve::euler(0.75, (0.9 - 0.7) * 0.5, 0.5, 1);
    // The linear-6 curve's adjacent samples on either side of 0.25 seconds.
    let left = Quat::from_xyzw(-0.385_020_52, 0.397_264_84, -0.115_079_36, 0.825_043_5);
    let right = Quat::from_xyzw(-0.394_491_29, 0.357_407_45, -0.087_481_916, 0.842_011_7);
    for (a, b, mix, expected) in [(xzy, xzy, 0.0, 0.873_198_3), (left, right, 0.5, 0.694_511_06)] {
        let keys = [key(0.0, 0.0, a, SAMPLED), key(1.0 / SAMPLE_RATE, 0.0, b, SAMPLED)];
        let bracket = ClipBracket::Sampled { a: 0, b: 1, mix, hold_first: false };
        let time = mix / SAMPLE_RATE;
        let at = sample(&keys, time, false, false);
        assert_eq!(at, sample_bracketed(&keys, time, false, bracket, false));
        let matrix = glam::Mat3A::from_quat(turns::unit(turns::unit(at.0)));
        assert_eq!(matrix.x_axis.x, expected);
    }
}

fn share(from: f32, to: f32, time: f32, style: u32, direction: u32) -> f32 {
    let mut first = key(from, 0.0, Quat::IDENTITY, style);
    first.direction = direction;
    let last = key(to, 1.0, Quat::IDENTITY, style);
    sample(&[first, last], time, false, false).1.x
}

// Studio 0.751, studio_anim_limits (share), both roles.
#[test]
fn short_key_intervals_distinguish_cubic_v2_out_from_cubic_in() {
    assert_eq!(share(14.0 / 30.0, 0.5, 0.475, CUBIC, IN), 0.578_124_6);
    assert_eq!(share(14.0 / 30.0, 0.5, 0.475, CUBIC_V2, OUT), 0.578_124_64);
}

// Studio 0.751, studio_anim_limits (share) and studio_anim_easings (ease), both roles.
#[test]
fn elastic_in_out_preserves_the_period_on_short_and_long_intervals() {
    const IN_OUT: u32 = 2;
    assert_eq!(share(29.0 / 30.0, 1.0, 0.985, ELASTIC, IN_OUT), 0.956_594_05);
    assert_eq!(share(0.0, 1.0, 0.55, ELASTIC, IN_OUT), 0.956_588_1);
}

#[test]
fn halfway_between_curve_samples_agrees_with_a_shared_bracket() {
    let keys = [key(0.0, -4.0, Quat::IDENTITY, SAMPLED), key(1.0 / SAMPLE_RATE, 8.0, Quat::from_rotation_x(1.0), SAMPLED)];
    let time = 0.5 / SAMPLE_RATE;
    let bracket = ClipBracket::Sampled { a: 0, b: 1, mix: 0.5, hold_first: false };
    for turn in [false, true] {
        let at = sample(&keys, time, false, turn);
        assert_eq!(at, sample_bracketed(&keys, time, false, bracket, turn));
        assert_eq!(at.1, Vec3A::new(2.0, 0.0, 0.0));
        assert_eq!(sample(&keys, 1.0, false, turn).1, keys[1].translation);
    }
    let values = keys.map(|key| ValueKey { time: key.time, value: key.translation.x as f64, style: key.style, direction: key.direction });
    assert_eq!(sample_value(&values, time, false), 2.0);
    for before in [-1.0, f32::NAN] {
        assert_eq!(sample_value(&values, before, false), -4.0);
        assert_eq!(sample(&keys, before, false, false), (Quat::IDENTITY, keys[0].translation));
    }
}

#[test]
fn a_coarse_curve_takes_the_short_way_between_equivalent_quaternions() {
    let keys = [key(0.0, 2.0, Quat::IDENTITY, SAMPLED_COARSE), key(2.0, 6.0, -Quat::IDENTITY, SAMPLED_COARSE)];
    assert_eq!(sample(&keys, 1.0, false, false), (Quat::IDENTITY, Vec3A::new(4.0, 0.0, 0.0)));
}
