//! Sample joint and value keys without the clip loader or an animation world.

use glam::{Quat, Vec3A};

use super::turns;

/// The samples a second a track plays a CurveAnimation from.
pub const SAMPLE_RATE: f32 = 30.0;

// Enum.PoseEasingStyle
const CONSTANT: u32 = 1;
const ELASTIC: u32 = 2;
const CUBIC: u32 = 3;
const BOUNCE: u32 = 4;
const CUBIC_V2: u32 = 5;
/// Not a PoseEasingStyle: a key sampled from a CurveAnimation's curves when it is loaded, one of 30 a second
/// from 0 s, found by its index ([`sampled`]).
pub const SAMPLED: u32 = u32::MAX;
/// A sample of a clip too long for 30 a second: found by its time, the translation moving in a line to the next
/// and the rotation as the normalized mix of the two quaternions.
pub const SAMPLED_COARSE: u32 = u32::MAX - 1;
/// A key of a packed KeyframeSequence: it goes to the next in a line.
pub const PACKED: u32 = u32::MAX - 2;
// Enum.PoseEasingDirection
pub(super) const IN: u32 = 0;
const OUT: u32 = 1;

#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub time: f32,
    pub translation: Vec3A,
    /// A packed or sampled key's rotation. A key kept as posed has its axis times its angle in x, y and z instead
    /// ([`turns::vector`]), w 0: that is what Studio mixes there (studio_anim_sequence_keys, studio_anim_weights).
    pub rotation: Quat,
    pub style: u32,
    pub direction: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct ValueKey {
    pub time: f32,
    /// A NumberPose's Value as it is (a double), a FloatCurve's sample
    pub value: f64,
    pub style: u32,
    pub direction: u32,
}

/// A sampled rotation as Animator:StepAnimations gives it to the joint (measured only in Studio 0.747's edit session, 2026-11, and
/// not recorded again since): turned into an
/// axis and an angle and back, the angle by [`turns::rough_arc_cosine`] and the axis by dividing through `sqrt(1 - w^2)`. So a
/// constant 0.6 rad about X plays as 0.60000138 rad and 2.85 rad as 2.850123 rad, for an EulerRotationCurve and a
/// RotationCurve alike, and a Pose of 1 rad in a KeyframeSequence as 1.0000431 rad; the curves' own members do not
/// show it. 120 measured
/// rotations about several axes agree with this within 4e-7 per matrix entry (the last one or two digits follow
/// Studio's own float32 sine and cosine, which this does not copy). A running game's frame step does not (a 0.747 playing
/// client and server: 0.6 rad of a curve reads 0.599999964, a Pose of 1 rad 1, packed or not, and studio_anim_rotations agrees in Studio 0.751). An
/// AnimationConstraint's turn takes the same arccosine there ([`turns::constraint`]).
pub fn through_angle(rotation: Quat) -> Quat {
    let q = if rotation.w < 0.0 { -rotation } else { rotation };
    let w = q.w.min(1.0);
    let sine = (1.0 - w * w).sqrt();
    if sine <= 0.0 || sine.is_nan() {
        return q;
    }
    let half = turns::rough_arc_cosine(w);
    let (turned, cosine) = (half.sin(), half.cos());
    Quat::from_xyzw(q.x / sine * turned, q.y / sine * turned, q.z / sine * turned, cosine)
}

/// A CurveAnimation's joint at `time` seconds from its 30 samples a second, as a Studio 0.751 play test's
/// client and server play one (studio_anim_curve_clips, studio_anim_limits): sample `k` is the curves' value at
/// float32(k * float32(1/30)) s, held at the clip's Length; the place between two is float32(time * 30), whose
/// whole part is the earlier sample and whose fraction `s`, taken as 0 below 1e-5, mixes the two as
/// `a * (1 - s) + b * s`. Rotations mix in a straight line as quaternions
/// ([`turns::straight`]), then go through [`through_angle`] when `turn` (Animator:StepAnimations).
fn sampled(keys: &[Key], time: f32, turn: bool) -> (Quat, Vec3A) {
    let place = time * SAMPLE_RATE;
    let whole = place.floor();
    let last = keys.len() - 1;
    let turned = |rotation: Quat| if turn { through_angle(rotation) } else { rotation };
    if whole < 0.0 || whole.is_nan() {
        return (turned(keys[0].rotation), keys[0].translation);
    }
    let mut mix = place - whole;
    if mix < 1e-5 {
        mix = 0.0;
    }
    let index = (whole as usize).min(last);
    let (a, b) = (&keys[index], &keys[(index + 1).min(last)]);
    sampled_pose(a, b, mix, turn)
}

