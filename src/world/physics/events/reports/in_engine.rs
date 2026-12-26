//! What the crate `engine` has of `world::physics::events::reports`, which itself is in `motion`

use super::*;
use crate::instance;
use crate::value::Value;
use crate::world::ownership;
use crate::world::physics::events::in_kinds::TouchNames;

/// Fires Touched or TouchEnded on the `ends` of a pair, and a Touched that begins on an end that is a part of a listening Humanoid's
/// character (`limbs`, [`super::sync_humanoid`]) on that Humanoid too, with the other part and the limb, unless the other part is of the
/// same character ("This event will not fire when limbs belonging to the Humanoid come into contact with themselves", Roblox's Humanoid
/// reference). A part or Humanoid that has no listener left after it is `spent`.
#[doc(hidden)]
pub fn fire(state: &mut State, names: &TouchNames, began: bool, (a, b): PartPair, ends: u8, limbs: [Option<InstanceId>; 2], spent: &mut Vec<InstanceId>) -> bool {
    let event = if began { names.begin } else { names.end };
    let mut fired = false;
    if state.dom.get(a).is_none() || state.dom.get(b).is_none() { return false; }
    for (end, (part, other)) in [(a, b), (b, a)].into_iter().enumerate() {
        if ends & (1 << end) == 0 { continue; }
        if instance::has_event_handlers(state, part, event) {
            instance::fire_event(state, part, event, vec![Value::Instance(other)]);
            fired = true;
            if !instance::has_event_handlers(state, part, names.begin) && !instance::has_event_handlers(state, part, names.end) {
                spent.push(part);
            }
        }
        let Some(humanoid) = limbs[end].filter(|&humanoid| began && state.dom.get(humanoid).is_some()) else { continue };
        let own = state.dom.at(humanoid).parent.is_some_and(|character| other == character || state.dom.is_descendant_of(other, character));
        if !own && instance::has_event_handlers(state, humanoid, names.begin) {
            instance::fire_event(state, humanoid, names.begin, vec![Value::Instance(other), Value::Instance(part)]);
            fired = true;
            if !instance::has_event_handlers(state, humanoid, names.begin) { spent.push(humanoid); }
        }
    }
    fired
}

/// Client: whether the touches its step finds are kept for the server ([`Reports::found`]).
#[doc(hidden)]
pub fn reporting(state: &State) -> bool {
    ownership::simulates_for_server(state)
}
