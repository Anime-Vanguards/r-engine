//! What the crate `kinds` has of `lua::raw`, which itself is in `engine`

use super::*;
use std::cell::RefCell;

/// A parent change the anchor table has not seen yet.
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Moved {
    #[doc(hidden)]
    pub id: InstanceId,
    /// The DataModel membership of the subtree changed: re-anchor the whole subtree
    #[doc(hidden)]
    pub subtree: bool,
    #[doc(hidden)]
    pub unparented: bool,
}

thread_local! {
    #[doc(hidden)]
    pub static SYNC_MOVED: RefCell<Vec<Moved>> = const { RefCell::new(Vec::new()) };
    #[doc(hidden)]
    pub static SYNC_WALK: RefCell<Vec<InstanceId>> = const { RefCell::new(Vec::new()) };
}
