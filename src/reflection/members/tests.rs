#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use super::*;
use crate::reflection::{BEHAVIOR_ONLY_NAMES, K};

/// The members `class` has only through the engine's behaviours, by the lists ([`BEHAVIOR_METHODS`],
/// [`BEHAVIOR_PROPERTIES`]): (kind, name), for the class and its subclasses.
fn behaviour_only(reflection: &Reflection, class: &ClassInfo) -> Vec<(MemberKind, NameId)> {
    let methods = BEHAVIOR_METHODS.iter().flat_map(|(owner, names)| names.iter().map(move |name| (*owner, MemberKind::Method, *name)));
    let properties = BEHAVIOR_PROPERTIES.iter().map(|&(owner, name, ..)| (owner, MemberKind::Property, name));
    methods
        .chain(properties)
        .filter(|&(owner, ..)| reflection.is_a(class.id, owner))
        .map(|(_, kind, name)| (kind, reflection.name_id(name).unwrap()))
        .filter(|&(kind, name)| if kind == MemberKind::Method { !class.methods.contains(&name) } else { !class.properties.contains_key(&name) })
        .collect()
}

fn names(parameters: &[ParameterInfo]) -> Vec<(&str, &str, Option<String>)> {
    parameters.iter().map(|parameter| (&*parameter.name, &*parameter.type_info.script, parameter.default_text())).collect()
}

#[test]
fn a_property_reads_its_category_permits_and_deprecation() {
    let reflection = Reflection::shared().unwrap();
    let part = reflection.class_id("Part").unwrap();
    let name = |name: &str| reflection.name_id(name).unwrap();
    let anchored = reflection.class_property(part, name("Anchored")).unwrap();
    assert_eq!((anchored.category(), anchored.deprecation_message(), anchored.is_deprecated()), (Some("Part"), None, false));
    assert_eq!(anchored.origin, MemberOrigin::Dump);
    assert_eq!(reflection.class(anchored.owner).name.as_ref(), "BasePart");
    assert!(anchored.permits.allows("Read") && anchored.permits.allows("Write"));
    assert_eq!(anchored.permits.get("Read"), Some(""));
    assert_eq!(reflection.class_property(part, K::Position as NameId).unwrap().category(), Some("Transform"));
    // a deprecated property: its message, and its category still
    let brick_color = reflection.class_property(part, name("brickColor")).unwrap();
    assert_eq!(brick_color.deprecation_message(), Some("Use `BrickColor` instead."));
    assert_eq!(brick_color.category(), Some("Appearance"));
    assert!(brick_color.is_deprecated());
    // the class an Instance property names, and a read-only one's permits
    let model = reflection.class_id("Model").unwrap();
    assert_eq!(reflection.class_property(model, name("PrimaryPart")).unwrap().instance_type.as_deref(), Some("BasePart"));
    let absolute = reflection.class_property(reflection.class_id("Frame").unwrap(), K::AbsoluteSize as NameId).unwrap();
    assert!(absolute.permits.allows("Read") && !absolute.permits.allows("Write") && absolute.read_only);
    // every property of the dump has a category; the others have none
    for property in &reflection.properties {
        assert_eq!(property.category().is_some(), property.origin == MemberOrigin::Dump, "{}", reflection.name(property.name));
    }
    let deprecated = reflection.properties.iter().filter(|property| property.is_deprecated()).count();
    assert_eq!(deprecated, 135);
    // rbx-dom's classes and the engine's own properties say where they come from
    let player = reflection.class_id("Player").unwrap();
    assert_eq!(reflection.class_property(player, K::UserId as NameId).unwrap().origin, MemberOrigin::RbxDom);
    let workspace = reflection.class_id("Workspace").unwrap();
    let streaming = reflection.class_property(workspace, name("StreamingMinRadius")).unwrap();
    assert_eq!((streaming.origin, streaming.category()), (MemberOrigin::Engine, None));
    // classes have display data and permits too
    let glue = reflection.class_by_name("Glue").unwrap();
    assert_eq!((glue.category(), glue.deprecation_message()), (Some("General"), Some("Use `WeldConstraint` instead.")));
    assert_eq!(glue.permits.get("New"), Some("Physics"));
    assert!(reflection.class_by_name("Workspace").unwrap().permits.allows("GetService"));
}

