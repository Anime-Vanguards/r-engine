//! Where an Animation's keyframes come from. A host turns loading on ([`enable`]; `r-engine record` /
//! `r-engine run` do); without it every track plays without keyframes, as before tracks ran (r-interface's
//! golden runs, a WebAssembly host). An AnimationId resolves, first match wins, to:
//!
//! 1. a clip registered in this engine: KeyframeSequenceProvider:RegisterKeyframeSequence and
//!    AnimationClipProvider:RegisterAnimationClip keep the clip as it is then ([`register`]);
//!    AnimationClipProvider:RegisterActiveAnimationClip's `active://N` is the instance itself, which the track
//!    follows ([`active_clip`]);
//! 2. `<id>.rbxm` / `<id>.rbxmx` / `<id>.rbx` (a Roblox archive) in a mounted directory ([`Loading::directories`], `--animations`);
//! 3. the download cache, `<state dir>/animations/<id>.rbxm`;
//! 4. a download through the asset worker (its `asset` command, [`crate::project::model_assets::AssetWorker`],
//!    which handles any authentication), written into that cache (features `bundles`; not `--offline`
//!    beyond what the worker's own cache holds), or through the host's own ([`Engine::set_asset_download`]). A live engine's arrives some frames later ([`crate::fetches`]).
//!
//! Decoded clips are kept per process by file and stamp (a warm `r-engine serve` decodes each once). A host's engine decodes
//! the clips it has on disk ahead, on a thread of their own beside its frames ([`warm`]), so a script's first LoadAnimation of
//! one finds it decoded.
//! An id that resolves nowhere is warned about once per engine and its tracks have Length 0.
//!
//! The file's clip is a KeyframeSequence or a CurveAnimation ([`super::curve_clip`]).
//!
//! KeyframeSequenceProvider:GetKeyframeSequenceAsync resolves the same way ([`sequence`]): a copy
//! of the registered sequence as it was registered, else the file's KeyframeSequence made as new
//! instances (its plan kept per process like the clips); of a CurveAnimation, the KeyframeSequence made
//! of it. AnimationClipProvider:GetAnimationClipAsync ([`animation_clip`]) gives the clip as it is. Each of
//! the two keeps the copy it gave of an id and gives it again ([`earlier_copy`]).

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex},
};

#[doc(hidden)]
pub mod models;

use rbx_dom_weak::WeakDom;
use rustc_hash::{FxHashMap, FxHashSet};

use super::clip::{self, Clip, EngineTree, FileTree, Tree};
use crate::{
    Engine, InstanceId,
    content_id::{self, AssetRef},
    fetches::{Have, Wanted},
    files,
    project::ModelPlan,
};

pub use crate::fetches::Loading;

#[derive(Default)]
#[doc(hidden)]
pub struct Loader {
    bindings: FxHashMap<PathBuf, Result<Arc<models::Bindings>, String>>,
    /// The ids of clips registered in this engine (RegisterKeyframeSequence, RegisterAnimationClip)
    #[doc(hidden)]
    pub registered: FxHashMap<String, InstanceId>,
    #[doc(hidden)]
    pub next_registered: u64,
    /// AnimationClipProvider:RegisterActiveAnimationClip's instances: `active://N` is number N
    #[doc(hidden)]
    pub active_clips: Vec<InstanceId>,
    /// KeyframeSequenceProvider:RegisterActiveKeyframeSequence's, counted apart
    #[doc(hidden)]
    pub active_sequences: Vec<InstanceId>,
    /// Each registered clip as it was when registered, with the digest of that content: what the Get...Async members
    /// copy
    #[doc(hidden)]
    pub kept: FxHashMap<String, (u128, crate::instance::KeptTree)>,
    /// The copy GetKeyframeSequenceAsync made of each registered id, and GetAnimationClipAsync's: each gives the same
    /// instance every time
    sequence_copies: FxHashMap<String, InstanceId>,
    clip_copies: FxHashMap<String, InstanceId>,
    /// The provider owns a request even if all the callers waiting on it have been cancelled.
    pending_copies: FxHashMap<String, PendingCopies>,
    /// Last clip needed, submission order and the admitted frame-start timer.
    preload_waiters: Vec<(usize, usize, u64)>,
    /// Responses delivered at frame start, kept only until PreAnimation.
    responses: FxHashMap<String, PendingCopies>,
    /// Registered KeyframeSequences a track loaded before AnimationClipProvider gave out a copy ([`loaded_as_registered`])
    loaded_as_registered: FxHashSet<String>,
    /// Registered clips a track or a member has loaded, so a track has them as it is made ([`is_loaded`])
    loaded: FxHashSet<String>,
    /// What each id that is not Active plays: the clip as it was when registered, None for an instance that is no clip
    snapshots: FxHashMap<String, Option<Arc<Clip>>>,
    /// File-backed AnimationIds already resolved cleanly in this engine (avoids re-statting disk and
    /// locking the process clip cache when many rigs load the same asset)
    resolved_files: FxHashMap<String, Arc<Clip>>,
    /// The id of each content registered ([`digest`])
    digests: FxHashMap<u128, String>,
    /// When each animation asset asked for arrives (by asset id)
    fetches: FxHashMap<String, f64>,
    /// Ids already warned about
    warned: Vec<String>,
}

#[derive(Default)]
struct PendingCopies {
    sequence: Option<InstanceId>,
    clip: bool,
    preload: bool,
}

#[doc(hidden)]
pub fn loader(engine: &Engine) -> &RefCell<Loader> {
    &super::extension(engine).loader
}

/// Turns keyframe loading on for `engine` (before scripts load animations), and decodes the clips it has on disk ahead ([`warm`]).
pub fn enable(engine: &Engine, loading: Loading) {
    enable_cold(engine, loading.clone());
    if !crate::testing::on() && warming() {
        warm(engine, &loading);
    }
}

/// [`enable`] without decoding ahead: `r-engine record` and `r-engine run`, whose runs load what their scripts ask for and
/// no more, and whose checkout's download cache holds every clip any run of it fetched
#[doc(hidden)]
pub fn enable_cold(engine: &Engine, loading: Loading) {
    let mut slot = loader(engine).borrow_mut();
    crate::fetches::set_loading(engine, loading);
    slot.bindings.clear();
    slot.resolved_files.clear();
}

