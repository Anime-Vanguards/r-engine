//! What the crate `engine` has of `lua::cfunction`, which itself is in `services`

use super::*;
use mlua::ffi;
use mlua::prelude::*;
use std::ffi::c_int;

// Over Rust

// (each kind's trampoline is a function of its own, which the VM tells apart by its address: the kind is kept in its code, as an
// operand the optimizer cannot drop, so identical-code folding cannot merge a library trampoline with a served one)
#[doc(hidden)]
#[inline(never)]
pub unsafe extern "C-unwind" fn rust_library(state: *mut ffi::lua_State) -> c_int {
    unsafe { rust_call(state, Kind::Library) }
}

#[doc(hidden)]
#[inline(never)]
pub unsafe extern "C-unwind" fn rust_served(state: *mut ffi::lua_State) -> c_int {
    unsafe { rust_call(state, Kind::Served) }
}

#[inline(always)]
unsafe fn rust_call(state: *mut ffi::lua_State, kind: Kind) -> c_int {
    std::hint::black_box(kind);
    unsafe {
        let count = ffi::lua_gettop(state);
        ffi::lua_rawcheckstack(state, 1);
        ffi::lua_pushvalue(state, ffi::lua_upvalueindex(1));
        ffi::lua_insert(state, 1);
        // (yieldable: this function has a continuation, so the Rust may check that the thread can yield as its caller can)
        ffi::lua_call(state, count, ffi::LUA_MULTRET);
        finish(state)
    }
}

/// The body's results (the whole stack): a protocol error raised from here, a protocol yield made from here, else returned.
unsafe fn finish(state: *mut ffi::lua_State) -> c_int {
    unsafe {
        let count = ffi::lua_gettop(state);
        if count >= 1 && ffi::lua_type(state, 1) == ffi::LUA_TLIGHTUSERDATA && ffi::lua_tolightuserdata(state, 1) == super::super::signal_marker_ptr() {
            let kind = ffi::lua_tonumberx(state, 2, std::ptr::null_mut()) as c_int;
            if kind == 1 {
                let level = ffi::lua_tonumberx(state, 4, std::ptr::null_mut()) as c_int;
                ffi::lua_settop(state, 3);
                raise_at(state, level)
            }
            // (the scheduler has the thread's resumption: its values are the call's results, which the continuation returns)
            ffi::lua_settop(state, 0);
            return ffi::lua_yield(state, 0);
        }
        count
    }
}

/// Charges the work clock what a client spends on an error an engine function raises, from where r-engine raises one: an engine
/// function's error ([`raise_at`], and an engine Luau body's raised again by [`luau_continue`]), an Instance metamethod's
/// (lua/raw.rs raise, raise_top) and require's (lua/builtins.rs). The error is the cost, whatever raised it (a playing client and
/// a server, Studio 0.747): cost.rs RAISED for a plain error, the engine's own ("Argument 1 missing or nil", a member that is not,
/// a service name, a spatial query's), RAISED_AT_CALLER for one at the calling line, an argument check in Luau's words (`positioned`).
/// Nothing when the error goes back to the engine's own Luau (the frame it returns to is a chunk of the engine's, or a C function
/// one called: its pcall), which handles it or raises it again from its engine function, charged then; nothing while the engine's
/// Luau prices a whole call (the clock muted). The VM counts the throw itself as a script's error (cost.rs SCRIPT_ERROR: the
/// innermost Luau frame is the script's exactly when the error does not go back to the engine's Luau), so this charges the rest.
///
/// # Safety
/// `state` must be the running thread, inside the C function that raises the error.
#[doc(hidden)]
pub unsafe fn charge_raised(state: *mut ffi::lua_State, positioned: bool) {
    let total = if positioned { crate::cost::RAISED_AT_CALLER } else { crate::cost::RAISED };
    unsafe { charge_raised_extra(state, total - crate::cost::SCRIPT_ERROR) }
}

