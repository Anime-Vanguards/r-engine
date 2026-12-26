//! What the crate `script` has of `lua::curve_keys`, which itself is in `services`

use super::*;
use mlua::prelude::*;
use super::super::Flow;
use super::super::enum_item_value;
use super::super::types::LEnumItem;

/// A number as the keys take one: a number or a string of one.
#[doc(hidden)]
pub fn number_of(lua: &Lua, value: &LuaValue) -> Option<f32> {
    match value {
        LuaValue::Number(n) => Some(*n as f32),
        LuaValue::Integer(n) => Some(*n as f32),
        LuaValue::String(_) => lua.coerce_number(value.clone()).ok().flatten().map(|n| n as f32),
        _ => None,
    }
}

#[doc(hidden)]
pub fn mode_of(engine: &Engine, value: &LuaValue) -> Result<u8, Flow> {
    let item = match value {
        LuaValue::UserData(ud) => ud.borrow::<LEnumItem>().ok().map(|item| item.0),
        _ => None,
    };
    let Some(item) = item else { return raise("Invalid value for enum 'KeyInterpolationMode'") };
    let info = engine.reflection.enum_item_info(item);
    let enum_name = &engine.reflection.enums[info.enum_type as usize].name;
    if &**enum_name != "KeyInterpolationMode" {
        return raise(format!("Invalid type '{enum_name}' for enum 'KeyInterpolationMode'"));
    }
    Ok(info.value as u8)
}

#[doc(hidden)]
pub fn mode_name(mode: u8) -> &'static str {
    match mode {
        0 => "Constant",
        1 => "Linear",
        _ => "Cubic",
    }
}

#[doc(hidden)]
pub fn mode_value(lua: &Lua, engine: &Engine, mode: u8) -> LuaResult<LuaValue> {
    match engine.reflection.enum_item("KeyInterpolationMode", mode_name(mode)) {
        Some(item) => enum_item_value(lua, engine, item),
        None => Ok(LuaValue::Nil),
    }
}

#[doc(hidden)]
pub fn optional(value: Option<f32>) -> LuaValue {
    value.map_or(LuaValue::Nil, |value| LuaValue::Number(value as f64))
}

/// A float32 with nine significant digits, as the keys print.
#[doc(hidden)]
pub fn digits(value: f32) -> String {
    if value.is_nan() {
        return "NAN".into();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-INF".into() } else { "INF".into() };
    }
    lune_roblox::datatypes::types::format_g(value as f64, 9)
}

#[doc(hidden)]
pub fn optional_digits(value: Option<f32>) -> String {
    value.map_or_else(|| "nil".into(), digits)
}

#[doc(hidden)]
pub fn member(key: &LuaValue) -> String {
    match key {
        LuaValue::String(name) => name.to_string_lossy(),
        other => other.type_name().into(),
    }
}
