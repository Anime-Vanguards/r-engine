//! What the crate `anim` has of `lua::convert`, which itself is in `engine`

use super::*;
use lune_roblox::datatypes::create as lune_create;
use lune_roblox::datatypes::types as lune;
use mlua::prelude::*;
use std::any::TypeId;
use super::super::enum_item_value;
use super::super::instance_value;

/// An engine value as scripts see it (instances and enum items keep their identity; Font values
/// are fresh copies, as CopyIfMutable returns).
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
        Value::UDim(v) => LuaValue::UserData(lune_create::udim(lua, lune::UDim::from(*v))?),
        Value::UDim2(v) => LuaValue::UserData(lune_create::udim2(lua, lune::UDim2::from(*v))?),
        Value::Vector2(v) => LuaValue::UserData(lune_create::vector2(lua, lune::Vector2::from(*v))?),
        // (the native vector type, as in Roblox: prelude.luau "Vector3")
        Value::Vector3(v) => LuaValue::Vector(mlua::Vector::new(v.x, v.y, v.z)),
        Value::Color3(v) => LuaValue::UserData(lune_create::color3(lua, lune::Color3::from(*v))?),
        Value::Rect(v) => LuaValue::UserData(lune_create::rect(lua, lune::Rect::from(*v))?),
        Value::NumberRange(v) => LuaValue::UserData(lune_create::number_range(lua, lune::NumberRange::from(*v))?),
        Value::NumberSequence(v) => {
            LuaValue::UserData(lune_create::number_sequence(lua, lune::NumberSequence::from((**v).clone()))?)
        }
        Value::ColorSequence(v) => {
            LuaValue::UserData(lune_create::color_sequence(lua, lune::ColorSequence::from((**v).clone()))?)
        }
        Value::Font(font) => LuaValue::UserData(lua.create_any_userdata(LFont(std::cell::RefCell::new((**font).clone())))?),
        Value::Content(content) => LuaValue::UserData(lua.create_any_userdata(LContent::new(lua, (**content).clone()))?),
        // (a new TweenInfo at each read, as a Font is)
        Value::TweenInfo(info) => LuaValue::UserData(super::super::types::tween_info_value(lua, super::super::types::LTweenInfo::of_value(info))?),
        Value::Dom(variant) => dom_to_lua(lua, variant)?,
        Value::Lua(value) => {
            // (check TypeId once instead of failing borrow::<Copied>() with a LuaError on every Delivered / FromVm userdata)
            if let LuaValue::UserData(userdata) = &**value
                && let Some(tid) = userdata.type_id()
            {
                if tid == TypeId::of::<super::super::bindable::Copied>()
                    && let Ok(copied) = userdata.borrow::<super::super::bindable::Copied>()
                {
                    return super::super::bindable::rebuild_in(lua, engine, &copied.0, false);
                }
                // (a function another VM may have sent: as the running thread's VM gets it, where no receiver says another,
                // lua/vms.rs received)
                if super::super::vms::split(engine) && tid == TypeId::of::<super::super::vms::FromVm>() {
                    return Ok(super::super::vms::received(lua, engine, &Value::Lua(value.clone()), &|| super::super::vms::running_vm_for(engine, lua))?.unwrap_or(LuaValue::Nil));
                }
                // (a loopback run's received table or buffer: each handler rebuilds its own, loopback/copier.rs)
                if tid == TypeId::of::<crate::loopback::wire::Delivered>()
                    && let Ok(delivered) = userdata.borrow::<crate::loopback::wire::Delivered>()
                {
                    return match &*delivered.0 {
                        crate::loopback::wire::Wire::Buffer(bytes) => lua.create_buffer(&bytes[..]).map(LuaValue::Buffer),
                        wire => crate::loopback::copier::rebuild_table(lua, engine, wire, &|id| Some(id)),
                    };
                }
            }
            (**value).clone()
        }
    })
}