/// [`warm`]: `R_ENGINE_CLIP_WARM=0` turns it off, and with it a decode's wait for the same file's decode on another thread
/// ([`kept_made`]). It changes no result: only which thread decodes a clip, and when.
fn warming() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("R_ENGINE_CLIP_WARM").is_none_or(|value| value != "0"))
}

/// How many bytes of clip files [`warm`] decodes at most, the newest first (a checkout's download cache, which every run of it
/// filled, can hold thousands; a player's holds its place's)
const WARM_BYTES: u64 = 48 << 20;

/// Decodes the clip files `loading` reads (its directories', then the download cache's `<id>.rbxm` / `.rbxmx` / `.rbx`)
/// into the process's clips ([`clips`]) and the clip store, on a thread of their own below the normal priority: the newest
/// first, up to [`WARM_BYTES`]. A clip a script asks for while it is being decoded waits for that decode ([`kept_made`]); one
/// asked for before it is reached is decoded where it is asked for, as before, and then skipped. What a file notes is not kept
/// (the engine that reads it decodes it again, and warns), as on the download thread ([`prepare_clip`]).
pub(crate) fn warm(engine: &Engine, loading: &Loading) {
    let mut directories = loading.directories.clone();
    if let Ok(state) = crate::try_state_dir(&engine.options.repo) {
        directories.push(state.join("animations"));
    }
    let store = clip_store(engine);
    let spawned = std::thread::Builder::new().name("r-engine-clip-warm".into()).spawn(move || {
        crate::profiler::cpu::below_normal();
        warm_into(clips(), &warm_files(&directories, WARM_BYTES), store);
    });
    drop(spawned);
}

/// [`warm`]'s decodes of `files` into `cache` (and `store`), in their order
fn warm_into(cache: &Kept<Clip>, files: &[PathBuf], store: Option<Arc<crate::lua::modules::store::Store>>) {
    for path in files {
        let stored = store.clone().map(|store| (&STORED_CLIPS, store));
        let _ = kept_made(cache, path, stored, |dom| Clip::find(&FileTree(dom), dom.root_ref()));
    }
}

/// The clip files of `directories` ([`warm`]): each `<id>.<extension>` whose id is a number, the newest first, up to `budget`
/// bytes (a file past what is left of it is skipped, and the smaller ones after it still taken while they fit)
#[doc(hidden)]
pub fn warm_files(directories: &[PathBuf], budget: u64) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for directory in directories {
        let Ok(entries) = std::fs::read_dir(directory) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let clip = path.extension().is_some_and(|extension| ["rbxm", "rbxmx", "rbx"].iter().any(|known| extension == *known))
                && path.file_stem().and_then(|stem| stem.to_str()).is_some_and(|stem| !stem.is_empty() && stem.bytes().all(|byte| byte.is_ascii_digit()));
            let Some(meta) = entry.metadata().ok().filter(|meta| clip && meta.is_file()) else { continue };
            found.push((meta.modified().ok(), meta.len(), path));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.cmp(&b.2)));
    let mut left = budget;
    found.into_iter().filter_map(|(_, len, path)| (len <= left).then(|| { left -= len; path })).collect()
}

/// What was made of model files, per process, by file and stamp.
type Kept<T> = Mutex<HashMap<PathBuf, (files::Stamp, Result<Arc<T>, String>)>>;

/// How a value made of a model file is kept across processes ([`kept_stored`]): as bytes in a store, by the file's content
struct Stored<T> {
    /// The value the bytes hold, None for bytes it cannot read
    read: fn(&[u8]) -> Option<T>,
    write: fn(&T) -> Vec<u8>,
    /// The store's key for the file's bytes
    key: fn(&[u8]) -> crate::lua::modules::store::EntryKey,
}

/// `make`'s result for model file `path`, made once per process while the file is unchanged. What reading it noted
/// (an archive's content that reads as empty: project::decode_model) is warned about in `engine`, and such a file is
/// read again next time, so every engine that loads it says so. Returns the value and whether it is clean (cacheable).
/// With `stored` (how, and the store), the value is also kept in that store by the file's content: a
/// process that did not make it yet reads it from there instead of decoding the file again. Only a clean value is stored (one
/// whose file noted nothing), so one read back is clean too.
fn kept_stored<T>(
    engine: &Engine,
    cache: &Kept<T>,
    path: &Path,
    stored: Option<(&Stored<T>, Arc<crate::lua::modules::store::Store>)>,
    make: impl FnOnce(&WeakDom) -> Result<T, String>,
) -> Result<(Arc<T>, bool), String> {
    files::note(path);
    let (made, notes) = kept_made(cache, path, stored, make)?;
    crate::project::warn_notes(engine, &path.to_string_lossy(), &notes);
    made.map(|value| (value, notes.is_empty()))
}

/// [`kept_stored`] on any thread: the value, and what reading the file noted, for the engine that asked to warn about.
#[allow(clippy::type_complexity)]
fn kept_made<T>(
    cache: &Kept<T>,
    path: &Path,
    stored: Option<(&Stored<T>, Arc<crate::lua::modules::store::Store>)>,
    make: impl FnOnce(&WeakDom) -> Result<T, String>,
) -> Result<(Result<Arc<T>, String>, Vec<String>), String> {
    let stamp = files::stamp(path).ok_or_else(|| format!("{}: not found", path.display()))?;
    let cached = || cache.lock().unwrap().get(path).filter(|(kept, _)| *kept == stamp).map(|(_, made)| made.clone());
    if let Some(made) = cached() {
        return Ok((made, Vec::new()));
    }
    // (a file another thread is decoding into the same cache is waited for, not decoded twice: [`warm`])
    let _decoding = if warming() {
        let decoding = Decoding::of(cache, path);
        if let Some(made) = cached() {
            return Ok((made, Vec::new()));
        }
        Some(decoding)
    } else {
        None
    };
    let mut notes = Vec::new();
    let made = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display())).and_then(|bytes| {
        let key = stored.as_ref().map(|(how, _)| (how.key)(&bytes));
        if let (Some((how, store)), Some(key)) = (&stored, &key)
            && let Some(value) = store.get(key).and_then(|bytes| (how.read)(&bytes))
        {
            return Ok(value);
        }
        let value = crate::project::decode_model(&bytes).and_then(|(dom, noted)| {
            notes = noted;
            make(&dom)
        })?;
        if let (Some((how, store)), Some(key), true) = (&stored, key, notes.is_empty()) {
            store.put(key, Arc::from((how.write)(&value)));
        }
        Ok(value)
    });
    let made = made.map(Arc::new);
    if notes.is_empty() {
        cache.lock().unwrap().insert(path.to_path_buf(), (stamp, made.clone()));
    }
    Ok((made, notes))
}

