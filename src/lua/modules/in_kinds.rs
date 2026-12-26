//! What the crate `kinds` has of `lua::modules`, which itself is in `script`

use super::*;
use mlua::chunk::Compiler;
use mlua::prelude::*;
use rustc_hash::FxHashMap;
use std::rc::Rc;

#[derive(PartialEq, Eq)]
#[doc(hidden)]
pub enum Status {
    Loading,
    Done,
    Error,
}

#[doc(hidden)]
pub struct Record {
    #[doc(hidden)]
    pub status: Status,
    #[doc(hidden)]
    pub result: Option<LuaValue>,
    /// What a require of a module that failed raises (Status::Error)
    #[doc(hidden)]
    pub failure: &'static str,
    #[doc(hidden)]
    pub waiting: Vec<LuaThread>,
    /// The thread its chunk runs on (Status::Loading)
    #[doc(hidden)]
    pub owner: Option<LuaThread>,
}

/// What a require of a module whose chunk raised raises (measured: tools/parity/probes/require_errors.luau)
#[doc(hidden)]
pub const LOAD_FAILED: &str = "Requested module experienced an error while loading";
/// What a require of a module whose chunk returned anything but one value raises, every later require too (measured, a 0.747
/// client and server: tools/parity/probes/engine_threads.luau)
#[doc(hidden)]
pub const NOT_ONE_VALUE: &str = "Module code did not return exactly one value";

impl Record {
    #[doc(hidden)]
    pub fn loading() -> Self {
        Record { status: Status::Loading, result: None, failure: LOAD_FAILED, waiting: Vec::new(), owner: None }
    }
}

/// A module record's key: its VM, the module, and whether it is the harness's own copy of a module of the harness's own tree
/// ([`harness_owned`], [`private_realm`]): at identity 2 the harness's code runs in the game's VM, and its own modules are its
/// alone (game code that requires one gets a copy of its own), while the game's modules it requires are the game's
#[doc(hidden)]
pub type RecordKey = (Vm, InstanceId, bool);

