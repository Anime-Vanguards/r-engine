//! `r-engine serve`: a warm process that runs `r-engine record` / `r-engine run` jobs, so a recording does not
//! pay for starting the engine, the bundle worker and the caches each time. It keeps the
//! reflection database, module sources and their bytecode ([`modules::reuse_compiled_modules`])
//! and asset manifest bundles converted (one store its workers share:
//! [`crate::project::model_assets::keep_bundles_in`]); every job still gets its own engine, VM and
//! DataModel, dropped after its reply. Its workers ([`default_workers`]) run jobs side by side. A
//! worker whose recording's (or run's) harness called `Context.Checkpoint()` runs the next one with the
//! same command and arguments ahead, up to that call, and the job that asks for it goes on from there
//! when what it read is unchanged (crate::record::prepare).
//!
//! `r-engine serve` listens on 127.0.0.1 (a port the OS assigns) and records itself in
//! `<state dir>/services/<build>-<env>.json` (`build`: the binary, [`build_id`]; `env`: the
//! environment variables a run reads, [`env_digest`]), so a client finds the service that runs
//! its own build with its own environment. [`client`] (`r-engine record --service ...`) starts one when
//! it is missing. Requests need an `X-R-Engine: 1` header, a local Host and an `X-R-Engine-Token` made for the service from
//! this account's token ([`token`]), all told from the request's head before any of its body is read.
//!
//! - `GET /health`: build, pid, uptime, job counters, prepared recordings (made, used, stale, held)
//! - `POST /job`: `{"command": "record" | "run" | "warm", "args": [...]}` (paths absolute) →
//!   `{"code", "stdout", "stderr"}`: what the command would have printed and its exit code (`warm`:
//!   `r-engine serve --warm`, record::run::warm)
//! - `POST /shutdown`: exits once running jobs finish
//!
//! It runs in its state dir and exits after `--idle` seconds without jobs (default 20, [`IDLE_EXIT`]);
//! health requests and runs prepared ahead are not jobs. A job lives no longer than its client (exit 125).

pub mod client;
pub mod http;
pub use r_engine_top::serve::token;

use std::{
    collections::VecDeque,
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    launch,
    lua::modules,
    record::{prepare, run as command},
};

/// What a service's record file holds.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ServiceInfo {
    pub port: u16,
    pub pid: u32,
    /// The binary the service runs ([`build_id`]: its starter's, the service runs a copy)
    pub build: String,
    /// The environment it runs jobs with ([`env_digest`])
    pub env: String,
    pub started: u64,
    /// The executable the starting client ran: a newer build of it replaces this service
    pub source: Option<String>,
    /// What a request's [`token::proof`] is made for, with the port (none in the record of a service from before tokens)
    #[serde(default)]
    pub nonce: String,
}

pub fn services_dir(state_dir: &Path) -> PathBuf {
    state_dir.join("services")
}

pub fn record_path(state_dir: &Path, build: &str, env: &str) -> PathBuf {
    services_dir(state_dir).join(format!("{build}-{env}.json"))
}

/// Identifies the running binary: version, size and modification time of the executable.
pub fn build_id() -> String {
    let exe = std::env::current_exe().ok();
    let meta = exe.as_ref().and_then(|exe| std::fs::metadata(exe).ok());
    let modified = meta.as_ref().and_then(|meta| meta.modified().ok()).and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map(|time| time.as_millis()).unwrap_or(0);
    format!("{}-{}-{}", env!("CARGO_PKG_VERSION"), meta.map(|meta| meta.len()).unwrap_or(0), modified)
}

/// Lets the asset worker that a service starts use a Roblox account for private assets (`1`). The engine only passes it on.
const ACCOUNT_SETTING: &str = "ROBLOX_ASSET_DELIVERY_USE_COOKIE";

/// The environment variables a run can read, hashed: a job runs in a service started with the same.
/// (The engine's R_INTERFACE_* / R_ENGINE_*, r-object's R_OBJECT_* and its account setting, LOCALAPPDATA.)
/// Only an unkeyed 64-bit hash of their values reaches disk (the service record's name), never the values.
pub fn env_digest() -> String {
    use std::hash::{Hash, Hasher};
    if crate::is_standalone_binary() {
        // The key is the environment the service is started with and its workers receive (launch::worker_environment),
        // so the same environment always reaches the same service, and any variable that differs reaches another.
        let mut hasher = rustc_hash::FxHasher::default();
        launch::worker_environment().hash(&mut hasher);
        return format!("{:016x}", hasher.finish());
    }
    let mut variables: Vec<(String, String)> = std::env::vars_os()
        .filter_map(|(name, value)| Some((name.into_string().ok()?, value.to_string_lossy().into_owned())))
        .filter(|(name, _)| {
            let upper = name.to_ascii_uppercase();
            ["R_INTERFACE_", "R_ENGINE_", "R_OBJECT_"].iter().any(|prefix| upper.starts_with(prefix)) || upper == "LOCALAPPDATA" || upper == ACCOUNT_SETTING
        })
        .map(|(name, value)| (name.to_ascii_uppercase(), value))
        // (the default client profile's files as the service reads them, from the client's folder: launch::path_variables)
        .map(|(name, value)| if name == crate::client_profile::ENV { (name, crate::client_profile::absolute_spec(&value)) } else { (name, value) })
        .collect();
    crate::sort::ord(&mut variables);
    let mut hasher = rustc_hash::FxHasher::default();
    variables.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// The state dir of the default repo, for a command that has no explicit one. A standalone r-engine can lack a per-user
/// cache folder: this prints that as `<command>: <reason>` and returns `None`, and the caller exits with code 2.
fn default_state_dir(command: &str) -> Option<PathBuf> {
    match crate::try_state_dir(&crate::default_repo()) {
        Ok(dir) => Some(dir),
        Err(error) => {
            eprintln!("{command}: {error}");
            None
        }
    }
}

/// How long a service waits for its next job before it exits unless told (`--idle`, else R_ENGINE_SERVE_IDLE). What it keeps warm (compiled
/// modules, the reflection, converted bundles) saves a sim ~0.2 s and ~0.4 core-s; held idle, it is
/// ~400 MB: the jobs of a burst (a batch, @align passes, a tool's sims between their renders) come
/// within this of each other, and a lone sim later starts a service again.
const IDLE_EXIT: Duration = Duration::from_secs(20);

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|time| time.as_secs()).unwrap_or(0)
}

