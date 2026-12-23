//! What the crate `luacore` has of `lua::instance`, which itself is in `lualib`



#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct WritePlan {
    /// Changed-write price by where the instance is ([`write_place`]): `[out of the DataModel, in it, out of it under a layer
    /// collector, in it under one]`, a part's and a Camera's third its price in the Workspace (cost.rs write_by_place), scaled by
    /// `place_write_scale`.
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

#[doc(hidden)]
pub const EMPTY_WRITE_PLAN: WritePlan = WritePlan { price: [0.0; 4], replicated: [0.0, 0.0], flags: 0, part_changes: 0, siblings: 0 };
