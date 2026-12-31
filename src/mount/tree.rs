//! Mounting a project directory and its Rojo entries into a running engine.

use super::*;
use crate::project::ignore_paths::LeftOut;

/// Gives `script`, a script a file made, the RunContext its kind has ([`ScriptKind::class`]), unless it is no Script (a name an
/// earlier root's instance of another class holds)
fn set_run_context(state: &mut State, reflection: &Reflection, mount: &mut MountCounts, script: InstanceId, run_context: RunContextKind) {
    let ids = mount.ids(reflection);
    if let (Some(property), true) = (ids.run_context, reflection.is_k(state.dom.at(script).class, KClass::Script))
        && let Some(item) = ids.run_context_item(run_context)
    {
        core::raw_set_silent(state, reflection, script, property, Value::EnumItem(item));
    }
}

/// A directory listing's pre-existing children as its entries mount: only children `parent` already had before this listing
/// started can be merged into (`ensure_child_indexed`). Rojo keeps every entry of a directory: two entries of one name
/// (`foo.luau` and `foo/`, `foo.json` and `foo.txt`) are two children (`rojo build` 7.6.1 and 7.7.0-rc.1), so children created
/// during this listing are never merged into by later entries; one an earlier root or snapshot made is still the entry's to
/// merge into.
#[doc(hidden)]
pub struct ChildIndex {
    /// The children `parent` had before this directory listing started
    existing: Vec<InstanceId>,
    /// First pre-existing child of each name when `existing.len() >= 16`
    by_name: Option<FxHashMap<ChildKey, InstanceId>>,
    /// Pre-existing children already taken when `by_name` is used (smaller dirs remove taken ids from `existing`)
    claimed: FxHashSet<InstanceId>,
    /// Remaining unclaimed pre-existing children
    unclaimed: usize,
    /// The children an entry's script replaced, each with its replacement (old, new)
    replaced: Vec<(InstanceId, InstanceId)>,
}

impl ChildIndex {
    fn new(state: &State, parent: InstanceId) -> Self {
        let children = &state.dom.at(parent).children;
        if children.is_empty() {
            return ChildIndex { existing: Vec::new(), by_name: None, claimed: FxHashSet::default(), unclaimed: 0, replaced: Vec::new() };
        }
        let existing: Vec<InstanceId> = children.iter().copied().collect();
        let unclaimed = existing.len();
        let by_name = (unclaimed >= 16).then(|| {
            let mut by_name = FxHashMap::with_capacity_and_hasher(unclaimed, Default::default());
            for &child in &existing {
                by_name.entry(ChildKey(state.dom.at(child).name.clone())).or_insert(child);
            }
            by_name
        });
        ChildIndex { existing, by_name, claimed: FxHashSet::default(), unclaimed, replaced: Vec::new() }
    }

    /// The child named `name` an entry of this listing mounts into: the first pre-existing child no earlier entry took
    #[inline]
    fn get(&self, state: &State, name: &str) -> Option<InstanceId> {
        if self.unclaimed == 0 {
            return None;
        }
        let Some(by_name) = &self.by_name else {
            return self.existing.iter().copied().find(|&child| state.dom.at(child).name.as_bytes() == name.as_bytes());
        };
        let first = by_name.get(name.as_bytes()).copied()?;
        if !self.claimed.contains(&first) {
            return Some(first);
        }
        self.existing.iter().copied().find(|child| !self.claimed.contains(child) && state.dom.at(*child).name.as_bytes() == name.as_bytes())
    }

    /// Marks pre-existing child `existing` taken by an entry of this listing (`replacement`: the child that replaced it)
    fn claim_existing(&mut self, existing: InstanceId, replacement: Option<InstanceId>) {
        self.unclaimed -= 1;
        if let Some(new) = replacement {
            self.replaced.push((existing, new));
        }
        if self.by_name.is_some() {
            self.claimed.insert(existing);
        } else if let Some(pos) = self.existing.iter().position(|&id| id == existing) {
            self.existing.remove(pos);
        }
    }
}

/// EnsureChild: the existing child for a mounted entry, or a new one (scripts replace plain
/// folders of an earlier root, keeping their children).
#[doc(hidden)]
pub fn ensure_child(state: &mut State, reflection: &Reflection, parent: InstanceId, name: &str, class_name: &str, mount: &mut MountCounts) -> InstanceId {
    ensure_child_indexed(state, reflection, parent, name, class_name, mount, None)
}

fn ensure_child_indexed(
    state: &mut State,
    reflection: &Reflection,
    parent: InstanceId,
    name: &str,
    class_name: &str,
    mount: &mut MountCounts,
    index: Option<&mut ChildIndex>,
) -> InstanceId {
    ensure_child_opt_class(state, reflection, parent, name, resolve_mount_class(reflection, class_name), mount, index)
}

fn ensure_child_opt_class(
    state: &mut State,
    reflection: &Reflection,
    parent: InstanceId,
    name: &str,
    target: Option<ClassId>,
    mount: &mut MountCounts,
    mut index: Option<&mut ChildIndex>,
) -> InstanceId {
    let found = match &index {
        Some(idx) => idx.get(state, name),
        None => find_child(state, parent, name),
    };
    match found {
        Some(existing) => {
            let (child, replacement) = if let Some(target) = target {
                let existing_class = state.dom.at(existing).class;
                let existing_is_script = reflection.is_k(existing_class, KClass::LuaSourceContainer);
                let wants_script = reflection.is_k(target, KClass::LuaSourceContainer);
                let replaces_folder = !existing_is_script && wants_script && Some(existing_class) == reflection.k(KClass::Folder);
                if existing_class != target && ((existing_is_script && wants_script) || replaces_folder) {
                    let replacement = core::create_named(state, reflection, target, name);
                    state.dom.hand_children(existing, replacement);
                    state.dom.replace_child(parent, existing, replacement);
                    (replacement, Some(replacement))
                } else {
                    if wants_script && !existing_is_script && existing_class != target {
                        mount.conflicts += 1;
                    }
                    (existing, None)
                }
            } else {
                (existing, None)
            };
            if let Some(idx) = index.as_deref_mut() {
                idx.claim_existing(existing, replacement);
            }
            child
        }
        None => {
            let class = target.expect("mounted class");
            let created = core::create_named(state, reflection, class, name);
            state.dom.attach(created, parent);
            mount.created += 1;
            created
        }
    }
}

/// A scanned directory's entries mounted as the children of `instance`, in the listing's order ([`sort_listing`]).
#[doc(hidden)]
pub fn mount_directory(engine: &Engine, node: &ScanNode, instance: InstanceId, mount: &mut MountCounts, relative: &str) {
    let mut relative_buf = relative.to_string();
    mount_directory_buf(engine, node, instance, mount, &mut relative_buf);
}

