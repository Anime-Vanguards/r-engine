//! Rojo project files (`*.project.json`): the tree a project describes, as the mounts it comes to
//! ([`crate::project::Mount`]: `--mount Service/Name=<path>` and `--instance Service/Name=<ClassName>`). `r-engine run` and
//! `r-engine record` mount one with `--rojo <file>` ([`Tree`], [`crate::launch`]). The module is shared with
//! r-interface's native commands, and its rules are those of that tool's Node CLI (cli/rojo.mjs), with Rojo's own
//! for a `$path` to a project file:
//!
//! - A DataModel tree (`"$className": "DataModel"`): each node with a `$path` mounts that directory or file at its
//!   instance path (ReplicatedStorage/Packages, StarterPlayer/StarterPlayerScripts/...); `$className` nodes without
//!   a `$path` below a service become instances of that class.
//! - Any other tree (a plugin or model project) is mounted at `ReplicatedStorage/<project name>`, or where
//!   `--rojo-at Service/Name` says.
//! - A node whose `$path` names another `*.project.json` is that project's tree, as Rojo builds it: the tree's class,
//!   `$path` and children (paths relative to that file), then the node's own children; the node's `$className` wins
//!   only over a Folder. The tree's root too, so a root that is a `$path` to a DataModel project, with more services
//!   beside it, is a DataModel tree. Project files whose `$path`s form a cycle are refused.
//! - `{ "optional": path }` is skipped when missing; `$ignoreUnknownInstances` is ignored.
//! - A node's `$properties` and `$attributes` go with the mount of its instance ([`Tree::mounts`]; a service's or a place's own
//!   instance's alone when the node maps nothing), which gives them to the instance once it is mounted, as `rojo build` writes
//!   them ([`crate::project::mount_at`]); a `$path`ed project file's root's come first. A value no form reads refuses the
//!   project, as Rojo refuses it. [`mounts`]' text has no place for them.
//! - `globIgnorePaths` (this file's and a `$path`ed project file's) goes with the engine's mounts ([`Tree::mounts`]), which
//!   leave out what it names ([`crate::project::ignore_paths`]); [`mounts`]' text has no place for it.
//! - `emitLegacyScripts` (true when absent or null) goes with them too: each `$path` takes the setting of the project file
//!   whose tree names it, and a folder's own `default.project.json` or a project file beside other files takes its own
//!   ([`crate::project::mount_at`]); [`mounts`]' text has no place for it either.
//!
//! What a mounted file or folder becomes (scripts by suffix, `init` files, `.model.json`, `.rbxm` / `.rbxmx`, JSON
//! modules, a folder's own `default.project.json`) is the mount's business ([`crate::project::mount_at`]), the same for a
//! file a project maps as for one below a `--roots` folder.
use std::{
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};

use crate::project::{
    ignore_paths::{self, Glob, IgnoreRule},
    json_model::NodeValues,
};

/// The file name a folder's Rojo project has when it has several
pub const DEFAULT_PROJECT_FILE: &str = "default.project.json";

/// The folders Wally installs packages into (realms shared, server and dev)
const WALLY_FOLDERS: [&str; 3] = ["Packages", "ServerPackages", "DevPackages"];

/// The *.project.json files in `dir`, by name
pub fn project_files_in(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| is_project_file(&entry.file_name().to_string_lossy()) && entry.path().is_file())
        .map(|entry| entry.path())
        .collect();
    crate::sort::ord(&mut files);
    files
}

/// The Rojo project a folder names by itself: its default.project.json, else its only *.project.json. `Err` lists
/// the folder's project files when there are several and none is default.project.json.
pub fn project_file_in(dir: &Path) -> Result<Option<PathBuf>, Vec<PathBuf>> {
    let default = dir.join(DEFAULT_PROJECT_FILE);
    if default.is_file() {
        return Ok(Some(default));
    }
    let default = dir.join("default.project.jsonc");
    if default.is_file() {
        return Ok(Some(default));
    }
    let mut files = project_files_in(dir);
    match files.len() {
        0 => Ok(None),
        1 => Ok(files.pop()),
        _ => Err(files),
    }
}

