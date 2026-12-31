use glam::Vec3;
use crate::InstanceId;
use super::{body::{Bodies, BodyId}, events::Events, island::Islands};

#[doc(hidden)]
pub use r_engine_solver::world::physics::sleep::in_solver;
#[doc(hidden)]
pub use r_engine_kinds::world::physics::sleep::in_kinds;
pub(crate) use in_solver::Rest;
pub(crate) use in_kinds::LINEAR;
use in_kinds::{ACCELERATION, CONTACT_QUIET_TIME, FREE_QUIET_TIME, NONE, RIM, Support};
// The spin limit holds at the corner of the part's box, for a ball too (Studio 0.751, automation/client/zz_rim: cubes of 1 to 8
// studs, a plate, a rod, a slab, a wedge, cylinders and balls all stop at 0.42 studs/s there).
const BALL_CORNER: f32 = 1.732_050_8;
// It is a running average of that speed that is tested, which starts at 0 when the body wakes: a new spin of 0.48 studs/s sleeps
// after 32 frames and one of 0.485 only once it has slowed to 0.42, a glider given a spin of 1.2 sleeps 5 frames later, and a
// block that spun at 12 for two seconds and is slowed to 0.05 stays awake 1.13 s more (Studio 0.751, automation/client/zz_rim_start,
// zz_rim_high and zz_land_sleep; this time puts 93 such stops within 3 frames of the recordings on average).
// It is the spin itself that is averaged, with its direction, and how fast it changes has no limit (Studio 0.751,
// studio_physics_align_orientation_large): cubes of 2 and 8 studs pushed at up to 1.4 studs/s² there, free, on a floor or on a
// hinge, sleep after 0.52 s though they still speed up, and at 1.6 they never do. Cubes of 10 to 40 studs that a soft
// AlignOrientation shakes to and fro at 0.5 to 1.4 studs/s sleep after 1.5 to 2.2 s.
const SPIN_AVERAGE_TIME: f32 = 0.245;
// Studio 0.751, api_align_scale, api_align_edges and api_align_stops. For a cube in
// zero gravity returning to a fixed orientation, doubling its side added about
// 0.21 s to its stop. It stopped on a slower correction, even after the spins
// in opposite directions averaged out. Estimate both limits in corner speeds.
const TURN_AVERAGE_TIME: f32 = 0.31;
const TURN_QUIET_TIME: f32 = 0.2;
// Through a reversal a low speed lasts less than a step. Empirical allowance for
// the change since the preceding sample (api_align_stops, responses 70 to 165).
const TURN_CORNER_SPEED: f32 = 0.40;
const TURN_CHANGE: f32 = 1.0 / 16.0;
// A body that nothing touches or holds needs that long awake, but only its last five frames quiet (the same recordings).
const FREE_SPELL: f32 = 19.0 / 240.0;
// Studio 0.751, zz_movers_limit: a motor or a distant goal lets a part sleep at 0.015 studs/s but not 0.02,
// and at a corner speed of 0.0173 but not 0.026. Weak drives give the same cutoffs with the spin averaged.
// zz_movers_near: at response 5 a part stopped within 0.010 studs or about 0.002 radians of the goal,
// still moving faster than those limits during the preceding half second. Approximate arrival by those distances.
const DRIVEN_SCALE: f32 = 1.0 / 20.0;
pub(super) const POSITION_TOLERANCE: f32 = 0.01;
pub(super) const ANGLE_TOLERANCE: f32 = 0.002;
// Four ticks of 240 Hz, and a little for the rounding of the frames' lengths.
const LONGEST_STEP: f32 = 4.2 / 240.0;

#[derive(Default)]
#[doc(hidden)]
pub struct Sleep {
    group: Vec<BodyId>,
    head: Vec<BodyId>,
    next: Vec<BodyId>,
    supports: Vec<Support>,
    #[doc(hidden)]
    pub changed: Vec<BodyId>,
}

impl Sleep {
    pub fn reserve(&mut self, count: usize) {
        if self.group.len() < count {
            self.group.resize(count, NONE);
            self.head.resize(count, NONE);
            self.next.resize(count, NONE);
            self.supports.resize(count, Support::EMPTY);
            self.changed.reserve(count.saturating_sub(self.changed.len()));
        }
    }

    pub fn sleeping(&self, id: BodyId) -> bool { self.group[id] != NONE }