/// The files being decoded into a cache ([`kept_made`]), by the cache's address and the file, and the signal that one is done
static DECODING: (Mutex<Option<HashSet<DecodingKey>>>, Condvar) = (Mutex::new(None), Condvar::new());

/// A file being decoded into a cache: the cache's address and the file
type DecodingKey = (usize, PathBuf);

/// A thread's claim to decode a file into a cache: taken once no other thread holds it (waiting for that one's decode to end),
/// given up when dropped
struct Decoding {
    key: DecodingKey,
}

impl Decoding {
    fn of<T>(cache: &Kept<T>, path: &Path) -> Self {
        let key = (cache as *const Kept<T> as usize, path.to_path_buf());
        let (lock, done) = &DECODING;
        let mut held = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        while held.as_ref().is_some_and(|held| held.contains(&key)) {
            held = done.wait(held).unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        held.get_or_insert_with(HashSet::new).insert(key.clone());
        Decoding { key }
    }
}

impl Drop for Decoding {
    fn drop(&mut self) {
        let (lock, done) = &DECODING;
        let mut held = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(held) = held.as_mut() {
            held.remove(&self.key);
        }
        done.notify_all();
    }
}

fn kept<T>(engine: &Engine, cache: &Kept<T>, path: &Path, make: impl FnOnce(&WeakDom) -> Result<T, String>) -> Result<Arc<T>, String> {
    kept_stored(engine, cache, path, None, make).map(|(value, _)| value)
}

fn clip_from_file_checked(engine: &Engine, path: &Path) -> Result<(Arc<Clip>, bool), String> {
    let stored = clip_store(engine).map(|store| (&STORED_CLIPS, store));
    kept_stored(engine, clips(), path, stored, |dom| Clip::find(&FileTree(dom), dom.root_ref()))
}

fn clips() -> &'static Kept<Clip> {
    static CLIPS: std::sync::OnceLock<Kept<Clip>> = std::sync::OnceLock::new();
    CLIPS.get_or_init(Default::default)
}

/// Decodes a downloaded clip into [`clips`] on the thread that downloaded it. (One whose file notes something is not kept: the
/// engine reads it again and warns.)
fn prepare_clip(engine: &Engine) -> crate::fetches::Prepare {
    let store = clip_store(engine);
    Box::new(move |path| {
        let stored = store.map(|store| (&STORED_CLIPS, store));
        let _ = kept_made(clips(), path, stored, |dom| Clip::find(&FileTree(dom), dom.root_ref()));
    })
}

/// Decoded clips as the clip store keeps them ([`clip_store`])
const STORED_CLIPS: Stored<Clip> = Stored { read: super::kept_clip::read, write: super::kept_clip::write, key: stored_clip_key };

/// The clip store's key of the clip decoded from an animation file's `bytes` (the store is the decoding code's own:
/// [`clip_store`])
fn stored_clip_key(bytes: &[u8]) -> crate::lua::modules::store::EntryKey {
    use crate::lua::modules::store;
    let mut material = Vec::with_capacity(bytes.len() + 64);
    material.extend_from_slice(b"r-engine animation clip\0");
    material.extend_from_slice(bytes);
    store::EntryKey { kind: store::KIND_CLIP, hash: store::sha256(&material), source_len: bytes.len() as u64 }
}

/// The store decoded clips are kept in: `<state dir>/clip-store`, one per decoding code ([`clip_identity`])
fn clip_store(engine: &Engine) -> Option<Arc<crate::lua::modules::store::Store>> {
    let state = crate::try_state_dir(&engine.options.repo).ok()?;
    crate::lua::modules::store::derived_store(&state, "clip-store", clip_identity::get())
}

/// [`clip_from_file_checked`] with the clips kept in `store`, decoded by `make` when it does not hold the file's (tests: a process's
/// first decode, and another process's read of what it stored)
#[doc(hidden)]
pub fn clip_from_file_stored(engine: &Engine, path: &Path, store: Arc<crate::lua::modules::store::Store>, make: impl FnOnce(&WeakDom) -> Result<Clip, String>) -> Result<Arc<Clip>, String> {
    kept_stored(engine, &Kept::default(), path, Some((&STORED_CLIPS, store)), make).map(|(clip, _)| clip)
}

/// `files` decoded as [`warm`] decodes them, into a cache of their own, and each one's clip there (tests)
#[doc(hidden)]
pub fn warmed(files: &[PathBuf]) -> Vec<Option<Arc<Clip>>> {
    let cache = Kept::default();
    warm_into(&cache, files, None);
    let kept = cache.lock().unwrap();
    files.iter().map(|path| kept.get(path).and_then(|(_, made)| made.as_ref().ok().cloned())).collect()
}

/// How often `threads` threads asking at once for `path`'s clip in one cache decode it, each decode taking a while (tests)
#[doc(hidden)]
pub fn decodes_at_once(path: &Path, threads: usize) -> usize {
    let cache: Kept<Clip> = Kept::default();
    let decodes = std::sync::atomic::AtomicUsize::new(0);
    let ready = std::sync::Barrier::new(threads);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                ready.wait();
                let made = kept_made(&cache, path, None, |dom| {
                    decodes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    Clip::find(&FileTree(dom), dom.root_ref())
                });
                assert!(made.is_ok_and(|(made, _)| made.is_ok()), "every thread gets the clip");
            });
        }
    });
    decodes.into_inner()
}

/// Isolated in its own leaf module, so a change of `OUT_DIR/clip_identity.rs` rebuilds one small codegen unit
mod clip_identity {
    const DIGEST: &str = include!(concat!(env!("OUT_DIR"), "/clip_identity.rs"));

    #[inline(never)]
    pub(super) fn get() -> &'static str {
        std::hint::black_box(DIGEST)
    }
}

