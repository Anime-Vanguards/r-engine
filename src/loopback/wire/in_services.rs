//! The `loopback::wire` operations compiled in `r-engine-engine`.

use super::*;
use crate::dispatch::value::Value;
use lune_roblox::datatypes::types as lune;
use mlua::prelude::*;
use rbx_dom_weak::types as dom;
use rbx_dom_weak::types::Variant;
use std::rc::Rc;

/// A stored property value as it reaches the other VM: a datatype a script made (kept by the engine as its VM's userdata: a
/// part's CustomPhysicalProperties, say) as an engine value, a CFrame's rotation as the network carries it ([`carried`]); a
/// table, function or other VM value as None
#[inline]
pub fn portable(value: &Value) -> Option<Value> {
    held(value).map(|value| carried(value, false))
}

/// Property `name` of an instance of `class` as the other side's copy stores it: [`portable`], then a CFrame stored as that
/// side stores one a script writes (lua/instance.rs stored_cframe: a client orthonormalizes an Attachment's received CFrame,
/// as measured: tools/parity/probes/loopback/cframe_wire.luau)
#[inline]
pub fn portable_property(reflection: &crate::dispatch::reflection::Reflection, class: crate::dispatch::reflection::ClassId, name: crate::dispatch::NameId, value: &Value) -> Option<Value> {
    let value = portable(value)?;
    if let Value::Dom(variant) = &value
        && let Variant::CFrame(cframe) = &**variant
        && let Some(stored) = crate::dispatch::lua::instance::stored_cframe(reflection, class, name, cframe)
    {
        return Some(Value::Dom(Rc::new(Variant::CFrame(stored))));
    }
    Some(value)
}

/// An attribute's value as it reaches the other VM: as [`portable`], but a CFrame keeps its rotation unless its columns are
/// three different axes (project::received::attribute_replicated)
#[inline]
pub fn portable_attribute(value: &Value) -> Option<Value> {
    held(value).map(|value| carried(value, true))
}

/// A CFrame as the network carries it (project::received::replicated_cframe); any other value as it is
#[inline]
fn carried(value: Value, attribute: bool) -> Value {
    if let Value::Dom(variant) = &value
        && let Variant::CFrame(cframe) = &**variant
    {
        return Value::Dom(Rc::new(Variant::CFrame(crate::dispatch::project::received::replicated_cframe(cframe, attribute))));
    }
    value
}

/// A stored value the other VM can hold (a VM's own datatype userdata as an engine value)
#[inline]
fn held(value: &Value) -> Option<Value> {
    match value {
        Value::Lua(lua_value) => match &**lua_value {
            LuaValue::UserData(userdata) => match capture_userdata(userdata) {
                Wire::Value(value) => Some(value),
                _ => None,
            },
            LuaValue::Vector(vector) => Some(Value::Vector3(dom::Vector3::new(vector.x(), vector.y(), vector.z()))),
            _ => None,
        },
        other => Some(other.clone()),
    }
}

#[doc(hidden)]
pub fn capture_userdata(userdata: &LuaAnyUserData) -> Wire {
    use crate::dispatch::lua::types::{LDateTime, LRandom, LTweenInfo};
    if let Some(id) = crate::dispatch::lua::raw::instance_of_ud(userdata) {
        return Wire::Instance(id);
    }
    if let Some(target) = crate::dispatch::lua::types::instance_handle_of(&LuaValue::UserData(userdata.clone())) {
        return Wire::Handle(target);
    }
    if let Ok(random) = userdata.borrow::<LRandom>() {
        return Wire::Random(random.0.get());
    }
    if let Ok(info) = userdata.borrow::<LTweenInfo>() {
        return Wire::TweenInfo { time: info.time(), style: info.easing_style, direction: info.easing_direction, repeats: info.repeats(), reverses: info.reverses, delay: info.delay() };
    }
    if let Ok(time) = userdata.borrow::<LDateTime>() {
        return Wire::DateTime(time.0);
    }
    if let Ok(user) = userdata.borrow::<crate::dispatch::lua::users::LUser>() {
        return Wire::User(*user);
    }
    if let Ok(keypoint) = userdata.borrow::<lune::ColorSequenceKeypoint>() {
        return Wire::ColorKeypoint(*keypoint);
    }
    if let Ok(keypoint) = userdata.borrow::<lune::NumberSequenceKeypoint>() {
        return Wire::NumberKeypoint(*keypoint);
    }
    let dom = |variant: Variant| Wire::Value(Value::Dom(Rc::new(variant)));
    // (a Ray's floats as the script made them, and a Region3's corners from its centre and size: lune's conversion rounds
    // each fraction to 1/65536, for files; a client gets the floats, -0 too: loopback/remote_datatypes.luau,
    // replicated_values.luau)
    if let Ok(v) = userdata.borrow::<lune::Ray>() {
        return dom(Variant::Ray(v.exact()));
    }
    if let Ok(v) = userdata.borrow::<lune::PhysicalProperties>() {
        return dom(Variant::PhysicalProperties(dom::PhysicalProperties::Custom(dom::CustomPhysicalProperties::from(*v))));
    }
    if let Ok(v) = userdata.borrow::<lune::Faces>() {
        return dom(Variant::Faces(dom::Faces::from(*v)));
    }
    if let Ok(v) = userdata.borrow::<lune::Axes>() {
        return dom(Variant::Axes(dom::Axes::from(*v)));
    }
    if let Ok(v) = userdata.borrow::<lune::Region3>() {
        return dom(Variant::Region3(v.sent()));
    }
    if let Ok(v) = userdata.borrow::<lune::Region3int16>() {
        return dom(Variant::Region3int16(dom::Region3int16::from(*v)));
    }
    if let Ok(v) = userdata.borrow::<lune::Vector2int16>() {
        return dom(Variant::Vector2int16(dom::Vector2int16::from(*v)));
    }
    if let Ok(v) = userdata.borrow::<lune::Vector3int16>() {
        return dom(Variant::Vector3int16(dom::Vector3int16::from(*v)));
    }
    match crate::dispatch::lua::convert::from_lua(&LuaValue::UserData(userdata.clone())) {
        // (EnumItems, Font, Content and the datatypes the engine stores: VM-independent values; a CFrame as it crosses)
        Value::Lua(_) | Value::Instance(_) => Wire::Nil,
        value => Wire::Value(carried(value, false)),
    }
}
