//! Mounting models and snapshots into a running engine.

use super::*;
pub use r_engine_engine::project::in_engine::*;
use r_engine_engine::in_base::try_state_dir;
use r_engine_engine::{alloc, files, record, world};
use r_engine_engine::{lua::modules, project::conversion_digest};
use r_engine_engine::instance as core;
use r_engine_engine::services;
use rbx_dom_weak::WeakDom;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::path::Path;
use std::path::PathBuf;
use std::rc::Rc;

fn load_studio_index(engine: &Engine, path: &str) -> Option<std::sync::Arc<StudioIndex>> {
    let (read_dirs, write_dir) = shared_store_dirs(&engine.options.repo, "studio");
    load_studio_index_in(path, &read_dirs, write_dir.as_deref())
}

// Directory mounting never contributes to a serialized model or snapshot plan.
#[path = "../mount/tree.rs"]
mod tree;
pub use tree::*;

/// A mounted model file's instances made under `parent`; with `name` (Rojo: a model file is one instance, named by its file or
/// its project node) a single top instance takes that name. Each is a child of its own (never merged into one of its name).
#[doc(hidden)]
pub fn instantiate_model(engine: &Engine, plan: &ModelPlan, name: Option<&str>, parent: InstanceId) -> Option<InstanceId> {
    let created = plan.instantiate(engine, Some(parent));
    if let (Some(name), [root]) = (name, created.as_slice()) {
        let mut state = engine.state.borrow_mut();
        core::raw_set_silent(&mut state, &engine.reflection, *root, K::Name as NameId, Value::String(Str::from(name)));
    }
    let state = engine.state.borrow();
    match name {
        Some(name) => created.iter().copied().find(|root| state.dom.at(*root).name.as_bytes() == name.as_bytes()),
        None => created.first().copied(),
    }
}

/// A model file's instances: a Studio model (.rbxm / .rbxmx), or Rojo's JSON model (.model.json),
/// whose top instance is named after the file (one that does not decode, or one Rojo would reject, is reported here),
/// and whether reading it noted anything (also reported here: [`decode_model`]). Their rotations are as a client
/// receives them (received.rs). None when it does not decode or holds nothing.
fn decode_model_file(engine: &Engine, path: &str, bytes: &[u8]) -> Option<(WeakDom, bool)> {
    let file_name = Path::new(path).file_name()?.to_string_lossy();
    let mut noted = false;
    let model_name = json_rule_name(&file_name).strip_suffix(".model.json")
        .or_else(|| ends_with_ignore_ascii_case(&file_name, ".jsonc").then(|| file_stem(&file_name)));
    let mut dom = if model_name.is_none() {
        match decode_model(bytes) {
            Ok((dom, notes)) => {
                noted = !notes.is_empty();
                warn_notes(engine, path, &notes);
                dom
            }
            Err(message) => {
                engine.warn(format!("{path}: {message}; not mounted"));
                return None;
            }
        }
    } else {
        // (the top instance's `id`, for Rojo's Ref attributes: parsed in the same pass and kept by path)
        match json_model::decode_with_id(bytes, model_name.unwrap_or_default()) {
            Ok(Some((dom, id))) => {
                if let Ok(mut ids) = model_json_ids().lock() {
                    match id {
                        Some(id) => alloc::long_lived(|| ids.insert(path.to_string(), id)),
                        None => ids.remove(path),
                    };
                }
                dom
            }
            Ok(None) => {
                if let Ok(mut ids) = model_json_ids().lock() {
                    ids.remove(path);
                }
                return None;
            }
            Err(message) => {
                if let Ok(mut ids) = model_json_ids().lock() {
                    ids.remove(path);
                }
                engine.warn(format!("{path}: {message}; not mounted"));
                return None;
            }
        }
    };
    received::as_received(&mut dom);
    Some((dom, noted))
}

