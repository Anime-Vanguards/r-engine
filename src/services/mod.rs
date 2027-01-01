//! Per-class behaviours (port of `runtime/engine/services.luau`): methods, getters and setters
//! that override or implement reflected members, looked up through the superclass chain as
//! instance.luau's FindBehaviorMember does.
//!
//! Rust: DataModel (GetService & co.), Workspace, Camera, Players, RunService (frame events,
//! BindToRenderStep), CollectionService, GuiService, UserInputService (the static answers), StarterGui, ContextActionService, Debris, Sound, Bindable* /
//! Remote*, HttpService (GUIDs, URL / JSON encoding, disabled requests); TweenService (tween.rs),
//! QueryDescendants (query.rs), PhysicsService's collision groups (physics.rs), LocalizationTable and Translator (localization.rs); derived property views are engine::derived. The GUI's
//! layout (Absolute*, TextBounds, CanvasPosition clamping, UIPageLayout navigation) and ContentText (rich text read) are
//! crate::dispatch::gui; a host's own text measurement and live input are a host layer's (crate::dispatch::Layer; r-interface installs them). The script-data stubs (Player methods, 3D model helpers,
//! humanoid stand-ins (AnimationTracks: crate::dispatch::animation), EditableImage, ContentProvider, marketplace / policy /
//! social mocks) are Luau (lua/services.luau).

#[doc(hidden)]
pub mod accessories;
pub mod audio {
    #[doc(hidden)]
    pub use crate::services::audio::in_engine;
    #[doc(hidden)]
    pub use r_engine_kinds::services::audio::in_kinds;
    #[doc(hidden)]
    pub mod in_services;
    #[allow(unused_imports)]
    pub(crate) use crate::services::audio::in_engine::Audio;
    #[allow(unused_imports)]
    pub(crate) use r_engine_vm::reflection::ClassId;
    #[allow(unused_imports)]
    pub(crate) use crate::in_engine::{Engine, State};
    #[allow(unused_imports)]
    pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::services::audio::in_kinds::Names;
    #[allow(unused_imports)]
    pub(crate) use crate::services::in_engine::in_data_model;
    #[allow(unused_imports)]
    pub(crate) use crate::dispatch::services::audio::in_services::touched;
}
#[doc(hidden)]
pub use crate::scene::services::body_colors;
pub mod clock;
pub mod localization {
    #[doc(hidden)]
    pub use crate::services::localization::in_engine;
    #[doc(hidden)]
    pub use r_engine_kinds::services::localization::in_kinds;
}
pub mod context_actions {
    #[doc(hidden)]
    pub use crate::members::services::context_actions::in_anim;
    #[doc(hidden)]
    pub use crate::services::context_actions::in_engine;
    #[doc(hidden)]
    pub use r_engine_kinds::services::context_actions::in_kinds;
    #[doc(hidden)]
    pub mod in_services;
    #[allow(unused_imports)]
    pub(crate) use crate::in_engine::{Engine, State};
    #[allow(unused_imports)]
    pub(crate) use r_engine_vm::reflection::{EnumItemId, Reflection};
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::services::context_actions::in_kinds::{Handler, Input, Names};
    #[allow(unused_imports)]
    pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::lua::types::in_kinds::LEnumItem;
    #[allow(unused_imports)]
    pub(crate) use r_engine_vm::value::{Str, Value};
    #[allow(unused_imports)]
    pub(crate) use crate::dispatch::services::context_actions::in_services::{character_set, tool_moved};
    #[allow(unused_imports)]
    pub(crate) use crate::dispatch::{cost, scheduler};
    #[allow(unused_imports)]
    pub(crate) use crate::lua::{enum_item_value, instance_value};
}
#[doc(hidden)]
pub mod core_settings;
#[doc(hidden)]
pub mod spawn_teams;
pub mod physics {
    #[doc(hidden)]
    pub use crate::services::physics::in_engine;
    #[doc(hidden)]
    pub use r_engine_kinds::services::physics::in_kinds;
    #[doc(hidden)]
    pub use crate::spatial::services::physics::in_physics;
    #[doc(hidden)]
    pub mod in_services;
    #[doc(hidden)]
    pub use crate::scene::services::physics::in_world;
    #[allow(unused_imports)]
    pub(crate) use crate::in_engine::{Engine, State};
    #[allow(unused_imports)]
    pub(crate) use crate::services::physics::in_engine::{Groups, charge_on};
    #[allow(unused_imports)]
    pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::services::physics::in_kinds::{MAX_GROUPS, Owner, Registry, Snapshot};
    #[allow(unused_imports)]
    pub(crate) use crate::dispatch::services::physics::in_services::{apply_model_snapshot, cloned, sent_models};
}
#[doc(hidden)]
pub mod players;
pub mod query;
#[doc(hidden)]
pub mod collections;
#[doc(hidden)]
pub mod reflection_data;
pub mod settings;
pub mod starting;
pub mod studio_view;
pub mod teams;
#[doc(hidden)]
pub mod tools;
pub mod tween {
    #[doc(hidden)]
    pub use crate::members::services::tween::in_anim;
    #[doc(hidden)]
    pub use r_engine_kinds::services::tween::in_kinds;
    #[allow(unused_imports)]
    pub(crate) use crate::members::services::tween::in_anim::cast_name;
}

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::luau::prelude::*;
use rbx_dom_weak::types as dom;
use rustc_hash::FxHashSet;

use super::{
    ClassId, Engine, InstanceId, K, NameId, Reflection, State, dom::flags, instance as core,
    lua::{
        Flow, convert, instance::{fire_immediate_costing, set_property},
        raise, values,
    },
    scheduler::Phase, value::{Str, Value},
};

#[doc(hidden)]
pub use r_engine_luacore::services::in_luacore;
#[doc(hidden)]
pub use r_engine_kinds::services::in_kinds;
#[doc(hidden)]
pub use crate::services::in_engine;
#[doc(hidden)]
pub use crate::runtime::services::in_script;
#[doc(hidden)]
pub use crate::members::services::in_anim;
pub(crate) use in_luacore::udim2_text;
use in_kinds::{CORE_SWITCHES, ChatChange, TOPBAR_START};
pub use in_kinds::{CoreGuiSwitches, GamepadBrand, TopBar, topbar_band_start};
use in_engine::{held_elsewhere, service_under, tag_event};
pub use in_engine::{Behaviors, CollectionState, GetterFn, Method, MethodFn, SetterFn, find_service, getter, in_data_model, note_tag, tag_added};
#[doc(hidden)]
pub use in_engine::HELD_ELSEWHERE_CALLS;
pub use in_script::{cast_name, connected};
pub use in_anim::FIRST;
pub use in_anim::{StringParam, cast_strings, method, strings};

/// The descendants of `root` with `tag`, in GetDescendants' order: those of the tag's holders
/// that are still alive, tagged and below `root`, ordered by their place in the tree.
pub fn tagged_below(state: &mut State, root: InstanceId, tag: &Str) -> Vec<InstanceId> {
    let Some(holders) = state.collection.holders.get_mut(tag) else { return Vec::new() };
    let dom = &state.dom;
    holders.retain(|&id| dom.get(id).is_some_and(|instance| instance.cold().tags.contains(tag)));
    let mut seen = rustc_hash::FxHashSet::default();
    let mut found: Vec<(Vec<u32>, InstanceId)> = holders
        .iter()
        .filter(|&&id| seen.insert(id))
        .filter_map(|&id| {
            // (the child's place at each level from `root` down, which grows along its parent's children: preorder is their order)
            let mut path = Vec::new();
            let mut node = id;
            while node != root {
                let parent = dom.at(node).parent?;
                path.push(dom.sibling_place(node));
                node = parent;
            }
            path.reverse();
            (!path.is_empty()).then_some((path, id))
        })
        .collect();
    crate::dispatch::sort::ord(&mut found);
    found.into_iter().map(|(_, id)| id).collect()
}

/// The tags whose CollectionService signal for instances entering the DataModel (`entering`: GetInstanceAddedSignal) or leaving
/// it (GetInstanceRemovedSignal) has a connection
pub fn listened_tags(state: &State, entering: bool) -> Vec<Str> {
    state
        .collection
        .tags
        .iter()
        .filter(|&(_, &(added, removed))| state.signals.has_handlers(if entering { added } else { removed }))
        .map(|(tag, _)| tag.clone())
        .collect()
}

