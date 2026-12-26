//! What the crate `luacore` has of `lua::holders`, which itself is in `engine`

use mlua::ffi;
use std::ffi::CStr;
use std::ffi::c_int;

#[doc(hidden)]
pub const REGISTRY: c_int = ffi::LUA_REGISTRYINDEX;

/// lua_State fields read to walk a suspended thread's whole stack (lstate.h: 7 header bytes, then `top`, `base`,
/// `global`, `ci`, `stack_last`, `stack`); checked against the running thread before use.
#[doc(hidden)]
pub const TOP_OFFSET: usize = 8;
const BASE_OFFSET: usize = 16;
const STACK_LAST_OFFSET: usize = 40;
#[doc(hidden)]
pub const STACK_OFFSET: usize = 48;
#[doc(hidden)]
pub const TVALUE_SIZE: usize = 16;

/// Ways printed per group, and full examples per way
#[doc(hidden)]
pub const WAYS: usize = 12;

#[doc(hidden)]
pub struct Node {
    #[doc(hidden)]
    pub parent: u32,
    #[doc(hidden)]
    pub label: String,
}

#[doc(hidden)]
pub unsafe fn read_ptr(thread: *mut ffi::lua_State, offset: usize) -> usize {
    unsafe { std::ptr::read_unaligned((thread as *const u8).add(offset) as *const usize) }
}

/// Whether the lua_State layout above holds for `state` (its top and base agree with lua_gettop).
#[doc(hidden)]
pub unsafe fn layout_holds(state: *mut ffi::lua_State) -> bool {
    unsafe {
        let top = read_ptr(state, TOP_OFFSET);
        let base = read_ptr(state, BASE_OFFSET);
        let stack = read_ptr(state, STACK_OFFSET);
        let last = read_ptr(state, STACK_LAST_OFFSET);
        top >= base
            && (top - base) / TVALUE_SIZE == ffi::lua_gettop(state) as usize
            && (top - base) % TVALUE_SIZE == 0
            && stack <= base
            && (base - stack) % TVALUE_SIZE == 0
            && last >= top
    }
}

/// Whether a value of this type can hold others or be a target
#[doc(hidden)]
pub fn collectable(kind: c_int) -> bool {
    matches!(kind, ffi::LUA_TTABLE | ffi::LUA_TFUNCTION | ffi::LUA_TTHREAD | ffi::LUA_TUSERDATA)
}

/// The array index (from 1) of entry `at` of the walk's tables. mlua's Integer is 32 bits on wasm32, so the conversion
/// is checked rather than cast: an index past the VM's C int fails with mlua-sys's own message on every target.
#[doc(hidden)]
pub fn array_index(at: usize) -> ffi::lua_Integer {
    at.checked_add(1).and_then(|index| ffi::lua_Integer::try_from(index).ok()).expect("cannot convert index from lua_Integer")
}

#[doc(hidden)]
pub fn source_of(debug: &ffi::lua_Debug) -> String {
    if debug.short_src.is_null() {
        return "?".into();
    }
    let source = unsafe { CStr::from_ptr(debug.short_src) }.to_string_lossy();
    source.strip_prefix("[string \"").and_then(|inner| inner.strip_suffix("\"]")).unwrap_or(&source).to_string()
}

/// Numbers in a way replaced by '#', so ways that differ only by an id or an index count together.
#[doc(hidden)]
pub fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_number = false;
    for c in text.chars() {
        if c.is_ascii_digit() || (in_number && c == '.') {
            if !in_number {
                out.push('#');
                in_number = true;
            }
        } else {
            in_number = false;
            out.push(c);
        }
    }
    out
}
