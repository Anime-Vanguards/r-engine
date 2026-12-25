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

/// The first row of a joint's Transform: a single track's priority and the Motor6D's write each normalize its turn once more.
fn shown(rotation: Quat) -> [f32; 3] {
    let matrix = glam::Mat3A::from_quat(turns::unit(turns::unit(rotation)));
    [matrix.x_axis.x, matrix.y_axis.x, matrix.z_axis.x]
}

// Studio 0.751, client and server: anim_late_first_key at 0 s and 0.01 s before the key.
#[test]
#[allow(clippy::excessive_precision)]
fn a_first_key_that_comes_late_loses_its_digits_as_in_roblox() {
    const OUT: u32 = 1;
    const IN_OUT: u32 = 2;
    let at = |first: f32, gap: f32, time: f32, (style, direction): (u32, u32), pose: [f32; 9]| {
        let [a, b, c, d, e, f, g, h, i] = pose;
        let turn = turns::vector(&glam::Mat3A::from_cols_array(&[a, d, g, b, e, h, c, f, i]));
        let mut late = key(first, 10.0, Quat::from_vec4(turn.extend(0.0)), style);
        late.direction = direction;
        sample(&[late, key(first + gap, 20.0, Quat::IDENTITY, style)], time, false, false)
    };
    let cubic = [0.185_949_772_6, 0.669_834_554_2, 0.718_849_301_3, 0.467_458_427_0, 0.583_196_818_8, -0.664_352_357_4, -0.864_236_831_7, 0.459_568_321_7, -0.204_674_482_3];
    let (rotation, place) = at(10.0, 1.0 / 30.0, 0.0, (CUBIC, IN), cubic);
    assert_eq!((shown(rotation), place.x), ([0.009_641_289_711, 0.495_179_355_1, -0.868_737_34], 10.0));
    let v2 = [-0.264_008_849_9, -0.766_823_589_8, -0.585_047_781_5, -0.406_411_469_0, -0.461_651_086_8, 0.788_484_633, -0.874_716_520_3, 0.445_937_037_5, -0.189_765_930_2];
    assert_eq!(shown(at(3.0, 1.0 / 60.0, 0.0, (CUBIC_V2, IN), v2).0), [-0.218_416_213_99, -0.547_399_520_9, -0.807_866_513_7]);
    let gone = [0.362_098_038_2, 0.003_878_823_015_8, -0.932_131_946_1, -0.701_243_102_6, -0.657_688_677_3, -0.275_143_235_9, -0.614_119_827_7, 0.753_279_924_4, -0.235_427_767_0];
    assert_eq!(shown(at(10.0, 1.0 / 60.0, 0.0, (CUBIC_V2, IN_OUT), gone).0), [1.0, 0.0, 0.0]);
    let elastic = [0.897_830_605_5, -0.288_464_963_4, -0.332_698_315_4, -0.263_354_957_1, 0.253_764_838, -0.930_724_263_2, 0.352_908_462_3, 0.923_250_436_8, 0.151_869_162_9];
    assert_eq!(shown(at(0.5, 0.5, 0.0, (ELASTIC, OUT), elastic).0), [0.897_829_115_4, -0.288_468_152_3, -0.332_699_596_9]);
    let near = [0.603_117_585_2, -0.116_661_168_6, -0.789_075_017_0, 0.333_451_509_5, -0.861_784_458_2, 0.382_279_545_1, -0.724_609_732_6, -0.493_677_765_1, -0.480_856_508_0];
    assert_eq!(shown(at(10.0, 1.0 / 60.0, 9.99, (ELASTIC, OUT), near).0), [0.603_115_916_3, -0.116_655_588_2, -0.789_077_103_1]);
    let (rotation, place) = at(10.0, 1.0 / 60.0, 0.0, (ELASTIC, OUT), near);
    assert!(!rotation.is_finite() && !place.is_finite(), "{rotation} {place}");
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

#[test]
fn easing_ends_and_legacy_directions() {
    let ease = |style: u32, direction: u32, alpha: f32| 1.0 - kept(style, direction, 1.0 - alpha);
    for style in 0..=5 {
        for direction in 0..=2 {
            if style == 1 {
                continue;
            }
            assert!(ease(style, direction, 0.0).abs() < 1e-4, "{style} {direction}");
            assert!((ease(style, direction, 1.0) - 1.0).abs() < 1e-4, "{style} {direction}");
        }
    }
    // Constant holds the later key with In, the earlier with Out and changes half way with InOut; legacy Cubic "In"
    // eases out, CubicV2 "In" eases in
    assert_eq!((ease(1, 0, 0.1), ease(1, 1, 0.9), ease(1, 2, 0.4), ease(1, 2, 0.6)), (1.0, 0.0, 0.0, 1.0));
    assert!(ease(3, 0, 0.25) > 0.25);
    assert!(ease(5, 0, 0.25) < 0.25);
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
