#![allow(clippy::items_after_statements)]

use core::fmt;
use std::ops;

use crate::bindings::*;
use rbx_dom_weak::types::UDim2 as DomUDim2;

use crate::exports::TableBuilder;

use crate::exports::LuaExportsTable;

use super::{super::*, UDim};
use crate::datatypes::script_error::{reflected_arg, reflected_float_arg, same_operands};

/**
    An implementation of the [UDim2](https://create.roblox.com/docs/reference/engine/datatypes/UDim2) Roblox datatype.

    This implements all documented properties, methods & constructors of the `UDim2` class as of October 2025.
*/
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UDim2 {
    pub(crate) x: UDim,
    pub(crate) y: UDim,
}

impl LuaExportsTable for UDim2 {
    const EXPORT_NAME: &'static str = "UDim2";

    fn create_exports_table(lua: &Lua) -> LuaResult<LuaTable> {
        let udim2_from_offset: Call = |lua, args| {
            let x: Option<f64> = args.read(lua, 1)?;
            let y: Option<f64> = args.read(lua, 2)?;

            super::charge_host_nanos(lua, super::datatype_price::UDIM2_NEW);
            (UDim2 { x: UDim::new(0f32, x.map_or(0, |v| v as i32)), y: UDim::new(0f32, y.map_or(0, |v| v as i32)) })
                .results(lua)
        };

        let udim2_from_scale: Call = |lua, args| {
            let x: Option<f32> = args.read(lua, 1)?;
            let y: Option<f32> = args.read(lua, 2)?;

            super::charge_host_nanos(lua, super::datatype_price::UDIM2_NEW);
            (UDim2 { x: UDim::new(x.unwrap_or_default(), 0), y: UDim::new(y.unwrap_or_default(), 0) }).results(lua)
        };

        let udim2_new: Call = |lua, args| {
            finish(lua, {
                super::charge_host_nanos(lua, super::datatype_price::UDIM2_NEW);
                // Resolve the two overloads without constructing conversion
                // errors for the common four-number case.
                let dimension = |value: Option<&LuaValue>| match value {
                    None | Some(LuaValue::Nil) => Some(UDim::default()),
                    Some(LuaValue::UserData(ud)) => UDim::read(ud).ok(),
                    _ => None,
                };
                if let (Some(x), Some(y)) = (dimension(args.first()), dimension(args.get(1))) {
                    Ok(UDim2 { x, y })
                } else if let (Ok(sx), Ok(ox), Ok(sy), Ok(oy)) = (
                    args.read::<Option<f32>>(lua, 1),
                    args.read::<Option<f64>>(lua, 2),
                    args.read::<Option<f32>>(lua, 3),
                    args.read::<Option<f64>>(lua, 4),
                ) {
                    Ok(UDim2 {
                        x: UDim::new(sx.unwrap_or_default(), ox.map_or(0, |v| v as i32)),
                        y: UDim::new(sy.unwrap_or_default(), oy.map_or(0, |v| v as i32)),
                    })
                } else {
                    // FUTURE: Better error message here using given arg types
                    Err(LuaError::Message("Invalid arguments to constructor".to_string()))
                }
            })
        };

        TableBuilder::new(lua)?
            .with_function("fromOffset", udim2_from_offset)?
            .with_function("fromScale", udim2_from_scale)?
            .with_function("new", udim2_new)?
            .build_readonly()
    }
}