fn sampled_pose(a: &Key, b: &Key, mix: f32, turn: bool) -> (Quat, Vec3A) {
    let translation = a.translation * (1.0 - mix) + b.translation * mix;
    let rotation = turns::straight(a.rotation, b.rotation, mix);
    // At a sample, a playing clip's rotation rounds to unit length or just above it. A rescale can
    // leave it just short instead. Between samples the shorter result stands (studio_anim_curve_clips,
    // linear-6 at 0.1 and 0.25, and studio_anim_limits, sample).
    let rotation = if turn {
        through_angle(rotation)
    } else if mix == 0.0 && turns::dot(rotation, rotation) < 1.0 {
        turns::unit(rotation)
    } else {
        rotation
    };
    (rotation, translation)
}

/// A `ValueTrack`'s value at `time` seconds, found as a joint's translation is ([`sample`], [`sampled`]). A sequence that is
/// not packed mixes its NumberPoses' values in double and rounds the result (measured, a 0.747 playing client: 0.2 to 0.8 at a
/// quarter reads 0.349999994, where float32 gives 0.350000024; a Constant one's later 0.2 reads 0.200000003, not 0.199999988);
/// a packed one and a curve's samples mix in float32.
pub fn sample_value(keys: &[ValueKey], time: f32, even: bool) -> f32 {
    let last = keys.len() - 1;
    if keys[0].style == SAMPLED {
        let place = time * SAMPLE_RATE;
        let whole = place.floor();
        if whole < 0.0 || whole.is_nan() {
            return keys[0].value as f32;
        }
        let mut mix = place - whole;
        if mix < 1e-5 {
            mix = 0.0;
        }
        let index = (whole as usize).min(last);
        return keys[index].value as f32 * (1.0 - mix) + keys[(index + 1).min(last)].value as f32 * mix;
    }
    let next = keys.partition_point(|key| key.time <= time);
    if next == 0 {
        return keys[0].value as f32;
    }
    if next == keys.len() || time.is_nan() {
        return keys[last].value as f32;
    }
    let (a, b) = (&keys[next - 1], &keys[next]);
    let span = b.time - a.time;
    if span <= 0.0 {
        return b.value as f32;
    }
    if even || a.style == SAMPLED_COARSE {
        let (from, to) = (a.value as f32, b.value as f32);
        return from + (to - from) * ((time - a.time) / span).clamp(0.0, 1.0);
    }
    // in double precision, with both shares in single (studio_anim_number_poses: value)
    let kept = kept(a.style, a.direction, left(a.time, b.time, time));
    (a.value * kept as f64 + b.value * (1.0 - kept) as f64) as f32
}

/// Precomputed keyframe bracket for a clip at one time (`Clip::bracket`).
#[derive(Clone, Copy)]
pub enum ClipBracket {
    Sampled { a: usize, b: usize, mix: f32, hold_first: bool },
    EvenHold { idx: usize },
    EvenMix { a: usize, b: usize, alpha: f32 },
    General,
}

/// [`sample`] using a [`ClipBracket`] computed once for the clip (bit-identical to [`sample`]).
#[inline]
pub fn sample_bracketed(keys: &[Key], time: f32, even: bool, bracket: ClipBracket, turn: bool) -> (Quat, Vec3A) {
    let turned = |rotation: Quat| if turn { through_angle(rotation) } else { rotation };
    match bracket {
        ClipBracket::Sampled { a, b, mix, hold_first } => {
            if hold_first {
                return (turned(keys[0].rotation), keys[0].translation);
            }
            sampled_pose(&keys[a], &keys[b], mix, turn)
        }
        ClipBracket::EvenHold { idx } => (turned(turns::unit(keys[idx].rotation)), keys[idx].translation),
        ClipBracket::EvenMix { a, b, alpha } => {
            let (a, b) = (&keys[a], &keys[b]);
            (turned(turns::straight(a.rotation, b.rotation, alpha)), turns::place(a.translation, b.translation, alpha))
        }
        ClipBracket::General => sample(keys, time, even, turn),
    }
}

