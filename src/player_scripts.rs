//! Roblox's default player scripts: the `PlayerModule` (its CameraModule and ControlModule), `PlayerScriptsLoader` and
//! `RbxCharacterSounds` a server puts into `StarterPlayer.StarterPlayerScripts`, and the code of the `Animate` a character
//! gets. They are Roblox's code: r-engine holds none of it. It reads them at run time from the user's own Roblox Studio install
//! (found as r-interface finds Studio's fonts: [`install`]). Without an install the run warns once. Only an explicit
//! playerScripts request then runs r-engine's keyboard controls, with no Roblox source.
//! The legacy chat request event accompanies the player scripts, including the offline pair.
//!
//! Measured on a 0.747 playing client and its server (Roblox, headless and phone clients, R15 and R6 places, two
//! sessions each, 2026-12-03; docs/engine.md "Default player scripts"):
//! - **Where and when:** the server appends them to `StarterPlayerScripts` at its start, after its scripts' first
//!   resumption and the deferred work it left, before the first frame's resumptions: `PlayerModule`, then
//!   `PlayerScriptsLoader`, then `RbxCharacterSounds`, each only when `StarterPlayerScripts` has no child of its name (of
//!   any class: a place's own `PlayerModule` ModuleScript or a Folder of that name keeps Roblox's out, and a place's own
//!   `PlayerScriptsLoader` then requires the place's `PlayerModule`). They replicate as any child does, so a client copies
//!   them into its `PlayerScripts` after the place's own children and starts them in that order. A headless client gets
//!   them as a rendered or phone client does.
//! - **What:** the tree `ExtraContent/scripts/PlayerScripts/OldPlayerScripts.rbxp` describes for the `PlayerModule`,
//!   `PlayerScriptsLoader.rbxp` and `PlayerScriptsCommon.rbxp` for the other two: every script's `Source` was the
//!   install's file, byte for byte (each client script's hash, read at identity 8). A character's `Animate` holds the
//!   `Animate` of `content/avatar/scripts/humanoidAnimateR15_DEPRECATED_20260813.rbxm` (R15) or
//!   `humanoidAnimatePlayEmote.rbxm` (R6); its `Health` is `humanoidHealthRegenScript.rbxmx`'s, which r-engine's own `Health`
//!   already does (server.luau).
//! - **Order:** the server's `PlayerModule` lists its children in an order of its own, not the files': [`ORDER`].
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};

use crate::behaviors::{Engine, InstanceId};

#[doc(hidden)]
pub use r_engine_kinds::player_scripts::in_kinds;
pub use in_kinds::{Defaults, Node, install, install_with};
#[doc(hidden)]
pub use in_kinds::INSTALL;

/// The names a server puts into `StarterPlayerScripts`, in its order
pub const NAMES: [&str; 3] = ["PlayerModule", "PlayerScriptsLoader", "RbxCharacterSounds"];

/// The order a 0.747 server's `PlayerModule` lists the children of each of its folders in (measured: its descendants'
/// names, two sessions alike). A child the list does not name follows those it names, in the install's order.
const ORDER: &[(&str, &[&str])] = &[
    ("PlayerModule", &["CameraModule", "CommonUtils", "ControlModule"]),
    (
        "CameraModule",
        &[
            "MouseLockController", "ClassicCamera", "CameraUtils", "CameraInput", "CameraUI", "BaseCamera", "LegacyCamera", "BaseOcclusion", "VRBaseCamera",
            "CameraToggleStateController", "Invisicam", "OrbitalCamera", "Poppercam", "TransparencyController", "VehicleCamera", "VRCamera",
            "VRCameraTeleportDetector", "VRVehicleCamera", "ZoomController",
        ],
    ),
    ("VehicleCamera", &["VehicleCameraConfig", "VehicleCameraCore"]),
    ("CommonUtils", &["CharacterUtil", "CameraWrapper", "ConnectionUtil", "FlagUtil"]),
    (
        "ControlModule",
        &[
            "PathDisplay", "AvatarAbilitiesInterface", "BaseCharacterController", "ClickToMoveController", "ClickToMoveDisplay", "DynamicThumbstick", "Gamepad",
            "Keyboard", "TouchJump", "TouchThumbstick", "VehicleController", "VRNavigation",
        ],
    ),
];

