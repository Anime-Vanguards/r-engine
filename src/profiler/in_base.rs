//! What the crate `base` has of `profiler`, which itself is in `engine`

use super::*;
use mlua::ffi::lua_State;
use rustc_hash::FxHashMap;
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

/// What a profile records
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kinds(#[doc(hidden)] pub u32);

impl Kinds {
    pub const PHASES: Kinds = Kinds(1);
    pub const BOUNDARY: Kinds = Kinds(1 << 1);
    pub const TIME: Kinds = Kinds(1 << 2);
    pub const WORK: Kinds = Kinds(1 << 3);
    pub const ALLOC: Kinds = Kinds(1 << 4);
    pub const HEAP: Kinds = Kinds(1 << 5);
    pub const CACHES: Kinds = Kinds(1 << 6);
    pub const TIMELINE: Kinds = Kinds(1 << 7);
    pub const CPU: Kinds = Kinds(1 << 8);
    pub const HW: Kinds = Kinds(1 << 9);
    /// Every kind that gives the same numbers every run, with the phases and the CPU's (the boundary's crossings too: one
    /// profile holds one issue list)
    pub const ALL: Kinds = Kinds(Self::PHASES.0 | Self::WORK.0 | Self::ALLOC.0 | Self::HEAP.0 | Self::CACHES.0 | Self::TIMELINE.0 | Self::CPU.0 | Self::BOUNDARY.0);

    /// (name, kind, what it records)
    pub const NAMES: [(&'static str, Kinds, &'static str); 10] = [
        ("work", Kinds::WORK, "instructions and the work clock per function and line, by opcode, calls, callers and callees"),
        ("caches", Kinds::CACHES, "Luau's inline caches per call site and r-engine's own caches"),
        ("alloc", Kinds::ALLOC, "bytes and counts allocated by Luau stack and by type"),
        ("heap", Kinds::HEAP, "reachable-heap snapshots (garbage not swept yet apart) and the collector's work"),
        ("timeline", Kinds::TIMELINE, "one row a frame: work, host time, heap, allocations, instances, connections, threads"),
        ("cpu", Kinds::CPU, "the run thread's CPU cycles, the process's CPU time, page faults and peak memory"),
        ("hw", Kinds::HW, "hardware counters (cycles stalled on loads, misses outstanding) per run, thread, phase, frame and Luau function, through the counter service (not in all)"),
        ("phases", Kinds::PHASES, "where the command's wall time went"),
        ("time", Kinds::TIME, "host time sampled at the VM's safepoints (a run of its own: not in all)"),
        ("boundary", Kinds::BOUNDARY, "Luau-to-engine crossings per call site: their cost, members read again in a frame, writes that changed nothing"),
    ];

    pub fn has(self, kind: Kinds) -> bool {
        self.0 & kind.0 != 0
    }

    pub fn with(self, kind: Kinds) -> Kinds {
        Kinds(self.0 | kind.0)
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// `work,alloc`, `all`, `all,time`: the kinds of a `--profile` value. Aliases: `instructions` and `lines` are
    /// `work`, `memory` is `alloc,heap`, `gc` is `heap`. A word it does not know, or a value that names no kind, is an
    /// error that lists the kinds.
    pub fn parse(text: &str) -> Result<Kinds, String> {
        let known = || Kinds::NAMES.iter().map(|(name, _, _)| *name).collect::<Vec<_>>().join(", ");
        let mut kinds = Kinds::default();
        for word in text.split(',').map(str::trim).filter(|word| !word.is_empty()) {
            kinds = kinds.with(match word {
                "all" => Kinds::ALL,
                "instructions" | "lines" => Kinds::WORK,
                "memory" => Kinds::ALLOC.with(Kinds::HEAP),
                "gc" => Kinds::HEAP,
                _ => match Kinds::NAMES.iter().find(|(name, _, _)| *name == word) {
                    Some((_, kind, _)) => *kind,
                    None => return Err(format!("--profile: no kind {word:?} (kinds: {}, all)", known())),
                },
            });
        }
        if kinds.is_empty() {
            return Err(format!("--profile: no kind named in {text:?} (kinds: {}, all)", known()));
        }
        Ok(kinds)
    }

    pub fn names(self) -> Vec<&'static str> {
        Kinds::NAMES.iter().filter(|(_, kind, _)| self.has(*kind)).map(|(name, _, _)| *name).collect()
    }

    /// Whether the VM steps (instruction counts, work, Luau's caches)
    pub fn steps(self) -> bool {
        self.has(Kinds::WORK) || self.has(Kinds::CACHES)
    }

    /// Whether the run's host time is not its own: a kind that slows it (stepping about 5x, the allocation and heap hooks about
    /// 2x, host time's samples, the boundary's stack walks, the counters' readings). Its host time, its cycles and its CPU figures
    /// are then taken in a pass of their own (`cpu`), not from this one
    pub fn slows_the_run(self) -> bool {
        self.steps() || self.has(Kinds::ALLOC) || self.has(Kinds::HEAP) || self.has(Kinds::TIME) || self.has(Kinds::BOUNDARY) || self.has(Kinds::HW)
    }

    pub fn without(self, kind: Kinds) -> Kinds {
        Kinds(self.0 & !kind.0)
    }
}

/// A profile's options
#[derive(Clone, Debug)]
pub struct Config {
    pub kinds: Kinds,
    /// The profile directory
    pub out: PathBuf,
    /// Rows per table in the text summary
    pub top: usize,
    /// The phases the summary reports (`--profile-phase a,b` or `all`; default: `steady` when the harness named one, else
    /// every phase)
    pub phases: Option<String>,
    /// Allocation stacks sampled every this many bytes on average (1: every allocation, the default)
    pub alloc_step: u64,
    /// Heap snapshots at each `Context.ProfilePhase` mark as well as at the end
    pub snapshots_at_marks: bool,
    /// The summary is printed on stderr when the profile is written
    pub print: bool,
    /// The hardware counters `hw` reads (`--profile-counters a,b`; default [`hw::protocol::DEFAULT_COUNTERS`])
    pub counters: Vec<String>,
    /// The folder of the `cpu` pass this run's CPU figures, host time a frame and cycles come from (ran before it, as a process of
    /// its own, when `cpu` was asked with a kind that slows the run)
    pub cpu_pass: Option<PathBuf>,
    /// Other runs go on in this process beside the one profiled (a batch's job): `caches` counts the run's own thread alone, since
    /// what another thread did may be another run's
    pub beside_other_runs: bool,
}

impl Config {
    pub fn new(kinds: Kinds, out: PathBuf) -> Config {
        Config { kinds, out, top: 25, phases: None, alloc_step: 1, snapshots_at_marks: true, print: true, counters: hw::protocol::DEFAULT_COUNTERS.iter().map(|name| name.to_string()).collect(), cpu_pass: None, beside_other_runs: false }
    }

    /// The suite's options of a command line, None when it asks for no profile of the suite: `--profile` alone (the
    /// phases of before, timing.rs) and `--profile boundary` alone (boundary.rs) keep their own form. A value naming a
    /// kind the suite does not know is an error listing the kinds (`r-engine record|run` exit 2 before they start).
    ///
    /// `--profile <kinds> [--profile-out <dir>] [--profile-top <n>] [--profile-phase <a,b|all>] [--profile-alloc-step
    /// <bytes>] [--profile-counters <a,b>]`; `default_out` is the directory when `--profile-out` is not given.
    pub fn from_args(args: &[String], default_out: impl FnOnce() -> PathBuf) -> Result<Option<Config>, String> {
        let value = |key: &str| args.iter().position(|arg| arg == key).and_then(|index| args.get(index + 1)).cloned();
        let Some(text) = profile_value(args) else {
            return Self::from_env(default_out);
        };
        if text == "boundary" {
            return Ok(None);
        }
        let kinds = Kinds::parse(&text)?;
        let mut config = Config::new(kinds, value("--profile-out").map(PathBuf::from).unwrap_or_else(default_out));
        if let Some(top) = value("--profile-top") {
            config.top = top.parse().map_err(|_| "--profile-top: not a count".to_string())?;
        }
        config.phases = value("--profile-phase");
        if let Some(step) = value("--profile-alloc-step") {
            config.alloc_step = step.parse::<u64>().map_err(|_| "--profile-alloc-step: not a count of bytes".to_string())?.max(1);
        }
        if let Some(counters) = value("--profile-counters") {
            config.counters = hw::parse_counters(&counters)?;
        }
        Ok(Some(config))
    }

    /// `R_ENGINE_PROFILE=<kinds>` (and `R_ENGINE_PROFILE_OUT=<dir>`, `R_ENGINE_PROFILE_COUNTERS=<a,b>`): a profile for a host whose
    /// command line cannot carry one
    pub fn from_env(default_out: impl FnOnce() -> PathBuf) -> Result<Option<Config>, String> {
        let Some(text) = std::env::var("R_ENGINE_PROFILE").ok().filter(|text| !text.trim().is_empty()) else { return Ok(None) };
        let out = std::env::var_os("R_ENGINE_PROFILE_OUT").filter(|out| !out.is_empty()).map(PathBuf::from).unwrap_or_else(default_out);
        let mut config = Config::new(Kinds::parse(&text)?, out);
        if let Some(counters) = std::env::var("R_ENGINE_PROFILE_COUNTERS").ok().filter(|text| !text.trim().is_empty()) {
            config.counters = hw::parse_counters(&counters)?;
        }
        Ok(Some(config))
    }
}

/// Runs the command again as a process of its own with `--profile cpu` alone, its profile into `folder` (and its recording, if
/// any, into `folder/out`): the CPU figures, host time a frame and cycles of a run whose asked kinds slow it come from there
pub fn cpu_pass(args: &[String], command: &str, folder: &std::path::Path) -> Result<(), String> {
    // (the options the pass sets itself, and the outputs it must not overwrite)
    const VALUED: [&str; 6] = ["--profile-out", "--profile-top", "--profile-phase", "--profile-alloc-step", "--profile-counters", "--profile"];
    const OUTPUTS: [&str; 3] = ["--out", "--dir", "--dump-scene"];
    let mut child: Vec<String> = vec![command.to_string()];
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg == "--profile" {
            index += profile_arguments(args, index);
            continue;
        }
        if VALUED.contains(&arg.as_str()) {
            index += 2;
            continue;
        }
        if OUTPUTS.contains(&arg.as_str()) {
            child.push(arg.clone());
            child.push(folder.join("out").to_string_lossy().into_owned());
            index += 2;
            continue;
        }
        child.push(arg.clone());
        index += 1;
    }
    child.extend(["--profile".to_string(), "cpu".to_string(), "--profile-out".to_string(), folder.to_string_lossy().into_owned()]);
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let log = std::fs::File::create(folder.join("stderr.txt")).map_err(|error| error.to_string())?;
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut process = std::process::Command::new(exe);
    // (a batch's job may have switches of its own)
    crate::env_track::give_job_values(&mut process);
    let status = process
        .args(&child)
        .env_remove("R_ENGINE_PROFILE")
        .env_remove("R_ENGINE_PROFILE_OUT")
        .stdout(std::process::Stdio::null())
        .stderr(log)
        .status()
        .map_err(|error| error.to_string())?;
    if !folder.join("profile.json").is_file() {
        return Err(format!("it wrote no profile (exit {}; {})", status.code().unwrap_or(-1), folder.join("stderr.txt").display()));
    }
    // (what the pass is for is its profile.json's CPU figures and frames: its recording, its own report page, summary and stacks go)
    let _ = std::fs::remove_dir_all(folder.join("out"));
    if let Ok(entries) = std::fs::read_dir(folder) {
        for entry in entries.flatten().filter(|entry| entry.file_name() != "profile.json") {
            let path = entry.path();
            let _ = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        }
    }
    Ok(())
}