/// A subtree entered (`entered`) or is about to leave the DataModel: its tagged instances fire
/// their tags' added / removed signals, and CollectionService's TagAdded (TagRemoved) each tag no instance outside it in the
/// DataModel holds ([`tag_event`]), the first before the instances' signals, the second after.
pub fn subtree_moved(state: &mut State, root: InstanceId, entered: bool) {
    let event = tag_event(state, entered);
    if state.collection.tags.is_empty() && event.is_none() {
        return;
    }
    let mut nodes = vec![root];
    nodes.extend(state.dom.descendants(root));
    let mut first: Vec<Str> = Vec::new();
    if let Some(signal) = event {
        let mut seen: FxHashSet<&[u8]> = FxHashSet::default();
        for &node in &nodes {
            for tag in &state.dom.at(node).cold().tags {
                if seen.insert(tag.as_bytes()) && !held_elsewhere(state, tag, |holder| holder != root && !state.dom.is_descendant_of(holder, root)) {
                    first.push(tag.clone());
                }
            }
        }
        drop(seen);
        if entered {
            for tag in &first {
                core::fire(state, signal, vec![Value::String(tag.clone())]);
            }
        }
    }
    for node in nodes {
        if state.dom.at(node).cold().tags.is_empty() {
            continue;
        }
        for tag in state.dom.at(node).cold().tags.clone() {
            if let Some(&(added, removed)) = state.collection.tags.get(&tag) {
                core::fire(state, if entered { added } else { removed }, vec![Value::Instance(node)]);
            }
        }
    }
    if let (Some(signal), false) = (event, entered) {
        for tag in first {
            core::fire(state, signal, vec![Value::String(tag)]);
        }
    }
}

/// Hooks.TagRemoved: GetInstanceRemovedSignal fires for instances in the DataModel (then TagRemoved, [`tag_event`]).
pub fn tag_removed(state: &mut State, id: InstanceId, tag: &Str) {
    if !in_data_model(state, id) {
        return;
    }
    if let Some(&(_, removed)) = state.collection.tags.get(tag) {
        core::fire(state, removed, vec![Value::Instance(id)]);
    }
    if let Some(signal) = tag_event(state, false)
        && !held_elsewhere(state, tag, |_| true)
    {
        core::fire(state, signal, vec![Value::String(tag.clone())]);
    }
}

#[doc(hidden)]
pub fn class(reflection: &Reflection, name: &str) -> Option<ClassId> {
    reflection.class_id(name)
}

#[doc(hidden)]
pub fn name(reflection: &Reflection, name: &str) -> Option<NameId> {
    reflection.name_id(name)
}

/// [`FIRST`] of a method that yields: cast without the warning
#[doc(hidden)]
pub const QUIET_FIRST: &[StringParam] = &[StringParam::quiet(1)];

#[doc(hidden)]
pub fn constant(value: impl Fn(&Lua) -> LuaResult<LuaValue> + 'static) -> MethodFn {
    Rc::new(move |lua, _, _, _| Ok(values([value(lua)?])))
}

#[doc(hidden)]
pub fn string_value(lua: &Lua, text: &str) -> LuaResult<LuaValue> {
    Ok(LuaValue::String(lua.create_string(text)?))
}

/// Services Roblox keeps for its own scripts: a script's `game:GetService` answers nil for them, with no error (Studio 0.747,
/// a play session's client and server at script identity 2 and a client at identity 4, the command bar's:
/// tools/parity/probes/core_services.luau). At identity 2 CoreGui, StudioService and ScriptEditorService are nil as well, and a
/// server refuses NetworkClient; the edit run context answers those as identity 4 does, since edit-mode code that Studio runs as a
/// plugin parents its previews to CoreGui (a play run's scripts get nil for them: [`HIDDEN_SERVICES`]).
pub const ROBLOX_ONLY_SERVICES: &[&str] = &[
    "AppStorageService",
    "CSGDictionaryService",
    "CorePackages",
    "CoreScriptSyncService",
    "PluginGuiService",
    "RobloxPluginGuiService",
    "RobloxReplicatedStorage",
];

/// The services a game script's GetService and FindService answer nil for in a play run, a playing client's and a server's alike,
/// making nothing (measured in Roblox 0.747, script identity 2: GetService, FindService, FindFirstChildOfClass and an index of
/// every service class data/reflection.json, data/reflection-security.json and rbx-dom's database name, two sessions each side;
/// tools/parity/probes/service_access.luau): the services Roblox keeps for its own scripts, Studio and plugins, whatever their
/// permits say, CoreGui among them. A client also answers nil for ClusterPacketCache, a server's. A Studio play test holds some of them
/// where every script gets them ([`studio_shows`]). Sorted (binary search). The edit
/// run context (a plugin's code) keeps what it had: [`ROBLOX_ONLY_SERVICES`] nil, the rest made (CoreGui too: r-interface mounts an
/// edit run's stories there, and a play run's in the local player's PlayerGui). Studio's own code in a play run (`--identity 4` or `5`) gets
/// some of them, which game code then still does not see: studio_view.rs.
pub const HIDDEN_SERVICES: &[&str] = &[
    "AccountService", "AchievementService", "ActivityHistoryEventService", "AnimatedImageService",
    "AnimationFromVideoCreatorStudioService", "AnnotationsService", "AppAgeSignalsService", "AppLifecycleObserverService",
    "AppRatingPromptService", "AppStorageService", "AppUpdateService", "AssetCounterService", "AssetImportService",
    "AssetManagerService", "AssetQualityService", "AudioFocusService", "AuroraScriptService", "AuroraService", "AvatarChatService",
    "AvatarImportService", "AvatarSettings", "BackendReplicatedStorage", "BackendServerScriptService", "BackendServerStorage",
    "BranchService", "BugReporterService", "CSGDictionaryService", "CacheableContentProvider", "CallingService", "CalloutService",
    "ChangeHistoryStreamingService", "ClientStorageService", "CloudCRUDService", "CloudClientService", "CloudExecutionService",
    "CollaboratorsService", "ConfigureServerService", "ConnectivityService", "ControllerService", "CoreGui", "CorePackages",
    "CoreScriptDebuggingManagerHelper", "CoreScriptSyncService", "CreationDBService", "CrossDMScriptChangeListener",
    "DebuggablePluginWatcher", "DebuggerConnectionManager", "DebuggerManager", "DebuggerUIService", "DeferredAssetManagerService",
    "DesignFoundationsService", "DeviceDisplayService", "DeviceIdService", "DraftsService", "DraggerService", "EditableService",
    "EditorSourceService", "EventIngestService", "ExampleV2Service", "ExperienceAuthService", "ExperienceService",
    "ExperienceStateCaptureService", "ExperienceStateRecordingService", "ExplorerServiceVisibilityService", "ExternalIdentityService",
    "FaceAnimatorService", "FacialAgeEstimationService", "FacialAnimationRecordingService", "FacialAnimationStreamingServiceV2",
    "FileManagerService", "FileSyncReplicationService", "FlagStandService", "FlyweightService", "FriendsCallingService",
    "GameDownloaderService", "GongService", "HSRDataContentProvider", "HarmonyService", "HeatmapQueryService", "HeatmapService",
    "HiddenPlayerService", "Hopper", "ILegacyStudioBridge", "IXPService", "ImageScreenCaptureService", "InputReplayService",
    "InstanceFileSyncService", "IntentService", "InternalMessagingService", "InternalMessagingServiceVerifier", "InternalSyncService",
    "LanguageService", "LegacyStudioBridge", "LinkingService", "LiveScriptingService", "LiveSyncService", "LocalStorageService",
    "LodDataService", "LogReporterService", "LoginService", "LuaWebService", "LuauExpressionService", "LuauScriptAnalyzerService",
    "MLModelDeliveryService", "MaterialGenerationService", "MeshContentProvider", "MessageBusService", "MetaBreakpointManager",
    "ModelInfoService", "NonReplicatedCSGDictionaryService", "OmniRecommendationsService", "PackageUIService", "PartyEmulatorService",
    "PerformanceControlService", "PinShortcutService", "PlaceAssetIdsService", "PlaceSettings", "PlaceStatsService",
    "PlatformCloudStorageService", "PlatformFriendsService", "PlatformLibraries", "PlayerEmulatorService", "PlayerHydrationService",
    "PluginConnectionService", "PluginDebugService", "PluginGuiService", "PluginPolicyService", "ProceduralBehaviorSchedulerService",
    "ProcessInstancePhysicsService", "ProjectService", "RbxAnalyticsService", "RemoteCursorService", "RemoteDebuggerServer",
    "RequestOrchestratorService", "RibbonNotificationService", "RobloxPluginGuiService", "RobloxReplicatedStorage",
    "RobloxServerStorage", "RolloutValidationService", "RomarkRbxAnalyticsService", "RomarkService", "RtMessagingService",
    "RuntimeContentService", "RuntimeScriptService", "SafetyService", "ScriptChangeService", "ScriptCloneWatcher",
    "ScriptCloneWatcherHelper", "ScriptCommitService", "ScriptDebuggerService", "ScriptEditorService", "ScriptRegistrationService",
    "ScriptScannerService", "SerializationService", "SessionService", "SlimAnimationReplicationService", "SlimDebugSettings",
    "SlimReplicationService", "SlimService", "SmoothVoxelsUpgraderService", "SolidModelContentProvider", "SoundShimService",
    "SpawnerService", "StartPageService", "StopWatchReporter", "StudioAssetService", "StudioCameraService", "StudioCaptureService",
    "StudioData", "StudioDeviceEmulatorService", "StudioDeviceSimulatorService", "StudioPublishService",
    "StudioScriptDebugEventListener", "StudioSdkService", "StudioService", "StudioUserService", "StudioWidgetsService",
    "SystemThemeService", "TeamCreateData", "TeamCreatePublishService", "TeamCreateService", "TelemetryService",
    "TemporaryCageMeshProvider", "TemporaryScriptService", "TestCoordinatorService", "TextureGenerationService",
    "ThirdPartyUserService", "ToastNotificationService", "TracerService", "TutorialService", "UGCAvatarService",
    "UnvalidatedAssetService", "UserStorageService", "VersionControlService", "WebSocketService", "WebViewService",
    "WindowProtocolService", "WrapContentProvider",
];

