//! What the crate `solver` has of `world::physics::constraints::geometry`, which itself is in `engine`

use super::*;
use glam::Mat3;
use glam::Vec3;

#[doc(hidden)]
pub const FREE: [f32; 2] = [f32::NEG_INFINITY, f32::INFINITY];
// Studio 0.747: before contact, both garage rollers retained -0.0000326633
// studs/s under 3.27 studs/s of gravity per step. The centered prismatic
// pusher retained -0.00003266 to -0.00003290. The blocked universal X spin
// in joint-axes fell by a factor of about 1e-5 on each subsequent step.
#[doc(hidden)]
pub const JOINT_COMPLIANCE: f32 = 1.0e-5;

#[derive(Default)]
#[doc(hidden)]
pub struct Warm {
    #[doc(hidden)]
    pub start: usize,
    #[doc(hidden)]
    pub count: usize,
    #[doc(hidden)]
    pub impulses: [f32; 5],
}

impl Warm {
    pub fn begin(&mut self, start: usize) {
        self.start = start;
        self.count = 0;
    }

    /// The constraint's ends or bodies changed: its rows start cold.
    pub fn restart(&mut self) { *self = Self::default(); }

    pub fn solved(&mut self, rows: &[Row]) {
        let rows = &rows[self.start..];
        for (impulse, row) in self.impulses.iter_mut().zip(&rows[..self.count]) { *impulse = row.impulse; }
    }

}

#[doc(hidden)]
pub struct Rows<'a> {
    #[doc(hidden)]
    pub output: &'a mut Vec<Row>,
    #[doc(hidden)]
    pub warm: &'a mut Warm,
}

impl Rows<'_> {
    pub fn push(&mut self, row: Row) { self.output.push(row); }

    #[doc(hidden)]
    pub fn lock(&mut self, mut row: Row, correction: f32) {
        row.compliance = JOINT_COMPLIANCE;
        row.position_target = Some(correction);
        self.structural(row);
    }

    fn structural(&mut self, mut row: Row) {
        row.impulse = self.warm.impulses[self.warm.count];
        self.warm.count += 1;
        self.push(row);
    }

}

#[doc(hidden)]
pub fn cross_axis(a: Vec3, b: Vec3, min_sine: f32, fallback: impl FnOnce() -> Vec3) -> (Vec3, f32) {
    let cross = a.cross(b);
    let sine = cross.length();
    let axis = if sine > min_sine { cross / sine } else { fallback() };
    (axis, sine.atan2(a.dot(b)))
}

// In both 0.747 driven-joints takes, projection of Y1 into A0's YZ plane
// tracked CurrentAngle within 0.00002 degrees even while the joint was disabled.
#[doc(hidden)]
pub fn angle(reference: Mat3, other: Mat3) -> f32 {
    other.y_axis.dot(reference.z_axis).atan2(other.y_axis.dot(reference.y_axis))
}

#[doc(hidden)]
pub fn position(frames: [Pose; 2]) -> f32 {
    (frames[1].pos - frames[0].pos).dot(frames[0].rot.x_axis)
}
