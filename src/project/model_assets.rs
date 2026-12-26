//! Asset manifest bundle mounts (r-interface.json `modelAssets`, `r-engine record --assets`): a project's manifest
//! ([`MANIFEST`]) names its bundles (`["Models/Props"] = { AssetId = 1, Version = 2 }`), each an
//! uploaded model asset a game installs at that path. Only the manifest's
//! folders are mounted at startup, with a placeholder where each bundle goes; a bundle imports when
//! a script finds, tests or touches its placeholder or looks inside it, before script code measures
//! or clones it. Imported as a game's asset installer installs it (an uploaded bundle in place, a
//! loose one's members beside it):
//! the placeholder becomes the bundle's one instance in place (its class, properties, attributes,
//! tags and children; its name stays the path's last segment, and a script holding it holds the
//! instance), and a `_Loose` bundle's members go into its parent folder. The bundles come from a
//! [`BundleSource`]: an asset worker process ([`AssetWorker`]) unless the host sets another
//! ([`Engine::set_bundle_source`]); a source whose files hold only the children of a bundle's
//! instance ([`BundleShape::Members`]) mounts each bundle's children in a folder, as before. A
//! manifest line `["<key>"] = { AliasOf = "<path>" }` is a copy of the Model at that path, made when
//! a script asks for the alias's path by name ([`requested`]).
//!
//! The bundles a run imported are remembered ([`remember`]; `recent-<mount>.txt` beside the bundle
//! files): the next mount of the same bundles decodes those of them its source already holds on
//! other threads ([`Decoding`]) while the project mounts and scripts start, and imports take them
//! from there. A thread that runs many engines keeps bundles converted between them
//! ([`keep_bundles`]).
use super::*;
use serde_json::json;
use std::{
    collections::VecDeque, ffi::OsString, io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, Command, Stdio}, sync::{Arc, Condvar, Mutex, mpsc::RecvTimeoutError}, time::Duration,
};
use crate::sort::channel::{Receiver, channel};


/// Where manifest bundles come from.
pub trait BundleSource {
    /// The manifest's bundle keys (`Visuals/...`, `Models/...`) of the project folder `project`.
    fn catalog(&mut self, project: &Path) -> Result<Vec<String>, String>;
    /// A model file holding bundle `key`, as [`BundleSource::shape`] says.
    fn bundle(&mut self, project: &Path, key: &str) -> Result<PathBuf, String>;
    /// Bundle `key`'s model file when the source holds it already (no download, no worker): what
    /// [`BundleSource::bundle`] would return. None when it would have to fetch it (the default).
    fn cached(&mut self, _av: &Path, _key: &str) -> Option<PathBuf> {
        None
    }
    /// What the source's bundle files hold: [`BundleShape::Members`] unless it says otherwise.
    fn shape(&self) -> BundleShape {
        BundleShape::Members
    }
    /// Where bundle `key`'s file is when the source holds it, whether it does now or not (a run that found it missing notes
    /// it: a prepared run is stale once it is there). None when the source cannot say (the default).
    fn expected(&mut self, _project: &Path, _key: &str) -> Option<PathBuf> {
        None
    }
    /// [`BundleSource::bundle`] of each of `keys`, in order: one after another unless the source fetches several at once.
    fn fetch_many(&mut self, project: &Path, keys: &[String]) -> Vec<Result<PathBuf, String>> {
        keys.iter().map(|key| self.bundle(project, key)).collect()
    }
    /// Another source of the same bundles, for a thread that has them ready before a script looks ([`prepare_ahead`]). None
    /// when the source cannot be used beside itself (the default).
    fn beside(&self) -> Option<Box<dyn BundleSource + Send>> {
        None
    }
}

/// How many asset workers fetch bundles at once for a CollectionService lookup's tags ([`BundleSource::fetch_many`])
const FETCHERS: usize = 4;

/// What a [`BundleSource`]'s bundle files hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BundleShape {
    /// The children of the bundle's one instance (an asset worker's `bundle` command, which
    /// r-interface's asset helper asks for): the instance's class and values are not in the
    /// file, so its path holds a Folder of them
    #[default]
    Members,
    /// The bundle as uploaded (the asset's own file): the instance the game installs at its path
    /// (`InsertService:LoadAssetVersion` wraps it; the installer takes the wrapper's one child)
    Uploaded,
}

/// The last segment of a loose bundle's key: its members go into the folder above
#[doc(hidden)]
pub const LOOSE: &str = "_Loose";

/// Where a project folder keeps its asset manifest: a Luau module returning a table with one bundle a
/// line, `["<key>"] = { AssetId = <id>, Version = <version>, ... },`
pub const MANIFEST: &str = "asset-manifest.luau";

/// The warning of a bundle mount whose roots have no manifest
pub const NO_MANIFEST: &str = "modelAssets: no project folder above the roots holds the asset manifest";

#[doc(hidden)]
pub fn is_loose(key: &str) -> bool {
    key.rsplit('/').next() == Some(LOOSE)
}

/// The tags the instances of each bundle carry (CollectionService: [`import_tagged`]), learned once and kept in the state dir
/// (`model-bundles/tags.json`): by the asset version the bundle's manifest line pins (`v:asset-<id>-v<version>`: a version's
/// file never changes, so its tags hold for good and no source is asked for that bundle again, whatever kind it is), else by
/// its file (`f:<path>|<length>|<time>`, for a key no manifest line names)
#[derive(Default)]
#[doc(hidden)]
pub struct TagIndex {
    #[doc(hidden)]
    pub file: Option<PathBuf>,
    #[doc(hidden)]
    pub entries: FxHashMap<String, Vec<String>>,
    /// By key, in this engine: the tags known (a key whose bundle could not be read is not here: it is asked again)
    #[doc(hidden)]
    pub keys: FxHashMap<String, Vec<String>>,
    /// The keys a warning named already in this engine
    #[doc(hidden)]
    pub warned: FxHashSet<String>,
    /// The keys whose bundles could not be read, with when: asked again once [`tag_retry()`] has passed (a game's start asks
    /// GetTagged tens of times; an offline run that cannot fetch a bundle at the first would ask its worker each time)
    #[doc(hidden)]
    pub failed: FxHashMap<String, std::time::Instant>,
    /// Entries learned in this engine: the state dir's index is written again
    #[doc(hidden)]
    pub learned: bool,
    /// By key, the asset version its manifest line pins (an entry's identity), read once
    #[doc(hidden)]
    pub versions: Option<FxHashMap<String, String>>,
}

impl TagIndex {
    #[doc(hidden)]
    pub fn load(file: PathBuf) -> TagIndex {
        // (a cache of what the bundle files hold, which runs note themselves: the index is not noted; one that does not read
        // as an index is none)
        let entries = read_tag_entries(&file);
        TagIndex { file: Some(file), entries, ..Default::default() }
    }

