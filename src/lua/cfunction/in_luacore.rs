//! What the crate `luacore` has of `lua::cfunction`, which itself is in `services`

use mlua::ffi;
use std::collections::HashMap;
use std::ffi::CStr;
use std::ffi::CString;
use std::ffi::c_char;
use std::ffi::c_int;
use std::sync::Mutex;
use std::sync::OnceLock;

/// How a script's call of an engine function is priced (the module's docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A global or a library's function: a C function's call (LUAU_CCALL) and first call in a frame (LUAU_COLD_CFUNC)
    Library,
    /// An operation the engine serves (a datatype's, an object's member): the engine Luau's host call (LUAU_HOSTCALL) and first
    /// call in a frame (LUAU_COLD_HOSTFUNC) it was
    Served,
}

unsafe extern "C-unwind" {
    #[doc(hidden)]
    pub fn lua_setenginecfunction(f: ffi::lua_CFunction, served: c_int);
    fn lua_pcallyieldable(state: *mut ffi::lua_State, nargs: c_int, nresults: c_int, errfunc: c_int) -> c_int;
}

/// A C closure keeps the pointer to its debug name, so names live for the process: one copy of each.
#[doc(hidden)]
pub fn interned(name: &str) -> *const c_char {
    static NAMES: OnceLock<Mutex<HashMap<String, &'static CStr>>> = OnceLock::new();
    let mut names = NAMES.get_or_init(Default::default).lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(found) = names.get(name) {
        return found.as_ptr();
    }
    let text: &'static CStr = Box::leak(CString::new(name.replace('\0', "")).unwrap_or_default().into_boxed_c_str());
    names.insert(name.to_string(), text);
    text.as_ptr()
}

/// Whether `function` is a raw engine function's trampoline ([`raw`])
#[doc(hidden)]
pub fn is_raw(function: ffi::lua_CFunction) -> bool {
    std::ptr::fn_addr_eq(function, raw_library as ffi::lua_CFunction) || std::ptr::fn_addr_eq(function, raw_served as ffi::lua_CFunction)
}

/// A raw engine function's body: run in the engine function's own C frame, with the stack of a C function (its arguments), its
/// extra values at [`extra`]`(1)` and up. It returns its count of results, or `lua_yield`'s value, after which `resume` (the
/// continuation given with it) runs when the thread is resumed, with the slots below the yielded values kept.
pub type RawBody = unsafe fn(*mut ffi::lua_State) -> c_int;
/// A raw engine function's continuation (see [`RawBody`]).
pub type RawContinue = unsafe fn(*mut ffi::lua_State, c_int) -> c_int;

/// The stack index of a raw engine function's extra value `n` (1-based).
pub fn extra(n: c_int) -> c_int {
    ffi::lua_upvalueindex(2 + n)
}

/// Whether an error the running C function raises now goes back to the engine's own Luau: its caller is a chunk of the engine's
/// (`r-interface.*`, `r-engine.*`, mlua's own), or a C function such a chunk called.
#[doc(hidden)]
pub unsafe fn raised_into_engine(state: *mut ffi::lua_State) -> bool {
    fn engine_chunk(frame: &ffi::lua_Debug) -> bool {
        if frame.source.is_null() {
            return false;
        }
        let source = unsafe { CStr::from_ptr(frame.source) }.to_bytes();
        let name = source.strip_prefix(b"=").or_else(|| source.strip_prefix(b"@")).unwrap_or(source);
        name.starts_with(b"r-interface.") || name.starts_with(b"r-engine.") || name.starts_with(b"__mlua")
    }
    unsafe {
        let mut frame: ffi::lua_Debug = std::mem::zeroed();
        if ffi::lua_getinfo(state, 1, c"s".as_ptr(), &mut frame) == 0 {
            return false;
        }
        if engine_chunk(&frame) {
            return true;
        }
        let c_function = !frame.what.is_null() && CStr::from_ptr(frame.what).to_bytes() == b"C";
        c_function && ffi::lua_getinfo(state, 2, c"s".as_ptr(), &mut frame) != 0 && engine_chunk(&frame)
    }
}

/// Whether the error on top of the stack is a string positioned at the calling line (`luaL_where(L, 1)`'s text begins it).
#[doc(hidden)]
pub unsafe fn at_caller(state: *mut ffi::lua_State) -> bool {
    unsafe {
        if ffi::lua_type(state, -1) != ffi::LUA_TSTRING {
            return false;
        }
        ffi::lua_rawcheckstack(state, 1);
        ffi::luaL_where(state, 1);
        let (mut where_length, mut length) = (0, 0);
        let position = ffi::lua_tolstring(state, -1, &mut where_length);
        let message = ffi::lua_tolstring(state, -2, &mut length);
        let positioned = where_length > 0
            && length >= where_length
            && std::slice::from_raw_parts(message.cast::<u8>(), where_length) == std::slice::from_raw_parts(position.cast::<u8>(), where_length);
        ffi::lua_pop(state, 1);
        positioned
    }
}

// Over Luau

#[doc(hidden)]
#[inline(never)]
pub unsafe extern "C-unwind" fn luau_library(state: *mut ffi::lua_State) -> c_int {
    unsafe { luau_call(state, Kind::Library) }
}

#[doc(hidden)]
#[inline(never)]
pub unsafe extern "C-unwind" fn luau_served(state: *mut ffi::lua_State) -> c_int {
    unsafe { luau_call(state, Kind::Served) }
}

#[inline(always)]
#[doc(hidden)]
pub unsafe fn luau_call(state: *mut ffi::lua_State, kind: Kind) -> c_int {
    std::hint::black_box(kind);
    unsafe {
        let count = ffi::lua_gettop(state);
        ffi::lua_rawcheckstack(state, 1);
        ffi::lua_pushvalue(state, ffi::lua_upvalueindex(1));
        ffi::lua_insert(state, 1);
        lua_pcallyieldable(state, count, ffi::LUA_MULTRET, 0)
    }
}

// Raw

#[doc(hidden)]
#[inline(never)]
pub unsafe extern "C-unwind" fn raw_library(state: *mut ffi::lua_State) -> c_int {
    unsafe { raw_call(state, Kind::Library) }
}

#[doc(hidden)]
#[inline(never)]
pub unsafe extern "C-unwind" fn raw_served(state: *mut ffi::lua_State) -> c_int {
    unsafe { raw_call(state, Kind::Served) }
}

#[inline(always)]
unsafe fn raw_call(state: *mut ffi::lua_State, kind: Kind) -> c_int {
    std::hint::black_box(kind);
    unsafe {
        // SAFETY: the first upvalue is the body's pointer, which [`raw`] put there
        let body: RawBody = std::mem::transmute::<*mut std::ffi::c_void, RawBody>(ffi::lua_tolightuserdata(state, ffi::lua_upvalueindex(1)));
        body(state)
    }
}

#[doc(hidden)]
pub unsafe extern "C-unwind" fn raw_continue(state: *mut ffi::lua_State, status: c_int) -> c_int {
    unsafe {
        ffi::lua_rawcheckstack(state, 1);
        let resume = ffi::lua_tolightuserdata(state, ffi::lua_upvalueindex(2));
        if resume.is_null() {
            return ffi::lua_gettop(state);
        }
        // SAFETY: the second upvalue is the continuation's pointer, which [`raw`] put there
        let resume: RawContinue = std::mem::transmute::<*mut std::ffi::c_void, RawContinue>(resume);
        resume(state, status)
    }
}