fn mount_directory_buf(engine: &Engine, node: &ScanNode, instance: InstanceId, mount: &mut MountCounts, relative: &mut String) {
    let has_loops = !node.loops.is_empty();
    let has_dirs = !node.dirs.is_empty();
    let mut child_index = Some(ChildIndex::new(&engine.state.borrow(), instance));
    // (while roots mount over one another: the child each entry made or took, [`merge_listed`])
    let mut made = match engine.state.borrow_mut().project.listed.as_mut() {
        Some(listed) => Some(listed.spare.pop().unwrap_or_default()),
        None => None,
    };
    let mut full_path = String::new();
    let mut prefix_len = 0usize;
    let ignored = engine.state.borrow().project.ignored.clone();
    let mut left_out = ignored.as_deref().map(|rules| LeftOut::new(rules, &node.path));
    for (index, entry) in node.entries.iter().enumerate() {
        if left_out.as_mut().is_some_and(|left_out| left_out.has(entry)) {
            continue;
        }
        if has_loops {
            if let Some((_, above)) = node.loops.iter().find(|(name, _)| name == entry) {
                engine.warn(format!("{}/{entry}: a link back to {above}, which would hold itself; not mounted", node.path));
                continue;
            }
        }
        if has_dirs && may_be_directory(entry) && let Some(child_node) = node.dirs.get(entry) {
            let rel_len = relative.len();
            if rel_len > 0 {
                relative.push('/');
            }
            relative.push_str(entry);
            let child = match nested_project(engine, child_node) {
                // Named by the project's `name`, else by its directory (Rojo's src/project.rs, Project::set_file_name)
                Some(valid) => {
                    let name = valid.json.get("name").and_then(serde_json::Value::as_str).unwrap_or(entry);
                    mount_nested_project(engine, child_node, &valid, instance, name, mount, relative, child_index.as_mut())
                }
                None => mount_plain_directory_as(engine, child_node, instance, entry, mount, relative, child_index.as_mut()),
            };
            relative.truncate(rel_len);
            if let Some(made) = made.as_mut() {
                made.push((index as u32, child));
            }
            continue;
        }
        // (Rojo's JSON rule leaves out `*.meta.json`, in that case alone: `x.Meta.json` is a JSON module "x.Meta"; a directory's
        // own default.project.json made it that project, or, one r-engine could not follow, is no entry of its plain mount)
        if is_init_entry(entry) || entry.ends_with(".meta.json") || opens_as(entry, "default.project.json") || opens_as(entry, "default.project.jsonc") {
            continue;
        }
        if prefix_len == 0 {
            full_path.reserve(node.path.len() + 64);
            full_path.push_str(&node.path);
            full_path.push('/');
            prefix_len = full_path.len();
        } else {
            full_path.truncate(prefix_len);
        }
        full_path.push_str(entry);
        let child = mount_file(engine, &full_path, entry, None, instance, mount, child_index.as_mut(), Some(node));
        if let (Some(made), Some(child)) = (made.as_mut(), child) {
            made.push((index as u32, child));
        }
    }
    if let Some(mut made) = made {
        if !made.is_empty() {
            let replaced = child_index.map(|index| index.replaced).unwrap_or_default();
            merge_listed(engine, node, instance, &made, &replaced);
        }
        made.clear();
        if let Some(listed) = engine.state.borrow_mut().project.listed.as_mut() {
            listed.spare.push(made);
        }
    }
}

/// While roots mount over one another ([`begin_root_listings`]): the children the entries of `node` made or took below
/// `instance` (`made`: each with its entry's index) take their places among those an earlier root's listing of the same
/// directory made there, as one listing of both roots' entries would order them ([`sort_listing`]; the earlier root's first
/// where two names are the same, and a child two entries share where the first of them puts it). Children nothing listed
/// made (a snapshot's, a Studio name's) keep their places. `replaced`: earlier children a script of this listing replaced.
fn merge_listed(engine: &Engine, node: &ScanNode, instance: InstanceId, made: &[(u32, InstanceId)], replaced: &[(InstanceId, InstanceId)]) {
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let Some(listed) = state.project.listed.as_deref_mut() else { return };
    let earlier = listed.runs.get(&instance).copied();
    listed.reserve(made.len() + earlier.map_or(0, |(_, length)| length as usize));
    let listing = listed.listings.len() as u32;
    listed.listings.push(node.entries.clone());
    let start = listed.made.len();
    let Some((earlier, length)) = earlier else {
        listed.made.extend(made.iter().map(|&(index, child)| (listing, index, child)));
        listed.runs.insert(instance, (start as u32, made.len() as u32));
        return;
    };
    // (the merged run goes after everything: the earlier one is left unused)
    let (earlier, length) = (earlier as usize, length as usize);
    let (mut a, mut b) = (0, 0);
    while a < length || b < made.len() {
        if b >= made.len() || (a < length && listed.name(listed.made[earlier + a]) <= node.entries[made[b].0 as usize].as_str()) {
            let (old_listing, index, mut child) = listed.made[earlier + a];
            if let Some(&(_, new)) = replaced.iter().find(|(old, _)| *old == child) {
                child = new;
            }
            listed.made.push((old_listing, index, child));
            a += 1;
        } else {
            listed.made.push((listing, made[b].0, made[b].1));
            b += 1;
        }
    }
    listed.runs.insert(instance, (start as u32, (length + made.len()) as u32));
    let merged = &listed.made[start..];
    // (each child once, where its first entry puts it, and only those still below `instance`)
    let mut seen: FxHashSet<InstanceId> = FxHashSet::default();
    let order: Vec<InstanceId> = merged.iter().map(|&(_, _, child)| child).filter(|&child| state.dom.get(child).is_some_and(|it| it.parent == Some(instance)) && seen.insert(child)).collect();
    let current: Vec<InstanceId> = state.dom.at(instance).children.iter().copied().collect();
    let mut next = order.iter();
    let reordered: Vec<InstanceId> = current.iter().map(|&child| if seen.contains(&child) { *next.next().unwrap_or(&child) } else { child }).collect();
    if reordered != current {
        state.dom.reorder_children(instance, &reordered);
        let parent = state.dom.at_mut(instance);
        parent.child_version = parent.child_version.wrapping_add(1);
        state.dom.structure_version += 1;
    }
}

/// A scanned directory mounted as the child `name` of `parent` (a project node's name, which Rojo keeps for a
/// `$path` target): as the project its `default.project.json` holds, else by its own init scripts and contents.
#[doc(hidden)]
pub fn mount_directory_as(
    engine: &Engine,
    node: &ScanNode,
    parent: InstanceId,
    name: &str,
    mount: &mut MountCounts,
    relative: &str,
    parent_index: Option<&mut ChildIndex>,
) -> InstanceId {
    let mut relative_buf = relative.to_string();
    match nested_project(engine, node) {
        Some(valid) => mount_nested_project(engine, node, &valid, parent, name, mount, &mut relative_buf, parent_index),
        None => mount_plain_directory_as(engine, node, parent, name, mount, &mut relative_buf, parent_index),
    }
}

/// A directory's `default.project.json`: Rojo mounts the directory as that project "instead of anything else in the
/// directory" (rojo.space/docs/v7/sync-details/#projects), init scripts included. Wally packages each ship one.
/// None, reported, for a file that isn't a project.
#[doc(hidden)]
pub fn nested_project(engine: &Engine, node: &ScanNode) -> Option<ValidatedProject> {
    let file = &node.entries[node.default_project? as usize];
    let path = format!("{}/{file}", node.path);
    let Some(project) = read_json(&path).filter(|project| project.get("tree").is_some_and(serde_json::Value::is_object)) else {
        engine.warn(format!("{path}: not a project r-engine can read (JSON with a \"tree\" object); the directory mounts as it is"));
        return None;
    };
    match project_problem(&project, &path) {
        Ok((emit, globs)) => Some(ValidatedProject { json: project, emit, globs }),
        Err(problem) => {
            engine.warn(format!("{path}: not a valid Rojo project ({problem}; Rojo refuses the build); the directory mounts as it is"));
            None
        }
    }
}

/// Runs `f`, a part of a mount, with what `ignored` names left out
#[doc(hidden)]
pub fn with_ignored<T>(engine: &Engine, ignored: Option<Rc<[IgnoreRule]>>, f: impl FnOnce() -> T) -> T {
    let before = std::mem::replace(&mut engine.state.borrow_mut().project.ignored, ignored);
    let result = f();
    engine.state.borrow_mut().project.ignored = before;
    result
}

