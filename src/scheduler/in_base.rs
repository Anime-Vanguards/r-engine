//! What the crate `base` has of `scheduler`, which itself is in `engine`

use super::*;
use mlua::prelude::*;
use rustc_hash::FxHashMap;
use serde_json::Value as Json;
use std::cmp::Ordering;
use std::collections::VecDeque;
use std::rc::Rc;

/// Roblox's cut of a chain of deferred work: a handler of an event fired from a deferred handler, or a thread a
/// deferred thread task.defers, runs one level deeper than it, and nothing deeper than 80 runs. One depth for both
/// (measured in a playing client, Studio 0.744: a self-firing event, a Changed ping-pong, a task.defer chain and an
/// event / task.defer alternation all stop at 80 steps; task.spawn and coroutine.wrap carry the depth along;
/// tools/parity/probes/deferred_chains.luau, deferred_points.luau).
pub const MAX_REENTRANCY: u32 = 80;

/// Roblox's cut of deferred work that keeps growing, as a playing client and a server make it (measured, Studio 0.747,
/// two captures each alike: tools/parity/probes/changed_contest.luau, changed_fanout.luau, deferred_fanout.luau,
/// deferred_fanout_shape.luau, deferred_fanout_rule.luau). A flush that runs its queue until it is empty runs it in rounds,
/// each round the jobs queued when it starts (what they queue is the next round's). A round that holds at least twice the jobs
/// of the one before for the third round in a row, where the round before the last held at least [`GROWTH_CUT_FLOOR`], defers
/// nothing: the handlers of the events its jobs fire and the threads they task.defer are dropped, and nothing is logged. So two
/// handlers that fight over a property (each change queueing both again) stop after their ninth round of 512 runs, a handler
/// that fires its event three times after 2,187, while a chain (each round as large as the last), a burst of any size from one
/// job, growth by half a round and growth that pauses every other round run on to the depth cut ([`MAX_REENTRANCY`]). The
/// rounds count from each flush's start, every job of the queue together. The floor is 97 to 100 (rounds of 96 two back are not
/// cut, of 100 are); 100 here. A flush's first round counts one job more than it holds ([`FIRST_ROUND_EXTRA`]).
pub const GROWTH_CUT_FLOOR: usize = 100;

/// How many jobs more than it holds a flush's first round counts for the cut of growing work ([`GROWTH_CUT_FLOOR`]). So work that
/// doubles from the flush's first round on is cut one round later than work that grew faster at that step: in a Studio 0.751 play
/// test with Deferred signals (client and server alike) 32 fires whose handler fires twice run 32, 64, ..., 1,024 (a round of 512
/// is not cut, two rounds of 32 and 64 before it in one flush are), while one that fires three times from 40 fires stops after its
/// round of 3,240, and a jump of 64 times followed by two doublings after its round of 512. Recordings parity/deferred_fanout_rule,
/// parity/deferred_fanout_shape, parity-server/deferred_fanout_shape and parity/deferred_fanout (2026-12-16); all 46 of their
/// fan-outs fit this count, and the same rule without it misses ten.
const FIRST_ROUND_EXTRA: usize = 1;

/// The rounds of one flush (`flush_deferred_upto`): how many jobs the current round has left, and the last rounds' sizes
#[derive(Default)]
#[doc(hidden)]
pub struct Rounds {
    /// Jobs of the current round still to run
    #[doc(hidden)]
    pub left: usize,
    /// How many rounds began
    count: usize,
    /// The sizes of the last four rounds, the newest last
    sizes: [usize; 4],
}

impl Rounds {
    /// A round of `size` jobs begins: whether what it defers is dropped ([`GROWTH_CUT_FLOOR`])
    #[doc(hidden)]
    pub fn begin(&mut self, size: usize) -> bool {
        self.left = size;
        self.count += 1;
        self.sizes.rotate_left(1);
        self.sizes[3] = size;
        if self.count == 1 {
            self.sizes[3] += FIRST_ROUND_EXTRA;
        }
        let [a, b, c, d] = self.sizes;
        self.count >= 4 && b >= 2 * a && c >= 2 * b && d >= 2 * c && b >= GROWTH_CUT_FLOOR
    }
}

/// The longest simulation step of a running game ([`Scheduler::game_delta`]): 16 of Roblox's 240 a second.
#[doc(hidden)]
pub const LONGEST_GAME_STEP: f64 = 1.0 / 15.0;

