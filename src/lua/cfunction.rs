//! Engine functions as scripts see them: one named C function each.
//!
//! On a playing client every engine function is one C function: `debug.info(f, "sln")` gives `[C]`, `-1` and the function's own
//! name (`print`, `wait` for task.wait, `new` for Vector3.new, `GetService` for game.GetService read as a value), `debug.info(f,
//! "a")` gives 0 and true, and an error raised inside one has no frame of its own: an `xpcall` handler's traceback lists the
//! handler, the script line that called the engine function, and the frames below it, and an error at level 1 is positioned at
//! that script line (measured, Studio 0.747, a playing client and a server: tools/parity/probes/engine_functions.luau). r-engine does
//! an engine function's work in Rust or in its own Luau (the prelude,
//! the service stubs), so each engine function is a C closure over that work, named as a client names it:
//!
//! - [`named`] gives an existing callback its public debug name and entry point. Returns, errors and yields
//!   come from the same C frame, with the supplied values returned on resume.
//! - [`over_luau`]: over the engine's own Luau (or any function), called in protected mode, yieldably (`lua_pcallyieldable`):
//!   its results are returned and its error is raised again from this C function as it was raised (its message already holds
//!   the position its level gave it), so the handler of a script's `xpcall` runs after the engine Luau's frames are gone. The
//!   engine Luau computes error levels as from a C function's frame: one level for this function (the service stubs' ArgumentError).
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

use crate::luau::{ffi, prelude::*};

#[doc(hidden)]
pub use r_engine_luacore::lua::cfunction::in_luacore;
#[doc(hidden)]
pub use crate::lua::cfunction::in_engine;
use in_luacore::{
    is_raw, lua_setenginecfunction, luau_call, luau_library, luau_served,
    raw_continue, raw_library,
};
pub use in_luacore::{Kind, RawBody, RawContinue, extra};
pub(crate) use in_engine::charge_raised;
use in_engine::{answered, luau_continue, rust_continue};

/// Marks the trampolines as the VM's engine functions (lua_setenginecfunction), once a process, before any script runs.
pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let trampolines = [Lua::host_trampoline(), Kind::Library.trampoline(), Kind::Served.trampoline(), luau_library, luau_served, raw_library, luau_method, luau_pixels];
        assert!(
            trampolines.iter().enumerate().all(|(i, a)| trampolines[..i].iter().all(|b| !std::ptr::fn_addr_eq(*a, *b))),
            "engine function trampolines folded together"
        );
        unsafe {
            lua_setenginecfunction(Some(Kind::Library.trampoline()), 0);
            lua_setenginecfunction(Some(Kind::Served.trampoline()), 1);
            lua_setenginecfunction(Some(luau_library), 0);
            lua_setenginecfunction(Some(luau_served), 1);
            lua_setenginecfunction(Some(raw_library), 0);
            lua_setenginecfunction(Some(luau_method), 1);
            lua_setenginecfunction(Some(luau_pixels), 1);
        }
    });
}

fn internal_chunk(source: &[u8]) -> bool {
    let name = source.strip_prefix(b"=").or_else(|| source.strip_prefix(b"@")).unwrap_or(source);
    name.starts_with(b"r-interface.") || name.starts_with(b"r-engine.")
}

/// Hide the engine implementation while keeping direct C callers (including pcall) unpositioned.
pub fn caller_position(lua: &Lua) -> Option<String> {
    use std::ffi::CStr;
    // SAFETY: invoked from the active callback. Frame inspection uses one temporary function slot.
    unsafe {
        lua.with_state(1, |state| {
            let mut level = 1;
            while level < 64 {
                let mut frame: ffi::lua_Debug = std::mem::zeroed();
                if ffi::lua_getinfo(state, level, c"sl".as_ptr(), &mut frame) == 0 {
                    return None;
                }
                let source = if frame.source.is_null() { &b""[..] } else { CStr::from_ptr(frame.source).to_bytes() };
                if internal_chunk(source) {
                    level += 1;
                    continue;
                }
                if frame.currentline < 0 {
                    if is_engine_frame(state, level) {
                        level += 1;
                        continue;
                    }
                    // a C function: one the host's own Luau called is part of that code
                    let mut next: ffi::lua_Debug = std::mem::zeroed();
                    if ffi::lua_getinfo(state, level + 1, c"s".as_ptr(), &mut next) != 0
                        && !next.source.is_null()
                        && internal_chunk(CStr::from_ptr(next.source).to_bytes())
                    {
                        level += 2;
                        continue;
                    }
                    return None;
                }
                if frame.currentline == 0 {
                    return None;
                }
                if frame.short_src.is_null() {
                    return None;
                }
                let chunk = CStr::from_ptr(frame.short_src).to_string_lossy();
                return Some(format!("{chunk}:{}: ", frame.currentline));
            }
            None
        }).ok()?
    }
}