/// A joint's offset (rotation, translation) at `time` seconds; `even` is the clip's (`Clip::even`), `turn` whether
/// rotations go through [`through_angle`] (Animator:StepAnimations; a running game's frame step does not). A time that
/// is no number gives a KeyframeSequence's last key (measured).
pub fn sample(keys: &[Key], time: f32, even: bool, turn: bool) -> (Quat, Vec3A) {
    if keys[0].style == SAMPLED {
        return sampled(keys, time, turn);
    }
    let coarse = keys[0].style == SAMPLED_COARSE;
    let turned = |rotation: Quat| if coarse || !turn { rotation } else { through_angle(rotation) };
    let held = |key: &Key| match key.style {
        SAMPLED_COARSE => key.rotation,
        PACKED => turns::unit(key.rotation),
        _ => turns::from_vector(key.rotation.xyz()),
    };
    if time.is_nan() {
        let last = &keys[keys.len() - 1];
        return (turned(held(last)), last.translation);
    }
    let next = keys.partition_point(|key| key.time <= time);
    if next == 0 {
        // (held before the first key, packed or not; a joint that starts later than its clip isn't asked for: `Clip::drives`)
        return (turned(held(&keys[0])), keys[0].translation);
    }
    if next == keys.len() {
        let last = &keys[keys.len() - 1];
        return (turned(held(last)), last.translation);
    }
    let (a, b) = (&keys[next - 1], &keys[next]);
    let span = b.time - a.time;
    if span <= 0.0 {
        return (turned(held(b)), b.translation);
    }
    if a.style == SAMPLED_COARSE {
        let alpha = ((time - a.time) / span).clamp(0.0, 1.0);
        let towards = if a.rotation.dot(b.rotation) < 0.0 { -b.rotation } else { b.rotation };
        return ((a.rotation * (1.0 - alpha) + towards * alpha).normalize(), a.translation.lerp(b.translation, alpha));
    }
    // The place is mixed in float32 ([`turns::place`]). In a clip that is not evenly keyed the earlier key's share is eased and the
    // turn is the mix of the two keys' axis times angle, the nearest way round ([`turns::mixed`]); a packed clip mixes the two
    // quaternions and normalizes ([`turns::straight`]). A Studio 0.751 play test, client and server: studio_anim_sequence_keys,
    // studio_anim_rotations, studio_anim_easings and studio_anim_limits. Then through [`through_angle`] as a curve's when `turn`.
    if even {
        let alpha = ((time - a.time) / span).clamp(0.0, 1.0);
        return (turned(turns::straight(a.rotation, b.rotation, alpha)), turns::place(a.translation, b.translation, alpha));
    }
    let kept = kept(a.style, a.direction, left(a.time, b.time, time));
    (turned(turns::mixed(a.rotation.xyz(), b.rotation.xyz(), kept)), turns::place(a.translation, b.translation, 1.0 - kept))
}

/// The part of the way from `from` to `to` still left at `time` (studio_anim_sequence_keys and studio_anim_easings, later).
fn left(from: f32, to: f32, time: f32) -> f32 {
    let span = to - from;
    ((span - (time - from)) / span).clamp(0.0, 1.0)
}

/// The later key's share after `alpha` of the way. Cubic's directions are the other way round: its In starts fast. Constant holds
/// the later key's pose from the start with In, the earlier key's to the end with Out, and changes half way with InOut.
pub fn ease(style: u32, direction: u32, alpha: f32) -> f32 {
    1.0 - kept(style, direction, 1.0 - alpha)
}