const USAGE: &str = "usage: r-engine serve [--idle <s>] [--workers <n>] [--state-dir <dir>]   run the service in the foreground (a client starts one detached when missing);
                                                                     --idle: seconds without a job before it exits (default R_ENGINE_SERVE_IDLE, else 20)
                                                                     --workers: jobs at once (default R_ENGINE_SERVE_WORKERS, else one per 4 hardware threads and 4 GB, 1-4)
       r-engine serve --status | --stop                                    the state dir's services: their health, or ask them to exit
       r-engine serve --warm [record's engine options]                    start this build's service when missing and read in what a first recording of the
                                                                     project reads (compiled modules, the bundles recent recordings imported, the
                                                                     project scan, the Studio hierarchy); records nothing; prints a JSON summary";

/// `r-engine serve`'s options, and whether a value follows each.
const OPTIONS: [(&str, bool); 8] = [("--state-dir", true), ("--build", true), ("--env", true), ("--source", true), ("--idle", true), ("--workers", true), ("--status", false), ("--stop", false)];

/// `r-engine serve [--state-dir <dir>] [--build <id>] [--env <digest>] [--source <exe>] [--idle <s>]
/// [--workers <n>]`, `r-engine serve --status`, `r-engine serve --stop`, `r-engine serve --help`.
pub fn cli(argv: &[String]) -> i32 {
    let args = launch::split_equals(argv);
    // (`--warm` takes record's engine options, not serve's)
    if args.first().is_some_and(|arg| arg == "--warm") {
        return client::warm(&args[1..]);
    }
    match check(&args) {
        Ok(true) => {
            println!("{USAGE}");
            return 0;
        }
        Err(error) => {
            eprintln!("r-engine serve: {error}\n{USAGE}");
            return 2;
        }
        Ok(false) => {}
    }
    let value = |key: &str| args.iter().position(|a| a == key).and_then(|i| args.get(i + 1)).cloned();
    // It may run from a link or a copy in its state dir: its checkout is its starter's. r-engine's own binary already chose that
    // in `init_binary` (and the first choice stands), so this is for a library host that calls `cli` itself,
    // which finds the starter's checkout the way a host does: the nearest `Cargo.lock`.
    let starter_checkout = value("--source").and_then(|source| crate::checkout_of(std::path::Path::new(&source)));
    if let Some(repo) = starter_checkout {
        crate::set_default_repo(repo);
    }
    // An explicit directory needs no per-user cache, so that lookup (which can fail) runs only without one
    let state_dir = match value("--state-dir") {
        Some(dir) => PathBuf::from(dir),
        None => match default_state_dir("r-engine serve") {
            Some(dir) => dir,
            None => return 2,
        },
    };
    if args.iter().any(|a| a == "--status") {
        for (info, health) in client::status(&state_dir) {
            println!("{}", json!({ "port": info.port, "pid": info.pid, "build": info.build, "env": info.env, "health": health }));
        }
        return 0;
    }
    if args.iter().any(|a| a == "--stop") {
        let stopped = client::stop(&state_dir);
        eprintln!("r-engine: asked {stopped} service(s) to exit");
        return 0;
    }
    // (the service runs in its state dir: relative ones are the caller's)
    let state_dir = std::path::absolute(&state_dir).unwrap_or(state_dir);
    let env = value("--env").unwrap_or_else(env_digest);
    for (name, value) in launch::path_variables() {
        // SAFETY: before this process starts any thread of its own
        unsafe { std::env::set_var(name, value) };
    }
    let options = ServeOptions {
        build: value("--build").unwrap_or_else(build_id),
        env,
        source: value("--source"),
        idle: value("--idle").or_else(|| std::env::var("R_ENGINE_SERVE_IDLE").ok()).and_then(|v| v.trim().parse().ok()).and_then(|seconds| Duration::try_from_secs_f64(seconds).ok()).unwrap_or(IDLE_EXIT),
        workers: value("--workers").and_then(|v| v.parse().ok()).unwrap_or_else(default_workers).clamp(1, 8),
        state_dir,
    };
    match serve(options) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("r-engine serve: {error}");
            1
        }
    }
}

/// `Ok(true)` when the arguments ask for the usage; an error names an option `r-engine serve` does not take
/// or one missing its value (it would otherwise start a service that waits for jobs).
#[doc(hidden)]
pub fn check(args: &[String]) -> Result<bool, String> {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return Ok(true);
    }
    let mut index = 0;
    while index < args.len() {
        index += match OPTIONS.iter().find(|(name, _)| *name == args[index]) {
            Some((_, false)) => 1,
            Some((_, true)) if index + 1 < args.len() => 2,
            Some((name, true)) => return Err(format!("{name} needs a value")),
            None => return Err(format!("unknown option {}", args[index])),
        };
    }
    Ok(false)
}

/// How many jobs a service runs at once unless told (`--workers`): R_ENGINE_SERVE_WORKERS, else one per 4
/// hardware threads and per 4 GB of memory, from 1 to 4. Callers share a service, and with one worker
/// their recordings waited in its queue; jobs are independent (an engine and a VM each), so running
/// them side by side changes no recording. A job's memory is bounded by [`wait_for_memory`].
pub fn default_workers() -> usize {
    if let Some(workers) = std::env::var("R_ENGINE_SERVE_WORKERS").ok().and_then(|value| value.trim().parse::<usize>().ok()) {
        return workers.clamp(1, 8);
    }
    let threads = std::thread::available_parallelism().map_or(1, |threads| threads.get());
    let memory_gb = memory().map_or(16, |(total, _)| (total >> 30) as usize);
    (threads / 4).min(memory_gb / 4).clamp(1, 4)
}