/// The KeyframeSequence in model file `path` as a plan to make it of (converted once per process
/// while the file is unchanged); of a CurveAnimation, the sequence made of it
/// ([`super::curve_clip::sequence`]).
#[doc(hidden)]
pub fn sequence_from_file(engine: &Engine, path: &Path) -> Result<Arc<ModelPlan>, String> {
    static SEQUENCES: std::sync::OnceLock<Kept<ModelPlan>> = std::sync::OnceLock::new();
    kept(engine, SEQUENCES.get_or_init(Default::default), path, |dom| {
        let (node, curve) = clip::clip_node(&FileTree(dom), dom.root_ref())?;
        if curve {
            let (made, sequence) = super::curve_clip::sequence(&FileTree(dom), node);
            return Ok(ModelPlan::new(&engine.reflection, &made, &[sequence]));
        }
        Ok(ModelPlan::new(&engine.reflection, dom, &[node]))
    })
}

/// The clip in model file `path`, a KeyframeSequence or a CurveAnimation, as a plan to make it of.
#[doc(hidden)]
pub fn animation_clip_from_file(engine: &Engine, path: &Path) -> Result<Arc<ModelPlan>, String> {
    static CLIPS: std::sync::OnceLock<Kept<ModelPlan>> = std::sync::OnceLock::new();
    kept(engine, CLIPS.get_or_init(Default::default), path, |dom| {
        let (node, _) = clip::clip_node(&FileTree(dom), dom.root_ref())?;
        Ok(ModelPlan::new(&engine.reflection, dom, &[node]))
    })
}

/// Where an AnimationId's keyframes are.
#[doc(hidden)]
pub enum Found {
    /// Nothing to load: an empty id, or loading is off
    Nothing,
    /// A clip registered in this engine
    Registered(InstanceId),
    /// An exact clip from a model holding one or more animations.
    Saved(Arc<models::Saved>),
    /// A model file (downloaded when it had to be)
    File(PathBuf),
    /// The model file of this name is on its way (a live engine: crate::fetches)
    Fetching(String),
}

/// Where the AnimationId `uri` resolves (the order above); Err when it could not load. (The files it
/// looks for are noted: files::note.) `again`: a download that failed is tried again (crate::fetches::Wanted).
#[doc(hidden)]
pub fn locate(engine: &Engine, uri: &str, again: bool) -> Result<Found, String> {
    let found = locate_unnoted(engine, uri, again);
    // (an id no client can read fails the same way every run, and so does one only the noted files could hold)
    let files_alone = engine.options.offline && reads_without_clip(uri);
    if !files_alone && found.as_ref().is_err_and(|error| !error.starts_with(content_id::INVALID)) {
        files::note_unchecked("an animation failed to load");
    }
    found
}

fn locate_unnoted(engine: &Engine, uri: &str, again: bool) -> Result<Found, String> {
    if uri.is_empty() {
        return Ok(Found::Nothing);
    }
    let slot = loader(engine);
    if let Some(found) = active_clip(engine, uri) {
        return found.map(Found::Registered);
    }
    let registered = slot.borrow().registered.get(uri.trim()).copied();
    if let Some(sequence) = registered {
        if engine.state.borrow().dom.get(sequence).is_none() {
            return Err(format!("{uri}: its registered KeyframeSequence was destroyed"));
        }
        return Ok(Found::Registered(sequence));
    }
    // (an id a client cannot read raises its error whether or not this engine loads files: content_id::animation)
    let id = content_id::animation(uri)?;
    let Some(loading) = crate::fetches::loading(engine) else { return Ok(Found::Nothing) };
    let Some(id) = id else { return Err(format!("{uri}: names no asset")) };
    if let Some(found) = local_clip(engine, &loading, id)? {
        return Ok(found);
    }
    let cache = crate::state_dir(&engine.options.repo).join("animations");
    let cached = cache.join(format!("{id}.rbxm"));
    files::note(&cached);
    if !loading.download || engine.options.offline && reads_without_clip(uri) {
        if files::is_file(&cached) {
            return Ok(Found::File(cached));
        }
        return Err(format!("{uri}: not in {} or the --animations sources", cache.display()));
    }
    let wanted = Wanted { uri, asset: AssetRef::latest(id), cached: &cached, cache: &cache, again, fresh: false };
    Ok(match crate::fetches::have(engine, &wanted, || Some(prepare_clip(engine)))? {
        Have::Here => Found::File(cached),
        Have::Fetching => {
            // (the wait a client's first fetch takes counts from here: [`arrival`])
            arrival(engine, uri);
            Found::Fetching(crate::fetches::name_of(&cached))
        }
    })
}

/// A bare ContentId has no class. Only send it to the animation decoder when we have a local clip for it.
#[doc(hidden)]
pub fn known_animation(engine: &Engine, uri: &str) -> bool {
    if is_registered(engine, uri) {
        return true;
    }
    let Ok(Some(id)) = content_id::animation(uri) else { return false };
    let Some(loading) = crate::fetches::loading(engine) else { return false };
    if !matches!(local_clip(engine, &loading, id), Ok(None)) {
        return true;
    }
    let state = crate::state_dir(&engine.options.repo);
    let cached = state.join("animations").join(format!("{id}.rbxm"));
    files::note(&cached);
    // Animation ids accept suffixes that a bare content request rejects.
    // Either way the clip is invisible until its recorded arrival.
    let direct = content_id::asset(uri).map(|asset| state.join("content").join(asset.file_stem()));
    crate::fetches::available(engine, &cached, direct.as_deref())
}

/// The caller supplied this clip explicitly. The download cache, possibly warmed
/// by another side of a loopback session, never exempts a server from validation.
#[doc(hidden)]
pub fn supplied_clip(engine: &Engine, id: u64) -> bool {
    crate::fetches::loading(engine).is_some_and(|loading| matches!(local_clip(engine, &loading, id), Ok(Some(_))))
}

fn local_clip(engine: &Engine, loading: &Loading, id: u64) -> Result<Option<Found>, String> {
    for directory in &loading.directories {
        if directory.extension().is_some_and(|ext| ["rbxm", "rbxmx", "rbx", "json"].iter().any(|known| ext == *known)) && !directory.is_dir() {
            if let Some(saved) = models::find(engine, directory, id)? {
                return Ok(Some(Found::Saved(saved)));
            }
            continue;
        }
        for extension in ["rbxm", "rbxmx", "rbx"] {
            let file = directory.join(format!("{id}.{extension}"));
            files::note(&file);
            if files::is_file(&file) {
                return Ok(Some(Found::File(file)));
            }
        }
        if let Some(file) = models::cached(directory, id) {
            return Ok(Some(Found::File(file)));
        }
    }
    Ok(None)
}

