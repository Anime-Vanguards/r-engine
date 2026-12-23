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

// studio_anim_sequence_edges (constraint uneven 05 at 0.4 s): 3.1 and -3 rad about Y are as near with either turned round. Studio
// turns the earlier, whose zeros then lose their sign in the mix.
#[test]
fn the_earlier_key_turns_round_where_either_is_as_near() {
    let turn = mixed(Vec3::new(0.0, 3.099_999_7, 0.0), Vec3::new(0.0, -3.0, 0.0), 0.6);
    assert!(turn.y < 0.0 && turn.x.is_sign_positive() && turn.z.is_sign_positive());
    let matrix = Mat3A::from_quat(unit(unit(turn)));
    assert_eq!((matrix.x_axis.x, matrix.z_axis.x), (-0.999_498_1, -0.031_675_912));
    assert!(matrix.y_axis.x == 0.0 && matrix.y_axis.x.is_sign_negative());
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
