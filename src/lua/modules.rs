//! ModuleScript loading (port of `runtime/engine/modules.luau`): instance requires, Roblox
//! require-by-string (./, ../, @self, @game, @<Service>), per-script environments, Roblox-style
//! caching and cyclic-require errors. The chunk itself runs in the prelude's `Require` (so a module
//! may yield while loading); these are its Rust halves.

use std::rc::Rc;

use mlua::prelude::*;
use rustc_hash::FxHashMap;

use super::{instance_value, raw::instance_of_ud};
use crate::{Engine, InstanceId, K, NameId, dom::flags, value::Value};

#[doc(hidden)]
pub mod store {
    pub use r_engine_kinds::lua::modules::store::*;
    #[doc(hidden)]
    pub mod in_script;
    pub use crate::lua::modules::store::in_script::{set_deferred_flush, set_suppress_per_run_flush, derived_store, for_engine, flush_all_now, bjson_to_lua, bjson_to_json};
    #[allow(unused_imports)]
    pub(crate) use crate::lua::modules::store::in_script::serde_json_to_lua;
}

#[doc(hidden)]
pub mod aliases;

use store::StoredBytes;

#[doc(hidden)]
pub use r_engine_base::lua::modules::in_base;
#[doc(hidden)]
pub use r_engine_project::lua::modules::in_project;
#[doc(hidden)]
pub use r_engine_kinds::lua::modules::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::lua::modules::in_engine;
use in_base::KEEPING;
pub use in_base::keeping_between_runs;
use in_project::BATCH_FROZEN;
pub use in_project::is_batch_frozen;
pub(crate) use in_kinds::{JSON_RUNS_SOURCE, RecordKey};
use in_kinds::{STAMP_LOADS, holds_text, parse_bjson_cached};
pub use in_kinds::{FIELD_GLOBALS, ModuleRecords, Prefetch, compiler, engine_compiler, loadmodule_compiler};
#[doc(hidden)]
pub use in_kinds::{ChunkKey, FileRead, Text, digest_hash, engine_compiler_digest, load_file};
pub(crate) use in_engine::note_read;
use in_engine::chunk_outcome;
pub use in_engine::interprets_scripts;
/// What a require of a module that is loading in the chain of loads now running raises
#[doc(hidden)]
pub const RECURSIVE: &str = "Requested module was required recursively";
/// What a require of a path raises where no Luau function called require (`coroutine.create(require)`): measured, a 0.747 playing
/// client, tools/parity/probes/script_env.luau
#[doc(hidden)]
pub const NO_LUAU_CALLER: &str = "require must be called by a Luau function in this context (e.g. function() require(...) end)";

/// The VM a script runs in (lua/vms.rs): the game's, the Studio VM, or an Actor's ([`vm_key`]). Each has its own `_G` and its own
/// copy of every module it requires.
pub use super::vms::{Vm, vm_key};

/// The files this thread loaded without opening them, by their stamp ([`load_file`]).
pub fn stamp_loads() -> u64 {
    STAMP_LOADS.with(std::cell::Cell::get)
}

/// A source text's 64-bit hash, by which a VM matches the texts it compiled ([`ChunkKey`]): the first eight bytes of the
/// text's SHA-256. The module store's key of a text's bytecode holds that digest, so a file read through the store is
/// hashed once for both ([`compile_std_keyed`]), and the process's kept sources keep it with the text ([`Kept`]): a later
/// VM, or a batch's later job, hashes none of the files an earlier one read.
fn text_hash(source: &[u8]) -> u64 {
    if crate::testing::on() {
        TEXT_HASHES.with(|count| count.set(count.get() + 1));
    }
    digest_hash(&store::sha256(source))
}

thread_local! {
    /// How many texts this thread hashed for a chunk key alone ([`text_hash`]: not with a read, from the store's key)
    pub static TEXT_HASHES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// A text's standard bytecode, from the module store or compiled now and put there, and the text's hash ([`text_hash`],
/// taken from the store's key of it)
fn compile_std_keyed(store: Option<&store::Store>, source: &[u8]) -> (Option<StoredBytes>, u64) {
    let key = store::key_for(store::KIND_STD_BYTECODE, source);
    let hash = digest_hash(&key.hash);
    if let Some(found) = store.and_then(|s| s.get(&key)) {
        crate::profiler::caches::hit(crate::profiler::caches::Cache::Bytecode);
        return (Some(found), hash);
    }
    let Ok(compiled) = compiler().compile(source) else { return (None, hash) };
    let arc: std::sync::Arc<[u8]> = std::sync::Arc::from(compiled.into_boxed_slice());
    if let Some(store) = store {
        store.put(key, arc.clone());
    }
    (Some(StoredBytes::owned(arc)), hash)
}

/// Uses `prefetch` for this engine's requires.
pub fn use_prefetch(engine: &Engine, prefetch: std::sync::Arc<Prefetch>) {
    engine.modules.borrow_mut().prefetch = Some(prefetch);
}

/// A file's bytes: prefetched when they are ready, from the process's compiled sources when it
/// keeps them ([`reuse_compiled_modules`]), else read now. When `compile_bytecode` is false, a
/// cache miss skips compiling standard `require` bytecode (used by JSON reads and `--native`
/// `debug.loadmodule`, which compiles with its own mutable-sandbox compiler).
fn read_file_opts(engine: &Engine, path: &str, compile_bytecode: bool) -> std::io::Result<(std::sync::Arc<[u8]>, Option<StoredBytes>)> {
    let read = read_file_hashed(engine, path, compile_bytecode, true)?;
    read_bytes(path, read)
}

/// A read's text and bytecode, for a caller that takes the bytes: a file's text that is not held is read now, and when
/// the file no longer holds the text its bytecode was of (edited since), the file is read as it is, a new source
fn read_bytes(path: &str, read: FileRead) -> std::io::Result<(std::sync::Arc<[u8]>, Option<StoredBytes>)> {
    match read.text.bytes() {
        Some(bytes) => Ok((bytes, read.bytecode)),
        None => {
            let bytes = std::fs::read(path)?;
            crate::files::count_source_read(bytes.len());
            Ok((std::sync::Arc::from(bytes.into_boxed_slice()), None))
        }
    }
}

/// A file's read ([`FileRead`]): prefetched, from the process's compiled sources, else read now ([`load_file`]), with
/// the text's hash ([`text_hash`]) when the read took it: the module store's key of the text's bytecode holds it, and
/// the process's kept sources keep it with the text. `want_text`: the caller takes the text's bytes ([`read_bytes`]);
/// a require does not, and a Luau file with bytecode is then not held, or not even read.
#[doc(hidden)]
pub fn read_file_hashed(engine: &Engine, path: &str, compile_bytecode: bool, want_text: bool) -> std::io::Result<FileRead> {
    let lua_source = path.ends_with(".lua") || path.ends_with(".luau");
    if lua_source
        && compile_bytecode
        && !holds_text(want_text)
        && let Some((source_len, digest, bytecode)) = crate::boot_pack::lookup_luau(path)
    {
        crate::files::note(std::path::Path::new(path));
        crate::profiler::caches::hit(crate::profiler::caches::Cache::Bytecode);
        STAMP_LOADS.with(|count| count.set(count.get() + 1));
        let text = Text::File(crate::files::FileText::deferred(path, source_len, digest));
        return Ok(FileRead { text, bytecode: Some(bytecode), hash: Some(digest_hash(&digest)), stamp: None, settled: true });
    }
    let prefetch = engine.modules.borrow().prefetch.clone();
    if let Some(taken) = prefetch.and_then(|prefetch| prefetch.take(path)) {
        let file_path = std::path::Path::new(path);
        crate::files::note(file_path);
        crate::files::note_strict_source(file_path, taken.stamp);
        return Ok(taken);
    }
    if let Some(compiled) = COMPILED.get() {
        let disk = store::for_engine(engine);
        return compiled.read_with_store(path, compile_bytecode, want_text, disk.as_deref());
    }
    let file_path = std::path::Path::new(path);
    crate::files::note(file_path);
    let lua_source = path.ends_with(".lua") || path.ends_with(".luau");
    // (the text's bytecode from the store, when it is there: a text without it is compiled when its chunk loads)
    let disk = if compile_bytecode && lua_source { store::for_engine(engine) } else { None };
    let read = load_file(path, lua_source, compile_bytecode, false, holds_text(want_text), disk.as_deref())?;
    crate::files::note_strict_source(file_path, read.stamp);
    Ok(read)
}

#[doc(hidden)]
pub fn read_file(engine: &Engine, path: &str) -> std::io::Result<(std::sync::Arc<[u8]>, Option<StoredBytes>)> {
    read_file_opts(engine, path, true)
}

/// Module sources and their bytecode kept by a process that runs many VMs (the render service,
/// serve.rs, or `r-engine run --batch`): a file that is in the state it was read in ([`Known`]) is
/// neither read nor compiled again.
#[doc(hidden)]
pub struct CompiledSources {
    #[doc(hidden)]
    pub entries: std::sync::RwLock<std::collections::HashMap<String, CompiledSource>>,
}

/// (the state of the file it was read in, the kept source, whether a lasting thread made it)
type CompiledSource = (Known, std::sync::Arc<Kept>, bool);

/// The state of a file a kept source was read in. A service, whose files are edited between its runs and during them,
/// takes a kept source for the file's content only by the file's whole stamp ([`crate::files::FileStamp`]: its volume
/// and id, its length, its modification time and its change time). The length and the modification time alone
/// ([`crate::files::Stamp`], what a query of the path gives) are the same after a same-length edit whose modification
/// time is put back, and after another file of that length and time is renamed into its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[doc(hidden)]
pub struct Known {
    /// What a query of the path gave before the read: compared first, without opening the file
    plain: crate::files::Stamp,
    /// The stamp the content was read under; None when the file moved during the read or the entry was made by a batch
    /// on frozen files, which takes no stamps
    full: Option<crate::files::FileStamp>,
    /// Whether `full` answers for the content from the read on ([`crate::files::StampedRead::settled`])
    settled: bool,
}

impl Known {
    /// Of a read made without looking at the file's stamps (a batch on frozen files): never the file's state later
    fn unchecked(len: u64) -> Known {
        Known { plain: crate::files::Stamp { len, modified: 0, directory: false }, full: None, settled: false }
    }

    fn of(plain: crate::files::Stamp, read: &FileRead) -> Known {
        Known { plain, full: read.stamp, settled: read.settled }
    }

    /// Whether the file at `path`, whose plain stamp is `plain` now, is in this state: the plain stamps agree, the
    /// read's stamp answered for the content, and the file's whole stamp now is that stamp. A stamp that was fresh when
    /// the file was read answers for nothing (a write within the same tick of the file system's clock leaves it as it
    /// is), so such a file is read again until a read finds its stamp settled.
    fn is_now(&self, path: &std::path::Path, plain: crate::files::Stamp) -> bool {
        self.plain == plain && self.settled && self.full.as_ref().is_some_and(crate::files::FileStamp::strict) && crate::files::file_stamp(path) == self.full
    }
}

/// A kept source: its text ([`Text`]: a Luau file with bytecode keeps no text, only where to read it), its standard
/// bytecode when it has one, and the text's hash ([`text_hash`]) once a read took it (with the bytecode, from the
/// store's key) or a require asked for it
#[doc(hidden)]
pub struct Kept {
    text: Text,
    bytecode: Option<StoredBytes>,
    hash: std::sync::OnceLock<u64>,
}

/// A kept source's hash, taken now when nothing took it before (once for the process: later reads find it)
fn kept_hash(entry: &Kept) -> u64 {
    *entry.hash.get_or_init(|| match &entry.text {
        Text::Held(bytes) => text_hash(bytes),
        Text::File(file) => digest_hash(file.digest()),
    })
}

/// What a read of a kept source gives ([`FileRead`]): a Luau file read to be compiled carries its text's hash
fn kept_read(entry: &Kept, hashed: bool) -> FileRead {
    FileRead { text: entry.text.clone(), bytecode: entry.bytecode.clone(), hash: if hashed { Some(kept_hash(entry)) } else { entry.hash.get().copied() }, stamp: None, settled: false }
}

/// A hash already known, as a kept source holds it
fn known_hash(hash: Option<u64>) -> std::sync::OnceLock<u64> {
    hash.map(std::sync::OnceLock::from).unwrap_or_default()
}

thread_local! {
    /// A thread that ends with its job ([`precompile`]'s): what it keeps sits in a heap that outlives
    /// it, so a lasting thread copies it to its own on first use
    static TRANSIENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A read as a kept source; `keeping`: its text (or the name of its file) copied to this thread's long-lived heap
/// (crate::alloc), away from the compiler's garbage.
fn kept(read: FileRead, keeping: bool) -> std::sync::Arc<Kept> {
    if !keeping {
        return std::sync::Arc::new(Kept { text: read.text, bytecode: read.bytecode, hash: known_hash(read.hash) });
    }
    crate::alloc::long_lived(|| {
        let text = match &read.text {
            Text::Held(bytes) => Text::Held(std::sync::Arc::from(&**bytes)),
            Text::File(file) => Text::File(file.copied()),
        };
        std::sync::Arc::new(Kept { text, bytecode: read.bytecode, hash: known_hash(read.hash) })
    })
}

static COMPILED: std::sync::OnceLock<CompiledSources> = std::sync::OnceLock::new();
/// Process-wide cache of `--native` `debug.loadmodule` bytecode (compiled with mutable sandbox globals)
/// so parallel `--batch` or `--service` workers compile each module from text once.
static LOADMODULE_COMPILED: std::sync::OnceLock<std::sync::RwLock<std::collections::HashMap<String, (crate::files::Stamp, std::sync::Arc<(std::sync::Arc<[u8]>, StoredBytes)>)>>> = std::sync::OnceLock::new();
/// Process-wide cache of parsed JSON modules shared across `--batch` or `--service` workers.
static JSON_CACHE: std::sync::OnceLock<std::sync::RwLock<std::collections::HashMap<String, (crate::files::Stamp, std::sync::Arc<serde_json::Value>)>>> = std::sync::OnceLock::new();
/// Process-wide cache of compact binary JSON payloads shared across `--batch` or `--service` workers.
static BJSON_CACHE: std::sync::OnceLock<std::sync::RwLock<std::collections::HashMap<String, (crate::files::Stamp, StoredBytes)>>> = std::sync::OnceLock::new();
/// Process-wide cache of determinism-patched module bytecode (`.vide.values`), keyed by path and raw source bytes.
#[doc(hidden)]
pub static PATCHED_BYTECODE: std::sync::OnceLock<
    std::sync::RwLock<FxHashMap<String, (std::sync::Arc<[u8]>, StoredBytes)>>,
> = std::sync::OnceLock::new();
/// Single-flight deduplication for cold bytecode compiles during `r-engine run --batch` so parallel
/// workers starting together compile each shared module once instead of N times simultaneously.
#[doc(hidden)]
pub struct SingleFlight<V> {
    #[doc(hidden)]
    pub inflight: std::sync::Mutex<FxHashMap<String, FlightSlot<V>>>,
}

/// One key's flight: its owner's result once it has one, and what its waiters wait on
#[doc(hidden)]
pub type FlightSlot<V> = std::sync::Arc<(std::sync::Mutex<Option<Result<V, String>>>, std::sync::Condvar)>;

/// What a waiter of a flight whose owner unwound before it had a result is answered with
#[doc(hidden)]
pub const FLIGHT_OWNER_UNWOUND: &str = "the thread that was reading this file panicked before it had a result";

/// A flight's owner: when it goes, with a result or unwinding from a panic in its work, the flight's waiters are
/// answered and the key is free again. Without it an owner that panicked left its waiters on the condition variable for
/// ever, and every later run of the key waiting behind them.
struct FlightOwner<'a, V> {
    flight: &'a SingleFlight<V>,
    key: &'a str,
    slot: FlightSlot<V>,
}

impl<V> Drop for FlightOwner<'_, V> {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.slot;
        {
            let mut result = lock.lock().unwrap_or_else(|e| e.into_inner());
            if result.is_none() {
                *result = Some(Err(FLIGHT_OWNER_UNWOUND.to_string()));
            }
        }
        cvar.notify_all();
        // (only this flight's own entry: a later owner of the key has another slot)
        let mut map = self.flight.inflight.lock().unwrap_or_else(|e| e.into_inner());
        if map.get(self.key).is_some_and(|current| std::sync::Arc::ptr_eq(current, &self.slot)) {
            map.remove(self.key);
        }
    }
}