/// What to say about a folder with several project files and no default.project.json
pub fn several_projects(files: &[PathBuf]) -> String {
    let names: Vec<String> = files.iter().filter_map(|file| file.file_name()).map(|name| name.to_string_lossy().into_owned()).collect();
    let dir = files.first().and_then(|file| file.parent()).map(Path::display);
    format!("{} has several Rojo projects ({}), so none was mounted: pass --rojo <file> to mount one", dir.map(|dir| dir.to_string()).unwrap_or_default(), names.join(", "))
}

/// `wally install` when `source` is a Wally package folder of a project beside a wally.toml
pub fn wally_advice(project_dir: &Path, source: &Path) -> Option<String> {
    let name = source.file_name()?.to_string_lossy();
    (WALLY_FOLDERS.contains(&name.as_ref()) && project_dir.join("wally.toml").is_file()).then(|| format!("run `wally install` in {}", project_dir.display()))
}

/// `a/b` as an instance path (`a.b`)
pub fn dotted(path: &str) -> String {
    path.replace('/', ".")
}

/// `path` relative to `dir` when it is inside it
fn shown(path: &Path, dir: &Path) -> String {
    path.strip_prefix(dir).ok().filter(|rest| !rest.as_os_str().is_empty()).unwrap_or(path).display().to_string()
}

/// What to say about a `$path` that does not exist (and, for a Wally folder, how to make it)
pub fn missing_path(file: &Path, at: &str, source: &Path) -> String {
    let dir = file.parent().unwrap_or(Path::new(""));
    let name = file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let advice = wally_advice(dir, source).map(|advice| format!(": {advice}")).unwrap_or_default();
    format!("{name} maps {} to {}, which doesn't exist{advice}", dotted(at), shown(source, dir))
}

/// A JSON value with its objects' keys in file order (a repeated key keeps its first place; [`Node::children`] lists a
/// node's children in Rojo's order); a `$properties` or `$attributes` value as it is, read where its node's instance is made
enum Node {
    Object(Vec<(String, Node)>),
    Json(serde_json::Value),
    Array(Vec<Node>),
    String(String),
    Bool(bool),
    Null,
    Other,
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Node, D::Error> {
        struct NodeVisitor;
        impl<'de> Visitor<'de> for NodeVisitor {
            type Value = Node;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("JSON")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Node, A::Error> {
                let mut entries: Vec<(String, Node)> = Vec::new();
                while let Some(key) = map.next_key::<String>()? {
                    let value = if key == "$properties" || key == "$attributes" { Node::Json(map.next_value()?) } else { map.next_value::<Node>()? };
                    // JSON.parse keeps a repeated key at its first place with the last value
                    match entries.iter_mut().find(|(name, _)| *name == key) {
                        Some(entry) => entry.1 = value,
                        None => entries.push((key, value)),
                    }
                }
                Ok(Node::Object(entries))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Node, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element()? {
                    items.push(item);
                }
                Ok(Node::Array(items))
            }
            fn visit_str<E>(self, value: &str) -> Result<Node, E> {
                Ok(Node::String(value.to_string()))
            }
            fn visit_string<E>(self, value: String) -> Result<Node, E> {
                Ok(Node::String(value))
            }
            fn visit_bool<E>(self, value: bool) -> Result<Node, E> {
                Ok(Node::Bool(value))
            }
            fn visit_i64<E>(self, _: i64) -> Result<Node, E> {
                Ok(Node::Other)
            }
            fn visit_u64<E>(self, _: u64) -> Result<Node, E> {
                Ok(Node::Other)
            }
            fn visit_f64<E>(self, _: f64) -> Result<Node, E> {
                Ok(Node::Other)
            }
            fn visit_unit<E>(self) -> Result<Node, E> {
                Ok(Node::Null)
            }
        }
        deserializer.deserialize_any(NodeVisitor)
    }
}