#[derive(Default)]
pub struct ModuleRecords {
    #[doc(hidden)]
    pub records: FxHashMap<RecordKey, Record>,
    /// The modules whose chunk a require is running now, outermost first: each was required from the chunk (or a thread that
    /// chunk runs) of the one before, without a yield between ([`require_run`])
    #[doc(hidden)]
    pub loading_now: Vec<RecordKey>,
    /// A harness's modules were mounted ([`mark_harness_tree`]): a require by path may name one of them
    #[doc(hidden)]
    pub harness_mounted: bool,
    /// The parallel phases running (actors.rs)
    pub parallel: super::super::actors::Parallel,
    /// Source files of the modules required so far (`--dependencies`: what a run read)
    #[doc(hidden)]
    pub files: rustc_hash::FxHashSet<String>,
    /// Every source file read so far (required modules', JSON modules', Source reads)
    #[doc(hidden)]
    pub read: rustc_hash::FxHashSet<String>,
    /// Sources (and bytecode) read ahead on other threads ([`Prefetch`])
    #[doc(hidden)]
    pub prefetch: Option<std::sync::Arc<Prefetch>>,
    /// Compiled bytecode cached per script (keyed against the exact compiled source bytes) so repeated
    /// `debug.loadmodule` loads skip re-compiling unchanged source
    #[doc(hidden)]
    pub bytecode: FxHashMap<InstanceId, (Rc<[u8]>, StoredBytes)>,
    /// Compiled bytecode cached per script for `--native` `debug.loadmodule` (compiled with mutable sandbox globals)
    #[doc(hidden)]
    pub loadmodule_bytecode: FxHashMap<InstanceId, (Rc<[u8]>, StoredBytes)>,
    /// Loaded `debug.loadmodule` chunk templates (keyed against exact source bytes and full name) so repeated
    /// `debug.loadmodule` calls clone the immutable `Proto` and its native machine code instead of re-loading/re-JITing
    #[doc(hidden)]
    pub loadmodule_templates: FxHashMap<InstanceId, (Rc<[u8]>, String, LuaFunction)>,
    /// Loaded JSON `debug.loadmodule` inner closure templates keyed by `(path, full_name, bjson_ptr)` so repeated
    /// JSON `debug.loadmodule` calls clone the closure into a fresh environment instead of reloading bytecode/closures
    #[doc(hidden)]
    pub json_loadmodule_templates: FxHashMap<InstanceId, (Rc<str>, String, usize, LuaFunction)>,
    /// Single stateless no-op cleanup function returned by `debug.loadmodule`
    #[doc(hidden)]
    pub noop_cleanup: Option<LuaFunction>,
    /// Parsed JSON module values cached per engine so repeated `debug.loadmodule` loads skip re-reading and re-parsing
    #[doc(hidden)]
    pub json_cache: FxHashMap<String, std::sync::Arc<serde_json::Value>>,
    /// Compact binary JSON payloads cached per engine (pointing into mmap store or heap)
    #[doc(hidden)]
    pub bjson_cache: FxHashMap<String, StoredBytes>,
    /// Deferred native compilation ([`defer_codegen`]): module chunks loaded as bytecode only,
    /// compiled to native code later by [`compile_deferred`]
    #[doc(hidden)]
    pub deferred: Option<std::collections::VecDeque<LuaFunction>>,
    /// Module chunks load as bytecode only and stay interpreted ([`interpret_modules`])
    #[doc(hidden)]
    pub interpreted: bool,
    /// Every chunk of the VM runs in the interpreter, the engine's own included ([`interpret_all`]):
    /// loading a module leaves native code generation off
    #[doc(hidden)]
    pub interpret_all: bool,
    /// On-demand tiered JIT (`--native`): chunks load without eager codegen and hot Protos compile in place
    #[doc(hidden)]
    pub tiered_jit: bool,
    /// A VM that interprets everything still compiles hot script functions to work-clocked native code ([`jit_scripts`])
    #[doc(hidden)]
    pub script_jit: bool,
    /// Set once `globals::start` has finished loading engine boot chunks and restored the VM's post-boot JIT mode
    #[cfg_attr(not(feature = "jit"), allow(dead_code))]
    #[doc(hidden)]
    pub boot_finished: bool,
    /// The VM's main `lua_State*`, kept by `globals::start` with the VM it belongs to, so the code generator's switches
    /// ([`set_tiered_load`], [`set_work_clocked`]) are set without `Lua::exec_raw`, whose closure and protected call
    /// would move the collector's and the C calls' work counts at every module load ([`raw_state`])
    #[cfg(feature = "jit")]
    #[doc(hidden)]
    pub raw_state: Option<(*mut mlua::ffi::lua_State, mlua::WeakLua)>,
    /// Whether stored bytecode loads lazily ([`set_lazy_chunks`]); None: as the VM's mode decides ([`lazy_chunks`])
    #[doc(hidden)]
    pub lazy: Option<bool>,
    /// The modules whose pinned file lost its text, each warned of once ([`source_lost`])
    #[doc(hidden)]
    pub lost_sources: rustc_hash::FxHashSet<InstanceId>,
    /// The bytecode of the files this engine's requires pinned unread ([`crate::dom::ScriptSource::pinned_file`]), by
    /// their content's digest: a clone of the module, or an Actor's VM, loads the code the first require loaded
    /// whatever the file, the process's kept sources or the module store hold by then
    #[doc(hidden)]
    pub pinned_bytecode: FxHashMap<[u8; 32], StoredBytes>,
    /// Module chunks this engine compiled from their text (not loaded from bytecode compiled ahead: [`Prefetch`],
    /// [`reuse_compiled_modules`]); a loopback run's second side compiles none of the modules both sides require
    pub text_compiles: u32,
    /// The chunk name a source text's later compiles take: its first compile's
    #[doc(hidden)]
    pub chunk_names: FxHashMap<ChunkKey, Rc<str>>,
    /// The scripts whose chunk took another's name that way: their own full name as they compiled, and the name their chunk has
    #[doc(hidden)]
    pub shared_chunks: FxHashMap<InstanceId, (Rc<str>, Rc<str>)>,
    /// What each `.config` source text defined when it ran (None: nothing, a config of a wrong shape or that raised), by the text:
    /// a text runs once, whichever instance holds it (aliases.rs table_of)
    #[doc(hidden)]
    pub alias_configs: FxHashMap<Rc<[u8]>, Option<Rc<aliases::AliasTable>>>,
}

