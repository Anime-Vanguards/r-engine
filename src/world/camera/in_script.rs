//! What the crate `script` has of `world::camera`, which itself is in `world`

use super::*;
use crate::lua::typeof_value;
use crate::lua::types::LEnumItem;
use mlua::prelude::*;
use r_engine_luacore::lua::in_luacore::{Flow, raise};
use crate::lua::instance_id;

/// What a value is called in a cast error, as a client names it: a number "double", a boolean "bool", a table "Array" (empty or
/// with an array part) or "Dictionary", an Instance "Instance", an EnumItem its enum ("Unable to cast KeyCode to float"), a CFrame
/// "CoordinateFrame", a function "Function", an RBXScriptSignal "EventInstance", an Enum, Enums, RotationCurveKey, thread or plain userdata "null",
/// a Rect "Rect2D", an RBXScriptConnection "Connection" (a Path's casts: tools/parity/probes/pathfinding_compute.luau), any other
/// value its typeof. Every "Unable to cast <value> to <type>" names its value with this one: a parameter's cast names it the same
/// whatever the type (tools/parity/expected/argument_checks.txt, Studio 0.751). Measured on a playing client and its server (Studio 0.748), the same in each of the Camera's casts
/// (to float, int, Vector3, CoordinateFrame, CameraPanMode and Array) and in BulkMoveTo's; EncodingService's casts to HashAlgorithm
/// name values the same way (0.747).
#[doc(hidden)]
pub fn cast_name(engine: &Engine, value: &LuaValue) -> String {
    match value {
        LuaValue::Number(_) | LuaValue::Integer(_) => "double".into(),
        LuaValue::Boolean(_) => "bool".into(),
        LuaValue::Table(table) => {
            let array = table.raw_len() > 0 || table.clone().pairs::<LuaValue, LuaValue>().next().is_none();
            (if array { "Array" } else { "Dictionary" }).into()
        }
        LuaValue::Function(_) => "Function".into(),
        LuaValue::Thread(_) => "null".into(),
        other if instance_id(other).is_some() => "Instance".into(),
        other => {
            if let LuaValue::UserData(ud) = other
                && let Ok(item) = ud.borrow::<LEnumItem>()
            {
                return engine.reflection.enum_item_type_name(item.0).to_string();
            }
            match typeof_value(engine, other).as_str() {
                "CFrame" => "CoordinateFrame".into(),
                "RBXScriptSignal" => "EventInstance".into(),
                "RBXScriptConnection" => "Connection".into(),
                "Rect" => "Rect2D".into(),
                "InstanceHandle" => "InstanceRef".into(),
                "Enum" | "Enums" | "RotationCurveKey" | "userdata" => "null".into(),
                name => name.into(),
            }
        }
    }
}

/// A method's float or double argument (`kind`) at `index`: a number, a boolean (true is 1), or text that starts with a number, as
/// C's strtod reads one; nil raises "Argument n missing or nil", anything else "Unable to cast <value> to <kind>". What an emulated
/// method's argument check takes (lua/arguments.rs) and passes on as the script gave it.
#[doc(hidden)]
pub fn number_param(engine: &Engine, value: &LuaValue, index: usize, kind: &str) -> Result<f64, Flow> {
    let number = match value {
        LuaValue::Nil => return raise(format!("Argument {index} missing or nil")),
        LuaValue::Number(number) => Some(*number),
        LuaValue::Integer(number) => Some(*number as f64),
        LuaValue::Boolean(on) => Some(f64::from(u8::from(*on))),
        LuaValue::String(text) => r_engine_luacore::lua::convert::in_luacore::leading_number(&text.as_bytes()),
        _ => None,
    };
    number.map_or_else(|| raise(format!("Unable to cast {} to {kind}", cast_name(engine, value))), Ok)
}