    /// Writes what it learned into the state dir's index, with what another run wrote there since. A version's entry stays for
    /// good, whichever manifest named it (the state dir is shared by the projects and branches run from it, and a version's tags
    /// never change; the version entries of the game's ~1,100 bundles are ~100 KB, so tens of releases of each stay a few MB); a file's entry
    /// stays only while that file is there as it was (an older stamp of a path that is still there goes too)
    #[doc(hidden)]
    pub fn save(&self) {
        let Some(file) = self.file.as_ref().filter(|_| self.learned) else { return };
        let mut entries = read_tag_entries(file);
        entries.extend(self.entries.iter().map(|(entry, tags)| (entry.clone(), tags.clone())));
        entries.retain(|entry, _| entry.strip_prefix("f:").is_none_or(file_entry_current));
        let mut sorted: Vec<(&String, &Vec<String>)> = entries.iter().collect();
        crate::sort::by_key(&mut sorted, |(entry, _)| (*entry).clone());
        let map: serde_json::Map<String, serde_json::Value> = sorted.into_iter().map(|(entry, tags)| (entry.clone(), json!(tags))).collect();
        if let Some(directory) = file.parent() {
            let _ = std::fs::create_dir_all(directory);
        }
        if let Ok(bytes) = serde_json::to_vec(&map) {
            let _ = crate::files::write_atomic(file, &bytes);
        }
    }
}

/// How long a bundle whose tags could not be read waits before a lookup asks for it again ([`TagIndex::failed`]): a failure may
/// pass (a download that failed, a bundle another run fetches meanwhile), so it is not kept for the engine's life, but a game's
/// start asks GetTagged tens of times, and asking at each made the game's loopback boot 12.2 s against 8.2 (offline, its
/// worker asked for 272 missing bundles at each lookup)
#[doc(hidden)]
pub fn tag_retry() -> Duration {
    if crate::testing::on() { Duration::from_millis(300) } else { Duration::from_secs(10) }
}

/// The entries of the tag index in `file` (none when it is missing or does not read as one)
#[doc(hidden)]
pub fn read_tag_entries(file: &Path) -> FxHashMap<String, Vec<String>> {
    std::fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// Whether a file entry (`<path>|<length>|<time>`) is of the file as it is now
fn file_entry_current(entry: &str) -> bool {
    let mut parts = entry.rsplitn(3, '|');
    let (Some(time), Some(length), Some(path)) = (parts.next(), parts.next(), parts.next()) else { return false };
    file_stamp(Path::new(path)).is_some_and(|stamp| stamp.len.to_string() == length && stamp.modified.to_string() == time)
}

/// A bundle file's entry in the tag index, as it is now
#[doc(hidden)]
pub fn file_entry(path: &Path) -> Option<String> {
    file_stamp(path).map(|stamp| format!("f:{}|{}|{}", path.display(), stamp.len, stamp.modified))
}

/// How a bundle's plan goes in at the instance it waits at.
#[doc(hidden)]
pub enum Installing {
    /// Its roots as children of the instance (a [`BundleShape::Members`] file)
    Roots,
    /// Its one root is the instance, the placeholder at its path (an uploaded bundle)
    As,
    /// The children of its one root as children of the instance (a loose bundle)
    Members,
}

/// How many runs a mount's list keeps the imports of ([`merged`])
#[doc(hidden)]
pub const RECENT_RUNS: usize = 3;

/// [`RECENT_RUNS`], or 1 with `R_ENGINE_RECENT_MERGE=0`: each run's imports replace the list, as before
#[doc(hidden)]
pub fn recent_runs() -> usize {
    if crate::env_track::var(crate::env_track::Key::R_ENGINE_RECENT_MERGE).as_deref() == Some("0") { 1 } else { RECENT_RUNS }
}

/// The mount's list after a run that imported `keys`, or None when it stays as it is (the run imported nothing, or what
/// the last run did): this run's keys, then those of the `keep` - 1 runs before it ([`recent_runs`]) that this one did not
/// import, each run's after a blank line, newest first. A short run (an app's first start after an update, a visit closed
/// in the menu) adds to what the visits before it used instead of replacing it. Readers skip the blank lines
/// ([`recent_lists`]), so every key is decoded ahead, this run's first.
#[doc(hidden)]
pub fn merged(keys: &[&str], previous: &str, keep: usize) -> Option<String> {
    let mut runs: Vec<Vec<&str>> = vec![Vec::new()];
    for line in previous.lines().map(str::trim_end) {
        match (line.is_empty(), runs.last_mut()) {
            (true, Some(last)) if !last.is_empty() => runs.push(Vec::new()),
            (false, Some(last)) => last.push(line),
            _ => {}
        }
    }
    if keys.is_empty() || runs[0] == keys {
        return None;
    }
    let mut seen: FxHashSet<&str> = keys.iter().copied().collect();
    let mut text = keys.join("\n");
    for run in runs.iter().take(keep.saturating_sub(1)) {
        let older: Vec<&str> = run.iter().copied().filter(|key| seen.insert(key)).collect();
        if !older.is_empty() {
            text.push_str("\n\n");
            text.push_str(&older.join("\n"));
        }
    }
    Some(text)
}

/// How many threads make bundles ready beside a live host's frames ([`prepare_ahead`])
#[doc(hidden)]
pub const PREPARERS: usize = 2;

/// Bundles made ready on other threads: each downloaded where its file is missing and its plan written beside it, so the import
/// a script's look causes reads both from disk. Nothing is kept in memory.
#[doc(hidden)]
pub struct Preparing {
    #[doc(hidden)]
    pub state: Mutex<PreparingState>,
    #[doc(hidden)]
    pub done: Condvar,
}

#[derive(Default)]
#[doc(hidden)]
pub struct PreparingState {
    #[doc(hidden)]
    pub queue: VecDeque<String>,
    #[doc(hidden)]
    pub running: FxHashSet<String>,
}

impl Preparing {
    /// Whether a thread is making `key` ready: its file may be half written
    fn running(&self, key: &str) -> bool {
        self.state.lock().is_ok_and(|state| state.running.contains(key))
    }

    /// The engine needs `key` now: waited for while a thread makes it ready, taken out of the queue when none has yet
    fn claim(&self, key: &str) {
        let Ok(mut state) = self.state.lock() else { return };
        state.queue.retain(|queued| queued != key);
        while state.running.contains(key) {
            let Ok(next) = self.done.wait(state) else { return };
            state = next;
        }
    }
}

/// The engine's own source while [`Preparing`] has its bundles made ready: no file is read or downloaded on both sides at once
#[doc(hidden)]
pub struct Claiming {
    #[doc(hidden)]
    pub source: Box<dyn BundleSource>,
    #[doc(hidden)]
    pub preparing: Arc<Preparing>,
}

impl BundleSource for Claiming {
    fn catalog(&mut self, project: &Path) -> Result<Vec<String>, String> {
        self.source.catalog(project)
    }

    fn bundle(&mut self, project: &Path, key: &str) -> Result<PathBuf, String> {
        self.preparing.claim(key);
        self.source.bundle(project, key)
    }

    fn cached(&mut self, project: &Path, key: &str) -> Option<PathBuf> {
        if self.preparing.running(key) { None } else { self.source.cached(project, key) }
    }

    fn shape(&self) -> BundleShape {
        self.source.shape()
    }

    fn expected(&mut self, project: &Path, key: &str) -> Option<PathBuf> {
        self.source.expected(project, key)
    }

    fn fetch_many(&mut self, project: &Path, keys: &[String]) -> Vec<Result<PathBuf, String>> {
        for key in keys {
            self.preparing.claim(key);
        }
        self.source.fetch_many(project, keys)
    }

    fn beside(&self) -> Option<Box<dyn BundleSource + Send>> {
        self.source.beside()
    }
}

/// The mount's list of the bundles its last run imported and the scene's (each with where it is kept;
/// the scene's is None when it has not run).
#[allow(clippy::type_complexity)]
#[doc(hidden)]
pub fn recent_lists(repo: &Path, project: &Path, mount: &str, prefixes: &[String], scene: Option<&str>) -> (Option<(PathBuf, Vec<String>)>, Option<(PathBuf, Option<Vec<String>>)>) {
    let read = |path: &Path| std::fs::read_to_string(path).ok().map(|text| text.lines().filter(|line| !line.is_empty()).map(str::to_string).collect::<Vec<String>>());
    let recent = recent_file(repo, project, mount, prefixes, None).map(|path| {
        let keys = read(&path).unwrap_or_default();
        (path, keys)
    });
    let scene = scene.and_then(|scene| recent_file(repo, project, mount, prefixes, Some(scene))).map(|path| {
        let keys = read(&path);
        (path, keys)
    });
    (recent, scene)
}

/// The bundles to decode ahead: the scene's last run's imports, or, on its first run, the mount's last run's.
#[doc(hidden)]
pub fn ahead<'a>(recent: &'a Option<(PathBuf, Vec<String>)>, scene: &'a Option<(PathBuf, Option<Vec<String>>)>) -> Option<&'a Vec<String>> {
    match scene {
        Some((_, Some(keys))) => Some(keys),
        _ => recent.as_ref().map(|(_, keys)| keys),
    }
}

/// `<state dir>/model-bundles/recent-<digest of the project folder, mount and prefixes>.txt`, or with a scene
/// ([`ModelAssetsOverride::scene`]) `recent-<digest of those and the scene>.txt`
#[doc(hidden)]
pub fn recent_file(repo: &Path, project: &Path, mount: &str, prefixes: &[String], scene: Option<&str>) -> Option<PathBuf> {
    use sha2::{Digest, Sha256};
    let directory = crate::state_dir(repo).join("model-bundles");
    std::fs::create_dir_all(&directory).ok()?;
    let name = match scene {
        Some(scene) => serde_json::to_string(&json!([project, mount, prefixes, scene])).ok()?,
        None => serde_json::to_string(&json!([project, mount, prefixes])).ok()?,
    };
    let digest: String = Sha256::digest(name.as_bytes()).iter().take(8).map(|byte| format!("{byte:02x}")).collect();
    Some(directory.join(format!("recent-{digest}.txt")))
}

#[doc(hidden)]
pub type Stamp = crate::files::Stamp;

#[doc(hidden)]
pub fn file_stamp(path: &Path) -> Option<Stamp> {
    crate::files::stamp(path)
}

/// Where bundle file `path`'s plan converted for `key` ([`converted_key`]) is kept: `<file>.<digest of the key>.plan`, a file
/// of its own for each conversion and each state of the bundle file, so that builds that convert differently (an app and a
/// tool's newer build on the same folder) neither replace each other's plans nor convert a bundle again for each other.
#[doc(hidden)]
pub fn converted_path(path: &Path, key: &[u8]) -> PathBuf {
    let digest: String = crate::lua::modules::store::sha256(key)[..8].iter().map(|byte| format!("{byte:02x}")).collect();
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{digest}.plan"));
    PathBuf::from(name)
}

/// Where a bundle file's plan was kept when it had one for every conversion
#[doc(hidden)]
pub fn shared_converted_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".plan");
    PathBuf::from(name)
}