impl<V: Clone> SingleFlight<V> {
    #[doc(hidden)]
    pub fn new() -> Self {
        Self { inflight: std::sync::Mutex::new(FxHashMap::default()) }
    }

    #[doc(hidden)]
    pub fn run(&self, key: &str, f: impl FnOnce() -> Result<V, String>) -> Result<V, String> {
        let (slot, owner) = {
            let mut map = self.inflight.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(existing) = map.get(key) {
                (existing.clone(), false)
            } else {
                let created: FlightSlot<V> = std::sync::Arc::new((std::sync::Mutex::new(None), std::sync::Condvar::new()));
                map.insert(key.to_string(), created.clone());
                (created, true)
            }
        };
        if owner {
            // (dropped at the end of this block or by a panic in `f`: either way the waiters wake and the key is freed)
            let owner = FlightOwner { flight: self, key, slot };
            let res = f();
            *owner.slot.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(res.clone());
            res
        } else {
            let (lock, cvar) = &*slot;
            let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            while guard.is_none() {
                guard = cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
            }
            guard.as_ref().unwrap().clone()
        }
    }
}

static COMPILED_FLIGHT: std::sync::OnceLock<SingleFlight<std::sync::Arc<Kept>>> = std::sync::OnceLock::new();
#[doc(hidden)]
pub static LOADMODULE_FLIGHT: std::sync::OnceLock<SingleFlight<StoredBytes>> = std::sync::OnceLock::new();

pub fn set_batch_frozen(frozen: bool) {
    BATCH_FROZEN.store(frozen, std::sync::atomic::Ordering::Relaxed);
}

impl CompiledSources {
    /// `path`'s source, its optional standard bytecode and its text's hash ([`FileRead`]), checked against the file now
    /// unless running inside a frozen one-shot `--batch` or a one-shot `--native` process that does not outlive its run.
    /// `want_text`: the caller takes the text's bytes (see [`load_file`]).
    fn read_with_store(&self, path: &str, compile_bytecode: bool, want_text: bool, disk: Option<&store::Store>) -> std::io::Result<FileRead> {
        let keeping = keeping_between_runs();
        self.read_as(path, compile_bytecode, want_text, disk, keeping, is_batch_frozen() || !keeping)
    }

    /// [`Self::read_with_store`] of a process that keeps its sources between runs (`keeping`) or not, and that answers
    /// from what it kept without a look at the file (`one_shot`: a batch on frozen files, a process that ends with its
    /// run) or only for a file in the state it was read in ([`Known`]: a service)
    #[doc(hidden)]
    pub fn read_as(&self, path: &str, compile_bytecode: bool, want_text: bool, disk: Option<&store::Store>, keeping: bool, one_shot: bool) -> std::io::Result<FileRead> {
        let lasting = !TRANSIENT.with(std::cell::Cell::get);
        let lua_source = path.ends_with(".lua") || path.ends_with(".luau");
        // (a Luau file read to be compiled: its require matches the text by its hash)
        let hashed = compile_bytecode && lua_source;
        // (an entry serves this read unless it is a Luau file's read without bytecode and the bytecode is wanted now)
        let serves = |entry: &Kept| !hashed || entry.bytecode.is_some();
        // (a kept text gets its bytecode, and with it the text's hash from the store's key of it)
        let upgraded = |entry: &Kept| -> std::io::Result<FileRead> {
            let source = entry.text.bytes().ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
            let (bytecode, hash) = compile_std_keyed(disk, &source);
            Ok(FileRead { text: entry.text.clone(), bytecode, hash: Some(hash), stamp: None, settled: false })
        };
        if one_shot {
            crate::files::note(std::path::Path::new(path));
            if let Some((_, entry, _)) = self.entries.read().ok().and_then(|entries| entries.get(path).cloned()) {
                if serves(&entry) {
                    crate::profiler::caches::hit(crate::profiler::caches::Cache::Bytecode);
                    return Ok(kept_read(&entry, hashed));
                }
            }
            let flight = COMPILED_FLIGHT.get_or_init(SingleFlight::new);
            let flight_key = if compile_bytecode { format!("c:{path}") } else { format!("r:{path}") };
            let entry = flight
                .run(&flight_key, || {
                    let read = match self.entries.read().ok().and_then(|entries| entries.get(path).cloned()) {
                        Some((_, existing, _)) if serves(&existing) => return Ok(existing),
                        Some((_, existing, _)) => upgraded(&existing).map_err(|e| e.to_string())?,
                        None => load_file(path, lua_source, compile_bytecode, true, holds_text(want_text), disk).map_err(|e| e.to_string())?,
                    };
                    let stamp = Known::unchecked(read.text.len() as u64);
                    let entry = kept(read, keeping);
                    if let Ok(mut entries) = self.entries.write() {
                        if keeping {
                            crate::alloc::long_lived(|| entries.insert(path.to_string(), (stamp, entry.clone(), lasting)));
                        } else {
                            entries.insert(path.to_string(), (stamp, entry.clone(), true));
                        }
                    }
                    Ok(entry)
                })
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
            return Ok(kept_read(&entry, hashed));
        }
        let file_path = std::path::Path::new(path);
        let stamp_opt = crate::files::stamp(file_path);
        crate::files::note_stamp(file_path, stamp_opt);
        let stamp = stamp_opt.ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
        if let Some((known, entry, home)) = self.entries.read().ok().and_then(|entries| entries.get(path).cloned()) {
            // (the file's whole stamp, not its length and modification time alone: [`Known`])
            if known.is_now(file_path, stamp) {
                crate::files::note_strict_source(file_path, known.full);
                if serves(&entry) {
                    crate::profiler::caches::hit(crate::profiler::caches::Cache::Bytecode);
                    let read = kept_read(&entry, hashed);
                    if lasting && !home {
                        let copy = kept(kept_read(&entry, false), true);
                        if let Ok(mut entries) = self.entries.write() {
                            crate::alloc::long_lived(|| entries.insert(path.to_string(), (known, copy, true)));
                        }
                    }
                    return Ok(read);
                }
                // Upgrade cached raw source with compiled standard bytecode.
                let read = upgraded(&entry)?;
                let upgraded = kept(read.clone(), true);
                if let Ok(mut entries) = self.entries.write() {
                    crate::alloc::long_lived(|| entries.insert(path.to_string(), (known, upgraded, lasting)));
                }
                return Ok(read);
            }
        }
        crate::profiler::caches::miss(crate::profiler::caches::Cache::Bytecode);
        let read = load_file(path, lua_source, compile_bytecode, true, holds_text(want_text), disk)?;
        crate::files::note_strict_source(file_path, read.stamp);
        let known = Known::of(stamp, &read);
        // (kept across runs: copied to the long-lived heap, away from the compiler's garbage)
        let entry = kept(read.clone(), true);
        if let Ok(mut entries) = self.entries.write() {
            crate::alloc::long_lived(|| entries.insert(path.to_string(), (known, entry, lasting)));
        }
        Ok(read)
    }

    fn read(&self, path: &str, compile_bytecode: bool) -> std::io::Result<(std::sync::Arc<[u8]>, Option<StoredBytes>)> {
        let disk = store::default_store();
        let read = self.read_with_store(path, compile_bytecode, true, disk.as_deref())?;
        read_bytes(path, read)
    }
}

