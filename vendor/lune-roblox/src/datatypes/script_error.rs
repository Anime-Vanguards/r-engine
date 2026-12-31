//! Plain reflected errors and Luau errors positioned at the call site.
use super::types::EnumItem;
use crate::bindings::*;
pub fn script_error(message: impl Into<String>, positioned: bool) -> LuaError {
    if positioned { LuaError::at_caller(message) } else { LuaError::message(message) }
}
/// Fetch a raw metatable entry, even on a locked host userdata. Never run
/// the metatable's own __index while formatting an error.
pub(crate) fn metafield(lua: &Lua, value: &LuaValue, name: &str) -> Option<LuaValue> {
    // SAFETY: lua_getmetatable does not invoke script or raise. with_state
    // restores both slots on every exit. Root the table before leaving it.
    let mt = unsafe {
        lua.with_state(2, |state| {
            lua.push_value(value).ok()?;
            if r_engine_luau::ffi::lua_getmetatable(state, -1) == 0 {
                return None;
            }
            lua.stack_value(-1).ok()
        })
    }
    .ok()??;
    mt.as_table().ok()?.raw_get(&LuaValue::String(lua.create_string(name).ok()?)).ok()
}

pub fn type_name(lua: &Lua, value: &LuaValue) -> String {
    match value {
        LuaValue::Vector(_) => "Vector3".into(),
        LuaValue::UserData(ud) => ud
            .tag()
            .ok()
            .and_then(tag_name)
            .map(str::to_owned)
            // The VM resolves both a tagged userdata and a registered proxy.
            .or_else(|| unsafe {
                lua.with_state(1, |state| {
                    lua.push_value(value).ok()?;
                    let name = r_engine_luau::ffi::luaL_typename(state, -1);
                    Some(std::ffi::CStr::from_ptr(name).to_string_lossy().into_owned())
                }).ok()?
            })
            .unwrap_or_else(|| "userdata".into()),
        _ => value.type_name().into(),
    }
}
pub fn cast_name(lua: &Lua, value: &LuaValue) -> String {
    match value {
        LuaValue::Number(_) => "double".into(),
        LuaValue::Boolean(_) => "bool".into(),
        LuaValue::Table(t) => if t.raw_len().unwrap_or_default() > 0 || t.pairs().is_ok_and(|pairs| pairs.is_empty()) {
            "Array"
        } else {
            "Dictionary"
        }
        .into(),
        LuaValue::Function(_) => "Function".into(),
        LuaValue::UserData(ud) if ud.is::<super::types::CFrame>() => "CoordinateFrame".into(),
        LuaValue::UserData(ud) if ud.is::<EnumItem>() => {
            ud.with::<EnumItem, _>(|v| v.parent.to_string()).unwrap_or_else(|_| "EnumItem".into())
        }
        _ => type_name(lua, value),
    }
}
/// `invalid argument #<index>[ to '<function>'] (<expected> expected, got <type>)`, from the calling line: a client
/// names the function in a `.` call and not in a `:` call (a method takes the `:` form for arguments after self, the
/// call a script makes; self itself is wrong only in a `.` call).
pub fn invalid_argument(lua: &Lua, index: usize, function: Option<&str>, expected: &str, value: &LuaValue) -> LuaError {
    let to = function.map(|name| format!(" to '{name}'")).unwrap_or_default();
    script_error(format!("invalid argument #{index}{to} ({expected} expected, got {})", type_name(lua, value)), true)
}

/// `missing argument #<index>[ to '<function>'] (<expected> expected)`, from the calling line: no value at all was
/// passed there (an explicit nil is an invalid argument).
pub fn missing_argument(index: usize, function: Option<&str>, expected: &str) -> LuaError {
    let to = function.map(|name| format!(" to '{name}'")).unwrap_or_default();
    script_error(format!("missing argument #{index}{to} ({expected} expected)"), true)
}

/// The reflection's `Argument <index> missing or nil`, without a position.
pub fn argument_missing(index: usize) -> LuaError {
    script_error(format!("Argument {index} missing or nil"), false)
}

/// The reflection's `Unable to cast <value's type> to <to>`, without a position.
pub fn unable_to_cast(lua: &Lua, value: &LuaValue, to: &str) -> LuaError {
    script_error(format!("Unable to cast {} to {to}", cast_name(lua, value)), false)
}

/// A number as a client's Luau checks read one (`luaL_checknumber`): a number, or a string Luau reads as one.
pub fn luau_number(lua: &Lua, value: &LuaValue) -> Option<f64> {
    match value {
        LuaValue::Number(n) => Some(*n),

        LuaValue::String(_) => lua.coerce_number(value).ok().flatten(),
        _ => None,
    }
}

/// A number as a client's reflection casts one to a float: a number, a string Luau reads as one (hex and spaces
/// included: `"0x1"`, `" 0.5 "`), or a boolean (1 or 0), measured with Lerp's alpha.
pub fn reflected_float(lua: &Lua, value: &LuaValue) -> Option<f64> {
    match value {
        LuaValue::Boolean(on) => Some(if *on { 1.0 } else { 0.0 }),
        other => luau_number(lua, other),
    }
}

/// The userdata of type `T` a value is, if it is one.
pub fn userdata_of<T: Datatype + 'static>(value: Option<&LuaValue>) -> Option<Snapshot<T>> {
    match value {
        Some(LuaValue::UserData(ud)) => ud.snapshot::<T>().ok(),
        _ => None,
    }
}