/// The value of `--profile`: the word after it (`--profile` followed by another option or nothing is the phases of
/// before). Every such word is the value, so [`Kinds::parse`] refuses one that names no kind it knows: it used to be
/// taken for `--profile` alone, and a misspelt kind ran the command without a profile and exited 0.
pub fn profile_value(args: &[String]) -> Option<String> {
    let index = args.iter().position(|arg| arg == "--profile")?;
    args.get(index + 1).filter(|next| !next.starts_with("--")).cloned()
}

/// How many arguments `--profile` at `index` takes (1, or 2 with a value): for parsers that skip it
pub fn profile_arguments(args: &[String], index: usize) -> usize {
    match args.get(index + 1) {
        Some(next) if !next.starts_with("--") => 2,
        _ => 1,
    }
}

/// Whether a command line asks for the phases of before (`--profile` alone, or `phases` among its kinds)
pub fn phases_requested(args: &[String]) -> bool {
    match profile_value(args) {
        Some(text) => Kinds::parse(&text).is_ok_and(|kinds| kinds.has(Kinds::PHASES)),
        None => args.iter().any(|arg| arg == "--profile"),
    }
}

/// Whether a command runs in its own process for a profile (a service's job would profile the service)
pub fn requested(args: &[String]) -> bool {
    profile_value(args).is_some() || std::env::var("R_ENGINE_PROFILE").is_ok_and(|text| !text.trim().is_empty())
}

