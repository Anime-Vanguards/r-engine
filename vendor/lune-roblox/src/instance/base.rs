#![allow(clippy::items_after_statements)]

use crate::bindings::*;

use rbx_dom_weak::{
    Instance as DomInstance,
    types::{Variant as DomValue, VariantType as DomType},
};

use crate::{
    datatypes::{
        attributes::{ensure_valid_attribute_name, ensure_valid_attribute_value},
        conversion::{DomValueToLua, LuaToDomValue},
        types::EnumItem,
        userdata_impl_eq, userdata_impl_to_string,
    },
    shared::instance::{class_is_a, find_property_info},
};

use super::{Instance, data_model, registry::InstanceRegistry};

fn check_class(this: &Instance, class: &str, name: &str) -> LuaResult<()> {
    if class_is_a(this.get_class_name(), class).unwrap_or(false) {
        Ok(())
    } else {
        Err(LuaError::message(format!("{name} is not a valid member of {class}")))
    }
}

impl Members for Instance {
    const MEMBERS: &'static [Member] = &[
        Member::meta(&["__tostring"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            finish(lua, {
                ensure_not_destroyed(this)?;
                userdata_impl_to_string(lua, this, ())
            })
        }),
        Member::meta(&["__eq"], |lua, args| {
            userdata_impl_eq(lua, &args.receiver::<Instance>()?, args.read(lua, 2)?)?.results(lua)
        }),
        Member::meta(&["__index"], |lua, args| {
            instance_property_get(lua, &args.receiver::<Instance>()?, args.read(lua, 2)?)?.results(lua)
        }),
        Member::meta(&["__newindex"], |lua, args| {
            instance_property_set(lua, &mut args.receiver::<Instance>()?, (args.read(lua, 2)?, args.read(lua, 3)?))?
                .results(lua)
        }),
        Member::method(&["Clone"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            finish(lua, {
                ensure_not_destroyed(this)?;
                this.clone_instance().into_cached_lua(lua)
            })
        }),
        Member::method(&["Destroy"], |lua, args| {
            let this = &mut args.receiver::<Instance>()?;

            this.destroy();
            ().results(lua)
        }),
        Member::method(&["ClearAllChildren"], |lua, args| {
            let this = &mut args.receiver::<Instance>()?;

            this.clear_all_children();
            ().results(lua)
        }),
        Member::method(&["GetChildren"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            finish(lua, {
                ensure_not_destroyed(this)?;
                Instance::vec_into_cached_lua(this.get_children(), lua)
            })
        }),
        Member::method(&["GetDescendants"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            finish(lua, {
                ensure_not_destroyed(this)?;
                Instance::vec_into_cached_lua(this.get_descendants(), lua)
            })
        }),
        Member::method(&["QueryDescendants"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            let selector: String = args.read(lua, 2)?;
            finish(
                lua,
                (|| {
                    ensure_not_destroyed(this)?;
                    if let Some(override_fn) = InstanceRegistry::find_method(lua, this, "QueryDescendants") {
                        return Ok(override_fn
                            .call(&[this.into_cached_lua(lua)?, selector.into_value(lua)?])?
                            .first()
                            .cloned()
                            .unwrap_or(LuaValue::Nil));
                    }
                    let query = InstanceRegistry::host_query().ok_or_else(|| {
                        LuaError::Message("QueryDescendants has no host that reads its selectors".to_string())
                    })?;
                    Ok(LuaValue::Table(Instance::vec_into_cached_lua(query(lua, this, &selector)?, lua)?))
                })(),
            )
        }),
        Member::method(&["GetFullName"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            finish(lua, {
                ensure_not_destroyed(this)?;
                this.get_full_name().into_value(lua)
            })
        }),
        Member::method(&["GetDebugId"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            this.dom_ref.to_string().results(lua)
        }),
        Member::method(&["FindFirstAncestor"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            let name: String = args.read(lua, 2)?;
            finish(lua, {
                ensure_not_destroyed(this)?;
                Instance::opt_into_cached_lua(this.find_ancestor(|child| child.name == name), lua)
            })
        }),
        Member::method(&["FindFirstAncestorOfClass"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            let class_name: String = args.read(lua, 2)?;
            finish(lua, {
                ensure_not_destroyed(this)?;
                Instance::opt_into_cached_lua(this.find_ancestor(|child| child.class == class_name), lua)
            })
        }),
        Member::method(&["FindFirstAncestorWhichIsA"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            let class_name: String = args.read(lua, 2)?;
            finish(lua, {
                ensure_not_destroyed(this)?;
                Instance::opt_into_cached_lua(
                    this.find_ancestor(|child| class_is_a(child.class, &class_name).unwrap_or(false)),
                    lua,
                )
            })
        }),
        Member::method(&["FindFirstChild"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            let name: String = args.read(lua, 2)?;
            let recursive: Option<bool> = args.read(lua, 3)?;
            finish(lua, {
                ensure_not_destroyed(this)?;
                let predicate = |child: &DomInstance| child.name == name;
                let found = if matches!(recursive, Some(true)) {
                    this.find_descendant(predicate)
                } else {
                    this.find_child(predicate)
                };
                Instance::opt_into_cached_lua(found, lua)
            })
        }),
        Member::method(&["FindFirstChildOfClass"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            let class_name: String = args.read(lua, 2)?;
            let recursive: Option<bool> = args.read(lua, 3)?;
            finish(lua, {
                ensure_not_destroyed(this)?;
                let predicate = |child: &DomInstance| child.class == class_name;
                let found = if matches!(recursive, Some(true)) {
                    this.find_descendant(predicate)
                } else {
                    this.find_child(predicate)
                };
                Instance::opt_into_cached_lua(found, lua)
            })
        }),
        Member::method(&["FindFirstChildWhichIsA"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            let class_name: String = args.read(lua, 2)?;
            let recursive: Option<bool> = args.read(lua, 3)?;
            finish(lua, {
                ensure_not_destroyed(this)?;
                let predicate = |child: &DomInstance| class_is_a(child.class, &class_name).unwrap_or(false);
                let found = if matches!(recursive, Some(true)) {
                    this.find_descendant(predicate)
                } else {
                    this.find_child(predicate)
                };
                Instance::opt_into_cached_lua(found, lua)
            })
        }),
        Member::method(&["IsA"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            let class_name: String = args.read(lua, 2)?;

            (class_is_a(this.class_name, class_name).unwrap_or(false)).results(lua)
        }),
        Member::method(&["IsAncestorOf"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            let instance: Snapshot<Instance> = args.read(lua, 2)?;

            ensure_not_destroyed(this)?;
            (instance.find_ancestor(|ancestor| ancestor.referent() == this.dom_ref).is_some()).results(lua)
        }),
        Member::method(&["IsDescendantOf"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            let instance: Snapshot<Instance> = args.read(lua, 2)?;

            ensure_not_destroyed(this)?;
            (this.find_ancestor(|ancestor| ancestor.referent() == instance.dom_ref).is_some()).results(lua)
        }),
        Member::method(&["GetAttribute"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            let name: String = args.read(lua, 2)?;
            finish(lua, {
                ensure_not_destroyed(this)?;
                match this.get_attribute(name) {
                    Some(attribute) => Ok(LuaValue::dom_value_to_lua(lua, &attribute)?),
                    None => Ok(LuaValue::Nil),
                }
            })
        }),
        Member::method(&["GetAttributes"], |lua, args| {
            let this = &args.receiver::<Instance>()?;

            ensure_not_destroyed(this)?;
            let attributes = this.get_attributes();
            let tab = lua.create_table_with_capacity(0, attributes.len())?;
            for (key, value) in attributes {
                tab.set_field(&key, LuaValue::dom_value_to_lua(lua, &value)?)?;
            }
            (tab).results(lua)
        }),
        Member::method(&["SetAttribute"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            let attribute_name: String = args.read(lua, 2)?;
            let lua_value: LuaValue = args.read(lua, 3)?;
            finish(lua, {
                ensure_not_destroyed(this)?;
                ensure_valid_attribute_name(&attribute_name)?;
                if matches!(lua_value, LuaValue::Nil) {
                    this.remove_attribute(attribute_name);
                    Ok(())
                } else {
                    match lua_value.lua_to_dom_value(lua, None) {
                        Ok(dom_value) => {
                            ensure_valid_attribute_value(&dom_value)?;
                            this.set_attribute(attribute_name, dom_value);
                            Ok(())
                        }
                        Err(e) => Err(e.into()),
                    }
                }
            })
        }),
        Member::method(&["GetTags"], |lua, args| {
            let this = &args.receiver::<Instance>()?;

            ensure_not_destroyed(this)?;
            (this.get_tags()).results(lua)
        }),
        Member::method(&["HasTag"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            let tag: String = args.read(lua, 2)?;

            ensure_not_destroyed(this)?;
            (this.has_tag(tag)).results(lua)
        }),
        Member::method(&["AddTag"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            let tag: String = args.read(lua, 2)?;

            ensure_not_destroyed(this)?;
            this.add_tag(tag);
            ().results(lua)
        }),
        Member::method(&["RemoveTag"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            let tag: String = args.read(lua, 2)?;

            ensure_not_destroyed(this)?;
            this.remove_tag(tag);
            ().results(lua)
        }),
        Member::get(&["Workspace"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            check_class(this, super::data_model::CLASS_NAME, args.name)?;
            super::data_model::data_model_get_workspace(lua, this)?.results(lua)
        }),
        Member::get(&["Terrain"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            check_class(this, super::workspace::CLASS_NAME, args.name)?;
            super::workspace::workspace_get_terrain(lua, this)?.results(lua)
        }),
        Member::get(&["CurrentCamera"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            check_class(this, super::workspace::CLASS_NAME, args.name)?;
            super::workspace::workspace_get_camera(lua, this)?.results(lua)
        }),
        Member::method(&["GetService"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            check_class(this, super::data_model::CLASS_NAME, args.name)?;
            super::data_model::data_model_get_service(lua, this, args.read(lua, 2)?)?.results(lua)
        }),
        Member::method(&["FindService"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            check_class(this, super::data_model::CLASS_NAME, args.name)?;
            super::data_model::data_model_find_service(lua, this, args.read(lua, 2)?)?.results(lua)
        }),
        Member::method(&["GetMaterialColor"], |lua, args| {
            let this = &args.receiver::<Instance>()?;
            check_class(this, super::terrain::CLASS_NAME, args.name)?;
            super::terrain::terrain_get_material_color(lua, this, args.read(lua, 2)?)?.results(lua)
        }),
        Member::method(&["SetMaterialColor"], |lua, args| {
            let this = &mut args.receiver::<Instance>()?;
            check_class(this, super::terrain::CLASS_NAME, args.name)?;
            super::terrain::terrain_set_material_color(lua, this, (args.read(lua, 2)?, args.read(lua, 3)?))?
                .results(lua)
        }),
    ];
}

