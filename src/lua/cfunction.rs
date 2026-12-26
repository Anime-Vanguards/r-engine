//! Engine functions as scripts see them: one named C function each.
//!
//! On a playing client every engine function is one C function: `debug.info(f, "sln")` gives `[C]`, `-1` and the function's own
//! name (`print`, `wait` for task.wait, `new` for Vector3.new, `GetService` for game.GetService read as a value), `debug.info(f,
//! "a")` gives 0 and true, and an error raised inside one has no frame of its own: an `xpcall` handler's traceback lists the
//! handler, the script line that called the engine function, and the frames below it, and an error at level 1 is positioned at
//! that script line (measured, Studio 0.747, a playing client and a server: tools/parity/probes/engine_functions.luau). r-engine does
//! an engine function's work in Rust (an mlua callback answering the call protocol of lua/mod.rs) or in its own Luau (the prelude,
//! the service stubs), so each engine function is a C closure over that work, named as a client names it:
//!
//! - [`over_rust`]: over a Rust function that answers the call protocol ([`super::encode`]): its values are returned, its error
//!   is raised from this C function (at the calling line for level 1, as `luaL_where(L, 1)` gives it), and its yield is
//!   `lua_yield` from here, the values the thread is resumed with being the call's results (a continuation returns them).
//! - [`over_luau`]: over the engine's own Luau (or any function), called in protected mode, yieldably (`lua_pcallyieldable`):
//!   its results are returned and its error is raised again from this C function as it was raised (its message already holds
//!   the position its level gave it), so the handler of a script's `xpcall` runs after the engine Luau's frames are gone. The
//!   engine Luau computes error levels as from a C function's frame: one level for this function (the service stubs' ScriptLevel).
//! - [`raw`]: a body in Rust over the C API, run in this C function's own frame (print and warn, which call a value's
//!   `__tostring` from it, unprotected, as a client's do; require, which runs a module's chunk from it, so the chunk's caller is
//!   `[C] require`), with a continuation of its own for its yields.
//!
//! The work clock: a script's call of one is one call, the Rust or Luau it runs for the call being part of it
//! (patches/luau/20-engine-functions.patch, lua_setenginecfunction). A global or a library's function ([`Kind::Library`]) costs a
//! C function's call and first call in a frame (cost.rs LUAU_CCALL, LUAU_COLD_CFUNC, as measured for task.spawn and the
//! libraries); what the engine serves ([`Kind::Served`]: a datatype's constructors, functions and metamethods, an object's methods
//! read as values or written in Luau) costs what the engine Luau that stood for it did, a host call and its first call in a frame
//! (LUAU_HOSTCALL, LUAU_COLD_HOSTFUNC: the measured prices of a datatype's operation), a metamethod included.

use std::ffi::c_int;

use mlua::{ffi, prelude::*};

#[doc(hidden)]
pub use r_engine_luacore::lua::cfunction::in_luacore;
#[doc(hidden)]
pub use r_engine_engine::lua::cfunction::in_engine;
pub(crate) use in_luacore::interned;
use in_luacore::{
    is_raw, lua_setenginecfunction, luau_call, luau_library, luau_served,
    raw_continue, raw_library, raw_served,
};
pub use in_luacore::{Kind, RawBody, RawContinue, extra};
pub(crate) use in_engine::{charge_error_work, charge_raised};
use in_engine::{answered, luau_continue, rust_continue, rust_library, rust_served};

/// Marks the trampolines as the VM's engine functions (lua_setenginecfunction), once a process, before any script runs.
pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let trampolines = [rust_library as ffi::lua_CFunction, rust_served, luau_library, luau_served, raw_library, raw_served, luau_method];
        assert!(
            trampolines.iter().enumerate().all(|(i, a)| trampolines[..i].iter().all(|b| !std::ptr::fn_addr_eq(*a, *b))),
            "engine function trampolines folded together"
        );
        unsafe {
            lua_setenginecfunction(rust_library, 0);
            lua_setenginecfunction(rust_served, 1);
            lua_setenginecfunction(luau_library, 0);
            lua_setenginecfunction(luau_served, 1);
            lua_setenginecfunction(raw_library, 0);
            lua_setenginecfunction(raw_served, 1);
            lua_setenginecfunction(luau_method, 1);
        }
        // (a datatype's error positioned at its caller looks through the engine function's frame, as a client's has none)
        lune_roblox::datatypes::script_error::set_engine_frame(is_engine_frame);
    });
}

/// Whether the function at `level` of `state`'s stack is an engine function's C closure (one of this module's): what an error
/// position looks through, as the client's own C function it stands for (lune-roblox's caller_position).
///
/// # Safety
/// `state` must be the running thread.
pub unsafe fn is_engine_frame(state: *mut ffi::lua_State, level: c_int) -> bool {
    unsafe {
        let mut frame: ffi::lua_Debug = std::mem::zeroed();
        if ffi::lua_getinfo(state, level, c"f".as_ptr(), &mut frame) == 0 {
            return false;
        }
        let function = ffi::lua_tocfunction(state, -1);
        ffi::lua_pop(state, 1);
        is_trampoline(function)
    }
}

