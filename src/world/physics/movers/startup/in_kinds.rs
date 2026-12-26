//! What the crate `kinds` has of `world::physics::movers::startup`, which itself is in `engine`

use glam::Vec3;

#[doc(hidden)]
pub const DRIVE_GAIN: f32 = 0.9999944;
#[doc(hidden)]
pub const INITIAL_RELAXATION: f32 = 0.899991;

#[doc(hidden)]
pub fn sweep_count(dt: f32) -> i32 {
    14 + 6 * (240.0 * dt).round().clamp(1.0, 4.0) as i32
}

#[doc(hidden)]
pub fn initial_gyro_increment(request: Vec3, cap: Vec3, dt: f32, from_rest: bool) -> Vec3 {
    let rho = INITIAL_RELAXATION;
    let sweeps = sweep_count(dt);
    let tail = rho.powi(sweeps - 1);
    // Both Studio 0.747 gyro-startup-response captures gave the ordinary first-row
    // response on a fine or half step. On a coarse start from rest, signed one-degree
    // goals delivered .6715295 of the free angular increment at P=64/3000 and D=0..700.
    let equilibrium = if from_rest && sweeps == 38 {
        request * (0.6715295 / (1.0 - rho * tail))
    } else {
        request * DRIVE_GAIN
    };
    let first = ((1.0 + rho) * equilibrium).clamp(-cap, cap);
    (equilibrium - tail * (first - equilibrium)).clamp(-cap, cap)
}