/// Sizes rayon's global pool before its first use (a command, a service). Runs list the project and read
/// ahead on it, which gains nothing past a few threads, and every thread's heap keeps pages committed:
/// a profile's rigs scene peaked at 330 MB private with one thread per hardware thread on a 32-thread
/// machine, 290 MB with 8, in the same time. RAYON_NUM_THREADS still decides when set.
pub fn size_pool() {
    if std::env::var_os("RAYON_NUM_THREADS").is_none() {
        let threads = std::thread::available_parallelism().map_or(4, |count| count.get()).min(8);
        let _ = rayon::ThreadPoolBuilder::new().num_threads(threads).build_global();
    }
}

/// The machine's physical memory: (total, available) bytes.
#[cfg(windows)]
fn memory() -> Option<(u64, u64)> {
    #[repr(C)]
    struct Status {
        length: u32,
        load: u32,
        total_physical: u64,
        available_physical: u64,
        total_page: u64,
        available_page: u64,
        total_virtual: u64,
        available_virtual: u64,
        available_extended: u64,
    }
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut Status) -> i32;
    }
    let mut status = Status { length: std::mem::size_of::<Status>() as u32, load: 0, total_physical: 0, available_physical: 0, total_page: 0, available_page: 0, total_virtual: 0, available_virtual: 0, available_extended: 0 };
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some((status.total_physical, status.available_physical))
}

#[cfg(not(windows))]
fn memory() -> Option<(u64, u64)> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let field = |name: &str| text.lines().find(|line| line.starts_with(name))?.split_whitespace().nth(1)?.parse::<u64>().ok().map(|kb| kb * 1024);
    Some((field("MemTotal:")?, field("MemAvailable:")?))
}

/// The memory a job may need on top of what is in use: a job does not start beside others while less
/// is available (a busy machine runs them one after another instead of paging).
const JOB_MEMORY: u64 = 2 << 30;

/// Whether the machine has less than [`JOB_MEMORY`] available. Never in r-engine's unit tests: what they say of the service holds
/// where there is enough, however full the PC they run on is
fn short_of_memory() -> bool {
    !crate::testing::on() && memory().is_some_and(|(_, available)| available < JOB_MEMORY)
}

/// Waits, while other jobs run, until the machine has [`JOB_MEMORY`] available; false once the job's client has gone
fn wait_for_memory(service: &Service, caller: &TcpStream) -> bool {
    let mut waited = 0u32;
    while service.running.load(Ordering::SeqCst) > 0 && short_of_memory() {
        std::thread::sleep(Duration::from_millis(100));
        waited += 1;
        if waited % 10 == 0 && http::closed(caller) {
            return false;
        }
    }
    true
}

pub struct ServeOptions {
    pub state_dir: PathBuf,
    pub build: String,
    pub env: String,
    pub source: Option<String>,
    /// Exit after this long without jobs
    pub idle: Duration,
    /// Jobs run at once (each worker thread runs its jobs one after another)
    pub workers: usize,
}

#[doc(hidden)]
pub struct Job {
    #[doc(hidden)]
    pub command: String,
    #[doc(hidden)]
    pub args: Vec<String>,
    #[doc(hidden)]
    pub stream: TcpStream,
    /// A recording's or run's arguments as prepared runs serve them (prepare::Keys)
    #[doc(hidden)]
    pub key: Option<prepare::Keys>,
}

/// A worker as the others see it: the recording it holds prepared (its key), and whether it is
/// running a job or preparing a recording now (and when that is expected to be ready).
#[derive(Clone, Default)]
#[doc(hidden)]
pub struct Slot {
    #[doc(hidden)]
    pub key: Option<prepare::Key>,
    #[doc(hidden)]
    pub running: bool,
    #[doc(hidden)]
    pub preparing: bool,
    #[doc(hidden)]
    pub ready_by: Option<Instant>,
}

/// A job waits for the worker preparing its recording when that is expected to be ready within this;
/// otherwise a free worker records it from the start (~0.3 s for a cosmetics sim, against ~0.05 s from
/// a prepared run), and prepares it too after.
#[doc(hidden)]
pub const WAIT_FOR_PREPARED: Duration = Duration::from_millis(200);

/// What a worker's first preparation is expected to take, from its reply on (drop, collect, prepare)
#[doc(hidden)]
pub const FIRST_PREPARATION: Duration = Duration::from_millis(400);

/// Workers holding or preparing the most recent recording: an idle one holding nothing prepares it
/// too until this many do, so the next job like it finds one ready while another is re-prepared
/// (a tool's sims come ~0.3 s apart, about what re-preparing one takes).
const HOLDERS: usize = 2;

/// A recording is prepared ahead only when another job it serves started this recently (or waits):
/// jobs that repeat (a batch, @align passes, parallel lanes) use their prepared runs; a lone sim's
/// would be dropped unused when the service exits, its setup run and its engine held for nothing.
#[doc(hidden)]
pub const REPEATS_WITHIN: Duration = Duration::from_secs(10);

/// The jobs [`REPEATS_WITHIN`] looks back over
const STARTS_KEPT: usize = 32;

/// How long a worker waits idle before returning freed heap pages to the OS (crate::alloc::collect: mimalloc's `mi_collect(true)`)
/// and sweeping stale entries from the shared caches. Running aggressive decommit and global cache
/// sweeps after every single job causes Windows VAD lock contention and tens of thousands of page
/// faults per job during concurrent bursts; running them on idle keeps bursts fast while returning
/// memory as soon as a burst quiets.
const IDLE_COLLECT_DELAY: Duration = Duration::from_millis(500);

/// What a worker takes next: a job, or a recording (or run) to prepare ahead of the jobs.
#[doc(hidden)]
pub enum Work {
    Job(Job),
    Prepare(Ahead),
}

/// A command to prepare ahead: its arguments, whether its harness has Prepare, and whether it records.
#[derive(Clone)]
#[doc(hidden)]
pub struct Ahead {
    #[doc(hidden)]
    pub args: Vec<String>,
    #[doc(hidden)]
    pub split: bool,
    /// Its harness parked between frames (Context.FrameCheckpoint)
    #[doc(hidden)]
    pub framed: bool,
    #[doc(hidden)]
    pub record: bool,
}