/// Rojo's Ref attributes, as `rojo build` 7.6.1 resolves them once a project's tree is built (kit
/// parity-backlog/probe/rojo-properties, group refs): an instance's id is its node's `$id`, its meta file's `id` or its .model.json's
/// top `id`, unless it has a string `Rojo_Id` attribute, which wins; each `Rojo_Target_<Property>` attribute naming the id of one
/// instance sets that Ref property to it. An id no instance or two have sets nothing, nor does a property the class lacks or
/// `Name`; a value that is no string is reported as Rojo warns of it; a property that is no Ref is reported in rbx_binary's words,
/// as Rojo refuses the build. A ViewportFrame's CurrentCamera stays nil, as in the model files read here (plan/in_project.rs): Rojo writes it to the
/// place, and Studio reads nothing of it (Studio 0.751 with a place Rojo 7.8.0 built, in Edit mode and on a play test's server and client).
/// The attributes stay. Nothing to do (the usual case) costs a check of two empty lists.
pub fn resolve_rojo_refs(engine: &Engine) {
    let (ids, holders) = {
        let mut state = engine.state.borrow_mut();
        if state.project.rojo_refs.is_empty() {
            state.project.rojo_ids.clear();
            return;
        }
        (std::mem::take(&mut state.project.rojo_ids), std::mem::take(&mut state.project.rojo_refs))
    };
    let reflection = &engine.reflection;
    let mut warnings = Vec::new();
    {
        let mut state = engine.state.borrow_mut();
        let alive = |state: &State, id: InstanceId| state.dom.get(id).is_some();
        // (each instance's id: the last noted, then its Rojo_Id attribute)
        let mut id_of: FxHashMap<InstanceId, Box<str>> = FxHashMap::default();
        for (instance, id) in ids {
            id_of.insert(instance, id);
        }
        for &holder in &holders {
            if !alive(&state, holder) {
                continue;
            }
            if let Some(Value::String(id)) = state.dom.at(holder).cold().attributes.get(b"Rojo_Id") {
                id_of.insert(holder, Box::from(id.to_str_lossy().as_ref()));
            }
        }
        // (an id two instances have names neither)
        let mut by_id: FxHashMap<Box<str>, Option<InstanceId>> = FxHashMap::default();
        for (instance, id) in id_of {
            if alive(&state, instance) {
                by_id.entry(id).and_modify(|found| *found = None).or_insert(Some(instance));
            }
        }
        let mut seen = FxHashSet::default();
        for holder in holders {
            if !seen.insert(holder) || !alive(&state, holder) {
                continue;
            }
            let targets: Vec<(String, Value)> = state.dom.at(holder).cold().attributes.iter().filter_map(|(name, value)| {
                let name = name.to_str_lossy();
                name.starts_with("Rojo_Target_").then(|| (name.into_owned(), value.clone()))
            }).collect();
            for (attribute, value) in targets {
                let property = &attribute["Rojo_Target_".len()..];
                let Value::String(id) = &value else {
                    let kind = record::in_engine::attribute_variant(engine, &value).map_or_else(|| "another type".to_string(), |variant| format!("{:?}", variant.ty()));
                    warnings.push(format!("Attribute {attribute} is of type {kind} when it was expected to be a String"));
                    continue;
                };
                let Some(&Some(target)) = by_id.get(id.to_str_lossy().as_ref()) else { continue };
                let class = state.dom.at(holder).class;
                let Some(info) = reflection.name_id(property).and_then(|name| reflection.class_property(class, name)) else { continue };
                if property == "Name" || property == "CurrentCamera" && &*reflection.class(class).name == "ViewportFrame" {
                    continue;
                }
                if info.instance_type.is_none() {
                    let name = String::from_utf8_lossy(state.dom.at(holder).name.as_bytes()).into_owned();
                    if let Some(problem) = json_model::ref_refused(&reflection.class(class).name, &name, property) {
                        let full_name = state.dom.full_name(reflection, holder);
                        warnings.push(format!("{} (Rojo refuses the build); {attribute} not applied", json_model::named(&problem, &name, &full_name)));
                    }
                    continue;
                }
                if info.instance_class.is_some_and(|wanted| !reflection.class(state.dom.at(target).class).is_a(wanted)) {
                    continue;
                }
                core::raw_set_silent(&mut state, reflection, holder, info.name, Value::Instance(target));
            }
        }
    }
    for warning in warnings {
        engine.warn(warning);
    }
}

/// A mounted model file converted: read, decoded and converted, or, in a process that keeps compiled
/// modules (a service), the plan kept for the file while its size and modification time are unchanged
/// (a sim mounts the same bundle file run after run; one whose reading noted something is read again, so each run
/// reports it). None, reported, when it does not read or decode.
#[doc(hidden)]
pub fn mounted_plan(engine: &Engine, path: &str) -> Option<std::sync::Arc<ModelPlan>> {
    type Entry = (files::Stamp, std::sync::Arc<ModelPlan>);
    type Kept = std::sync::Mutex<FxHashMap<String, Entry>>;
    static KEPT: std::sync::OnceLock<Kept> = std::sync::OnceLock::new();
    let keep = modules::in_base::keeping_between_runs();
    let frozen = modules::in_project::is_batch_frozen();
    let file_path = Path::new(path);
    let known = if keep {
        let kept = KEPT.get_or_init(|| alloc::long_lived(Kept::default));
        kept.lock().ok().and_then(|map| map.get(path).cloned())
    } else {
        None
    };
    if frozen && let Some((kept_stamp, plan)) = known {
        files::note_stamp(file_path, Some(kept_stamp));
        return Some(plan);
    }
    let stamp = files::stamp(file_path);
    files::note_stamp(file_path, stamp);
    if let Some((kept_stamp, plan)) = known {
        if Some(kept_stamp) == stamp {
            return Some(plan);
        }
    }
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            engine.warn(format!("{path}: {error}; not mounted"));
            return None;
        }
    };
    let (dom, noted) = decode_model_file(engine, path, &bytes)?;
    let plan = std::sync::Arc::new(ModelPlan::new(&engine.reflection, &dom, dom.root().children()));
    if let (true, Some(stamp), false) = (keep, stamp, noted) {
        let kept = KEPT.get_or_init(|| alloc::long_lived(Kept::default));
        let plan = alloc::long_lived(|| std::sync::Arc::new(ModelPlan::clone_compacted(&plan)));
        if let Ok(mut map) = kept.lock() {
            if !frozen {
                map.retain(|other, (other_stamp, _)| files::stamp(Path::new(other)) == Some(*other_stamp));
            }
            alloc::long_lived(|| map.insert(path.to_string(), (stamp, plan.clone())));
        }
        return Some(plan);
    }
    Some(plan)
}