/// A chunk's source, for the annotated listing
#[derive(Clone)]
pub struct Source {
    pub path: Option<String>,
    pub text: Rc<[u8]>,
}

/// A `Context.ProfilePhase` mark (and the first frame's `frames`)
#[derive(Clone, Debug, Default)]
pub struct Mark {
    pub phase: String,
    pub frame: u64,
    pub seconds: f64,
    pub work: f64,
    /// Host time since the profile began, in seconds, and the run thread's CPU cycles so far (QueryThreadCycleTime: reference
    /// cycles), read first thing at the mark
    pub host: f64,
    pub cycles: u64,
    /// What the VM and the profilers had counted so far, once the VM is installed: a phase's figures are the difference
    /// between its mark's and the next one's (the last phase's: the profile's end, [`State::end`])
    pub totals: Option<Totals>,
    /// What the run's scripts had asked the engine to do so far (cost::EngineOps), once the engine is installed
    pub engine: Option<crate::cost::EngineOps>,
}

/// Running counts at a mark ([`Mark::totals`])
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Totals {
    /// The work clock's cold and first-use charges so far and the collector's (seconds at desktop prices: the VM's and the engine's
    /// cold kinds, cost::collector_seconds), the VM's own cold charges, and the VM's priced work (cost::luau)
    pub cold: f64,
    pub collector: f64,
    pub vm_cold: f64,
    pub luau: f64,
    /// Instructions dispatched (scripts', a native module's counted as interpreted)
    pub insns: u64,
    /// The VM's work counters (cost::VmCounters): collectable objects and their bytes a script's own instructions allocated,
    /// table storage bytes, keys rehashed, and the frame's cold first touches (tables, closures, functions, their code)
    pub objects: u64,
    pub allocated: u64,
    pub stored: u64,
    pub rehashed: u64,
    pub cold_tables: u64,
    pub cold_closures: u64,
    pub cold_protos: u64,
    pub cold_code: u64,
    /// table.sort's comparisons and its calls to a script's comparison function (the work counters' sortcompares, sortcalls)
    pub sort_compares: u64,
    pub sort_calls: u64,
    /// Bytes the clock counts and does not price (cost::LUAU_BUFFER_FRESH_BYTE): new buffers' past Luau's own pages, and buffer
    /// copies', fills' and string writes' in calls of over 64 KB
    pub buffer_fresh: u64,
    pub buffer_big: u64,
    /// The allocation profile's: every allocation's bytes and the objects, and the rehash hook's rehashes and their keys, all
    /// and those a script's own instruction made: (events, keys, script events, script keys)
    /// (`alloc` or `heap`)
    pub alloc_bytes: Option<u64>,
    pub allocs: Option<u64>,
    pub rehashes: Option<(u64, u64, u64, u64)>,
    /// The collector's steps, cycles, bytes freed and host seconds (`heap` or `timeline`)
    pub gc: (u64, u64, u64, f64),
    /// The inline caches' outcomes by kind (vm::CACHE_KINDS) and the builtin calls served and declined (`caches`)
    pub caches: Option<vm::CacheTotals>,
}

