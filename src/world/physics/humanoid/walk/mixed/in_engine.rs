//! What the crate `engine` has of `world::physics::humanoid::walk::mixed`, which itself is in `motion`

use super::*;
use crate::dom::in_base::InstanceId;
use crate::world::physics::body::BodyId;
use crate::world::physics::humanoid::walk::in_engine::Runner;
use crate::world::physics::humanoid::walk::in_kinds::Walk;
use glam::Vec3;

#[derive(Debug, PartialEq)]
#[doc(hidden)]
pub struct Sample {
    #[doc(hidden)]
    pub connections: Vec<(InstanceId, [usize; 2])>,
    #[doc(hidden)]
    pub mask: u8,
    #[doc(hidden)]
    pub rows: Vec<([usize; 2], Option<InstanceId>, Vec<u32>)>,
    #[doc(hidden)]
    pub contacts: Vec<([usize; 2], Vec<u32>)>,
}

#[derive(Debug, PartialEq)]
#[doc(hidden)]
pub struct Tick {
    #[doc(hidden)]
    pub gathers: u64,
    #[doc(hidden)]
    pub escaped: bool,
    #[doc(hidden)]
    pub rider: bool,
    #[doc(hidden)]
    pub piece: bool,
    #[doc(hidden)]
    pub states: Vec<Vec<u32>>,
}


#[derive(Default)]
#[doc(hidden)]
pub struct Mixed {
    #[doc(hidden)]
    pub enabled: bool,
    /// Each walker qualifies on its own: beside other walkers that do not, beside other joints and movers, and with Touched
    /// listeners in the world (`R_ENGINE_WALK_EACH=0`: only beside loose bodies, with no other joint, mover or listener).
    #[doc(hidden)]
    pub each: bool,
    #[doc(hidden)]
    pub held: usize,
    #[doc(hidden)]
    pub poses: Vec<Walk>,
    #[doc(hidden)]
    pub floors: Vec<Option<BodyId>>,
    /// Each held rider's Humanoid and its place in the frame's results, by body.
    #[doc(hidden)]
    pub riders: Vec<Option<(crate::InstanceId, usize)>>,
    #[doc(hidden)]
    pub regions: Vec<Region>,
    #[doc(hidden)]
    pub blocked: Vec<bool>,
    #[doc(hidden)]
    pub obstacles: Vec<BodyId>,
    #[doc(hidden)]
    pub sensors: Vec<Option<(usize, f32, super::super::floor::Sensor)>>,
    #[doc(hidden)]
    pub screened: usize,
    #[doc(hidden)]
    pub released: usize,
    #[doc(hidden)]
    pub expected: Vec<(crate::InstanceId, [BodyId; 2])>,
    #[doc(hidden)]
    pub force: Option<(usize, usize)>,
    #[doc(hidden)]
    pub samples: Vec<Sample>,
    #[doc(hidden)]
    pub trace: Option<Vec<Tick>>,
}

impl Mixed {
    pub(crate) fn new() -> Self {
        Self {
            enabled: crate::env_track::var(crate::env_track::Key::R_ENGINE_WALK_MIXED).as_deref() != Some("0"),
            each: crate::env_track::var(crate::env_track::Key::R_ENGINE_WALK_EACH).as_deref() != Some("0"),
            ..Self::default()
        }
    }

    #[doc(hidden)]
    pub fn expect(&mut self, owner: crate::InstanceId, pair: [BodyId; 2]) {
        if self.held != 0 { self.expected.push((owner, pair)); }
    }

    #[doc(hidden)]
    pub fn floor(&self, id: BodyId) -> Option<BodyId> {
        if self.held != 0 { self.floors[id] } else { None }
    }

    #[doc(hidden)]
    pub fn reset(&mut self, n: usize) {
        self.floors.clear();
        self.floors.resize(n, None);
        self.riders.clear();
        self.riders.resize(n, None);
        self.sensors.clear();
        self.sensors.resize(n, None);
        self.regions.clear();
        self.obstacles.clear();
        if crate::testing::on() { self.released = 0; }
        self.expected.clear();
    }

