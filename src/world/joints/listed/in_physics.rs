//! The `world::joints::listed` operations compiled in `r-engine-engine`.

use super::*;
use crate::spatial::reflection::ClassId;
use super::super::Kind;

#[doc(hidden)]
pub fn kind(reflection: &Reflection, class: ClassId) -> Kind {
    if ["Rotate", "RotateP", "RotateV"].iter().any(|name| reflection.is_a(class, name)) { return Kind::Rotate; }
    if !reflection.is_a(class, "Constraint") { return Kind::Other; }
    let ends = if ["VectorForce", "Torque"].iter().any(|name| reflection.is_a(class, name)) { Ends::Force }
        else if reflection.is_a(class, "LinearVelocity") { Ends::Velocity }
        else if reflection.is_a(class, "AngularVelocity") { Ends::Spin }
        else if ["AlignPosition", "AlignOrientation"].iter().any(|name| reflection.is_a(class, name)) { Ends::Alignment }
        else if reflection.is_a(class, "LineForce") { Ends::Line }
        else { Ends::Pair };
    Kind::Solver(ends)
}

#[doc(hidden)]
pub fn moved_descendants(state: &mut State, reflection: &Reflection, setup: &Setup, id: InstanceId,
    old: Option<InstanceId>, new: Option<InstanceId>) {
    let node = state.dom.at(id);
    if node.children.is_empty() || setup.is_part_class(node.class)
        || enclosing_part(state, setup, old) == enclosing_part(state, setup, new) { return; }
    for end in state.dom.descendants(id) {
        let Some(joints) = state.joints.by_attachment.get(&end).cloned() else { continue };
        for joint in joints {
            if state.dom.get(joint).is_some_and(|j| matches!(setup.kind(j.class), Kind::Solver(_))) {
                super::super::index_joint(state, reflection, setup, joint);
                super::super::refresh_attached(state, reflection, setup, joint, None);
            }
        }
    }
}

/// In Studio 0.747 part_joint_lists, returning A registers its own Rotate between
/// the external rope and the Motor6D and Weld that already have a home. Returning
/// C, which owns no Rotate, preserves the external Weld, Hinge, Motor6D order.
pub(crate) fn return_order(state: &State, setup: &Setup, part: InstanceId, joints: &mut [InstanceId], from_nil: bool) {
    if from_nil {
        // Studio 0.751 studio_attachment_reads: the already-parented Rope, Weld and nested
        // socket returned in endpoint naming order. A Rotate under the part followed
        // its sibling Hinge; moving it outside put it between the weld and socket.
        if joints.iter().any(|&id| matches!(setup.kind(state.dom.at(id).class), Kind::Solver(_) | Kind::Rotate)) {
            joints.reverse();
        }
        return;
    }
    // A subtree entering a world registers its parts' external WeldConstraints
    // before their JointInstances (weld_model_moves_more.luau).
    if joints.len() > 1 && joints.iter().any(|&id| setup.kind(state.dom.at(id).class) == Kind::WeldConstraint) {
        joints.sort_by_key(|&id| setup.kind(state.dom.at(id).class) != Kind::WeldConstraint);
    }
    let mut at = 0;
    for i in 0..joints.len() {
        let joint = joints[i];
        let kind = setup.kind(state.dom.at(joint).class);
        if kind == Kind::Rotate && state.dom.parent_of(joint) == Some(part) {
            joints[at..=i].rotate_right(1);
            at += 1;
        } else if at == i && matches!(kind, Kind::Solver(_)) {
            at += 1;
        }
    }
}
