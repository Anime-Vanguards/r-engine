//! The profiling suite: `r-engine run|record ... --profile <kinds> [--profile-out <dir>]`, or [`Session`] from a host that
//! embeds the engine (docs/cli.md "Profiles and caches", docs/engine.md "Profiling").
//!
//! Kinds (comma-separated; `all` is every deterministic one):
//! - `work` (also `instructions`, `lines`): the VM steps every instruction and books the work clock's charges to the
//!   instruction that caused them: instructions and work per function and line (self and total), by opcode, call counts,
//!   callers and callees ([`vm`]). Exact and the same every run.
//! - `caches`: Luau's inline caches per call site (from the same stepping) and r-engine's own caches ([`caches`]).
//! - `alloc`: bytes and counts allocated by Luau stack and by type ([`memory`]).
//! - `heap`: snapshots of the reachable heap, what a full collection would keep, at the start, the end and each
//!   `Context.ProfilePhase` mark (by type, Instance class, the biggest by what they keep alive, the run's reachable
//!   objects by allocating stack), with the garbage the collector has not swept yet apart ([`memory::snapshot`]: nothing
//!   is collected for one), and the collector's work.
//! - `timeline`: one row a frame: work, host time, instructions, heap, allocations, collector, instances, connections,
//!   threads; a phase mark inside a frame splits its row (the part before is the phase before's). With `work`, each row
//!   splits its work between the game's code and the harness's and names its heaviest functions.
//! - `cpu`: the run thread's CPU cycles, the process's CPU time, page faults and peak memory ([`cpu`]).
//! - `hw`: the CPU's hardware counters (instructions, cycles, the cycles stalled waiting for load data, the L1 data
//!   cache's misses outstanding, branch mispredictions) per run, thread, phase and frame, and per Luau function, calling
//!   context and call site from readings around sampled calls, through the counter service ([`hw`]). Not in `all`: the
//!   stepping kinds' own work would be counted with the run's, so the counters are read in a run of their own.
//! - `phases`: where the command's wall time went (the `--profile` of before, timing.rs).
//! - `time`: host time sampled at the VM's safepoints (luau_profile.rs's ticker). Not in `all`: stepping makes the
//!   interpreter slower than the engine's Rust, so host time is read in a run of its own.
//! - `boundary`: Luau-to-engine crossings per call site (boundary.rs): what each crossing cost, the same instance's member
//!   read again in a frame, writes that changed nothing. In `all`: it walks a stack per crossing and books the VM's host
//!   calls at each safepoint, which added about 3-24 % to an `all` run's wall time in interleaved rounds on a loaded
//!   machine (the medians of three reviews' rounds: a leaderboard 3 %, tiny calls 7-13 %, a tight loop 13-24 %, 4,000
//!   reads and 100 writes a frame 21-28 %) and changed none of its figures.
//!
//! Each run writes, in the profile directory: `summary.txt` (also printed), `profile.json`, folded stacks
//! (`work.folded`, `instructions.folded`, `time.folded`, `alloc.folded`, `heap.folded`), `profile.speedscope.json` and
//! `report.html` ([`report`]); `r-engine profile diff <before> <after>` compares two ([`diff`]).
//!
//! Off, every hook is one thread-local read (the VM's own: one per interpreter entry); with a profile on, the work clock,
//! os.clock and what scripts see are unchanged: the profile allocates nothing on the VM's heap and changes nothing the
//! VM counts.

pub mod attribution {
    pub use r_engine_vm::profiler::attribution::*;
    #[doc(hidden)]
    pub mod in_engine;
    #[allow(unused_imports)]
    pub(crate) use crate::profiler::attribution::in_engine::finish;
    #[allow(unused_imports)]
    pub(crate) use r_engine_vm::reflection::{ClassId, NameId};
    #[allow(unused_imports)]
    pub(crate) use r_engine_vm::cost::MemberUse;
    #[allow(unused_imports)]
    pub(crate) use r_engine_vm::profiler::vm::Payer;
}
pub use r_engine_vm::profiler::caches;
pub use r_engine_vm::profiler::cpu;
pub use r_engine_vm::profiler::hw;
pub mod memory {
    pub use r_engine_vm::profiler::memory::*;
    #[doc(hidden)]
    pub mod in_engine;
    pub use crate::profiler::memory::in_engine::resolver;
}
pub use r_engine_vm::profiler::prices;
pub mod report {
    #[doc(hidden)]
    pub use r_engine_vm::profiler::report::in_base;
    #[doc(hidden)]
    pub use r_engine_kinds::profiler::report::in_kinds;
    #[allow(unused_imports)]
    pub(crate) use r_engine_vm::profiler::report::in_base::{HARNESS_FOLDER, engine_step_function};
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::profiler::report::in_kinds::tool_harness_enabled;
}
pub use r_engine_vm::profiler::stats;
pub use r_engine_vm::profiler::time;
pub use r_engine_vm::profiler::vm;

use std::{cell::{Cell, RefCell}, rc::{Rc, Weak}, time::Instant};

use crate::luau::{Lua, ffi::lua_State};
use rustc_hash::FxHashMap;

use crate::Engine;

