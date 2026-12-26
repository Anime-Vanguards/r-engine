//! What the crate `anim` has of `services::context_actions`, which itself is in `guiserv`

use super::*;
use mlua::prelude::*;

/// A number rounded half away from zero to a 32-bit int (non-finite or out-of-range values become -2147483648).
/// What an int parameter makes of it (Roblox 0.751).
#[inline]
#[doc(hidden)]
pub fn round_int(number: f64) -> i32 {
    let whole = (number.abs() + 0.5).floor().copysign(number);
    if (-2147483648.0..=2147483647.0).contains(&whole) { whole as i32 } else { i32::MIN }
}

/// A priority, an int parameter: a number rounded half away from zero (one an int cannot hold, 0/0 too, is -2147483648), the text of
/// one, or a bool (RunService's bindings alike: tools/parity/probes/render_step_priority.luau, step_binding_priority.luau)
#[doc(hidden)]
pub fn int_argument(lua: &Lua, engine: &Engine, value: &LuaValue, at: usize) -> Result<i32, Flow> {
    let number = match value {
        LuaValue::Nil => return raise(format!("Argument {at} missing or nil")),
        LuaValue::Boolean(on) => f64::from(u8::from(*on)),
        LuaValue::Number(number) => *number,
        LuaValue::Integer(number) => *number as f64,
        text @ LuaValue::String(_) => match lua.coerce_number(text.clone())? {
            Some(number) => number,
            None => return raise("Unable to cast string to int"),
        },
        other => return raise(format!("Unable to cast {} to int", cast_name(engine, other))),
    };
    Ok(round_int(number))
}