/// For a process that runs many VMs one after another (the render service): module sources and
/// bytecode are kept between VMs ([`CompiledSources`]), and engines created afterwards load chunks
/// without compiling them to native code (`luau_codegen_compile` costs a one-shot story more than
/// it gains; the interpreter gives the same results).
pub fn reuse_compiled_modules() {
    share_compiled_modules();
    KEEPING.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// The process's compiled sources alone ([`CompiledSources`]), without what a service keeps between its runs (mount
/// listings, file stamps, model plans: [`keeping_between_runs`]): a loopback run's two sides compile each module once
pub fn share_compiled_modules() {
    let _ = COMPILED.set(CompiledSources { entries: std::sync::RwLock::new(Default::default()) });
    let _ = LOADMODULE_COMPILED.set(std::sync::RwLock::new(Default::default()));
    let _ = JSON_CACHE.set(std::sync::RwLock::new(Default::default()));
    let _ = BJSON_CACHE.set(std::sync::RwLock::new(Default::default()));
}

/// Reads and compiles `paths` into the process's compiled sources on other threads (those not
/// kept yet), while the caller goes on: what a run is expected to require.
pub fn precompile(paths: Vec<String>) {
    let Some(compiled) = COMPILED.get() else { return };
    let missing: Vec<String> = {
        let Ok(entries) = compiled.entries.read() else { return };
        paths.into_iter().filter(|path| !entries.contains_key(path)).collect()
    };
    if missing.is_empty() {
        return;
    }
    let disk = store::default_store();
    let _ = std::thread::Builder::new().name("r-engine-precompile".into()).spawn(move || {
        use rayon::prelude::*;
        let pool = rayon::ThreadPoolBuilder::new().num_threads(4).thread_name(|_| "r-engine-precompile".into()).start_handler(|_| TRANSIENT.with(|transient| transient.set(true)));
        let Ok(pool) = pool.build() else { return };
        pool.install(|| {
            missing.par_iter().for_each(|path| {
                if let Ok(read) = compiled.read_with_store(path, true, false, disk.as_deref())
                    && (path.ends_with(".json") || path.ends_with(".jsonc"))
                    && let Some(bytes) = read.text.bytes()
                {
                    let _ = parse_bjson_cached(disk.as_deref(), &bytes);
                }
            });
        });
        if let Some(disk) = disk {
            disk.flush();
        }
    });
}

/// [`precompile`] on the thread pool, returning when every file is read and compiled (`r-engine serve
/// --warm`): how many were read now.
pub fn precompile_now(paths: &[String]) -> usize {
    use rayon::prelude::*;
    let Some(compiled) = COMPILED.get() else { return 0 };
    let missing: Vec<&String> = {
        let Ok(entries) = compiled.entries.read() else { return 0 };
        paths.iter().filter(|path| !entries.contains_key(*path)).collect()
    };
    let disk = store::default_store();
    let count = missing.par_iter().filter(|path| compiled.read_with_store(path, true, false, disk.as_deref()).is_ok()).count();
    if let Some(disk) = disk {
        disk.flush();
    }
    count
}

/// Drops the kept sources and bytecode of module files that changed or are gone (a changed file is
/// read and compiled again on its next require; its old entry would be kept for nothing).
pub fn forget_stale_modules() {
    if let Some(compiled) = COMPILED.get() {
        if let Ok(mut entries) = compiled.entries.write() {
            let before = entries.len();
            entries.retain(|path, (known, _, _)| {
                let file = std::path::Path::new(path);
                crate::files::stamp(file).is_some_and(|plain| known.is_now(file, plain))
            });
            crate::profiler::caches::evicted(crate::profiler::caches::Cache::Bytecode, (before - entries.len()) as u64);
        }
    }
    if let Some(loadmodule) = LOADMODULE_COMPILED.get() {
        if let Ok(mut entries) = loadmodule.write() {
            entries.retain(|path, (stamp, _)| crate::files::stamp(std::path::Path::new(path)) == Some(*stamp));
        }
    }
    if let Some(json) = JSON_CACHE.get() {
        if let Ok(mut entries) = json.write() {
            entries.retain(|path, (stamp, _)| crate::files::stamp(std::path::Path::new(path)) == Some(*stamp));
        }
    }
    if let Some(bjson) = BJSON_CACHE.get() {
        if let Ok(mut entries) = bjson.write() {
            entries.retain(|path, (stamp, _)| crate::files::stamp(std::path::Path::new(path)) == Some(*stamp));
        }
    }
    store::flush_all();
}

/// Clears process-wide compiled source, bytecode, and JSON caches before a single-session standby
/// process parks; later requires reload transparently from the disk module store or recompile.
#[doc(hidden)]
pub fn clear_standby_caches() {
    if let Some(compiled) = COMPILED.get()
        && let Ok(mut entries) = compiled.entries.write()
    {
        entries.clear();
        entries.shrink_to_fit();
    }
    if let Some(loadmodule) = LOADMODULE_COMPILED.get()
        && let Ok(mut entries) = loadmodule.write()
    {
        entries.clear();
        entries.shrink_to_fit();
    }
    if let Some(json) = JSON_CACHE.get()
        && let Ok(mut entries) = json.write()
    {
        entries.clear();
        entries.shrink_to_fit();
    }
    if let Some(bjson) = BJSON_CACHE.get()
        && let Ok(mut entries) = bjson.write()
    {
        entries.clear();
        entries.shrink_to_fit();
    }
    if let Some(patched) = PATCHED_BYTECODE.get()
        && let Ok(mut entries) = patched.write()
    {
        entries.clear();
        entries.shrink_to_fit();
    }
    if let Ok(mut kept) = ENGINE_BYTECODE.lock() {
        kept.clear();
        kept.shrink_to_fit();
    }
    if let Ok(mut kept) = TINY_ENGINE_BYTECODE.lock() {
        kept.clear();
        kept.shrink_to_fit();
    }
}

#[doc(hidden)]
pub fn kept_loadmodule_bytecode(engine: &Engine, script: InstanceId, source: &[u8]) -> Option<StoredBytes> {
    let cache = LOADMODULE_COMPILED.get()?;
    let path = engine.state.borrow().dom.at(script).source_path().cloned()?;
    let entries = cache.read().ok()?;
    let (_, entry) = entries.get(&*path)?;
    (&*entry.0 == source).then(|| entry.1.clone())
}

#[doc(hidden)]
pub fn store_loadmodule_bytecode(engine: &Engine, script: InstanceId, source: &[u8], bytecode: StoredBytes) {
    let Some(cache) = LOADMODULE_COMPILED.get() else { return };
    let Some(path) = engine.state.borrow().dom.at(script).source_path().cloned() else { return };
    let Some(stamp) = crate::files::stamp(std::path::Path::new(&*path)) else { return };
    let entry = crate::alloc::long_lived(|| std::sync::Arc::new((std::sync::Arc::from(source), bytecode)));
    if let Ok(mut entries) = cache.write() {
        crate::alloc::long_lived(|| entries.insert(path.to_string(), (stamp, entry)));
    }
}

/// The process's bytecode of `script`'s file when it was compiled from exactly `source` ([`reuse_compiled_modules`]): a
/// loopback run's client copy of a module the server had read already carries its text, not a read of its own
#[doc(hidden)]
pub fn kept_bytecode(engine: &Engine, script: InstanceId, source: &[u8]) -> Option<StoredBytes> {
    let compiled = COMPILED.get()?;
    let path = engine.state.borrow().dom.at(script).source_path().cloned()?;
    let entries = compiled.entries.read().ok()?;
    let (_, entry, _) = entries.get(&*path)?;
    entry.text.is(source).then(|| entry.bytecode.clone()).flatten()
}

/// The bytecode of the text of `file` (a module's pinned file: [`crate::dom::ScriptSource::pinned_file`]), from the
/// process's kept sources or the module store, by the text's digest: an Actor's VM or a loopback run's other side
/// loads a module another VM required without the text being read
#[doc(hidden)]
pub fn file_bytecode(engine: &Engine, file: &crate::files::FileText) -> Option<StoredBytes> {
    if let Some(pinned) = engine.modules.borrow().pinned_bytecode.get(file.digest()) {
        return Some(pinned.clone());
    }
    if let Some(compiled) = COMPILED.get() {
        let kept = compiled.entries.read().ok().and_then(|entries| entries.get(file.path()).map(|(_, entry, _)| entry.clone()));
        if let Some(entry) = kept {
            if let (Text::File(kept), Some(bytecode)) = (&entry.text, &entry.bytecode) {
                if kept.digest() == file.digest() && kept.len() == file.len() {
                    return Some(bytecode.clone());
                }
            }
        }
    }
    let key = store::EntryKey { kind: store::KIND_STD_BYTECODE, hash: *file.digest(), source_len: file.len() as u64 };
    store::for_engine(engine)?.get(&key)
}

/// A file's bytes, through the process's compiled sources when it keeps them ([`reuse_compiled_modules`]): a loopback
/// run's harness, which both sides load, then compiles once ([`kept_bytecode`])
pub fn read_kept(path: &str) -> std::io::Result<Vec<u8>> {
    match COMPILED.get() {
        Some(compiled) => compiled.read(path, true).map(|(bytes, _)| bytes.to_vec()),
        None => std::fs::read(path),
    }
}

/// Whether [`reuse_compiled_modules`] is on.
pub fn reusing_compiled_modules() -> bool {
    COMPILED.get().is_some()
}

/// Defers native compilation of module chunks (the native app's engine worker, which compiles
/// them while it waits for commands): loading a chunk then skips `luau_codegen_compile`, the
/// largest part of a story's first mount, and its functions run in the interpreter until
/// [`compile_deferred`] compiles the chunk (native and interpreted execution behave the same;
/// functions entered later run natively).
pub fn defer_codegen(engine: &Engine) {
    engine.modules.borrow_mut().deferred.get_or_insert_with(Default::default);
}

/// Loads this engine's module chunks without native code generation, for good (`r-engine record` /
/// `r-engine run`: compiling a game's hundreds of modules to native code cost a recording ~1.2 s of its
/// ~1.5 s module loading and its frames ran no faster; the interpreter gives the same results).
pub fn interpret_modules(engine: &Engine) {
    engine.modules.borrow_mut().interpreted = true;
}

/// Loads every chunk of this VM, from now on, without native code generation: the engine's prelude,
/// services and Vector3 as well as module chunks (a render service makes a VM per render: compiling
/// those to native code at every VM start was most of the start; the interpreter gives the same
/// results). Call before the project mounts.
pub fn interpret_all(lua: &Lua, engine: &Engine) {
    {
        let mut modules = engine.modules.borrow_mut();
        modules.interpreted = true;
        modules.interpret_all = true;
    }
    crate::scheduler::start_cold_tracking(lua, engine);
    #[cfg(feature = "jit")]
    {
        lua.enable_jit(false);
        let _ = set_work_clocked(lua, engine, false);
    }
    #[cfg(not(feature = "jit"))]
    let _ = lua;
}

/// In a VM that interprets everything ([`interpret_all`]), compiles a script module's functions to x86-64 once they are
/// hot all the same, as [`interpret_modules`]' VMs do: the work-clocked code counts what the interpreter counts, so the
/// work clock and every result stay the interpreter's (docs/engine.md "Which VM compiles to native code"). The engine's
/// own Luau and every other chunk stay interpreted, and nothing compiles when the VM starts. Call after
/// [`interpret_all`], before Engine.Start; `R_ENGINE_DISABLE_WORK_JIT=1` leaves the VM as [`interpret_all`] alone has it.
pub fn jit_scripts(engine: &Engine) {
    engine.modules.borrow_mut().script_jit = true;
}

/// Whether this engine's script modules compile to work-clocked native code once hot: [`jit_scripts`], or a VM that
/// interprets modules but not everything ([`interpret_modules`]), unless `R_ENGINE_DISABLE_WORK_JIT=1`
#[cfg(feature = "jit")]
#[doc(hidden)]
pub fn work_jit(engine: &Engine) -> bool {
    let modules = engine.modules.borrow();
    modules.interpreted && (!modules.interpret_all || modules.script_jit) && !work_jit_disabled()
        && unsafe { mlua::ffi::luau_codegen_supported() } != 0
}

/// [`interpret_all`] for an engine whose VM has not started yet: Engine.Start loads the engine's own Luau interpreted too (a
/// loopback run's server: the engine's Luau is not charged to scripts, so it changes no output)
pub fn interpret_all_from_start(engine: &Engine) {
    let mut modules = engine.modules.borrow_mut();
    modules.interpreted = true;
    modules.interpret_all = true;
}

/// Marks this engine as using on-demand tiered JIT so chunk loads leave eager mlua JIT off.
pub fn use_tiered_jit(engine: &Engine) {
    engine.modules.borrow_mut().tiered_jit = true;
}

/// Records that `globals::start` has finished loading engine boot chunks: later engine chunk loads in
/// default mode temporarily arm on-demand tiered compilation instead of eager x86-64 codegen ([`with_tiered_load`]).
#[doc(hidden)]
pub fn finish_boot(engine: &Engine) {
    engine.modules.borrow_mut().boot_finished = true;
}

/// Keeps `state`, the main `lua_State*` of `lua`'s VM, for [`raw_state`].
#[cfg(feature = "jit")]
#[doc(hidden)]
pub fn set_raw_state(engine: &Engine, lua: &Lua, state: *mut mlua::ffi::lua_State) {
    engine.modules.borrow_mut().raw_state = Some((state, lua.weak()));
}

/// The kept main `lua_State*` when it is `lua`'s VM's ([`set_raw_state`]); None before `globals::start` or for another
/// VM, which then goes through `Lua::exec_raw`. (`Engine` is not `Send`, so this runs on the thread that owns both.)
#[cfg(feature = "jit")]
fn raw_state(lua: &Lua, engine: &Engine) -> Option<*mut mlua::ffi::lua_State> {
    let modules = engine.modules.borrow();
    let (state, owner) = modules.raw_state.as_ref()?;
    (*owner == lua.weak()).then_some(*state)
}

/// Sets whether newly loaded Luau protos arm for on-demand tiered native compilation.
#[cfg(feature = "jit")]
#[doc(hidden)]
pub fn set_tiered_load(lua: &Lua, engine: &Engine, enabled: bool) -> LuaResult<()> {
    unsafe extern "C" {
        fn luau_codegen_set_tiered_load(state: *mut mlua::ffi::lua_State, enabled: std::ffi::c_int);
    }
    let flag = std::ffi::c_int::from(enabled);
    if let Some(state) = raw_state(lua, engine) {
        // SAFETY: `state` is the main state of `lua`'s VM, alive while `lua` is (raw_state checked the VM);
        // tiered_on_load is a plain bool on `global_State`.
        unsafe { luau_codegen_set_tiered_load(state, flag) };
        return Ok(());
    }
    // SAFETY: `state` is the live Luau VM state; tiered_on_load is a plain boolean field on `global_State`.
    unsafe { lua.exec_raw::<()>((), |state| luau_codegen_set_tiered_load(state, flag)) }
}

/// Sets whether protos that tier up compile to work-clocked native code (patches/luau/37-work-clocked-codegen.patch):
/// a script's native code counts what the interpreter counts; the engine's own Luau compiles as before, uncounted.
#[cfg(feature = "jit")]
#[doc(hidden)]
pub fn set_work_clocked(lua: &Lua, engine: &Engine, enabled: bool) -> LuaResult<()> {
    unsafe extern "C" {
        fn luau_codegen_set_work_clocked(state: *mut mlua::ffi::lua_State, enabled: std::ffi::c_int);
    }
    let flag = std::ffi::c_int::from(enabled);
    if let Some(state) = raw_state(lua, engine) {
        // SAFETY: `state` is the main state of `lua`'s VM, alive while `lua` is (raw_state checked the VM);
        // tiered_work_clocked is a plain bool on `global_State`.
        unsafe { luau_codegen_set_work_clocked(state, flag) };
        return Ok(());
    }
    // SAFETY: `state` is the live Luau VM state; tiered_work_clocked is a plain boolean field on `global_State`.
    unsafe { lua.exec_raw::<()>((), |state| luau_codegen_set_work_clocked(state, flag)) }
}

/// Arms on-demand tiered compilation after `threshold` calls (patches/luau/24-tiered-jit.patch `luau_codegen_set_tiered`,
/// which arms load-time tiering too: [`set_tiered_load`] disarms it).
#[cfg(feature = "jit")]
#[doc(hidden)]
pub fn set_tiered_threshold(lua: &Lua, engine: &Engine, threshold: u32) -> LuaResult<()> {
    unsafe extern "C" {
        fn luau_codegen_set_tiered(state: *mut mlua::ffi::lua_State, threshold: u32);
    }
    if let Some(state) = raw_state(lua, engine) {
        // SAFETY: `state` is the main state of `lua`'s VM, alive while `lua` is (raw_state checked the VM); the call
        // sets the tiered threshold and compile hook on `global_State`.
        unsafe { luau_codegen_set_tiered(state, threshold) };
        return Ok(());
    }
    // SAFETY: `state` is the live Luau VM state; the call sets fields of `global_State`.
    unsafe { lua.exec_raw::<()>((), |state| luau_codegen_set_tiered(state, threshold)) }
}

/// The calls after which a [`work_jit`] VM's script function compiles: 16, or `R_ENGINE_WORK_JIT_THRESHOLD` (1 compiles every
/// function at its first call: the proofs' way to run run-once code natively)
#[cfg(feature = "jit")]
#[doc(hidden)]
pub fn work_jit_threshold() -> u32 {
    static THRESHOLD: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    crate::env_track::cached(crate::env_track::Key::R_ENGINE_WORK_JIT_THRESHOLD, &THRESHOLD, |v| {
        v.and_then(|v| v.trim().parse().ok()).filter(|&n| n > 0).unwrap_or(16)
    })
}

/// `R_ENGINE_DISABLE_WORK_JIT=1`: script modules stay interpreted, as before the work-clocked code generator (the kill switch).
#[cfg(feature = "jit")]
#[doc(hidden)]
pub fn work_jit_disabled() -> bool {
    static DISABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    crate::env_track::cached_os(crate::env_track::Key::R_ENGINE_DISABLE_WORK_JIT, &DISABLED, |v| {
        v.is_some_and(|v| !v.is_empty() && v != "0")
    })
}

/// Loads a late engine Luau chunk armed for on-demand tiered compilation rather than eager x86-64 codegen
/// when the VM is running in default mode after boot (during boot, `--native`, or `interpret_all` the VM is
/// already configured so this is a direct call).
#[cfg(feature = "jit")]
pub(crate) fn with_tiered_load<T>(lua: &Lua, engine: &Engine, load: impl FnOnce() -> LuaResult<T>) -> LuaResult<T> {
    let toggle = {
        let m = engine.modules.borrow();
        m.boot_finished && !engine.options.native && !m.interpret_all
    } && unsafe { mlua::ffi::luau_codegen_supported() } != 0;
    if !toggle {
        return load();
    }
    lua.enable_jit(false);
    set_tiered_load(lua, engine, true)?;
    let result = load();
    let restore = set_tiered_load(lua, engine, false);
    lua.enable_jit(true);
    restore?;
    result
}

#[cfg(not(feature = "jit"))]
pub(crate) fn with_tiered_load<T>(_lua: &Lua, _engine: &Engine, load: impl FnOnce() -> LuaResult<T>) -> LuaResult<T> {
    load()
}

/// Whether [`interpret_all`] is on for this engine's VM
pub fn interprets_all(engine: &Engine) -> bool {
    engine.modules.borrow().interpret_all
}

/// Compiles the oldest deferred chunk to native code; returns whether more are waiting.
pub fn compile_deferred(lua: &Lua, engine: &Engine) -> bool {
    let next = engine.modules.borrow_mut().deferred.as_mut().and_then(|queue| queue.pop_front());
    // (without feature `jit` there is no Luau native code generation: the VM interprets)
    #[cfg(not(feature = "jit"))]
    let _ = (lua, next);
    #[cfg(feature = "jit")]
    if let Some(function) = next {
        if unsafe { mlua::ffi::luau_codegen_supported() } != 0 {
            let _ = unsafe { lua.exec_raw::<()>(&function, |state| mlua::ffi::luau_codegen_compile(state, -1)) };
        }
    }
    engine.modules.borrow().deferred.as_ref().is_some_and(|queue| !queue.is_empty())
}

/// Every source file this engine has read so far (modules required, JSON modules, Source reads, TOML and YAML modules as they
/// mount).
pub fn read_files(engine: &Engine) -> rustc_hash::FxHashSet<String> {
    engine.modules.borrow().read.clone()
}

/// The source files of every module required so far, sorted. Also flushes any newly compiled
/// modules to the persistent cross-process store (one-shot CLI runs call this before exit).
pub fn required_files(engine: &Engine) -> Vec<String> {
    store::flush_all();
    let mut files: Vec<String> = engine.modules.borrow().files.iter().cloned().collect();
    crate::sort::ord(&mut files);
    files
}

/// Buffers small module-store deltas in memory between jobs of a long-lived batch worker until
/// enough entries or bytes accumulate or [`flush_module_store`] is called before exit.
pub fn set_deferred_store_flush(defer: bool) {
    store::set_deferred_flush(defer);
}

/// Flushes every pending entry to the persistent cross-process module store unconditionally.
pub fn flush_module_store() {
    store::flush_all_now();
}

/// How many times this process compiled a chunk of the engine's own Luau ([`load_engine_luau`]): once per chunk, and none
/// that the module store held ([`ENGINE_STORE_READS`])
static ENGINE_COMPILES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many chunks of the engine's own Luau this process read from the module store instead of compiling them
static ENGINE_STORE_READS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// What names a chunk of the engine's own Luau in this process ([`engine_key`]): where its (compiled-in) source text
/// starts, and how long it is
type EngineKey = (usize, usize);

/// A compiled-in source text's key: its address and its length. The address alone does not tell two texts apart: a
/// text that is the start of another (a slice of it, or two constants the linker laid over each other) starts where
/// the other does, and a host's chunk then loaded as the first of them that was made ready.
#[doc(hidden)]
pub fn engine_key(source: &'static str) -> EngineKey {
    (source.as_ptr() as usize, source.len())
}

/// The engine's own Luau chunks made ready so far, by their (compiled-in) source ([`EngineKey`]): the bytecode, and
/// whether it was read from the module store (not compiled by this process)
#[doc(hidden)]
pub static ENGINE_BYTECODE: std::sync::Mutex<Vec<(EngineKey, StoredBytes, bool)>> = std::sync::Mutex::new(Vec::new());

/// The chunk at `key` ([`ENGINE_BYTECODE`]) and whether it came from the module store.
#[doc(hidden)]
pub fn kept_engine_bytecode(key: EngineKey) -> Option<(StoredBytes, bool)> {
    ENGINE_BYTECODE
        .lock()
        .ok()
        .and_then(|kept| kept.iter().find(|(at, ..)| *at == key).map(|(_, bytecode, stored)| (bytecode.clone(), *stored)))
}

/// Keeps the chunk at `key` for the process: whether it is the one kept (the first one stays)
fn keep_engine_bytecode(key: EngineKey, bytecode: &StoredBytes, stored: bool) -> bool {
    if let Ok(mut kept) = ENGINE_BYTECODE.lock()
        && !kept.iter().any(|(at, ..)| *at == key)
    {
        crate::alloc::long_lived(|| kept.push((key, bytecode.clone(), stored)));
        return true;
    }
    false
}

/// A chunk the module store held is this process's from here on (`key`: its place in [`ENGINE_BYTECODE`])
fn keep_stored_engine_bytecode(key: EngineKey, found: &StoredBytes) {
    if keep_engine_bytecode(key, found, true) {
        ENGINE_STORE_READS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The module store's key of an engine chunk's bytecode: the chunk's text and the engine compiler's digest
/// (`compiler`: [`engine_compiler_digest`]), so the bytes it finds are the ones this build's compile would make
#[doc(hidden)]
pub fn engine_store_key(source: &str, compiler: &[u8; 32]) -> store::EntryKey {
    let mut material = [0u8; 64];
    material[..32].copy_from_slice(compiler);
    material[32..].copy_from_slice(&store::sha256(source.as_bytes()));
    store::EntryKey { kind: store::KIND_ENGINE_BYTECODE, hash: store::sha256(&material), source_len: source.len() as u64 }
}

/// Outcome published to callers waiting on an in-flight engine Luau compile.
#[derive(Clone)]
#[doc(hidden)]
pub enum EngineBuild {
    Done(Result<(StoredBytes, bool), String>),
    /// The compiling worker unwound before finishing; waiters retry in their own thread.
    Panicked,
}

/// Single-flight coordination for engine Luau compilation so background warm-up and foreground load
/// never compile the same static chunk twice.
type EngineSlot = std::sync::Arc<(std::sync::Mutex<Option<EngineBuild>>, std::sync::Condvar)>;
#[doc(hidden)]
pub static ENGINE_INFLIGHT: std::sync::Mutex<Vec<(EngineKey, EngineSlot)>> = std::sync::Mutex::new(Vec::new());

fn remove_engine_inflight(key: EngineKey) {
    let mut inflight = ENGINE_INFLIGHT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(pos) = inflight.iter().position(|(at, _)| *at == key) {
        inflight.swap_remove(pos);
    }
}

/// Cleans up `ENGINE_INFLIGHT` and wakes all waiters even if compilation unwinds.
struct EngineInflightGuard {
    key: EngineKey,
    slot: EngineSlot,
    finished: bool,
}

impl EngineInflightGuard {
    fn complete(mut self, result: Result<(StoredBytes, bool), String>) -> Result<(StoredBytes, bool), String> {
        self.finished = true;
        remove_engine_inflight(self.key);
        let (lock, cvar) = &*self.slot;
        *lock.lock().unwrap_or_else(|e| e.into_inner()) = Some(EngineBuild::Done(result.clone()));
        cvar.notify_all();
        result
    }
}

impl Drop for EngineInflightGuard {
    fn drop(&mut self) {
        if !self.finished {
            remove_engine_inflight(self.key);
            let (lock, cvar) = &*self.slot;
            *lock.lock().unwrap_or_else(|e| e.into_inner()) = Some(EngineBuild::Panicked);
            cvar.notify_all();
        }
    }
}

thread_local! {
    /// The compiles of [`ENGINE_COMPILES`] this thread made
    static ENGINE_COMPILES_HERE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many chunks of the engine's own Luau this process has compiled (each once: [`load_engine_luau`]; none that it read
/// from the module store: [`engine_store_reads`])
pub fn engine_compiles() -> usize {
    ENGINE_COMPILES.load(std::sync::atomic::Ordering::Relaxed)
}

/// How many chunks of the engine's own Luau this process read from the module store, where an earlier process of this
/// build put what it compiled
pub fn engine_store_reads() -> usize {
    ENGINE_STORE_READS.load(std::sync::atomic::Ordering::Relaxed)
}

/// How many of those this thread compiled (a test's own count, whatever other threads start meanwhile)
pub fn engine_compiles_here() -> usize {
    ENGINE_COMPILES_HERE.with(std::cell::Cell::get)
}

#[doc(hidden)]
pub fn ensure_engine_bytecode(source: &'static str, count_here: bool, disk: impl FnOnce() -> Option<std::sync::Arc<store::Store>>) -> Result<(StoredBytes, bool), String> {
    let key = engine_key(source);
    if let Some(kept) = kept_engine_bytecode(key) {
        return Ok(kept);
    }
    if let Some(found) = crate::boot_pack::lookup_engine_bytecode(source) {
        keep_stored_engine_bytecode(key, &found);
        return Ok((found, true));
    }
    let disk = disk();
    ensure_engine_bytecode_with(source, count_here, disk.as_deref(), |src| engine_compiler().compile(src).map_err(|e| e.to_string()))
}

/// The chunk `source`, made ready once for the process: the copy this process keeps, else the module store's (`disk`: an
/// earlier process of this build compiled it, [`engine_store_key`]), else compiled now (`compile`) and put into the store
/// for the processes after this one. Threads that ask for a chunk another is making ready wait for it.
/// Returns `(bytecode, from_store)` so each loader knows whether the exact buffer it received came from the store even if
/// another concurrent loader recovers and replaces `ENGINE_BYTECODE` first.
#[doc(hidden)]
pub fn ensure_engine_bytecode_with(
    source: &'static str,
    count_here: bool,
    disk: Option<&store::Store>,
    compile: impl Fn(&'static str) -> Result<Vec<u8>, String>,
) -> Result<(StoredBytes, bool), String> {
    let key = engine_key(source);
    loop {
        if let Some(kept) = kept_engine_bytecode(key) {
            return Ok(kept);
        }
        let (slot, owner) = {
            let mut inflight = ENGINE_INFLIGHT.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(kept) = kept_engine_bytecode(key) {
                return Ok(kept);
            }
            if let Some((_, existing)) = inflight.iter().find(|(at, _)| *at == key) {
                (existing.clone(), false)
            } else {
                let created: EngineSlot = std::sync::Arc::new((std::sync::Mutex::new(None), std::sync::Condvar::new()));
                inflight.push((key, created.clone()));
                (created, true)
            }
        };
        if owner {
            let guard = EngineInflightGuard { key, slot, finished: false };
            let store_key = disk.map(|_| engine_store_key(source, engine_compiler_digest()));
            if let Some(found) = disk.zip(store_key.as_ref()).and_then(|(disk, store_key)| disk.get(store_key)) {
                keep_stored_engine_bytecode(key, &found);
                return guard.complete(Ok((found, true)));
            }
            let result = compile(source).map(|compiled| {
                ENGINE_COMPILES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if count_here {
                    ENGINE_COMPILES_HERE.with(|count| count.set(count.get() + 1));
                }
                let bytes: std::sync::Arc<[u8]> = crate::alloc::long_lived(|| std::sync::Arc::from(compiled.as_slice()));
                if let (Some(disk), Some(store_key)) = (disk, store_key) {
                    disk.put(store_key, bytes.clone());
                }
                let bytecode = StoredBytes::owned(bytes);
                keep_engine_bytecode(key, &bytecode, false);
                (bytecode, false)
            });
            return guard.complete(result);
        } else {
            let (lock, cvar) = &*slot;
            let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            let outcome = loop {
                if let Some(res) = guard.as_ref() {
                    break res.clone();
                }
                guard = cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
            };
            match outcome {
                EngineBuild::Done(res) => return res,
                EngineBuild::Panicked => continue,
            }
        }
    }
}

/// Makes the engine's static Luau chunks ready ahead of `mount: start`: the ones the module store holds are read here (no
/// compile, and no pool thread woken for them), and the others compile on the thread pool while reflection loads, instead
/// of one after another on the main thread. (A process's first run on a state folder compiles them: 137 KB of Luau, 9 ms.)
/// `repo` is the coming engine's (its options'), which names its module store.
#[doc(hidden)]
pub fn warm_engine_luau(repo: &std::path::Path, server: bool, loopback: bool) {
    if rayon::current_num_threads() <= 1 || rayon::current_thread_index().is_some() {
        return;
    }
    let mut chunks: [&'static str; 6] = [super::stubs::SERVICES, super::globals::PRELUDE, super::globals::VECTOR3, "", "", ""];
    let mut len = 3;
    if server {
        // (and the avatar rigs, which a server's character loads take: R.Rigs loads them from what this makes ready)
        chunks[len] = super::stubs::SERVER;
        chunks[len + 1] = super::stubs::RIGS_SOURCE;
        len += 2;
    }
    if loopback {
        chunks[len] = crate::loopback::remotes::LOOPBACK;
        len += 1;
    }
    let mut opened: Option<Option<std::sync::Arc<store::Store>>> = None;
    for &source in &chunks[..len] {
        let key = engine_key(source);
        if kept_engine_bytecode(key).is_some() {
            continue;
        }
        if let Some(found) = crate::boot_pack::lookup_engine_bytecode(source) {
            keep_stored_engine_bytecode(key, &found);
            continue;
        }
        // (the store is asked for with the first chunk this process does not keep: a service's later runs ask for none)
        let disk = opened.get_or_insert_with(|| store::for_repo(repo)).clone();
        if let Some(found) = disk.as_deref().and_then(|disk| disk.get(&engine_store_key(source, engine_compiler_digest()))) {
            keep_stored_engine_bytecode(key, &found);
            continue;
        }
        rayon::spawn(move || {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _ = ensure_engine_bytecode(source, false, || disk);
            }));
            // What the compiler took was this pool thread's for the one compile (its result is the long-lived heap's): it
            // goes back to the system now. Left to the allocator's purge delay, which a run sets to seconds (the `r-engine`
            // binary's, src/main.rs), the four threads' freed pages stayed committed to the end of a short run.
            crate::alloc::collect();
        });
    }
}

/// A chunk of the engine's own Luau (the prelude, services.luau, server.luau, vector3.luau: a compiled-in `source`) as a
/// function named `name`, in `env` when given. Its bytecode is made ready once per process ([`engine_compiler`]) and every
/// VM loads those bytes, which are what its own compile would have made (mlua compiles a text chunk with its compiler and
/// loads the bytecode the same way), so a second engine in a process (a loopback run's peer, a service's next job) compiles
/// none of it: the 137 KB of engine Luau took 8.7-9.0 ms to compile and 0.34-0.37 ms to load (docs/engine.md, Log
/// 2026-11-19). A process that compiled them puts them into the module store, and the processes after it on that state
/// folder read them there and compile none ([`ensure_engine_bytecode_with`]). Compiled bytes stay in the long-lived heap
/// (crate::alloc) for the process, the store's in its mapped pack. The store is the default repo's here; the engine's own
/// loads name theirs ([`load_engine_luau_in`]).
pub fn load_engine_luau(lua: &Lua, source: &'static str, name: &str, env: Option<LuaTable>) -> LuaResult<LuaFunction> {
    load_engine_luau_from(lua, store::default_store, source, name, env)
}

/// [`load_engine_luau`] for `engine`, whose module store holds the chunk for the processes after this one;
/// chunks loaded after boot in default mode arm for on-demand tiered compilation ([`with_tiered_load`])
/// instead of eagerly JIT-compiling every cold stub function.
#[doc(hidden)]
pub fn load_engine_luau_in(lua: &Lua, engine: &Engine, source: &'static str, name: &str, env: Option<LuaTable>) -> LuaResult<LuaFunction> {
    with_tiered_load(lua, engine, || load_engine_luau_from(lua, || store::for_engine(engine), source, name, env))
}

/// Compiled bytecode of tiny compiled-in engine wrappers (record/run.rs Context helpers), kept in memory
/// once per process without touching the disk module store or [`ENGINE_COMPILES`].
static TINY_ENGINE_BYTECODE: std::sync::Mutex<Vec<(EngineKey, std::sync::Arc<[u8]>)>> = std::sync::Mutex::new(Vec::new());

/// Loads a tiny compiled-in engine Luau wrapper (a few lines, e.g. record/run.rs Context helpers): compiles its
/// bytecode once per process in memory and loads it armed for on-demand tiered compilation after boot
/// ([`with_tiered_load`]) instead of eager x86-64 codegen.
#[doc(hidden)]
pub fn load_tiny_engine_luau(
    lua: &Lua,
    engine: &Engine,
    source: &'static str,
    name: &str,
    env: Option<LuaTable>,
) -> LuaResult<LuaFunction> {
    let key = engine_key(source);
    let bytecode = {
        let kept = TINY_ENGINE_BYTECODE.lock().unwrap_or_else(|e| e.into_inner());
        kept.iter().find(|(at, _)| *at == key).map(|(_, bytes)| bytes.clone())
    };
    let bytecode = match bytecode {
        Some(bytes) => bytes,
        None => {
            let compiled = engine_compiler().compile(source).map_err(|error| LuaError::runtime(error.to_string()))?;
            let bytes: std::sync::Arc<[u8]> = crate::alloc::long_lived(|| std::sync::Arc::from(compiled.as_slice()));
            let mut kept = TINY_ENGINE_BYTECODE.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((_, existing)) = kept.iter().find(|(at, _)| *at == key) {
                existing.clone()
            } else {
                crate::alloc::long_lived(|| kept.push((key, bytes.clone())));
                bytes
            }
        }
    };
    with_tiered_load(lua, engine, || {
        let chunk = lua.load(&*bytecode).set_mode(mlua::chunk::ChunkMode::Binary).set_name(name);
        match env {
            Some(env) => chunk.set_environment(env).into_function(),
            None => chunk.into_function(),
        }
    })
}

#[doc(hidden)]
pub fn load_engine_luau_from(
    lua: &Lua,
    disk: impl FnOnce() -> Option<std::sync::Arc<store::Store>>,
    source: &'static str,
    name: &str,
    env: Option<LuaTable>,
) -> LuaResult<LuaFunction> {
    let (bytecode, from_store) = ensure_engine_bytecode(source, true, disk).map_err(LuaError::runtime)?;
    let load = |bytecode: &[u8], env: Option<LuaTable>| {
        let chunk = lua.load(bytecode).set_mode(mlua::chunk::ChunkMode::Binary).set_name(name);
        match env {
            Some(env) => chunk.set_environment(env).into_function(),
            None => chunk.into_function(),
        }
    };
    match load(&bytecode, env.clone()) {
        Ok(function) => Ok(function),
        // Bytes the module store held that do not load are not the engine's failure: recover with a fresh
        // compile (or reuse the fresh compile another concurrent loader just installed) instead of failing.
        Err(_) if from_store => {
            let compiled = recompile_engine_bytecode(source).map_err(LuaError::runtime)?;
            load(&compiled, env)
        }
        Err(error) => Err(error),
    }
}

/// Compiles `source` now and keeps the result in place of what the process kept for it ([`load_engine_luau`]: the module
/// store's bytes did not load). If another concurrent loader already replaced the corrupt stored entry with freshly
/// compiled bytecode, returns that fresh entry directly so both loaders recover without compiling twice.
#[doc(hidden)]
pub fn recompile_engine_bytecode(source: &'static str) -> Result<StoredBytes, String> {
    static RECOMPILE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = RECOMPILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let key = engine_key(source);
    if let Some((fresh, false)) = kept_engine_bytecode(key) {
        return Ok(fresh);
    }
    let compiled = engine_compiler().compile(source).map_err(|error| error.to_string())?;
    ENGINE_COMPILES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let bytecode = StoredBytes::owned(crate::alloc::long_lived(|| std::sync::Arc::from(compiled.as_slice())));
    if let Ok(mut kept) = ENGINE_BYTECODE.lock() {
        kept.retain(|(at, ..)| *at != key);
        crate::alloc::long_lived(|| kept.push((key, bytecode.clone(), false)));
    }
    Ok(bytecode)
}

/// Determinism patch for vide's `values()` (modules.luau DeterministicSource): its output order
/// followed table iteration over address-keyed scopes; scopes are put in creation order.
pub fn deterministic_source<'a>(chunk_name: &str, source: &'a [u8]) -> std::borrow::Cow<'a, [u8]> {
    if !chunk_name.ends_with(".vide.values") {
        return source.into();
    }
    let find = |haystack: &[u8], needle: &[u8], from: usize| -> Option<usize> {
        haystack.get(from..)?.windows(needle.len()).position(|w| w == needle).map(|p| p + from)
    };
    let looped = b"for _, scope in scopes do";
    let create = b"scopes[v] = {";
    let (Some(loop_at), Some(create_at)) = (find(source, looped, 0), find(source, create, 0)) else {
        return source.into();
    };
    if find(source, looped, loop_at + 1).is_some() || find(source, create, create_at + 1).is_some() {
        return source.into();
    }
    let sorted: &[u8] = b"local __r_interface_sorted = {} for _, __r_interface_scope in scopes do table.insert(__r_interface_sorted, __r_interface_scope) end table.sort(__r_interface_sorted, function(a, b) return a.__r_interface_order < b.__r_interface_order end) for _, scope in __r_interface_sorted do";
    let mut patched = Vec::with_capacity(source.len() + 400);
    patched.extend_from_slice(&source[..loop_at]);
    patched.extend_from_slice(sorted);
    patched.extend_from_slice(&source[loop_at + looped.len()..]);
    let create_at = find(&patched, create, 0).unwrap();
    let mut result = Vec::with_capacity(patched.len() + 200);
    result.extend_from_slice(b"local __r_interface_order_count = 0 local function __r_interface_next_order() __r_interface_order_count += 1 return __r_interface_order_count end ");
    result.extend_from_slice(&patched[..create_at]);
    result.extend_from_slice(b"scopes[v] = { __r_interface_order = __r_interface_next_order(),");
    result.extend_from_slice(&patched[create_at + create.len()..]);
    result.into()
}

/// Clones a loaded top-level chunk template into a fresh closure bound to `env`, reusing the
/// immutable `Proto` and its already-compiled native machine code without re-loading or re-JITing.
#[doc(hidden)]
pub fn clone_with_env(lua: &Lua, template: &LuaFunction, env: &LuaTable) -> LuaResult<LuaFunction> {
    // SAFETY: `template` (slot 1) is a Luau function (0 upvalues) and `env` (slot 2) is a Lua table.
    // `lua_clonefunction` pushes a fresh LClosure sharing `Proto`, `lua_setfenv` binds `env`
    // without clearing `env->safeenv`, and slot 1 is replaced with the cloned closure as the sole result.
    unsafe {
        lua.exec_raw::<LuaFunction>((template, env), |state| {
            mlua::ffi::lua_rawcheckstack(state, 2);
            mlua::ffi::lua_clonefunction(state, -2);
            mlua::ffi::lua_pushvalue(state, -2);
            mlua::ffi::lua_setfenv(state, -2);
            mlua::ffi::lua_replace(state, -3);
            mlua::ffi::lua_pop(state, 1);
        })
    }
}

/// What a script environment's metatable answers getmetatable with (measured, a 0.747 playing client and a server:
/// tools/parity/probes/script_env.luau)
pub const LOCKED_METATABLE: &str = "The metatable is locked";

/// A metatable for the script environments of a VM: `__index` the globals (`shared`: the Studio VM's own, lua/vms.rs
/// studio_globals), locked, and for another VM than the game's its key ([`super::builtins::VM_FIELD`]: lua/vms.rs to_lua), read only.
pub fn environment_metatable(lua: &Lua, shared: &LuaTable, vm: Vm) -> LuaResult<LuaTable> {
    let meta = lua.create_table_with_capacity(0, 3)?;
    meta.raw_set("__index", shared)?;
    meta.raw_set("__metatable", LOCKED_METATABLE)?;
    if vm != Vm::Game {
        meta.raw_set(super::builtins::VM_FIELD.to_str().expect("ascii"), super::vms::to_lua(vm))?;
    }
    meta.set_readonly(true);
    Ok(meta)
}

/// The registry field holding the metatable of the harness's own environments in the game's VM ([`environment_with`])
#[doc(hidden)]
pub const PRIVATE_ENV_META: &str = "r-engine.private_env_meta";

/// Whether `env` is one of the harness's own environments ([`environment_with`]'s `private`: the one metatable registered for them)
pub(crate) fn is_harness_env(lua: &Lua, env: &LuaTable) -> bool {
    env.metatable().is_some_and(|meta| lua.named_registry_value::<Option<LuaTable>>(PRIVATE_ENV_META).ok().flatten().is_some_and(|own| own == meta))
}

/// Pure straight-line data modules (no functions, loops, or `--!native`) execute every bytecode
/// instruction at most once, so skipping native x86-64 codegen avoids ~0.8 ms/module of compile
/// overhead with zero runtime loss.
#[doc(hidden)]
pub fn should_jit_chunk(source: &[u8]) -> bool {
    let has = |needle: &[u8]| source.windows(needle.len()).any(|window| window == needle);
    has(b"function") || has(b"for") || has(b"while") || has(b"repeat") || has(b"--!native")
}

/// What a source text's compiles are matched by ([`ChunkKey`]): `hash` when the text's read gave it ([`FileRead`]), else the
/// hash the process keeps with the text of `script`'s file when that is this text ([`kept_text_hash`]: an Actor's VM, a
/// loopback run's other side), else taken from the text now ([`text_hash`])
#[doc(hidden)]
pub fn chunk_key(engine: &Engine, script: InstanceId, vm: Vm, source: &[u8], hash: Option<u64>) -> ChunkKey {
    let hash = hash.or_else(|| kept_text_hash(engine, script, source)).unwrap_or_else(|| text_hash(source));
    (vm, source.len(), hash)
}

/// The hash kept with the text of `script`'s file ([`Kept`]), when `source` is that text: the same allocation, or equal bytes
fn kept_text_hash(engine: &Engine, script: InstanceId, source: &[u8]) -> Option<u64> {
    let compiled = COMPILED.get()?;
    let path = engine.state.borrow().dom.at(script).source_path().cloned()?;
    let entry = compiled.entries.read().ok()?.get(&*path)?.1.clone();
    entry.text.is(source).then(|| kept_hash(&entry))
}

/// A chunk's source text for a compile: bytes, or a file's text that is read only when the compile needs it (a module
/// whose bytecode is at hand and loads needs none of it)
#[doc(hidden)]
pub enum ChunkText<'a> {
    Bytes(&'a [u8]),
    File(&'a crate::files::FileText),
}

impl ChunkText<'_> {
    /// The text's bytes: a file's are the text its bytecode was compiled from, held or read now and checked against
    /// that content's digest. None when the file cannot be read or was written since ([`crate::files::FileText::bytes`]):
    /// what it holds now is another text, and is never compiled or listed as this one.
    #[doc(hidden)]
    pub fn bytes(&self) -> Option<std::borrow::Cow<'_, [u8]>> {
        match self {
            ChunkText::Bytes(bytes) => Some(std::borrow::Cow::Borrowed(bytes)),
            ChunkText::File(file) => file.bytes().map(|bytes| std::borrow::Cow::Borrowed(&**bytes)),
        }
    }
}