/// Of [`HIDDEN_SERVICES`], those an index of the DataModel (`game.CorePackages`) reads as nil on both sides, where any other name no
/// child has raises "is not a valid member of DataModel" ([`HIDDEN_CHILDREN_CLIENT`]: a client's alone; a server alone also reads
/// InternalMessagingService so). An unmodified Studio 0.751 play test, two sessions of each side: tools/parity/probes/service_access.luau.
/// Sorted.
const HIDDEN_CHILDREN: &[&str] = &[
    "AppStorageService", "AssetImportService", "AssetManagerService", "AssetQualityService", "AvatarChatService", "AvatarSettings",
    "CSGDictionaryService", "CollaboratorsService", "CoreGui", "CorePackages", "CrossDMScriptChangeListener",
    "DebuggerConnectionManager", "DebuggerManager", "DraggerService", "EditableService", "ExperienceAuthService",
    "ExplorerServiceVisibilityService", "HeatmapService", "IXPService", "LegacyStudioBridge", "LodDataService",
    "LuauScriptAnalyzerService", "MaterialGenerationService", "MessageBusService", "NonReplicatedCSGDictionaryService",
    "PlaceSettings", "PlaceStatsService", "PlatformLibraries", "PlayerEmulatorService", "PlayerHydrationService",
    "PluginConnectionService", "PluginGuiService", "RbxAnalyticsService", "RobloxPluginGuiService", "RobloxReplicatedStorage",
    "RobloxServerStorage", "RuntimeContentService", "RuntimeScriptService", "SafetyService", "ScriptChangeService",
    "ScriptCloneWatcherHelper", "ScriptDebuggerService", "ScriptEditorService", "ScriptRegistrationService",
    "SlimAnimationReplicationService", "SlimReplicationService", "StudioAssetService", "StudioCaptureService", "StudioData",
    "StudioDeviceEmulatorService", "StudioDeviceSimulatorService", "StudioPublishService", "StudioSdkService", "StudioService",
    "StudioWidgetsService", "TeamCreateService", "TelemetryService", "TemporaryScriptService", "TutorialService",
];

/// [`HIDDEN_CHILDREN`] a client alone reads as nil (the same recording). Sorted.
const HIDDEN_CHILDREN_CLIENT: &[&str] = &[
    "AchievementService", "AppLifecycleObserverService", "AudioFocusService", "CloudClientService", "DeferredAssetManagerService",
    "EventIngestService", "ExperienceService", "ExperienceStateCaptureService", "FaceAnimatorService", "FacialAgeEstimationService",
    "HarmonyService", "LanguageService", "LinkingService", "PlatformCloudStorageService", "PlatformFriendsService",
    "RtMessagingService", "SessionService", "TemporaryCageMeshProvider", "WebViewService",
];

/// Whether a Studio play test's side holds `name`, one of [`HIDDEN_SERVICES`], where every script gets it: what it starts with
/// (starting.rs `studio_starts`: LuaWebService, SerializationService...), and a client's ControllerService, which starting_tree's
/// listing of a fresh client does not have yet (unmodified Studio 0.751, two sessions of each side: service_access.luau).
fn studio_shows(engine: &Engine, name: &str) -> bool {
    let (server, studio) = (engine.options.server(), engine.options.studio);
    !engine.options.edit_mode() && studio && (starting::studio_starts(name, server, studio) || (!server && name == "ControllerService"))
}

/// Whether a game script's GetService or FindService of `name` answers nil in this run: [`HIDDEN_SERVICES`] in a play run and in an
/// edit run given `--identity 2` (a game script's code: Options::edit_plugin), and in any run a name of them r-engine knows no class of
/// (the client knows every one; r-engine would raise "is not a valid Service name") or only a bare one of (reflection.rs
/// `TOOL_SERVICES`: what an edit session's code gets of those isn't measured).
#[doc(hidden)]
pub fn hidden_service(engine: &Engine, name: &str) -> bool {
    if HIDDEN_SERVICES.binary_search(&name).is_err() {
        return !engine.options.edit_mode() && !engine.options.server() && name == "ClusterPacketCache";
    }
    // (a server's SpawnerService once its first character load made it, a client's once its character loaded on a SpawnLocation:
    // players.rs make_spawner)
    if (name == "SpawnerService" && players::spawner_made(&engine.state.borrow())) || studio_shows(engine, name) {
        return false;
    }
    !engine.options.edit_plugin() || engine.reflection.class_id(name).is_none() || crate::dispatch::reflection::TOOL_SERVICES.contains(&name)
}

/// What a game script's GetService raises in a play run for a service its side lacks and may not make (measured likewise): a client's
/// NetworkServer, a server's NetworkClient.
#[doc(hidden)]
pub fn refused_service(engine: &Engine, name: &str) -> Option<&'static str> {
    if engine.options.edit_mode() {
        return None;
    }
    match name {
        "NetworkServer" if !engine.options.server() => Some("The current thread cannot create 'NetworkServer' (lacking capability RobloxEngine)"),
        "NetworkClient" if engine.options.server() => Some("The current thread cannot create 'NetworkClient' (lacking capability Plugin)"),
        _ => None,
    }
}

/// Whether the DataModel of a play run holds `name` from the start (starting.rs's lists). r-engine makes each the first time a script
/// asks, or all of them when one lists or searches the DataModel's children: FindService and an index find them as a client does
/// (measured likewise: FindService before any GetService answers each).
#[doc(hidden)]
pub fn starting_service(engine: &Engine, name: &str) -> bool {
    !engine.options.edit_mode()
        && !starting::on_demand(engine, name)
        && (starting::side_holds_service(name, engine.options.server(), engine.options.studio) || studio_shows(engine, name))
}

/// An index of the DataModel `game` by `name` that names no member or child: nil for a hidden service the client holds
/// ([`HIDDEN_CHILDREN`]), a starting service made and answered ([`starting_service`]; one whose instance name is its class's), else
/// None (the index raises).
pub fn data_model_child(engine: &Engine, game: InstanceId, name: &[u8], hidden: Option<&[InstanceId]>) -> Result<Option<Option<InstanceId>>, Flow> {
    if engine.options.edit_mode() || Some(engine.state.borrow().dom.at(game).class) != engine.reflection.class_id("DataModel") {
        return Ok(None);
    }
    let Ok(name) = std::str::from_utf8(name) else { return Ok(None) };
    let side_alone = if engine.options.server() { name == "InternalMessagingService" } else { HIDDEN_CHILDREN_CLIENT.binary_search(&name).is_ok() };
    if side_alone || HIDDEN_CHILDREN.binary_search(&name).is_ok() {
        return Ok(Some(None));
    }
    // (one Studio's own code made, which the running code does not see: nil, as a client answers a game script: studio_view.rs)
    if let Some(hidden) = hidden {
        let state = engine.state.borrow();
        if hidden.iter().any(|&service| state.dom.at(service).name.as_bytes() == name.as_bytes()) {
            return Ok(Some(None));
        }
    }
    let named = starting::studio_start_name(name, engine.options.server()) == name && !matches!(name, "RunService" | "ScriptContext" | "TeleportService");
    if named && starting_service(engine, name) {
        return Ok(Some(Some(get_service(engine, game, name)?)));
    }
    Ok(None)
}

