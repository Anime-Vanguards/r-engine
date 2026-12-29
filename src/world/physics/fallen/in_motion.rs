//! What the crate `motion` has of `world::physics::fallen`, which itself is in `engine`

use super::*;

#[doc(hidden)]
pub fn below_height(bodies: &Bodies, body: usize, height: f32) -> bool {
    let m = &bodies.meta[body];
    // The Adaptive rocket publishes its first invalid rotation. At the next step its incoming pose is invalid.
    if !m.start.is_finite() || !m.start_rot.is_finite() { return true; }
    if bodies.pos[body].y - m.radius > height { return false; }
    // Both Studio 0.747 events/fall-assembly-root takes kept the low welded follower
    // for six frames until the centre of its assembly root crossed the plane.
    let root = bodies.pos[body] + bodies.rot[body] * bodies.part_pose[m.parts.start].pos;
    root.y < height
}

/// Falling parts and empty ancestor Models leave the Workspace through the normal
/// parent setter, so retained instances and ancestry listeners see the transition.
pub(crate) fn remove_fallen(engine: &Engine, parts: &[InstanceId]) {
    crate::world::ownership::send_fallen(engine, parts);
    let reflection = &engine.reflection;
    let (Some(model), Some(base)) = (reflection.class_id("Model"), reflection.class_id("BasePart")) else { return };
    let workspace = engine.world().workspace;
    for &part in parts {
        let parent = {
            let state = engine.state.borrow();
            if state.dom.get(part).is_none() || !state.dom.is_descendant_of_home(part, workspace) { continue; }
            state.dom.at(part).parent
        };
        if crate::lua::instance::set_parent(engine, part, None).is_err() { continue; }
        let mut ancestor = parent;
        while let Some(node) = ancestor {
            if node == workspace { break; }
            let state = engine.state.borrow();
            let obj = state.dom.at(node);
            ancestor = obj.parent;
            if !reflection.class(obj.class).is_a(model) { continue; }
            if !state.dom.descendants_where(node, |child| reflection.class(child.class).is_a(base)).is_empty() { break; }
            // Studio 0.751, automation/paired/keyboard_fall_respawn: the parts leave, but
            // the player's model stays in Workspace through Died until the next character.
            if crate::services::players::of_character(&state, node).is_some() { break; }
            drop(state);
            let _ = crate::lua::instance::set_parent(engine, node, None);
        }
    }
}