impl Ahead {
    fn key(&self) -> prepare::Key {
        prepare::Key::of_framed(&self.args, self.split, self.framed, self.record)
    }
}

/// How the prepared recordings went: made, used by their job, dropped as stale when it came, and why
/// the last one that could not be made was not.
#[derive(Default)]
#[doc(hidden)]
pub struct PreparedCounts {
    #[doc(hidden)]
    pub made: AtomicU64,
    #[doc(hidden)]
    pub used: AtomicU64,
    #[doc(hidden)]
    pub stale: AtomicU64,
    /// Not prepared: the job's own run read what a prepared run cannot check, or no job like it repeated
    #[doc(hidden)]
    pub skipped: AtomicU64,
    #[doc(hidden)]
    pub unmade: Mutex<Option<String>>,
}

#[doc(hidden)]
pub struct Service {
    #[doc(hidden)]
    pub queue: Mutex<VecDeque<Job>>,
    #[doc(hidden)]
    pub queued: Condvar,
    /// One per worker (lock order: `queue`, then `slots`)
    #[doc(hidden)]
    pub slots: Mutex<Vec<Slot>>,
    #[doc(hidden)]
    pub preparing: AtomicU64,
    #[doc(hidden)]
    pub prepared: PreparedCounts,
    #[doc(hidden)]
    pub started: Instant,
    /// When the last job came or finished: the service exits `idle` after it (requests for its health,
    /// and preparing ahead, are not jobs)
    #[doc(hidden)]
    pub last_job: Mutex<Instant>,
    /// The latest jobs' keys and when each started ([`REPEATS_WITHIN`])
    #[doc(hidden)]
    pub starts: Mutex<VecDeque<(prepare::Keys, Instant)>>,
    #[doc(hidden)]
    pub running: AtomicU64,
    #[doc(hidden)]
    pub done: AtomicU64,
    #[doc(hidden)]
    pub failed: AtomicU64,
    /// Jobs not run, or stopped, because their client had gone
    #[doc(hidden)]
    pub abandoned: AtomicU64,
    #[doc(hidden)]
    pub shutting_down: AtomicBool,
    /// Whether the shared caches and rayon pool have been swept since the last job/prepare finished
    #[doc(hidden)]
    pub idle_cleaned: AtomicBool,
    /// The most recent recording or run prepared after its job
    #[doc(hidden)]
    pub recent: Mutex<Option<Ahead>>,
    #[doc(hidden)]
    pub build: String,
    #[doc(hidden)]
    pub env: String,
    #[doc(hidden)]
    pub workers: usize,
    /// What a request's proof is made for, with the port ([`token`]), and the proof expected
    #[doc(hidden)]
    pub nonce: String,
    #[doc(hidden)]
    pub proof: String,
}

pub fn serve(options: ServeOptions) -> Result<(), String> {
    // a process holds the folder it runs in (Windows will not delete it): never the caller's, a worktree say, for the service's lifetime
    if let Err(error) = std::fs::create_dir_all(&options.state_dir).and_then(|()| std::env::set_current_dir(&options.state_dir)) {
        eprintln!("r-engine serve: working from {}: {error}", options.state_dir.display());
    }
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| format!("binding the service port: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    // (a service whose token cannot be kept private does not start: its clients run their jobs themselves)
    let secret = token::ensure(&services_dir(&options.state_dir))?;
    let nonce = token::nonce()?;
    let proof = token::proof(&secret, port, &nonce);
    drop(secret);
    size_pool();
    // Keep freed pages warm across back-to-back jobs in a burst instead of decommitting every 100 ms;
    // idle workers still collect after IDLE_COLLECT_DELAY to return memory when quiet (the program's
    // allocator does both: crate::alloc::Controls, mimalloc's in r-engine's binary, none in a dhat-heap build)
    if std::env::var_os("MIMALLOC_PURGE_DELAY").is_none() {
        crate::alloc::set_purge_delay(1500);
    }
    modules::reuse_compiled_modules();
    // (what every run reads, made before the first one: in the long-lived heap, crate::alloc)
    crate::alloc::long_lived(|| {
        let _ = rbx_reflection_database::get();
        crate::Reflection::shared()
    })?;
    let service = Arc::new(Service {
        queue: Mutex::new(VecDeque::new()),
        queued: Condvar::new(),
        slots: Mutex::new(vec![Slot::default(); options.workers]),
        preparing: AtomicU64::new(0),
        prepared: PreparedCounts::default(),
        started: Instant::now(),
        last_job: Mutex::new(Instant::now()),
        starts: Mutex::new(VecDeque::new()),
        running: AtomicU64::new(0),
        done: AtomicU64::new(0),
        failed: AtomicU64::new(0),
        abandoned: AtomicU64::new(0),
        shutting_down: AtomicBool::new(false),
        idle_cleaned: AtomicBool::new(true),
        recent: Mutex::new(None),
        build: options.build.clone(),
        env: options.env.clone(),
        workers: options.workers,
        nonce: nonce.clone(),
        proof,
    });
    let info = ServiceInfo { port, pid: std::process::id(), build: options.build.clone(), env: options.env.clone(), started: unix_now(), source: options.source.clone(), nonce };
    let record = record_path(&options.state_dir, &options.build, &options.env);
    std::fs::create_dir_all(services_dir(&options.state_dir)).map_err(|e| e.to_string())?;
    crate::files::write_atomic(&record, serde_json::to_string_pretty(&info).map_err(|e| e.to_string())?.as_bytes()).map_err(|e| format!("{}: {e}", record.display()))?;
    eprintln!("r-engine: service on 127.0.0.1:{port} (pid {}, build {}, env {}, {} worker(s))", info.pid, info.build, info.env, options.workers);

    // (the workers keep converted bundles in one store: a bundle is converted once for all of them)
    #[cfg(feature = "bundles")]
    let bundles = crate::alloc::long_lived(crate::project::model_assets::BundleStore::default);
    for index in 0..options.workers {
        let service = service.clone();
        #[cfg(feature = "bundles")]
        let bundles = bundles.clone();
        std::thread::Builder::new()
            .name(format!("r-engine-worker-{index}"))
            .stack_size(64 << 20)
            .spawn(move || {
                #[cfg(feature = "bundles")]
                crate::project::model_assets::keep_bundles_in(bundles);
                work(&service, index)
            })
            .map_err(|e| format!("starting a worker: {e}"))?;
    }
    {
        let service = service.clone();
        let idle = options.idle;
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(250));
                let quiet = service.last_job.lock().map(|time| time.elapsed()).unwrap_or_default();
                if !busy(&service) && (service.shutting_down.load(Ordering::SeqCst) || quiet > idle) {
                    // leave the record to a newer service that already replaced it
                    if let Ok(text) = std::fs::read_to_string(&record) {
                        if serde_json::from_str::<ServiceInfo>(&text).is_ok_and(|current| current.pid == std::process::id()) {
                            let _ = std::fs::remove_file(&record);
                        }
                    }
                    if let Some(hook) = crate::BEFORE_EXIT.get() {
                        hook();
                    }
                    std::process::exit(0);
                }
            }
        });
    }
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let service = service.clone();
        std::thread::spawn(move || {
            let _ = stream.set_nodelay(true);
            if let Err(error) = handle(&service, stream.try_clone().ok(), &stream) {
                let _ = http::write_response(&stream, 500, json!({ "error": error }).to_string().as_bytes());
            }
        });
    }
    Ok(())
}