/// The plans kept of one bundle file, the last used of them: one for each conversion still in use
const PLANS_PER_BUNDLE: usize = 4;
/// How long a plan no run reads is kept
const PLAN_UNUSED: Duration = Duration::from_secs(14 * 24 * 60 * 60);
/// A plan's file time is when it was last used, to within this
const PLAN_USED_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// Notes in plan file `cache`'s time that a run used it ([`sweep_plans`]).
#[doc(hidden)]
pub fn used(cache: &Path) {
    let now = std::time::SystemTime::now();
    let noted = std::fs::metadata(cache).and_then(|metadata| metadata.modified());
    if noted.is_ok_and(|noted| now.duration_since(noted).is_ok_and(|since| since > PLAN_USED_EVERY)) {
        let mut options = std::fs::OpenOptions::new();
        // (its times alone: a mapped plan's file lets nobody write in it)
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::access_mode(&mut options, 0x0100);
        #[cfg(not(windows))]
        options.write(true);
        let _ = options.open(cache).and_then(|file| file.set_modified(now));
    }
}

/// [`sweep_plans`] of the folder of plan file `written`, the first time this process writes one there.
#[doc(hidden)]
pub fn sweep_plans_once(written: &Path) {
    static SWEPT: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    let Some(folder) = written.parent() else { return };
    {
        let mut swept = SWEPT.lock().unwrap_or_else(|poison| poison.into_inner());
        if swept.iter().any(|done| done == folder) {
            return;
        }
        crate::alloc::long_lived(|| swept.push(folder.to_path_buf()));
    }
    sweep_plans(folder, std::time::SystemTime::now());
}