/// The defaults of the install at `root`, read once a process (a second run reads them from memory, sharing their text)
pub fn defaults(root: &Path) -> Result<Arc<Defaults>, String> {
    static READ: OnceLock<Mutex<HashMap<PathBuf, Arc<Defaults>>>> = OnceLock::new();
    let read = READ.get_or_init(|| crate::behaviors::alloc::long_lived(|| Mutex::new(HashMap::new())));
    if let Some(found) = read.lock().ok().and_then(|read| read.get(root).cloned()) {
        return Ok(found);
    }
    let made = Arc::new(crate::behaviors::alloc::long_lived(|| load(root))?);
    if let Ok(mut read) = read.lock() {
        read.insert(root.to_path_buf(), made.clone());
    }
    Ok(made)
}

fn load(root: &Path) -> Result<Defaults, String> {
    let scripts = root.join("ExtraContent").join("scripts").join("PlayerScripts");
    let mut roots = Vec::new();
    for (file, name) in [("OldPlayerScripts.rbxp", "PlayerModule"), ("PlayerScriptsLoader.rbxp", "PlayerScriptsLoader"), ("PlayerScriptsCommon.rbxp", "RbxCharacterSounds")] {
        let path = scripts.join(file);
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let project = crate::behaviors::project::data_files::read_json(text.as_bytes()).map_err(|error| format!("{file}: {error}"))?;
        let node = project
            .pointer(&format!("/instanceHierarchy/tree/StarterPlayer/StarterPlayerScripts/{name}"))
            .ok_or_else(|| format!("{file}: no StarterPlayer.StarterPlayerScripts.{name}"))?;
        roots.push(build(&scripts, name, node).map_err(|error| format!("{file}: {error}"))?);
    }
    let avatar = root.join("content").join("avatar").join("scripts");
    let animate = |files: &[&str]| files.iter().find_map(|file| animate_source(&avatar.join(file)));
    Ok(Defaults {
        roots,
        // (the R15 one a 0.747 client runs; a later install without it runs the plain file, as Studio's own does then)
        animate_r15: animate(&["humanoidAnimateR15_DEPRECATED_20260813.rbxm", "humanoidAnimateR15.lua"]),
        animate_r6: animate(&["humanoidAnimatePlayEmote.rbxm"]),
    })
}

/// A project node (Rojo's form: `$className`, `$path` as a file, a folder or both, other keys its children) as a [`Node`]
fn build(base: &Path, name: &str, node: &serde_json::Value) -> Result<Node, String> {
    let paths: Vec<PathBuf> = match node.get("$path") {
        Some(serde_json::Value::String(path)) => vec![base.join(path)],
        Some(serde_json::Value::Array(paths)) => paths.iter().filter_map(|path| path.as_str()).map(|path| base.join(path)).collect(),
        _ => Vec::new(),
    };
    let file = paths.iter().find(|path| path.is_file());
    let folder = paths.iter().find(|path| path.is_dir());
    let source = match file {
        Some(file) => Some(Arc::<[u8]>::from(std::fs::read(file).map_err(|error| format!("{}: {error}", file.display()))?)),
        None => None,
    };
    let class = match node.get("$className").and_then(|class| class.as_str()) {
        Some(class) => known_class(class).ok_or_else(|| format!("{name}: class {class}"))?,
        None if source.is_some() => "ModuleScript",
        None => "Folder",
    };
    let mut children = Vec::new();
    if let Some(folder) = folder {
        children.extend(folder_children(folder)?);
    }
    if let Some(object) = node.as_object() {
        for (key, child) in object {
            if !key.starts_with('$') {
                children.retain(|existing: &Node| &*existing.name != key);
                children.push(build(base, key, child)?);
            }
        }
    }
    order(name, &mut children);
    Ok(Node { name: name.into(), class, source, children })
}

