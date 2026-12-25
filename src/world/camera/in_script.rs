//! What the crate `script` has of `world::camera`, which itself is in `world`

use super::*;
use crate::lua::typeof_value;
use crate::lua::types::LEnumItem;
use mlua::prelude::*;
use crate::lua::instance_id;

/// What a value is called in a cast error, as a client names it: a number "double", a boolean "bool", a table "Array" (empty or
/// with an array part) or "Dictionary", an Instance "Instance", an EnumItem its enum ("Unable to cast KeyCode to float"), a CFrame
/// "CoordinateFrame", a function "Function", an RBXScriptSignal "EventInstance", an Enum, Enums, RotationCurveKey, thread or plain userdata "null",
/// a Rect "Rect2D", an RBXScriptConnection "Connection" (a Path's casts: tools/parity/probes/pathfinding_compute.luau), any other
/// value its typeof. Measured on a playing client and its server (Studio 0.748), the same in each of the Camera's casts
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
                "Enum" | "Enums" | "RotationCurveKey" | "userdata" => "null".into(),
                name => name.into(),
            }
        }
    }
}
