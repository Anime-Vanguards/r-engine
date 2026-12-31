//! A run that cannot outlive its job. On 2026-10-24 eleven `r-engine run`s of automatically mutated scripts spun one core
//! each for 7-8 hours: a mutation deleted the only yield of a loop (a `runOnRunner(coroutine.yield())` in
//! `while true do`, a `counter += Heartbeat:Wait()` in a particle tween), Roblox ends such a script with its execution
//! timeout, and r-engine had none, while the parent processes waited on it with no timeout of their own. Three guards:
//!
//! - [`ScriptTimeout`]: Roblox's script execution timeout. A resumption the engine makes (a thread resumed, a handler, a
//!   harness) that runs [`DEFAULT_SCRIPT_TIMEOUT`] seconds without yielding errors with Roblox's [`TIMEOUT_MESSAGE`] at its
//!   next safepoint in a script's own code, and again at every later one until it yields or ends, so a `pcall` cannot
//!   swallow it. The seconds are the work clock's (what the VM's instructions, calls and allocations and the engine calls a
//!   script makes cost Studio: cost.rs), not the virtual clock's, so the timeout fires with `R_ENGINE_FROZEN_CLOCK=1` too and does
//!   not depend on how busy the machine is; the run thread's own CPU time past [`HOST_BACKSTOP`] times the limit also fires it
//!   (work the clock does not count: natively compiled code, the engine's own Luau), and so does wall time past a run's
//!   wall-clock cap. Roblox goes on after a timeout; a run stops after [`DEFAULT_STOP_AFTER`] of them
//!   ([`ScriptTimeout::stopped`]: every script safepoint raises, the frame loop ends the run, exit [`EXIT_SCRIPT_TIMEOUTS`]),
//!   because a script that never yields is usually resumed again each frame.
//! - [`cap_run`]: a wall-clock cap per process, from `--seconds` with a generous margin; r-engine exits with [`EXIT_CAP`].
//! - [`watch_parent`]: r-engine exits with [`EXIT_ORPHANED`] when the process that started it is gone.
//!
//! The timeout costs little while scripts yield: the engine bumps an atomic epoch when a top-level resumption begins and
//! ends ([`enter`], from `scheduler::resume`) and copies the VM's work counters as the resumption begins, and a watchdog
//! thread that finds one resumption still running after a tick (0.1 s of host time, less for a limit under 0.8 s: [`tick`])
//! installs the VM's interrupt (Luau's REPL sets it from a signal handler the same way); an engine charge of an eighth of the
//! limit or more arms it at once ([`ScriptTimeout::charged`]), and under a limit below [`SHORT_LIMIT`] each resumption is armed as
//! it begins ([`begin`]), so no such timeout waits for the watchdog thread to get a CPU. The interrupt counts the resumption's whole work, from that
//! copy on (the work before the watchdog came too: a long call at its start, or the script work before one), and removes
//! itself once the resumption is over. It looks at the work clock at the first safepoint after the arming, at every
//! [`LOOK_STEPS`]th script call or loop step, and at the first safepoint after a call whose size work or engine charges passed
//! a multiple of [`LOOK_UNITS`] or [`LOOK_ENGINE`]: all counted by the VM and the engine alike in every run, so a timeout fires
//! at the same safepoint in every run of a script, with a profile's interrupt or without, once its resumption has run past
//! the limit (never before), and a single call that takes the resumption past it is followed by the timeout at the next
//! safepoint, as a client's script that ran too long in one call is (Studio 0.747). Every [`HOST_LOOK_EVERY`]th
//! safepoint looks at host time alone, for natively compiled code, which moves no counts. Host time is the thread's CPU time
//! ([`thread_cpu_seconds`]), not the wall clock's: a thread that waits for a CPU while other processes run (a CI runner's 4
//! CPUs shared by 20 busy threads) does no work in that time, and a backstop on wall time cut 0.25 s busy jobs of the
//! parity probe `timeout_points` under a 0.3 s limit that the work clock lets finish (6 x 0.3 s of wall time passed first).