#[test]
fn a_method_reads_its_parameters_returns_and_security() {
    let reflection = Reflection::shared().unwrap();
    let part = reflection.class_id("Part").unwrap();
    let instance = reflection.class_id("Instance").unwrap();
    let find = reflection.class_method(part, K::FindFirstChild as NameId).unwrap();
    assert_eq!(find.owner, instance);
    assert_eq!(names(&find.parameters), [("name", "string", None), ("recursive", "boolean", Some("false".into()))]);
    assert_eq!(find.parameters[1].type_info.engine.as_ref(), "bool");
    let returns = find.returns.as_ref().unwrap();
    assert_eq!((&*returns.script, returns.instance_type.as_deref()), ("Instance", Some("Instance")));
    assert!(find.permits.allows("Call") && find.callable_in_parallel());
    assert_eq!(find.permits.capabilities("Call").count(), 0);
    assert_eq!(reflection.parameter_default(&find.parameters[1]).and_then(|value| value.as_bool()), Some(false));
    // a method a sandboxed script needs a capability for, and that does not run in parallel
    let players = reflection.class_id("Players").unwrap();
    let user_id = reflection.class_method(players, reflection.name_id("GetUserIdFromNameAsync").unwrap()).unwrap();
    assert_eq!(user_id.permits.get("Call"), Some("Players"));
    assert_eq!(user_id.permits.capabilities("Call").collect::<Vec<_>>(), ["Players"]);
    assert!(!user_id.callable_in_parallel());
    let returns = user_id.returns.as_ref().unwrap();
    assert_eq!((&*returns.script, &*returns.engine), ("number", "int64"));
    assert_eq!(names(&user_id.parameters), [("userName", "string", None)]);
    // a deprecated method, a nil-able result, an encoded default
    let children = reflection.class_method(part, K::children as NameId).unwrap();
    assert_eq!(children.deprecation_message(), Some("Use `GetChildren` instead."));
    let raycast = reflection.class_method(reflection.class_id("Workspace").unwrap(), reflection.name_id("Raycast").unwrap()).unwrap();
    assert_eq!(raycast.returns.as_ref().unwrap().script.as_ref(), "RaycastResult?");
    assert_eq!(raycast.parameters[2].default.as_ref().and_then(|value| value.get("$t")).and_then(|kind| kind.as_str()), Some("RaycastParams"));
    let outfits = reflection.class_method(reflection.class_id("AvatarEditorService").unwrap(), reflection.name_id("GetOutfitsAsync").unwrap()).unwrap();
    assert!(outfits.parameters.iter().any(|parameter| parameter.default_text().as_deref() == Some("Enum.OutfitType.All")));
    // a method the engine adds (the dump does not list UserGameSettings) has no signature
    let settings = reflection.class_id("UserGameSettings").unwrap();
    let in_studio = reflection.class_method(settings, reflection.name_id("InStudioMode").unwrap()).unwrap();
    assert_eq!((in_studio.origin, in_studio.returns.is_none(), in_studio.parameters.len()), (MemberOrigin::Engine, true, 0));
    // a method's parameters' types name classes
    let deprecated = reflection.all_classes().map(|class| reflection.own_methods(class.id).iter().filter(|method| method.is_deprecated()).count()).sum::<usize>();
    assert_eq!(deprecated, 226);
}

