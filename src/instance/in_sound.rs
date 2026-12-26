//! What the crate `sound` has of `instance`, which itself is in `engine`

use super::*;

#[inline(never)]
#[doc(hidden)]
pub fn finish_crossing_sounds(state: &mut State, reflection: &Reflection, start: usize, inside: bool) {
    MOVE_SOUNDS.with(|cell| {
        let mut buf = cell.borrow_mut();
        if start < buf.len() {
            crate::world::sound::tree_moved_list(state, reflection, &buf[start..], inside);
        }
        buf.truncate(start);
        if buf.is_empty() && buf.capacity() > SCRATCH_CAP {
            buf.shrink_to(SCRATCH_CAP);
        }
    });
}