impl Node {
    fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Node::Object(entries) => entries.iter().find(|(name, _)| name == key).map(|(_, value)| value),
            _ => None,
        }
    }

    /// The JSON value of `key` (`$properties`, `$attributes`)
    fn json(&self, key: &str) -> Option<&serde_json::Value> {
        match self.get(key) {
            Some(Node::Json(value)) => Some(value),
            _ => None,
        }
    }

    fn string(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Node::String(value)) => Some(value),
            _ => None,
        }
    }

    /// A project file's `globIgnorePaths`, or why Rojo refuses the project
    fn ignored(&self) -> Result<Vec<Arc<Glob>>, String> {
        let mut rules = match self.get("globIgnorePaths") {
            Some(Node::Array(items)) => ignore_paths::globs(items.iter().map(|item| if let Node::String(text) = item { Some(text.as_str()) } else { None }).collect()),
            Some(_) => ignore_paths::globs(None),
            None => Ok(Vec::new()),
        }?;
        match self.get("syncRules") {
            Some(Node::Array(items)) => {
                for item in items {
                    rules.push(ignore_paths::sync_rule(|key| item.get(key).filter(|value| !matches!(value, Node::Null)).map(|value| if let Node::String(text) = value { Some(text.as_str()) } else { None }))?);
                }
            }
            Some(_) => return Err(ignore_paths::NO_RULES.into()),
            None => {}
        }
        Ok(rules)
    }

    /// A project file's `emitLegacyScripts` (true when it is absent or null), or why Rojo refuses the project
    fn emits_legacy_scripts(&self) -> Result<bool, String> {
        match self.get("emitLegacyScripts") {
            None | Some(Node::Null) => Ok(true),
            Some(Node::Bool(emit)) => Ok(*emit),
            Some(_) => Err("emitLegacyScripts is not a boolean".into()),
        }
    }

    /// The children a tree node names: its keys without `$`, with object values, in Rojo's order: a project node keeps its
    /// children by name (Rojo's ProjectNode `children` is a BTreeMap: byte by byte, `1n`, `ANode`, `_n`, `zNode`; `rojo build`
    /// 7.6.1 and 7.7.0), after what its `$path` makes
    fn children(&self) -> Vec<(&String, &Node)> {
        let entries: &[(String, Node)] = match self {
            Node::Object(entries) => entries,
            _ => &[],
        };
        let mut children: Vec<(&String, &Node)> = entries.iter().filter(|(name, value)| !name.starts_with('$') && matches!(value, Node::Object(_))).map(|(name, value)| (name, value)).collect();
        children.sort_by(|a, b| a.0.cmp(b.0));
        children
    }
}

/// One mount of a project: `--mount path=value` (a directory or file) or `--instance path=value` (a class name)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mount {
    pub instance: bool,
    /// The instance path below the DataModel, `/`-separated, starting with a service
    pub path: String,
    pub value: String,
}

impl Mount {
    /// The engine arguments of this mount
    pub fn arguments(&self) -> [String; 2] {
        [if self.instance { "--instance" } else { "--mount" }.into(), format!("{}={}", self.path, self.value)]
    }

    /// The mount as the engine applies it ([`crate::project::mount_at`]), its instance names as the project spells them
    pub fn engine_mount(&self) -> crate::project::Mount {
        use crate::project::MountTarget;
        let target = if self.instance { MountTarget::Class(self.value.clone()) } else { MountTarget::Path(self.value.clone()) };
        crate::project::Mount { segments: self.path.split('/').map(str::to_string).collect(), target, ignored: Vec::new(), emit_legacy_scripts: true, node: crate::project::RojoNode::default() }
    }
}

/// Whether `file` names a Rojo project (`*.project.json`)
pub fn is_project_file(file: &str) -> bool {
    let lower = file.to_ascii_lowercase();
    lower.ends_with(".project.json") || lower.ends_with(".project.jsonc")
}