#[test]
fn an_event_reads_its_parameters_and_permits() {
    let reflection = Reflection::shared().unwrap();
    let part = reflection.class_id("Part").unwrap();
    let touched = reflection.class_event(part, reflection.name_id("Touched").unwrap()).unwrap();
    assert_eq!(reflection.class(touched.owner).name.as_ref(), "BasePart");
    assert_eq!(names(&touched.parameters), [("otherPart", "Instance", None)]);
    assert_eq!(touched.parameters[0].type_info.instance_type.as_deref(), Some("BasePart"));
    assert_eq!(touched.permits.get("Listen"), Some(""));
    let players = reflection.class_id("Players").unwrap();
    let added = reflection.class_event(players, reflection.name_id("PlayerAdded").unwrap()).unwrap();
    assert_eq!(added.parameters[0].type_info.instance_type.as_deref(), Some("Player"));
    assert_eq!(added.permits.get("Listen"), Some("Players"));
    let child_added = reflection.class_event(part, reflection.name_id("childAdded").unwrap()).unwrap();
    assert_eq!(child_added.deprecation_message(), Some("Use `ChildAdded` instead."));
    // a value object's Changed passes its value: its own event, not Object's
    let bool_value = reflection.class_id("BoolValue").unwrap();
    let changed = reflection.class_event(bool_value, K::Changed as NameId).unwrap();
    assert_eq!((reflection.class(changed.owner).name.as_ref(), names(&changed.parameters)), ("BoolValue", vec![("value", "boolean", None)]));
    let changed = reflection.class_event(part, K::Changed as NameId).unwrap();
    assert_eq!((reflection.class(changed.owner).name.as_ref(), &*changed.parameters[0].name), ("Object", "property"));
    // the engine's own events (Player's) and callbacks have no signature
    let player = reflection.class_id("Player").unwrap();
    assert_eq!(reflection.class_event(player, reflection.name_id("CharacterAdded").unwrap()).unwrap().origin, MemberOrigin::Engine);
    let invoke = reflection.class_callback(reflection.class_id("BindableFunction").unwrap(), K::OnInvoke as NameId).unwrap();
    assert_eq!((invoke.origin, invoke.returns.is_none()), (MemberOrigin::Engine, true));
}

#[test]
fn members_are_found_through_superclasses_in_a_stable_order() {
    let reflection = Reflection::shared().unwrap();
    let part = reflection.class_id("Part").unwrap();
    // a member by class and name, inherited ones included, and of each kind
    let find = reflection.member_by_name("Part", "FindFirstChild").unwrap();
    assert_eq!((find.kind(), reflection.class(find.owner()).name.as_ref()), (MemberKind::Method, "Instance"));
    assert_eq!(reflection.member_by_name("Part", "Anchored").unwrap().kind(), MemberKind::Property);
    assert_eq!(reflection.member_by_name("Part", "Touched").unwrap().kind(), MemberKind::Event);
    assert_eq!(reflection.member_by_name("BindableFunction", "OnInvoke").unwrap().kind(), MemberKind::Callback);
    assert!(reflection.member_by_name("Part", "Nope").is_none() && reflection.member_by_name("Part", "PlayerAdded").is_none());
    // the order: class by class from the root, each class's own members in the dump's order
    let chain = reflection.class_chain(part);
    assert_eq!(chain.iter().map(|&id| &*reflection.class(id).name).collect::<Vec<_>>(), ["Object", "Instance", "PVInstance", "BasePart", "FormFactorPart", "Part"]);
    let listed: Vec<ReflectedMember> = reflection.members(part).collect();
    let depth = |member: &ReflectedMember| chain.iter().position(|&id| id == member.owner()).unwrap();
    assert!(listed.windows(2).all(|pair| depth(&pair[0]) <= depth(&pair[1])));
    let instance = reflection.class_id("Instance").unwrap();
    let own: Vec<ReflectedMember> = reflection.own_members(instance).collect();
    let inherited: Vec<ReflectedMember> = listed.iter().copied().filter(|member| member.owner() == instance).collect();
    assert_eq!(inherited, own);
    assert_eq!(listed, reflection.members(part).collect::<Vec<_>>());
    let properties: Vec<&str> = reflection.own_properties(instance).map(|property| reflection.name(property.name)).collect();
    assert_eq!(&properties[..5], ["Archivable", "Capabilities", "IsInSandbox", "Name", "Parent"]);
    // a redeclared member is listed once, where its class lists it
    let bool_value = reflection.class_id("BoolValue").unwrap();
    let changed: Vec<ReflectedMember> =
        reflection.members(bool_value).filter(|member| member.kind() == MemberKind::Event && member.name() == K::Changed as NameId).collect();
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].owner(), bool_value);
    // every class's list is the members the engine resolves for it, once each: the reflection's and the ones it has only
    // through behaviours
    for class in reflection.all_classes() {
        let behaviour = behaviour_only(&reflection, class);
        let mut seen = FxHashMap::default();
        for member in reflection.members(class.id) {
            let known = match member {
                ReflectedMember::Property(property) => class.properties.get(&property.name).map(|&index| reflection.property(index)).is_some_and(|found| ptr::eq(found, property)),
                ReflectedMember::Method(method) => class.methods.contains(&method.name),
                ReflectedMember::Event(event) => class.events.contains(&event.name),
                ReflectedMember::Callback(callback) => class.callbacks.contains(&callback.name),
                _ => false,
            } || (member.origin() == MemberOrigin::Engine && behaviour.contains(&(member.kind(), member.name())));
            assert!(known, "{}.{}", class.name, reflection.name(member.name()));
            assert!(seen.insert((member.kind(), member.name()), ()).is_none(), "{}.{} twice", class.name, reflection.name(member.name()));
        }
        let reflected = class.properties.len() + class.methods.len() + class.events.len() + class.callbacks.len();
        assert_eq!(seen.len(), reflected + behaviour.len(), "{}", class.name);
    }
}