pub use r_engine_engine::fetches::on_its_way;

/// What stands for the content of `root` and its descendants: their classes, names, stored properties, attributes and
/// tags, in order. Two instances built the same way have the same; a property that holds an instance counts as set,
/// whichever instance it is, an attribute that does as that instance's number in this walk, or as a handle of none when it is
/// outside. Text counts byte by byte: a curve's keys are text that is no UTF-8 (registered_clip_ids.luau).
fn digest(state: &crate::State, reflection: &crate::Reflection, root: InstanceId) -> u128 {
    use std::{fmt::Write, hash::Hasher};
    let (mut first, mut second) = (std::collections::hash_map::DefaultHasher::new(), rustc_hash::FxHasher::default());
    let mut text = String::new();
    // (numbered once, when the first attribute that holds an instance turns up)
    let mut places = None;
    let mut put = |text: &mut String, value: &crate::value::Value| {
        let _ = match value {
            crate::value::Value::String(bytes) => write!(text, "\"{}\";", bytes.as_bytes().escape_ascii()),
            crate::value::Value::Instance(target) => match places.get_or_insert_with(|| crate::instance::places(state, root, |_| true)).get(target) {
                Some(place) => write!(text, "instance {place};"),
                None => write!(text, "{:?};", crate::value::Value::NoInstance),
            },
            value => write!(text, "{value:?};"),
        };
    };
    let mut stack = vec![(root, 0u32)];
    while let Some((id, depth)) = stack.pop() {
        let instance = state.dom.at(id);
        text.clear();
        let _ = write!(text, "{depth}|{}|\"{}\"|", reflection.class(instance.class).name, instance.name.as_bytes().escape_ascii());
        for entry in instance.props().iter() {
            let _ = write!(text, "{}=", entry.0);
            match entry.1.as_instance() {
                Some(_) => text.push_str("instance;"),
                None => put(&mut text, entry.1),
            }
        }
        text.push('|');
        for (name, value) in instance.cold().attributes.iter() {
            let _ = write!(text, "{:?}=", name);
            put(&mut text, value);
        }
        text.push('|');
        for tag in instance.cold().tags.iter() {
            let _ = write!(text, "\"{}\",", tag.as_bytes().escape_ascii());
        }
        first.write(text.as_bytes());
        second.write(text.as_bytes());
        stack.extend(instance.children.iter().rev().map(|&child| (child, depth + 1)));
    }
    (first.finish() as u128) << 64 | second.finish() as u128
}

/// The number of an `active://N` id: None for an id of another kind, Err for one that is not a whole number
/// (measured: "active://x", "active://-1" and "active://" raise this from LoadAnimation).
fn active_number(uri: &str) -> Option<Result<usize, String>> {
    let digits = uri.trim().strip_prefix("active://")?;
    Some(match digits.parse::<usize>() {
        Ok(number) if digits.bytes().all(|byte| byte.is_ascii_digit()) => Ok(number),
        _ => Err("Invalid 'active' animation format: it should be active://ID".to_string()),
    })
}

fn unknown_active(uri: &str) -> String {
    format!("Unknown 'active' animation: '{}'", uri.trim())
}

/// The clip an `active://N` id plays: the instance AnimationClipProvider:RegisterActiveAnimationClip registered as
/// number N, a CurveAnimation or a KeyframeSequence. None for an id of another kind; Err is what LoadAnimation and
/// GetAnimationClipAsync raise. Measured in Studio 0.747: the two providers count their active ids apart and a
/// track looks only here, so the id KeyframeSequenceProvider:RegisterActiveKeyframeSequence returned plays the
/// AnimationClipProvider's clip of that number, or raises when there is none.
#[doc(hidden)]
pub fn active_clip(engine: &Engine, uri: &str) -> Option<Result<InstanceId, String>> {
    Some(active_number(uri)?.and_then(|number| loader(engine).borrow().active_clips.get(number).copied().ok_or_else(|| unknown_active(uri))))
}

/// The same in KeyframeSequenceProvider's own list (GetKeyframeSequenceAsync).
#[doc(hidden)]
pub fn active_sequence(engine: &Engine, uri: &str) -> Option<Result<InstanceId, String>> {
    Some(active_number(uri)?.and_then(|number| loader(engine).borrow().active_sequences.get(number).copied().ok_or_else(|| unknown_active(uri))))
}

/// KeyframeSequenceProvider:RegisterKeyframeSequence and AnimationClipProvider:RegisterAnimationClip: the id of
/// `instance`, a CurveAnimation (`curve` Some(true)), a KeyframeSequence (Some(false)) or something that is no clip
/// (None; the first of the two takes one). Measured in Studio 0.747: the id stands for the content. Registering the
/// same clip again, a clone of it or another built the same way gives the same id, and a clip changed in any way (a
/// key, its name, an attribute) gives another; a track of the id plays the clip as it was when registered, whatever
/// became of the instance since. Studio's id is 32 hexadecimal digits of that content; here the ids count up, one
/// per content. The id of what is no clip plays nothing (a track of Length 0 that stays at 0 s).
///
/// GetKeyframeSequenceAsync and GetAnimationClipAsync give the clip as it was registered too (measured). So a clip is
/// kept here as data when it is registered (instance::KeptTree: its classes, names and stored properties, which
/// share what they hold with the instance's): no instance is made and no instance id or signal is used
/// when saving the tree (`registering_a_clip_makes_nothing_a_script_sees` times it). A clip that is not
/// Archivable is registered as what is no clip (measured: its track has Length 0, GetKeyframeSequenceAsync gives an
/// empty KeyframeSequence after raising once ([`sequence`]) and GetAnimationClipAsync never answers), and a
/// descendant that is not Archivable is left out of the copies.
#[doc(hidden)]
pub fn register(engine: &Engine, instance: InstanceId, curve: Option<bool>) -> String {
    register_with_snapshot(engine, instance, curve, |_| {})
}

