//! What the crate `engine` has of `world::physics::events`, which itself is in `motion`

use super::*;
use crate::reflection::NameId;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::collections::VecDeque;
use super::super::Substep;
use super::super::body::Bodies;
use super::super::broad::Broad;
use super::super::broad::Pair;
use super::super::sleep::Sleep;

#[doc(hidden)]
pub struct Events {
    #[doc(hidden)]
    pub names: Option<TouchNames>,
    groups: Option<NameId>,
    #[doc(hidden)]
    pub blast: Option<BlastNames>,
    #[doc(hidden)]
    pub pending_blasts: Vec<(f64, InstanceId)>,
    #[doc(hidden)]
    pub armed_blasts: FxHashSet<InstanceId>,
    #[doc(hidden)]
    pub blast_expiries: VecDeque<(f64, InstanceId)>,
    #[doc(hidden)]
    pub deferred_touches: bool,
    #[doc(hidden)]
    pub spent: Vec<InstanceId>,
    #[doc(hidden)]
    pub changed_parts: Vec<InstanceId>,
    #[doc(hidden)]
    pub interested: FxHashSet<InstanceId>,
    /// The Humanoids whose Touched has a listener ([`sync_humanoid`])
    #[doc(hidden)]
    pub humanoids: FxHashSet<InstanceId>,
    /// Their characters' parts, each with its Humanoid: watched as a listened part is, though they have no TouchInterest
    #[doc(hidden)]
    pub limbs: FxHashMap<InstanceId, InstanceId>,
    /// A listening Humanoid or a part of its character moved since [`refresh_limbs`] last looked
    #[doc(hidden)]
    pub limbs_moved: bool,
    /// The Workspace's Seats and VehicleSeats: watched as limbs are, for who sits down on touching one (world/physics/humanoid/seat.rs)
    #[doc(hidden)]
    pub seats: FxHashSet<InstanceId>,
    /// Seats that came into the Workspace or left it since [`refresh_seats`] last looked
    #[doc(hidden)]
    pub seats_moved: Vec<InstanceId>,
    /// [`refresh_seats`] has looked at every seat there was
    #[doc(hidden)]
    pub seats_listed: bool,
    /// Who may sit down after this step: each seat with a part that began to touch it, or with the root of a Humanoid that senses it as
    /// its floor now, and which of the two
    #[doc(hidden)]
    pub boarded: Vec<(InstanceId, InstanceId, bool)>,
    #[doc(hidden)]
    pub touches: TouchPairs,
    /// A loopback session's touches of the parts a player owns
    #[doc(hidden)]
    pub reports: reports::Reports,
}

impl Events {
    pub fn new(r: &Reflection) -> Self {
        Self { names: TouchNames::resolve(r), groups: r.name_id("TouchesUseCollisionGroups"),
            blast: BlastNames::resolve(r), pending_blasts: Vec::new(), armed_blasts: FxHashSet::default(), blast_expiries: VecDeque::new(),
            deferred_touches: false, spent: Vec::new(), changed_parts: Vec::new(),
            interested: FxHashSet::default(), humanoids: FxHashSet::default(), limbs: FxHashMap::default(),
            limbs_moved: false, touches: TouchPairs::default(),
            reports: reports::Reports::default(),
            seats: FxHashSet::default(),
            seats_moved: Vec::new(),
            seats_listed: false,
            boarded: Vec::new(),
        }
    }

    pub fn listening(&self) -> bool { !self.interested.is_empty() || !self.limbs.is_empty() || !self.seats.is_empty() }

    /// Whether the engine itself watches the part's touches, with no listener on it: a limb or a seat.
    #[doc(hidden)]
    pub fn held(&self, part: InstanceId) -> bool {
        !self.limbs.is_empty() && self.limbs.contains_key(&part) || !self.seats.is_empty() && self.seats.contains(&part)
    }

    /// Whether the part's touches are watched: it has a listener, it is a part of a character whose Humanoid's Touched has one, or a seat.
    fn interesting(&self, part: InstanceId) -> bool {
        self.interested.contains(&part) || self.held(part)
    }


    pub fn freed(&mut self, dom: &crate::dom::Dom, part: InstanceId) {
        if self.blast.is_some_and(|names| dom.at(part).class == names.class) { self.armed_blasts.remove(&part); }
        self.interested.remove(&part);
        if !self.humanoids.is_empty() && self.humanoids.remove(&part) { self.limbs_moved = true; }
        if !self.limbs.is_empty() { self.limbs.remove(&part); }
        if !self.seats.is_empty() { self.seats.remove(&part); }
        self.invalidate(part);
    }

    pub fn touch_groups(&self, state: &State, workspace: InstanceId) -> Option<bool> {
        self.listening().then(|| self.groups.and_then(|name| state.dom.boolean(workspace, name)).unwrap_or(false))
    }

