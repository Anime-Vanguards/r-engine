//! What the crate `services` has of `world::physics::events`, which itself is in `motion`

use super::*;
use rustc_hash::FxHashSet;

/// Whether this subtree crosses the simulated Workspace with awake parts or observed contacts.
/// In Studio 0.747 events/awake-membership-writes, rejoining also withdraws the surviving assembly.
#[doc(hidden)]
pub fn workspace_crossing(state: &State, r: &Reflection, old: &[InstanceId], new: &[InstanceId]) -> Option<bool> {
    let scene = state.physics.as_deref()?;
    let published = scene.awake_parts != 0;
    if !published && scene.events.touches.edges.len() == scene.events.touches.free.len() { return None; }
    let workspace = state.collection.departures.workspace()?;
    let placed = |chain: &[InstanceId]| {
        chain.iter().copied().find(|&node| r.class(state.dom.at(node).class).is_a(scene.names.world_root)) == Some(workspace)
    };
    let after = placed(new);
    (placed(old) != after && (published || !after)).then_some(after)
}

#[doc(hidden)]
pub fn withdraw_part(state: &mut State, r: &Reflection, part: InstanceId, entering: bool, visited: &mut FxHashSet<InstanceId>) {
    if let Some(scene) = &mut state.physics {
        // Studio 0.747 touch-inline-mutations: leaving and re-entering within one callback
        // ends the observed touch. A same-Workspace reparent keeps it open.
        if !entering {
            if scene.events.touches.has_open(part) {
                scene.events.reset_part(part);
                scene.events.changed_parts.push(part);
            }
            // (also those whose events start over just then, which aren't open)
            scene.events.touches.left(part);
        }
        if let Some(body) = scene.bodies.find(part) {
            scene.withdraw_published(body);
            if !entering { return; }
        }
    }
    if visited.contains(&part) || joints::link_count(state, part) == 0 { return; }
    // A visual follower can belong to a published assembly without occupying a solver slot.
    let members = joints::assembly_parts(state, r, part);
    if let Some(scene) = &mut state.physics {
        for &member in members.iter() {
            visited.insert(member);
            if let Some(body) = scene.bodies.find(member) { scene.withdraw_published(body); }
        }
    }
}

#[doc(hidden)]
pub fn withdraw_tree(state: &mut State, r: &Reflection, root: InstanceId, entering: bool) {
    let Some(scene) = state.physics.as_deref() else { return };
    let (part, world_root) = (scene.names.part, scene.names.world_root);
    let mut pending = Vec::new();
    let mut visited = FxHashSet::default();
    let mut node = root;
    loop {
        let instance = state.dom.at(node);
        let class = r.class(instance.class);
        if !class.is_a(world_root) {
            instance.children.copy_to(&mut pending);
            if class.is_a(part) { withdraw_part(state, r, node, entering, &mut visited); }
        }
        let Some(next) = pending.pop() else { break };
        node = next;
    }
}