/// The shortest dt a step begun right behind a late one gets ([`Scheduler::step_delta`]; a client's read 0 to 0.001 s there, and r-engine's
/// would be 0 exactly, which a script's division by it would not expect).
#[doc(hidden)]
pub const SHORTEST_STEP: f64 = 0.001;

/// A job that belongs to no signal.
pub const NO_SIGNAL: SignalId = SignalId::MAX;

/// Where the price of dispatching to a handler came from. A job keeps this instead of the cost.rs kind bits themselves, because
/// a profile can begin while the job is queued: the bits are worked out at delivery, when a profile is known to be running.
#[derive(Clone, Copy)]
pub enum DispatchKind {
    /// The first handler of a signal: the price its signal kind has
    Signal(crate::cost::SignalKind),
    /// A handler after the first on one signal: a Studio-era price
    ExtraHandler,
    /// A handler run at once (an immediate signal): a price measured in a client
    Client,
}

impl DispatchKind {
    /// The cost.rs kind bits for this origin
    #[doc(hidden)]
    pub fn bits(self) -> u8 {
        match self {
            Self::Signal(kind) => crate::cost::signal_kinds(kind).thread,
            Self::ExtraHandler => crate::cost::kind::STUDIO,
            Self::Client => 0,
        }
    }
}

/// A deferred resumption.
pub enum JobTarget {
    Thread(LuaThread),
    /// A thread's resumption one deferred hop later: when it runs, it queues the thread (a BindableFunction's invoker whose
    /// callback yielded goes on two hops after the callback ends: lua/stubs.rs R.Defer)
    Hop(LuaThread),
    /// First deferred hop of a BindableFunction invoker whose callback yielded (`Scheduler::invoke_answers` key).
    InvokeHop(u32),
    /// Second deferred hop resuming a BindableFunction invoker with its callback's direct outcome (`Scheduler::invoke_answers` key).
    InvokeResume(u32),
    /// A connection's handler: a fresh thread on its callback, if still connected when it runs. `kind` says where the price of
    /// starting it came from (cost.rs kind bits). It sits here and not in [`Job`]: the `Thread` variant is larger and leaves room
    /// for it, where a byte in `Job` would make every queued job bigger (scheduler_tests profiling_does_not_enlarge_queued_jobs).
    Handler { connection: ConnectionId, kind: DispatchKind },
    /// Destroy's deferred signal cleanup
    DisconnectAll(InstanceId),
    /// An Actor's message to one serial binding: when it runs, it queues the binding's handler (lua/actors.rs)
    Post(ConnectionId),
    /// A script's start, queued by the write that took it to where it runs (scripts.rs run_start: the key of its pending start)
    Start(u32),
    /// The connections of a script run that an Enabled false stopped (scripts.rs disconnect_run)
    DisconnectRun(u32),
    /// A CollectionService collection's update for an instance (services/collections.rs run_job; the job's arguments say which)
    Collection(InstanceId),
    /// SetCore("ChatActive")'s value becomes what GetCore reads (services/core_settings.rs chat_active)
    ChatActive,
}

pub struct Job {
    pub target: JobTarget,
    pub args: Vec<Value>,
    pub event_depth: u32,
    /// The signal whose handler or waiting thread this is (the refusal names it), else `NO_SIGNAL`
    pub signal: SignalId,
    /// Seconds of script work the thread's resume costs before its first line (cost.rs signal_costs for a signal's handlers and waiting
    /// threads; 0 for a job whose resume is priced elsewhere)
    pub resume_cost: f64,
}

/// When a fired event's handlers run (Workspace.SignalBehavior, as its enum's page states each item): deferred to the next
/// resumption point, at once, or at once but for a change in ancestry's. A fresh engine starts Deferred as in Studio's
/// templates. A mounted Edit place starts Immediate, as does a place that saves Default.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[doc(hidden)]
pub enum SignalMode {
    #[default]
    Deferred,
    Immediate,
    AncestryDeferred,
}

