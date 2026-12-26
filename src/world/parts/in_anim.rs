//! What the crate `anim` has of `world::parts`, which itself is in `world`

use super::*;
use glam::Vec3;
use mlua::prelude::*;

#[doc(hidden)]
pub fn vector_value(lua: &Lua, engine: &Engine, vector: Vec3) -> Ret {
    Ok(values([crate::lua::convert::to_lua(lua, engine, &frame::vector_value(vector))?]))
}
