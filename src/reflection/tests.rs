#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use super::*;

/// Names rbx-dom's older databases listed that a client does not know (measured: tools/parity/probes/service_names.luau and
/// service_names_newer.luau), which its database 751 lists no more.
pub(super) const DROPPED_NAMES: &[&str] = &[
    "AllowClientInsertModels", "CameraAdaptiveSpeed", "CameraOrbitSensitivity", "CameraPanSensitivity", "CameraSpeedLockDefault",
    "CameraZoomSpeed", "ConvexDecompCompressed", "GameSettingsAssetIDFace", "GameSettingsAssetIDHead", "GameSettingsAssetIDLeftArm",
    "GameSettingsAssetIDLeftLeg", "GameSettingsAssetIDPants", "GameSettingsAssetIDRightArm", "GameSettingsAssetIDRightLeg",
    "GameSettingsAssetIDShirt", "GameSettingsAssetIDTeeShirt", "GameSettingsAssetIDTorso", "GameSettingsScaleRangeBodyType",
    "GameSettingsScaleRangeHead", "GameSettingsScaleRangeHeight", "GameSettingsScaleRangeProportion", "GameSettingsScaleRangeWidth",
    "HasMultiTouchStarted", "IsMultiTouchEmulationOn", "IsMultiTouchEnabled", "IsMutedForCapture", "LeftToes", "LeftToesRangeMax",
    "LeftToesRangeMin", "LeftToesSize", "LeftToesTposeAdjustment", "LocalSimulationValidation", "MoverConstraintRootBehavior",
    "Pelvis", "PelvisRangeMax", "PelvisRangeMin", "PelvisSize", "PelvisTposeAdjustment", "PhysicsImprovedSleep", "PivotPosition",
    "PositionOverride", "RightToes", "RightToesRangeMax", "RightToesRangeMin", "RightToesSize", "RightToesTposeAdjustment",
    "SerializedOperationGraph", "SkinningEnabled", "ValidateUgcBody", "Waveform", "CatalogTimedOptionFilter",
    "HandRigDescriptionSide", "Language", "MoverConstraintRootBehaviorMode", "BlendNode", "TimedOptionOnly",
    "DefaultRecordName", "FlushedTime", "LoadFailureBehavior", "LoadedTime", "ModifiedTime", "NewRecord", "PrimalPhysicsSolver",
    "Readable", "RecordName", "StepIdOffset", "Writable", "shap", "siz", "ImprovedAnimationConstraint", "UseInputSink",
    "PlayerDataErrorState", "PlayerDataLoadFailureBehavior", "FallbackToDefault", "FlushFailed",
];

/// Every name rbx-dom's database lists: its classes', their properties', its enums' and their items'.
fn dom_names() -> FxHashSet<&'static str> {
    let database = rbx_reflection_database::get().unwrap();
    let mut names = FxHashSet::default();
    for (name, class) in &database.classes {
        names.insert(*name);
        names.extend(class.properties.keys().copied());
    }
    for (name, descriptor) in &database.enums {
        names.insert(*name);
        names.extend(descriptor.items.keys().copied());
    }
    names
}

/// Each of [`NEWER_CLASSES`] is a class rbx-dom's database lists that the dump has not (one it no longer lists is no longer loaded,
/// and its entry is dead). Of those the engine has [`TOOL_SERVICES`] alone, each a service with Instance's properties and no more.
#[test]
fn newer_entries_are_classes_rbx_doms_database_lists() {
    let database = rbx_reflection_database::get().unwrap();
    let reflection = Reflection::shared().unwrap();
    for &name in NEWER_CLASSES {
        assert!(database.classes.contains_key(name), "{name}");
        assert!(reflection.class_id(name).is_none() || TOOL_SERVICES.contains(&name), "{name} is loaded");
    }
    let instance = reflection.class_by_name("Instance").unwrap();
    for &name in TOOL_SERVICES {
        let class = reflection.class_by_name(name).unwrap();
        assert!(class.service && !class.creatable && reflection.is_a(class.id, "Instance"), "{name}");
        assert_eq!(class.properties.len(), instance.properties.len(), "{name}");
        assert!(crate::services::HIDDEN_SERVICES.binary_search(&name).is_ok(), "{name}");
    }
}

/// The names rbx-dom's older databases listed that a client does not know: no class, and no name the engine knows.
#[test]
fn names_rbx_dom_dropped_stay_unknown() {
    let reflection = Reflection::shared().unwrap();
    let names = dom_names();
    for name in [
        "ChatbotUIService", "ConversationalAIAcceptanceService", "DataModelPatchService", "EmotesPages", "HandRigDescription",
        "LSPFileSyncService", "SnippetService", "StreamingService", "BulkImportService", "PlayerDataRecord", "PlayerDataRecordConfig",
    ] {
        assert!(!names.contains(name), "{name}");
        assert!(reflection.class_id(name).is_none(), "{name}");
        assert!(!reflection.knows_name(name), "{name}");
    }
    for &name in DROPPED_NAMES {
        assert!(!names.contains(name), "{name}");
        assert!(!reflection.knows_name(name), "{name}");
    }
}