    /// Puts one awake assembly to sleep by itself.
    #[doc(hidden)]
    pub fn sleep_assembly(&mut self, bodies: &mut Bodies, id: BodyId) {
        debug_assert!(!self.sleeping(id));
        self.group[id] = id;
        self.head[id] = id;
        self.next[id] = NONE;
        self.changed.push(id);
        self.attach_rider(bodies, id);
        bodies.notice(id, super::rows::BodyChangeKind::Slept);
    }

    pub fn wake(&mut self, bodies: &mut Bodies, id: BodyId, events: &mut Events) -> bool {
        let root = self.group[id];
        bodies.meta[id].rest.quiet = 0.0;
        let mut woke = root != NONE;
        if woke { self.release(bodies, root, false, None, events); }
        while self.supports[id].first != NONE {
            let rider = self.supports[id].first;
            let group = self.group[rider];
            debug_assert_ne!(group, NONE);
            self.release(bodies, group, false, None, events);
            woke = true;
        }
        woke
    }

    pub fn recheck(&mut self, bodies: &mut Bodies, id: BodyId, events: &mut Events) -> bool {
        let group = self.group[id];
        if group == NONE { return false; }
        self.release(bodies, group, true, None, events);
        true
    }

    pub fn gravity_changed(&mut self, bodies: &mut Bodies, world: InstanceId, first: usize, events: &mut Events) -> bool {
        let mut changed = false;
        for root in 0..self.head.len() {
            if self.head[root] != NONE && bodies.meta[root].world == world {
                // A rebalanced support can stay asleep on this same step (Studio sleep-writes).
                // On an acknowledged 60 Hz clock, both roles took 30 half steps before the
                // last half step shared a frame with a coarse one. Ordinary-clock server takes
                // also used a finer wake grade. The role itself does not select it.
                let change = super::rows::RateChange { tick: first.saturating_add(62), before: 2 };
                self.release(bodies, root, true, Some(change), events);
                changed = true;
            }
        }
        changed
    }

    fn release(&mut self, bodies: &mut Bodies, root: BodyId, keep_quiet: bool, rate_change: Option<super::rows::RateChange>, events: &mut Events) {
        let mut current = self.head[root];
        self.head[root] = NONE;
        while current != NONE {
            self.detach_rider(current);
            self.group[current] = NONE;
            bodies.meta[current].recheck = keep_quiet;
            bodies.meta[current].rate_change = rate_change;
            if !keep_quiet { bodies.meta[current].rest = Rest::default(); }
            bodies.meta[current].prepared = false;
            bodies.activate(current);
            events.woke(&bodies.parts[bodies.meta[current].parts.clone()]);
            self.changed.push(current);
            bodies.notice(current, super::rows::BodyChangeKind::Woke);
            current = self.next[current];
        }
    }

    /// Put every awake body of each quiet island to sleep.
    pub fn put_quiet_islands_to_sleep(&mut self, bodies: &mut Bodies, islands: &mut Islands) -> bool {
        let mut changed = false;
        for &id in &bodies.awake {
            let root = islands.root(id);
            if islands.quiet[root] {
                self.group[id] = root;
                self.changed.push(id);
                self.next[id] = self.head[root];
                self.head[root] = id;
                self.attach_rider(bodies, id);
                if bodies.observed {
                    bodies.changes.push(super::rows::BodyChange { body: id, root: bodies.meta[id].root, kind: super::rows::BodyChangeKind::Slept });
                }
                bodies.velocity.linear[id] = Vec3::ZERO;
                bodies.velocity.spin[id] = Vec3::ZERO;
                changed = true;
            }
        }
        changed
    }

    fn attach_rider(&mut self, bodies: &Bodies, rider: BodyId) {
        let Some(floor) = bodies.meta[rider].support.filter(|&id| bodies.inv_mass[id] == 0.0) else { return };
        let first = self.supports[floor].first;
        if first != NONE { self.supports[first].previous = rider; }
        self.supports[rider].floor = floor;
        self.supports[rider].next = first;
        self.supports[floor].first = rider;
    }

    fn detach_rider(&mut self, rider: BodyId) {
        let link = self.supports[rider];
        if link.floor == NONE { return; }
        if link.previous == NONE { self.supports[link.floor].first = link.next; }
        else { self.supports[link.previous].next = link.next; }
        if link.next != NONE { self.supports[link.next].previous = link.previous; }
        self.supports[rider] = Support { first: link.first, ..Support::EMPTY };
    }