/// Whether a job runs or waits: in the queue, or with the worker that took it, which waits for memory (`wait_for_memory`). (A run
/// prepared ahead, or being prepared, is for a job that has not come: it goes with the process.)
#[doc(hidden)]
pub fn busy(service: &Service) -> bool {
    // (a worker takes a job with both locked, so the job is in one or the other)
    let queue = service.queue.lock();
    service.running.load(Ordering::SeqCst) > 0
        || queue.is_ok_and(|queue| !queue.is_empty() || service.slots.lock().is_ok_and(|slots| slots.iter().any(|slot| slot.running)))
}

#[doc(hidden)]
pub fn handle(service: &Service, owned: Option<TcpStream>, stream: &TcpStream) -> Result<(), String> {
    let head = http::read_head(stream)?;
    // who sent it is told from the head: the body of a request refused here is never read
    if let Some(refusal) = refusal(service, &head) {
        return http::refuse(stream, 403, refusal.to_string().as_bytes()).map_err(|e| e.to_string());
    }
    let request = head.read_body()?;
    let reply = |status: u16, body: serde_json::Value| http::write_response(stream, status, body.to_string().as_bytes()).map_err(|e| e.to_string());
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/health") => reply(
            200,
            json!({
                "ok": true,
                "build": service.build,
                "env": service.env,
                "pid": std::process::id(),
                "workers": service.workers,
                "uptimeSeconds": service.started.elapsed().as_secs_f64(),
                "jobs": {
                    "running": service.running.load(Ordering::SeqCst),
                    "queued": service.queue.lock().map(|queue| queue.len()).unwrap_or(0),
                    "done": service.done.load(Ordering::SeqCst),
                    "failed": service.failed.load(Ordering::SeqCst),
                    "abandoned": service.abandoned.load(Ordering::SeqCst),
                },
                "idleSeconds": service.last_job.lock().map(|time| time.elapsed().as_secs_f64()).unwrap_or_default(),
                "prepared": {
                    "made": service.prepared.made.load(Ordering::SeqCst),
                    "used": service.prepared.used.load(Ordering::SeqCst),
                    "stale": service.prepared.stale.load(Ordering::SeqCst),
                    "skipped": service.prepared.skipped.load(Ordering::SeqCst),
                    "preparing": service.preparing.load(Ordering::SeqCst),
                    "unmade": service.prepared.unmade.lock().ok().and_then(|why| why.clone()),
                    "held": service.slots.lock().map(|slots| slots.iter().filter(|slot| slot.key.is_some() && !slot.preparing).count()).unwrap_or(0),
                },
                "shuttingDown": service.shutting_down.load(Ordering::SeqCst),
            }),
        ),
        ("POST", "/job") => {
            #[derive(Deserialize)]
            struct Body {
                command: String,
                args: Vec<String>,
            }
            let body: Body = serde_json::from_slice(&request.body).map_err(|e| format!("job JSON: {e}"))?;
            if !matches!(body.command.as_str(), "record" | "run" | "warm") {
                return reply(400, json!({ "error": format!("unknown command {}", body.command) }));
            }
            if service.shutting_down.load(Ordering::SeqCst) {
                return reply(503, json!({ "error": "the service is shutting down" }));
            }
            let stream = owned.ok_or("no stream")?;
            let key = (body.command != "warm").then(|| prepare::Keys::of(&body.args, body.command == "record"));
            let mut queue = service.queue.lock().map_err(|_| "queue poisoned")?;
            if let Ok(mut time) = service.last_job.lock() {
                *time = Instant::now();
            }
            queue.push_back(Job { command: body.command, args: body.args, stream, key });
            // (every worker looks: the one holding this recording prepared takes it)
            service.queued.notify_all();
            Ok(())
        }
        ("POST", "/shutdown") => {
            service.shutting_down.store(true, Ordering::SeqCst);
            reply(200, json!({ "ok": true }))
        }
        _ => reply(404, json!({ "error": "not found" })),
    }
}

/// Why a request is refused from its head, if it is: a web page's (no `X-R-Engine: 1`, which a page cannot send unasked,
/// or a Host that is not this machine's), or one without this service's proof of the account's token ([`token`]). The
/// latter refusal gives the service's nonce, so that a client that has none from a record can make its proof.
fn refusal(service: &Service, head: &http::Head) -> Option<serde_json::Value> {
    let local_host = head.header("host").is_some_and(|host| host.starts_with("127.0.0.1:") || host.starts_with("localhost:"));
    if head.header("x-r-engine") != Some("1") || !local_host {
        return Some(json!({ "error": "requests need the X-R-Engine: 1 header and a local Host" }));
    }
    let error = match head.header(token::HEADER) {
        Some(proof) if token::same(proof, &service.proof) => return None,
        Some(_) => "the X-R-Engine-Token header is not this service's: it was made with another token, or for another service",
        None => "requests need an X-R-Engine-Token header made from this account's service token (docs/cli.md, \"The warm service\"): an r-engine older than its service sends none, so update it",
    };
    Some(json!({ "error": error, "nonce": service.nonce }))
}