/// Whether the function at `level` of `state`'s stack is an engine function's C closure (one of this module's): what an error
/// position looks through, as the client's own C function it stands for (caller_position).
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
    [Kind::Library.trampoline(), Kind::Served.trampoline(), luau_library, luau_served, raw_library, luau_method, luau_pixels].iter().any(|&candidate| std::ptr::fn_addr_eq(candidate, function))
}

/// A new closure of the C function `function`: the same C function, name, upvalues and continuation (a Luau function is
/// answered as it is). A client's method of a signal, a connection, a vector, an EnumItem or a Random read as a value is a new
/// function at every read (not rawequal to another read; measured in a 0.747 playing client and a server:
/// tools/parity/probes/method_values.luau); a call through it is the same call.
pub fn copy(lua: &Lua, function: &LuaFunction) -> LuaResult<LuaFunction> {
    // SAFETY: the function is pushed as the argument and replaced by its copy
    unsafe {
        lua.with_protected_state(3, |state| {
            lua.push_value(&LuaValue::Function(function.clone()))?;
            replace_with_copy(state);
            lua.stack_value(-1)?.read()
        })?
    }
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
    if is(Kind::Library.trampoline()) || is(Kind::Served.trampoline()) {
        Some(rust_continue)
    } else if is(luau_library) || is(luau_served) || is(luau_method) {
        Some(luau_continue)
    } else if is(luau_pixels) {
        Some(pixels_continue)
    } else if is(raw_library) {
        Some(raw_continue)
    } else {
        None
    }
}

