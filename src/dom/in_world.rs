//! The `dom` operations compiled in `r-engine-engine`.

use super::*;
use std::rc::Rc;

/// Methods of `Dom` that need what only this crate and those above it have
#[doc(hidden)]
pub trait DomInWorld: ::core::marker::Sized {
    /// Takes `ticks` physics steps' worth of [`crate::scene::world::frame::settled`] to the rotation of a part that isn't turning; false while
    /// the last of them still changed it.
    fn settle_rotation(&mut self, id: InstanceId, cframe_name: NameId, ticks: usize) -> bool;
}

impl DomInWorld for Dom {
    fn settle_rotation(&mut self, id: InstanceId, cframe_name: NameId, ticks: usize) -> bool {
        use rbx_dom_weak::types::Variant;
        let Some(Value::Dom(stored)) = self.raw_get(id, cframe_name) else { return true };
        let Variant::CFrame(mut cframe) = **stored else { return true };
        let old = cframe.orientation;
        let mut settled = false;
        for _ in 0..ticks {
            let next = crate::scene::world::frame::settled(&cframe.orientation);
            settled = next == cframe.orientation;
            if settled { break; }
            cframe.orientation = next;
        }
        if cframe.orientation == old { return true; }
        let row_finite = |row: &rbx_dom_weak::types::Vector3| row.x.is_finite() && row.y.is_finite() && row.z.is_finite();
        let turned = &cframe.orientation;
        if ![&turned.x, &turned.y, &turned.z].into_iter().all(row_finite) { return true; }
        self.at_mut(id).store(cframe_name, Value::Dom(Rc::new(Variant::CFrame(cframe))));
        self.motion_changed(id, MOTION_CFRAME, [cframe_name; 5]);
        settled
    }
}
