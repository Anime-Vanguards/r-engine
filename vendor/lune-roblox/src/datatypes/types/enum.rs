use core::fmt;

use crate::bindings::*;
use rbx_reflection::EnumDescriptor;

use super::{super::*, EnumItem};

/**
    An implementation of the [Enum](https://create.roblox.com/docs/reference/engine/datatypes/Enum) Roblox datatype.

    This implements all documented properties, methods & constructors of the Enum class as of October 2025.
*/
#[derive(Debug, Clone)]
pub struct Enum {
    pub(crate) desc: &'static EnumDescriptor<'static>,
}

impl Enum {
    pub(crate) fn from_name(name: impl AsRef<str>) -> Option<Self> {
        let db = rbx_reflection_database::get().unwrap();
        db.enums.get(name.as_ref()).map(Enum::from)
    }
}

impl Members for Enum {
    const MEMBERS: &'static [Member] = &[
        // Methods
        Member::method(&["GetEnumItems"], |lua, args| {
            let this = &args.receiver::<Enum>()?;

            (this
                .desc
                .items
                .iter()
                .map(|(name, value)| EnumItem { parent: this.clone(), name: name.to_string(), value: *value })
                .collect::<Vec<_>>())
            .results(lua)
        }),
        Member::meta(&["__index"], |lua, args| {
            let this = &args.receiver::<Enum>()?;
            let name: String = args.read(lua, 2)?;
            finish(lua, {
                match EnumItem::from_enum_and_name(this, &name) {
                    Some(item) => Ok(item),
                    None => Err(LuaError::Message(format!(
                        "The enum item '{}' does not exist for enum '{}'",
                        name, this.desc.name
                    ))),
                }
            })
        }),
        // Metamethods
        Member::meta(&["__eq"], |lua, args| {
            userdata_impl_eq(lua, &args.receiver::<Enum>()?, args.read(lua, 2)?)?.results(lua)
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<Enum>()?, ())?.results(lua)
        }),
    ];
}

impl fmt::Display for Enum {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Enum.{}", self.desc.name)
    }
}

impl PartialEq for Enum {
    fn eq(&self, other: &Self) -> bool {
        self.desc.name == other.desc.name
    }
}

impl From<&'static EnumDescriptor<'static>> for Enum {
    fn from(value: &'static EnumDescriptor<'static>) -> Self {
        Self { desc: value }
    }
}