/// The members the metadata lists as the engine's behaviours are the ones a started engine has behaviours for that the
/// reflection lacks, in the client, server and edit run contexts, a property read-only where it has no setter.
#[test]
fn behaviour_only_members_are_the_engines_behaviours() {
    let mut listed: Vec<(String, &str, String, bool)> = BEHAVIOR_METHODS
        .iter()
        .flat_map(|(class, names)| names.iter().map(move |name| (class.to_string(), "method", name.to_string(), false)))
        .chain(BEHAVIOR_PROPERTIES.iter().map(|&(class, name, _, _, read_only, _)| (class.to_string(), "property", name.to_string(), read_only)))
        .collect();
    crate::sort::ord(&mut listed);
    assert_eq!(listed.iter().filter(|entry| entry.1 == "method").count(), BEHAVIOR_METHODS.iter().map(|(_, names)| names.len()).sum::<usize>());
    for (mode, context) in [("play", crate::RunContext::Client), ("play", crate::RunContext::Server), ("edit", crate::RunContext::Edit)] {
        let engine = crate::Engine::new(crate::Options { mode: mode.into(), run_context: context, ..crate::Options::default() }).unwrap();
        let lua = crate::luau::Lua::new().expect("VM");
        crate::lua::start(&lua, &engine).unwrap();
        let reflection = &engine.reflection;
        let behaviors = engine.behaviors.borrow();
        let mut found = Vec::new();
        for (class, name) in behaviors.method_keys() {
            let info = reflection.class(class);
            if !info.methods.contains(&name) {
                found.push((info.name.to_string(), "method", reflection.name(name).to_string(), false));
            }
        }
        for (class, name) in behaviors.getter_keys() {
            let info = reflection.class(class);
            if !info.properties.contains_key(&name) {
                let read_only = behaviors.find_setter(reflection, class, name).is_none();
                found.push((info.name.to_string(), "property", reflection.name(name).to_string(), read_only));
            }
        }
        crate::sort::ord(&mut found);
        assert_eq!(found, listed, "{mode} {}", context.name());
    }
    // the metadata finds them, as the engine's members with no recorded signature
    let reflection = Reflection::shared().unwrap();
    let Some(ReflectedMember::Method(kick)) = reflection.member_by_name("Player", "Kick") else { panic!("Player.Kick") };
    assert_eq!((kick.origin, kick.parameters.len(), kick.returns.is_none(), reflection.class(kick.owner).name.as_ref()), (MemberOrigin::Engine, 0, true, "Player"));
    let player = reflection.class_id("Player").unwrap();
    let own: Vec<&str> = reflection.own_methods(player).iter().map(|method| reflection.name(method.name)).collect();
    assert!(BEHAVIOR_ONLY_NAMES.iter().all(|name| own.contains(name)), "{own:?}");
    // (the friends methods' Async names and the two GetFriendsIn methods, which a client and a server have)
    assert!(["IsFriendsWithAsync", "GetFriendsOnlineAsync", "GetFriendsInServerAsync", "GetFriendsInUniverseAsync"].iter().all(|name| own.contains(name)), "{own:?}");
    assert!(reflection.members(player).any(|member| reflection.name(member.name()) == "LoadCharacter"));
    let Some(ReflectedMember::Property(source)) = reflection.member_by_name("ModuleScript", "Source") else { panic!("ModuleScript.Source") };
    assert_eq!((source.origin, &*source.script_type_name, source.read_only, source.scriptable), (MemberOrigin::Engine, "string", false, true));
    assert_eq!(reflection.class(source.owner).name.as_ref(), "LuaSourceContainer");
    // (files hold a script's Source: rbx-dom's database serializes it)
    let dom = ["LuaSourceContainer", "BaseScript", "Script", "ModuleScript"]
        .into_iter()
        .flat_map(|class| reflection.dom_properties(reflection.class_id(class).unwrap()))
        .find(|property| property.name == "Source")
        .unwrap();
    assert_eq!((source.serialized, dom.serialization), (true, Serialization::Serializes));
    let module = reflection.class_id("ModuleScript").unwrap();
    assert!(reflection.members(module).any(|member| member == ReflectedMember::Property(source)));
    let Some(ReflectedMember::Property(localized)) = reflection.member_by_name("TextBox", "LocalizedText") else { panic!("TextBox.LocalizedText") };
    assert_eq!((localized.origin, localized.read_only), (MemberOrigin::Engine, true));
    let Some(ReflectedMember::Property(label)) = reflection.member_by_name("TextLabel", "LocalizedText") else { panic!("TextLabel.LocalizedText") };
    assert_eq!((label.origin, label.category()), (MemberOrigin::Dump, Some("Data")));
    // (the engine's own lookups are as they were: no reflected member of these names)
    assert!(reflection.class_property(module, K::Source as NameId).is_none() && !reflection.class(player).methods.contains(&kick.name));
}

