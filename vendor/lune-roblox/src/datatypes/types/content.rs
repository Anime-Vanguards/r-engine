use core::fmt;

use crate::bindings::*;
use rbx_dom_weak::types::{Content as DomContent, ContentType};

use crate::exports::TableBuilder;

use crate::{exports::LuaExportsTable, instance::Instance};

use super::{super::*, EnumItem};

/**
    An implementation of the [Content](https://create.roblox.com/docs/reference/engine/datatypes/Content) Roblox datatype.

    This implements all documented properties, methods & constructors of the Content type as of October 2025.
*/
#[derive(Debug, Clone, PartialEq)]
pub struct Content(ContentType);

impl LuaExportsTable for Content {
    const EXPORT_NAME: &'static str = "Content";

    fn create_exports_table(lua: &Lua) -> LuaResult<LuaTable> {
        let from_uri: Call = |lua, args| {
            let uri: String = args.read(lua, 1)?;
            (Self(ContentType::Uri(uri))).results(lua)
        };

        let from_object: Call = |lua, args| {
            let obj: Snapshot<Instance> = args.read(lua, 1)?;
            finish(lua, {
                let database = rbx_reflection_database::get().unwrap();
                let instance_descriptor = database
                    .classes
                    .get("Instance")
                    .expect("the reflection database should always have Instance in it");
                let param_descriptor = database
                    .classes
                    .get(obj.get_class_name())
                    .expect("you should not be able to construct an Instance that is not known to Lune");
                if database.has_superclass(param_descriptor, instance_descriptor) {
                    Err(LuaError::message(
                        "the provided object is a descendant class of 'Instance', expected one that was only an 'Object'",
                    ))
                } else {
                    Ok(Content(ContentType::Object(obj.dom_ref)))
                }
            })
        };

        TableBuilder::new(lua)?
            .with_value("none", Content(ContentType::None))?
            .with_function("fromUri", from_uri)?
            .with_function("fromObject", from_object)?
            .build_readonly()
    }
}

impl Members for Content {
    const MEMBERS: &'static [Member] = &[
        Member::get(&["SourceType"], |lua, args| {
            let this = &args.receiver::<Content>()?;
            finish(
                lua,
                (|| {
                    let variant_name = match &this.0 {
                        ContentType::None => "None",
                        ContentType::Uri(_) => "Uri",
                        ContentType::Object(_) => "Object",
                        other => {
                            return Err(LuaError::message(format!(
                                "cannot get SourceType: unknown ContentType variant '{other:?}'"
                            )));
                        }
                    };
                    Ok(EnumItem::from_enum_name_and_name("ContentSourceType", variant_name))
                })(),
            )
        }),
        Member::get(&["Uri"], |lua, args| {
            let this = &args.receiver::<Content>()?;
            if let ContentType::Uri(uri) = &this.0 { uri.as_str().results(lua) } else { LuaValue::Nil.results(lua) }
        }),
        Member::get(&["Object"], |lua, args| {
            let this = &args.receiver::<Content>()?;
            finish(lua, {
                if let ContentType::Object(referent) = &this.0 { Ok(Instance::new_opt(*referent)) } else { Ok(None) }
            })
        }),
        Member::meta(&["__eq"], |lua, args| {
            userdata_impl_eq(lua, &args.receiver::<Content>()?, args.read(lua, 2)?)?.results(lua)
        }),
        Member::meta(&["__tostring"], |lua, args| {
            userdata_impl_to_string(lua, &args.receiver::<Content>()?, ())?.results(lua)
        }),
    ];
}

impl fmt::Display for Content {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        // Regardless of the actual content of the Content, Roblox just emits
        // `Content` when casting it to a string. We do not do that.
        write!(f, "Content(")?;
        match &self.0 {
            ContentType::None => write!(f, "None")?,
            ContentType::Uri(uri) => write!(f, "Uri={uri}")?,
            ContentType::Object(_) => write!(f, "Object")?,
            other => write!(f, "UnknownType({other:?})")?,
        }
        write!(f, ")")
    }
}

impl From<DomContent> for Content {
    fn from(value: DomContent) -> Self {
        Self(value.value().clone())
    }
}

impl From<Content> for DomContent {
    fn from(value: Content) -> Self {
        match value.0 {
            ContentType::None => Self::none(),
            ContentType::Uri(uri) => Self::from_uri(uri),
            ContentType::Object(referent) => Self::from_referent(referent),
            other => unimplemented!("unknown variant of ContentType: {other:?}"),
        }
    }
}
