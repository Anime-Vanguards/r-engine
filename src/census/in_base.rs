//! What the crate `base` has of `census`, which itself is in `engine`

use mlua::ffi;
use rustc_hash::FxHashMap;
use std::ffi::CStr;
use std::ffi::c_int;

unsafe extern "C-unwind" {
    #[doc(hidden)]
    pub fn lua_costatus(state: *mut ffi::lua_State, co: *mut ffi::lua_State) -> c_int;
}

#[doc(hidden)]
pub const ENGINE: u32 = 0;
#[doc(hidden)]
pub const BEFORE: u32 = 1;

/// The innermost `depth` script frames of `state` from `level` on, innermost first (no allocation in the VM).
#[doc(hidden)]
pub unsafe fn frames(state: *mut ffi::lua_State, depth: usize) -> String {
    let mut out = String::new();
    let mut taken = 0;
    unsafe {
        let mut debug: ffi::lua_Debug = std::mem::zeroed();
        let mut level: c_int = 0;
        while level < 80 && taken < depth && ffi::lua_getinfo(state, level, c"sl".as_ptr(), &mut debug) != 0 {
            level += 1;
            if let Some(source) = script_source(&debug) {
                if debug.currentline < 0 {
                    continue;
                }
                if taken > 0 {
                    out.push_str(" < ");
                }
                out.push_str(&format!("{source}:{}", debug.currentline));
                taken += 1;
            }
        }
    }
    out
}

/// A frame's chunk, unless it is a C function or the engine's own Luau (as trace.rs skips them).
unsafe fn script_source(debug: &ffi::lua_Debug) -> Option<String> {
    if debug.short_src.is_null() {
        return None;
    }
    let source = unsafe { CStr::from_ptr(debug.short_src) }.to_string_lossy();
    if source == "[C]" || source.starts_with("r-engine.") || source.starts_with("r-interface.") || source.contains("prelude") {
        return None;
    }
    Some(source.strip_prefix("[string \"").and_then(|inner| inner.strip_suffix("\"]")).unwrap_or(&source).to_string())
}

/// Where the function a thread runs is defined: its outermost script frame, else (not started) the function on
/// its stack.
#[doc(hidden)]
pub unsafe fn thread_function(co: *mut ffi::lua_State) -> String {
    unsafe {
        let mut debug: ffi::lua_Debug = std::mem::zeroed();
        let mut found = None;
        let mut level: c_int = 0;
        while level < 200 && ffi::lua_getinfo(co, level, c"s".as_ptr(), &mut debug) != 0 {
            level += 1;
            if let Some(source) = script_source(&debug) {
                found = Some(format!("{source}:{}", debug.linedefined));
            }
        }
        if found.is_none() && level == 0 {
            let top = ffi::lua_gettop(co);
            if top > 0 && ffi::lua_getinfo(co, -top, c"s".as_ptr(), &mut debug) != 0 {
                found = script_source(&debug).map(|source| format!("{source}:{}", debug.linedefined));
            }
        }
        found.unwrap_or_default()
    }
}

#[doc(hidden)]
pub fn bump<K: std::hash::Hash + Eq>(map: &mut FxHashMap<K, u64>, key: K) {
    *map.entry(key).or_default() += 1;
}