/// Self of a method a client checks in Luau, named as a `.` call names it (only a `.` call can pass a wrong self):
/// `missing argument #1 to '<method>' (<T> expected)` with no value, `invalid argument #1 to '<method>' (<T> expected,
/// got <type>)` with another.
pub fn luau_self<T: Datatype + 'static>(args: &Args, method: &str, type_name: &str) -> LuaResult<Snapshot<T>> {
    match args.first() {
        None => Err(missing_argument(1, Some(method), type_name)),
        Some(value) => {
            userdata_of::<T>(Some(value)).ok_or_else(|| invalid_argument(args.lua, 1, Some(method), type_name, value))
        }
    }
}

/// Argument `index` (1-based, self being 1) of a method a client checks in Luau: names `method` on a `.` call and
/// omits it on a `:` call.
pub fn luau_arg_named<T: Datatype + 'static>(
    args: &Args,
    index: usize,
    method: &str,
    type_name: &str,
) -> LuaResult<Snapshot<T>> {
    let function = (!args.colon).then_some(method);
    match args.get(index - 1) {
        None => Err(missing_argument(index, function, type_name)),
        Some(value) => {
            userdata_of::<T>(Some(value)).ok_or_else(|| invalid_argument(args.lua, index, function, type_name, value))
        }
    }
}

/// Invalid argument `index` (1-based) of a method: names `method` on a `.` call and omits it on a `:` call.
pub fn invalid_method_arg(args: &Args, index: usize, method: &str, expected: &str, value: &LuaValue) -> LuaError {
    invalid_argument(args.lua, index, (!args.colon).then_some(method), expected, value)
}

/// Missing argument `index` (1-based) of a method: names `method` on a `.` call and omits it on a `:` call.
pub fn missing_method_arg(args: &Args, index: usize, method: &str, expected: &str) -> LuaError {
    missing_argument(index, (!args.colon).then_some(method), expected)
}

/// Argument `index` (1-based) a client's reflection casts to `to`: `Argument <index> missing or nil`, `Unable to cast
/// <type> to <to>`.
pub fn reflected_arg<T: Datatype + 'static>(args: &Args, index: usize, to: &str) -> LuaResult<Snapshot<T>> {
    match args.get(index - 1) {
        None | Some(LuaValue::Nil) => Err(argument_missing(index)),
        Some(value) => userdata_of::<T>(Some(value)).ok_or_else(|| unable_to_cast(args.lua, value, to)),
    }
}

/// Argument `index` (1-based) a client's reflection casts to a float ([`reflected_float`]).
pub fn reflected_float_arg(lua: &Lua, args: &Args, index: usize) -> LuaResult<f64> {
    match args.get(index - 1) {
        None | Some(LuaValue::Nil) => Err(argument_missing(index)),
        Some(value) => reflected_float(lua, value).ok_or_else(|| unable_to_cast(args.lua, value, "float")),
    }
}

/// The two operands of a type's + or -, whichever side the value that runs it is on: a client's Luau checks raise the
/// first that is not of the type, from the calling line (`invalid argument #1 (UDim expected, got number)`).
pub fn same_operands<T: Datatype + Copy + 'static>(
    lua: &Lua,
    lhs: &LuaValue,
    rhs: &LuaValue,
    type_name: &str,
) -> LuaResult<(T, T)> {
    let a = *userdata_of::<T>(Some(lhs)).ok_or_else(|| invalid_argument(lua, 1, None, type_name, lhs))?;
    let b = *userdata_of::<T>(Some(rhs)).ok_or_else(|| invalid_argument(lua, 2, None, type_name, rhs))?;
    Ok((a, b))
}

/// Argument `index` (1-based) of a constructor a client checks in Luau, naming it: none when not passed (the caller's
/// default), else a value of type `T` (nil passed is none of it).
pub fn optional_ctor_arg<T: Datatype + Copy + 'static>(
    args: &Args,
    index: usize,
    name: &str,
    type_name: &str,
) -> LuaResult<Option<T>> {
    match args.get(index - 1) {
        None => Ok(None),
        Some(value) => userdata_of::<T>(Some(value))
            .map(|v| Some(*v))
            .ok_or_else(|| invalid_argument(args.lua, index, Some(name), type_name, value)),
    }
}

/// A number argument of a constructor a client checks in Luau, naming it: `missing argument #<index> to '<name>' (number
/// expected)`, `invalid argument #<index> to '<name>' (number expected, got <type>)`.
pub fn ctor_number(lua: &Lua, args: &Args, index: usize, name: &str) -> LuaResult<f64> {
    match args.get(index - 1) {
        None => Err(missing_argument(index, Some(name), "number")),
        Some(value) => {
            luau_number(lua, value).ok_or_else(|| invalid_argument(args.lua, index, Some(name), "number", value))
        }
    }
}

/// `attempt to <verb> a <T> with an incompatible value type or nil`, without a position: what a client's `*`, `/` and
/// `//` of a Vector2 raise for an operand they take no number from.
pub fn incompatible(verb: &str, type_name: &str) -> LuaError {
    script_error(format!("attempt to {verb} a {type_name} with an incompatible value type or nil"), false)
}
