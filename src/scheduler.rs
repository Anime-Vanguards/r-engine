//! Virtual-time task scheduler (port of `runtime/engine/scheduler.luau`): the deferred queue with
//! causal event depth, task / legacy timers, virtual clocks, the frame loop, display-duration
//! stepping and recorded Studio clocks. Every rule is the Luau runtime's (measured in Studio by the
//! runtime this was ported from):
//!
//! Studio edit mode: Heartbeat runs on its own ~240 Hz clock and rendering at 60 Hz, so one frame
//! is 4 x [ legacy wait/spawn/delay resumptions, task.wait/task.delay resumptions, Heartbeat ]
//! then the render step: BindToRenderStep callbacks, the TweenService step, RenderStepped,
//! PreRender, layout. The Heartbeat dts replay a fixed two-frame pattern of float32 beats whose
//! sum exceeds 1/60 by the smallest step. Running games (Mode ~= "edit") get one Heartbeat per
//! frame, as a playing client runs it (measured, Studio 0.744 and 0.747, tools/parity): wait / delay /
//! spawn resumptions (then a full flush), PreAnimation, Stepped / PreSimulation and PostSimulation
//! when a 240 Hz tick is due, the due task.wait / task.delay threads (then one pass over the
//! deferred queue), Heartbeat, then the render step (bindings, the tween step, the style pass,
//! LogService.MessageOut, one pass, RenderStepped / PreRender, a full flush).
//!
//! A render is a pure function of its inputs and the hour: the wall clock starts at the current
//! whole hour and math.random at a fixed seed. A recorded Studio clock (R_INTERFACE_CLOCK, written by
//! `r-interface compare`) replaces the ideal frame clock with the Heartbeats and render steps of that
//! Studio run, its os.clock / tick / DateTime / GetServerTimeNow values and its random seed, and
//! ends the run where Studio captured (see [`Scheduler::use_recorded_clock`]).

use std::{collections::BinaryHeap, collections::VecDeque, rc::Rc};

use crate::luau::prelude::*;
use rustc_hash::FxHashMap;
use serde_json::Value as Json;

use super::{
    Engine, InstanceId, Options, profile,
    signal::{ConnectionId, SignalId},
    value::Value,
};

#[doc(hidden)]
pub use r_engine_vm::scheduler::in_base;
#[doc(hidden)]
pub use r_engine_luacore::scheduler::in_luacore;
#[doc(hidden)]
pub use r_engine_kinds::scheduler::in_kinds;
pub(crate) use in_base::{
    DispatchPrice, Ran, Report, SignalMode, pack_outcome_for,
};
use in_base::{
    BeatClock, Beside, ChildWaiters, DEBRIS_LIMIT, EngineJob, EngineTimer, FROZEN_EPOCH_MILLIS, FrameLead,
    InvokeAnswer, LONGEST_GAME_STEP, RENDER_PHASE, ResumeError, RunClock, SHORTEST_STEP, current_hour_millis, default_random_seed,
    json_number, lua_hasfinalizers, lua_pushfinalizerfunction, next_f32, thread_values,
};
pub use in_base::{ClockStart, ClockTape, DispatchKind, GROWTH_CUT_FLOOR, Job, JobTarget, MAX_REENTRANCY, Muted, NOT_SUSPENDED, NOT_SUSPENDED_ARGUMENTS, NO_OUTPUT, NO_SIGNAL, Phase, RecordedEvent, Timer, TimerKind, f32r, standard_offset_of, standard_offset_seconds};
#[doc(hidden)]
pub use in_base::{HourPin, WAITER_KEY_VISITS, pin_hour, wall_hour_millis};
pub use in_luacore::error_message;
pub(crate) use in_kinds::ThreadEnd;
use in_kinds::QueuedJob;

/// The least wait() / spawn() / delay() waits ([`Scheduler::schedule_legacy`])
const LEGACY_MINIMUM_WAIT: f64 = 0.03;

/// What os.clock() reads at virtual time 0 where no recorded clock says
const CLOCK_ORIGIN: f64 = 10000.0;

/// How many reads in a row may find the clock standing still before each adds [`CLOCK_CALL_QUANTUM`] seconds ([`Scheduler::elapsed`])
const CLOCK_CALL_ALLOWANCE: u32 = 256;
const CLOCK_CALL_QUANTUM: f64 = 1e-5;

pub type PhaseHook = Rc<dyn Fn(&Lua, &Rc<Engine>, f64) -> LuaResult<()>>;
/// What a hook keeps by frames, moved on by a count of skipped frames ([`IdleHook::skipped`])
pub type SkippedFrames = Rc<dyn Fn(&Engine, u64)>;

/// What a hook added with [`Scheduler::add_idle_hook`] says for Context.Advance's skip ([`skip_idle`])
#[derive(Clone)]
pub struct IdleHook {
    /// Whether the hook would do nothing in the next frame, script-visible or not
    pub idle: Rc<dyn Fn(&Engine) -> bool>,
    /// The frames skipped (their count): what the hook keeps by frames moves on as their steps would have moved it
    pub skipped: Option<SkippedFrames>,
}

pub struct Scheduler {
    pub now: f64,
    /// What time() reads from a running game's frame start to its simulation step (PreAnimation): the last frame's time, while
    /// `now`, the frame's clock (os.clock, the timers' deadlines), is already the frame's; None elsewhere ([`Scheduler::time`])
    #[doc(hidden)]
    pub time_behind: Option<f64>,
    /// Only Luau time() in a fixed place. The frame, timers and step driver still use their own clocks.
    #[doc(hidden)]
    pub fixed_ticks: Option<u64>,
    /// Workspace.DistributedGameTime in a running game: `now` as of the last simulation step, or what a script wrote since; None
    /// before the first step, where it reads time() (services/mod.rs install_workspace_and_camera)
    pub game_time: Option<f64>,
    pub frame: u64,
    /// The output lines waiting for LogService.MessageOut: a server and an edit run deliver them after the frame's Heartbeat
    /// handlers and the deferred work they leave, a playing client at the start of its next step ([`deliver_log`], `render`)
    pub log_queue: Vec<crate::LogLine>,
    /// A playing client's lines from before its render step, while that step runs (`render`); empty between, its buffer kept
    #[doc(hidden)]
    pub log_early: Vec<crate::LogLine>,
    /// While MessageOut's handlers run: a line they log reaches no handler (measured)
    pub delivering_log: bool,
    pub heartbeat_count: u64,
    pub frame_duration: f64,
    /// Edit-mode Heartbeat beats of a 60 Hz frame, in ms, one entry per frame, cycled
    pub heartbeat_pattern: Option<Vec<Vec<f64>>>,
    pub edit_mode: bool,
    pub clock_base: f64,
    pub epoch_millis: f64,
    epoch_pinned: bool,
    pub random_seed: f64,
    pub max_deferred_per_flush: usize,
    /// Set once a recorded clock reached Studio's capture point: nothing runs after it
    pub captured: bool,
    /// Clock reads in a row that found the clock where the last one left it (this phase; with a frozen clock, this outermost
    /// resumption)
    #[doc(hidden)]
    pub phase_clock_calls: u32,
    /// How many scheduler resumptions are running, nested (scheduler::resume)
    resume_depth: u32,
    /// The outermost resumptions so far, and the profiler labels a script opened and did not close yet with the one it opened them
    /// in ([`Scheduler::open_profile_label`])
    resumptions: u64,
    profile_labels: (u64, u32),
    /// The threads those resumptions run, outermost first (a script's stop leaves the ones of its run going: scripts.rs retire)
    resuming: Vec<usize>,
    /// What those reads past the allowance added (this phase) and the last clock they saw, without it
    clock_drift: f64,
    #[doc(hidden)]
    pub last_clock: f64,
    /// The work the clock took in at each reading, kept or given back ([`ClockTape`], [`crate::Options::clock_tape`])
    pub clock_tape: ClockTape,
    /// Readings a `Replay` tape had no value left for
    pub clock_tape_short: u64,
    /// Script work charged since the last clock read (seconds of Studio's time, [`crate::cost`]);
    /// shared with the Instance API's C metamethods, which charge without borrowing the state
    pub work: Rc<std::cell::Cell<f64>>,
    /// Depth of the engine's own Luau that prices itself (services.luau Priced): the Instance API's charges
    /// are dropped while it is above 0, shared with the C metamethods like `work`
    pub muted: Rc<std::cell::Cell<u32>>,
    /// What clock reads have taken out of `work` so far (the profile of the work clock adds it back:
    /// [`crate::luau_profile`])
    pub work_drained: Rc<std::cell::Cell<f64>>,
    /// The frame each instance was last touched in (cost.rs COLD_TOUCH), shared with the C metamethods like `work`
    pub touched: Rc<std::cell::RefCell<crate::cost::Touched>>,
    /// The engine's charges by kind (cost.rs WorkKinds: cold, dispatch, Studio-era and defaulted prices), running totals beside `work`'s
    pub kinds: Option<Rc<crate::cost::WorkKinds>>,
    /// The Luau VM's work counters (lua::raw::install), charged by what they cost Studio (cost::luau)
    pub vm_counters: Option<*const crate::cost::VmCounters>,
    /// Whether the VM counts cold touches (cost::cold_tracking): on from the first frame of a VM whose scripts are interpreted
    pub cold_tracking: bool,
    /// The instances of the place the scripts run in ([`Scheduler::know_place`]): a client's server's until its own first frame
    place: usize,
    /// Whether the first frame told the prices of first uses what place it is
    placed: bool,
    /// What the VM's work had cost when last charged
    vm_charged: f64,
    /// The work clock:the virtual time plus the work charged since, never behind the frame's time
    #[doc(hidden)]
    pub cpu: f64,
    /// How far frames that ran over their length have put the work clock ahead of the virtual time
    #[doc(hidden)]
    pub stretch: f64,
    /// Where the clock had reached when the current frame began (its first read starts no earlier)
    #[doc(hidden)]
    pub carry: f64,
    /// How far time() is ahead of the virtual time: what a running game's frames that ran over their length added to it
    /// ([`Scheduler::game_delta`])
    game_ahead: f64,
    /// A loopback client that joined after its server's frames alone
    #[doc(hidden)]
    pub beside: Option<Beside>,
    /// A loopback server that ran frames alone before its clients joined
    #[doc(hidden)]
    pub run: Option<RunClock>,
    /// A running game's frame: its length in virtual time, and how much longer than it the frame before lasted, which is how much
    /// later than the virtual time says this one began ([`Scheduler::open_frame`]; 0 where the work fitted the frame)
    #[doc(hidden)]
    pub frame_length: f64,
    #[doc(hidden)]
    pub over: f64,
    /// How long after their frame's start the last simulation step, Heartbeat step and render step began, where the work before them
    /// had run past the frame's length (0 elsewhere): [`Scheduler::step_delta`]
    late: [f64; 3],
    /// Whether the render step waits for its place in the frame ([`Scheduler::await_render`]): a playing client's, until work runs a
    /// frame whose render step waited past its end
    render_waits: bool,
    /// How much of the clock's time since the frame's start was no work of the frame's: its render step's wait, and the lateness the
    /// wait before left it to begin with. No dt counts it.
    #[doc(hidden)]
    pub rest: f64,
    /// What the Heartbeat handlers get for their dt where it is not the frame's length (run_timers to heartbeat_handlers)
    #[doc(hidden)]
    pub beat: Option<f64>,
    /// Work from play client harness entry to the first frame, kept as an offset on Luau's os.clock alone.
    client_setup: Option<f64>,
    /// Whether work advances the frame and timer clocks: from the first frame on
    charging: bool,
    /// R_ENGINE_FROZEN_CLOCK=1: os.clock and elapsedTime follow the frames only, as in an untimed build. Work moves no clock reading,
    /// so a code change that is faster or slower leaves what a script writes from the time it reads as it was. Nor do the reads:
    /// they count against the allowance only in a row within one resumption, so only a busy loop moves the clock, and a frame's
    /// threads that each read it (copies timed on os.clock) all read the frame's time, as the bench's frame-locked clock gives
    /// them however many there are
    pub frozen_clock: bool,
    /// Roblox's script execution timeout for this VM's resumptions (watchdog.rs; installed by `r-engine run` / `r-engine record`)
    pub timeout: Option<crate::watchdog::ScriptTimeout>,
    /// The Heartbeat step's resumption point of the script timeout's, open from the pass after the task.wait / task.delay
    /// resumptions to the end of the flush after the Heartbeat handlers (run_timers_in, heartbeat_handlers)
    #[doc(hidden)]
    pub heartbeat_point: Option<ResumptionPoint>,
    /// How many resumption points are open, one inside another ([`resumption_point`])
    #[doc(hidden)]
    pub open_points: Rc<std::cell::Cell<u32>>,
    standard_offset: f64,
    server_offset: f64,
    elapsed_time_offset: f64,

    #[doc(hidden)]
    pub deferred: VecDeque<QueuedJob>,
    /// The place's SignalBehavior ([`read_signal_mode`])
    #[doc(hidden)]
    pub signal_mode: SignalMode,
    /// Whether the event firing now runs its handlers at once ([`Self::fires_at_once`]): they go to `at_once`
    firing_at_once: bool,
    /// Handlers to run before the call that fired them returns to its script ([`run_at_once`])
    #[doc(hidden)]
    pub at_once: Vec<QueuedJob>,
    /// What is still to run of each batch taken from there, the innermost last: one's handler can fire an event whose own run inside it
    #[doc(hidden)]
    pub dispatching: Vec<std::vec::IntoIter<QueuedJob>>,
    /// With AncestryDeferred a move's handlers start here, after any that run immediately (such as Destroying).
    #[doc(hidden)]
    pub ancestry_from: Option<usize>,
    /// While running a move's handlers, append what they fire to the same queue.
    #[doc(hidden)]
    pub running_ancestry: bool,
    holding: bool,
    #[doc(hidden)]
    pub held: Vec<QueuedJob>,
    #[doc(hidden)]
    pub event_depth: u32,
    #[doc(hidden)]
    pub flushing: u32,
    /// Whether the round of deferred work running now defers nothing ([`GROWTH_CUT_FLOOR`])
    #[doc(hidden)]
    pub growth_cut: bool,
    #[doc(hidden)]
    pub timers: BinaryHeap<Timer>,
    #[doc(hidden)]
    pub legacy_timers: BinaryHeap<Timer>,
    /// The engine's own timers, stepped after the task.wait / task.delay resumptions ([`engine_timers`])
    #[doc(hidden)]
    pub engine_timers: BinaryHeap<EngineTimer>,
    /// Debris's items by their timers' sequence, the oldest first ([`Self::add_debris`])
    #[doc(hidden)]
    pub debris: std::collections::VecDeque<(u64, InstanceId)>,
    /// Threads in BindableFunction:Invoke that wait for the function's OnInvoke to be set ([`Self::invoke_waits`])
    invoke_waiting: rustc_hash::FxHashMap<InstanceId, Vec<LuaThread>>,
    /// Threads in WaitForChild indexed by key and `(parent, name)` ([`wait_for_child`])
    #[doc(hidden)]
    pub child_waiters: ChildWaiters,
    /// Waits for a child that ended (the child came, or the timeout passed), with the child or nil: they resume at the next wait /
    /// delay / spawn resumptions, first ([`run_timers_in`])
    #[doc(hidden)]
    pub child_answers: Vec<(LuaThread, Value)>,
    #[doc(hidden)]
    pub timer_sequence: u64,
    /// Threads waiting for a path, in the order they asked (services/pathfinding.rs)
    #[doc(hidden)]
    pub pathfinding: Vec<crate::services::pathfinding::Request>,
    /// What each Path was made with and holds (services/pathfinding.rs)
    #[doc(hidden)]
    pub paths: rustc_hash::FxHashMap<InstanceId, crate::services::pathfinding::Known>,
    /// Calls of unemulated methods a frame's start answers, in the order they were made (lua/stand_ins.rs)
    #[doc(hidden)]
    pub stand_ins: Vec<crate::lua::stand_ins::Waiting>,
    /// Cancelled threads task.cancel could not close (the running thread and the ones it resumed), held so their
    /// address is not reused by a new thread while it is listed (a closed thread is dead: [`resume`] skips it).
    cancelled: FxHashMap<usize, LuaThread>,
    /// Threads task.defer or task.delay queued that have not resumed since, by address, with their task-library state
    /// ('deferred', 'delayed'); the queued job or timer holds each one alive while it is listed
    #[doc(hidden)]
    pub task_states: FxHashMap<usize, &'static str>,
    /// Threads a task.delay came due on when they could not run (returned, died): 'delayed' for good, as on a client (nothing
    /// clears it: whether a task.cancel would is not measured), by thread in a table with weak keys (they go with their thread, and
    /// a new thread at a freed one's address is not one); made at the first
    stale_delays: Option<LuaTable>,
    /// 64-bit 2-bit bloom filter of thread addresses ever inserted into `stale_delays` (fast negative reject in `task_state`)
    stale_bloom: u64,
    /// Originating script `Instance` recorded when a script spawns/defers/delays a C-function thread (`task.spawn(error, ...)`)
    thread_scripts: FxHashMap<usize, InstanceId>,
    /// Threads whose end something waits for, by address, with where their outcome goes ([`ThreadEnd`]): [`resume`] hands it over
    /// when the thread returns or raises. A thread task.cancel closes leaves the list (what waited for it waits on, as on a client)
    thread_ends: FxHashMap<usize, (LuaThread, ThreadEnd)>,
    /// Yielded BindableFunction outcomes waiting for their two-hop caller resume (`JobTarget::InvokeHop` -> `InvokeResume`)
    #[doc(hidden)]
    pub invoke_answers: FxHashMap<u32, InvokeAnswer>,
    next_invoke_answer: u32,
    hooks: [Option<Rc<[PhaseHook]>>; Phase::COUNT],
    /// The hooks added with [`Scheduler::add_hook`], which cannot say when they have nothing to do: while there is one, no frame
    /// is skipped ([`skip_idle`])
    #[doc(hidden)]
    pub opaque_hooks: usize,
    /// What the hooks added with [`Scheduler::add_idle_hook`] say of a frame with nothing else to do
    #[doc(hidden)]
    pub idle_hooks: Rc<[IdleHook]>,
    /// Context.Advance's wait: the harness's thread (its address) and when the wait ends ([`skip_idle`])
    #[doc(hidden)]
    pub advance: Option<(usize, f64)>,

