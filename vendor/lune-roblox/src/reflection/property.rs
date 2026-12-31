use std::fmt;

#[cfg(feature = "luau")]
use crate::bindings::*;

use rbx_reflection::{ClassDescriptor, PropertyDescriptor};

#[cfg(feature = "luau")]
use crate::datatypes::{userdata_impl_eq, userdata_impl_to_string};

use super::utils::*;

type DbClass = &'static ClassDescriptor<'static>;
type DbProp = &'static PropertyDescriptor<'static>;

/**
    A wrapper for [`rbx_reflection::PropertyDescriptor`] that
    also provides access to the property descriptor from lua.
*/
#[derive(Debug, Clone, Copy)]
pub struct DatabaseProperty(DbClass, DbProp);

impl DatabaseProperty {
    pub(crate) fn new(inner: DbClass, inner_prop: DbProp) -> Self {
        Self(inner, inner_prop)
    }

    /**
        Get the name of this property.
    */
    #[must_use]
    pub fn get_name(&self) -> String {
        self.1.name.to_string()
    }

    /**
        Get the datatype name of the property.

        For normal datatypes this will be a string such as `string`, `Color3`, ...

        For enums this will be a string formatted as `Enum.EnumName`.
    */
    #[must_use]
    pub fn get_datatype_name(&self) -> String {
        data_type_to_str(self.1.data_type.clone())
    }

    /**
        Get the scriptability of this property, meaning if it can be written / read at runtime.

        All properties are writable and readable in Lune even if scriptability is not.
    */
    #[must_use]
    pub fn get_scriptability_str(&self) -> &'static str {
        scriptability_to_str(self.1.scriptability)
    }

    /**
        Get all known tags describing the property.

        These include information such as if the property can be replicated to players
        at runtime, if the property should be hidden in Roblox Studio, and more.
    */
    pub fn get_tags_str(&self) -> Vec<&'static str> {
        self.1.tags.iter().copied().map(property_tag_to_str).collect::<Vec<_>>()
    }
}

#[cfg(feature = "luau")]
impl Members for DatabaseProperty {
    const MEMBERS: &'static [Member] = &[
        Member::get(&["Name"], |lua, args| {
            let this = &args.receiver::<DatabaseProperty>()?;
            (this.get_name()).results(lua)
        }),
        Member::get(&["Datatype"], |lua, args| {
            let this = &args.receiver::<DatabaseProperty>()?;
            (this.get_datatype_name()).results(lua)
        }),
        Member::get(&["Scriptability"], |lua, args| {
            let this = &args.receiver::<DatabaseProperty>()?;
            (this.get_scriptability_str()).results(lua)
        }),
        Member::get(&["Tags"], |lua, args| {
            let this = &args.receiver::<DatabaseProperty>()?;
            (this.get_tags_str()).results(lua)
        }),
        Member::meta(&["__eq"], |lua, args| {
            userdata_impl_eq(lua, &args.receiver::<DatabaseProperty>()?, args.read(lua, 2)?)?.results(lua)
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<DatabaseProperty>()?, ())?.results(lua)
        }),
    ];
}

impl PartialEq for DatabaseProperty {
    fn eq(&self, other: &Self) -> bool {
        self.0.name == other.0.name && self.1.name == other.1.name
    }
}

impl fmt::Display for DatabaseProperty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ReflectionDatabaseProperty({} > {})", self.0.name, self.1.name)
    }
}
