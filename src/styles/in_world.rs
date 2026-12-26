//! What the crate `world` has of `styles`, which itself is in `gui`

use super::*;
use crate::instance as core;

/// Before a change of a GuiState a layer stored notifies (instance.rs notify_changed): the stored state `id` had before this
/// frame's first change of it, so the state pass leaves one put back by then alone (resolve.rs state_pass). A pass-driven flip
/// (no stored state before or now) notes nothing: its root always restyles.
#[doc(hidden)]
pub fn gui_state_changing(state: &mut State, id: InstanceId, old: Option<&Value>) {
    let pass = &state.styles.pass;
    if !pass.live || pass.flipping || (old.is_none() && state.dom.raw_get(id, state.styles.gui_state).is_none()) {
        return;
    }
    let was = old.cloned().unwrap_or(Value::Nil);
    state.styles.pass.state_was.entry(id).or_insert(was);
}

/// Whether GuiObject `id`'s own Interactable is false or, where its own is not, its styled one (measured in a 0.747 client,
/// ST4b st4_interact, two sessions: a rule's Interactable false makes a button and its child NonInteractable, with Changed
/// "GuiState" on both, the :NonInteractable style, no hover or press; the rule gone, both Idle and hovered again)
#[inline]
fn interactable_off(state: &State, names: &Names, id: InstanceId) -> bool {
    state.dom.raw_get(id, names.interactable).and_then(Value::as_bool) == Some(false)
        || (!state.styles.pass.ni_off.is_empty() && state.styles.pass.ni_off.contains(&id))
}

/// Whether a GuiObject `id` is not Interactable, or one above it is not (own or styled: [`interactable_off`])
#[doc(hidden)]
pub fn non_interactable(state: &State, names: &Names, reflection: &Reflection, id: InstanceId) -> bool {
    let mut at = Some(id);
    while let Some(here) = at {
        let instance = state.dom.at(here);
        if reflection.class(instance.class).flags & crate::reflection::class_flags::GUI_OBJECT != 0 && interactable_off(state, names, here) {
            return true;
        }
        at = instance.parent;
    }
    false
}

/// Before a change of `name` notifies (instance.rs notify_changed): a change of a GuiObject's Interactable changes the GuiState of it
/// and of the GuiObjects below it no further one holds back, each firing Changed "GuiState" before Interactable's own (measured,
/// tools/parity/probes/style_signals.luau "Interactable true": GuiState, then Interactable)
#[doc(hidden)]
pub fn before_changed(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, name: NameId, old: Option<&Value>) {
    // (every changed write passes here: one compare for any other property)
    if state.styles.names.as_ref().is_none_or(|names| names.interactable != name) {
        return;
    }
    let Some(names) = state.styles.names else { return };
    if !reflection.class(state.dom.at(id).class).is_a(names.gui_object) {
        return;
    }
    // (a styled Interactable false holds the object NonInteractable whatever its own value does)
    let styled_off = !state.styles.pass.ni_off.is_empty() && state.styles.pass.ni_off.contains(&id);
    let now = state.dom.raw_get(id, names.interactable).and_then(Value::as_bool).unwrap_or(true) && !styled_off;
    let was = old.and_then(Value::as_bool).unwrap_or(true) && !styled_off;
    if now == was {
        return;
    }
    state.styles.pass.flipping = true;
    flip_gui_state(state, reflection, hooks, &names, id);
    state.styles.pass.flipping = false;
}

/// Object `id`'s Interactable (own or styled) flipped: fires Changed "GuiState" on it and on each GuiObject below it whose own
/// Interactable does not keep it NonInteractable either way, in that order; nothing when a GuiObject above it is not Interactable
#[doc(hidden)]
pub fn flip_gui_state(state: &mut State, reflection: &Reflection, hooks: &Hooks, names: &Names, id: InstanceId) {
    if state.dom.get(id).is_none() || state.dom.at(id).parent.is_some_and(|parent| non_interactable(state, names, reflection, parent)) {
        return;
    }
    let mut flipped = vec![id];
    let mut stack: Vec<InstanceId> = state.dom.at(id).children.iter().rev().copied().collect();
    while let Some(at) = stack.pop() {
        let instance = state.dom.at(at);
        if reflection.class(instance.class).is_a(names.gui_object) {
            if interactable_off(state, names, at) {
                continue;
            }
            flipped.push(at);
        }
        stack.extend(state.dom.at(at).children.iter().rev().copied());
    }
    for at in flipped {
        core::notify_changed(state, reflection, hooks, at, names.gui_state, None);
    }
}