/// The earlier key's share with `left` of the way still to go. Studio eases this share and gives the later key the rest, which
/// decides the last digits (studio_anim_easings: every style and direction, from 0 to 1 s and from 0.4 to 1.9 s).
fn kept(style: u32, direction: u32, left: f32) -> f32 {
    let wide = |x: f32| (x as f64).powi(3);
    // rounded once (studio_anim_limits: share, CubicV2-InOut)
    let cube = |x: f32| wide(x) as f32;
    match (style, direction) {
        (CONSTANT, IN) => (left >= 1.0) as u32 as f32,
        (CONSTANT, OUT) => (left > 0.0) as u32 as f32,
        (CONSTANT, _) => (left > 0.5) as u32 as f32,
        (CUBIC, IN) => cube(left),
        (CUBIC_V2, OUT) => cubic_v2_out(left),
        (CUBIC, OUT) => (1.0 - wide(1.0 - left)) as f32,
        (CUBIC_V2, IN) => 1.0 - wide(1.0 - left) as f32,
        (CUBIC | CUBIC_V2, _) if left < 0.5 => 0.5 * cube(2.0 * left),
        (CUBIC, _) => (1.0 - 4.0 * (1.0 - left as f64).powi(3)) as f32,
        (CUBIC_V2, _) => 0.5 * (1.0 - cube(2.0 - 2.0 * left)) + 0.5,
        (ELASTIC, IN) => elastic_out(left),
        (ELASTIC, OUT) => 1.0 - elastic_out(1.0 - left),
        (ELASTIC, _) => elastic_in_out(left),
        (BOUNCE, IN) => bounce_out(left),
        (BOUNCE, OUT) => 1.0 - bounce_out(1.0 - left),
        (BOUNCE, _) if left < 0.5 => 0.5 * bounce_out(2.0 * left),
        (BOUNCE, _) => 0.5 * bounce_out(2.0 * left - 1.0) + 0.5,
        _ => left,
    }
}

/// CubicV2 Out leaves the earlier key a single-precision power. Near a rounding midpoint this can
/// differ from legacy Cubic In (Studio 0.751, studio_anim_limits, share, and studio_anim_sequence_keys,
/// eased quarter). Model the Windows powf rounding without depending on the host's math library for powf.
fn cubic_v2_out(x: f32) -> f32 {
    let exact = (x as f64).powi(3);
    let rounded = exact as f32;
    // The two series below have combined relative error below 5e-11, less than 0.001 float steps.
    let step = (rounded.next_up() - rounded) as f64;
    if !x.is_finite() || x <= 0.0 || (exact - rounded as f64).abs() < 0.499 * step {
        return rounded;
    }

    // Expand log around the nearest significand with eight fraction bits, then exp around
    // the nearest 1/64 of a power of two. Both Taylor series end at the cubic term.
    let anchor = f32::from_bits((x.to_bits() + (1 << 14)) & !0x7fff) as f64;
    let h = (x as f64 - anchor) / anchor;
    let log = anchor.log2() + h * (1.0 + h * (-0.5 + h / 3.0)) / std::f64::consts::LN_2;
    let power = 3.0 * log;
    let base = (power * 64.0).round() / 64.0;
    let r = (power - base) * std::f64::consts::LN_2;
    (base.exp2() * (1.0 + r * (1.0 + r * (0.5 + r / 6.0)))) as f32
}

fn power_of_two(power: f32) -> f32 {
    (power as f64).exp2() as f32
}

const ELASTIC_PERIOD: f32 = 0.3;

fn elastic_out(u: f32) -> f32 {
    if u <= 0.0 || u >= 1.0 {
        return u.clamp(0.0, 1.0);
    }
    let period = ELASTIC_PERIOD;
    power_of_two(-10.0 * u) * turns::sine((u - period / 4.0) * std::f32::consts::TAU / period) + 1.0
}

/// Penner's Elastic InOut stretches the period by half. In float32 this is one step above
/// 0.45 (studio_anim_limits, share at 0.985, and studio_anim_easings at 0.55).
fn elastic_in_out(u: f32) -> f32 {
    if u <= 0.0 || u >= 1.0 {
        return u.clamp(0.0, 1.0);
    }
    let (period, along) = (ELASTIC_PERIOD * 1.5, u * 2.0 - 1.0);
    let wave = turns::sine((along - period / 4.0) * std::f32::consts::TAU / period);
    if along < 0.0 { -0.5 * power_of_two(10.0 * along) * wave } else { power_of_two(-10.0 * along) * wave * 0.5 + 1.0 }
}

fn bounce_out(alpha: f32) -> f32 {
    let (n, d) = (7.5625, 2.75);
    if alpha < 1.0 / d {
        n * alpha * alpha
    } else if alpha < 2.0 / d {
        let x = alpha - 1.5 / d;
        n * x * x + 0.75
    } else if alpha < 2.5 / d {
        let x = alpha - 2.25 / d;
        n * x * x + 0.9375
    } else {
        let x = alpha - 2.625 / d;
        n * x * x + 0.984375
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(time: f32, x: f32, rotation: Quat, style: u32) -> Key {
        Key { time, translation: Vec3A::new(x, 0.0, 0.0), rotation, style, direction: IN }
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
}
