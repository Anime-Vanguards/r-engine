//! In both six-tick-birth FUZZ takes, seed 8 held its height during pairs of
//! force updates. Seed 163 used four separate advances when its sharp turn began.
use glam::Vec3;
use super::{BodyId, Rig, RUNNING, Step, floor::Observation};

#[doc(hidden)]
pub use r_engine_kinds::world::physics::humanoid::translation::in_kinds;
use in_kinds::FastWalk;
#[doc(hidden)]
pub use in_kinds::Opening;

#[derive(Default)]
#[doc(hidden)]
pub struct Groups {
    #[doc(hidden)]
    pub enabled: bool,
    #[doc(hidden)]
    pub riders: Vec<Rider>,
    #[doc(hidden)]
    pub qualified_tick: Option<usize>,
}

#[derive(Default)]
#[doc(hidden)]
pub struct Rider {
    open: Option<Opening>,
    #[doc(hidden)]
    pub closed: Option<Opening>,
    impulse_frame: Option<u64>,
    fast_walk: Option<FastWalk>,
    settling_after_resize: bool,
}

impl Groups {
    pub fn from_environment() -> Self {
        Self { enabled: crate::env_track::var(crate::env_track::Key::R_ENGINE_HUMANOID_PAIRED_TRANSLATION).as_deref() == Some("1"), ..Self::default() }
    }

    pub fn added(&mut self, count: usize) {
        if self.enabled { self.riders.resize_with(count, Rider::default); }
    }

    pub fn removed(&mut self, index: usize) {
        if index < self.riders.len() { self.riders.swap_remove(index); }
    }

    pub fn rider(&mut self, index: usize) -> Option<&mut Rider> { self.riders.get_mut(index) }
}

impl Rider {
    pub fn height_changed(&mut self, previous: f32, current: f32) {
        // The slow and sharp turn controls displaced the suspension by up to 0.2 stud.
        // The two standing-onset recordings selected different rates after a 0.25-stud
        // rise. Leave larger changes on their ordinary suspension until it settles.
        let rounding = f32::EPSILON * previous.abs().max(current.abs());
        if (current - previous).abs() > 0.2 + rounding { self.settling_after_resize = true; }
    }

    /// Returns the height for the spring and, on an isolated floor, whether
    /// walking permits paired yaw updates. A sharp turn may still request singles.
    pub fn sample(&mut self, step: &Step<'_>, body: BodyId, r: &mut Rig, observation: Option<Observation>,
        pose: super::Pose, velocity: Vec3) -> (f32, Option<bool>) {
        self.closed = None;
        let previous = self.open.take();
        let last_walk = self.fast_walk.take();
        let ordinary = (pose.pos.y, None);
        if step.incoming_impulse(body).is_some() { self.impulse_frame = Some(step.state.sched.frame); }
        let Some(observation) = observation else { return ordinary };
        let Some(s) = observation.floor else { return ordinary };
        let drive = r.drive;
        let moving_speed = velocity.with_y(0.0).length();
        let travel = moving_speed.max(drive.speed) * (2.0 * step.dt);
        if drive.state != RUNNING || !drive.can_support || r.launch_pending || r.saw_air || r.touchdown_brake
            || pose.rot.y_axis.y != 1.0 || s.normal != Vec3::Y || !observation.clear || observation.possible_ladder
            || observation.flat_margin <= travel || pose.pos.y - s.height > drive.material_reach(r.in_range)
            || !step.uncoupled(body) || step.inverse_mass(s.body) != 0.0
            || step.velocities(s.body) != (Vec3::ZERO, Vec3::ZERO) || self.impulse_frame == Some(step.state.sched.frame)
            || !step.adaptive_translation() { return ordinary; }
        if self.settling_after_resize {
            let error = drive.clearance - (pose.pos.y - s.height);
            let next = super::motion::support_speed(error, velocity.y, step.dt);
            let dt = 2.0 * step.dt;
            if pose.pos.y + dt * velocity.y != pose.pos.y || pose.pos.y + dt * next != pose.pos.y {
                return ordinary;
            }
            self.settling_after_resize = false;
        }
        let tick = step.fine_tick();
        let starts_pair = step.starts_translation_pair(body);
        // At WalkSpeed 21 the axis and diagonal goals reached 21, while the
        // normalized 26.565-degree goal rounded below it (walking-rate-endpoints).
        const FINE_SPEED: f32 = 21.0;
        let fast_goal = drive.walk.velocity(drive.speed).length() >= FINE_SPEED;
        let active = last_walk.filter(|w| w.body == body && w.root == drive.root && w.floor == s.part && w.next_tick == tick);
        // Both early stops and 24-to-16 changes held the first 60 ticks. On a
        // late change the next frame used two singles before its first pair.
        let minimum_end = match active {
            Some(w) if tick < w.minimum_end || fast_goal || moving_speed > FINE_SPEED || !starts_pair => Some(w.minimum_end),
            None if fast_goal => Some(tick + 60),
            _ => None,
        };
        self.fast_walk = minimum_end.map(|minimum_end| FastWalk { body, root: drive.root, floor: s.part, next_tick: tick + 1, minimum_end });
        let walk_pairs = self.fast_walk.is_none();
        let heading = drive.walk.direction.with_y(0.0).normalize_or_zero();
        if drive.rotates && heading != Vec3::ZERO {
            let forward = -pose.rot.z_axis;
            let angle = forward.cross(heading).y.atan2(forward.dot(heading));
            // A high turn keeps single position advances even on the HipHeight write itself.
            if !r.turning.paired_on_floor(step.state.sched.frame, angle) { return (pose.pos.y, Some(walk_pairs)); }
        }
        if !walk_pairs { return (pose.pos.y, Some(false)); }
        let centre = step.centre(body);
        // The intermediate ordinary pose stays visible to collisions. A change of
        // support, script pose, or coupled velocity abandons the open group.
        if let Some(open) = previous && open.continues(body, drive.root, s.part, tick, centre, velocity * step.dt) {
            self.closed = Some(open);
            return (open.root_y, Some(true));
        }
        if starts_pair {
            self.open = Some(Opening { body, root: drive.root, floor: s.part, closing_tick: tick + 1,
                centre, root_y: pose.pos.y });
        }
        (pose.pos.y, Some(true))
    }
}