/// The contents of directory `path` mounted as the children of `instance`, as a mounted root's
/// directories are (scripts by suffix, `init` scripts making modules with children, Folders, JSON
/// modules, models): a record harness's own modules.
pub fn mount_children(engine: &Engine, path: &str, instance: InstanceId) -> MountCounts {
    let mut mount = MountCounts::default();
    let node = listed(normalize(path).trim_end_matches('/').to_string());
    engine.state.borrow_mut().dom.reserve(node.approx_instances);
    mount_directory(engine, &node, instance, &mut mount, "");
    keep_listing(engine, node);
    mount
}

/// The Studio names of mounted scripts and folders whose names a file system cannot hold (a colon, a
/// slash, a trailing dot), from a sync tool's `<project>/<STUDIO_NAME_MAP>` (`{"files": {"<root>/<Service>/
/// .../<file>": {"studioPathParts": [...]}}}`): each entry maps a file's path to its Studio path parts,
/// and every mounted instance on that path whose name differs takes its Studio name, as the sync gives
/// it in Studio. Entries of roots that are not mounted, or whose instances are missing, change nothing.
/// Returns how many instances were renamed.
pub fn apply_studio_names(engine: &Engine, roots: &[String]) -> usize {
    let mut renamed = 0;
    let mut seen = FxHashSet::default();
    for root in roots {
        let normalized = normalize(root).trim_end_matches('/').to_string();
        let project_root = parent_path(&normalized);
        let root_name = normalized.rsplit('/').next().unwrap_or_default().to_string();
        if project_root.is_empty() || root_name.is_empty() || !seen.insert(normalized.clone()) {
            continue;
        }
        let Some(map) = read_json(&format!("{project_root}/{STUDIO_NAME_MAP}")) else { continue };
        let Some(files) = map.get("files").and_then(|f| f.as_object()) else { continue };
        for (key, entry) in files {
            let disk: Vec<&str> = key.split('/').collect();
            let Some(studio) = entry.get("studioPathParts").and_then(|p| p.as_array()) else { continue };
            let studio: Vec<&str> = studio.iter().filter_map(|part| part.as_str()).collect();
            if disk.len() != studio.len() || disk.len() < 3 || disk[0] != root_name {
                continue;
            }
            renamed += rename_studio_path(engine, &disk[1..], &studio[1..]);
        }
    }
    renamed
}

/// One name-map entry below a root (`Service/.../<file>` on disk and in Studio): walks the mounted
/// instances by either name and renames those whose Studio name differs.
fn rename_studio_path(engine: &Engine, disk: &[&str], studio: &[&str]) -> usize {
    let file_part = |part: &str| -> String {
        if INIT_SCRIPTS.iter().any(|(name, _)| part.eq_ignore_ascii_case(name)) {
            return String::new();
        }
        script_info(part).map(|(name, _)| name.to_string()).unwrap_or_else(|| part.to_string())
    };
    let game = engine.world().game;
    let Some(mut current) = services::in_engine::find_service(engine, game, disk[0]) else { return 0 };
    let mut renamed = 0;
    let last = disk.len() - 1;
    for index in 1..disk.len() {
        let (disk_name, studio_name) = if index == last { (file_part(disk[index]), file_part(studio[index])) } else { (disk[index].to_string(), studio[index].to_string()) };
        if disk_name.is_empty() {
            break;
        }
        let mut state = engine.state.borrow_mut();
        let Some(child) = find_child(&state, current, &disk_name).or_else(|| find_child(&state, current, &studio_name)) else { return renamed };
        if state.dom.at(child).name.as_bytes() != studio_name.as_bytes() {
            core::raw_set_silent(&mut state, &engine.reflection, child, K::Name as NameId, Value::String(Str::from(studio_name.as_str())));
            renamed += 1;
        }
        current = child;
    }
    renamed
}

fn mount_stand_in(engine: &Engine, parent: InstanceId, name: &str, file: &str) -> bool {
    let reflection = &engine.reflection;
    let mut state = engine.state.borrow_mut();
    if find_child(&state, parent, name).is_some() {
        return false;
    }
    let Some(source) = stand_in_source(file) else { return false };
    let module = core::create_named(&mut state, reflection, reflection.k(KClass::ModuleScript).unwrap(), name);
    let instance = state.dom.at_mut(module);
    instance.set_source(Some(source));
    instance.set_stand_in(Some(Rc::from(file)));
    state.dom.attach(module, parent);
    true
}