/// Runs `on_new` only on a digest miss that produced an archivable clip snapshot.
#[doc(hidden)]
pub fn register_with_snapshot(engine: &Engine, instance: InstanceId, curve: Option<bool>, on_new: impl FnOnce(&crate::instance::KeptTree)) -> String {
    let slot = loader(engine);
    let state = engine.state.borrow();
    let kept = curve.and_then(|_| crate::instance::KeptTree::of(&state, instance));
    // (measured: two different sequences that are not Archivable get one id, which is not the id of a Part)
    let content = if curve.is_some() && kept.is_none() { 0 } else { digest(&state, &engine.reflection, instance) };
    if let Some(uri) = slot.borrow().digests.get(&content) {
        return uri.clone();
    }
    let clip = curve.filter(|_| kept.is_some()).map(|curve| Arc::new(Clip::of(&EngineTree { state: &state, reflection: &engine.reflection }, instance, curve)));
    drop(state);
    if let Some(tree) = &kept {
        on_new(tree);
    }
    let uri = {
        let mut loader = slot.borrow_mut();
        loader.next_registered += 1;
        let uri = format!("rbxtemp://{}", loader.next_registered);
        loader.registered.insert(uri.clone(), instance);
        loader.snapshots.insert(uri.clone(), clip);
        if let Some(kept) = kept {
            loader.kept.insert(uri.clone(), (content, kept));
        }
        loader.digests.insert(content, uri.clone());
        uri
    };
    engine.state.borrow_mut().dom.pin(instance);
    uri
}

/// Whether `uri` is the id of a registered instance that is no clip.
#[doc(hidden)]
pub fn no_clip(engine: &Engine, uri: &str) -> bool {
    matches!(loader(engine).borrow().snapshots.get(uri.trim()), Some(None))
}

/// GetKeyframeSequenceAsync's error for the id of what is no clip, the first time ([`sequence`]): Studio's text.
pub const NOT_VALID: &str = "KeyframeSequence loaded is not valid.";

/// GetAnimationClipAsync's error for an id that never answers ([`animation_clip`]).
pub const NEVER: &str = "never";

/// What an AnimationId plays ([`resolve`])
#[doc(hidden)]
pub enum Plays {
    Nothing,
    Clip(Arc<Clip>),
    /// The clip of the file of this name, which is on its way (crate::fetches)
    Fetching(String),
}

/// What the AnimationId `uri` plays: Nothing when there is nothing to load (an empty id, or loading
/// is off), Err when it could not load. `again`: as [`locate`]'s.
#[doc(hidden)]
pub fn resolve(engine: &Engine, uri: &str, again: bool) -> Result<Plays, String> {
    {
        let slot = loader(engine).borrow();
        if let Some(kept) = slot.snapshots.get(uri.trim()) {
            return Ok(kept.clone().map_or(Plays::Nothing, Plays::Clip));
        }
        if let Some(cached) = slot.resolved_files.get(uri) {
            return Ok(Plays::Clip(cached.clone()));
        }
    }
    match locate(engine, uri, again)? {
        Found::Nothing => Ok(Plays::Nothing),
        Found::Saved(saved) => Ok(Plays::Clip(saved.clip.clone())),
        Found::Fetching(file) => Ok(Plays::Fetching(file)),
        Found::Registered(registered) => {
            let state = engine.state.borrow();
            let tree = EngineTree { state: &state, reflection: &engine.reflection };
            Ok(Plays::Clip(Arc::new(Clip::of(&tree, registered, is_curve(engine, &state, registered)))))
        }
        Found::File(file) => {
            let (clip, clean) = clip_from_file_checked(engine, &file)?;
            if clean {
                loader(engine).borrow_mut().resolved_files.insert(uri.to_string(), clip.clone());
            }
            Ok(Plays::Clip(clip))
        }
    }
}

pub(crate) fn is_curve(engine: &Engine, state: &crate::State, clip: InstanceId) -> bool {
    state.dom.get(clip).is_some_and(|instance| engine.reflection.class(instance.class).name.as_ref() == "CurveAnimation")
}

/// Whether the registered clip `uri` names no longer has the content it was registered with.
#[doc(hidden)]
pub fn changed_since(engine: &Engine, uri: &str, registered: InstanceId) -> bool {
    let state = engine.state.borrow();
    if state.dom.get(registered).is_none() {
        return true;
    }
    let now = digest(&state, &engine.reflection, registered);
    loader(engine).borrow().kept.get(uri.trim()).is_some_and(|(then, _)| *then != now)
}

/// The copy one of the two Get...Async members gave of id `uri` before, if it did: each gives the same instance every time, also
/// after a script renamed, emptied or destroyed it, and the two members' copies are two, for a registered id and for an asset's (a
/// Studio 0.751 play test's client and server: studio_anim_provider_copies.luau). That an asset's id in any of its forms is one is
/// in captures of 0.747 (animation_clips.luau), except that leading zeroes distinguish copies (0.751, api_provider_spelling).
/// The Luau stubs ask first: a copy given before comes back without a yield.
#[doc(hidden)]
pub fn earlier_copy(engine: &Engine, uri: &str, sequences: bool) -> Option<InstanceId> {
    provider_copy(engine, uri, sequences).map(|(copy, _)| copy)
}

/// A provider's copy and whether its first response is still due in a playing client.
#[doc(hidden)]
pub fn provider_copy(engine: &Engine, uri: &str, sequences: bool) -> Option<(InstanceId, bool)> {
    let key = copy_key(engine, uri)?;
    let slot = loader(engine).borrow();
    let found = if sequences { &slot.sequence_copies } else { &slot.clip_copies }.get(&key).copied()?;
    let wait = !sequences && slot.pending_copies.get(&key).is_some_and(|request| request.clip);
    engine.state.borrow().dom.get(found).map(|_| (found, wait))
}

/// The copy of a registered clip that AnimationClipProvider has given out. Its tracks play that copy, so a script that writes to it,
/// empties it or destroys it changes what they show. KeyframeSequenceProvider's copy of the same clip isn't played, and neither is
/// the registered clip itself (studio_anim_provider_copies: plays). A KeyframeSequence that was loaded before its copy was asked for
/// keeps playing as registered, in later tracks too; a CurveAnimation plays the copy all the same ([`super::copy_given`];
/// studio_anim_sequence_edges: later).
#[doc(hidden)]
pub fn played_copy(engine: &Engine, uri: &str) -> Option<InstanceId> {
    played_copy_in(engine, &engine.state.borrow(), uri)
}

