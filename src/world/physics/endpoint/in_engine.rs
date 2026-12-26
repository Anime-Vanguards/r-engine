//! What the crate `engine` has of `world::physics::endpoint`, which itself is in `solver`

use super::*;
use crate::in_engine::Engine;
use crate::in_engine::State;
use super::super::Physics;
use super::super::joints;

impl Physics {
    #[doc(hidden)]
    pub fn resolve_endpoints(&mut self, engine: &Engine, state: &mut State) {
        if self.bodies.endpoints.pending.is_empty() { return; }
        let mut pending = std::mem::take(&mut self.bodies.endpoints.pending);
        for &part in &pending {
            let Some(lease) = self.bodies.endpoints.parts.get_mut(&part.index) else { continue };
            if lease.part != part || !std::mem::take(&mut lease.queued) { continue; }
            let owner = |binding: Binding| (binding.root, binding.body);
            let previous = lease.binding.map(owner);
            let binding = self.endpoint_binding(engine, state, part);
            if let Some(next) = binding && previous != Some(owner(next))
                && self.bodies.inv_mass[next.body] > 0.0 && self.sleep.sleeping(next.body) {
                // A new constraint can first acquire a hidden member while the carrier sleeps.
                // Source activation observes this wake in the same step as the resolved binding.
                self.sleep_changed |= self.sleep.wake(&mut self.bodies, next.body, &mut self.events);
            }
            self.bodies.endpoints.bind(part, binding);
        }
        pending.clear();
        self.bodies.endpoints.pending = pending;
        self.sleep.reserve(self.bodies.meta.len());
    }

    fn endpoint_binding(&mut self, engine: &Engine, state: &mut State, part: InstanceId) -> Option<Binding> {
        if let Some(id) = self.bodies.find(part) && self.bodies.live(id) {
            return Some(Binding { root: self.bodies.meta[id].root, body: id, local: Pose::IDENTITY });
        }
        let reflection = &engine.reflection;
        let workspace = engine.world().workspace;
        let obj = state.dom.get(part)?;
        if !reflection.class(obj.class).is_a(self.names.part)
            || crate::world::world_root_of(state, reflection, self.names.world_root, part) != Some(workspace) { return None; }
        let root = joints::grid_root(state, reflection, part);
        let frame = crate::world::world_cframe(state, engine, part);
        if !frame.is_finite() { return None; }
        let pose = Pose { pos: frame.translation.into(), rot: frame.matrix3.into() };
        let b = &mut self.bodies;
        let mut carrier = b.find(root);
        if carrier.is_none() && state.dom.boolean(root, self.names.participation.anchored) == Some(true) {
            if joints::link_count(state, root) != 0 {
                carrier = joints::assembly_parts(state, reflection, root).iter().find_map(|&p| b.find(p));
            }
            if carrier.is_none() { return Some(Binding { root, body: b.inertial_world(workspace), local: pose }); }
        }
        let body = carrier.filter(|&id| b.live(id))?;
        let inverse = b.rot_mat[body].transpose();
        Some(Binding { root, body, local: Pose { pos: inverse * (pose.pos - b.pos[body]), rot: inverse * pose.rot } })
    }
}