/// The events a change in ancestry fires, which AncestryDeferred still defers
#[doc(hidden)]
pub const ANCESTRY_EVENTS: [&str; 5] = ["ChildAdded", "ChildRemoved", "DescendantAdded", "DescendantRemoving", "AncestryChanged"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TimerKind {
    Wait,
    LegacyWait,
    Delay,
}

pub struct Timer {
    pub due: f64,
    pub sequence: u64,
    pub thread: LuaThread,
    pub args: Vec<Value>,
    pub started: f64,
    pub kind: TimerKind,
    /// Build progress (instances created) of a call made before the first Heartbeat while a
    /// recorded clock places the build (PlaceBuild)
    pub created_work: Option<u64>,
}

impl PartialEq for Timer {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Timer {}
impl PartialOrd for Timer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Timer {
    // BinaryHeap is a max-heap: the earliest (due, sequence) must compare greatest
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .due
            .partial_cmp(&self.due)
            .unwrap_or(Ordering::Equal)
            .then(other.sequence.cmp(&self.sequence))
    }
}

/// What one of the engine's own timers does when the engine's timer step reaches it ([`engine_timers`]).
#[derive(Clone, Copy)]
#[doc(hidden)]
pub enum EngineJob {
    /// Debris:AddItem's item is destroyed
    Debris(InstanceId),
    /// A WaitForChild's timeout: the waiter `key`, if it still waits, ends with nil
    ChildTimeout { key: u64 },
    /// A WaitForChild without a timeout warns that it may wait for ever, if it still waits
    ChildWarning { key: u64 },
}

/// How many items Debris holds ([`Scheduler::add_debris`])
#[doc(hidden)]
pub const DEBRIS_LIMIT: usize = 1000;

/// One of the engine's own timers: Debris lifetimes and WaitForChild's timeouts and warnings ([`engine_timers`]).
#[doc(hidden)]
pub struct EngineTimer {
    #[doc(hidden)]
    pub due: f64,
    #[doc(hidden)]
    pub sequence: u64,
    #[doc(hidden)]
    pub started: f64,
    /// [`Timer::created_work`]
    #[doc(hidden)]
    pub created_work: Option<u64>,
    #[doc(hidden)]
    pub job: EngineJob,
}

impl PartialEq for EngineTimer {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for EngineTimer {}
impl PartialOrd for EngineTimer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for EngineTimer {
    // (as Timer's: the earliest (due, sequence) compares greatest)
    fn cmp(&self, other: &Self) -> Ordering {
        other.due.partial_cmp(&self.due).unwrap_or(Ordering::Equal).then(other.sequence.cmp(&self.sequence))
    }
}

/// A thread in WaitForChild ([`wait_for_child`]).
#[doc(hidden)]
pub struct ChildWaiter {
    parent: InstanceId,
    /// The name it waits for (a name that is no string matches no child)
    name: Option<crate::value::Str>,
    #[doc(hidden)]
    pub thread: LuaThread,
    /// The "Infinite yield possible" line of a wait without a timeout
    warning: Option<Box<str>>,
}


thread_local! {
    /// Tests: keys looked at while walking a `ChildWaiters` name bucket (compaction, search, or
    /// arrival), so scaling tests count work without relying on wall-clock timing.
    pub static WAITER_KEY_VISITS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Ordered waiter keys for one `(parent, name)`. `by_key` is the source of truth; timeouts leave
/// stale keys behind and compact in place once at least half the bucket is stale.
#[derive(Default)]
struct WaiterBucket {
    keys: Vec<u64>,
    live: usize,
}

/// Indexed registry of active WaitForChild waiters: amortized O(1) timeout cleanup, O(1) warning
/// lookup by key, and O(live) arrival/rename lookup by `(parent, name)` in exact FIFO order.
#[derive(Default)]
#[doc(hidden)]
pub struct ChildWaiters {
    #[doc(hidden)]
    pub by_key: FxHashMap<u64, ChildWaiter>,
    by_name: FxHashMap<(InstanceId, crate::value::Str), WaiterBucket>,
    #[doc(hidden)]
    pub by_parent: FxHashMap<InstanceId, u32>,
}

impl ChildWaiters {
    #[inline]
    #[doc(hidden)]
    pub fn is_empty(&self) -> bool {
        self.by_key.is_empty()
    }

    #[doc(hidden)]
    pub fn insert(&mut self, key: u64, parent: InstanceId, name: Option<Box<[u8]>>, thread: LuaThread, warning: Option<Box<str>>) {
        let name = name.map(|bytes| crate::value::Str::new(&bytes));
        if let Some(ref name) = name {
            let bucket = self.by_name.entry((parent, name.clone())).or_default();
            bucket.keys.push(key);
            bucket.live += 1;
        }
        *self.by_parent.entry(parent).or_insert(0) += 1;
        self.by_key.insert(key, ChildWaiter { parent, name, thread, warning });
    }

    #[doc(hidden)]
    pub fn take_by_key(&mut self, key: u64) -> Option<ChildWaiter> {
        let waiter = self.by_key.remove(&key)?;
        if let Some(count) = self.by_parent.get_mut(&waiter.parent) {
            if *count <= 1 {
                self.by_parent.remove(&waiter.parent);
            } else {
                *count -= 1;
            }
        }
        if let Some(ref name) = waiter.name
            && let std::collections::hash_map::Entry::Occupied(mut entry) = self.by_name.entry((waiter.parent, name.clone()))
        {
            let bucket = entry.get_mut();
            bucket.live -= 1;
            if bucket.live == 0 {
                entry.remove();
            } else if bucket.live * 2 <= bucket.keys.len() {
                bucket.keys.retain(|k| {
                    if crate::testing::on() {
                        WAITER_KEY_VISITS.with(|count| count.set(count.get() + 1));
                    }
                    self.by_key.contains_key(k)
                });
                if bucket.keys.capacity() > bucket.keys.len() * 4 {
                    bucket.keys.shrink_to(bucket.keys.len() * 2);
                }
            }
        }
        Some(waiter)
    }

    #[doc(hidden)]
    pub fn warning_for(&self, key: u64) -> Option<Box<str>> {
        self.by_key.get(&key).and_then(|waiter| waiter.warning.clone())
    }

    #[doc(hidden)]
    pub fn take_matching(&mut self, parent: InstanceId, name: &crate::value::Str, out: &mut Vec<(LuaThread, Value)>, child: InstanceId) {
        if !self.by_parent.contains_key(&parent) {
            return;
        }
        let Some(bucket) = self.by_name.remove(&(parent, name.clone())) else { return };
        let mut removed = 0u32;
        for key in bucket.keys {
            if crate::testing::on() {
                WAITER_KEY_VISITS.with(|count| count.set(count.get() + 1));
            }
            if let Some(waiter) = self.by_key.remove(&key) {
                removed += 1;
                out.push((waiter.thread, Value::Instance(child)));
            }
        }
        if removed > 0
            && let Some(count) = self.by_parent.get_mut(&parent)
        {
            if *count <= removed {
                self.by_parent.remove(&parent);
            } else {
                *count -= removed;
            }
        }
    }
}

/// Completed outcome of a yielded BindableFunction callback awaiting its two-hop caller resume.
#[doc(hidden)]
pub struct InvokeAnswer {
    #[doc(hidden)]
    pub caller: LuaThread,
    #[doc(hidden)]
    pub ok: bool,
    #[doc(hidden)]
    pub mark_crossed: bool,
    #[doc(hidden)]
    pub values: LuaMultiValue,
}

/// Frame phases hooked by services and the layout (Scheduler.AddHook).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Simulation,
    Heartbeat,
    /// A host's input on a client: the frame's pointer movement and what it hovers and presses, at the render step's start,
    /// before the bindings. Measured in a 0.747 client (native input, two sessions; ST4b st4_order): a move's
    /// MouseEnter, InputBegan, Changed "GuiState" and UserInputService.InputChanged run before the bindings, which and
    /// RenderStepped still read the styled values of before; the GuiState stored here restyles at the frame's state pass, after
    /// the PreRender handlers (styles::state_pass)
    Input,
    /// The render-step bindings
    RenderStep,
    /// The frame's layout point: after the render-step bindings and the tween step, before a playing client's style pass and
    /// RenderStepped (a host's lazy layout marks it here)
    Tween,
    /// RenderStepped and PreRender
    RenderEvents,
    /// TweenService's step: after the render-step bindings on a playing client and in edit mode, before the Heartbeat handlers
    /// on a server
    TweenStep,
    PreRender,
    Render,
}

impl Phase {
    #[doc(hidden)]
    pub const COUNT: usize = 9;
}

/// float32 rounding (Studio's dts, tween times and easing results are floats).
#[inline]
pub fn f32r(value: f64) -> f64 {
    value as f32 as f64
}

/// The next float32 above a positive float32.
#[doc(hidden)]
pub fn next_f32(value: f64) -> f64 {
    f32::from_bits((value as f32).to_bits() + 1) as f64
}

/// One event of a recorded Studio clock: `{ kind, a, b }` = the JSON array `[kind, a, b]`
/// (`tonumber` of the fields; see [`Scheduler::use_recorded_clock`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordedEvent {
    /// b't' / b'h' / b'r' / b'c', 0 for anything else
    pub kind: u8,
    pub a: Option<f64>,
    pub b: Option<f64>,
}

/// Luau `tonumber` of a decoded JSON value (numbers, numeric strings).
#[doc(hidden)]
pub fn json_number(value: Option<&Json>) -> Option<f64> {
    match value? {
        Json::Number(n) => n.as_f64(),
        Json::String(text) => {
            let text = text.trim();
            if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
                return u64::from_str_radix(hex, 16).ok().map(|v| v as f64);
            }
            text.parse::<f64>().ok().filter(|_| !text.is_empty() && !text.eq_ignore_ascii_case("nan") && !text.to_ascii_lowercase().contains("inf"))
        }
        _ => None,
    }
}

