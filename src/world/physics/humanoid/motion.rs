//! Legacy actuator responses measured on the synthetic R6 and R15 rigs in Studio 0.747.


/// standing-height: after the first moving sample, this spring fits the 1-, 2- and
/// 4-stud raises within 0.000006 stud per recorded interval (four 0.747 traces).
#[doc(hidden)]
pub fn support_speed(error: f32, relative: f32, dt: f32) -> f32 {
    relative + spring_acceleration(error, relative) * dt
}

#[doc(hidden)]
pub fn spring_acceleration(error: f32, relative: f32) -> f32 { 3000.0 * error - 110.0 * relative }

/// The speed a tick on of a character `error` studs below its standing height, `target` studs above the floor. The spring brakes a rise
/// harder than gravity does, but not in the last twentieth of that height when the speed it leaves would carry the character there
/// all the same: then the character just coasts. (`depth` is where it is now, `error` what the spring has, held for two ticks at a time
/// for a player's own character.) (Studio 0.751: the ticks in motion/tests.rs, tools/parity/probes/loopback/studio_humanoid_stands_up.luau)
#[doc(hidden)]
pub fn rising_speed(error: f32, depth: f32, velocity: f32, target: f32, gravity: f32, dt: f32) -> f32 {
    let speed = support_speed(error, velocity, dt);
    if depth < 0.05 * target && speed * speed > 2.0 * gravity * depth { speed.max(velocity - gravity * dt) } else { speed }
}

/// What a Humanoid does in each of two ticks while a mover acts on its character (`pushed_change`).
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct Pushed {
    /// Its velocity change and its BodyForces' together: a tick's own is this less what those give the tick
    #[doc(hidden)]
    pub change: glam::Vec3,
    /// Whether either tick holds or pulls its height, rather than let it fall
    #[doc(hidden)]
    pub supports: bool,
}

/// rig-comparison and both corner walks: AutoRotate holds the signed error for a
/// scheduler frame. On a level floor a 90-degree turn used 120 Hz and the
/// 122–180-degree turns used 240 Hz for at least 60 fine ticks in the high-turn sweeps.
#[derive(Clone, Copy, Default)]
#[doc(hidden)]
pub struct Turning {
    frame: Option<u64>,
    error: f32,
    paired_speed: Option<f32>,
    #[doc(hidden)]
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

/// What the turning motor still takes of a frame's turn to the camera (humanoid.rs `face_camera`), which itself is whole at once: half
/// of it for the frame's ticks on a floor, none in the air or for a turn of up to 0.1 rad. After one tick from rest 5.75 degrees left
/// 0.1673 rad/s, 60 left 1.7453 and 179 left 5.2069, walking as standing, and 5.7 degrees nothing (parity/rui_rotation_type_4, _6).
#[doc(hidden)]
pub fn camera_turn(turn: f32, supported: bool) -> f32 {
    if supported && turn.abs() > 0.1 { 0.5 * turn } else { 0.0 }
}