/// One frame of the timeline, or the part of one on one side of a phase mark: a mark inside a frame closes the frame's
/// row so far as the phase before's (part 1) and starts the next part (2, ...) in the new phase, so a row's figures are
/// its phase's as the marks book them
#[derive(Clone, Debug, Default)]
pub struct Row {
    pub frame: u64,
    pub seconds: f64,
    pub phase: u32,
    /// The frame's host time and the run thread's cycles (None in a run a kind slows: the `cpu` pass's)
    pub host_ms: Option<f64>,
    pub work_ms: f64,
    /// The work clock's collector charge in the frame (cost::collector_seconds; inside work_ms)
    pub collector_ms: f64,
    pub instructions: u64,
    pub heap_bytes: u64,
    pub allocated_bytes: u64,
    pub allocations: u64,
    pub gc_steps: u64,
    pub gc_ms: f64,
    pub gc_freed: u64,
    /// The live instances at the frame's end: in the DataModel, alive outside it, destroyed and kept until the VM collects them
    pub instances: (u64, u64, u64),
    pub connections: u64,
    /// Threads the VM made in the frame (coroutines, task threads, handlers' threads)
    pub threads_made: u64,
    pub cycles: Option<u64>,
    /// 0 for a whole frame; 1, 2, ... for the parts of a frame its phase marks split, in order
    pub part: u8,
    /// The work booked to the game's code and to the harness's in the row, in ms: each call tree node's work on its side
    /// (a C function, the engine's Luau and mlua's helpers on their caller's), as the summary splits a phase. None when
    /// the VM does not step (no work kind); the rest of `work_ms` was charged outside any instruction
    pub sides: Option<(f64, f64)>,
    /// Every script function's work in the row, heaviest first: (function id as profile.json names it, ms, on the
    /// harness's side). A function's work is its own instructions' and the C functions' and the engine's Luau's it called
    /// (each node's on the side of, and booked to, its nearest script function), so a burst is known by the function that
    /// made it, however many functions share it
    pub functions: Vec<(i32, f64, bool)>,
    /// Every call-tree node's work in the row (node id, ms). Heavy frames keep them, so a hitch can be traced to its nodes
    pub nodes: Vec<(usize, f64)>,
    /// What each charged site saved in the row, by calling context. Heavy frames keep them beside the nodes
    pub sites: Vec<SiteWork>,
}

