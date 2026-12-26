//! What the crate `kinds` has of `census`, which itself is in `engine`

use std::cell::Cell;

thread_local! {
    #[doc(hidden)]
    pub static ACTIVE: Cell<bool> = const { Cell::new(false) };
}

/// Whether a census was installed on this thread (its callback stays when a profile ends)
#[doc(hidden)]
pub fn installed() -> bool {
    ACTIVE.with(Cell::get)
}
