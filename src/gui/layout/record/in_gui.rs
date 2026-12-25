//! What the crate `gui` has of `gui::layout::record`, which itself is in `kinds`

use super::*;

/// `Layout.AbsolutePosition(Record)`: under rotated ancestors, the ancestor-rotated centre of the
/// box minus half the (unrotated) AbsoluteSize; the object's own Rotation does not move it.
pub fn absolute_position(record: &Record) -> (f64, f64) {
    match record.centre {
        Some([x, y]) => (x - record.w / 2.0, y - record.h / 2.0),
        None => (record.x, record.y),
    }
}

/// `RotationAbout(Degrees, X, Y)`
pub fn rotation_about(degrees: f64, x: f64, y: f64) -> Transform {
    let radians = degrees.to_radians();
    let (cos, sin) = (radians.cos(), radians.sin());
    [cos, sin, -sin, cos, x - cos * x + sin * y, y - sin * x - cos * y]
}

/// `Compose(M, N)`
pub fn compose(m: &Transform, n: &Transform) -> Transform {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}
