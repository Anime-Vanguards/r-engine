//! What the crate `kinds` has of `lua::raw`, which itself is in `engine`

use super::*;
use std::cell::RefCell;

thread_local! {
    #[doc(hidden)]
    pub static SYNC_MOVED: RefCell<Vec<Moved>> = const { RefCell::new(Vec::new()) };
    #[doc(hidden)]
    pub static SYNC_WALK: RefCell<Vec<InstanceId>> = const { RefCell::new(Vec::new()) };
}