    pub fn finish(&mut self, bodies: &mut Bodies, islands: &mut Islands, dt: f32, gravity: Vec3) -> bool {
        let share = 1.0 - (-dt / SPIN_AVERAGE_TIME).exp();
        let turn_share = 1.0 - (-dt / TURN_AVERAGE_TIME).exp();
        for &id in &bodies.awake {
            let m = &mut bodies.meta[id];
            let (v, w) = (bodies.velocity.linear[id], bodies.velocity.spin[id]);
            let dv = (v - m.last_linear).length();
            // Studio 0.747 unsupported-drift, two client takes: 0.2 studs/s and 0.2 rad/s
            // stopped at frame 34 after release at frame 3, with either CanCollide value.
            let free_rest = gravity == Vec3::ZERO;
            let corner = if matches!(m.flight_shape, super::FlightShape::Ball) { m.radius * BALL_CORNER } else { m.radius };
            m.rest.awake += dt;
            let turning = std::mem::take(&mut m.rest.turning) && free_rest && !m.contact;
            // The first step can span both the fine starts and an entire coarse
            // interval. The final speed alone misses how far it turned there.
            let sampled = if turning && m.first && dt > 0.0 {
                let turn = bodies.rot[id] * m.start_rot.conjugate();
                (if turn.w < 0.0 { -turn } else { turn }).to_scaled_axis() / dt
            } else { w };
            m.rest.spin += (sampled * corner - m.rest.spin) * if turning { turn_share } else { share };
            // A body that steps at 60 Hz has frames without a step of its own, and what touches or holds it isn't sampled in them: it is
            // not free there. They count as quiet when the step before them was, and its island waits for the next one. One let go to be
            // looked at again (recheck: a new gravity or size) has no such frames: its quiet time is from before, and it may be
            // starting to fall.
            let driven = std::mem::take(&mut m.rest.driven);
            let jointed = std::mem::take(&mut m.rest.jointed);
            m.rest.tied = if m.contact || m.constrained || jointed { LONGEST_STEP } else if m.through == 0 { m.rest.tied - dt } else { 0.0 };
            let free = free_rest && m.rest.tied <= 0.0;
            if m.through == 0 && !m.contact && !m.constrained && m.rest.tied > 0.0 && !m.recheck && !m.held && dv < ACCELERATION * dt {
                if m.rest.quiet > 0.0 { m.rest.quiet += dt; }
                let root = islands.root(id);
                islands.quiet[root] = false;
                continue;
            }
            // (what touches a floor or hangs in a joint waits the whole time once its average is low: with a hinge, a ball socket and on a
            // floor without friction a new spin of 0.43 to 0.48 sleeps after 32 frames too, and one of 0.5 only once it has slowed: Studio
            // 0.751, automation/client/zz_rim_held. A block a drive turns slowly to its goal still turns 0.6 s after its corner is under
            // 0.42 studs/s: studio_physics_align_orientation_small_turns)
            let balanced = !m.recheck || (bodies.pos[id] - m.start).length_squared() <= (LINEAR * dt).powi(2);
            // The change is a whole step's, however short the frame it falls in. What lies on a floor keeps a last trace of the gravity of
            // its step, so between a step of four ticks and one of a single tick it changes by the longer one's. Only the straight speed
            // has such a limit: a spin may grow or turn round as fast as it likes while its average is low (SPIN_AVERAGE_TIME).
            let step = dt.max(m.clock().stride as f32 / 240.0);
            let longer = step.max(std::mem::replace(&mut m.rest.step, step));
            let rest = balanced && !m.held && (m.contact || m.constrained || free_rest) && v.length_squared() < LINEAR * LINEAR
                && m.rest.spin.length() < RIM && dv < ACCELERATION * longer;
            m.rest.quiet = if rest { m.rest.quiet + dt } else { 0.0 };
            let root = islands.root(id);
            // A drive can delay sleep at the end of the quiet spell. It need not restart the clock on arrival.
            if driven && (v.length_squared() >= (LINEAR * DRIVEN_SCALE).powi(2) || m.rest.spin.length_squared() >= (RIM * DRIVEN_SCALE).powi(2)) {
                islands.quiet[root] = false;
                continue;
            }
            islands.quiet[root] &= if turning {
                let speed = w + (w - m.last_spin) * TURN_CHANGE;
                m.rest.awake >= FREE_QUIET_TIME && m.rest.quiet >= TURN_QUIET_TIME
                    && speed.length_squared() * (corner * corner) < TURN_CORNER_SPEED * TURN_CORNER_SPEED
            } else if free { m.rest.awake >= FREE_QUIET_TIME && m.rest.quiet >= FREE_SPELL }
                else { m.rest.quiet >= if m.contact { CONTACT_QUIET_TIME } else { FREE_QUIET_TIME } };
        }
        self.put_quiet_islands_to_sleep(bodies, islands)
    }
}

