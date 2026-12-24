//! What the crate `physics` has of `world`, which itself is in `world`

use super::*;
use glam::Affine3A;
use glam::Vec3;
use mlua::prelude::*;
use rbx_dom_weak::types::Variant;

/// A Vector3 argument or value (the native vector, or a Lune Vector3).
pub fn vector_arg(value: &LuaValue) -> Option<Vec3> {
    match convert::from_lua(value) {
        Value::Vector3(v) => Some(Vec3::new(v.x, v.y, v.z)),
        _ => None,
    }
}

/// A CFrame argument.
pub fn cframe_arg(value: &LuaValue) -> Option<Affine3A> {
    cframe_of(&convert::from_lua(value))
}

/// A CFrame value as a transform (None for anything else).
pub fn cframe_of(value: &Value) -> Option<Affine3A> {
    match value {
        Value::Dom(variant) => match &**variant {
            Variant::CFrame(cframe) => Some(frame::to_affine(cframe)),
            _ => None,
        },
        _ => None,
    }
}

/// An argument a method takes as a list of Instances (an ignore list, BulkMoveTo's part list), as a client checks it: any table
/// (a dictionary too: its array part is the list), else "Argument <n> missing or nil" when the call has no such argument and
/// "Expected table argument, got <type>" for one it has, the type as Luau's `type()` names it: nil, userdata (an Instance, an
/// EnumItem, a CFrame), vector (a Vector3), number, string, boolean, function, thread or buffer (measured, Studio 0.748).
#[doc(hidden)]
pub fn objects_arg(args: &Args, index: usize) -> Result<LuaTable, Flow> {
    if args.len() <= index {
        return raise(format!("Argument {index} missing or nil"));
    }
    match args.get(index) {
        LuaValue::Table(table) => Ok(table.clone()),
        other => {
            let kind = match other {
                LuaValue::Number(_) | LuaValue::Integer(_) => "number",
                LuaValue::UserData(_) | LuaValue::LightUserData(_) => "userdata",
                other => other.type_name(),
            };
            raise(format!("Expected table argument, got {kind}"))
        }
    }
}

/// The Workspace's Terrain, made when it is missing (services/starting.rs)
pub fn terrain(engine: &Engine, workspace: InstanceId) -> Option<InstanceId> {
    crate::services::starting::terrain(engine, workspace)
}
