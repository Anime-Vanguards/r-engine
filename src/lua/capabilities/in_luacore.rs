//! What the crate `luacore` has of `lua::capabilities`, which itself is in `engine`



/// The methods whose Call permit needs a capability a game script lacks: the class that declares each, its name and those capabilities,
/// sorted by the two names (tools/capability-properties.mjs).
#[doc(hidden)]
pub const METHOD_CAPABILITIES: &[(&str, &str, &str)] = include!("../method_capabilities.rs");

/// Those the engine emulates for code that may call them; every other one is an unemulated method, past its refusal.
#[doc(hidden)]
pub const EMULATED: &[(&str, &str)] = &[
    ("Animator", "StepAnimations"), ("AssetService", "GetComposedDecalLayers"), ("DataModel", "GetJobsInfo"), ("Instance", "GetDebugId"), ("Player", "LoadCharacterBlocking"),
    ("Players", "SetChatStyle"),
    ("PluginManager", "CreatePlugin"),
    ("RenderSettings", "GetMaxQualityLevel"),
    ("RunService", "IsEdit"), ("ScriptEditorService", "GetEditorSource"), ("ScriptEditorService", "UpdateSourceAsync"),
    ("Selection", "Add"),
    ("Selection", "Get"),
    ("Selection", "Remove"),
    ("Selection", "Set"),
    ("Studio", "GetAvailableThemes"),
];