/// The saving at one charged site in a row (what the clock charged less what a fix keeps paying), in the call-tree context
/// that ran it. The context lets the viewer tell a site apart from the same site in another context, and from a node fix.
#[derive(Clone, Debug)]
pub struct SiteWork {
    /// `cache` or `builtin`
    pub kind: &'static str,
    pub function: i32,
    pub pc: usize,
    /// The call-tree node of the context
    pub node: usize,
    pub saving_ms: f64,
}

/// One frame of the `cpu` kind: its host time, the run thread's cycles and the working set at its end
#[derive(Clone, Copy, Debug, Default)]
pub struct CpuFrame {
    pub frame: u64,
    pub phase: u32,
    pub host_ms: f64,
    pub cycles: u64,
    pub working_set: Option<u64>,
}

/// The call tree's work as the timeline last read it: each node's work and side, so each row's work splits between the
/// game's code and the harness's and its heaviest functions are named (when the VM steps)
#[derive(Default)]
#[doc(hidden)]
pub struct NodeWork {
    /// Each node's work (seconds) at the last reading
    work: Vec<f64>,
    /// Each node's side: true for the harness's
    harness: Vec<bool>,
    /// Each node's owner: its nearest script function (-1: none, the engine's own nodes)
    owner: Vec<i32>,
    /// Each function's own side: Some(harness) for a script's Luau, None for one whose work goes with its caller's (the
    /// engine's own Luau, mlua's helpers), as report.rs's tree_model puts them; C functions have no entry
    functions: Vec<Option<bool>>,
    /// The work clock at the last reading: while it stands still nothing was booked, and the walk is skipped
    clock: Option<f64>,
    /// (owner, the harness's side) -> work since the last reading (kept to reuse its room)
    by_function: FxHashMap<(i32, bool), f64>,
    site_work: FxHashMap<(&'static str, i32, usize, usize), f64>,
}

/// What a row's nodes did since the last reading: the game's and the harness's work (seconds) and every script function's
#[derive(Default)]
#[doc(hidden)]
pub struct RowWork {
    #[doc(hidden)]
    pub game: f64,
    #[doc(hidden)]
    pub harness: f64,
    #[doc(hidden)]
    pub functions: Vec<(i32, f64, bool)>,
    #[doc(hidden)]
    pub nodes: Vec<(usize, f64)>,
    #[doc(hidden)]
    pub sites: Vec<SiteWork>,
}

impl NodeWork {
    /// Reads the call tree's work booked since the last reading (`clock`: the work clock now)
    #[doc(hidden)]
    pub fn read(&mut self, state: *mut lua_State, clock: f64) -> RowWork {
        let mut out = RowWork::default();
        if self.clock == Some(clock) {
            return out;
        }
        self.clock = Some(clock);
        self.learn_new_functions(state);
        self.read_nodes(state, &mut out);
        self.read_site_charges(state, &mut out);
        out
    }

