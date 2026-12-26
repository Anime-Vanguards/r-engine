//! What the crate `services` has of `services::audio`, which itself is in `guiserv`

use super::*;
use glam::Affine3A;

#[doc(hidden)]
pub fn audio(state: &State) -> Option<&Audio> {
    state.sounds.audio.as_deref()
}

#[doc(hidden)]
pub fn audio_mut(state: &mut State) -> Option<&mut Audio> {
    state.sounds.audio.as_deref_mut()
}

#[doc(hidden)]
pub fn in_data_model(state: &State, id: InstanceId) -> bool {
    state.collection.game.is_some_and(|game| id == game || state.dom.is_descendant_of(id, game))
}

#[doc(hidden)]
pub fn all_of(state: &State, class: ClassId) -> Vec<InstanceId> {
    state.dom.tracked_slots(class).map(|slots| slots.iter().filter_map(|&slot| state.dom.id_at_slot(slot)).collect()).unwrap_or_default()
}

#[doc(hidden)]
pub fn read_place(state: &mut State, engine: &Engine, names: &Names, node: InstanceId) {
    let place = place_of(state, engine, names, node);
    if let Some(audio) = audio_mut(state) {
        audio.places.insert(node, place);
    }
}

/// Every emitter and listener in the DataModel read where it is now
#[doc(hidden)]
pub fn read_places(state: &mut State, engine: &Engine, names: &Names) {
    for class in [names.emitter, names.listener] {
        for node in all_of(state, class) {
            if in_data_model(state, node) {
                read_place(state, engine, names, node);
            }
        }
    }
}

/// A property (Parent aside: [`moved`]), an attribute or a tag of `id` changed: an emitter or a listener is read where it is now.
#[inline]
#[doc(hidden)]
pub fn touched(state: &mut State, id: InstanceId) {
    touched_by(state, id, false);
}

/// [`touched`]; `regrouped`: its AudioInteractionGroup changed, which has every emitter and listener in the DataModel read where it
/// is now (Studio 0.751: audio_place_reads.luau)
#[doc(hidden)]
pub fn touched_by(state: &mut State, id: InstanceId, regrouped: bool) {
    let Some(audio) = audio(state) else { return };
    let class = state.dom.at(id).class;
    if class != audio.names.emitter && class != audio.names.listener || !in_data_model(state, id) {
        return;
    }
    if let Some(engine) = audio.engine.upgrade() {
        let names = audio.names.clone();
        if regrouped {
            read_places(state, &engine, &names);
        } else {
            read_place(state, &engine, &names, id);
        }
    }
}

// Attenuation and audibility

/// Where an emitter or a listener is: its parent part's CFrame, an Attachment's WorldCFrame, a Model's pivot, a Camera's CFrame
#[doc(hidden)]
pub fn place_of(state: &State, engine: &Engine, names: &Names, node: InstanceId) -> Option<Affine3A> {
    let parent = state.dom.parent_of(node)?;
    let reflection = &engine.reflection;
    let class = state.dom.at(parent).class;
    if reflection.is_a(class, "BasePart") || reflection.is_a(class, "Attachment") {
        Some(crate::world::world_cframe(state, engine, parent))
    } else if reflection.is_a(class, "Model") {
        Some(crate::world::model_pivot(state, engine, parent))
    } else if reflection.is_a(class, "Camera") {
        Some(crate::world::frame::affine_of(state.dom.raw_get(parent, names.cframe)))
    } else {
        None
    }
}
