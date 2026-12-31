// SPDX-License-Identifier: GPL-2.0-or-later
use crate::ffi::*;
use std::ffi::{c_char, c_void};
pub(crate) type State = *mut lua_State;
unsafe extern "C-unwind" {
    pub fn rl_protected(l: State, run: unsafe extern "C-unwind" fn(State, *mut c_void), data: *mut c_void) -> i32;
    pub fn rl_call(l: State, nargs: i32) -> i32;
    pub fn rl_callback_host(l: State) -> i32;
    pub fn rl_callback(l: State) -> i32;
    pub fn rl_callback_served(l: State) -> i32;
    pub fn rl_finalize(l: State, co: State) -> i32;
    pub fn rl_resetthread(l: State) -> i32;
    pub fn rl_copyref(l: State, source: i32) -> i32;
    pub fn rl_refpointer(l: State, root: i32) -> *const c_void;
    pub fn rl_readnumberkey(l: State, table: i32, key: f64, number: *mut f64, root: *mut i32) -> i32;
    pub fn rl_writenumberkey(l: State, table: i32, key: f64, source: i32, number: f64) -> i32;
    pub fn rl_interrupt(l: State, gc: i32);
    pub fn rl_open(l: State) -> i32;
    pub fn rl_sandbox(l: State, thread: i32) -> i32;
    pub fn rl_string(l: State, s: *const c_char, n: usize) -> i32;
    pub fn rl_tostring(l: State) -> i32;
    pub fn rl_ref(l: State, index: i32) -> i32;
    pub fn rl_table(l: State, array: i32, hash: i32) -> i32;
    pub fn rl_access(l: State, set: i32, raw: i32) -> i32;
    pub fn rl_closure(l: State, f: lua_CFunction, name: *const c_char, n: i32, k: Option<lua_Continuation>) -> i32;
    pub fn rl_userdata(l: State, size: usize, tag: i32, dtor: Option<lua_Destructor>) -> *mut c_void;
    pub fn rl_buffer(l: State, size: usize) -> *mut c_void;
    pub fn rl_thread(l: State) -> State;
    pub fn rl_load(l: State, name: *const c_char, data: *const c_char, size: usize, env: i32) -> i32;
    pub fn rl_free(data: *mut c_void);
    #[cfg(test)]
    fn rl_layout(id: i32) -> usize;
}
#[test]
fn headers_match() {
    let sizes = [
        size_of::<lua_Debug>(),
        size_of::<lua_Callbacks>(),
        size_of::<lua_WorkCounters>(),
        size_of::<lua_CompileOptions>(),
        size_of::<lua_ProfileFunction>(),
        size_of::<lua_ProfileNode>(),
        size_of::<lua_ProfileCacheSite>(),
        size_of::<luaL_Strbuf>(),
        size_of::<lua_ProfileBuiltinSite>(),
        size_of::<lua_ProfileColdObject>(),
        size_of::<lua_ProfileColdPayer>(),
        size_of::<lua_ProfileInline>(),
        size_of::<lua_ProfilePhaseLines>(),
        size_of::<luaL_Reg>(),
    ];
    for (i, size) in sizes.iter().enumerate() {
        assert_eq!(*size, unsafe { rl_layout(i as i32) }, "layout {i}");
    }
}

unsafe extern "C-unwind" {
    pub fn rl_forward(l: State) -> i32;
    pub fn rl_continue(l: State, status: i32) -> i32;
    pub fn rl_gc(l: State, op: i32) -> i32;
}