#[doc(hidden)]
pub use r_engine_vm::profiler::in_base;
use in_base::{FrameTotals, NodeWork, instructions};
pub use in_base::{
    Config, CpuFrame, Kinds, Mark, Row, Run, SiteWork, Source, Totals, active, cpu_pass, phases_requested,
    profile_arguments, profile_value, requested,
};

/// The engine's state the profile reads, set at [`install`]
#[doc(hidden)]
pub struct Installed {
    state: *mut lua_State,
    engine: Weak<Engine>,
    /// (the VM's profile reads these cells by pointer while it steps: held here as long as it runs)
    _work: Rc<Cell<f64>>,
    _drained: Rc<Cell<f64>>,
    /// The engine's charges by kind, which the VM's profile reads by pointer too (cost::WorkKinds)
    kinds: Option<Rc<crate::cost::WorkKinds>>,
    counters: Option<*const crate::cost::VmCounters>,
    /// The timeline's row being built: when it began (host time, cycles), Some only inside a frame, and its part of the
    /// frame (0 until a phase mark splits the frame)
    frame_started: Option<(Instant, u64)>,
    part: u8,
    last: FrameTotals,
    /// The call tree's work at the row's start (the VM steps)
    nodes: NodeWork,
    /// The threads the VM had made when the frame began
    threads_made: u64,
}

impl Installed {
    /// The work clock's collector charge so far (cost::collector_seconds); 0 without the VM's counters
    fn collector_seconds(&self) -> f64 {
        let Some(counters) = self.counters else { return 0.0 };
        crate::cost::collector_seconds(unsafe { &*counters })
    }
}

#[doc(hidden)]
pub struct State {
    #[doc(hidden)]
    pub id: u64,
    #[doc(hidden)]
    pub config: Config,
    #[doc(hidden)]
    pub started: Instant,
    #[doc(hidden)]
    pub installed: Option<Installed>,
    #[doc(hidden)]
    pub sources: FxHashMap<String, Source>,
    #[doc(hidden)]
    pub phases: Vec<String>,
    #[doc(hidden)]
    pub phase: u32,
    #[doc(hidden)]
    pub marks: Vec<Mark>,
    #[doc(hidden)]
    pub rows: Vec<Row>,
    #[doc(hidden)]
    pub snapshots: Vec<memory::Snapshot>,
    #[doc(hidden)]
    pub collector: memory::Collector,
    /// Threads the VM made so far (the thread callback)
    #[doc(hidden)]
    pub threads_made: u64,
    /// The `cpu` kind's frames, and when the frame now running began
    #[doc(hidden)]
    pub cpu_frames: Vec<CpuFrame>,
    #[doc(hidden)]
    pub cpu_frame_started: Option<(Instant, u64)>,
    /// Why the `cpu` pass its kinds asked for was not run ([`Session::note_cpu_pass_skipped`])
    #[doc(hidden)]
    pub cpu_pass_skipped: Option<String>,
    /// Host time samples (`time`)
    #[doc(hidden)]
    pub time: Option<time::Time>,
    /// What the VM's profile and the allocation profile held when collected
    #[doc(hidden)]
    pub vm: Option<vm::Results>,
    #[doc(hidden)]
    pub attribution: Option<attribution::Results>,
    #[doc(hidden)]
    pub allocations: Option<memory::Allocations>,
    #[doc(hidden)]
    pub cpu: cpu::Counters,
    /// The hardware counters (`hw`)
    #[doc(hidden)]
    pub hw: Option<hw::Session>,
    #[doc(hidden)]
    pub warnings: Vec<String>,
    #[doc(hidden)]
    pub collected: bool,
    /// The work clock when the profile was collected
    #[doc(hidden)]
    pub end_work: f64,
    /// The profile's end as a mark (phase `end`): its counts when the profile was collected
    #[doc(hidden)]
    pub end: Option<Mark>,
    /// What the clock multiplied script work by and the device it priced (the report's units: Scheduler::price_scale)
    #[doc(hidden)]
    pub price_scale: f64,
    #[doc(hidden)]
    pub device: String,
}

impl State {
    /// The engine's frame, its time, its work and what its scripts asked it to do so far (zeros and None without an engine)
    fn engine_now(&self) -> (u64, f64, f64, Option<crate::cost::EngineOps>) {
        let Some(engine) = self.installed.as_ref().and_then(|installed| installed.engine.upgrade()) else { return (0, 0.0, 0.0, None) };
        let engine_state = engine.state.borrow();
        let ops = engine_state.sched.touched.borrow().ops();
        (engine_state.sched.frame, engine_state.sched.now, engine_state.sched.work_total(), Some(ops))
    }

    fn shapes(&self) -> Option<Box<[u64; crate::cost::SHAPES_COUNT]>> {
        use crate::cost::{CHILD_WRAPPERS_SLOT, SHAPES_SLOT};
        if !crate::env_track::with(crate::env_track::Key::R_ENGINE_WORK_COUNTERS, |value| value == Some("marks")) {
            return None;
        }
        let pointer = self.installed.as_ref()?.counters?;
        // SAFETY: as for totals(), the installed VM is live and paused on this thread.
        let counters = unsafe { &*pointer };
        Some(Box::new(counters.hostops[SHAPES_SLOT..=CHILD_WRAPPERS_SLOT].try_into().unwrap()))
    }