/// Whether GetService of `name` makes nothing new (starting.rs `holds_service`). Edit mode holds none of what only a play test starts
/// with, the place's ServerStorage aside.
fn held_from_start(engine: &Engine, name: &str) -> bool {
    let (server, studio) = (engine.options.server(), engine.options.studio);
    if engine.options.edit_mode() {
        return starting::holds_service(name, server, false) || (!server && studio && name == "ServerStorage");
    }
    !starting::on_demand(engine, name) && (starting::holds_service(name, server, studio) || studio_shows(engine, name))
}

/// GetService: the existing service child, or a new one (named, parented without events and
/// parent-locked).
pub fn get_service(engine: &Engine, game: InstanceId, service_name: &str) -> Result<InstanceId, Flow> {
    if let Some(found) = find_service(engine, game, service_name) {
        return Ok(found);
    }
    make_service(engine, game, service_name, true)
}

/// A new service of the DataModel (named, parented without events and parent-locked), firing the DataModel's ServiceAdded when
/// `announce` and the side does not hold it from the start
pub(crate) fn make_service(engine: &Engine, game: InstanceId, service_name: &str, announce: bool) -> Result<InstanceId, Flow> {
    let reflection = &engine.reflection;
    let mut state = engine.state.borrow_mut();
    let Some(class) = reflection.class_id(service_name).filter(|&c| reflection.class(c).service) else {
        return raise(format!("'{service_name}' is not a valid Service name"));
    };
    // (one a Studio play test holds from the start has its name there: starting.rs)
    let starts = !engine.options.edit_mode() && starting::studio_starts(service_name, engine.options.server(), engine.options.studio);
    let service = core::create_named(&mut state, reflection, class, if starts { starting::studio_start_name(service_name, engine.options.server()) } else { service_instance_name(service_name) });
    place_service(&mut state, reflection, game, service, service_name);
    // (the DataModel's ServiceAdded for a service a client or a server makes when a script first gets it, not for those it holds
    // from the start: starting.rs)
    if announce
        && Some(state.dom.at(game).class) == reflection.class_id("DataModel")
        && !held_from_start(engine, service_name)
        && let Some(added) = reflection.name_id("ServiceAdded")
    {
        core::fire_event(&mut state, game, added, vec![Value::Instance(service)]);
    }
    Ok(service)
}

/// The name a service's instance has: Roblox's names that are not the class's, which scripts index (`game["Run Service"]`,
/// `UserSettings().GameSettings`; Studio 0.748: Run Service, Script Context and Teleport Service are the DataModel's services there
/// from the start named otherwise; a playing client and a server name the PathfindingService GetService makes "Instance", measured,
/// 0.747, tools/parity/probes/events_fired.luau; those a Studio 0.751 play test holds from the start are named as
/// starting.rs `studio_start_name` says)
fn service_instance_name(service_name: &str) -> &str {
    match service_name {
        "RunService" => "Run Service",
        "ScriptContext" => "Script Context",
        "TeleportService" => "Teleport Service",
        "UserGameSettings" => "GameSettings",
        // (and these, measured likewise: tools/parity/probes/service_access.luau)
        "PathfindingService" | "AnimationFromVideoCreatorService" | "AssetDeliveryProxy" | "IncrementalPatchBuilder" | "InstanceRegistryService"
        | "IntegrityService" | "PackageService" | "PublishService" | "ServiceVisibilityService" | "StartupMessageService" | "StudioTestService"
        | "TraceRouteService" | "VideoScreenCaptureService" | "VirtualUser" | "VisibilityCheckDispatcher" => "Instance",
        other => other,
    }
}

/// A service just made goes into its root: its starting values, its place and lock, and what it holds from the start (starting.rs)
fn place_service(state: &mut crate::dispatch::State, reflection: &Reflection, game: InstanceId, service: InstanceId, service_name: &str) {
    for &(class_name, property, value) in SERVICE_VALUES {
        if class_name == service_name
            && let Some(name) = reflection.name_id(property)
        {
            core::raw_set_silent(state, reflection, service, name, Value::Number(value));
        }
    }
    for &(class_name, property, value) in SERVICE_FLAGS {
        if class_name == service_name
            && let Some(name) = reflection.name_id(property)
        {
            core::raw_set_silent(state, reflection, service, name, Value::Bool(value));
        }
    }
    state.dom.attach(service, game);
    state.dom.at_mut(service).set_flag(flags::PARENT_LOCKED, true);
    state.starting.note(service, service_name);
}

/// What a playing client's services hold from the start where neither the dump nor rbx-dom gives a default (a service
/// has none, and rbx-dom leaves UserGameSettings' numbers out, so they read 0): the mouse and gamepad sensitivities read 1
/// (measured in a 0.747 client: tools/parity/probes/settings.luau; the settings file it read holds 1 for both sensitivities).
const SERVICE_VALUES: &[(&str, &str, f64)] = &[
    ("UserGameSettings", "MouseSensitivity", 1.0),
    ("UserGameSettings", "GamepadCameraSensitivity", 1.0),
    ("UserInputService", "MouseDeltaSensitivity", 1.0),
];
/// [`SERVICE_VALUES`]' flags: GuiService.TouchControlsEnabled reads true on a 0.747 playing client (headless, touch and rendered
/// desktop alike) and its server, where the dump's default is false; a write takes a value's truth (0 and "" are true, nil false)
/// and fires Changed and its signal only when it changes it (tools/parity/probes/gui_screen.luau).
const SERVICE_FLAGS: &[(&str, &str, bool)] = &[
    ("GuiService", "TouchControlsEnabled", true),
    // Studio 0.747, keyboard-and-mouse and gamepad clients and server (engine_data_methods). Store these so the
    // selection setter and property change comparisons see the same initial values as scripts.
    ("GuiService", "GuiNavigationEnabled", true),
    ("GuiService", "AutoSelectGuiEnabled", true),
    // (the one service that is not Archivable: starting.rs's measurements)
    ("JointsService", "Archivable", false),
];

/// A UserSettings object (outside the DataModel, as in Roblox): `UserSettings()` makes it on its first
/// call and returns it from then on. None when the reflection has no UserSettings class.
pub fn user_settings(engine: &Engine) -> Option<InstanceId> {
    let class = engine.reflection.class_id("UserSettings")?;
    let id = {
        let mut state = engine.state.borrow_mut();
        // named as in Roblox (Studio 0.748: UserSettings().Name, tostring and GetFullName are "GlobalBasicSettings")
        let id = core::create_named(&mut state, &engine.reflection, class, "GlobalBasicSettings");
        state.dom.at_mut(id).set_flag(flags::PARENT_LOCKED, true);
        state.dom.pin(id);
        id
    };
    // GameSettings is there from the start: scripts read `UserSettings().GameSettings` (Roblox's own
    // PlayerModule among them) before any GetService
    let settings = get_service(engine, id, "UserGameSettings").ok();
    engine.state.borrow_mut().humanoids.user_settings = settings;
    Some(id)
}

/// The DataModel's service of the class, for a caller that holds the state
#[doc(hidden)]
pub fn service_in(engine: &Engine, state: &State, service_name: &str) -> Option<InstanceId> {
    service_under(engine, state, state.collection.game?, service_name)
}

#[doc(hidden)]
pub struct RenderStep {
    #[doc(hidden)]
    pub name: String,
    #[doc(hidden)]
    pub priority: i32,
    #[doc(hidden)]
    pub callback: LuaFunction,
    /// The thread that bound it: its calls take its memory category, and its owner tag and globals when it is a script's
    /// ([`binding_thread`])
    #[doc(hidden)]
    pub binder: Option<LuaThread>,
    /// Cleared on removal so an in-flight `Phase::RenderStep` skips unbound steps in O(1) without rescanning `list`
    #[doc(hidden)]
    pub live: Cell<bool>,
}

#[derive(Default)]
#[doc(hidden)]
pub struct RenderSteps {
    /// Kept sorted by `priority` (equal priorities in bind order)
    #[doc(hidden)]
    pub list: Vec<Rc<RenderStep>>,
    /// Reusable immutable snapshot for `Phase::RenderStep`, cleared on bind/unbind so dead closures are not retained and
    /// rebuilt lazily before the next dispatch (0 allocs on unchanged frames)
    #[doc(hidden)]
    pub snapshot: Option<Rc<[Rc<RenderStep>]>>,
    /// The bindings' idle thread, shared with the step bindings ([`binding_thread`])
    #[doc(hidden)]
    pub idle: IdleThread,
}