/// Studio's dump and rbx-dom's database are the same Studio's (0.751): the database describes every class of the dump, every
/// property the dump saves, and every enum with the same items and values. So Lune, whose Enum and properties are the database's,
/// and a host that links a crate of rbx-dom see what the engine does. A dump newer than the database fails here and names what
/// the database lacks.
#[test]
fn rbx_doms_database_has_what_the_dump_has() {
    let dump: serde_json::Value = serde_json::from_str(include_str!("../../data/reflection.json")).unwrap();
    let database = rbx_reflection_database::get().unwrap();
    let text = |value: &serde_json::Value| value.as_str().unwrap().to_string();
    let mut lacks = Vec::new();
    for class in dump["classes"].as_array().unwrap() {
        let name = text(&class["name"]);
        let Some(descriptor) = database.classes.get(name.as_str()) else {
            lacks.push(name);
            continue;
        };
        for property in class["properties"].as_array().into_iter().flatten().filter(|property| property["serialized"] == true) {
            let property = text(&property["name"]);
            if !database.superclasses_iter(descriptor).any(|class| class.properties.contains_key(property.as_str())) {
                lacks.push(format!("{name}.{property}"));
            }
        }
    }
    for info in dump["enums"].as_array().unwrap() {
        let name = text(&info["name"]);
        let Some(descriptor) = database.enums.get(name.as_str()) else {
            lacks.push(format!("Enum.{name}"));
            continue;
        };
        for item in info["items"].as_array().unwrap() {
            let item_name = text(&item["name"]);
            if descriptor.items.get(item_name.as_str()).map(|&value| f64::from(value)) != item["value"].as_f64() {
                lacks.push(format!("Enum.{name}.{item_name}"));
            }
        }
    }
    assert!(lacks.is_empty(), "{lacks:?}");
}

/// The classes rbx-dom's database describes beyond the dump that the engine loads are each a class a client was
/// measured to know: each is in data/reflection-security.json.
#[test]
fn rbx_dom_classes_beyond_the_dump_are_measured_ones() {
    let parse = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
    let dump = parse(include_str!("../../data/reflection.json"));
    let security = parse(include_str!("../../data/reflection-security.json"));
    let names = |value: &serde_json::Value| -> FxHashSet<String> {
        value["classes"].as_array().unwrap().iter().map(|class| class["name"].as_str().unwrap().to_string()).collect()
    };
    let (dump, measured) = (names(&dump), names(&security));
    let database = rbx_reflection_database::get().unwrap();
    let mut beyond: Vec<&str> = database.classes.keys().map(|name| name.as_ref()).filter(|&name| takes_dom_class(name) && !dump.contains(name)).collect();
    beyond.sort_unstable();
    let unmeasured: Vec<&str> = beyond.iter().filter(|&&name| !measured.contains(name)).copied().collect();
    assert!(unmeasured.is_empty(), "{unmeasured:?}");
    assert!(beyond.len() > 200, "{}", beyond.len());
}

/// A well-known class is the class its name names, and `is_k` is `is_a` of it: read from the table the reflection
/// filled when it loaded.
#[test]
fn a_well_known_class_is_the_class_its_name_names() {
    let reflection = Reflection::shared().unwrap();
    assert_eq!(reflection.well_known.len(), KClass::ALL.len());
    for (index, &class) in KClass::ALL.iter().enumerate() {
        assert_eq!(class as usize, index);
        assert_eq!(reflection.k(class), reflection.class_id(class.name()), "{class:?}");
        assert!(reflection.k(class).is_some(), "the dump has no {}", class.name());
    }
    let module = reflection.k(KClass::ModuleScript).unwrap();
    assert!(reflection.is_k(module, KClass::LuaSourceContainer) && reflection.is_k(module, KClass::Instance));
    assert!(!reflection.is_k(module, KClass::BaseScript) && !reflection.is_k(module, KClass::Folder));
    // (a reflection with no such table)
    assert_eq!(Reflection::default().k(KClass::Folder), None);
}