/// A worker: takes jobs one at a time; each job's engine is dropped after its reply is sent. After a
/// recording whose harness has a checkpoint it prepares the next one (crate::record::prepare), which it
/// holds until a job takes it or another job comes.
fn work(service: &Service, index: usize) {
    let mut parked: Option<prepare::Prepared> = None;
    // (how long this worker's last preparation took from its reply on: when the next is expected ready)
    let mut took: Option<Duration> = None;
    let mut needs_collect = false;
    loop {
        let job = match take(service, index, took, &mut needs_collect) {
            Some(Work::Job(job)) => job,
            Some(Work::Prepare(ahead)) => {
                let started = Instant::now();
                parked = prepare_next(service, index, &ahead);
                needs_collect = true;
                service.idle_cleaned.store(false, Ordering::Release);
                if parked.is_some() {
                    took = Some(started.elapsed());
                }
                continue;
            }
            None => return,
        };
        // (its client left while it waited: nobody would read what it records)
        if http::closed(&job.stream) || !wait_for_memory(service, &job.stream) {
            service.abandoned.fetch_add(1, Ordering::SeqCst);
            if let Ok(mut slots) = service.slots.lock() {
                slots[index].running = false;
            }
            service.queued.notify_all();
            continue;
        }
        service.running.fetch_add(1, Ordering::SeqCst);
        service.idle_cleaned.store(false, Ordering::Release);
        let started = Instant::now();
        if let (Some(keys), Ok(mut starts)) = (&job.key, service.starts.lock()) {
            starts.push_back((keys.clone(), started));
            if starts.len() > STARTS_KEPT {
                starts.pop_front();
            }
        }
        // (a recording prepared for other arguments is dropped after the reply, with the job's engine)
        let other = parked.take_if(|prepared| !job.key.as_ref().is_some_and(|keys| prepared.key().serves(keys)));
        // (its frames stop once its client has gone: watchdog::caller_gone)
        let peer = job.stream.try_clone().ok();
        let caller_gone = move || peer.as_ref().is_some_and(http::closed);
        let (reply, emulator, next) = caught(&job.command, || crate::watchdog::for_caller(caller_gone, || run_job(&job.command, &job.args, &mut parked, &service.prepared)));
        parked = None;
        let abandoned = reply["code"].as_i64() == Some(i64::from(crate::watchdog::EXIT_ORPHANED));
        // (a burst whose caller has gone has no next job to prepare for)
        let next = next.filter(|ahead| {
            let repeats = !abandoned && repeats(service, &ahead.key(), started);
            if !repeats {
                service.prepared.skipped.fetch_add(1, Ordering::SeqCst);
            }
            repeats
        });
        let failed = reply["code"].as_i64() != Some(0);
        // (from its reply on, a job like it waits for the run this worker prepares next, when that is
        // expected soon enough: take; only when no jobs are waiting in the queue and fewer than HOLDERS
        // workers already hold or prepare this key)
        let replied = Instant::now();
        let prepare_here = next.as_ref().is_some_and(|ahead| claim_prepare(service, index, &ahead.key(), replied + took.unwrap_or(FIRST_PREPARATION)));
        let _ = http::write_response(&job.stream, 200, reply.to_string().as_bytes());
        drop(job.stream);
        drop(emulator);
        drop(other);
        // Defer aggressive heap decommit and shared-cache stale sweeps until idle (take):
        // every cache lookup validates file stamps on read, and keeping worker segments warm
        // across back-to-back burst jobs avoids Windows VAD contention and page-fault storms.
        needs_collect = true;
        service.idle_cleaned.store(false, Ordering::Release);
        if let Ok(mut time) = service.last_job.lock() {
            *time = Instant::now();
        }
        if !prepare_here {
            if let Ok(mut slots) = service.slots.lock() {
                slots[index] = Slot::default();
            }
        }
        service.running.fetch_sub(1, Ordering::SeqCst);
        if abandoned {
            &service.abandoned
        } else if failed {
            &service.failed
        } else {
            &service.done
        }
        .fetch_add(1, Ordering::SeqCst);
        if let (Some(ahead), Ok(mut recent)) = (&next, service.recent.lock()) {
            *recent = Some(ahead.clone());
        }
        // (others may take the jobs this worker held, or prepare the recording ahead too: take)
        service.queued.notify_all();
        if let (true, Some(ahead)) = (prepare_here, next) {
            parked = prepare_next(service, index, &ahead);
            needs_collect = true;
            service.idle_cleaned.store(false, Ordering::Release);
            if parked.is_some() {
                took = Some(replied.elapsed());
            }
        }
    }
}


/// What a job answers ([`run_job`]): its reply, the emulator to drop, and what to prepare next
type Ran = (serde_json::Value, Option<crate::Emulator>, Option<Ahead>);

/// `run`, the job of `command`; one that panics answers 101 with what it had written, and leaves this thread as a finished job does:
/// neither its phase profile nor its captured lines reach the next
#[doc(hidden)]
pub fn caught(command: &str, run: impl FnOnce() -> Ran) -> Ran {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).unwrap_or_else(|_| {
        let written = crate::output::take_captured();
        let _ = crate::timing::finish();
        (json!({ "code": 101, "stdout": "", "stderr": format!("{written}r-engine {command}: the job panicked\n") }), None, None)
    })
}

