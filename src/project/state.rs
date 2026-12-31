//! Project state, lazy instances and lookups shared by mounting and the running engine.

use super::*;
use rbx_dom_weak::WeakDom;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::path::PathBuf;
use std::rc::Rc;
use super::super::dom::StudioNode;

/// Studio hierarchy data and diagnostics of the mounted place.
#[derive(Default)]
pub struct ProjectState {
    #[cfg(feature = "bundles")]
    pub model_assets: model_assets::ModelAssets,
    /// The running client's PlayerGui created in edit mode (init.luau MissingChild)
    pub client_gui: Option<InstanceId>,
    /// What a lookup copied for the player from StarterGui and StarterPlayerScripts (their children, not the copies): each is
    /// copied once (lua/globals.rs copy_once)
    pub starter_copied: FxHashSet<InstanceId>,
    /// Engine.ClientGuiMount (main.luau, r-interface.json clientGui): mounts what a play-testing client
    /// builds in its PlayerGui (story.rs sets it; lua/globals.rs missing_child runs it once)
    pub client_gui_mount: Option<crate::luau::Function>,
    /// The PlayerGui was created while a client gui mount was set, and it has not run yet
    pub client_mount_pending: bool,
    #[doc(hidden)]
    pub studio: Option<Studio>,
    #[doc(hidden)]
    pub stand_in_sources: FxHashMap<String, Rc<[u8]>>,
    used_placeholders: FxHashSet<InstanceId>,
    pub studio_only_count: u32,
    pub studio_only_used: Vec<String>,
    pub studio_only_gui: Vec<String>,
    pub hierarchy_path: Option<String>,
    /// A place file's Lighting was mounted ([`mount_lighting`]): the run's Lighting is the place's, whatever its values
    pub place_lighting: bool,
    /// What a client makes of the LightingStyle and PrioritizeLightingQuality of a mounted place file whose Lighting lacks the
    /// engine's migration marker ([`migrate_place_lighting`]): a server's goes to the clients that join it
    pub migrated_lighting: MigratedLighting,
    /// The Folders the mount made for directories that name no class of their own (no init script, no init.meta.json
    /// className): [`use_studio_hierarchy`] gives each the class the place's hierarchy has at its path
    #[doc(hidden)]
    pub implicit_dirs: Vec<InstanceId>,
    /// The mounted directories Rojo makes a Folder of (no init script, no init.csv, no init.meta.json className but Folder) whose
    /// instance is of another class: the class a place gives StarterPlayerScripts, StarterCharacterScripts or Terrain, or an
    /// instance of its name the engine already had. A project node's `$className` beside a `$path` to one is taken
    /// ([`take_node_class`]), as `rojo build` takes it over the Folder.
    #[doc(hidden)]
    pub folder_dirs: FxHashSet<InstanceId>,
    /// Mounted files' stamps from the project's listing ([`ScanNode::stamps`])
    pub stamps: FxHashMap<String, crate::files::Stamp>,
    /// Plans imported lazily ([`ModelPlan::instantiate_lazy`])
    pub imports: Vec<LazyImport>,
    /// The lazily imported instances whose plan children are not made yet: (import, node)
    pub lazy: FxHashMap<InstanceId, (u32, u32)>,
    /// Bumped whenever an instance is inserted into `lazy` (read by `Dom`'s recursive find index)
    #[doc(hidden)]
    pub lazy_registered: u32,
    /// Instances made of lazy imports so far
    pub lazy_made: u32,
    /// While a lazy import makes everything below instances it made in a world (plan.rs make_level)
    pub making_whole: bool,
    /// The directory listings the mount made, kept when a prepared run will check them again
    /// (record/prepare.rs: Some before the mount)
    pub listings: Option<Vec<Listing>>,
    /// The `globIgnorePaths` of the projects the mount at hand is in ([`mount_directory`] leaves out the entries they name)
    #[doc(hidden)]
    pub ignored: Option<Rc<[IgnoreRule]>>,
    /// While roots mount over one another ([`begin_root_listings`]): the children each directory's listings made, by the
    /// names of the entries that made them, so that a later root's entries take their places among an earlier root's
    #[doc(hidden)]
    pub listed: Option<Box<RootListings>>,
    /// The names of what a Rojo tree node's `$path` made below its instance, kept for the node's child nodes: one of those names
    /// is another instance ([`mount_at`], [`RojoNode::beside_path`])
    #[doc(hidden)]
    pub rojo_made: FxHashMap<InstanceId, FxHashSet<Box<[u8]>>>,
    /// What stands beside a service, under its name, because Rojo makes that of the directory mounted on it
    /// ([`mount_beside_service`]): a Rojo tree's nodes below the service are its children ([`mount_at`])
    #[doc(hidden)]
    pub beside_services: FxHashMap<InstanceId, InstanceId>,
    /// The ids Rojo's Ref attributes name that the mount gave instances: a node's `$id`, a meta file's or a .model.json's `id`
    /// (a later one for an instance over an earlier) ([`resolve_rojo_refs`])
    #[doc(hidden)]
    pub rojo_ids: Vec<(InstanceId, Box<str>)>,
    /// The instances made holding a `Rojo_Id` or `Rojo_Target_*` attribute ([`resolve_rojo_refs`])
    #[doc(hidden)]
    pub rojo_refs: Vec<InstanceId>,
}