#[test]
fn enums_list_their_items_and_legacy_names() {
    let reflection = Reflection::shared().unwrap();
    let font = reflection.enum_by_name("Font").unwrap();
    let medium = reflection.enum_item("Font", "GothamMedium").unwrap();
    let mut legacy: Vec<&str> = reflection.legacy_names(medium).collect();
    crate::sort::ord(&mut legacy);
    assert_eq!(legacy, ["GothamSemibold", "MontserratMedium"]);
    assert!(reflection.enum_items_of(font.id).all(|item| reflection.legacy_names(item.id).all(|name| name != &*item.name)));
    assert!(reflection.enum_items_of(font.id).any(|item| item.id == medium));
    assert_eq!(reflection.all_enums().count(), 682, "the dump's");
    for (index, item) in reflection.enum_items.iter().enumerate() {
        assert_eq!(item.id as usize, index);
        for legacy in reflection.legacy_names(item.id) {
            assert_eq!(reflection.enum_item(reflection.enum_item_type_name(item.id), legacy), Some(item.id), "{legacy}");
        }
    }
    // a legacy name an item of the enum already has is not installed, and is not that item's legacy name
    let dump = br#"{"classes": [], "enums": [{"name": "KeyCode", "items": [{"name": "None", "value": 0}, {"name": "Unknown", "value": 1}]}]}"#;
    let own = Reflection::from_dump(dump, None).unwrap();
    let none = own.enum_item("KeyCode", "None").unwrap();
    assert_eq!(own.legacy_names(none).collect::<Vec<_>>(), Vec::<&str>::new());
    assert_ne!(own.enum_item("KeyCode", "Unknown"), Some(none));
    let none = reflection.enum_item("KeyCode", "None").unwrap();
    assert!(reflection.legacy_names(none).any(|name| name == "Unknown"));
}

#[test]
fn rbx_dom_tags_and_serialization_are_read() {
    let reflection = Reflection::shared().unwrap();
    assert_eq!(reflection.dom_version().map(|version| version[1]), Some(751));
    let workspace = reflection.dom_class_tags(reflection.class_id("Workspace").unwrap()).unwrap();
    assert!(workspace.service && workspace.not_creatable);
    let part = reflection.class_id("Part").unwrap();
    let size = reflection.dom_property(reflection.class_property(part, K::Size as NameId).unwrap()).unwrap();
    assert_eq!((size.class, size.serialization, size.data_type.as_deref()), ("BasePart", Serialization::SerializesAs("size"), Some("Vector3")));
    let position = reflection.dom_property(reflection.class_property(part, K::Position as NameId).unwrap()).unwrap();
    assert_eq!(position.serialization, Serialization::DoesNotSerialize);
    assert!(position.tags.not_replicated);
    let base_part = reflection.class_id("BasePart").unwrap();
    assert!(reflection.dom_properties(base_part).iter().any(|property| property.name == "size"));
    assert!(reflection.dom_class_tags(reflection.class_id("Player").unwrap()).is_some());
}

