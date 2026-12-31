//! What the crate `vm` has of `lua::raw`, which itself is in `engine`

use std::ffi::c_int;

/// The userdata tag of Instances.
pub const INSTANCE_TAG: c_int = 73;

#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct WritePlan {
    /// Changed-write price by where the instance is ([`write_place`]): `[out of the DataModel, in it, out of it under a layer
    /// collector, in it under one]`. A part's and a Camera's third slot is its Workspace price (cost.rs write_by_place).
    /// Only a part's Workspace geometry writes take the match place scale.
    #[doc(hidden)]
    pub price: [f64; 4],
    /// Server replicated write extra `[no_client, clients]` when `SERVER_REPLICATED`, else `[0.0, 0.0]`.
    #[doc(hidden)]
    pub replicated: [f64; 2],
    #[doc(hidden)]
    pub flags: u16,
    /// `cost::part_changes(property, false)` for a `BasePart` (1..=5), 0 otherwise.
    #[doc(hidden)]
    pub part_changes: u8,
    /// `cost::sibling_changes(property)` where a change pays for the children of the part holding this one ([`pays_siblings`]), 0
    /// otherwise.
    #[doc(hidden)]
    pub siblings: u8,
}
