//! BasePart:BindToCollisionSummaries, as Roblox's reference states it
//! (https://create.roblox.com/docs/reference/engine/classes/BasePart): "Once per frame, after the simulation has stepped",
//! each subscribed part's callbacks receive "an array of summaries describing every contact patch this part was involved in
//! during that frame", one per patch per substep. Recording runs only while a part is subscribed, and reads the contacts the
//! standard solver steps; it changes nothing the solver does.
use glam::Vec3;
use mlua::prelude::*;
use rustc_hash::FxHashMap;
use crate::{Engine, InstanceId, State, dom::flags, signal::SignalId, value::Value};
use super::{Substep, body::Bodies, collide, contact::Contacts, sleep::Sleep};

/// One contact patch of one substep, seen from the subscribed part (`part0`)
#[derive(Clone, Copy, Debug)]
pub(super) struct Summary {
    pub time: f64,
    pub part0: InstanceId,
    pub part1: InstanceId,
    pub point: Vec3,
    pub normal: Vec3,
    pub relative_velocity: Vec3,
    pub area: f32,
}

#[derive(Default)]
pub(super) struct Summaries {
    /// The signal each subscribed part's callbacks are connected to (its RBXScriptConnections are that signal's)
    signals: FxHashMap<InstanceId, SignalId>,
    /// This frame's patches, in substep order
    found: Vec<Summary>,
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

/// The area of the convex patch the points span, in the plane across `normal`: 0 for fewer than three points ("0 for a patch of
/// fewer than three points, such as an edge or corner contact")
pub(super) fn patch_area(points: impl Iterator<Item = Vec3>, normal: Vec3) -> f32 {
    let mut flat = [glam::Vec2::ZERO; 4];
    let (u, v) = normal.any_orthonormal_pair();
    let mut len = 0;
    for p in points.take(4) {
        flat[len] = glam::Vec2::new(p.dot(u), p.dot(v));
        len += 1;
    }
    if len < 3 { return 0.0; }
    let flat = &mut flat[..len];
    let centre = flat.iter().copied().sum::<glam::Vec2>() / len as f32;
    flat.sort_by(|a, b| (*a - centre).to_angle().total_cmp(&(*b - centre).to_angle()));
    let mut twice = 0.0;
    for k in 0..len {
        let (p, q) = (flat[k] - centre, flat[(k + 1) % len] - centre);
        twice += p.perp_dot(q);
    }
    (0.5 * twice).abs()
}

/// The subscription signal of `part`, made with the first BindToCollisionSummaries (services.luau connects the callback to it). The
/// part keeps it among its own signals, under the method's name, so Destroy disconnects its connections at once and the part's
/// collection frees it, as with any event of the part ("Destroying the part disconnects its subscriptions").
pub(crate) fn signal(engine: &Engine, part: InstanceId) -> SignalId {
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let name = engine.reflection.name_id("BindToCollisionSummaries").expect("BasePart:BindToCollisionSummaries in the API dump");
    let signal = crate::instance::event_signal(state, &engine.reflection, part, name);
    // (no simulation, no contacts: the connection never fires)
    if let Some(scene) = state.physics.as_mut() { scene.summaries.signals.insert(part, signal); }
    signal
}

/// After the simulation has stepped: each subscribed part involved in a contact this frame gets its array, once. Forgets the parts
/// destroyed since and those whose connections are all disconnected, so recording stops with the last one. Returns whether it
/// fired anything.
pub(crate) fn deliver(lua: &Lua, engine: &Engine) -> LuaResult<bool> {
    let (found, fired) = {
        let mut state = engine.state.borrow_mut();
        let state = &mut *state;
        let Some(scene) = state.physics.as_mut() else { return Ok(false) };
        if !scene.summaries.recording() { return Ok(false); }
        let summaries = &mut scene.summaries;
        let (dom, signals) = (&state.dom, &state.signals);
        summaries.signals.retain(|&part, &mut signal| dom.get(part).is_some_and(|node| !node.has(flags::DESTROYED)) && signals.has_handlers(signal));
        if summaries.found.is_empty() { return Ok(false); }
        let found = std::mem::take(&mut summaries.found);
        let mut fired: Vec<(InstanceId, SignalId)> = Vec::new();
        for summary in &found {
            if let Some(&signal) = summaries.signals.get(&summary.part0) && !fired.iter().any(|(part, _)| *part == summary.part0) {
                fired.push((summary.part0, signal));
            }
        }
        (found, fired)
    };
    let vector = |v: Vec3| LuaValue::Vector(mlua::Vector::new(v.x, v.y, v.z));
    let mut arrays = Vec::with_capacity(fired.len());
    for &(part, signal) in &fired {
        let array = lua.create_table()?;
        for summary in found.iter().filter(|summary| summary.part0 == part) {
            let entry = lua.create_table_with_capacity(0, 7)?;
            entry.raw_set("Time", summary.time)?;
            entry.raw_set("Part0", crate::lua::convert::to_lua(lua, engine, &Value::Instance(summary.part0))?)?;
            entry.raw_set("Part1", crate::lua::convert::to_lua(lua, engine, &Value::Instance(summary.part1))?)?;
            entry.raw_set("Point", vector(summary.point))?;
            entry.raw_set("Normal", vector(summary.normal))?;
            entry.raw_set("RelativeVelocity", vector(summary.relative_velocity))?;
            entry.raw_set("Area", summary.area as f64)?;
            array.raw_push(entry)?;
        }
        arrays.push((signal, array));
    }
    let mut state = engine.state.borrow_mut();
    let state: &mut State = &mut state;
    for (signal, array) in arrays {
        crate::instance::fire(state, signal, vec![Value::Lua(Box::new(LuaValue::Table(array)))]);
    }
    // (the array's storage is kept for the next frame's patches)
    if let Some(scene) = state.physics.as_mut() && scene.summaries.found.is_empty() {
        let mut found = found;
        found.clear();
        scene.summaries.found = found;
    }
    Ok(!fired.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collision_summary_patch_area_spans_the_points_in_any_order() {
        let square = [Vec3::new(0.0, 1.0, 0.0), Vec3::new(2.0, 1.0, 2.0), Vec3::new(2.0, 1.0, 0.0), Vec3::new(0.0, 1.0, 2.0)];
        assert!((patch_area(square.iter().copied(), Vec3::Y) - 4.0).abs() < 1e-4);
        assert!((patch_area(square[..3].iter().copied(), Vec3::NEG_Y) - 2.0).abs() < 1e-4);
        assert_eq!(patch_area(square[..2].iter().copied(), Vec3::Y), 0.0);
    }
}