#[test]
fn defaults_are_read_as_the_engine_gives_them() {
    let reflection = Reflection::shared().unwrap();
    let part = reflection.class_id("Part").unwrap();
    assert_eq!(reflection.default_value(part, reflection.name_id("Anchored").unwrap()).and_then(|value| value.as_bool()), Some(false));
    assert!(reflection.default_value(part, K::Size as NameId).is_some());
}

#[test]
fn member_info_is_built_on_first_use() {
    let reflection = Reflection::load().unwrap();
    assert!(reflection.members.get().is_none());
    let part = reflection.class_id("Part").unwrap();
    assert!(reflection.class_method(part, K::Destroy as NameId).is_some());
    assert!(reflection.members.get().is_some());
    // (Debug gives the dump the info is built from as its size)
    assert_eq!(format!("{:?}", reflection.member_source), format!("DumpSource({} bytes)", crate::data::REFLECTION.len()));
    // from_dump builds it at once, the same
    let read = Reflection::from_dump(crate::data::REFLECTION, None).unwrap();
    assert!(read.members.get().is_some());
    for class in reflection.all_classes() {
        assert_eq!(read.own_methods(class.id), reflection.own_methods(class.id));
        assert_eq!(read.own_events(class.id), reflection.own_events(class.id));
        assert_eq!(read.own_callbacks(class.id), reflection.own_callbacks(class.id));
    }
}

/// A class entry as a test compares the readers: its name, its events', methods' and callbacks' names, and the rest.
type ClassRead = (Option<String>, Vec<String>, Vec<String>, Vec<String>, String);

/// What the load read from a dump when it held the whole file as JSON values: each class's name, member lists,
/// properties, permits, display, and defaults decoded through `decode_json`.
fn read_as_values(bytes: &[u8]) -> (Option<String>, Vec<(String, Vec<(String, u64)>)>, Vec<ClassRead>) {
    let dump: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    let version = text(dump.get("version")).map(str::to_string);
    let enums: Vec<(String, Vec<(String, u64)>)> = list(dump.get("enums"))
        .iter()
        .filter_map(|entry| {
            let name = text(entry.get("name"))?.to_string();
            let items = list(entry.get("items"))
                .iter()
                .filter_map(|item| Some((text(item.get("name"))?.to_string(), item.get("value")?.as_f64()?.to_bits())))
                .collect();
            Some((name, items))
        })
        .collect();
    let classes = list(dump.get("classes"))
        .iter()
        .map(|entry| {
            let names = |key: &str| list(entry.get(key)).iter().filter_map(|e| text(e.get("name"))).map(str::to_string).collect::<Vec<_>>();
            let permits = entry.get("permits");
            let has_key = |v: Option<&serde_json::Value>, k: &str| v.and_then(|v| v.as_object()).is_some_and(|m| m.contains_key(k));
            let props: Vec<String> = list(entry.get("properties"))
                .iter()
                .filter_map(|p| {
                    let name = text(p.get("name"))?;
                    let k = p.get("type");
                    let pp = p.get("permits");
                    Some(format!(
                        "{name}|{:?}|{:?}|{:?}|{:?}|{}|{}|{}|{:?}|{:?}",
                        text(k.and_then(|k| k.get("script"))),
                        text(k.and_then(|k| k.get("engine"))),
                        text(k.and_then(|k| k.get("enum"))),
                        text(k.and_then(|k| k.get("instance"))),
                        !has_key(pp, "Write"),
                        has_key(pp, "Read"),
                        p.get("serialized").and_then(|v| v.as_bool()) == Some(true),
                        display_from_json(p.get("display")),
                        Permits::from_json(pp),
                    ))
                })
                .collect();
            let has_defaults = matches!(entry.get("defaults"), Some(serde_json::Value::Object(_) | serde_json::Value::Array(_)));
            let rest = format!(
                "{:?};{};{};{};{:?};{:?};{};{:?}",
                text(entry.get("superclass")),
                entry.get("serialized").and_then(|v| v.as_bool()) == Some(true),
                has_key(permits, "New"),
                has_key(permits, "GetService"),
                Permits::from_json(permits),
                display_from_json(entry.get("display")),
                has_defaults,
                props,
            );
            (text(entry.get("name")).map(str::to_string), names("events"), names("methods"), names("callbacks"), rest)
        })
        .collect();
    (version, enums, classes)
}