/// [`played_copy`], for a caller that holds the state
pub(crate) fn played_copy_in(engine: &Engine, state: &crate::State, uri: &str) -> Option<InstanceId> {
    let slot = loader(engine).borrow();
    if !slot.registered.contains_key(uri.trim()) || slot.loaded_as_registered.contains(uri.trim()) {
        return None;
    }
    slot.clip_copies.get(&copy_key(engine, uri)?).copied().filter(|&copy| state.dom.get(copy).is_some())
}

/// A track has loaded the KeyframeSequence registered as `uri` while no copy of it was given out ([`played_copy`]).
/// Returns true for the first track to prepare the stored sequence, including when a second
/// track in this same frame will still have to wait for the header.
#[doc(hidden)]
pub fn loaded_as_registered(engine: &Engine, uri: &str) -> bool {
    let mut slot = loader(engine).borrow_mut();
    let key = uri.trim();
    if !slot.registered.contains_key(key) || slot.loaded_as_registered.contains(key) {
        return false;
    }
    slot.loaded_as_registered.insert(key.to_string());
    !slot.loaded.contains(key) && !slot.clip_copies.contains_key(key)
}

/// Whether the clip's preparation has already been paid for. A pending preload counts here,
/// even while a new track is still waiting for its header.
#[doc(hidden)]
pub fn is_loaded(engine: &Engine, uri: &str) -> bool {
    let key = uri.trim();
    let slot = loader(engine).borrow();
    is_active(key) || (slot.loaded.contains(key) && !slot.pending_copies.get(key).is_some_and(|request| request.clip))
}

/// A playing client's first PreloadAsync prepares a registered sequence before its caller resumes.
/// The request belongs to the provider, so cancelling the caller cannot strand a waiting track.
#[doc(hidden)]
pub fn pending_preload(engine: &Engine, uri: &str) -> bool {
    let key = uri.trim();
    let mut slot = loader(engine).borrow_mut();
    if !matches!(slot.snapshots.get(key), Some(Some(clip)) if !clip.curve) {
        return false;
    }
    slot.pending_copies.entry(key.to_string()).or_default().preload = true;
    true
}

/// Registered clip deliveries lead, followed by callers as their last clip completes.
/// File downloads and the sequence and clip providers do not join this batch.
#[doc(hidden)]
pub fn preload_waiter(engine: &Engine, rank: usize, submitted: usize, sequence: u64) {
    loader(engine).borrow_mut().preload_waiters.push((rank, submitted, sequence));
}

#[doc(hidden)]
pub fn track_ready(engine: &Engine, uri: &str) -> bool {
    is_loaded(engine, uri) && !loader(engine).borrow().pending_copies.get(uri.trim()).is_some_and(|request| request.preload)
}

/// The first getter for a stored sequence in a playing client. After a clip lookup, the other
/// provider can still owe a separate sequence response. File, curve and preload waits are distinct.
#[doc(hidden)]
pub fn needs_provider_response(engine: &Engine, uri: &str, sequences: bool) -> bool {
    if !engine.options.studio || engine.options.server() || engine.options.edit_mode() {
        return false;
    }
    let slot = loader(engine).borrow();
    let key = uri.trim();
    if !matches!(slot.snapshots.get(key), Some(Some(clip)) if !clip.curve) {
        return false;
    }
    !is_loaded(engine, key) || (sequences && slot.clip_copies.contains_key(key) && !slot.loaded_as_registered.contains(key))
}

/// Before the first response a concurrent sequence request sees the same instance, still
/// empty. Dispatch pays the copy price once, regardless of how many callers wait or cancel.
#[doc(hidden)]
pub fn begin_sequence_copy(engine: &Engine, uri: &str) -> Option<InstanceId> {
    let key = uri.trim();
    let mut slot = loader(engine).borrow_mut();
    let (_, kept) = slot.kept.get(key)?;
    let mut state = engine.state.borrow_mut();
    let copy = crate::instance::create(&mut state, &engine.reflection, kept.nodes().first()?.class);
    let work: f64 = kept.nodes().iter().map(|node| crate::cost::cloned(&engine.reflection, node.class)).sum();
    state.sched.charge(work);
    crate::boundary::add_cost(work);
    slot.pending_copies.entry(key.to_string()).or_default().sequence = Some(copy);
    drop(state);
    drop(slot);
    Some(keep_copy(engine, key, true, copy))
}

#[doc(hidden)]
pub fn wait_for_clip(engine: &Engine, uri: &str) {
    loader(engine).borrow_mut().pending_copies.entry(uri.trim().to_string()).or_default().clip = true;
}

/// Complete outstanding providers at the next client frame start, before resuming their callers.
#[doc(hidden)]
pub fn finish_copies(engine: &Engine) -> bool {
    let Some(extension) = engine.extension::<super::AnimationExtension>() else { return false };
    let mut slot = extension.loader.borrow_mut();
    if !slot.preload_waiters.is_sorted() {
        slot.preload_waiters.sort_unstable();
        let order: Vec<_> = slot.preload_waiters.iter().map(|&(_, _, sequence)| sequence).collect();
        engine.state.borrow_mut().sched.order_frame_start(&order);
    }
    slot.preload_waiters.clear();
    if slot.pending_copies.is_empty() {
        return false;
    }
    slot.responses = std::mem::take(&mut slot.pending_copies);
    let mut state = engine.state.borrow_mut();
    for (key, request) in &slot.responses {
        if let Some(copy) = request.sequence && let Some((_, kept)) = slot.kept.get(key) {
            kept.fill_sequence(&mut state, &engine.reflection, copy);
        }
    }
    true
}

impl Loader {
    #[doc(hidden)]
    pub fn preload_responses(&self) -> impl Iterator<Item = &str> {
        self.responses.iter().filter(|(_, request)| request.preload).map(|(key, _)| key.as_str())
    }

    /// At frame start, a waiting track receives either provider's response. A track requested
    /// from a sequence response misses that same frame's PreAnimation. A clip copy is playable already.
    #[doc(hidden)]
    pub fn provider_responded(&self, uri: &str) -> bool {
        self.responses.contains_key(uri.trim())
    }

    #[doc(hidden)]
    pub fn ready_at_animation(&self, uri: &str) -> bool {
        self.responses.get(uri.trim()).is_none_or(|response| response.clip)
    }

    #[doc(hidden)]
    pub fn end_responses(&mut self) {
        self.responses.clear();
    }
}

