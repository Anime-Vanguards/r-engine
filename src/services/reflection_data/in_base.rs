//! What the crate `base` has of `services::reflection_data`, which itself is in `services`



/// The capabilities in the order SecurityCapabilities prints them (src/lua/prelude.luau CapabilityOrder, which a test
/// compares with this): a set's bit `n` is the `n`th of them.
#[doc(hidden)]
pub const CAPABILITY_ORDER: [&str; 51] = [
    "Plugin", "LocalUser", "WritePlayer", "RobloxScript", "RobloxEngine", "RunClientScript", "RunServerScript", "AccessOutsideWrite",
    "Unassigned", "LoadUnownedAsset", "LoadString", "ScriptGlobals", "CreateInstances", "Basic", "Audio", "DataStore", "Network",
    "Physics", "UI", "CSG", "Chat", "Animation", "AvatarAppearance", "Input", "Environment", "RemoteEvent", "LegacySound",
    "Players", "CapabilityControl", "AssetRead", "AssetManagement", "DynamicGeneration", "PlatformAvatarEditing",
    "AssetCreateUpdate", "Capture", "SensitiveInput", "Monetization", "LoadOwnedAsset", "Social", "ServerCommunication",
    "Logging", "PromptExternalPurchase", "Groups", "Teleport", "Consequences", "Material", "AvatarBehavior", "RemoteCommand",
    "InternalTest", "PluginOrOpenCloud", "Assistant",
];

/// A set of capabilities: bit `n` is [`CAPABILITY_ORDER`]'s `n`th.
#[doc(hidden)]
pub type Caps = u64;

/// The set a permit's text names ("Basic | UI"; "" none). A name not in [`CAPABILITY_ORDER`] (the set's other names for two,
/// and anything newer) is read as its alias or left out.
#[doc(hidden)]
pub fn caps_of(text: &str) -> Caps {
    let mut caps = 0;
    for name in text.split('|').map(str::trim).filter(|name| !name.is_empty()) {
        let name = match name {
            "AssetRequire" => "LoadUnownedAsset",
            "Avatar" => "AvatarAppearance",
            other => other,
        };
        if let Some(at) = CAPABILITY_ORDER.iter().position(|known| *known == name) {
            caps |= 1 << at;
        }
    }
    caps
}
