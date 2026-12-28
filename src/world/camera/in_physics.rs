//! What the crate `physics` has of `world::camera`, which itself is in `world`

use super::*;
use mlua::prelude::*;

/// A float argument ([`number_param`](r_engine_script::world::camera::in_script::number_param)), float32
#[doc(hidden)]
pub fn float_argument(_: &Lua, engine: &Engine, args: &Args, at: usize) -> Result<f32, Flow> {
    r_engine_script::world::camera::in_script::number_param(engine, args.get(at), at, "float").map(|number| number as f32)
}