impl RenderSteps {
    #[doc(hidden)]
    pub fn bind(&mut self, name: String, priority: i32, callback: LuaFunction, binder: Option<LuaThread>) {
        let at = self.list.partition_point(|step| step.priority <= priority);
        self.list.insert(at, Rc::new(RenderStep { name, priority, callback, binder, live: Cell::new(true) }));
        self.snapshot = None;
    }

    #[doc(hidden)]
    pub fn unbind(&mut self, name: &str) -> usize {
        let before = self.list.len();
        self.list.retain(|step| {
            if step.name == name {
                step.live.set(false);
                false
            } else {
                true
            }
        });
        let removed = before - self.list.len();
        if removed > 0 {
            self.snapshot = None;
        }
        removed
    }

    #[doc(hidden)]
    pub fn snapshot(&mut self) -> Option<Rc<[Rc<RenderStep>]>> {
        if self.list.is_empty() {
            return None;
        }
        Some(self.snapshot.get_or_insert_with(|| Rc::from(self.list.as_slice())).clone())
    }
}

/// The thread the last serial RunService binding returned on, which the next serial binding takes: BindToRenderStep's,
/// BindToSimulation's and BindToAnimation's share it ([`binding_thread`])
#[doc(hidden)]
pub type IdleThread = Rc<RefCell<Option<LuaThread>>>;

/// The thread a RunService binding's call runs on, as a client's and a server's (measured, 0.747: tools/parity/probes/
/// render_step_threads.luau): the thread the last call of any binding (BindToRenderStep's, BindToSimulation's, any function's)
/// returned on, when it returned, whatever its run left on it (a task.delay's state); else a new one, with its binder's script
/// globals and owner tag (scripts.rs). A call that yields or raises gives its thread up for good. Either way the call runs with
/// the memory category its own binder has then. A BindableFunction's callback has threads of its own (lua/bindable.rs).
#[doc(hidden)]
pub fn binding_thread(lua: &Lua, idle: &RefCell<Option<LuaThread>>, callback: &LuaFunction, binder: Option<&LuaThread>) -> LuaResult<LuaThread> {
    let kept = idle.borrow_mut().take();
    let thread = match kept {
        Some(thread) if crate::dispatch::lua::globals::reuse_thread(lua, &thread, callback) => thread,
        _ => {
            let thread = lua.create_thread(callback)?;
            crate::dispatch::scripts::adopt_if(lua, &thread, binder.filter(|binder| crate::dispatch::scripts::scripted(binder)));
            thread
        }
    };
    crate::dispatch::lua::globals::memory_category_from(lua, &thread, binder);
    Ok(thread)
}

/// A live binding can still get a thread belonging to a stopped script. Book only actual dispatches,
/// checking the chosen thread (serial bindings share their idle thread), as we do for timers.
#[doc(hidden)]
pub fn resume_serial_binding(lua: &Lua, engine: &Rc<Engine>, thread: &LuaThread, args: LuaMultiValue) {
    if super::scheduler::can_resume(engine, thread) {
        super::scheduler::charge_dispatch_to(lua, engine, thread, crate::dispatch::cost::RENDER_STEP_DISPATCH, 0);
        super::scheduler::resume_ready(lua, engine, thread, args);
    }
}

/// After a binding's call on `thread`: one that returned is the idle thread now ([`binding_thread`])
#[doc(hidden)]
pub fn binding_ran(idle: &RefCell<Option<LuaThread>>, thread: LuaThread) {
    if matches!(thread.status(), Ok(crate::luau::ffi::LUA_COFIN)) {
        *idle.borrow_mut() = Some(thread);
    }
}

/// A RunService:BindToSimulation or BindToAnimation binding: its connection (Disconnect ends it), the steps between its calls
/// (StepFrequency: Hz60 every simulation step, Hz30 every second, ... Hz1 every sixtieth) and its priority.
#[doc(hidden)]
pub struct StepBinding {
    #[doc(hidden)]
    pub connection: crate::dispatch::signal::ConnectionId,
    #[doc(hidden)]
    pub callback: LuaFunction,
    #[doc(hidden)]
    pub every: u32,
    #[doc(hidden)]
    pub priority: i32,
    /// The thread that bound it, as a render step's ([`RenderStep`])
    #[doc(hidden)]
    pub binder: Option<LuaThread>,
}

/// The step bindings of a frame's simulation step (measured in a 0.747 playing client: tools/parity/probes/engine_data_methods.luau
/// and two exploratory sessions): after PreSimulation's handlers and the deferred work they left, the animation bindings due this
/// step, the deferred work they left, then the simulation bindings due, ascending priority and of one priority in bind order (a
/// priority 1 before the default 2000, 3000 after), and their deferred work; each called with its frequency's step time (1/60 s
/// a step: 0.0167, 0.0333, 0.0667 printed) and nothing more. The steps are the simulation's 60 a second whatever the frame rate
/// ([`steps_due`]). Which steps a Hz30 binding takes is a client's own (it varied by session); r-engine takes the steps whose count
/// since the run began is a multiple of the frequency's. Not measured: where the event's parallel point falls against them
/// (r-engine: before).
#[derive(Default)]
#[doc(hidden)]
pub struct StepBindings {
    #[doc(hidden)]
    pub animation: Vec<Rc<StepBinding>>,
    #[doc(hidden)]
    pub animation_snapshot: Rc<[Rc<StepBinding>]>,
    #[doc(hidden)]
    pub simulation: Vec<Rc<StepBinding>>,
    #[doc(hidden)]
    pub simulation_snapshot: Rc<[Rc<StepBinding>]>,
    #[doc(hidden)]
    pub steps: u64,
    /// The bindings' idle thread, shared with the render steps ([`binding_thread`])
    #[doc(hidden)]
    pub idle: IdleThread,
}

/// The simulation steps bindings have had once the game's time is `now`: 60 a second ("The Roblox simulation pipeline runs at
/// 60 Hz", StepFrequency; a binding runs "at a fixed frequency which is independent of the frame rate", BindToSimulation: Roblox's
/// reference). A Studio play test at 240 frames a second runs a Hz60 binding on one frame in four (0.751, a server:
/// tools/parity/probes/engine_data_methods.luau), and a frame of 1/30 s holds two steps.
#[doc(hidden)]
pub fn steps_due(now: f64) -> u64 {
    // (a frame's time summed from its steps may fall a rounding short of the step it ends on)
    (now * 60.0 + 1e-6).floor() as u64
}

#[doc(hidden)]
pub fn run_step_bindings(lua: &Lua, engine: &Rc<Engine>, bindings: &Rc<RefCell<StepBindings>>, animation: bool) -> LuaResult<()> {
    let (snapshot, split, steps, idle) = {
        let mut guard = bindings.borrow_mut();
        let all = &mut *guard;
        let steps = all.steps;
        let (list, snap) = if animation {
            (&mut all.animation, &mut all.animation_snapshot)
        } else {
            (&mut all.simulation, &mut all.simulation_snapshot)
        };
        if list.is_empty() {
            return Ok(());
        }
        let state = engine.state.borrow();
        let before = list.len();
        list.retain(|binding| state.signals.is_connected(binding.connection));
        if list.len() != before {
            *snap = Rc::from(list.as_slice());
        }
        if snap.is_empty() {
            return Ok(());
        }
        let split = snap.partition_point(|step| !state.signals.is_parallel(step.connection));
        (snap.clone(), split, steps, all.idle.clone())
    };
    let (serial, parallel) = snapshot.split_at(split);
    let prepare = |binding: &StepBinding, idle: &RefCell<Option<LuaThread>>| -> LuaResult<_> {
        let delta = f64::from(binding.every) / 60.0;
        let thread = binding_thread(lua, idle, &binding.callback, binding.binder.as_ref())?;
        Ok((thread, LuaMultiValue::from_iter([LuaValue::Number(delta)])))
    };
    let mut ran_any = false;
    for binding in serial {
        if steps % u64::from(binding.every) != 0 {
            continue;
        }
        ran_any = true;
        let (thread, args) = prepare(binding, &idle)?;
        {
            let _scope = crate::runtime::lua::simulation::enter(engine);
            resume_serial_binding(lua, engine, &thread, args);
        }
        binding_ran(&idle, thread);
    }
    // A serial binding can disconnect an Actor binding before its turn. Give each due callback its own
    // thread with the binder's globals and owner, never the idle thread of another VM. Finish all switches
    // between parallel and serial execution here, before deferred work and before the next fixed phase.
    let mut threads = Vec::new();
    for binding in parallel {
        if steps % u64::from(binding.every) != 0 {
            continue;
        }
        {
            let mut state = engine.state.borrow_mut();
            if !state.signals.is_connected(binding.connection) || !crate::dispatch::scripts::handler_may_run(&mut state, binding.connection) {
                continue;
            }
        }
        let (thread, args) = prepare(binding, &RefCell::default())?;
        super::scheduler::charge_dispatch_to(lua, engine, &thread, crate::dispatch::cost::RENDER_STEP_DISPATCH, 0);
        threads.push((thread, args));
    }
    if !threads.is_empty() {
        let _scope = crate::runtime::lua::simulation::enter(engine);
        crate::dispatch::lua::actors::parallel_phase(lua, engine, threads);
        ran_any = true;
    }
    if ran_any {
        super::scheduler::flush_deferred(lua, engine)?;
    }
    Ok(())
}

