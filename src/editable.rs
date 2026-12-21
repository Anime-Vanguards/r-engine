//! A playing client's shared EditableMesh and EditableImage budget. Charges model what the device
//! admits, independently of the memory the host uses to represent a mesh or store an image.

use rustc_hash::FxHashMap;

use crate::{ClassId, Engine, InstanceId, Options, RunContext, State, instance};

pub(crate) const PIXEL_BYTES: u64 = 4;

pub(crate) struct Budget {
    remaining: u64,
    charges: FxHashMap<InstanceId, u64>,
}

impl Budget {
    pub fn new(options: &Options) -> Option<Box<Self>> {
        if options.edit_mode() || options.run_context != RunContext::Client {
            return None;
        }
        let remaining = options.profile.device.editable_memory_bytes?;
        Some(Box::new(Self { remaining, charges: FxHashMap::default() }))
    }
}

/// Check before assigning an object id. Report the warning only for calls with a measured diagnostic.
pub(crate) fn create(engine: &Engine, class: ClassId, requested: Option<&str>, charge: impl FnOnce() -> u64) -> Option<InstanceId> {
    let mut state = engine.state.borrow_mut();
    let bytes = state.editable.as_ref().map_or(0, |_| charge());
    if state.editable.as_ref().is_some_and(|budget| bytes > budget.remaining) {
        drop(state);
        if let Some(requested) = requested {
            engine.warn(format!("Failed to create {requested} that was requested due to reaching memory budget limits."));
        }
        return None;
    }
    let id = instance::create(&mut state, &engine.reflection, class);
    if let Some(budget) = &mut state.editable {
        budget.remaining -= bytes;
        budget.charges.insert(id, bytes);
    }
    Some(id)
}

/// Destroy leaves a usable 1x1 image. The last pixel goes back when the object is collected.
pub(crate) fn destroy_image(state: &mut State, id: InstanceId) {
    if let Some(budget) = &mut state.editable
        && let Some(bytes) = budget.charges.get_mut(&id)
    {
        let retained = (*bytes).min(PIXEL_BYTES);
        budget.remaining += *bytes - retained;
        *bytes = retained;
    }
}

/// Destroy can be repeated, and the collector may still see the object after Destroy.
pub(crate) fn release(state: &mut State, id: InstanceId) {
    if let Some(budget) = &mut state.editable
        && let Some(bytes) = budget.charges.remove(&id)
    {
        budget.remaining += bytes;
    }
}