#[test]
fn loads_dump_and_supplement() {
    let reflection = Reflection::shared().unwrap();
    for (index, name) in KNOWN_NAMES.iter().enumerate() {
        assert_eq!(reflection.name_id(name), Some(index as NameId));
    }
    let frame = reflection.class_by_name("Frame").unwrap();
    assert!(frame.creatable && !frame.service);
    assert!(reflection.is_a(frame.id, "GuiObject") && reflection.is_a(frame.id, "Instance"));
    assert!(!reflection.is_a(frame.id, "ScreenGui") && !reflection.is_a(frame.id, "Nope"));
    let size = reflection.class_property(frame.id, K::Size as NameId).unwrap();
    assert_eq!(size.script_type, ScriptType::UDim2);
    let transparency = reflection
        .class_property(frame.id, K::BackgroundTransparency as NameId)
        .unwrap();
    assert_eq!(transparency.engine_type, EngineType::Float);
    let absolute = reflection.class_property(frame.id, K::AbsoluteSize as NameId).unwrap();
    assert!(absolute.read_only);
    assert!(frame.events.contains(&(K::Changed as NameId)));
    assert!(frame.methods.contains(&(K::FindFirstChild as NameId)));
    // Player exists only in rbx-dom's database; its events come from the supplement
    let player = reflection.class_by_name("Player").unwrap();
    assert!(player.events.contains(&reflection.name_id("CharacterAdded").unwrap()));
    assert!(player.properties.contains_key(&(K::UserId as NameId)));
    let workspace = reflection.class_by_name("Workspace").unwrap();
    assert!(workspace.service);
    // Aliases resolve but are not enumerated
    let semibold = reflection.enum_item("Font", "GothamSemibold").unwrap();
    assert_eq!(Some(semibold), reflection.enum_item("Font", "GothamMedium"));
    let font = &reflection.enums[reflection.enum_id("Font").unwrap() as usize];
    assert!(!font.items.iter().any(|&item| &*reflection.enum_item_info(item).name == "GothamSemibold"));
    assert_eq!(reflection.enum_item_path(semibold), "Enum.Font.GothamMedium");
    assert!(reflection.font_enum_faces.contains_key("Gotham"));
}

/// A dump that gives a default [`default_supplement`] has a row for is followed: the row gives way, and the others stay.
#[test]
fn a_dumps_default_replaces_the_supplements() {
    let dump = br#"{"version": "x", "enums": [], "classes": [{"name": "Player", "superclass": "Instance", "serialized": true,
            "properties": [{"name": "Presence", "type": {"script": "boolean", "engine": "bool"}, "serialized": true}],
            "defaults": {"Presence": true}}]}"#;
    let reflection = Reflection::from_dump(dump, None).unwrap();
    let player = reflection.class_id("Player").unwrap();
    let value = |name: &str| match reflection.default_value(player, reflection.name_id(name).unwrap()) {
        Some(crate::value::Value::Bool(value)) => value,
        other => panic!("{name}: {other:?}"),
    };
    assert!(value("Presence"), "the dump's");
    assert!(value("Neutral"), "the supplement's");
}

/// Every default the supplements give is what a new instance reads: none is of a kind the engine has no value for
#[test]
fn the_supplements_defaults_are_read() {
    let reflection = Reflection::shared().unwrap();
    let read = |class: &str, name: &str| reflection.default_value(reflection.class_id(class).unwrap(), reflection.name_id(name).unwrap());
    for (class, name, value) in default_supplement() {
        let stored = crate::value::from_dom(&reflection, &value).unwrap_or_else(|| panic!("{class}.{name}: no value"));
        assert_eq!(format!("{:?}", read(class, name)), format!("{:?}", Some(stored)), "{class}.{name}");
    }
    for &(class, name, enum_name, item) in ENUM_DEFAULT_SUPPLEMENT.iter().chain(DOCUMENTED_DEFAULTS) {
        assert_eq!(read(class, name).and_then(|value| value.as_enum()), reflection.enum_item(enum_name, item), "{class}.{name}");
    }
}

/// INSTANCE_TYPE_SUPPLEMENT is what data/reflection-security.json says of the Instance properties rbx-dom alone describes that a
/// game script or plugin may write. Each property has the class the database names, where available.
#[test]
fn instance_properties_have_their_class() {
    use crate::services::reflection_data::{PLUGIN_CAPS, caps_of, holds};
    let reflection = Reflection::shared().unwrap();
    let security: serde_json::Value = serde_json::from_slice(crate::data::REFLECTION_SECURITY).unwrap();
    let mut typed = Vec::new();
    for class in security["classes"].as_array().unwrap() {
        let Some(id) = class["name"].as_str().and_then(|name| reflection.class_id(name)) else { continue };
        for property in class["properties"].as_array().into_iter().flatten() {
            let Some(instance) = property["type"]["instance"].as_str().filter(|&instance| instance != "Instance") else { continue };
            if property["permits"]["Write"].as_str().is_none_or(|write| !holds(PLUGIN_CAPS, caps_of(write))) {
                continue;
            }
            let Some(info) = property["name"].as_str().and_then(|name| reflection.name_id(name)).and_then(|name| reflection.class_property(id, name)) else { continue };
            assert_eq!(info.instance_type.as_deref(), Some(instance), "{}.{}", class["name"], property["name"]);
            typed.push((class["name"].as_str().unwrap(), property["name"].as_str().unwrap(), instance));
        }
    }
    typed.sort();
    let mut supplement = INSTANCE_TYPE_SUPPLEMENT.to_vec();
    supplement.sort();
    assert_eq!(typed, supplement);
    for property in &reflection.properties {
        let class = property.instance_type.as_deref().filter(|&class| class != "Instance");
        assert_eq!(class.and_then(|class| reflection.class_id(class)), property.instance_class, "{}: {class:?}", reflection.name(property.name));
    }
}

