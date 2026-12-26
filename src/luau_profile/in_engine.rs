//! What the crate `engine` has of `luau_profile`, which itself is in `base`

use super::*;
use std::cell::Cell;
use std::sync::atomic::Ordering;

/// An Instance API call (its C metamethod's entry and return) while the suite samples host time: the time it took is booked to
/// its own line, not to the next safepoint after it (a loop's edge took a 3,000-write loop's writes). Off, one atomic load.
pub struct ApiCall(*mut mlua::ffi::lua_State);

impl ApiCall {
    /// # Safety
    /// `state` is a live thread of the VM the profile runs on, and stays one until the returned ApiCall is dropped.
    #[inline]
    pub unsafe fn new(state: *mut mlua::ffi::lua_State) -> ApiCall {
        if !suite_time_active() {
            return ApiCall(std::ptr::null_mut());
        }
        let now = ticks();
        if now != seen() {
            unsafe { crate::profiler::time_call(state, true, now) };
        }
        ApiCall(state)
    }
}

impl Drop for ApiCall {
    #[inline]
    fn drop(&mut self) {
        if self.0.is_null() {
            return;
        }
        let now = ticks();
        if now != seen() {
            unsafe { crate::profiler::time_call(self.0, false, now) };
        }
    }
}

/// Samples recorded after the first reply belong to the frame loop.
pub fn mark_frames() {
    set_phase("frames");
}

/// Names the phase the samples after this call belong to (the first segment of every stack):
/// `startup` until the harness's first reply, then `frames`, or what `Context.ProfilePhase(name)`
/// set, so a harness can read its steady state apart from its setup.
pub fn set_phase(name: &str) {
    crate::boundary::set_phase(name);
    crate::profiler::phase(name);
    SAMPLES.with(|samples| {
        if let Some(samples) = samples.borrow_mut().as_mut() {
            samples.phase = name.into();
        }
    });
    ALLOCATIONS.with(|allocations| {
        if let Some(allocations) = allocations.borrow_mut().as_mut() {
            allocations.phase = name.into();
        }
    });
}

/// Runs a step of r-engine's own engine (the Animator, joint and physics steps the scheduler makes between a
/// frame's Luau handlers, the recorder's sampling) and, in the host-time profile, books its time to
/// `phase;(r-engine engine step: name)` instead of to the next Luau safepoint, where they made a spring module's
/// PreSimulation and PostSimulation handlers and a Stepped handler's first native line look like 25-57 % of a frame
/// (the same time with no springs and no enemies), and a recorder's walk the first handler's loop line. Luau a step
/// runs is booked as its own (the VM's enter and leave hook).
pub fn engine_step<R>(name: &str, step: impl FnOnce() -> R) -> R {
    // (the hardware counters' readings around the step, whether host time is sampled or not: its counts are its own)
    let counted = crate::profiler::hw_step(Some(name));
    let result = timed_engine_step(name, step);
    if counted {
        crate::profiler::hw_step(None);
    }
    result
}

/// [`engine_step`]'s host time: a frame of its own for the step in the samples
fn timed_engine_step<R>(name: &str, step: impl FnOnce() -> R) -> R {
    if suite_time_active() {
        crate::profiler::time_step(Some(name));
        let result = step();
        crate::profiler::time_step(None);
        return result;
    }
    if ENABLED.load(Ordering::Relaxed) == 0 || !LOCAL_ENABLED.with(Cell::get) || LOCAL_WORK_CLOCK.with(Cell::get) {
        return step();
    }
    let start = TICKS.load(Ordering::Relaxed);
    let seen = SAMPLES.with(|samples| samples.try_borrow().ok().and_then(|samples| samples.as_ref().map(|samples| samples.seen)));
    let result = step();
    let ticks = TICKS.load(Ordering::Relaxed) - start;
    SAMPLES.with(|samples| {
        let Ok(mut samples) = samples.try_borrow_mut() else {
            return;
        };
        let Some(samples) = samples.as_mut() else {
            return;
        };
        if ticks > 0 && Some(samples.seen) == seen {
            samples.seen += ticks;
            *samples.stacks.entry(engine_row(&samples.phase, name)).or_default() += ticks;
        }
    });
    result
}

