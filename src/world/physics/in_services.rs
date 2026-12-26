//! What the crate `services` has of `world::physics`, which itself is in `engine`

use super::*;

/// Methods of `Physics` that need what only this crate and those above it have
#[doc(hidden)]
pub trait PhysicsInServices: ::core::marker::Sized {
    fn collect_topology(&mut self, engine: &Engine, state: &mut State);
}

impl PhysicsInServices for Physics {
    fn collect_topology(&mut self, engine: &Engine, state: &mut State) {
        let r = &engine.reflection;
        let workspace = engine.world().workspace;
        let flags = self.names.participation;
        joints::ready(state, r);
        if let Some(mut ends) = state.joints.physics_links.take() {
            self.events.rigid_links_changed(state, r, &self.bodies, &ends);
            for id in ends.drain(..) {
                self.bodies.endpoints.mark(id);
                self.bodies.endpoints.mark_root(id);
                self.candidates.add(id);
            }
            state.joints.physics_links = Some(ends);
        }
        // An anchor inserted in the middle of a rigid tree can divide parts between several roots.
        if self.bodies.mixed != 0 {
            for &id in &self.reanchored.items {
                if state.dom.get(id).is_some() && joints::link_count(state, id) != 0 {
                    for &part in joints::linked_parts(state, r, id).iter() {
                        if self.bodies.find(part).is_some() { self.candidates.add(part); }
                    }
                }
            }
        }
        if !self.dirty {
            for &id in &self.candidates.items {
                let previous = self.bodies.find(id);
                if state.dom.get(id).is_none() || super::super::world_root_of(state, r, self.names.world_root, id) != Some(workspace) {
                    if previous.is_some() { self.pending.add(id); }
                    continue;
                }
                let root = joints::grid_root(state, r, id);
                self.bodies.endpoints.mark_root(root);
                let anchored = state.dom.boolean(root, flags.anchored) == Some(true);
                if previous.is_none() && self.bodies.mixed == 0 && !flags.member(&state.dom, id, root, anchored) { continue; }
                if !self.roots.add(root) { continue; }
                let assembly = joints::assembly_parts(state, r, root);
                let mut active = assembly.iter().copied().filter(|&p| flags.member(&state.dom, p, root, anchored));
                let old = previous.or_else(|| assembly.iter().find_map(|&p| self.bodies.find(p)));
                if let Some(body) = old {
                    let meta = &self.bodies.meta[body];
                    if meta.root == root && meta.anchored == (anchored || super::super::ownership::remote(engine, state, root))
                        && (anchored || meta.member_count() == assembly.len())
                        && active.eq(self.bodies.parts[meta.parts.clone()].iter().copied()) {
                        self.bodies.visual_count(body, assembly.len() - meta.parts.len());
                        continue;
                    }
                    self.pending.add(self.bodies.parts[meta.parts.start]);
                } else if let Some(part) = active.next() {
                    self.pending.add(part);
                }
            }
        }
        self.candidates.clear();
        self.roots.clear();
    }
}