    /// The Luau main thread (Scheduler.MainThread): resumptions made from it are top-level
    main_thread: Option<usize>,

    // Build-time placement (recorded clock only, see place_build)
    #[doc(hidden)]
    pub track_build: bool,
    #[doc(hidden)]
    pub build_clock: bool,
    build_start_explicit: bool,
    build_work: u64,
    build_work_start: Option<u64>,
    build_work_end: Option<u64>,
    studio_build: f64,
    studio_instances: f64,

    // Recorded clock (R_INTERFACE_CLOCK)
    #[doc(hidden)]
    pub recorded: Option<Rc<Vec<RecordedEvent>>>,
    /// 0-based index of the next event to replay
    #[doc(hidden)]
    pub recorded_index: usize,
    #[doc(hidden)]
    pub recorded_clocks: bool,
    #[doc(hidden)]
    pub recorded_wait: f64,
    #[doc(hidden)]
    pub handlers_pending: bool,
    /// A recorded clock's seed that math.random must restart from (Luau's UseRecordedClock
    /// calls math.randomseed itself; the Rust side reseeds when it next reaches Luau)
    pub reseed_pending: bool,
    /// The seed the last unseeded Random.new() took (the next one follows from it; None: the next
    /// starts from `random_seed`)
    pub unseeded_random: Option<f64>,
    /// [`Self::unseeded_random`] of the Studio VM's sequence (lua/vms.rs: its own, which starts as the game VM's does)
    pub studio_unseeded_random: Option<f64>,
    /// Every Random made so far, in the order made, while it lives (Context.ReseedRandoms)
    pub randoms: crate::lua::types::RandomRegistry,

    // Display cadence
    #[doc(hidden)]
    pub display_interval_index: Option<u64>,
    #[doc(hidden)]
    pub display_beat_clock: Option<BeatClock>,
    /// What the clock's script work is scaled by ([`Scheduler::price_scale`])
    price_scale: f64,
}

