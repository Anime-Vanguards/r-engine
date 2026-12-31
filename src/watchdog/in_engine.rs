//! What the crate `engine` has of `watchdog`, which itself is in `base`

use super::*;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::AtomicPtr;
use std::sync::atomic::AtomicU32;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;
use std::time::Instant;

/// The script timeout of one VM: [`ScriptTimeout::install`] makes it, the engine's scheduler holds it.
#[derive(Clone)]
pub struct ScriptTimeout(#[doc(hidden)] pub Arc<Watch>);

impl ScriptTimeout {
    /// Times the resumptions of `engine`'s VM `lua` on this thread from now on, `limit` seconds of the work clock each
    /// (`None` when `limit` is not above 0: no timeout); the run stops at the `stop_after`th timeout (0: never,
    /// [`ScriptTimeout::stopped`]). The engine's scheduler must hold the result ([`crate::scheduler::Scheduler`]'s
    /// `timeout`), and [`ScriptTimeout::detach`] must run before the VM is dropped ([`crate::Emulator`] does).
    pub fn install(lua: &crate::luau::Lua, engine: &crate::Engine, limit: f64, stop_after: u32) -> Option<ScriptTimeout> {
        Self::install_with(lua, engine, limit, stop_after, HOST_BACKSTOP, f64::INFINITY)
    }

    /// [`ScriptTimeout::install`] with the thread's CPU time past `backstop` times the limit firing the timeout too (infinite:
    /// only the work clock fires it, as a test that weighs work exactly needs), and wall time past `wall_cap` seconds (a run's
    /// wall-clock cap, `--max-wall-seconds`, enforced independently across all resumptions/frames even if `limit == 0` or
    /// `stop_after == 0`; infinite: none)
    #[doc(hidden)]
    pub fn install_with(lua: &crate::luau::Lua, engine: &crate::Engine, limit: f64, stop_after: u32, backstop: f64, wall_cap: f64) -> Option<ScriptTimeout> {
        let has_limit = limit > 0.0 && limit.is_finite();
        let has_wall_cap = wall_cap > 0.0 && wall_cap.is_finite();
        if !has_limit && !has_wall_cap {
            return None;
        }
        // A host cancellation watch owns the slot for its scope and polls our
        // timeout too. The watchdog otherwise arms the slot only on demand.
        unsafe { lua.set_watch_poll(timeout_interrupt) };
        let mut callbacks = std::ptr::null_mut();
        let mut counters = std::ptr::null();
        unsafe {
            let _ = lua.with_state(16, |state| {
                callbacks = crate::luau::ffi::lua_callbacks(state);
                counters = crate::cost::lua_workcounters(state);
            });
        }
        if callbacks.is_null() || counters.is_null() {
            return None;
        }
        let watch = Arc::new(Watch {
            serial: SERIALS.fetch_add(1, Ordering::Relaxed),
            epoch: AtomicU64::new(0),
            depth: AtomicU32::new(0),
            due: AtomicU64::new(0),
            armings: Arc::new(AtomicU64::new(0)),
            point_epoch: AtomicU64::new(0),
            point_depth: AtomicU32::new(0),
            point_armed: AtomicU64::new(0),
            callbacks: AtomicPtr::new(callbacks),
            slot: Mutex::new(()),
            limit: if has_limit { limit } else { 0.0 },
            backstop,
            wall_cap,
            wall_deadline: AtomicU64::new(0),
            wall_exceeded: AtomicBool::new(false),
            output_capped: AtomicBool::new(false),
            stop_after,
            timeouts: AtomicU32::new(0),
            host_timeouts: AtomicU32::new(0),
            stopped: AtomicBool::new(false),
            eager: AtomicBool::new(false),
            last: Mutex::new(String::new()),
        });
        let (work, drained) = {
            let state = engine.state.borrow();
            (state.sched.work.clone(), state.sched.work_drained.clone())
        };
        let start = Start { epoch: 0, engine: 0.0, counters: Default::default(), with_point: false };
        let point = PointStart { epoch: 0, engine: 0.0, counters: Default::default(), priced: None, counted: false };
        Looked::forget_vm();
        WATCHES.with(|watches| {
            let mut watches = watches.borrow_mut();
            watches.retain(|local| local.watch.strong_count() > 0);
            watches.push(Local { callbacks: callbacks as usize, serial: watch.serial, watch: Arc::downgrade(&watch), work, drained, counters, start, point });
        });
        let mut registry = REGISTRY.lock().unwrap_or_else(|poison| poison.into_inner());
        registry.watches.retain(|weak| weak.strong_count() > 0);
        registry.watches.push(Arc::downgrade(&watch));
        match &registry.thread {
            Some(thread) => thread.unpark(),
            None => registry.thread = std::thread::Builder::new().name("r-engine-script-timeout".into()).spawn(watchdog).ok().map(|handle| handle.thread().clone()),
        }
        Some(ScriptTimeout(watch))
    }

    /// The watchdog leaves the VM alone from now on (before it is dropped: its callbacks go with it).
    pub fn detach(&self) {
        let watch = &self.0;
        let _slot = watch.slot.lock().unwrap_or_else(|poison| poison.into_inner());
        let callbacks = watch.callbacks.swap(std::ptr::null_mut(), Ordering::AcqRel);
        if !callbacks.is_null() {
            unsafe { clear_timeout_interrupt(callbacks) };
        }
        WATCHES.with(|watches| watches.borrow_mut().retain(|local| local.callbacks != callbacks as usize));
        Looked::forget_vm();
        set_eager(watch, false);
    }

    /// The seconds of the work clock a resumption may run without yielding
    pub fn limit(&self) -> f64 {
        self.0.limit
    }

    /// The engine charged `seconds` (scheduler.rs `charge`): a charge of [`ARM_SHARE`] of the limit or more arms the running
    /// resumption's timeout now, as the watchdog thread would once it had run a tick, so its next safepoint weighs its work
    /// however briefly the call ran in host time (the timeout fires only past the limit; arming only makes the check look)
    #[inline]
    pub fn charged(&self, seconds: f64) {
        if self.0.limit > 0.0 && seconds >= self.0.limit * ARM_SHARE {
            let watch = &*self.0;
            let epoch = watch.epoch.load(Ordering::Acquire);
            if epoch % 2 == 1 && watch.due.load(Ordering::Acquire) != epoch {
                arm(watch, epoch);
            }
        }
    }

    /// Whether the running resumption, or its resumption point, has had its time, or the run stops: nothing more starts inside it
    /// (scheduler/in_services.rs run_at_once). A handler that only writes properties passes no safepoint before its end, so its writes
    /// would start more handlers for as long as they ask for them. Weighed once the watchdog found the resumption running long.
    pub fn spent(&self) -> bool {
        let watch = &*self.0;
        if watch.stopped.load(Ordering::Relaxed) {
            return true;
        }
        let due = watch.due.load(Ordering::Acquire);
        watch.limit > 0.0 && due != 0 && due == watch.epoch.load(Ordering::Acquire) && over(watch, due)
    }

    /// Whether this VM's independent wall-clock deadline has been exceeded.
    pub fn wall_exceeded(&self) -> bool {
        if self.0.wall_exceeded.load(Ordering::Acquire) {
            return true;
        }
        if self.0.deadline().is_some_and(|deadline| Instant::now() >= deadline) {
            self.0.wall_exceeded.store(true, Ordering::Release);
            self.0.stopped.store(true, Ordering::Release);
            return true;
        }
        false
    }

    /// The run this VM's scripts belong to started at `started` (or goes on from where it was parked): its wall-clock
    /// deadline, when it has a cap, is the cap after that.
    pub fn run_started(&self, started: Instant) {
        let watch = &*self.0;
        if watch.wall_cap > 0.0 && watch.wall_cap.is_finite() {
            let Some(deadline) = cap_deadline(started, watch.wall_cap) else { return };
            let nanos = deadline.saturating_duration_since(deadline_base()).as_nanos().min(u128::from(u64::MAX - 1)) as u64;
            watch.wall_deadline.store(nanos + 1, Ordering::Release);
            // (the watchdog thread sleeps no longer than to the nearest deadline)
            if let Some(thread) = &REGISTRY.lock().unwrap_or_else(|poison| poison.into_inner()).thread {
                thread.unpark();
            }
        }
    }

    /// The run is parked until a job takes it (record/prepare.rs): no wall-clock deadline runs meanwhile.
    pub fn run_parked(&self) {
        self.0.wall_deadline.store(0, Ordering::Release);
    }

    /// The run's wall-clock deadline, when it has a cap and runs now ([`ScriptTimeout::run_started`]): a wait for something
    /// outside the run (Context.HostCall, hostcall.rs) ends there, as the VM's interrupt cannot end it.
    #[doc(hidden)]
    pub fn wall_deadline(&self) -> Option<Instant> {
        self.0.deadline()
    }

    /// Whether this VM was stopped because its output exceeded the per-job byte cap.
    pub fn output_capped(&self) -> bool {
        self.0.output_capped.load(Ordering::Acquire)
    }

    /// Stops this VM immediately because its output exceeded the per-job byte cap.
    pub fn stop_for_output_cap(&self) {
        let watch = &*self.0;
        if !watch.output_capped.swap(true, Ordering::AcqRel) {
            watch.stopped.store(true, Ordering::Release);
            let epoch = watch.epoch.load(Ordering::Acquire);
            arm(watch, if epoch % 2 == 1 { epoch } else { epoch.saturating_add(1) });
        }
    }

    /// Script timeouts so far
    pub fn timeouts(&self) -> u32 {
        self.0.timeouts.load(Ordering::Relaxed)
    }

    /// Those of them host time fired alone, past [`HOST_BACKSTOP`] times the limit of the thread's CPU time (or the run's
    /// wall-clock cap) with the work clock short of it
    pub fn host_timeouts(&self) -> u32 {
        self.0.host_timeouts.load(Ordering::Relaxed)
    }

    /// Why the run must stop, once `stop_after` script timeouts happened: every script safepoint raises from then on, and the
    /// frame loop ends the run with this failure and exit code [`EXIT_SCRIPT_TIMEOUTS`].
    pub fn stopped(&self) -> Option<String> {
        let watch = &self.0;
        watch.stopped.load(Ordering::Relaxed).then(|| {
            format!(
                "{} script timeouts: the run stops (each time a script ran {} s of the work clock without yielding; --max-script-timeouts or R_ENGINE_MAX_SCRIPT_TIMEOUTS sets how many stop it, 0 never). The last: {}",
                watch.timeouts.load(Ordering::Relaxed),
                watch.limit,
                watch.last.lock().unwrap_or_else(|poison| poison.into_inner())
            )
        })
    }
}

/// The engine begins a resumption (`scheduler::resume`): the outermost one of a nest bumps the epoch now and when it ends, and
/// keeps the work it begins with ([`Start`]).
#[inline]
pub fn enter(timeout: Option<&ScriptTimeout>) -> Entered {
    let Some(timeout) = timeout else { return Entered(std::ptr::null()) };
    let watch = &*timeout.0;
    if watch.depth.fetch_add(1, Ordering::Relaxed) == 0 {
        let epoch = watch.epoch.fetch_add(1, Ordering::Release) + 1;
        begin(watch, epoch);
    }
    Entered(watch)
}

/// The engine opens a resumption point (scheduler.rs: a flush of the deferred queue, an engine event's handlers with the flush
/// after them, the Heartbeat step): the resumptions it begins share one timer, counted from the first one's start, as a client's
/// do. Past the limit the running one raises [`POINT_TIMEOUT_MESSAGE`] (or [`TIMEOUT_MESSAGE`] when it has itself run the limit)
/// and each later one of the point at its first safepoint. Measured in Roblox 0.747 headless client and its server
/// (ScriptContext:SetTimeout at identity 4; tools/parity/probes/timeout_points.luau): the threads of one flush of the deferred
/// queue, deferred from anywhere and by each other, the handlers of one engine event (PreAnimation, PostSimulation, RenderStepped;
/// Stepped and PreSimulation together, RenderStepped and PreRender together) and the deferred work they leave share one, and so do
/// the pass after the task.wait / task.delay resumptions, the Heartbeat handlers and the flush after them (a thread the pass
/// deferred, run after the Heartbeat handlers, shares the pass's); each task.wait, task.delay and wait() resumption and each
/// render-step binding has its own. One opened inside another counts with the outermost; the resumptions of one opened inside a
/// resumption count with that resumption.
#[inline]
pub fn point(timeout: Option<&ScriptTimeout>) -> Point {
    let Some(timeout) = timeout else { return Point(None) };
    timeout.0.point_depth.fetch_add(1, Ordering::Relaxed);
    Point(Some(timeout.0.clone()))
}
