use glam::{Mat3, Quat};
use super::super::rows::Row;
use super::{Pair, Rows, angle, position};
use super::super::sleep::{ANGLE_TOLERANCE, POSITION_TOLERANCE};

#[doc(hidden)]
pub use r_engine_solver::world::physics::constraints::drive::in_solver;
pub(crate) use in_solver::Drive;
use in_solver::wrapped;

#[derive(Clone, Copy, PartialEq)]
#[doc(hidden)]
pub struct Limits {
    #[doc(hidden)]
    pub lower: f32,
    #[doc(hidden)]
    pub upper: f32,
    #[doc(hidden)]
    pub restitution: f32,
}

impl Limits {
    fn value(&self, at: &Coordinate) -> f32 {
        if at.angular {
            let mid = 0.5 * (self.lower + self.upper);
            mid + wrapped(at.value - mid)
        } else { at.value }
    }

    pub fn emit(&self, at: &Coordinate, pair: &Pair, rows: &mut Rows<'_>) {
        if at.angular && self.upper - self.lower >= std::f32::consts::TAU { return; }
        let value = self.value(at);
        if self.upper == self.lower {
            let mut row = at.row;
            row.position_target = Some(pair.correction(value - self.lower, at.angular));
            rows.push(row);
        } else if value >= self.upper {
            Self::stop(at, pair, value - self.upper, 1.0, self.restitution, rows);
        } else if value <= self.lower {
            Self::stop(at, pair, self.lower - value, -1.0, self.restitution, rows);
        }
    }

    pub fn stop(at: &Coordinate, pair: &Pair, excess: f32, sign: f32, restitution: f32, rows: &mut Rows<'_>) {
        let mut row = at.row;
        // Studio 0.747, servo-and-stops: rebounds on either rotated stop were
        // 0.49998–0.50000 of approach speed at restitution .5. In driven-joints
        // the hinge rested at 30.294 degrees and the slider at 1.00000072 stud.
        row.target = -sign * restitution * (sign * pair.velocity(&row)).max(0.0);
        if sign > 0.0 { row.max_impulse = 0.0; } else { row.min_impulse = 0.0; }
        row.position_target = Some(if at.angular {
            // Studio 0.747, servo-and-stops: the sine of the error beyond one degree
            // predicted twelve held-out hinge corrections within 4.52e-6 rad. The
            // cylindrical stop, socket cone and twist, and universal cone follow it too.
            let error = (excess - 1.0_f32.to_radians()).clamp(0.0, std::f32::consts::FRAC_PI_2);
            pair.angular_correction(-sign * 0.999331 * error.sin())
        } else {
            // Studio 0.747, rotated prismatic stops: an overrun of 0.03333 stud
            // rebounded without pose correction. After subtracting 0.05 stud,
            // two independent captures recovered 0.699216 and 0.699230 of the excess.
            -sign * 0.69922 * (excess - 0.05).max(0.0) / pair.dt
        });
        rows.push(row);
    }
}

#[doc(hidden)]
pub struct Coordinate {
    #[doc(hidden)]
    pub row: Row,
    #[doc(hidden)]
    pub value: f32,
    #[doc(hidden)]
    pub angular: bool,
}

/// The speed a servo asks for `error` short of its goal, at most `maximum`: critically damped, as sharp as `response`.
pub(super) fn servo_command(pair: &Pair, speed: f32, mut error: f32, maximum: f32, response: f32) -> f32 {
    let mut command = speed;
    // Studio 0.747, driven-joints: four 1/240-s controller updates
    // predicted both R=45 servos within 0.00080% RMS acceleration.
    // The physical step advances at the final command.
    // Studio 0.749, s23 jc_hServo: this also reproduces all 14
    // physical starts within 2.4e-7 rad/s, including the two
    // unsaturated coarse commands of 1.929827 and 1.690088 rad/s.
    let h = pair.dt / pair.ticks as f32;
    for _ in 0..pair.ticks {
        let acceleration = 0.25 * response * response * error - response * command;
        error += h * command;
        command += h * acceleration;
    }
    command.clamp(-maximum, maximum)
}

impl Coordinate {
    /// The line between the two attachments: its length, and the row along it, positive apart.
    pub fn between(pair: &Pair) -> Self {
        let gap = pair.gap();
        let value = gap.length();
        let axis = if value > 1e-6 { gap / value } else { pair.frames[0].rot.x_axis };
        Self { row: pair.point_row(axis), value, angular: false }
    }

    pub fn slide(pair: &Pair) -> Self {
        Self { row: pair.rail_row(pair.frames[0].rot.x_axis), value: position(pair.frames), angular: false }
    }

    pub fn angle(pair: &Pair, reference: Mat3) -> Self {
        Self { row: pair.angular(reference.x_axis), value: angle(reference, pair.frames[1].rot), angular: true }
    }

    pub fn twist(pair: &Pair) -> Self {
        let [a, b] = pair.frames.map(|frame| frame.rot);
        let rotation = Quat::from_mat3(&(a.transpose() * b));
        let value = wrapped(2.0 * rotation.x.atan2(rotation.w));
        // Studio 0.747, articulation-frames: the isolated lower twist impact at
        // frame 35 changed spin by (2.523,-0.279,1.341), along Attachment1.X.
        Self { row: pair.angular(b.x_axis), value, angular: true }
    }

    pub fn drive(&self, pair: &Pair, drive: Drive, limits: Option<Limits>, rows: &mut Rows<'_>) {
        let mut row = self.row;
        let speed = pair.velocity(&row);
        let (command, effort, driven) = match drive {
            Drive::Free => (0.0, 0.0, false),
            Drive::Motor { velocity, effort, acceleration } => {
                // Studio 0.747, driven-joints: a 1.5 acceleration cap gave 1.49999
                // in both units. Two free cubes share a 4 rad/s command as -2,+2.
                let delta = acceleration * pair.dt;
                (speed + (velocity - speed).clamp(-delta, delta), effort, velocity != 0.0)
            }
            Drive::Servo { goal, effort, speed: maximum, response } => {
                let error = match limits {
                    Some(bounds) => goal.clamp(bounds.lower, bounds.upper) - bounds.value(self),
                    None if self.angular => wrapped(goal - self.value),
                    None => goal - self.value,
                };
                (servo_command(pair, speed, error, maximum, response), effort, error.abs() > if self.angular { ANGLE_TOLERANCE } else { POSITION_TOLERANCE })
            }
        };
        if effort > 0.0 {
            let budget = effort * pair.dt;
            row.min_impulse = -budget;
            row.max_impulse = budget;
            row.target = command;
            row.driven = driven;
            rows.push(row);
        }
        if let Some(bounds) = limits { bounds.emit(self, pair, rows); }
    }
}