/// Mounts package stand-ins where the place's Studio hierarchy has them (or, without a snapshot,
/// into ReplicatedStorage.Packages / ReplicatedStorage.*.Packages) unless the roots provide them.
pub fn mount_stand_in_packages(engine: &Engine, roots: &[String]) -> u32 {
    let mut mounted = 0;
    let game = engine.world().game;
    if let Some(snapshot) = find_hierarchy_snapshot(roots) {
        let Some(index) = load_studio_index(engine, &snapshot) else { return 0 };
        let limit = index.node_count();
        let mut ancestors = Vec::new();
        for &node in index.stand_ins() {
            let Ok(name) = std::str::from_utf8(index.name(node)) else { continue };
            let Some(file) = stand_in_file(name) else { continue };
            ancestors.clear();
            let mut cur = index.parent(node);
            let mut steps = 0usize;
            while cur != 0 && index.parent(cur) != 0 && steps < limit {
                ancestors.push(cur);
                cur = index.parent(cur);
                steps += 1;
            }
            let mut target = Some(game);
            for &ancestor in ancestors.iter().rev() {
                let state = engine.state.borrow();
                target = target.and_then(|t| state.dom.find_child(t, index.name(ancestor)));
            }
            if let Some(target) = target
                && mount_stand_in(engine, target, name, file)
            {
                mounted += 1;
            }
        }
        return mounted;
    }
    let replicated = find_child(&engine.state.borrow(), game, "ReplicatedStorage");
    let Some(replicated) = replicated else { return 0 };
    let candidates: Vec<InstanceId> = {
        let state = engine.state.borrow();
        let mut list: Vec<InstanceId> = find_child(&state, replicated, "Packages").into_iter().collect();
        for &child in &state.dom.at(replicated).children {
            if let Some(packages) = find_child(&state, child, "Packages") {
                list.push(packages);
            }
        }
        list
    };
    for folder in candidates {
        if mount_stand_in(engine, folder, "ui-labs", "ui-labs.luau") {
            mounted += 1;
        }
    }
    mounted
}

/// Loads the Studio hierarchy of the place the roots belong to and serves Studio-only instances
/// from it (Hooks.Materialize). Returns the snapshot path used.
pub fn use_studio_hierarchy(engine: &Engine, roots: &[String]) -> Option<String> {
    let path = find_hierarchy_snapshot(roots)?;
    let index = load_studio_index(engine, &path)?;
    let mut sources = FxHashMap::default();
    for (_, file) in PACKAGE_STAND_INS {
        if let Some(source) = stand_in_source(file) {
            sources.insert(file.to_string(), source);
        }
    }
    let mut state = engine.state.borrow_mut();
    state.project.studio = Some(Studio { game: engine.world().game, index: index.clone(), joined: false });
    state.project.stand_in_sources = sources;
    state.project.hierarchy_path = Some(path.clone());
    // A directory that holds only scripts stands for an instance the place keeps (a Part a script sits in, as a script
    // sync tool lays a place's scripts out: a published place holds those Parts while the source tree has only their
    // scripts): it takes the class the hierarchy gives its path, and is Studio-only otherwise (its properties are the
    // class's defaults; the place's own values are place content's: mount_place_content). A Folder, a script class or a
    // service there leaves it a Folder.
    let reflection = &engine.reflection;
    let folder = reflection.k(KClass::Folder);
    for id in std::mem::take(&mut state.project.implicit_dirs) {
        if state.dom.get(id).is_none() || Some(state.dom.at(id).class) != folder {
            continue;
        }
        let Some(node) = studio_node_of(&mut state, id) else { continue };
        let Some(class) = reflection.class_id(index.class_name(node)) else { continue };
        if Some(class) == folder || reflection.class(class).service || reflection.is_k(class, KClass::LuaSourceContainer) {
            continue;
        }
        state.dom.set_class(reflection, id, class);
        state.dom.at_mut(id).set_flag(flags::STUDIO_ONLY, true);
    }
    Some(path)
}

fn mount_stepping(engine: &Engine, target: InstanceId, start: WorkspaceStart) {
    if target != engine.world().workspace { return; }
    let set = |property: &str, value: Value| if let Some(name) = engine.reflection.name_id(property) {
        core::raw_set_silent(&mut engine.state.borrow_mut(), &engine.reflection, target, name, value);
    };
    if let Some(policy) = start.stream_out { set("StreamOutBehavior", Value::EnumItem(policy)); }
    if !engine.options.physics { return; }
    if let Some(method) = start.stepping { set("PhysicsSteppingMethod", Value::EnumItem(method)); }
    if let Some(fluid) = start.fluid { set("FluidForces", Value::EnumItem(fluid)); }
    if let Some(density) = start.density { set("AirDensity", Value::Number(density as f64)); }
    if let Some(wind) = start.wind { set("GlobalWind", Value::Vector3(wind)); }
    if start.other_solver { world::physics::warn_place_solver(engine); }
    // TouchesUseCollisionGroups: when on, "parts in different groups set to not collide will ignore collisions and touch
    // events" (its reference page). The engine knows the member (not scriptable), so its default would hide the saved value.
    if let Some(on) = start.touch_groups { set("TouchesUseCollisionGroups", Value::Bool(on)); }
}

#[doc(hidden)]
pub fn mount_http(engine: &Engine, target: InstanceId, http: Option<bool>) {
    let (Some(on), Some(name)) = (http, engine.reflection.name_id("HttpEnabled")) else { return };
    core::raw_set_silent(&mut engine.state.borrow_mut(), &engine.reflection, target, name, Value::Bool(on));
}