/// From here to [`end_root_listings`], directories several roots mount (layout roots, a Rojo project file's tree, data
/// roots) list their children as one listing of all their entries would, in Rojo's order ([`merge_listed`])
pub fn begin_root_listings(engine: &Engine) {
    let listings = SPARE_ROOT_LISTINGS.take().unwrap_or_else(RootListings::new);
    engine.state.borrow_mut().project.listed = Some(listings);
}

/// Ends [`begin_root_listings`]: later mounts (`--mount`, project nodes) put their instances after what is there. The
/// tables stay with this thread, emptied, for its next mount.
pub fn end_root_listings(engine: &Engine) {
    let Some(mut listed) = engine.state.borrow_mut().project.listed.take() else { return };
    // (what is freed is freed on the pool: the mount goes on meanwhile)
    if !listed.keeps() {
        rayon::spawn(move || drop(listed));
        return;
    }
    // A listing the process keeps (a batch's, a service's) only loses a reference here; the entries of one this mount
    // holds the last reference to are freed
    if listed.listings.iter().any(|entries| std::sync::Arc::strong_count(entries) == 1) {
        let entries: Vec<std::sync::Arc<[String]>> = listed.listings.drain(..).collect();
        rayon::spawn(move || drop(entries));
    } else {
        listed.listings.clear();
    }
    listed.made.clear();
    listed.runs.clear();
    // (the lists of the directories on the way down are the run's own heap's)
    listed.spare = Vec::new();
    SPARE_ROOT_LISTINGS.set(Some(listed));
}

/// Keeps `node` when the mount keeps its listings ([`ProjectState::listings`]).
#[doc(hidden)]
pub fn keep_listing(engine: &Engine, node: std::sync::Arc<ScanNode>) {
    if let Some(listings) = engine.state.borrow_mut().project.listings.as_mut() {
        listings.push(Listing(node));
    }
}

#[doc(hidden)]
pub fn find_child(state: &State, parent: InstanceId, name: &str) -> Option<InstanceId> {
    state.dom.find_child(parent, name.as_bytes())
}

/// The last child of `parent` named `name`
#[doc(hidden)]
pub fn last_child(state: &State, parent: InstanceId, name: &str) -> Option<InstanceId> {
    state.dom.children_of(parent).iter().rev().copied().find(|&child| state.dom.at(child).name.as_bytes() == name.as_bytes())
}

/// Gives `id`, a project node's instance mounted under [`beside_name`], the node's name
#[doc(hidden)]
pub fn rename(engine: &Engine, id: InstanceId, name: &str) {
    let mut state = engine.state.borrow_mut();
    core::raw_set_silent(&mut state, &engine.reflection, id, K::Name as NameId, Value::String(Str::from(name)));
}

// Studio-only instances

/// The node of the Studio place's index that `id` stands for, by its name under its parent's node: the place's game is node 1,
/// a script's instance and one with no parent none. Kept on each instance worked out. Walked up to the nearest instance whose
/// node is known or settled, then back down, not recursed: a script can nest clones of a place's instances deeper than any
/// thread's stack holds frames for.
#[doc(hidden)]
pub fn studio_node_of(state: &mut State, id: InstanceId) -> Option<u32> {
    let settle = |state: &mut State, id: InstanceId, node: Option<u32>| {
        let found = match node {
            Some(node) => StudioNode::Node(node),
            None => StudioNode::None,
        };
        state.dom.at_mut(id).set_studio_node(found);
    };
    // (the instances whose node comes from their parent's, the nearest to `id` first)
    let mut below: Vec<InstanceId> = Vec::new();
    let mut at = id;
    let mut node = loop {
        match state.dom.at(at).studio_node() {
            StudioNode::Node(node) => break Some(node),
            StudioNode::None => break None,
            StudioNode::Unknown => {}
        }
        let studio_game = state.project.studio.as_ref()?.game;
        let instance = state.dom.at(at);
        let found = if at == studio_game {
            Some(1)
        } else if let Some(parent) = instance.parent.filter(|_| !instance.has(flags::SCRIPT_CREATED)) {
            below.push(at);
            at = parent;
            continue;
        } else {
            None
        };
        settle(state, at, found);
        break found;
    };
    while let Some(child) = below.pop() {
        let name = state.dom.at(child).name.clone();
        let studio = &state.project.studio.as_ref()?.index;
        node = node.and_then(|node| studio.children(node).iter().copied().find(|&found| studio.name(found) == name.as_bytes()));
        settle(state, child, node);
    }
    node
}