use std::{
    cell::Cell,
    rc::Rc,
    ffi::{CStr, c_int},
    sync::{
        Arc, Mutex, OnceLock, Weak,
        atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use crate::luau::ffi::{lua_Callbacks, lua_State};


/// The error a script gets when its resumption runs past the timeout without yielding (a playing client's and a server's text,
/// Roblox 0.747, ScriptContext:SetTimeout: tools/parity/probes/timeout_points.luau)
pub const TIMEOUT_MESSAGE: &str = "Script timeout: exhausted allowed execution time";

/// The error a resumption gets when its resumption point ([`point`]) runs past the timeout while the resumption itself has not
/// (the same sessions: the second of two deferred threads of 0.3 s each under a 0.5 s limit)
pub const POINT_TIMEOUT_MESSAGE: &str = "Script timeout: exhausted allowed execution time for the current resumption point";

/// r-engine's default limit, in seconds: Studio's default Script Timeout Length (Studio settings, Roblox's documentation). A playing
/// client and a server set none (Roblox 0.747, which loads no Studio settings: a deferred thread busy for 12 s ran to its end on
/// both, tools/parity/probes/timeout_points.luau notes); r-engine keeps this one as its guard against a script that never yields
/// (`--script-timeout 0` turns it off)
pub const DEFAULT_SCRIPT_TIMEOUT: f64 = 10.0;

/// Host time that fires the timeout as well, in multiples of the limit: a loop the work clock prices below its host cost
/// still ends (a mutated effect script rebuilt NumberSequences at ~10 host seconds a work second; natively compiled code).
/// It is the run thread's CPU time ([`thread_cpu_seconds`]), so time the thread waits for a CPU on a busy machine never counts.
pub const HOST_BACKSTOP: f64 = 6.0;

/// The exit code of a run that reached its wall-clock cap (GNU timeout's)
pub const EXIT_CAP: i32 = 124;

/// The exit code of a run whose parent process is gone
pub const EXIT_ORPHANED: i32 = 125;

/// The exit code of a run stopped by its script timeouts ([`DEFAULT_STOP_AFTER`])
pub const EXIT_SCRIPT_TIMEOUTS: i32 = 126;

/// Script timeouts after which the run stops. Roblox goes on after one, and r-engine does too, but a script that never yields
/// is usually resumed again (a frame's handler, a pooled runner): each further one costs the full limit, so one mutated
/// script ran 10 s of every frame and its 80 s scene would have taken hours.
pub const DEFAULT_STOP_AFTER: u32 = 3;

/// How often the watchdog thread looks at the running resumptions (a shorter limit's [`tick`] is shorter)
#[doc(hidden)]
pub const TICK: f64 = 0.1;

/// The shortest tick: a limit of a few milliseconds still lets the thread sleep
const MIN_TICK: f64 = 0.005;

/// A VM's tick, in host seconds, for its `limit`: [`TICK`], or an eighth of a shorter limit, down to [`MIN_TICK`]. The watchdog arms
/// a resumption that has run a tick, so a short limit's is armed within a quarter of the limit in host time, before a call that
/// charges the whole limit ends.
fn tick_of(limit: f64) -> f64 {
    (limit / 8.0).clamp(MIN_TICK, TICK)
}

/// Below this limit, in seconds, each resumption is armed as it begins ([`begin`]): a script can run through a short limit in less host
/// time than the watchdog thread takes to find it running twice, more so while that thread waits for a CPU, and its timeout
/// was then lost (the parity probe `timeout_points`, 0.3 s, printed "done" for a thread a client cuts, on a machine busy with
/// builds)
#[doc(hidden)]
pub const SHORT_LIMIT: f64 = 8.0 * TICK;

/// A charge of the engine's of at least this share of the limit arms the running resumption's timeout at once ([`ScriptTimeout::charged`]),
/// so the resumption's next safepoint weighs it however briefly the call ran in host time
#[doc(hidden)]
pub const ARM_SHARE: f64 = 1.0 / 8.0;

/// Luau's CALL, JUMPBACK, FORNLOOP and FORGLOOP: one of them begins every call and ends every turn of a loop. The VM counts them
/// for scripts (`VmCounters::ops`, `nativeops`), the same in every run, so they time the check's regular looks
const STEP_OPS: [usize; 4] = [21, 24, 57, 58];

/// Script steps ([`STEP_OPS`]) between two regular looks at a long resumption (its work clock, whether it has ended)
#[doc(hidden)]
pub const LOOK_STEPS: u64 = 1024;

/// The check also looks at the first safepoint after a call once the counts of a call's size work (elements, bytes, steps,
/// objects: [`size_units`]) pass a multiple of this, so a long library call (a sort of millions) is followed by a look
const LOOK_UNITS: u64 = 65536;

/// The same for the engine calls' charges, in seconds of the work clock
#[doc(hidden)]
pub const LOOK_ENGINE: f64 = 1e-4;

/// Safepoints between two looks at host time alone ([`HOST_BACKSTOP`]) and at whether the resumption has ended: natively compiled
/// code moves no step counts (the VM counts no instructions there, nor does the work clock charge them), yet a loop of it must
/// end by host time. These looks weigh no work, so where a timeout of the work clock falls stays the counts' to say.
const HOST_LOOK_EVERY: u32 = 1024;

/// The timeout's state for one VM, shared by its thread and the watchdog thread.
pub struct Watch {
    /// This watch among all the process has made (a later VM's callbacks and Arc may reuse an earlier one's addresses)
    #[doc(hidden)]
    pub serial: u64,
    /// Odd while the engine is inside a top-level resumption: bumped when one begins and when it ends
    #[doc(hidden)]
    pub epoch: AtomicU64,
    /// Nested resumptions inside the current top-level one (the VM's thread only)
    #[doc(hidden)]
    pub depth: AtomicU32,
    /// The epoch of the resumption the watchdog found running long (0: none)
    #[doc(hidden)]
    pub due: AtomicU64,
    /// Each arming makes this VM weigh its work at its next safepoint, even when armed again for the same epoch.
    #[doc(hidden)]
    pub armings: Arc<AtomicU64>,
    /// Bumped when the first resumption of a resumption point begins and when the point closes ([`point`]): odd while one runs
    #[doc(hidden)]
    pub point_epoch: AtomicU64,
    /// Resumption points open (the VM's thread only; one opened inside another counts with the outermost)
    #[doc(hidden)]
    pub point_depth: AtomicU32,
    /// The point epoch the watchdog armed a resumption of: each later resumption of that point is armed as it begins
    #[doc(hidden)]
    pub point_armed: AtomicU64,
    /// The VM's callbacks (`lua_callbacks`), null once the VM is about to go: the watchdog writes their interrupt
    #[doc(hidden)]
    pub callbacks: AtomicPtr<lua_Callbacks>,
    /// Serializes writes of the interrupt slot
    #[doc(hidden)]
    pub slot: Mutex<()>,
    /// Seconds of the work clock a resumption may run without yielding (0.0 disables work-clock timeouts)
    #[doc(hidden)]
    pub limit: f64,
    /// The thread's CPU time that fires the timeout too, in multiples of the limit ([`HOST_BACKSTOP`])
    #[doc(hidden)]
    pub backstop: f64,
    /// Wall time that fires it too, in seconds: the run's wall-clock cap (infinite: none)
    #[doc(hidden)]
    pub wall_cap: f64,
    /// The run's wall-clock deadline across all its resumptions and frames, as nanoseconds after [`deadline_base`] plus one
    /// (0: none now). Set from the run's start ([`ScriptTimeout::run_started`]), not from the VM's install: a prepared run
    /// parks before its job comes ([`ScriptTimeout::run_parked`]) and gets the job's whole cap when it goes on, and a VM
    /// no run steps (a test's) has none, so its cap fires as a timeout of the resumption that outlasts it, as before.
    #[doc(hidden)]
    pub wall_deadline: AtomicU64,
    /// True once `wall_deadline` fired (so the run exits with [`EXIT_CAP`])
    #[doc(hidden)]
    pub wall_exceeded: AtomicBool,
    /// True once a per-run output byte cap was exceeded (batch isolation)
    #[doc(hidden)]
    pub output_capped: AtomicBool,
    /// Script timeouts after which the process exits (0: never)
    #[doc(hidden)]
    pub stop_after: u32,
    /// Script timeouts so far
    #[doc(hidden)]
    pub timeouts: AtomicU32,
    /// Those of them host time fired alone ([`HOST_BACKSTOP`]: the work clock had not reached the limit), which a profile that
    /// slows the run makes likelier: its passes are compared by them
    #[doc(hidden)]
    pub host_timeouts: AtomicU32,
    /// The run stops: `stop_after` timeouts happened ([`ScriptTimeout::stopped`])
    #[doc(hidden)]
    pub stopped: AtomicBool,
    /// Whether this VM's check currently looks at every safepoint (its thread only, counted in [`EAGER_COUNT`])
    #[doc(hidden)]
    pub eager: AtomicBool,
    /// Where the last of them ran
    #[doc(hidden)]
    pub last: Mutex<String>,
}

#[doc(hidden)]
pub struct Registry {
    #[doc(hidden)]
    pub watches: Vec<Weak<Watch>>,
    /// The watchdog thread, once started (a new VM wakes it: its limit may shorten the tick)
    #[doc(hidden)]
    pub thread: Option<std::thread::Thread>,
}

#[doc(hidden)]
pub static REGISTRY: Mutex<Registry> = Mutex::new(Registry { watches: Vec::new(), thread: None });

/// The next watch's serial
#[doc(hidden)]
pub static SERIALS: AtomicU64 = AtomicU64::new(1);

/// Whether the watchdog has armed any VM's timeout yet: until then a profile's interrupt skips the check at once
static ARMED: AtomicBool = AtomicBool::new(false);

/// What the interrupt measured of the resumption it times (the VM's thread)
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Timing {
    /// The watch and the resumption it times (a later VM on this thread counts its epochs from 0 again)
    #[doc(hidden)]
    pub serial: u64,
    #[doc(hidden)]
    pub epoch: u64,
    #[doc(hidden)]
    pub work: f64,
    /// The wall clock and the thread's CPU seconds ([`thread_cpu_seconds`]) at the first look
    #[doc(hidden)]
    pub host: Option<Instant>,
    #[doc(hidden)]
    pub cpu: f64,
    /// The resumption has had its timeout (later raises are the same timeout's)
    #[doc(hidden)]
    pub raised: bool,
    /// The work its resumption point began with, when it runs in one ([`point`])
    #[doc(hidden)]
    pub point: Option<f64>,
    /// The timeout it had is its point's ([`POINT_TIMEOUT_MESSAGE`])
    #[doc(hidden)]
    pub by_point: bool,
}

/// Where the check's looks stood at the last safepoint it saw ([`look_due`]): the VM's counters it read (their address) and,
/// counted from them, the multiples of [`LOOK_STEPS`], [`LOOK_UNITS`] and [`LOOK_ENGINE`] reached, the C and engine calls made
/// (the size and engine counts are read again only after a call), and this VM's armings
#[doc(hidden)]
pub struct Looked {
    counters: usize,
    steps: u64,
    calls: u64,
    units: u64,
    #[doc(hidden)]
    pub engine: u64,
    armings: u64,
    /// Keep the cells while the check reads them, even if the VM's entry goes away.
    cells: Option<LookCells>,
}

/// Cached together so each safepoint can see this VM's armings without looking up or keeping its watch alive.
struct LookCells {
    work: Rc<Cell<f64>>,
    drained: Rc<Cell<f64>>,
    armings: Arc<AtomicU64>,
}

impl Looked {
    const NONE: Looked = Looked { counters: 0, steps: 0, calls: 0, units: 0, engine: 0, armings: 0, cells: None };

    /// The next look reads its VM's counters and cells afresh ([`ScriptTimeout::install`], [`ScriptTimeout::detach`])
    #[doc(hidden)]
    pub fn forget_vm() {
        LOOKED.with(|looked| {
            let mut looked = looked.borrow_mut();
            looked.counters = 0;
            looked.cells = None;
        });
    }
}

thread_local! {
    /// Safepoints the check has seen on this thread ([`HOST_LOOK_EVERY`])
    static SAFEPOINTS: Cell<u32> = const { Cell::new(0) };
    pub static TIMING: Cell<Timing> = const { Cell::new(Timing { serial: 0, epoch: 0, work: 0.0, host: None, cpu: 0.0, raised: false, point: None, by_point: false }) };
    pub static LOOKED: std::cell::RefCell<Looked> = const { std::cell::RefCell::new(Looked::NONE) };
    /// How many VMs on this thread want the check to look at every safepoint (a timeout is due, or a run stops)
    pub static EAGER_COUNT: Cell<u32> = const { Cell::new(0) };
    /// This thread's VMs with a timeout, for the interrupt (one or two: a service worker holds a prepared run beside the one
    /// it runs)
    pub static WATCHES: std::cell::RefCell<Vec<Local>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Updates whether `watch` looks at every safepoint and keeps this thread's [`EAGER_COUNT`] balanced
/// so installing, disarming or detaching another VM on the same thread never clears this VM's eager flag.
#[inline]
#[doc(hidden)]
pub fn set_eager(watch: &Watch, on: bool) {
    if watch.eager.swap(on, Ordering::Relaxed) != on {
        EAGER_COUNT.with(|count| {
            let current = count.get();
            count.set(if on { current.saturating_add(1) } else { current.saturating_sub(1) });
        });
    }
}

/// A VM's timeout on its own thread: its callbacks (the key), its watch and its scheduler's work clock cells
#[doc(hidden)]
pub struct Local {
    #[doc(hidden)]
    pub callbacks: usize,
    /// The watch's serial ([`enter`] finds its VM's by it)
    #[doc(hidden)]
    pub serial: u64,
    #[doc(hidden)]
    pub watch: Weak<Watch>,
    /// What the engine calls charged since the last clock read, and what clock reads took out of it so far (Scheduler's
    /// `work` and `work_drained`)
    #[doc(hidden)]
    pub work: Rc<Cell<f64>>,
    #[doc(hidden)]
    pub drained: Rc<Cell<f64>>,
    /// The VM's work counters (`lua_workcounters`: they live as long as the VM, which [`ScriptTimeout::detach`] outlives)
    #[doc(hidden)]
    pub counters: *const crate::cost::VmCounters,
    /// The work the current outermost resumption began with
    #[doc(hidden)]
    pub start: Start,
    /// The work the running resumption point began with (its first resumption's), priced at its first look
    #[doc(hidden)]
    pub point: PointStart,
}

/// The work a resumption point began with: the point epoch, its first resumption's [`Start`] copied, its price once looked at,
/// and whether a timeout of the point was counted ([`ScriptTimeout::timeouts`] counts a point once)
#[doc(hidden)]
pub struct PointStart {
    #[doc(hidden)]
    pub epoch: u64,
    #[doc(hidden)]
    pub engine: f64,
    #[doc(hidden)]
    pub counters: crate::cost::KeptCounters,
    #[doc(hidden)]
    pub priced: Option<f64>,
    #[doc(hidden)]
    pub counted: bool,
}

/// The work a resumption began with ([`enter`]): its epoch, the engine calls' charges so far and what the VM's counters
/// were (the part of them their price reads: cost.rs `KeptCounters`), priced only when the resumption runs long enough for
/// the watchdog ([`start_work`])
#[doc(hidden)]
pub struct Start {
    #[doc(hidden)]
    pub epoch: u64,
    #[doc(hidden)]
    pub engine: f64,
    #[doc(hidden)]
    pub counters: crate::cost::KeptCounters,
    /// The resumption began its resumption point: the counters it began with are the point's ([`PointStart::counters`]), kept
    /// once for both
    #[doc(hidden)]
    pub with_point: bool,
}

/// The instant the runs' wall-clock deadlines are counted from ([`Watch::wall_deadline`])
#[doc(hidden)]
pub fn deadline_base() -> Instant {
    static BASE: OnceLock<Instant> = OnceLock::new();
    *BASE.get_or_init(Instant::now)
}

impl Watch {
    /// The run's wall-clock deadline, when one runs now
    #[inline]
    #[doc(hidden)]
    pub fn deadline(&self) -> Option<Instant> {
        match self.wall_deadline.load(Ordering::Acquire) {
            0 => None,
            nanos => Some(deadline_base() + Duration::from_nanos(nanos - 1)),
        }
    }
}

/// A resumption is running while this lives ([`enter`]). It points at the watch the scheduler holds, which outlives
/// every resumption of its VM.
pub struct Entered(#[doc(hidden)] pub *const Watch);

/// Keeps the work the outermost resumption `epoch` of `watch` begins with: the engine calls' charges so far and what the VM's
/// counters are, as much of them as their price reads (cost.rs `KeptCounters`: 1.9 KB of their 6.2 KB; pricing them is the
/// watchdog's, for the few resumptions that run long). The first resumption of a resumption point begins the point too
/// ([`point`]: its work is the point's start, kept once for both), and a later one of
/// a point the watchdog armed is armed at once, so its first safepoint weighs the point's work. Under a limit below
/// [`SHORT_LIMIT`] every resumption is armed here.
#[doc(hidden)]
pub fn begin(watch: &Watch, epoch: u64) {
    let mut point = 0;
    if watch.point_depth.load(Ordering::Relaxed) > 0 {
        point = watch.point_epoch.load(Ordering::Relaxed);
        if point % 2 == 0 {
            point += 1;
            watch.point_epoch.store(point, Ordering::Release);
        }
    }
    WATCHES.with(|watches| {
        let Ok(mut watches) = watches.try_borrow_mut() else { return };
        if let Some(local) = watches.iter_mut().find(|local| local.serial == watch.serial) {
            local.start.epoch = epoch;
            local.start.engine = local.work.get() + local.drained.get();
            // (the VM's own thread: nothing else writes its counters)
            let live = unsafe { &*local.counters };
            let Local { start, point: begun, .. } = local;
            start.with_point = point != 0 && begun.epoch != point;
            if start.with_point {
                begun.epoch = point;
                begun.engine = start.engine;
                begun.counters.keep(live);
                begun.priced = None;
                begun.counted = false;
            } else {
                start.counters.keep(live);
            }
        }
    });
    let short = watch.limit > 0.0 && watch.limit < SHORT_LIMIT;
    let of_armed_point = point != 0 && watch.point_armed.load(Ordering::Acquire) == point;
    if (short || of_armed_point) && watch.due.load(Ordering::Acquire) != epoch {
        arm(watch, epoch);
    }
}

/// A resumption point is open while this lives ([`point`])
pub struct Point(#[doc(hidden)] pub Option<Arc<Watch>>);

impl Drop for Point {
    #[inline]
    fn drop(&mut self) {
        if let Some(watch) = &self.0 {
            if watch.point_depth.fetch_sub(1, Ordering::Relaxed) == 1 {
                let point = watch.point_epoch.load(Ordering::Relaxed);
                if point % 2 == 1 {
                    watch.point_epoch.store(point + 1, Ordering::Release);
                }
            }
        }
    }
}

/// The work clock at the start of the running resumption point `point` (an odd point epoch) of the VM with these `callbacks`,
/// priced once a point
fn point_work(callbacks: usize, point: u64) -> Option<f64> {
    if point % 2 == 0 {
        return None;
    }
    WATCHES.with(|watches| {
        let mut watches = watches.try_borrow_mut().ok()?;
        let local = watches.iter_mut().find(|local| local.callbacks == callbacks)?;
        let begun = &mut local.point;
        if begun.epoch != point {
            return None;
        }
        if begun.priced.is_none() {
            begun.priced = Some(begun.engine + begun.counters.seconds());
        }
        begun.priced
    })
}

/// Whether the timeout of the resumption point `point` is the point's first (its later resumptions raise it too: counted once)
fn first_of_point(callbacks: usize, point: u64) -> bool {
    WATCHES.with(|watches| {
        let Ok(mut watches) = watches.try_borrow_mut() else { return true };
        let Some(local) = watches.iter_mut().find(|local| local.callbacks == callbacks) else { return true };
        if local.point.epoch != point {
            return true;
        }
        !std::mem::replace(&mut local.point.counted, true)
    })
}

/// The work clock at the start of the outermost resumption `epoch` of the VM with these `callbacks`, when [`begin`] kept it
fn start_work(callbacks: usize, epoch: u64) -> Option<f64> {
    WATCHES.with(|watches| {
        let watches = watches.try_borrow().ok()?;
        let local = watches.iter().find(|local| local.callbacks == callbacks)?;
        // (a resumption that began its point reads the point's counters: the two began as one)
        let counters = if local.start.with_point { &local.point.counters } else { &local.start.counters };
        (local.start.epoch == epoch).then(|| local.start.engine + counters.seconds())
    })
}

/// Whether the resumption of `epoch`, the running one, or its resumption point is past `watch`'s limit, as [`check`] weighs it
#[doc(hidden)]
pub fn over(watch: &Watch, epoch: u64) -> bool {
    let timing = TIMING.with(Cell::get);
    let timed = timing.epoch == epoch && timing.serial == watch.serial;
    if timed && (timing.raised || timing.host.is_some_and(|host| over_host(watch, host.elapsed().as_secs_f64(), timing.cpu))) {
        return true;
    }
    let found = WATCHES.with(|watches| {
        let watches = watches.try_borrow().ok()?;
        let local = watches.iter().find(|local| local.serial == watch.serial)?;
        // (the VM's own thread: nothing else writes its counters)
        let now = local.work.get() + local.drained.get() + crate::cost::luau(unsafe { &*local.counters });
        Some((local.callbacks, now))
    });
    let Some((callbacks, now)) = found else { return false };
    start_work(callbacks, epoch).is_some_and(|start| now - start >= watch.limit)
        || point_work(callbacks, watch.point_epoch.load(Ordering::Acquire)).is_some_and(|point| now - point >= watch.limit)
}

impl Drop for Entered {
    #[inline]
    fn drop(&mut self) {
        if let Some(watch) = unsafe { self.0.as_ref() } {
            if watch.depth.fetch_sub(1, Ordering::Relaxed) == 1 {
                let ended = watch.epoch.fetch_add(1, Ordering::Release);
                let due = watch.due.load(Ordering::Acquire);
                if due != 0 && due <= ended && !watch.stopped.load(Ordering::Relaxed) {
                    disarm_if_stale(watch, due);
                }
            }
        }
    }
}

/// Disarms a timeout interrupt immediately when the long resumption it was armed for ends,
/// so subsequent short resumptions do not keep trapping on every safepoint until a look fires.
#[cold]
#[inline(never)]
fn disarm_if_stale(watch: &Watch, due: u64) {
    set_eager(watch, false);
    let _slot = watch.slot.lock().unwrap_or_else(|poison| poison.into_inner());
    let pointer = watch.callbacks.load(Ordering::Acquire);
    if watch.due.compare_exchange(due, 0, Ordering::AcqRel, Ordering::Relaxed).is_ok() && !pointer.is_null() {
        unsafe { clear_timeout_interrupt(pointer) };
    }
}

/// The interrupt slot as the atomic it is written through (a function pointer or null)
unsafe fn interrupt_slot(callbacks: *mut lua_Callbacks) -> &'static AtomicUsize {
    unsafe { AtomicUsize::from_ptr(std::ptr::addr_of_mut!((*callbacks).interrupt).cast::<usize>()) }
}

/// Removes [`timeout_interrupt`] from the slot when it is there (another interrupt, a profile's or a host's, stays)
#[doc(hidden)]
pub unsafe fn clear_timeout_interrupt(callbacks: *mut lua_Callbacks) {
    let slot = unsafe { interrupt_slot(callbacks) };
    let _ = slot.compare_exchange(timeout_interrupt as *const () as usize, 0, Ordering::AcqRel, Ordering::Relaxed);
}

/// Arms `watch`'s timeout for its resumption `epoch`: the check looks at its next safepoint, from the timeout's own interrupt
/// (installed now unless another, a profile's or a host's, holds the slot: that one calls the check itself)
#[doc(hidden)]
pub fn arm(watch: &Watch, epoch: u64) {
    // (under the slot's lock: the VM's thread disarms under it too, so it never clears a fresh arming)
    let _slot = watch.slot.lock().unwrap_or_else(|poison| poison.into_inner());
    watch.due.store(epoch, Ordering::Release);
    watch.armings.fetch_add(1, Ordering::Release);
    ARMED.store(true, Ordering::Release);
    let callbacks = watch.callbacks.load(Ordering::Acquire);
    if !callbacks.is_null() {
        // (a profile's interrupt, already there, checks `due` itself: luau_profile)
        let slot = unsafe { interrupt_slot(callbacks) };
        let _ = slot.compare_exchange(0, timeout_interrupt as *const () as usize, Ordering::AcqRel, Ordering::Relaxed);
    }
}

/// The watchdog thread: at each [`Rounds::look`] arms the interrupt of a VM whose resumption has run a whole tick of its own
/// ([`tick_of`]). Time-critical (Windows): it sleeps nearly always, and while other processes hold every CPU a thread of the
/// usual priority came so late that a script past its limit went on for twice its work, or to its end.
#[doc(hidden)]
pub fn watchdog() {
    crate::profiler::cpu::time_critical();
    let mut rounds = Rounds::default();
    loop {
        let watches: Vec<Arc<Watch>> = {
            let mut registry = REGISTRY.lock().unwrap_or_else(|poison| poison.into_inner());
            registry.watches.retain(|weak| weak.strong_count() > 0);
            registry.watches.iter().filter_map(Weak::upgrade).collect()
        };
        let sleep = rounds.look(&watches, Instant::now());
        drop(watches);
        // (a new VM unparks it early, so a shorter limit's tick applies at once)
        std::thread::park_timeout(sleep);
    }
}

/// What the watchdog thread saw in its last round
#[derive(Default)]
#[doc(hidden)]
pub struct Rounds {
    /// Each watch's serial, the epoch it was at and when the thread first saw it there
    seen: Vec<(u64, u64, Instant)>,
    /// The same for its resumption points
    seen_points: Vec<(u64, u64, Instant)>,
}

impl Rounds {
    /// One round over `watches` at `now`: arms each whose resumption, or its point, was seen a tick or more ago and still runs;
    /// how long the thread sleeps until the next
    #[doc(hidden)]
    pub fn look(&mut self, watches: &[Arc<Watch>], now: Instant) -> Duration {
        let Rounds { seen, seen_points } = self;
        let mut next = Vec::with_capacity(watches.len());
        let mut next_points = Vec::new();
        for watch in watches {
            let key = watch.serial;
            let epoch = watch.epoch.load(Ordering::Acquire);
            // Independent per-run wall-clock deadline: trips even when limit == 0 or stop_after == 0.
            if let Some(deadline) = watch.deadline()
                && now >= deadline
            {
                watch.wall_exceeded.store(true, Ordering::Release);
                watch.stopped.store(true, Ordering::Release);
                if epoch % 2 == 1 && watch.due.load(Ordering::Acquire) != epoch {
                    arm(watch, epoch);
                }
                next.push((key, epoch, now));
                continue;
            }
            if watch.limit <= 0.0 {
                next.push((key, epoch, now));
                continue;
            }
            let since = seen.iter().find(|(k, e, _)| *k == key && *e == epoch).map_or(now, |(_, _, since)| *since);
            let mut ran = now.duration_since(since).as_secs_f64();
            // a resumption point that ran a tick: its later resumptions are armed as they begin (begin), the running one now
            let point = watch.point_epoch.load(Ordering::Acquire);
            if point % 2 == 1 {
                let point_since = seen_points.iter().find(|(k, e, _)| *k == key && *e == point).map_or(now, |(_, _, since)| *since);
                let point_ran = now.duration_since(point_since).as_secs_f64();
                if point_ran >= tick_of(watch.limit) {
                    watch.point_armed.store(point, Ordering::Release);
                }
                ran = ran.max(point_ran);
                next_points.push((key, point, point_since));
            }
            if epoch % 2 == 1 && ran >= tick_of(watch.limit) && watch.due.load(Ordering::Acquire) != epoch {
                arm(watch, epoch);
            }
            next.push((key, epoch, since));
        }
        *seen = next;
        *seen_points = next_points;
        watches
            .iter()
            .map(|watch| {
                let mut d = if watch.limit > 0.0 { Duration::from_secs_f64(tick_of(watch.limit)) } else { Duration::from_secs_f64(TICK) };
                if let Some(deadline) = watch.deadline() {
                    let rem = deadline.saturating_duration_since(now);
                    d = d.min(rem.max(Duration::from_secs_f64(MIN_TICK)));
                }
                d
            })
            .fold(Duration::from_secs_f64(TICK), Duration::min)
    }
}

#[inline(never)]
#[doc(hidden)]
pub unsafe extern "C-unwind" fn timeout_interrupt(state: *mut lua_State, gc: c_int) {
    // never raise from a GC interrupt (as the host and r-interface's cancellation interrupt)
    if gc >= 0 {
        return;
    }
    unsafe { check(state) }
}

/// The timeout's check at a safepoint of `state` (the timeout's own interrupt, or a profile's that holds the slot):
/// raises [`TIMEOUT_MESSAGE`] when the resumption the watchdog armed it for has run past the limit.
///
/// # Safety
/// `state` is the running thread of a VM, called from its interrupt at a non-GC safepoint.
#[inline]
pub unsafe fn check(state: *mut lua_State) {
    if !ARMED.load(Ordering::Relaxed) {
        return;
    }
    // every safepoint of an armed VM comes here (an empty loop's every step): only the ones look_due names look further,
    // unless a timeout is due and waits for a script frame (a loop's period can keep every looked-at safepoint in the
    // engine's Luau)
    let looked = if EAGER_COUNT.with(Cell::get) != 0 {
        None
    } else {
        match unsafe { look_due(state) } {
            Some(full) => Some(full),
            None => return,
        }
    };
    let callbacks = unsafe { crate::luau::ffi::lua_callbacks(state) } as usize;
    let found = WATCHES.with(|watches| {
        let watches = watches.borrow();
        let local = watches.iter().find(|local| local.callbacks == callbacks)?;
        Some((local.watch.upgrade()?, local.work.clone(), local.drained.clone()))
    });
    let Some((watch, charged, drained)) = found else {
        return;
    };
    // the work clock so far: the VM's own work and what the engine calls charged (cost.rs)
    let work = |state| work(state) + charged.get() + drained.get();
    let past_deadline = watch.deadline().is_some_and(|deadline| Instant::now() >= deadline);
    if watch.stopped.load(Ordering::Relaxed) || past_deadline {
        if past_deadline {
            watch.wall_exceeded.store(true, Ordering::Release);
            watch.stopped.store(true, Ordering::Release);
        }
        // the run stops: every script safepoint raises until the frame loop ends it (record/run.rs)
        set_eager(&watch, true);
        if !in_engine_luau(state) {
            drop(watch);
            unsafe { raise(state, false) }
        }
        return;
    }
    if watch.limit <= 0.0 {
        return;
    }
    let due = watch.due.load(Ordering::Acquire);
    if due == 0 {
        set_eager(&watch, false);
        return;
    }
    if watch.epoch.load(Ordering::Acquire) != due {
        // the resumption it was armed for has ended: back to no interrupt
        disarm_if_stale(&watch, due);
        return;
    }
    let full = if watch.eager.load(Ordering::Relaxed) {
        true
    } else if let Some(full) = looked {
        full
    } else {
        match unsafe { look_due(state) } {
            Some(full) => full,
            None => return,
        }
    };
    let mut timing = TIMING.with(Cell::get);
    if timing.epoch != due || timing.serial != watch.serial {
        // the first look at this resumption: its work counts from its start (enter), the calls before the watchdog came too,
        // and is weighed at once (a long call at its start is followed by the timeout at the first safepoint after it)
        let start = start_work(callbacks, due).unwrap_or_else(|| work(state));
        let point = point_work(callbacks, watch.point_epoch.load(Ordering::Acquire));
        timing = Timing { serial: watch.serial, epoch: due, work: start, host: Some(Instant::now()), cpu: thread_cpu_seconds().unwrap_or(0.0), raised: false, point, by_point: false };
        TIMING.with(|cell| cell.set(timing));
        // (an earlier resumption's timeout, due or raised, left the check looking at every safepoint)
        set_eager(&watch, false);
    }
    let mut by_host = false;
    if !timing.raised {
        // (the resumption's own work first: one that ran the limit itself gets the plain message, as a point's first one does)
        let now = if full { Some(work(state)) } else { None };
        let over_work = now.is_some_and(|now| now - timing.work >= watch.limit);
        let over_point = !over_work && now.is_some_and(|now| timing.point.is_some_and(|point| now - point >= watch.limit));
        let over_host = timing.host.is_some_and(|host| over_host(&watch, host.elapsed().as_secs_f64(), timing.cpu));
        if !(over_work || over_point || over_host) {
            return;
        }
        by_host = !over_work && !over_point;
        timing.by_point = over_point;
    }
    // due (or raised already and still running: a pcall caught it): raised at the first safepoint in a script's own code
    set_eager(&watch, true);
    if in_engine_luau(state) {
        return;
    }
    if !timing.raised {
        TIMING.with(|cell| cell.set(Timing { raised: true, ..timing }));
        // (a resumption point's later resumptions raise its timeout too: counted once)
        if !timing.by_point || first_of_point(callbacks, watch.point_epoch.load(Ordering::Acquire)) {
            let count = watch.timeouts.fetch_add(1, Ordering::Relaxed) + 1;
            if by_host {
                watch.host_timeouts.fetch_add(1, Ordering::Relaxed);
            }
            let place = script_stack(state);
            crate::output::diagnostic(&format!("r-engine: script timeout {count} at {place}"));
            if watch.stop_after > 0 && count >= watch.stop_after {
                *watch.last.lock().unwrap_or_else(|poison| poison.into_inner()) = place;
                watch.stopped.store(true, Ordering::Relaxed);
            }
        }
    }
    drop(watch);
    unsafe { raise(state, timing.by_point) }
}

/// Whether the check looks at this safepoint of `state`: `Some(true)` to weigh the work clock, at the first safepoint after the
/// watchdog armed this VM, one where the script's calls and loop steps ([`STEP_OPS`]) reach a multiple of [`LOOK_STEPS`], or
/// the first after a C or engine call that took the size work ([`size_units`]) or the engine calls' charges past a multiple of
/// [`LOOK_UNITS`] or [`LOOK_ENGINE`]; `Some(false)` at every [`HOST_LOOK_EVERY`]th safepoint, for host time alone. The counts are
/// the VM's and the engine's, the same in every run of a script and with or without a profile's interrupt, so the work clock is
/// weighed at the same safepoints; a long call is followed by a look.
///
/// # Safety
/// As [`check`].
#[inline]
#[doc(hidden)]
pub unsafe fn look_due(state: *mut lua_State) -> Option<bool> {
    let seen = SAFEPOINTS.with(|seen| {
        let count = seen.get().wrapping_add(1);
        seen.set(count);
        count
    });
    let counters = unsafe { &*crate::cost::lua_workcounters(state) };
    let key = counters as *const crate::cost::VmCounters as usize;
    let steps = STEP_OPS.iter().fold(0u64, |sum, &op| sum.wrapping_add(counters.ops[op]).wrapping_add(counters.nativeops[op])) / LOOK_STEPS;
    let calls = counters.ccalls.wrapping_add(counters.tmcalls).wrapping_add(counters.hostcalls);
    let look = LOOKED.with(|looked| {
        let mut looked = looked.borrow_mut();
        let fresh = looked.counters != key;
        if fresh {
            looked.counters = key;
            looked.cells = look_cells(state);
        }
        let armings = looked.cells.as_ref().map_or(0, |cells| cells.armings.load(Ordering::Acquire));
        let mut look = fresh || looked.armings != armings || looked.steps != steps;
        if fresh || calls != looked.calls {
            let units = size_units(counters) / LOOK_UNITS;
            let engine = looked.cells.as_ref().map_or(0, |cells| ((cells.work.get() + cells.drained.get()) / LOOK_ENGINE) as u64);
            look |= units != looked.units || engine != looked.engine;
            looked.units = units;
            looked.engine = engine;
        }
        looked.steps = steps;
        looked.calls = calls;
        looked.armings = armings;
        look
    });
    if look {
        Some(true)
    } else {
        seen.is_multiple_of(HOST_LOOK_EVERY).then_some(false)
    }
}

/// What a script's work did besides its instructions, in the VM's own counts summed as they come (elements, bytes, pattern
/// steps, objects, nanoseconds of native datatype work): a library call that runs long moves them by its input's size
fn size_units(c: &crate::cost::VmCounters) -> u64 {
    let scalars = [
        c.allocated, c.objects, c.stored, c.rehashed, c.hostnanos as u64, c.numtostr, c.sortcompares, c.sortcalls, c.createitems, c.cloneitems,
        c.concatitems, c.splitparts, c.formats, c.formatspecs, c.newstrings,
    ];
    let special = &c.hostops[crate::cost::FIRST_SPECIAL_SLOT..];
    scalars.iter().chain(special).fold(0u64, |sum, &count| sum.wrapping_add(count))
}

/// The charge cells and arming count of the VM with `state`'s callbacks, when it has a timeout on this thread
fn look_cells(state: *mut lua_State) -> Option<LookCells> {
    let callbacks = unsafe { crate::luau::ffi::lua_callbacks(state) } as usize;
    WATCHES.with(|watches| {
        let watches = watches.try_borrow().ok()?;
        let local = watches.iter().find(|local| local.callbacks == callbacks)?;
        Some(LookCells { work: local.work.clone(), drained: local.drained.clone(), armings: local.watch.upgrade()?.armings.clone() })
    })
}

/// Where `state` runs, innermost first: `name chunk:line` for up to 6 Luau frames
fn script_stack(state: *mut lua_State) -> String {
    let mut frames = Vec::new();
    unsafe {
        let mut debug: crate::luau::ffi::lua_Debug = std::mem::zeroed();
        let mut level = 0;
        while frames.len() < 6 && level < 64 && crate::luau::ffi::lua_getinfo(state, level, c"sln".as_ptr(), &mut debug) != 0 {
            level += 1;
            if debug.currentline < 0 {
                continue;
            }
            let source = if debug.short_src.is_null() { "?".into() } else { CStr::from_ptr(debug.short_src).to_string_lossy() };
            let name = if debug.name.is_null() { "anonymous".into() } else { CStr::from_ptr(debug.name).to_string_lossy() };
            frames.push(format!("{name} {source}:{}", debug.currentline));
        }
    }
    frames.join(" < ")
}

/// What the VM's own script work has cost so far, in Studio seconds (cost.rs `luau`)
fn work(state: *mut lua_State) -> f64 {
    unsafe { crate::cost::luau(&*crate::cost::lua_workcounters(state)) }
}

/// The VM's thread waited `waited` for something outside the run (Context.HostCall, hostcall.rs), inside the resumption it runs:
/// a wait is no script work, so the resumption's host-time looks ([`over_host`]: the wall clock where the thread's CPU time cannot
/// be read, the resumption's wall-clock cap) count from that much later. The thread's CPU time did not move while it waited, and
/// the run's wall-clock deadline ([`ScriptTimeout::wall_deadline`]) counts the wait as it counts all of the run's time.
#[doc(hidden)]
pub fn waited(waited: Duration) {
    TIMING.with(|cell| {
        let mut timing = cell.get();
        if let Some(host) = timing.host {
            timing.host = Some(host + waited);
            cell.set(timing);
        }
    });
}

/// Whether host time fires `watch`'s timeout, `wall` seconds after the check's first look, when the thread had `cpu` seconds of
/// CPU time: the thread's CPU time since then past [`HOST_BACKSTOP`] times the limit (read only once the wall clock is that far:
/// a thread runs no longer than the wall clock, and the read is a system call), or the wall clock past the run's cap. Where the
/// thread's CPU time cannot be read, the wall clock stands in for it.
fn over_host(watch: &Watch, wall: f64, cpu: f64) -> bool {
    host_over(watch.limit * watch.backstop, watch.wall_cap, wall, || thread_cpu_seconds().map(|now| now - cpu))
}

/// [`over_host`]'s rule on given clocks: `wall` seconds since the first look past the resumption's cap, or past `backstop` with the
/// thread's CPU seconds since then (`spent`, read only then; `None` where it cannot be read: the wall clock stands in) past it too
#[doc(hidden)]
pub fn host_over(backstop: f64, wall_cap: f64, wall: f64, spent: impl FnOnce() -> Option<f64>) -> bool {
    wall >= wall_cap || (wall >= backstop && spent().is_none_or(|spent| spent >= backstop))
}

/// What a wait outside the run gives back to the host-time looks ([`waited`]): the time its thread was blocked (`blocked`: waiting
/// for its turn, in the dial, inside the socket's reads and writes: hostcall.rs `Called::blocked`) less the thread's CPU time over
/// the whole call where it can be read (`cpu`), so the work the call did itself (copying bytes, growing the reply, the calls into
/// the system) is never given back; where it cannot be read, the blocked time alone, which leaves the work between those calls out
#[doc(hidden)]
pub fn refund(blocked: Duration, cpu: Option<f64>) -> Duration {
    match cpu.filter(|cpu| cpu.is_finite() && *cpu > 0.0) {
        Some(cpu) => blocked.saturating_sub(Duration::from_secs_f64(cpu)),
        None => blocked,
    }
}

/// The calling thread's CPU time so far, user and kernel, in seconds (Windows: GetThreadTimes, counted in the system timer's
/// ticks; Linux and macOS: CLOCK_THREAD_CPUTIME_ID); `None` where it cannot be read
pub fn thread_cpu_seconds() -> Option<f64> {
    #[cfg(windows)]
    unsafe {
        unsafe extern "system" {
            fn GetCurrentThread() -> *mut std::ffi::c_void;
            // (FILETIMEs as u64, as profiler/cpu.rs declares GetProcessTimes)
            fn GetThreadTimes(thread: *mut std::ffi::c_void, creation: *mut u64, exit: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
        }
        let (mut creation, mut exit, mut kernel, mut user) = (0u64, 0u64, 0u64, 0u64);
        if GetThreadTimes(GetCurrentThread(), &mut creation, &mut exit, &mut kernel, &mut user) != 0 {
            return Some((kernel + user) as f64 * 1e-7);
        }
        return None;
    }
    #[cfg(all(target_pointer_width = "64", any(target_os = "linux", target_os = "macos")))]
    unsafe {
        #[repr(C)]
        struct Timespec {
            seconds: i64,
            nanoseconds: std::ffi::c_long,
        }
        unsafe extern "C" {
            fn clock_gettime(clock: c_int, time: *mut Timespec) -> c_int;
        }
        #[cfg(target_os = "linux")]
        const CLOCK_THREAD_CPUTIME_ID: c_int = 3;
        #[cfg(target_os = "macos")]
        const CLOCK_THREAD_CPUTIME_ID: c_int = 16;
        let mut time = Timespec { seconds: 0, nanoseconds: 0 };
        if clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut time) == 0 {
            return Some(time.seconds as f64 + time.nanoseconds as f64 * 1e-9);
        }
        return None;
    }
    #[allow(unreachable_code)]
    None
}

/// Whether the running function is the engine's own Luau (in_base.rs engine_chunk): Roblox's timeout never fires inside the engine,
/// so it waits for the script's next safepoint
fn in_engine_luau(state: *mut lua_State) -> bool {
    unsafe {
        let mut debug: crate::luau::ffi::lua_Debug = std::mem::zeroed();
        if crate::luau::ffi::lua_getinfo(state, 0, c"s".as_ptr(), &mut debug) == 0 || debug.source.is_null() {
            return false;
        }
        engine_source(debug.source)
    }
}

/// Whether a chunk's name is the engine's own Luau's.
unsafe fn engine_source(source: *const std::ffi::c_char) -> bool {
    unsafe { CStr::from_ptr(source) }.to_bytes().strip_prefix(b"=").is_some_and(crate::in_base::engine_chunk)
}

/// Raises the timeout's error in `state` ([`POINT_TIMEOUT_MESSAGE`] for its resumption point's), after the position of the running
/// function's caller as luaL_where(1) gives it when that caller is a script's Luau, as a playing client and a server do (Roblox
/// 0.747): a busy loop in a thread's own function raises the message alone, one in a function it called names the calling line
/// (`<chunk>:<line>: Script timeout: ...`; called from that one, its own caller's line), and so does one inside a C function a
/// script called (a backtracking string.find); tools/parity/probes/timeout_points.luau
unsafe fn raise(state: *mut lua_State, by_point: bool) -> ! {
    let message = if by_point { POINT_TIMEOUT_MESSAGE } else { TIMEOUT_MESSAGE };
    unsafe {
        crate::luau::ffi::lua_rawcheckstack(state, 2);
        if caller_is_script(state) {
            crate::luau::ffi::luaL_where(state, 1);
        } else {
            crate::luau::ffi::lua_pushlstring(state, c"".as_ptr(), 0);
        }
        crate::luau::ffi::lua_pushlstring(state, message.as_ptr().cast(), message.len());
        crate::luau::ffi::lua_concat(state, 2);
        crate::luau::ffi::lua_error(state)
    }
}

/// Whether the caller of the running function (level 1) is a script's Luau with a line: not a C function, not the engine's own Luau
fn caller_is_script(state: *mut lua_State) -> bool {
    unsafe {
        let mut debug: crate::luau::ffi::lua_Debug = std::mem::zeroed();
        if crate::luau::ffi::lua_getinfo(state, 1, c"sl".as_ptr(), &mut debug) == 0 || debug.currentline <= 0 || debug.source.is_null() {
            return false;
        }
        !engine_source(debug.source)
    }
}

/// The script timeout a run asked for: `--script-timeout <seconds>`, else `R_ENGINE_SCRIPT_TIMEOUT`, else Studio's default (0
/// turns it off).
pub fn script_timeout_seconds(flag: Option<f64>) -> f64 {
    flag.or_else(|| crate::env_track::var(crate::env_track::Key::R_ENGINE_SCRIPT_TIMEOUT).and_then(|text| text.trim().parse().ok())).unwrap_or(DEFAULT_SCRIPT_TIMEOUT)
}

/// How many script timeouts stop a run: `--max-script-timeouts <n>`, else `R_ENGINE_MAX_SCRIPT_TIMEOUTS`, else
/// [`DEFAULT_STOP_AFTER`] (0: never).
pub fn stop_after(flag: Option<u32>) -> u32 {
    flag.or_else(|| crate::env_track::var(crate::env_track::Key::R_ENGINE_MAX_SCRIPT_TIMEOUTS).and_then(|text| text.trim().parse().ok())).unwrap_or(DEFAULT_STOP_AFTER)
}

/// The CPU-time backstop of a run's script timeout, in multiples of the timeout: `R_ENGINE_HOST_BACKSTOP`, else [`HOST_BACKSTOP`]. With 0 the
/// work clock alone times the scripts: what a run prints then never depends on its host, and its wall-clock cap still ends one
/// that hangs. The parity runs set 0, as their expected lines are a client's: on a virtual machine a thread's CPU time takes in the
/// stretches its host runs something else, and under the 0.3 s limit of the probe `timeout_points` 1.8 s of it can pass before a
/// thread has done its 0.25 s of work.
pub fn host_backstop() -> f64 {
    host_backstop_of(crate::env_track::var(crate::env_track::Key::R_ENGINE_HOST_BACKSTOP).as_deref())
}

#[doc(hidden)]
pub fn host_backstop_of(asked: Option<&str>) -> f64 {
    match asked.and_then(|text| text.trim().parse::<f64>().ok()) {
        Some(0.0) => f64::INFINITY,
        Some(times) if times > 0.0 && times.is_finite() => times,
        _ => HOST_BACKSTOP,
    }
}

/// The default wall-clock cap of a run of `seconds` virtual seconds: 10 minutes for the mount and the harness's setup plus
/// 20 host seconds a virtual second. The heaviest scenes measured run at 0.5-3 host seconds a virtual second.
pub fn default_cap(seconds: f64) -> f64 {
    600.0 + 20.0 * seconds.max(0.0)
}

/// The wall-clock cap a run asked for: `--max-wall-seconds <n>`, else `R_ENGINE_MAX_WALL_SECONDS`, else [`default_cap`] (0 turns
/// it off). Unchecked: what r-engine's commands use is [`checked_cap_seconds`].
pub fn cap_seconds(flag: Option<f64>, seconds: f64) -> f64 {
    flag.or_else(|| crate::env_track::var(crate::env_track::Key::R_ENGINE_MAX_WALL_SECONDS).and_then(|text| text.trim().parse().ok())).unwrap_or_else(|| default_cap(seconds))
}

/// [`cap_seconds`] checked as a cap ([`checked_cap`]): what is not one (a variable that is no text or no number, NaN, a negative or
/// infinite number, one too large for a deadline) is an error naming where it came from, which the command fails with before it runs
/// anything. A variable that is set is never taken for an absent one.
pub fn checked_cap_seconds(flag: Option<f64>, seconds: f64) -> Result<f64, String> {
    if let Some(flag) = flag {
        return checked_cap(flag, "--max-wall-seconds");
    }
    match crate::env_track::var_os(crate::env_track::Key::R_ENGINE_MAX_WALL_SECONDS) {
        Some(value) => match value.into_string() {
            Ok(text) => match text.trim().parse::<f64>() {
                Ok(cap) => checked_cap(cap, "R_ENGINE_MAX_WALL_SECONDS"),
                Err(_) => Err(format!("R_ENGINE_MAX_WALL_SECONDS is {text:?}: not a number of seconds (0 for no cap)")),
            },
            Err(_) => Err("R_ENGINE_MAX_WALL_SECONDS is not text (its value does not decode): a number of seconds expected (0 for no cap)".into()),
        },
        None => checked_cap(default_cap(seconds), "the default wall-clock cap (600 s and 20 s a virtual second of --seconds)"),
    }
}

/// A wall-clock cap of `seconds` as a run takes it: 0 is none (the documented opt-out); else a finite positive number whose
/// deadline the clock can hold, from now. NaN, a negative or infinite number, and one too large for a [`Duration`] or for an
/// [`Instant`] that far ahead are refused, `source` naming where it came from.
pub fn checked_cap(seconds: f64, source: &str) -> Result<f64, String> {
    if seconds == 0.0 {
        return Ok(0.0);
    }
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(format!("{source}: {seconds} is no wall-clock cap (a positive number of seconds, or 0 for none)"));
    }
    if cap_deadline(Instant::now(), seconds).is_none() {
        return Err(format!("{source}: {seconds} s is too long a wall-clock cap for this machine's clock (0 for none)"));
    }
    Ok(seconds)
}

/// The deadline `cap` seconds after `started`, when the clock can hold it (none for a cap too large: [`checked_cap`] refuses those
/// before a run, so none reaches here; this never panics either way)
#[doc(hidden)]
pub fn cap_deadline(started: Instant, cap: f64) -> Option<Instant> {
    Duration::try_from_secs_f64(cap).ok().and_then(|cap| started.checked_add(cap))
}

/// Ends the process with `code` at once after writing `message` to stderr: no destructors, atexit handlers or buffered
/// stdout (the main thread may be anywhere: in the VM, holding the heap's lock).
pub fn terminate(message: &str, code: i32) -> ! {
    use std::io::Write;
    let mut stderr = std::io::stderr().lock();
    let _ = writeln!(stderr, "{message}");
    let _ = stderr.flush();
    #[cfg(windows)]
    unsafe {
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut std::ffi::c_void;
            fn TerminateProcess(process: *mut std::ffi::c_void, code: u32) -> i32;
        }
        TerminateProcess(GetCurrentProcess(), code as u32);
    }
    #[cfg(unix)]
    unsafe {
        unsafe extern "C" {
            fn _exit(code: c_int) -> !;
        }
        _exit(code)
    }
    #[allow(unreachable_code)]
    std::process::exit(code)
}

/// Ends the process with [`EXIT_CAP`] once `cap` seconds of wall-clock time have passed since `started` (nothing when `cap`
/// is not above 0). `command` and `seconds` name the run in the message.
pub fn cap_run(command: &str, cap: f64, seconds: f64, started: Instant) {
    if !(cap > 0.0 && cap.is_finite()) {
        return;
    }
    let message = format!(
        "r-engine {command}: wall-clock cap reached after {cap:.0} s (the run asked for {seconds} virtual seconds; --max-wall-seconds or R_ENGINE_MAX_WALL_SECONDS sets the cap, 0 turns it off); the run did not finish"
    );
    let Some(deadline) = cap_deadline(started, cap) else { return };
    let _ = std::thread::Builder::new().name("r-engine-wall-cap".into()).spawn(move || {
        loop {
            let now = Instant::now();
            if now >= deadline {
                terminate(&message, EXIT_CAP);
            }
            std::thread::sleep(deadline - now);
        }
    });
}

/// Ends the process with [`EXIT_ORPHANED`] when the process that started it exits (a thread waits on its handle), or at
/// once when it is gone already (no process has its id, or a later one does). Nothing with `R_ENGINE_PARENT_WATCH=0` (a launcher
/// that detaches on purpose), or when the parent may not be watched (access denied).
pub fn watch_parent(command: &str) {
    if std::env::var("R_ENGINE_PARENT_WATCH").as_deref() == Ok("0") {
        return;
    }
    platform::watch_parent(command);
}

/// Why an `r-engine serve` job stopped before its run ended: its caller left ([`caller_gone`])
pub const CALLER_GONE: &str = "its caller has gone (the client that asked for this job exited or gave up waiting): the job stops";

/// How often a job's frames ask whether its caller has gone
const CALLER_EVERY: Duration = Duration::from_millis(250);

/// The caller of the job running on a thread ([`for_caller`])
struct Caller {
    gone: Box<dyn Fn() -> bool>,
    asked: Cell<Option<Instant>>,
    left: Cell<bool>,
}

thread_local! {
    static CALLER: std::cell::RefCell<Option<Rc<Caller>>> = const { std::cell::RefCell::new(None) };
}

/// Runs `run` (an `r-engine serve` job) for a caller that `gone` says has left: its frames stop once it has ([`EXIT_ORPHANED`])
pub fn for_caller<R>(gone: impl Fn() -> bool + 'static, run: impl FnOnce() -> R) -> R {
    struct Restore(Option<Rc<Caller>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let previous = self.0.take();
            CALLER.with(|caller| *caller.borrow_mut() = previous);
        }
    }
    let caller = Rc::new(Caller { gone: Box::new(gone), asked: Cell::new(None), left: Cell::new(false) });
    let _restore = Restore(CALLER.with(|current| current.replace(Some(caller))));
    run()
}

/// Whether the caller of this thread's job has gone (never outside [`for_caller`]), asked at most every [`CALLER_EVERY`]
pub fn caller_gone() -> bool {
    let Some(caller) = CALLER.with(|caller| caller.borrow().clone()) else { return false };
    if caller.left.get() {
        return true;
    }
    let now = Instant::now();
    if caller.asked.get().is_some_and(|asked| now.duration_since(asked) < CALLER_EVERY) {
        return false;
    }
    caller.asked.set(Some(now));
    let left = (caller.gone)();
    caller.left.set(left);
    left
}

#[cfg(windows)]
#[doc(hidden)]
pub mod platform {
    use std::ffi::c_void;

    const SYNCHRONIZE: u32 = 0x0010_0000;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const INFINITE: u32 = 0xFFFF_FFFF;
    const WAIT_OBJECT_0: u32 = 0;

    /// Windows' PROCESS_BASIC_INFORMATION (ProcessBasicInformation, class 0)
    #[repr(C)]
    struct ProcessBasicInformation {
        exit_status: isize,
        peb_base_address: *mut c_void,
        affinity_mask: usize,
        base_priority: isize,
        unique_process_id: usize,
        inherited_from_unique_process_id: usize,
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQueryInformationProcess(process: *mut c_void, class: u32, information: *mut c_void, length: u32, returned: *mut u32) -> i32;
    }

    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetCurrentProcess() -> *mut c_void;
        fn GetProcessTimes(process: *mut c_void, creation: *mut u64, exit: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
        fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn GetLastError() -> u32;
    }

    const ERROR_INVALID_PARAMETER: u32 = 87;

    /// The id of the process this one was started by, as the kernel recorded it at creation: this process's own basic
    /// information, one system call. (A snapshot of every process on the machine, which is what the Toolhelp functions
    /// take to answer the same, cost each `r-engine` start 5-20 ms and a few hundred page faults.) The id may since belong
    /// to another process: [`watch_parent`] compares creation times.
    pub fn parent_id() -> Option<u32> {
        let mut information = std::mem::MaybeUninit::<ProcessBasicInformation>::zeroed();
        let mut returned = 0u32;
        // SAFETY: the buffer is a PROCESS_BASIC_INFORMATION of the length given, and the handle is this process's own
        let status = unsafe { NtQueryInformationProcess(GetCurrentProcess(), 0, information.as_mut_ptr().cast(), std::mem::size_of::<ProcessBasicInformation>() as u32, &mut returned) };
        if status < 0 {
            return None;
        }
        // SAFETY: a successful query filled the structure (and it was zeroed before)
        let parent = unsafe { information.assume_init() }.inherited_from_unique_process_id;
        u32::try_from(parent).ok()
    }

    fn created(process: *mut c_void) -> Option<u64> {
        let (mut creation, mut exit, mut kernel, mut user) = (0, 0, 0, 0);
        (unsafe { GetProcessTimes(process, &mut creation, &mut exit, &mut kernel, &mut user) } != 0).then_some(creation)
    }

    pub fn watch_parent(command: &str) {
        let Some(parent) = parent_id().filter(|&pid| pid != 0) else { return };
        let message = format!("r-engine {command}: its parent process (pid {parent}) is gone; exiting");
        let handle = unsafe { OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, parent) };
        if handle.is_null() {
            // no such process: the parent ended before this one looked (access denied: one we may not watch)
            if unsafe { GetLastError() } == ERROR_INVALID_PARAMETER {
                super::terminate(&message, super::EXIT_ORPHANED);
            }
            return;
        }
        // a process made after this one has only reused the id of a parent that is gone
        match (created(handle), created(unsafe { GetCurrentProcess() })) {
            (Some(theirs), Some(mine)) if theirs <= mine => {}
            (Some(_), Some(_)) => super::terminate(&message, super::EXIT_ORPHANED),
            _ => {
                unsafe { CloseHandle(handle) };
                return;
            }
        }
        let handle = handle as usize;
        let _ = std::thread::Builder::new().name("r-engine-parent-watch".into()).spawn(move || {
            if unsafe { WaitForSingleObject(handle as *mut c_void, INFINITE) } == WAIT_OBJECT_0 {
                super::terminate(&message, super::EXIT_ORPHANED);
            }
        });
    }
}

#[cfg(unix)]
#[doc(hidden)]
pub mod platform {
    pub fn watch_parent(command: &str) {
        let parent = std::os::unix::process::parent_id();
        if parent <= 1 {
            return;
        }
        let message = format!("r-engine {command}: its parent process (pid {parent}) is gone; exiting");
        let _ = std::thread::Builder::new().name("r-engine-parent-watch".into()).spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_millis(500));
                if std::os::unix::process::parent_id() != parent {
                    super::terminate(&message, super::EXIT_ORPHANED);
                }
            }
        });
    }
}

#[cfg(not(any(windows, unix)))]
#[doc(hidden)]
pub mod platform {
    pub fn watch_parent(_command: &str) {}
}