/// A place snapshot's Lighting values (GlobalShadows, Brightness, the time of day, GeographicLatitude, the fog and the rest, its
/// attributes and tags, and Technology, which the engine doesn't model), given to the run's Lighting before its children are made, as
/// a Rojo project's `$properties` are ([`ModelPlan::merge_root_into`]): a place's scripts read the place's saved Lighting, as a Roblox
/// client's and server's do. `plan`: the snapshot root's (one root, the service).
fn mount_lighting(engine: &Engine, target: InstanceId, plan: &ModelPlan) {
    let lighting = engine.state.borrow().dom.at(target).class;
    if &*engine.reflection.class(lighting).name != "Lighting" || plan.root_count() != 1 {
        return;
    }
    let mut state = engine.state.borrow_mut();
    state.project.place_lighting = true;
    plan.merge_root_into(&mut state, &engine.reflection, target, plan::Given::default());
}

/// The place file's SignalBehavior2 is Workspace.SignalBehavior in the decoded model (tools/parity/places/bare.rbxlx).
/// A saved Workspace without that field behaves like Default in play too (0.751, both sides). Keep
/// an explicit setting from an earlier mount. The scheduler reads the property once the place has loaded.
fn mount_workspace_settings(engine: &Engine, workspace: InstanceId, plan: &ModelPlan) {
    let reflection = &engine.reflection;
    let mut state = engine.state.borrow_mut();
    // A snapshot reuses the existing Workspace. Preserve its authority and clock even with physics disabled.
    for property in ["AuthorityMode", "UseFixedSimulation"] {
        if let Some(name) = reflection.name_id(property) && let Some(item) = plan.root_enum(name) {
            core::raw_set_silent(&mut state, reflection, workspace, name, Value::EnumItem(item));
        }
    }
    let Some(name) = reflection.name_id("SignalBehavior") else { return };
    let saved = plan.root_enum(name);
    if saved.is_none() && state.dom.at(workspace).stored(name).is_some() {
        return;
    }
    if let Some(item) = saved.or_else(|| reflection.enum_item("SignalBehavior", "Default")) {
        core::raw_set_silent(&mut state, reflection, workspace, name, Value::EnumItem(item));
    }
}

/// A place file's service root alone (its saved values, none of its children), to give the service already there: what a
/// snapshot's StarterPlayer or Players saves (LoadCharacterAppearance, CharacterAutoLoads) is the run's, as Studio loads the
/// place, while the service keeps its identity. References out of it are left out ([`ModelPlan::new`]).
fn place_service_values(reflection: &Reflection, source: &rbx_dom_weak::Instance) -> ModelPlan {
    let mut alone = WeakDom::new(rbx_dom_weak::InstanceBuilder::new("DataModel"));
    let builder = rbx_dom_weak::InstanceBuilder::new(source.class.as_str())
        .with_name(source.name.as_str())
        .with_properties(source.properties.iter().map(|(name, value)| (*name, value.clone())));
    let root = alone.insert(alone.root_ref(), builder);
    ModelPlan::new(reflection, &alone, &[root])
}

