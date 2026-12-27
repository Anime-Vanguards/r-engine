//! The `R_ENGINE_*` and `R_INTERFACE_*` switches a run can read, read through one place, so that a job knows which of them it read
//! and an `r-engine run --batch-stream` job can carry its own values for them (record/batch_stream.rs).
//!
//! - **What a job read** (`envReads`): every [`Key`] read on the job's thread, or on a physics helper thread working for it
//!   (world/physics/parallel.rs), and every key read outside any job (at the process's start, on a shared thread), which
//!   every job counts as read. A run whose result depends on a switch reads it here, so a job whose list lacks a switch
//!   gives the same result whatever that switch is set to.
//! - **Complete or not** (`envReadsComplete`): a read through a name (`var_os_named`) that is a `R_ENGINE_`/`R_INTERFACE_` name but no
//!   key of the registry marks the job's list incomplete, as does `R_ENGINE_ENV_TRACK=0`, which also stops the noting.
//! - **A job's own values** (`envOverrides`): a job made with [`Job::new`] answers its keys with its values (or unset) in
//!   place of the process's, on its thread and its helpers'.
//!
//! With no job on the thread, or a key the job does not set, a read is the process's environment as `std::env` reads it:
//! [`var`] and [`with`] read it each time, [`cached`] once a process into the switch's own `OnceLock`, as the switches
//! read it before. The keys a run never reads during a job (a service's, a profiler's, a test child's) are listed in
//! [`PROCESS`] and read with `std::env` where they are; `tests::every_switch_read_is_tracked` scans `src/` for reads
//! past this module.

use std::cell::{Cell, RefCell};
use std::ffi::{OsStr, OsString};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

macro_rules! keys {
    ($($key:ident,)*) => {
        /// A switch a run can read: the environment variable of its name ([`Key::name`])
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Key {
            $($key,)*
        }

        /// Every key, by its index
        const ALL: &[Key] = &[
            $(Key::$key,)*
        ];

        /// Every key's variable name, by its index
        pub const NAMES: &[&str] = &[
            $(stringify!($key),)*
        ];
    };
}