/// A registered curve that has finished loading is available to AnimationClipProvider immediately,
/// even on its first request for a copy. A loaded KeyframeSequence still yields for that first copy
/// (Studio 0.751, animation_clips on the client and server).
#[doc(hidden)]
pub fn loaded_curve(engine: &Engine, uri: &str) -> bool {
    let slot = loader(engine).borrow();
    let key = uri.trim();
    slot.loaded.contains(key) && matches!(slot.snapshots.get(key), Some(Some(clip)) if clip.curve)
}

/// Whether `uri` is an id of AnimationClipProvider:RegisterActiveAnimationClip
#[doc(hidden)]
pub fn is_active(uri: &str) -> bool {
    uri.trim().starts_with("active://")
}

/// The clip registered as `uri` is loaded from now on ([`is_loaded`]).
#[doc(hidden)]
pub fn loaded(engine: &Engine, uri: &str) {
    let mut slot = loader(engine).borrow_mut();
    if slot.registered.contains_key(uri.trim()) && !slot.loaded.contains(uri.trim()) {
        slot.loaded.insert(uri.trim().to_string());
    }
}

/// What the copies are kept by: an asset's id (its forms are one asset), or an id this engine gave out as written; none for
/// text that names neither (no copy is kept of it).
fn copy_key(engine: &Engine, uri: &str) -> Option<String> {
    content_id::provider_key(uri).ok().or_else(|| is_registered(engine, uri).then(|| uri.trim().to_string()))
}

/// Keeps `copy` as the one [`earlier_copy`] returns for `uri` from now on (kept alive without script references).
#[doc(hidden)]
pub fn keep_copy(engine: &Engine, uri: &str, sequences: bool, copy: InstanceId) -> InstanceId {
    let Some(key) = copy_key(engine, uri) else { return copy };
    let mut slot = loader(engine).borrow_mut();
    if sequences { &mut slot.sequence_copies } else { &mut slot.clip_copies }.insert(key, copy);
    engine.state.borrow_mut().dom.pin(copy);
    copy
}

/// KeyframeSequenceProvider's copy of an asset's sequence, as of a registered one ([`copy_of_registered`]'s `bare`): its root
/// named "KeyframeSequence", without attributes or tags (measured, a 0.747 playing client and server: a Keyframe keeps its own;
/// animation_clips.luau).
#[doc(hidden)]
pub fn bare_root(engine: &Engine, copy: InstanceId) -> InstanceId {
    let mut state = engine.state.borrow_mut();
    let target = state.dom.at_mut(copy);
    target.set_props(target.props().copied_without(crate::K::Name as crate::NameId));
    target.set_attributes(Default::default());
    target.set_tags(Default::default());
    state.dom.refresh_name(&engine.reflection, copy);
    copy
}

/// Whether `uri` is an id this engine gave out: a registered clip's, or an `active://` one.
#[doc(hidden)]
pub fn is_registered(engine: &Engine, uri: &str) -> bool {
    uri.trim().starts_with("active://") || loader(engine).borrow().registered.contains_key(uri.trim())
}

/// Whether `uri` names the asset of a default character's mood (world/character_mood.rs), which every client with such a character
/// plays: a track of it reads the same without its clip (Length 0, Looped false), so a run that cannot load it says nothing, and
/// one that is offline does not start the worker for it.
#[doc(hidden)]
pub fn reads_without_clip(uri: &str) -> bool {
    content_id::animation(uri).ok().flatten().is_some_and(crate::world::character_mood::is_default)
}

/// When the animation asset `uri` arrives in this engine: its first request starts its fetch
/// ([`crate::cost::ANIMATION_FETCH`]); later requests share it (an id's forms are one asset, and every
/// form of one names its latest version: content_id::animation). One the session had loaded before the scripts started (the profile's
/// game.loadedAnimations) is here at once.
#[doc(hidden)]
pub fn arrival(engine: &Engine, uri: &str) -> f64 {
    let id = content_id::animation(uri).ok().flatten();
    let loaded = id.is_some_and(|id| engine.options.profile.game.loaded_animations.as_ref().is_some_and(|ids| ids.contains(&id)));
    let key = id.map_or_else(|| uri.trim().to_string(), |id| id.to_string());
    let now = engine.state.borrow().sched.now;
    let wait = if loaded { 0.0 } else { crate::cost::ANIMATION_FETCH };
    *loader(engine).borrow_mut().fetches.entry(key).or_insert(now + wait)
}

/// What ContentProvider:PreloadAsync makes of the AnimationId `uri`: whether the first fetch takes time, and whether
/// the clip loaded. Use the same decoder and cache as the Animator: a file that cannot play is not a successful load.
/// Measured in Studio 0.747's client (2026-11-24): an id the Animator cannot read fails, so does one that names no
/// asset or one not found, and so does `rbxassetid://N#x`, whose track still loads.
/// `again`: as [`locate`]'s. While waiting, keep the receipt of the actual download.
#[doc(hidden)]
pub fn preloaded(engine: &Engine, uri: &str, again: bool) -> Result<(bool, bool), crate::fetches::Receipt> {
    let fetched = match resolve(engine, uri, again) {
        Ok(Plays::Fetching(name)) => return Err(crate::fetches::Receipt::pending(engine, &name)),
        Ok(Plays::Clip(_)) => !is_registered(engine, uri),
        Ok(Plays::Nothing) | Err(_) => return Ok((false, false)),
    };
    loaded(engine, uri);
    Ok((fetched, !uri.contains('#')))
}

/// Whether the AnimationId `uri` names a file that is on its way (the `...Async` members wait for it). `again`: as [`locate`]'s.
#[doc(hidden)]
pub fn fetching(engine: &Engine, uri: &str, again: bool) -> bool {
    !is_registered(engine, uri) && matches!(locate_unnoted(engine, uri, again), Ok(Found::Fetching(_)))
}

/// Whether `uri`'s failure is new to this engine (warn once).
#[doc(hidden)]
pub fn first_failure(engine: &Engine, uri: &str) -> bool {
    let mut loader = loader(engine).borrow_mut();
    if loader.warned.iter().any(|seen| seen == uri) {
        return false;
    }
    loader.warned.push(uri.to_string());
    true
}

/// Stops the download worker (a process that exits next: record::run::release).
pub fn stop(engine: &Engine) {
    crate::fetches::stop(engine);
}
