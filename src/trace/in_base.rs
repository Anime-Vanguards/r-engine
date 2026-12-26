//! What the crate `base` has of `trace`, which itself is in `engine`

use super::*;
use std::cell::Cell;
use std::ffi::CStr;
use std::os::raw::c_int;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;

#[doc(hidden)]
pub static ENABLED: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// The Lua thread of the metamethod now running (set by `enter`, only while tracing)
    static CURRENT: Cell<*mut mlua::ffi::lua_State> = const { Cell::new(std::ptr::null_mut()) };
}

#[doc(hidden)]
pub struct Write {
    #[doc(hidden)]
    pub parent: bool,
    #[doc(hidden)]
    pub id: InstanceId,
    #[doc(hidden)]
    pub property: NameId,
    /// the attribute's name, for a SetAttribute write (Kind "attribute")
    #[doc(hidden)]
    pub attribute: Option<String>,
    #[doc(hidden)]
    pub old: Option<InstanceId>,
    #[doc(hidden)]
    pub new: Option<InstanceId>,
    #[doc(hidden)]
    pub add: bool,
    #[doc(hidden)]
    pub remove: bool,
    #[doc(hidden)]
    pub stack: Vec<String>,
}

/// Called by the Instance metamethods on entry. One relaxed load when tracing is off.
#[inline]
pub fn enter(state: *mut mlua::ffi::lua_State) {
    if ENABLED.load(Ordering::Relaxed) {
        CURRENT.with(|current| current.set(state));
    }
}

/// The innermost `depth` Luau frames of the thread last entered through a metamethod.
#[doc(hidden)]
pub fn stack(depth: usize) -> Vec<String> {
    let state = CURRENT.with(Cell::get);
    let mut frames = Vec::new();
    // (a thread that is not running is a stale one: the write came from the engine, not from Luau)
    if state.is_null() || unsafe { mlua::ffi::lua_status(state) } != mlua::ffi::LUA_OK {
        return frames;
    }
    unsafe {
        let mut debug: mlua::ffi::lua_Debug = std::mem::zeroed();
        let mut level: c_int = 0;
        while level < 60 && frames.len() < depth && mlua::ffi::lua_getinfo(state, level, c"sl".as_ptr(), &mut debug) != 0 {
            level += 1;
            if debug.short_src.is_null() || debug.currentline < 0 {
                continue;
            }
            let source = CStr::from_ptr(debug.short_src).to_string_lossy();
            // (C functions and the engine's own Luau, the prelude, are not the writer)
            if source == "[C]" || source.starts_with("r-engine.") || source.starts_with("r-interface.") || source.contains("prelude") {
                continue;
            }
            // (a chunk loaded from a string is named `[string "Path"]`)
            let source = source.strip_prefix("[string \"").and_then(|inner| inner.strip_suffix("\"]")).unwrap_or(&source);
            frames.push(format!("{source}:{}", debug.currentline));
        }
    }
    frames
}
