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
    pub(crate) use crate::dispatch::services::context_actions::in_services::{character_set, selection_started, tool_moved};
    #[allow(unused_imports)]
    pub(crate) use crate::dispatch::{cost, scheduler};
    #[allow(unused_imports)]
    pub(crate) use crate::lua::{enum_item_value, instance_value};
}
pub(crate) mod core_settings;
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

use mlua::prelude::*;
use rbx_dom_weak::types as dom;
use rustc_hash::FxHashSet;

use super::{
    ClassId, Engine, InstanceId, K, NameId, Reflection, State, dom::flags, instance as core,
    lua::{
        Args, Flow, convert, enum_item_value, instance::{fire_immediate_costing, set_property}, instance_value, none,
        raise, signal_value, values,
    },
    scheduler::Phase, signal::SignalId, value::{Str, Value},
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
use in_script::joined_players;
pub use in_anim::FIRST;
pub use in_anim::{StringParam, cast_strings, method, strings};

/// What Roblox's server puts in a Player when it joins, in its order (a 0.747 server's player before its first spawn:
/// StarterGear, Backpack, PlayerGui; a client's own player also has PlayerScripts)
const JOINED_PLAYER_CONTAINERS: [&str; 3] = ["StarterGear", "Backpack", "PlayerGui"];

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

fn tag_signals(state: &mut State, tag: &Str) -> (SignalId, SignalId) {
    if let Some(&signals) = state.collection.tags.get(tag) {
        return signals;
    }
    // (named after the tag: tostring gives "Signal xInstanceAdded" for the tag "x", measured, 0.747, a playing client and a server,
    // tools/parity/probes/service_answers.luau)
    let added = state.signals.create(Str::new(&[tag.as_bytes(), b"InstanceAdded"].concat()));
    let removed = state.signals.create(Str::new(&[tag.as_bytes(), b"InstanceRemoved"].concat()));
    state.collection.tags.insert(tag.clone(), (added, removed));
    (added, removed)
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

/// No string parameter ([`strings`] passes the call on as it is)
const NONE: &[StringParam] = &[];
/// [`FIRST`] of a method that yields: cast without the warning
#[doc(hidden)]
pub const QUIET_FIRST: &[StringParam] = &[StringParam::quiet(1)];
/// CollectionService:AddTag, RemoveTag and HasTag's tag: the second argument, named so in the warning, and the third in "Argument 3
/// missing or nil" (measured, Studio 0.747)
const TAG: &[StringParam] = &[StringParam { index: 2, argument: 2, missing: Some(3), warn: true }];

#[doc(hidden)]
pub fn constant(value: impl Fn(&Lua) -> LuaResult<LuaValue> + 'static) -> MethodFn {
    Rc::new(move |lua, _, _, _| Ok(values([value(lua)?])))
}

/// A method that answers a fixed value in place of one the engine cannot know: each call reports `class`.`member` as not
/// emulated, and report mode answers `value`.
fn stand_in(class: &'static str, member: &'static str, value: impl Fn(&Lua) -> LuaResult<LuaValue> + 'static) -> MethodFn {
    Rc::new(move |lua, engine, _, _| {
        engine.missing(lua, class, member)?;
        Ok(values([value(lua)?]))
    })
}

/// A method that does nothing here where a client does something a script can see: each call reports `class`.`member` as not
/// emulated (Output `missing`, Engine::missing) and returns nothing, so the script runs on.
fn unemulated(class: &'static str, member: &'static str) -> MethodFn {
    Rc::new(move |lua, engine, _, _| {
        engine.missing(lua, class, member)?;
        Ok(none())
    })
}

#[doc(hidden)]
pub fn string_value(lua: &Lua, text: &str) -> LuaResult<LuaValue> {
    Ok(LuaValue::String(lua.create_string(text)?))
}

fn enum_item(lua: &Lua, engine: &Engine, enum_name: &str, item: &str) -> LuaResult<LuaValue> {
    match engine.reflection.enum_item(enum_name, item) {
        Some(item) => enum_item_value(lua, engine, item),
        None => Ok(LuaValue::Nil),
    }
}

/// A new parentless InputObject of `input_type` (a UserInputType item's name), at Position 0, 0, 0 and otherwise as the class's
/// defaults: what UserInputService's sensor getters answer on a device without the sensor (install_gui_and_input)
fn sensor_input(lua: &Lua, engine: &Rc<Engine>, input_type: &str) -> LuaResult<LuaValue> {
    let reflection = &engine.reflection;
    let Some(class) = reflection.class_id("InputObject") else { return Ok(LuaValue::Nil) };
    let object = {
        let mut state = engine.state.borrow_mut();
        let object = core::create_named(&mut state, reflection, class, "InputObject");
        if let (Some(property), Some(item)) = (reflection.name_id("UserInputType"), reflection.enum_item("UserInputType", input_type)) {
            core::raw_set_silent(&mut state, reflection, object, property, Value::EnumItem(item));
        }
        if let Some(property) = reflection.name_id("Position") {
            core::raw_set_silent(&mut state, reflection, object, property, Value::Vector3(dom::Vector3::new(0.0, 0.0, 0.0)));
        }
        object
    };
    instance_value(lua, engine, object)
}

fn vector2(lua: &Lua, x: f64, y: f64) -> LuaResult<LuaValue> {
    let vector = lune_roblox::datatypes::types::Vector2::from(dom::Vector2::new(x as f32, y as f32));
    Ok(LuaValue::UserData(lune_roblox::datatypes::create::vector2(lua, vector)?))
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
fn hidden_service(engine: &Engine, name: &str) -> bool {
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
fn refused_service(engine: &Engine, name: &str) -> Option<&'static str> {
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
fn starting_service(engine: &Engine, name: &str) -> bool {
    !engine.options.edit_mode() && (starting::side_holds_service(name, engine.options.server(), engine.options.studio) || studio_shows(engine, name))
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
    starting::holds_service(name, server, studio) || studio_shows(engine, name)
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

/// GetService's and FindService's name as a client reads it (convert::string_param): a string as it is, any other value but nil
/// its text after the warning. A client then answers nil for a name it knows that is no service's and raises `'<name>' is not a
/// valid Service name` for any other ([`names_no_service`]), whatever value the name came from (measured, Studio 0.747, a playing
/// client and a server: GetService(workspace), GetService(Enum.Material.Plastic), GetService(print) are nil,
/// GetService(Enum.CoreGuiType.Chat) the Chat service, and GetService(true), GetService({}), GetService(Vector3.new()) and
/// GetService(5) raise).
fn service_param(lua: &Lua, engine: &Engine, args: &Args) -> Result<String, Flow> {
    let value = args.get(1);
    match value {
        LuaValue::String(name) => Ok(name.to_string_lossy()),
        LuaValue::Nil => raise("Argument 1 missing or nil"),
        _ => Ok(String::from_utf8_lossy(&convert::string_param(lua, engine, value, 1, true)?).into_owned()),
    }
}

/// Whether `name` is a service's class name.
fn names_service(engine: &Engine, name: &str) -> bool {
    engine.reflection.class_by_name(name).is_some_and(|class| class.service)
}

/// Whether GetService and FindService answer nil for `name`, a name that is no service's: one a client knows as a class's, a
/// member's, an enum's, an enum item's or a type's (Reflection::knows_name: "Part", "Anchored", "Plastic", "Instance", "nil",
/// "function", "EventInstance", "bool"), where any other ("Nope", "true", "5", "Lighting ", "part" in another case, a script's
/// own instance name or tag) raises "'<name>' is not a valid Service name" (measured, Studio 0.747, every class, member, enum
/// and item name of the dump and of rbx-dom's database and 230 others, a playing client and a server alike:
/// tools/parity/probes/service_names.luau).
fn names_no_service(engine: &Engine, name: &str) -> bool {
    !names_service(engine, name) && engine.reflection.knows_name(name)
}

/// GetService of a name that is no service's but a class's whose making a game script is refused: a client tries to make one
/// and raises its refusal (measured, 0.747, a playing client and a server: GetService("Player"), GetService("AuroraScript");
/// every other class of the dump and of rbx-dom's database answers nil).
fn refused_class(name: &str) -> Option<&'static str> {
    match name {
        "Player" => Some("The current thread cannot create 'Player' (lacking capability WritePlayer)"),
        "AuroraScript" => Some("This type can not be instantiated"),
        _ => None,
    }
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
            let thread = lua.create_thread(callback.clone())?;
            crate::dispatch::scripts::adopt_if(lua, &thread, binder.filter(|binder| crate::dispatch::scripts::scripted(binder)));
            thread
        }
    };
    crate::dispatch::lua::globals::memory_category_from(lua, &thread, binder);
    Ok(thread)
}

/// After a binding's call on `thread`: one that returned is the idle thread now ([`binding_thread`])
#[doc(hidden)]
pub fn binding_ran(idle: &RefCell<Option<LuaThread>>, thread: LuaThread) {
    if thread.status() == LuaThreadStatus::Finished {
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
        super::scheduler::charge_dispatch_to(lua, engine, &thread, crate::dispatch::cost::RENDER_STEP_DISPATCH, 0);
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
            super::scheduler::resume(lua, engine, &thread, args);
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
        threads.push(prepare(binding, &RefCell::default())?);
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

#[inline(never)]
#[doc(hidden)]
pub fn install_data_model(behaviors: &mut Behaviors, reflection: &Reflection, options: &crate::dispatch::Options) {
    if let Some(data_model) = class(reflection, "DataModel") {
        let get = method(|lua, engine, id, args| {
            let service_name = service_param(lua, engine, args)?;
            if hidden_service(engine, &service_name) {
                // (Studio's own code gets some of them: studio_view.rs)
                if studio_view::sees(lua, engine, &service_name) {
                    let service = studio_view::get(engine, id, &service_name)?;
                    return Ok(values([instance_value(lua, engine, service)?]));
                }
                return Ok(values([LuaValue::Nil]));
            }
            if let Some(refused) = refused_service(engine, &service_name) {
                return raise(refused);
            }
            if names_no_service(engine, &service_name) {
                if let Some(refused) = refused_class(&service_name) {
                    return raise(refused);
                }
                return Ok(values([LuaValue::Nil]));
            }
            if ROBLOX_ONLY_SERVICES.contains(&&*service_name) {
                return Ok(values([LuaValue::Nil]));
            }
            // (the settings services belong to settings() and UserSettings(): settings.rs)
            if let Some(answer) = settings::data_model_service(lua, engine, id, &service_name) {
                answer?;
                return Ok(values([LuaValue::Nil]));
            }
            let service = get_service(engine, id, &service_name)?;
            Ok(values([instance_value(lua, engine, service)?]))
        });
        behaviors.add_method_and_alias(data_model, K::GetService as NameId, K::service as NameId, get);
        behaviors.add_method(data_model, K::FindService as NameId, method(|lua, engine, id, args| {
            let service_name = service_param(lua, engine, args)?;
            if names_no_service(engine, &service_name) || hidden_service(engine, &service_name) {
                // (Studio's own code finds those it gets once they are made: studio_view.rs)
                if studio_view::sees(lua, engine, &service_name)
                    && let Some(service) = find_service(engine, id, &service_name)
                {
                    return Ok(values([instance_value(lua, engine, service)?]));
                }
                return Ok(values([LuaValue::Nil]));
            }
            if starting_service(engine, &service_name) && Some(engine.state.borrow().dom.at(id).class) == engine.reflection.class_id("DataModel") {
                let service = get_service(engine, id, &service_name)?;
                return Ok(values([instance_value(lua, engine, service)?]));
            }
            // (a name no class, member, enum or type has raises as GetService does: tools/parity/probes/service_names.luau)
            if !names_service(engine, &service_name) && !settings::found_nowhere(&service_name) {
                return raise(format!("'{service_name}' is not a valid Service name"));
            }
            Ok(values([match find_service(engine, id, &service_name).filter(|_| !ROBLOX_ONLY_SERVICES.contains(&&*service_name)) {
                Some(service) => instance_value(lua, engine, service)?,
                None => LuaValue::Nil,
            }]))
        }));
        behaviors.add_method(data_model, K::IsLoaded as NameId, method(|_, engine, _, _| Ok(values([LuaValue::Boolean(starting::loaded(&engine.state.borrow()))]))));
        behaviors.add_getter(data_model, K::Workspace as NameId, getter(|lua, engine, id| {
            let service = get_service(engine, id, "Workspace")?;
            Ok(instance_value(lua, engine, service)?)
        }));
        // (the dump's deprecated `game.lighting` is the Lighting service: measured, tools/parity/probes/aliases.luau;
        // `game.workspace` reads Workspace through Reflection::property_alias)
        if let Some(lighting) = reflection.name_id("lighting") {
            behaviors.add_getter(data_model, lighting, getter(|lua, engine, id| {
                let service = get_service(engine, id, "Lighting")?;
                Ok(instance_value(lua, engine, service)?)
            }));
        }
        // (the dump's `game.RunService` is the RunService, though the service is named "Run Service": measured in Studio
        // 0.748, where game:FindFirstChild("RunService") is nil)
        if let Some(run_service) = reflection.name_id("RunService") {
            behaviors.add_getter(data_model, run_service, getter(|lua, engine, id| {
                let service = get_service(engine, id, "RunService")?;
                Ok(instance_value(lua, engine, service)?)
            }));
        }
        // (its function runs when the server shuts down, which no run reaches: Roblox's DataModel documentation)
        behaviors.add_method(data_model, K::BindToClose as NameId, method(|_, _, _, _| Ok(none())));
        // (the jobs are the engine process's own: a stand-in)
        behaviors.add_method(data_model, K::GetJobsInfo as NameId, stand_in("DataModel", "GetJobsInfo", |lua| Ok(LuaValue::Table(lua.create_table()?))));
        // (the game the client joined: the client profile's, else what a Studio session of an unpublished place reads)
        let game = options.profile.game.clone();
        let place_id = game.place_id();
        behaviors.add_getter(data_model, K::PlaceId as NameId, getter(move |_, _, _| Ok(LuaValue::Number(place_id))));
        let game_id = game.game_id();
        behaviors.add_getter(data_model, K::GameId as NameId, getter(move |_, _, _| Ok(LuaValue::Number(game_id))));
        let job_id: Rc<str> = game.job_id.as_deref().unwrap_or("").into();
        behaviors.add_getter(data_model, K::JobId as NameId, getter(move |lua, _, _| Ok(string_value(lua, &job_id)?)));
        let creator_id = game.creator_id.unwrap_or(0.0);
        behaviors.add_getter(data_model, K::CreatorId as NameId, getter(move |_, _, _| Ok(LuaValue::Number(creator_id))));
        let creator_type: Rc<str> = game.creator_type.as_deref().unwrap_or("User").into();
        behaviors.add_getter(data_model, K::CreatorType as NameId, getter(move |lua, engine, _| {
            Ok(enum_item(lua, engine, "CreatorType", &creator_type)?)
        }));
        let place_version = game.place_version.unwrap_or(0.0);
        behaviors.add_getter(data_model, K::PlaceVersion as NameId, getter(move |_, _, _| Ok(LuaValue::Number(place_version))));
        let private_server_id: Rc<str> = game.private_server_id.as_deref().unwrap_or("").into();
        behaviors.add_getter(data_model, K::PrivateServerId as NameId, getter(move |lua, _, _| Ok(string_value(lua, &private_server_id)?)));
        let private_server_owner_id = game.private_server_owner_id.unwrap_or(0.0);
        behaviors.add_getter(data_model, K::PrivateServerOwnerId as NameId, getter(move |_, _, _| Ok(LuaValue::Number(private_server_owner_id))));
    }
    // Instance.Capabilities: an empty set until a script writes one, a new value each read (a client and a server alike,
    // tools/parity/probes/studio_close_sandboxed.luau; the dump records no default)
    if let (Some(instance), Some(capabilities)) = (class(reflection, "Instance"), name(reflection, "Capabilities")) {
        behaviors.add_getter(instance, capabilities, getter(move |lua, engine, id| {
            match crate::dispatch::lua::instance::read_property(lua, engine, id, capabilities)? {
                LuaValue::Nil => Ok(engine.prelude().exports.raw_get::<LuaFunction>("CapabilitiesOfMask")?.call(0)?),
                written => Ok(written),
            }
        }));
    }
}

#[inline(never)]
#[doc(hidden)]
pub fn install_workspace_and_camera(behaviors: &mut Behaviors, reflection: &Reflection, options: &crate::dispatch::Options) {
    if let Some(workspace) = class(reflection, "Workspace") {
        let edit = options.edit_mode();
        // DistributedGameTime: 0 in edit mode (the game never started running), like time(). In a running game, a playing client's
        // and a server's alike, the game time as of the frame's simulation step (Studio 0.747,
        // tools/parity/probes/distributed_game_time.luau): time() moves at the frame's start, DistributedGameTime after
        // PreSimulation (PreAnimation, Stepped and PreSimulation read the last frame's, PostSimulation, the task.wait resumptions
        // and Heartbeat the frame's, equal to time() to the bit). A client's is its own clock, not its server's
        // (probes/loopback/distributed_game_time.luau). A script may write it: the value holds until the next step sets the game
        // time again (scheduler.rs Scheduler::game_time; the step: install_run_service)
        behaviors.add_getter(workspace, K::DistributedGameTime as NameId, getter(move |_, engine, _| {
            let state = engine.state.borrow();
            Ok(LuaValue::Number(if edit { 0.0 } else { state.sched.game_time.unwrap_or_else(|| state.sched.time()) }))
        }));
        if !edit {
            // (a write takes any value a number property takes, "x" as 0, and fires Changed when it changes the value; edit mode
            // keeps the plain write it had, which the getter's 0 hides: not measured there)
            behaviors.add_setter(workspace, K::DistributedGameTime as NameId, Rc::new(|lua, engine, id, value| {
                let class = engine.state.borrow().dom.at(id).class;
                let Some(info) = engine.reflection.class_property(class, K::DistributedGameTime as NameId).cloned() else { return Ok(()) };
                let Value::Number(time) = convert::coerce(lua, engine, &info, &value)? else { return Ok(()) };
                set_game_time(engine, id, time, true);
                Ok(())
            }));
        }
        behaviors.add_method(workspace, K::GetServerTimeNow as NameId, method(|_, engine, _, _| {
            let time = engine.state.borrow_mut().sched.unix_time();
            Ok(values([LuaValue::Number(time)]))
        }));
        behaviors.add_method(workspace, K::GetRealPhysicsFPS as NameId, constant(|_| Ok(LuaValue::Number(60.0))));
        // (a playing client and its server read true and 100, the share of real time physics runs at, whatever the arguments
        // (Studio 0.748, tools/parity/probes/workspace_physics_state.luau), and so does plugin code in Studio's edit DataModel
        // (identity 5, the same calls run there by hand, not a capture). r-engine's world is never throttled, as its physics rate is
        // always 60)
        if let Some(n) = name(reflection, "PGSIsEnabled") {
            behaviors.add_method(workspace, n, constant(|_| Ok(LuaValue::Boolean(true))));
        }
        if let Some(n) = name(reflection, "GetPhysicsThrottling") {
            behaviors.add_method(workspace, n, constant(|_| Ok(LuaValue::Number(100.0))));
        }
        // (nil after a nil write until the simulation step gives it a camera: world/camera.rs, which also takes the writes)
        behaviors.add_getter(workspace, K::CurrentCamera as NameId, getter(|lua, engine, _| match crate::dispatch::world::camera::current(engine) {
            Some(camera) => Ok(instance_value(lua, engine, camera)?),
            None => Ok(LuaValue::Nil),
        }));
    }
    if let Some(camera) = class(reflection, "Camera") {
        // (the run's screen for the camera it starts with, 1 x 1 for others: world/camera.rs)
        behaviors.add_getter(camera, K::ViewportSize as NameId, getter(|lua, engine, id| {
            let (width, height) = crate::dispatch::world::camera::viewport_size(engine, id);
            Ok(vector2(lua, f64::from(width), f64::from(height))?)
        }));
    }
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

#[inline(never)]
#[doc(hidden)]
pub fn install_players(engine: &Rc<Engine>, behaviors: &mut Behaviors, reflection: &Reflection, options: &crate::dispatch::Options) {
    // PlayerScripts' movement modes: what a client's settings menu offers (Roblox's PlayerModule registers them). A game script's
    // Register and Clear calls are taken, their arguments cast as an unemulated method's (`Unable to cast double to
    // TouchMovementMode`, `Argument 1 missing or nil`), and change nothing it can see: reading the lists and connecting the
    // Registered events is Roblox's own code's (measured, 0.747, a playing client: tools/parity/probes/player_scripts_modes.luau)
    if let Some(scripts) = class(reflection, "PlayerScripts") {
        for kind in ["ComputerCameraMovementMode", "ComputerMovementMode", "TouchCameraMovementMode", "TouchMovementMode"] {
            for member in [format!("Register{kind}"), format!("Clear{kind}s")] {
                if let Some(n) = name(reflection, &member) {
                    behaviors.add_method(scripts, n, method(|_, _, _, _| Ok(none())));
                    behaviors.check_arguments(scripts, n);
                }
            }
        }
    }
    if let Some(players) = class(reflection, "Players") {
        let local_player = getter(|lua, engine, _| match engine.world().local_player {
            Some(player) => Ok(instance_value(lua, engine, player)?),
            None => Ok(LuaValue::Nil),
        });
        behaviors.add_getter(players, K::LocalPlayer as NameId, local_player);
        // The local player, then the Player instances a harness parented to Players (other players of a lobby)
        behaviors.add_method(players, K::GetPlayers as NameId, method(|lua, engine, this, _| {
            let table = lua.create_table()?;
            for player in joined_players(engine, this) {
                table.raw_push(instance_value(lua, engine, player)?)?;
            }
            Ok(values([LuaValue::Table(table)]))
        }));
        // (the id is cast as a "User": a User's user id, else a number as an int64 argument is, "5" 5 and true 1; "x" raises "Unable to
        // cast string to User", a table "Unable to cast Array to User", an enum item "Unable to cast Material to User", nil "Argument 1
        // missing or nil"; measured, 0.747, a playing client and a server: tools/parity/probes/service_answers.luau, user_values.luau)
        behaviors.add_method(players, K::GetPlayerByUserId as NameId, method(|lua, engine, this, args| {
            let wanted = match crate::dispatch::lua::users::argument(engine, args.get(1), 1, false) {
                Ok(id) => Some(id as f64),
                Err(message) => {
                    crate::dispatch::lua::cfunction::charge_error_work(engine, crate::dispatch::cost::ARGUMENT_REFUSED);
                    return raise(message);
                }
            };
            for player in joined_players(engine, this) {
                let user_id = engine.state.borrow().dom.number(player, K::UserId as NameId);
                if user_id.is_some() && user_id == wanted {
                    return Ok(values([instance_value(lua, engine, player)?]));
                }
            }
            Ok(values([LuaValue::Nil]))
        }));
        if let Some(n) = name(reflection, "GetPlayerFromCharacter") {
            let character = name(reflection, "Character");
            behaviors.add_method(players, n, method(move |lua, engine, this, args| {
                let (Some(character), Some(model)) = (character, args.instance(1)) else { return Ok(values([LuaValue::Nil])) };
                for player in joined_players(engine, this) {
                    let held = engine.state.borrow().dom.at(player).stored(character).cloned();
                    if matches!(held, Some(Value::Instance(held)) if held == model) {
                        return Ok(values([instance_value(lua, engine, player)?]));
                    }
                }
                Ok(values([LuaValue::Nil]))
            }));
        }
        // (the client profile's player and friends by name; any other name reads 1, a stand-in: an account's id is the web's)
        if let Some(n) = name(reflection, "GetUserIdFromNameAsync") {
            behaviors.add_method(players, n, strings(QUIET_FIRST, method(|lua, engine, _, args| {
                let profile = engine.profile();
                let wanted = args.string(1).map(|name| name.to_string_lossy());
                let id = wanted.and_then(|wanted| {
                    let identity = &profile.identity;
                    if identity.name() == wanted {
                        return Some(identity.user_id());
                    }
                    let friends = profile.social.as_ref()?.get("friends")?.as_array()?;
                    friends.iter().find(|friend| friend["name"].as_str() == Some(wanted.as_str()))?["userId"].as_f64()
                });
                // (with a list of the web's accounts, "This method errors if no account exists with the given username")
                let users = profile.web.as_ref().and_then(|web| web.get("users")).and_then(|users| users.as_object());
                let id = match (id, users) {
                    (None, Some(users)) => {
                        let found = users.iter().find(|(_, user)| user["name"].as_str().is_some_and(|name| Some(name) == args.string(1).map(|name| name.to_string_lossy()).as_deref()));
                        match found.and_then(|(id, _)| id.parse::<f64>().ok()) {
                            Some(id) => Some(id),
                            None => return crate::dispatch::lua::raise("Players:GetUserIdFromNameAsync() failed: Unknown user"),
                        }
                    }
                    (id, _) => id,
                };
                if id.is_none() {
                    engine.missing(lua, "Players", "GetUserIdFromNameAsync")?;
                }
                Ok(values([LuaValue::Number(id.unwrap_or(1.0))]))
            })));
        }
        // Players a harness adds after the run started: PlayerAdded when a Player is parented to Players (the local player
        // joined before the run). On a server a joining player gets the containers Roblox's server gives it (StarterGear,
        // Backpack, PlayerGui, in that order) before PlayerAdded, unless the harness made them, and its team (teams.rs). A
        // player leaving (PlayerRemoving, its character's removal) is instance.rs reparent's, with players.rs; a Character
        // change (CharacterRemoving, CharacterAdded, a server's removal of the old character) is players.rs set_character's.
        if let (Some(_), Some(added)) = (class(reflection, "Player"), name(reflection, "PlayerAdded")) {
            let weak = Rc::downgrade(engine);
            let reflection_for_enter = engine.reflection.clone();
            let server = options.server();
            players::install(&mut engine.state.borrow_mut(), reflection, server);
            tools::install(&mut engine.state.borrow_mut(), reflection, server, options.edit_mode());
            accessories::install(&mut engine.state.borrow_mut(), reflection, server, options.edit_mode());
            body_colors::install(&mut engine.state.borrow_mut(), reflection);
            let mut hooks = engine.hooks.borrow_mut();
            // Joining player setup (containers, team auto-assignment + Team.PlayerAdded, Players.PlayerAdded) runs before
            // Players.ChildAdded (measured in Studio 0.747, tools/parity/probes/loopback/team_join.luau).
            hooks.before_child_added.push(Box::new(move |state, hooks, id, old, new| {
                let Some(engine) = weak.upgrade() else { return };
                if state.dom.at(new).class != players
                    || !reflection_for_enter.is_a(state.dom.at(id).class, "Player")
                    || engine.world().local_player == Some(id)
                {
                    return;
                }
                let was_in_players = old.is_some_and(|parent| state.dom.at(parent).class == players);
                if server && !was_in_players {
                    starting::connect(state, &reflection_for_enter, hooks, engine.world().game, id);
                    for name in JOINED_PLAYER_CONTAINERS {
                        if state.dom.find_child(id, name.as_bytes()).is_some() {
                            continue;
                        }
                        if let Some(class) = reflection_for_enter.class_id(name) {
                            let child = core::create_named(state, &reflection_for_enter, class, name);
                            state.dom.attach(child, id);
                        }
                    }
                    // (its team before PlayerAdded: the team's PlayerAdded fires first, teams.rs)
                    teams::assign_joining(state, &reflection_for_enter, hooks, engine.world().game, id);
                    let starter = reflection_for_enter.class_id("StarterPlayer").and_then(|class| state.dom.find_child_of_class(engine.world().game, class));
                    if let Some(starter) = starter {
                        crate::dispatch::lua::globals::take_starter_settings(state, &reflection_for_enter, hooks, starter, id);
                    }
                    // (its character, with CharacterAutoLoads, once its client would have loaded the place: players.rs)
                    players::joined(state, id);
                }
                core::fire_event(state, new, added, vec![Value::Instance(id)]);
            }));
        }
    }
    if let (Some(player), Some(user)) = (class(reflection, "Player"), name(reflection, "User")) {
        behaviors.add_getter(player, user, getter(|lua, engine, id| Ok(crate::dispatch::lua::users::player_user(lua, engine, id)?)));
    }
    // Player methods and the other script-data stubs are Luau (lua/services.luau)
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
        Flow::Error(error) => LuaError::runtime(error.message),
        _ => LuaError::runtime("the top bar's step"),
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

/// GetAllTags in Studio 0.751 (collection_tags, both sides, and studio_collection_tag_order,
/// two server runs). The lists follow the low six bits of a byte-wise hash combine. Collisions
/// advance by 1, then 2, then 3 and so on. The 40-tag run includes a displacement of 28.
/// Use the walk order to break ties and extend the table by powers of two for larger sets.
fn tag_order(mut tags: Vec<Str>) -> Vec<Str> {
    if tags.len() < 2 {
        return tags;
    }
    let count = tags.len().next_power_of_two().max(64);
    let mut slots = vec![None; count];
    for tag in tags.drain(..) {
        let hash = tag.as_bytes().iter().fold(0_u32, |hash, &byte| {
            let mix = 0x9e37_79b9_u32.wrapping_add(u32::from(byte)).wrapping_add(hash << 6).wrapping_add(hash >> 2);
            hash ^ mix
        });
        let mut slot = hash as usize & (count - 1);
        let mut step = 0;
        // The triangular offsets visit every slot in a power-of-two table.
        while slots[slot].is_some() {
            step += 1;
            slot = (slot + step) & (count - 1);
        }
        slots[slot] = Some(tag);
    }
    tags.extend(slots.into_iter().flatten());
    tags
}

#[inline(never)]
#[doc(hidden)]
pub fn install_collection_service(behaviors: &mut Behaviors, reflection: &Reflection) {
    if let Some(collection) = class(reflection, "CollectionService") {
        if let Some(n) = name(reflection, "GetTagged") {
            behaviors.add_method(collection, n, strings(FIRST, method(|lua, engine, _, args| {
                let tag = args.string(1).map(|s| Str::new(&s.as_bytes())).unwrap_or_default();
                // (the waiting bundles that hold the tag import first: the list is the game's, every bundle in place)
                #[cfg(feature = "bundles")]
                crate::dispatch::project::model_assets::import_tagged(engine, Some(&*String::from_utf8_lossy(tag.as_bytes())));
                let game = engine.world().game;
                let tagged = tagged_below(&mut engine.state.borrow_mut(), game, &tag);
                // (an instance it lists: cost.rs TAGGED_LISTED)
                let listed = tagged.len() as f64 * crate::dispatch::cost::TAGGED_LISTED;
                engine.state.borrow().sched.charge(listed);
                crate::dispatch::boundary::add_cost(listed);
                let table = lua.create_table()?;
                for id in tagged {
                    table.raw_push(instance_value(lua, engine, id)?)?;
                }
                Ok(values([LuaValue::Table(table)]))
            })));
        }
        // GetAllTags: each distinct tag in the DataModel, in slot order
        if let Some(n) = name(reflection, "GetAllTags") {
            behaviors.add_method(collection, n, method(|lua, engine, _, _| {
                // (import the waiting bundles that hold any tag before listing them)
                #[cfg(feature = "bundles")]
                crate::dispatch::project::model_assets::import_tagged(engine, None);
                let game = engine.world().game;
                let mut tags: Vec<Str> = Vec::new();
                {
                    let state = engine.state.borrow();
                    let mut seen = FxHashSet::default();
                    for id in state.dom.descendants_where(game, |instance| !instance.cold().tags.is_empty()) {
                        for tag in &state.dom.at(id).cold().tags {
                            if seen.insert(tag) {
                                tags.push(tag.clone());
                            }
                        }
                    }
                }
                let table = lua.create_table()?;
                for tag in tag_order(tags) {
                    table.raw_push(lua.create_string(tag.as_bytes())?)?;
                }
                Ok(values([LuaValue::Table(table)]))
            }));
        }
        for (member, added) in [("GetInstanceAddedSignal", true), ("GetInstanceRemovedSignal", false)] {
            if let Some(n) = name(reflection, member) {
                behaviors.add_method(collection, n, strings(FIRST, method(move |lua, engine, _, args| {
                    let tag = args.string(1).map(|s| Str::new(&s.as_bytes())).unwrap_or_default();
                    // (measured likewise)
                    if tag.as_bytes().is_empty() {
                        return raise(format!("Empty tag string provided to {member}"));
                    }
                    let (a, r) = tag_signals(&mut engine.state.borrow_mut(), &tag);
                    Ok(values([signal_value(lua, engine, if added { a } else { r })?]))
                })));
            }
        }
        for member in ["AddTag", "RemoveTag", "HasTag", "GetTags"] {
            if let Some(n) = name(reflection, member) {
                let forward = n;
                let tagged = member != "GetTags";
                // (what AddTag, RemoveTag and HasTag answer when they change nothing)
                let nothing = move || if member == "HasTag" { values([LuaValue::Boolean(false)]) } else { none() };
                behaviors.add_method(collection, n, method(move |lua, engine, this, args| {
                    // (GetTags of anything but an instance, nothing included, is an empty table, without a warning: measured, 0.747,
                    // a playing client and a server, tools/parity/probes/service_answers.luau)
                    if !tagged && args.instance(1).is_none() {
                        return Ok(values([LuaValue::Table(lua.create_table()?)]));
                    }
                    // (the tag first, as a client casts the arguments from the last: a nil one raises "Argument 3 missing or nil" and
                    // another value warns "argument #2", measured, Studio 0.747; given a target that is no Instance the tag is not
                    // read, a nil one neither: tools/parity/probes/argument_checks_emulated.luau)
                    let cast = if tagged && args.len() > 2 && args.instance(1).is_some() { cast_strings(lua, engine, args, TAG)? } else { None };
                    let args = cast.as_ref().unwrap_or(args);
                    // (with one value and no tag, the call is Instance's on the service itself, the value its tag: AddTag(folder) tags
                    // the CollectionService "Instance", after "argument #1 expects a string, but Instance was passed", and HasTag of any
                    // instance answers true from then on; one nil raises "Argument 2 missing or nil", no argument at all "Argument 1
                    // missing or nil": measured, 0.747, a playing client and a server, tools/parity/probes/collection_tags.luau)
                    if tagged && args.len() <= 2 {
                        if args.len() < 2 {
                            return raise("Argument 1 missing or nil");
                        }
                        if args.get(1).is_nil() {
                            return raise("Argument 2 missing or nil");
                        }
                        let own = engine.reflection.class_id("Instance").and_then(|base| {
                            engine.behaviors.borrow().find_method(&engine.reflection, base, forward).map(|(_, f)| f.clone())
                        });
                        return match own {
                            Some(Method::Rust(f)) => f(lua, engine, this, args),
                            Some(Method::Lua(f)) => Ok(f.call::<LuaMultiValue>(args.0.clone())?),
                            None => Ok(nothing()),
                        };
                    }
                    // (a target that is no instance is the tag of a call on the service itself, the tag given after it unused:
                    // CollectionService:AddTag(5, "x") tags the CollectionService "5", AddTag({}, "x") "{}" after "argument #1 expects a
                    // string, but table was passed", HasTag(5, "x") answers whether it holds "5"; a nil target changes nothing (HasTag
                    // false). Measured, 0.747, a playing client and a server: tools/parity/probes/service_answers.luau)
                    let Some(target) = args.instance(1) else {
                        if args.get(1).is_nil() {
                            return Ok(nothing());
                        }
                        let own = engine.reflection.class_id("Instance").and_then(|base| {
                            engine.behaviors.borrow().find_method(&engine.reflection, base, forward).map(|(_, f)| f.clone())
                        });
                        let first = Args(args.0.iter().take(2).cloned().collect());
                        return match own {
                            Some(Method::Rust(f)) => f(lua, engine, this, &first),
                            Some(Method::Lua(f)) => Ok(f.call::<LuaMultiValue>(first.0)?),
                            None => Ok(nothing()),
                        };
                    };
                    let target_class = engine.state.borrow().dom.at(target).class;
                    let Some((_, f)) = engine.behaviors.borrow().find_method(&engine.reflection, target_class, forward).map(|(c, f)| (c, f.clone())) else {
                        return Ok(none());
                    };
                    // CollectionService:AddTag(Target, Tag) is Target:AddTag(Tag)
                    let forwarded = Args(args.0.iter().skip(1).cloned().collect());
                    match f {
                        Method::Rust(f) => f(lua, engine, target, &forwarded),
                        Method::Lua(f) => Ok(f.call::<LuaMultiValue>(forwarded.0)?),
                    }
                }));
            }
        }
    }
}

#[inline(never)]
#[doc(hidden)]
pub fn install_gui_and_input(behaviors: &mut Behaviors, reflection: &Reflection, options: &crate::dispatch::Options) {
    // (the device and the player's settings are the client profile's: client_profile.rs)
    let device = options.profile.device.clone();
    let settings = options.profile.settings.clone();
    // (VoiceChatInternal.VoiceChatState refuses a game script's read in words of its own, without a position, and a write as read only
    // after the value's cast: measured in Roblox 0.747, a client and a server, tools/parity/probes/player_members.luau)
    if let (Some(voice), Some(n)) = (class(reflection, "VoiceChatInternal"), name(reflection, "VoiceChatState")) {
        behaviors.add_getter(voice, n, getter(|_, _, _| raise("VoiceChatInternal API security check failed")));
    }
    if let Some(gui) = class(reflection, "GuiService") {
        // (CoreGuiNavigationEnabled reads true, and a write of any value, nil included, raises nothing and changes nothing, firing
        // nothing: Studio 0.751.630's client, its recording of docs_input_play_2)
        if let Some(n) = name(reflection, "CoreGuiNavigationEnabled") {
            behaviors.add_getter(gui, n, getter(|_, _, _| Ok(LuaValue::Boolean(true))));
            behaviors.add_setter(gui, n, Rc::new(|_, _, _, _| Ok(())));
        }
        // ("from the top-left corner of the screen and the bottom-right corner of the screen respectively": a cutout's too)
        let (left, top) = device.core_corner();
        let [_, _, right, bottom] = device.safe_insets();
        if let Some(n) = name(reflection, "GetGuiInset") {
            behaviors.add_method(gui, n, method(move |lua, _, _, _| Ok(values([vector2(lua, left, top)?, vector2(lua, right, bottom)?]))));
        }
        // (a console's client is a ten-foot interface: Roblox's GuiService documentation, not measured)
        let ten_foot = device.ten_foot_interface.unwrap_or(false);
        if let Some(n) = name(reflection, "IsTenFootInterface") {
            behaviors.add_method(gui, n, constant(move |_| Ok(LuaValue::Boolean(ten_foot))));
        }
        // (a ScrollingFrame nobody scrolls never coasts: documented. Here, before a host's layer, whose input replaces both; Luau
        // behaviours come after it)
        if let Some(frame) = class(reflection, "ScrollingFrame") {
            if let Some(n) = name(reflection, "GetScrollVelocity") {
                behaviors.add_method(frame, n, method(|lua, _, _, _| Ok(values([vector2(lua, 0.0, 0.0)?]))));
            }
            if let Some(n) = name(reflection, "ResetScrollVelocity") {
                behaviors.add_method(frame, n, method(|_, _, _, _| Ok(none())));
            }
        }
        // Switches of Roblox's own menus, which draw nothing here: each Get reads what its Set was last given (documented, not
        // measured: the inspect menu and the gameplay-paused notification start enabled, the emotes menu starts closed)
        for (get, set, start) in [
            ("GetInspectMenuEnabled", "SetInspectMenuEnabled", true),
            ("GetGameplayPausedNotificationEnabled", "SetGameplayPausedNotificationEnabled", true),
            ("GetEmotesMenuOpen", "SetEmotesMenuOpen", false),
        ] {
            let (Some(get), Some(set)) = (name(reflection, get), name(reflection, set)) else { continue };
            let held = Rc::new(std::cell::Cell::new(start));
            let kept = held.clone();
            behaviors.add_method(gui, get, method(move |_, _, _, _| Ok(values([LuaValue::Boolean(kept.get())]))));
            behaviors.add_method(gui, set, method(move |_, _, _, args| {
                if let LuaValue::Boolean(on) = args.get(1) {
                    held.set(*on);
                }
                Ok(none())
            }));
        }
        // the player's accessibility settings, where the profile sets them (else the properties' defaults)
        if let (Some(item), Some(n)) = (settings.preferred_text_size.clone(), name(reflection, "PreferredTextSize")) {
            behaviors.add_getter(gui, n, getter(move |lua, engine, _| Ok(enum_item(lua, engine, "PreferredTextSize", &item)?)));
        }
        // (1 unless the profile sets it: a 0.747 client and server read 1, measured 2026-11-26, where the dump's default is 0)
        if let Some(n) = name(reflection, "PreferredTransparency") {
            let value = settings.preferred_transparency.unwrap_or(1.0);
            behaviors.add_getter(gui, n, getter(move |_, _, _| Ok(LuaValue::Number(value))));
        }
        // A playing client's direct selection writes. A host doing its own navigation can replace this setter.
        // Creator Hub GuiObject.SelectionGained / SelectionLost and GuiNavigationDirection.None (a script's change).
        if !options.server() && !options.edit_mode()
            && let (Some(selected), Some(navigation), Some(gained), Some(lost), Some(direction)) = (
                name(reflection, "SelectedObject"), name(reflection, "GuiNavigationEnabled"), name(reflection, "SelectionGained"),
                name(reflection, "SelectionLost"), reflection.enum_item("GuiNavigationDirection", "None"),
            )
        {
            behaviors.add_setter(gui, selected, Rc::new(move |lua, engine, id, value| {
                // Instance writes have already passed the reflected GuiObject cast (lua::instance).
                let next = crate::dispatch::lua::instance_id(&value);
                let mut state = engine.state.borrow_mut();
                let previous = state.dom.at(id).stored(selected).cloned();
                if !core::raw_set_silent(&mut state, &engine.reflection, id, selected, next.map_or(Value::Nil, Value::Instance)) {
                    return Ok(());
                }
                let old = previous.as_ref().and_then(Value::as_instance)
                    .filter(|&object| state.dom.get(object).is_some_and(|node| !node.has(flags::DESTROYED)));
                // Queue this write before Cancel can make a second one. Both sets of events run after the handler.
                for (object, event) in [(old, lost), (next, gained)] {
                    if let Some(object) = object && core::has_event_handlers(&state, object, event) {
                        core::fire_event(&mut state, object, event, vec![Value::EnumItem(direction)]);
                    }
                }
                core::notify_changed(&mut state, &engine.reflection, &engine.hooks.borrow(), id, selected, previous);
                if old.is_none() && next.is_some() && matches!(state.dom.raw_get(id, navigation), Some(Value::Bool(true))) {
                    drop(state);
                    context_actions::selection_started(lua, engine)?;
                }
                Ok(())
            }));
        }
        // (UserInputService.ModalEnabled written sets TouchControlsEnabled to its opposite at once, with Changed and the property
        // signal: a 0.747 playing client and its server, two sessions, tools/parity/probes/gui_screen.luau `modal`)
        if let (Some(input), Some(modal), Some(touch)) = (class(reflection, "UserInputService"), name(reflection, "ModalEnabled"), name(reflection, "TouchControlsEnabled")) {
            behaviors.add_setter(input, modal, Rc::new(move |lua, engine, id, value| {
                let class = engine.state.borrow().dom.at(id).class;
                let Some(info) = engine.reflection.class_property(class, modal).cloned() else { return Ok(()) };
                let Value::Bool(on) = convert::coerce(lua, engine, &info, &value)? else { return Ok(()) };
                crate::dispatch::lua::instance::set_property(engine, id, modal, Value::Bool(on));
                let gui = get_service(engine, engine.world().game, "GuiService")?;
                crate::dispatch::lua::instance::set_property(engine, gui, touch, Value::Bool(!on));
                Ok(())
            }));
        }
        if let (Some(flag), Some(n)) = (settings.reduced_motion, name(reflection, "ReducedMotionEnabled")) {
            behaviors.add_getter(gui, n, getter(move |_, _, _| Ok(LuaValue::Boolean(flag))));
        }
        // (no inspect menu opens without a GUI layer, so there is none to close, and no selection group to remove but one
        // AddSelectionParent made, which reports itself)
        for (member, params) in [("CloseInspectMenu", NONE), ("RemoveSelectionGroup", FIRST)] {
            if let Some(n) = name(reflection, member) {
                behaviors.add_method(gui, n, strings(params, method(|_, _, _, _| Ok(none()))));
            }
        }
        // (the two calls that open it check what they are given, then return nothing, on a client and a server, the second time too:
        // Studio 0.751, two sim sessions alike each, r-interface's recordings automation/client/punch_two_distances/20261220T171741 and
        // automation/server/contract_server/20261220T170407. User ids 1, 1.5 and 10,000,000,000 pass; -1, 0 and 2^53 are invalid, and
        // where between the last two it turns is not measured)
        if let Some(n) = name(reflection, "InspectPlayerFromUserId") {
            behaviors.add_method(gui, n, method(|_, engine, _, args| match crate::dispatch::lua::users::argument(engine, args.get(1), 1, false) {
                Ok(user) if !(1..1 << 53).contains(&user) => raise("GuiService:InspectPlayerFromUserId - Got invalid userId."),
                Ok(_) => Ok(none()),
                Err(message) => raise(message),
            }));
        }
        if let Some(n) = name(reflection, "InspectPlayerFromHumanoidDescription") {
            behaviors.add_method(gui, n, method(|_, engine, _, args| {
                let description = crate::dispatch::lua::instance_id(args.get(1)).is_some_and(|id| {
                    let class = engine.state.borrow().dom.get(id).map(|node| node.class);
                    class.is_some_and(|class| engine.reflection.is_a(class, "HumanoidDescription"))
                });
                if !description {
                    return raise("GuiService:InspectPlayerFromHumanoidDescription - Expected a HumanoidDescription object.");
                }
                Ok(none())
            }));
        }
        // (no automatic selection search or group registry)
        for (member, params) in [("Select", NONE), ("AddSelectionParent", FIRST)] {
            if let Some(n) = name(reflection, member) {
                behaviors.add_method(gui, n, strings(params, unemulated("GuiService", member)));
            }
        }
    }
    if let Some(input) = class(reflection, "UserInputService") {
        // (a phone is a touch device)
        for (member, value) in [
            ("TouchEnabled", device.touch_enabled()),
            ("KeyboardEnabled", device.keyboard_enabled()),
            ("MouseEnabled", device.mouse_enabled()),
            ("GamepadEnabled", device.gamepad_enabled()),
        ] {
            if let Some(n) = name(reflection, member) {
                behaviors.add_getter(input, n, getter(move |_, _, _| Ok(LuaValue::Boolean(value))));
            }
        }
        // (a playing client refuses a game script a VirtualInput, whatever the target, after the argument's cast: measured in a
        // 0.747 rendered desktop client at identity 2, tools/parity/probes/virtual_input.luau; a server and a plugin unmeasured)
        if !options.server() && !options.edit_mode() && let Some(n) = name(reflection, "CreateVirtualInput") {
            behaviors.add_method(input, n, method(|_, _, _, _| raise("UserInputService::CreateVirtualInput: VirtualInput is not supported in this context.")));
        }
        // (inputs the profile sets that the device's kind does not decide: else the properties' defaults)
        for (member, value) in [("AccelerometerEnabled", device.inputs.accelerometer), ("GyroscopeEnabled", device.inputs.gyroscope), ("VREnabled", device.inputs.vr)] {
            if let (Some(value), Some(n)) = (value, name(reflection, member)) {
                behaviors.add_getter(input, n, getter(move |_, _, _| Ok(LuaValue::Boolean(value))));
            }
        }
        // (a touch device prefers Touch and a gamepad Gamepad: Roblox's PreferredInput documentation, and what the harness's
        // device emulation writes; a desktop keeps the property's KeyboardAndMouse)
        if let (Some(item), Some(n)) = (device.preferred_input().map(str::to_string), name(reflection, "PreferredInput")) {
            behaviors.add_getter(input, n, getter(move |lua, engine, _| Ok(enum_item(lua, engine, "PreferredInput", &item)?)));
        }
        if !options.server() && !options.edit_mode() && let (Some(gui), Some(n)) = (class(reflection, "GuiService"), name(reflection, "ViewportDisplaySize")) {
            let item = device.viewport_display_size();
            behaviors.add_getter(gui, n, getter(move |lua, engine, _| Ok(enum_item(lua, engine, "DisplaySize", item)?)));
        }
        // (a Studio play test's client and server on a Windows PC read IsWindows true: tools/parity/probes/readonly_properties.luau. A
        // desktop client is taken as one too; a touch device, a gamepad's client and a live server are not: own)
        let windows = device.kind() == crate::dispatch::client_profile::DeviceKind::Desktop && (options.studio || !options.server());
        if windows && let (Some(gui), Some(n)) = (class(reflection, "GuiService"), name(reflection, "IsWindows")) {
            behaviors.add_getter(gui, n, getter(|_, _, _| Ok(LuaValue::Boolean(true))));
        }
        // (a playing client's sensor getters answer an InputObject of the sensor's input type whose Position is zero where the device
        // has no such sensor: a Studio 0.751 desktop client reads Accelerometer 0 0 0, Accelerometer 0 0 0 and Gyro 0 0 0 (recording
        // automation/client/play_probe_095/20261218T141219Z, two takes). GetDeviceRotation's second value, "the CFrame of the device's
        // current rotation relative to its default reference frame" (UserInputService.yaml), is not measured: it is not given, and the
        // call says so. A device whose profile has the sensor reads no values here: each call reports itself as not emulated and
        // answers the same.)
        if !options.server() && !options.edit_mode() {
            for (member, input_type, has_sensor) in [
                ("GetDeviceAcceleration", "Accelerometer", device.inputs.accelerometer),
                ("GetDeviceGravity", "Accelerometer", device.inputs.gyroscope),
                ("GetDeviceRotation", "Gyro", device.inputs.gyroscope),
            ] {
                let Some(n) = name(reflection, member) else { continue };
                let rotation = member == "GetDeviceRotation";
                behaviors.add_method(input, n, method(move |lua, engine, _, _| {
                    if has_sensor == Some(true) {
                        engine.missing(lua, "UserInputService", member)?;
                    }
                    let object = sensor_input(lua, engine, input_type)?;
                    if rotation {
                        engine.missing_unprompted("UserInputService", "GetDeviceRotation (its second value, the rotation's CFrame, is not measured)");
                    }
                    Ok(values([object]))
                }));
            }
        }
        if let Some(n) = name(reflection, "GetMouseLocation") {
            // A GUI layer can replace this. The world pointer already uses viewport pixels, without subtracting the GUI inset.
            let client = !options.server() && !options.edit_mode();
            behaviors.add_method(input, n, method(move |lua, engine, _, _| {
                if client && let Some((x, y)) = engine.state.borrow().interact.mouse {
                    return Ok(values([vector2(lua, x.into(), y.into())?]));
                }
                engine.missing(lua, "UserInputService", "GetMouseLocation")?;
                Ok(values([vector2(lua, -1000.0, -1000.0)?]))
            }));
        }
        if let (Some(item), Some(settings_class), Some(n)) = (settings.saved_quality_level.clone(), class(reflection, "UserGameSettings"), name(reflection, "SavedQualityLevel")) {
            behaviors.add_getter(settings_class, n, getter(move |lua, engine, _| Ok(enum_item(lua, engine, "SavedQualitySetting", &item)?)));
        }
        for (mode, (_, member, items)) in settings.modes.iter().zip(crate::dispatch::client_profile::MODES) {
            if let (Some(item), Some(settings_class), Some(n)) = (mode.clone(), class(reflection, "UserGameSettings"), name(reflection, member)) {
                behaviors.add_getter(settings_class, n, getter(move |lua, engine, _| Ok(enum_item(lua, engine, items, &item)?)));
            }
        }
        let last_input: Rc<str> = device.last_input_type(options.edit_mode()).into();
        if let Some(n) = name(reflection, "GetLastInputType") {
            behaviors.add_method(input, n, method(move |lua, engine, _, _| Ok(values([enum_item(lua, engine, "UserInputType", &last_input)?]))));
        }
        for member in ["IsKeyDown", "IsMouseButtonPressed", "IsGamepadButtonDown", "GetGamepadConnected", "GamepadSupports"] {
            if let Some(n) = name(reflection, member) {
                behaviors.add_method(input, n, constant(|_| Ok(LuaValue::Boolean(false))));
            }
        }
        for member in ["GetKeysPressed", "GetMouseButtonsPressed", "GetConnectedGamepads", "GetNavigationGamepads", "GetSupportedGamepadKeyCodes", "GetGamepadState"] {
            if let Some(n) = name(reflection, member) {
                behaviors.add_method(input, n, constant(|lua| Ok(LuaValue::Table(lua.create_table()?))));
            }
        }
        if let Some(n) = name(reflection, "GetMouseDelta") {
            behaviors.add_method(input, n, constant(|lua| vector2(lua, 0.0, 0.0)));
        }
        if let Some(n) = name(reflection, "GetImageForKeyCode") {
            let gamepad_enabled = device.gamepad_enabled();
            let key_code = reflection.enum_id("KeyCode");
            // (the arguments are checked by lua/arguments.rs CHECKED_STAND_INS)
            behaviors.add_method(input, n, method(move |lua, engine, _, args| {
                let image = if gamepad_enabled {
                    None
                } else {
                    let item = key_code.and_then(|id| convert::coerce_enum_arg(lua, engine, id, args.get(1)));
                    let name = item.map(|i| &*engine.reflection.enum_item_info(i).name).unwrap_or_default();
                    key_image(name, engine.gamepad_brand.get())
                };
                let Some(image) = image else {
                    engine.missing(lua, "UserInputService", "GetImageForKeyCode")?;
                    return Ok(values([string_value(lua, "")?]));
                };
                Ok(values([string_value(lua, image)?]))
            }));
        }
        if let Some(n) = name(reflection, "GetStringForKeyCode") {
            behaviors.add_method(input, n, method(|lua, engine, _, args| {
                let item = match args.get(1) {
                    LuaValue::UserData(ud) => ud.borrow::<super::lua::types::LEnumItem>().ok().map(|i| i.0),
                    _ => None,
                };
                let abbreviated = match args.get(2) {
                    LuaValue::UserData(ud) => ud.borrow::<super::lua::types::LEnumItem>().is_ok_and(|format| &*engine.reflection.enum_item_info(format.0).name == "Abbreviated"),
                    LuaValue::String(format) => &*format.as_bytes() == b"Abbreviated",
                    LuaValue::Number(format) => *format as i64 == 1,
                    _ => false,
                };
                let name = item.map(|i| &*engine.reflection.enum_item_info(i).name).unwrap_or_default();
                Ok(values([string_value(lua, key_string(name, abbreviated, engine.gamepad_brand.get()))?]))
            }));
        }
    }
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

/// The settings GetCore reads on a client (Roblox's StarterGui documentation; VRRotationIntensity only with VR on, which no
/// client profile here turns on; TopbarEnabled, ResetButtonCallback and AvatarContextMenuTarget measured in 0.747 clients running
/// their core scripts, [`CORE_SWITCHES`]). Any other raises "GetCore: <name> has not been registered by the CoreScripts" (measured likewise).
const GET_CORE: &[&str] = &[
    "PointsNotificationsActive", "BadgesNotificationsActive", "AvatarContextMenuEnabled", "ChatActive", "ChatWindowSize", "ChatWindowPosition",
    "ChatBarDisabled", "GetBlockedUserIds", "PlayerBlockedEvent", "PlayerUnblockedEvent", "PlayerMutedEvent", "PlayerUnmutedEvent",
    "PlayerFriendedEvent", "PlayerUnfriendedEvent", "DevConsoleVisible", "TopbarEnabled", "ResetButtonCallback", "AvatarContextMenuTarget",
];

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
                && let Some(value) = udim2_text(&text.as_bytes())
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
        LuaValue::Integer(number) => Ok(*number != 0),
        LuaValue::String(text) if text.as_bytes().eq_ignore_ascii_case(b"true") => Ok(true),
        LuaValue::String(text) if text.as_bytes().eq_ignore_ascii_case(b"false") => Ok(false),
        other => raise(format!("Unable to cast {} to bool", cast_name(engine, other))),
    }
}

#[doc(hidden)]
pub use crate::runtime::world::camera::in_script::number_param;

#[inline(never)]
#[doc(hidden)]
pub fn install_starter_debris(behaviors: &mut Behaviors, reflection: &Reflection, options: &crate::dispatch::Options) {
    // StarterGui / Debris (a Sound's members are engine::world's: world/sound.rs)
    if let Some(starter) = class(reflection, "StarterGui") {
        let server = options.server();
        // (core_settings.rs)
        if let Some(n) = name(reflection, "SetCore") {
            behaviors.add_method(starter, n, method(move |lua, engine, _, args| core_settings::set_core(lua, engine, args, server)));
        }
        // (GetCore yields on a server until the core scripts register the name: a client casts its name without the warning)
        if let Some(n) = name(reflection, "GetCore") {
            behaviors.add_method(starter, n, strings(QUIET_FIRST, method(move |lua, engine, _, args| {
                let name = args.string(1).map(|s| s.to_string_lossy()).unwrap_or_default();
                if !server && !GET_CORE.contains(&name.as_str()) {
                    return raise(format!("GetCore: {name} has not been registered by the CoreScripts"));
                }
                // (the user ids the player blocked: the client profile's social.blocked, where it gives them)
                if name == "GetBlockedUserIds" {
                    let profile = engine.profile();
                    if let Some(blocked) = profile.social.as_ref().and_then(|social| social.get("blocked")).and_then(serde_json::Value::as_array) {
                        let list = lua.create_table_with_capacity(blocked.len(), 0)?;
                        for id in blocked {
                            list.raw_push(id.as_f64().unwrap_or(0.0))?;
                        }
                        return Ok(values([LuaValue::Table(list)]));
                    }
                    // (none blocked: Studio 0.751, a play test's client, tools/parity/probes/service_answers.luau)
                    if !server {
                        return Ok(values([LuaValue::Table(lua.create_table()?)]));
                    }
                }
                // (what a 0.751 play test's client reads before any SetCore; a SetCore's value, once it took: core_settings.rs)
                if !server && matches!(name.as_str(), "ChatBarDisabled" | "ChatWindowPosition" | "ChatWindowSize") {
                    {
                        let state = engine.state.borrow();
                        let kept = match name.as_str() {
                            "ChatBarDisabled" => state.core_gui.chat_bar_disabled.as_ref(),
                            "ChatWindowPosition" => state.core_gui.chat_window_position.as_ref(),
                            _ => None,
                        };
                        if let Some(kept) = kept {
                            return Ok(values([crate::dispatch::lua::bindable::rebuild(lua, kept)?]));
                        }
                    }
                    if name == "ChatBarDisabled" {
                        return Ok(values([LuaValue::Boolean(false)]));
                    }
                    let (x, y) = if name == "ChatWindowSize" { (0.4, 0.34) } else { (0.0, 0.0) };
                    let udim = |scale| rbx_dom_weak::types::UDim::new(scale, 0);
                    let place = crate::dispatch::value::Value::UDim2(rbx_dom_weak::types::UDim2::new(udim(x), udim(y)));
                    return Ok(values([crate::dispatch::lua::convert::to_lua(lua, engine, &place)?]));
                }
                if !server && name == "TopbarEnabled" {
                    return Ok(values([LuaValue::Boolean(engine.state.borrow().core_gui.topbar_enabled())]));
                }
                if !server && let Some(index) = CORE_SWITCHES.iter().position(|(switch, _)| *switch == name) {
                    let on = engine.state.borrow().core_gui.settings[index].unwrap_or(CORE_SWITCHES[index].1);
                    return Ok(values([LuaValue::Boolean(on)]));
                }
                if !server && name == "ChatActive" && let Some(kept) = &engine.state.borrow().core_gui.chat_active {
                    return Ok(values([crate::dispatch::lua::bindable::rebuild(lua, kept)?]));
                }
                if !server && name.starts_with("Player") && name.ends_with("Event") {
                    let key = format!("r-engine.coreevent.{name}");
                    if let Ok(event @ LuaValue::UserData(_)) = lua.named_registry_value::<LuaValue>(&key) {
                        return Ok(values([event]));
                    }
                    let Some(class) = engine.reflection.class_id("BindableEvent") else { return Ok(values([LuaValue::Nil])) };
                    let event = core::create_named(&mut engine.state.borrow_mut(), &engine.reflection, class, "Event");
                    let event = instance_value(lua, engine, event)?;
                    lua.set_named_registry_value(&key, event.clone())?;
                    return Ok(values([event]));
                }
                let active = matches!(name.as_str(), "ChatActive" | "PointsNotificationsActive" | "BadgesNotificationsActive");
                Ok(values([if active { LuaValue::Boolean(true) } else { LuaValue::Nil }]))
            })));
        }
        // The core GUI switches (measured, 0.747, a playing client and a server: tools/parity/probes/service_answers.luau). Every
        // type starts enabled; SetCoreGuiEnabled(type, enabled) sets one, All sets every one, and GetCoreGuiEnabled(All) is true
        // when every one is. The enabled flag is cast first ("Argument 2 missing or nil", "Unable to cast string to bool", a
        // number is whether it is not 0), then the type ("Unable to cast double to CoreGuiType" for a number no item has, "...
        // Material to CoreGuiType" for another enum's item, an item's name or number taken). A server casts them, then warns
        // "StarterGui:SetCoreGuiEnabled must be called from a local script." and changes nothing, and GetCoreGuiEnabled warns the
        // same and answers false. (The switches are the engine state's, CoreGuiSwitches, which the recorder keeps.)
        if let Some(n) = name(reflection, "SetCoreGuiEnabled") {
            behaviors.add_method(starter, n, method(move |lua, engine, _, args| {
                let enabled = bool_param(engine, args.get(2), 2)?;
                let item = enum_param(lua, engine, args.get(1), 1, "CoreGuiType")?;
                if server {
                    engine.output("warn", "StarterGui:SetCoreGuiEnabled must be called from a local script.", None);
                    return Ok(none());
                }
                let mut state = engine.state.borrow_mut();
                let disabled = &mut state.core_gui.disabled;
                let kind = engine.reflection.enum_item_info(item).name.as_ref();
                if kind == "All" {
                    disabled.clear();
                    if !enabled {
                        let info = &engine.reflection.enums[engine.reflection.enum_item_info(item).enum_type as usize];
                        disabled.extend(info.items.iter().copied().filter(|&other| other != item));
                    }
                } else if enabled {
                    disabled.remove(&item);
                } else {
                    disabled.insert(item);
                }
                drop(state);
                if matches!(kind, "Chat" | "All") {
                    note_chat(engine, enabled, kind == "All");
                }
                Ok(none())
            }));
        }
        if let Some(n) = name(reflection, "GetCoreGuiEnabled") {
            behaviors.add_method(starter, n, method(move |lua, engine, _, args| {
                let item = enum_param(lua, engine, args.get(1), 1, "CoreGuiType")?;
                if server {
                    engine.output("warn", "StarterGui:GetCoreGuiEnabled must be called from a local script.", None);
                    return Ok(values([LuaValue::Boolean(false)]));
                }
                let state = engine.state.borrow();
                let disabled = &state.core_gui.disabled;
                let on = if engine.reflection.enum_item_info(item).name.as_ref() == "All" { disabled.is_empty() } else { !disabled.contains(&item) };
                Ok(values([LuaValue::Boolean(on)]))
            }));
        }
    }
    if let (Some(debris), Some(n)) = (class(reflection, "Debris"), name(reflection, "AddItem")) {
        behaviors.add_method(debris, n, method(|lua, engine, _, args| {
            // Measured in a playing client (Studio 0.744, tools/parity/probes/lifetime.luau): an item that is no Instance
            // raises "Unable to cast value to Object", a lifetime that is no number "Unable to cast string to double" (both at the
            // arguments' check), and what casts to no Instance (nil, a newproxy, a thread, an Enum) is ignored. The engine's timer step destroys the item, one of 0 or less at the next (scheduler.rs add_debris)
            let item = args.instance(1);
            let lifetime = if args.get(2).is_nil() { 10.0 } else { number_param(engine, args.get(2), 2, "double")? };
            if let Some(item) = item {
                super::lua::refs::admit(engine, super::lua::refs::Hold::Work, "AddItem")?;
                // (the scheduler keeps the item alive, lua/raw.rs collection, until Debris destroys it)
                let oldest = engine.state.borrow_mut().sched.add_debris(item, lifetime);
                if let Some(oldest) = oldest {
                    crate::dispatch::lua::instance::destroy(lua, engine, oldest)?;
                }
            }
            Ok(none())
        }));
    }
}

/// Read-only service properties where the dump gives no default or another one (readonly_properties.luau).
/// Studio 0.751 play tests give the same BaseUrl and PreferredPlayers on both sides.
#[inline(never)]
#[doc(hidden)]
pub fn install_read_only_answers(behaviors: &mut Behaviors, reflection: &Reflection, options: &crate::dispatch::Options) {
    // StudioTestService:GetTestArgs returns one nil outside a Studio test launch (Roblox's reference, stand_ins.luau).
    if let (Some(service), Some(n)) = (class(reflection, "StudioTestService"), name(reflection, "GetTestArgs")) {
        behaviors.add_method(service, n, constant(|_| Ok(LuaValue::Nil)));
    }
    let studio_play = options.studio && !options.edit_mode();
    let flags: &[(&str, &str, bool)] = &[
        ("Workspace", "FilteringEnabled", true),
        ("TextChatService", "ChatTranslationEnabled", false),
        ("VRService", "ThirdPersonFollowCamEnabled", true),
        ("TestService", "Enabled", true),
        ("Terrain", "IsSmooth", true),
    ];
    for &(class_name, member, value) in flags {
        if let (Some(owner), Some(n)) = (class(reflection, class_name), name(reflection, member)) {
            behaviors.add_getter(owner, n, getter(move |_, _, _| Ok(LuaValue::Boolean(value))));
        }
    }
    let numbers: &[(&str, &str, f64)] = &[
        ("Selection", "SelectionThickness", 0.02f32 as f64),
        ("Terrain", "ResizeIncrement", 1.0),
        ("Terrain", "SpecificGravity", 0.7f32 as f64),
    ];
    for &(class_name, member, value) in numbers {
        if let (Some(owner), Some(n)) = (class(reflection, class_name), name(reflection, member)) {
            behaviors.add_getter(owner, n, getter(move |_, _, _| Ok(LuaValue::Number(value))));
        }
    }
    if let (Some(terrain), Some(n)) = (class(reflection, "Terrain"), name(reflection, "ExtentsSize")) {
        behaviors.add_getter(terrain, n, getter(|lua, engine, _| Ok(convert::to_lua(lua, engine, &Value::Vector3(dom::Vector3::new(2044.0, 252.0, 2044.0)))?)));
    }
    if let (Some(content), Some(n)) = (class(reflection, "ContentProvider"), name(reflection, "BaseUrl")) {
        let url = if options.server() && !studio_play { "" } else { "https://www.roblox.com/" };
        behaviors.add_getter(content, n, getter(move |lua, _, _| Ok(string_value(lua, url)?)));
    }
    if let Some(players) = class(reflection, "Players") {
        // Keep a place's own setting. The Studio play default is independent of the current roster.
        if studio_play && let Some(n) = name(reflection, "PreferredPlayers") {
            behaviors.add_getter(players, n, getter(move |_, engine, id| {
                let preferred = engine.state.borrow().dom.at(id).stored(n).and_then(Value::as_number);
                Ok(LuaValue::Number(preferred.unwrap_or(1.0)))
            }));
        }
        // (the players in Players, as GetPlayers lists them)
        if let Some(n) = name(reflection, "NumPlayers") {
            behaviors.add_getter(players, n, getter(|_, engine, id| Ok(LuaValue::Number(joined_players(engine, id).len() as f64))));
        }
    }
}

/// What a client's HttpService:GetAsync, PostAsync or RequestAsync raises (a Studio play test's client, recorded: see their behaviour)
#[doc(hidden)]
pub fn client_http_refusal(member: &str) -> &'static str {
    if member == "PostAsync" { "API Disabled in RCC Channel" } else { "Http requests can only be executed by game server" }
}

/// Tables JSONEncode nests at most. Each level is native stack in the encoder (this copy, mlua's serde, serde_json): a
/// 1 MiB stack, a library host's main thread, held about 700 before it overflowed and ended the process. Roblox's limit is
/// not measured (a Studio probe of nesting up to 10,000 and of a cycle, on 2026-10-30, closed Studio); 256 is r-engine's.
const JSON_DEPTH: usize = 256;

/// Services.JsonSafe: engine values become JSON-encodable data as HttpService makes them (non-JSON types are dropped).
/// `path` holds the tables being copied: a table inside itself (that copy never ended, and overflowed the stack) and
/// nesting past [`JSON_DEPTH`] are the script's errors, as is a copy past r-engine's guard (lua/bindable.rs `Tally`: a table is
/// copied for each place it appears).
#[doc(hidden)]
pub fn json_safe(lua: &Lua, value: &LuaValue, path: &mut Vec<*const std::ffi::c_void>, tally: &mut super::lua::bindable::Tally) -> Result<LuaValue, Flow> {
    if let Err(message) = tally.add(if let LuaValue::String(text) = value { text.as_bytes().len() } else { 0 }) {
        return raise(message);
    }
    Ok(match value {
        LuaValue::Table(table) => {
            let pointer = table.to_pointer();
            if path.contains(&pointer) {
                // (Roblox's message as remembered, not measured: see JSON_DEPTH)
                return raise("tables cannot be cyclic");
            }
            if path.len() >= JSON_DEPTH {
                return raise(format!("tables nested more than {JSON_DEPTH} levels deep cannot be encoded"));
            }
            path.push(pointer);
            let result = lua.create_table()?;
            for pair in table.pairs::<LuaValue, LuaValue>() {
                let (key, item) = pair?;
                result.raw_set(key, json_safe(lua, &item, path, tally)?)?;
            }
            path.pop();
            LuaValue::Table(result)
        }
        LuaValue::Number(_) | LuaValue::Integer(_) | LuaValue::String(_) | LuaValue::Boolean(_) => value.clone(),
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
pub(crate) fn log_service_in(state: &State, game: InstanceId) -> Option<InstanceId> {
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
pub(crate) fn freeze_heartbeat(engine: &Rc<Engine>) {
    freeze_frame_event(engine, K::Heartbeat as NameId);
}

/// The render step's RenderStepped and PreRender reach the handlers they have now, before the pass over what the bindings deferred: one
/// connected in that pass runs from the next step (Roblox 0.751, a client: tools/parity/probes/weld_places_bindings.luau)
pub(crate) fn freeze_render_events(engine: &Rc<Engine>) {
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

/// A Player's movement, camera and mouse-lock modes, which a server's scripts set: (property, the name a client's refusal gives it)
const PLAYER_MODES: &[(&str, &str)] = &[
    ("DevCameraOcclusionMode", "DevCameraOcclusionMode"),
    ("DevComputerCameraMode", "DevComputerCameraMode"),
    ("DevComputerMovementMode", "DevComputerMovementMode"),
    ("DevTouchCameraMode", "DevTouchCameraMode"),
    ("DevTouchMovementMode", "DevTouchMovementMode"),
    ("DevEnableMouseLock", "DevEnableMouseLockOption"),
];

/// The properties whose own setter refuses a game script, after the value's cast but for RunContext's (measured, a playing client
/// and its server: at script identity 2 on 0.747 and 0.748, at 4 on 0.747; tools/parity/probes/refused_writes.luau, refused_writes_four.luau):
/// - Script.RunContext (reflection.rs CAPABILITY_WRITES), before its cast: a plugin's code (the edit run context) writes it through the setter it had, and
///   the harness's own code at `--identity 4` (Engine::capabilities) as the command bar's does ([`capability_write`]);
/// - Debris.MaxItems, whatever is written, the value it has too, for code without LocalUser (identity 4 writes it);
/// - a Player's UserId and DisplayName written anything but what they hold, for code without WritePlayer, which identity 4 lacks too; its
///   HasVerifiedBadge likewise (any value is cast as a condition is, `5` and `{}` true), each side in words of its own;
/// - on a client, a Player's [`PLAYER_MODES`], the values they have too, with a line in the log.
///
/// An edit run writes a Player's: its harness makes its Players itself (record/run.rs).
#[inline(never)]
#[doc(hidden)]
pub fn install_refused_writes(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let reflection = engine.reflection.clone();
    let n = |name: &str| reflection.name_id(name);
    if !engine.options.edit_mode() {
        for &(class_name, member, capability) in crate::dispatch::reflection::CAPABILITY_WRITES {
            let (Some(owner), Some(name)) = (class(&reflection, class_name), n(member)) else { continue };
            let write = format!("The current thread cannot write '{member}' (lacking capability {capability})");
            let need = reflection_data::caps_of(capability);
            behaviors.add_setter(owner, name, Rc::new(move |lua, engine, id, value| {
                if !reflection_data::holds(engine.capabilities(lua), need) {
                    return raise(write.clone());
                }
                capability_write(lua, engine, id, name, value)
            }));
        }
    }
    if let (Some(debris), Some(name)) = (class(&reflection, "Debris"), n("MaxItems")) {
        let need = reflection_data::caps_of("LocalUser");
        behaviors.add_setter(debris, name, Rc::new(move |lua, engine, id, value| {
            let cast = cast_write(lua, engine, id, name, &value)?;
            if !reflection_data::holds(engine.capabilities(lua), need) {
                return refused_write(engine, crate::dispatch::cost::OWN_WRITE_REFUSED, "The current thread cannot access 'DebrisService MaxItems is restricted' (lacking capability LocalUser)".into());
            }
            set_property(engine, id, name, cast);
            Ok(())
        }));
    }
    let (Some(player), Some(side)) = (class(&reflection, "Player"), crate::dispatch::lua::sides::side(engine)) else { return };
    for (member, label, price) in [("UserId", "Player's ID", crate::dispatch::cost::OWN_WRITE_REFUSED), ("DisplayName", "Player's display name", crate::dispatch::cost::DISPLAY_NAME_REFUSED)] {
        let Some(name) = n(member) else { continue };
        behaviors.add_setter(player, name, Rc::new(move |lua, engine, id, value| {
            let cast = cast_write(lua, engine, id, name, &value)?;
            if engine.state.borrow().dom.raw_get(id, name).is_some_and(|held| held.same(&cast)) {
                return Ok(());
            }
            refused_write(engine, price, format!("The current thread cannot set '{label}' (lacking capability WritePlayer)"))
        }));
    }
    if let Some(badge) = n("HasVerifiedBadge") {
        let refused = match side {
            crate::dispatch::lua::sides::Side::Client => "setHasVerifiedBadge can only be called by the backend server",
            crate::dispatch::lua::sides::Side::Server => "The current thread cannot set 'Player's Verified Badge Status' (lacking capability WritePlayer)",
        };
        behaviors.add_setter(player, badge, Rc::new(move |_, engine, id, value| {
            let on = !matches!(value, LuaValue::Nil | LuaValue::Boolean(false));
            let held = matches!(engine.state.borrow().dom.raw_get(id, badge), Some(Value::Bool(true)));
            if on == held { Ok(()) } else { raise(refused) }
        }));
    }
    if side == crate::dispatch::lua::sides::Side::Client {
        // The player's own menu settings have a different refusal from the developer's modes on Player
        // (docs_input_play_8 and a reading of 2026-12-23, clients on 0.751). RotationType, beside them, takes a script's write.
        for (member, label) in [
            ("ComputerMovementMode", "character movement mode for computer devices"),
            ("ComputerCameraMovementMode", "camera movement mode for computer devices"),
            ("TouchMovementMode", "character movement mode for touch devices"),
            ("TouchCameraMovementMode", "camera movement mode for touch devices"),
            ("ControlMode", "camera control mode"),
        ] {
            let (Some(settings), Some(name)) = (class(&reflection, "UserGameSettings"), n(member)) else { continue };
            behaviors.add_setter(settings, name, Rc::new(move |lua, engine, id, value| {
                cast_write(lua, engine, id, name, &value)?;
                raise(format!("The current thread cannot set '{label}' (lacking capability RobloxScript)"))
            }));
        }
        for &(member, label) in PLAYER_MODES {
            let Some(name) = n(member) else { continue };
            behaviors.add_setter(player, name, Rc::new(move |lua, engine, id, value| {
                cast_write(lua, engine, id, name, &value)?;
                engine.output_error_with_script(format!("Insufficent permissions to set {label}"), None, None, false);
                refused_write(engine, crate::dispatch::cost::PLAYER_MODE_REFUSED, format!("The current thread cannot set '{label}' (lacking capability RobloxScript)"))
            }));
        }
    }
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

/// A write its property's setter refuses, at what that costs a client past the error (cost.rs)
fn refused_write(engine: &Engine, price: f64, message: String) -> Result<(), Flow> {
    crate::dispatch::lua::cfunction::charge_error_work(engine, price);
    raise(message)
}

/// IntConstrainedValue's and DoubleConstrainedValue's Value (and its other name, ConstrainedValue: reflection.rs link_aliases): a write
/// is cast as the property's (an int64's rounds half away from zero), then kept within MinValue and MaxValue as they are at the write,
/// the minimum first, so MaxValue wins where MinValue is above it. Comparisons with a NaN limit hold nothing back, and a NaN stays one.
/// A value equal to the one held is not stored (-0 over 0 reads 0) and fires nothing. Changing a limit changes no value and fires its
/// own signal alone; a Clone keeps the value as it is, and so does a client's copy of a server's, past its own limits too (a file's
/// value is read as it is: not measured). ResetPropertyToDefault writes the default, within the limits too, and a TweenService tween's
/// steps are writes as any other. Measured in Roblox 0.747, a client and a server, two sessions alike:
/// tools/parity/probes/constrained_values.luau, probes/loopback/constrained_values.luau.
#[doc(hidden)]
pub fn install_constrained_values(behaviors: &mut Behaviors, reflection: &Reflection) {
    for class_name in ["IntConstrainedValue", "DoubleConstrainedValue"] {
        let Some(owner) = class(reflection, class_name) else { continue };
        behaviors.add_setter(owner, K::Value as NameId, Rc::new(|lua, engine, id, value| {
            if let Value::Number(number) = cast_write(lua, engine, id, K::Value as NameId, &value)? {
                write_constrained(engine, id, number);
            }
            Ok(())
        }));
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

/// A write of a CAPABILITY_WRITES property (reflection.rs) by code that holds its capability: Script.RunContext as the command bar's
/// identity 4 writes it in a playing client and a server (measured in Roblox 0.747, two captures each:
/// tools/parity/probes/identity_four.luau): the value cast as the property's ("Unable to assign property RunContext. Invalid value
/// "Nope" for enum RunContext"); a LocalScript keeps its own, firing nothing; a change fires Source's Changed and its property's
/// signal, then RunContext's; the same value fires nothing.
fn capability_write(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, name: NameId, value: LuaValue) -> Result<(), Flow> {
    let class = engine.state.borrow().dom.at(id).class;
    let Some(info) = engine.reflection.class_property(class, name).cloned() else { return Ok(()) };
    let cast = convert::coerce(lua, engine, &info, &value)?;
    if engine.reflection.is_a(class, "LocalScript") || engine.state.borrow().dom.raw_get(id, name).is_some_and(|old| old.same(&cast)) {
        return Ok(());
    }
    core::fire_computed_changed(&mut engine.state.borrow_mut(), &engine.reflection, id, K::Source as NameId);
    set_property(engine, id, name, cast);
    Ok(())
}
