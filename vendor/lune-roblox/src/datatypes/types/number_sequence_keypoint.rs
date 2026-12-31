use core::fmt;

use crate::bindings::*;
use rbx_dom_weak::types::NumberSequenceKeypoint as DomNumberSequenceKeypoint;

use crate::exports::TableBuilder;

use crate::exports::LuaExportsTable;

use super::super::*;
use crate::datatypes::script_error::{ctor_number, luau_number};

/**
    An implementation of the [NumberSequenceKeypoint](https://create.roblox.com/docs/reference/engine/datatypes/NumberSequenceKeypoint) Roblox datatype.

    This implements all documented properties, methods & constructors of the `NumberSequenceKeypoint` class as of October 2025.
*/
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberSequenceKeypoint {
    pub(crate) time: f32,
    pub(crate) value: f32,
    pub(crate) envelope: f32,
}

impl LuaExportsTable for NumberSequenceKeypoint {
    const EXPORT_NAME: &'static str = "NumberSequenceKeypoint";

    fn create_exports_table(lua: &Lua) -> LuaResult<LuaTable> {
        // (time and value checked as a client's Luau checks them, naming the constructor; an envelope that is no number is
        // 0: Studio 0.747, r-engine's tools/parity/probes/datatype_errors.luau)
        let number_sequence_keypoint_new: Call = |lua, args| {
            finish(lua, {
                let time = ctor_number(lua, &args, 1, "new")? as f32;
                let value = ctor_number(lua, &args, 2, "new")? as f32;
                let envelope = args.get(2).and_then(|value| luau_number(lua, value)).map(|envelope| envelope as f32);
                super::charge_host_nanos(lua, super::datatype_price::KEYPOINT_NEW);
                // (a negative envelope is kept, though Roblox's documentation says it "must be a non-negative number":
                // -1 reads -1 in Studio 0.747, r-engine's datatype_edges.luau)
                let envelope = envelope.unwrap_or_default();
                Ok(NumberSequenceKeypoint { time, value, envelope })
            })
        };

        TableBuilder::new(lua)?.with_function("new", number_sequence_keypoint_new)?.build_readonly()
    }
}

impl Members for NumberSequenceKeypoint {
    const MEMBERS: &'static [Member] = &[
        Member::get(&["Time"], |lua, args| {
            let this = &args.receiver::<NumberSequenceKeypoint>()?;
            (this.time).results(lua)
        }),
        Member::get(&["Value"], |lua, args| {
            let this = &args.receiver::<NumberSequenceKeypoint>()?;
            (this.value).results(lua)
        }),
        Member::get(&["Envelope"], |lua, args| {
            let this = &args.receiver::<NumberSequenceKeypoint>()?;
            (this.envelope).results(lua)
        }),
        Member::meta(&["__eq"], |lua, args| {
            userdata_impl_eq(lua, &args.receiver::<NumberSequenceKeypoint>()?, args.read(lua, 2)?)?.results(lua)
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<NumberSequenceKeypoint>()?, ())?.results(lua)
        }),
    ];
}

impl fmt::Display for NumberSequenceKeypoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // "time value envelope " with 6 significant digits and a trailing space (Studio 0.744)
        let g = |value: f32| super::format_g(f64::from(value), 6);
        write!(f, "{} {} {} ", g(self.time), g(self.value), g(self.envelope))
    }
}

impl From<DomNumberSequenceKeypoint> for NumberSequenceKeypoint {
    fn from(v: DomNumberSequenceKeypoint) -> Self {
        Self { time: v.time, value: v.value, envelope: v.envelope }
    }
}

impl From<NumberSequenceKeypoint> for DomNumberSequenceKeypoint {
    fn from(v: NumberSequenceKeypoint) -> Self {
        Self { time: v.time, value: v.value, envelope: v.envelope }
    }
}
