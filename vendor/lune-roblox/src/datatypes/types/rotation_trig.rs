// Studio 0.751, cframe_order: the client rounds the short sine and cosine series differently
// from a correctly rounded sin or cos (e.g. sin(0.753655374) is 0.684308827). The series through
// degrees 9 and 10, and 3 and 2 below 1/128, agree with Windows for 12 million sampled angles.
// Reduce in double with the low part of pi/2 so a float32 quarter turn keeps its small cosine.
#[inline]
pub(super) fn sin_cos(angle: f32) -> (f32, f32) {
    use std::f64::consts::{FRAC_2_PI, FRAC_PI_2};

    let x = f64::from(angle);
    if cfg!(target_os = "windows") || !x.is_finite() || x.abs() > 1_048_576.0 {
        return (angle.sin(), angle.cos());
    }
    if x == 0.0 {
        return (angle, 1.0);
    }
    if x.abs() < 1.0 / 128.0 {
        return ((x - x * x * x / 6.0) as f32, (1.0 - x * x / 2.0) as f32);
    }

    let quadrant = (x * FRAC_2_PI).round();
    let r = (-quadrant).mul_add(FRAC_PI_2, x) - quadrant * 6.123233995736766e-17;
    let t = r * r;
    let s = (r + r * t * (-1.0 / 6.0 + t * (1.0 / 120.0 + t * (-1.0 / 5040.0 + t / 362880.0)))) as f32;
    let c = (1.0 + t * (-0.5 + t * (1.0 / 24.0 + t * (-1.0 / 720.0 + t * (1.0 / 40320.0 - t / 3628800.0))))) as f32;
    match quadrant as i32 & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}