/// `path` made absolute against the current directory with `.` and `..` removed, as Node's `path.resolve` does
pub fn resolve(base: &Path, path: &str) -> PathBuf {
    let joined = base.join(path);
    let joined = std::path::absolute(&joined).unwrap_or(joined);
    let mut out = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                // (never above the root, as path.resolve)
                if !matches!(out.components().next_back(), Some(Component::RootDir | Component::Prefix(_)) | None) {
                    out.pop();
                }
            }
            other => out.push(other),
        }
    }
    out
}

fn read_project(file: &Path) -> Result<Node, String> {
    // (a run prepared ahead checks the project files it read: record/prepare.rs)
    crate::files::note(file);
    let bytes = std::fs::read(file).map_err(|error| format!("{}: {error}", file.display()))?;
    // (read as `rojo build` reads a project file, lenient JSONC (project/data_files.rs))
    let text = crate::project::data_files::read_json_text(&bytes).map_err(|error| not_valid(file, &error))?;
    serde_json::from_str::<Node>(&text).map_err(|error| format!("{}: {error}", file.display()))
}

fn not_valid(file: &Path, reason: &str) -> String {
    format!("{}: not a valid Rojo project ({reason})", file.display())
}

/// A top-level name of a DataModel tree that can be a service (the engine checks the rest)
fn is_service(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}

/// The mounts of a project file, in the order Rojo builds its tree ([`Node::children`]). `at` is `--rojo-at Service/Name` (for a tree
/// that is not a DataModel). A non-optional `$path` that is missing is skipped and reported in `warnings`
/// ([`missing_path`]; the caller adds its name in front).
pub fn mounts(project_file: &Path, at: Option<&str>, warnings: &mut Vec<String>) -> Result<Vec<Mount>, String> {
    mounts_with(project_file, at, warnings, &mut |path| Ok(path))
}

/// [`mounts`], each `$path` first handed to `source`, which can stand another file or folder in for it
/// (r-interface's `--git-ref`: the path as it is at a commit, extracted there)
pub fn mounts_with(
    project_file: &Path,
    at: Option<&str>,
    warnings: &mut Vec<String>,
    source: &mut dyn FnMut(PathBuf) -> Result<PathBuf, String>,
) -> Result<Vec<Mount>, String> {
    let walk = walk(project_file, at, source)?;
    warnings.extend(walk.missing_lines());
    Ok(walk.mounts.into_iter().filter(|placed| !placed.values_only).map(|placed| placed.mount).collect())
}

/// Every `$path` of a project file, also the ones that do not exist: (instance path `a/b`, file or folder, exists)
pub fn mappings(project_file: &Path) -> Result<Vec<(String, PathBuf, bool)>, String> {
    let mut unchanged = |path| Ok(path);
    let walk = walk(project_file, None, &mut unchanged)?;
    let present = walk.mounts.into_iter().map(|placed| placed.mount).filter(|mount| !mount.instance).map(|mount| (mount.path, PathBuf::from(mount.value), true));
    Ok(present.chain(walk.missing.into_iter().map(|mount| (mount.path, PathBuf::from(mount.value), false))).collect())
}

/// The instance paths a project's files and folders mount at, as a note lists them
pub fn mounted_list(mounts: &[Mount]) -> String {
    let places: Vec<String> = mounts.iter().filter(|mount| !mount.instance).map(|mount| dotted(&mount.path)).collect();
    if places.is_empty() { "nothing".to_string() } else { places.join(", ") }
}

