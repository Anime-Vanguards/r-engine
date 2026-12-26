use super::*;

/// A plugin's set is a game script's with Plugin and PluginOrOpenCloud; a lacking capability is named by the first missing one.
#[test]
fn a_plugins_capabilities_and_the_one_a_set_lacks() {
    assert_eq!(PLUGIN_CAPS, SCRIPT_CAPS | caps_of("Plugin | PluginOrOpenCloud"));
    assert_eq!(IDENTITY_4_CAPS, PLUGIN_CAPS | caps_of("LocalUser"));
    assert_eq!(first_lacking(IDENTITY_4_CAPS, caps_of("WritePlayer")), Some("WritePlayer"));
    assert_eq!(first_lacking(SCRIPT_CAPS, caps_of("RobloxScript | AvatarAppearance")), Some("RobloxScript"));
    assert_eq!(first_lacking(SCRIPT_CAPS, caps_of("Basic | PluginOrOpenCloud")), Some("PluginOrOpenCloud"));
    assert_eq!(first_lacking(PLUGIN_CAPS, caps_of("Basic | PluginOrOpenCloud")), None);
    assert_eq!(first_lacking(SCRIPT_CAPS, caps_of("RobloxScript | InternalTest")), Some("RobloxScript"));
    assert_eq!(first_lacking(SCRIPT_CAPS, caps_of("")), None);
    assert_eq!(first_lacking(SCRIPT_CAPS, caps_of("Unassigned")), None);
}

/// A game script's view of the data (its own set, no Security filter) is data/reflection.json, member for member and permit
/// for permit: the hidden members data/reflection-security.json adds go in their places without moving another, and the
/// counts are a 0.751 client's (666 classes listed, 969 with every capability, 677 whose members a game script may query).
#[test]
fn a_game_scripts_view_of_the_data_is_the_dump() {
    let data = data();
    let dump: serde_json::Value = serde_json::from_slice(crate::data::REFLECTION).unwrap();
    let shown = |permits: &Permits| -> Vec<(String, Caps)> {
        let mut list: Vec<(String, Caps)> = permits.iter().filter(|(_, caps)| holds(SCRIPT_CAPS, *caps)).map(|(action, caps)| (action.0.to_string(), *caps)).collect();
        list.sort();
        list
    };
    let dumped = |permits: &serde_json::Value| -> Vec<(String, Caps)> {
        let mut list: Vec<(String, Caps)> = permits.as_object().map(|map| map.iter().map(|(action, text)| (action.clone(), caps_of(text.as_str().unwrap()))).collect()).unwrap_or_default();
        list.sort();
        list
    };
    for class in dump["classes"].as_array().unwrap() {
        let name = class["name"].as_str().unwrap();
        let ours = &data.classes[data.index(name).unwrap() as usize];
        assert!(ours.listed && holds(SCRIPT_CAPS, ours.list) && holds(SCRIPT_CAPS, ours.members), "{name}");
        let own = data.members(data.index(name).unwrap());
        let properties: Vec<&Property> = own.properties.iter().filter(|property| holds(SCRIPT_CAPS, property.visible)).collect();
        let names: Vec<&str> = class["properties"].as_array().unwrap().iter().map(|property| property["name"].as_str().unwrap()).collect();
        assert_eq!(properties.iter().map(|property| &*property.name).collect::<Vec<_>>(), names, "{name}");
        for (property, file) in properties.iter().zip(class["properties"].as_array().unwrap()) {
            assert_eq!(shown(&property.permits), dumped(&file["permits"]), "{name}.{}", property.name);
        }
        for (kind, list) in [("methods", own.methods.iter().map(|m| (&*m.name, &m.permits)).collect::<Vec<_>>()), ("events", own.events.iter().map(|e| (&*e.name, &e.permits)).collect())] {
            let file = class[kind].as_array().unwrap();
            assert_eq!(list.iter().map(|(name, _)| *name).collect::<Vec<_>>(), file.iter().map(|m| m["name"].as_str().unwrap()).collect::<Vec<_>>(), "{name}.{kind}");
            for ((member, permits), file) in list.iter().zip(file) {
                assert_eq!(shown(permits), dumped(&file["permits"]), "{name}.{member}");
            }
        }
    }
    let all = (1u64 << CAPABILITY_ORDER.len()) - 1;
    assert_eq!(data.classes.iter().filter(|class| class.listed && holds(SCRIPT_CAPS, class.list)).count(), 666);
    assert_eq!(data.classes.iter().filter(|class| class.listed && holds(all, class.list)).count(), 969);
    assert_eq!(data.classes.iter().filter(|class| class.answers && holds(SCRIPT_CAPS, class.members)).count(), 677);
}
