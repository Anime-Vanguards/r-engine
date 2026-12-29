//! What the crate `kinds` has of `instance`, which itself is in `engine`

use super::*;

/// Classes whose making needs capabilities a script may lack, with them: the class's New permit (data/reflection-security.json), for
/// the three services its GetService permit. A client's `Instance.new` raises "The current thread cannot create 'Breakpoint' (lacking
/// capability RobloxScript)" for code that lacks one, naming the first it lacks (measured likewise, a game script's set; a plugin's
/// code, r-engine's edit run context, holds Plugin). Player's (WritePlayer) is refused at identity 4 too, before the parent argument is
/// looked at (measured likewise, the command bar's identity: tools/parity/probes/player_new.luau): a play run's harness lets players
/// in with Context.Join (record/run.rs). The edit run context still makes one (Studio's edit mode is not measured).
#[doc(hidden)]
pub const NEW_PERMITS: &[(&str, &str)] = &[
    ("AvatarAbilityRules", "RobloxScript"),
    ("Breakpoint", "RobloxScript"),
    ("CSGDictionaryService", "RobloxEngine"),
    ("CustomLog", "InternalTest"),
    ("DebuggerWatch", "LocalUser"),
    ("ExplorerFilter", "RobloxScript"),
    ("FlyweightService", "RobloxEngine"),
    ("FollowRotationBoneBehavior", "InternalTest"),
    ("FollowTwistBoneBehavior", "InternalTest"),
    ("Noise", "RobloxScript"),
    ("NonReplicatedCSGDictionaryService", "RobloxEngine"),
    ("Player", "WritePlayer"),
    ("PluginAction", "Plugin"),
    ("PluginCapabilities", "Plugin"),
    ("RTAnimationTracker", "RobloxScript"),
    ("RealtimeMedia", "InternalTest"),
    ("RelativeGui", "RobloxScript | UI"),
    ("StandalonePluginScripts", "Plugin"),
    ("StateMachineDefinition", "RobloxScript"),
    ("StudioAttachment", "RobloxScript"),
    ("StudioCallout", "RobloxScript"),
    ("TrackerStreamAnimation", "RobloxScript"),
    ("VideoDeviceInput", "RobloxScript"),
];

/// Classes a client's `Instance.new` refuses with words of their own (measured likewise)
#[doc(hidden)]
pub const NEW_REFUSALS: &[(&str, &str)] = &[
    ("AuroraScript", "This type can not be instantiated"),
    ("InternalSyncItem", "Internal Permission is required for this feature."),
    ("ParabolaAdornment", "ParabolaAdornment may only be instantiated by CoreScripts at this time"),
];

/// What `Instance.new(class_name)` (and `Instance.fromExisting` of one) raises for code holding the capabilities `held`
/// (services/reflection_data.rs) before it makes anything, in a play run (`play`) or the edit run context: None when the class's
/// making is no capability's or the code holds it.
pub fn new_refusal(class_name: &str, held: u64, play: bool) -> Option<String> {
    if let Some(&(_, message)) = NEW_REFUSALS.iter().find(|&&(class, _)| class == class_name) {
        return Some(message.to_string());
    }
    let &(_, need) = NEW_PERMITS.iter().find(|&&(class, _)| class == class_name && (play || class != "Player"))?;
    let capability = crate::services::reflection_data::first_lacking(held, crate::services::reflection_data::caps_of(need))?;
    Some(format!("The current thread cannot create '{class_name}' (lacking capability {capability})"))
}

#[doc(hidden)]
pub enum CopyStep {
    /// Copy the instance, then its subtree under the copy of the second (none for the root)
    Copy(InstanceId, Option<InstanceId>),
    /// Attach the copy to its parent's copy, its subtree made
    Attach(InstanceId, InstanceId),
}

thread_local! {
    #[doc(hidden)]
    pub static MOVE_WALK: std::cell::RefCell<Vec<(InstanceId, usize)>> = const { std::cell::RefCell::new(Vec::new()) };
    #[doc(hidden)]
    pub static CARRY_WALK: std::cell::RefCell<Vec<(InstanceId, usize, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
    #[doc(hidden)]
    pub static COPY_WALK: std::cell::RefCell<Vec<CopyStep>> = const { std::cell::RefCell::new(Vec::new()) };
}
