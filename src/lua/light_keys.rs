//! Register the engine's light keys in stable order before freezing the VM hash index.
//! Late keys share a fallback hash slot, counted for the determinism tests.

use crate::luau::{ffi::*, prelude::*};

/// Tests: where each key that hashed into the shared slot was first used, by its address (a backtrace each)
#[doc(hidden)]
pub fn watch_fallbacks() -> &'static std::sync::Mutex<Vec<(usize, String)>> {
    static SEEN: std::sync::Mutex<Vec<(usize, String)>> = std::sync::Mutex::new(Vec::new());
    unsafe extern "C-unwind" fn seen(key: *const std::ffi::c_void) {
        let mut seen = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !seen.iter().any(|(at, _)| *at == key as usize) {
            seen.push((key as usize, std::backtrace::Backtrace::force_capture().to_string()));
        }
    }
    // SAFETY: a process-wide hook the vendored Luau calls with a key's address
    unsafe { lua_setlightudfallbackhook(Some(seen)) };
    &SEEN
}

static REGISTERED: std::sync::OnceLock<()> = std::sync::OnceLock::new();

/// Finish registration for hosts that start a VM without an Emulator.
pub fn keys_registered() {
    if REGISTERED.get().is_none() {
        Lua::new().and_then(|lua| register_keys(&lua)).expect("register engine light keys");
    }
}

/// Use the VM being mounted so normal startup needs no scratch VM.
#[doc(hidden)]
pub fn register_keys(lua: &Lua) -> LuaResult<()> {
    if REGISTERED.get().is_none() {
        let keys = lua.create_table()?;
        for key in [super::modules::private_marker(), super::signal_marker_ptr()] {
            keys.raw_put(LuaValue::LightUserData(key), LuaValue::Boolean(true))?;
        }
        REGISTERED.get_or_init(|| unsafe { lua_closelightudkeys() });
    }
    Ok(())
}

/// How many hashes of a key inside the module used the shared slot so far (a key registered too late)
pub fn fallbacks() -> u32 {
    // SAFETY: an atomic counter's read
    unsafe { lua_lightudfallbacks() }
}