// One key a line, in name order (a new switch is a new line: merges of two new switches never conflict).
keys! {
    R_ENGINE_AERO,
    R_ENGINE_AERO_SHIELD,
    R_ENGINE_AERO_SHIELD_LAG,
    R_ENGINE_ALIGN_RESPONSE_FLOOR,
    R_ENGINE_ANCHORED_FIRST_FRAME,
    R_ENGINE_ANIM_CONSTRAINT_READS,
    R_ENGINE_AUTO_OWNER_DISTANCE,
    R_ENGINE_CLIENT_PROFILE,
    R_ENGINE_DENSE_MOTION,
    R_ENGINE_DESTROY_CONSTRAINT_PASS,
    R_ENGINE_DEVICE,
    R_ENGINE_DISABLE_WORK_JIT,
    R_ENGINE_FROZEN_CLOCK,
    R_ENGINE_GUI_LAYOUT,
    R_ENGINE_HOST_BACKSTOP,
    R_ENGINE_HUMANOID_PAIRED_TRANSLATION,
    R_ENGINE_HUMANOID_STEADY,
    R_ENGINE_HUMANOID_WALK,
    R_ENGINE_LAZY_LOAD,
    R_ENGINE_LEGACY_WELDED_MASS,
    R_ENGINE_LOADED_PLANS,
    R_ENGINE_LOCALIZED_PLACES,
    R_ENGINE_LOOPBACK_CLIENT_LATENCY,
    R_ENGINE_LOOPBACK_OWN_HASH_IDS,
    R_ENGINE_LOOPBACK_SHARE_PLAN,
    R_ENGINE_LOOPBACK_THREADS,
    R_ENGINE_MAKE_JOINTS,
    R_ENGINE_MASS_ORDER,
    R_ENGINE_MATCH_PLACES,
    R_ENGINE_MATERIAL_VARIANT_PHYSICS,
    R_ENGINE_MAX_SCRIPT_TIMEOUTS,
    R_ENGINE_MAX_WALL_SECONDS,
    R_ENGINE_MODULE_CACHE,
    R_ENGINE_MOTION_HOOKS,
    R_ENGINE_MOTION_SLOTS,
    R_ENGINE_MOVE_NEEDS_OWNER,
    R_ENGINE_NATIVE_MODEL_BOUNDS,
    R_ENGINE_NG_BOX_UNIT_SAT,
    R_ENGINE_PHYSICS,
    R_ENGINE_PHYSICS_BIRTH_TICKS,
    R_ENGINE_PHYSICS_LAZY_MESH_COLLIDERS,
    R_ENGINE_PHYSICS_TIMING,
    R_ENGINE_PHYSICS_WORLD_PHASE,
    R_ENGINE_RANDOM_SEED,
    R_ENGINE_RECENT_MERGE,
    R_ENGINE_RECORDER_COMPACT_FILE,
    R_ENGINE_RECORDER_SHED_STREAMED,
    R_ENGINE_RECORD_GUI_PROPS,
    R_ENGINE_RECORD_WALK_INCREMENTAL,
    R_ENGINE_REGROUP_ONCE,
    R_ENGINE_RESIZE_OVERLAP,
    R_ENGINE_ROTATE_HINGE,
    R_ENGINE_SCRIPT_TIMEOUT,
    R_ENGINE_SNAPSHOT_SHARE_PLAN,
    R_ENGINE_STANDBY_COMPACT,
    R_ENGINE_TERRAIN_VOXELS,
    R_ENGINE_TIMING_CHECK,
    R_ENGINE_TIMING_PROBES,
    R_ENGINE_TURN_ABOUT_OFFSET,
    R_ENGINE_TURN_MAP,
    R_ENGINE_TYPED_DELTA,
    R_ENGINE_UNEMULATED,
    R_ENGINE_WALK_EACH,
    R_ENGINE_WALK_FLIGHT,
    R_ENGINE_WALK_FLOORS,
    R_ENGINE_WALK_GROUPS,
    R_ENGINE_WALK_LANES,
    R_ENGINE_WALK_LOOSE,
    R_ENGINE_WALK_MIXED,
    R_ENGINE_WALK_MIXED_CROWDED,
    R_ENGINE_WALK_PLACED,
    R_ENGINE_WALK_POSES,
    R_ENGINE_WALK_REACH,
    R_ENGINE_WALK_SCREEN,
    R_ENGINE_WALK_SLEEP,
    R_ENGINE_WALK_SLICES,
    R_ENGINE_WALK_TILES,
    R_ENGINE_WALK_TURNED,
    R_ENGINE_WORK_COUNTERS,
    R_ENGINE_WORK_JIT_THRESHOLD,
    R_INTERFACE_BOOT_PACK,
    R_INTERFACE_CAMERA,
    R_INTERFACE_CLOCK,
    R_INTERFACE_EPOCH,
    R_INTERFACE_LAYOUT_STATS,
    R_INTERFACE_PLACE_ID,
    R_INTERFACE_PLAYER,
    R_INTERFACE_PLAYER_DISPLAY,
    R_INTERFACE_PLAYER_ID,
    R_INTERFACE_REAL_CLOCK,
    R_INTERFACE_ROBLOX_CONTENT,
    R_INTERFACE_ROTATION_CLIPPING,
    R_INTERFACE_SCREEN_UISCALE,
    R_INTERFACE_VERBOSE,
}