/// Returns this worker's freed pages to the OS when idle, and once the whole service is quiet
/// sweeps stale entries from the shared caches and collects the rayon thread pool's heaps.
fn collect_if_idle(service: &Service, needs_collect: &mut bool) {
    if *needs_collect {
        crate::alloc::collect();
        *needs_collect = false;
    }
    if service.running.load(Ordering::SeqCst) == 0
        && service.preparing.load(Ordering::SeqCst) == 0
        && !service.idle_cleaned.swap(true, Ordering::SeqCst)
    {
        #[cfg(feature = "bundles")]
        crate::project::model_assets::forget_stale_bundles();
        #[cfg(feature = "meshes")]
        crate::meshes::forget_stale_meshes();
        modules::forget_stale_modules();
        rayon::broadcast(|_| crate::alloc::collect());
    }
}

/// Claims worker `index`'s slot to prepare `key` right after its job, when no jobs wait in the
/// queue, the service is not shutting down, and fewer than [`HOLDERS`] other workers hold or
/// prepare a run.
#[doc(hidden)]
pub fn claim_prepare(service: &Service, index: usize, key: &prepare::Key, ready_by: Instant) -> bool {
    if service.shutting_down.load(Ordering::SeqCst) {
        return false;
    }
    let Ok(queue) = service.queue.lock() else { return false };
    if !queue.is_empty() {
        return false;
    }
    let Ok(mut slots) = service.slots.lock() else { return false };
    let holders = slots.iter().enumerate().filter(|(other, slot)| *other != index && slot.key.is_some()).count();
    if holders >= HOLDERS {
        return false;
    }
    slots[index] = Slot { key: Some(key.clone()), running: false, preparing: true, ready_by: Some(ready_by) };
    true
}

/// Whether a run prepared for `key` would likely be used: another job it serves started within
/// [`REPEATS_WITHIN`] (not the one that started at `own`), or one waits in the queue.
#[doc(hidden)]
pub fn repeats(service: &Service, key: &prepare::Key, own: Instant) -> bool {
    let recent = service.starts.lock().is_ok_and(|starts| starts.iter().any(|(keys, at)| *at != own && at.elapsed() <= REPEATS_WITHIN && key.serves(keys)));
    recent || service.queue.lock().is_ok_and(|queue| queue.iter().any(|job| job.key.as_ref().is_some_and(|keys| key.serves(keys))))
}

/// The next job for worker `index`: the one for the recording it holds prepared, else the first one
/// no other worker holds prepared while it is idle, or is preparing to be ready within
/// [`WAIT_FOR_PREPARED`] (that worker takes it). A worker holding a prepared recording leaves other
/// jobs to a worker that is idle and holds none. With no job for it, a worker holding nothing
/// prepares the most recent recording while fewer than [`HOLDERS`] workers hold or prepare it (`took`:
/// how long its last preparation took).
fn take(service: &Service, index: usize, took: Option<Duration>, needs_collect: &mut bool) -> Option<Work> {
    let mut queue = service.queue.lock().ok()?;
    loop {
        let picked = {
            let mut slots = service.slots.lock().ok()?;
            let mine = slots[index].key.clone();
            let soon = Instant::now() + WAIT_FOR_PREPARED;
            let serves = |slot: &Slot, job: &Job| matches!((&slot.key, &job.key), (Some(key), Some(keys)) if key.serves(keys));
            let held_elsewhere = |job: &Job| slots.iter().enumerate().any(|(other, slot)| other != index && !slot.running && serves(slot, job) && (!slot.preparing || slot.ready_by.is_some_and(|ready| ready <= soon)));
            let free_elsewhere = slots.iter().enumerate().any(|(other, slot)| other != index && !slot.running && !slot.preparing && slot.key.is_none());
            let position = queue
                .iter()
                .position(|job| serves(&slots[index], job))
                .or_else(|| if mine.is_some() && free_elsewhere { None } else { queue.iter().position(|job| !held_elsewhere(job)) });
            if position.is_some() {
                slots[index].running = true;
            }
            position
        };
        if let Some(job) = picked.and_then(|position| queue.remove(position)) {
            if !queue.is_empty() {
                service.queued.notify_all();
            }
            return Some(Work::Job(job));
        }
        if queue.is_empty() {
            if let Some(work) = ahead(service, index, took) {
                return Some(work);
            }
            let pending_global = service.running.load(Ordering::Acquire) == 0
                && service.preparing.load(Ordering::Acquire) == 0
                && !service.idle_cleaned.load(Ordering::Acquire);
            if *needs_collect || pending_global {
                let (next_queue, waited) = service.queued.wait_timeout(queue, IDLE_COLLECT_DELAY).ok()?;
                queue = next_queue;
                if waited.timed_out() && queue.is_empty() {
                    drop(queue);
                    collect_if_idle(service, needs_collect);
                    queue = service.queue.lock().ok()?;
                }
                continue;
            }
        }
        queue = service.queued.wait(queue).ok()?;
    }
}

/// The most recent recording for worker `index` to prepare ahead (its slot then says so), when it is idle
/// and holds nothing, fewer than [`HOLDERS`] workers hold or prepare a recording, the service is not
/// ending and memory is not short. Called with the queue locked.
#[doc(hidden)]
pub fn ahead(service: &Service, index: usize, took: Option<Duration>) -> Option<Work> {
    if service.shutting_down.load(Ordering::SeqCst) {
        return None;
    }
    let mut slots = service.slots.lock().ok()?;
    let mine = &slots[index];
    if mine.key.is_some() || mine.running || mine.preparing {
        return None;
    }
    let ahead = service.recent.lock().ok()?.clone()?;
    let key = ahead.key();
    if slots.iter().filter(|slot| slot.key.is_some()).count() >= HOLDERS || short_of_memory() {
        return None;
    }
    slots[index] = Slot { key: Some(key), running: false, preparing: true, ready_by: Some(Instant::now() + took.unwrap_or(FIRST_PREPARATION)) };
    Some(Work::Prepare(ahead))
}