/// A source text a VM compiled: its VM, its length and its 64-bit hash
#[doc(hidden)]
pub type ChunkKey = (Vm, usize, u64);

impl ModuleRecords {
    /// A script got another source: the prefetched bytecode of the old one is stale.
    pub fn forget_bytecode(&mut self, script: InstanceId) {
        self.bytecode.remove(&script);
        self.loadmodule_bytecode.remove(&script);
        self.loadmodule_templates.remove(&script);
        self.json_loadmodule_templates.remove(&script);
    }

    /// Drops transient boot caches (`prefetch`, compiled bytecode, parsed JSON) while preserving
    /// loaded module records, pinned bytecode, chunk names, and alias configs.
    #[doc(hidden)]
    pub fn compact_for_standby(&mut self) {
        self.prefetch = None;
        self.bytecode.clear();
        self.bytecode.shrink_to_fit();
        self.loadmodule_bytecode.clear();
        self.loadmodule_bytecode.shrink_to_fit();
        self.json_cache.clear();
        self.json_cache.shrink_to_fit();
        self.bjson_cache.clear();
        self.bjson_cache.shrink_to_fit();
    }
}

impl Drop for ModuleRecords {
    fn drop(&mut self) {
        store::flush_all();
    }
}

/// Module sources read ahead: the native app's engine worker starts one with the files the story
/// required the last time it was mounted (see `runtime.rs`), so their reads and their compilation
/// to bytecode (`luau_compile`, the same compiler options, no Lua state involved) run on other
/// threads while the engine starts and mounts. A require takes a file's bytes from here when they
/// are ready (else it reads the file as before); the bytecode is used only for the unpatched
/// source it was compiled from and a successful compile, so a chunk loads exactly as if it had
/// been compiled on the spot (compile errors take the ordinary path).
pub struct Prefetch {
    #[doc(hidden)]
    pub ready: std::sync::Mutex<std::collections::HashMap<String, FileRead>>,
}

/// A source's text as a read keeps it: held, or its file's ([`crate::files::FileText`]: a Luau file whose bytecode is
/// known, named with its content's digest). A module is loaded from its bytecode, and its text is wanted only by a
/// `.Source` read, a profile's listing, the determinism patch of a `.vide.values` module, or a compile from text after
/// bytecode that did not load.
///
/// Whether a file's text is held with it or left in the file is a matter of who may write the file meanwhile
/// ([`holds_text`]). A batch runs on files that stay as they are (`r-engine run --batch`: [`set_batch_frozen`]): its kept
/// sources hold bytecode (mapped from the module store) and no source text, and a file the module store knows by its
/// stamp is never opened ([`load_file`]). Any other run holds the text its bytecode was compiled from, read with the
/// require, so that `.Source`, a clone and an Actor's VM keep giving that text when the file is written during the run.
/// Either way a text is the text of the bytecode beside it or there is none: a file's text left in the file is checked
/// against the digest when it is read, and what the file holds instead is never given in its place.
#[derive(Clone)]
#[doc(hidden)]
pub enum Text {
    Held(std::sync::Arc<[u8]>),
    File(std::sync::Arc<crate::files::FileText>),
}