fn walk<'a>(project_file: &Path, at: Option<&str>, source: &'a mut dyn FnMut(PathBuf) -> Result<PathBuf, String>) -> Result<Walk<'a>, String> {
    let file = resolve(Path::new(""), &project_file.to_string_lossy());
    let project = read_project(&file)?;
    let Some(tree @ Node::Object(_)) = project.get("tree") else {
        return Err(format!("{}: not a Rojo project (no \"tree\")", file.display()));
    };
    let emit_legacy_scripts = project.emits_legacy_scripts().map_err(|reason| not_valid(&file, &reason))?;
    let mut walk = Walk { file: file.clone(), mounts: Vec::new(), missing: Vec::new(), ignored: Vec::new(), emit_legacy_scripts, source };
    let base = file.parent().map(Path::to_path_buf).unwrap_or_default();
    walk.ignore(&project, &file, &base)?;
    let mut files = vec![(file.clone(), identity(&file))];
    // (the root's class is the one its project files give: a tree that is a `$path` to a DataModel project, with more
    // services beside it, is a DataModel tree)
    let tree = walk.build(tree, "tree", (&base, &base), &mut files)?;
    if tree.class.as_deref() == Some("DataModel") {
        for (name, child) in tree.children {
            if !is_service(&name) {
                return Err(format!("{}: {name} at the top of a DataModel tree is not a service", file.display()));
            }
            walk.place(child, &mut vec![name], false);
        }
    } else {
        let mut place: Vec<String> = match at {
            Some(at) => at.split(['/', '\\']).filter(|part| !part.is_empty()).map(str::to_string).collect(),
            None => vec!["ReplicatedStorage".into(), project.string("name").filter(|name| !name.is_empty()).unwrap_or("Project").to_string()],
        };
        if place.len() < 2 {
            return Err(format!("--rojo-at {}: needs Service/Name", at.unwrap_or_default()));
        }
        walk.place(tree, &mut place, false);
    }
    Ok(walk)
}

/// How many project files deep a `$path` chain can go, as r-interface's cli/rojo.mjs stops
const MAX_PROJECT_NESTING: usize = 32;

/// `file` as the cycle check compares it: its real path, when it has one
fn identity(file: &Path) -> PathBuf {
    std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf())
}

/// Whether instance path `segments` names a service or a place's own instance Rojo names by its parent's class
/// (StarterPlayerScripts, StarterCharacterScripts, Terrain): instances a node needs no `$className` for
fn is_place_instance(segments: &[String]) -> bool {
    match segments {
        [service] => is_service(service),
        [service, name] => crate::project::place_class(service, name).is_some(),
        _ => false,
    }
}

/// A tree node as Rojo builds it, before it is placed: what its `$path` names, its class and its children
#[derive(Default)]
struct Built {
    class: Option<String>,
    /// The project file of the node, as messages name it
    file: String,
    source: Source,
    children: Vec<(String, Built)>,
    /// The `$properties` and `$attributes` its instance takes, in order
    values: Vec<Arc<NodeValues>>,
    /// Its `$id` (else a `$path`ed project file's root's), which Rojo's Ref attributes name
    id: Option<String>,
}

/// What a node's `$path` (one that isn't a project file) names
#[derive(Default)]
enum Source {
    /// No `$path`: the node is an instance of its class
    #[default]
    None,
    /// A file or folder that exists, mounted at the node, with the globs that leave out what is in it and the `emitLegacyScripts`
    /// of the project file whose tree names it
    Found(PathBuf, Vec<IgnoreRule>, bool),
    /// A plain `$path` that doesn't exist, reported
    Missing(PathBuf),
    /// An optional `$path` that doesn't exist, left out quietly
    Skipped,
}

/// A mount a walk placed, with what goes with it to the engine's mount ([`Tree::read_with`])
struct Placed {
    mount: Mount,
    ignored: Vec<IgnoreRule>,
    emit_legacy_scripts: bool,
    node: crate::project::RojoNode,
    /// A mount only of values, given to a service or a place's own instance that the node maps nothing to: no mount of
    /// [`mounts`]
    values_only: bool,
}