/// Removes the plans in `folder` that no run used for [`PLAN_UNUSED`], and all but the last used [`PLANS_PER_BUNDLE`] of each
/// bundle file. (A run that still has one mapped keeps its bytes: plan/store.rs.)
#[doc(hidden)]
pub fn sweep_plans(folder: &Path, now: std::time::SystemTime) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut plans: FxHashMap<String, Vec<(std::time::SystemTime, PathBuf)>> = FxHashMap::default();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(plan) = name.to_str().and_then(|name| name.strip_suffix(".plan")) else { continue };
        let bundle = match plan.rsplit_once('.') {
            Some((bundle, digest)) if digest.len() == 16 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()) => bundle,
            _ => plan,
        };
        let Ok(used) = entry.metadata().and_then(|metadata| metadata.modified()) else { continue };
        plans.entry(bundle.to_string()).or_default().push((used, entry.path()));
    }
    for (_, mut plans) in plans {
        crate::sort::by(&mut plans, |one, other| other.cmp(one));
        for (at, (used, path)) in plans.into_iter().enumerate() {
            if at >= PLANS_PER_BUNDLE || now.duration_since(used).is_ok_and(|unused| unused > PLAN_UNUSED) {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}


/// An asset worker: a child process that answers one JSON request a line on its stdin with one JSON
/// reply a line on its stdout (`{"command":"catalog", ...}`: the manifest's bundle keys as `bundles`;
/// `{"command":"asset","uri":"rbxassetid://<id>?version=<v>","out":<file>}`: the asset downloaded into
/// `out`, its path as `file`; a reply with `error` is a failure), and handles any authentication the
/// downloads need itself. r-engine passes it nothing but the requests and `--offline`.
/// Its executable is `R_ENGINE_ASSET_WORKER`.
/// A bundle file is
/// the asset version the manifest pins, as uploaded (the worker's `asset` command:
/// [`BundleShape::Uploaded`]; its `bundle` command writes only the children of the bundle's
/// instance), at `<state dir>/model-bundles/asset-<AssetId>-v<Version>.rbxm`: named by what it holds,
/// so a file that exists is current and one file serves every project folder that pins the version.
/// The files the `bundle` command wrote here before (`<sha256 of [project folder, key]>-<manifest line
/// digest>.rbxm`, the name r-interface's asset helper gives its own, and their plans) are never
/// read; each goes when its bundle is next used. Started on first use: the catalog and the bundle
/// files are reused while the manifest pins the same versions.
pub struct AssetWorker {
    repo: PathBuf,
    offline: bool,
    #[doc(hidden)]
    pub worker: Option<Worker>,
    manifest: Option<Manifest>,
    #[doc(hidden)]
    pub directory: Option<PathBuf>,
}

#[doc(hidden)]
pub struct Worker {
    child: Child,
    input: ChildStdin,
    replies: Receiver<String>,
    /// The folder a standalone worker runs in (the state dir). `None` for a host's worker, which keeps the folder it had.
    working_directory: Option<PathBuf>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// How long one request may take (a first bundle download included).
const WORKER_TIMEOUT: Duration = Duration::from_secs(90);

/// `path` made absolute from the current directory. The worker runs in the state dir, where a relative path would name
/// another file.
#[doc(hidden)]
pub fn absolute_path(path: &Path) -> Result<PathBuf, String> {
    std::path::absolute(path).map_err(|error| error.to_string())
}

/// A worker path with a directory, made absolute from the client's current folder. A bare name is resolved here on
/// Windows only.
///
/// Windows: a service runs a copy of r-engine from the state dir. If it were handed the bare name, `Command` would search
/// beside that copy first, and a worker file in the state dir could replace the client's choice. So the client searches
/// once and forwards an absolute path, or the lookup failure.
///
/// Unix: the bare name stays, for `Command`'s own search and permission checks (a file the caller cannot execute is
/// skipped). That search never looks beside the executable, and it reads the absolute PATH the client resolved
/// ([`crate::launch::path_variables`]), so it gives the same answer from the state dir.
#[doc(hidden)]
pub fn resolve_executable(executable: &Path) -> Result<PathBuf, String> {
    let is_bare_name = executable.components().count() == 1 && !executable.is_absolute();
    if !is_bare_name {
        return absolute_path(executable);
    }
    #[cfg(windows)]
    {
        resolve_windows_executable(executable)
    }
    #[cfg(not(windows))]
    {
        Ok(executable.to_path_buf())
    }
}

/// Finds a bare worker name the way `Command` does on Windows, but from the client: the first of the search folders
/// ([`windows_search_directories`]) that holds the file.
#[cfg(windows)]
fn resolve_windows_executable(name: &Path) -> Result<PathBuf, String> {
    // Command appends .exe only when the bare name has no dot
    let has_extension = name.as_os_str().as_encoded_bytes().contains(&b'.');
    for directory in windows_search_directories()? {
        let mut file = directory.join(name);
        if !has_extension {
            file.set_extension("exe");
        }
        // Like Command's GetFileAttributesW check, a directory or link counts as found, and spawn diagnoses it.
        if std::fs::symlink_metadata(&file).is_ok() {
            return Ok(file);
        }
    }
    Err(format!("asset worker {}: program not found", name.display()))
}

/// The folders `Command` searches on Windows, in its order: the folder of the running executable, the system folder,
/// the Windows folder, then each PATH entry made absolute. Empty PATH entries are skipped, and the current folder is
/// never searched, so a file in the project cannot stand in for the worker.
#[cfg(windows)]
fn windows_search_directories() -> Result<Vec<PathBuf>, String> {
    unsafe extern "system" {
        fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
        fn GetWindowsDirectoryW(buffer: *mut u16, size: u32) -> u32;
    }
    let mut directories = Vec::new();
    let client = std::env::current_exe().map_err(|error| error.to_string())?;
    if let Some(directory) = client.parent() {
        directories.push(directory.to_path_buf());
    }
    for get_directory in [GetSystemDirectoryW, GetWindowsDirectoryW] {
        if let Some(directory) = windows_directory(get_directory) {
            directories.push(directory);
        }
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&paths).filter(|directory| !directory.as_os_str().is_empty()) {
            directories.push(absolute_path(&directory)?);
        }
    }
    Ok(directories)
}

/// A Windows folder from `GetSystemDirectoryW` or `GetWindowsDirectoryW`, which return the length written, or the
/// length needed (the terminating NUL included) when the buffer is too small. `None` when the call fails.
#[cfg(windows)]
fn windows_directory(get_directory: unsafe extern "system" fn(*mut u16, u32) -> u32) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut buffer = vec![0u16; 260];
    loop {
        // SAFETY: the OS writes at most the supplied capacity; a larger return asks for a larger buffer.
        let length = unsafe { get_directory(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
        if length == 0 {
            return None;
        }
        if length < buffer.len() {
            return Some(PathBuf::from(OsString::from_wide(&buffer[..length])));
        }
        buffer.resize(length + 1, 0);
    }
}

/// The environment variables that carry the client's worker choice or lookup failure to a standalone service.
/// Windows always forwards an absolute path or a failure; Unix keeps bare names and uses the client's absolute PATH.
/// A host keeps its own worker lookup.
pub(crate) fn worker_variables() -> Vec<(&'static str, OsString)> {
    // each worker variable with the one that carries its lookup failure
    let workers = [
        ("R_ENGINE_ASSET_WORKER", "R_ENGINE_ASSET_WORKER_ERROR"),
    ];
    let mut variables = Vec::new();
    for (name, error_name) in workers {
        let is_named = std::env::var_os(name).is_some_and(|value| !value.is_empty());
        if !is_named {
            continue;
        }
        // a failure already in the environment is passed on as it is
        if let Some(error) = std::env::var_os(error_name) {
            variables.push((error_name, error));
            continue;
        }
        // R_ENGINE_ASSET_WORKER is the only worker, and standalone_worker is its lookup
        match standalone_worker() {
            Ok(executable) => variables.push((name, executable.into_os_string())),
            Err(error) => variables.push((error_name, error.into())),
        }
    }
    variables
}

/// What a run reports when no worker is named and there is no checkout to look beside (a standalone run, or the public
/// build). In standalone mode, explains why r-engine chose standalone mode (which executable path(s) lacked a checkout) and
/// how to configure a worker or run from a checkout.
fn worker_not_named() -> String {
    format_worker_not_named(crate::standalone_sources())
}

#[doc(hidden)]
pub fn format_worker_not_named(standalone_sources: Option<&[PathBuf]>) -> String {
    match standalone_sources {
        Some(sources) => {
            let why = if sources.is_empty() {
                "no r-engine Cargo.toml + Cargo.lock ancestor found".to_string()
            } else {
                let checked = sources.iter().map(|path| path.display().to_string()).collect::<Vec<_>>().join(", ");
                format!("no r-engine Cargo.toml + Cargo.lock ancestor above {checked}")
            };
            format!(
                "manifest bundles need an asset worker: running in standalone mode ({why}); set R_ENGINE_ASSET_WORKER to the worker executable (and R_ENGINE_ASSET_WORKER_ARGS for any arguments, using absolute paths because standalone workers run in the state dir), or run a build inside an r-engine checkout (docs/engine.md, \"Asset bundles\")"
            )
        }
        None => "manifest bundles need an asset worker: set R_ENGINE_ASSET_WORKER to the worker executable (and R_ENGINE_ASSET_WORKER_ARGS for any arguments) (docs/engine.md, \"Asset bundles\")".to_string(),
    }
}

/// Splits `R_ENGINE_ASSET_WORKER_ARGS` into argv tokens: whitespace-separated, with `'...'` verbatim single
/// quotes and `"..."` double quotes following Windows command-line backslash rules (backslashes are
/// literal except runs immediately preceding `"`, where `2n` backslashes emit `n` backslashes and close
/// the quote while `2n+1` emit `n` backslashes and a literal `"`).
#[doc(hidden)]
pub fn parse_worker_args(raw: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch.is_ascii_whitespace() {
            if in_token {
                args.push(std::mem::take(&mut current));
                in_token = false;
            }
            continue;
        }
        in_token = true;
        match ch {
            '\'' => loop {
                match chars.next() {
                    Some('\'') => break,
                    Some(c) => current.push(c),
                    None => return Err("R_ENGINE_ASSET_WORKER_ARGS: unclosed ' quote".to_string()),
                }
            },
            '"' => loop {
                match chars.next() {
                    Some('"') => break,
                    Some('\\') => {
                        let mut slashes = 1usize;
                        while chars.peek() == Some(&'\\') {
                            chars.next();
                            slashes += 1;
                        }
                        if chars.peek() == Some(&'"') {
                            for _ in 0..(slashes / 2) {
                                current.push('\\');
                            }
                            chars.next();
                            if slashes % 2 == 1 {
                                current.push('"');
                            } else {
                                break;
                            }
                        } else {
                            for _ in 0..slashes {
                                current.push('\\');
                            }
                        }
                    }
                    Some(c) => current.push(c),
                    None => {
                        return Err(
                            "R_ENGINE_ASSET_WORKER_ARGS: unclosed \" quote (use single quotes '...' for paths with a trailing backslash, or double the trailing backslash before \")"
                                .to_string(),
                        );
                    }
                }
            },
            other => current.push(other),
        }
    }
    if in_token {
        args.push(current);
    }
    Ok(args)
}


/// An explicitly named worker, or the lookup failure the client sent along with it. `None` when `name` is not set.
fn named_worker(name: &str) -> Option<Result<PathBuf, String>> {
    let value = std::env::var_os(name).filter(|value| !value.is_empty())?;
    Some(match std::env::var(format!("{name}_ERROR")) {
        Ok(error) => Err(error),
        Err(_) => Ok(PathBuf::from(value)),
    })
}

/// The named standalone worker, resolved by [`resolve_executable`], or the lookup failure passed by the client.
fn standalone_worker() -> Result<PathBuf, String> {
    // Looked up once, so every start and every forwarded variable agrees with the first answer, which is the client's
    // (a service or worker may later run from another executable folder or working folder).
    static WORKER: std::sync::OnceLock<Result<PathBuf, String>> = std::sync::OnceLock::new();
    WORKER.get_or_init(resolve_named_worker).clone()
}

fn resolve_named_worker() -> Result<PathBuf, String> {
    let named = named_worker("R_ENGINE_ASSET_WORKER").unwrap_or_else(|| Err(worker_not_named()));
    named.and_then(|executable| resolve_executable(&executable))
}

/// The worker's failures, as warnings and errors name them
const WORKER_TIMED_OUT: &str = "the asset worker's request timed out";
const WORKER_EXITED: &str = "the asset worker exited";
const WORKER_ERROR: &str = "asset worker";
const WORKER_NO_MODEL: &str = "the asset worker returned no model file";
const WORKER_NO_ASSET: &str = "the asset worker returned no asset file";
const NOT_IN_MANIFEST: &str = "the asset manifest has no line of its own with";

impl AssetWorker {
    pub fn new(repo: &Path, offline: bool) -> Self {
        Self { repo: repo.to_path_buf(), offline, worker: None, manifest: None, directory: None }
    }

    /// The executable this source runs. A standalone run names its worker and may carry the client's lookup failure; a
    /// host or a binary in a checkout looks for it exactly as before standalone binaries.
    pub fn executable(_repo: &Path) -> Result<PathBuf, String> {
        if crate::is_standalone(_repo) {
            return standalone_worker();
        }
        // host mode keeps the lookup it had before standalone binaries
        std::env::var_os("R_ENGINE_ASSET_WORKER")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .ok_or_else(worker_not_named)
    }

    fn worker_args(executable: &Path, standalone: bool) -> Result<Vec<String>, String> {
        let _ = standalone;
        if let Some(raw) = std::env::var_os("R_ENGINE_ASSET_WORKER_ARGS").filter(|v| !v.is_empty()) {
            let text = raw.into_string().map_err(|_| "R_ENGINE_ASSET_WORKER_ARGS is not valid UTF-8".to_string())?;
            let args = parse_worker_args(&text)?;
            if !args.is_empty() {
                return Ok(args);
            }
        }
        let _ = executable;
        Ok(Vec::new())
    }

    fn start(&self) -> Result<Worker, String> {
        // (the crate's own unit tests run as on a machine without a worker, wherever they run: a test that needs an asset brings its
        // own file, or fails on every machine)
        if crate::testing::on() {
            return Err(worker_not_named());
        }
        let standalone = crate::is_standalone(&self.repo);
        let executable = Self::executable(&self.repo)?;
        let args = Self::worker_args(&executable, standalone)?;
        let mut command = Command::new(&executable);
        command.args(&args);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut working_directory = None;
        if standalone {
            // the worker keeps its caches in the same state dir as this process
            let state = std::path::absolute(crate::state_dir(&self.repo)).map_err(|error| error.to_string())?;
            std::fs::create_dir_all(&state).map_err(|error| error.to_string())?;
            // the same environment a service is keyed and started with, so a direct and a served worker see one
            command.env_clear().envs(crate::launch::worker_environment());
            command.current_dir(&state).env("R_INTERFACE_STATE_DIR", &state);
            // a relative spelling of the worker would lead elsewhere from the state dir
            command.env("R_ENGINE_ASSET_WORKER", &executable);
            working_directory = Some(state);
        }
        if self.offline {
            command.arg("--offline");
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        let mut child = command.spawn().map_err(|error| format!("starting the asset worker: {error}"))?;
        let input = child.stdin.take().ok_or("the asset worker has no stdin")?;
        let output = child.stdout.take().ok_or("the asset worker has no stdout")?;
        let (send, replies) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let Ok(line) = line else { break };
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Worker { child, input, replies, working_directory })
    }

    fn request(&mut self, request: serde_json::Value) -> Result<serde_json::Value, String> {
        if self.worker.is_none() {
            self.worker = Some(self.start()?);
        }
        let worker = self.worker.as_mut().expect("started");
        let sent = writeln!(worker.input, "{request}").and_then(|()| worker.input.flush());
        let reply = match sent {
            Ok(()) => match worker.replies.recv_timeout(WORKER_TIMEOUT) {
                Ok(line) => serde_json::from_str::<serde_json::Value>(&line).map_err(|error| error.to_string()),
                Err(RecvTimeoutError::Timeout) => Err(WORKER_TIMED_OUT.into()),
                Err(RecvTimeoutError::Disconnected) => Err(WORKER_EXITED.into()),
            },
            Err(error) => Err(format!("{WORKER_ERROR}: {error}")),
        };
        match reply {
            Ok(reply) if reply["error"].is_string() => Err(reply["error"].as_str().unwrap_or_default().to_string()),
            Ok(reply) => Ok(reply),
            Err(error) => {
                self.worker = None;
                Err(error)
            }
        }
    }

    /// The file a worker's `asset` reply names, or `missing` when the reply has none. Only a standalone worker has a
    /// working directory (the state dir), and a relative file in its reply is a path inside it. Joining an absolute file
    /// leaves it as it is. A host's worker has no such directory, so its reply is returned unchanged, as before
    /// standalone binaries.
    fn reply_file(&self, reply: &serde_json::Value, missing: &str) -> Result<PathBuf, String> {
        let file = reply["file"].as_str().map(PathBuf::from).ok_or_else(|| missing.to_string())?;
        let working_directory = self.worker.as_ref().and_then(|worker| worker.working_directory.as_ref());
        match working_directory {
            Some(directory) => Ok(directory.join(file)),
            None => Ok(file),
        }
    }
}

impl BundleSource for AssetWorker {
    /// The catalog of the manifest as it is: kept beside the bundle files
    /// (`catalog-<digest of the project folder>.json`, with the manifest's digest), so the worker starts only when the
    /// manifest changed.
    fn catalog(&mut self, project: &Path) -> Result<Vec<String>, String> {
        let manifest = self.manifest(project)?.digest.clone();
        let file = self.directory()?.join(format!("catalog-{}.json", short_digest(&serde_json::to_string(&json!([project])).unwrap_or_default())));
        if let Some(cached) = std::fs::read(&file).ok().and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            && cached["manifest"].as_str() == Some(manifest.as_str())
            && let Some(bundles) = cached["bundles"].as_array()
        {
            return Ok(bundles.iter().filter_map(|v| v.as_str().map(str::to_string)).collect());
        }
        // The cache file above is keyed by the project as the caller spelled it; only the request to the worker changes
        let project = self.worker_path(project)?;
        let reply = self.request(json!({ "command": "catalog", "project": project, "manifest": project.join(MANIFEST) }))?;
        let bundles: Vec<String> = reply["bundles"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect();
        write_atomic(&file, json!({ "manifest": manifest, "bundles": bundles }).to_string().as_bytes());
        Ok(bundles)
    }

    fn bundle(&mut self, project: &Path, key: &str) -> Result<PathBuf, String> {
        let file = self.bundle_file(project, key)?;
        let out = self.worker_path(&file)?;
        self.forget_members_file(project, key);
        if crate::files::is_file(&out) {
            return Ok(out);
        }
        let uri = self.manifest(project)?.uri(key).ok_or_else(|| format!("{NOT_IN_MANIFEST} {key}'s AssetId"))?;
        let reply = self.request(json!({ "command": "asset", "uri": uri, "out": out }))?;
        let reported = self.reply_file(&reply, WORKER_NO_MODEL)?;
        if !crate::is_standalone(&self.repo) {
            // a host's worker names the file it wants imported, as before standalone binaries
            return Ok(reported);
        }
        // Converting a bundle writes its plan beside the model it imports. A worker may report a cache file of its
        // own, which is not an output the user named, so a standalone import reads the requested path in the state dir
        // and the plan lands there too. A worker that did not write that path gets a copy of what it reported.
        let wrote_requested_output = crate::files::is_file(&out);
        if reported != out && !wrote_requested_output {
            std::fs::copy(&reported, &out).map_err(|error| format!("{}: {error}", out.display()))?;
        }
        Ok(out)
    }

    fn cached(&mut self, project: &Path, key: &str) -> Option<PathBuf> {
        self.bundle_file(project, key).ok().filter(|file| crate::files::is_file(file))
    }

    fn shape(&self) -> BundleShape {
        BundleShape::Uploaded
    }

    fn beside(&self) -> Option<Box<dyn BundleSource + Send>> {
        Some(Box::new(AssetWorker::new(&self.repo, self.offline)))
    }

    fn expected(&mut self, project: &Path, key: &str) -> Option<PathBuf> {
        self.bundle_file(project, key).ok()
    }

    /// Offline, this worker copies what its cache holds, one after another (a miss answers at once); online, up to
    /// [`FETCHERS`] workers of their own download at once.
    fn fetch_many(&mut self, project: &Path, keys: &[String]) -> Vec<Result<PathBuf, String>> {
        if self.offline || keys.len() < 2 {
            return keys.iter().map(|key| self.bundle(project, key)).collect();
        }
        let (repo, offline) = (self.repo.clone(), self.offline);
        let next = std::sync::atomic::AtomicUsize::new(0);
        let results: Vec<Mutex<Option<Result<PathBuf, String>>>> = keys.iter().map(|_| Mutex::new(None)).collect();
        std::thread::scope(|scope| {
            for _ in 0..FETCHERS.min(keys.len()) {
                scope.spawn(|| {
                    let mut worker = AssetWorker::new(&repo, offline);
                    loop {
                        let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(key) = keys.get(index) else { break };
                        let result = worker.bundle(project, key);
                        if let Ok(mut slot) = results[index].lock() {
                            *slot = Some(result);
                        }
                    }
                });
            }
        });
        results.into_iter().map(|slot| slot.into_inner().ok().flatten().unwrap_or_else(|| Err("not fetched".into()))).collect()
    }
}

impl AssetWorker {
    /// Downloads asset `uri` (`rbxassetid://N`, or `rbxassetid://N?version=V` for a pinned version: made of
    /// the numbers alone, crate::content_id::AssetRef::worker_uri) into file `out` through the worker (its
    /// `asset` command): the KeyframeSequences AnimationTracks play, images and meshes.
    pub fn fetch_asset(&mut self, uri: &str, out: &Path) -> Result<PathBuf, String> {
        // All asset kinds reach this point after their own cache and host callback. A configured
        // worker may have a second offline cache. Preserve its lookup error if it was named.
        if self.offline && crate::is_standalone(&self.repo) && named_worker("R_ENGINE_ASSET_WORKER").is_none() {
            return Err(format!("{uri}: missing from the offline asset cache"));
        }
        let out = self.worker_path(out)?;
        let reply = self.request(json!({ "command": "asset", "uri": uri, "out": out }))?;
        self.reply_file(&reply, WORKER_NO_ASSET)
    }

    /// `path` as the worker should be told it. A standalone worker runs in the state dir, where a relative path would
    /// name another file, so it gets an absolute one. A host's worker is not moved, so a host's paths stay as passed
    /// (a host may also key caches by them).
    fn worker_path(&self, path: &Path) -> Result<PathBuf, String> {
        if crate::is_standalone(&self.repo) { absolute_path(path) } else { Ok(path.to_path_buf()) }
    }

    #[doc(hidden)]
    pub fn directory(&mut self) -> Result<PathBuf, String> {
        if let Some(directory) = &self.directory {
            return Ok(directory.clone());
        }
        let directory = crate::state_dir(&self.repo).join("model-bundles");
        std::fs::create_dir_all(&directory).map_err(|error| format!("{}: {error}", directory.display()))?;
        self.directory = Some(directory.clone());
        Ok(directory)
    }

    /// `<state dir>/model-bundles/asset-<AssetId>-v<Version>.rbxm`: the asset version bundle `key`'s
    /// manifest line pins, as uploaded (a line without a version: `asset-<AssetId>-<line digest>.rbxm`).
    #[doc(hidden)]
    pub fn bundle_file(&mut self, project: &Path, key: &str) -> Result<PathBuf, String> {
        let name = self.manifest(project)?.file_name(key).ok_or_else(|| format!("{NOT_IN_MANIFEST} {key}'s AssetId"))?;
        Ok(self.directory()?.join(name))
    }

    /// Removes the file the worker's `bundle` command wrote for `key` (`<sha256 of [project folder, key]>-<manifest
    /// line digest>.rbxm`: the children of the bundle's instance) and its plan, which nothing reads now.
    fn forget_members_file(&mut self, project: &Path, key: &str) {
        let Ok(entry) = self.manifest(project).map(|manifest| manifest.entry(key).to_string()) else { return };
        let Ok(directory) = self.directory() else { return };
        let file = directory.join(format!("{}-{entry}.rbxm", bundle_digest(project, key)));
        let _ = std::fs::remove_file(shared_converted_path(&file));
        let _ = std::fs::remove_file(file);
    }

    fn manifest(&mut self, project: &Path) -> Result<&Manifest, String> {
        if self.manifest.as_ref().is_none_or(|manifest| manifest.project != project) {
            self.manifest = Some(Manifest::read(project)?);
        }
        Ok(self.manifest.as_ref().expect("read"))
    }
}

/// The asset manifest a source reads bundles by: its digest, and each entry's own (the digest of
/// its line) with the asset and version the line pins.
#[doc(hidden)]
pub struct Manifest {
    project: PathBuf,
    #[doc(hidden)]
    pub digest: String,
    #[doc(hidden)]
    pub entries: FxHashMap<String, ManifestLine>,
}

#[doc(hidden)]
pub struct ManifestLine {
    digest: String,
    /// AssetId, and Version when the line pins one
    asset: Option<(u64, Option<u64>)>,
}

/// A file's content: its SHA-256
#[doc(hidden)]
pub type Content = [u8; 32];

/// How many bytes of plans [`LoadedPlans`] keeps, the last used first
#[doc(hidden)]
pub const LOADED_PLANS_KEPT: usize = 64 << 20;

/// R_ENGINE_LOADED_PLANS=0: each load reads, decodes and plans its model's file again
#[doc(hidden)]
pub fn loaded_plans_kept() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    crate::env_track::cached(crate::env_track::Key::R_ENGINE_LOADED_PLANS, &ON, |value| value != Some("0"))
}

/// Where a loaded model's plan made for `key` is kept: `<file>.load.<digest of the key>.plan`
#[doc(hidden)]
pub fn loaded_plan_file(file: &Path, key: &[u8]) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".load");
    converted_path(Path::new(&name), key)
}