/// Expose a callback under another name without an intermediate function call.
pub fn named(lua: &Lua, name: &str, kind: Kind, body: LuaFunction) -> LuaResult<LuaFunction> {
    install();
    let name = std::ffi::CString::new(name).map_err(|_| LuaError::message("invalid callback name"))?;
    unsafe { lua.alias_callback(&body, &name, kind, Some(rust_continue)) }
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
/// is a stand-in whose arguments are checked for it (lua/arguments.rs CHECKED_STAND_INS), a Rust function given them all, which
/// answers the call protocol. `refuse`, where a game script may not call the method, is one given nothing that runs before all of it:
/// the refusal comes before self (lua/capabilities.rs).
pub fn over_luau_method(
    lua: &Lua,
    name: &str,
    method: crate::dispatch::NameId,
    class: u32,
    body: LuaFunction,
    check: Option<LuaFunction>,
    refuse: Option<LuaFunction>,
) -> LuaResult<LuaFunction> {
    install();
    let message = format!("Expected ':' not '.' calling member function {name}");
    let upvalues = [
        LuaValue::Function(body),
        LuaValue::Number(class as f64),
        LuaValue::String(lua.create_string(message)?),
        LuaValue::Number(method as f64),
        check.map_or(LuaValue::Nil, LuaValue::Function),
        refuse.map_or(LuaValue::Nil, LuaValue::Function),
    ];
    let (entry, resume): (ffi::lua_CFunction, ffi::lua_Continuation) = match name {
        "ReadPixelsBuffer" | "WritePixelsBuffer" => (luau_pixels, pixels_continue),
        _ => (luau_method, luau_continue),
    };
    let name = std::ffi::CString::new(name).map_err(|_| LuaError::message("invalid method name"))?;
    unsafe { lua.create_c_function(&name, entry, &upvalues, Some(resume)) }
}

/// A global or a library's function ([`Kind::Library`]) named `name` whose body runs in its own C frame ([`RawBody`]), over `extras`.
pub fn raw(lua: &Lua, name: &str, body: RawBody, resume: Option<RawContinue>, extras: Vec<LuaValue>) -> LuaResult<LuaFunction> {
    install();
    let name = std::ffi::CString::new(name).map_err(|_| LuaError::message("invalid function name"))?;
    let mut upvalues = Vec::with_capacity(extras.len() + 2);
    upvalues.push(LuaValue::LightUserData(body as *mut _));
    upvalues.push(resume.map_or(LuaValue::Nil, |f| LuaValue::LightUserData(f as *mut _)));
    upvalues.extend(extras);
    // Without a continuation, print and warn cannot yield through a tostring metamethod.
    unsafe { lua.create_c_function(&name, raw_library, &upvalues, resume.map(|_| raw_continue as ffi::lua_Continuation)) }
}

fn closure(lua: &Lua, name: &str, trampoline: ffi::lua_CFunction, continuation: ffi::lua_Continuation, body: LuaFunction) -> LuaResult<LuaFunction> {
    install();
    let name = std::ffi::CString::new(name).map_err(|_| LuaError::message("invalid function name"))?;
    unsafe { lua.create_c_function(&name, trampoline, &[LuaValue::Function(body)], Some(continuation)) }
}

// Extra code in the shared service chunk shifts collector work even in runs with no images.
// Keep Self and Size below the call on this frame instead. The VM may resume the body by
// continuation even for a synchronous copy. Only a successful return counts.
#[inline(never)]
unsafe extern "C-unwind" fn luau_pixels(state: *mut ffi::lua_State) -> c_int {
    unsafe {
        check_method(state);
        let count = ffi::lua_gettop(state);
        ffi::lua_rawcheckstack(state, 3);
        ffi::lua_pushvalue(state, 1);
        if count >= 3 {
            ffi::lua_pushvalue(state, 3);
        } else {
            ffi::lua_pushnil(state);
        }
        ffi::lua_insert(state, 1);
        ffi::lua_insert(state, 1);
        ffi::lua_pushvalue(state, ffi::lua_upvalueindex(1));
        ffi::lua_insert(state, 3);
        ffi::lua_pcallyieldable(state, count, ffi::LUA_MULTRET, 0)
    }
}

unsafe extern "C-unwind" fn pixels_continue(state: *mut ffi::lua_State, status: c_int) -> c_int {
    use crate::editable::{ImageOp, image_work};
    use lune_roblox::datatypes::types::Vector2;
    unsafe {
        let results = luau_continue(state, status) - 2;
        // The method checked the bounds and the Vector2 binding owns this tag. Truncating
        // the nonnegative dimensions gives the same rectangle as services.luau.
        if let Some((api, _)) = super::raw::this(state)
            && let Some(size) = crate::luau::UserData::copy_tagged::<Vector2>(state, 2, lune_roblox::tags::VECTOR2)
        {
            let method = ffi::lua_tonumber(state, ffi::lua_upvalueindex(4)) as crate::dispatch::NameId;
            let engine = api.engine();
            let op = if engine.reflection.name(method) == "WritePixelsBuffer" { ImageOp::Write } else { ImageOp::Read };
            image_work(engine, op, size.0.x as usize, size.0.y as usize);
        }
        results
    }
}

#[inline(never)]
unsafe extern "C-unwind" fn luau_method(state: *mut ffi::lua_State) -> c_int {
    unsafe {
        check_method(state);
        luau_call(state, Kind::Served)
    }
}

unsafe fn check_method(state: *mut ffi::lua_State) {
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
        super::raw::charge_luau_value_call(state, ffi::lua_tonumber(state, ffi::lua_upvalueindex(4)) as crate::dispatch::NameId);
        // (a stand-in's arguments: its check raises, or answers nothing)
        if ffi::lua_type(state, ffi::lua_upvalueindex(5)) == ffi::LUA_TFUNCTION {
            answered(state, 5, ffi::lua_gettop(state));
        }
    }
}
