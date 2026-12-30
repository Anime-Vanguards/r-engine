//! What the crate `gui` has of `instance`, which itself is in `engine`

use super::*;

/// GetPropertyChangedSignal's signal for `name` (created on first use).
pub fn property_signal(state: &mut State, reflection: &Reflection, id: InstanceId, name: NameId) -> SignalId {
    if let Some(signal) = state.dom.at(id).cold().signals.as_ref().and_then(|s| s.property(name)) {
        return signal;
    }
    if let Some(index) = &mut state.layout_signals {
        index.note(reflection, &state.dom, id, name);
    }
    // tostring reads "Signal SizeChanged" and diagnostics "Object.SizeChanged" (measured in a playing client, Studio 0.744)
    let changed = format!("{}Changed", reflection.name(name));
    let signal = state.signals.create_property(Str::from(changed.as_str()), Str::from(format!("Object.{changed}").as_str()));
    state
        .dom
        .at_mut(id)
        .cold_mut().signals
        .get_or_insert_with(Box::default)
        .properties
        .push((name, signal));
    signal
}
