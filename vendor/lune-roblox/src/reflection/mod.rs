use std::fmt;

#[cfg(feature = "luau")]
use crate::bindings::*;

use rbx_reflection::ReflectionDatabase;

mod class;
mod enums;
mod property;
mod utils;

pub use class::DatabaseClass;
pub use enums::DatabaseEnum;
pub use property::DatabaseProperty;

#[cfg(feature = "luau")]
use super::datatypes::{userdata_impl_eq, userdata_impl_to_string};

type Db = &'static ReflectionDatabase<'static>;

/**
    A wrapper for [`rbx_reflection::ReflectionDatabase`] that
    also provides access to the reflection database from lua.
*/
#[derive(Debug, Clone, Copy)]
pub struct Database(Db);

impl Database {
    /**
        Creates a new database struct, referencing the bundled reflection database.
    */
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /**
        Get the version string of the database.

        This will follow the format `x.y.z.w`, which most
        commonly looks something like `0.567.0.123456789`.
    */
    #[must_use]
    pub fn get_version(&self) -> String {
        let [x, y, z, w] = self.0.version;
        format!("{x}.{y}.{z}.{w}")
    }

    /**
        Retrieves a list of all currently known enum names.
    */
    #[must_use]
    pub fn get_enum_names(&self) -> Vec<String> {
        self.0.enums.keys().map(ToString::to_string).collect()
    }

    /**
        Retrieves a list of all currently known class names.
    */
    #[must_use]
    pub fn get_class_names(&self) -> Vec<String> {
        self.0.classes.keys().map(ToString::to_string).collect()
    }

    /**
        Gets an enum with the exact given name, if one exists.
    */
    pub fn get_enum(&self, name: impl AsRef<str>) -> Option<DatabaseEnum> {
        let e = self.0.enums.get(name.as_ref())?;
        Some(DatabaseEnum::new(e))
    }

    /**
        Gets a class with the exact given name, if one exists.
    */
    pub fn get_class(&self, name: impl AsRef<str>) -> Option<DatabaseClass> {
        let c = self.0.classes.get(name.as_ref())?;
        Some(DatabaseClass::new(c))
    }

    /**
        Finds an enum with the given name.

        This will use case-insensitive matching and ignore leading and trailing whitespace.
    */
    pub fn find_enum(&self, name: impl AsRef<str>) -> Option<DatabaseEnum> {
        let name = name.as_ref().trim().to_lowercase();
        let (ename, _) = self.0.enums.iter().find(|(ename, _)| ename.trim().to_lowercase() == name)?;
        self.get_enum(ename)
    }

    /**
        Finds a class with the given name.

        This will use case-insensitive matching and ignore leading and trailing whitespace.
    */
    pub fn find_class(&self, name: impl AsRef<str>) -> Option<DatabaseClass> {
        let name = name.as_ref().trim().to_lowercase();
        let (cname, _) = self.0.classes.iter().find(|(cname, _)| cname.trim().to_lowercase() == name)?;
        self.get_class(cname)
    }
}

#[cfg(feature = "luau")]
impl Members for Database {
    const MEMBERS: &'static [Member] = &[
        Member::get(&["Version"], |lua, args| {
            let this = &args.receiver::<Database>()?;
            (this.get_version()).results(lua)
        }),
        Member::meta(&["__eq"], |lua, args| {
            userdata_impl_eq(lua, &args.receiver::<Database>()?, args.read(lua, 2)?)?.results(lua)
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<Database>()?, ())?.results(lua)
        }),
        Member::method(&["GetEnumNames"], |lua, args| {
            let this = &args.receiver::<Database>()?;
            (this.get_enum_names()).results(lua)
        }),
        Member::method(&["GetClassNames"], |lua, args| {
            let this = &args.receiver::<Database>()?;
            (this.get_class_names()).results(lua)
        }),
        Member::method(&["GetEnum"], |lua, args| {
            let name: String = args.read(lua, 2)?;
            let this = &args.receiver::<Database>()?;
            (this.get_enum(name)).results(lua)
        }),
        Member::method(&["GetClass"], |lua, args| {
            let name: String = args.read(lua, 2)?;
            let this = &args.receiver::<Database>()?;
            (this.get_class(name)).results(lua)
        }),
        Member::method(&["FindEnum"], |lua, args| {
            let name: String = args.read(lua, 2)?;
            let this = &args.receiver::<Database>()?;
            (this.find_enum(name)).results(lua)
        }),
        Member::method(&["FindClass"], |lua, args| {
            let name: String = args.read(lua, 2)?;
            let this = &args.receiver::<Database>()?;

            (this.find_class(name)).results(lua)
        }),
    ];
}

impl Default for Database {
    fn default() -> Self {
        Self(rbx_reflection_database::get().unwrap())
    }
}

impl PartialEq for Database {
    fn eq(&self, _other: &Self) -> bool {
        true // All database userdatas refer to the same underlying rbx-dom database
    }
}

impl fmt::Display for Database {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ReflectionDatabase")
    }
}