    /// The running counts now ([`Totals`]; None before the VM is installed)
    fn totals(&self) -> Option<Totals> {
        let installed = self.installed.as_ref()?;
        let kinds = self.config.kinds;
        let mut totals = Totals::default();
        if let Some(counters) = installed.counters.map(|counters| unsafe { &*counters }) {
            totals.vm_cold = crate::cost::cold_seconds(counters);
            let engine_cold = installed.kinds.as_ref().map_or(0.0, |kinds| kinds.totals()[vm::COLD]);
            totals.cold = totals.vm_cold + engine_cold;
            totals.collector = crate::cost::collector_seconds(counters);
            totals.luau = crate::cost::luau(counters);
            totals.insns = instructions(counters);
            totals.objects = counters.objects;
            totals.allocated = counters.allocated;
            totals.stored = counters.stored;
            totals.rehashed = counters.rehashed;
            totals.cold_tables = counters.coldtables;
            totals.cold_closures = counters.coldclosures;
            totals.cold_protos = counters.coldprotos;
            totals.cold_code = counters.coldcode;
            totals.sort_compares = counters.sortcompares;
            totals.sort_calls = counters.sortcalls;
            totals.buffer_fresh = counters.hostops[crate::cost::BUFFRESH_SLOT];
            totals.buffer_big = counters.hostops[crate::cost::BUFBIGCOPY_SLOT];
        }
        if kinds.has(Kinds::ALLOC) || kinds.has(Kinds::HEAP) {
            if let Some((bytes, objects, rehashes)) = memory::with(|allocations| (allocations.bytes, allocations.objects, (allocations.rehashes.events, allocations.rehashes.keys, allocations.rehashes.script_events, allocations.rehashes.script_keys))) {
                totals.alloc_bytes = Some(bytes);
                totals.allocs = Some(objects);
                totals.rehashes = Some(rehashes);
            }
        }
        totals.gc = (self.collector.steps, self.collector.cycles, self.collector.freed, self.collector.seconds);
        if kinds.has(Kinds::CACHES) {
            totals.caches = Some(unsafe { vm::cache_totals(installed.state) });
        }
        Some(totals)
    }
}

thread_local! {
    #[doc(hidden)]
    pub static STATE: RefCell<Option<Box<State>>> = const { RefCell::new(None) };
}

fn with_state<R>(body: impl FnOnce(&mut State) -> R) -> Option<R> {
    if !active() {
        return None;
    }
    STATE.with(|state| {
        let mut state = state.try_borrow_mut().ok()?;
        Some(body(state.as_mut()?))
    })
}

/// The kinds of the profile running on this thread (none when there is none)
pub fn kinds() -> Kinds {
    with_state(|state| state.config.kinds).unwrap_or_default()
}