impl RecordedEvent {
    #[doc(hidden)]
    pub fn from_json(event: &Json) -> Self {
        let kind = match event.get(0).and_then(Json::as_str) {
            Some("t") => b't',
            Some("h") => b'h',
            Some("r") => b'r',
            Some("c") => b'c',
            _ => 0,
        };
        RecordedEvent { kind, a: json_number(event.get(1)), b: json_number(event.get(2)) }
    }
}

/// Display-duration stepping's Heartbeat cursor (StepDisplayDuration's DisplayBeatClock): the
/// edit-mode beats keep their own deadlines whatever durations the display presents.
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct BeatClock {
    #[doc(hidden)]
    pub origin: f64,
    #[doc(hidden)]
    pub first_interval: u64,
    #[doc(hidden)]
    pub start: f64,
    #[doc(hidden)]
    pub interval: u64,
    /// 1-based index of the next beat in `beats`
    #[doc(hidden)]
    pub beat: usize,
    #[doc(hidden)]
    pub elapsed: f64,
    #[doc(hidden)]
    pub duration: f64,
    #[doc(hidden)]
    pub beats: Vec<f64>,
}

/// How far a recorded clock was replayed (Scheduler.ReplayStatus, diagnostics).
#[derive(Clone, Debug, PartialEq)]
pub struct ReplayStatus {
    pub events: usize,
    pub replayed: usize,
    pub captured: bool,
    pub time: f64,
    pub heartbeats: u64,
    pub frames: u64,
}