/// Runs `f`, which mounts a project in `folder`, with its compiled `globs` left out too
fn with_project_globs<T>(engine: &Engine, globs: &[std::sync::Arc<ignore_paths::Glob>], folder: &str, f: impl FnOnce() -> T) -> T {
    let around = engine.state.borrow().project.ignored.clone();
    if globs.is_empty() && !around.as_deref().unwrap_or_default().iter().any(IgnoreRule::is_sync) {
        return f();
    }
    let own = globs.iter().map(|glob| IgnoreRule::of_project(glob.clone(), folder));
    let ignored = around.as_deref().unwrap_or_default().iter().filter(|rule| !rule.is_sync()).cloned().chain(own).collect();
    with_ignored(engine, Some(ignored), f)
}

/// Runs `f`, which mounts the tree of `project` (a file in `folder`), a project inside the mount's, with that project's own
/// `globIgnorePaths` and `emitLegacyScripts`
#[doc(hidden)]
pub fn in_project<T>(engine: &Engine, project: &ValidatedProject, folder: &str, mount: &mut MountCounts, f: impl FnOnce(&mut MountCounts) -> T) -> T {
    mount.projects += 1;
    mount.project_depth += 1;
    let result = with_project_globs(engine, &project.globs, folder, || with_legacy_scripts(mount, project.emit, f));
    mount.project_depth -= 1;
    result
}

/// A nested project's tree mounted as the child `name` of `parent`. One whose `$path` is refused or names nothing mounts
/// the directory as it is; one past a limit above is left an empty Folder, reported.
#[allow(clippy::too_many_arguments)]
fn mount_nested_project(
    engine: &Engine,
    node: &ScanNode,
    valid: &ValidatedProject,
    parent: InstanceId,
    name: &str,
    mount: &mut MountCounts,
    relative: &mut String,
    mut parent_index: Option<&mut ChildIndex>,
) -> InstanceId {
    let project_file = default_project_path(node);
    if let Some(reason) = projects_stopped(mount) {
        engine.warn(format!("{project_file}: {reason}; not mounted"));
        return ensure_child_indexed(&mut engine.state.borrow_mut(), &engine.reflection, parent, name, "Folder", mount, parent_index);
    }
    let tree = valid.json.get("tree").and_then(serde_json::Value::as_object);
    let mounted = tree.and_then(|tree| in_project(engine, valid, &node.path, mount, |mount| mount_project_node(engine, node, &project_file, tree, None, parent, name, mount, relative, parent_index.as_deref_mut())));
    match mounted {
        Some(instance) => instance,
        None => mount_plain_directory_as(engine, node, parent, name, mount, relative, parent_index),
    }
}

/// The target of a `$path` (`path`, split into `segments`), looked up only in `base`'s listing, which holds nothing outside the
/// project's folder, with the projects' `globIgnorePaths` as they are where the `$path` leads. None when the listing has no such target.
#[doc(hidden)]
pub fn listed_target<'a>(engine: &Engine, base: &'a ScanNode, path: &str, segments: &[&str]) -> Option<(Listed<'a>, Option<Rc<[IgnoreRule]>>)> {
    let along = |path: &Path, target: &ScanNode| engine.state.borrow().project.ignored.as_deref().map(|rules| ignore_paths::along(rules, &base.path, path, &target.path));
    let path = Path::new(path);
    let Some((last, folders)) = segments.split_last() else {
        return Some((Listed::Base, along(path, base)));
    };
    let folder = folders.iter().try_fold(base, |dir, segment| dir.dirs.get(*segment))?;
    if let Some(dir) = folder.dirs.get(*last) {
        return Some((Listed::Directory(dir), along(path, dir)));
    }
    let listed = folder.entries.iter().any(|entry| entry == last);
    listed.then(|| (Listed::File(folder, format!("{}/{last}", folder.path)), along(path.parent().unwrap_or(Path::new("")), folder)))
}

/// The target of a `$path` ([`listed_target`]) mounted as the child `name` of `parent`. None when there is none, or it makes nothing.
#[allow(clippy::too_many_arguments)]
fn mount_listed_path(
    engine: &Engine,
    base: &ScanNode,
    path: &str,
    segments: &[&str],
    parent: InstanceId,
    name: &str,
    mount: &mut MountCounts,
    relative: &str,
    parent_index: Option<&mut ChildIndex>,
) -> Option<InstanceId> {
    let (target, ignored) = listed_target(engine, base, path, segments)?;
    with_ignored(engine, ignored, || match target {
        Listed::Base => Some(mount_plain_directory_as(engine, base, parent, name, mount, &mut relative.to_string(), parent_index)),
        Listed::Directory(dir) => Some(mount_directory_as(engine, dir, parent, name, mount, relative, parent_index)),
        Listed::File(folder, file) => mount_file(engine, &file, segments.last()?, Some(name), parent, mount, parent_index, Some(folder)),
    })
}

/// A node of a nested project's tree (`$path`s relative to `base`, the folder of `project_file`) mounted as the child `name` of
/// `parent`, its `$properties` and `$attributes` given to it ([`apply_node_values`]), then its child nodes. A `$className` beside a
/// `$path` gives the class when the `$path` makes a Folder, as Rojo's snapshot_project_node does (a project file's `$path` to an
/// empty folder with `"$className": "Configuration"` is a Configuration; with another class Rojo refuses the build, and the
/// `$path`'s class is kept, reported). `place`: the class of the place's instance the node is named as ([`place_class`]), which it
/// takes when it names none and its `$path`, if any, makes a Folder; None for a project's top node, whose class is the outer node's
/// to infer. None when its `$path` is refused or names nothing, reported unless Rojo allows that (`{ "optional": ... }`).
#[allow(clippy::too_many_arguments)]
#[doc(hidden)]
pub fn mount_project_node(
    engine: &Engine,
    base: &ScanNode,
    project_file: &str,
    tree: &serde_json::Map<String, serde_json::Value>,
    place: Option<&'static str>,
    parent: InstanceId,
    name: &str,
    mount: &mut MountCounts,
    relative: &str,
    mut parent_index: Option<&mut ChildIndex>,
) -> Option<InstanceId> {
    let reflection = &engine.reflection;
    let named = tree.get("$className").and_then(|value| value.as_str());
    let class_name = named.filter(|class_name| reflection.class_id(class_name).is_some_and(|class| !reflection.class(class).service));
    let optional = tree.get("$path").and_then(|value| value.get("optional")?.as_str());
    // (what was below the node's instance before its `$path` mounted, when it has child nodes: the rest its `$path` made, whose
    // names are other instances than the child nodes', as `rojo build` 7.6.1 makes them)
    let has_child_nodes = tree.iter().any(|(key, value)| !key.starts_with('$') && value.is_object());
    let before: Option<FxHashSet<InstanceId>> = (has_child_nodes && tree.contains_key("$path")).then(|| {
        let state = engine.state.borrow();
        find_child(&state, parent, name).map(|existing| state.dom.children_of(existing).iter().copied().collect()).unwrap_or_default()
    });
    let instance = match optional.or_else(|| tree.get("$path")?.as_str()) {
        Some(path) => {
            let segments: Vec<&str> = path.split(['/', '\\']).filter(|segment| !segment.is_empty() && *segment != ".").collect();
            if leaves_project_folder(path, &segments) {
                engine.warn(format!("{project_file}: $path {path} leaves the project's folder; not mounted"));
                return None;
            }
            let found = mount_listed_path(engine, base, path, &segments, parent, name, mount, relative, parent_index.as_deref_mut());
            if found.is_none() && optional.is_none() {
                engine.warn(format!("{project_file}: $path {path} names nothing r-engine can mount; not mounted"));
            }
            match (found, class_name.or(place)) {
                (Some(found), _) => {
                    match named {
                        Some(class_name) => {
                            if let Err(made) = take_node_class(engine, found, class_name) {
                                engine.warn(class_refused(project_file, name, class_name, path, &made));
                            }
                        }
                        None => take_place_class(engine, found, place),
                    }
                    found
                }
                // (an optional `$path` that is missing leaves a node with a class, its `$className` or the place's, that instance, its
                // values and children, as `rojo build` 7.6.1 makes it; one without is left out with its children)
                (None, Some(class_name)) if optional.is_some() => ensure_child_indexed(&mut engine.state.borrow_mut(), reflection, parent, name, class_name, mount, parent_index),
                (None, _) => return None,
            }
        }
        None => {
            let mut state = engine.state.borrow_mut();
            // (below a service's own project: StarterPlayer's StarterPlayerScripts, Workspace's Terrain)
            ensure_child_indexed(&mut state, reflection, parent, name, class_name.or(place).unwrap_or("Folder"), mount, parent_index)
        }
    };
    if let Some(id) = tree.get("$id").and_then(serde_json::Value::as_str) {
        note_rojo_id(&mut engine.state.borrow_mut(), instance, id);
    }
    // (checked when the project was read: nested_project, mount_project_file)
    if let Ok(Some(values)) = json_model::NodeValues::new(tree.get("$properties"), tree.get("$attributes"), relative, project_file) {
        apply_node_values(engine, instance, &values);
    }
    let made = before.map(|before| names_made(engine, instance, &before)).unwrap_or_default();
    mount_child_nodes(engine, base, project_file, tree, instance, &made, mount, relative);
    Some(instance)
}