struct Walk<'a> {
    file: PathBuf,
    mounts: Vec<Placed>,
    /// The non-optional `$path`s that do not exist
    missing: Vec<Mount>,
    /// The `globIgnorePaths` of the project files the node being built sits in, each with its project file's folder
    ignored: Vec<(Arc<Glob>, PathBuf)>,
    /// The `emitLegacyScripts` of the project file whose tree holds the node being built
    emit_legacy_scripts: bool,
    /// What each `$path` stands for ([`mounts_with`])
    source: &'a mut dyn FnMut(PathBuf) -> Result<PathBuf, String>,
}

impl Walk<'_> {
    /// What to say about the `$path`s that do not exist ([`missing_path`])
    fn missing_lines(&self) -> Vec<String> {
        self.missing.iter().map(|mount| missing_path(&self.file, &mount.path, Path::new(&mount.value))).collect()
    }

    /// Adds the `globIgnorePaths` of `project`, read from `file`, whose folder is `folder` as the `$path`s to it spell it
    fn ignore(&mut self, project: &Node, file: &Path, folder: &Path) -> Result<(), String> {
        let globs = project.ignored().map_err(|reason| not_valid(file, &reason))?;
        self.ignored.extend(globs.into_iter().map(|glob| (glob, folder.to_path_buf())));
        Ok(())
    }

    /// Node `name` (its `$path`s relative to `base`, which the project files' `$path`s spell `spelled`) as Rojo builds it
    /// (snapshot_project_node in Rojo's src/snapshot_middleware/project.rs, 7.x): a `$path` to another project file makes the
    /// node that project's tree, its class, `$path` and children (paths relative to that file), and the node's own children
    /// follow those. `files` are the project files the node sits in, the outermost first.
    fn build(&mut self, node: &Node, name: &str, (base, spelled): (&Path, &Path), files: &mut Vec<(PathBuf, PathBuf)>) -> Result<Built, String> {
        let file = files.last().map_or(self.file.as_path(), |(file, _)| file.as_path()).display().to_string();
        let mut built = Built { class: node.string("$className").map(str::to_string), file, id: node.string("$id").map(str::to_string), ..Built::default() };
        let (path_value, optional) = match node.get("$path") {
            Some(Node::String(path)) => (Some(path.as_str()), false),
            Some(optional @ Node::Object(_)) => (optional.string("optional"), true),
            _ => (None, false),
        };
        if let Some(path_value) = path_value {
            let source = (self.source)(resolve(base, path_value))?;
            // (found or missing, as a run prepared ahead checks it again)
            crate::files::note(&source);
            if !source.exists() {
                built.source = if optional { Source::Skipped } else { Source::Missing(source) };
            } else if source.to_string_lossy().ends_with(".project.json") || source.to_string_lossy().ends_with(".project.jsonc") {
                let project = self.build_project(&source, &spelled.join(path_value), files)?;
                built.class = self.combined_class(name, built.class, project.class, &source, files)?;
                built.source = project.source;
                built.children = project.children;
                built.values = project.values;
                built.id = built.id.or(project.id);
            } else {
                let spelled = spelled.join(path_value);
                let ignored = self.ignored.iter().filter_map(|(glob, folder)| {
                    let target = if glob.sync.is_some() && source.is_file() { spelled.parent()? } else { &spelled };
                    IgnoreRule::spelled(glob.clone(), folder, target)
                }).collect();
                built.source = Source::Found(source, ignored, self.emit_legacy_scripts);
            }
        }
        let values = NodeValues::new(node.json("$properties"), node.json("$attributes"), name, &built.file).map_err(|reason| not_valid(Path::new(&built.file), &reason))?;
        built.values.extend(values.map(Arc::new));
        for (child_name, child) in node.children() {
            let child = self.build(child, child_name, (base, spelled), files)?;
            built.children.push((child_name.clone(), child));
        }
        Ok(built)
    }

    /// The tree of project file `file`, which a `$path` names, as [`Walk::build`] builds it; nothing for a file without a
    /// tree. A file that is already one of `files` is refused: a project can't include itself. `spelled`: the file as the
    /// `$path`s to it spell it.
    fn build_project(&mut self, file: &Path, spelled: &Path, files: &mut Vec<(PathBuf, PathBuf)>) -> Result<Built, String> {
        let real = identity(file);
        if let Some(first) = files.iter().position(|(_, seen)| *seen == real) {
            let dir = self.file.parent().unwrap_or(Path::new(""));
            let cycle: Vec<String> = files[first..].iter().map(|(seen, _)| seen.as_path()).chain([file]).map(|seen| shown(seen, dir)).collect();
            return Err(format!("{}: the project files' $paths form a cycle ({}): a project can't include itself", self.file.display(), cycle.join(" -> ")));
        }
        if files.len() > MAX_PROJECT_NESTING {
            return Err(format!("{}: project nesting too deep", self.file.display()));
        }
        let project = read_project(file)?;
        let Some(tree @ Node::Object(_)) = project.get("tree") else {
            return Ok(Built::default());
        };
        let base = file.parent().map(Path::to_path_buf).unwrap_or_default();
        let spelled = spelled.parent().unwrap_or(&base);
        let outer = self.ignored.clone();
        self.ignored.retain(|(glob, _)| glob.sync.is_none());
        self.ignore(&project, file, spelled)?;
        // (the file's own setting for its tree, whatever the one naming it says: `rojo build` 7.6.1 and 7.7.0)
        let emit = project.emits_legacy_scripts().map_err(|reason| not_valid(file, &reason))?;
        let outer_emit = std::mem::replace(&mut self.emit_legacy_scripts, emit);
        files.push((file.to_path_buf(), real));
        let built = self.build(tree, "tree", (&base, spelled), files);
        files.pop();
        self.ignored = outer;
        self.emit_legacy_scripts = outer_emit;
        built
    }

    /// The class of node `name`, whose `$path` names project file `project`, by Rojo's rule (snapshot_project_node): the
    /// project's root class (`from_path`), or the node's own `$className` when the root's is a Folder or names none. Both
    /// with another root class is refused, as Rojo refuses it.
    fn combined_class(&self, name: &str, own: Option<String>, from_path: Option<String>, project: &Path, files: &[(PathBuf, PathBuf)]) -> Result<Option<String>, String> {
        match (own, from_path) {
            (Some(own), Some(from_path)) if from_path != "Folder" => {
                let file = files.last().map_or(self.file.as_path(), |(file, _)| file.as_path());
                let dir = file.parent().unwrap_or(Path::new(""));
                Err(format!("{}: {name} has \"$className\": \"{own}\" and a $path to {}, whose tree is a {from_path}: Rojo takes both only when the $path is a Folder", file.display(), shown(project, dir)))
            }
            (Some(own), _) => Ok(Some(own)),
            (None, from_path) => Ok(from_path),
        }
    }

    /// The mounts of built node `node` at instance path `segments`, then its children's below it. `beside_path`: the node's
    /// parent has a `$path`, whose instances of the node's name are others ([`crate::project::RojoNode::beside_path`])
    fn place(&mut self, node: Built, segments: &mut Vec<String>, beside_path: bool) {
        let rojo = |values, class| crate::project::RojoNode { values, class, id: node.id.clone(), in_tree: true, beside_path, has_child_nodes: !node.children.is_empty() };
        let mut path_made = false;
        match node.source {
            // (Rojo reads no Roblox archive: a $path to a .rbx file makes nothing, though `--mount` reads one)
            Source::Found(source, ..) if source.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("rbx")) && !source.is_dir() => {}
            Source::Found(source, ignored, emit_legacy_scripts) => {
                let mount = Mount { instance: false, path: segments.join("/"), value: source.to_string_lossy().into_owned() };
                let class = node.class.map(|class_name| crate::project::NodeClass { class_name, file: node.file });
                self.mounts.push(Placed { mount, ignored, emit_legacy_scripts, node: rojo(node.values, class), values_only: false });
                path_made = true;
            }
            Source::Missing(source) => self.missing.push(Mount { instance: false, path: segments.join("/"), value: source.to_string_lossy().into_owned() }),
            // (a node whose optional `$path` is missing is one without a `$path` when Rojo can give it a class: its `$className`,
            // a service's or a place's own instance's (`rojo build` 7.6.1); else it is left out with its children)
            Source::Skipped if node.class.is_none() && !is_place_instance(segments) => return,
            Source::Skipped | Source::None => {
                let path = segments.join("/");
                match (node.class, segments.as_slice()) {
                    (Some(class), [_, _, ..]) => self.mounts.push(Placed { mount: Mount { instance: true, path, value: class }, ignored: Vec::new(), emit_legacy_scripts: true, node: rojo(node.values, None), values_only: false }),
                    // (the values of a service, or of a place's own instance Rojo names by its parent's class, StarterPlayerScripts and the
                    // like: an instance there already, which the mount finds)
                    _ if !node.values.is_empty() || node.id.is_some() => {
                        let class = match segments.as_slice() {
                            [service] => Some(service.clone()),
                            [service, name] => crate::project::place_class(service, name).map(str::to_string),
                            _ => None,
                        };
                        if let Some(class) = class {
                            self.mounts.push(Placed { mount: Mount { instance: true, path, value: class }, ignored: Vec::new(), emit_legacy_scripts: true, node: rojo(node.values, None), values_only: true });
                        }
                    }
                    _ => {}
                }
            }
        }
        for (name, child) in node.children {
            segments.push(name);
            self.place(child, segments, path_made);
            segments.pop();
        }
    }
}