/// The recording (or run) `ahead` names, prepared again up to its harness's checkpoint for the next job
/// like it (worker `index`'s slot says so already). None when the service is ending, memory is short, or
/// other jobs wait with no other worker free for them.
#[doc(hidden)]
pub fn prepare_next(service: &Service, index: usize, ahead: &Ahead) -> Option<prepare::Prepared> {
    let key = ahead.key();
    let others_wait = || {
        let Ok(queue) = service.queue.lock() else { return true };
        let Ok(slots) = service.slots.lock() else { return true };
        let free = slots.iter().enumerate().any(|(other, slot)| other != index && !slot.running && !slot.preparing);
        !free && queue.iter().any(|job| !job.key.as_ref().is_some_and(|keys| key.serves(keys)))
    };
    if service.shutting_down.load(Ordering::SeqCst) || short_of_memory() || others_wait() {
        if let Ok(mut slots) = service.slots.lock() {
            slots[index] = Slot::default();
        }
        service.queued.notify_all();
        return None;
    }
    service.preparing.fetch_add(1, Ordering::SeqCst);
    let made = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| prepare::prepare(&ahead.args, &launch::Host::default(), ahead.record))) {
        Ok(Ok(prepared)) => Some(prepared),
        Ok(Err(why)) => {
            eprintln!("r-engine serve: prepared run unmade ({why})");
            if let Ok(mut unmade) = service.prepared.unmade.lock() {
                *unmade = Some(why);
            }
            None
        }
        Err(_) => None,
    };
    if made.is_some() {
        service.prepared.made.fetch_add(1, Ordering::SeqCst);
    } else if let Ok(mut recent) = service.recent.lock() {
        // (what failed would fail again for the idle workers: the next job like it tries once more)
        recent.take_if(|recent| recent.key() == key);
    }
    if let Ok(mut slots) = service.slots.lock() {
        slots[index] = Slot { key: made.as_ref().map(|prepared| prepared.key().clone()), running: false, preparing: false, ready_by: None };
    }
    service.preparing.fetch_sub(1, Ordering::SeqCst);
    service.queued.notify_all();
    made
}

/// One `r-engine record` / `r-engine run` command as [`command::cli`] runs it, its output captured: the
/// reply, the emulator to drop once the reply is sent, and the command whose harness has a checkpoint
/// (to prepare the next one). A recording or run `parked` holds prepared is used when it is for this
/// command and these arguments and still current; it is dropped otherwise.
#[doc(hidden)]
pub fn run_job(name: &str, args: &[String], parked: &mut Option<prepare::Prepared>, counts: &PreparedCounts) -> (serde_json::Value, Option<crate::Emulator>, Option<Ahead>) {
    let started = Instant::now();
    let record = name == "record";
    let args = launch::split_equals(args);
    crate::files::forget_unchecked();
    crate::output::capture();
    if name == "warm" {
        let warmed = command::warm(&args, &launch::Host::default());
        let stderr = crate::output::take_captured();
        return match warmed {
            Ok(summary) => (json!({ "code": 0, "stdout": format!("{summary}
"), "stderr": stderr }), None, None),
            Err(error) => (json!({ "code": 1, "stdout": "", "stderr": format!("{stderr}r-engine serve --warm: {error}
") }), None, None),
        };
    }
    if args.iter().any(|arg| arg == "--profile") {
        crate::timing::begin(started);
    }
    let host = launch::Host::default();
    let prepared = parked.take().filter(|prepared| prepared.key().serves(&prepare::Keys::of(&args, record)));
    let mut stale_reason: Option<String> = None;
    let used = prepared.and_then(|prepared| match prepared.run(&args, &host, started) {
        Ok(result) => {
            crate::timing::tally("prepared: used", 1);
            counts.used.fetch_add(1, Ordering::SeqCst);
            Some(result)
        }
        Err(why) => {
            // (the job starts over: what the stale run wrote to the capture and the profile goes)
            let _ = crate::output::take_captured();
            crate::output::capture();
            if crate::timing::enabled() {
                crate::timing::begin(started);
            }
            crate::timing::tally(format!("prepared: stale ({why})"), 1);
            counts.stale.fetch_add(1, Ordering::SeqCst);
            stale_reason = Some(why);
            None
        }
    });
    let result = match used {
        Some(result) => result,
        None => command::parse(&args, record).and_then(|parsed| command::execute(&parsed, &host, record)),
    };
    let mut skipped_reason: Option<String> = None;
    let next = match &result {
        // (a run that read what cannot be checked before its checkpoint would be prepared in vain)
        Ok((done, _)) if done.checkpoint && done.unpreparable.is_some() => {
            counts.skipped.fetch_add(1, Ordering::SeqCst);
            skipped_reason = done.unpreparable.clone();
            if let Ok(mut unmade) = counts.unmade.lock() {
                *unmade = done.unpreparable.clone();
            }
            None
        }
        Ok((done, _)) if done.checkpoint => Some(Ahead { args: args.clone(), split: done.split, framed: done.framed, record }),
        _ => None,
    };
    let mut stderr = crate::output::take_captured();
    let profile = crate::timing::finish().map(|profile| format!("{profile}\n")).unwrap_or_default();
    match result {
        Ok((done, emulator)) => {
            stderr.push_str(&done.line);
            stderr.push('\n');
            if let Some(why) = stale_reason {
                eprintln!("r-engine serve: prepared run stale ({why}); ran from start");
                stderr.push_str(&format!("{}: prepared run stale ({why}); ran from start\n", host.name));
            }
            if let Some(why) = skipped_reason {
                eprintln!("r-engine serve: prepared run skipped ({why})");
                stderr.push_str(&format!("{}: prepared run skipped ({why})\n", host.name));
            }
            stderr.push_str(&profile);
            let stdout = format!("{}\n", serde_json::to_string(&done.summary).unwrap_or_default());
            (json!({ "code": done.code, "stdout": stdout, "stderr": stderr }), Some(emulator), next)
        }
        Err(error) => {
            if let Some(why) = stale_reason {
                eprintln!("r-engine serve: prepared run stale ({why}); ran from start");
                stderr.push_str(&format!("{}: prepared run stale ({why}); ran from start\n", host.name));
            }
            stderr.push_str(&profile);
            stderr.push_str(&format!("{} {name}: {error}\n", host.name));
            (json!({ "code": 1, "stdout": "", "stderr": stderr }), None, None)
        }
    }
}