/// The model files in `folder` whose plan a run's [`load_asset`] kept, in the order of their names
#[doc(hidden)]
pub fn loaded_before(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let (file, _) = name.strip_suffix(".plan")?.rsplit_once('.')?;
            Some(folder.join(file.strip_suffix(".load")?))
        })
        .filter(|file| crate::files::is_file(file))
        .collect();
    crate::sort::by_key(&mut files, |file| file.clone());
    files.dedup();
    files
}

impl Manifest {
    #[doc(hidden)]
    pub fn read(project: &Path) -> Result<Manifest, String> {
        let path = project.join(MANIFEST);
        crate::files::note(&path);
        let bytes = match crate::boot_pack::lookup_raw(&path.to_string_lossy()) {
            Some(raw) => raw.as_slice().to_vec(),
            None => std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?,
        };
        let text = String::from_utf8_lossy(&bytes);
        let mut entries = FxHashMap::default();
        // ["Visuals/Hazards"] = { AssetId = 1, Version = 2, AssetVersionId = 3, Hash = "...", ... },
        for line in text.lines() {
            let Some((key, table)) = line.trim().strip_prefix("[\"").and_then(|rest| rest.split_once("\"] = ")) else { continue };
            if !key.contains('\\') && table.contains("AssetId") && table.contains("Version") {
                let asset = number_field(table, "AssetId").map(|id| (id, number_field(table, "Version")));
                entries.insert(key.to_string(), ManifestLine { digest: short_digest(table), asset });
            }
        }
        Ok(Manifest { project: project.to_path_buf(), digest: short_digest(&text), entries })
    }