/// Workspace.DistributedGameTime from now on: a script's write, or the game time a simulation step gives it. Changed and the
/// property's own signal fire when the value changes and `signal` asks for them (a script's write, a server's step).
#[doc(hidden)]
pub fn set_game_time(engine: &Engine, workspace: InstanceId, time: f64, signal: bool) {
    let mut state = engine.state.borrow_mut();
    let old = state.sched.game_time.unwrap_or_else(|| state.sched.time());
    state.sched.game_time = Some(time);
    if signal && old.to_bits() != time.to_bits() {
        core::fire_computed_changed(&mut state, &engine.reflection, workspace, K::DistributedGameTime as NameId);
    }
}

/// Whether none of RunService's `events` has a handler (a connection or a waiting thread)
#[doc(hidden)]
pub fn frame_events_idle(engine: &Engine, events: &[NameId]) -> bool {
    let state = engine.state.borrow();
    let Some(signals) = run_service_in(&state, engine.world().game).and_then(|run_service| state.dom.at(run_service).cold().signals.as_deref()) else { return true };
    events.iter().filter_map(|&event| signals.event(event)).all(|signal| !state.signals.has_handlers(signal))
}

/// The band's start the frames after chat was turned off (frames counted from the call's)
const CHAT_OFF_STEPS: &[(u64, f64)] = &[(2, 138.0), (3, 135.0), (4, 128.0), (5, 125.0), (6, 123.0), (7, 122.0), (8, 121.0), (9, 120.0)];
/// ... and after it was turned back on
const CHAT_ON_STEPS: &[(u64, f64)] = &[(2, 145.0), (3, 148.0), (4, 155.0), (5, 158.0), (6, 160.0), (7, 161.0), (8, 162.0), (9, 163.0)];
const TOPBAR_START_NO_CHAT: f64 = 120.0;

/// Seconds from the render step that reads chat's switch to the band's last pixel. At 60 fps both switches settled on frame 23. In Studio 0.751
/// (parity/topbar_inset/2026-12-18-210718-b68e90, 240 fps cap) All settled on frames 71 and 81, Chat alone on 85 both times.
/// The recording has no per-frame deltas. Use the later observed frame for All, put the deadline halfway between the last
/// two samples, and interpolate by frame duration. The render step reading the switch counts as frame one, even when it
/// shares the calling Heartbeat's timestamp.
fn topbar_rest_delay(delta: f64, all: bool) -> f64 {
    let slow = 1.0 / 60.0;
    let fast = 1.0 / 240.0;
    let remaining = |frame: f64| frame - 1.0 - 0.5;
    let at_slow = remaining(23.0) * slow;
    let at_fast = remaining(if all { 81.0 } else { 85.0 }) * fast;
    at_fast + (at_slow - at_fast) * ((delta - fast) / (slow - fast)).clamp(0.0, 1.0)
}

/// Gives a playing client with a top-bar inset its bar ([`TopBar`]) and the frame step that moves its band.
#[doc(hidden)]
pub fn install_topbar(engine: &Rc<Engine>) {
    let Some(start) = topbar_band_start(&engine.options) else { return };
    let buttons = start > 0.0;
    let mut state = engine.state.borrow_mut();
    state.topbar = TopBar { shown: true, buttons, start, chat: true, ..TopBar::default() };
    state.sched.add_hook(Phase::PreRender, Rc::new(|_, engine, delta| step_topbar(engine, delta).map_err(|flow| match flow {
        Flow::Fail(error) => error,
        Flow::Error(error) => LuaError::message(error.message),
        _ => LuaError::message("the top bar's step"),
    })));
}

/// StarterGui:SetCoreGuiEnabled changed what is enabled: the bar reads chat's state at the next frame ([`TopBar`]).
#[doc(hidden)]
pub fn note_chat(engine: &Engine, enabled: bool, all: bool) {
    let mut state = engine.state.borrow_mut();
    let frame = state.sched.frame;
    let bar = &mut state.topbar;
    if !bar.shown || !bar.buttons || bar.asked.as_ref().map_or(bar.chat, |change| change.enabled) == enabled {
        return;
    }
    if frame == 0 {
        // (before the first frame: the bar is built with it)
        bar.chat = enabled;
        bar.start = if enabled { TOPBAR_START } else { TOPBAR_START_NO_CHAT };
        (bar.steps, bar.rest_at) = (None, None);
        let start = bar.start;
        drop(state);
        crate::dispatch::gui::layout::topbar_moved(engine, start);
        return;
    }
    bar.asked = Some(ChatChange { frame, enabled, all });
}

/// A frame's step of the top bar: it reads chat's state after a SetCoreGuiEnabled, and its band moves a step where one falls.
fn step_topbar(engine: &Rc<Engine>, delta: f64) -> Result<(), Flow> {
    let start = {
        let mut state = engine.state.borrow_mut();
        let (frame, now) = (state.sched.frame, state.sched.now);
        let bar = &mut state.topbar;
        if let Some(asked) = bar.asked.take()
            && asked.enabled != bar.chat
        {
            bar.chat = asked.enabled;
            bar.steps = Some((asked.frame, if bar.chat { CHAT_ON_STEPS } else { CHAT_OFF_STEPS }));
            bar.rest_at = bar.chat.then(|| now + topbar_rest_delay(delta, asked.all));
        }
        if bar.rest_at.is_some_and(|deadline| now >= deadline) {
            (bar.steps, bar.rest_at) = (None, None);
            bar.start = TOPBAR_START;
            TOPBAR_START
        } else {
            let Some((began, steps)) = bar.steps else { return Ok(()) };
            let at = frame.saturating_sub(began);
            if at >= steps.last().map_or(0, |&(n, _)| n) {
                bar.steps = None;
            }
            let Some(&(_, start)) = steps.iter().find(|&&(n, _)| n == at) else { return Ok(()) };
            bar.start = start;
            start
        }
    };
    crate::dispatch::gui::layout::topbar_moved(engine, start);
    let Some(inset_name) = engine.reflection.name_id("TopbarInset") else { return Ok(()) };
    // (the screen as it is now: a resized window's, world/camera.rs `resize_screen`)
    let profile = engine.profile();
    let device = &profile.device;
    let rect = dom::Rect::new(dom::Vector2::new(start as f32, 0.0), dom::Vector2::new(device.safe_size().0 as f32, device.topbar_inset() as f32));
    let gui = get_service(engine, engine.world().game, "GuiService")?;
    crate::dispatch::lua::instance::set_property(engine, gui, inset_name, Value::Rect(rect));
    Ok(())
}

