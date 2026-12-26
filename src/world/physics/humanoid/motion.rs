//! Legacy actuator responses measured on the synthetic R6 and R15 rigs in Studio 0.747.
use glam::Vec3;
use super::WalkInput;

/// standing-dimensions: either R6 leg can set the height. The R15 fixture's leg lengths
/// did not affect clearance; its positive HipHeight was measured for roots 1–4 studs tall.
pub fn clearance(root_height: f32, hip: f32, legs: [f32; 2]) -> f32 {
    root_height * 0.5 + legs[0].max(legs[1]) + hip
}

// Motors::emit uses this measured deadband for retaining suspension and
// this vertical speed for pairing yaw on a level support (yaw-height-cadence).
pub(super) const SUPPORT_SLOP: f32 = 0.00001;
pub(super) const REST_SPEED: f32 = 0.0001;

// traction-inertia: the measured coefficient was unchanged at all three
// Workspace gravities. Traction always uses the standard gravitational scale.
const TRACTION_GRAVITY: f32 = 196.2;

pub(super) fn traction(friction: f32, mass: f32) -> f32 { friction * mass * TRACTION_GRAVITY }

pub(super) fn turn_decay(dt: f32) -> [f32; 2] {
    [dt, 2.0 * dt].map(crate::world::gravity::physical_spin_damping)
}

/// standing-height: after the first moving sample, this spring fits the 1-, 2- and
/// 4-stud raises within 0.000006 stud per recorded interval (four 0.747 traces).
pub fn support_speed(error: f32, relative: f32, dt: f32) -> f32 {
    relative + spring_acceleration(error, relative) * dt
}

pub(super) fn spring_acceleration(error: f32, relative: f32) -> f32 { 3000.0 * error - 110.0 * relative }

pub fn touchdown_speed(error: f32, relative: f32, dt: f32) -> f32 {
    relative + spring_acceleration(error, relative).max(-150.0 * relative) * dt
}

/// height-down: on a retained floor, dropping the setting pulled both supported rigs
/// down. At zero gravity the terminal speeds were -10.909 for T=4 and -8.1818 for T=3.
pub(super) fn lowering_speed(error: f32, velocity: f32, target: f32, gravity: f32, dt: f32) -> f32 {
    let acceleration = spring_acceleration(error.max(-0.1 * target), velocity);
    velocity + acceleration.min(-gravity) * dt
}

/// support-return-boundary and velocity-rounding: compare accelerations before
/// integrating. At 6.923079013824463 stud/s the spring equalled the stopping
/// acceleration at five masses. Multiplying the velocity by 240 changes the tie.
pub(super) fn pulls_down(error: f32, velocity: f32, target: f32, dt: f32) -> bool {
    spring_acceleration(error.max(-0.1 * target), velocity) <= -(velocity / dt)
}

/// walking and jump-arc/air-stop: the small-error velocity gain is 0.625 at 240 Hz.
/// Saturated air braking is 143 studs/s²; the floor limit varies with contact friction.
pub fn drive_speed(current: Vec3, target: Vec3, acceleration: f32, dt: f32) -> Vec3 {
    let correction = (target - current) * (150.0 * dt).min(1.0);
    current + correction.clamp_length_max(acceleration * dt)
}

pub const AIR_ACCELERATION: f32 = 143.0;

/// rig-comparison and both corner walks: AutoRotate holds the signed error for a
/// scheduler frame. On a level floor a 90-degree turn used 120 Hz and the
/// 122–180-degree turns used 240 Hz for at least 60 fine ticks in the high-turn sweeps.
#[derive(Clone, Copy, Default)]
pub struct Turning {
    frame: Option<u64>,
    error: f32,
    paired_speed: Option<f32>,
    pub fine_ticks: u8,
    fine: bool,
}

impl Turning {
    #[doc(hidden)]
    pub fn snapshot(self) -> [u32; 6] {
        let frame = self.frame.unwrap_or(u64::MAX);
        [frame as u32, (frame >> 32) as u32, self.error.to_bits(), self.paired_speed.map_or(u32::MAX, f32::to_bits),
            self.fine_ticks.into(), self.fine.into()]
    }