/// A server's clocks at its clients' join ([`Scheduler::clock_start`]): its frames' time, how far time() is ahead of it, and how far
/// its frames' work put the work clock ahead
#[derive(Clone, Copy)]
pub struct ClockStart {
    #[doc(hidden)]
    pub now: f64,
    #[doc(hidden)]
    pub game_ahead: f64,
    #[doc(hidden)]
    pub stretch: f64,
}

/// The frames' time of a loopback client on its server's timeline ([`Scheduler::start_beside`]), moved by the very steps that move
/// its own: the two sides' time() are then equal to the bit, which a sum from 0 with the start added to it is not
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Beside {
    /// The server's frames' time at the join
    #[doc(hidden)]
    pub origin: f64,
    #[doc(hidden)]
    pub now: f64,
    /// `now` at the frame that starts next
    #[doc(hidden)]
    pub next: f64,
}

/// The run's own time on a loopback server that ran frames alone before the join ([`Scheduler::run_alone`]): 0 until the join, then
/// moved by the very steps that move the server's, as its client's frames are. What a run reports (an output line's time, a
/// recording's) is on it; the server's scripts and deadlines are on `now`
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct RunClock {
    #[doc(hidden)]
    pub now: f64,
    #[doc(hidden)]
    pub next: f64,
    /// The server still runs alone: the run has not begun
    #[doc(hidden)]
    pub alone: bool,
    /// How far the server's frames' time is ahead of the run's
    #[doc(hidden)]
    pub origin: f64,
}

