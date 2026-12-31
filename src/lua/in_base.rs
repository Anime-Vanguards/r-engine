//! What the crate `vm` has of `lua`, which itself is in `engine`



/// `read`s the innermost frame of a script's Luau on `state`: its chunk's name without `=` or `@`, the VM's id of the chunk
/// (`short_src`: what its error positions say, long names cut as it cuts them) and the line.
///
/// # Safety
/// `state` must be a live thread of the running VM.
#[doc(hidden)]
pub unsafe fn script_frame<T>(state: *mut crate::luau::ffi::lua_State, read: impl FnOnce(&str, &str, std::ffi::c_int) -> T) -> Option<T> {
    use crate::luau::ffi;
    unsafe {
        let mut debug: ffi::lua_Debug = std::mem::zeroed();
        let mut level = 0;
        while level < 128 && ffi::lua_getinfo(state, level, c"sl".as_ptr(), &mut debug) != 0 {
            level += 1;
            // (a C function has no line)
            if debug.currentline < 0 || debug.source.is_null() || debug.short_src.is_null() {
                continue;
            }
            let source = std::ffi::CStr::from_ptr(debug.source).to_string_lossy();
            let chunk = source.strip_prefix('=').or_else(|| source.strip_prefix('@')).unwrap_or(&source);
            if chunk == "[C]" || chunk.starts_with("r-interface.") || chunk.starts_with("r-engine.") {
                continue;
            }
            // (it may point into `debug`'s own buffer)
            let id = std::ffi::CStr::from_ptr(debug.short_src).to_string_lossy();
            return Some(read(chunk, &id, debug.currentline));
        }
    }
    None
}
