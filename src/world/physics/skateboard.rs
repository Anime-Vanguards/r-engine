//! SkateboardPlatform's own force (spec/skateboard.md). Studio applies it to a board that is an assembly by itself,
//! as an acceleration that joins gravity in the same integration.
use glam::{Mat3, Quat, Vec3};


/// Throttle's force along the LookVector while the board's forward speed is below `DRIVE_SPEED`.
/// measure-movers/skateboard-floor, BoardThrottle (Studio 0.749 and 0.747): the 5.6-mass board gains
/// −4.48088 stud/s a frame against 1.4715 of kinetic friction, 357.14 stud/s² = 2000/5.6, on every residue.
const DRIVE_FORCE: f32 = 2000.0;
/// The drive stays off on a frame that starts at 40.33 or 40.39 stud/s forward and pushes at 38.86 and 38.92.
const DRIVE_SPEED: f32 = 40.0;
/// Steer's turn controller (measure-movers/skateboard-steer-air and -heavy, Studio 0.749 and 0.747, every take
/// identical): each solver step it pushes the spin about the board's UpVector toward a target turn rate with a torque of
/// 25000 per rad/s of difference, at most 25000. The density-5 and density-20 4x1x8 boards (inertia 1067 and 4267) follow
/// the same 25000 gain; a 2x1x4 board (inertia 9.33) overshoots every step and swings between +33.1 and -11.6 rad/s.
const STEER_GAIN: f32 = 25000.0;
const STEER_TORQUE: f32 = 25000.0;
const STEER_RAMP: f32 = 0.005;

/// The board's axes in its body frame, the Throttle read at the start of the frame and Steer's turn controller.
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Board {
    #[doc(hidden)]
    pub up: Vec3,
    #[doc(hidden)]
    pub look: Vec3,
    #[doc(hidden)]
    pub throttle: f32,
    #[doc(hidden)]
    pub steer: i32,
    /// The turn rate the controller aims for, about UpVector. None until Steer is first set to a value other than 0,
    /// and again once Steer 0 has walked it all the way back.
    #[doc(hidden)]
    pub turn: Option<f32>,
    /// Steps the ramp has taken: one more for each step with Steer, one fewer for each step with Steer 0.
    #[doc(hidden)]
    pub ramp: i32,
    /// Steer changed sign to a value other than 0 at the start of the last frame: the controller starts again this frame.
    #[doc(hidden)]
    pub restart: bool,
}

impl Board {
    pub fn steering(&self) -> bool { self.turn.is_some() }

    /// Advances the turn controller by one solver step of `h` seconds for the board turned by `rotation`, spinning at
    /// `spin` at the start of the step, and returns its angular impulse. Studio adds it after the step's spin damping.
    pub fn steer(&mut self, rotation: Mat3, spin: Vec3, h: f32) -> Option<Vec3> {
        let turn = self.turn.as_mut()?;
        match self.steer.signum() {
            // skateboard-steer-air-transitions Steer1To0Kick: Steer 0 at PH20 walks the target back from -0.0575 by 0.005
            // a step to -0.0175, and the step after takes no torque: the board coasts at -0.0249 rad/s, and a spin
            // given at PH60 decays as on a board that never steered.
            0 if self.ramp == 0 => {
                self.turn = None;
                return None;
            }
            0 => {
                self.ramp -= 1;
                let back = turn.signum() * -STEER_RAMP;
                *turn += back;
            }
            sign => {
                self.ramp += 1;
                *turn -= sign as f32 * STEER_RAMP;
            }
        }
        let up = rotation * self.up;
        let torque = (STEER_GAIN * (*turn - spin.dot(up))).clamp(-STEER_TORQUE, STEER_TORQUE);
        Some(up * (torque * h))
    }

    /// `steer` for a body that has turned by `turn` from `rotation` during a free flight.
    pub fn steer_in_flight(&mut self, rotation: Mat3, turn: Quat, spin: Vec3, h: f32) -> Option<Vec3> {
        let rotation = if turn == Quat::IDENTITY { rotation } else { Mat3::from_quat(turn) * rotation };
        self.steer(rotation, spin, h)
    }

    /// The board's acceleration in place of gravity `g`, with the body turned by `rotation`, moving at `linear`.
    ///
    /// measure-movers/skateboard-air (Studio 0.749, 4 residues, and 0.747): a free board falls at g along its
    /// own −UpVector plus 0.5·g, with no torque. Upright 1.5 g down, upside down 0.5 g up, on its side (1, −0.5)·g,
    /// nose down (0, −0.5, −1)·g, tilted 30° (0.5, −1.366)·g; the same for density 0.3 and 5, a 4×1×8 board and the
    /// default 4×1.2×2, and at Gravity 50 (skateboard-air-gravity-50). On a floor it presses with 1.5·m·g
    /// (skateboard-floor: a pushed board stops after 3.48 studs where a Part stops after 5.20).
    pub fn acceleration(&self, rotation: Mat3, g: Vec3, linear: Vec3, mass: f32) -> Vec3 {
        let up = rotation * self.up;
        let mut a = up * -g.length() + g * 0.5;
        if self.throttle != 0.0 {
            let look = rotation * self.look;
            if linear.dot(look) * self.throttle.signum() < DRIVE_SPEED * self.throttle.abs() {
                a += look * (DRIVE_FORCE * self.throttle / mass);
            }
        }
        a
    }
}