/// Charges `seconds` for an error the running C function raises into a script, past what [`charge_raised`] charges (a refused
/// property write: lua/raw.rs), under the same conditions.
///
/// # Safety
/// As [`charge_raised`].
#[doc(hidden)]
pub unsafe fn charge_raised_extra(state: *mut ffi::lua_State, seconds: f64) {
    unsafe {
        if seconds <= 0.0 || raised_into_engine(state) {
            return;
        }
        let lua = Lua::get_or_init_from_ptr(state);
        let Ok(Some(engine)) = lua.try_app_data_ref::<std::rc::Rc<crate::Engine>>() else { return };
        let Ok(engine_state) = engine.state.try_borrow() else { return };
        engine_state.sched.charge(seconds);
        if !engine_state.sched.is_muted() {
            crate::boundary::add_cost(seconds);
        }
    }
}

/// Charges what a client spends on a script's error that r-engine has no throw for, past the call (cost.rs CONVERSION_FAILED, a failed
/// conversion that raises nothing; CONNECT_FAILED_LOGGED, an error the engine logs), as an engine charge: nothing while the clock is
/// muted.
#[doc(hidden)]
pub fn charge_error_work(engine: &crate::Engine, seconds: f64) {
    let Ok(state) = engine.state.try_borrow() else { return };
    state.sched.charge(seconds);
    if !state.sched.is_muted() {
        crate::boundary::add_cost(seconds);
    }
}

/// Raises the message on top of the stack, after the position of the function `level` frames up (1: this C function's caller,
/// the script line that called the engine function), or alone for level 0.
unsafe fn raise_at(state: *mut ffi::lua_State, level: c_int) -> ! {
    unsafe {
        charge_raised(state, level > 0);
        if level > 0 {
            ffi::luaL_where(state, level);
            ffi::lua_insert(state, -2);
            ffi::lua_concat(state, 2);
        }
        ffi::lua_error(state)
    }
}

/// After a protocol yield: the values the thread was resumed with are the stack (grown over them first, as raw.rs's namecall
/// continuation does), and they are the call's results, or a protocol error the call raises once resumed (a load that failed
/// while it waited: text_measure.rs), as raw.rs's namecall continuation reads them. (Only four values can be one: a resumption
/// with any other count, task.wait's every frame, pays a compare.)
#[doc(hidden)]
pub unsafe extern "C-unwind" fn rust_continue(state: *mut ffi::lua_State, _status: c_int) -> c_int {
    unsafe {
        ffi::lua_rawcheckstack(state, 1);
        let count = ffi::lua_gettop(state);
        if count == 4 && ffi::lua_tolightuserdata(state, 1) == super::super::signal_marker_ptr() && ffi::lua_tonumberx(state, 2, std::ptr::null_mut()) as c_int == 1 {
            let level = ffi::lua_tonumberx(state, 4, std::ptr::null_mut()) as c_int;
            ffi::lua_settop(state, 3);
            raise_at(state, level)
        }
        count
    }
}

/// Runs the mlua function at `upvalue` over the first `count` stack values: what it raises is raised from here, else the stack is as it was.
#[doc(hidden)]
pub unsafe fn answered(state: *mut ffi::lua_State, upvalue: c_int, count: c_int) {
    unsafe {
        let top = ffi::lua_gettop(state);
        ffi::lua_rawcheckstack(state, count.max(4) + 1);
        ffi::lua_pushvalue(state, ffi::lua_upvalueindex(upvalue));
        for index in 1..=count {
            ffi::lua_pushvalue(state, index);
        }
        ffi::lua_call(state, count, 4);
        if ffi::lua_type(state, -4) == ffi::LUA_TLIGHTUSERDATA && ffi::lua_tolightuserdata(state, -4) == super::super::signal_marker_ptr() {
            ffi::lua_settop(state, -2);
            raise_at(state, 0)
        }
        ffi::lua_settop(state, top);
    }
}

/// The body's outcome, when it returns at once or after yielding: its results, or its error raised again as it was raised.
#[doc(hidden)]
pub unsafe extern "C-unwind" fn luau_continue(state: *mut ffi::lua_State, status: c_int) -> c_int {
    unsafe {
        ffi::lua_rawcheckstack(state, 1);
        if status != ffi::LUA_OK {
            charge_raised(state, at_caller(state));
            ffi::lua_error(state)
        }
        ffi::lua_gettop(state)
    }
}