    /// The asset and version of the manifest line whose `AssetVersionId` is `version_id` (what `InsertService:LoadAssetVersion`
    /// loads), read from the project's manifest file
    #[doc(hidden)]
    pub fn version_of(project: &Path, version_id: u64) -> Option<(u64, u64)> {
        Self::lines(project).find_map(|table| {
            (number_field(&table, "AssetVersionId") == Some(version_id)).then(|| Some((number_field(&table, "AssetId")?, number_field(&table, "Version")?))).flatten()
        })
    }

    /// The version the project's manifest pins for asset `asset` (its first line naming it with a Version)
    #[doc(hidden)]
    pub fn pinned_version(project: &Path, asset: u64) -> Option<u64> {
        Self::lines(project).find_map(|table| (number_field(&table, "AssetId") == Some(asset)).then(|| number_field(&table, "Version")).flatten())
    }

    /// The tables of the manifest's lines (`["key"] = { ... },`), none when it cannot be read
    fn lines(project: &Path) -> impl Iterator<Item = String> {
        let path = project.join(MANIFEST);
        let text = match crate::boot_pack::lookup_raw(&path.to_string_lossy()) {
            Some(raw) => String::from_utf8_lossy(raw.as_slice()).into_owned(),
            None => std::fs::read(&path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default(),
        };
        text.lines()
            .filter_map(|line| line.trim().strip_prefix("[\"").and_then(|rest| rest.split_once("\"] = ")).map(|(_, table)| table.to_string()))
            .collect::<Vec<_>>()
            .into_iter()
    }

    /// An entry's digest; the whole manifest's for an entry not on a line of its own.
    #[doc(hidden)]
    pub fn entry(&self, key: &str) -> &str {
        self.entries.get(key).map_or(&self.digest, |line| &line.digest)
    }

    /// The asset version an entry on a line of its own pins, as the asset worker names it (what
    /// `InsertService:LoadAssetVersion` loads):
    /// `rbxassetid://<AssetId>?version=<Version>`, or the asset's current version for a line without one.
    #[doc(hidden)]
    pub fn uri(&self, key: &str) -> Option<String> {
        Some(match self.entries.get(key)?.asset? {
            (asset, Some(version)) => format!("rbxassetid://{asset}?version={version}"),
            (asset, None) => format!("rbxassetid://{asset}"),
        })
    }

    /// The name of the file holding that asset version.
    #[doc(hidden)]
    pub fn file_name(&self, key: &str) -> Option<String> {
        let line = self.entries.get(key)?;
        Some(match line.asset? {
            (asset, Some(version)) => format!("asset-{asset}-v{version}.rbxm"),
            (asset, None) => format!("asset-{asset}-{}.rbxm", line.digest),
        })
    }
}

/// The number in field `name = <digits>` of a table's text (not a field whose name ends with it).
fn number_field(table: &str, name: &str) -> Option<u64> {
    let mut from = 0;
    while let Some(found) = table[from..].find(name) {
        let at = from + found;
        from = at + name.len();
        if table[..at].chars().next_back().is_some_and(|before| before.is_ascii_alphanumeric() || before == '_') {
            continue;
        }
        let Some(value) = table[from..].trim_start().strip_prefix('=') else { continue };
        let digits: String = value.trim_start().chars().take_while(char::is_ascii_digit).collect();
        if !digits.is_empty() {
            return digits.parse().ok();
        }
    }
    None
}

/// The string in field `name = "<text>"` of a table's text (not a field whose name ends with it).
fn string_field(table: &str, name: &str) -> Option<String> {
    let mut from = 0;
    while let Some(found) = table[from..].find(name) {
        let at = from + found;
        from = at + name.len();
        if table[..at].chars().next_back().is_some_and(|before| before.is_ascii_alphanumeric() || before == '_') {
            continue;
        }
        let Some(value) = table[from..].trim_start().strip_prefix('=') else { continue };
        let Some(text) = value.trim_start().strip_prefix('"') else { continue };
        let text = &text[..text.find('"')?];
        return (!text.contains('\\')).then(|| text.to_string());
    }
    None
}

/// The manifest's aliases, `["<key>"] = { AliasOf = "<path>", ... },`: the model at that path, copied to the key's path
/// as the game's installer copies it. Each key comes with the path its aliases end at: an alias of an alias is followed,
/// and a loop stops where it closes.
#[doc(hidden)]
pub fn aliases_in(project: &Path) -> FxHashMap<String, String> {
    let manifest_path = project.join(MANIFEST);
    let text = match crate::boot_pack::lookup_raw(&manifest_path.to_string_lossy()) {
        Some(raw) => String::from_utf8_lossy(raw.as_slice()).into_owned(),
        None => match std::fs::read_to_string(&manifest_path) {
            Ok(text) => text,
            Err(_) => return FxHashMap::default(),
        },
    };
    let direct: FxHashMap<String, String> = text
        .lines()
        .filter_map(|line| {
            let (key, table) = line.trim().strip_prefix("[\"").and_then(|rest| rest.split_once("\"] = "))?;
            (!key.contains('\\')).then_some(())?;
            Some((key.to_string(), string_field(table, "AliasOf")?))
        })
        .collect();
    direct
        .keys()
        .map(|key| {
            let mut at = key.as_str();
            let mut seen: FxHashSet<&str> = FxHashSet::default();
            while let Some(next) = direct.get(at) {
                if !seen.insert(at) {
                    break;
                }
                at = next;
            }
            (key.clone(), at.to_string())
        })
        .collect()
}

#[doc(hidden)]
pub fn short_digest(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes()).iter().take(8).map(|byte| format!("{byte:02x}")).collect()
}

/// sha256 of JSON [project folder, key]: the names r-interface's asset helper gives bundle files
#[doc(hidden)]
pub fn bundle_digest(project: &Path, key: &str) -> String {
    use sha2::{Digest, Sha256};
    let name = serde_json::to_string(&json!([project, key])).unwrap_or_default();
    Sha256::digest(name.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect()
}

#[doc(hidden)]
pub fn write_atomic(path: &Path, bytes: &[u8]) {
    let _ = crate::files::write_atomic(path, bytes);
}