impl Scheduler {
    /// Scheduler state plus Scheduler.Configure: the mode, R_INTERFACE_EPOCH and R_INTERFACE_CLOCK.
    pub fn new(options: &Options) -> Self {
        let muted = Rc::new(std::cell::Cell::new(0));
        let mut scheduler = Scheduler {
            now: 0.0,
            time_behind: None,
            fixed_ticks: None,
            game_time: None,
            frame: 0,
            log_queue: Vec::new(),
            log_early: Vec::new(),
            delivering_log: false,
            heartbeat_count: 0,
            frame_duration: 1.0 / 60.0,
            heartbeat_pattern: Some(vec![vec![3.5, 4.5, 4.2], vec![3.5, 3.9, 4.6]]),
            edit_mode: true,
            clock_base: CLOCK_ORIGIN,
            epoch_millis: current_hour_millis(),
            epoch_pinned: false,
            random_seed: default_random_seed(),
            max_deferred_per_flush: 200_000,
            captured: false,
            phase_clock_calls: 0,
            resume_depth: 0,
            resumptions: 0,
            profile_labels: (0, 0),
            resuming: Vec::new(),
            clock_drift: 0.0,
            last_clock: f64::NEG_INFINITY,
            clock_tape: ClockTape::Off,
            clock_tape_short: 0,
            work: Rc::new(std::cell::Cell::new(0.0)),
            muted: muted.clone(),
            work_drained: Rc::new(std::cell::Cell::new(0.0)),
            touched: Rc::new(std::cell::RefCell::new(crate::cost::Touched::new(muted))),
            kinds: None,
            vm_counters: None,
            cold_tracking: false,
            place: 0,
            placed: false,
            vm_charged: 0.0,
            cpu: f64::NEG_INFINITY,
            stretch: 0.0,
            carry: f64::NEG_INFINITY,
            game_ahead: 0.0,
            beside: None,
            run: None,
            frame_length: 0.0,
            over: 0.0,
            late: [0.0; 3],
            render_waits: false,
            rest: 0.0,
            beat: None,
            client_setup: None,
            charging: false,
            frozen_clock: crate::env_track::var(crate::env_track::Key::R_ENGINE_FROZEN_CLOCK).as_deref() == Some("1"),
            timeout: None,
            heartbeat_point: None,
            open_points: Rc::default(),
            standard_offset: standard_offset_seconds(),
            server_offset: 0.0,
            elapsed_time_offset: 0.0,
            deferred: VecDeque::new(),
            signal_mode: SignalMode::default(),
            firing_at_once: false,
            at_once: Vec::new(),
            dispatching: Vec::new(),
            ancestry_from: None,
            running_ancestry: false,
            holding: false,
            held: Vec::new(),
            event_depth: 0,
            flushing: 0,
            growth_cut: false,
            timers: BinaryHeap::new(),
            legacy_timers: BinaryHeap::new(),
            engine_timers: BinaryHeap::new(),
            debris: Default::default(),
            invoke_waiting: Default::default(),
            child_waiters: ChildWaiters::default(),
            child_answers: Vec::new(),
            pathfinding: Vec::new(),
            paths: rustc_hash::FxHashMap::default(),
            stand_ins: Vec::new(),
            timer_sequence: 0,
            cancelled: FxHashMap::default(),
            task_states: FxHashMap::default(),
            stale_delays: None,
            stale_bloom: 0,
            thread_scripts: FxHashMap::default(),
            thread_ends: FxHashMap::default(),
            invoke_answers: FxHashMap::default(),
            next_invoke_answer: 0,
            hooks: [const { None }; Phase::COUNT],
            opaque_hooks: 0,
            idle_hooks: Rc::new([]),
            advance: None,
            main_thread: None,
            track_build: false,
            build_clock: false,
            build_start_explicit: false,
            build_work: 0,
            build_work_start: None,
            build_work_end: None,
            studio_build: 0.0,
            studio_instances: 0.0,
            recorded: None,
            recorded_index: 0,
            recorded_clocks: false,
            recorded_wait: 0.0,
            handlers_pending: false,
            reseed_pending: false,
            unseeded_random: None,
            studio_unseeded_random: None,
            randoms: Default::default(),
            display_interval_index: None,
            display_beat_clock: None,
            // (a timing check's probe: os.clock within each frame runs on the probe's multiple of the modelled work, record/run.rs)
            price_scale: options.clock_probe.unwrap_or(1.0),
        };
        scheduler.edit_mode = options.edit_mode();
        scheduler.render_waits = !options.edit_mode() && !options.server();
        scheduler.clock_tape = match &options.clock_tape {
            crate::ClockTapeStart::Off => ClockTape::Off,
            crate::ClockTapeStart::Record => ClockTape::Record(Vec::new()),
            crate::ClockTapeStart::Replay { client, server } => ClockTape::Replay(if options.server() { server } else { client }.iter().copied().collect()),
        };
        // Scheduler.Configure: R_INTERFACE_EPOCH=<Unix seconds or ms> pins the wall clock's start
        if let Some(epoch) = crate::env_track::var(crate::env_track::Key::R_INTERFACE_EPOCH).and_then(|v| v.trim().parse::<f64>().ok()) {
            scheduler.epoch_millis = if epoch < 1e11 { epoch * 1000.0 } else { epoch };
            scheduler.epoch_pinned = true;
        }
        if scheduler.frozen_clock {
            scheduler.freeze_wall_clock();
        }
        if options.clock_probe.is_some() {
            scheduler.frozen_clock = false;
        }
        // R_INTERFACE_CLOCK=<file.json> replays a recorded Studio frame clock instead of the ideal one
        if let Some(path) = crate::env_track::var(crate::env_track::Key::R_INTERFACE_CLOCK)
            && !path.is_empty()
        {
            match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| super::lune_json::decode(&text)) {
                // (lua::start seeds math.random from random_seed afterwards, as Configure does)
                Ok(clock) => {
                    scheduler.use_recorded_clock(Some(&clock));
                    scheduler.reseed_pending = false;
                }
                Err(error) => eprintln!("r-interface: R_INTERFACE_CLOCK {path}: {error}"),
            }
        }
        scheduler
    }

    /// A frame phase's hook. It says nothing of when it is idle, so the run steps every frame from then on, Context.Advance's too
    /// ([`Self::add_idle_hook`]).
    pub fn add_hook(&mut self, phase: Phase, hook: PhaseHook) {
        self.opaque_hooks += 1;
        self.push_hook(phase, hook);
    }

    /// A frame phase's hook that says when it has nothing to do: Context.Advance skips a frame only while every such hook is idle
    /// ([`skip_idle`])
    pub fn add_idle_hook(&mut self, phase: Phase, hook: PhaseHook, idle: IdleHook) {
        self.idle_hooks = self.idle_hooks.iter().cloned().chain([idle]).collect();
        self.push_hook(phase, hook);
    }

    fn push_hook(&mut self, phase: Phase, hook: PhaseHook) {
        let slot = &mut self.hooks[phase as usize];
        let mut list = slot.as_deref().map(<[PhaseHook]>::to_vec).unwrap_or_default();
        list.push(hook);
        *slot = Some(Rc::from(list));
    }

    #[inline]
    #[doc(hidden)]
    pub fn hooks_of(&self, phase: Phase) -> Option<Rc<[PhaseHook]>> {
        self.hooks[phase as usize].clone()
    }

    /// Scheduler.MainThread: resumptions made from `thread` count as the top level (the build of
    /// a recorded clock's build-time placement). Set by the host after `lua::start`.
    pub fn set_main_thread(&mut self, thread: &LuaThread) {
        self.main_thread = Some(thread.identity() as usize);
    }

    // Clocks: within one phase the clock advances only by the script work charged in it (what the
    // engine calls a script makes cost Studio, crate::cost), and never falls behind the frame's
    // virtual time. A clock that stands still (a loop that only reads it, a clock that takes no
    // charges: an untimed build, a recorded replay) advances by `CLOCK_CALL_QUANTUM` for each
    // read past `CLOCK_CALL_ALLOWANCE` in a row, so a busy loop ends; a clock that moves between reads
    // needs none. A frozen clock counts the reads in a row of one outermost resumption, not of the phase
    // (frozen_clock). A recorded clock replays Studio's values and takes no charges.

    #[doc(hidden)]
    pub fn begin_phase(&mut self) {
        self.phase_clock_calls = 0;
        self.settle_drift();
        self.last_clock = f64::NEG_INFINITY;
    }

    /// Begin a heartbeat, including the last one of an idle skip. Changing phases within one never opens a new interval.
    #[doc(hidden)]
    pub fn advance_heartbeats(&mut self, count: u64) {
        debug_assert!(count > 0);
        self.heartbeat_count += count;
        if let Some(counters) = self.vm_counters {
            // Only the scheduler has access to the VM at this point, between script resumptions.
            let gate = unsafe { &mut (*counters.cast_mut()).hostops[crate::cost::ERROR_GATE_SLOT] };
            if *gate == 2 {
                *gate = 1;
            }
        }
    }

    /// Whether what a busy loop's reads add to a clock that stands still is time that passed. A frozen clock's and a recorded one's
    /// values are the frames' and Studio's: what their reads add is gone at the next phase
    fn keeps_drift(&self) -> bool {
        !self.frozen_clock && self.recorded.is_none()
    }

    /// The clock goes on from where a busy loop's reads took it (it never runs backwards): the loop's time is the frame's, as work is.
    /// (Dropped at the phase's end, a build that read the clock 3,000 times ran 28 ms ahead, the first frame fell back by them, and a
    /// wait begun meanwhile ended that much early against GetServerTimeNow.)
    fn settle_drift(&mut self) {
        let drift = std::mem::take(&mut self.clock_drift);
        if drift > 0.0 && self.keeps_drift() {
            let reached = self.last_clock + drift;
            if self.charging {
                self.cpu = self.cpu.max(reached);
            } else {
                self.carry = self.carry.max(reached);
            }
        }
    }

    /// Whether a running game's frames last as long as the work in them (a frame's length at least): a clock that takes charges
    #[doc(hidden)]
    pub fn runs_on_work(&self) -> bool {
        self.charging && !self.edit_mode && !self.frozen_clock && self.recorded.is_none() && !self.build_clock
    }

    /// A running game's frame begins, `length` of virtual time after the last: a frame lasts as long as its work, so after one that ran
    /// over its length this one starts that much later ([`Scheduler::over`]) and the clock is ahead of the virtual time by it from here
    /// on. A playing client, a server and Studio's edit mode alike start the next frame as soon as the long one's work ends (Studio
    /// 0.747 and 0.748: tools/parity/probes/long_frame.luau). The frames themselves stay where the host steps them.
    ///
    /// A client's render step that waited for its place ([`Self::await_render`]) can end past the frame's end with less work than the
    /// frame lasts: then only this frame's Heartbeat is late, and the frames keep their times. With more work than that the render step
    /// loses its place: this frame begins where it ended, and no later render step waits.
    #[doc(hidden)]
    pub fn open_frame(&mut self, length: f64) {
        self.frame_length = length;
        self.over = 0.0;
        let waited = std::mem::take(&mut self.rest);
        if !self.runs_on_work() {
            return;
        }
        let base = self.now + self.stretch;
        let past = std::mem::replace(&mut self.carry, f64::NEG_INFINITY) - base;
        if past > waited + 1e-9 {
            self.over = past - waited;
            self.stretch += past;
            self.render_waits &= waited <= 1e-9;
        } else if past > 1e-9 {
            self.rest = past;
        }
        self.cpu = self.now + self.stretch + self.rest;
    }

    /// How long after the start of a frame of `length` its render step begins at the earliest
    #[doc(hidden)]
    pub fn render_wait(&self, length: f64) -> f64 {
        if self.render_waits && self.runs_on_work() { RENDER_PHASE * length } else { 0.0 }
    }

    /// A playing client's render step begins, not before its place in the frame ([`RENDER_PHASE`]) however little work came before it.
    /// The wait is on the clock alone: it lengthens no step's dt and no frame. (The step's [`Self::step_delta`] took in the work so far;
    /// this takes no reading of its own.)
    #[doc(hidden)]
    pub fn await_render(&mut self) {
        let wait = self.render_wait(self.frame_length);
        let due = self.now + self.stretch + wait;
        if wait > 0.0 && due > self.cpu {
            self.rest += due - self.cpu;
            self.cpu = due;
        }
    }

    /// The dt a step of the frame gets (`step`: the place of its last start in `late`), where it is not `delta`, the frame's length:
    /// the real time since the step before it began, as a client's and a server's Heartbeat, render step and simulation step each
    /// measure it. A frame after one that ran over its length is longer by that; a step that starts late, behind work that had already
    /// run past the frame's length, is longer by its lateness, and the next one shorter by it (Studio 0.747: 140 ms of work in a
    /// PreSimulation handler gives that frame's Heartbeat 0.156 s and the next one's 0 to 0.001 s; in a Heartbeat handler, the next
    /// Heartbeat 0.140 s).
    #[doc(hidden)]
    pub fn step_delta(&mut self, step: usize, delta: f64) -> Option<f64> {
        if !self.runs_on_work() {
            return None;
        }
        let late = self.work_clock() + self.clock_drift - (self.now + self.stretch) - self.rest;
        let late = if late > self.frame_length { late } else { 0.0 };
        let before = std::mem::replace(&mut self.late[step], late);
        if self.over == 0.0 && late == 0.0 && before == 0.0 {
            return None;
        }
        Some((delta + self.over + late - before).max(SHORTEST_STEP))
    }

    /// The simulation step's dt before RunService rounds its signals to whole ticks (services/in_motion.rs). time() moves by
    /// it: the real time since the last one, but never more than 1/15 s. A client's and a server's game time so falls behind os.clock in
    /// a frame longer than that (measured as in [`Self::step_delta`]: after 0.14 s, 0.45 s and 1.3 s of work alike time() and
    /// DistributedGameTime moved 1/15 s, an AnimationTrack's TimePosition too).
    #[doc(hidden)]
    pub fn game_delta(&mut self, delta: f64) -> f64 {
        match self.step_delta(0, self.frame_length) {
            Some(real) => {
                let step = real.min(LONGEST_GAME_STEP.max(self.frame_length));
                self.game_ahead += step - self.frame_length;
                f32r(step)
            }
            None => delta,
        }
    }

    /// The first frame begins in a tree of `instances`: a frame's first uses cost what they do in a place of that size from here on
    /// (cost.rs FirstUses; of its server's size for a client whose own tree is smaller, as where the map streams in). What was charged
    /// before stays as it was charged. `client`: a playing client's side. Gives the place (cost.rs place_of) and what the engine's own
    /// cells moved for that, for a running profile (profiler::repriced); None when nothing changed.
    #[doc(hidden)]
    pub fn know_place(&mut self, instances: usize, client: bool) -> Option<(u64, f64)> {
        if std::mem::replace(&mut self.placed, true) {
            return None;
        }
        self.place = self.place.max(instances);
        let place = crate::cost::place_of(self.place, client);
        if place == 0 {
            return None;
        }
        self.touched.borrow_mut().set_place(place);
        let counters = self.vm_counters?;
        let before = crate::cost::luau(unsafe { &*counters });
        unsafe { crate::cost::set_place(counters, place) };
        let after = crate::cost::luau(unsafe { &*counters });
        // (a clock that had taken everything in still has: Scheduler::steady)
        self.vm_charged = if self.vm_charged == before { after } else { self.vm_charged + (after - before) };
        self.work_drained.set(self.work_drained.get() - (after - before));
        Some((place, before - after))
    }

    /// All script work charged so far, in seconds of Studio's time (cost.rs): the engine calls' and the VM's
    /// own, whether or not a clock read took it; the same for the same run, whatever the host's speed.
    pub fn work_total(&self) -> f64 {
        let vm = self.vm_counters.map(|counters| crate::cost::luau(unsafe { &*counters })).unwrap_or(0.0);
        self.work_drained.get() + self.work.get() + vm
    }

    /// Charges `seconds` of script work to the clock (cost.rs).
    #[inline]
    pub fn charge(&self, seconds: f64) {
        if self.muted.get() == 0 {
            crate::cost::tally_charge(seconds);
            crate::boundary::charged(seconds);
            self.work.set(self.work.get() + seconds);
            self.watch_charge(seconds);
        }
    }

    /// A large charge arms the script timeout of the running resumption at once (watchdog.rs `ScriptTimeout::charged`)
    #[inline]
    fn watch_charge(&self, seconds: f64) {
        if let Some(timeout) = &self.timeout {
            timeout.charged(seconds);
        }
    }

    /// Charges `seconds` the engine takes for delivering an event to a handler (the boundary profiler keeps these apart from the
    /// script's own crossings), of the dispatch kind and the price's provenance (`kinds`: cost.rs kind bits).
    #[inline]
    pub fn charge_dispatch(&self, seconds: f64, kinds: u8) {
        self.charge_queue(seconds, crate::cost::kind::DISPATCH | kinds);
    }

    /// The boundary report includes both queuing and resuming in dispatch. In a work profile only
    /// resumes carry the DISPATCH bit, so the queue keeps the firer's price provenance.
    #[inline]
    pub(crate) fn charge_queue(&self, seconds: f64, kinds: u8) {
        if self.muted.get() == 0 {
            crate::cost::tally_charge(seconds);
            crate::boundary::dispatched(seconds);
            self.work.set(self.work.get() + seconds);
            self.watch_charge(seconds);
            if let Some(totals) = &self.kinds {
                totals.add(kinds, seconds);
            }
        }
    }

    /// Charges `seconds` of the kinds `kinds` names (cost.rs kind bits: a Studio-era or a borrowed price)
    #[inline]
    pub fn charge_kind(&self, seconds: f64, kinds: u8) {
        if self.muted.get() == 0 {
            crate::cost::tally_charge(seconds);
            crate::boundary::charged(seconds);
            self.work.set(self.work.get() + seconds);
            self.watch_charge(seconds);
            if let Some(totals) = &self.kinds {
                totals.add(kinds, seconds);
            }
        }
    }

    /// What the clock multiplies script work by (a timing check's factor, else 1): a profile reports in these units. No device scales
    /// it: every price is a desktop client's, r-engine has no measurement of a phone's, so a phone run is priced as a desktop.
    pub fn price_scale(&self) -> f64 {
        self.price_scale
    }

    /// Whether the engine's own Luau is pricing a whole call (charges are dropped)
    pub fn is_muted(&self) -> bool {
        self.muted.get() != 0
    }

    /// Charges `seconds` whether or not the engine's Luau is pricing itself (its own total).
    pub fn charge_priced(&self, seconds: f64) {
        crate::boundary::charged(seconds);
        crate::boundary::add_cost(seconds);
        self.work.set(self.work.get() + seconds);
        self.watch_charge(seconds);
    }

    /// [`Self::charge_priced`] for what a change cost beyond the price of the write or call that made it, which may be recorded only after
    /// the change: a profile adds it to that one (boundary.rs add_change_cost), or to the whole call the engine's Luau prices itself. The
    /// tally counts it either way: that price doesn't hold it.
    pub fn charge_change(&self, seconds: f64) {
        crate::cost::tally_charge(seconds);
        if self.is_muted() {
            return self.charge_priced(seconds);
        }
        crate::boundary::charged(seconds);
        crate::boundary::add_change_cost(seconds, self.resume_depth > 0);
        self.work.set(self.work.get() + seconds);
        self.watch_charge(seconds);
    }

    /// The work charged since the last take: the engine calls' and the VM's own since then, in the clock's seconds (a timing
    /// check's factor on it: [`Scheduler::price_scale`]; the totals, work_total, stay without it).
    fn take_work(&mut self) -> f64 {
        let mut work = self.work.replace(0.0);
        self.work_drained.set(self.work_drained.get() + work);
        if let Some(counters) = self.vm_counters {
            let total = crate::cost::luau(unsafe { &*counters });
            work += total - self.vm_charged;
            self.vm_charged = total;
        }
        let work = self.taped(work * self.price_scale);
        if !self.charging && let Some(setup) = &mut self.client_setup {
            *setup += work;
        }
        work
    }

    /// A playing client's harness is already running live script work before its first Heartbeat.
    /// Leave mounting out of os.clock, and keep setup off timer deadlines and the first frame's overrun.
    #[doc(hidden)]
    pub fn start_client_work(&mut self) {
        if self.charging || self.client_setup.is_some() || self.edit_mode || self.frozen_clock || self.build_clock || self.recorded.is_some() {
            return;
        }
        self.take_work();
        self.client_setup = Some(0.0);
    }

    /// A frame begins: its first read starts from its own time, unless the work before it ran past
    /// that; then the clock is stretched by as much from there on (Studio's frame would have lasted
    /// that long; the frames themselves stay at their fixed or replayed times), so it never runs
    /// backwards. A running game's frame takes it in at its start ([`Self::open_frame`]), an edit-mode one at its first read.
    /// The first frame drains any remaining client setup into os.clock without carrying it into the frame.
    #[doc(hidden)]
    pub fn begin_frame_work(&mut self) {
        self.settle_drift();
        let end = self.cpu.max(self.now + self.stretch) + self.take_work();
        if self.charging {
            self.carry = self.carry.max(end);
        }
        self.charging = true;
        self.cpu = f64::NEG_INFINITY;
    }

    /// Where this side's clock puts the start of its next frame, `duration` long ([`frame_lead`]; its frame work has begun:
    /// [`Self::begin_frame_work`])
    fn lead(&self, duration: Option<f64>) -> FrameLead {
        let reached = self.carry - (self.now + duration.unwrap_or(self.frame_duration));
        FrameLead { clock: self.stretch.max(reached), work: self.stretch.max(reached - self.rest) }
    }

    /// The next frame begins no earlier than the pair's `lead` ([`take_lead`]), where work on either side put it past this side's
    /// clock: a render step's wait alone holds up no frame
    fn follow(&mut self, duration: Option<f64>, lead: FrameLead) {
        if lead.work > self.stretch + 1e-9 {
            let target = self.now + duration.unwrap_or(self.frame_duration);
            self.carry = self.carry.max(target + lead.clock);
            self.rest = (self.carry - target - lead.work).max(0.0);
        }
    }

    /// Virtual seconds since the engine started plus the script work charged (and the busy-loop
    /// drift of the current phase); during a recorded clock's build placement, the build's progress.
    pub fn elapsed(&mut self) -> f64 {
        let now = self.work_clock();
        // Only a clock that stands still drifts (a loop that reads it and nothing else, or a clock that
        // takes no charges): a read that finds it moved is a read of real work, however many a phase
        // holds. Every read past 256 billed 10 us, which made a spawn replay's os.clock brackets cost
        // 7x their Studio time.
        if now > self.last_clock {
            self.last_clock = now;
            self.phase_clock_calls = 0;
        } else {
            self.phase_clock_calls += 1;
            if self.phase_clock_calls > CLOCK_CALL_ALLOWANCE {
                self.clock_drift += CLOCK_CALL_QUANTUM;
            }
        }
        now + self.clock_drift
    }

    /// Whether the work clock stands where a frame with no work leaves it ([`skip_idle`]): every charge taken in, no busy-loop drift,
    /// no step that started late or Heartbeat dt left for the next frame, and nothing read past the frame's time and its render step's
    /// wait
    #[doc(hidden)]
    pub fn steady(&self) -> bool {
        let vm = self.vm_counters.is_none_or(|counters| crate::cost::luau(unsafe { &*counters }) == self.vm_charged);
        let base = self.now + self.stretch;
        self.charging && self.work.get() == 0.0 && vm && self.clock_drift == 0.0 && self.late == [0.0; 3] && self.beat.is_none() && self.cpu - base <= self.rest && self.carry <= base
    }

    /// [`Self::elapsed`] without the drift of a clock read: the virtual time plus the script work charged.
    fn work_clock(&mut self) -> f64 {
        let work = self.take_work();
        if self.build_clock {
            self.build_now()
        } else if self.recorded.is_some() || self.frozen_clock {
            self.now
        } else if !self.charging {
            // (no frame stretched it yet; a loopback client's starts where its server's is: start_beside)
            self.now + self.stretch
        } else {
            let base = self.now + self.stretch;
            if self.carry > base + self.rest {
                self.stretch += self.carry - base - self.rest;
            }
            self.carry = f64::NEG_INFINITY;
            self.cpu = (self.cpu + work).max(self.now + self.stretch + self.rest);
            self.cpu
        }
    }

    /// When a call made now is made, on the timers' time: in a running game the clock os.clock reads, so a wait lasts what the clock
    /// says, whatever a frame's work; edit mode's timers run on the frames' time (its clock's lead over it left out). A clock that takes
    /// no charges (recorded, frozen, an untimed or placed build) gives the frame's time.
    #[doc(hidden)]
    pub fn call_time(&mut self) -> f64 {
        if self.build_clock {
            return self.now;
        }
        let clock = self.work_clock();
        let time = self.now + (clock - (self.now + self.stretch)).max(0.0) + if self.keeps_drift() { self.clock_drift } else { 0.0 };
        if self.edit_mode { time } else { time + self.stretch }
    }

    /// The frame's time on the timers' time ([`Self::call_time`])
    #[doc(hidden)]
    pub fn frame_time(&self) -> f64 {
        if self.edit_mode { self.now } else { self.now + self.stretch }
    }

    /// A frozen clock also stops the wall clock at the hour the run began (tick(), os.time(), DateTime.now(), GetServerTimeNow): two
    /// runs an hour apart read the same time unless R_INTERFACE_EPOCH pinned one (differential runs start whenever they are started).
    pub fn freeze_wall_clock(&mut self) {
        self.frozen_clock = true;
        if !self.epoch_pinned {
            self.epoch_millis = FROZEN_EPOCH_MILLIS;
            self.epoch_pinned = true;
        }
    }

    /// time() in a running game: the time of the frame's simulation step, which moves at PreAnimation. Until then (the frame's
    /// start: what the other side sent, the legacy wait / delay / spawn resumptions and the deferred work they leave) it reads the
    /// last frame's, as a playing client and a server do (Studio 0.747, tools/parity/probes/resumption_time.luau and
    /// probes/loopback/remote_time.luau), equal to Workspace.DistributedGameTime there; the frame's clock is `now` all along. A frame
    /// that ran over its length moves it on by no more than 1/15 s ([`Self::game_delta`])
    pub fn time(&self) -> f64 {
        self.time_behind.unwrap_or(self.beside.map_or(self.now, |beside| beside.now) + self.game_ahead)
    }

    /// Set the shared game-time origin before a running physics replay mounts its place.
    #[doc(hidden)]
    pub fn set_initial_game_time(&mut self, seconds: f64) {
        self.game_ahead = seconds;
        self.game_time = Some(seconds);
    }

    /// Where a loopback server's clocks stand after its frames alone, for the clients that join it then ([`Self::start_beside`])
    #[doc(hidden)]
    pub fn clock_start(&self) -> ClockStart {
        ClockStart { now: self.now, game_ahead: self.game_ahead, stretch: self.stretch, place: self.place }
    }

    /// A loopback client that has not stepped starts beside a server that ran frames alone: what its scripts read as time(),
    /// DistributedGameTime, GetServerTimeNow, os.time and tick goes on from the server's, as in a Studio play test (its client's
    /// time() is not below the server's: parity-loopback/server_time). Its frames stay where the host steps them: `now` and
    /// [`Self::time_on_frames`], a run's and a recording's timeline, still start at 0.
    #[doc(hidden)]
    pub fn start_beside(&mut self, server: ClockStart) {
        self.game_ahead = server.game_ahead;
        self.beside = Some(Beside { origin: server.now, now: server.now, next: server.now });
        self.epoch_millis += (server.now - self.now) * 1000.0;
        self.stretch = self.stretch.max(server.stretch);
        self.place = server.place;
    }

    /// A loopback server runs frames alone from here: the run's time stands until [`Self::run_begins`]
    #[doc(hidden)]
    pub fn run_alone(&mut self) {
        self.run = Some(RunClock { now: self.now, next: self.now, alone: true, origin: 0.0 });
    }

    /// The server's clients join: the run's time goes on with its frames
    #[doc(hidden)]
    pub fn run_begins(&mut self) {
        let now = self.now;
        if let Some(run) = &mut self.run {
            (run.alone, run.origin) = (false, now - run.now);
        }
    }

    /// The moment of the run, for what it reports: the frames' time, but on a loopback server that ran frames alone the time since the
    /// join, the one its client's frames are at
    pub fn run_now(&self) -> f64 {
        self.run.map_or(self.now, |run| run.now)
    }

    /// The next frame lasts `delta`: a loopback client's time beside its server's, and a server's run time, move by it when the frame
    /// starts
    #[doc(hidden)]
    pub fn step_beside(&mut self, delta: f64) {
        if let Some(beside) = &mut self.beside {
            beside.next = beside.now + delta;
        }
        if let Some(run) = self.run.as_mut().filter(|run| !run.alone) {
            run.next = run.now + delta;
        }
    }

    /// time() on the virtual clock's timeline (a recording's frames): the frame's virtual time where time() reads the frame's, the
    /// last frame's where it still reads that one (a running game's frame start, before its simulation step). What frames that ran
    /// over their length put time() ahead by ([`Self::game_ahead`]) is left out.
    pub fn time_on_frames(&self) -> f64 {
        if let Some(run) = self.run.filter(|run| run.alone) {
            return run.now;
        }
        self.time() - self.game_ahead()
    }

    /// How far time() has run ahead of the virtual clock: what a running game's frames that ran over their length added to it, and
    /// where a loopback pair's server was at the join.
    pub fn game_ahead(&self) -> f64 {
        self.game_ahead + self.beside.map_or(0.0, |beside| beside.origin) + self.run.map_or(0.0, |run| run.origin)
    }

    /// The engine clock at the frame's time, before the work charged in the frame, without taking a reading (a reading moves the clock's
    /// work into it and counts against the busy-loop allowance)
    pub fn frame_clock(&self) -> f64 {
        self.clock_base + self.now + self.stretch
    }

    /// The engine clock used by audio and legacy timers.
    pub fn clock(&mut self) -> f64 {
        self.clock_base + self.elapsed()
    }

    /// Each Luau os.clock call itself costs work. During setup it advances independently of
    /// the stationary frame clock, so its reads must not trigger that clock's busy-loop drift.
    pub fn os_clock(&mut self) -> f64 {
        let clock = if !self.charging && self.client_setup.is_some() {
            self.clock_base + self.work_clock() + self.clock_drift
        } else {
            self.clock()
        };
        clock + self.client_setup.unwrap_or_default()
    }

    /// elapsedTime()
    pub fn elapsed_time(&mut self) -> f64 {
        self.clock_base + self.elapsed_time_offset + self.elapsed()
    }

    /// The work the clock takes in at a reading as the [`ClockTape`] has it: kept (`Record`), or the run's in its place
    /// (`Replay`; a reading past the tape's end keeps its own and counts in `clock_tape_short`). The counters are drained
    /// either way, so the next reading takes in only what came after this one.
    fn taped(&mut self, value: f64) -> f64 {
        match &mut self.clock_tape {
            ClockTape::Off => value,
            ClockTape::Record(values) => {
                values.push(value);
                value
            }
            ClockTape::Replay(values) => values.pop_front().unwrap_or_else(|| {
                self.clock_tape_short += 1;
                value
            }),
        }
    }

    /// Whether the wall clock this scheduler took reads the same now: its hour and the zone's offset,
    /// unless pinned (a recording run ahead of its job: record/prepare.rs).
    pub fn wall_clock_current(&self) -> bool {
        self.epoch_pinned || (self.epoch_millis == current_hour_millis() && self.standard_offset == standard_offset_seconds())
    }

    /// DateTime.now() / os.time() (whole milliseconds)
    pub fn unix_millis(&mut self) -> f64 {
        (self.epoch_millis + self.elapsed() * 1000.0).floor()
    }

    /// workspace:GetServerTimeNow()
    pub fn unix_time(&mut self) -> f64 {
        (self.epoch_millis + self.elapsed() * 1000.0) / 1000.0 + self.server_offset
    }

    /// tick()
    pub fn tick(&mut self) -> f64 {
        (self.epoch_millis + self.elapsed() * 1000.0) / 1000.0 + self.standard_offset
    }

    /// Scheduler.BeginMount (the host reseeds math.random from `random_seed` right after): the
    /// wall clock is taken again when the story mounts, and a placed build starts here.
    pub fn begin_mount(&mut self) {
        if !self.epoch_pinned {
            self.epoch_millis = current_hour_millis();
        }
        if self.track_build {
            self.build_start_explicit = true;
            self.build_work_start = Some(self.build_work);
        }
    }

    // Build-time placement (recorded clock only). Progress through the story build is counted in
    // instance creations (NoteBuildWork, from every instance creation): Studio and the offline run
    // create the same instances in the same order, so the count is a deterministic stand-in for
    // the build's elapsed time. The build is the last resumption the main thread makes outside a
    // deferred flush before the first Heartbeat, unless BeginMount marks its start. In Studio the
    // calls a story makes while it is built happen over the build (fixtures/anim-mount.luau),
    // while the offline build takes no virtual time: timers created during it are placed, once it
    // is over, at the same fraction of Studio's build as the instances created before them are of
    // the build's instances; clock reads during the build use the instances Studio's build made
    // as the total.

    /// Scheduler.NoteBuildWork: an instance was created (engine::instance::create).
    #[inline]
    pub fn note_build_work(&mut self) {
        if self.track_build {
            self.build_work += 1;
        }
    }

    /// NoteBuildWork for `count` instances at once (a model imported lazily counts all of its
    /// instances when it is imported, as making them then would).
    pub fn note_build_work_many(&mut self, count: u32) {
        if self.track_build {
            self.build_work += count as u64;
        }
    }

    fn build_now(&self) -> f64 {
        if let (true, Some(start)) = (self.studio_instances > 0.0, self.build_work_start) {
            let fraction = ((self.build_work as f64 - start as f64) / self.studio_instances).clamp(0.0, 1.0);
            return -(1.0 - fraction) * self.studio_build;
        }
        -self.studio_build / 2.0
    }

    #[doc(hidden)]
    pub fn place_build(&mut self) {
        self.track_build = false;
        self.build_clock = false;
        self.now = 0.0;
        let (Some(start), Some(finish)) = (self.build_work_start, self.build_work_end) else { return };
        if self.studio_build <= 0.0 {
            return;
        }
        let studio_build = self.studio_build;
        let placed = |created: u64| {
            let fraction = if finish > start { ((created as f64 - start as f64) / (finish as f64 - start as f64)).clamp(0.0, 1.0) } else { 0.5 };
            -(1.0 - fraction) * studio_build
        };
        for heap in [&mut self.timers, &mut self.legacy_timers] {
            let mut entries = std::mem::take(heap).into_vec();
            for entry in &mut entries {
                if let Some(created) = entry.created_work.take() {
                    let call = placed(created);
                    entry.due = call + (entry.due - entry.started);
                    entry.started = call;
                }
            }
            *heap = BinaryHeap::from(entries);
        }
        let mut entries = std::mem::take(&mut self.engine_timers).into_vec();
        for entry in &mut entries {
            if let Some(created) = entry.created_work.take() {
                let call = placed(created);
                entry.due = call + (entry.due - entry.started);
                entry.started = call;
            }
        }
        self.engine_timers = BinaryHeap::from(entries);
    }

    // Deferred queue

    /// Below Roblox's cut of a chain of deferred work: events fired from deferred handlers and task.defer calls from
    /// deferred threads share one depth, and nothing deeper than [`MAX_REENTRANCY`] runs.
    pub fn can_defer_event(&self) -> bool {
        self.event_depth < MAX_REENTRANCY
    }

    /// Whether the round of deferred work running now defers nothing: the cut of growing work ([`GROWTH_CUT_FLOOR`])
    pub fn growth_cut(&self) -> bool {
        self.growth_cut
    }

    pub fn defer(&mut self, target: JobTarget, args: Vec<Value>) {
        self.defer_signal(target, args, 0.0, NO_SIGNAL);
    }

    /// Run between the two character events when their handlers run at once.
    #[doc(hidden)]
    pub fn queue_player_gui_reset(&mut self, player: InstanceId) -> bool {
        if self.signal_mode == SignalMode::Deferred {
            return false;
        }
        self.fires_at_once();
        self.defer(JobTarget::ResetPlayerGui(player), Vec::new());
        self.fired();
        true
    }

    /// Holds what is deferred from now (`on`) for a later point, or stops: a server's style pass's signals wait for its Heartbeat
    /// handlers (styles/resolve.rs, heartbeat_timers takes them in)
    #[doc(hidden)]
    pub fn hold(&mut self, on: bool) {
        self.holding = on;
    }

    /// task.defer: one level deeper than the thread that calls it (a chain of them is cut at [`MAX_REENTRANCY`]).
    pub fn defer_task(&mut self, target: JobTarget, args: Vec<Value>) {
        self.event_depth += 1;
        self.defer_signal(target, args, 0.0, NO_SIGNAL);
        self.event_depth -= 1;
    }

    fn defer_signal(&mut self, target: JobTarget, args: Vec<Value>, resume_cost: f64, signal: SignalId) {
        self.defer_signal_from(target, args, resume_cost, signal, None);
    }

    fn defer_signal_from(
        &mut self,
        target: JobTarget,
        args: Vec<Value>,
        resume_cost: f64,
        signal: SignalId,
        sender_vm: Option<super::lua::vms::Vm>,
    ) {
        let queued = QueuedJob {
            job: Job { target, args, event_depth: self.event_depth, signal, resume_cost },
            sender_vm,
        };
        if self.firing_at_once {
            self.at_once.push(queued);
        } else if self.holding {
            self.held.push(queued);
        } else {
            self.deferred.push_back(queued);
        }
    }

    /// Where the next deferred job goes in the queue, for [`Self::defer_among`]
    #[doc(hidden)]
    pub fn deferred_mark(&self) -> usize {
        self.deferred.len()
    }

    /// Defers `target` among the jobs queued since `mark` that `belongs` picks: before the first of them that is `after` it, else
    /// after the last; at the queue's end when there is none (a collection's OnChanged among a write's Changed handlers)
    #[doc(hidden)]
    pub fn defer_among(&mut self, target: JobTarget, args: Vec<Value>, mark: usize, belongs: impl Fn(&Job) -> bool, after: impl Fn(&Job) -> bool) {
        let mut at = None;
        for (index, queued) in self.deferred.iter().enumerate().skip(mark).filter(|(_, queued)| belongs(&queued.job)) {
            if after(&queued.job) {
                at = Some(index);
                break;
            }
            at = Some(index + 1);
        }
        match at {
            Some(at) => {
                let job = Job { target, args, event_depth: self.event_depth, signal: NO_SIGNAL, resume_cost: 0.0 };
                self.deferred.insert(at, QueuedJob { job, sender_vm: None });
            }
            None => self.defer(target, args),
        }
    }

    /// An Actor's message to a serial binding of the topic `signal`: a job at the sender's depth that queues the handler when it runs
    /// (lua/actors.rs)
    pub fn post(&mut self, connection: ConnectionId, signal: SignalId, args: Vec<Value>) {
        self.defer_signal(JobTarget::Post(connection), args, 0.0, signal);
    }

    /// A handler (or waiting thread) of `signal`, one level deeper than what fired it; one past the cut is refused
    /// when its turn comes (run_job), as Roblox reports it for the handler it would call
    pub fn defer_handler(&mut self, target: JobTarget, args: Vec<Value>, resume_cost: f64, signal: SignalId) {
        self.defer_handler_from(target, args, resume_cost, signal, None);
    }

    /// [`Self::defer_handler`] carrying the sending VM when an argument holds a function in a split DataModel (lua/vms.rs)
    pub(crate) fn defer_handler_from(
        &mut self,
        target: JobTarget,
        args: Vec<Value>,
        resume_cost: f64,
        signal: SignalId,
        sender_vm: Option<super::lua::vms::Vm>,
    ) {
        // (a round past the cut of growing work queues no handler: GROWTH_CUT_FLOOR)
        if self.growth_cut {
            return;
        }
        self.event_depth += 1;
        self.defer_signal_from(target, args, resume_cost, signal, sender_vm);
        self.event_depth -= 1;
    }

    pub fn has_deferred(&self) -> bool {
        !self.deferred.is_empty() || self.has_at_once()
    }

    /// The signals whose handlers or waiting threads are queued, or left in a batch that is being run, each as often as it has one there
    #[doc(hidden)]
    pub fn queued_signals(&self) -> impl Iterator<Item = SignalId> + '_ {
        let batches = self.dispatching.iter().flat_map(std::vec::IntoIter::as_slice);
        batches.chain(&self.at_once).chain(&self.held).chain(&self.deferred).map(|queued| queued.job.signal).filter(|&signal| signal != NO_SIGNAL)
    }

    /// In play a tween publishes each property as it advances. A server also does so in
    /// AncestryDeferred. A client's frame order in that mode remains unmeasured.
    #[doc(hidden)]
    pub fn immediate_tweens(&self, server: bool) -> bool {
        !self.edit_mode && (self.signal_mode == SignalMode::Immediate || server && self.signal_mode == SignalMode::AncestryDeferred)
    }

    /// Queue the event's handlers for the return from the call when the place's SignalBehavior says so, until [`Self::fired`].
    pub(crate) fn fires_at_once(&mut self) {
        self.firing_at_once = self.signal_mode != SignalMode::Deferred;
    }

    pub(crate) fn fired(&mut self) {
        self.firing_at_once = false;
    }

    /// Whether a handler waits to run before the running call returns ([`run_at_once`])
    #[inline]
    #[doc(hidden)]
    pub fn has_at_once(&self) -> bool {
        !self.at_once.is_empty() && !self.running_ancestry
    }

    /// Queued jobs (diagnostics: census.rs)
    pub fn deferred_len(&self) -> usize {
        self.deferred.len() + self.held.len()
    }

    /// The threads the scheduler will resume, with what holds each ("timer" for task.wait, "delay", "legacy"
    /// for wait / spawn / delay, "deferred", "path" for a pathfinding call, "answer" for an
    /// unemulated method's, "child" for WaitForChild) and when it is due (diagnostics: census.rs).
    pub fn visit_waiting(&self, visit: &mut dyn FnMut(&LuaThread, &'static str, f64)) {
        for (heap, legacy) in [(&self.timers, false), (&self.legacy_timers, true)] {
            for timer in heap.iter().filter(|timer| !self.is_cancelled(&timer.thread)) {
                let kind = match (legacy, timer.kind) {
                    (true, _) => "legacy",
                    (false, TimerKind::Delay) => "delay",
                    (false, _) => "timer",
                };
                visit(&timer.thread, kind, timer.due);
            }
        }
        for queued in self.deferred.iter().chain(&self.held) {
            if let JobTarget::Thread(thread) | JobTarget::Hop(thread) = &queued.job.target {
                visit(thread, "deferred", self.now);
            }
        }
        for answer in self.invoke_answers.values().filter(|answer| !self.is_cancelled(&answer.caller)) {
            visit(&answer.caller, "deferred", self.now);
        }
        for request in self.pathfinding.iter().filter(|request| !self.is_cancelled(&request.thread)) {
            visit(&request.thread, "path", request.due.unwrap_or(self.now));
        }
        for waiting in self.stand_ins.iter().filter(|waiting| !self.is_cancelled(&waiting.thread)) {
            visit(&waiting.thread, "answer", self.now);
        }
        let waiters = self.child_waiters.by_key.values().map(|waiter| &waiter.thread);
        for thread in waiters.chain(self.child_answers.iter().map(|(thread, _)| thread)).filter(|thread| !self.is_cancelled(thread)) {
            visit(thread, "child", self.now);
        }
    }

    /// Queues the release of the loads whose cleanup ran before everything deferred so far, which may be theirs
    /// (lua/loading.rs release_loads)
    pub fn defer_release(&mut self) {
        let job = Job { target: JobTarget::ReleaseLoads, args: Vec::new(), event_depth: 0, signal: NO_SIGNAL, resume_cost: 0.0 };
        self.deferred.push_front(QueuedJob { job, sender_vm: None });
    }

    /// Takes the threads at these addresses out of the timers and the deferred queue: nothing resumes them any more, and nothing of
    /// the scheduler's holds them (lua/loading.rs release_loads).
    pub fn forget(&mut self, gone: &rustc_hash::FxHashSet<usize>) {
        let stays = |thread: &LuaThread| !gone.contains(&(thread.identity() as usize));
        self.timers.retain(|timer| stays(&timer.thread));
        self.legacy_timers.retain(|timer| stays(&timer.thread));
        let queued = |queued: &QueuedJob| match &queued.job.target {
            JobTarget::Thread(thread) | JobTarget::Hop(thread) => stays(thread),
            _ => true,
        };
        self.deferred.retain(queued);
        self.held.retain(queued);
        for address in gone {
            self.task_states.remove(address);
            self.thread_scripts.remove(address);
            self.thread_ends.remove(address);
        }
    }

    // Timers

    /// Schedules a timer `delay` after `started` and returns when it is due
    fn schedule(&mut self, legacy: bool, kind: TimerKind, delay: f64, thread: LuaThread, args: Vec<Value>, started: f64) -> f64 {
        self.timer_sequence += 1;
        // NaN and negative delays resume at the next Heartbeat
        let wait = if delay.is_nan() { 0.0 } else { delay.max(0.0) };
        let due = started + wait;
        let timer = Timer {
            due,
            sequence: self.timer_sequence,
            thread,
            args,
            started,
            kind,
            created_work: (self.track_build && self.heartbeat_count == 0).then_some(self.build_work),
        };
        if legacy {
            self.legacy_timers.push(timer);
        } else {
            self.timers.push(timer);
        }
        due
    }

    /// One of the engine's own timers, `delay` from the moment of the call (none, NaN or less: the next step).
    ///
    /// Debris lifetimes and WaitForChild's timeouts count from the call, as the waits do (Studio 0.747 and 0.748: the 56 of 560 begun
    /// after 60 to 160 ms of work in their frame count from the call), and come due at the engine's timer step ([`engine_timers`]) on
    /// what elapsedTime() reads: the host's coarse tick (about 1 ms on the PC measured, so up to 4 ms behind os.clock; 15.6 ms
    /// where no process asked for a finer one), which ends a few of them a frame before or after a task.delay of the same length
    /// (Roblox 0.747, a client and a server, 1,200 lifetimes: the frames elapsedTime() gives match 98 %, os.clock's 95 %; one
    /// server run of 2026-11-29 ended 14 up to 10.9 ms early). r-engine's clock has no tick: they end where os.clock says.
    fn schedule_engine(&mut self, delay: f64, job: EngineJob) {
        let started = self.call_time();
        self.timer_sequence += 1;
        let wait = if delay.is_nan() { 0.0 } else { delay.max(0.0) };
        self.engine_timers.push(EngineTimer {
            due: started + wait,
            sequence: self.timer_sequence,
            started,
            created_work: (self.track_build && self.heartbeat_count == 0).then_some(self.build_work),
            job,
        });
    }

    /// Debris:AddItem: the engine's timer step destroys `item` once `lifetime` has passed ([`Self::schedule_engine`]); a lifetime of
    /// 0 or less at the next step, never in the call (measured in Roblox 0.747, a client and a server:
    /// tools/parity/probes/waiter_expiry.luau)
    ///
    /// It holds 1,000 items: one more has "the oldest debris ... destroyed instantly to make room" (Roblox's Debris reference, not
    /// measured), the item returned here for the caller to destroy. An item counts until its time is up, destroyed before or not.
    pub fn add_debris(&mut self, item: InstanceId, lifetime: f64) -> Option<InstanceId> {
        self.schedule_engine(lifetime, EngineJob::Debris(item));
        self.debris.push_back((self.timer_sequence, item));
        if self.debris.len() <= DEBRIS_LIMIT {
            return None;
        }
        let (sequence, oldest) = self.debris.pop_front()?;
        // The timer is also a collection root. Cancel just this entry, even for an item added twice.
        self.engine_timers.retain(|timer| timer.sequence != sequence);
        Some(oldest)
    }

    /// `thread`, in an Invoke of `function`, which has no OnInvoke yet, waits for one ("Invocations will yield until this callback is
    /// found": Roblox's BindableFunction reference)
    #[doc(hidden)]
    pub fn invoke_waits(&mut self, function: InstanceId, thread: LuaThread) {
        self.invoke_waiting.entry(function).or_default().push(thread);
    }

    /// `function`'s OnInvoke was set: the threads that waited for it go on, in the order they called, at the next deferred point
    /// (which point is not measured)
    #[doc(hidden)]
    pub fn invoke_found(&mut self, function: InstanceId) {
        if self.invoke_waiting.is_empty() {
            return;
        }
        for thread in self.invoke_waiting.remove(&function).unwrap_or_default() {
            self.defer(JobTarget::Thread(thread), Vec::new());
        }
    }

    #[inline]
    #[doc(hidden)]
    pub fn child_waiters_empty(&self) -> bool {
        self.child_waiters.is_empty()
    }

    /// A script's task.delay / task.wait, or a thread an engine call parks: it counts from the moment of the call and
    /// resumes at the first resumption phase at least that far on (measured in Studio 0.746 client and server,
    /// tools/parity/probes/task_delay_time.luau: 5,000 delays and waits from Heartbeat and RenderStepped handlers and
    /// resumed threads; the phase's time is read just before its first thread). A delay of whole frames started after
    /// any script work in a frame so takes one frame more, and task.wait returns a little less than whole frames.
    pub fn schedule_call(&mut self, kind: TimerKind, delay: f64, thread: LuaThread, args: Vec<Value>) {
        let started = self.call_time();
        self.schedule(false, kind, delay, thread, args, started);
    }

    /// Context.Advance's wait: task.wait's ([`Self::schedule_call`]), during which the run skips the frames with nothing to do
    /// ([`skip_idle`])
    #[doc(hidden)]
    pub fn schedule_advance(&mut self, delay: f64, thread: LuaThread) {
        let address = thread.identity() as usize;
        let started = self.call_time();
        let due = self.schedule(false, TimerKind::Wait, delay, thread, Vec::new(), started);
        self.advance = Some((address, due));
    }

    /// wait() / spawn() / delay(): resume at the first frame's start at least 0.03 s after the call, counted from the moment of the call
    /// as task.wait's is (Studio 0.747, a client and a server: of 560 waits begun after 0 to 160 ms of work in their frame none ended
    /// early against os.clock, and wait() returned what os.clock had moved)
    pub fn schedule_legacy(&mut self, kind: TimerKind, duration: Option<f64>, thread: LuaThread) {
        // (a NaN duration waits the least too: f64::max gives the other operand)
        let delay = duration.unwrap_or(0.0).max(LEGACY_MINIMUM_WAIT);
        let started = self.call_time();
        self.schedule(true, kind, delay, thread, Vec::new(), started);
    }

    /// A thread of the engine's own Luau parked until the next frame's start, with the legacy resumptions and the full deferred
    /// flush after them, so the events its work there fires reach their handlers before that frame's task.wait threads resume, as
    /// the engine's own steps do (server.luau's character load: a server script waiting for the joining player's character
    /// with task.wait sees it after its CharacterAdded handlers ran; Studio 0.747, two takes:
    /// tools/parity/probes/loopback/character_appearance_offline.luau)
    #[doc(hidden)]
    pub fn schedule_frame_start(&mut self, thread: LuaThread, kind: TimerKind) {
        let started = self.frame_time();
        // Wait keeps the caller's slot in the task library until run_timers_in resumes it.
        self.schedule(true, kind, 0.0, thread, Vec::new(), started);
    }

    /// Place the selected resumptions in the requested order in their own frame-start
    /// slots. Preserve dues, task state and the positions of all unrelated timers.
    #[doc(hidden)]
    pub fn order_frame_start(&mut self, order: &[u64]) {
        if order.is_sorted() {
            return;
        }
        let mut slots = order.to_vec();
        slots.sort_unstable();
        let moves: FxHashMap<_, _> = order.iter().copied().zip(slots).collect();
        let mut timers = std::mem::take(&mut self.legacy_timers).into_vec();
        for timer in &mut timers {
            if let Some(&slot) = moves.get(&timer.sequence) {
                timer.sequence = slot;
            }
        }
        self.legacy_timers = BinaryHeap::from(timers);
    }

    /// task.cancel of a thread it could not close: the scheduler never resumes it again. Entries go once their thread
    /// is dead, so the list holds only live threads (keyed by a bare address that was never released, a new
    /// thread allocated where a collected cancelled one had been was never resumed, and its task.defer was lost).
    pub fn cancel(&mut self, thread: &LuaThread) {
        if !self.thread_ends.is_empty() {
            self.thread_ends.remove(&(thread.identity() as usize));
        }
        // A closed thread never reaches resume_core's cleanup. Its address can be reused
        // after the queue lets go of it. Preserve an errored thread's script for refused_resume.
        if matches!(thread.status(), Ok(crate::luau::ffi::LUA_COFIN)) {
            self.clear_thread_script(thread);
        }
        self.cancelled.retain(|_, listed| matches!(listed.status(), Ok(crate::luau::ffi::LUA_COSUS | crate::luau::ffi::LUA_CORUN)));
        if matches!(thread.status(), Ok(crate::luau::ffi::LUA_COSUS | crate::luau::ffi::LUA_CORUN)) {
            self.cancelled.insert(thread.identity() as usize, thread.clone());
        }
    }

    #[inline]
    fn stale_bits(ptr: usize) -> u64 {
        let h = (ptr as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        (1u64 << ((h >> 58) & 63)) | (1u64 << ((h >> 52) & 63))
    }

    /// The task-library state of a thread task.defer or task.delay queued and that has not resumed since: Roblox
    /// refuses to queue it again, `Cannot call task.defer on a thread that is already 'deferred' in the task library`
    /// (task.spawn, task.defer and task.delay alike; measured in a playing client, Studio 0.744:
    /// tools/parity/probes/task_order.luau).
    pub fn task_state(&self, thread: &LuaThread) -> Option<&'static str> {
        let ptr = thread.identity() as usize;
        if let Some(state) = (!self.task_states.is_empty()).then(|| self.task_states.get(&ptr).copied()).flatten() {
            return Some(state);
        }
        let stale = self.stale_delays.as_ref()?;
        let bits = Self::stale_bits(ptr);
        if (self.stale_bloom & bits) != bits {
            return None;
        }
        stale.raw_read::<bool>(thread).unwrap_or(false).then_some("delayed")
    }

    pub fn set_task_state(&mut self, thread: &LuaThread, state: &'static str) {
        self.task_states.insert(thread.identity() as usize, state);
    }

    /// The thread resumes (or was cancelled): it may be queued again.
    pub fn clear_task_state(&mut self, thread: &LuaThread) {
        if !self.task_states.is_empty() {
            self.task_states.remove(&(thread.identity() as usize));
        }
    }

    /// The state of a thread a task.defer or a timer holds now, without the stale 'delayed' ones ([`Scheduler::task_state`])
    #[doc(hidden)]
    pub fn queued_state(&self, thread: &LuaThread) -> Option<&'static str> {
        if self.task_states.is_empty() {
            return None;
        }
        self.task_states.get(&(thread.identity() as usize)).copied()
    }

    /// A task.delay came due on `thread`, which could not run: it stays 'delayed' ([`Scheduler::stale_delays`])
    #[doc(hidden)]
    pub fn keep_delayed(&mut self, lua: &Lua, thread: &LuaThread) -> LuaResult<()> {
        let ptr = thread.identity() as usize;
        if self.task_states.remove(&ptr) != Some("delayed") {
            return Ok(());
        }
        if self.stale_delays.is_none() {
            let stale = lua.create_table()?;
            let weak = lua.create_table()?;
            weak.raw_put("__mode", "k")?;
            stale.set_metatable(Some(&weak))?;
            self.stale_delays = Some(stale);
        }
        self.stale_bloom |= Self::stale_bits(ptr);
        self.stale_delays.as_ref().map_or(Ok(()), |stale| stale.raw_put(thread, true))
    }

    pub fn set_thread_script(&mut self, thread: &LuaThread, script: InstanceId) {
        self.thread_scripts.insert(thread.identity() as usize, script);
    }

    pub fn thread_script(&self, thread: &LuaThread) -> Option<InstanceId> {
        self.thread_scripts.get(&(thread.identity() as usize)).copied()
    }

    pub fn clear_thread_script(&mut self, thread: &LuaThread) {
        if !self.thread_scripts.is_empty() {
            self.thread_scripts.remove(&(thread.identity() as usize));
        }
    }

    /// debug.profilebegin opened a label. Labels belong to the resumption that opened them, not to a thread: a coroutine closes its
    /// resumer's, and none is open any more once the scheduler has resumed a thread again (after a task.wait). Recorded in a Studio
    /// 0.752 play test's client and server (tools/parity/probes/studio_close_profile.luau).
    #[doc(hidden)]
    pub fn open_profile_label(&mut self) {
        let open = if self.profile_labels.0 == self.resumptions { self.profile_labels.1 } else { 0 };
        self.profile_labels = (self.resumptions, open.saturating_add(1));
    }

    /// debug.profileend closes the latest label [`Scheduler::open_profile_label`] opened: false when none is open
    #[doc(hidden)]
    pub fn close_profile_label(&mut self) -> bool {
        let closes = self.profile_labels.0 == self.resumptions && self.profile_labels.1 > 0;
        if closes {
            self.profile_labels.1 -= 1;
        }
        closes
    }

    /// `thread` (suspended) ends later: hand its outcome to `end` when [`resume`] sees it return or raise
    /// The threads the scheduler's resumptions are running now, outermost first (their states)
    #[doc(hidden)]
    pub fn visit_resuming(&self, visit: &mut dyn FnMut(*mut crate::luau::ffi::lua_State)) {
        for &thread in &self.resuming {
            visit(thread as *mut crate::luau::ffi::lua_State);
        }
    }

    #[doc(hidden)]
    pub fn await_end(&mut self, thread: &LuaThread, end: ThreadEnd) {
        self.thread_ends.insert(thread.identity() as usize, (thread.clone(), end));
    }

    pub fn is_cancelled(&self, thread: &LuaThread) -> bool {
        !self.cancelled.is_empty() && self.cancelled.contains_key(&(thread.identity() as usize))
    }

    /// The Heartbeat dts of one `delta`-long frame (FrameBeats): the pattern's beats (scaled to
    /// the frame) plus a completing beat that makes their sum strictly exceed the frame (so a
    /// `> 1/120` style accumulator such as Vide's crosses its thresholds inside the frame).
    #[doc(hidden)]
    pub fn frame_beats(&self, delta: f64, frame_index: u64) -> Vec<f64> {
        let pattern = self.heartbeat_pattern.as_ref().expect("the edit-mode Heartbeat beats");
        let beats = &pattern[(frame_index % pattern.len() as u64) as usize];
        let mut dts = Vec::with_capacity(beats.len() + 1);
        let mut sum = 0.0;
        for milliseconds in beats {
            let dt = f32r(milliseconds / 1000.0 * delta * 60.0);
            dts.push(dt);
            sum += dt;
        }
        let mut last = f32r(delta - sum);
        while sum + last <= delta {
            last = next_f32(last);
        }
        dts.push(last);
        dts
    }

    // Recorded clock (R_INTERFACE_CLOCK): a Studio run's frame clock replaces the ideal one.
    //
    // Version 2 (`r-interface compare`: cli/compare.mjs records it from the story mount to the capture):
    //   { version = 2, time, seed, mount = { start, end, instances }, unix, tick, server, elapsed, events }
    // with Studio's os.clock() at the start and end of the story build (its end is virtual time 0
    // here) and the instances the build left under the target, the Unix time (ms), tick(),
    // GetServerTimeNow() and elapsedTime() read at that moment, and the events in the order
    // Studio ran them:
    //   { "t", clock }                 a Heartbeat's resumption phase (read by a task.wait() loop)
    //   { "h", dt, clock }             the Heartbeat's handlers, with its float32 dt
    //   { "r", dt, clock }             a render step (RenderStepped), with its float32 dt
    //   { "c", clock, call, waited }   the capture: Studio's `task.wait(time)` (called at `call`)
    //                                  resumed in the resumption phase just logged; the run ends there
    // Virtual time is Studio's os.clock() minus the mount's, so timers, os.clock(), tick() and
    // DateTime.now() read what they read in Studio.
    // Version 1 (tools/analysis/anim_clock.py, from a probe log): { events = { { "h" | "r", dt } } },
    // dts only; virtual time advances by the Heartbeat dts.

    /// Scheduler.UseRecordedClock (None = back to the ideal clock). A recorded seed sets
    /// `random_seed` and `reseed_pending`: callers with a Lua state reseed math.random
    /// ([`use_recorded_clock`] does).
    pub fn use_recorded_clock(&mut self, clock: Option<&Json>) {
        self.display_beat_clock = None;
        self.display_interval_index = None;
        let events = match clock {
            None | Some(Json::Null) => None,
            Some(Json::Object(map)) => Some(map.get("events").unwrap_or(&Json::Null)),
            Some(other) => Some(other),
        };
        self.recorded = events.map(|events| {
            Rc::new(match events {
                Json::Array(items) => items.iter().map(RecordedEvent::from_json).collect(),
                _ => Vec::new(),
            })
        });
        self.recorded_index = 0;
        self.handlers_pending = false;
        self.captured = false;
        let Some(Json::Object(clock)) = clock else {
            self.recorded_clocks = false;
            return;
        };
        let mount = clock.get("mount").and_then(Json::as_object);
        self.recorded_clocks = json_number(clock.get("version")) == Some(2.0) && mount.is_some();
        let Some(mount) = mount.filter(|_| self.recorded_clocks) else { return };

        // Studio's clocks at the end of the mount (virtual time 0); the build before it lasted
        // studio_build seconds, and until the offline build is over clock reads follow its
        // progress (build_now)
        let mount_end = json_number(mount.get("end")).unwrap_or(CLOCK_ORIGIN);
        self.clock_base = mount_end;
        self.studio_build = (mount_end - json_number(mount.get("start")).unwrap_or(mount_end)).max(0.0);
        self.studio_instances = json_number(mount.get("instances")).unwrap_or(0.0);
        if self.heartbeat_count == 0 && self.studio_build > 0.0 {
            self.track_build = true;
            self.build_clock = true;
            self.now = -self.studio_build / 2.0;
            self.beside = None;
        }
        if let Some(unix) = json_number(clock.get("unix")) {
            self.epoch_millis = unix;
            self.epoch_pinned = true;
            if let Some(tick) = json_number(clock.get("tick")) {
                self.standard_offset = tick - unix / 1000.0;
            }
            if let Some(server) = json_number(clock.get("server")) {
                self.server_offset = server - unix / 1000.0;
            }
        }
        if let Some(elapsed) = json_number(clock.get("elapsed")) {
            self.elapsed_time_offset = elapsed - mount_end;
        }
        self.recorded_wait = json_number(clock.get("time")).unwrap_or(0.0);
        if let Some(seed) = json_number(clock.get("seed")) {
            self.random_seed = seed;
            self.reseed_pending = true;
        }
    }

    pub fn has_recorded_clock(&self) -> bool {
        self.recorded.is_some()
    }

    /// Whether the run's clocks are kept for a replay or come from one: a recorded clock, or a clock tape either way
    pub fn clocks_replayed(&self) -> bool {
        self.recorded.is_some() || !matches!(self.clock_tape, ClockTape::Off)
    }

    /// Studio's os.clock() value `clock` as virtual time (never backwards).
    #[doc(hidden)]
    pub fn recorded_at(&self, clock: Option<f64>) -> f64 {
        match clock {
            Some(value) => self.now.max(value - self.clock_base),
            None => self.now,
        }
    }

    /// Scheduler.HasCapturePoint: whether the recorded clock ends at a Studio capture.
    pub fn has_capture_point(&self) -> bool {
        let Some(events) = &self.recorded else { return false };
        events.iter().rev().take(3).any(|event| event.kind == b'c')
    }

    #[doc(hidden)]
    pub fn recorded_remaining(&self) -> bool {
        self.recorded.as_ref().is_some_and(|events| self.recorded_index < events.len())
    }
}

