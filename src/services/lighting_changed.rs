//! Lighting.LightingChanged(skyChanged), from Roblox's reference (create.roblox.com/docs/reference/engine/classes/Lighting):
//!
//! - It "fires when a `Lighting` property is changed or a `Sky` is added or removed from `Lighting`"; FogColor, FogStart and FogEnd
//!   "will not fire this event".
//! - skyChanged is "`true` when a `Sky` is added or removed, or when a Sky property other than `SkyboxOrientation` changes. `false` for
//!   Lighting property changes, Atmosphere property changes, and SkyboxOrientation changes."
//!
//! Where Studio 0.751 does otherwise (the docs_lighting probe, a client and a server), it is followed: GlobalShadows fires with false,
//! though the page says it "will not fire this event", and a change to an Atmosphere in Lighting (its Density) fires nothing.
//!
//! A class's properties are those it declares itself (its Name is Instance's). A change the engine stores once is one event, so ClockTime
//! and TimeOfDay, two views of one value, fire one. The reference doesn't say what adding or removing an Atmosphere does: nothing fires.

use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::{ClassId, Engine, InstanceId, NameId, State, instance as core, value::Value};

/// Lighting's properties whose changes fire nothing
const QUIET: [&str; 3] = ["FogColor", "FogStart", "FogEnd"];

#[doc(hidden)]
pub fn install(engine: &Rc<Engine>) {
    let reflection = &engine.reflection;
    let (Some(lighting), Some(sky), Some(event)) = (reflection.class_id("Lighting"), reflection.class_id("Sky"), reflection.name_id("LightingChanged")) else { return };
    // Each watched property, with skyChanged
    let mut watched: FxHashMap<(ClassId, NameId), bool> = FxHashMap::default();
    for class in [lighting, sky] {
        for &property in reflection.class(class).properties.keys().filter(|&&property| reflection.declaring_class(class, property) == class) {
            let name = reflection.name(property);
            if class != lighting || !QUIET.contains(&name) {
                watched.insert((class, property), class == sky && name != "SkyboxOrientation");
            }
        }
    }
    let mut names: Vec<NameId> = watched.keys().map(|&(_, name)| name).collect();
    names.sort_unstable();
    names.dedup();
    let fire = move |state: &mut State, id: InstanceId, sky_changed: bool| core::fire_event(state, id, event, vec![Value::Bool(sky_changed)]);
    let mut hooks = engine.hooks.borrow_mut();
    hooks.add_non_motion_hook(&names, Box::new(move |state, id, name| {
        let instance = state.dom.at(id);
        let Some(&sky_changed) = watched.get(&(instance.class, name)) else { return };
        let at = if instance.class == lighting { Some(id) } else { instance.parent.filter(|&parent| state.dom.at(parent).class == lighting) };
        if let Some(at) = at {
            fire(state, at, sky_changed);
        }
    }));
    // (a Sky added fires twice: Studio 0.751, a client and a server, events_fired's lighting-sky; one removed is not recorded and
    // fires once)
    hooks.hierarchy_changed.push(Box::new(move |state, id, old, new| {
        if state.dom.at(id).class != sky {
            return;
        }
        if let Some(parent) = old.filter(|&parent| state.dom.at(parent).class == lighting) {
            fire(state, parent, true);
        }
        if let Some(parent) = new.filter(|&parent| state.dom.at(parent).class == lighting) {
            fire(state, parent, true);
            fire(state, parent, true);
        }
    }));
}