    #[doc(hidden)]
    pub fn arm(&mut self, blast: InstanceId, expiry: f64) {
        if self.armed_blasts.insert(blast) {
            self.pending_blasts.push((expiry, blast));
        }
    }

    pub fn flags(&self, state: &State, part: InstanceId) -> (bool, bool) {
        if !self.listening() { return (false, false); }
        let can_touch = self.names.is_some_and(|names| state.dom.boolean(part, names.can_touch) != Some(false));
        (can_touch, self.interested.contains(&part) || can_touch && self.interesting(part))
    }

    pub fn invalidate(&mut self, part: InstanceId) {
        self.touches.check_part(part, false);
    }

    #[inline]
    pub fn property_written(&mut self, part: InstanceId, placement: bool) {
        self.touches.check_part(part, placement);
    }

    pub fn group_changed(&mut self, part: InstanceId) {
        if self.touches.has_open(part) {
            self.changed_parts.push(part);
            self.reset_part(part);
        } else {
            self.touches.check_part(part, false);
        }
    }

    pub fn pivot_changed(&mut self, a: InstanceId, b: InstanceId) {
        if let Some(part) = [a, b].into_iter().find(|&p| self.interesting(p)) {
            self.changed_parts.push(part);
            if let Some(edge) = self.touches.find([a, b]) && !self.touches.edges[edge].scheduled {
                self.touches.edges[edge].scheduled = true;
                self.touches.check.push(edge);
            }
        }
    }

    #[doc(hidden)]
    pub fn reset_part(&mut self, part: InstanceId) {
        self.touches.check_part(part, false);
        if let Some(links) = self.touches.adjacent.get(part.index as usize) {
            for link in links {
                let touch = &mut self.touches.edges[link.edge];
                if touch.parts[link.end] == part { touch.restart(&mut self.touches.transitions); }
            }
        }
    }

    pub fn rigid_links_changed(&mut self, state: &mut State, reflection: &Reflection, bodies: &Bodies, ends: &[InstanceId]) {
        if self.touches.edges.len() == self.touches.free.len() { return; }
        for &end in ends {
            let Some(id) = bodies.find(end) else { continue };
            let previous = &bodies.meta[id];
            let members = &bodies.parts[previous.parts.clone()];
            if state.dom.get(previous.root).is_none() || !members.iter().any(|&part| self.touches.has_open(part)) { continue; }
            let current = joints::assembly_parts(state, reflection, previous.root);
            if current.first() == Some(&previous.root) && current.len() == previous.member_count()
                && current.iter().filter(|&&part| bodies.find(part) == Some(id)).count() == members.len() { continue; }
            // Studio 0.747 events/touch-weld-rebuild: each changed assembly ends and
            // restarts its persistent overlaps. GetTouchingParts continues to see them.
            for &part in members {
                if self.touches.has_open(part) {
                    self.reset_part(part);
                    self.changed_parts.push(part);
                }
            }
        }
    }

    pub fn mask_written(&mut self, bodies: &Bodies, affects: impl Fn(InstanceId, InstanceId) -> bool, wake: &mut Vec<super::super::body::BodyId>) {
        if !self.listening() || self.touches.edges.len() == self.touches.free.len() { return; }
        // Studio 0.747 events/filter-mask-contacts: either named singleton end restarts
        // the overlap, even on an identical mask write. Welded ends keep their contacts.
        for (edge, touch) in self.touches.edges.iter_mut().enumerate() {
            if !touch.open { continue; }
            let affected = touch.parts.into_iter().find(|&part| bodies.find(part).is_some_and(|id| {
                let body = &bodies.meta[id];
                body.member_count() == 1 && affects(body.world, part)
            }));
            if let Some(part) = affected {
                touch.restart(&mut self.touches.transitions);
                if !touch.scheduled {
                    touch.scheduled = true;
                    self.touches.check.push(edge);
                }
                self.changed_parts.push(part);
                wake.extend(touch.parts.iter().filter_map(|&part| bodies.find(part)));
            }
        }
        self.changed_parts.sort_unstable();
        self.changed_parts.dedup();
    }

    pub fn woke(&mut self, parts: &[InstanceId]) {
        if self.touches.edges.len() != self.touches.free.len() {
            for &part in parts { self.invalidate(part); }
        }
    }

    #[doc(hidden)]
    pub fn mute_part(&mut self, part: InstanceId) {
        self.reports.mute(part);
        let Some(links) = self.touches.adjacent.get(part.index as usize) else { return };
        for link in links {
            let touch = &mut self.touches.edges[link.edge];
            if touch.parts[link.end] == part {
                touch.reported &= !(1 << link.end);
                touch.can_report = false;
                touch.muted = true;
            }
        }
    }