impl Text {
    /// The text's length in bytes
    #[doc(hidden)]
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        match self {
            Text::Held(bytes) => bytes.len(),
            Text::File(file) => file.len(),
        }
    }

    /// The text: held, or read from its file now (None when the file no longer holds the text of its digest)
    #[doc(hidden)]
    pub fn bytes(&self) -> Option<std::sync::Arc<[u8]>> {
        match self {
            Text::Held(bytes) => Some(bytes.clone()),
            Text::File(file) => file.bytes().cloned(),
        }
    }

    /// Whether `source` is this text: the same allocation or equal bytes, or, of a file's text not read, the same
    /// length and SHA-256
    #[doc(hidden)]
    pub fn is(&self, source: &[u8]) -> bool {
        let same = |bytes: &[u8]| bytes.len() == source.len() && (std::ptr::eq(bytes.as_ptr(), source.as_ptr()) || *bytes == *source);
        match self {
            Text::Held(bytes) => same(bytes),
            Text::File(file) => match file.peek() {
                Some(bytes) => same(bytes),
                None => file.len() == source.len() && store::sha256(source) == *file.digest(),
            },
        }
    }
}

/// A file read for a require: its text ([`Text`]), the text's standard bytecode when it was found or compiled, and the
/// text's hash ([`text_hash`]) when the read took it
#[derive(Clone)]
#[doc(hidden)]
pub struct FileRead {
    #[doc(hidden)]
    pub text: Text,
    #[doc(hidden)]
    pub bytecode: Option<StoredBytes>,
    #[doc(hidden)]
    pub hash: Option<u64>,
    /// The state of the file this content is of ([`crate::files::FileStamp`]): the stamp the file was read under (the
    /// same before the read and after it), or the stamp the module store knew the content by. None when the file moved
    /// during the read, and of a read that is not a file's own ([`kept_read`])
    #[doc(hidden)]
    pub stamp: Option<crate::files::FileStamp>,
    /// Whether `stamp` answers for the content from then on ([`crate::files::StampedRead::settled`], measured from the
    /// read's start): a cache that keeps the read takes a later, equal stamp of the file for this content only then
    #[doc(hidden)]
    pub settled: bool,
}

/// Whether a file's read keeps its text held: when the caller takes the text's bytes (`want_text`), and in every run
/// that is not a batch on frozen files ([`set_batch_frozen`]). There a file may be written while the run goes on, and
/// the text the bytecode was compiled from is the script's `Source` for the rest of the run ([`Text`]).
#[doc(hidden)]
pub fn holds_text(want_text: bool) -> bool {
    want_text || !is_batch_frozen()
}