/// The child nodes of a nested project's node ([`mount_project_node`]) mounted below `instance`, the node's own. `made`: the names
/// of what its `$path` made there, which a child node of the same name stands beside.
#[allow(clippy::too_many_arguments)]
#[doc(hidden)]
pub fn mount_child_nodes(
    engine: &Engine,
    base: &ScanNode,
    project_file: &str,
    tree: &serde_json::Map<String, serde_json::Value>,
    instance: InstanceId,
    made: &FxHashSet<Box<[u8]>>,
    mount: &mut MountCounts,
    relative: &str,
) {
    for (child_name, child) in tree {
        if let (false, Some(child)) = (child_name.starts_with('$'), child.as_object()) {
            let beside = made.contains(child_name.as_bytes());
            let mounted_as = if beside { beside_name(child_name) } else { child_name.clone() };
            let place = place_class(&engine.reflection.class(engine.state.borrow().dom.at(instance).class).name, child_name);
            let made = mount_project_node(engine, base, project_file, child, place, instance, &mounted_as, mount, &format!("{relative}/{child_name}"), None);
            if let (true, Some(made)) = (beside, made) {
                rename(engine, made, child_name);
            }
        }
    }
}

/// The names of the children of `instance` that were not there `before`
#[doc(hidden)]
pub fn names_made(engine: &Engine, instance: InstanceId, before: &FxHashSet<InstanceId>) -> FxHashSet<Box<[u8]>> {
    let state = engine.state.borrow();
    state.dom.children_of(instance).iter().filter(|child| !before.contains(child)).map(|&child| Box::from(state.dom.at(child).name.as_bytes())).collect()
}

/// Gives `found`, what a Rojo project node's `$path` made, the node's `$className`, as Rojo's snapshot_project_node takes the pair:
/// a Folder becomes an instance of that class; anything else keeps its class, which Err names (Rojo refuses the build, the same
/// class too). A class r-engine doesn't know gives nothing, nor does a service's over a Folder (a node of its own would be a Folder).
#[doc(hidden)]
pub fn take_node_class(engine: &Engine, found: InstanceId, class_name: &str) -> Result<(), String> {
    let reflection = &engine.reflection;
    let Some(class) = reflection.class_id(class_name) else { return Ok(()) };
    let mut state = engine.state.borrow_mut();
    let made_class = state.dom.at(found).class;
    // (a directory Rojo makes a Folder of whose instance has another class, a place's StarterPlayerScripts say, is a Folder
    // here: `rojo build` 7.7.1 takes the node's class over it, and refuses only a `$path` whose own snapshot is no Folder)
    let folder_dir = state.project.folder_dirs.remove(&found);
    if Some(made_class) != reflection.k(KClass::Folder) && !folder_dir {
        return Err(reflection.class(made_class).name.to_string());
    }
    if reflection.class(class).service {
        return Ok(());
    }
    state.dom.set_class(reflection, found, class);
    state.project.implicit_dirs.retain(|&dir| dir != found);
    Ok(())
}

/// Gives `found`, what the `$path` of a Rojo project node without a `$className` made, the class of the place's instance the node is
/// named as (`place`, [`place_class`]) when it is a Folder, whatever made it one: a meta file, a project or a model file that names
/// Folder. Rojo's snapshot_project_node infers it so: `rojo build` 7.6.1 makes a `StarterPlayerScripts` node over a folder whose
/// init.meta.json has className Folder a StarterPlayerScripts.
#[doc(hidden)]
pub fn take_place_class(engine: &Engine, found: InstanceId, place: Option<&'static str>) {
    let reflection = &engine.reflection;
    let Some(class) = place.and_then(|place| reflection.class_id(place)) else { return };
    let mut state = engine.state.borrow_mut();
    if Some(state.dom.at(found).class) == reflection.k(KClass::Folder) {
        state.dom.set_class(reflection, found, class);
        state.project.implicit_dirs.retain(|&dir| dir != found);
    }
}

