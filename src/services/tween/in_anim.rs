//! What the crate `anim` has of `services::tween`, which itself is in `guiserv`

use super::*;
use mlua::prelude::*;

/// A script value's name in "Unable to cast X to Y" as TweenService's and GuiObject's tween methods write it (measured, Studio
/// 0.747, a playing client and a server: tools/parity/probes/tween_args.luau): "double", "bool", "Array" for a table that is
/// empty or has an array part, "Dictionary" for another, "Function" (a C function too), an enum item's enum ("Unable to cast
/// EasingStyle to TweenInfo"), "null" for a userdata of no type (`newproxy()`), else the value's type ("string", "Instance").
#[doc(hidden)]
pub fn cast_name(engine: &Engine, value: &LuaValue) -> String {
    match value {
        LuaValue::Number(_) | LuaValue::Integer(_) => "double".into(),
        LuaValue::Boolean(_) => "bool".into(),
        LuaValue::Table(table) => if table.raw_len() > 0 || table.is_empty() { "Array" } else { "Dictionary" }.into(),
        LuaValue::Function(_) => "Function".into(),
        LuaValue::UserData(ud) if ud.is::<crate::lua::types::LEnumItem>() => match ud.borrow::<crate::lua::types::LEnumItem>() {
            Ok(item) => engine.reflection.enum_item_type_name(item.0).to_string(),
            Err(_) => "EnumItem".into(),
        },
        other => match typeof_value(engine, other).as_str() {
            "userdata" => "null".into(),
            name => name.into(),
        },
    }
}

/// A method's enum argument at `at` (1 is the first after self), as Studio 0.747 casts it: an item of the enum, an item's
/// name or value; nil raises "Argument 2 missing or nil" and anything else names what it was ("Unable to cast double to
/// EasingStyle" for 13, "... string to EasingDirection" for a name no item has, "... EasingDirection to EasingStyle" for
/// another enum's item).
#[doc(hidden)]
pub fn enum_arg(lua: &Lua, engine: &Engine, args: &super::super::Args, at: usize, enum_name: &str) -> Result<EnumItemId, Flow> {
    let value = args.get(at);
    if value.is_nil() {
        return raise_plain(format!("Argument {at} missing or nil"));
    }
    let item = engine.reflection.enum_id(enum_name).and_then(|id| convert::coerce_enum_arg(lua, engine, id, value));
    match item {
        Some(item) => Ok(item),
        None => {
            let other = match value {
                LuaValue::UserData(ud) => ud.borrow::<crate::lua::types::LEnumItem>().ok().map(|item| engine.reflection.enum_item_type_name(item.0).to_string()),
                _ => None,
            };
            raise_plain(format!("Unable to cast {} to {enum_name}", other.unwrap_or_else(|| cast_name(engine, value))))
        }
    }
}
