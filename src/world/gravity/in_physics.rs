//! What the crate `physics` has of `world::gravity`, which itself is in `motion`

use super::*;

/// A joint started a link: a client works out the motion of the joint's end on the side that keeps its root, and keeps it in the body
/// of each part from the root down to that end (`path`, the root first: world/joints.rs root_path), from the root's motion as it is now
/// (Studio 0.747, a playing client and its server: a chain welded on a part at a time to a moving part, then a part of it anchored or
/// split off, reads the motion the join left in it, and a part beyond that end none; a later write to the root leaves it as the join
/// left it; tools/parity/probes/assembly_motion.luau). A script's read of where a part is or how it moves keeps its motion in its
/// body the same way ([`placed_read`]).
#[doc(hidden)]
pub fn hold_path(state: &mut State, path: &[InstanceId]) {
    let Some(setup) = state.gravity.setup.clone() else { return };
    let Some((&root, rest)) = path.split_first() else { return };
    hold(state, &setup, root, rest);
}