/// A scanned directory mounted as the child `name` of `parent` (its init script, else its `init.csv`, else its init.meta.json
/// className decide its class, as Rojo looks for them; a Folder otherwise), then its contents.
#[doc(hidden)]
pub fn mount_plain_directory_as(
    engine: &Engine,
    node: &ScanNode,
    parent: InstanceId,
    name: &str,
    mount: &mut MountCounts,
    relative: &mut String,
    parent_index: Option<&mut ChildIndex>,
) -> InstanceId {
    let reflection = &engine.reflection;
    let full_path = &node.path;
    if node.unlisted {
        engine.warn(format!("{full_path}: a Git repository's own directory; mounted as an empty Folder (Rojo builds what is in it)"));
    }
    let mut meta_entries = [None, None];
    let mut csv_entry: Option<&str> = None;
    // (priority in INIT_SCRIPTS, entry index, kind)
    let mut best_init: Option<(usize, usize, ScriptKind)> = None;
    if node.has_init {
        for (index, entry) in node.entries.iter().enumerate() {
            if !starts_with_ignore_ascii_case(entry, "init.") {
                continue;
            }
            if let Some(slot) = ["init.meta.json", "init.meta.jsonc"].iter().position(|name| opens_as(entry, name)) {
                meta_entries[slot] = Some(entry.as_str());
                continue;
            }
            if opens_as(entry, "init.csv") {
                csv_entry = Some(entry.as_str());
                continue;
            }
            if let Some(priority) = INIT_SCRIPTS.iter().position(|(name, _)| opens_as(entry, name)) {
                if best_init.is_none_or(|(best_p, _, _)| priority < best_p) {
                    best_init = Some((priority, index, INIT_SCRIPTS[priority].1));
                }
            }
        }
    }
    let metas = meta_entries.map(|entry| {
        let file = format!("{full_path}/{}", entry?);
        read_meta(engine, &file, true).map(|meta| (file, meta))
    });
    let meta_class_entry = metas.iter().flatten().find(|(_, meta)| meta.class_name.is_some());
    let meta_file = meta_class_entry.map(|(file, _)| file.as_str());
    // (a class the engine's reflection does not have: `rojo build` 7.6.1 builds an instance of that class name, which r-engine
    // cannot make; a service's class, such as Workspace, both make, as a child like any other)
    let meta_class = meta_class_entry.and_then(|(_, m)| m.class_name.as_deref()).and_then(|class_name| {
        let id = resolve_mount_class(reflection, class_name);
        if id.is_none() {
            engine.warn(format!("{}: className {class_name} is no class r-engine knows (Rojo builds an instance of that class name); mounted as a Folder", meta_file.unwrap_or_default()));
        }
        id.map(|id| (class_name, id))
    });
    let init = best_init.map(|(_, index, kind)| {
        let found = &node.entries[index];
        let (class, run_context) = kind.class(mount.emit_legacy_scripts);
        (format!("{full_path}/{found}"), class, run_context)
    });
    // (Rojo looks for init.csv after the init scripts)
    let table = csv_entry.filter(|_| init.is_none()).and_then(|file| localization_contents(engine, &format!("{full_path}/{file}"), mount));
    // (Rojo applies the className first: refused there, the meta file's values are not applied either)
    let made_by_file = init.is_some() || table.is_some();
    let class_refused = meta_class.is_some() && made_by_file;
    if let (Some((meta_class_name, _)), Some(file), true) = (meta_class, &meta_file, class_refused) {
        let kind = if init.is_some() { "script" } else { "LocalizationTable" };
        engine.warn(format!("{file}: className in init.meta.json can only be specified if the affected directory would turn into a Folder instance (Rojo refuses the build); the directory is its init file's {kind}, not a {meta_class_name}"));
    }
    let known = match relative.as_str() {
        "StarterPlayer/StarterPlayerScripts" => Some("StarterPlayerScripts"),
        "StarterPlayer/StarterCharacterScripts" => Some("StarterCharacterScripts"),
        "Workspace/Terrain" => Some("Terrain"),
        _ => None,
    };
    let explicit_class = init
        .as_ref()
        .and_then(|&(_, c, _)| reflection.k(c))
        .or_else(|| table.as_ref().and_then(|_| reflection.class_id("LocalizationTable")))
        .or_else(|| meta_class.map(|(_, id)| id))
        .or_else(|| known.and_then(|name| reflection.class_id(name)));
    let implicit = explicit_class.is_none();
    let class_id = explicit_class.or_else(|| reflection.k(KClass::Folder)).expect("mounted class");
    let (child, placed_folder) = {
        let mut state = engine.state.borrow_mut();
        let child = ensure_child_opt_class(&mut state, reflection, parent, name, Some(class_id), mount, parent_index);
        if let Some((path, _, run_context)) = &init {
            let instance = state.dom.at_mut(child);
            instance.set_source_path(Some(Rc::from(path.as_str())));
            instance.set_source(None);
            mount.scripts += 1;
            if let Some(run_context) = *run_context {
                set_run_context(&mut state, reflection, mount, child, run_context);
            }
        }
        if let Some(contents) = table {
            set_localization_contents(&mut state, reflection, child, contents);
        }
        // (a directory that says no class of its own takes the place's, once its hierarchy is known: use_studio_hierarchy)
        if implicit {
            state.project.implicit_dirs.push(child);
        }
        let folder = reflection.k(KClass::Folder);
        let rojo_folder = !made_by_file && meta_class.is_none_or(|(_, id)| Some(id) == folder);
        let placed_folder = rojo_folder && Some(state.dom.at(child).class) != folder;
        if placed_folder {
            state.project.folder_dirs.insert(child);
        }
        (child, placed_folder && known.is_some())
    };
    // Rojo makes an init script or init.csv as the file it is, named by the directory, so the meta file beside such a file
    // is `<directory>.meta.json` inside the directory (its own name, whatever a project node calls it); then init.meta.json
    // (`rojo build` 7.6.1: `d/init.luau` with `d/d.meta.json`)
    if made_by_file {
        let own_name = full_path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(name);
        for adjacent in adjacent_meta_files(Some(node), full_path, own_name) {
            if let Some(adjacent_meta) = read_meta(engine, &adjacent, false) {
                apply_meta(engine, child, adjacent_meta, &adjacent);
            }
        }
    }
    let mut has_class = made_by_file;
    for (file, meta) in metas.into_iter().flatten() {
        if meta.class_name.is_some() && has_class {
            if !class_refused {
                engine.warn(format!("{file}: className can only be specified for a Folder (Rojo refuses the build)"));
            }
            continue;
        }
        has_class |= meta.class_name.as_deref().is_some_and(|class| class != "Folder");
        // (StarterPlayerScripts, StarterCharacterScripts and Terrain are a Folder's to Rojo when the file applies, as a service's is:
        // `rojo build` 7.6.1 refuses a WaterWaveSize without className Terrain, "Unknown property Folder.WaterWaveSize")
        apply_meta_as(engine, child, placed_folder.then_some("Folder"), meta, &file);
    }
    mount_directory_buf(engine, node, child, mount, relative);
    child
}

/// A meta file read as Rojo reads it (`directory`: an init.meta.json, which may name a class); None, reported, for one Rojo
/// refuses ("File contained malformed .meta.json data")
#[doc(hidden)]
pub fn read_meta(engine: &Engine, path: &str, directory: bool) -> Option<json_model::Meta> {
    files::note(Path::new(path));
    let read = read_mounted(path).map_err(|error| error.to_string()).and_then(|bytes| json_model::Meta::read(&bytes, directory));
    match read {
        Ok(meta) => Some(meta),
        Err(problem) => {
            let kind = if directory { "init.meta.json" } else { ".meta.json" };
            engine.warn(format!("{path}: File contained malformed {kind} data ({problem}; Rojo refuses the build); not applied"));
            None
        }
    }
}

/// Gives `target`, the instance a file or directory made, the properties and attributes of its meta file `path` (Rojo's
/// AdjacentMetadata / DirectoryMetadata apply_properties: resolved by the target's class, as `rojo build` 7.6.1 writes them).
/// One Rojo refuses ("error applying meta file", an attribute it can't resolve) is reported and not applied.
#[doc(hidden)]
pub fn apply_meta(engine: &Engine, target: InstanceId, meta: json_model::Meta, path: &str) {
    apply_meta_as(engine, target, None, meta, path);
}

/// [`apply_meta`] with the values resolved by class `resolved_by`, when that is not the target's own: a Folder's, where Rojo gives the
/// Folder the class of the place's instance only after it applied the file ([`apply_service_meta`], [`mount_plain_directory_as`])
fn apply_meta_as(engine: &Engine, target: InstanceId, resolved_by: Option<&str>, meta: json_model::Meta, path: &str) {
    if let Some(id) = &meta.id {
        note_rojo_id(&mut engine.state.borrow_mut(), target, id);
    }
    if meta.is_empty() {
        return;
    }
    let (class_name, name) = {
        let state = engine.state.borrow();
        let instance = state.dom.at(target);
        (engine.reflection.class(instance.class).name.to_string(), String::from_utf8_lossy(instance.name.as_bytes()).into_owned())
    };
    let problem = match meta.model(resolved_by.unwrap_or(&class_name), &name) {
        Ok(dom) => return merge_values(engine, target, &dom),
        Err(json_model::MetaError::Property(problem)) => {
            let why = resolved_by.map_or_else(String::new, |made| format!(": it reads the file's properties as a {made}'s without \"className\": \"{class_name}\" in it"));
            format!("error applying meta file ({problem}; Rojo refuses the build{why})")
        }
        Err(json_model::MetaError::Attribute(problem)) => format!("{problem} (Rojo refuses the build)"),
        Err(json_model::MetaError::Write(problem)) => written_where(engine, target, &name, problem),
    };
    engine.warn(format!("{path}: {problem}; not applied"));
}