unsafe extern "C-unwind" {
    /// The VM's lazy loader (vendor/luau0-src/luau/VM/include/lua.h): `luau_load`'s result, but every function other than
    /// the main one is built on its first call, from the bytecode at `data`. The VM takes `owner` whatever the outcome
    /// and calls `release(owner)` when no unbuilt function of the chunk is left: when the last is built or collected,
    /// which may be before the call returns (a chunk of one function, bytecode the VM loads whole, a failed load) and
    /// is at the latest when the VM closes. `data` must stay valid and unchanged until then.
    fn luau_loadlazy(
        state: *mut mlua::ffi::lua_State,
        chunkname: *const std::ffi::c_char,
        data: *const std::ffi::c_char,
        size: usize,
        env: std::ffi::c_int,
        owner: *mut std::ffi::c_void,
        release: Option<unsafe extern "C" fn(owner: *mut std::ffi::c_void)>,
    ) -> std::ffi::c_int;
}

/// The bytecode a lazily loaded chunk's unbuilt functions are built from: held for the VM, which hands it back
/// ([`release_lazy_backing`]) when no unbuilt function is left. The bytes are the module store's mapped file or a
/// block of the process's own ([`StoredBytes`]): neither moves while a handle is held, and this is one.
struct LazyBacking(StoredBytes);