/// The variables no run reads during a job, each read with `std::env` where it is: where a process keeps its
/// state and caches, its service, its asset worker and its host link (read once, before any job), its profilers (which write
/// their own files, never a run's output), the children of tests, and the physics helpers' thread count (world/physics/parallel.rs:
/// the same result bits at any count). A name here is never a [`Key`].
pub const PROCESS: &[&str] = &[
    "RAYON_NUM_THREADS",
    "R_ENGINE_ASSET_WORKER",
    "R_ENGINE_ASSET_WORKER_ARGS",
    "R_ENGINE_ASSET_WORKER_ERROR",
    "R_ENGINE_BATCH_STREAM",
    "R_ENGINE_BYTECODE_CACHE",
    "R_ENGINE_CALIBRATE_SESSIONS",
    "R_ENGINE_CLIENT_PROFILE_TEST_CHILD",
    "R_ENGINE_CLIP_WARM",
    "R_ENGINE_ENV_TRACK",
    "R_ENGINE_HOST_CALL",
    "R_ENGINE_HOST_TOKEN",
    "R_ENGINE_HW_COUNTERS",
    "R_ENGINE_HW_PIN",
    "R_ENGINE_JOB_PARALLEL_TOKENS",
    "R_ENGINE_LAUNCH_PROFILE_CHILD",
    "R_ENGINE_MODSTORE_FROZEN_CHILD",
    "R_ENGINE_MODSTORE_HOLD_LOCK",
    "R_ENGINE_MODSTORE_HOLD_READY",
    "R_ENGINE_MODSTORE_STRESS_DIR",
    "R_ENGINE_MODSTORE_STRESS_TRIES",
    "R_ENGINE_MODSTORE_STRESS_WORKER",
    "R_ENGINE_MODSTORE_STRESS_WORKERS",
    "R_ENGINE_PACK_BATCH",
    "R_ENGINE_PARENT_WATCH",
    "R_ENGINE_PROFILE",
    "R_ENGINE_PROFILE_COUNTERS",
    "R_ENGINE_PROFILE_OUT",
    "R_ENGINE_PROFILE_TOOL_HARNESS",
    "R_ENGINE_SERVE_IDLE",
    "R_ENGINE_SERVE_WORKERS",
    "R_ENGINE_SERVICE_LINK",
    "R_ENGINE_SHARED_CACHE",
    "R_ENGINE_SNAPSHOT_PLAN_CACHE",
    "R_ENGINE_VM_ASSERT_TEST_CHILD",
    "R_INTERFACE_BOUNDARY_PROFILE",
    "R_INTERFACE_CACHE_DIR",
    "R_INTERFACE_CHARGE_TALLY",
    "R_INTERFACE_ENGINE_DUMP",
    "R_INTERFACE_ENGINE_TIMINGS",
    "R_INTERFACE_LUAU_ALLOC_PROFILE",
    "R_INTERFACE_LUAU_ALLOC_STEP",
    "R_INTERFACE_LUAU_PROFILE",
    "R_INTERFACE_LUAU_PROFILE_CLOCK",
    "R_INTERFACE_LUAU_PROFILE_UNIT",
    "R_INTERFACE_PROFILE_CALLBACKS",
    "R_INTERFACE_STATE_DIR",
];

const COUNT: usize = NAMES.len();
const WORDS: usize = COUNT.div_ceil(64);

impl Key {
    /// The environment variable's name
    pub fn name(self) -> &'static str {
        NAMES[self as usize]
    }

    /// The key of a variable's name
    pub fn from_name(name: &str) -> Option<Key> {
        NAMES.iter().position(|known| *known == name).map(|index| ALL[index])
    }

    #[doc(hidden)]
    pub fn word_bit(self) -> (usize, u64) {
        (self as usize / 64, 1u64 << (self as usize % 64))
    }
}

/// Every key's name, in order
pub fn names() -> &'static [&'static str] {
    NAMES
}

/// One job's view of the switches: its own values and what it read
pub struct Job {
    /// By key: `Some(Some(value))` set to `value`, `Some(None)` unset, `None` the process's
    overrides: Box<[Option<Option<OsString>>]>,
    reads: [AtomicU64; WORDS],
    unknown: AtomicBool,
}

/// What a job read: the names of the keys, in order, and whether that list is complete
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reads {
    pub names: Vec<&'static str>,
    pub complete: bool,
}

impl Job {
    /// A job whose keys of `overrides` are set to their values (`None`: unset) in place of the process's. A name that is no
    /// key is refused: nothing reads it through here, so the job could not have it.
    pub fn new<'a>(overrides: impl IntoIterator<Item = (&'a str, Option<&'a str>)>) -> Result<Arc<Job>, String> {
        let mut table: Vec<Option<Option<OsString>>> = vec![None; COUNT];
        for (name, value) in overrides {
            if name == "RAYON_NUM_THREADS" {
                return Err("envOverrides: RAYON_NUM_THREADS is the process's; a job asks for its physics threads with maxThreads".into());
            }
            let Some(key) = Key::from_name(name) else {
                return Err(format!("envOverrides: {name} is not a switch a run reads (src/env_track.rs lists them)"));
            };
            table[key as usize] = Some(value.map(OsString::from));
        }
        Ok(Arc::new(Job { overrides: table.into_boxed_slice(), reads: [const { AtomicU64::new(0) }; WORDS], unknown: AtomicBool::new(false) }))
    }

    /// The keys this job sets, as bits
    fn overridden(&self) -> [u64; WORDS] {
        let mut bits = [0; WORDS];
        for (index, own) in self.overrides.iter().enumerate() {
            if own.is_some() {
                bits[index / 64] |= 1 << (index % 64);
            }
        }
        bits
    }

    /// The keys this job read so far, with those read outside any job
    pub fn reads(&self) -> Reads {
        let mut names = Vec::new();
        for key in ALL {
            let (word, bit) = key.word_bit();
            if (self.reads[word].load(Ordering::Relaxed) | AMBIENT[word].load(Ordering::Relaxed)) & bit != 0 {
                names.push(key.name());
            }
        }
        let complete = tracking() && !self.unknown.load(Ordering::Relaxed) && !AMBIENT_UNKNOWN.load(Ordering::Relaxed);
        Reads { names, complete }
    }
}