/// Scanned directory `node` given to service `service`, whatever project is in it: the values of its `init.meta.json`
/// ([`apply_service_meta`]), then its contents as the service's children. Nothing of it when Rojo makes another instance of it.
#[doc(hidden)]
pub fn plain_directory_on_service(engine: &Engine, node: &ScanNode, service: InstanceId, service_name: &str, mount: &mut MountCounts) -> OnService {
    let on = apply_service_meta(engine, node, service, service_name, mount);
    if on != OnService::Other {
        mount_directory(engine, node, service, mount, service_name);
    }
    on
}

/// Mounts what Rojo makes of `path`, which is mapped to service `service`, when that is no service: a child of the DataModel named as
/// the service, as `rojo build` 7.6.1 writes it (a `Workspace` folder with an init.luau is a ModuleScript named Workspace). The
/// service, which every place has, stays beside it and gets nothing of it, which is reported. `mounted` mounts it as a child of the
/// instance and under the name it is given, or nothing.
#[doc(hidden)]
pub fn mount_beside_service(engine: &Engine, service: InstanceId, service_name: &str, path: &str, mounted: impl FnOnce(InstanceId, &str) -> Option<InstanceId>) -> Option<InstanceId> {
    // (under a name of its own first: the service has the other)
    let made = mounted(engine.world().game, &beside_name(service_name))?;
    rename(engine, made, service_name);
    let class = {
        let mut state = engine.state.borrow_mut();
        state.project.beside_services.insert(service, made);
        engine.reflection.class(state.dom.at(made).class).name.to_string()
    };
    engine.warn(format!("{path}: Rojo makes this a {class} named {service_name}, not the service; mounted so, beside the service, which gets nothing of it"));
    Some(made)
}

/// Gives `service` the properties, attributes and id of the `init.meta.json` of `node`, the directory mounted on it, as `rojo
/// build` (7.6.1, 7.7.0 and 7.7.1) gives them to a service whose `$path` names the directory. Rojo makes the directory a Folder
/// unless the file's className says otherwise, applies the file, and only then gives a Folder the service's class: a file that
/// names the service's class sets the service's properties; one that names none (or Folder) sets what a Folder has, attributes
/// and tags, and a property of the service in it is refused ("Unknown property Folder.Gravity"). What Rojo refuses is reported and
/// not applied. The answer: what Rojo makes of the directory, which is another instance when it has an init script or an init.csv, or
/// the file names another class.
fn apply_service_meta(engine: &Engine, node: &ScanNode, service: InstanceId, service_name: &str, mount: &mut MountCounts) -> OnService {
    let entry = |name: &str| node.entries.iter().find(|entry| opens_as(entry, name));
    // (an init.csv Rojo refuses is reported, and the directory is the service's)
    if INIT_SCRIPTS.iter().any(|&(name, _)| entry(name).is_some()) || entry("init.csv").is_some_and(|file| localization_contents(engine, &format!("{}/{file}", node.path), mount).is_some()) {
        return OnService::Other;
    }
    let mut on = OnService::Folder;
    for file in ["init.meta.json", "init.meta.jsonc"].into_iter().filter_map(entry) {
        let path = format!("{}/{file}", node.path);
        let Some(meta) = read_meta(engine, &path, true) else { continue };
        if on == OnService::Named {
            if meta.class_name.is_some() {
                engine.warn(format!("{path}: className can only be specified for a Folder (Rojo refuses the build)"));
            } else {
                apply_meta(engine, service, meta, &path);
            }
            continue;
        }
        on = apply_service_meta_file(engine, service, service_name, &path, meta);
        if on == OnService::Other {
            break;
        }
    }
    on
}

fn apply_service_meta_file(engine: &Engine, service: InstanceId, service_name: &str, path: &str, meta: json_model::Meta) -> OnService {
    let class = engine.state.borrow().dom.at(service).class;
    let class_name = &engine.reflection.class(class).name;
    match meta.class_name.as_deref() {
        None | Some("Folder") => {
            apply_meta_as(engine, service, Some("Folder"), meta, path);
            OnService::Folder
        }
        Some(named) if *named == **class_name => {
            apply_meta(engine, service, meta, path);
            OnService::Named
        }
        Some(named) if resolve_mount_class(&engine.reflection, named).is_some() => OnService::Other,
        Some(named) => {
            engine.warn(format!("{path}: className {named} is no class r-engine knows (Rojo builds an instance of that class name, named {service_name}, not the service); not applied"));
            OnService::Folder
        }
    }
}

/// A project's own LightingStyle and PrioritizeLightingQuality, given to `target` when it is Lighting (`gives`: whether the values
/// given hold the property), are the run's on both sides, whatever its place file's become ([`migrate_place_lighting`])
#[doc(hidden)]
pub fn lighting_given(state: &mut State, reflection: &Reflection, target: InstanceId, gives: impl Fn(&str) -> bool) {
    if &*reflection.class(state.dom.at(target).class).name != "Lighting" {
        return;
    }
    if gives("LightingStyle") {
        state.project.migrated_lighting.soft = None;
    }
    if gives("PrioritizeLightingQuality") {
        state.project.migrated_lighting.prioritize_quality = None;
    }
}

/// rbx_binary's `problem` writing a lone instance named `name` (json_model's written), naming `target`, the instance it stands
/// for, by its full name, as `rojo build` 7.7.0 names it ("on instance ReplicatedStorage.Part", not "Part")
fn written_where(engine: &Engine, target: InstanceId, name: &str, problem: String) -> String {
    let full_name = engine.state.borrow().dom.full_name(&engine.reflection, target);
    json_model::named(&problem, name, &full_name)
}

/// Gives `target` the values of the one instance `dom`'s root holds (a meta file's or a project node's, as `rojo build` writes
/// them): each property over the target's own, its attributes and tags, when it has some, in place of the target's
fn merge_values(engine: &Engine, target: InstanceId, dom: &WeakDom) {
    let plan = ModelPlan::new(&engine.reflection, dom, dom.root().children());
    // (an empty Tags or Attributes given replaces what the instance had: `rojo build` 7.6.1 writes them over a meta file's)
    let given = dom.root().children().first().and_then(|&root| dom.get_by_ref(root)).map_or(plan::Given::default(), |root| plan::Given {
        attributes: root.properties.contains_key(&rbx_dom_weak::ustr("Attributes")),
        tags: root.properties.contains_key(&rbx_dom_weak::ustr("Tags")),
    });
    let mut state = engine.state.borrow_mut();
    plan.merge_root_into(&mut state, &engine.reflection, target, given);
    if let Some(root) = dom.root().children().first().and_then(|&root| dom.get_by_ref(root)) {
        lighting_given(&mut state, &engine.reflection, target, |property| root.properties.contains_key(&rbx_dom_weak::ustr(property)));
    }
    // (a Source given so is the module's, over the file it came from: a JSON module that has one is a script)
    let instance = state.dom.at_mut(target);
    if instance.source().is_some() {
        instance.set_flag(flags::JSON_MODULE, false);
    }
}

/// Gives `target`, the instance a Rojo project node made, the node's `$properties` and `$attributes`, as `rojo build` 7.6.1
/// writes them (snapshot_project_node): resolved by the instance's class (its `$path`'s, else its `$className`, else the
/// service's or the place's own), each property over what the `$path` made (its meta files' values too), and `$attributes`
/// in place of every attribute it had. `Name` and `Parent` are left out, reported as Rojo warns of them; values Rojo refuses
/// are reported and none of the node's are applied.
#[doc(hidden)]
pub fn apply_node_values(engine: &Engine, target: InstanceId, values: &json_model::NodeValues) {
    apply_node_values_as(engine, target, None, values);
}