/// What a folder holds as Rojo reads it: `X.lua` a ModuleScript (its children `X/`'s), a folder with no `X.lua` a Folder
/// (or, holding `init.lua`, a ModuleScript of it)
fn folder_children(folder: &Path) -> Result<Vec<Node>, String> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?.flatten().map(|entry| entry.path()).collect();
    entries.sort();
    let mut out = Vec::new();
    for path in &entries {
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else { continue };
        if path.is_file() {
            if path.extension().is_some_and(|extension| extension == "lua" || extension == "luau") && stem != "init" {
                let source = Arc::<[u8]>::from(std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?);
                let sub = folder.join(stem);
                let children = if sub.is_dir() { folder_children(&sub)? } else { Vec::new() };
                let mut node = Node { name: stem.into(), class: "ModuleScript", source: Some(source), children };
                order(stem, &mut node.children);
                out.push(node);
            }
        } else if path.is_dir() && !entries.iter().any(|other| other.is_file() && other.file_stem().and_then(|s| s.to_str()) == Some(stem)) {
            let init = ["init.lua", "init.luau"].iter().map(|file| path.join(file)).find(|init| init.is_file());
            let source = match init {
                Some(init) => Some(Arc::<[u8]>::from(std::fs::read(&init).map_err(|error| format!("{}: {error}", init.display()))?)),
                None => None,
            };
            let class = if source.is_some() { "ModuleScript" } else { "Folder" };
            let mut node = Node { name: stem.into(), class, source, children: folder_children(path)? };
            order(stem, &mut node.children);
            out.push(node);
        }
    }
    Ok(out)
}

fn known_class(class: &str) -> Option<&'static str> {
    ["ModuleScript", "LocalScript", "Script", "Folder", "StringValue"].into_iter().find(|known| *known == class)
}

/// `children` of `parent` in [`ORDER`]'s order
fn order(parent: &str, children: &mut [Node]) {
    let Some((_, names)) = ORDER.iter().find(|(name, _)| *name == parent) else { return };
    children.sort_by_key(|child| names.iter().position(|name| *name == &*child.name).unwrap_or(names.len()));
}

/// The `Source` of the `Animate` LocalScript in a model file, or a plain file's text
fn animate_source(path: &Path) -> Option<Arc<[u8]>> {
    let bytes = std::fs::read(path).ok()?;
    if path.extension().is_some_and(|extension| extension == "lua") {
        return Some(Arc::from(bytes));
    }
    crate::behaviors::project::check_binary(&bytes).ok()?;
    let dom = rbx_binary::from_reader(bytes.as_slice()).ok()?;
    let animate = dom.descendants().find(|instance| instance.name == "Animate" && instance.class == "LocalScript")?;
    let source = animate.properties.iter().find(|(name, _)| name.as_str() == "Source").map(|(_, value)| value)?;
    match source {
        rbx_dom_weak::types::Variant::String(text) => Some(Arc::from(text.as_bytes())),
        _ => None,
    }
}

/// Whether `engine`'s run gets the defaults: its client profile's `playerScripts`, else whether it is a play `session`: r-engine's own
/// loopback run with no harness on either side. A host's loopback (r-interface's stories, whose client is the host's own) gets them only
/// when its profile asks, so a story's output stays as it was.
pub fn wanted(engine: &Engine, session: bool) -> bool {
    engine.options.profile.player_scripts.unwrap_or(session)
}

/// Use the install when present. Only a missing install permits our own keyboard controls.
fn found(engine: &Engine) -> Option<Arc<Defaults>> {
    let Some(root) = install() else {
        engine.warn(MISSING);
        return wanted(engine, false).then(keyboard_defaults);
    };
    match defaults(&root) {
        Ok(defaults) => Some(defaults),
        Err(error) => {
            engine.warn(format!("{MISSING_READ}: {error}"));
            None
        }
    }
}

