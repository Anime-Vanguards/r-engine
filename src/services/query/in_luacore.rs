//! What the crate `luacore` has of `services::query`, which itself is in `services`

use mlua::prelude::*;

/// Attribute and property comparisons for the engine and the Lune runner. Resolve userdata types
/// only when a value needs them. Each runtime has its own userdata.
#[doc(hidden)]
pub fn value_matches(actual: &LuaValue, name: &str, attribute: bool, expected: Option<&str>, kind: impl FnOnce() -> LuaResult<String>) -> LuaResult<bool> {
    let Some(expected) = expected else {
        // [$Attribute] tests presence, including a stored false.
        return Ok(!matches!(actual, LuaValue::Nil));
    };
    let number = || {
        // A numeric selector reads the whole value. Empty compares as zero, trailing space is an error.
        if expected.is_empty() {
            return Ok(0.0);
        }
        let source = if attribute { "attribute" } else { "property" };
        match crate::lua::convert::in_luacore::strtod(expected.as_bytes()) {
            Some((value, used)) if used == expected.len() => Ok(value),
            _ => Err(LuaError::runtime(format!("Cannot compare numerical {source} {name} to a value '{expected}'"))),
        }
    };
    match actual {
        LuaValue::Number(n) => Ok(*n == number()?),
        LuaValue::Integer(n) => Ok(*n as f64 == number()?),
        LuaValue::Boolean(b) => Ok(expected == if *b { "true" } else { "false" }),
        LuaValue::String(s) => Ok(s.as_bytes() == expected.as_bytes()),
        LuaValue::Nil if attribute => Ok(false),
        _ => {
            let kind = kind()?;
            let ty = match (kind.as_str(), attribute) {
                ("EnumItem", false) => {
                    let LuaValue::UserData(item) = actual else { return Ok(false) };
                    return Ok(item.get::<String>("Name")? == expected);
                }
                ("EnumItem", true) => "Enum",
                ("Instance", true) => "InstanceRef",
                ("Instance" | "nil", false) => "RefType",
                ("CFrame", _) => "CoordinateFrame",
                (other, _) => other,
            };
            let source = if attribute { "Attribute" } else { "Property" };
            Err(LuaError::runtime(format!("{source} {name} of type {ty} is not supported for comparison")))
        }
    }
}
