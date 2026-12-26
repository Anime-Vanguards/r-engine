//! What the crate `services` has of `services::context_actions`, which itself is in `guiserv`

use super::*;

/// The local player's Character was written (services/players.rs): its tools are watched from now on, until another is (nil changes
/// nothing)
#[doc(hidden)]
pub fn character_set(state: &mut State, player: InstanceId, character: InstanceId) {
    if state.collection.departures.local() == Some(player) {
        state.context_actions.watched = Some(character);
        state.context_actions.tool = None;
    }
}

/// `id` joins `parent`'s children (`equipped`) or leaves them, before ChildAdded and ChildRemoved: a Tool of the local player's character
/// fires LocalToolEquipped or LocalToolUnequipped. (A character that gets or loses its tools with it, a write of Character, fires
/// neither; a character anywhere, with or without a Humanoid, does, and the last one still does while Character is nil.)
#[inline]
#[doc(hidden)]
pub fn tool_moved(state: &mut State, reflection: &Reflection, id: InstanceId, parent: InstanceId, equipped: bool) {
    if state.context_actions.watched != Some(parent) {
        return;
    }
    tool_moved_watched(state, reflection, id, equipped);
}

#[inline(never)]
fn tool_moved_watched(state: &mut State, reflection: &Reflection, id: InstanceId, equipped: bool) {
    let Some(names) = state.context_actions.names.clone() else { return };
    if !names.is_tool(reflection, state.dom.at(id).class) {
        return;
    }
    // (the tool MouseButton1 activates: the one that came, none after any left)
    state.context_actions.tool = equipped.then_some(id);
    let Some(event) = (if equipped { names.ev_tool_equipped } else { names.ev_tool_unequipped }) else { return };
    let Some(service) = state.collection.game.and_then(|game| state.dom.find_child_of_class(game, names.service_class)) else { return };
    core::fire_event(state, service, event, vec![Value::Instance(id)]);
}