/// UserInputService:GetImageForKeyCode for a KeyCode's name when no gamepad is connected (`GamepadEnabled` false, `gamepad` None):
/// measured via the public scripting API (`Enum.KeyCode:GetEnumItems()`) in a disposable Windows Studio session on 2026-12-22,
/// identical across all 292 items in Edit, Play client and Play server. Returns `None` when a connected gamepad brand is set
/// (unmeasured: the caller reports `missing` and answers the empty stand-in).
#[doc(hidden)]
pub fn key_image(name: &str, gamepad: Option<GamepadBrand>) -> Option<&'static str> {
    if gamepad.is_some() {
        return None;
    }
    Some(match name {
        "ButtonA" => "rbxasset://textures/ui/Controls/DefaultController/ButtonA@2x.png",
        "ButtonB" => "rbxasset://textures/ui/Controls/DefaultController/ButtonB@2x.png",
        "ButtonX" => "rbxasset://textures/ui/Controls/DefaultController/ButtonX@2x.png",
        "ButtonY" => "rbxasset://textures/ui/Controls/DefaultController/ButtonY@2x.png",
        "ButtonL1" => "rbxasset://textures/ui/Controls/DefaultController/ButtonL1@2x.png",
        "ButtonL2" => "rbxasset://textures/ui/Controls/DefaultController/ButtonL2@2x.png",
        "ButtonL3" => "rbxasset://textures/ui/Controls/DefaultController/ButtonL3@2x.png",
        "ButtonR1" => "rbxasset://textures/ui/Controls/DefaultController/ButtonR1@2x.png",
        "ButtonR2" => "rbxasset://textures/ui/Controls/DefaultController/ButtonR2@2x.png",
        "ButtonR3" => "rbxasset://textures/ui/Controls/DefaultController/ButtonR3@2x.png",
        "ButtonStart" => "rbxasset://textures/ui/Controls/DefaultController/ButtonStart@2x.png",
        "ButtonSelect" => "rbxasset://textures/ui/Controls/DefaultController/ButtonSelect@2x.png",
        "ButtonUp" => "rbxasset://textures/ui/Controls/DefaultController/ButtonUp@2x.png",
        "ButtonDown" => "rbxasset://textures/ui/Controls/DefaultController/ButtonDown@2x.png",
        "ButtonLeft" => "rbxasset://textures/ui/Controls/DefaultController/ButtonLeft@2x.png",
        "ButtonRight" => "rbxasset://textures/ui/Controls/DefaultController/ButtonRight@2x.png",
        "ButtonCenter" => "rbxasset://textures/ui/Controls/DefaultController/ButtonCenter@2x.png",
        "ButtonBack" => "rbxasset://textures/ui/Controls/DefaultController/ButtonBack@2x.png",
        "DPadUp" => "rbxasset://textures/ui/Controls/DefaultController/DPadUp@2x.png",
        "DPadDown" => "rbxasset://textures/ui/Controls/DefaultController/DPadDown@2x.png",
        "DPadLeft" => "rbxasset://textures/ui/Controls/DefaultController/DPadLeft@2x.png",
        "DPadRight" => "rbxasset://textures/ui/Controls/DefaultController/DPadRight@2x.png",
        "Thumbstick1" => "rbxasset://textures/ui/Controls/DefaultController/Thumbstick1@2x.png",
        "Thumbstick2" => "rbxasset://textures/ui/Controls/DefaultController/Thumbstick2@2x.png",
        _ => "",
    })
}