/// The lazily loaded chunks' bytecode buffers the process's VMs hold now ([`lazy_backings`])
static LAZY_BACKINGS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

thread_local! {
    /// Those this thread's VMs took, less those they let go of ([`lazy_backings_here`]): a VM takes and releases its
    /// buffers on the thread that runs it
    static LAZY_BACKINGS_HERE: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}

/// The lazily loaded chunks' bytecode buffers this thread's VMs hold now. A test counts here: the process's count
/// ([`lazy_backings`]) moves with every other thread's VMs, whichever tests run beside it.
pub fn lazy_backings_here() -> isize {
    LAZY_BACKINGS_HERE.with(std::cell::Cell::get)
}

impl Drop for LazyBacking {
    fn drop(&mut self) {
        LAZY_BACKINGS.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
        // (a VM closed while its thread ends: the thread's count is gone with it)
        let _ = LAZY_BACKINGS_HERE.try_with(|count| count.set(count.get() - 1));
    }
}

/// How many bytecode buffers the process's VMs hold for lazily loaded chunks that still have unbuilt functions. Each is
/// released when its chunk's last unbuilt function is built or collected, and all of a VM's when the VM closes.
pub fn lazy_backings() -> usize {
    LAZY_BACKINGS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The VM's call when a lazily loaded chunk needs its bytecode no more: drops the handle [`load_lazy`] gave it.
unsafe extern "C" fn release_lazy_backing(owner: *mut std::ffi::c_void) {
    drop(unsafe { Box::from_raw(owner as *mut LazyBacking) });
}

/// Loads `bytecode` as the chunk `chunk_name` in the environment `env`, as loading it whole does, but builds only its
/// main function now: each other function is built from the bytecode when it is first called (`luau_loadlazy`), so the
/// functions a run never calls cost a stub each, not their constants, instructions and debug tables.
///
/// The VM reads the bytecode again whenever it builds a function, so the bytes must outlive every unbuilt function.
/// They do without the caller's care: the VM itself holds a handle of them (a [`StoredBytes`] clone, which keeps the
/// mapped file or the block alive and in place) from this call until it reports that no unbuilt function is left, and
/// a VM that closes reports that for every chunk it still held. No reference of the caller's is needed afterwards,
/// and none can be dropped too early.
///
/// What a script sees is the same as after a whole load: a function's value, upvalues, environment (`getfenv`,
/// `setfenv`), errors, tracebacks, line numbers and `debug.info` are those of its built form, and it is built before
/// its first instruction runs. Not the same: the work clock of a VM that counts its scripts' Luau (each first call
/// runs one more instruction, and a function's first frame is not armed for cold misses), and a profile, which lists
/// no lazily built function. [`lazy_chunks`] keeps such VMs on whole loads.
#[doc(hidden)]
pub fn load_lazy(lua: &Lua, bytecode: &StoredBytes, chunk_name: &str, env: &LuaTable) -> LuaResult<LuaFunction> {
    let name = std::ffi::CString::new(chunk_name).map_err(LuaError::external)?;
    LAZY_BACKINGS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    LAZY_BACKINGS_HERE.with(|count| count.set(count.get() + 1));
    let owner = Box::into_raw(Box::new(LazyBacking(bytecode.clone())));
    // (the handle's own view of the bytes: they stay where they are while the VM holds it)
    let (data, size) = unsafe { ((*owner).0.as_slice().as_ptr(), (*owner).0.as_slice().len()) };
    let mut taken = false;
    let taken_by_vm = &mut taken;
    let loaded = unsafe {
        lua.exec_raw::<LuaFunction>(env, move |state| {
            *taken_by_vm = true;
            // (the stack: the environment. The call leaves the function there, or a message, as luau_load does.)
            let status = luau_loadlazy(state, name.as_ptr(), data.cast(), size, -1, owner.cast(), Some(release_lazy_backing));
            if status != 0 {
                mlua::ffi::lua_error(state);
            }
            mlua::ffi::lua_remove(state, -2);
        })
    };
    if !taken {
        // (the VM never got the handle: the call did not start)
        drop(unsafe { Box::from_raw(owner) });
    }
    loaded
}

/// What `R_ENGINE_LAZY_LOAD` says of lazy loading for every engine of the process: `1` on wherever a VM can take it, `0` off
#[doc(hidden)]
pub fn lazy_override() -> Option<bool> {
    static OVERRIDE: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    crate::env_track::cached(crate::env_track::Key::R_ENGINE_LAZY_LOAD, &OVERRIDE, |value| match value {
        Some("1") => Some(true),
        Some("0") => Some(false),
        _ => None,
    })
}

/// Turns lazy loading of this engine's file-backed modules on or off ([`lazy_chunks`]), over the mode's own choice and
/// `R_ENGINE_LAZY_LOAD`. A VM that cannot take lazily built functions stays on whole loads either way.
pub fn set_lazy_chunks(engine: &Engine, lazy: bool) {
    engine.modules.borrow_mut().lazy = Some(lazy);
}

/// Whether this engine's modules load their stored bytecode lazily ([`load_lazy`]).
///
/// Only a VM whose chunks stay interpreted or compile to native code function by function (`--native`'s tiered JIT)
/// can: compiling a whole chunk to native code at once (mlua's own, or the deferred queue's) would compile the stubs
/// of its unbuilt functions. And never under a profile, which would list none of the functions built later: the
/// profiling suite's, the time and allocation profiles that came before it (luau_profile.rs), or a boundary profile.
///
/// Among those, by default only a VM that does not count its scripts' Luau: `--native`. In the default mode the work
/// clock counts every instruction a script runs, and a lazily built function runs one more at its first call (the
/// stub's) and its first frame is not armed for cold misses, so a script's virtual time, and with it what a run prints,
/// would move. There lazy loading is on only when asked for ([`set_lazy_chunks`], `R_ENGINE_LAZY_LOAD=1`).
pub fn lazy_chunks(engine: &Engine) -> bool {
    let modules = engine.modules.borrow();
    if !(modules.tiered_jit || modules.interpreted) || modules.deferred.is_some() && !modules.interpreted || profiled() {
        return false;
    }
    modules.lazy.or_else(lazy_override).unwrap_or(!modules.interpreted)
}

/// Whether any profile samples this thread's VMs now: the profiling suite's (crate::profiler), a time or allocation
/// profile of the older kind (crate::luau_profile) or a boundary profile (crate::boundary)
fn profiled() -> bool {
    crate::profiler::active() || crate::luau_profile::active_here() || crate::boundary::active()
}

/// Loads a module's stored bytecode as the chunk `chunk_name` in `env`: lazily where this engine's VM takes lazily
/// built functions ([`lazy_chunks`]), else whole ([`load`]).
#[doc(hidden)]
pub fn load_bytecode(lua: &Lua, engine: &Rc<Engine>, bytecode: &StoredBytes, chunk_name: &str, env: &LuaTable) -> LuaResult<LuaFunction> {
    if lazy_chunks(engine) {
        return crate::timing::time("modules: compile + load", || load_lazy(lua, bytecode, chunk_name, env));
    }
    let chunk = lua.load(&**bytecode).set_mode(mlua::chunk::ChunkMode::Binary).set_name(chunk_name).set_environment(env.clone());
    load(lua, engine, chunk)
}

/// Test hook: keeps `bytecode` as `script`'s compiled source, as a prefetch, the process's kept sources or the module store
/// hand bytecode over.
#[doc(hidden)]
pub fn keep_bytecode(engine: &Engine, script: InstanceId, bytecode: Vec<u8>) {
    let source = source_rc(engine, script).expect("a source").into_rc();
    engine.modules.borrow_mut().bytecode.insert(script, (source, StoredBytes::from_vec(bytecode)));
}

/// Drops the bytecode kept for `script` (this engine's and the process's, by its file) after it failed to load, so it is
/// compiled from its source again.
#[doc(hidden)]
pub fn forget_unloadable(engine: &Engine, script: InstanceId) {
    engine.modules.borrow_mut().forget_bytecode(script);
    let pinned = engine.state.borrow().dom.at(script).pinned_file().map(|file| *file.digest());
    if let Some(digest) = pinned {
        engine.modules.borrow_mut().pinned_bytecode.remove(&digest);
    }
    let Some(path) = engine.state.borrow().dom.at(script).source_path().cloned() else { return };
    if let Some(compiled) = COMPILED.get() {
        if let Ok(mut entries) = compiled.entries.write() {
            entries.remove(&*path);
        }
    }
    if let Some(compiled) = LOADMODULE_COMPILED.get() {
        if let Ok(mut entries) = compiled.write() {
            entries.remove(&*path);
        }
    }
    if let Some(patched) = PATCHED_BYTECODE.get() {
        if let Ok(mut entries) = patched.write() {
            entries.remove(&*path);
        }
    }
}

/// Loads a script's chunk as this engine's VM runs scripts: interpreted, or compiled to native code now or later
/// ([`defer_codegen`], [`interpret_modules`]). A module's chunk ([`compile_in`]) and loadstring's (loading.rs).
pub fn load(lua: &Lua, engine: &Rc<Engine>, chunk: LuaChunk) -> LuaResult<LuaFunction> {
    let (deferred, interpreted, interpret_all, tiered_jit) = {
        let modules = engine.modules.borrow();
        (modules.deferred.is_some(), modules.interpreted, modules.interpret_all, modules.tiered_jit)
    };
    if tiered_jit || (!deferred && !interpreted) {
        return crate::timing::time("modules: compile + load", || chunk.into_function());
    }
    #[cfg(feature = "jit")]
    let arm_work_tiered = work_jit(engine);
    #[cfg(feature = "jit")]
    {
        lua.enable_jit(false);
        if arm_work_tiered {
            set_tiered_load(lua, engine, true)?;
        }
    }
    let function = crate::timing::time("modules: compile + load", || chunk.into_function());
    #[cfg(feature = "jit")]
    {
        let restore = if arm_work_tiered { set_tiered_load(lua, engine, false) } else { Ok(()) };
        if !interpret_all {
            lua.enable_jit(true);
        }
        restore?;
    }
    #[cfg(not(feature = "jit"))]
    let _ = (lua, interpret_all);
    if interpreted {
        return function;
    }
    if let (Ok(function), Some(queue)) = (&function, engine.modules.borrow_mut().deferred.as_mut()) {
        queue.push_back(function.clone());
    }
    function
}

/// Gives `module` another source before anything requires it (a stand-in for a module a run
/// cannot have, e.g. one that needs the whole client); an error once it was required.
pub fn replace_source(engine: &Engine, module: InstanceId, source: &[u8]) -> Result<(), String> {
    if engine.modules.borrow().records.keys().any(|&(_, required, _)| required == module) {
        return Err(format!("{} was already required", engine.state.borrow().dom.full_name(&engine.reflection, module)));
    }
    engine.modules.borrow_mut().forget_bytecode(module);
    let mut state = engine.state.borrow_mut();
    let instance = state.dom.at_mut(module);
    instance.set_source(Some(Rc::from(source)));
    instance.set_source_path(None);
    Ok(())
}

/// A script's source text, shared with what holds it and not copied: the instance's own text (`Local`), or the text of its
/// file as a require read and pinned it (`Shared`, the process's kept read). It reads as the bytes it holds.
#[derive(Clone)]
pub enum SourceText {
    Local(Rc<[u8]>),
    Shared(std::sync::Arc<[u8]>),
}

impl std::ops::Deref for SourceText {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &[u8] {
        match self {
            SourceText::Local(bytes) => bytes,
            SourceText::Shared(bytes) => bytes,
        }
    }
}

impl SourceText {
    /// The text as an `Rc` of its own: the instance's, or a copy of the shared text
    pub fn into_rc(self) -> Rc<[u8]> {
        match self {
            SourceText::Local(bytes) => bytes,
            SourceText::Shared(bytes) => Rc::from(&*bytes),
        }
    }
}

/// A script's source text, shared and not copied ([`SourceText`]): the text it holds in memory, the text a require pinned,
/// its file under the mounted roots (read once, then held in memory; a JSON file's is the Luau Rojo writes for it:
/// [`json_source`]), else its Source property.
/// When `compile_bytecode` is false, reading from disk skips eager standard-`require` bytecode compilation.
pub fn source_rc_opts(engine: &Engine, module: InstanceId, compile_bytecode: bool) -> Option<SourceText> {
    let (source, pinned, lost, path, json) = {
        let state = engine.state.borrow();
        let instance = state.dom.at(module);
        let pinned = instance.pinned_source().cloned();
        (instance.source().cloned(), pinned, instance.pinned_file().is_some_and(|file| file.is_lost()), instance.source_path().cloned(), instance.has(flags::JSON_MODULE))
    };
    if let Some(source) = source {
        return Some(SourceText::Local(source));
    }
    if let Some(pinned) = pinned {
        return Some(SourceText::Shared(pinned));
    }
    if lost {
        // (a require pinned the file unread and the file was written since: the text the module runs is gone, and what
        // the file holds now is another text. It is not read in its place: [`source_lost`])
        if engine.modules.borrow_mut().lost_sources.insert(module) {
            let name = engine.state.borrow().dom.full_name(&engine.reflection, module);
            engine.warn(format!("{name}: {SOURCE_LOST}"));
        }
        return None;
    }
    if let (true, Some(path)) = (json, &path) {
        // (one Rojo refuses has none: [`json_refused`])
        return json_source(engine, module, path).ok().map(SourceText::Local);
    }
    if let Some(path) = path {
        note_read(engine, &path);
        if let Ok((bytes, bytecode)) = crate::timing::time("modules: read sources", || read_file_opts(engine, &path, compile_bytecode)) {
            let source: Rc<[u8]> = Rc::from(&*bytes);
            engine.state.borrow_mut().dom.at_mut(module).set_source(Some(source.clone()));
            if let Some(bytecode) = bytecode {
                engine.modules.borrow_mut().bytecode.insert(module, (source.clone(), bytecode));
            }
            return Some(SourceText::Local(source));
        }
    }
    match engine.state.borrow().dom.raw_get(module, K::Source as NameId) {
        Some(Value::String(source)) => Some(SourceText::Local(Rc::from(source.as_bytes()))),
        _ => None,
    }
}

pub fn source_rc(engine: &Engine, module: InstanceId) -> Option<SourceText> {
    source_rc_opts(engine, module, true)
}

/// What a script whose pinned file no longer holds its text says ([`source_lost`])
pub const SOURCE_LOST: &str = "its source file was written after the module was required, and the text the module was loaded from cannot be read any more";

/// Whether `module`'s source text is lost: a batch's require pinned its file unread (the module loaded from stored
/// bytecode: [`Text`]), and by the time the text was asked for the file could not be read or held another content. A
/// batch runs on files that stay as they are, so this is a file written during one; the text is then not replaced by
/// what the file holds now (a `Source` read raises instead, and nothing lists or compiles the other text as this
/// module's).
pub fn source_lost(engine: &Engine, module: InstanceId) -> bool {
    let state = engine.state.borrow();
    let instance = state.dom.at(module);
    instance.source().is_none() && instance.pinned_source().is_none() && instance.pinned_file().is_some_and(|file| file.is_lost())
}

/// A script's source text: its file under the mounted roots (read once), else its Source property.
pub fn source_of(engine: &Engine, module: InstanceId) -> Option<Vec<u8>> {
    {
        let state = engine.state.borrow();
        let instance = state.dom.at(module);
        if let Some(source) = instance.source() {
            return Some(source.to_vec());
        }
        if let Some(pinned) = instance.pinned_source() {
            return Some(pinned.to_vec());
        }
    }
    source_rc(engine, module).map(|source| source.to_vec())
}

/// A script's Source as code allowed to read it reads it, shared and not copied: the text [`source_rc`] finds (its own,
/// the one a require pinned, its file's, a JSON module's generated Luau, the stored property), None for a script with no
/// text (it reads as ""), or the error such a read raises: [`SOURCE_LOST`] after the script's full name when its pinned
/// file no longer holds its text, a refused JSON module's require error ([`json_refused`]). The Source getter
/// (services/mod.rs) and a harness's `Context.ReadSource` (record/run.rs) read through this one function.
pub fn read_source(engine: &Engine, module: InstanceId) -> Result<Option<SourceText>, String> {
    if let Some(text) = source_rc(engine, module) {
        return Ok(Some(text));
    }
    // (never another text in place of the one the module was loaded from: [`source_lost`])
    if source_lost(engine, module) {
        return Err(format!("{}: {SOURCE_LOST}", engine.state.borrow().dom.full_name(&engine.reflection, module)));
    }
    match json_refused(engine, module) {
        Some(refused) => Err(refused),
        None => Ok(None),
    }
}

/// Lists `path` among the files this run's modules came from ([`required_files`]).
pub fn note_required(engine: &Engine, path: &str) {
    engine.modules.borrow_mut().files.insert(path.to_string());
}

/// Parses a JSON module's file once per engine (and across workers when `share_compiled_modules` is active).
pub fn parse_json(engine: &Engine, path: &str) -> Result<std::sync::Arc<serde_json::Value>, String> {
    if let Some(cached) = engine.modules.borrow().json_cache.get(path).cloned() {
        return Ok(cached);
    }
    note_read(engine, path);
    if let Some(global_cache) = JSON_CACHE.get() {
        if is_batch_frozen() {
            if let Some(found) = global_cache.read().ok().and_then(|entries| entries.get(path).map(|(_, value)| value.clone())) {
                crate::files::note(std::path::Path::new(path));
                engine.modules.borrow_mut().json_cache.insert(path.to_string(), found.clone());
                return Ok(found);
            }
            let value = read_file_opts(engine, path, false)
                .map(|(bytes, _)| bytes)
                .map_err(|error| error.to_string())
                .and_then(|bytes| crate::project::data_files::read_json(&bytes))?;
            let cached = crate::alloc::long_lived(|| std::sync::Arc::new(value));
            let stamp = crate::files::Stamp { len: 0, modified: 0, directory: false };
            if let Ok(mut entries) = global_cache.write() {
                crate::alloc::long_lived(|| entries.insert(path.to_string(), (stamp, cached.clone())));
            }
            engine.modules.borrow_mut().json_cache.insert(path.to_string(), cached.clone());
            return Ok(cached);
        }
        let file_path = std::path::Path::new(path);
        let stamp_opt = crate::files::stamp(file_path);
        if let Some(stamp) = stamp_opt {
            if let Some(found) = global_cache.read().ok().and_then(|entries| {
                entries.get(path).and_then(|(known, value)| (*known == stamp).then(|| value.clone()))
            }) {
                crate::files::note_stamp(file_path, stamp_opt);
                engine.modules.borrow_mut().json_cache.insert(path.to_string(), found.clone());
                return Ok(found);
            }
            let value = read_file_opts(engine, path, false)
                .map(|(bytes, _)| bytes)
                .map_err(|error| error.to_string())
                .and_then(|bytes| crate::project::data_files::read_json(&bytes))?;
            let cached = crate::alloc::long_lived(|| std::sync::Arc::new(value));
            if let Ok(mut entries) = global_cache.write() {
                crate::alloc::long_lived(|| entries.insert(path.to_string(), (stamp, cached.clone())));
            }
            engine.modules.borrow_mut().json_cache.insert(path.to_string(), cached.clone());
            return Ok(cached);
        }
    }
    let value = read_file_opts(engine, path, false)
        .map(|(bytes, _)| bytes)
        .map_err(|error| error.to_string())
        .and_then(|bytes| crate::project::data_files::read_json(&bytes))?;
    let cached = std::sync::Arc::new(value);
    engine.modules.borrow_mut().json_cache.insert(path.to_string(), cached.clone());
    Ok(cached)
}

/// Parses a JSON module into compact binary JSON once per engine, process, and across processes
/// via the content-addressed mmap store.
#[doc(hidden)]
pub fn parse_bjson(engine: &Engine, path: &str) -> Result<StoredBytes, String> {
    if let Some(cached) = engine.modules.borrow().bjson_cache.get(path).cloned() {
        return Ok(cached);
    }
    note_read(engine, path);
    if let Some(packed) = crate::boot_pack::lookup_bjson(path) {
        crate::files::note(std::path::Path::new(path));
        return match packed {
            crate::boot_pack::PackedBjsonResult::Payload(bjson) => {
                engine.modules.borrow_mut().bjson_cache.insert(path.to_string(), bjson.clone());
                Ok(bjson)
            }
            crate::boot_pack::PackedBjsonResult::RunsSource => Err(JSON_RUNS_SOURCE.to_string()),
        };
    }
    let disk = store::for_engine(engine);
    if let Some(global_cache) = BJSON_CACHE.get() {
        if is_batch_frozen() || !keeping_between_runs() {
            if let Some(found) = global_cache.read().ok().and_then(|entries| entries.get(path).map(|(_, value)| value.clone())) {
                crate::files::note(std::path::Path::new(path));
                engine.modules.borrow_mut().bjson_cache.insert(path.to_string(), found.clone());
                return Ok(found);
            }
            // Fast path for frozen loose-tree runs: look up BJSON directly by FileStamp without opening the JSON file.
            if is_batch_frozen()
                && let Some(disk_store) = disk.as_deref()
            {
                let file_path = std::path::Path::new(path);
                let stamp_opt = crate::files::remembered_stamp(path).or_else(|| crate::files::file_stamp(file_path));
                if let Some(stamp) = stamp_opt.filter(crate::files::FileStamp::strict)
                    && let Some(digest) = disk_store.source_digest(path, &stamp)
                    && let Some(bjson) = disk_store
                        .get(&store::EntryKey { kind: store::KIND_BINARY_JSON, hash: digest, source_len: stamp.len })
                        .filter(|b| store::validate_bjson(b))
                {
                    crate::files::note(file_path);
                    let plain = crate::files::Stamp { len: stamp.len, modified: stamp.modified, directory: false };
                    if let Ok(mut entries) = global_cache.write() {
                        entries.insert(path.to_string(), (plain, bjson.clone()));
                    }
                    engine.modules.borrow_mut().bjson_cache.insert(path.to_string(), bjson.clone());
                    return Ok(bjson);
                }
            }
            let read = read_file_hashed(engine, path, false, true).map_err(|error| error.to_string())?;
            let (read_stamp, read_settled) = (read.stamp, read.settled);
            let (bytes, _) = read_bytes(path, read).map_err(|error| error.to_string())?;
            let bjson = parse_bjson_cached(disk.as_deref(), &bytes)?;
            if let (Some(disk_store), Some(stamp)) = (disk.as_deref(), read_stamp)
                && stamp.strict()
                && read_settled
            {
                let digest = store::sha256(&bytes);
                disk_store.note_source(path, &stamp, &digest);
            }
            let stamp = crate::files::Stamp { len: bytes.len() as u64, modified: 0, directory: false };
            if let Ok(mut entries) = global_cache.write() {
                if keeping_between_runs() {
                    crate::alloc::long_lived(|| entries.insert(path.to_string(), (stamp, bjson.clone())));
                } else {
                    entries.insert(path.to_string(), (stamp, bjson.clone()));
                }
            }
            engine.modules.borrow_mut().bjson_cache.insert(path.to_string(), bjson.clone());
            return Ok(bjson);
        }
        let file_path = std::path::Path::new(path);
        let stamp_opt = crate::files::stamp(file_path);
        if let Some(stamp) = stamp_opt {
            if let Some(found) = global_cache.read().ok().and_then(|entries| {
                entries.get(path).and_then(|(known, value)| (*known == stamp).then(|| value.clone()))
            }) {
                crate::files::note_stamp(file_path, stamp_opt);
                engine.modules.borrow_mut().bjson_cache.insert(path.to_string(), found.clone());
                return Ok(found);
            }
            let bytes = read_file_opts(engine, path, false).map(|(b, _)| b).map_err(|error| error.to_string())?;
            let bjson = parse_bjson_cached(disk.as_deref(), &bytes)?;
            if let Ok(mut entries) = global_cache.write() {
                crate::alloc::long_lived(|| entries.insert(path.to_string(), (stamp, bjson.clone())));
            }
            engine.modules.borrow_mut().bjson_cache.insert(path.to_string(), bjson.clone());
            return Ok(bjson);
        }
    }
    let bytes = read_file_opts(engine, path, false).map(|(b, _)| b).map_err(|error| error.to_string())?;
    let bjson = parse_bjson_cached(disk.as_deref(), &bytes)?;
    engine.modules.borrow_mut().bjson_cache.insert(path.to_string(), bjson.clone());
    Ok(bjson)
}

/// Converts a parsed JSON value into a fresh Luau value (no shared mutable tables between calls).
pub fn json_to_lua(lua: &Lua, value: &serde_json::Value) -> Result<LuaValue, String> {
    store::serde_json_to_lua(lua, value)
}

/// Loads the tiny precompiled JSON module wrapper with the module's `={name}` chunk name (`debug.info(fn, "s")`) and
/// per-load environment. Under `--native` it skips JIT codegen (avoiding thousands of redundant machine-code compiles
/// for data-only JSON modules); otherwise it loads as every module chunk does ([`load`]), so a VM that compiles or
/// defers native code still runs it as before.
pub fn wrap_json_loadmodule(lua: &Lua, engine: &Rc<Engine>, name: &str, decode: LuaFunction, env: LuaTable) -> LuaResult<LuaFunction> {
    if !engine.options.native {
        let chunk = lua.load(json_wrapper_bytecode()).set_mode(mlua::chunk::ChunkMode::Binary).set_name(format!("={name}")).set_environment(env);
        return load(lua, engine, chunk)?.call(decode);
    }
    #[cfg(feature = "jit")]
    let keep_jit_off = {
        let m = engine.modules.borrow();
        m.interpret_all || m.tiered_jit
    };
    #[cfg(feature = "jit")]
    lua.enable_jit(false);
    let factory = crate::timing::time("modules: compile + load", || {
        lua.load(json_wrapper_bytecode())
            .set_mode(mlua::chunk::ChunkMode::Binary)
            .set_name(format!("={name}"))
            .set_environment(env)
            .into_function()
    });
    #[cfg(feature = "jit")]
    if !keep_jit_off {
        lua.enable_jit(true);
    }
    factory?.call(decode)
}

/// Single stateless no-op cleanup function shared across `debug.loadmodule` calls in this VM.
pub fn noop_cleanup(lua: &Lua, engine: &Engine) -> LuaResult<LuaFunction> {
    if let Some(cleanup) = engine.modules.borrow().noop_cleanup.clone() {
        return Ok(cleanup);
    }
    let cleanup = lua.create_function(|_, _: LuaMultiValue| Ok(()))?;
    engine.modules.borrow_mut().noop_cleanup = Some(cleanup.clone());
    Ok(cleanup)
}

/// Compiled bytecode for the tiny wrapper chunk `debug.loadmodule` returns for JSON modules (compiled once per process).
pub fn json_wrapper_bytecode() -> &'static [u8] {
    static WRAPPER: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    WRAPPER.get_or_init(|| {
        crate::alloc::long_lived(|| {
            compiler()
                .compile("local Decode = ...\nreturn function()\n\treturn Decode()\nend")
                .expect("json wrapper bytecode")
        })
    })
}

