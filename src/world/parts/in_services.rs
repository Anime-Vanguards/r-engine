//! What the crate `services` has of `world::parts`, which itself is in `world`

use super::*;
use std::rc::Rc;

/// A Humanoid's death's [`break_joints`] of each part under `model` (humanoid.rs).
#[doc(hidden)]
pub fn break_model_joints(engine: &Rc<Engine>, model: InstanceId) {
    break_joints(engine, &model_parts(engine, model));
}

/// BasePart:BreakJoints of each of `parts`: its rigid joints in its list, the JointInstances and AnimationConstraints (kinematic or
/// not) first, then the WeldConstraints (the order their AncestryChanged fire in), each out of the tree as a script's Parent = nil
/// takes it (no Destroying; it may come back); a RigidConstraint stays (Studio 0.747, a playing client and its server:
/// rigid_constraints.luau). A death (humanoid.rs) and an explosion (physics/events.rs) break their parts' joints so too (a server's
/// death, Studio 0.747 and 0.749: physics/humanoid/tests.rs). Roblox's own answers for a WeldConstraint on a server disagree:
/// Studio 0.751 play tests take it out in rigid_constraints.luau and keep it, switched off, in studio_break_joints_welds.luau,
/// studio_break_joints_mix.luau and part_methods.luau, every time; with no Studio around it the same three take it out, as every
/// client does.
#[doc(hidden)]
pub fn break_joints(engine: &Engine, parts: &[InstanceId]) {
    for &part in parts {
        let mut entries = joints::part_joints(&mut engine.state.borrow_mut(), &engine.reflection, part);
        entries.retain(|entry| !entry.rigid_constraint && !entry.solver_or_rotate);
        let order: Vec<InstanceId> = entries.iter().filter(|entry| !entry.weld_constraint).chain(entries.iter().filter(|entry| entry.weld_constraint)).map(|entry| entry.joint).collect();
        for joint in order {
            if engine.state.borrow().dom.get(joint).is_none() {
                continue;
            }
            let _ = crate::lua::instance::set_parent(engine, joint, None);
        }
    }
}
