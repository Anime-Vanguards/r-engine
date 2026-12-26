//! What the crate `base` has of `lua::raw`, which itself is in `engine`

use std::ffi::c_int;

/// The userdata tag of Instances (mlua uses 1 and its internal destructor tag).
pub const INSTANCE_TAG: c_int = 73;
