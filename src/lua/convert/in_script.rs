//! The `lua::convert` operations compiled in `r-engine-engine`.

use super::dom_to_lua;
use crate::runtime::{Engine, lua::types::{LContent, LFont}, value::Value};
use lune_roblox::datatypes::types as lune;
use crate::luau::prelude::*;
use std::any::TypeId;
use super::super::enum_item_value;
use super::super::instance_value;

/// An engine value as scripts see it (instances and enum items keep their identity; Font values
/// are fresh copies).
pub fn to_lua(lua: &Lua, engine: &Engine, value: &Value) -> LuaResult<LuaValue> {
    Ok(match value {
        Value::Nil => LuaValue::Nil,
        Value::Bool(b) => LuaValue::Boolean(*b),
        Value::Number(n) => LuaValue::Number(*n),
        Value::String(s) => LuaValue::String(lua.create_string(s.as_bytes())?),
        Value::EnumItem(item) => enum_item_value(lua, engine, *item)?,
        Value::Instance(id) => {
            if engine.state.borrow().dom.get(*id).is_some() {
                instance_value(lua, engine, *id)?
            } else {
                LuaValue::Nil
            }
        }
        // (only an attribute holds one: a handle of none)
        Value::NoInstance => super::super::types::instance_handle(lua, engine, None)?,
        Value::UDim(v) => LuaValue::UserData(lune_roblox::Datatype::store(lune::UDim::from(*v), lua)?),
        Value::UDim2(v) => LuaValue::UserData(lune_roblox::Datatype::store(lune::UDim2::from(*v), lua)?),
        Value::Vector2(v) => LuaValue::UserData(lune_roblox::Datatype::store(lune::Vector2::from(*v), lua)?),
        // (the native vector type, as in Roblox: prelude.luau "Vector3")
        Value::Vector3(v) => LuaValue::Vector([v.x, v.y, v.z]),
        Value::Color3(v) => LuaValue::UserData(lune_roblox::Datatype::store(lune::Color3::from(*v), lua)?),
        Value::Rect(v) => LuaValue::UserData(lune_roblox::Datatype::store(lune::Rect::from(*v), lua)?),
        Value::NumberRange(v) => LuaValue::UserData(lune_roblox::Datatype::store(lune::NumberRange::from(*v), lua)?),
        Value::NumberSequence(v) => {
            LuaValue::UserData(lune_roblox::Datatype::store(lune::NumberSequence::from((**v).clone()), lua)?)
        }
        Value::ColorSequence(v) => {
            LuaValue::UserData(lune_roblox::Datatype::store(lune::ColorSequence::from((**v).clone()), lua)?)
        }
        Value::Font(font) => LuaValue::UserData(lua.create_userdata(crate::tags::FONT, LFont(std::cell::RefCell::new((**font).clone())))?),
        Value::Content(content) => LuaValue::UserData(lua.create_userdata(crate::tags::CONTENT, LContent::new(lua, (**content).clone()))?),
        // (a new TweenInfo at each read, as a Font is)
        Value::TweenInfo(info) => LuaValue::UserData(super::super::types::tween_info_value(lua, super::super::types::LTweenInfo::of_value(info))?),
        Value::Dom(variant) => dom_to_lua(lua, variant)?,
        Value::Lua(value) => {
            // (check TypeId once instead of failing borrow::<Copied>() with a LuaError on every Delivered userdata)
            if let LuaValue::UserData(userdata) = &**value
                && let Some(tid) = userdata.type_id()
            {
                if tid == TypeId::of::<super::super::bindable::Copied>()
                    && let Ok(copied) = userdata.view::<super::super::bindable::Copied>()
                {
                    return super::super::bindable::rebuild_in(lua, engine, &copied.0, false);
                }
                // (a loopback run's received table or buffer: each handler rebuilds its own, loopback/copier.rs)
                if tid == TypeId::of::<crate::runtime::loopback::wire::Delivered>()
                    && let Ok(delivered) = userdata.view::<crate::runtime::loopback::wire::Delivered>()
                {
                    return match &*delivered.0 {
                        crate::runtime::loopback::wire::Wire::Buffer(bytes) => lua.create_buffer(&bytes[..]).map(LuaValue::Buffer),
                        wire => crate::runtime::loopback::copier::rebuild_table(lua, engine, wire, &|id| Some(id)),
                    };
                }
            }
            (**value).clone()
        }
    })
}