    pub fn sample(&mut self, bodies: &Bodies, broad: &Broad, frame: u64, sample: TouchSample, tick: Option<Substep>) {
        let mut manifold = Manifold::default();
        let parts = |p: &Pair| p.touch_order(bodies).map(|s| s.part);
        for pieces in broad.touch_pairs.chunk_by(|x, y| parts(x) == parts(y)) {
            let first = pieces[0];
            let (a, b) = (&bodies.shapes[first.0], &bodies.shapes[first.1]);
            let [first_part, second_part] = parts(&first);
            // Studio 0.747 joint-welded-contact: direct pivots preserve geometric overlap but suppress the signal.
            if broad.pivots.contains(first_part, second_part) { continue; }
            let can_report = a.can_touch && b.can_touch;
            if !can_report && self.touches.find([first_part, second_part]).is_none() { continue; }
            let sensor = !a.collidable || !b.collidable || !a.allows(b) || broad.exclusions.contains(first_part, second_part);
            // Studio 0.747 welded glider: the 60 Hz body already overlaps on fine ticks
            // 313–315, but the first Touched and contact solve both use tick 316.
            if !sensor && tick.is_some_and(|t| t.pair(bodies, [a.body, b.body]).is_none()) { continue; }
            let depth = pieces.iter().map(|p| {
                let (a, b) = (&bodies.shapes[p.0], &bodies.shapes[p.1]);
                if collide::collide(&a.shape, &a.pose, &b.shape, &b.pose, 0.0, &mut manifold) {
                    manifold.points[..manifold.len as usize].iter().map(|p| p.depth).fold(f32::NEG_INFINITY, f32::max)
                } else { f32::NEG_INFINITY }
            }).fold(f32::NEG_INFINITY, f32::max);
            let touching = depth > 0.0 || !sensor && depth == 0.0;
            let pair = (first_part, second_part);
            if touching {
                self.touches.observe(pair, frame, sensor, can_report, sample);
            } else if sensor || self.touches.early_end_frame == Some(frame) {
                // In events/touch-impact a placed overlap can first clear the floor at writeback.
                self.touches.gap(pair, depth, frame, sensor, can_report);
            }
        }
    }

    pub fn finish(&mut self, state: &mut State, bodies: &Bodies, sleep: &Sleep) {
        if self.touches.check.is_empty() { return; }
        self.touches.finish(state.sched.frame, |part| bodies.find(part).is_some_and(|id| bodies.inv_mass[id] > 0.0 && !sleep.sleeping(id)));
        let Some(names) = self.names else { return };
        for (a, b) in self.touches.met.drain(..) {
            if self.seats.is_empty() { continue; }
            self.boarded.extend([(a, b), (b, a)].into_iter().filter(|(seat, _)| self.seats.contains(seat)).map(|(seat, limb)| (seat, limb, false)));
        }
        let reporting = reports::reporting(state);
        for (began, pair, ends) in self.touches.transitions.drain(..) {
            if reporting { self.reports.found.push((began, pair, ends)); }
            // (a body a player had until now: what it touched goes on)
            let ends = if began { ends & !self.reports.taken_over(pair) } else { ends };
            let limbs = limb_owners(&self.limbs, pair);
            self.deferred_touches |= reports::fire(state, &names, began, pair, ends, limbs, &mut self.spent);
        }
    }
}

/// Studio 0.747, measure-constraints/pair-collision: enabling the constraint on a resting
/// pair releases the moving part. Unrelated pairs in the same scene keep their contacts.
#[derive(Default)]
#[doc(hidden)]
pub struct Exclusions {
    pairs: Vec<PartPair>,
    next: Vec<PartPair>,
}

impl Exclusions {
    pub fn contains(&self, a: InstanceId, b: InstanceId) -> bool {
        !self.pairs.is_empty() && self.pairs.binary_search(&ordered(a, b)).is_ok()
    }

    /// The pair list changes only on a scene edit. Wake the endpoints of edges that
    /// actually changed, including the old endpoint of a retargeted constraint.
    pub fn rebuild(&mut self, state: &mut State, reflection: &Reflection, mut changed: impl FnMut(InstanceId)) {
        let Some(class) = reflection.class_id("NoCollisionConstraint") else { return };
        self.next.clear();
        for constraint in state.dom.instances_of_class(class) {
            let Some((world, [Some(a), Some(b)])) = crate::world::parts::no_collision_ends(state, reflection, constraint) else { continue };
            if a != b && joints::world_root(state, reflection, a) == Some(world) && joints::world_root(state, reflection, b) == Some(world) {
                self.next.push(ordered(a, b));
            }
        }
        self.next.sort_unstable();
        self.next.dedup();
        let mut old = self.pairs.iter().copied().peekable();
        let mut new = self.next.iter().copied().peekable();
        loop {
            let (a, b) = match (old.peek(), new.peek()) {
                (Some(a), Some(b)) if a == b => { old.next(); new.next(); continue; }
                (Some(a), Some(b)) if a < b => old.next(),
                (_, Some(_)) => new.next(),
                (Some(_), None) => old.next(),
                (None, None) => break,
            }.expect("a changed edge");
            changed(a);
            changed(b);
        }
        std::mem::swap(&mut self.pairs, &mut self.next);
    }
}
