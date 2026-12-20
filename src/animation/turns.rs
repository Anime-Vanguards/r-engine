//! A clip's rotations, in the float32 steps that give a Studio play test's digits. Each form names the probe
//! (`tools/parity/probes`) whose recording it was fitted to, with a third of the inputs set aside and matched too.

use glam::{Mat3A, Quat, Vec3A};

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

/// The rotation's quaternion, not rescaled (studio_anim_rotation_curves and studio_anim_curve_clips: every key read back).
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

/// Two kept rotations mixed in a straight line, the near way round (studio_anim_rotations, studio_anim_sequence_keys,
/// studio_anim_curve_clips). On a key too: the rescale there shows in the last digit.
pub fn straight(a: Quat, b: Quat, fraction: f32) -> Quat {
    let b = if dot(a, b) < 0.0 { -b } else { b };
    unit(a * (1.0 - fraction) + b * fraction)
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

/// A place between two keys (every probe's places).
pub fn place(a: Vec3A, b: Vec3A, fraction: f32) -> Vec3A {
    a + (b - a) * fraction
}