/// Whether the function at stack index `index` is an engine function's C closure.
///
/// # Safety
/// `index` must be a valid index of `state`'s stack.
pub unsafe fn is_engine_function(state: *mut ffi::lua_State, index: c_int) -> bool {
    unsafe { is_trampoline(ffi::lua_tocfunction(state, index)) }
}

fn is_trampoline(function: Option<ffi::lua_CFunction>) -> bool {
    let Some(function) = function else { return false };
    [rust_library as ffi::lua_CFunction, rust_served, luau_library, luau_served, raw_library, raw_served, luau_method].iter().any(|&candidate| std::ptr::fn_addr_eq(candidate, function))
}

/// A new closure of the C function `function`: the same C function, name, upvalues and continuation (a Luau function is
/// answered as it is). A client's method of a signal, a connection, a vector, an EnumItem or a Random read as a value is a new
/// function at every read (not rawequal to another read; measured in a 0.747 playing client and a server:
/// tools/parity/probes/method_values.luau); a call through it is the same call.
pub fn copy(lua: &Lua, function: &LuaFunction) -> LuaResult<LuaFunction> {
    // SAFETY: the function is pushed as the argument and replaced by its copy
    unsafe { lua.exec_raw::<LuaFunction>(function, |state| replace_with_copy(state)) }
}

/// [`copy`] over the C API: replaces the function on the top of the stack with a new closure of it (a Luau function, or a
/// C function it cannot read, stays as it is).
///
/// # Safety
/// The top of `state`'s stack must be a function.
pub unsafe fn replace_with_copy(state: *mut ffi::lua_State) {
    unsafe {
        let Some(body) = ffi::lua_tocfunction(state, -1) else { return };
        let mut debug: ffi::lua_Debug = std::mem::zeroed();
        if ffi::lua_getinfo(state, -1, c"nu".as_ptr(), &mut debug) == 0 {
            return;
        }
        let at = ffi::lua_gettop(state);
        let count = debug.nupvals as c_int;
        ffi::lua_rawcheckstack(state, count + 1);
        for index in 1..=count {
            ffi::lua_getupvalue(state, at, index);
        }
        // (a raw function without a resume, its second upvalue nil, has no continuation: [`raw`])
        let raw = is_raw(body);
        let resumable = !raw || (count >= 2 && ffi::lua_type(state, at + 2) != ffi::LUA_TNIL);
        ffi::lua_pushcclosurek(state, body, debug.name, count, continuation_of(body).filter(|_| resumable));
        ffi::lua_remove(state, at);
    }
}

/// The continuation of a C function this module makes (none for any other)
fn continuation_of(function: ffi::lua_CFunction) -> Option<ffi::lua_Continuation> {
    let is = |candidate: ffi::lua_CFunction| std::ptr::fn_addr_eq(candidate, function);
    if is(rust_library) || is(rust_served) {
        Some(rust_continue)
    } else if is(luau_library) || is(luau_served) || is(luau_method) {
        Some(luau_continue)
    } else if is(raw_library) || is(raw_served) {
        Some(raw_continue)
    } else {
        None
    }
}

/// An engine function named `name` doing its work in `body`, an mlua function answering the call protocol (lua/mod.rs `encode`).
pub fn over_rust(lua: &Lua, name: &str, kind: Kind, body: LuaFunction) -> LuaResult<LuaFunction> {
    let trampoline = match kind {
        Kind::Library => rust_library as ffi::lua_CFunction,
        Kind::Served => rust_served,
    };
    closure(lua, name, trampoline, rust_continue, body)
}

/// An engine function named `name` doing its work in `body` (the engine's own Luau), whose error it raises again as raised.
pub fn over_luau(lua: &Lua, name: &str, kind: Kind, body: LuaFunction) -> LuaResult<LuaFunction> {
    let trampoline = match kind {
        Kind::Library => luau_library as ffi::lua_CFunction,
        Kind::Served => luau_served,
    };
    closure(lua, name, trampoline, luau_continue, body)
}