fn ensure_not_destroyed(inst: &Instance) -> LuaResult<()> {
    if inst.is_destroyed() { Err(LuaError::Message("Instance has been destroyed".to_string())) } else { Ok(()) }
}

/*
    Gets a property value for an instance.

    Getting a value does the following:

    1. Check if it is a special property like "ClassName", "Name" or "Parent"
    2. Check if a property exists for the wanted name
        2a. Get an existing instance property OR
        2b. Get a property from a known default value
    3. Get a current child of the instance
    4. No valid property or instance found, throw error
*/
fn instance_property_get(lua: &Lua, this: &Instance, prop_name: String) -> LuaResult<LuaValue> {
    match prop_name.as_str() {
        "ClassName" => return this.get_class_name().into_value(lua),
        "Parent" => {
            return Instance::opt_into_cached_lua(this.get_parent(), lua);
        }
        _ => {}
    }

    ensure_not_destroyed(this)?;

    if prop_name.as_str() == "Name" {
        return this.get_name().into_value(lua);
    }

    if let Some(info) = find_property_info(this.class_name, &prop_name) {
        if let Some(prop) = this.get_property(&prop_name) {
            if let DomValue::Enum(enum_value) = prop {
                let enum_name = info.enum_name.ok_or_else(|| {
                    LuaError::Message(format!("Failed to get property '{prop_name}' - encountered unknown enum",))
                })?;
                EnumItem::from_enum_name_and_value(&enum_name, enum_value.to_u32())
                    .ok_or_else(|| {
                        LuaError::Message(format!(
                            "Failed to get property '{}' - Enum.{} does not contain numeric value {}",
                            prop_name,
                            enum_name,
                            enum_value.to_u32()
                        ))
                    })?
                    .into_value(lua)
            } else {
                Ok(LuaValue::dom_value_to_lua(lua, &prop)?)
            }
        } else if let (Some(enum_name), Some(enum_value)) = (info.enum_name, info.enum_default) {
            EnumItem::from_enum_name_and_value(&enum_name, enum_value)
                .ok_or_else(|| {
                    LuaError::Message(format!(
                        "Failed to get property '{prop_name}' - Enum.{enum_name} does not contain numeric value {enum_value}",
                    ))
                })?
                .into_value(lua)
        } else if let Some(prop_default) = info.value_default {
            Ok(LuaValue::dom_value_to_lua(lua, prop_default)?)
        } else if info.value_type.is_some() {
            if info.value_type == Some(DomType::Ref) {
                Ok(LuaValue::Nil)
            } else {
                Err(LuaError::Message(format!("Failed to get property '{prop_name}' - missing default value",)))
            }
        } else {
            Err(LuaError::Message(format!("Failed to get property '{prop_name}' - malformed property info",)))
        }
    } else if let Some(inst) = this.find_child(|inst| inst.name == prop_name) {
        inst.into_cached_lua(lua)
    } else if let Some(getter) = InstanceRegistry::find_property_getter(lua, this, &prop_name) {
        Ok(getter.call(&[this.into_cached_lua(lua)?])?.first().cloned().unwrap_or(LuaValue::Nil))
    } else if let Some(method) = InstanceRegistry::find_method(lua, this, &prop_name) {
        Ok(LuaValue::Function(method))
    } else {
        Err(LuaError::Message(format!("{prop_name} is not a valid member of {this}",)))
    }
}

