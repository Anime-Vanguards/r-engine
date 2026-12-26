use super::{from_vector, mixed, unit};
use glam::{Mat3A, Vec3};

// Studio 0.751, studio_anim_sequence_keys (late any). The last two keys, after conversion
// to turn vectors. The single track and the Motor6D write each normalize the result.
#[test]
fn late_turn_wraps_after_mixing() {
    let a = Vec3::new(-0.135_547_09, -1.881_092_3, 0.122_880_54);
    let b = Vec3::new(-0.893_921_5, 1.858_576_4, -1.199_426);
    for (kept, expected) in [(0.249_998_99, 0.425_024_63), (0.249_999_55, 0.425_023_5), (0.015_624_916, 0.840_578_2)] {
        let matrix = Mat3A::from_quat(unit(unit(mixed(a, b, kept))));
        assert_eq!(matrix.z_axis.x, expected);
    }
}

// studio_anim_sequence_edges (first even-eased at 0.75 s) takes the earlier key the other way round.
#[test]
fn turn_wraps_when_the_earlier_key_is_reversed_too() {
    let a = Vec3::new(-2.539_948_5, 0.418_495_83, 0.826_904_65);
    let b = Vec3::new(1.322_094_9, -0.480_760_2, 0.524_209_56);
    let matrix = Mat3A::from_quat(unit(unit(mixed(a, b, 0.875))));
    assert_eq!(matrix.y_axis.x, -0.350_743_92);
}

#[test]
fn exactly_half_a_turn_keeps_its_axis() {
    let half = Vec3::Y * std::f32::consts::PI;
    assert_eq!(mixed(half, half, 0.5), from_vector(half));
}

#[test]
fn a_rounded_half_turn_keeps_the_keys_axis() {
    let half = Vec3::new(9.0, 23.0, 3.0).normalize() * std::f32::consts::PI;
    let turn = half * 0.8 + half * (1.0 - 0.8);
    assert!(super::length(turn) > std::f32::consts::PI);
    assert_eq!(mixed(half, half, 0.8), from_vector(turn));
}

#[test]
fn distant_turns_about_different_axes_can_be_closest_as_authored() {
    let first = Vec3::X * 3.0;
    let last = Vec3::Y * -2.0;
    // The keys are over pi apart. Taking either the other way round its axis would make the gap even larger.
    assert_eq!(mixed(first, last, 0.5), from_vector((first + last) * 0.5));
    assert_eq!(mixed(first, last, 1.0), from_vector(first));
    assert_eq!(mixed(first, last, 0.0), from_vector(last));
}
