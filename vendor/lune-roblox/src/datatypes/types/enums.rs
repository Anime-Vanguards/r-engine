use core::fmt;

use crate::bindings::*;

use super::{super::*, Enum};

/**
    An implementation of the [Enums](https://create.roblox.com/docs/reference/engine/datatypes/Enums) Roblox datatype.

    This implements all documented properties, methods & constructors of the Enums class as of October 2025.
*/
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Enums;

impl Members for Enums {
    const MEMBERS: &'static [Member] = &[
        // Methods
        Member::method(&["GetEnums"], |lua, args| {
            args.receiver::<Enums>()?;

            let db = rbx_reflection_database::get().unwrap();
            (db.enums.values().map(Enum::from).collect::<Vec<_>>()).results(lua)
        }),
        Member::meta(&["__index"], |lua, args| {
            args.receiver::<Enums>()?;
            let name: String = args.read(lua, 2)?;
            finish(
                lua,
                match Enum::from_name(&name) {
                    Some(e) => Ok(e),
                    None => Err(LuaError::Message(format!("The enum '{name}' does not exist",))),
                },
            )
        }),
        // Metamethods
        Member::meta(&["__eq"], |lua, args| {
            userdata_impl_eq(lua, &args.receiver::<Enums>()?, args.read(lua, 2)?)?.results(lua)
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<Enums>()?, ())?.results(lua)
        }),
    ];
}

impl fmt::Display for Enums {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Enum")
    }
}
