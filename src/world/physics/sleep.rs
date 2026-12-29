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
const SPIN_AVERAGE_TIME: f32 = 0.245;
// A body that nothing touches or holds needs that long awake, but only its last five frames quiet (the same recordings).
const FREE_SPELL: f32 = 19.0 / 240.0;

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
        for &id in &bodies.awake {
            let m = &mut bodies.meta[id];
            let (v, w) = (bodies.velocity.linear[id], bodies.velocity.spin[id]);
            let dv = (v - m.last_linear).length();
            let dw = (w - m.last_spin).length() * m.radius;
            // Studio 0.747 unsupported-drift, two client takes: 0.2 studs/s and 0.2 rad/s
            // stopped at frame 34 after release at frame 3, with either CanCollide value.
            let free_rest = gravity == Vec3::ZERO;
            let free = free_rest && !m.contact && !m.constrained;
            let corner = if matches!(m.flight_shape, super::FlightShape::Ball) { m.radius * BALL_CORNER } else { m.radius };
            let spin = w.length() * corner;
            m.rest.awake += dt;
            m.rest.spin += (spin - m.rest.spin) * share;
            // A 60 Hz body can go three 240 Hz frames without a contact or drive sample.
            // Keep its quiet time but wait for the next solve before sleeping its island. One let go to be looked at again (recheck: a new
            // gravity or size) has no such frames: its quiet time is from before, and it may be starting to fall.
            if m.settling_turn && !m.recheck && m.pair_epoch == bodies.pair_epoch && m.through == 0 && !m.held && dv == 0.0 && dw == 0.0 {
                if m.rest.quiet > 0.0 { m.rest.quiet += dt; }
                let root = islands.root(id);
                islands.quiet[root] = false;
                continue;
            }
            // (what touches a floor or hangs in a joint waits the whole time once either speed is low: with a hinge, a ball socket and on a
            // floor without friction a new spin of 0.43 to 0.48 sleeps after 32 frames too, and one of 0.5 only once it has slowed: Studio
            // 0.751, automation/client/zz_rim_held. One slowed from a fast spin waits 0.4 to 1.1 s for its average there, not followed)
            let spin = if free { m.rest.spin } else { m.rest.spin.min(spin) };
            let balanced = !m.recheck || (bodies.pos[id] - m.start).length_squared() <= (LINEAR * dt).powi(2);
            // Studio 0.751, studio_physics_align_orientation_sleep: both reaction partners and
            // the supported cubes stop. A reversal can rock a cube on its floor, changing the
            // centre speed along with the rim speed. Allow only that small contact response.
            // Not of a body let go to be looked at again: a drive that no longer holds it lets it tip as slowly as a last turn.
            let turn = m.constrained && m.settling_turn && !m.recheck;
            let rocking = turn && m.contact && dv <= dw + ACCELERATION * dt;
            let rest = balanced && !m.held && (m.contact || m.constrained || free_rest) && v.length_squared() < LINEAR * LINEAR
                && spin < RIM && (dv < ACCELERATION * dt || rocking) && (dw < ACCELERATION * dt || turn);
            m.rest.quiet = if rest { m.rest.quiet + dt } else { 0.0 };
            let root = islands.root(id);
            islands.quiet[root] &= if free { m.rest.awake >= FREE_QUIET_TIME && m.rest.quiet >= FREE_SPELL }
                else { m.rest.quiet >= if m.contact { CONTACT_QUIET_TIME } else { FREE_QUIET_TIME } };
        }
        self.put_quiet_islands_to_sleep(bodies, islands)
    }
}

