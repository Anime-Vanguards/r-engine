//! A playing client's shared EditableMesh and EditableImage budget. Charges model what the device
//! admits, independently of the memory the host uses to represent a mesh or store an image.


use crate::{ClassId, Engine, InstanceId, State, cost, instance};

#[doc(hidden)]
pub use r_engine_kinds::editable::in_base;
pub(crate) use in_base::{Budget, PIXEL_BYTES};

#[doc(hidden)]
pub enum ImageOp {
    Write,
    Read,
    Draw,
}

#[doc(hidden)]
pub fn image_work(engine: &Engine, op: ImageOp, width: usize, height: usize) {
    let state = engine.state.borrow();
    let sched = &state.sched;
    if width == 0 || height == 0 || sched.is_muted() {
        return;
    }
    let rows = height as u64;
    let bytes = width as u64 * rows * PIXEL_BYTES;
    sched.touched.borrow_mut().count(|ops| {
        let (work, (per_byte, per_row)) = match op {
            ImageOp::Write => (&mut ops.image_write, cost::IMAGE_WRITE),
            ImageOp::Read => (&mut ops.image_read, cost::IMAGE_READ),
            ImageOp::Draw => (&mut ops.image_draw, cost::IMAGE_DRAW),
        };
        work.bytes += bytes;
        work.rows += rows;
        let seconds = bytes as f64 * per_byte + rows as f64 * per_row;
        if seconds > 0.0 {
            sched.charge_change(seconds);
        }
    });
}

/// Check before assigning an object id. Report the warning only for calls with a measured diagnostic.
#[doc(hidden)]
pub fn create(engine: &Engine, class: ClassId, requested: Option<&str>, charge: impl FnOnce() -> u64) -> Option<InstanceId> {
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
#[doc(hidden)]
pub fn destroy_image(state: &mut State, id: InstanceId) {
    if let Some(budget) = &mut state.editable
        && let Some(bytes) = budget.charges.get_mut(&id)
    {
        let retained = (*bytes).min(PIXEL_BYTES);
        budget.remaining += *bytes - retained;
        *bytes = retained;
    }
}

/// Destroy can be repeated, and the collector may still see the object after Destroy.
#[doc(hidden)]
pub fn release(state: &mut State, id: InstanceId) {
    if let Some(budget) = &mut state.editable
        && let Some(bytes) = budget.charges.remove(&id)
    {
        budget.remaining += bytes;
    }
}