/// Scheduler.Resume: resumes a suspended, uncancelled thread; errors go to the output with the
/// thread's traceback. Returns whether it ran without error.
pub fn resume(lua: &Lua, engine: &Rc<Engine>, thread: &LuaThread, args: LuaMultiValue) -> bool {
    resume_thread(lua, engine, thread, args, true)
}

/// Whether a queued thread can run: not cancelled, and suspended. A caller that charges for the resumption asks this first and then
/// resumes with [`resume_ready`], so the thread is checked once.
#[doc(hidden)]
pub fn can_resume(engine: &Engine, thread: &LuaThread) -> bool {
    let state = engine.state.borrow();
    state_ready(&state, thread)
}

fn thread_ready(scheduler: &Scheduler, thread: &LuaThread) -> bool {
    !scheduler.is_cancelled(thread) && matches!(thread.status(), Ok(crate::luau::ffi::LUA_COSUS))
}

/// A [`resumption_point`] that places nothing where it opens.
#[doc(hidden)]
pub fn quiet_point(engine: &Engine) -> ResumptionPoint {
    let open = engine.state.borrow().sched.open_points.clone();
    open.set(open.get() + 1);
    ResumptionPoint { open, _timer: crate::watchdog::point(engine.state.borrow().sched.timeout.as_ref()) }
}