    /// Learns the side of each function the VM made since the last reading
    fn learn_new_functions(&mut self, state: *mut lua_State) {
        let functions = &mut self.functions;
        vm::walk_functions(state, functions.len(), |_, source, flags| {
            let module = report::module_name(source);
            let is_script = flags & vm::EXEMPT == 0 && !module.starts_with("__mlua");
            functions.push(is_script.then(|| report::harness_module(module)));
        });
    }

    /// Books each node's new work to its side and its owning function
    fn read_nodes(&mut self, state: *mut lua_State, out: &mut RowWork) {
        self.by_function.clear();
        let (work, harness, owner, functions, by_function) = (&mut self.work, &mut self.harness, &mut self.owner, &self.functions, &mut self.by_function);
        vm::walk_nodes(state, |id, parent, function, now| {
            if id >= work.len() {
                // (a node comes after its parent, and keeps its parent and function)
                let own_side = if function >= 0 { functions.get(function as usize).copied().flatten() } else { None };
                let parent_side = parent >= 0 && harness.get(parent as usize).copied().unwrap_or(false);
                harness.push(own_side.unwrap_or(parent_side));
                let parent_owner = if parent >= 0 { owner.get(parent as usize).copied().unwrap_or(-1) } else { -1 };
                owner.push(if own_side.is_some() { function } else { parent_owner });
                work.push(0.0);
            }
            let new_work = now - work[id];
            if new_work == 0.0 {
                return;
            }
            work[id] = now;
            out.nodes.push((id, new_work));
            let side = harness[id];
            if side {
                out.harness += new_work;
            } else {
                out.game += new_work;
            }
            // (booked to its script function: the engine's own nodes, with none, are no function's)
            if owner[id] >= 0 {
                *by_function.entry((owner[id], side)).or_default() += new_work;
            }
        });
        let mut functions: Vec<(i32, f64, bool)> = Vec::new();
        for (&(function, side), &work) in &self.by_function {
            if work > 0.0 {
                functions.push((function, work, side));
            }
        }
        // (the heaviest first; equal work by function id, then side)
        crate::sort::by(&mut functions, |a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)).then(a.2.cmp(&b.2)));
        out.functions = functions;
    }

    /// Books the saving each charged site gained since the last reading: what the clock charged it, less what a fix keeps
    /// paying (a table's first touch, the presized build, the fast path's work). A source rewrite's
    /// unknown setup makes a builtin's figure an upper bound.
    fn read_site_charges(&mut self, state: *mut lua_State, out: &mut RowWork) {
        let site_work = &mut self.site_work;
        vm::walk_site_charges(state, |site| {
            let saving_so_far = site.charged - site.retained;
            let key = (site.kind, site.function, site.pc, site.node);
            let saving_at_last_reading = site_work.insert(key, saving_so_far).unwrap_or(0.0);
            let new_saving = saving_so_far - saving_at_last_reading;
            if new_saving != 0.0 {
                out.sites.push(SiteWork { kind: site.kind, function: site.function, pc: site.pc, node: site.node, saving_ms: new_saving * 1000.0 });
            }
        });
    }
}

