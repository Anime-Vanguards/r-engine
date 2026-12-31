//! Only isolated free parts participate here. A full gravity step would advance the rest
//! of the world again and consume impulses waiting for the receiving frame.

use super::*;

#[derive(Default)]
pub struct FlightInputs {
    gravity: f32,
    parts: Vec<(InstanceId, Option<PendingImpulse>)>,
}

impl FlightInputs {
    // Impulses pending before the bindings (for example from PreSimulation) need replay.
    // Impulses issued by the bindings themselves will be issued again.
    pub fn capture(engine: &Engine, copies: impl Iterator<Item = InstanceId>) -> Self {
        if engine.options.physics { return Self::default(); }
        let state = engine.state.borrow();
        let Some(setup) = &state.gravity.setup else { return Self::default() };
        let gravity = state.dom.number(engine.world().workspace, setup.gravity).unwrap_or(196.2) as f32;
        let parts = copies.filter(|id| state.gravity.flight.contains_key(id))
            .map(|id| (id, state.gravity.impulses.get(&id).copied())).collect();
        Self { gravity, parts }
    }

    pub fn replay<T>(&self, engine: &Engine, run: impl FnOnce() -> T) -> T {
        if engine.options.physics { return run(); }
        // Keep the live queue intact, including inputs for parts outside the correction.
        let mut pending = PartMap::default();
        for &(part, impulse) in &self.parts {
            if let Some(impulse) = impulse { pending.insert(part, impulse); }
        }
        let live = std::mem::replace(&mut engine.state.borrow_mut().gravity.impulses, pending);
        let result = run();
        engine.state.borrow_mut().gravity.impulses = live;
        result
    }

    pub fn advance(&self, engine: &Engine, delta: f64, restored: impl Fn(InstanceId) -> bool) {
        if self.parts.is_empty() { return; }
        let mut state = engine.state.borrow_mut();
        let Some(setup) = state.gravity.setup.clone() else { return };
        let reflection = &engine.reflection;
        let mut foci = Vec::new();
        let radius = reach(&state, reflection, &setup, engine, &mut foci);
        let mut spheres = Vec::new();
        let mut beside_humanoid = FxHashMap::default();
        let g = Vec3::new(0.0, -self.gravity, 0.0);
        for &(part, _) in &self.parts {
            if !restored(part) || state.dom.get(part).is_none() || state.dom.boolean(part, setup.anchored) != Some(false)
                || !in_workspace(&state, reflection, &setup, part) || held(&state, reflection, &setup, part, &mut beside_humanoid)
                || joints::assembly_size(&mut state, reflection, part) != 1
                || !within_reach(&mut state, &setup, &[part], part, radius, &foci, &mut spheres)
            {
                continue;
            }
            fly(&mut state, reflection, &engine.hooks.borrow(), &setup, &[part], part, g, delta as f32);
        }
    }
}
