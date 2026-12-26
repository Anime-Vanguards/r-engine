//! What the crate `anim` has of `lua::instance`, which itself is in `lualib`

use mlua::prelude::*;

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