/// The run's random seed: 1, or `R_ENGINE_RANDOM_SEED` (another seed shows what a run draws at random:
/// math.random and unseeded Random.new() both follow it).
#[doc(hidden)]
pub fn default_random_seed() -> f64 {
    crate::env_track::var(crate::env_track::Key::R_ENGINE_RANDOM_SEED).and_then(|text| text.trim().parse().ok()).unwrap_or(1.0)
}

/// The wall clock of a frozen-clock run: 2026-09-21 14:00 UTC (an hour boundary), in Unix milliseconds.
#[doc(hidden)]
pub const FROZEN_EPOCH_MILLIS: f64 = 1_789_999_200_000.0;

thread_local! {
    /// The hour this thread's engines take as their wall clock's start while a batch pins it ([`pin_hour`]), in Unix milliseconds
    static PINNED_HOUR: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}

/// The hour now, or the one this thread's batch pinned ([`pin_hour`])
#[doc(hidden)]
pub fn current_hour_millis() -> f64 {
    PINNED_HOUR.with(std::cell::Cell::get).unwrap_or_else(wall_hour_millis)
}

/// The hour the wall clock is in now, in Unix milliseconds
#[doc(hidden)]
pub fn wall_hour_millis() -> f64 {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    ((seconds / 3600) * 3600 * 1000) as f64
}

/// While it lives, the engines this thread makes start their wall clocks at `hour` (Unix ms), unless R_INTERFACE_EPOCH pins one or a frozen
/// clock stops it: a `--batch`'s workers pin the hour the batch started in (record/run.rs batch_cli), so a job that starts later,
/// after a slow one or a host's wait, reads the same hour. On this thread alone, and only until it drops: the process's later runs
/// take their own hour.
#[doc(hidden)]
pub fn pin_hour(hour: f64) -> HourPin {
    HourPin(PINNED_HOUR.with(|cell| cell.replace(Some(hour))))
}

/// The hour this thread's engines start their wall clocks at ([`pin_hour`]), for a thread that makes one of them for it
/// (loopback/thread.rs)
#[doc(hidden)]
pub fn pinned_hour() -> Option<f64> {
    PINNED_HOUR.with(std::cell::Cell::get)
}

/// [`pin_hour`]'s pin: the thread's hour before it comes back when it drops
#[doc(hidden)]
pub struct HourPin(Option<f64>);

impl Drop for HourPin {
    fn drop(&mut self) {
        PINNED_HOUR.with(|cell| cell.set(self.0));
    }
}

/// The zone's standard offset in seconds (smaller of January and July, as tick() uses).
pub fn standard_offset_seconds() -> f64 {
    use chrono::{Local, NaiveDate, TimeZone};
    let offset_at = |month: u32| -> Option<i32> {
        let naive = NaiveDate::from_ymd_opt(2026, month, 15)?.and_hms_opt(12, 0, 0)?;
        Local.offset_from_local_datetime(&naive).single().map(|o| o.local_minus_utc())
    };
    // scheduler.luau reads January only; datatypes.luau the smaller of January and July
    offset_at(1).unwrap_or(0) as f64
}

pub fn standard_offset_min_seconds() -> f64 {
    use chrono::{Local, NaiveDate, TimeZone};
    let offset_at = |month: u32| -> Option<i32> {
        let naive = NaiveDate::from_ymd_opt(2026, month, 15)?.and_hms_opt(12, 0, 0)?;
        Local.offset_from_local_datetime(&naive).single().map(|o| o.local_minus_utc())
    };
    match (offset_at(1), offset_at(7)) {
        (Some(a), Some(b)) => a.min(b) as f64,
        (Some(a), None) | (None, Some(a)) => a as f64,
        _ => 0.0,
    }
}

/// The work the clock took in at each of its readings ([`crate::cost`]: a script's instructions and engine calls, and a host's
/// own engine calls between frames), in order: everything the work clock moves follows from it (each clock a script reads,
/// os.clock, elapsedTime, tick, os.time / DateTime.now, GetServerTimeNow, wait's and delay's clock; the frames' stretch after a
/// long one, the Heartbeat's and the other steps' dt, time(); when a wait ends). A host keeps a run's (`Record`, taking the
/// values from time to time) and gives them back in a replay of it (`Replay`, filled before each stretch it replays), which then
/// reads the run's clocks exactly; a replay that reads past them or leaves some unread differs from the run there.
#[derive(Debug, Default)]
pub enum ClockTape {
    #[default]
    Off,
    Record(Vec<f64>),
    Replay(VecDeque<f64>),
}

