//! What the crate `kinds` has of `project`, which itself is in `project`

use super::*;

thread_local! {
    /// The tables of this thread's last mount over several roots, emptied, for its next one ([`begin_root_listings`]): a
    /// batch's or a service's worker mounts job after job, and every mount made three tables of 400 KiB together, grew
    /// them and handed them to the pool to free
    pub static SPARE_ROOT_LISTINGS: std::cell::Cell<Option<Box<RootListings>>> = const { std::cell::Cell::new(None) };
}