/// The error a require of a JSON module that does not read raises: the reason `rojo build` refuses it
#[doc(hidden)]
pub fn invalid_json_module(name: &str, reason: &str) -> String {
    format!("{name}: invalid JSON module (File contains malformed JSON: {reason}; Rojo refuses the build)")
}

/// A JSON module's source: what `rojo build` writes for the value the module's require gives, whichever of the two is asked
/// for first. It is made when something reads it, and the module keeps it from then on, as a script keeps its file's text.
fn json_source(engine: &Engine, module: InstanceId, path: &str) -> Result<Rc<[u8]>, String> {
    let value = match parse_bjson(engine, path) {
        Ok(value) => value,
        Err(message) if message == JSON_RUNS_SOURCE => return json_source_instead(engine, module, path),
        Err(message) => return Err(message),
    };
    let source: Rc<[u8]> = Rc::from(crate::project::data_files::json_source(store::bjson_to_json(&value))?.into_bytes());
    engine.state.borrow_mut().dom.at_mut(module).set_source(Some(source.clone()));
    Ok(source)
}

/// Why `module` has no source: it is a JSON module Rojo refuses, or whose file does not read. A read of its Source raises
/// what its require raises.
pub(crate) fn json_refused(engine: &Engine, module: InstanceId) -> Option<String> {
    let (name, path) = {
        let state = engine.state.borrow();
        let instance = state.dom.at(module);
        let path = instance.source_path().filter(|_| instance.has(flags::JSON_MODULE) && instance.source().is_none())?.clone();
        (state.dom.full_name(&engine.reflection, module), path)
    };
    json_source(engine, module, &path).err().map(|message| invalid_json_module(&name, &message))
}

