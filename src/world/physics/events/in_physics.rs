//! What the crate `physics` has of `world::physics::events`, which itself is in `motion`

use super::*;

#[doc(hidden)]
pub fn has_placements(scene: &super::super::Physics) -> bool {
    !scene.events.touches.placements.is_empty()
}

/// Studio 0.747 events/touch-inline-cell-boundary: only a last shared cell lost during
/// a script placement ends the pair, even when it returns before the next physics step.
#[doc(hidden)]
pub fn finish_placements(scene: &mut super::super::Physics, mut separated: impl FnMut([InstanceId; 2]) -> bool) {
    let touches = &mut scene.events.touches;
    for edge in touches.placements.drain(..) {
        let touch = &mut touches.edges[edge];
        if !std::mem::take(&mut touch.placement) || !(touch.open || touch.resumed) || !separated(touch.parts) { continue; }
        touch.restart(&mut touches.transitions);
        touch.resumed = false;
        scene.events.changed_parts.push(touch.parts[0]);
    }
}
