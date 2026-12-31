//! What the crate `vm` has of `trace`, which itself is in `engine`

use super::*;
use std::cell::Cell;
use std::ffi::CStr;
use std::os::raw::c_int;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;

#[doc(hidden)]
pub static ENABLED: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// The Lua thread of the innermost Instance metamethod or Instance.new now running, null outside one (set by [`enter`], only
    /// while tracing)
    static CURRENT: Cell<*mut crate::luau::ffi::lua_State> = const { Cell::new(std::ptr::null_mut()) };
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

/// Called by the Instance metamethods and Instance.new on entry; what it gives back is held until the call ends, when the thread
/// of the call around it, or none, is the one that writes. One relaxed load when tracing is off.
#[inline]
#[must_use]
pub fn enter(state: *mut crate::luau::ffi::lua_State) -> Entered {
    Entered(ENABLED.load(Ordering::Relaxed).then(|| CURRENT.with(|current| current.replace(state))))
}

/// A call [`enter`] noted, with the thread of the one around it.
pub struct Entered(Option<*mut crate::luau::ffi::lua_State>);

impl Drop for Entered {
    #[inline]
    fn drop(&mut self) {
        if let Some(outer) = self.0 {
            CURRENT.with(|current| current.set(outer));
        }
    }
}

/// The innermost `depth` Luau frames of the thread that writes: the one an Instance metamethod or Instance.new runs on, else
/// `running`, the thread of the engine function the binding now runs (a method called through its value); the VM's main thread, which has
/// no frames, when no script's call is running.
#[doc(hidden)]
pub fn stack(depth: usize, running: *mut crate::luau::ffi::lua_State) -> Vec<String> {
    let entered = CURRENT.with(Cell::get);
    let state = if entered.is_null() { running } else { entered };
    let mut frames = Vec::new();
    if state.is_null() || unsafe { crate::luau::ffi::lua_status(state) } != crate::luau::ffi::LUA_OK {
        return frames;
    }
    unsafe {
        let mut debug: crate::luau::ffi::lua_Debug = std::mem::zeroed();
        let mut level: c_int = 0;
        while level < 60 && frames.len() < depth && crate::luau::ffi::lua_getinfo(state, level, c"sl".as_ptr(), &mut debug) != 0 {
            level += 1;
            if debug.short_src.is_null() || debug.currentline < 0 {
                continue;
            }
            let source = CStr::from_ptr(debug.short_src).to_string_lossy();
            // (C functions and the engine's own Luau are not the writer)
            if crate::in_base::engine_chunk(source.as_ref()) {
                continue;
            }
            // (a chunk loaded from a string is named `[string "Path"]`)
            let source = source.strip_prefix("[string \"").and_then(|inner| inner.strip_suffix("\"]")).unwrap_or(&source);
            frames.push(format!("{source}:{}", debug.currentline));
        }
    }
    frames
}
