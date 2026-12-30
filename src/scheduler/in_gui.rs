//! The `scheduler` operations compiled in `r-engine-engine`.

use super::*;
use std::rc::Rc;

/// After a client's RenderStepped and PreRender handlers (a playing client's and edit mode's): the input state a layer stored
/// before the bindings restyles here, and one StyledPropertiesChanged an instance says what both passes did (styles/resolve.rs
/// state_pass). The queue then reads the tween step's events (`held`), the styled signals, the pass's own events (`pass_events`:
/// IsActive's Changed), then what was queued before: the styled signals join the queue's end and it turns past what was there,
/// which moves those few jobs rather than every signal.
#[inline]
#[doc(hidden)]
pub fn release_render_signals(engine: &Rc<Engine>, pass_events: Vec<QueuedJob>) {
    let mut state = engine.state.borrow_mut();
    if !state.styles.pass.state_roots.is_empty() || !state.styles.pass.held.is_empty() {
        let behind = state.sched.deferred.len();
        drop(state);
        crate::gui_state::styles::state_pass(engine);
        let mut state = engine.state.borrow_mut();
        let sched = &mut state.sched;
        if !pass_events.is_empty() {
            sched.deferred.extend(pass_events);
        }
        if sched.deferred.len() > behind && behind > 0 {
            sched.deferred.rotate_left(behind);
        }
        if !sched.held.is_empty() {
            let (held, deferred) = (&mut sched.held, &mut sched.deferred);
            for job in held.drain(..).rev() {
                deferred.push_front(job);
            }
        }
    } else {
        let sched = &mut state.sched;
        if !pass_events.is_empty() {
            let behind = sched.deferred.len();
            sched.deferred.extend(pass_events);
            if behind > 0 {
                sched.deferred.rotate_left(behind);
            }
        }
        if !sched.held.is_empty() {
            let (held, deferred) = (&mut sched.held, &mut sched.deferred);
            for job in held.drain(..).rev() {
                deferred.push_front(job);
            }
        }
    }
}

/// Whether the next frame would do nothing but move the clocks, its timers aside ([`skip_idle`]). It does nothing when all of these
/// hold:
/// - Context.Advance's wait goes on
/// - the run is a server's with physics off and no profile, its frames the ideal clock's
/// - nothing is queued for the frame's start, its flushes, or its log
/// - the work clock has taken in everything charged
/// - no player leaves or loads, and no tool's grip, style pass, or parallel work is due
/// - every frame hook says it is idle (RunService's, TweenService's, the cameras', the movers', the input actions', and the GUI
///   layout's)
///
/// Returns how many frames may go before the next collection of parentless instances, or None for a frame that does something.
/// A client's frame and an edit run's are never skipped.
#[doc(hidden)]
pub fn frame_idle(engine: &Rc<Engine>) -> Option<u32> {
    if !engine.options.server() || engine.options.physics || engine.peer.borrow().is_some() || engine.loopback().is_some() {
        return None;
    }
    if crate::gui_state::profiler::active() || profile::active() || crate::gui_state::boundary::active() || crate::gui_state::luau_profile::active_here() {
        return None;
    }
    let hooks = {
        let state = engine.state.borrow();
        let sched = &state.sched;
        // (Context.Advance's thread still waits in it: a wait task.cancel ended does not)
        let (thread, _) = sched.advance?;
        if sched.task_states.get(&thread) != Some(&"waiting") {
            return None;
        }
        if sched.edit_mode || sched.recorded.is_some() || sched.display_beat_clock.is_some() || sched.display_interval_index.is_some() || sched.track_build || sched.build_clock || sched.captured || sched.handlers_pending || !matches!(sched.clock_tape, ClockTape::Off) || sched.opaque_hooks > 0 {
            return None;
        }
        let waiting = sched.has_deferred() || !sched.held.is_empty() || !sched.log_queue.is_empty() || !sched.log_early.is_empty() || !sched.child_answers.is_empty() || !sched.pathfinding.is_empty() || !sched.stand_ins.is_empty() || !sched.invoke_answers.is_empty();
        if waiting || !sched.steady() {
            return None;
        }
        if !crate::gui_state::services::players::idle(&state) || state.sounds.characters.is_some() || !crate::gui_state::styles::pass_idle(&state) {
            return None;
        }
        sched.idle_hooks.clone()
    };
    if super::super::lua::actors::parallel_waiting(engine) || !hooks.iter().all(|hook| (hook.idle)(engine)) {
        return None;
    }
    Some(super::super::lua::raw::frames_before_collect(engine))
}