/// What a run that wants the defaults and finds no install says
pub const MISSING: &str = "Roblox's default player scripts (PlayerModule, PlayerScriptsLoader, RbxCharacterSounds and a character's Animate) are missing: no Roblox Studio install was found to read them from (R_INTERFACE_ROBLOX_CONTENT names its content folder)";
const MISSING_READ: &str = "Roblox's default player scripts are missing: the Studio install's could not be read";

/// A server whose run gets the defaults, before any of its scripts runs: the install's defaults read (or said once to be
/// missing), so the characters it loads get the default Animate's code from the first one on
pub fn prepare(engine: &Engine) {
    *engine.player_animate.borrow_mut() = found(engine);
}

// Only an explicit playerScripts request gets our own keyboard controls without Studio. Keep them a pair:
// neither load a place's own module nor hand a place's loader a module with a different interface.
static KEYBOARD: OnceLock<Arc<Defaults>> = OnceLock::new();

fn keyboard_defaults() -> Arc<Defaults> {
    Arc::clone(KEYBOARD.get_or_init(|| crate::behaviors::alloc::long_lived(|| {
        let script = |name: &str, class: &'static str, code: &[u8]| Node {
            name: name.into(),
            class,
            source: Some(Arc::from(code)),
            children: Vec::new(),
        };
        Arc::new(Defaults {
            roots: vec![
                script(NAMES[0], "ModuleScript", include_bytes!("player_scripts/keyboard.luau")),
                script(NAMES[1], "LocalScript", b"require(script.Parent:WaitForChild('PlayerModule')):GetControls():Enable()"),
            ],
            ..Defaults::default()
        })
    })))
}

/// Install the default chat request and any missing default player scripts after the server's first resumption.
/// Return whether deferred events need flushing.
pub fn insert(engine: &Rc<Engine>) -> bool {
    let Some(defaults) = engine.player_animate.borrow().clone() else { return false };
    // An install can supply a character's Animate alone, with no player script projects.
    if defaults.roots.is_empty() {
        return false;
    }
    let chat = legacy_chat(engine).is_some();
    let game = engine.world().game;
    let Some(starter) = crate::behaviors::services::find_service(engine, game, "StarterPlayer") else { return true };
    let Some(folder) = crate::behaviors::lua::instance::find_first_child(engine, starter, Some(b"StarterPlayerScripts"), false) else { return true };
    crate::behaviors::project::materialize_deep(engine, folder);
    let taken = |root: &Node| crate::behaviors::lua::instance::find_first_child(engine, folder, Some(root.name.as_bytes()), false).is_some();
    if KEYBOARD.get().is_some_and(|pair| Arc::ptr_eq(pair, &defaults)) && defaults.roots.iter().any(taken) {
        return chat;
    }
    for root in &defaults.roots {
        if taken(root) {
            continue;
        }
        // (RbxCharacterSounds' work is r-engine's own, world/character_sounds.rs: as true to a client's sound log as Roblox's script and
        // cheaper, so its LocalScript comes without the code)
        let sounds = &*root.name == "RbxCharacterSounds";
        if let Some(made) = make(engine, root, !sounds) {
            if sounds {
                engine.default_sounds.set(true);
            }
            let _ = crate::behaviors::lua::instance::set_parent(engine, made, Some(folder));
        }
    }
    true
}

