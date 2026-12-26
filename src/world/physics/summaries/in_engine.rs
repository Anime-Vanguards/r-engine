//! What the crate `engine` has of `world::physics::summaries`, which itself is in `motion`

use super::*;
use glam::Vec3;
use rustc_hash::FxHashMap;
use super::super::Substep;
use super::super::body::Bodies;
use super::super::collide;
use super::super::contact::Contacts;
use super::super::sleep::Sleep;

#[derive(Default)]
#[doc(hidden)]
pub struct Summaries {
    /// The signal each subscribed part's callbacks are connected to (its RBXScriptConnections are that signal's)
    #[doc(hidden)]
    pub signals: FxHashMap<InstanceId, SignalId>,
    /// This frame's patches, in substep order
    #[doc(hidden)]
    pub found: Vec<Summary>,
}

impl Summaries {
    /// Whether any part is subscribed: nothing is recorded otherwise
    #[inline]
    pub fn recording(&self) -> bool { !self.signals.is_empty() }

    /// The patches of the pairs the solver steps in `tick`, taken before its contact solve, for the subscribed parts.
    /// (own design where the docs leave room: a patch is reported when one of its points touches, depth >= 0; RelativeVelocity is
    /// read at the patch's averaged point from the velocities before this substep's contact solve, so an impact reports the
    /// approach speed; Normal points from Part0 toward Part1; a pair whose moving ends all sleep reports nothing, as the docs say of
    /// sleeping parts)
    pub fn record(&mut self, bodies: &Bodies, contacts: &Contacts, sleep: &Sleep, tick: Substep, time: f64) {
        let mut manifold = collide::Manifold::default();
        for (pair, _) in &contacts.current {
            let (a, b) = (&bodies.shapes[pair.0], &bodies.shapes[pair.1]);
            let (own_a, own_b) = (self.signals.contains_key(&a.part), self.signals.contains_key(&b.part));
            // "Contacts from Parts with CanCollide set to false do not produce summaries"
            if !own_a && !own_b || !a.collidable || !b.collidable { continue; }
            let (i, j) = (a.body, b.body);
            // (the pairs this substep steps: a coarse body's pair reports on the substeps it starts)
            if tick.pair(bodies, [i, j]).is_none() { continue; }
            let resting = |id| bodies.inv_mass[id] == 0.0 || sleep.sleeping(id);
            if resting(i) && resting(j) { continue; }
            if !collide::collide(&a.shape, &a.pose, &b.shape, &b.pose, 0.0, &mut manifold) || manifold.len == 0 || !manifold.normal.is_finite() { continue; }
            let points = &manifold.points[..manifold.len as usize];
            if points.iter().any(|p| !p.pos.is_finite() || !p.depth.is_finite()) || !points.iter().any(|p| p.depth >= 0.0) { continue; }
            let point = points.iter().map(|p| p.pos).sum::<Vec3>() / points.len() as f32;
            let at = |id: usize| bodies.velocity.linear[id] + bodies.velocity.spin[id].cross(point - bodies.pos[id]);
            let relative = at(j) - at(i);
            let normal = manifold.normal.normalize_or_zero();
            let area = patch_area(points.iter().map(|p| p.pos), normal);
            // "if both parts of a pair are subscribed, each subscription receives its own summary with itself as Part0 and the
            // normal flipped to match"
            if own_a {
                self.found.push(Summary { time, part0: a.part, part1: b.part, point, normal, relative_velocity: relative, area });
            }
            if own_b {
                self.found.push(Summary { time, part0: b.part, part1: a.part, point, normal: -normal, relative_velocity: -relative, area });
            }
        }
    }

    /// A part was collected: its subscriptions go with it (the signal is the part's own, freed with it)
    pub fn freed(&mut self, part: InstanceId) {
        self.signals.remove(&part);
    }
}