/// A resumption point is open while this lives ([`resumption_point`])
#[doc(hidden)]
pub struct ResumptionPoint {
    /// How many are open ([`Scheduler::open_points`])
    open: Rc<std::cell::Cell<u32>>,
    _timer: crate::watchdog::Point,
}

impl Drop for ResumptionPoint {
    fn drop(&mut self) {
        self.open.set(self.open.get().saturating_sub(1));
    }
}

/// Whether `thread`, which [`can_resume`] said cannot run, died on an error, is running or resumes another (and was not
/// cancelled): task.spawn of it raises [`NOT_SUSPENDED_ARGUMENTS`] even without arguments, and a task.defer or task.delay of it
/// logs [`NOT_SUSPENDED`] when it comes due ([`refused_resume`]). A thread that returned or was cancelled is neither.
#[doc(hidden)]
pub fn not_suspended(engine: &Engine, thread: &LuaThread) -> bool {
    !engine.state.borrow().sched.is_cancelled(thread)
        && matches!(thread.status(), Ok(crate::luau::ffi::LUA_COERR | crate::luau::ffi::LUA_CORUN | crate::luau::ffi::LUA_CONOR))
}

/// A deferred or delayed resumption of `thread` coming due (task.defer, task.delay), which [`can_resume`] said cannot run: a thread that returned or was
/// cancelled is left as it is, and one [`not_suspended`] names logs [`NOT_SUSPENDED`] as an uncaught error of that thread (its
/// stack: where it raised, or where it runs now; ScriptContext.Error with its script). Recorded in a Studio 0.751 play test's
/// client and server (tools/parity/probes/task_spawn_dead.luau, 2026-12-18; task.spawn raises there instead: lua/globals.rs
/// TaskSpawn); the log costs a script what a 0.747 client spent on it, by the frames of its stack
/// (cost.rs [`crate::cost::not_suspended_logged`]).
#[doc(hidden)]
pub fn refused_resume(lua: &Lua, engine: &Rc<Engine>, thread: &LuaThread) {
    if !not_suspended(engine, thread) {
        return;
    }
    // SAFETY: a live thread of the running VM
    let script = unsafe { super::lua::script_of_thread(thread.state()) };
    let script = script.or_else(|| engine.state.borrow().sched.thread_script(thread));
    let trace = super::lua::traceback(lua, thread);
    let frames = trace.as_deref().map_or(0, |trace| crate::stack_frames(trace).len());
    engine.output_error_with_script(NOT_SUSPENDED.into(), trace, script, true);
    engine.state.borrow().sched.charge(crate::cost::not_suspended_logged(frames));
}