/// What a client logs for a thread the task library cannot resume ([`refused_resume`])
pub const NOT_SUSPENDED: &str = "cannot resume non-suspended coroutine";

/// What task.spawn of a thread it cannot resume raises when it is given arguments (a thread that returned, died on an error, was
/// cancelled, is running or resumes another), and without them for one [`not_suspended`] names. Recorded in a Studio 0.751 play
/// test's client and server (tools/parity/probes/task_spawn_dead.luau, 2026-12-18)
pub const NOT_SUSPENDED_ARGUMENTS: &str = "cannot spawn non-suspended coroutine with arguments";

#[doc(hidden)]
pub enum ResumeError {
    String(String, Option<InstanceId>),
    /// An error raised before any frame ran on the thread (a legacy spawn's value that is no function)
    Frameless(String),
    LogError(String, Option<InstanceId>),
    /// A value that is no string (a table, nil, a datatype), raised in the script's frames
    NonString(Option<InstanceId>),
    Exhaustion(Option<InstanceId>),
    Other(LuaError),
}

/// What an uncaught error that is no string (a table, nil, a datatype) logs
pub const NO_OUTPUT: &str = "Error occurred, no output from Luau.";

/// How a thread [`resume_own`] resumed stopped
#[doc(hidden)]
pub enum Ran {
    /// It returned these values (left on its stack as well: a module chunk's thread whose end a client waited for reads "suspended" after;
    /// a callback's is cleared, [`resume_thread`])
    Returned(LuaMultiValue),
    /// It raised this value, reported as the resumption said
    Raised(LuaValue),
    /// It yielded
    Yielded,
}

/// How an error a resumed thread raises is reported
#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum Report {
    /// As an uncaught error: the Output with the thread's stack, ScriptContext.Error
    Uncaught,
    /// As a callback's error before it first yielded ([`report_callback_error`])
    Callback,
    /// Not at all
    Quiet,
}

/// An outcome packed as `table.pack(xpcall(...))` packs one: `{ true, ... }` or `{ false, error }`, with `n`, also marking
/// `Crossed = true` (with hash capacity reserved up front so the table never rehashes) when a successful cross-VM callback
/// returns a function or table that may hold one (services.luau `Answer`, lua/vms.rs)
#[doc(hidden)]
pub fn pack_outcome_for(lua: &Lua, outcome: Ran, crossed: bool) -> LuaResult<LuaTable> {
    let (ok, values) = match outcome {
        Ran::Returned(values) => (true, values),
        Ran::Raised(value) => (false, LuaMultiValue::from_iter([value])),
        Ran::Yielded => (true, LuaMultiValue::new()),
    };
    let mark_crossed = crossed
        && ok
        && values.iter().any(|value| matches!(value, LuaValue::Function(_) | LuaValue::Table(_)));
    let packed = lua.create_table_with_capacity(values.len() + 1, if mark_crossed { 2 } else { 1 })?;
    packed.raw_set(1, ok)?;
    let count = values.len();
    for (index, value) in values.into_iter().enumerate() {
        packed.raw_set(index + 2, value)?;
    }
    packed.raw_set("n", count + 1)?;
    if mark_crossed {
        packed.raw_set("Crossed", true)?;
    }
    Ok(packed)
}

unsafe extern "C-unwind" {
    /// Whether `L` has coroutine.finally callbacks it has not run (lua.h)
    #[doc(hidden)]
    pub fn lua_hasfinalizers(L: *mut mlua::ffi::lua_State) -> std::ffi::c_int;
    /// Pushes onto `L` a function that runs `co`'s coroutine.finally callbacks, newest first, given how `co` ended and what it
    /// returned or raised (taken off `co`'s stack when it runs), and then returns those values or raises that error again (lua.h)
    #[doc(hidden)]
    pub fn lua_pushfinalizerfunction(L: *mut mlua::ffi::lua_State, co: *mut mlua::ffi::lua_State, toclose: std::ffi::c_int);
}