/// [`apply_node_values`] with the values resolved by class `resolved_by`, when that is not the target's own ([`tree_on_service`])
#[doc(hidden)]
pub fn apply_node_values_as(engine: &Engine, target: InstanceId, resolved_by: Option<&str>, values: &json_model::NodeValues) {
    let (class_name, name) = {
        let state = engine.state.borrow();
        let instance = state.dom.at(target);
        (engine.reflection.class(instance.class).name.to_string(), String::from_utf8_lossy(instance.name.as_bytes()).into_owned())
    };
    let file = &values.file;
    let problem = match values.model(resolved_by.unwrap_or(&class_name), &name) {
        Ok((dom, left_out)) => {
            for property in left_out {
                engine.warn(format!("Property '{property}' cannot be set manually, ignoring. Attempted to set in '{name}' at {file}"));
            }
            return merge_values(engine, target, &dom);
        }
        Err(json_model::MetaError::Property(problem)) => {
            let why = resolved_by.map_or_else(String::new, |made| format!(": it reads the $properties as a {made}'s without \"$className\": \"{class_name}\" beside them"));
            format!("Unresolvable property in project at path {file} ({problem}; Rojo refuses the build{why})")
        }
        Err(json_model::MetaError::Attribute(problem)) => format!("Unresolvable attribute in project at path {file} ({problem}; Rojo refuses the build)"),
        Err(json_model::MetaError::Write(problem)) => format!("{file}: {} (Rojo refuses the build)", written_where(engine, target, &name, problem)),
    };
    engine.warn(format!("{problem}; the $properties and $attributes of {name} not applied"));
}

/// A file entry of a mounted directory (`file_name` its name on disk; `name` overrides the instance name; `folder`: the listing
/// holding it, when the caller has it) by Rojo's sync rules, each taking its suffix in lower case alone: scripts by suffix,
/// project files, JSON models, JSON modules, localization tables, text files, models, TOML and YAML modules, then the meta file
/// beside it ([`adjacent_meta_files`]). Other files are ignored. The instance it mounted (a model file's top instance named
/// `name`), if any.
#[allow(clippy::too_many_arguments)]
#[doc(hidden)]
pub fn mount_file(
    engine: &Engine,
    full_path: &str,
    file_name: &str,
    name: Option<&str>,
    instance: InstanceId,
    mount: &mut MountCounts,
    parent_index: Option<&mut ChildIndex>,
    folder: Option<&ScanNode>,
) -> Option<InstanceId> {
    let rules = ends_with_ignore_ascii_case(file_name, ".jsonc").then(|| engine.state.borrow().project.ignored.clone()).flatten();
    let custom = rules.as_deref().unwrap_or_default().iter().find_map(|rule| rule.sync(full_path));
    let made = if let Some(rule) = custom {
        let stem = match &rule.suffix {
            Some(suffix) => file_name.strip_suffix(suffix).unwrap_or(file_name),
            None => file_stem(file_name),
        };
        // Select the existing reader independently of the on-disk name. The real path
        // still identifies the source, and the custom stem selects its adjacent meta.
        let reader = match rule.kind.as_str() {
            "ignore" => return None,
            "text" => "x.txt",
            "json" => "x.json",
            "jsonModel" => "x.model.json",
            "project" => "x.project.json",
            "moduleScript" => "x.luau",
            "serverScript" => "x.server.luau",
            "clientScript" => "x.client.luau",
            "pluginScript" => "x.plugin.luau",
            "toml" => "x.toml",
            "yaml" => "x.yaml",
            "csv" => "x.csv",
            _ => file_name,
        };
        let (child, meta) = mount_file_rule(engine, full_path, reader, Some(name.unwrap_or(stem)), instance, mount, parent_index, folder)?;
        (child, meta.map(|_| stem))
    } else {
        mount_file_rule(engine, full_path, file_name, name, instance, mount, parent_index, folder)?
    };
    // (Rojo's rules for scripts, JSON modules, text files, localization tables, TOML and YAML each read the meta file beside
    // the file; project files and models read none)
    if let Some(rule_name) = made.1
        && folder.is_none_or(|folder| folder.meta_files)
        && let Some(separator) = full_path.rfind(['/', '\\'])
    {
        for meta_path in adjacent_meta_files(folder, &full_path[..separator], rule_name) {
            if let Some(meta) = read_meta(engine, &meta_path, false) {
                apply_meta(engine, made.0, meta, &meta_path);
            }
        }
    }
    Some(made.0)
}

