//! A clip's rotations, in the float32 steps that give a Studio play test's digits. Each form names the probe
//! (`tools/parity/probes`) whose recording it was fitted to, with a third of the inputs set aside and matched too.

use glam::{Mat3A, Quat, Vec3, Vec3A};

use super::arc_cosine::arc_cosine;
pub use super::sine::{cosine, sine};

/// The sum of the products, two by two.
pub fn dot(a: Quat, b: Quat) -> f32 {
    (a.x * b.x + a.y * b.y) + (a.z * b.z + a.w * b.w)
}

/// `q` scaled to length 1; zero stays zero. One pass can leave the length a step off, and the next one then changes it again,
/// so how often this runs shows in the last digit.
pub fn unit(q: Quat) -> Quat {
    let squared = dot(q, q);
    if squared > 0.0 { q * (1.0 / squared.sqrt()) } else { q }
}

/// The rotation's quaternion, not rescaled (studio_anim_rotation_curves, studio_anim_curve_clips and studio_anim_limits, sample:
/// every key read back).
pub fn from_matrix(matrix: &Mat3A) -> Quat {
    let m = matrix.to_cols_array_2d();
    let at = |row: usize, column: usize| m[column][row];
    let trace = at(0, 0) + at(1, 1) + at(2, 2);
    if trace > 0.0 {
        let root = (trace + 1.0).sqrt();
        let scale = 0.5 / root;
        return Quat::from_xyzw((at(2, 1) - at(1, 2)) * scale, (at(0, 2) - at(2, 0)) * scale, (at(1, 0) - at(0, 1)) * scale, root * 0.5);
    }
    let mut i = if at(1, 1) > at(0, 0) { 1 } else { 0 };
    if at(2, 2) > at(i, i) {
        i = 2;
    }
    let (j, k) = ((i + 1) % 3, (i + 2) % 3);
    let (first, second) = (j.min(k), j.max(k));
    let root = (1.0 + at(i, i) - at(first, first) - at(second, second)).sqrt();
    let scale = 0.5 / root;
    let mut q = [0.0; 4];
    q[i] = root * 0.5;
    q[j] = (at(j, i) + at(i, j)) * scale;
    q[k] = (at(k, i) + at(i, k)) * scale;
    q[3] = (at(k, j) - at(j, k)) * scale;
    Quat::from_array(q)
}

/// Above this cosine two rotations are mixed in a straight line: studio_anim_limits (straight) turns up to 0.999808 and mixes from
/// 0.999811 on. 0.99981 is our choice inside that gap.
const STRAIGHT: f32 = 0.99981;

/// A RotationCurve's turn from `a` to `b` (studio_anim_rotation_curves: every linear, later and cubic line). The sine is worked
/// out as √(1 - cos²), which loses digits where the two are close, so the result isn't of length 1 there; Studio's isn't either.
pub fn between(a: Quat, b: Quat, fraction: f32) -> Quat {
    if fraction == 0.0 {
        return a;
    }
    let cosine = dot(a, b);
    let (cosine, b) = if cosine < 0.0 { (-cosine, -b) } else { (cosine, b) };
    let rest = 1.0 - fraction;
    if cosine > STRAIGHT {
        return unit(a * rest + b * fraction);
    }
    let scale = 1.0 / (1.0 - cosine * cosine).sqrt();
    let angle = arc_cosine(cosine);
    a * (sine(rest * angle) * scale) + b * (sine(fraction * angle) * scale)
}

/// Two kept rotations mixed in a straight line, the near way round (studio_anim_rotations, studio_anim_sequence_keys,
/// studio_anim_curve_clips). On a key too: the rescale there shows in the last digit.
pub fn straight(a: Quat, b: Quat, fraction: f32) -> Quat {
    let b = if dot(a, b) < 0.0 { -b } else { b };
    unit(a * (1.0 - fraction) + b * fraction)
}

/// The rotation as its axis times its angle, from the matrix's trace and its antisymmetric part
/// (studio_anim_sequence_keys: uneven, gap, some and eased, on every key; studio_anim_weights: pose).
pub fn vector(matrix: &Mat3A) -> Vec3 {
    let m = matrix.to_cols_array_2d();
    let at = |row: usize, column: usize| m[column][row];
    let axis = Vec3::new(at(2, 1) - at(1, 2), at(0, 2) - at(2, 0), at(1, 0) - at(0, 1));
    let length = length(axis);
    let trace = at(0, 0) + at(1, 1) + at(2, 2);
    // At half a turn the antisymmetric part is gone and the quaternion says the axis (studio_anim_limits, half: with a part of
    // 1.7e-7 it does, with one of 5.9e-4 it doesn't yet; 1e-5 is our choice between them).
    if length < 1e-5 && trace < 0.0 {
        return from_matrix(matrix).xyz() * arc_cosine((trace - 1.0) * 0.5);
    }
    if length == 0.0 {
        return Vec3::ZERO;
    }
    axis * (1.0 / length) * arc_cosine((trace - 1.0) * 0.5)
}

/// The quaternion of a [`vector`].
pub fn from_vector(vector: Vec3) -> Quat {
    let angle = length(vector);
    if angle == 0.0 {
        return Quat::IDENTITY;
    }
    let half = angle * 0.5;
    let turned = vector * (sine(half) / angle);
    Quat::from_xyzw(turned.x, turned.y, turned.z, cosine(half))
}

