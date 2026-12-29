//! What the crate `physics` has of `world::camera`, which itself is in `world`

use super::*;
use mlua::prelude::*;
use r_engine_engine::world::camera::in_engine::number_param;

/// A float argument ([`number_param`]), float32
#[doc(hidden)]
pub fn float_argument(_: &Lua, engine: &Engine, args: &Args, at: usize) -> Result<f32, Flow> {
    number_param(engine, args.get(at), at, "float").map(|number| number as f32)
}