/// Hooks.Materialize: adds the Studio-only children of `id` once (and makes a lazily imported
/// instance's children).
pub fn materialize(state: &mut State, reflection: &Reflection, id: InstanceId) {
    if state.dom.at(id).has(flags::LAZY_PENDING) {
        materialize_lazy(state, reflection, id);
    }
    if state.dom.at(id).has(flags::MATERIALIZED) {
        return;
    }
    state.dom.at_mut(id).set_flag(flags::MATERIALIZED, true);
    let Some((game, index, joined)) = state.project.studio.as_ref().map(|s| (s.game, s.index.clone(), s.joined)) else { return };
    if id == game {
        return;
    }
    let Some(node) = studio_node_of(state, id) else { return };
    let children = index.children(node);
    if children.is_empty() {
        return;
    }
    // The k-th Studio child named N corresponds to the k-th existing child named N
    let mut existing: FxHashMap<Str, u32> = FxHashMap::default();
    for &child in &state.dom.at(id).children {
        *existing.entry(state.dom.at(child).name.clone()).or_default() += 1;
    }
    let mut seen: FxHashMap<Str, u32> = FxHashMap::default();
    for &child_node in children {
        let name = Str::new(index.name(child_node));
        let class_name = index.class_name(child_node);
        // (a loopback client has none of what stays on its server, made by the project or by the snapshot alike)
        if joined && reflection.class_id(class_name).is_some_and(|class| crate::loopback::replicate::stays_on_server(reflection, class)) {
            continue;
        }
        let count = seen.entry(name.clone()).or_default();
        *count += 1;
        if *count <= existing.get(&name).copied().unwrap_or(0) {
            continue;
        }
        // Scripts that only exist in Studio stay absent, except packages with stand-ins
        let class = reflection.class_id(class_name);
        let is_script = class.is_some_and(|c| reflection.is_k(c, KClass::LuaSourceContainer));
        let stand_in = stand_in_file(&name.to_str_lossy()).filter(|_| class_name == "ModuleScript");
        if is_script && stand_in.is_none() {
            continue;
        }
        let create_class = match class {
            Some(c) if !reflection.class(c).service => c,
            _ => reflection.k(KClass::Folder).expect("Folder"),
        };
        let placeholder = core::create(state, reflection, create_class);
        core::raw_set_silent(state, reflection, placeholder, K::Name as NameId, Value::String(name.clone()));
        let instance = state.dom.at_mut(placeholder);
        instance.set_studio_node(StudioNode::Node(child_node));
        instance.set_flag(flags::STUDIO_ONLY, true);
        if let Some(file) = stand_in {
            if let Some(source) = state.project.stand_in_sources.get(file).cloned() {
                let instance = state.dom.at_mut(placeholder);
                instance.set_source(Some(source));
                instance.set_stand_in(Some(Rc::from(file)));
            }
        }
        state.dom.attach(placeholder, id);
        state.project.studio_only_count += 1;
    }
}

/// A loopback client's place hierarchy: the server's snapshot (shared), its own DataModel at the top, and the same stand-in
/// sources (loopback/lazy.rs: each side makes the Studio-only instances of what it copied)
pub fn share_studio(server: &State, client: &mut State, client_game: InstanceId) {
    client.project.studio = server.project.studio.as_ref().map(|studio| Studio { game: client_game, index: studio.index.clone(), joined: true });
    client.project.stand_in_sources = server.project.stand_in_sources.clone();
    client.project.hierarchy_path = server.project.hierarchy_path.clone();
}

/// [`share_studio`]'s read of the server
pub fn studio_share(server: &State) -> StudioShare {
    StudioShare {
        index: server.project.studio.as_ref().map(|studio| studio.index.clone()),
        stand_in_sources: server.project.stand_in_sources.iter().map(|(path, source)| (path.clone(), Box::from(&**source))).collect(),
        hierarchy_path: server.project.hierarchy_path.clone(),
    }
}

/// [`share_studio`]'s write of the client
pub fn take_studio(client: &mut State, client_game: InstanceId, share: StudioShare) {
    client.project.studio = share.index.map(|index| Studio { game: client_game, index, joined: true });
    client.project.stand_in_sources = share.stand_in_sources.into_iter().map(|(path, source)| (path, Rc::from(source))).collect();
    client.project.hierarchy_path = share.hierarchy_path;
}