fn read_as_dump(bytes: &[u8]) -> (Option<String>, Vec<(String, Vec<(String, u64)>)>, Vec<ClassRead>) {
    let dump: DumpLoad = serde_json::from_slice(bytes).unwrap();
    let enums = dump
        .enums
        .into_iter()
        .map(|e| (e.name, e.items.into_iter().map(|i| (i.name, i.value.to_bits())).collect()))
        .collect();
    let classes = dump
        .classes
        .into_iter()
        .map(|class| {
            let props: Vec<String> = class
                .properties
                .into_iter()
                .map(|p| {
                    format!(
                        "{}|{:?}|{:?}|{:?}|{:?}|{}|{}|{}|{:?}|{:?}",
                        p.name,
                        p.script.as_deref(),
                        p.engine.as_deref(),
                        p.enum_name.as_deref(),
                        p.instance_type.as_deref(),
                        p.read_only,
                        p.scriptable,
                        p.serialized,
                        p.display,
                        p.permits,
                    )
                })
                .collect();
            let rest = format!(
                "{:?};{};{};{};{:?};{:?};{};{:?}",
                class.superclass.as_deref(),
                class.serialized,
                class.permits.has_new,
                class.permits.has_get_service,
                class.permits.permits,
                class.display,
                class.defaults.is_some(),
                props,
            );
            (class.name, class.events, class.methods, class.callbacks, rest)
        })
        .collect();
    (dump.version, enums, classes)
}

#[test]
fn the_load_reads_what_the_json_values_held() {
    assert_eq!(read_as_dump(crate::data::REFLECTION), read_as_values(crate::data::REFLECTION));
    // Every decoded default of every class in the compiled-in dump matches `value::decode_json` on the raw JSON values.
    let reflection = Reflection::shared().unwrap();
    let raw_dump: serde_json::Value = serde_json::from_slice(crate::data::REFLECTION).unwrap();
    for entry in list(raw_dump.get("classes")) {
        let Some(class_name) = text(entry.get("name")) else { continue };
        let class = reflection.class_by_name(class_name).unwrap();
        if let Some(serde_json::Value::Object(defaults)) = entry.get("defaults") {
            let loaded = class.raw_defaults.as_ref().unwrap();
            for (prop_name, json_val) in defaults {
                // (the documented defaults replace the dump's: reflection.rs DOCUMENTED_DEFAULTS)
                if crate::reflection::DOCUMENTED_DEFAULTS.iter().any(|&(class, name, ..)| class == class_name && name == prop_name) {
                    continue;
                }
                let expected = crate::value::decode_json(&reflection, json_val);
                let got = reflection
                    .name_id(prop_name)
                    .and_then(|id| loaded.get(&id))
                    .and_then(|raw| crate::value::decode_default(&reflection, raw));
                match (&expected, &got) {
                    (Some(Value::Number(a)), Some(Value::Number(b))) if a.is_nan() && b.is_nan() => {}
                    _ => assert_eq!(format!("{got:?}"), format!("{expected:?}"), "{class_name}.{prop_name}"),
                }
            }
        }
    }
    // entries of other shapes: not an object, lists that are `{}` or no list, names that are no string, repeated and
    // escaped keys, escaped names, nesting
    let odd = br#"{"version": "x", "classes": [
            5, [1, {"name": "A"}], null, "Part",
            {"name": "A", "events": {}, "methods": [{"name": "M", "parameters": [{"name": "p", "default": {"$t": "table", "v": {"name": "no"}}}]}, {"name": 3}, 7, [], {"na\u006de": "Esc\u0061ped"}, {"other": {"name": "deep"}}], "callbacks": "none"},
            {"name": 5, "methods": [{"name": "Lost"}]},
            {"name": "B", "name": "C", "methods": [{"name": "X", "name": "Y"}, {"name": "Z", "name": null}], "methods": [{"name": "Last"}], "events": [{"name": "E"}], "superclass": "A", "defaults": {"Size": {"$t": "Vector3", "v": [1, 2, 3]}}}
        ], "enums": []}"#;
    assert_eq!(read_as_dump(odd), read_as_values(odd));
    let (_, _, classes) = read_as_dump(odd);
    assert_eq!(classes[4].2, ["M", "Escaped"]);
    // the member info reads the same entries, by the same rules (from_dump builds it at once)
    let reflection = Reflection::from_dump(odd, None).unwrap();
    let methods = |class: &str| -> Vec<(String, MemberOrigin)> {
        reflection.own_methods(reflection.class_id(class).unwrap()).iter().map(|method| (reflection.name(method.name).to_string(), method.origin)).collect()
    };
    assert_eq!(methods("A"), [("M".to_string(), MemberOrigin::Dump), ("Escaped".to_string(), MemberOrigin::Dump)]);
    assert_eq!(&*reflection.own_methods(reflection.class_id("A").unwrap())[0].parameters[0].name, "p");
    assert_eq!(methods("C"), [("Last".to_string(), MemberOrigin::Dump)]);
    assert_eq!(reflection.own_events(reflection.class_id("C").unwrap())[0].origin, MemberOrigin::Dump);
    for top in [&br#"[]"#[..], br#"5"#, br#"{"classes": {}}"#, br#"{"classes": 3}"#, br#"{}"#] {
        assert_eq!(read_as_dump(top), read_as_values(top));
    }
}