    fn select_rate(&mut self, frame: u64, angle: f32, paired: bool) {
        if self.frame != Some(frame) {
            self.frame = Some(frame);
            self.error = angle;
            if paired && !self.fine && Self::sharp(angle) {
                self.fine = true;
                self.fine_ticks = 60;
                self.paired_speed = None;
            }
        }
        // A second turn held the high rate without restarting its quarter-second
        // minimum. In a normal-clock reversal the 60th tick fell inside the frame.
        if self.fine_ticks == 0 && !Self::sharp(self.error) { self.fine = false; }
    }

    pub fn paired_on_floor(&mut self, frame: u64, angle: f32) -> bool {
        self.select_rate(frame, angle, true);
        !self.fine
    }

    pub fn speed(&mut self, frame: u64, angle: f32, spin: f32, dt: f32, paired: bool, decay: [f32; 2]) -> f32 {
        self.select_rate(frame, angle, paired);
        let paired = paired && !self.fine;
        self.fine_ticks = self.fine_ticks.saturating_sub(1);
        if let Some(held) = self.paired_speed.take() && paired { return held; }
        let h = if paired { 2.0 * dt } else { dt };
        let speed = decay[usize::from(paired)] * spin + (800.0 * self.error - 100.0 * spin) * h;
        self.paired_speed = paired.then_some(speed);
        speed
    }

    pub fn reset(&mut self) { *self = Self::default(); }

    pub fn has_heading(&self) -> bool { self.frame.is_some() }

    pub fn can_skip_straight(&self) -> bool {
        !self.fine && self.fine_ticks == 0 && self.error == 0.0 && self.paired_speed.is_none_or(|v| v.to_bits() == 0)
    }

    pub fn skip_straight(&mut self, ticks: usize) {
        // A straight, upright rider still consumes its 120 Hz pair. Preserve the
        // phase so a direction change on the next frame sees the same held speed.
        if ticks % 2 == 1 { self.paired_speed = self.paired_speed.is_none().then_some(0.0); }
    }

    fn sharp(angle: f32) -> bool {
        // Both signs were paired through 121.75 degrees and single at 122 degrees.
        angle.abs() >= 122.0_f32.to_radians() - f32::EPSILON
    }
}

/// upright-response: both rigs corrected pitch and roll at 240 Hz. An 8-degree
/// pitch from rest gave -5.770809 rad/s on the floor and -4.663697 in freefall
/// after four ticks. In upright-diagonal, an isotropic rig spinning at 80 rad/s
/// about (X+Z)/sqrt(2) slowed to 13.28632 in four air ticks. The limit is on
/// angular acceleration magnitude. Truss trials measured the ground stiffness.
pub(super) fn upright_speed(tilt: Vec3, spin: Vec3, supported: bool, dt: f32, decay: f32) -> Vec3 {
    let stiffness = if supported { 7000.0 } else { 5000.0 };
    let spin = Vec3::new(spin.x, 0.0, spin.z);
    let acceleration = (tilt * stiffness - spin * 100.0).clamp_length_max(4000.0);
    spin * decay + acceleration * dt
}

/// slopes-steps: at 15, 30, 40 and 45 degrees the uphill speed along the surface
/// was WalkSpeed, leaving WalkSpeed * cos(incline) horizontally. The limit includes equality.
pub fn walk_velocity(walk: WalkInput, speed: f32, normal: Vec3, slope_cos: f32) -> Vec3 {
    let flat = walk.scaled().with_y(0.0);
    if normal.y <= 0.0 || flat == Vec3::ZERO { return Vec3::ZERO; }
    if normal == Vec3::Y { return walk.velocity(speed).with_y(0.0); }
    let rise = -flat.dot(normal);
    if normal.y < slope_cos - f32::EPSILON && rise > 0.0 {
        // Remove the uphill component while preserving lateral movement.
        let across = Vec3::Y.cross(normal).normalize_or_zero();
        return across * flat.dot(across) * speed;
    }
    Vec3::new(flat.x, rise / normal.y, flat.z).normalize_or_zero() * (speed * flat.length().min(1.0))
}

/// jump-arc and jump-gravity: the default power launches at 53, and height mode
/// follows sqrt(2gh). Gravity resumes on subsequent substeps.
pub fn launch_speed(power_mode: bool, setting: f32, gravity: f32) -> f32 {
    if power_mode { setting.max(0.0) * 1.06 } else { (2.0 * gravity.max(0.0) * setting.max(0.0)).sqrt() }
}