/// The source Rojo writes for a JSON module that runs it ([`JSON_RUNS_SOURCE`]), which the module keeps from now on: its
/// Source, and no longer a JSON module
#[doc(hidden)]
pub fn json_source_instead(engine: &Engine, module: InstanceId, path: &str) -> Result<Rc<[u8]>, String> {
    let bytes = read_file_opts(engine, path, false).map(|(bytes, _)| bytes).map_err(|error| error.to_string())?;
    let source: Rc<[u8]> = Rc::from(crate::project::data_files::json_module_source(&bytes)?.into_bytes());
    let mut state = engine.state.borrow_mut();
    let instance = state.dom.at_mut(module);
    instance.set_source(Some(source.clone()));
    instance.set_flag(flags::JSON_MODULE, false);
    Ok(source)
}

/// A JSON module's value (Rojo `.json`): the file decoded, a new value each time.
pub fn decode_json(lua: &Lua, engine: &Engine, path: &str) -> Result<LuaValue, String> {
    let bjson = parse_bjson(engine, path)?;
    store::bjson_to_lua(lua, &bjson)
}

#[doc(hidden)]
pub fn error_result(lua: &Lua, message: String, level: i64) -> LuaResult<LuaMultiValue> {
    Ok(LuaMultiValue::from_iter([
        LuaValue::Integer(1),
        LuaValue::String(lua.create_string(message)?),
        LuaValue::Integer(level as _),
    ]))
}