/// The thread's job, the keys it noted for that job already and the keys the job sets (so a switch read every step costs two
/// tests unless the job sets it)
struct Here {
    job: RefCell<Option<Arc<Job>>>,
    seen: Cell<[u64; WORDS]>,
    overridden: Cell<[u64; WORDS]>,
}

thread_local! {
    static HERE: Here = const { Here { job: RefCell::new(None), seen: Cell::new([0; WORDS]), overridden: Cell::new([0; WORDS]) } };
}

/// Keys read outside any job: every job counts them as read
#[doc(hidden)]
pub static AMBIENT: [AtomicU64; WORDS] = [const { AtomicU64::new(0) }; WORDS];
#[doc(hidden)]
pub static AMBIENT_UNKNOWN: AtomicBool = AtomicBool::new(false);

/// `R_ENGINE_ENV_TRACK=0` stops the noting: every job's list is then empty and incomplete
#[doc(hidden)]
pub fn tracking() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("R_ENGINE_ENV_TRACK").is_none_or(|value| value != "0"))
}

/// Notes `key` as read by the thread's job (outside any job: by every job), once a job
fn note(here: &Here, key: Key) {
    if !tracking() {
        return;
    }
    let (word, bit) = key.word_bit();
    let mut seen = here.seen.get();
    seen[word] |= bit;
    here.seen.set(seen);
    match here.job.borrow().as_deref() {
        Some(job) => job.reads[word].fetch_or(bit, Ordering::Relaxed),
        None => AMBIENT[word].fetch_or(bit, Ordering::Relaxed),
    };
}

/// `f` of the thread's job's own value of `key` (`Some`: set, or unset) or of `None` (the process's is the value), `key` noted
/// as read
fn job_value<R>(key: Key, f: impl FnOnce(Option<Option<&OsStr>>) -> R) -> R {
    if crate::testing::on() {
        READS_HERE.with(|count| count.set(count.get() + 1));
    }
    let (word, bit) = key.word_bit();
    let mut f = Some(f);
    let own = HERE.try_with(|here| {
        if here.seen.get()[word] & bit == 0 {
            note(here, key);
        }
        if here.overridden.get()[word] & bit == 0 {
            return None;
        }
        let job = here.job.borrow();
        let value = job.as_ref().and_then(|job| job.overrides[key as usize].as_ref()).map(|value| value.as_deref());
        f.take().map(|f| f(value))
    });
    match (own, f.take()) {
        (Ok(Some(result)), _) => result,
        (Ok(None), Some(f)) => f(None),
        // (a read while the thread's locals are going: outside any job)
        (Err(_), Some(f)) => {
            AMBIENT[word].fetch_or(bit, Ordering::Relaxed);
            f(None)
        }
        (_, None) => unreachable!("job_value's function runs once"),
    }
}

/// `f` of `key`'s value now (the job's, else the process's as `std::env::var_os` reads it), noted as read
pub fn with_os<R>(key: Key, f: impl FnOnce(Option<&OsStr>) -> R) -> R {
    job_value(key, |own| match own {
        Some(value) => f(value),
        None => f(std::env::var_os(key.name()).as_deref()),
    })
}

/// `f` of `key`'s value now as text (`None`: unset or not Unicode, as `std::env::var(..).ok()`), noted as read
pub fn with<R>(key: Key, f: impl FnOnce(Option<&str>) -> R) -> R {
    with_os(key, |value| f(value.and_then(OsStr::to_str)))
}

/// `key`'s value now, as `std::env::var_os` reads it (the job's own first), noted as read
pub fn var_os(key: Key) -> Option<OsString> {
    with_os(key, |value| value.map(OsStr::to_os_string))
}

/// `key`'s value now as text, as `std::env::var(..).ok()` reads it (the job's own first), noted as read
pub fn var(key: Key) -> Option<String> {
    with(key, |value| value.map(str::to_owned))
}