/// Two [`vector`]s mixed, `kept` of the earlier and the rest of the later. Either may be taken the other way round its axis:
/// what is mixed is the nearest pair of the two as they are, the later one turned and the earlier one turned (the earlier one where
/// the two are equally near: studio_anim_sequence_edges, constraint uneven 05). On a key its own turn is shown (studio_anim_limits:
/// far, all 72 lines).
pub fn mixed(a: Vec3, b: Vec3, kept: f32) -> Quat {
    if kept == 1.0 {
        return from_vector(a);
    }
    if kept == 0.0 {
        return from_vector(b);
    }
    let around = |v: Vec3| match length(v) {
        0.0 => v,
        angle => v * ((angle - std::f32::consts::TAU) / angle),
    };
    let (a_around, b_around) = (around(a), around(b));
    let (near, later, earlier) = (length(b - a), length(b_around - a), length(b - a_around));
    let (a, b, around_one) = if later < near && later < earlier {
        (a, b_around, true)
    } else if earlier < near {
        (a_around, b, true)
    } else {
        (a, b, false)
    };
    let turn = a * kept + b * (1.0 - kept);
    // Taking either key the other way round can leave the mix past half a turn. Bringing the mix
    // back before taking its sine and cosine matters in the last digits (studio_anim_sequence_keys,
    // late any, and studio_anim_sequence_edges, first even-eased). A mix of the two as they are is taken as it is, past half a turn too
    // (anim_late_first_key: each of its lines that comes there; and an easing that overshoots, anim_late_first_key_blend at 1.5 s).
    if around_one && length(turn) > std::f32::consts::PI {
        let wrapped = around(turn);
        // The opposite axis can round back to a half-turn, leaving both cosines negative.
        // A partly weighted track would then take the opposite path from its key.
        if length(wrapped) < std::f32::consts::PI {
            return from_vector(wrapped);
        }
    }
    from_vector(turn)
}

#[doc(hidden)]
pub fn length(v: Vec3) -> f32 {
    (v.x * v.x + v.y * v.y + v.z * v.z).sqrt()
}

/// A packed key's rotation: the three smaller parts cut to whole steps of √½ / 16383, the largest worked out from them. The three
/// are summed as x, y and z with w in the place of the largest (studio_anim_rotations and studio_anim_sequence_keys: every turn of
/// an evenly keyed sequence).
pub fn packed(rotation: Quat) -> Quat {
    const STEPS: f32 = 16383.0;
    const W: usize = 3;
    let mut q = rotation.to_array();
    let largest = (1..4).fold(0, |largest, index| if q[index].abs() > q[largest].abs() { index } else { largest });
    let sign = if q[largest] < 0.0 { -1.0 } else { 1.0 };
    for part in &mut q {
        // a whole number of steps has no -0 (studio_anim_sequence_keys: long, line)
        let steps = (*part * sign / std::f32::consts::FRAC_1_SQRT_2 * STEPS) as i32;
        *part = steps as f32 / (STEPS * std::f32::consts::SQRT_2);
    }
    let [x, y, z] = std::array::from_fn(|place| if place == largest { q[W] } else { q[place] });
    q[largest] = (1.0 - (x * x + y * y + z * z)).max(0.0).sqrt();
    Quat::from_array(q)
}

/// The first coefficients of Abramowitz and Stegun's 4.4.45, `acos(x) = sqrt(1 - x) * (a0 + a1 x + a2 x^2 + a3 x^3)`,
/// good to 7e-5 rad.
const ROUGH_ARC_COSINE: [f32; 4] = [1.570_728_8, -0.212_114_4, 0.074_261_0, -0.018_729_3];

/// An arccosine good to 7e-5 rad, for `x` from 0 to 1.
pub fn rough_arc_cosine(x: f32) -> f32 {
    let [a0, a1, a2, a3] = ROUGH_ARC_COSINE;
    (((a3 * x + a2) * x + a1) * x + a0) * (1.0 - x).sqrt()
}

/// What an AnimationConstraint's Transform turns by where a Motor6D's turns by `rotation`: the turn as axis times angle, the angle by
/// [`rough_arc_cosine`], and from there a matrix, so the two differ by up to 1.4e-4 in an entry (studio_anim_sequence_edges:
/// constraint, packed, uneven and at half weight).
pub fn constraint(rotation: Quat) -> Mat3A {
    let q = if rotation.w < 0.0 { -rotation } else { rotation };
    let w = q.w.min(1.0);
    let sine_of_half = (1.0 - w * w).sqrt();
    let vector = if sine_of_half > 0.0 { q.xyz() * (2.0 * rough_arc_cosine(w) / sine_of_half) } else { q.xyz() * 2.0 };
    let angle = length(vector);
    if angle == 0.0 {
        return Mat3A::IDENTITY;
    }
    let Vec3 { x, y, z } = vector * (1.0 / angle);
    let (s, c) = (sine(angle), cosine(angle));
    let t = 1.0 - c;
    let (xy, xz, yz) = (x * y * t, x * z * t, y * z * t);
    Mat3A::from_cols(
        Vec3A::new(c + x * x * t, xy + z * s, xz - y * s),
        Vec3A::new(xy - z * s, c + y * y * t, yz + x * s),
        Vec3A::new(xz + y * s, yz - x * s, c + z * z * t),
    )
}

/// A place between two keys (every probe's places).
pub fn place(a: Vec3A, b: Vec3A, fraction: f32) -> Vec3A {
    a + (b - a) * fraction
}