/// UserInputService:GetStringForKeyCode (its page of Roblox's API reference) for a KeyCode's name: "a string representing a key the
/// user should press in order to input a given KeyCode", on a QWERTY keyboard of the US layout (Equals is "=", At is "2", since "@ is
/// typed with Shift 2"); a key that types nothing, and one of the numeric keypad, keep the KeyCode's name ("LeftControl").
/// `abbreviated`: "LCtrl" for LeftControl, "Bksp" for Backspace and "Esc" for Escape; "if no abbreviation exists for the given key
/// code, the default string is returned" (the page names those three). A gamepad's buttons by the connected `gamepad`'s table there;
/// ButtonSelect is "ButtonTouchpad and ButtonShare" on a PlayStation's, the first here. A few KeyCodes have none (NAMELESS).
pub fn key_string(name: &str, abbreviated: bool, gamepad: Option<GamepadBrand>) -> &str {
    /// (the KeyCode, the key of the US layout that types it, with Shift for a symbol that needs it)
    const KEYS: &[(&str, &str)] = &[
        ("QuotedDouble", "'"), ("Hash", "3"), ("Dollar", "4"), ("Percent", "5"), ("Ampersand", "7"), ("Quote", "'"), ("LeftParenthesis", "9"),
        ("RightParenthesis", "0"), ("Asterisk", "8"), ("Plus", "="), ("Comma", ","), ("Minus", "-"), ("Period", "."), ("Slash", "/"),
        ("Zero", "0"), ("One", "1"), ("Two", "2"), ("Three", "3"), ("Four", "4"), ("Five", "5"), ("Six", "6"), ("Seven", "7"), ("Eight", "8"),
        ("Nine", "9"), ("Colon", ";"), ("Semicolon", ";"), ("LessThan", ","), ("Equals", "="), ("GreaterThan", "."), ("Question", "/"),
        ("At", "2"), ("LeftBracket", "["), ("BackSlash", "\\"), ("RightBracket", "]"), ("Caret", "6"), ("Underscore", "-"), ("Backquote", "`"),
        ("LeftCurly", "["), ("Pipe", "\\"), ("RightCurly", "]"), ("Tilde", "`"),
        // (Space types a space: " ", as a Studio 0.751 client answered, recording automation/client/sim_menu_and_glyphs/20261219T091143)
        ("Space", " "),
    ];
    const SHORT: &[(&str, &str)] = &[("LeftControl", "LCtrl"), ("Backspace", "Bksp"), ("Escape", "Esc")];
    /// (the KeyCode, a PlayStation's, an Xbox's)
    const BUTTONS: &[(&str, &str, &str)] = &[
        ("ButtonA", "ButtonCross", "ButtonA"), ("ButtonB", "ButtonCircle", "ButtonB"), ("ButtonX", "ButtonSquare", "ButtonX"),
        ("ButtonY", "ButtonTriangle", "ButtonY"), ("ButtonL1", "ButtonL1", "ButtonLB"), ("ButtonL2", "ButtonL2", "ButtonLT"),
        ("ButtonL3", "ButtonL3", "ButtonLS"), ("ButtonR1", "ButtonR1", "ButtonRB"), ("ButtonR2", "ButtonR2", "ButtonRT"),
        ("ButtonR3", "ButtonR3", "ButtonRS"), ("ButtonStart", "ButtonOptions", "ButtonStart"), ("ButtonSelect", "ButtonTouchpad", "ButtonSelect"),
    ];
    /// The KeyCodes whose string is empty: an unmodified Studio 0.752.400 play test's client, two sessions alike, no gamepad connected
    /// (recording parity/glyphs_all_keys/2026-12-20-075513-f6001c), and a Studio 0.751 client our own automation tool ran, with a gamepad
    /// connected and without (automation/client/glyphs_all_keys_pad/20261220T063602). The directions those two did not ask for: the
    /// same client, no gamepad connected, two sessions alike (automation/client/glyphs_directions/20261220T092036).
    const NAMELESS: [&str; 14] = [
        "ButtonUp", "ButtonDown", "ButtonLeft", "ButtonRight", "ButtonCenter", "ButtonBack", "Thumbstick1Up", "Thumbstick1Down",
        "Thumbstick1Left", "Thumbstick1Right", "Thumbstick2Up", "Thumbstick2Down", "Thumbstick2Left", "Thumbstick2Right",
    ];
    if NAMELESS.contains(&name) {
        return "";
    }
    let of = |table: &[(&str, &'static str)]| table.iter().find(|(key, _)| *key == name).map(|&(_, text)| text);
    if let Some(short) = of(SHORT).filter(|_| abbreviated) {
        return short;
    }
    if let Some(brand) = gamepad
        && let Some(&(_, playstation, xbox)) = BUTTONS.iter().find(|(key, ..)| *key == name)
    {
        return if brand == GamepadBrand::Xbox { xbox } else { playstation };
    }
    of(KEYS).unwrap_or(name)
}

/// A method's enum argument at `index` (1 is the first after self): an item of `enum_name`, its name or its number; nil raises
/// "Argument n missing or nil", anything else "Unable to cast <value> to <enum_name>".
#[doc(hidden)]
pub fn enum_param(lua: &Lua, engine: &Engine, value: &LuaValue, index: usize, enum_name: &str) -> Result<crate::dispatch::reflection::EnumItemId, Flow> {
    if value.is_nil() {
        return raise(format!("Argument {index} missing or nil"));
    }
    if let Some(item) = engine.reflection.enum_id(enum_name).and_then(|id| convert::coerce_enum_arg(lua, engine, id, value)) {
        return Ok(item);
    }
    raise(format!("Unable to cast {} to {enum_name}", cast_name(engine, value)))
}

/// A method's UDim2 argument at `index`: a UDim2, or a string of four numbers ([`udim2_text`]); nil raises "Argument n missing or nil",
/// anything else "Unable to cast <value> to UDim2".
#[doc(hidden)]
pub fn udim2_argument(engine: &Engine, value: &LuaValue, index: usize) -> Result<rbx_dom_weak::types::UDim2, Flow> {
    match convert::from_lua(value) {
        Value::UDim2(value) => Ok(value),
        Value::Nil => raise(format!("Argument {index} missing or nil")),
        _ => {
            if let LuaValue::String(text) = value
                && let Some(value) = udim2_text(&text.bytes().expect("live string"))
            {
                return Ok(value);
            }
            raise(format!("Unable to cast {} to UDim2", crate::dispatch::world::camera::cast_name(engine, value)))
        }
    }
}

/// A method's bool argument at `index`: a boolean, a number (true unless 0), or "true" or "false" in any case; nil raises
/// "Argument n missing or nil", anything else "Unable to cast <value> to bool" (another string too).
#[doc(hidden)]
pub fn bool_param(engine: &Engine, value: &LuaValue, index: usize) -> Result<bool, Flow> {
    match value {
        LuaValue::Nil => raise(format!("Argument {index} missing or nil")),
        LuaValue::Boolean(on) => Ok(*on),
        LuaValue::Number(number) => Ok(*number != 0.0),
        LuaValue::String(text) if text.bytes().expect("live string").eq_ignore_ascii_case(b"true") => Ok(true),
        LuaValue::String(text) if text.bytes().expect("live string").eq_ignore_ascii_case(b"false") => Ok(false),
        other => raise(format!("Unable to cast {} to bool", cast_name(engine, other))),
    }
}

#[doc(hidden)]
pub use crate::runtime::world::camera::in_script::number_param;

/// What a client's HttpService:GetAsync, PostAsync or RequestAsync raises (a Studio play test's client, recorded: see their behaviour)
#[doc(hidden)]
pub fn client_http_refusal(member: &str) -> &'static str {
    if member == "PostAsync" { "API Disabled in RCC Channel" } else { "Http requests can only be executed by game server" }
}

/// Tables JSONEncode nests at most. Each level is native stack in the encoder (this copy, the binding's serde, serde_json): a
/// 1 MiB stack, a library host's main thread, held about 700 before it overflowed and ended the process. Roblox's limit is
/// not measured (a Studio probe of nesting up to 10,000 and of a cycle, on 2026-10-30, closed Studio); 256 is r-engine's.
const JSON_DEPTH: usize = 256;

/// Services.JsonSafe: engine values become JSON-encodable data as HttpService makes them (non-JSON types are dropped).
/// `path` holds the tables being copied: a table inside itself (that copy never ended, and overflowed the stack) and
/// nesting past [`JSON_DEPTH`] are the script's errors, as is a copy past r-engine's guard (lua/bindable.rs `Tally`: a table is
/// copied for each place it appears).
#[doc(hidden)]
pub fn json_safe(lua: &Lua, value: &LuaValue, path: &mut Vec<*const std::ffi::c_void>, tally: &mut super::lua::bindable::Tally) -> Result<LuaValue, Flow> {
    if let Err(message) = tally.add(if let LuaValue::String(text) = value { text.bytes().expect("live string").len() } else { 0 }) {
        return raise(message);
    }
    Ok(match value {
        LuaValue::Table(table) => {
            let pointer = table.identity();
            if path.contains(&pointer) {
                // (Roblox's message as remembered, not measured: see JSON_DEPTH)
                return raise("tables cannot be cyclic");
            }
            if path.len() >= JSON_DEPTH {
                return raise(format!("tables nested more than {JSON_DEPTH} levels deep cannot be encoded"));
            }
            path.push(pointer);
            let result = lua.create_table()?;
            for pair in table.pairs()? {
                let (key, item) = pair;
                result.raw_put(key, json_safe(lua, &item, path, tally)?)?;
            }
            path.pop();
            LuaValue::Table(result)
        }
        LuaValue::Number(_) | LuaValue::String(_) | LuaValue::Boolean(_) => value.clone(),
        _ => LuaValue::Nil,
    })
}

/// Cached RunService lookup under `game`, invalidated whenever DataModel's `child_version` changes.
#[inline]
fn run_service_in(state: &State, game: InstanceId) -> Option<InstanceId> {
    let version = state.dom.at(game).child_version;
    if let Some((cached_ver, cached_id)) = state.collection.run_service_cache.get()
        && cached_ver == version
    {
        return cached_id;
    }
    let class = state.collection.run_service_class?;
    let found = state.dom.find_child_of_class(game, class);
    state.collection.run_service_cache.set(Some((version, found)));
    found
}

/// Cached LogService lookup under `game`, invalidated whenever DataModel's `child_version` changes.
#[inline]
#[doc(hidden)]
pub fn log_service_in(state: &State, game: InstanceId) -> Option<InstanceId> {
    let version = state.dom.at(game).child_version;
    if let Some((cached_ver, cached_id)) = state.collection.log_service_cache.get()
        && cached_ver == version
    {
        return cached_id;
    }
    let class = state.collection.log_service_class?;
    let found = state.dom.find_child_of_class(game, class);
    state.collection.log_service_cache.set(Some((version, found)));
    found
}

/// The frame's Heartbeat reaches the handlers RunService.Heartbeat has now (the wait step's deferred pass is next: signal.rs freeze)
#[doc(hidden)]
pub fn freeze_heartbeat(engine: &Rc<Engine>) {
    freeze_frame_event(engine, K::Heartbeat as NameId);
}

/// The render step's RenderStepped and PreRender reach the handlers they have now, before the pass over what the bindings deferred: one
/// connected in that pass runs from the next step (Roblox 0.751, a client: tools/parity/probes/weld_places_bindings.luau)
#[doc(hidden)]
pub fn freeze_render_events(engine: &Rc<Engine>) {
    freeze_frame_event(engine, K::RenderStepped as NameId);
    freeze_frame_event(engine, K::PreRender as NameId);
}

/// Whether RunService's `event` is frozen now ([`freeze_frame_event`])
#[doc(hidden)]
pub fn frame_event_frozen(engine: &Rc<Engine>, event: NameId) -> bool {
    let state = engine.state.borrow();
    run_service_in(&state, engine.world().game)
        .and_then(|run_service| state.dom.at(run_service).cold().signals.as_ref())
        .and_then(|signals| signals.event(event))
        .is_some_and(|signal| state.signals.is_frozen(signal))
}

/// The next fire of RunService's `event` reaches the handlers it has now (signal.rs freeze)
#[doc(hidden)]
pub fn freeze_frame_event(engine: &Rc<Engine>, event: NameId) {
    let game = engine.world().game;
    let mut state = engine.state.borrow_mut();
    let Some(run_service) = run_service_in(&state, game) else { return };
    let signal = crate::dispatch::instance::event_signal(&mut state, &engine.reflection, run_service, event);
    state.signals.freeze(signal);
}

/// FireFrameEvent: RunService's event, if a script ever created it, with immediate handlers.
#[doc(hidden)]
pub fn fire_frame_event(lua: &Lua, engine: &Rc<Engine>, event: NameId, args: &[Value]) -> LuaResult<()> {
    let game = engine.world().game;
    let signal = {
        let state = engine.state.borrow();
        run_service_in(&state, game)
            .and_then(|run_service| state.dom.at(run_service).cold().signals.as_ref())
            .and_then(|s| s.event(event))
    };
    if let Some(signal) = signal {
        fire_immediate_costing(lua, engine, signal, args, crate::dispatch::cost::FRAME_HANDLER)?;
        engine.state.borrow_mut().signals.thaw(signal);
    }
    Ok(())
}

/// `value` as property `name` of instance `id` stores it, or its cast's error
#[doc(hidden)]
pub fn cast_write(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, name: NameId, value: &LuaValue) -> Result<Value, Flow> {
    let class = engine.state.borrow().dom.at(id).class;
    match engine.reflection.class_property(class, name) {
        Some(info) => convert::coerce(lua, engine, info, value),
        None => Ok(Value::Nil),
    }
}

/// `number`, already cast, written to a constrained value's Value ([`install_constrained_values`])
#[doc(hidden)]
pub fn write_constrained(engine: &Engine, id: InstanceId, number: f64) {
    let read = |name: NameId| match engine.state.borrow().dom.raw_get(id, name) {
        Some(Value::Number(number)) => Some(*number),
        _ => None,
    };
    let limit = |name: &str| engine.reflection.name_id(name).and_then(read);
    let mut kept = number;
    if let Some(minimum) = limit("MinValue") && kept < minimum {
        kept = minimum;
    }
    if let Some(maximum) = limit("MaxValue") && kept > maximum {
        kept = maximum;
    }
    if read(K::Value as NameId) != Some(kept) {
        set_property(engine, id, K::Value as NameId, Value::Number(kept));
    }
}