/// A legacy chat bar sends through a replicated RemoteEvent (Studio 0.751, player_chatted_legacy).
/// Set up the request endpoint only. Delivery to players belongs to the chat scripts.
fn legacy_chat(engine: &Rc<Engine>) -> Option<()> {
    use crate::behaviors::lua::instance::{find_first_child, set_parent};
    use crate::behaviors::services::starting::held;

    const EVENTS: &str = "DefaultChatSystemChatEvents";
    let chat = held(engine, "Chat")?;
    let text = held(engine, "TextChatService")?;
    let reflection = &engine.reflection;
    {
        let state = engine.state.borrow();
        if !state.dom.boolean(chat, reflection.name_id("LoadDefaultChat")?)?
            || state.dom.raw_get(text, reflection.name_id("ChatVersion")?)?.as_enum()? != reflection.enum_item("ChatVersion", "LegacyChatService")? {
            return None;
        }
    }
    let storage = held(engine, "ReplicatedStorage")?;
    if find_first_child(engine, storage, Some(EVENTS.as_bytes()), false).is_some() {
        return None;
    }
    let folder = reflection.class_id("Folder")?;
    let remote = reflection.class_id("RemoteEvent")?;
    let (events, request) = {
        let mut state = engine.state.borrow_mut();
        let events = crate::behaviors::instance::create_named(&mut state, reflection, folder, EVENTS);
        let request = crate::behaviors::instance::create_named(&mut state, reflection, remote, "SayMessageRequest");
        (events, request)
    };
    set_parent(engine, request, Some(events)).ok()?;
    set_parent(engine, events, Some(storage)).ok()?;
    Some(())
}

/// `node` and what it holds, made out of the DataModel (`code`: with its own source)
fn make(engine: &Engine, node: &Node, code: bool) -> Option<InstanceId> {
    let class = engine.reflection.class_id(node.class)?;
    let id = {
        let mut state = engine.state.borrow_mut();
        let id = crate::behaviors::instance::create_named(&mut state, &engine.reflection, class, &node.name);
        if let (Some(source), true) = (&node.source, code) {
            state.dom.at_mut(id).set_pinned_source(Some(source.clone()));
        }
        id
    };
    for child in &node.children {
        if let Some(made) = make(engine, child, true) {
            let _ = crate::behaviors::lua::instance::set_parent(engine, made, Some(id));
        }
    }
    Some(id)
}

pub use r_engine_engine::in_engine::animate;

/// A loopback client run by a harness, which starts none of the place's scripts: its copies of the defaults it was sent (the
/// children of `StarterPlayerScripts` of [`NAMES`]), started in its `PlayerScripts` as a client starts them, and put there first where
/// the client has no copies yet (a host's own client: record/run.rs `begin_server`)
pub fn start_on_client(lua: &crate::luau::Lua, engine: &Rc<Engine>) -> crate::luau::Result<()> {
    let Some(player) = engine.world().local_player else { return Ok(()) };
    let game = engine.world().game;
    let Some(starter) = crate::behaviors::services::find_service(engine, game, "StarterPlayer") else { return Ok(()) };
    let Some(folder) = crate::behaviors::lua::instance::find_first_child(engine, starter, Some(b"StarterPlayerScripts"), false) else { return Ok(()) };
    let Some(scripts) = engine.reflection.class_id("PlayerScripts").and_then(|class| engine.state.borrow().dom.find_child_of_class(player, class)) else { return Ok(()) };
    // (in StarterPlayerScripts' order, as a client copies its children)
    let mut sent: Vec<InstanceId> = NAMES.iter().filter_map(|name| crate::behaviors::lua::instance::find_first_child(engine, folder, Some(name.as_bytes()), false)).collect();
    {
        let state = engine.state.borrow();
        let children = &state.dom.at(folder).children;
        sent.sort_by_key(|id| children.iter().position(|child| child == id));
    }
    let mut copies = Vec::new();
    for child in sent {
        let name = engine.state.borrow().dom.at(child).name.clone();
        if let Some(copy) = crate::behaviors::lua::instance::find_first_child(engine, scripts, Some(name.as_bytes()), false) {
            copies.push(copy);
        } else if let Some(copy) = crate::behaviors::lua::instance::clone(engine, child) {
            let _ = crate::behaviors::lua::instance::set_parent(engine, copy, Some(scripts));
            copies.push(copy);
        }
    }
    let local = engine.reflection.class_id("LocalScript");
    for copy in copies {
        let starts: Vec<InstanceId> = {
            let state = engine.state.borrow();
            std::iter::once(copy).chain(state.dom.descendants(copy)).filter(|&id| Some(state.dom.at(id).class) == local).collect()
        };
        for script in starts {
            crate::behaviors::scripts::start_now(lua, engine, script)?;
        }
    }
    Ok(())
}

