//! The `world::camera` operations compiled in `r-engine-engine`.

use super::*;
use mlua::prelude::*;
use crate::world::camera::in_engine::number_param;

/// A float argument ([`number_param`]), float32
#[doc(hidden)]
pub fn float_argument(_: &Lua, engine: &Engine, args: &Args, at: usize) -> Result<f32, Flow> {
    number_param(engine, args.get(at), at, "float").map(|number| number as f32)
}

/// An int argument as a client casts it: rounded half away from zero, the int's least past its range.
#[doc(hidden)]
pub fn int_argument(lua: &Lua, engine: &Engine, args: &Args, at: usize) -> Result<i32, Flow> {
    let value = args.get(at);
    let number = match value {
        LuaValue::Nil => return crate::lua::raise(format!("Argument {at} missing or nil")),
        LuaValue::Number(number) => *number,
        LuaValue::Integer(number) => *number as f64,
        LuaValue::Boolean(on) => f64::from(u8::from(*on)),
        LuaValue::String(_) => match lua.coerce_number(value.clone())? {
            Some(number) => number,
            None => return crate::lua::raise("Unable to cast string to int"),
        },
        other => return crate::lua::raise(format!("Unable to cast {} to int", crate::world::camera::in_engine::cast_name(engine, other))),
    };
    let rounded = number.round();
    Ok(if (-2147483648.0..=2147483647.0).contains(&rounded) { rounded as i32 } else { i32::MIN })
}