/// What a path raises where the requiring context has no parent to go up to
#[doc(hidden)]
pub const NO_CONTEXT_PARENT: &str = "could not get parent of requiring context";
/// What a path raises where there is no requiring context (no script)
#[doc(hidden)]
pub const NO_CONTEXT: &str = "could not reset to requiring context";

/// What a path that starts with no prefix raises after its `error requiring "<path>": `
#[doc(hidden)]
pub const PREFIX: &str = "require path must start with a valid prefix: ./, ../, or @";

/// Whether `module` is named `.config`: a require of it raises (module_aliases.rs), even when it loaded before it was renamed
#[inline]
pub(crate) fn is_config_module(engine: &Engine, module: InstanceId) -> bool {
    aliases::is_config_name(engine, module)
}

#[doc(hidden)]
pub fn thread_key(thread: &LuaThread) -> usize {
    thread.to_pointer() as usize
}

/// The value a require's `Vm` (prelude.luau Require's, the scripts' require's: lua/builtins.rs) is for the harness's own code in
/// the game's VM: a light userdata at this static's address, which no script can make. The runner requires the harness with it
/// (record/run.rs begin_run_as), and the scripts' require passes it for a caller whose environment is a private one
/// ([`environment_with`])
static PRIVATE_REALM: u8 = 0;

/// [`PRIVATE_REALM`]'s address
#[doc(hidden)]
pub fn private_marker() -> *mut std::ffi::c_void {
    std::ptr::addr_of!(PRIVATE_REALM).cast_mut().cast()
}

/// [`PRIVATE_REALM`] as the Luau value a require's `Vm` is
#[doc(hidden)]
pub fn private_realm_value() -> LuaValue {
    LuaValue::LightUserData(mlua::LightUserData(private_marker()))
}

/// A require's `Vm` value as its VM and whether the requirer is the harness's own code
#[doc(hidden)]
pub fn realm_of(value: &LuaValue) -> (Vm, bool) {
    match value {
        LuaValue::LightUserData(data) if data.0 == private_marker() => (Vm::Game, true),
        other => (super::vms::from_lua(other), false),
    }
}

/// Whether `module` is one of the harness's own: mounted as the harness or under it, or cloned from one of them ([`mark_harness_tree`],
/// dom.rs `Dom::harness_owned`, the DOM's own bit a slot, which Clone sets for its copies), wherever it has been moved since.
/// Provenance, not position: a module the harness mounted stays its own when moved out of its tree, and a module of the game's moved
/// under the harness stays the game's. The mark is the instance's, not its name's: another module put where it was is another's.
/// A word and a bit, no walk.
#[inline]
pub(crate) fn harness_owned(engine: &Engine, module: InstanceId) -> bool {
    engine.state.borrow().dom.harness_owned(module)
}

/// The harness module the run just mounted (record/run.rs) and the scripts mounted under it are the harness's own from now on
/// ([`harness_owned`])
#[doc(hidden)]
pub fn mark_harness_tree(engine: &Engine, root: InstanceId) {
    let container = engine.reflection.class_id("LuaSourceContainer");
    let mut state = engine.state.borrow_mut();
    let mut scripts = state.dom.descendants(root);
    scripts.push(root);
    for id in scripts {
        if container.is_some_and(|container| engine.reflection.class(state.dom.at(id).class).is_a(container)) {
            state.dom.set_harness_owned(id);
        }
    }
    drop(state);
    engine.modules.borrow_mut().harness_mounted = true;
}

/// The record a require of `module` reads: the harness's own copy when the requirer is the harness's own code in the game's VM and
/// the module is of the harness's tree; else the VM's one copy. So at identity 2 the game's code never gets the harness's modules'
/// values (the harness's entry functions, a helper it set up with its Context): requiring one, it gets a copy of its own, loaded
/// as any module is; and the game's modules the harness requires are the game's, one copy for both. The Studio VM (identities 4 and
/// 5) and an Actor's are VMs of their own already.
#[doc(hidden)]
pub fn private_realm(engine: &Engine, vm: Vm, private_requirer: bool, module: InstanceId) -> RecordKey {
    (vm, module, private_requirer && vm == Vm::Game && harness_owned(engine, module))
}

/// RequireRun(Chunk, Module): runs the module's chunk RequireBegin answered with (status 3) on a thread of its own, as a client
/// does (measured, a 0.747 client and server: tools/parity/probes/engine_threads.luau): the chunk is that thread's bottom, so
/// `debug.info(2)` in it is nil and a traceback in it lists the module alone; the requiring thread is "normal" while it runs; the
/// thread starts with the module's memory category (its script's Name), and an error it raises is logged as that thread's uncaught
/// error (its own stack, ScriptContext.Error naming the module), before or after a yield alike. Answers as RequireBegin does: 0 and
/// the module's value, 1 with the message every require of it raises (level 0), or 2 when the chunk yielded: the requiring thread
/// waits for it (resumed when it ends, then asks again), or raises `thread is not yieldable` where it cannot yield while the chunk
/// goes on (measured: tools/parity/probes/yield_refused_require.luau). The chunk's thread is the module's owner, and the module is
/// in the chain of loads running now ([`ModuleRecords::loading_now`]) until it returns or first yields.
pub fn require_run(lua: &Lua, engine: &Rc<Engine>, (chunk, module, vm): (LuaFunction, LuaValue, Vm)) -> LuaResult<LuaMultiValue> {
    require_run_in(lua, engine, chunk, module, (vm, false))
}

/// [`require_run`] in a realm ([`require_begin_in`])
#[doc(hidden)]
pub fn require_run_in(lua: &Lua, engine: &Rc<Engine>, chunk: LuaFunction, module: LuaValue, (vm, private_requirer): (Vm, bool)) -> LuaResult<LuaMultiValue> {
    let LuaValue::UserData(ud) = module else { return Err(LuaError::runtime("RequireRun: module expected")) };
    let module = instance_of_ud(&ud).ok_or_else(|| LuaError::runtime("RequireRun: module expected"))?;
    // (the record RequireBegin made, a moment ago in the same require: nothing ran between)
    let key = private_realm(engine, vm, private_requirer, module);
    let globals = chunk.environment();
    let owner = super::vms::chunk_owner(super::vms::running_owner(lua));
    let thread = lua.create_thread(chunk)?;
    // (the chunk's thread reads the module's environment as its globals and belongs to no script's run: a 0.747 client's module
    // chunk reads getfenv(0) as its own, and what it starts goes on when the requiring script stops: scripts.rs; it runs at its
    // requirer's identity and in its VM: lua/vms.rs chunk_owner)
    crate::scripts::set_thread(lua, &thread, globals.as_ref(), owner);
    {
        let mut refs = engine.modules.borrow_mut();
        if let Some(record) = refs.records.get_mut(&key) {
            record.owner = Some(thread.clone());
        }
        refs.loading_now.push(key);
    }
    let ran = crate::scheduler::resume_own(lua, engine, &thread, LuaMultiValue::new(), crate::scheduler::Report::Uncaught);
    {
        let mut refs = engine.modules.borrow_mut();
        if let Some(index) = refs.loading_now.iter().rposition(|&entry| entry == key) {
            refs.loading_now.remove(index);
        }
    }
    if let crate::scheduler::Ran::Yielded = ran {
        engine.state.borrow_mut().sched.await_end(&thread, crate::scheduler::ThreadEnd::Module { key });
        let current = lua.current_thread();
        if !super::yieldable(&current) {
            return error_result(lua, super::NOT_YIELDABLE.into(), 0);
        }
        if let Some(record) = engine.modules.borrow_mut().records.get_mut(&key) {
            record.waiting.push(current);
        }
        return Ok(LuaMultiValue::from_iter([LuaValue::Integer(2)]));
    }
    match chunk_outcome(lua, engine, key, ran) {
        Ok(value) => Ok(LuaMultiValue::from_iter([LuaValue::Integer(0), value])),
        Err(failure) => error_result(lua, failure.into(), 0),
    }
}

/// Modules.Require from the engine (no calling script): runs on the current thread.
pub fn require(lua: &Lua, engine: &Engine, module: InstanceId) -> LuaResult<LuaValue> {
    let prelude = engine.prelude();
    let require: LuaFunction = prelude.exports.get("Require")?;
    require.call((instance_value(lua, engine, module)?, LuaValue::Nil, LuaValue::Nil))
}

/// Modules.Reset
pub fn reset(engine: &Engine, module: InstanceId) {
    engine.modules.borrow_mut().records.retain(|&(_, required, _), _| required != module);
}
