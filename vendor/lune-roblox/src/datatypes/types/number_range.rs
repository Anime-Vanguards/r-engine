use core::fmt;

use crate::bindings::*;
use rbx_dom_weak::types::NumberRange as DomNumberRange;

use crate::exports::TableBuilder;

use crate::exports::LuaExportsTable;

use super::super::*;
use crate::datatypes::script_error::{ctor_number, luau_number};

/**
    An implementation of the [NumberRange](https://create.roblox.com/docs/reference/engine/datatypes/NumberRange) Roblox datatype.

    This implements all documented properties, methods & constructors of the `NumberRange` class as of October 2025.
*/
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberRange {
    pub(crate) min: f32,
    pub(crate) max: f32,
}

impl LuaExportsTable for NumberRange {
    const EXPORT_NAME: &'static str = "NumberRange";

    fn create_exports_table(lua: &Lua) -> LuaResult<LuaTable> {
        // Roblox's documentation: "The minimum must be less than or equal to maximum" (not measured
        // in Studio; the message is rbxmk's wording). Lune swapped the two instead.
        // (the minimum checked as a client's Luau checks it, naming the constructor; a maximum that is no number is none:
        // Studio 0.747, r-engine's tools/parity/probes/datatype_errors.luau)
        let number_range_new: Call = |lua, args| {
            finish(lua, {
                let min = ctor_number(lua, &args, 1, "new")? as f32;
                match args.get(1).and_then(|value| luau_number(lua, value)).map(|max| max as f32) {
                    Some(max) if min > max => Err(LuaError::Message("NumberRange: invalid range".to_string())),
                    Some(max) => Ok(NumberRange { min, max }),
                    None => Ok(NumberRange { min, max: min }),
                }
            })
        };

        TableBuilder::new(lua)?.with_function("new", number_range_new)?.build_readonly()
    }
}

impl Members for NumberRange {
    const MEMBERS: &'static [Member] = &[
        Member::get(&["Min"], |lua, args| {
            let this = &args.receiver::<NumberRange>()?;
            (this.min).results(lua)
        }),
        Member::get(&["Max"], |lua, args| {
            let this = &args.receiver::<NumberRange>()?;
            (this.max).results(lua)
        }),
        Member::meta(&["__eq"], |lua, args| {
            userdata_impl_eq(lua, &args.receiver::<NumberRange>()?, args.read(lua, 2)?)?.results(lua)
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<NumberRange>()?, ())?.results(lua)
        }),
    ];
}

impl fmt::Display for NumberRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // "min max " with 6 significant digits and a trailing space (Studio 0.744)
        write!(f, "{} {} ", super::format_g(f64::from(self.min), 6), super::format_g(f64::from(self.max), 6))
    }
}

impl From<DomNumberRange> for NumberRange {
    fn from(v: DomNumberRange) -> Self {
        Self { min: v.min, max: v.max }
    }
}

impl From<NumberRange> for DomNumberRange {
    fn from(v: NumberRange) -> Self {
        Self { min: v.min, max: v.max }
    }
}