/// An object's method written in the engine's own Luau, as [`over_luau`] serves one, that first checks its self as a client's
/// methods do (lua/instance.rs, the Rust methods' check): an instance of `class`, the class that declares the method, or of a
/// subclass; anything else (nil, another value, another class's instance, as `.` lets a script pass) raises "Expected ':' not
/// '.' calling member function <name>" without a position, before the arguments are looked at (measured in a 0.747 playing
/// client and a server: tools/parity/probes/engine_functions.luau, SharedTableRegistry.GetSharedTable(aPart, "x")). Then `check`, where the method
/// is a stand-in whose arguments are checked for it (lua/arguments.rs CHECKED_STAND_INS), an mlua function given them all, which
/// answers the call protocol. `refuse`, where a game script may not call the method, is one given nothing that runs before all of it:
/// the refusal comes before self (lua/capabilities.rs).
pub fn over_luau_method(
    lua: &Lua,
    name: &str,
    method: crate::NameId,
    class: u32,
    body: LuaFunction,
    check: Option<LuaFunction>,
    refuse: Option<LuaFunction>,
) -> LuaResult<LuaFunction> {
    install();
    let debug_name = interned(name);
    let message = format!("Expected ':' not '.' calling member function {name}");
    // SAFETY: the refusal, the check and the body are pushed as the arguments; the class, the message and the method's name are pushed
    // above the body, the check and the refusal (nil for none) moved above them, and the closure takes the six as its upvalues and is
    // left as the one result
    unsafe {
        lua.exec_raw((refuse, check, body), move |state| {
            ffi::lua_rawcheckstack(state, 5);
            ffi::lua_pushnumber(state, class as f64);
            ffi::lua_pushlstring(state, message.as_ptr().cast(), message.len());
            ffi::lua_pushnumber(state, method as f64);
            ffi::lua_pushvalue(state, 2);
            ffi::lua_remove(state, 2);
            ffi::lua_pushvalue(state, 1);
            ffi::lua_remove(state, 1);
            ffi::lua_pushcclosurek(state, luau_method, debug_name, 6, Some(luau_continue));
        })
    }
}

/// An engine function named `name` whose body runs in its own C frame ([`RawBody`]), over `extras`.
pub fn raw(lua: &Lua, name: &str, kind: Kind, body: RawBody, resume: Option<RawContinue>, extras: Vec<LuaValue>) -> LuaResult<LuaFunction> {
    install();
    let trampoline = match kind {
        Kind::Library => raw_library as ffi::lua_CFunction,
        Kind::Served => raw_served,
    };
    let name = interned(name);
    let count = extras.len() as c_int;
    // SAFETY: the extras are pushed as the arguments; the two function pointers go below them as light userdata, and the closure
    // takes all of them as its upvalues and is left as the one result
    unsafe {
        lua.exec_raw(LuaMultiValue::from_vec(extras), move |state| {
            ffi::lua_rawcheckstack(state, 3);
            ffi::lua_pushlightuserdata(state, body as *mut std::ffi::c_void);
            ffi::lua_insert(state, -(count + 1));
            match resume {
                Some(resume) => ffi::lua_pushlightuserdata(state, resume as *mut std::ffi::c_void),
                None => ffi::lua_pushnil(state),
            }
            ffi::lua_insert(state, -(count + 1));
            // (only a body that can be resumed has a continuation: Luau lets what a C function with one calls yield, and a body
            // without `resume` (print, warn: a __tostring) would go on past that yield, which stopped the VM at an assertion. Without
            // one a yield there raises, as a client's does: `thread is not yieldable` from task.wait, `attempt to yield across
            // metamethod/C-call boundary` from coroutine.yield; measured, 0.747, a playing client and a server:
            // tools/parity/probes/print_tostring_yield.luau)
            ffi::lua_pushcclosurek(state, trampoline, name, count + 2, resume.map(|_| raw_continue as ffi::lua_Continuation));
        })
    }
}

fn closure(lua: &Lua, name: &str, trampoline: ffi::lua_CFunction, continuation: ffi::lua_Continuation, body: LuaFunction) -> LuaResult<LuaFunction> {
    install();
    let name = interned(name);
    // SAFETY: the body is pushed as the argument and taken by the closure as its upvalue; the closure is left as the one result
    unsafe {
        lua.exec_raw(body, move |state| {
            ffi::lua_pushcclosurek(state, trampoline, name, 1, Some(continuation));
        })
    }
}

#[inline(never)]
unsafe extern "C-unwind" fn luau_method(state: *mut ffi::lua_State) -> c_int {
    unsafe {
        if ffi::lua_type(state, ffi::lua_upvalueindex(6)) == ffi::LUA_TFUNCTION {
            answered(state, 6, 0);
        }
        let class = ffi::lua_tonumber(state, ffi::lua_upvalueindex(2)) as u32;
        if !super::raw::stack_instance_is_a(state, 1, class) {
            ffi::lua_rawcheckstack(state, 1);
            ffi::lua_pushvalue(state, ffi::lua_upvalueindex(3));
            charge_raised(state, false);
            ffi::lua_error(state);
        }
        // (a bundle placeholder among the arguments is the bundle's instance first, as a Rust method's is: lua/instance.rs)
        super::raw::reveal_stack_arguments(state);
        // (called through its value, the method costs what its `:` call does: raw.rs charge_luau_value_call)
        super::raw::charge_luau_value_call(state, ffi::lua_tonumber(state, ffi::lua_upvalueindex(4)) as crate::NameId);
        // (a stand-in's arguments: its check raises, or answers nothing)
        if ffi::lua_type(state, ffi::lua_upvalueindex(5)) == ffi::LUA_TFUNCTION {
            answered(state, 5, ffi::lua_gettop(state));
        }
        luau_call(state, Kind::Served)
    }
}
