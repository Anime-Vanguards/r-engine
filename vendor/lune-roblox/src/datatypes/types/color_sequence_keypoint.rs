use core::fmt;

use crate::bindings::*;
use rbx_dom_weak::types::ColorSequenceKeypoint as DomColorSequenceKeypoint;

use crate::exports::TableBuilder;

use crate::exports::LuaExportsTable;

use super::{super::*, Color3};
use crate::datatypes::script_error::{ctor_number, script_error, userdata_of};

/**
    An implementation of the [ColorSequenceKeypoint](https://create.roblox.com/docs/reference/engine/datatypes/ColorSequenceKeypoint) Roblox datatype.

    This implements all documented properties, methods & constructors of the `ColorSequenceKeypoint` class as of October 2025.
*/
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorSequenceKeypoint {
    pub(crate) time: f32,
    pub(crate) color: Color3,
}

impl LuaExportsTable for ColorSequenceKeypoint {
    const EXPORT_NAME: &'static str = "ColorSequenceKeypoint";

    fn create_exports_table(lua: &Lua) -> LuaResult<LuaTable> {
        // (the time checked as a client's Luau checks it, naming the constructor; a color that is no Color3 is the client's
        // own message, without a position: Studio 0.747, r-engine's tools/parity/probes/datatype_errors.luau)
        let color_sequence_keypoint_new: Call = |lua, args| {
            finish(lua, {
                let time = ctor_number(lua, &args, 1, "new")? as f32;
                let color = userdata_of::<Color3>(args.get(1)).ok_or_else(|| {
                    script_error("could not parse arg #2 to ColorSequenceKeypoint.new(), Color3 expected.", false)
                })?;
                super::charge_host_nanos(lua, super::datatype_price::KEYPOINT_NEW);
                Ok(ColorSequenceKeypoint { time, color: *color })
            })
        };

        TableBuilder::new(lua)?.with_function("new", color_sequence_keypoint_new)?.build_readonly()
    }
}

impl Members for ColorSequenceKeypoint {
    const MEMBERS: &'static [Member] = &[
        Member::get(&["Time"], |lua, args| {
            let this = &args.receiver::<ColorSequenceKeypoint>()?;
            (this.time).results(lua)
        }),
        // (a new Color3: datatype_price::MEMBER_NEW)
        Member::get(&["Value"], |lua, args| {
            let this = &args.receiver::<ColorSequenceKeypoint>()?;

            super::charge_host_nanos(lua, super::datatype_price::MEMBER_NEW);
            (this.color).results(lua)
        }),
        Member::meta(&["__eq"], |lua, args| {
            userdata_impl_eq(lua, &args.receiver::<ColorSequenceKeypoint>()?, args.read(lua, 2)?)?.results(lua)
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<ColorSequenceKeypoint>()?, ())?.results(lua)
        }),
    ];
}

impl fmt::Display for ColorSequenceKeypoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // "time r g b 0 " with 6 significant digits, an envelope of 0 and a trailing space (Studio 0.744)
        let g = |value: f32| super::format_g(f64::from(value), 6);
        write!(f, "{} {} {} {} 0 ", g(self.time), g(self.color.r), g(self.color.g), g(self.color.b))
    }
}

impl From<DomColorSequenceKeypoint> for ColorSequenceKeypoint {
    fn from(v: DomColorSequenceKeypoint) -> Self {
        Self { time: v.time, color: v.color.into() }
    }
}

impl From<ColorSequenceKeypoint> for DomColorSequenceKeypoint {
    fn from(v: ColorSequenceKeypoint) -> Self {
        Self { time: v.time, color: v.color.into() }
    }
}