/// [`thread_ready`], and not a thread a stopped script's run left waiting (scripts.rs): those never resume
fn state_ready(state: &crate::State, thread: &LuaThread) -> bool {
    thread_ready(&state.sched, thread) && crate::scripts::may_resume(state, thread)
}

/// Resumes a thread [`can_resume`] has just said can run, with no Luau run in between that could have changed that.
#[doc(hidden)]
pub fn resume_ready(lua: &Lua, engine: &Rc<Engine>, thread: &LuaThread, args: LuaMultiValue) -> bool {
    resume_thread(lua, engine, thread, args, false)
}

/// Extracts a [`ResumeError`] from `thread` after `lua_resume` returned a non-OK/non-YIELD status.
#[cold]
#[inline(never)]
fn extract_resume_error(lua: &Lua, thread: &LuaThread, status: std::ffi::c_int, log_errors: u64) -> ResumeError {
    use crate::luau::ffi;
    let thread_state = thread.state();
    if status == ffi::LUA_ERRMEM {
        // SAFETY: `thread_state` is a live thread of `lua`'s VM.
        unsafe { ffi::lua_settop(thread_state, 0) };
        return ResumeError::String("not enough memory".into(), None);
    }
    let mut outcome = ResumeError::NonString(None);
    // SAFETY: `thread_state` is a live errored thread of `lua`'s VM; `state` is the running thread inside `with_protected_state`.
    let exec = unsafe {
        lua.with_protected_state(16, |state| {
            if ffi::lua_checkstack(thread_state, 4) == 0 {
                outcome = ResumeError::Other(LuaError::Stack);
                return;
            }
            let script = super::lua::script_of_thread_on(thread_state, state);
            let kind = ffi::lua_type(thread_state, -1);
            let mut frame: ffi::lua_Debug = std::mem::zeroed();
            let frameless = ffi::lua_getinfo(thread_state, 0, c"".as_ptr(), &mut frame) == 0;
            outcome = match kind {
                ffi::LUA_TSTRING | ffi::LUA_TNUMBER => {
                    ffi::lua_xpush(thread_state, state, -1);
                    let mut len = 0usize;
                    let data = ffi::lua_tolstring(state, -1, &mut len);
                    let text = if data.is_null() {
                        String::new()
                    } else {
                        String::from_utf8_lossy(std::slice::from_raw_parts(data as *const u8, len)).into_owned()
                    };
                    if frameless { ResumeError::Frameless(text) } else { ResumeError::String(text, script) }
                }
                ffi::LUA_TTABLE => {
                    let mut log_text = None;
                    ffi::lua_xpush(thread_state, state, -1);
                    if ffi::lua_getmetatable(state, -1) != 0 {
                        ffi::lua_pushstring(state, c"__tostring".as_ptr());
                        ffi::lua_rawget(state, -2);
                        if ffi::lua_type(state, -1) == ffi::LUA_TFUNCTION {
                            ffi::lua_pushvalue(state, -3);
                            if ffi::lua_pcall(state, 1, 1, 0) == ffi::LUA_OK && ffi::lua_type(state, -1) == ffi::LUA_TSTRING {
                                let mut len = 0usize;
                                let data = ffi::lua_tolstring(state, -1, &mut len);
                                if !data.is_null() {
                                    let text = String::from_utf8_lossy(std::slice::from_raw_parts(data as *const u8, len)).into_owned();
                                    if super::lua::stubs::uncaught_log_error(log_errors, thread, &text) {
                                        log_text = Some(text);
                                    }
                                }
                            }
                        }
                    }
                    match log_text {
                        Some(text) => ResumeError::LogError(text, script),
                        None => ResumeError::NonString(script),
                    }
                }
                _ => ResumeError::NonString(script),
            };
        })
    };
    match exec {
        Ok(()) => outcome,
        Err(error) => ResumeError::Other(error),
    }
}

/// Resumes `thread` with `args`, leaving an error's stack intact long enough to inspect both its value type
/// (string/number vs LogService error table vs non-string throw) and its innermost script frame. Answers whether the thread
/// returned (else it yielded); `keep` leaves what it returned on its stack.
fn resume_raw(lua: &Lua, thread: &LuaThread, args: LuaMultiValue, log_errors: u64, keep: bool) -> Result<bool, ResumeError> {
    use crate::luau::ffi;
    let nargs = args.len() as std::ffi::c_int;
    let thread_state = thread.state();
    // Fast path for empty or primitive-only args: push directly onto `thread_state` and call `lua_resume`
    // without another protected call (`lua_resume` catches all Luau errors and returns status).
    let all_prim = args.is_empty()
        || args.iter().all(|v| {
            matches!(v, LuaValue::Nil | LuaValue::Boolean(_) | LuaValue::Number(_) | LuaValue::Vector(_))
        });
    if all_prim {
        // SAFETY: `thread_state` and `lua.state()` are live threads of the same VM; `lua_checkstack`
        // reserves `nargs.max(1)` slots so both pushing `nargs` primitives (which cannot allocate or
        // raise) and `resume_error`'s `incr_top` fit without growing the stack. `lua_resume` runs
        // Luau execution protected; its pre-protection `resume_error` path (non-suspended thread or
        // `nCcalls >= 200`) calls `luaS_new` and can only throw on OOM (same crate-wide OOM contract).
        unsafe {
            if ffi::lua_checkstack(thread_state, nargs.max(1)) == 0 {
                return Err(ResumeError::Other(LuaError::Stack));
            }
            if nargs > 0 {
                for value in args.iter() {
                    match value {
                        LuaValue::Nil => ffi::lua_pushnil(thread_state),
                        LuaValue::Boolean(b) => ffi::lua_pushboolean(thread_state, std::ffi::c_int::from(*b)),
                        LuaValue::Number(n) => ffi::lua_pushnumber(thread_state, *n),
                        LuaValue::Vector(v) => ffi::lua_pushvector(thread_state, v[0], v[1], v[2]),
                        _ => unreachable!(),
                    }
                }
            }
            let status = ffi::lua_resume(thread_state, lua.state(), nargs);
            return match status {
                ffi::LUA_OK | ffi::LUA_YIELD => {
                    // (a thread with coroutine.finally callbacks keeps what it returned for them: run_finalizers)
                    if !((keep || lua_hasfinalizers(thread_state) != 0) && status == ffi::LUA_OK) {
                        ffi::lua_settop(thread_state, 0);
                    }
                    Ok(status == ffi::LUA_OK)
                }
                _ => Err(extract_resume_error(lua, thread, status, log_errors)),
            };
        }
    }
    let status = unsafe {
        if ffi::lua_checkstack(thread_state, nargs) == 0 {
            return Err(ResumeError::Other(LuaError::Stack));
        }
        let base = ffi::lua_gettop(thread_state);
        for value in &args {
            if let Err(error) = lua.push_to(thread_state, value) {
                ffi::lua_settop(thread_state, base);
                return Err(ResumeError::Other(error));
            }
        }
        let status = ffi::lua_resume(thread_state, lua.state(), nargs);
        if matches!(status, ffi::LUA_OK | ffi::LUA_YIELD) && !((keep || lua_hasfinalizers(thread_state) != 0) && status == ffi::LUA_OK) {
            ffi::lua_settop(thread_state, 0);
        }
        status
    };
    match status {
        ffi::LUA_OK | ffi::LUA_YIELD => Ok(status == ffi::LUA_OK),
        _ => Err(extract_resume_error(lua, thread, status, log_errors)),
    }
}