// What a run of the engine was (the summary's head)
#[derive(Clone, Debug, Default)]
pub struct Run {
    pub command: String,
    pub status: String,
    pub harness: Option<String>,
    pub frames: u64,
    pub seconds: f64,
    pub fps: f64,
    /// Script timeouts the run had (watchdog.rs), and those host time fired alone (its backstop: a profile that slows the run
    /// makes them likelier, so a run and its cpu pass are compared by them)
    pub script_timeouts: u64,
    pub host_backstop_timeouts: u64,
}

/// Running totals a frame's row is the difference of (taken when the frame begins)
#[derive(Clone, Copy, Default)]
#[doc(hidden)]
pub struct FrameTotals {
    #[doc(hidden)]
    pub work: f64,
    /// The work clock's collector charge so far (cost::collector_seconds)
    #[doc(hidden)]
    pub collector: f64,
    #[doc(hidden)]
    pub instructions: u64,
    #[doc(hidden)]
    pub allocated_bytes: u64,
    #[doc(hidden)]
    pub allocations: u64,
    #[doc(hidden)]
    pub gc_steps: u64,
    #[doc(hidden)]
    pub gc_seconds: f64,
    #[doc(hidden)]
    pub gc_freed: u64,
}

thread_local! {
    #[doc(hidden)]
    pub static ON: Cell<bool> = const { Cell::new(false) };
    /// The VM's resume callbacks before the counters took them (the counters call them on, and give them back at the
    /// collect); none while the counters hold none
    #[doc(hidden)]
    pub static RESUME_CALLBACKS: Cell<Option<(Option<ResumeCallback>, Option<ResumeCallback>)>> = const { Cell::new(None) };
}

/// lua.h `lua_Callbacks::preresume` and `postresume`
#[doc(hidden)]
pub type ResumeCallback = unsafe extern "C-unwind" fn(*mut lua_State);

/// Whether a profile of the suite runs on this thread
#[inline]
pub fn active() -> bool {
    ON.with(Cell::get)
}

#[doc(hidden)]
pub static NEXT_SESSION_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

thread_local! {
    /// The finishing session's [`State::cpu_pass_skipped`], while its report is written ([`Session::finish`])
    #[doc(hidden)]
    pub static CPU_PASS_SKIPPED: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Why the session whose report is being written took no `cpu` pass of its own though its kinds asked for one (report.rs, beside
/// its CPU figures)
#[doc(hidden)]
pub fn cpu_pass_skipped() -> Option<String> {
    CPU_PASS_SKIPPED.with(|why| why.borrow().clone())
}

#[doc(hidden)]
pub fn instructions(counters: &crate::cost::VmCounters) -> u64 {
    // (a native module's functions count apart: nativeops)
    counters.ops.iter().sum::<u64>() + counters.nativeops.iter().sum::<u64>()
}