/*
    Sets a property value for an instance.

    Setting a value does the following:

    1. Check if it is a special property like "ClassName", "Name" or "Parent"
    2. Check if a property exists for the wanted name
        2a. Set a strict enum from a given EnumItem OR
        2b. Set a normal property from a given value
*/
fn instance_property_set(lua: &Lua, this: &mut Instance, (prop_name, prop_value): (String, LuaValue)) -> LuaResult<()> {
    ensure_not_destroyed(this)?;

    match prop_name.as_str() {
        "ClassName" => {
            return Err(LuaError::Message("Failed to set ClassName - property is read-only".to_string()));
        }
        "Name" => {
            let name = String::from_lua(prop_value, lua)?;
            this.set_name(name);
            return Ok(());
        }
        "Parent" => {
            if this.get_class_name() == data_model::CLASS_NAME {
                return Err(LuaError::Message("Failed to set Parent - DataModel can not be reparented".to_string()));
            }
            type Parent = Option<Snapshot<Instance>>;
            let parent = Parent::from_lua(prop_value, lua)?;
            this.set_parent(parent.map(|p| *p));
            return Ok(());
        }
        _ => {}
    }

    if let Some(info) = find_property_info(this.class_name, &prop_name) {
        if let Some(enum_name) = info.enum_name {
            match Snapshot::<EnumItem>::from_lua(prop_value, lua) {
                Ok(given_enum) if given_enum.parent.desc.name == enum_name => {
                    this.set_property(prop_name, DomValue::EnumItem((*given_enum).clone().into()));
                    Ok(())
                }
                Ok(given_enum) => Err(LuaError::Message(format!(
                    "Failed to set property '{}' - expected Enum.{}, got Enum.{}",
                    prop_name, enum_name, given_enum.parent.desc.name
                ))),
                Err(e) => Err(e),
            }
        } else if let Some(dom_type) = info.value_type {
            match prop_value.lua_to_dom_value(lua, Some(dom_type)) {
                Ok(dom_value) => {
                    this.set_property(prop_name, dom_value);
                    Ok(())
                }
                Err(e) => Err(e.into()),
            }
        } else {
            Err(LuaError::Message(format!("Failed to set property '{prop_name}' - malformed property info",)))
        }
    } else if let Some(setter) = InstanceRegistry::find_property_setter(lua, this, &prop_name) {
        setter.call(&[this.into_cached_lua(lua)?, prop_value]).map(|_| ())
    } else {
        Err(LuaError::Message(format!("{prop_name} is not a valid member of {this}",)))
    }
}