thread_local! {
    /// How many files this thread loaded by their stamp alone ([`load_file`]: the module store knew the file's content
    /// by its stamp and had that content's bytecode, so the file was not opened)
    #[doc(hidden)]
    pub static STAMP_LOADS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Reads the file `path` for a require or a source read. A Luau file read to be compiled (`lua_source` and
/// `compile_bytecode`) goes through the module store `disk`:
/// - When the text is not held (`hold_text` false: a batch's require, [`holds_text`]), the store may know the file by
///   its stamp ([`crate::files::FileStamp`]: volume, file id, length, modification and change time;
///   [`store::KIND_SOURCE_STAT`]) and hold the bytecode of the content it had then. The file is then not opened: its
///   bytecode is the store's, mapped, and its text is a [`Text::File`] that nothing may ever read.
/// - Else the file is read between two takes of its stamp ([`crate::files::read_stamped`]). A stamp the store knows
///   gives the content's digest without hashing; else the content is hashed. Its bytecode is looked up by the content's
///   key, or compiled now (`compile_now`) and stored. The stamp is stored with the content's digest when it is strict
///   (a file system with file ids and change times), the same before and after the read, and settled: both of its
///   times lie more than [`crate::files::FileStamp::SETTLE`] before the read began, so a write that leaves the stamp as
///   it is (within one tick of the file system's clock after this read) is not possible any more. The age is taken from
///   the read's start ([`crate::files::StampedRead::settled`]), not from now: the compile between the two, or a wait
///   for a processor, would else pass for the stamp's age. A file written a moment ago is simply read again the next
///   time, and stored then.
///
/// With its bytecode, the file's text is left in the file (`hold_text` false) or kept in the [`Text::File`] it was read
/// into. Any other file is read whole and held.
#[doc(hidden)]
pub fn load_file(path: &str, lua_source: bool, compile_bytecode: bool, compile_now: bool, hold_text: bool, disk: Option<&store::Store>) -> std::io::Result<FileRead> {
    let file = std::path::Path::new(path);
    if !(lua_source && compile_bytecode) {
        if let Some(raw) = crate::boot_pack::lookup_raw(path) {
            return Ok(FileRead {
                text: Text::Held(std::sync::Arc::from(raw.as_slice())),
                bytecode: None,
                hash: None,
                stamp: None,
                settled: false,
            });
        }
        let read = crate::files::read_stamped(file)?;
        let (stamp, settled) = (read.stamp, read.settled());
        return Ok(FileRead { text: Text::Held(std::sync::Arc::from(read.bytes.into_boxed_slice())), bytecode: None, hash: None, stamp, settled });
    }
    if !hold_text
        && let Some((source_len, digest, bytecode)) = crate::boot_pack::lookup_luau(path)
    {
        crate::profiler::caches::hit(crate::profiler::caches::Cache::Bytecode);
        STAMP_LOADS.with(|count| count.set(count.get() + 1));
        let text = Text::File(crate::files::FileText::deferred(path, source_len, digest));
        return Ok(FileRead { text, bytecode: Some(bytecode), hash: Some(digest_hash(&digest)), stamp: None, settled: true });
    }
    if let (Some(disk), false) = (disk, hold_text) {
        let stamp_opt = crate::files::remembered_stamp(path).or_else(|| crate::files::file_stamp(file));
        if let Some(stamp) = stamp_opt.filter(crate::files::FileStamp::strict)
            && let Some(digest) = disk.source_digest(path, &stamp)
            && let Some(bytecode) = disk.get(&store::EntryKey { kind: store::KIND_STD_BYTECODE, hash: digest, source_len: stamp.len })
        {
            crate::profiler::caches::hit(crate::profiler::caches::Cache::Bytecode);
            STAMP_LOADS.with(|count| count.set(count.get() + 1));
            let text = Text::File(crate::files::FileText::deferred(path, stamp.len, digest));
            // (the store keeps settled stamps only)
            return Ok(FileRead { text, bytecode: Some(bytecode), hash: Some(digest_hash(&digest)), stamp: Some(stamp), settled: true });
        }
    }
    let read = crate::files::read_stamped(file)?;
    let (stamp, settled) = (read.stamp, read.settled());
    let source = read.bytes;
    // (a state of the file the store knows: its content's digest is the store's, and its bytecode is looked up by it
    // without the text being hashed. When holding text for a live run, hash the bytes we actually read so a stale
    // stamp entry can never pair old bytecode with new text.)
    let known = match (disk, stamp, hold_text) {
        (Some(disk), Some(stamp), false) if stamp.strict() => disk.source_digest(path, &stamp),
        _ => None,
    };
    let known_key = known.map(|digest| store::EntryKey { kind: store::KIND_STD_BYTECODE, hash: digest, source_len: source.len() as u64 });
    let mut bytecode = known_key.as_ref().and_then(|key| disk.and_then(|store| store.get(key)));
    let key = match (&bytecode, known_key) {
        (Some(_), Some(key)) => key,
        _ => store::key_for(store::KIND_STD_BYTECODE, &source),
    };
    let hash = digest_hash(&key.hash);
    if bytecode.is_none() {
        bytecode = disk.and_then(|store| store.get(&key));
    }
    if bytecode.is_some() {
        crate::profiler::caches::hit(crate::profiler::caches::Cache::Bytecode);
    } else if compile_now {
        if let Ok(compiled) = compiler().compile(&source) {
            let arc: std::sync::Arc<[u8]> = std::sync::Arc::from(compiled.into_boxed_slice());
            if let Some(disk) = disk {
                disk.put(key, arc.clone());
            }
            bytecode = Some(StoredBytes::owned(arc));
        }
    }
    if let (Some(disk), Some(stamp)) = (disk, stamp) {
        if stamp.strict() && settled && known != Some(key.hash) {
            disk.note_source(path, &stamp, &key.hash);
        }
    }
    let text = match (&bytecode, hold_text) {
        (Some(_), false) => Text::File(crate::files::FileText::deferred(path, source.len() as u64, key.hash)),
        (Some(_), true) => Text::File(crate::files::FileText::held(path, key.hash, std::sync::Arc::from(source.into_boxed_slice()))),
        (None, _) => Text::Held(std::sync::Arc::from(source.into_boxed_slice())),
    };
    Ok(FileRead { text, bytecode, hash: Some(hash), stamp, settled })
}

/// [`text_hash`] of the text with this SHA-256
#[doc(hidden)]
pub fn digest_hash(digest: &[u8; 32]) -> u64 {
    u64::from_le_bytes([digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7]])
}

/// What [`parse_bjson`] says of a JSON module that runs the source Rojo writes for it, not its value
/// ([`crate::project::data_files::json_module`]: a string holding NUL, or deep nesting, which a client's compiler refuses)
#[doc(hidden)]
pub const JSON_RUNS_SOURCE: &str = "the module runs the source Rojo writes for it";

#[doc(hidden)]
pub fn parse_bjson_cached(store: Option<&store::Store>, source: &[u8]) -> Result<StoredBytes, String> {
    let key = store::key_for(store::KIND_BINARY_JSON, source);
    if let Some(found) = store.and_then(|s| s.get(&key)).filter(|b| store::validate_bjson(b)) {
        return Ok(found);
    }
    // (read as `rojo build` 7.6.1 reads a JSON module: lenient JSONC, strict JSON as serde_json reads it)
    let parsed = crate::project::data_files::json_module(source)?.ok_or_else(|| JSON_RUNS_SOURCE.to_string())?;
    let encoded = store::encode_bjson(&parsed);
    let arc: std::sync::Arc<[u8]> = std::sync::Arc::from(encoded.into_boxed_slice());
    if let Some(store) = store {
        store.put(key, arc.clone());
    }
    Ok(StoredBytes::owned(arc))
}

impl Prefetch {
    /// Reads `paths` ahead, with the default repo's module store (a host whose engines are that repo's)
    pub fn start(paths: Vec<String>) -> std::sync::Arc<Prefetch> {
        Self::start_with(store::default_store(), paths)
    }

    /// Reads `paths` ahead for a run of `repo` (its engine's options'): what the reading ahead compiles is kept in that
    /// run's module store, where its requires look and where the run keeps the rest of its state. With the default
    /// repo's store, a run of another repo left its bytecode in a folder none of its later runs read.
    pub fn start_in(repo: &std::path::Path, paths: Vec<String>) -> std::sync::Arc<Prefetch> {
        Self::start_with(store::for_repo(repo), paths)
    }

    #[doc(hidden)]
    pub fn start_with(disk: Option<std::sync::Arc<store::Store>>, paths: Vec<String>) -> std::sync::Arc<Prefetch> {
        let prefetch = std::sync::Arc::new(Prefetch { ready: std::sync::Mutex::new(std::collections::HashMap::new()) });
        let shared = prefetch.clone();
        let _ = std::thread::Builder::new().name("r-interface-prefetch".into()).spawn(move || {
            use rayon::prelude::*;
            let Ok(pool) = rayon::ThreadPoolBuilder::new().num_threads(4).thread_name(|_| "r-interface-prefetch".into()).build() else { return };
            pool.install(|| {
                paths.par_iter().for_each(|path| {
                    let lua_source = path.ends_with(".lua") || path.ends_with(".luau");
                    let Ok(read) = load_file(path, lua_source, true, true, holds_text(false), disk.as_deref()) else { return };
                    if (path.ends_with(".json") || path.ends_with(".jsonc"))
                        && let Some(source) = read.text.bytes()
                    {
                        let _ = parse_bjson_cached(disk.as_deref(), &source);
                    }
                    if let Ok(mut ready) = shared.ready.lock() {
                        ready.insert(path.clone(), read);
                    }
                });
            });
            if let Some(disk) = disk {
                disk.flush();
            }
        });
        prefetch
    }

    /// The read of `path` made ahead, handed over once. Outside a batch on frozen files the file may have been written
    /// since: the read is handed over only when its stamp answers for the content ([`FileRead::settled`]) and is the
    /// file's whole stamp now ([`crate::files::FileStamp`]: its id, length and both of its times), else it is dropped
    /// and the caller reads the file as it is.
    #[doc(hidden)]
    pub fn take(&self, path: &str) -> Option<FileRead> {
        let read = self.ready.lock().ok()?.remove(path)?;
        if is_batch_frozen() {
            return Some(read);
        }
        let fresh = read.settled && read.stamp.as_ref().is_some_and(crate::files::FileStamp::strict) && crate::files::file_stamp(std::path::Path::new(path)) == read.stamp;
        fresh.then_some(read)
    }
}

/// Roblox compiles scripts at optimization level 2 (a UI library detects O2 through debug.info).
/// Scripts see the engine's `typeof` (Vector3 for native vectors, registered table types), so
/// the compiler must not fold or fast-call the builtin.
/// Vector3.new compiles as the VM's vector constructor (a fast call), as Roblox compiles it.
/// Constants fold in the float mode that flushes subnormal results, as Roblox's script loader folds them (lua/float_mode.rs): the
/// same in every run context, so the bytecode this compiler makes (kept by [`CompiledSources`], [`Prefetch`] and a loopback run's
/// sides) serves every engine.
/// A field read through one of [`FIELD_GLOBALS`] is read each time the code runs, as a client reads it.
pub fn compiler() -> Compiler {
    // (typeof is a builtin, as in Roblox, whose client runs a script's `typeof(x)` as a fast call: the VM's builtin names r-engine's
    // values as r-engine's typeof does, raw.rs typeof_function; measured in tools/cost-parity's env rows. The compiler leaves the
    // typeof of a constant vector to the VM, which names it Vector3, rather than folding it to "vector": Luau has done so
    // since LuauCompileTypeofFold's behaviour became its only one)
    FIELD_GLOBALS.iter().fold(
        Compiler::new().set_optimization_level(2).set_vector_ctor("Vector3.new").set_vector_type("Vector3").add_mutable_global(super::super::float_mode::COMPILE_FLUSH),
        |compiler, name| compiler.add_mutable_global(*name),
    )
}

/// The globals whose fields a script reads each time its code runs: the global is resolved when the script loads, as other
/// globals are, but `workspace.Gravity` or `game.Players.LocalPlayer` is no import resolved with it, so it reads the value of
/// the moment, not the one the chunk loaded with (patches/luau/11-compiler-g-written.patch, "@fields:"). Measured in a playing
/// client and a server (Studio 0.747, tools/parity/probes/field_imports.luau): a field of these written through a local reads
/// the new value through the global (Workspace.DistributedGameTime, which moves every frame, Gravity, CurrentCamera.CFrame, a
/// renamed child, script.Name, game.Name, shared.X), while a chain through Enum is resolved at load (`Enum.KeyCode.A` cost a
/// client 0.7 ns a read, a local's `.A` 26). `workspace.Gravity` cost a client 32.2 ns against 30.7 for the same read through a
/// local, `game.Workspace` 42.9 against 42.8: the global's import, then the field read each time.
pub const FIELD_GLOBALS: &[&str] = &["@fields:game", "@fields:Game", "@fields:workspace", "@fields:Workspace", "@fields:script", "@fields:shared"];

/// Compiler for `--native` `debug.loadmodule`: leaves sandbox-overridden globals mutable so `setfenv`
/// sandboxes can keep `safeenv` (fastcalls, inline `pairs`/`ipairs`, native codegen without deopts)
/// while still reading live overrides for `require`, `script`, timers, `_G`, and `shared`.
pub fn loadmodule_compiler() -> Compiler {
    compiler()
        .add_mutable_global("require")
        .add_mutable_global("script")
        .add_mutable_global("delay")
        .add_mutable_global("tick")
        .add_mutable_global("time")
        .add_mutable_global("DateTime")
        .add_mutable_global("os")
        .add_mutable_global("task")
        .add_mutable_global("_G")
        .add_mutable_global("shared")
        .add_mutable_global("print")
        .add_mutable_global("warn")
        .add_mutable_global("math")
}

/// Explicit descriptor of [`engine_compiler`]'s options, hashed into both the pack ABI and kind-5 keys.
#[doc(hidden)]
pub const ENGINE_COMPILER_OPTIONS_DESCRIPTOR: &str = "engine:opt=2;disabled=typeof;mutable=compile_flush";

/// The engine's own Luau (the prelude, services, vector3.luau), whose `Vector3` is Lune's.
pub fn engine_compiler() -> Compiler {
    Compiler::new().set_optimization_level(2).set_disabled_builtins(["typeof"]).add_mutable_global(super::super::float_mode::COMPILE_FLUSH)
}

/// What the engine's compiler makes of a probe, hashed together with the pinned Luau compiler/patch
/// identity and explicit compiler options: part of an engine chunk's key in the module store
/// ([`engine_store_key`]), so any compiler, patch, or option change invalidates cached kind-5 bytecode.
#[doc(hidden)]
pub fn engine_compiler_digest() -> &'static [u8; 32] {
    static DIGEST: std::sync::OnceLock<[u8; 32]> = std::sync::OnceLock::new();
    DIGEST.get_or_init(|| {
        // (what the engine compiler's options change: the builtin it disables, its mutable global, an import, a folded constant)
        let probe = format!(
            "local t = typeof(workspace)\nlocal f = {}\nlocal n = math.abs(-1) + 2 ^ 10\nlocal v = Vector3.new(1, 2, 3)\nreturn {{ t, f, n, v }}\n",
            super::super::float_mode::COMPILE_FLUSH
        );
        let mut material = Vec::with_capacity(512);
        material.extend_from_slice(store::LUAU_COMPILER_IDENTITY.as_bytes());
        material.push(0);
        material.extend_from_slice(ENGINE_COMPILER_OPTIONS_DESCRIPTOR.as_bytes());
        material.push(0);
        material.extend_from_slice(super::super::float_mode::COMPILE_FLUSH.as_bytes());
        material.push(u8::from(super::super::float_mode::supported()));
        match engine_compiler().compile(probe.as_bytes()) {
            Ok(bytecode) => material.extend_from_slice(&bytecode),
            Err(error) => material.extend_from_slice(error.to_string().as_bytes()),
        }
        store::sha256(&material)
    })
}

