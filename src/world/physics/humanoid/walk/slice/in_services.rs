//! What the crate `services` has of `world::physics::humanoid::walk::slice`, which itself is in `engine`

use super::*;
use crate::world::physics::humanoid::walk::in_services::RunnerInServices as _;
use glam::Vec3;
use super::super::floor;

/// Methods of `Column` that need what only this crate and those above it have
pub(crate) trait ColumnInServices: ::core::marker::Sized {
    fn new(index: usize, r: &Rig, b: &Bodies) -> Option<(Self, usize)>;
}

impl ColumnInServices for Column {
    // All geometry and any floor rays of this rig fit in the horizontal
    // projection. Test both directions: another rig can stand on this one.
    fn new(index: usize, r: &Rig, b: &Bodies) -> Option<(Self, usize)> {
        let d = r.drive;
        let (_, i, part) = b.slot(d.root)?;
        if !super::super::eligible_body(b, i, r) || !matches!(d.state, super::super::RUNNING | super::super::super::JUMPING | super::super::super::FREEFALL | super::super::super::LANDED) {
            return None;
        }
        let pose = Pose { pos: b.pos[i], rot: b.rot_mat[i] };
        let root = pose.compose(b.part_pose[part]);
        let radius = super::super::sensor_radius(&d);
        let hull = Bounds::walker_column(b, i, pose)?;
        let bounds = hull.join(Bounds { lo: root.pos - Vec3::splat(radius), hi: root.pos + Vec3::splat(radius) });
        Some((Self { rider: Some(index), resting: false, bounds }, part))
    }
}

/// Methods of `Runner` that need what only this crate and those above it have
#[doc(hidden)]
pub trait RunnerInServices: ::core::marker::Sized {
    fn observation(&self, b: &Bodies, r: &Rig) -> Option<floor::Observation>;
}

impl RunnerInServices for super::super::Runner {
    // The isolated box is the sole surface in Footprint::sense. No other
    // geometry can supply a tread, wall or slope. The first tick has already
    // sampled the material, so this observation lasts only until emit.
    fn observation(&self, b: &Bodies, r: &Rig) -> Option<floor::Observation> {
        let piece = &b.shapes[self.platform];
        let pose = self.motion.pose.compose(self.root);
        let (point, _) = self.support(pose)?;
        let floor = floor::Surface { body: piece.body, part: piece.part, point, height: point.y,
            normal: Vec3::Y, friction: floor::walking_friction(piece.material), material: r.floor };
        let mut observation = floor::Observation { floor: Some(floor), clear: true, ..Default::default() };
        if r.sensor.pair_margin {
            let local = self.floor_local(pose.pos);
            observation.flat_margin = (self.half.x - local.x.abs()).min(self.half.z - local.z.abs())
                - floor::Footprint::radius(r.drive.size * 0.5);
        }
        Some(observation)
    }
}

/// Methods of `Slices` that need what only this crate and those above it have
#[doc(hidden)]
pub trait SlicesInServices: ::core::marker::Sized {
    fn separate(
        &mut self,
        b: &Bodies,
        rigs: &[Rig],
        loose: bool,
        frame: Frame<'_>,
        mixed: &super::super::mixed::Mixed,
    ) -> Option<bool>;
}

impl SlicesInServices for Slices {
    fn separate(&mut self, b: &Bodies, rigs: &[Rig], loose: bool, frame: Frame<'_>, mixed: &super::super::mixed::Mixed) -> Option<bool> {
        self.columns.clear();
        let mut can_wake = false;
        self.lanes.clear();
        self.lanes.resize(rigs.len(), Lane::Blocked);
        if loose {
            self.owners.clear();
            self.owners.resize(b.meta.len(), false);
        }
        for (index, r) in rigs.iter().enumerate() {
            if loose && (r.drive.state == super::super::super::DEAD || r.binding.body.is_some_and(|id| !b.meta[id].prepared)) {
                self.lanes[index] = Lane::Blocked;
                continue;
            }
            if loose && std::mem::replace(&mut self.owners[r.binding.body?], true) { return None; }
            // The mixed guard already proved that none of the held sweeps
            // intersect any other shape or sensor column on this tick. They
            // cannot block another rider or wake a support. Keep them out of
            // both lists while running the original selection for everyone else.
            if mixed.held != 0 && mixed.floor(r.binding.body?).is_some() {
                self.lanes[index] = Lane::Blocked;
                continue;
            }
            let (column, part) = Column::new(index, r, b)?;
            self.lanes[index] = Lane::Open(part);
            self.columns.push(column);
        }
        if loose {
            // Every other moving or resting part is a potential floor, even if its
            // assembly is no longer driven. Rebuild from its current pose on each
            // tick. A contact can invalidate a prediction made at the frame start.
            for (id, m) in b.meta.iter().enumerate() {
                if !m.valid || m.anchored || self.owners[id] { continue; }
                if m.held || m.invalid_rotation || m.visual_parts != 0 { return None; }
                if !b.shapes[m.shapes.clone()].iter().any(|piece| piece.collidable) { continue; }
                self.columns.push(Column::obstacle(b, id, frame)?);
            }
        }
        self.columns.sort_unstable_by(|a, b| a.bounds.lo.x.total_cmp(&b.bounds.lo.x));
        for (index, a) in self.columns.iter().enumerate() {
            for b in &self.columns[index + 1..] {
                if b.bounds.lo.x > a.bounds.hi.x { break; }
                if a.bounds.lo.z <= b.bounds.hi.z && b.bounds.lo.z <= a.bounds.hi.z {
                    // A newly woken support forces a second gather. Do not
                    // hide any rider while an emitted row could wake one.
                    can_wake |= a.resting && b.rider.is_some() || b.resting && a.rider.is_some();
                    if let Some(i) = a.rider { self.lanes[i] = Lane::Blocked; }
                    if let Some(i) = b.rider { self.lanes[i] = Lane::Blocked; }
                }
            }
        }
        Some(can_wake)
    }
}