impl Members for UDim2 {
    const MEMBERS: &'static [Member] = &[
        // (each makes a new UDim: datatype_price::MEMBER_NEW)
        Member::get(&["X"], |lua, args| {
            let this = &args.receiver::<UDim2>()?;

            super::charge_host_nanos(lua, super::datatype_price::MEMBER_NEW);
            (this.x).results(lua)
        }),
        Member::get(&["Y"], |lua, args| {
            let this = &args.receiver::<UDim2>()?;

            super::charge_host_nanos(lua, super::datatype_price::MEMBER_NEW);
            (this.y).results(lua)
        }),
        Member::get(&["Width"], |lua, args| {
            let this = &args.receiver::<UDim2>()?;

            super::charge_host_nanos(lua, super::datatype_price::MEMBER_NEW);
            (this.x).results(lua)
        }),
        Member::get(&["Height"], |lua, args| {
            let this = &args.receiver::<UDim2>()?;

            super::charge_host_nanos(lua, super::datatype_price::MEMBER_NEW);
            (this.y).results(lua)
        }),
        // Methods
        // (and Roblox's deprecated lowercase name, measured in a client: r-engine's tools/parity/probes/camelcase.luau)
        // Each scale is a + (b - a) * t in floats, each offset the same rounded half away from zero (Studio 0.744,
        // tools/parity/probes/datatypes.luau)
        // (a playing client's reflection checks self, then the alpha, then the goal: "Argument 3 missing or nil", "Unable
        // to cast double to UDim2"; Studio 0.747, r-engine's tools/parity/probes/datatype_errors.luau)
        Member::method(&["Lerp", "lerp"], |lua, args| {
            let this = reflected_arg::<UDim2>(&args, 1, "UDim2")?;
            let alpha = reflected_float_arg(lua, &args, 3)? as f32;
            let goal = reflected_arg::<UDim2>(&args, 2, "UDim2")?;
            super::charge_host_nanos(lua, super::datatype_price::UDIM2_LERP);
            let lerp = super::float32::lerp;
            let offset =
                |a: i32, b: i32| lerp(a as f32, b as f32, alpha).round().clamp(i32::MIN as f32, i32::MAX as f32) as i32;
            (UDim2 {
                x: UDim {
                    scale: lerp(this.x.scale, goal.x.scale, alpha),
                    offset: offset(this.x.offset, goal.x.offset),
                },
                y: UDim {
                    scale: lerp(this.y.scale, goal.y.scale, alpha),
                    offset: offset(this.y.offset, goal.y.offset),
                },
            })
            .results(lua)
        }),
        // Metamethods
        Member::meta(&["__eq"], |lua, args| {
            let value: LuaValue = args.read(lua, 2)?;
            let this = &args.receiver::<UDim2>()?;
            finish(lua, {
                super::charge_host_nanos(lua, super::datatype_price::EQ);
                userdata_impl_eq(lua, this, value)
            })
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<UDim2>()?, ())?.results(lua)
        }),
        Member::meta(&["__unm"], |lua, args| {
            let this = &args.receiver::<UDim2>()?;
            finish(lua, {
                super::charge_host_nanos(lua, super::datatype_price::UDIM2_ARITHMETIC);
                userdata_impl_unm(lua, this, ())
            })
        }),
        // (two UDim2s, whichever side, as UDim's)
        Member::meta(&["__add"], |lua, args| {
            let lhs: LuaValue = args.read(lua, 1)?;
            let rhs: LuaValue = args.read(lua, 2)?;

            let (a, b) = same_operands::<UDim2>(lua, &lhs, &rhs, "UDim2")?;
            super::charge_host_nanos(lua, super::datatype_price::UDIM2_ARITHMETIC);
            (a + b).results(lua)
        }),
        Member::meta(&["__sub"], |lua, args| {
            let lhs: LuaValue = args.read(lua, 1)?;
            let rhs: LuaValue = args.read(lua, 2)?;

            let (a, b) = same_operands::<UDim2>(lua, &lhs, &rhs, "UDim2")?;
            super::charge_host_nanos(lua, super::datatype_price::UDIM2_ARITHMETIC);
            (a - b).results(lua)
        }),
    ];
}

impl fmt::Display for UDim2 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // "{0.333333343, 7}, {-2.5, -9}" (Studio 0.744)
        write!(f, "{{{}}}, {{{}}}", self.x, self.y)
    }
}

impl ops::Neg for UDim2 {
    type Output = Self;
    fn neg(self) -> Self::Output {
        UDim2 { x: -self.x, y: -self.y }
    }
}

impl ops::Add for UDim2 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        UDim2 { x: self.x + rhs.x, y: self.y + rhs.y }
    }
}

impl ops::Sub for UDim2 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        UDim2 { x: self.x - rhs.x, y: self.y - rhs.y }
    }
}

impl From<DomUDim2> for UDim2 {
    fn from(v: DomUDim2) -> Self {
        UDim2 { x: v.x.into(), y: v.y.into() }
    }
}

impl From<UDim2> for DomUDim2 {
    fn from(v: UDim2) -> Self {
        DomUDim2 { x: v.x.into(), y: v.y.into() }
    }
}