/// The values on a stopped thread's stack (what it returned, or its error on top: `top` takes that one alone), copied to the
/// running thread and left where they are
#[doc(hidden)]
pub fn thread_values(lua: &Lua, thread: &LuaThread, top: bool) -> LuaMultiValue {
    use mlua::ffi;
    let thread_state = thread.state();
    // SAFETY: `thread_state` is a live stopped thread of `lua`'s VM.
    unsafe {
        let raw_count = ffi::lua_gettop(thread_state);
        if raw_count == 0 {
            return LuaMultiValue::new();
        }
        let (first, count) = if top { (raw_count, 1) } else { (1, raw_count) };
        let mut all_prim = true;
        for index in first..first + count {
            if !matches!(ffi::lua_type(thread_state, index), ffi::LUA_TNIL | ffi::LUA_TBOOLEAN | ffi::LUA_TNUMBER | ffi::LUA_TVECTOR) {
                all_prim = false;
                break;
            }
        }
        if all_prim {
            let mut out = LuaMultiValue::with_capacity(count as usize);
            for index in first..first + count {
                let value = match ffi::lua_type(thread_state, index) {
                    ffi::LUA_TNIL => LuaValue::Nil,
                    ffi::LUA_TBOOLEAN => LuaValue::Boolean(ffi::lua_toboolean(thread_state, index) != 0),
                    ffi::LUA_TNUMBER => {
                        let n = ffi::lua_tonumber(thread_state, index);
                        let min = mlua::Integer::MIN as f64;
                        if n >= min && n < -min {
                            let i = n as mlua::Integer;
                            if n.to_bits() == (i as f64).to_bits() {
                                LuaValue::Integer(i)
                            } else {
                                LuaValue::Number(n)
                            }
                        } else {
                            LuaValue::Number(n)
                        }
                    }
                    ffi::LUA_TVECTOR => {
                        let v = ffi::lua_tovector(thread_state, index);
                        if v.is_null() {
                            LuaValue::Nil
                        } else {
                            LuaValue::Vector(mlua::Vector::new(*v, *v.add(1), *v.add(2)))
                        }
                    }
                    _ => unreachable!(),
                };
                out.push_back(value);
            }
            return out;
        }
        lua.exec_raw::<LuaMultiValue>((), |state| {
            if ffi::lua_checkstack(thread_state, count) == 0 || ffi::lua_checkstack(state, count) == 0 {
                return;
            }
            for index in first..first + count {
                ffi::lua_pushvalue(thread_state, index);
            }
            ffi::lua_xmove(thread_state, state, count);
        })
        .unwrap_or_default()
    }
}

#[doc(hidden)]
pub fn signal_key<T: std::fmt::Debug>(signal: T) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    format!("{signal:?}").hash(&mut hash);
    hash.finish()
}

/// Profile.EndCallback once the handler returned (RunHandler records it after the callback; a
/// handler that yielded is not sampled here).
#[doc(hidden)]
pub fn end_handler_sample(sample: Option<profile::Sample>, thread: &LuaThread) {
    if sample.is_some() && thread.status() != LuaThreadStatus::Resumable {
        profile::end_callback(sample);
    }
}

/// What the engine charges to deliver an event to a handler or thread, and where the price came from
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct DispatchPrice {
    #[doc(hidden)]
    pub seconds: f64,
    #[doc(hidden)]
    pub kind: DispatchKind,
}

/// How a timer step lets the deferred work of the threads it resumed run: a playing client, a server and Studio's edit session
/// alike (edit: Studio 0.748, a plugin's code, tools/parity/probes/edit_points.luau)
#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum TimerFlush {
    /// every due timer first, then one pass (the task.wait / task.delay step), Heartbeat's handlers taken before it
    OncePass,
    /// every due timer first, then a full flush (the wait / delay / spawn step)
    AfterAll,
}

/// [`Sched::muted`] raised for engine work no script pays for (Debris destroying an item in the engine's step) and lowered when this
/// drops, a panic's unwinding included: left raised, the Instance API would charge no script anything.
pub struct Muted(#[doc(hidden)] pub Rc<std::cell::Cell<u32>>);

impl Muted {
    pub fn raise(muted: &Rc<std::cell::Cell<u32>>) -> Self {
        muted.set(muted.get() + 1);
        Muted(muted.clone())
    }
}

impl Drop for Muted {
    fn drop(&mut self) {
        self.0.set(self.0.get().saturating_sub(1));
    }
}