#[doc(hidden)]
pub fn snapshot_plan_path(engine: &Engine, path: &Path) -> Option<PathBuf> {
    if !snapshot_plan_cache_enabled() {
        return None;
    }
    let state = try_state_dir(&engine.options.repo).ok()?;
    let mut material = snapshot_plan_norm(path);
    material.push('\0');
    material.push_str(conversion_digest::get());
    let digest = modules::store::sha256(material.as_bytes());
    let mut hex = String::with_capacity(16);
    for byte in &digest[..8] {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    Some(state.join("snapshot-plans").join(format!("{hex}.splan")))
}

fn snapshot_plan_key(path: &Path, stamp: files::Stamp) -> Vec<u8> {
    format!("snapshot {}|{}|{}|{}", conversion_digest::get(), snapshot_plan_norm(path), stamp.len, stamp.modified).into_bytes()
}

/// A place saves a service under its instance name, but GetService identifies it by class. A renamed
/// Workspace must still give the run's Workspace its SignalBehavior. Below a service, keep matching the
/// children of a model export by name and class.
#[doc(hidden)]
pub fn snapshot_service(engine: &Engine, parent: InstanceId, name: &str, class: &str) -> Option<InstanceId> {
    let class_id = engine.reflection.class_id(class).filter(|&id| engine.reflection.class(id).service)?;
    if parent == engine.world().game {
        return services::in_engine::find_service(engine, parent, class);
    }
    let state = engine.state.borrow();
    find_child(&state, parent, name).filter(|&id| state.dom.at(id).class == class_id)
}

#[doc(hidden)]
pub struct SnapshotRoot {
    #[doc(hidden)]
    pub name: String,
    stepping: WorkspaceStart,
    http: Option<bool>,
    #[doc(hidden)]
    pub class: String,
    is_service: bool,
    plan: std::sync::Arc<ModelPlan>,
}

#[doc(hidden)]
pub struct SnapshotPlan {
    roots: Vec<SnapshotRoot>,
}

impl SnapshotPlan {
    #[doc(hidden)]
    pub fn from_dom(reflection: &Reflection, dom: &WeakDom, compact: bool) -> SnapshotPlan {
        let roots = dom
            .root()
            .children()
            .iter()
            .map(|&root| {
                let source = dom.get_by_ref(root).unwrap();
                let raw = ModelPlan::new(reflection, dom, &[root]);
                let plan = if compact { ModelPlan::clone_compacted(&raw) } else { raw };
                let is_service = reflection.class_by_name(source.class.as_str()).is_some_and(|c| c.service);
                SnapshotRoot {
                    name: source.name.clone(),
                    stepping: workspace_stepping(reflection, source),
                    http: place_http(source),
                    class: source.class.to_string(),
                    is_service,
                    plan: std::sync::Arc::new(plan),
                }
            })
            .collect();
        SnapshotPlan { roots }
    }

    fn compacted(self) -> SnapshotPlan {
        let roots = self
            .roots
            .into_iter()
            .map(|root| SnapshotRoot {
                name: root.name,
                stepping: root.stepping,
                http: root.http,
                class: root.class,
                is_service: root.is_service,
                plan: std::sync::Arc::new(ModelPlan::clone_compacted(&root.plan)),
            })
            .collect();
        SnapshotPlan { roots }
    }

    fn encode(&self, key: &[u8]) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        out.extend_from_slice(SNAPSHOT_PLAN_MAGIC);
        out.extend_from_slice(&(key.len() as u32).to_le_bytes());
        out.extend_from_slice(key);
        let check_pos = out.len();
        out.extend_from_slice(&0u64.to_le_bytes());
        let payload_start = out.len();
        out.extend_from_slice(&(self.roots.len() as u32).to_le_bytes());
        for root in &self.roots {
            out.extend_from_slice(&(root.name.len() as u32).to_le_bytes());
            out.extend_from_slice(root.name.as_bytes());
            out.extend_from_slice(&(root.class.len() as u32).to_le_bytes());
            out.extend_from_slice(root.class.as_bytes());
            out.push(root.is_service as u8);
            out.push(match root.http {
                None => 0,
                Some(false) => 1,
                Some(true) => 2,
            });
            let st = root.stepping;
            let mut flags = 0u8;
            if st.stepping.is_some() {
                flags |= 1 << 0;
            }
            if st.other_solver {
                flags |= 1 << 1;
            }
            if st.touch_groups.is_some() {
                flags |= 1 << 2;
            }
            if st.fluid.is_some() {
                flags |= 1 << 3;
            }
            if st.density.is_some() {
                flags |= 1 << 4;
            }
            if st.wind.is_some() {
                flags |= 1 << 5;
            }
            if st.stream_out.is_some() {
                flags |= 1 << 6;
            }
            out.push(flags);
            if let Some(v) = st.stepping {
                out.extend_from_slice(&v.to_le_bytes());
            }
            if let Some(v) = st.touch_groups {
                out.push(v as u8);
            }
            if let Some(v) = st.fluid {
                out.extend_from_slice(&v.to_le_bytes());
            }
            if let Some(v) = st.density {
                out.extend_from_slice(&v.to_bits().to_le_bytes());
            }
            if let Some(v) = st.wind {
                out.extend_from_slice(&v.x.to_bits().to_le_bytes());
                out.extend_from_slice(&v.y.to_bits().to_le_bytes());
                out.extend_from_slice(&v.z.to_bits().to_le_bytes());
            }
            if let Some(v) = st.stream_out {
                out.extend_from_slice(&v.to_le_bytes());
            }
            while !out.len().is_multiple_of(4) {
                out.push(0);
            }
            let encoded_plan = root.plan.encode(SNAPSHOT_ROOT_KEY)?;
            out.extend_from_slice(&(encoded_plan.len() as u32).to_le_bytes());
            out.extend_from_slice(&encoded_plan);
        }
        let check = modules::store::payload_check(&out[payload_start..]);
        out[check_pos..check_pos + 8].copy_from_slice(&check.to_le_bytes());
        Some(out)
    }

    fn decode_from(bytes: &[u8], mapped: Option<&std::sync::Arc<plan::store::Mapping>>, key: &[u8]) -> Option<SnapshotPlan> {
        let mut cursor = 0usize;
        let take = |cursor: &mut usize, len: usize| -> Option<&[u8]> {
            let end = cursor.checked_add(len)?;
            let slice = bytes.get(*cursor..end)?;
            *cursor = end;
            Some(slice)
        };
        let take_u8 = |cursor: &mut usize| -> Option<u8> { Some(take(cursor, 1)?[0]) };
        let take_u32 = |cursor: &mut usize| -> Option<u32> { Some(u32::from_le_bytes(take(cursor, 4)?.try_into().ok()?)) };
        let take_u64 = |cursor: &mut usize| -> Option<u64> { Some(u64::from_le_bytes(take(cursor, 8)?.try_into().ok()?)) };
        let take_f32 = |cursor: &mut usize| -> Option<f32> { Some(f32::from_bits(take_u32(cursor)?)) };

        if take(&mut cursor, SNAPSHOT_PLAN_MAGIC.len())? != SNAPSHOT_PLAN_MAGIC {
            return None;
        }
        let key_len = take_u32(&mut cursor)? as usize;
        if take(&mut cursor, key_len)? != key {
            return None;
        }
        let expected_check = take_u64(&mut cursor)?;
        if modules::store::payload_check(&bytes[cursor..]) != expected_check {
            return None;
        }
        let root_count = take_u32(&mut cursor)? as usize;
        if root_count > 100_000 {
            return None;
        }
        let mut roots = Vec::with_capacity(root_count);
        for _ in 0..root_count {
            let name_len = take_u32(&mut cursor)? as usize;
            let name = String::from_utf8(take(&mut cursor, name_len)?.to_vec()).ok()?;
            let class_len = take_u32(&mut cursor)? as usize;
            let class = String::from_utf8(take(&mut cursor, class_len)?.to_vec()).ok()?;
            let is_service = match take_u8(&mut cursor)? {
                0 => false,
                1 => true,
                _ => return None,
            };
            let http = match take_u8(&mut cursor)? {
                0 => None,
                1 => Some(false),
                2 => Some(true),
                _ => return None,
            };
            let flags = take_u8(&mut cursor)?;
            let stepping = WorkspaceStart {
                stepping: if flags & (1 << 0) != 0 { Some(take_u32(&mut cursor)?) } else { None },
                other_solver: flags & (1 << 1) != 0,
                touch_groups: if flags & (1 << 2) != 0 { Some(take_u8(&mut cursor)? != 0) } else { None },
                fluid: if flags & (1 << 3) != 0 { Some(take_u32(&mut cursor)?) } else { None },
                density: if flags & (1 << 4) != 0 { Some(take_f32(&mut cursor)?) } else { None },
                wind: if flags & (1 << 5) != 0 {
                    Some(rbx_dom_weak::types::Vector3::new(take_f32(&mut cursor)?, take_f32(&mut cursor)?, take_f32(&mut cursor)?))
                } else {
                    None
                },
                stream_out: if flags & (1 << 6) != 0 { Some(take_u32(&mut cursor)?) } else { None },
            };
            let pad = (4 - cursor % 4) % 4;
            let _ = take(&mut cursor, pad)?;
            let plan_len = take_u32(&mut cursor)? as usize;
            let plan_offset = cursor;
            let plan_bytes = take(&mut cursor, plan_len)?;
            let plan = match mapped {
                Some(file) => ModelPlan::decode_mapped_slice(file.clone(), plan_offset, plan_len, SNAPSHOT_ROOT_KEY)?,
                None => ModelPlan::decode(plan_bytes, SNAPSHOT_ROOT_KEY)?,
            };
            roots.push(SnapshotRoot { name, stepping, http, class, is_service, plan: std::sync::Arc::new(plan) });
        }
        if cursor != bytes.len() {
            return None;
        }
        Some(SnapshotPlan { roots })
    }

    fn read_disk(cache_path: &Path, key: &[u8]) -> Option<SnapshotPlan> {
        match plan::store::Mapping::open(cache_path) {
            Some(file) => SnapshotPlan::decode_from(file.bytes(), Some(&file), key),
            None => {
                let bytes = std::fs::read(cache_path).ok()?;
                SnapshotPlan::decode_from(&bytes, None, key)
            }
        }
    }

    #[doc(hidden)]
    pub fn instantiate(&self, engine: &Engine, parent: InstanceId) -> Vec<InstanceId> {
        let mut result = Vec::new();
        for root in &self.roots {
            if root.is_service && let Some(existing) = snapshot_service(engine, parent, &root.name, &root.class) {
                // (the service's own saved values first: node 0 of the root's plan, as a meta file's are merged)
                if takes_saved_values(&root.class) {
                    root.plan.merge_root_into(&mut engine.state.borrow_mut(), &engine.reflection, existing, plan::Given::default());
                }
                if existing == engine.world().workspace {
                    mount_workspace_settings(engine, existing, &root.plan);
                }
                mount_stepping(engine, existing, root.stepping);
                mount_http(engine, existing, root.http);
                mount_lighting(engine, existing, &root.plan);
                if snapshot_share_plan_enabled() {
                    result.extend(root.plan.instantiate_root_children_shared(engine, existing));
                } else {
                    result.extend(root.plan.instantiate_root_children(engine, existing));
                }
            } else if snapshot_share_plan_enabled() {
                result.extend(root.plan.instantiate_shared(engine, Some(parent)));
            } else {
                result.extend(root.plan.instantiate(engine, Some(parent)));
            }
        }
        result
    }
}