/// [`mount_file`]'s rules: the instance the file made, and the name its rule gave it when the rule reads a meta file
#[allow(clippy::too_many_arguments)]
fn mount_file_rule<'a>(
    engine: &Engine,
    full_path: &str,
    file_name: &'a str,
    name: Option<&str>,
    instance: InstanceId,
    mount: &mut MountCounts,
    parent_index: Option<&mut ChildIndex>,
    folder: Option<&ScanNode>,
) -> Option<(InstanceId, Option<&'a str>)> {
    let reflection = &engine.reflection;
    let file_name = json_rule_name(file_name);
    if let Some((script_name, kind)) = script_info(file_name) {
        let (script_class, run_context) = kind.class(mount.emit_legacy_scripts);
        let class_id = reflection.k(script_class).expect("mounted class");
        let mut state = engine.state.borrow_mut();
        let child = ensure_child_opt_class(&mut state, reflection, instance, name.unwrap_or(script_name), Some(class_id), mount, parent_index);
        let class = state.dom.at(child).class;
        if reflection.is_k(class, KClass::LuaSourceContainer) {
            let instance = state.dom.at_mut(child);
            instance.set_source_path(Some(Rc::from(full_path)));
            instance.set_source(None);
            // (a JSON module of an earlier root this script takes over is a script now)
            instance.set_flag(flags::JSON_MODULE, false);
            mount.scripts += 1;
        }
        // (`.plugin.luau`: a Script that runs in a plugin alone, which a playing client or server never starts: scripts.rs)
        if let Some(run_context) = run_context {
            set_run_context(&mut state, reflection, mount, child, run_context);
        }
        Some((child, Some(script_name)))
    } else if file_name.ends_with(".project.json") {
        // Rojo's project rule: a project file beside other files is its project's tree
        let listed_folder;
        let folder = match folder {
            Some(folder) => folder,
            None => {
                let Some((directory, _)) = full_path.rsplit_once('/') else { return None };
                listed_folder = listed(directory.to_string());
                keep_listing(engine, listed_folder.clone());
                &*listed_folder
            }
        };
        mount_project_file(engine, folder, full_path, file_name, name, instance, mount, parent_index).map(|made| (made, None))
    } else if file_name.ends_with(".txt") {
        // Rojo's text file: a StringValue named by the file's stem holding the file's text as it is (its line endings and a
        // byte order mark kept). Rojo refuses a file that is not UTF-8 (`rojo build` 7.6.1: "File was not valid UTF-8").
        let text = match read_mounted(full_path).map(String::from_utf8) {
            Ok(Ok(text)) => text,
            Ok(Err(_)) => {
                engine.warn(format!("{full_path}: a text file that is not UTF-8 (Rojo refuses it); not mounted"));
                mount.skipped += 1;
                return None;
            }
            Err(error) => {
                engine.warn(format!("{full_path}: {error}; not mounted"));
                mount.skipped += 1;
                return None;
            }
        };
        let mut state = engine.state.borrow_mut();
        let child = ensure_child_indexed(&mut state, reflection, instance, name.unwrap_or(file_stem(file_name)), "StringValue", mount, parent_index);
        if reflection.is_a(state.dom.at(child).class, "StringValue") {
            core::raw_set_silent(&mut state, reflection, child, K::Value as NameId, Value::String(Str::from(text.as_str())));
        }
        Some((child, Some(file_stem(file_name))))
    } else if file_name.ends_with(".model.json") {
        // Rojo's JSON model (project/json_model.rs): one instance, named after the file
        match mounted_plan(engine, full_path) {
            Some(plan) => {
                let made = instantiate_model(engine, &plan, name, instance);
                if let (Some(made), Some(id)) = (made, model_json_id(full_path)) {
                    note_rojo_id(&mut engine.state.borrow_mut(), made, &id);
                }
                made.map(|made| (made, None))
            }
            None => {
                mount.skipped += 1;
                None
            }
        }
    } else if file_name.ends_with(".json") && !file_name.ends_with(".meta.json") {
        // JSON modules (Rojo / JSON-backed data) return the decoded value; read on require
        let rule_name = &file_name[..file_name.len() - 5];
        let module_name = name.unwrap_or(rule_name);
        let class_id = reflection.k(KClass::ModuleScript).expect("mounted class");
        let mut state = engine.state.borrow_mut();
        let child = ensure_child_opt_class(&mut state, reflection, instance, module_name, Some(class_id), mount, parent_index);
        if reflection.is_k(state.dom.at(child).class, KClass::LuaSourceContainer) {
            let instance = state.dom.at_mut(child);
            instance.set_source_path(Some(Rc::from(full_path)));
            instance.set_source(None);
            instance.set_flag(flags::JSON_MODULE, true);
        }
        Some((child, Some(rule_name)))
    } else if file_name.ends_with(".csv") {
        // Rojo's localization table (localization_csv.rs), named by the file's stem
        let contents = localization_contents(engine, full_path, mount)?;
        let mut state = engine.state.borrow_mut();
        let child = ensure_child_indexed(&mut state, reflection, instance, name.unwrap_or(file_stem(file_name)), "LocalizationTable", mount, parent_index);
        set_localization_contents(&mut state, reflection, child, contents);
        Some((child, Some(file_stem(file_name))))
    } else if file_name.ends_with(".rbxm") || file_name.ends_with(".rbxmx") {
        // One top instance, named by the file's stem as Rojo names it. Rojo refuses the build for a model with none or more
        // (`rojo build` 7.6.1 and 7.7.0: "Rojo currently only supports model files with one top-level instance.").
        let plan = mounted_plan(engine, full_path)?;
        if plan.root_count() != 1 {
            engine.warn(format!("{full_path}: Rojo currently only supports model files with one top-level instance (this one has {}); not mounted", plan.root_count()));
            mount.skipped += 1;
            return None;
        }
        instantiate_model(engine, &plan, Some(name.unwrap_or(file_stem(file_name))), instance).map(|made| (made, None))
    } else if let Some(toml) = [(".toml", true), (".yaml", false), (".yml", false)].into_iter().find_map(|(suffix, toml)| file_name.ends_with(suffix).then_some(toml)) {
        // Rojo's TOML and YAML modules: a ModuleScript named by the file's stem whose source returns the file's data, the source
        // Rojo writes (data_files.rs); one Rojo refuses is reported and not mounted
        modules::in_engine::note_read(engine, full_path);
        let source = read_mounted(full_path).map_err(|error| error.to_string()).and_then(|bytes| if toml { data_files::toml_module_source(&bytes) } else { data_files::yaml_module_source(&bytes) });
        let source = match source {
            Ok(source) => source,
            Err(problem) => {
                let problem = match (toml, data_files::is_too_deep(&problem)) {
                    (_, true) => problem,
                    (true, false) => format!("File contains malformed TOML ({problem}; Rojo refuses the build)"),
                    (false, false) if problem.contains("Rojo crashes") => problem,
                    (false, false) => format!("{problem} (Rojo refuses the build)"),
                };
                engine.warn(format!("{full_path}: {problem}; not mounted"));
                mount.skipped += 1;
                return None;
            }
        };
        let class_id = reflection.k(KClass::ModuleScript).expect("mounted class");
        let mut state = engine.state.borrow_mut();
        let child = ensure_child_opt_class(&mut state, reflection, instance, name.unwrap_or(file_stem(file_name)), Some(class_id), mount, parent_index);
        if reflection.is_k(state.dom.at(child).class, KClass::LuaSourceContainer) {
            let instance = state.dom.at_mut(child);
            instance.set_source_path(None);
            instance.set_source(Some(Rc::from(source.into_bytes())));
            instance.set_flag(flags::JSON_MODULE, false);
        }
        Some((child, Some(file_stem(file_name))))
    } else {
        None
    }
}

/// The Contents of the LocalizationTable a CSV file makes (localization_csv.rs), or None, reported, for one Rojo refuses or
/// that does not read
fn localization_contents(engine: &Engine, path: &str, mount: &mut MountCounts) -> Option<String> {
    let problem = match read_mounted(path) {
        Ok(bytes) => match localization_csv::contents(&bytes) {
            Ok(contents) => return Some(contents),
            Err(problem) => format!("not a valid LocalizationTable CSV file ({problem}; Rojo refuses the build)"),
        },
        Err(error) => error.to_string(),
    };
    engine.warn(format!("{path}: {problem}; not mounted"));
    mount.skipped += 1;
    None
}

/// Gives a mounted LocalizationTable its Contents (what its entries are read from: services/localization.rs)
fn set_localization_contents(state: &mut State, reflection: &Reflection, table: InstanceId, contents: String) {
    if let (true, Some(property)) = (reflection.is_a(state.dom.at(table).class, "LocalizationTable"), reflection.name_id("Contents")) {
        core::raw_set_silent(state, reflection, table, property, Value::String(Str::from(contents.as_str())));
    }
}

/// A project file beside other files (`*.project.json`; `folder`, the listing holding it) mounted as the child `name` of
/// `parent`: its project's tree, as Rojo's project rule builds it (`rojo build` 7.6.1 and 7.7.0): named by the project's
/// `name`, else by the file with its suffix stripped whole (`x.project.json` "x", `.project.json` ""), or by the project node
/// whose `$path` names it, its `$path`s relative to its folder. One that does not read is reported and not mounted (Rojo
/// refuses the build: "File was not a valid Rojo project").
#[allow(clippy::too_many_arguments)]
fn mount_project_file(
    engine: &Engine,
    folder: &ScanNode,
    path: &str,
    file_name: &str,
    name: Option<&str>,
    parent: InstanceId,
    mount: &mut MountCounts,
    parent_index: Option<&mut ChildIndex>,
) -> Option<InstanceId> {
    let project = read_project_file(engine, path, mount)?;
    let tree = project.json.get("tree")?.as_object()?;
    let stem = &file_name[..file_name.len() - ".project.json".len()];
    let name = name.or_else(|| project.json.get("name")?.as_str()).unwrap_or(stem);
    if let Some(reason) = projects_stopped(mount) {
        engine.warn(format!("{path}: {reason}; not mounted"));
        mount.skipped += 1;
        return None;
    }
    in_project(engine, &project, &folder.path, mount, |mount| mount_project_node(engine, folder, path, tree, None, parent, name, mount, "", parent_index))
}

/// The project a `*.project.json` file holds; None, reported, for one Rojo refuses
#[doc(hidden)]
pub fn read_project_file(engine: &Engine, path: &str, mount: &mut MountCounts) -> Option<ValidatedProject> {
    let problem = match read_json(path).filter(|project| project.get("tree").is_some_and(serde_json::Value::is_object)) {
        Some(project) => match project_problem(&project, path) {
            Ok((emit, globs)) => return Some(ValidatedProject { json: project, emit, globs }),
            Err(problem) => problem,
        },
        None => "JSON with a \"tree\" object".to_string(),
    };
    engine.warn(format!("{path}: not a valid Rojo project ({problem}; Rojo refuses the build); not mounted"));
    mount.skipped += 1;
    None
}
