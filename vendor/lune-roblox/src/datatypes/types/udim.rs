use core::fmt;
use std::ops;

use crate::bindings::*;
use rbx_dom_weak::types::UDim as DomUDim;

use crate::exports::TableBuilder;

use crate::exports::LuaExportsTable;

use super::super::*;
use crate::datatypes::script_error::same_operands;

/**
    An implementation of the [UDim](https://create.roblox.com/docs/reference/engine/datatypes/UDim) Roblox datatype.

    This implements all documented properties, methods & constructors of the `UDim` class as of October 2025.
*/
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UDim {
    pub(crate) scale: f32,
    pub(crate) offset: i32,
}

impl UDim {
    pub(super) fn new(scale: f32, offset: i32) -> Self {
        Self { scale, offset }
    }
}

impl LuaExportsTable for UDim {
    const EXPORT_NAME: &'static str = "UDim";

    fn create_exports_table(lua: &Lua) -> LuaResult<LuaTable> {
        let udim_new: Call = |lua, args| {
            let scale: Option<f32> = args.read(lua, 1)?;
            let offset: Option<f64> = args.read(lua, 2)?;

            super::charge_host_nanos(lua, super::datatype_price::UDIM_NEW);
            (UDim { scale: scale.unwrap_or_default(), offset: offset.map_or(0, |v| v as i32) }).results(lua)
        };

        TableBuilder::new(lua)?.with_function("new", udim_new)?.build_readonly()
    }
}

impl Members for UDim {
    const MEMBERS: &'static [Member] = &[
        Member::get(&["Scale"], |lua, args| {
            let this = &args.receiver::<UDim>()?;
            (this.scale).results(lua)
        }),
        Member::get(&["Offset"], |lua, args| {
            let this = &args.receiver::<UDim>()?;
            (this.offset).results(lua)
        }),
        Member::meta(&["__eq"], |lua, args| {
            let value: LuaValue = args.read(lua, 2)?;
            let this = &args.receiver::<UDim>()?;
            finish(lua, {
                super::charge_host_nanos(lua, super::datatype_price::EQ);
                userdata_impl_eq(lua, this, value)
            })
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<UDim>()?, ())?.results(lua)
        }),
        Member::meta(&["__unm"], |lua, args| {
            let this = &args.receiver::<UDim>()?;
            finish(lua, {
                super::charge_host_nanos(lua, super::datatype_price::ARITHMETIC);
                userdata_impl_unm(lua, this, ())
            })
        }),
        // (two UDims, whichever side: a client raises "invalid argument #2 (UDim expected, got number)" from the calling
        // line, Studio 0.747, r-engine's tools/parity/probes/datatype_errors.luau)
        Member::meta(&["__add"], |lua, args| {
            let lhs: LuaValue = args.read(lua, 1)?;
            let rhs: LuaValue = args.read(lua, 2)?;

            let (a, b) = same_operands::<UDim>(lua, &lhs, &rhs, "UDim")?;
            super::charge_host_nanos(lua, super::datatype_price::ARITHMETIC);
            (a + b).results(lua)
        }),
        Member::meta(&["__sub"], |lua, args| {
            let lhs: LuaValue = args.read(lua, 1)?;
            let rhs: LuaValue = args.read(lua, 2)?;

            let (a, b) = same_operands::<UDim>(lua, &lhs, &rhs, "UDim")?;
            super::charge_host_nanos(lua, super::datatype_price::ARITHMETIC);
            (a - b).results(lua)
        }),
    ];
}

impl Default for UDim {
    fn default() -> Self {
        Self { scale: 0f32, offset: 0 }
    }
}

impl fmt::Display for UDim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Roblox prints the scale with 9 significant digits ("0.333333343, 7"; Studio 0.744)
        write!(f, "{}, {}", super::format_g(f64::from(self.scale), 9), self.offset)
    }
}

impl ops::Neg for UDim {
    type Output = Self;
    fn neg(self) -> Self::Output {
        UDim { scale: -self.scale, offset: -self.offset }
    }
}

impl ops::Add for UDim {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        UDim { scale: self.scale + rhs.scale, offset: self.offset + rhs.offset }
    }
}

impl ops::Sub for UDim {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        UDim { scale: self.scale - rhs.scale, offset: self.offset - rhs.offset }
    }
}

impl From<DomUDim> for UDim {
    fn from(v: DomUDim) -> Self {
        UDim { scale: v.scale, offset: v.offset }
    }
}

impl From<UDim> for DomUDim {
    fn from(v: UDim) -> Self {
        DomUDim { scale: v.scale, offset: v.offset }
    }
}