    // Before the first gather, prepare has already predicted loose bodies'
    // sweeps. A rider's initial sensor footprint is contained in its complete
    // region. Reject overlaps here to avoid solving four ticks that cannot
    // be used. This is only a rejection: test the full region again below
    // and after every wake, even when the initial footprint was clear.
    #[doc(hidden)]
    pub fn screen(&mut self, b: &Bodies, frame: Frame<'_>, count: usize) {
        self.blocked.clear();
        self.blocked.resize(count, false);
        self.regions.sort_unstable_by(|a, b| a.bounds.lo.x.total_cmp(&b.bounds.lo.x));
        for (i, m) in b.meta.iter().enumerate() {
            if m.valid && !m.anchored && self.sensors[i].is_none() && b.shapes[m.shapes.clone()].iter().any(|c| c.collidable) {
                self.obstacles.push(i);
            }
        }
        self.block(b, frame, 0..self.obstacles.len());
        // Two riders whose sensors already reach each other's: each region holds its sensor's reach at the start, so both would be
        // blocked after predicting their frames (`R_ENGINE_WALK_SCREEN=0`: predict them anyway).
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if crate::env_track::cached(crate::env_track::Key::R_ENGINE_WALK_SCREEN, &ON, |v| v != Some("0")) {
            for (i, a) in self.regions.iter().enumerate() {
                for c in &self.regions[i + 1..] {
                    if c.bounds.lo.x > a.bounds.hi.x { break; }
                    if a.bounds.lo.z <= c.bounds.hi.z && c.bounds.lo.z <= a.bounds.hi.z && !Reach::columns_apart(b, &a.reach, &c.reach) {
                        self.blocked[a.index] = true;
                        self.blocked[c.index] = true;
                    }
                }
            }
        }
        if crate::testing::on() { self.screened += self.blocked.iter().filter(|&&blocked| blocked).count(); }
        self.regions.clear();
        self.obstacles.clear();
    }

    #[doc(hidden)]
    pub fn separate(&mut self, shapes: &Bodies, results: &[Runner]) {
        self.blocked.clear();
        self.blocked.resize(results.len(), false);
        for (index, r) in results.iter().enumerate() {
            self.regions.push(Region { index, bounds: r.region, reach: r.reach() });
            self.floors[r.motion.body] = Some(r.motion.floor);
        }
        self.regions.sort_unstable_by(|a, b| a.bounds.lo.x.total_cmp(&b.bounds.lo.x));
        for (i, a) in self.regions.iter().enumerate() {
            for b in &self.regions[i + 1..] {
                if b.bounds.lo.x > a.bounds.hi.x { break; }
                if a.bounds.lo.z <= b.bounds.hi.z && b.bounds.lo.z <= a.bounds.hi.z && !Reach::columns_apart(shapes, &a.reach, &b.reach) {
                    self.blocked[a.index] = true;
                    self.blocked[b.index] = true;
                }
            }
        }
    }

    // Every obstacle includes its sensor footprint, even if it is asleep:
    // another body's emission may wake it in this very gather.
    fn column(&self, b: &Bodies, i: BodyId, frame: Frame<'_>) -> Option<(Bounds, Bounds)> {
        let m = &b.meta[i];
        let pose = Pose { pos: b.pos[i], rot: b.rot_mat[i] };
        let mut bounds = Bounds::walker_column(b, i, pose)?;
        let dt = frame.dt;
        let (moved, spin) = if !m.prepared {
            // A sleeping obstacle can wake during emission. Its horizontal
            // displacement and spin are zero until the first solve.
            (Vec3::ZERO, Vec3::ZERO)
        } else if frame.schedule.slice == 0 {
            (m.predicted.moved, m.predicted.omega)
        } else {
            ((b.velocity.linear[i] + frame.gravity * dt) * dt, b.velocity.spin[i])
        };
        // Include rounding on both resting and moving columns. A wake in
        // a second gather must not introduce a new margin after emission.
        // Eight epsilons cover the two orders of adding sweep and margin.
        let scale = bounds.lo.abs().max(bounds.hi.abs()) + moved.abs() + Vec3::splat(m.radius);
        let pad = Vec3::splat(m.radius * (spin.length() * dt).min(2.0)) + scale * (8.0 * f32::EPSILON);
        bounds.lo += moved.min(Vec3::ZERO) - pad;
        bounds.hi += moved.max(Vec3::ZERO) + pad;
        if !moved.is_finite() || !bounds.lo.is_finite() || !bounds.hi.is_finite() { return None; }
        let body = bounds;
        if let Some((part, radius, _)) = self.sensors[i] {
            let p = pose.compose(b.part_pose[part]).pos;
            bounds = bounds.join(Bounds { lo: p - Vec3::splat(radius), hi: p + Vec3::splat(radius) });
        }
        Some((bounds, body))
    }

    #[doc(hidden)]
    pub fn block(&mut self, b: &Bodies, frame: Frame<'_>, range: std::ops::Range<usize>) {
        for &i in &self.obstacles[range] {
            let Some((other, body)) = self.column(b, i, frame) else {
                self.blocked.fill(true);
                return;
            };
            let reach = Reach { region: other, body, filter: Filter::of(b, i, self.sensors[i].map(|(_, _, sensor)| sensor)) };
            for r in &self.regions {
                let a = r.bounds;
                if a.lo.x > other.hi.x { break; }
                if a.hi.x >= other.lo.x && a.lo.z <= other.hi.z && a.hi.z >= other.lo.z && !Reach::columns_apart(b, &reach, &r.reach) {
                    self.blocked[r.index] = true;
                }
            }
        }
    }
}