/// Whether a manifest bundle waits to import at `id`: its placeholder ([`flags::BUNDLE_ROOT`]), or the instance a bundle's
/// roots or a loose bundle's members go into (model_assets.rs). A loopback join leaves it so (loopback/lazy.rs).
pub fn bundle_waits(state: &State, id: InstanceId) -> bool {
    if state.dom.at(id).has(flags::BUNDLE_ROOT) {
        return true;
    }
    #[cfg(feature = "bundles")]
    if state.project.model_assets.waits_at(id) {
        return true;
    }
    false
}

impl ProjectState {
    /// Whether the run has a place's hierarchy snapshot
    pub fn has_studio(&self) -> bool {
        self.studio.is_some()
    }

    /// Identity of the mounted Studio hierarchy snapshot (`0` when none), read by `Dom`'s recursive find index
    #[inline]
    #[doc(hidden)]
    pub fn studio_stamp(&self) -> usize {
        self.studio.as_ref().map_or(0, |studio| std::sync::Arc::as_ptr(&studio.index) as usize)
    }
}

/// Hooks.PlaceholderUsed: a script reached a Studio-only placeholder by name (diagnostics).
pub fn placeholder_used(state: &mut State, reflection: &Reflection, id: InstanceId) {
    if !state.project.used_placeholders.insert(id) {
        return;
    }
    let class = state.dom.at(id).class;
    let full_name = state.dom.full_name(reflection, id);
    let class_name = reflection.class(class).name.to_string();
    if reflection.is_k(class, KClass::GuiBase2d) && state.project.studio_only_gui.len() < 40 {
        state.project.studio_only_gui.push(format!("{full_name} ({class_name})"));
    }
    if let Some(parent) = state.dom.at(id).parent {
        if state.project.used_placeholders.contains(&parent) {
            return;
        }
    }
    if state.project.studio_only_used.len() < 25 {
        state.project.studio_only_used.push(format!("{full_name} ({class_name})"));
    }
}

/// Notes `rojo_id` as the id of `instance`, which Rojo's Ref attributes name ([`resolve_rojo_refs`])
#[doc(hidden)]
pub fn note_rojo_id(state: &mut State, instance: InstanceId, rojo_id: &str) {
    state.project.rojo_ids.push((instance, Box::from(rojo_id)));
}

/// Notes `instance`, made holding a `Rojo_Id` or `Rojo_Target_*` attribute ([`resolve_rojo_refs`])
pub(crate) fn note_rojo_ref(state: &mut State, instance: InstanceId) {
    state.project.rojo_refs.push(instance);
}

/// A model file's load notes ([`decode_model`]) as warnings that name the file.
#[doc(hidden)]
pub fn warn_notes(engine: &Engine, path: &str, notes: &[String]) {
    for note in notes {
        engine.warn(format!("{path}: {note}"));
    }
}

/// ConvertLune: engine instances for the top-level instances of a decoded model (children of
/// `parent` when given), with properties converted up front.
pub fn convert_model(engine: &Engine, dom: &WeakDom, parent: Option<InstanceId>) -> Vec<InstanceId> {
    convert_instances(engine, dom, dom.root().children(), parent)
}

/// Walks the DataModel for the ModuleScript mounted from `path` (main.luau FindModuleByPath).
pub fn find_module_by_path(engine: &Engine, path: &str) -> Option<InstanceId> {
    let wanted = normalize(path).to_lowercase();
    let wanted_ascii = wanted.is_ascii();
    let wanted_bytes = wanted.as_bytes();
    let state = engine.state.borrow();
    let mut stack = vec![engine.world().game];
    while let Some(node) = stack.pop() {
        let instance = state.dom.at(node);
        if let Some(source) = instance.source_path() {
            let matched = if wanted_ascii && source.is_ascii() {
                paths_equal_ignore_case_ascii(source, wanted_bytes)
            } else {
                normalize(source).to_lowercase() == wanted
            };
            if matched {
                return Some(node);
            }
        }
        // Depth-first in child order
        for &child in instance.children.iter().rev() {
            stack.push(child);
        }
    }
    None
}

pub fn repo_path(engine: &Engine, relative: &str) -> PathBuf {
    engine.options.repo.join(relative)
}

/// The enum item resolved during project loading, as a stored property.
#[doc(hidden)]
pub fn dom_enum_value(reflection: &crate::Reflection, class_name: &str, property: &str, item: u32) -> Option<crate::value::Value> {
    super::dom_enum_item(reflection, class_name, property, item).map(crate::value::Value::EnumItem)
}
