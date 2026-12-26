//! What the crate `physics` has of `world::camera`, which itself is in `world`

use super::*;
use mlua::prelude::*;

/// A float argument: a number, a boolean (true is 1), or a string that reads as a number; float32.
#[doc(hidden)]
pub fn float_argument(lua: &Lua, engine: &Engine, args: &Args, at: usize) -> Result<f32, Flow> {
    match args.get(at) {
        LuaValue::Nil => raise(format!("Argument {at} missing or nil")),
        LuaValue::Number(number) => Ok(*number as f32),
        LuaValue::Integer(number) => Ok(*number as f32),
        LuaValue::Boolean(on) => Ok(u8::from(*on) as f32),
        value @ LuaValue::String(_) => match lua.coerce_number(value.clone())? {
            Some(number) => Ok(number as f32),
            None => raise("Unable to cast string to float"),
        },
        other => raise(format!("Unable to cast {} to float", cast_name(engine, other))),
    }
}