unsafe extern "C-unwind" fn sampling_interrupt(state: *mut mlua::ffi::lua_State, gc: i32) {
    if gc < 0 {
        sample(state);
        if crate::testing::on() {
            SAFEPOINT_TICKS.with(|ticks| {
                if let Some((every, seen)) = ticks.get() {
                    ticks.set(Some((every, seen + 1)));
                    if (seen + 1) % every == 0 {
                        advance_ticks(1);
                    }
                }
            });
        }
        // (the suite's host time and counters: a compare of the ticker with the tick last booked, and nothing more until it moves)
        if suite_time_active() {
            let in_c = c_calls_follow(state);
            let now = ticks();
            if now != SUITE_SEEN.with(Cell::get) {
                unsafe { crate::profiler::safepoint(state, now) };
            }
            // (the next sample's C calls count from here, unless a C function still runs: an interrupt from inside it)
            if !in_c {
                c_calls_seen();
            }
        }
        if crate::boundary::on() {
            unsafe { crate::boundary::safepoint(state) };
        }
        // (a profile holds the interrupt slot: the script timeout checks from here)
        unsafe { crate::watchdog::check(state) };
    } else {
        // (a collector step's start and end)
        unsafe { crate::profiler::gc_interrupt(state) };
    }
}

/// Makes `lua`'s interrupt sample stacks, and its allocator callback record them, while a profile
/// is active (the engine CLI; the native app's worker samples from its cancellation interrupt
/// instead). Nothing without a profile.
pub fn install(lua: &mlua::Lua) {
    let time = LOCAL_ENABLED.with(Cell::get);
    let allocations = LOCAL_ALLOC_ENABLED.with(Cell::get);
    let boundary = crate::boundary::active();
    // the profiling suite (profiler.rs): its interrupt work (host time samples, the collector's steps) and its own
    // allocation callback, which takes the place of this one
    let suite = crate::profiler::active();
    let suite_interrupt = suite && crate::profiler::wants_interrupt();
    let suite_allocations = suite && crate::profiler::wants_allocations();
    if !time && !allocations && !boundary && !suite {
        return;
    }
    if time || boundary || suite_interrupt {
        unsafe { (*callbacks(lua)).interrupt = Some(sampling_interrupt) };
    }
    if allocations && !suite_allocations {
        hook_allocations(lua);
    } else if allocations {
        eprintln!("R_INTERFACE_LUAU_ALLOC_PROFILE is not written: the profile's own allocation profile (--profile alloc) takes the VM's allocation callback");
    }
    if suite {
        crate::profiler::install(lua);
    }
}

/// [`install`] for the VM of a loopback pair's server on the client's thread, whose stacks go into the client's profile under [`SERVER`]. Not
/// in a work-clock profile, which reads one VM's clock, the client's; nor beside the profiling suite or a boundary profile, which take one
/// VM's interrupts. (A server on a thread of its own has its own profile: [`begin_beside`].)
#[doc(hidden)]
pub fn install_server(lua: &mlua::Lua) {
    let (time, allocations) = (LOCAL_ENABLED.with(Cell::get), LOCAL_ALLOC_ENABLED.with(Cell::get));
    if !time && !allocations {
        return;
    }
    if LOCAL_WORK_CLOCK.with(Cell::get) || crate::profiler::active() || crate::boundary::active() {
        eprintln!("The Luau profile leaves out the loopback server's scripts: it samples them only on the host's clock, with no other profile");
        return;
    }
    SERVER_VM.with(|vm| vm.set(unsafe { mlua::ffi::lua_mainthread(lua.state()) }));
    if time {
        unsafe { (*callbacks(lua)).interrupt = Some(sampling_interrupt) };
    }
    if allocations {
        hook_allocations(lua);
    }
}