/// data/capability-properties.rs is what data/reflection-security.json and data/reflection.json make (tools/capability-properties.mjs,
/// which tools/reflection-security.mjs runs): the properties with a permit needing a capability a game script lacks.
#[test]
fn capability_properties_are_what_the_security_data_makes() {
    use crate::services::reflection_data::{SCRIPT_CAPS, caps_of, holds};
    let security: serde_json::Value = serde_json::from_slice(crate::data::REFLECTION_SECURITY).unwrap();
    let dump: serde_json::Value = serde_json::from_slice(crate::data::REFLECTION).unwrap();
    let refusable = |permit: Option<&str>| permit.is_some_and(|permit| !holds(SCRIPT_CAPS, caps_of(permit)));
    let text = |value: &serde_json::Value| value.as_str().map(str::to_string);
    let mut made = Vec::new();
    for class in security["classes"].as_array().unwrap().iter().chain(security["extend"].as_array().unwrap()) {
        let name = class["name"].as_str().unwrap();
        for property in class["properties"].as_array().into_iter().flatten() {
            let (read, write) = (text(&property["permits"]["Read"]), text(&property["permits"]["Write"]));
            let named = property["type"]["engine"] != "BinaryString";
            if refusable(read.as_deref()) || refusable(write.as_deref()) || (read.is_none() && write.is_none()) {
                made.push((name.to_string(), property["name"].as_str().unwrap().to_string(), read, write, named));
            }
        }
        for (property, permits) in class["permits"]["properties"].as_object().into_iter().flatten() {
            let Some(write) = text(&permits["Write"]) else { continue };
            let listed = dump["classes"].as_array().unwrap().iter().find(|c| c["name"] == name).unwrap();
            let own = listed["properties"].as_array().unwrap().iter().find(|p| p["name"] == property.as_str()).unwrap();
            let read = text(&own["permits"]["Read"]).or_else(|| text(&permits["Read"]));
            if refusable(read.as_deref()) || refusable(Some(&write)) {
                made.push((name.to_string(), property.clone(), read, Some(write), own["type"]["engine"] != "BinaryString"));
            }
        }
    }
    made.sort();
    let table: Vec<_> = CAPABILITY_PROPERTIES.iter().map(|&(c, p, r, w, t)| (c.to_string(), p.to_string(), r.map(str::to_string), w.map(str::to_string), t)).collect();
    assert_eq!(table, made, "data/capability-properties.rs is stale: run node tools/capability-properties.mjs");
    // and the database finds each by its class and the class's subclasses
    let reflection = Reflection::shared().unwrap();
    let folder = reflection.class_id("Folder").unwrap();
    let data_cost = reflection.name_id("DataCost").unwrap();
    assert_eq!(reflection.restriction(folder, data_cost), Some(Restriction { read: Some(caps_of("LocalUser")), write: None, named: true }));
    let tags = reflection.name_id("Tags").unwrap();
    assert_eq!(reflection.restriction(folder, tags), Some(Restriction { read: None, write: None, named: true }));
    let lighting = reflection.class_id("Lighting").unwrap();
    let style = reflection.name_id("LightingStyle").unwrap();
    assert_eq!(reflection.restriction(lighting, style).map(|r| r.write), Some(Some(caps_of("PluginOrOpenCloud"))));
    assert_eq!(reflection.restriction(folder, K::Name as NameId), None);
}

/// Every process gives a name the same id: a place's compiled plan (`<state>/snapshot-plans`) keeps the ids of the properties it
/// sets, and another process reads it. MaterialService's saved overrides (`PlasticName`) are names the dump lacks, which the
/// rbx-dom supplement interns from a map whose order is the process's own; in order, they take their ids by name.
#[test]
fn names_the_dump_lacks_take_their_ids_in_order() {
    let reflection = Reflection::load().unwrap();
    let mut names: Vec<&str> = ENGINE_ONLY.iter().copied().filter(|name| name.ends_with("Name")).collect();
    names.sort_unstable();
    assert!(names.len() >= 40, "{names:?}");
    let ids: Vec<_> = names.iter().map(|name| reflection.name_id(name).unwrap()).collect();
    assert!(ids.is_sorted(), "{:?}", names.iter().zip(&ids).collect::<Vec<_>>());
}