#[test]
fn undecodable_and_long_sequence_defaults_match_raw_json_decode() {
    let dump = br#"{
            "version": "x",
            "enums": [],
            "classes": [
                {
                    "name": "CustomBase",
                    "defaults": {
                        "Name": null,
                        "UnknownEnum": { "$t": "EnumItem", "e": "NoSuchEnum", "n": "None" },
                        "UnknownFont": { "$t": "Font", "v": ["rbxasset://fonts/families/Arial.json", "NoSuchWeight", "Normal"] },
                        "BadTag": { "$t": "NotAType", "v": 1 },
                        "LongNums": { "$t": "NumberSequence", "v": [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14] },
                        "LongColors": { "$t": "ColorSequence", "v": [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14] }
                    }
                },
                {
                    "name": "CustomSub",
                    "superclass": "CustomBase",
                    "defaults": {}
                }
            ]
        }"#;
    let reflection = Reflection::from_dump(dump, None).unwrap();
    let base_id = reflection.class_id("CustomBase").unwrap();
    let sub_id = reflection.class_id("CustomSub").unwrap();
    let base_defaults = reflection.class(base_id).raw_defaults.as_ref().unwrap();
    for key in ["Name", "UnknownEnum", "UnknownFont", "BadTag"] {
        let id = reflection.name_id(key).unwrap();
        assert!(base_defaults.contains_key(&id), "missing raw default key {key}");
        assert!(crate::value::decode_default(&reflection, &base_defaults[&id]).is_none());
    }
    // Superclass carries key `Name` (even though undecodable): subclass delegates to superclass's `compute_default`.
    let name = crate::dom::compute_default(&reflection, sub_id, crate::reflection::K::Name as NameId);
    assert_eq!(name.as_ref().and_then(Value::as_str).map(|s| s.to_str_lossy().into_owned()).as_deref(), Some("CustomBase"));
    // Sequences with more than 12 bare numbers keep every keypoint and match `decode_json`.
    let raw_json: serde_json::Value = serde_json::from_slice(dump).unwrap();
    let raw_base_defaults = raw_json["classes"][0]["defaults"].as_object().unwrap();
    for key in ["LongNums", "LongColors"] {
        let id = reflection.name_id(key).unwrap();
        let got = crate::value::decode_default(&reflection, &base_defaults[&id]).unwrap();
        let expected = crate::value::decode_json(&reflection, &raw_base_defaults[key]).unwrap();
        assert_eq!(format!("{got:?}"), format!("{expected:?}"), "{key}");
        match &got {
            Value::NumberSequence(seq) => {
                assert_eq!(seq.keypoints.len(), 15);
                assert_eq!(seq.keypoints[14].time, 14.0);
            }
            Value::ColorSequence(seq) => {
                assert_eq!(seq.keypoints.len(), 15);
                assert_eq!(seq.keypoints[14].time, 14.0);
            }
            other => panic!("unexpected {key}: {other:?}"),
        }
    }
}
