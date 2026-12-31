use std::{collections::HashMap, fmt};

#[cfg(feature = "luau")]
use crate::bindings::*;

use rbx_reflection::EnumDescriptor;

#[cfg(feature = "luau")]
use crate::datatypes::{userdata_impl_eq, userdata_impl_to_string};

type DbEnum = &'static EnumDescriptor<'static>;

/**
    A wrapper for [`rbx_reflection::EnumDescriptor`] that
    also provides access to the class descriptor from lua.
*/
#[derive(Debug, Clone, Copy)]
pub struct DatabaseEnum(DbEnum);

impl DatabaseEnum {
    pub(crate) fn new(inner: DbEnum) -> Self {
        Self(inner)
    }

    /**
        Get the name of this enum.
    */
    #[must_use]
    pub fn get_name(&self) -> String {
        self.0.name.to_string()
    }

    /**
        Get all known members of this enum.

        Note that this is a direct map of name -> enum values,
        and does not actually use the `EnumItem` datatype itself.
    */
    #[must_use]
    pub fn get_items(&self) -> HashMap<String, u32> {
        self.0.items.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }
}

#[cfg(feature = "luau")]
impl Members for DatabaseEnum {
    const MEMBERS: &'static [Member] = &[
        Member::get(&["Name"], |lua, args| {
            let this = &args.receiver::<DatabaseEnum>()?;
            (this.get_name()).results(lua)
        }),
        Member::get(&["Items"], |lua, args| {
            let this = &args.receiver::<DatabaseEnum>()?;
            (this.get_items()).results(lua)
        }),
        Member::meta(&["__eq"], |lua, args| {
            userdata_impl_eq(lua, &args.receiver::<DatabaseEnum>()?, args.read(lua, 2)?)?.results(lua)
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<DatabaseEnum>()?, ())?.results(lua)
        }),
    ];
}

impl PartialEq for DatabaseEnum {
    fn eq(&self, other: &Self) -> bool {
        self.0.name == other.0.name
    }
}

impl fmt::Display for DatabaseEnum {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ReflectionDatabaseEnum({})", self.0.name)
    }
}
