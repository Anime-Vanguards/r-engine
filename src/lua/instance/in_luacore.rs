//! What the crate `luacore` has of `lua::instance`, which itself is in `lualib`

pub use crate::lua::raw::in_base::WritePlan;

#[doc(hidden)]
pub const EMPTY_WRITE_PLAN: WritePlan = WritePlan { price: [0.0; 4], replicated: [0.0, 0.0], flags: 0, part_changes: 0, siblings: 0 };
