#![allow(clippy::cargo_common_metadata)]

#[cfg(feature = "luau")]
use crate::bindings::*;

#[cfg(feature = "luau")]
use crate::exports::TableBuilder;

pub mod datatypes;
pub mod document;
pub mod instance;
pub mod reflection;

#[cfg(feature = "luau")]
pub(crate) mod exports;
pub(crate) mod shared;

#[cfg(feature = "luau")]
mod bindings;
#[cfg(feature = "luau")]
mod dispatch;
#[cfg(feature = "luau")]
pub use dispatch::{Datatype, install_datatypes, tags};
#[cfg(feature = "luau")]
use exports::LuaExportsTable;

#[cfg(feature = "luau")]
fn build_module(lua: &Lua) -> LuaResult<LuaTable> {
    use datatypes::types::*;
    use instance::Instance;
    let builder = TableBuilder::new(lua)?;
    macro_rules! constructors {
        ($($ty:ident),+) => {builder$(.with_value($ty::EXPORT_NAME, $ty::create_exports_table(lua)?)?)+};
    }
    constructors!(
        Axes,
        BrickColor,
        CFrame,
        Color3,
        ColorSequence,
        ColorSequenceKeypoint,
        Content,
        Faces,
        Font,
        NumberRange,
        NumberSequence,
        NumberSequenceKeypoint,
        PhysicalProperties,
        Ray,
        Rect,
        UDim,
        UDim2,
        UniqueId,
        Region3,
        Region3int16,
        Vector2,
        Vector2int16,
        Vector3,
        Vector3int16,
        Instance
    )
    .with_value("Enum", Enums)?
    .build_readonly()
}

#[cfg(feature = "luau")]
pub fn module(lua: &Lua) -> LuaResult<LuaTable> {
    dispatch::exports(lua, build_module)
}