thread_local! {
    static TEST_CACHES_LOCK: RefCell<Option<(usize, std::sync::RwLockReadGuard<'static, ()>)>> = const { RefCell::new(None) };
}

#[doc(hidden)]
#[doc(hidden)]
pub struct TestCachesGuard;

impl TestCachesGuard {
    #[doc(hidden)]
    pub fn acquire() -> Self {
        TEST_CACHES_LOCK.with(|slot| {
            let mut slot = slot.borrow_mut();
            match slot.as_mut() {
                Some((count, _)) => *count += 1,
                None => {
                    let guard = caches::TEST_SESSION_LOCK.read().unwrap_or_else(|poisoned| poisoned.into_inner());
                    *slot = Some((1, guard));
                }
            }
        });
        TestCachesGuard
    }
}

impl Drop for TestCachesGuard {
    fn drop(&mut self) {
        let _ = TEST_CACHES_LOCK.try_with(|slot| {
            let mut slot = slot.borrow_mut();
            if let Some((count, _)) = slot.as_mut() {
                *count -= 1;
                if *count == 0 {
                    *slot = None;
                }
            }
        });
    }
}

#[doc(hidden)]
pub fn cancel_state(state: State) {
    if state.config.kinds.has(Kinds::CACHES) {
        caches::cancel();
    }
    if state.config.kinds.has(Kinds::TIME) {
        crate::luau_profile::stop_suite_ticker();
    }
    if state.config.kinds.has(Kinds::BOUNDARY) {
        let _ = crate::boundary::finish();
    }
    if state.config.kinds.has(Kinds::PHASES) {
        let _ = crate::timing::finish_tree();
    }
    let _ = attribution::finish(None);
}

/// The place `lua`'s scripts run in is known, and with it what a frame's first uses cost (Scheduler::know_place): a running profile of
/// its VM books at the prices of that `place` (cost.rs place_of) from here on. `moved` is what the engine's own cells moved for the change.
pub fn repriced(lua: &Lua, place: u64, moved: f64) {
    if active()
        && kinds().steps()
        && let Some(prices) = vm::prices(place)
    {
        unsafe { vm::reprice(crate::luau::ffi::lua_mainthread(lua.state()), &prices, place, moved) };
    }
}

/// Hooks the VM of `lua` (its engine from the Lua's app data) for the running profile: the VM's stepping profile, the
/// allocation profile, the interrupt's sampling and collector events, the thread counter and a first heap snapshot.
/// Nothing when no profile runs.
pub fn install(lua: &Lua) {
    if !active() {
        return;
    }
    let Some(engine) = lua.app_data_ref::<Rc<Engine>>().map(|engine| engine.clone()) else { return };
    let state = unsafe { crate::luau::ffi::lua_mainthread(lua.state()) };
    let kinds = kinds();
    let (work, drained, counters) = {
        let engine_state = engine.state.borrow();
        (engine_state.sched.work.clone(), engine_state.sched.work_drained.clone(), engine_state.sched.vm_counters)
    };
    let place = counters.map_or(0, |counters| unsafe { &*counters }.hostops[crate::cost::PLACE_SLOT]);
    let prices = if kinds.steps() { vm::prices(place) } else { None };
    if kinds.steps() && prices.is_none() {
        with_state(|s| s.warnings.push("the work clock's model is not a weighted sum of the VM's counts: work is not booked per instruction".into()));
    }
    let host = Some((work.as_ptr() as *const f64, drained.as_ptr() as *const f64));
    let profiling_vm = unsafe { vm::start(state, kinds.steps(), prices.as_deref(), host) };
    if profiling_vm
        && place != 0
        && let Some(prices) = &prices
    {
        // (a run whose first frame is over: what new data adds is in no slot's price)
        unsafe { vm::reprice(state, prices, place, 0.0) };
    }
    if !profiling_vm {
        with_state(|s| s.warnings.push("another profile of the VM already runs on this thread".into()));
    } else if kinds.steps() && engine.peer.borrow().is_some() {
        // Only the first loopback client holds the server link, whichever world the recorder samples.
        with_state(|s| s.warnings.push("script instructions and function work cover only the first client. They exclude the loopback server and other clients.".into()));
    }
    // (host time names its samples without stepping: a chunk's functions and its inlined copies are registered as it loads, which
    // no other kind needs)
    if profiling_vm {
        unsafe { vm::chunks(state, kinds.has(Kinds::TIME)) };
        // (r-engine's tools' code is not the game's: the marks' cache totals leave it out, as the report's tables do)
        let mut tools = vec!["=r-interface.", "=r-engine."];
        let harness = format!("={}.", report::HARNESS_FOLDER);
        if report::tool_harness_enabled() {
            tools.push(&harness);
        }
        unsafe { vm::tool_chunks(state, &tools) };
    }
    let work_kinds = if profiling_vm && kinds.steps() && prices.is_some() {
        // (each booking keeps its cold, collector, dispatch, Studio-era and defaulted shares apart; the engine's cold charges keep who
        // paid them, and dispatches and resumptions are booked to the code that pays them)
        // (the cells live in Installed, as long as the profile runs)
        let work_kinds = Rc::new(crate::cost::WorkKinds::default());
        unsafe { vm::split(state, &crate::cost::slot_kinds(), work_kinds.as_ptr()) };
        attribution::begin();
        let mut engine_state = engine.state.borrow_mut();
        engine_state.sched.kinds = Some(work_kinds.clone());
        engine_state.sched.touched.borrow_mut().profile_work(Some(work_kinds.clone()));
        Some(work_kinds)
    } else {
        None
    };
    if kinds.has(Kinds::ALLOC) || kinds.has(Kinds::HEAP) {
        let step = with_state(|s| s.config.alloc_step).unwrap_or(1);
        unsafe { memory::start(state, step, kinds.has(Kinds::HEAP), Some(memory::resolver(Rc::downgrade(&engine)))) };
    }
    if kinds.has(Kinds::TIMELINE) {
        // threads made: the VM's thread callback (census.rs chains the same function)
        unsafe { (*crate::luau::ffi::lua_callbacks(state)).userthread = Some(crate::census::userthread) };
    }
    // (the run's CPU figures start with its VM: the command's startup is not the run's)
    with_state(|s| s.cpu.start());
    if kinds.has(Kinds::TIME) {
        // (the interpreter entered and left: host time between handlers is the engine's, booked when the next one starts)
        unsafe { vm::set_vm_hook(state, Some(vm_entered), std::ptr::null_mut()) };
        // (a sample after a C function holds its time: the VM's count of C calls says whether one ran since the last safepoint)
        crate::luau_profile::watch_c_calls(counters.map_or(std::ptr::null(), |counters| unsafe { &raw const (*counters).ccalls }));
        let base = crate::luau_profile::start_suite_ticker();
        with_state(|s| s.time = Some(time::Time::new(base)));
    }
    // the counters: a reading as the VM starts, and the VM's hook around the Luau calls it samples (hw/mod.rs)
    if kinds.has(Kinds::HW) {
        let counting = with_state(|s| {
            let phase = s.phase;
            let hw = s.hw.as_mut()?;
            hw.read(hw::What::Install, phase);
            Some(hw.counting())
        })
        .flatten()
        .unwrap_or(false);
        if counting && profiling_vm {
            unsafe { vm::set_calls(state, Some(call_hook), std::ptr::null_mut()) };
            // (and where a Luau thread holding a sampled call resumes and stops, so what it runs is booked to it)
            let callbacks = unsafe { &mut *crate::luau::ffi::lua_callbacks(state) };
            callbacks.preresume = Some(resume_hook);
            callbacks.postresume = Some(suspend_hook);
        }
    }
    let totals = FrameTotals { work: engine.state.borrow().sched.work_total(), instructions: counters.map(|c| instructions(unsafe { &*c })).unwrap_or(0), ..Default::default() };
    let (frame, seconds, ops) = {
        let engine_state = engine.state.borrow();
        let ops = engine_state.sched.touched.borrow().ops();
        (engine_state.sched.frame, engine_state.sched.now, ops)
    };
    with_state(|s| {
        s.installed = Some(Installed {
            state,
            engine: Rc::downgrade(&engine),
            _work: work,
            _drained: drained,
            kinds: work_kinds,
            counters,
            frame_started: None,
            part: 0,
            last: totals,
            nodes: NodeWork::default(),
            threads_made: 0,
        });
        s.price_scale = engine.state.borrow().sched.price_scale();
        s.device = engine.options.profile.device.kind().name().to_string();
        let (host, cycles) = (s.started.elapsed().as_secs_f64(), cpu::thread_cycles());
        let counts = s.totals();
        s.marks.push(Mark { phase: s.phases[0].clone(), frame, seconds, work: totals.work, host, cycles, totals: counts, shapes: s.shapes(), engine: Some(ops) });
    });
    if kinds.has(Kinds::HEAP) {
        snapshot("start");
    }
}

/// Whether the profile needs the VM's interrupt (time samples, collector events): luau_profile::install asks
pub fn wants_interrupt() -> bool {
    let kinds = kinds();
    // (the counters read around calls through the VM's own hook: hw/mod.rs)
    kinds.has(Kinds::TIME) || kinds.has(Kinds::HEAP) || kinds.has(Kinds::TIMELINE)
}

/// Whether the profile takes the VM's allocation callback
pub fn wants_allocations() -> bool {
    let kinds = kinds();
    kinds.has(Kinds::ALLOC) || kinds.has(Kinds::HEAP)
}

/// What the profile reads from the VM, taken while it still runs: the VM's stepping profile, the allocation profile, a
/// last heap snapshot. A host calls it before its VM goes (r-engine's commands do, at the run's end).
pub fn collect(_lua: &Lua) {
    let Some((state, kinds)) = with_state(|s| (s.installed.as_ref().map(|installed| installed.state), s.config.kinds)) else { return };
    let Some(state) = state else { return };
    if with_state(|s| s.collected).unwrap_or(true) {
        return;
    }
    // (the run's end, before the last snapshot's walk)
    let (ended, end_cycles) = (Instant::now(), cpu::thread_cycles());
    if kinds.has(Kinds::HEAP) {
        snapshot("end");
    }
    unsafe { vm::stop(state) };
    if kinds.has(Kinds::HW) {
        let callbacks = unsafe { &mut *crate::luau::ffi::lua_callbacks(state) };
        callbacks.preresume = None;
        callbacks.postresume = None;
    }
    with_state(|s| {
        let (frame, seconds, work, ops) = s.engine_now();
        let host = ended.duration_since(s.started).as_secs_f64();
        s.end = Some(Mark { phase: "end".into(), frame, seconds, work, host, cycles: end_cycles, totals: s.totals(), shapes: s.shapes(), engine: ops });
    });
    // (the VM the profile ran on, stopped above and freed below)
    let results = unsafe { vm::results(state) };
    unsafe { vm::free(state) };
    let engine = with_state(|s| s.installed.as_ref().and_then(|installed| installed.engine.upgrade())).flatten();
    if let Some(engine) = &engine {
        let mut state = engine.state.borrow_mut();
        state.sched.kinds = None;
        state.sched.touched.borrow_mut().profile_work(None);
    }
    let attributed = attribution::finish(engine.as_deref());
    let allocations = if kinds.has(Kinds::ALLOC) || kinds.has(Kinds::HEAP) { unsafe { memory::stop(state) } } else { None };
    if kinds.has(Kinds::TIMELINE) && !crate::census::installed() {
        // (the thread callback stays while a census uses it)
        unsafe { (*crate::luau::ffi::lua_callbacks(state)).userthread = None };
    }
    if kinds.has(Kinds::TIME) {
        let ticks = crate::luau_profile::ticks();
        with_state(|s| {
            let phase = s.phase;
            if let Some(time) = s.time.as_mut() {
                time.finish(ticks, crate::luau_profile::in_vm(), phase);
            }
        });
        crate::luau_profile::stop_suite_ticker();
    }
    with_state(|s| {
        let phase = s.phase;
        if let Some(hw) = s.hw.as_mut() {
            hw.end(phase);
        }
        s.end_work = s.installed.as_ref().and_then(|installed| installed.engine.upgrade()).map_or(0.0, |engine| engine.state.borrow().sched.work_total());
        s.vm = Some(results);
        s.attribution = attributed;
        s.allocations = allocations;
        s.collected = true;
    });
}

/// A heap snapshot now (`label`: the phase mark or `start` / `end`)
fn snapshot(label: &str) {
    let Some((state, engine, top)) = with_state(|s| {
        let installed = s.installed.as_ref()?;
        Some((installed.state, installed.engine.clone(), s.config.top))
    })
    .flatten() else {
        return;
    };
    let (frame, seconds) = engine.upgrade().map_or((0, 0.0), |engine| {
        let state = engine.state.borrow();
        (state.sched.frame, state.sched.now)
    });
    let resolver = memory::resolver(engine);
    let snapshot = unsafe { memory::snapshot(state, label, frame, seconds, Some(&*resolver), top.max(25)) };
    with_state(|s| s.snapshots.push(snapshot));
}

/// `Context.ProfilePhase(name)` (and the first frame's `frames`): the phase of what follows; a heap snapshot when the
/// profile takes them
pub fn phase(name: &str) {
    if !active() {
        return;
    }
    // (the mark's clocks first: what the mark itself does is not the phase before's)
    let (now, cycles) = (Instant::now(), cpu::thread_cycles());
    let Some((stepping, snapshots, state, before)) = with_state(|s| {
        let before = s.phase;
        let id = match s.phases.iter().position(|phase| phase == name) {
            Some(id) => id as u32,
            None => {
                s.phases.push(name.to_string());
                s.phases.len() as u32 - 1
            }
        };
        s.phase = id;
        if let Some(hw) = s.hw.as_mut() {
            hw.read(hw::What::Mark, id);
        }
        let (frame, seconds, work, ops) = s.engine_now();
        let host = now.duration_since(s.started).as_secs_f64();
        let totals = s.totals();
        s.marks.push(Mark { phase: name.to_string(), frame, seconds, work, host, cycles, totals, shapes: s.shapes(), engine: ops });
        (s.config.kinds.steps(), s.config.kinds.has(Kinds::HEAP) && name != "frames", s.installed.as_ref().map(|installed| (installed.state, id)), before)
    }) else {
        return;
    };
    if let Some((vm_state, id)) = state {
        if stepping {
            // (books what the instruction that made the mark was charged so far to the phase before)
            unsafe { vm::phase(vm_state, id) };
        }
        memory::with(|allocations| allocations.phase = id);
    }
    // a mark inside a frame: the frame's row so far is the phase before's, and the rest of the frame is a row of the new
    // phase's (the summary books a phase's work from its mark, so a frame's work is booked the same way)
    let engine = with_state(|s| {
        let in_frame = (s.config.kinds.has(Kinds::TIMELINE) || s.config.kinds.steps()) && s.installed.as_ref().is_some_and(|installed| installed.frame_started.is_some());
        in_frame.then(|| s.installed.as_ref().and_then(|installed| installed.engine.upgrade())).flatten()
    })
    .flatten();
    if let Some(engine) = &engine {
        with_state(|s| close_row(s, engine, before, true));
    }
    if snapshots {
        snapshot(name);
        // (the snapshot's walk is the profile's own time, not the frame part's)
        if engine.is_some() {
            with_state(|s| {
                if let Some(started) = s.installed.as_mut().and_then(|installed| installed.frame_started.as_mut()) {
                    *started = (Instant::now(), cpu::thread_cycles());
                }
            });
        }
    }
}

/// A frame begins (scheduler::step): its host time, cycles and totals start here (what ran between frames is not the
/// frame's: a harness's setup before the first frame is the startup phase's)
pub fn frame_begin(engine: &Engine) {
    with_state(|s| {
        let phase = s.phase;
        if let Some(hw) = s.hw.as_mut() {
            hw.read(hw::What::FrameBegin, phase);
        }
        if s.config.kinds.has(Kinds::CPU) {
            s.cpu_frame_started = Some((Instant::now(), cpu::thread_cycles()));
        }
        if !s.config.kinds.has(Kinds::TIMELINE) && !s.config.kinds.steps() {
            return;
        }
        let collector = (s.collector.steps, s.collector.seconds, s.collector.freed);
        let stepping = s.config.kinds.steps();
        let threads_made = s.threads_made;
        let Some(installed) = s.installed.as_mut() else { return };
        installed.frame_started = Some((Instant::now(), cpu::thread_cycles()));
        installed.part = 0;
        installed.threads_made = threads_made;
        let (allocated_bytes, allocations) = memory::with(|allocations| (allocations.bytes, allocations.objects)).unwrap_or((0, 0));
        let work = engine.state.borrow().sched.work_total();
        installed.last = FrameTotals {
            work,
            collector: installed.collector_seconds(),
            instructions: installed.counters.map(|counters| instructions(unsafe { &*counters })).unwrap_or(0),
            allocated_bytes,
            allocations,
            gc_steps: collector.0,
            gc_seconds: collector.1,
            gc_freed: collector.2,
        };
        // (what the call tree took between frames is no frame's)
        if stepping {
            installed.nodes.read(installed.state, work);
        }
    });
}

/// The timeline's row from the row's start to now, in `phase`, its totals starting over: at a frame's end, or at a
/// phase mark inside the frame (`split`: the frame goes on, as its next part)
fn close_row(s: &mut State, engine: &Engine, phase: u32, split: bool) {
    let stepping = s.config.kinds.steps();
    let (steps, seconds_gc, freed, threads_made) = (s.collector.steps, s.collector.seconds, s.collector.freed, s.threads_made);
    let own_host = !s.config.kinds.slows_the_run();
    let detailed = s.config.kinds.has(Kinds::TIMELINE);
    let Some(installed) = s.installed.as_mut() else { return };
    let Some((started, cycles)) = installed.frame_started.take() else { return };
    let engine_state = engine.state.borrow();
    let work = engine_state.sched.work_total();
    let insns = installed.counters.map(|counters| instructions(unsafe { &*counters })).unwrap_or(0);
    let (allocated_bytes, allocations) = memory::with(|allocations| {
        allocations.resolve_deferred();
        (allocations.bytes, allocations.objects)
    })
    .unwrap_or((0, 0));
    let collector = installed.collector_seconds();
    let totals = FrameTotals { work, collector, instructions: insns, allocated_bytes, allocations, gc_steps: steps, gc_seconds: seconds_gc, gc_freed: freed };
    let last = installed.last;
    let booked = stepping.then(|| installed.nodes.read(installed.state, work));
    let part = if split || installed.part > 0 { installed.part + 1 } else { 0 };
    let row = Row {
        frame: engine_state.sched.frame,
        seconds: engine_state.sched.now,
        phase,
        host_ms: own_host.then(|| started.elapsed().as_secs_f64() * 1e3),
        work_ms: (totals.work - last.work) * 1e3,
        collector_ms: (totals.collector - last.collector) * 1e3,
        instructions: totals.instructions - last.instructions,
        heap_bytes: if detailed { (unsafe { vm::total_bytes(installed.state) }) as u64 } else { 0 },
        allocated_bytes: totals.allocated_bytes - last.allocated_bytes,
        allocations: totals.allocations - last.allocations,
        gc_steps: totals.gc_steps - last.gc_steps,
        gc_ms: (totals.gc_seconds - last.gc_seconds) * 1e3,
        gc_freed: totals.gc_freed - last.gc_freed,
        instances: if detailed { engine_state.dom.census(engine_state.collection.game) } else { (0, 0, 0) },
        connections: if detailed { engine_state.signals.counts().1 as u64 } else { 0 },
        threads_made: threads_made.saturating_sub(installed.threads_made),
        cycles: own_host.then(|| cpu::thread_cycles().saturating_sub(cycles)),
        part,
        sides: booked.as_ref().map(|booked| (booked.game * 1e3, booked.harness * 1e3)),
        nodes: booked.as_ref().map(|booked| booked.nodes.iter().map(|&(node, seconds)| (node, seconds * 1e3)).collect()).unwrap_or_default(),
        sites: booked.as_ref().map(|booked| booked.sites.clone()).unwrap_or_default(),
        functions: booked.map(|booked| booked.functions.into_iter().map(|(function, work, harness)| (function, work * 1e3, harness)).collect()).unwrap_or_default(),
    };
    installed.threads_made = threads_made;
    let earlier = usize::from(installed.part);
    if split {
        installed.part = part;
        installed.last = totals;
        installed.frame_started = Some((Instant::now(), cpu::thread_cycles()));
    }
    drop(engine_state);
    let frame = row.frame;
    s.rows.push(row);
    // (the frame's number moves on at its render step, after its Heartbeats: its earlier parts take the number its end has)
    if !split && earlier > 0 {
        let at = s.rows.len() - 1;
        for row in &mut s.rows[at.saturating_sub(earlier)..at] {
            row.frame = frame;
        }
    }
}

/// A frame ended (scheduler::step): its timeline row (its last part's, when a phase mark split it)
pub fn frame_end(engine: &Engine) {
    with_state(|s| {
        let phase = s.phase;
        if let Some(hw) = s.hw.as_mut() {
            hw.read(hw::What::FrameEnd(engine.state.borrow().sched.frame), phase);
        }
        if let Some((started, cycles)) = s.cpu_frame_started.take() {
            let working_set = s.cpu.sample();
            s.cpu_frames.push(CpuFrame { frame: engine.state.borrow().sched.frame, phase, host_ms: started.elapsed().as_secs_f64() * 1e3, cycles: cpu::thread_cycles().saturating_sub(cycles), working_set });
        }
        if !s.config.kinds.has(Kinds::TIMELINE) && !s.config.kinds.steps() {
            return;
        }
        close_row(s, engine, phase, false);
    });
}

thread_local! {
    /// The tick the safepoint's work last ran for (a test's view of it)
    pub static LAST_SAFEPOINT: Cell<u64> = const { Cell::new(0) };
}

/// The interrupt at a non-GC safepoint where the ticker moved (luau_profile.rs compares it first): a host time sample
///
/// # Safety
/// `state` is a live thread of the VM the profile runs on.
pub unsafe fn safepoint(state: *mut lua_State, ticks: u64) {
    crate::luau_profile::set_suite_seen(ticks);
    if crate::testing::on() {
        LAST_SAFEPOINT.with(|last| last.set(ticks));
    }
    with_state(|s| {
        let phase = s.phase;
        if let Some(time) = s.time.as_mut() {
            crate::luau_profile::set_seen(ticks);
            unsafe { time.safepoint(state, ticks, phase) };
        }
    });
}

/// The VM's hook (lua_setprofilevm): the interpreter entered from outside it, or left back to it. Host time since the last
/// booking was the engine's or the Luau that ran last; booked when the ticker moved.
unsafe extern "C-unwind" fn vm_entered(_ud: *mut std::ffi::c_void, state: *mut lua_State, entered: std::ffi::c_int) {
    let entered = entered != 0;
    let ticks = crate::luau_profile::ticks();
    if ticks != crate::luau_profile::seen() {
        crate::luau_profile::set_seen(ticks);
        with_state(|s| {
            let phase = s.phase;
            if let Some(time) = s.time.as_mut() {
                unsafe { time.vm(state, entered, ticks, phase) };
            }
        });
    }
    crate::luau_profile::set_in_vm(entered);
}

/// One of the engine's own steps begins (`Some(name)`: the animator, joints, physics, the recorder) or the innermost ends
/// (luau_profile::engine_step): its host time is booked to a frame of its own
pub fn time_step(step: Option<&str>) {
    let ticks = crate::luau_profile::ticks();
    with_state(|s| {
        let phase = s.phase;
        if let Some(time) = s.time.as_mut() {
            crate::luau_profile::set_seen(ticks);
            match step {
                Some(name) => time.step_begin(name, crate::luau_profile::in_vm(), ticks, phase),
                None => time.step_end(ticks, phase),
            }
        }
    });
}

/// An Instance API call begins (`begin`) or ends, and the ticker moved (luau_profile::ApiCall): the host time since the last
/// booking was the Luau that made the call, or the call's own (booked to its line)
///
/// # Safety
/// `state` is a live thread of the VM the profile runs on.
pub unsafe fn time_call(state: *mut lua_State, begin: bool, ticks: u64) {
    with_state(|s| {
        let phase = s.phase;
        if let Some(time) = s.time.as_mut() {
            // (the profile's own thread: another thread's Instance API calls see the switch, not this state)
            crate::luau_profile::set_seen(ticks);
            if begin {
                unsafe { time.call_begin(state, ticks, phase) };
            } else {
                unsafe { time.call_end(state, ticks, phase) };
            }
        }
    });
}

/// The VM's hook around a Luau call it sampled (vm::CALL_ENTER as its first instruction is about to run, vm::CALL_LEAVE as
/// it returns): the counters' readings, so what ran inside the call is its own (hw/mod.rs)
unsafe extern "C-unwind" fn call_hook(_ud: *mut std::ffi::c_void, state: *mut lua_State, event: std::ffi::c_int, function: std::ffi::c_int, every: std::ffi::c_int, depth: std::ffi::c_int) {
    with_state(|s| {
        let phase = s.phase;
        if let Some(hw) = s.hw.as_mut() {
            hw.call(state, event, function, every, depth, phase);
        }
    });
}

/// The VM's `preresume`: a Luau thread is about to run (hw/mod.rs reads there when it holds a sampled call)
unsafe extern "C-unwind" fn resume_hook(state: *mut lua_State) {
    with_state(|s| {
        let phase = s.phase;
        if let Some(hw) = s.hw.as_mut() {
            unsafe { hw.resume(state, phase) };
        }
    });
}

/// The VM's `postresume`: a Luau thread stopped (it yielded, returned, or an error ended it)
unsafe extern "C-unwind" fn suspend_hook(state: *mut lua_State) {
    with_state(|s| {
        let phase = s.phase;
        if let Some(hw) = s.hw.as_mut() {
            unsafe { hw.suspend(state, phase) };
        }
    });
}

/// One of the engine's own steps begins (`Some(name)`) or ends (luau_profile::engine_step): the counters' readings around
/// it, so its counts are its own; whether the counters read it
pub fn hw_step(step: Option<&str>) -> bool {
    with_state(|s| {
        let phase = s.phase;
        let hw = s.hw.as_mut().filter(|hw| hw.counting())?;
        hw.step(step.map(report::engine_step_function), phase);
        Some(())
    })
    .flatten()
    .is_some()
}

/// The interrupt at a collector step's start and end
///
/// # Safety
/// `state` is a live thread of the VM the profile runs on.
pub unsafe fn gc_interrupt(state: *mut lua_State) {
    with_state(|s| unsafe { s.collector.interrupt(state) });
}

/// The VM made (`parent` set) or freed a thread (census.rs's callback): the threads made are counted (what the collector has
/// freed by a frame follows its pace, not the program's)
pub fn thread_event(made: bool) {
    if made {
        with_state(|s| s.threads_made += 1);
    }
}

/// A module chunk was compiled (lua/modules.rs): its source, for the annotated listing
pub fn source_loaded(name: &str, path: Option<&str>, text: &Rc<[u8]>) {
    with_state(|s| {
        if s.config.kinds.steps() || s.config.kinds.has(Kinds::TIME) || s.config.kinds.has(Kinds::ALLOC) {
            s.sources.insert(name.to_string(), Source { path: path.map(str::to_string), text: text.clone() });
        }
    });
}
