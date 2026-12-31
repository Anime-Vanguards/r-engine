use core::fmt;

use crate::bindings::*;
use glam::IVec3;
use rbx_dom_weak::types::Region3int16 as DomRegion3int16;

use crate::exports::TableBuilder;

use crate::exports::LuaExportsTable;

use super::{super::*, Vector3int16};
use crate::datatypes::script_error::optional_ctor_arg;

/**
    An implementation of the [Region3int16](https://create.roblox.com/docs/reference/engine/datatypes/Region3int16)
    Roblox datatype, backed by [`glam::IVec3`].

    This implements all documented properties, methods & constructors of the Region3int16 class as of October 2025.
*/
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region3int16 {
    pub(crate) min: IVec3,
    pub(crate) max: IVec3,
}

impl LuaExportsTable for Region3int16 {
    const EXPORT_NAME: &'static str = "Region3int16";

    fn create_exports_table(lua: &Lua) -> LuaResult<LuaTable> {
        // (two Vector3int16s checked as a client's Luau checks them, naming the constructor; one not passed is zero:
        // Studio 0.747, r-engine's tools/parity/probes/datatype_errors.luau)
        let region3int16_new: Call = |lua, args| {
            let min =
                optional_ctor_arg::<Vector3int16>(&args, 1, "new", "Vector3int16")?.map_or(Default::default(), |v| v.0);
            let max =
                optional_ctor_arg::<Vector3int16>(&args, 2, "new", "Vector3int16")?.map_or(Default::default(), |v| v.0);
            (Region3int16 { min, max }).results(lua)
        };

        TableBuilder::new(lua)?.with_function("new", region3int16_new)?.build_readonly()
    }
}

impl Members for Region3int16 {
    const MEMBERS: &'static [Member] = &[
        Member::get(&["Min"], |lua, args| {
            let this = &args.receiver::<Region3int16>()?;
            (Vector3int16(this.min)).results(lua)
        }),
        Member::get(&["Max"], |lua, args| {
            let this = &args.receiver::<Region3int16>()?;
            (Vector3int16(this.max)).results(lua)
        }),
        Member::meta(&["__eq"], |lua, args| {
            userdata_impl_eq(lua, &args.receiver::<Region3int16>()?, args.read(lua, 2)?)?.results(lua)
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<Region3int16>()?, ())?.results(lua)
        }),
    ];
}

impl fmt::Display for Region3int16 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // "min; max" ("-1, 2, 3; 4, 5, 6"; Studio 0.744)
        write!(f, "{}; {}", Vector3int16(self.min), Vector3int16(self.max))
    }
}

impl From<DomRegion3int16> for Region3int16 {
    fn from(v: DomRegion3int16) -> Self {
        Region3int16 { min: Vector3int16::from(v.min).0, max: Vector3int16::from(v.max).0 }
    }
}

impl From<Region3int16> for DomRegion3int16 {
    fn from(v: Region3int16) -> Self {
        DomRegion3int16 { min: Vector3int16(v.min).into(), max: Vector3int16(v.max).into() }
    }
}