/// A Rojo project file read for a run (`--rojo <file>`, [`crate::launch::prepare`]): the mounts its tree comes to, in
/// Rojo's order, as the engine applies them, and what to say about the `$path`s it maps that don't exist. The mount
/// ([`crate::mount::begin_project`]) applies them where `--roots` folders mount.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    /// The project file, absolute
    pub file: PathBuf,
    pub mounts: Vec<crate::project::Mount>,
    /// One line per non-optional `$path` that doesn't exist ([`missing_path`]); an optional one is left out quietly
    pub missing: Vec<String>,
}

impl Tree {
    /// The tree of project file `file` (relative to the current directory); `at` places a tree that is not a DataModel
    /// (`--rojo-at Service/Name`; else ReplicatedStorage/<project name>)
    pub fn read(file: &Path, at: Option<&str>) -> Result<Tree, String> {
        Tree::read_with(file, at, &mut |path| Ok(path))
    }

    /// [`Tree::read`], each `$path` first handed to `source`, which can stand another file or folder in for it ([`mounts_with`]).
    /// Its mounts carry the project files' `globIgnorePaths` and `emitLegacyScripts` and the nodes' `$properties` and
    /// `$attributes`, which [`mounts_with`]' do not.
    pub fn read_with(file: &Path, at: Option<&str>, source: &mut dyn FnMut(PathBuf) -> Result<PathBuf, String>) -> Result<Tree, String> {
        let file = resolve(Path::new(""), &file.to_string_lossy());
        if !file.is_file() {
            crate::files::note(&file);
            return Err(format!("Rojo project {}: no such file", file.display()));
        }
        let walk = walk(&file, at, source)?;
        let missing = walk.missing_lines();
        let mounts = walk
            .mounts
            .into_iter()
            .map(|placed| crate::project::Mount { ignored: placed.ignored, emit_legacy_scripts: placed.emit_legacy_scripts, node: placed.node, ..placed.mount.engine_mount() })
            .collect();
        Ok(Tree { mounts, file, missing })
    }

    /// The project file's folder: the folder content paths are read from unless `--project` names one, and the place's
    /// root wherever r-engine looks a place up by its root folder ([`crate::mount::ProjectSpec::place_roots`])
    pub fn folder(&self) -> String {
        self.file.parent().unwrap_or(Path::new("")).to_string_lossy().into_owned()
    }
}
