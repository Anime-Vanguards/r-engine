//! What the crate `services` has of `world::parts`, which itself is in `world`

use super::*;
use std::rc::Rc;

/// A Humanoid's death's [`break_joints`] of each part under `model` (humanoid.rs).
#[doc(hidden)]
pub fn break_model_joints(engine: &Rc<Engine>, model: InstanceId) {
    break_joints(engine, &model_parts(engine, model));
}

/// The joints a death (humanoid.rs) or an explosion (physics/events.rs) breaks, each of `parts`' as a client's BasePart:BreakJoints
/// takes them, on a server too ([`take_joints`]; a server's death, Studio 0.747 and 0.749: physics/humanoid/tests.rs).
#[doc(hidden)]
pub fn break_joints(engine: &Engine, parts: &[InstanceId]) {
    take_joints(engine, parts, false);
}

/// BasePart:BreakJoints of each of `parts`: its rigid joints in its list, the JointInstances and AnimationConstraints (kinematic or
/// not) first, then the WeldConstraints (the order their AncestryChanged fire in), each out of the tree as a script's Parent = nil
/// takes it (no Destroying; it may come back); a RigidConstraint stays (Studio 0.747, a playing client and its server:
/// rigid_constraints.luau). A script's call on a server (`by_script`) keeps a WeldConstraint where it is and switches it off,
/// Enabled false (a Studio 0.751 play test's server, wherever the constraint sits and whichever of its parts breaks, alone or beside
/// any other joint, from a part or a Model: studio_break_joints_welds.luau, studio_break_joints_mix.luau and part_methods.luau, 32
/// cases; its client takes it out. rigid_constraints.luau's server recording alone took one out).
#[doc(hidden)]
pub fn take_joints(engine: &Engine, parts: &[InstanceId], by_script: bool) {
    let switch_off = engine.reflection.name_id("Enabled").filter(|_| by_script && engine.options.server());
    for &part in parts {
        let mut entries = joints::part_joints(&mut engine.state.borrow_mut(), &engine.reflection, part);
        entries.retain(|entry| !entry.rigid_constraint && !entry.solver_or_rotate);
        let order: Vec<(InstanceId, bool)> = entries.iter().filter(|entry| !entry.weld_constraint).chain(entries.iter().filter(|entry| entry.weld_constraint)).map(|entry| (entry.joint, entry.weld_constraint)).collect();
        for (joint, weld_constraint) in order {
            if engine.state.borrow().dom.get(joint).is_none() {
                continue;
            }
            if weld_constraint && let Some(enabled) = switch_off {
                crate::lua::instance::set_property(engine, joint, enabled, Value::Bool(false));
            } else {
                let _ = crate::lua::instance::set_parent(engine, joint, None);
            }
        }
    }
}