/// A RemoteFunction's or a BindableFunction's callback, the bottom of a thread of its own, raised `problem` on it (`state`) before it
/// first yielded, its frames still on it. A client logs it as it logs an uncaught error, with the callback's own frames as its
/// stack, and fires ScriptContext.Error, a value that is no string as [`NO_OUTPUT`]; the caller gets the error as well. Measured in
/// a 0.747 play session's server and client, OnServerInvoke, OnClientInvoke and OnInvoke alike:
/// tools/parity/probes/loopback/remote_callback_errors.luau. The work clock is charged what logging it cost a client (cost.rs
/// [`crate::cost::CALLBACK_ERROR_REPORTED`]).
///
/// # Safety
/// `state` must be a live thread of the running VM.
unsafe fn report_callback_error_on(state: *mut crate::luau::ffi::lua_State, engine: &Engine, problem: &LuaValue) {
    let (trace, script) = unsafe { (super::lua::own_names(engine, state, super::lua::script_traceback_on(state)), super::lua::script_of_thread(state)) };
    let message = match problem {
        LuaValue::String(text) => text.to_string_lossy(),
        _ => NO_OUTPUT.into(),
    };
    engine.output_error_with_script(message, Some(trace), script, true);
    engine.state.borrow().sched.charge(crate::cost::CALLBACK_ERROR_REPORTED);
}

/// Resumes `thread`, a thread of its own whose bottom is a module's chunk or a callback, from the running thread (as a client's
/// require and BindableFunction:Invoke do: the running thread is "normal" meanwhile), and answers how it stopped; an error is
/// reported as `report` says.
#[doc(hidden)]
pub fn resume_own(lua: &Lua, engine: &Rc<Engine>, thread: &LuaThread, args: LuaMultiValue, report: Report) -> Ran {
    resume_core(lua, engine, thread, args, false, report, true, true).unwrap_or(Ran::Yielded)
}

/// [`resume_own`] as a resumption of the scheduler's own (its build placement, nesting depth and script timeout), for a callback
/// the engine runs outside any script's resumption (a RemoteFunction's at the receive point: loopback/remotes.rs)
#[doc(hidden)]
pub fn resume_apart(lua: &Lua, engine: &Rc<Engine>, thread: &LuaThread, args: LuaMultiValue, report: Report) -> Ran {
    resume_core(lua, engine, thread, args, false, report, true, false).unwrap_or(Ran::Yielded)
}

/// `check_ready`: look at the thread first (`resume`), or trust the caller's [`can_resume`] (`resume_ready`). A thread whose end
/// something waits for (Scheduler::await_end) hands its outcome there once it returns or raises; a BindableFunction callback's thread
/// then reads "dead", whichever resumption took it to its end: task.spawn's, a deferred one, a timer's (a Studio 0.751 play test's client
/// and server, tools/parity/probes/callback_threads.luau's spawn, defer and wait runs; 0.747's deferred and timer resumptions left it
/// "suspended")
fn resume_thread(lua: &Lua, engine: &Rc<Engine>, thread: &LuaThread, args: LuaMultiValue, check_ready: bool) -> bool {
    let key = thread.identity() as usize;
    let report = {
        let state = engine.state.borrow();
        let ends = &state.sched.thread_ends;
        match if ends.is_empty() { None } else { ends.get(&key) } {
            None => None,
            Some((_, ThreadEnd::Invoke { .. } | ThreadEnd::InvokeCaller { .. })) => Some(Report::Quiet),
            Some((_, ThreadEnd::Module { .. })) => Some(Report::Uncaught),
        }
    };
    let Some(report) = report else {
        return matches!(resume_core(lua, engine, thread, args, check_ready, Report::Uncaught, false, false), Some(Ran::Returned(_) | Ran::Yielded));
    };
    let ran = resume_core(lua, engine, thread, args, check_ready, report, true, false);
    let ok = matches!(ran, Some(Ran::Returned(_) | Ran::Yielded));
    if let Some(outcome @ (Ran::Returned(_) | Ran::Raised(_))) = ran {
        let end = engine.state.borrow_mut().sched.thread_ends.remove(&key);
        if let Some((_, end)) = end {
            let invoke = matches!(end, ThreadEnd::Invoke { .. } | ThreadEnd::InvokeCaller { .. });
            thread_ended(lua, engine, end, outcome);
            if invoke {
                // SAFETY: the thread stopped; what it returned was copied out for its invoker
                unsafe { crate::luau::ffi::lua_settop(thread.state(), 0) };
            }
        }
    }
    ok
}

/// Hands a waited-for thread's outcome to what waited for it
fn thread_ended(lua: &Lua, engine: &Rc<Engine>, end: ThreadEnd, outcome: Ran) {
    match end {
        ThreadEnd::Module { key } => super::lua::modules::chunk_ended(lua, engine, key, outcome),
        ThreadEnd::Invoke { finished } => {
            let packed = pack_outcome_for(lua, outcome).and_then(|packed| finished.call(&[packed.into()]).map(drop));
            if let Err(error) = packed {
                engine.output("error", error_message(&error), None);
            }
        }
        ThreadEnd::InvokeCaller { caller: None, .. } => {}
        ThreadEnd::InvokeCaller { caller: Some(caller), crossed } => {
            let (ok, values) = match outcome {
                Ran::Returned(values) => (true, values),
                Ran::Raised(value) => (false, LuaMultiValue::from_iter([value])),
                Ran::Yielded => (true, LuaMultiValue::new()),
            };
            let mark_crossed = crossed
                && ok
                && values.iter().any(|value| matches!(value, LuaValue::Function(_) | LuaValue::Table(_)));
            let mut state = engine.state.borrow_mut();
            state.sched.next_invoke_answer = state.sched.next_invoke_answer.wrapping_add(1);
            let key = state.sched.next_invoke_answer;
            state.sched.invoke_answers.insert(key, InvokeAnswer { caller, ok, mark_crossed, values });
            state.sched.defer(JobTarget::InvokeHop(key), Vec::new());
        }
    }
}

/// The resumption itself: None when `check_ready` finds the thread can't run. `keep` collects what it returns or raises (left on
/// its stack when it returned). A `nested` one is part of the resumption running now, as a script's coroutine.resume is: it is
/// no resumption of the scheduler's (no build placement, frozen-clock count, nesting depth or script timeout of its own).
#[allow(clippy::too_many_arguments)]
fn resume_core(lua: &Lua, engine: &Rc<Engine>, thread: &LuaThread, args: LuaMultiValue, check_ready: bool, report: Report, keep: bool, nested: bool) -> Option<Ran> {
    let (top_level, _entered) = if nested {
        (false, None)
    } else {
        let mut state = engine.state.borrow_mut();
        if check_ready && !state_ready(&state, thread) {
            return None;
        }
        let sched = &mut state.sched;
        // Build-time placement: a top-level resumption before the first Heartbeat is (part of) the
        // story build
        let top_level = sched.track_build
            && sched.flushing == 0
            && sched.heartbeat_count == 0
            && sched.main_thread.is_some_and(|main| main == lua.state() as usize);
        if top_level && !sched.build_start_explicit {
            sched.build_work_start = Some(sched.build_work);
        }
        // (a frozen clock counts the reads in a row of one outermost resumption: Scheduler::frozen_clock)
        if sched.frozen_clock && sched.resume_depth == 0 {
            sched.phase_clock_calls = 0;
        }
        if sched.resume_depth == 0 {
            sched.resumptions += 1;
        }
        sched.resume_depth += 1;
        sched.resuming.push(thread.state() as usize);
        // (the script timeout times the outermost resumption of a nest: watchdog.rs)
        (top_level, Some(crate::watchdog::enter(sched.timeout.as_ref())))
    };
    let log_errors = super::lua::stubs::log_error_texts();
    let resumed = {
        // (the script a failed assertion of the VM's names: vm_assert.rs)
        let _resumed = crate::vm_assert::Resumed::enter(thread.state());
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| resume_raw(lua, thread, args, log_errors, keep)))
    };
    if !nested {
        let mut state = engine.state.borrow_mut();
        state.sched.resume_depth -= 1;
        state.sched.resuming.pop();
    }
    // (coroutine.finally's callbacks of a thread that ended: run_finalizers; Luau runs them only where coroutine.resume resumed it)
    // SAFETY: the resumed thread, live, no longer running
    let finalizers = matches!(resumed, Ok(Ok(true)) | Ok(Err(_))) && unsafe { lua_hasfinalizers(thread.state()) != 0 };
    let ran = match resumed {
        Ok(Ok(true)) => {
            let values = if keep { thread_values(lua, thread, false) } else { LuaMultiValue::new() };
            if finalizers {
                run_finalizers(lua, engine, thread, false, nested);
            }
            Ran::Returned(values)
        }
        Ok(Ok(false)) => Ran::Yielded,
        Ok(Err(err)) => {
            let raised = if keep || report == Report::Callback { thread_values(lua, thread, true).into_iter().next().unwrap_or(LuaValue::Nil) } else { LuaValue::Nil };
            if finalizers {
                run_finalizers(lua, engine, thread, true, nested);
            }
            match report {
                Report::Uncaught => report_uncaught(lua, engine, thread, err),
                // SAFETY: the errored thread's state, its frames still on it
                Report::Callback => unsafe { report_callback_error_on(thread.state(), engine, &raised) },
                Report::Quiet => {}
            }
            // Clear the errored thread's stack but its error now that its traceback has been taken: a coroutine.close of the thread
            // answers `false` and the error, as after coroutine.resume (measured in a 0.747 playing client and server, task.spawn's
            // thread raising before and after a wait: tools/parity/probes/coroutine_finally_scheduler.luau)
            // SAFETY: the errored thread's state, not running
            unsafe {
                let state = thread.state();
                if crate::luau::ffi::lua_gettop(state) > 1 {
                    crate::luau::ffi::lua_replace(state, 1);
                    crate::luau::ffi::lua_settop(state, 1);
                }
            }
            Ran::Raised(raised)
        }
        Err(panic) => std::panic::resume_unwind(panic),
    };
    if !matches!(thread.status(), Ok(crate::luau::ffi::LUA_COSUS)) {
        engine.state.borrow_mut().sched.clear_thread_script(thread);
    }
    if top_level {
        let mut state = engine.state.borrow_mut();
        state.sched.build_work_end = Some(state.sched.build_work);
    }
    Some(ran)
}

/// Runs the coroutine.finally callbacks of `thread`, which the scheduler resumed and which just returned (what it returned still on
/// its stack) or raised (`raised`: its error on top of its stack, its frames below). Luau runs a thread's callbacks itself only where
/// coroutine.resume or coroutine.close ends it; a thread the scheduler resumed would keep them, and a coroutine.close of it after it
/// raised would stop the VM at its assertion that they ran. As measured in a 0.747 playing client and server
/// (tools/parity/probes/coroutine_finally_scheduler.luau): they run as the thread ends, before its error is logged, newest first,
/// given `"finished"` and what it returned or `"error"` and its error; one may yield, and the error one raises is logged; a thread
/// that raised has its error logged twice (once more as the callbacks end: the function Luau gives for them raises it again) and
/// keeps it, as one without callbacks does (resume_core), so coroutine.close answers `false` and the error. They run on a thread
/// of their own (with `thread`'s script and identity), resumed at once as part of this resumption (`nested`).
#[doc(hidden)]
pub fn run_finalizers(lua: &Lua, engine: &Rc<Engine>, thread: &LuaThread, raised: bool, nested: bool) {
    use crate::luau::ffi;
    let co = thread.state();
    // SAFETY: `co` is a live thread of `lua`'s VM that ended (returned, or raised: checked), neither running nor yielded, so Luau's
    // contract for lua_pushfinalizerfunction holds; `state` is the running thread inside `with_protected_state`, with status LUA_OK.
    let finalize = unsafe {
        let status = ffi::lua_status(co);
        if raised && !matches!(status, ffi::LUA_ERRRUN | ffi::LUA_ERRSYNTAX | ffi::LUA_ERRMEM | ffi::LUA_ERRERR) {
            return;
        }
        lua.with_protected_state(3, |state| {
            if raised {
                if ffi::lua_checkstack(co, 2) == 0 {
                    return Err(LuaError::Stack);
                }
                // (an out-of-memory error's message was taken off: extract_resume_error)
                if ffi::lua_gettop(co) == 0 {
                    ffi::lua_pushstring(state, c"not enough memory".as_ptr());
                    ffi::lua_xmove(state, co, 1);
                }
                // (the callbacks are given a copy: the thread keeps its error for coroutine.close)
                ffi::lua_pushvalue(co, -1);
            }
            lua_pushfinalizerfunction(state, co, 0);
            lua.stack_value(-1)?.read::<LuaFunction>()
        }).and_then(std::convert::identity)
    };
    let runner = match finalize.and_then(|finalize| lua.create_thread(&finalize)) {
        Ok(runner) => runner,
        Err(error) => {
            engine.output("error", error_message(&error), None);
            return;
        }
    };
    crate::scripts::adopt(lua, &runner, Some(thread));
    resume_core(lua, engine, &runner, LuaMultiValue::new(), false, Report::Uncaught, false, nested);
}

/// An uncaught error of `thread` (still on its stack), to the Output with the thread's stack and to ScriptContext.Error
fn report_uncaught(lua: &Lua, engine: &Rc<Engine>, thread: &LuaThread, err: ResumeError) {
    let trace = super::lua::traceback(lua, thread);
    let fallback_script = engine.state.borrow().sched.thread_script(thread);
    match err {
        ResumeError::LogError(message, script) => {
            let context = super::lua::stubs::take_log_error_context();
            engine.uncaught_log_error(&message, context, trace, script.or(fallback_script));
        }
        ResumeError::String(message, script) => {
            engine.output_error_with_script(message, trace, script.or(fallback_script), true);
        }
        ResumeError::Frameless(message) => {
            engine.output_error_frameless(message, fallback_script);
        }
        ResumeError::NonString(script) => {
            // Non-string uncaught error (table, nil, etc.): logs NO_OUTPUT with its stack and fires
            // ScriptContext.Error with that text and its script (Studio 0.747, a playing client and server, a spawned thread's
            // `error({})`: tools/parity/probes/loopback/remote_callback_errors.luau; logservice.luau; a module's chunk's:
            // engine_threads.luau).
            engine.output_error_with_script(NO_OUTPUT.into(), trace, script.or(fallback_script), true);
        }
        ResumeError::Other(error) => {
            let message = error_message(&error);
            engine.output_error_with_script(message, trace, fallback_script, true);
        }
    }
}

