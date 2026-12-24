//! What the crate `anim` has of `lua::instance`, which itself is in `lualib`

use super::*;
use mlua::prelude::*;
use std::rc::Rc;

/// A property read. Each read of a datatype value other than a Vector3 (a Color3, CFrame, UDim2, Vector2, UDim, Rect,
/// NumberRange, NumberSequence, ColorSequence, PhysicalProperties, Ray, ...) is a userdata of its own: not rawequal to another
/// read's nor to the value written, so a table keyed by one read does not find the next (measured in a playing client and a
/// server, Studio 0.747: tools/parity/probes/value_read_identity.luau). A Vector3 is a value.
#[doc(hidden)]
pub fn read_property(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, name: NameId) -> Result<LuaValue, Flow> {
    crate::world::joints::unread::property_read(engine, id, name);
    let value = engine.state.borrow().dom.raw_get(id, name).cloned();
    let Some(value) = value else { return Ok(LuaValue::Nil) };
    if let Value::Lua(held) = &value
        && let Some(copy) = copied_datatype(lua, held)?
    {
        return Ok(copy);
    }
    Ok(convert::to_lua(lua, engine, &value)?)
}

/// A copy of a datatype userdata a script wrote and a property keeps as it was given (a PhysicalProperties, a Ray, Faces, Axes,
/// a Region3, the int16 vectors: kept as the script's userdata, since rbx-dom's conversion would round a Ray's vectors), so each
/// read hands out a new value as a client's does; None for any other value.
pub fn copied_datatype(lua: &Lua, value: &LuaValue) -> LuaResult<Option<LuaValue>> {
    use lune_roblox::datatypes::{create, types as lune};
    let LuaValue::UserData(ud) = value else { return Ok(None) };
    macro_rules! copied {
        ($(($kind:ty, $ctor:ident)),*) => {$(
            if let Ok(held) = ud.borrow::<$kind>() {
                let copy = *held;
                drop(held);
                return Ok(Some(LuaValue::UserData(create::$ctor(lua, copy)?)));
            }
        )*};
    }
    copied!(
        (lune::PhysicalProperties, physical_properties),
        (lune::Ray, ray),
        (lune::Faces, faces),
        (lune::Axes, axes),
        (lune::Region3, region3),
        (lune::Region3int16, region3int16),
        (lune::Vector2int16, vector2int16),
        (lune::Vector3int16, vector3int16)
    );
    Ok(None)
}
