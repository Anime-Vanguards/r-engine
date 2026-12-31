//! The `world::parts` operations compiled in `r-engine-world`.

use super::*;
use glam::Vec3;
use crate::luau::prelude::*;

#[doc(hidden)]
pub fn vector_value(lua: &Lua, engine: &Engine, vector: Vec3) -> Ret {
    Ok(values([crate::views::lua::convert::to_lua(lua, engine, &frame::vector_value(vector))?]))
}