/// A switch a process reads once: `f` of the process's value, kept in the switch's `cell` (as its `OnceLock` kept it before),
/// unless the thread's job sets its own, which is `f`'s then. Noted as read every time.
pub fn cached<T: Copy>(key: Key, cell: &OnceLock<T>, f: impl Fn(Option<&str>) -> T) -> T {
    job_value(key, |own| match own {
        Some(value) => f(value.and_then(OsStr::to_str)),
        None => *cell.get_or_init(|| f(std::env::var(key.name()).ok().as_deref())),
    })
}

/// [`cached`] of a switch read as `std::env::var_os` reads it
pub fn cached_os<T: Copy>(key: Key, cell: &OnceLock<T>, f: impl Fn(Option<&OsStr>) -> T) -> T {
    job_value(key, |own| match own {
        Some(value) => f(value),
        None => *cell.get_or_init(|| f(std::env::var_os(key.name()).as_deref())),
    })
}

/// A variable read through its name: a key's as [`var_os`] reads it; a `R_ENGINE_`/`R_INTERFACE_` name that is neither a key nor a
/// [`PROCESS`] variable marks the job's list incomplete; any other name is the process's.
pub fn var_os_named(name: &str) -> Option<OsString> {
    if let Some(key) = Key::from_name(name) {
        return var_os(key);
    }
    if (name.starts_with("R_ENGINE_") || name.starts_with("R_INTERFACE_")) && !PROCESS.contains(&name) {
        note_unknown();
    }
    std::env::var_os(name)
}

/// [`var_os_named`] as text (`std::env::var(..).ok()`)
pub fn var_named(name: &str) -> Option<String> {
    var_os_named(name).and_then(|value| value.into_string().ok())
}

/// Sets the thread's job's own values in the environment of `process`, which is to run what the job runs (nothing without a job)
pub fn give_job_values(process: &mut std::process::Command) {
    let Some(job) = current() else { return };
    for (key, own) in ALL.iter().zip(&job.overrides) {
        match own {
            Some(Some(value)) => process.env(key.name(), value),
            Some(None) => process.env_remove(key.name()),
            None => continue,
        };
    }
}

fn note_unknown() {
    match HERE.try_with(|here| here.job.borrow().as_ref().map(|job| job.unknown.store(true, Ordering::Relaxed)).is_some()) {
        Ok(true) => {}
        _ => AMBIENT_UNKNOWN.store(true, Ordering::Relaxed),
    }
}

/// The thread's job until this is dropped (then the one before it): [`enter`]
pub struct Entered {
    previous: Option<Arc<Job>>,
    seen: [u64; WORDS],
    overridden: [u64; WORDS],
}

/// Makes `job` the thread's (`None`: no job) until the returned guard drops
pub fn enter(job: Option<Arc<Job>>) -> Entered {
    let overridden = job.as_deref().map_or([0; WORDS], Job::overridden);
    HERE.with(|here| Entered { previous: here.job.replace(job), seen: here.seen.replace([0; WORDS]), overridden: here.overridden.replace(overridden) })
}

impl Drop for Entered {
    fn drop(&mut self) {
        let previous = self.previous.take();
        let (seen, overridden) = (self.seen, self.overridden);
        let _ = HERE.try_with(|here| {
            here.job.replace(previous);
            here.seen.set(seen);
            here.overridden.set(overridden);
        });
    }
}

/// The thread's job (a helper thread working for it adopts it: [`adopt`])
pub fn current() -> Option<Arc<Job>> {
    HERE.try_with(|here| here.job.borrow().clone()).ok().flatten()
}

/// Makes `job` (`None`: no job) this thread's from now on, unless it is already: a physics helper thread runs each task in the
/// view of the thread that dispatched it (world/physics/parallel.rs), so its job changes only when another job's tasks come
pub fn adopt(job: Option<&Arc<Job>>) {
    let _ = HERE.try_with(|here| {
        let same = match (here.job.borrow().as_ref(), job) {
            (Some(own), Some(job)) => Arc::ptr_eq(own, job),
            (None, None) => true,
            _ => false,
        };
        if !same {
            here.job.replace(job.cloned());
            here.seen.set([0; WORDS]);
            here.overridden.set(job.map_or([0; WORDS], |job| job.overridden()));
        }
    });
}

thread_local! {
    static READS_HERE: Cell<u64> = const { Cell::new(0) };
}

/// How many switch reads this thread made (tests: what the reads cost a job)
#[doc(hidden)]
pub fn reads_here() -> u64 {
    READS_HERE.with(Cell::get)
}
