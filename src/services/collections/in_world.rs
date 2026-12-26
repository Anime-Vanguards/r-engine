//! What the crate `world` has of `services::collections`, which itself is in `services`

use super::*;
use crate::scheduler::JobTarget;

/// What a queued collection job does (its first argument)
#[doc(hidden)]
pub const CHECK: f64 = 0.0;
#[doc(hidden)]
pub const CHECK_SUBTREE: f64 = 1.0;
#[doc(hidden)]
pub const CHANGED: f64 = 4.0;

#[doc(hidden)]
pub fn defer(state: &mut State, kind: f64, id: usize, instance: InstanceId, property: Option<&str>) {
    let mut args = vec![Value::Number(kind), Value::Number(id as f64)];
    if let Some(property) = property {
        args.push(Value::String(crate::value::Str::from(property)));
    }
    state.sched.defer(JobTarget::Collection(instance), args);
}

#[doc(hidden)]
pub fn below(state: &State, id: InstanceId, root: InstanceId) -> bool {
    id != root && state.dom.is_descendant_of(id, root)
}

/// OnChanged for a property `name` of `id`, queued among the Changed handlers the same change queued (from `mark` on): before those
/// connected before the collection's own connection to the member
fn defer_changed(state: &mut State, reflection: &crate::reflection::Reflection, index: usize, id: InstanceId, name: NameId, mark: usize) {
    let collection = &state.collection.handles.list[index];
    let args = vec![Value::Number(CHANGED), Value::Number(collection.id as f64), Value::String(crate::value::Str::from(reflection.name(name)))];
    let Some(changed) = crate::instance::existing_event(state, id, K::Changed as NameId) else {
        return state.sched.defer(JobTarget::Collection(id), args);
    };
    let serial = collection.serial_of(state, id);
    // (a value object's Changed gives its value, the others' the property's name)
    let valued = crate::instance::is_value_object(reflection, state.dom.at(id).class);
    let text = reflection.name(name);
    let signals = &state.signals;
    state.sched.defer_among(
        JobTarget::Collection(id),
        args,
        mark,
        |job| job.signal == changed && (valued || matches!(job.args.first(), Some(Value::String(given)) if given.as_bytes() == text.as_bytes())),
        |job| matches!(job.target, JobTarget::Handler { connection, .. } if signals.serial(connection).is_some_and(|other| other < serial)),
    );
}

/// A property of `id` changed (instance.rs notify_changed_hooks: after its Changed for a property, which its handlers were queued
/// for from `mark` on, and at the move for Parent)
#[doc(hidden)]
pub fn property_changed(state: &mut State, reflection: &crate::reflection::Reflection, id: InstanceId, name: NameId, mark: usize) {
    if state.collection.handles.live == 0 {
        return;
    }
    for index in 0..state.collection.handles.list.len() {
        let collection = &state.collection.handles.list[index];
        if crate::testing::on() {
            note_handle_visit();
        }
        if collection.destroyed || collection.disabled {
            continue;
        }
        let collection_id = collection.id;
        let inside = below(state, id, collection.root);
        let changed = collection.changed.is_some();
        if name == K::Parent as NameId {
            let held = !collection.held.is_empty();
            if inside {
                let serial = state.signals.next_serial();
                state.collection.handles.list[index].connected.insert(id, serial);
            }
            if inside || held {
                let collection = &state.collection.handles.list[index];
                // (the moved instance joins only if it matched as it moved: one given its tag later joins after that change's
                // signals; what is below it is looked at when the job runs)
                let joinable = inside && query::may_match(state, reflection, id, &collection.selectors);
                let mut args = vec![Value::Number(CHECK_SUBTREE), Value::Number(collection_id as f64), Value::Bool(joinable)];
                args.shrink_to_fit();
                state.sched.defer(JobTarget::Collection(id), args);
            }
        } else if inside && collection.properties.contains(&name) {
            defer(state, CHECK, collection_id, id, None);
        }
        if inside && changed {
            if name == K::Parent as NameId {
                defer(state, CHANGED, collection_id, id, Some(reflection.name(name)));
            } else {
                defer_changed(state, reflection, index, id, name, mark);
            }
        }
    }
}