/// Loads a Studio snapshot whose top-level instances become children of `parent` (a service
/// root's saved values and children merge into the existing service), with rotations as a client receives them.
pub fn load_snapshot(engine: &Engine, path: &Path, parent: InstanceId) -> Result<Vec<InstanceId>, String> {
    type Entry = (files::Stamp, std::sync::Arc<SnapshotPlan>);
    static KEPT: std::sync::OnceLock<std::sync::Mutex<FxHashMap<String, Entry>>> = std::sync::OnceLock::new();
    let keep = modules::in_base::keeping_between_runs();
    let frozen = modules::in_project::is_batch_frozen();
    let path_key = path.to_string_lossy();
    let kept_and_known = if keep {
        let kept = KEPT.get_or_init(|| alloc::long_lived(Default::default));
        let known = kept.lock().ok().and_then(|map| map.get(path_key.as_ref()).cloned());
        if frozen
            && let Some((kept_stamp, plan)) = known
        {
            files::note_stamp(path, Some(kept_stamp));
            return Ok(plan.instantiate(engine, parent));
        }
        Some((kept, known))
    } else {
        None
    };
    let stamp = files::stamp(path);
    files::note_stamp(path, stamp);
    if let Some((_, Some((kept_stamp, plan)))) = &kept_and_known
        && Some(*kept_stamp) == stamp
    {
        return Ok(plan.instantiate(engine, parent));
    }
    let disk_cache = stamp
        .filter(|s| !s.directory)
        .and_then(|s| snapshot_plan_path(engine, path).map(|cache_path| (cache_path, snapshot_plan_key(path, s))));
    if let Some((cache_path, key)) = &disk_cache
        && let Some(plan) = SnapshotPlan::read_disk(cache_path, key)
    {
        if let (Some((kept, _)), Some(s)) = (&kept_and_known, stamp) {
            let arc = alloc::long_lived(|| std::sync::Arc::new(plan));
            if let Ok(mut map) = kept.lock() {
                alloc::long_lived(|| map.insert(path_key.into_owned(), (s, arc.clone())));
            }
            return Ok(arc.instantiate(engine, parent));
        }
        return Ok(plan.instantiate(engine, parent));
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let (mut dom, notes) = decode_model(&bytes)?;
    drop(bytes);
    warn_notes(engine, &path_key, &notes);
    received::as_received(&mut dom);
    if let (Some(s), true) = (stamp, notes.is_empty()) {
        if let Some((cache_path, key)) = &disk_cache {
            let built = SnapshotPlan::from_dom(&engine.reflection, &dom, false);
            drop(dom);
            if let Some(encoded) = built.encode(key) {
                if let Some(dir) = cache_path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = files::write_atomic(cache_path, &encoded);
                drop(encoded);
                if let Some(mapped) = SnapshotPlan::read_disk(cache_path, key) {
                    if let Some((kept, _)) = &kept_and_known {
                        let arc = alloc::long_lived(|| std::sync::Arc::new(mapped));
                        if let Ok(mut map) = kept.lock() {
                            alloc::long_lived(|| map.insert(path_key.into_owned(), (s, arc.clone())));
                        }
                        return Ok(arc.instantiate(engine, parent));
                    }
                    return Ok(mapped.instantiate(engine, parent));
                }
            }
            if let Some((kept, _)) = &kept_and_known {
                let arc = alloc::long_lived(|| std::sync::Arc::new(built.compacted()));
                if let Ok(mut map) = kept.lock() {
                    alloc::long_lived(|| map.insert(path_key.into_owned(), (s, arc.clone())));
                }
                return Ok(arc.instantiate(engine, parent));
            }
            return Ok(built.instantiate(engine, parent));
        }
        if let Some((kept, _)) = &kept_and_known {
            let plan = alloc::long_lived(|| std::sync::Arc::new(SnapshotPlan::from_dom(&engine.reflection, &dom, true)));
            drop(dom);
            if let Ok(mut map) = kept.lock() {
                alloc::long_lived(|| map.insert(path_key.into_owned(), (s, plan.clone())));
            }
            return Ok(plan.instantiate(engine, parent));
        }
    }
    Ok(instantiate_snapshot(engine, parent, &dom))
}

#[doc(hidden)]
pub fn instantiate_snapshot(engine: &Engine, parent: InstanceId, dom: &WeakDom) -> Vec<InstanceId> {
    let mut result = Vec::new();
    for &root in dom.root().children() {
        let source = dom.get_by_ref(root).unwrap();
        if let Some(existing) = snapshot_service(engine, parent, &source.name, source.class.as_str()) {
            if takes_saved_values(&source.class) {
                place_service_values(&engine.reflection, source).merge_root_into(&mut engine.state.borrow_mut(), &engine.reflection, existing, plan::Given::default());
            }
            if existing == engine.world().workspace {
                mount_workspace_settings(engine, existing, &place_service_values(&engine.reflection, source));
                mount_stepping(engine, existing, workspace_stepping(&engine.reflection, source));
            }
            mount_http(engine, existing, place_http(source));
            if source.class.as_str() == "Lighting" {
                mount_lighting(engine, existing, &ModelPlan::new(&engine.reflection, dom, &[root]));
            }
            result.extend(convert_instances(engine, dom, source.children(), Some(existing)));
        } else {
            result.extend(convert_instances(engine, dom, &[root], Some(parent)));
        }
    }
    result
}

/// Deserializes a model file into detached instances, with rotations as a client receives them.
pub fn load_model(engine: &Engine, path: &Path) -> Result<Vec<InstanceId>, String> {
    files::note(path);
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let (mut dom, notes) = decode_model(&bytes)?;
    warn_notes(engine, &path.to_string_lossy(), &notes);
    received::as_received(&mut dom);
    Ok(convert_model(engine, &dom, None))
}