/// [`ensure_engine_bytecode_with`] and the engine's compiler. `disk` names the module store, and is asked only for a chunk
/// this process does not keep yet: the store of the engine that first needs the chunk, where its scripts' bytecode is.
#[doc(hidden)]
pub fn engine_luau_sources() -> [&'static str; 6] {
    [
        super::super::stubs::SERVICES,
        super::super::globals::PRELUDE,
        super::super::globals::VECTOR3,
        super::super::stubs::SERVER,
        super::super::stubs::RIGS_SOURCE,
        crate::loopback::remotes::LOOPBACK,
    ]
}

/// Each module's result, for the modules that returned (diagnostics: `lua::holders`).
impl ModuleRecords {
    pub fn results(&self) -> Vec<(InstanceId, LuaValue)> {
        self.records.iter().filter(|((vm, _, _), _)| *vm == Vm::Game).filter_map(|(&(_, module, _), record)| Some((module, record.result.clone()?))).collect()
    }

    /// Cached result for `(vm, module)` when it has already loaded (`Status::Done`), for the direct C-API require fast path
    /// (lua/builtins.rs), which takes no module of the harness's own tree ([`harness_owned`]): the shared record alone.
    #[inline]
    #[doc(hidden)]
    pub fn cached_result(&self, vm: Vm, module: InstanceId) -> Option<Option<&LuaValue>> {
        self.records.get(&(vm, module, false)).filter(|record| record.status == Status::Done).map(|record| record.result.as_ref())
    }
}