/// RunHandler's Profile.BeginCallback (only with R_INTERFACE_PROFILE_CALLBACKS=1): the sample of a
/// connection handler about to run, named after its signal.
#[doc(hidden)]
pub fn sample_handler(engine: &Engine, signal: SignalId, callback: &LuaFunction) -> Option<profile::Sample> {
    if !profile::sample_callbacks() {
        return None;
    }
    profile::begin_callback(callback, || {
        engine.state.borrow().signals.get(signal).name.to_str_lossy().into_owned()
    })
}

/// Charges the engine's dispatch of a handler or its resumption of a thread, `seconds` of the dispatch kind (and `kinds`' provenance),
/// booked to `thread` while a profile steps: the line it waited on, or its function's first line (a handler's new thread)
#[doc(hidden)]
pub fn charge_dispatch_to(lua: &Lua, engine: &Rc<Engine>, thread: &LuaThread, seconds: f64, kinds: u8) {
    if seconds == 0.0 {
        return;
    }
    if crate::profiler::attribution::on() {
        // (both are the running VM's threads)
        unsafe { crate::profiler::attribution::book_next(lua.state(), thread.state()) };
    }
    engine.state.borrow().sched.charge_dispatch(seconds, kinds);
}

/// A handler of `connection` (on `signal`) runs on `thread` after the engine's dispatch to it, which costs `dispatch`: charges the
/// dispatch to the handler and, while a profile steps, keeps the run's whole work by the site that connected it
/// (profiler/attribution.rs)
#[doc(hidden)]
pub fn run_handler(lua: &Lua, engine: &Rc<Engine>, connection: ConnectionId, signal: SignalId, thread: &LuaThread, args: LuaMultiValue, dispatch: DispatchPrice) {
    let profiling = crate::profiler::attribution::on();
    // (only a profile reads the work total and the kind bits, so an ordinary run skips both)
    let mut work_before = 0.0;
    let mut kinds = 0;
    let site = if profiling {
        work_before = engine.state.borrow().sched.work_total();
        kinds = dispatch.kind.bits();
        let state = engine.state.borrow();
        let label = state.signals.get(signal).label.to_str_lossy();
        crate::profiler::attribution::handler_site(connection.slot(), &label)
    } else {
        None
    };
    charge_dispatch_to(lua, engine, thread, dispatch.seconds, kinds);
    resume(lua, engine, thread, args);
    if let Some(site) = site {
        let work = engine.state.borrow().sched.work_total() - work_before;
        crate::profiler::attribution::record_handler(site, dispatch.seconds, work);
    }
}

/// A thread waiting on a signal (its Wait) that fires past the cut of a chain is not resumed: a client logs `Maximum re-entrancy
/// depth (80) exceeded` as the signal fires, before the firing thread goes on (the refused handlers' errors come when their turn
/// does: [`refuse`]), and the thread stays suspended for good (it left the signal's waiting threads: a later fire does not reach
/// it). Measured in a 0.747 playing client and a server (separate client process): tools/parity/probes/signal_cut.luau.
pub(crate) fn refuse_waiter(state: &mut crate::State) {
    log_engine_error(state, format!("Maximum re-entrancy depth ({MAX_REENTRANCY}) exceeded"));
}

/// An engine error with no stack where only the State is at hand, logged as [`Engine::output`] logs one: the Output, LogService's
/// history and the line MessageOut delivers later in the frame (bare text, as the engine's messages arrive)
fn log_engine_error(state: &mut crate::State, message: String) {
    let now = state.sched.now;
    crate::log_line(state, "error", std::rc::Rc::from(message.as_str()), None);
    state.output.add("error", message, None, now);
}

/// A handler past the cut of a chain does not run; Roblox logs it as an error naming the event and the handler
/// (measured in a playing client, Studio 0.744: `Maximum event re-entrancy depth exceeded for IntValue.Changed when
/// calling anonymous function on line 12 in ReplicatedStorage.Module`, the line where the function was defined).
#[doc(hidden)]
pub fn refuse(engine: &Rc<Engine>, job: Job) -> LuaResult<()> {
    let label = engine.state.borrow().signals.get(job.signal).label.to_str_lossy().into_owned();
    let mut message = format!("Maximum event re-entrancy depth exceeded for {label}");
    if let JobTarget::Handler { connection, .. } | JobTarget::TweenHandler { connection, .. } = job.target {
        let begun = engine.state.borrow_mut().signals.begin_handler(connection);
        let Some((callback, _)) = begun else { return Ok(()) };
        let info = callback.info().unwrap_or_default();
        let name = info.name.filter(|name| !name.is_empty()).unwrap_or_else(|| "anonymous function".into());
        let source = info.short_src.unwrap_or_default();
        message = format!("{message} when calling {name} on line {} in {source}", info.line_defined.unwrap_or(0));
    }
    // (through Engine::output, so LogService.MessageOut gets it as Roblox's does: tools/parity/probes/deferred_points.luau)
    engine.output("error", message, None);
    Ok(())
}

/// Reads the place's Workspace.SignalBehavior, which no script can write, before its first script runs.
#[doc(hidden)]
pub fn read_signal_mode(engine: &Engine) {
    let Some(name) = engine.reflection.name_id("SignalBehavior") else { return };
    let workspace = engine.world().workspace;
    let authority = !engine.options.edit_mode() && crate::scene::server_authority(engine);
    let mut state = engine.state.borrow_mut();
    let item = match state.dom.get(workspace).and_then(|workspace| workspace.stored(name)) {
        Some(Value::EnumItem(item)) => &*engine.reflection.enum_item_info(*item).name,
        _ => return,
    };
    let mode = match item {
        // A saved Server Authority place defers the default on both sides, even with no saved signal setting.
        "Default" if authority => SignalMode::Deferred,
        "Default" | "Immediate" => SignalMode::Immediate,
        "AncestryDeferred" => SignalMode::AncestryDeferred,
        _ => SignalMode::Deferred,
    };
    state.sched.signal_mode = mode;
}

/// WaitForChild of a child `parent` does not have (lua/instance.rs wait_for_child, which yields `thread` after this): the wait ends
/// when a child of `parent` takes the name, by coming in with it or by a rename while it is a child (the child it had then is what the
/// call returns, wherever it went and whatever it is called after), or at the engine's timer step once `timeout` has passed since the
/// call (nil); without one, that step warns `warning` 5 s on if it still waits. Either way the thread resumes at the next wait /
/// delay / spawn resumptions that start after it ended, before the timers due there ([`child_answers`]), several in the order they
/// called. Measured in Roblox 0.747, a client (headless and rendered) and a server, two sessions each:
/// tools/parity/probes/waiter_expiry.luau. The warning's place is the timeout's by analogy: a client's or a server's log shows it
/// a frame either way of a task.delay of 5 s in 8 of 16 calls (its line is no earlier than the frame's task.delay lines in 14).
#[doc(hidden)]
pub fn wait_for_child(engine: &Rc<Engine>, parent: InstanceId, name: Option<Box<[u8]>>, thread: LuaThread, timeout: Option<f64>, warning: Option<String>) {
    let mut state = engine.state.borrow_mut();
    let sched = &mut state.sched;
    sched.timer_sequence += 1;
    let key = sched.timer_sequence;
    match timeout {
        Some(timeout) => sched.schedule_engine(timeout, EngineJob::ChildTimeout { key }),
        None => sched.schedule_engine(5.0, EngineJob::ChildWarning { key }),
    }
    let warning = warning.map(String::into_boxed_str);
    sched.child_waiters.insert(key, parent, name, thread, warning);
}

/// `child` of `parent` came in or took a new name (called inline from instance.rs `reparent` and `notify_changed_hooks`):
/// the waits on `parent` for its name end with it in exact FIFO order.
#[inline]
#[doc(hidden)]
pub fn child_named(state: &mut crate::State, parent: InstanceId, child: InstanceId) {
    if state.sched.child_waiters.is_empty() {
        return;
    }
    let name = state.dom.at(child).name.clone();
    state.sched.child_waiters.take_matching(parent, &name, &mut state.sched.child_answers, child);
}

/// A server's tween step (heartbeat_timers): the tween step, then the frame's layout point, their events queued as deferred work.
#[doc(hidden)]
pub fn step_tweens(lua: &Lua, engine: &Rc<Engine>, delta: f64) -> LuaResult<()> {
    run_phase(lua, engine, Phase::TweenStep, "tweens", delta)?;
    run_phase(lua, engine, Phase::Tween, "tweens", delta)
}

/// A phase's hooks with no resumption point between them.
#[doc(hidden)]
pub fn run_phase(lua: &Lua, engine: &Rc<Engine>, phase: Phase, label: &'static str, delta: f64) -> LuaResult<()> {
    profile::enter(label);
    let hooks = engine.state.borrow().sched.hooks_of(phase);
    let result = match hooks {
        Some(hooks) => hooks.iter().try_for_each(|hook| hook(lua, engine, delta)),
        None => Ok(()),
    };
    profile::leave();
    result
}

/// A client's tween step (with `phases` after it: the frame's layout point in edit mode), its events held back (`held`).
#[doc(hidden)]
pub fn step_tweens_held(lua: &Lua, engine: &Rc<Engine>, phases: &[Phase], delta: f64) -> LuaResult<()> {
    profile::enter("tweens");
    let result = (|| {
        for &phase in phases {
            let hooks = {
                let mut state = engine.state.borrow_mut();
                state.sched.holding = true;
                state.sched.hooks_of(phase)
            };
            if let Some(hooks) = hooks {
                for hook in hooks.iter() {
                    if let Err(err) = hook(lua, engine, delta) {
                        engine.state.borrow_mut().sched.holding = false;
                        return Err(err);
                    }
                }
            }
        }
        engine.state.borrow_mut().sched.holding = false;
        Ok(())
    })();
    profile::leave();
    result
}

/// A playing client's lines from before its render step ([`deliver_log`]), taken aside at the step's start: the queue then
/// holds the step's own. The two buffers trade places, so neither grows again.
#[doc(hidden)]
pub fn take_early_log(engine: &Engine) {
    let mut state = engine.state.borrow_mut();
    let sched = &mut state.sched;
    if !sched.log_queue.is_empty() {
        std::mem::swap(&mut sched.log_queue, &mut sched.log_early);
    }
}

/// Start before interpreted scripts run, so work before the first render has a cold-code frame too.
#[doc(hidden)]
pub fn start_cold_tracking(lua: &Lua, engine: &Engine) {
    let ready = {
        let state = engine.state.borrow();
        !state.sched.cold_tracking && state.sched.vm_counters.is_some()
    };
    if ready && crate::lua::modules::interprets_scripts(engine) {
        crate::cost::cold_tracking(lua, true);
        engine.state.borrow_mut().sched.cold_tracking = true;
    }
}

/// The two engines of a loopback pair share the real time: a frame of the pair lasts as long as the longer of its two sides' work, so
/// both sides' clocks (os.clock, GetServerTimeNow) stay together, as in Studio's play solo, where the two share a process and a long
/// frame on one holds the other's up (Studio 0.748: a client's frame after 0.14 s of work of its own began only once its server's 0.14 s
/// were over too). `durations`: the frame each side is about to step (the same one, but where the server keeps its own rate:
/// [`crate::loopback::step_sides`]).
#[doc(hidden)]
pub fn share_frame(a: &Rc<Engine>, b: &Rc<Engine>, durations: [Option<f64>; 2]) {
    let (mut a, mut b) = (a.state.borrow_mut(), b.state.borrow_mut());
    let (a, b) = (&mut a.sched, &mut b.sched);
    let mut lead = FrameLead::NONE;
    for (sched, duration) in [(&mut *a, durations[0]), (&mut *b, durations[1])] {
        sched.begin_frame_work();
        if !sched.runs_on_work() {
            return;
        }
        lead = lead.max(sched.lead(duration));
    }
    for (sched, duration) in [(a, durations[0]), (b, durations[1])] {
        sched.follow(duration, lead);
    }
}

/// One side of [`share_frame`] alone, for a pair whose sides keep to themselves (loopback/mod.rs step_ahead, each side's half on
/// its own thread): this engine's frame work begins, and its share of the frame's lead comes back. None when it does not run on
/// its work: then the frame is not shared, and the other side's work does not begin either. Both sides' shares, in the order
/// [`share_frame`] takes them, then [`take_lead`] on each, make what [`share_frame`] makes.
#[doc(hidden)]
pub fn frame_lead(engine: &Engine, duration: Option<f64>) -> Option<FrameLead> {
    let mut state = engine.state.borrow_mut();
    let sched = &mut state.sched;
    sched.begin_frame_work();
    if !sched.runs_on_work() {
        return None;
    }
    Some(sched.lead(duration))
}

/// The frame's `lead` (the larger of the two sides' [`frame_lead`]) taken by one side, as [`share_frame`] gives it
#[doc(hidden)]
pub fn take_lead(engine: &Engine, duration: Option<f64>, lead: FrameLead) {
    engine.state.borrow_mut().sched.follow(duration, lead);
}

/// What [`share_frames`] gives each engine it visits
#[doc(hidden)]
pub type EngineVisit<'a> = dyn FnMut(&Rc<Engine>) + 'a;

/// [`share_frame`] of a loopback session of several clients: the engines `each` visits (the server's, then each client's that
/// steps this frame), a frame lasting as long as the longest one's work. Nothing is collected: `each` is walked twice.
#[doc(hidden)]
pub fn share_frames(each: &dyn Fn(&mut EngineVisit<'_>), duration: Option<f64>) {
    let mut lead = FrameLead::NONE;
    let mut min_stretch = f64::INFINITY;
    let mut on_work = true;
    each(&mut |engine| {
        if !on_work {
            return;
        }
        let mut state = engine.state.borrow_mut();
        let sched = &mut state.sched;
        sched.begin_frame_work();
        if !sched.runs_on_work() {
            on_work = false;
            return;
        }
        min_stretch = min_stretch.min(sched.stretch);
        lead = lead.max(sched.lead(duration));
    });
    if !on_work || !matches!(lead.work.partial_cmp(&(min_stretch + 1e-9)), Some(std::cmp::Ordering::Greater)) {
        return;
    }
    each(&mut |engine| engine.state.borrow_mut().sched.follow(duration, lead));
}

thread_local! {
    /// The frames [`skip_idle`] skipped on this thread (advance_tests.rs)
    pub static SKIPPED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

// Instance references held by queued work: lua::raw::collect keeps these instances alive.
impl Scheduler {
    pub fn visit_instance_refs(&self, visit: &mut dyn FnMut(InstanceId)) {
        for queued in self.deferred.iter().chain(self.held.iter()) {
            if let JobTarget::DisconnectAll(id) | JobTarget::Collection(id) | JobTarget::ResetPlayerGui(id)
                | JobTarget::TweenHandler { tween: id, .. } | JobTarget::TweenWait { tween: id, .. } = queued.job.target
            {
                visit(id);
            }
            for value in &queued.job.args {
                value.visit_instances(visit);
            }
        }
        for timer in self.timers.iter().chain(self.legacy_timers.iter()) {
            for value in &timer.args {
                value.visit_instances(visit);
            }
        }
        // (Debris's items until it destroys them, the instances WaitForChild waits on and the children it hands over)
        for timer in self.engine_timers.iter() {
            if let EngineJob::Debris(item) = timer.job {
                visit(item);
            }
        }
        for &parent in self.child_waiters.by_parent.keys() {
            visit(parent);
        }
        for (_, value) in &self.child_answers {
            value.visit_instances(visit);
        }
    }
}
