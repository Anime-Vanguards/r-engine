// SPDX-License-Identifier: GPL-2.0-or-later
//! Direct declarations for patched Luau 0.751. See vendor/luau0-src/luau/LICENSE.txt.
//! Raw functions require valid stack indices, ownership, stack space and a protected
//! boundary for any operation that can raise. Never jump across live Rust guards.
#![allow(non_snake_case, non_camel_case_types, clippy::missing_safety_doc)]
use std::ffi::{c_char, c_int, c_void};
include!(concat!(env!("OUT_DIR"), "/limits.rs"));
pub const LUA_REGISTRYINDEX: i32 = -LUAI_MAXHOSTCSTACK - 2000;
pub const LUA_ENVIRONINDEX: i32 = LUA_REGISTRYINDEX - 1;
pub const LUA_GLOBALSINDEX: i32 = LUA_REGISTRYINDEX - 2;
pub const LUA_IDSIZE: i32 = 256;
pub const LUA_MINSTACK: i32 = 20;
pub const LUA_BUFFERSIZE: i32 = 512;
pub const LUA_UTAG_LIMIT: i32 = 128;
pub const LUA_LUTAG_LIMIT: i32 = 128;
pub const LUA_MEMORY_CATEGORIES: i32 = 256;
pub type lua_Integer = i32;
pub type lua_Number = f64;
pub type lua_Unsigned = u32;
pub type lua_CompileConstant = *mut c_void;
pub type luaL_Buffer = luaL_Strbuf;
#[repr(C)]
pub struct lua_State {
    _opaque: [u8; 0],
}

pub const LUA_MULTRET: i32 = -1;
pub const LUA_TNONE: i32 = -1;
pub const LUA_FLOATMODE_THREAD: i32 = 0;
pub const LUA_FLOATMODE_FLUSH: i32 = 1;
pub const LUA_FLOATMODE_KEEP: i32 = 2;
pub const LUA_WORK_COLDCFUNCS: i32 = 255;
pub const LUA_WORK_COLDHOSTFUNCS: i32 = 254;
pub const LUA_WORK_RAREPROTOS: i32 = 253;
pub const LUA_WORK_SCANNED: i32 = 252;
pub const LUA_WORK_MOVED: i32 = 251;
pub const LUA_WORK_STRBYTES: i32 = 250;
pub const LUA_WORK_STRSCANNED: i32 = 249;
pub const LUA_WORK_MATCHSTEPS: i32 = 248;
pub const LUA_WORK_BUFBYTES: i32 = 247;
pub const LUA_WORK_ALLOCBYTES: i32 = 246;
pub const LUA_WORK_GCOBJECTS: i32 = 245;
pub const LUA_WORK_LIBOBJECTS: i32 = 244;
pub const LUA_WORK_CASEBYTES: i32 = 243;
pub const LUA_WORK_UTF8BYTES: i32 = 242;
pub const LUA_WORK_UTF8CHARS: i32 = 241;
pub const LUA_WORK_STRCHARS: i32 = 240;
pub const LUA_WORK_BYTEVALUES: i32 = 239;
pub const LUA_WORK_BUFFERS: i32 = 238;
pub const LUA_WORK_MATCHCLASSES: i32 = 237;
pub const LUA_WORK_HASHREHASHED: i32 = 236;
pub const LUA_WORK_LARGEBLOCKS: i32 = 235;
pub const LUA_WORK_BUFFRESH: i32 = 234;
pub const LUA_WORK_BUFBIGCOPY: i32 = 233;
pub const LUA_WORK_LARGEBUFFER: i32 = 232;
pub const LUA_WORK_BUFDRAMCOPY: i32 = 231;
pub const LUA_WORK_SCRIPTERRORS: i32 = 230;
pub const LUA_WORK_VMCALLS: i32 = 229;
pub const LUA_WORK_RARECFUNCS: i32 = 228;
pub const LUA_WORK_RAREHOSTFUNCS: i32 = 227;
pub const LUA_WORK_COLDLINES: i32 = 226;
pub const LUA_WORK_COLDMOVED: i32 = 225;
pub const LUA_WORK_COLDFEW: i32 = 224;
pub const LUA_WORK_FIELDHITS: i32 = 223;
pub const LUA_WORK_FIRSTSLOT: i32 = 223;
pub const LUA_WORK_DATA: i32 = 219;
pub const LUA_WORK_DATARAN: i32 = 222;
pub const LUA_WORK_DATAROOM: i32 = 221;
pub const LUA_PROFILE_EXEMPT: i32 = 1;
pub const LUA_PROFILE_NATIVE: i32 = 2;
pub const LUA_PROFILE_HIT: i32 = 0;
pub const LUA_PROFILE_REPREDICTED: i32 = 1;
pub const LUA_PROFILE_ABSENT: i32 = 2;
pub const LUA_PROFILE_INSERTED: i32 = 3;
pub const LUA_PROFILE_REHASHED: i32 = 4;
pub const LUA_PROFILE_METATABLE: i32 = 5;
pub const LUA_PROFILE_METAFUNCTION: i32 = 6;
pub const LUA_PROFILE_UNSAFEENV: i32 = 7;
pub const LUA_PROFILE_NOTTABLE: i32 = 8;
pub const LUA_PROFILE_READONLY: i32 = 9;
pub const LUA_PROFILE_CACHES: i32 = 10;
pub const LUA_PROFILE_DEPTHS: i32 = 4;
pub const LUA_PROFILE_HANDLERS: i32 = 4;
pub const LUA_PROFILE_DECLINE_ARGS: i32 = 0;
pub const LUA_PROFILE_DECLINE_TYPES: i32 = 1;
pub const LUA_PROFILE_DECLINE_RESULTS: i32 = 2;
pub const LUA_PROFILE_DECLINE_GCDEBT: i32 = 3;
pub const LUA_PROFILE_DECLINE_UNSAFEENV: i32 = 4;
pub const LUA_PROFILE_DECLINE_VALUES: i32 = 5;
pub const LUA_PROFILE_DECLINES: i32 = 6;
pub const LUA_PROFILE_SPLITS: i32 = 5;
pub const LUA_PROFILE_COLD: i32 = 0;
pub const LUA_PROFILE_COLLECTOR: i32 = 1;
pub const LUA_PROFILE_STUDIO: i32 = 2;
pub const LUA_PROFILE_DEFAULTED: i32 = 3;
pub const LUA_PROFILE_DISPATCH: i32 = 4;
pub const LUA_COLD_TABLE: i32 = 0;
pub const LUA_COLD_CFUNCTION: i32 = 1;
pub const LUA_COLD_HOSTFUNCTION: i32 = 2;
pub const LUA_PROFILECALL_ENTER: i32 = 0;
pub const LUA_PROFILECALL_LEAVE: i32 = 1;
pub const LUA_ALLOC_OTHER: i32 = 0;
pub const LUA_ALLOC_OBJECT: i32 = 1;
pub const LUA_ALLOC_TABLE: i32 = 2;
pub const LUA_ALLOC_THREAD: i32 = 3;
pub const LUA_ALLOC_STRINGS: i32 = 4;
pub const LUA_ALLOC_PROTO: i32 = 5;
pub const LUA_NOREF: i32 = -1;
pub const LUA_REFNIL: i32 = 0;
pub const LUA_OK: i32 = 0;
pub const LUA_YIELD: i32 = 1;
pub const LUA_ERRRUN: i32 = 2;
pub const LUA_ERRSYNTAX: i32 = 3;
pub const LUA_ERRMEM: i32 = 4;
pub const LUA_ERRERR: i32 = 5;
pub const LUA_BREAK: i32 = 6;
pub const LUA_CORUN: i32 = 0;
pub const LUA_COSUS: i32 = 1;
pub const LUA_CONOR: i32 = 2;
pub const LUA_COFIN: i32 = 3;
pub const LUA_COERR: i32 = 4;
pub const LUA_TNIL: i32 = 0;
pub const LUA_TBOOLEAN: i32 = 1;
pub const LUA_TLIGHTUSERDATA: i32 = 2;
pub const LUA_TNUMBER: i32 = 3;
pub const LUA_TVECTOR: i32 = 4;
pub const LUA_TSTRING: i32 = 5;
pub const LUA_TTABLE: i32 = 6;
pub const LUA_TFUNCTION: i32 = 7;
pub const LUA_TUSERDATA: i32 = 8;
pub const LUA_TTHREAD: i32 = 9;
pub const LUA_TBUFFER: i32 = 10;
pub const LUA_TCLASS: i32 = 11;
pub const LUA_TOBJECT: i32 = 12;
pub const LUA_TDEADKEY: i32 = 13;
pub const LUA_TPROTO: i32 = 14;
pub const LUA_TUPVAL: i32 = 15;
pub const LUA_T_ALL: i32 = 16;
pub const LUA_T_COUNT: i32 = LUA_TDEADKEY;
pub const LUA_GCSTOP: i32 = 0;
pub const LUA_GCRESTART: i32 = 1;
pub const LUA_GCCOLLECT: i32 = 2;
pub const LUA_GCCOUNT: i32 = 3;
pub const LUA_GCCOUNTB: i32 = 4;
pub const LUA_GCISRUNNING: i32 = 5;
pub const LUA_GCSTEP: i32 = 6;
pub const LUA_GCSETGOAL: i32 = 7;
pub const LUA_GCSETSTEPMUL: i32 = 8;
pub const LUA_GCSETSTEPSIZE: i32 = 9;
pub const LUA_GCISPAUSED: i32 = 10;
pub type lua_CFunction = unsafe extern "C-unwind" fn(L: *mut lua_State) -> c_int;
pub type lua_Continuation = unsafe extern "C-unwind" fn(L: *mut lua_State, status: c_int) -> c_int;
pub type lua_Alloc = unsafe extern "C" fn(ud: *mut c_void, ptr: *mut c_void, osize: usize, nsize: usize) -> *mut c_void;
pub type lua_CageAlloc =
    unsafe extern "C" fn(ud: *mut c_void, ptr: *mut c_void, osize: usize, nsize: usize, r#type: c_int) -> *mut c_void;
pub type lua_Destructor = unsafe extern "C" fn(L: *mut lua_State, userdata: *mut c_void);
pub type lua_CategoryName = unsafe extern "C" fn(L: *mut lua_State, memcat: u8) -> *const c_char;
pub type lua_FenvGuard = unsafe extern "C-unwind" fn(L: *mut lua_State, change: c_int);
pub type lua_UserdataMark = unsafe extern "C-unwind" fn(L: *mut lua_State, ud: *mut c_void);
pub type lua_EmbedderMark = unsafe extern "C-unwind" fn(L: *mut lua_State, r#ref: c_int);
pub type lua_EmbedderGc = unsafe extern "C-unwind" fn(L: *mut lua_State, markref: Option<lua_EmbedderMark>) -> c_int;
pub type lua_UserdataDirectAccess =
    unsafe extern "C-unwind" fn(L: *mut lua_State, data: *mut c_void, atom: c_int, cachedslot: *mut u16, utag: c_int);
pub type lua_UserdataDirectNamecall = unsafe extern "C-unwind" fn(
    L: *mut lua_State,
    data: *mut c_void,
    atom: c_int,
    cachedslot: *mut u16,
    utag: c_int,
) -> c_int;
pub type lua_UserdataDirectFieldGet = unsafe extern "C-unwind" fn(ud: *mut c_void, result: *mut c_void);
pub type lua_Hook = unsafe extern "C-unwind" fn(L: *mut lua_State, ar: *mut lua_Debug);
pub type lua_Coverage = unsafe extern "C-unwind" fn(
    context: *mut c_void,
    function: *const c_char,
    linedefined: c_int,
    depth: c_int,
    hits: *const c_int,
    size: usize,
);
pub type lua_CounterFunction =
    unsafe extern "C-unwind" fn(context: *mut c_void, function: *const c_char, linedefined: c_int);
pub type lua_CounterValue = unsafe extern "C-unwind" fn(context: *mut c_void, kind: c_int, line: c_int, hits: u64);
#[repr(C)]
#[derive(Clone, Copy)]
pub struct lua_WorkCounters {
    pub ops: [u64; 256],
    pub allocated: u64,
    pub ccalls: u64,
    pub tmcalls: u64,
    pub hostops: [u64; 256],
    pub hostcalls: u64,
    pub objects: u64,
    pub stored: u64,
    pub rehashed: u64,
    pub hostnanos: i64,
    pub muted: u64,
    pub vectormagnitudes: u64,
    pub vectorunits: u64,
    pub vectormethods: u64,
    pub slowimports: u64,
    pub nativeops: [u64; 256],
    pub numtostr: u64,
    pub sortcompares: u64,
    pub sortcalls: u64,
    pub createitems: u64,
    pub cloneitems: u64,
    pub concatitems: u64,
    pub splitparts: u64,
    pub formats: u64,
    pub formatspecs: u64,
    pub newstrings: u64,
    pub coldtables: u64,
    pub coldclosures: u64,
    pub coldprotos: u64,
    pub coldcode: u64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct lua_ProfileCacheSite {
    pub pc: c_int,
    pub op: c_int,
    pub key: c_int,
    pub phase: c_int,
    pub node: c_int,
    pub charged: f64,
    pub firsttouch: f64,
    pub presized: f64,
    pub outcomes: [u64; LUA_PROFILE_CACHES as usize],
    pub depths: [u64; LUA_PROFILE_DEPTHS as usize],
    pub handlers: [c_int; LUA_PROFILE_HANDLERS as usize],
    pub handlercounts: [u64; LUA_PROFILE_HANDLERS as usize],
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct lua_ProfileBuiltinSite {
    pub pc: c_int,
    pub builtin: c_int,
    pub phase: c_int,
    pub node: c_int,
    pub charged: f64,
    pub fastequivalent: f64,
    pub fast: u64,
    pub declines: [u64; LUA_PROFILE_DECLINES as usize],
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct lua_ProfileInline {
    pub function: c_int,
    pub firstpc: c_int,
    pub lastpc: c_int,
    pub parent: c_int,
    pub entries: u64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct lua_ProfilePhaseLines {
    pub phase: c_int,
    pub counts: *const u64,
    pub work: *const f64,
    pub cold: *const f64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct lua_ProfileFunction {
    pub source: *const c_char,
    pub name: *const c_char,
    pub linedefined: c_int,
    pub flags: c_int,
    pub sizecode: c_int,
    pub code: *const u32,
    pub lines: *const c_int,
    pub counts: *const u64,
    pub work: *const f64,
    pub ncaches: c_int,
    pub caches: *const lua_ProfileCacheSite,
    pub nbuiltins: c_int,
    pub builtins: *const lua_ProfileBuiltinSite,
    pub nativeentries: u64,
    pub nativework: f64,
    pub ninlines: c_int,
    pub inlines: *const lua_ProfileInline,
    pub split: *const f64,
    pub exclusive: *const f64,
    pub nphaselines: c_int,
    pub phaselines: *const lua_ProfilePhaseLines,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct lua_ProfileNode {
    pub parent: c_int,
    pub function: c_int,
    pub callpc: c_int,
    pub calls: u64,
    pub insns: u64,
    pub work: f64,
    pub split: [f64; 5],
    pub exclusive: f64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct lua_ProfileColdPayer {
    pub function: c_int,
    pub pc: c_int,
    pub cost: f64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct lua_ProfileColdObject {
    pub kind: c_int,
    pub function: c_int,
    pub pc: c_int,
    pub cost: f64,
    pub frames: u64,
    pub sharedframes: u64,
    pub npayers: c_int,
    pub payers: *const lua_ProfileColdPayer,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct lua_Debug {
    pub name: *const c_char,
    pub what: *const c_char,
    pub source: *const c_char,
    pub short_src: *const c_char,
    pub linedefined: c_int,
    pub currentline: c_int,
    pub protoid: c_int,
    pub bytecodeid: c_int,
    pub nupvals: u8,
    pub nparams: u8,
    pub isvararg: c_char,
    pub userdata: *mut c_void,
    pub ssbuf: [c_char; LUA_IDSIZE as usize],
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct lua_Callbacks {
    pub userdata: *mut c_void,
    pub interrupt: Option<unsafe extern "C-unwind" fn(L: *mut lua_State, gc: c_int)>,
    pub panic: Option<unsafe extern "C-unwind" fn(L: *mut lua_State, errcode: c_int)>,
    pub userthread: Option<unsafe extern "C-unwind" fn(LP: *mut lua_State, L: *mut lua_State)>,
    pub useratom: Option<unsafe extern "C-unwind" fn(L: *mut lua_State, s: *const c_char, l: usize) -> i16>,
    pub userfinalizer: Option<unsafe extern "C-unwind" fn(L: *mut lua_State, co: *mut lua_State)>,
    pub debugbreak: Option<unsafe extern "C-unwind" fn(L: *mut lua_State, ar: *mut lua_Debug)>,
    pub debugstep: Option<unsafe extern "C-unwind" fn(L: *mut lua_State, ar: *mut lua_Debug)>,
    pub debuginterrupt: Option<unsafe extern "C-unwind" fn(L: *mut lua_State, ar: *mut lua_Debug)>,
    pub debugprotectederror: Option<unsafe extern "C-unwind" fn(L: *mut lua_State)>,
    pub onallocate: Option<
        unsafe extern "C-unwind" fn(
            L: *mut lua_State,
            block: *mut c_void,
            osize: usize,
            nsize: usize,
            memcat: u8,
            tt: c_int,
            tag: c_int,
        ),
    >,
    pub preresume: Option<unsafe extern "C-unwind" fn(L: *mut lua_State)>,
    pub postresume: Option<unsafe extern "C-unwind" fn(L: *mut lua_State)>,
    pub onfree: Option<unsafe extern "C-unwind" fn(L: *mut lua_State, block: *mut c_void)>,
}
unsafe extern "C-unwind" {
    pub fn lua_newstate(allocator: lua_Alloc, ud: *mut c_void) -> *mut lua_State;
    pub fn lua_close(L: *mut lua_State);
    pub fn lua_newthread(L: *mut lua_State) -> *mut lua_State;
    pub fn lua_mainthread(L: *mut lua_State) -> *mut lua_State;
    pub fn lua_resetthread(L: *mut lua_State);
    pub fn lua_isthreadreset(L: *mut lua_State) -> c_int;
    pub fn lua_absindex(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_gettop(L: *mut lua_State) -> c_int;
    pub fn lua_settop(L: *mut lua_State, idx: c_int);
    pub fn lua_pushvalue(L: *mut lua_State, idx: c_int);
    pub fn lua_remove(L: *mut lua_State, idx: c_int);
    pub fn lua_insert(L: *mut lua_State, idx: c_int);
    pub fn lua_replace(L: *mut lua_State, idx: c_int);
    pub fn lua_checkstack(L: *mut lua_State, sz: c_int) -> c_int;
    pub fn lua_hostcheckstack(L: *mut lua_State, sz: c_int) -> c_int;
    pub fn lua_rawcheckstack(L: *mut lua_State, sz: c_int);
    pub fn lua_xmove(from: *mut lua_State, to: *mut lua_State, n: c_int);
    pub fn lua_xpush(from: *mut lua_State, to: *mut lua_State, idx: c_int);
    pub fn lua_isnumber(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_isstring(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_iscfunction(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_isLfunction(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_isuserdata(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_type(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_typename(L: *mut lua_State, tp: c_int) -> *const c_char;
    pub fn lua_equal(L: *mut lua_State, idx1: c_int, idx2: c_int) -> c_int;
    pub fn lua_rawequal(L: *mut lua_State, idx1: c_int, idx2: c_int) -> c_int;
    pub fn lua_lessthan(L: *mut lua_State, idx1: c_int, idx2: c_int) -> c_int;
    pub fn lua_tonumberx(L: *mut lua_State, idx: c_int, isnum: *mut c_int) -> f64;
    pub fn lua_tointegerx(L: *mut lua_State, idx: c_int, isnum: *mut c_int) -> c_int;
    pub fn lua_tounsignedx(L: *mut lua_State, idx: c_int, isnum: *mut c_int) -> u32;
    pub fn lua_tovector(L: *mut lua_State, idx: c_int) -> *const f32;
    pub fn lua_toboolean(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_tolstring(L: *mut lua_State, idx: c_int, len: *mut usize) -> *const c_char;
    pub fn lua_tostringatom(L: *mut lua_State, idx: c_int, atom: *mut c_int) -> *const c_char;
    pub fn lua_tolstringatom(L: *mut lua_State, idx: c_int, len: *mut usize, atom: *mut c_int) -> *const c_char;
    pub fn lua_namecallatom(L: *mut lua_State, atom: *mut c_int) -> *const c_char;
    pub fn lua_objlen(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_tocfunction(L: *mut lua_State, idx: c_int) -> Option<lua_CFunction>;
    pub fn lua_tolightuserdata(L: *mut lua_State, idx: c_int) -> *mut c_void;
    pub fn lua_tolightuserdatatagged(L: *mut lua_State, idx: c_int, tag: c_int) -> *mut c_void;
    pub fn lua_touserdata(L: *mut lua_State, idx: c_int) -> *mut c_void;
    pub fn lua_touserdatatagged(L: *mut lua_State, idx: c_int, tag: c_int) -> *mut c_void;
    pub fn lua_userdatatag(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_lightuserdatatag(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_tothread(L: *mut lua_State, idx: c_int) -> *mut lua_State;
    pub fn lua_tobuffer(L: *mut lua_State, idx: c_int, len: *mut usize) -> *mut c_void;
    pub fn lua_topointer(L: *mut lua_State, idx: c_int) -> *const c_void;
    pub fn lua_pushnil(L: *mut lua_State);
    pub fn lua_pushnumber(L: *mut lua_State, n: f64);
    pub fn lua_pushinteger(L: *mut lua_State, n: c_int);
    pub fn lua_pushunsigned(L: *mut lua_State, n: u32);
    pub fn lua_pushvector(L: *mut lua_State, x: f32, y: f32, z: f32);
    pub fn lua_pushlstring(L: *mut lua_State, s: *const c_char, l: usize);
    pub fn lua_pushstring(L: *mut lua_State, s: *const c_char);
    #[cfg(any(windows, target_arch = "wasm32", target_arch = "x86_64", target_arch = "x86", target_vendor = "apple"))]
    pub fn lua_pushvfstring(L: *mut lua_State, fmt: *const c_char, argp: *mut c_void) -> *const c_char;
    pub fn lua_pushfstringL(L: *mut lua_State, fmt: *const c_char, ...) -> *const c_char;
    pub fn lua_pushcclosurek(
        L: *mut lua_State,
        r#fn: lua_CFunction,
        debugname: *const c_char,
        nup: c_int,
        cont: Option<lua_Continuation>,
    );
    pub fn lua_pushboolean(L: *mut lua_State, b: c_int);
    pub fn lua_pushthread(L: *mut lua_State) -> c_int;
    pub fn lua_pushlightuserdatatagged(L: *mut lua_State, p: *mut c_void, tag: c_int);
    pub fn lua_newuserdatatagged(L: *mut lua_State, sz: usize, tag: c_int) -> *mut c_void;
    pub fn lua_newuserdatataggedwithmetatable(L: *mut lua_State, sz: usize, tag: c_int) -> *mut c_void;
    pub fn lua_newuserdatadtor(L: *mut lua_State, sz: usize, dtor: Option<lua_Destructor>) -> *mut c_void;
    pub fn lua_newbuffer(L: *mut lua_State, sz: usize) -> *mut c_void;
    pub fn lua_gettable(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_getfield(L: *mut lua_State, idx: c_int, k: *const c_char) -> c_int;
    pub fn lua_rawgetfield(L: *mut lua_State, idx: c_int, k: *const c_char) -> c_int;
    pub fn lua_rawget(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_rawgeti(L: *mut lua_State, idx: c_int, n: c_int) -> c_int;
    pub fn lua_rawgetptagged(L: *mut lua_State, idx: c_int, p: *mut c_void, tag: c_int) -> c_int;
    pub fn lua_createtable(L: *mut lua_State, narr: c_int, nrec: c_int);
    pub fn lua_setreadonly(L: *mut lua_State, idx: c_int, enabled: c_int);
    pub fn lua_getreadonly(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_setsafeenv(L: *mut lua_State, idx: c_int, enabled: c_int);
    pub fn lua_getmetatable(L: *mut lua_State, objindex: c_int) -> c_int;
    pub fn lua_getfenv(L: *mut lua_State, idx: c_int);
    pub fn lua_settable(L: *mut lua_State, idx: c_int);
    pub fn lua_setfield(L: *mut lua_State, idx: c_int, k: *const c_char);
    pub fn lua_rawsetfield(L: *mut lua_State, idx: c_int, k: *const c_char);
    pub fn lua_rawset(L: *mut lua_State, idx: c_int);
    pub fn lua_rawseti(L: *mut lua_State, idx: c_int, n: c_int);
    pub fn lua_rawsetptagged(L: *mut lua_State, idx: c_int, p: *mut c_void, tag: c_int);
    pub fn lua_setmetatable(L: *mut lua_State, objindex: c_int) -> c_int;
    pub fn lua_setfenv(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn luau_load(
        L: *mut lua_State,
        chunkname: *const c_char,
        data: *const c_char,
        size: usize,
        env: c_int,
    ) -> c_int;
    pub fn luau_loadlazy(
        L: *mut lua_State,
        chunkname: *const c_char,
        data: *const c_char,
        size: usize,
        env: c_int,
        owner: *mut c_void,
        release: Option<unsafe extern "C" fn(owner: *mut c_void)>,
    ) -> c_int;
    pub fn lua_call(L: *mut lua_State, nargs: c_int, nresults: c_int);
    pub fn lua_pcall(L: *mut lua_State, nargs: c_int, nresults: c_int, errfunc: c_int) -> c_int;
    pub fn lua_cpcall(L: *mut lua_State, func: lua_CFunction, ud: *mut c_void) -> c_int;
    pub fn lua_callyieldable(L: *mut lua_State, nargs: c_int, nresults: c_int) -> c_int;
    pub fn lua_pcallyieldable(L: *mut lua_State, nargs: c_int, nresults: c_int, errfunc: c_int) -> c_int;
    pub fn lua_yield(L: *mut lua_State, nresults: c_int) -> c_int;
    pub fn lua_break(L: *mut lua_State) -> c_int;
    pub fn lua_resume(L: *mut lua_State, from: *mut lua_State, narg: c_int) -> c_int;
    pub fn lua_resumeerror(L: *mut lua_State, from: *mut lua_State) -> c_int;
    pub fn lua_status(L: *mut lua_State) -> c_int;
    pub fn lua_isyieldable(L: *mut lua_State) -> c_int;
    pub fn lua_getthreaddata(L: *mut lua_State) -> *mut c_void;
    pub fn lua_setthreaddata(L: *mut lua_State, data: *mut c_void);
    pub fn lua_setthreadglobals(L: *mut lua_State, thread: *mut lua_State);
    pub fn lua_getthreadglobals(L: *mut lua_State, thread: *mut lua_State) -> c_int;
    pub fn lua_threadglobalspointer(thread: *mut lua_State) -> *const c_void;
    pub fn lua_setthreadowner(thread: *mut lua_State, owner: u32);
    pub fn lua_getthreadowner(thread: *mut lua_State) -> u32;
    pub fn lua_pushrandomstream(L: *mut lua_State);
    pub fn lua_costatus(L: *mut lua_State, co: *mut lua_State) -> c_int;
    pub fn lua_hasfinalizers(L: *mut lua_State) -> c_int;
    pub fn lua_pushfinalizerfunction(L: *mut lua_State, co: *mut lua_State, toclose: c_int);
    pub fn lua_addfinalizer(L: *mut lua_State, co: *mut lua_State, idx: c_int);
    pub fn lua_gc(L: *mut lua_State, what: c_int, data: c_int) -> c_int;
    pub fn lua_memorydump(L: *mut lua_State, file: *mut c_void, categoryName: Option<lua_CategoryName>);
    pub fn lua_workcounters(L: *mut lua_State) -> *const lua_WorkCounters;
    pub fn lua_workchildwrappers(L: *mut lua_State, count: usize);
    pub fn lua_setworkexempt(L: *mut lua_State, idx: c_int);
    pub fn lua_isworkexempt(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_setfenvguard(guard: Option<lua_FenvGuard>);
    pub fn lua_workhostnanos(L: *mut lua_State, nanos: c_int);
    pub fn lua_workmute(L: *mut lua_State, on: c_int);
    pub fn lua_setworkcounting(L: *mut lua_State, on: c_int);
    pub fn lua_setworknative(L: *mut lua_State, on: c_int);
    pub fn lua_setsafesandbox(L: *mut lua_State, idx: c_int);
    pub fn lua_setsafeglobalbase(L: *mut lua_State, idx: c_int);
    pub fn lua_setgcclock(
        L: *mut lua_State,
        clock: Option<unsafe extern "C-unwind" fn(ud: *mut c_void) -> f64>,
        ud: *mut c_void,
    );
    pub fn lua_setfloatmode(L: *mut lua_State, mode: c_int) -> c_int;
    pub fn lua_coldtracking(L: *mut lua_State, on: c_int);
    pub fn lua_coldframe(L: *mut lua_State);
    pub fn lua_workgetter(L: *mut lua_State, tag: c_int, field: c_int);
    pub fn lua_coldstep(L: *mut lua_State);
    pub fn lua_sethostcfunction(f: Option<lua_CFunction>);
    pub fn lua_sethostcfunctions(functions: *const lua_CFunction, count: c_int, trampoline: Option<lua_CFunction>);
    pub fn lua_setenginecfunction(f: Option<lua_CFunction>, served: c_int);
    pub fn lua_settypeofnames(L: *mut lua_State, idx: c_int, vectorname: *const c_char);
    pub fn lua_profilesplit(L: *mut lua_State, kinds: *const i8, nkinds: c_int, hostkinds: *const f64);
    pub fn lua_profilecoldobjects(
        L: *mut lua_State,
        each: Option<unsafe extern "C-unwind" fn(ud: *mut c_void, o: *const lua_ProfileColdObject)>,
        ud: *mut c_void,
    ) -> c_int;
    pub fn lua_profilebooknext(L: *mut lua_State, co: *mut lua_State);
    pub fn lua_profilecurrent(function: *mut c_int, pc: *mut c_int, node: *mut c_int, calls: *mut u64) -> c_int;
    pub fn lua_profileresumes(L: *mut lua_State) -> u64;
    pub fn lua_profilestart(
        L: *mut lua_State,
        stepping: c_int,
        prices: *const f64,
        nprices: c_int,
        hostwork: *const f64,
        hostdrained: *const f64,
    ) -> c_int;
    pub fn lua_profileprices(
        L: *mut lua_State,
        prices: *const f64,
        nprices: c_int,
        data: f64,
        table: c_int,
        hostmoved: f64,
    );
    pub fn lua_profilestop(L: *mut lua_State);
    pub fn lua_profilefunctions(
        L: *mut lua_State,
        each: Option<unsafe extern "C-unwind" fn(ud: *mut c_void, id: c_int, f: *const lua_ProfileFunction)>,
        ud: *mut c_void,
    ) -> c_int;
    pub fn lua_profilenodes(
        L: *mut lua_State,
        each: Option<unsafe extern "C-unwind" fn(ud: *mut c_void, id: c_int, n: *const lua_ProfileNode)>,
        ud: *mut c_void,
    ) -> c_int;
    pub fn lua_profilecfunction(L: *mut lua_State, index: c_int) -> *const c_char;
    pub fn lua_profilename(L: *mut lua_State, id: c_int) -> *const c_char;
    pub fn lua_profilebuiltinname(id: c_int) -> *const c_char;
    pub fn lua_metamethodname(L: *mut lua_State, level: c_int) -> *const c_char;
    pub fn lua_setprofilevm(
        L: *mut lua_State,
        vm: Option<unsafe extern "C-unwind" fn(ud: *mut c_void, L: *mut lua_State, entered: c_int)>,
        ud: *mut c_void,
    );
    pub fn lua_profileop(L: *mut lua_State) -> c_int;
    pub fn lua_profilephase(L: *mut lua_State, phase: c_int);
    pub fn lua_profileengine(L: *mut lua_State) -> f64;
    pub fn lua_profilefree(L: *mut lua_State);
    pub fn lua_profilestack(L: *mut lua_State, functions: *mut c_int, lines: *mut c_int, max: c_int) -> c_int;
    pub fn lua_profilepc(L: *mut lua_State, function: *mut c_int) -> c_int;
    pub fn lua_profileentries(L: *mut lua_State, incfunction: *mut c_int) -> c_int;
    pub fn lua_profilechunks(L: *mut lua_State, on: c_int);
    pub fn lua_setprofilecalls(
        L: *mut lua_State,
        hook: Option<
            unsafe extern "C-unwind" fn(
                ud: *mut c_void,
                L: *mut lua_State,
                event: c_int,
                function: c_int,
                every: c_int,
                depth: c_int,
            ),
        >,
        ud: *mut c_void,
    );
    pub fn lua_setprofilecallevery(L: *mut lua_State, function: c_int, every: c_int, remeasure: c_int);
    pub fn lua_allocblock(L: *mut lua_State, kind: *mut c_int) -> *mut c_void;
    pub fn lua_profileobject(
        block: *mut c_void,
        tag: *mut c_int,
        data: *mut *mut c_void,
        r#type: *mut *const c_char,
    ) -> c_int;
    pub fn lua_profileudataoffset() -> usize;
    pub fn lua_profilemark(block: *mut c_void);
    pub fn lua_setprofilefreed(
        L: *mut lua_State,
        freed: Option<unsafe extern "C-unwind" fn(ud: *mut c_void, block: *mut c_void)>,
        ud: *mut c_void,
    );
    pub fn lua_setprofilerehash(
        L: *mut lua_State,
        rehash: Option<
            unsafe extern "C-unwind" fn(
                ud: *mut c_void,
                L: *mut lua_State,
                table: *mut c_void,
                oldarray: c_int,
                oldnodes: c_int,
                newarray: c_int,
                newnodes: c_int,
                keys: c_int,
                script: c_int,
            ),
        >,
        ud: *mut c_void,
    );
    pub fn lua_profiletable(
        ptr: *mut c_void,
        arrayslots: *mut c_int,
        arrayused: *mut c_int,
        nodes: *mut c_int,
        nodesused: *mut c_int,
    ) -> c_int;
    pub fn lua_profiletablebytes(header: *mut usize, slot: *mut usize, node: *mut usize);
    pub fn lua_profilecachetotals(L: *mut lua_State, out: *mut u64) -> c_int;
    pub fn lua_profiletoolchunks(L: *mut lua_State, prefixes: *const *const c_char, n: c_int);
    pub fn lua_enumheap(
        L: *mut lua_State,
        context: *mut c_void,
        node: Option<
            unsafe extern "C-unwind" fn(
                context: *mut c_void,
                ptr: *mut c_void,
                tt: u8,
                memcat: u8,
                size: usize,
                name: *const c_char,
            ),
        >,
        edge: Option<
            unsafe extern "C-unwind" fn(context: *mut c_void, from: *mut c_void, to: *mut c_void, name: *const c_char),
        >,
        dead: Option<unsafe extern "C-unwind" fn(context: *mut c_void, tt: u8, size: usize)>,
    );
    pub fn lua_gcstate(L: *mut lua_State) -> c_int;
    pub fn lua_setmemcat(L: *mut lua_State, category: c_int);
    pub fn lua_closelightudkeys();
    pub fn lua_lightudfallbacks() -> u32;
    pub fn lua_setlightudfallbackhook(hook: Option<unsafe extern "C-unwind" fn(key: *const c_void)>);
    pub fn lua_ownhashids(on: c_int);
    pub fn lua_totalbytes(L: *mut lua_State, category: c_int) -> usize;
    pub fn lua_allocationrate(L: *mut lua_State) -> i64;
    pub fn lua_error(L: *mut lua_State) -> !;
    pub fn lua_next(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_rawiter(L: *mut lua_State, idx: c_int, iter: c_int) -> c_int;
    pub fn lua_concat(L: *mut lua_State, n: c_int);
    pub fn lua_setpointerencodekey(L: *mut lua_State, a: u64, b: u64, c: u64, d: u64);
    pub fn lua_encodepointer(L: *mut lua_State, p: usize) -> usize;
    pub fn lua_clock() -> f64;
    pub fn lua_setuserdatatag(L: *mut lua_State, idx: c_int, tag: c_int);
    pub fn lua_setuserdatadtor(L: *mut lua_State, tag: c_int, dtor: Option<lua_Destructor>);
    pub fn lua_getuserdatadtor(L: *mut lua_State, tag: c_int) -> Option<lua_Destructor>;
    pub fn lua_setuserdatamark(L: *mut lua_State, tag: c_int, markfn: Option<lua_UserdataMark>);
    pub fn lua_setembeddergc(L: *mut lua_State, r#fn: Option<lua_EmbedderGc>);
    pub fn lua_weakref(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_weakunref(L: *mut lua_State, r#ref: c_int) -> c_int;
    pub fn lua_getweakref(L: *mut lua_State, r#ref: c_int) -> c_int;
    pub fn lua_setuserdatametatable(L: *mut lua_State, tag: c_int);
    pub fn lua_getuserdatametatable(L: *mut lua_State, tag: c_int);
    pub fn lua_getuserdataname(L: *mut lua_State, tag: c_int) -> *const c_char;
    pub fn lua_registeruserdatadirectaccess(
        L: *mut lua_State,
        tag: c_int,
        get: Option<lua_UserdataDirectAccess>,
        set: Option<lua_UserdataDirectAccess>,
        namecall: Option<lua_UserdataDirectNamecall>,
    ) -> c_int;
    pub fn lua_registeruserdatadirectfieldget(
        L: *mut lua_State,
        tag: c_int,
        field: *const c_char,
        r#fn: Option<lua_UserdataDirectFieldGet>,
    );
    pub fn lua_userdatadirectfield_setnumber(result: *mut c_void, n: f64);
    pub fn lua_userdatadirectfield_setvector(result: *mut c_void, x: f32, y: f32, z: f32);
    pub fn lua_userdatadirectfield_setboolean(result: *mut c_void, b: c_int);
    pub fn lua_userdatadirectfield_setnil(result: *mut c_void);
    pub fn lua_setlightuserdataname(L: *mut lua_State, tag: c_int, name: *const c_char);
    pub fn lua_getlightuserdataname(L: *mut lua_State, tag: c_int) -> *const c_char;
    pub fn lua_clonefunction(L: *mut lua_State, idx: c_int);
    pub fn lua_usesexport(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_cleartable(L: *mut lua_State, idx: c_int);
    pub fn lua_clonetable(L: *mut lua_State, idx: c_int);
    pub fn lua_getallocf(L: *mut lua_State, ud: *mut *mut c_void) -> Option<lua_Alloc>;
    pub fn lua_ref(L: *mut lua_State, idx: c_int) -> c_int;
    pub fn lua_unref(L: *mut lua_State, r#ref: c_int) -> c_int;
    pub fn lua_callhook(L: *mut lua_State, hook: Option<lua_Hook>, userdata: *mut c_void);
    pub fn lua_stackdepth(L: *mut lua_State) -> c_int;
    pub fn lua_getinfo(L: *mut lua_State, level: c_int, what: *const c_char, ar: *mut lua_Debug) -> c_int;
    pub fn lua_getargument(L: *mut lua_State, level: c_int, n: c_int) -> c_int;
    pub fn lua_getlocal(L: *mut lua_State, level: c_int, n: c_int) -> *const c_char;
    pub fn lua_setlocal(L: *mut lua_State, level: c_int, n: c_int) -> *const c_char;
    pub fn lua_getupvalue(L: *mut lua_State, funcindex: c_int, n: c_int) -> *const c_char;
    pub fn lua_setupvalue(L: *mut lua_State, funcindex: c_int, n: c_int) -> *const c_char;
    pub fn lua_hascustomexecution(L: *mut lua_State, level: c_int) -> c_int;
    pub fn lua_incustomexecution(L: *mut lua_State, level: c_int) -> c_int;
    pub fn lua_singlestep(L: *mut lua_State, enabled: c_int);
    pub fn lua_breakpoint(L: *mut lua_State, funcindex: c_int, line: c_int, enabled: c_int) -> c_int;
    pub fn lua_atbreakpoint(L: *mut lua_State) -> c_int;
    pub fn lua_debugtrace(L: *mut lua_State) -> *const c_char;
    pub fn lua_getcoverage(L: *mut lua_State, funcindex: c_int, context: *mut c_void, callback: Option<lua_Coverage>);
    pub fn lua_getcounters(
        L: *mut lua_State,
        funcindex: c_int,
        context: *mut c_void,
        functionvisit: Option<lua_CounterFunction>,
        countervisit: Option<lua_CounterValue>,
    );
    pub fn lua_callbacks(L: *mut lua_State) -> *mut lua_Callbacks;
    pub fn lua_setmemorycage(L: *mut lua_State, alloc: Option<lua_CageAlloc>, ud: *mut c_void);
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct luaL_Reg {
    pub name: *const c_char,
    pub func: Option<lua_CFunction>,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct luaL_Strbuf {
    pub p: *mut c_char,
    pub end: *mut c_char,
    pub L: *mut lua_State,
    pub storage: *mut c_void,
    pub buffer: [c_char; LUA_BUFFERSIZE as usize],
}
unsafe extern "C-unwind" {
    pub fn luaL_register(L: *mut lua_State, libname: *const c_char, l: *const luaL_Reg);
    pub fn luaL_getmetafield(L: *mut lua_State, obj: c_int, e: *const c_char) -> c_int;
    pub fn luaL_callmeta(L: *mut lua_State, obj: c_int, e: *const c_char) -> c_int;
    pub fn luaL_typeerrorL(L: *mut lua_State, narg: c_int, tname: *const c_char) -> !;
    pub fn luaL_argerrorL(L: *mut lua_State, narg: c_int, extramsg: *const c_char) -> !;
    pub fn luaL_checklstring(L: *mut lua_State, numArg: c_int, l: *mut usize) -> *const c_char;
    pub fn luaL_optlstring(L: *mut lua_State, numArg: c_int, def: *const c_char, l: *mut usize) -> *const c_char;
    pub fn luaL_checknumber(L: *mut lua_State, numArg: c_int) -> f64;
    pub fn luaL_optnumber(L: *mut lua_State, nArg: c_int, def: f64) -> f64;
    pub fn luaL_checkboolean(L: *mut lua_State, narg: c_int) -> c_int;
    pub fn luaL_optboolean(L: *mut lua_State, narg: c_int, def: c_int) -> c_int;
    pub fn luaL_checkinteger(L: *mut lua_State, numArg: c_int) -> c_int;
    pub fn luaL_optinteger(L: *mut lua_State, nArg: c_int, def: c_int) -> c_int;
    pub fn luaL_checkunsigned(L: *mut lua_State, numArg: c_int) -> u32;
    pub fn luaL_optunsigned(L: *mut lua_State, numArg: c_int, def: u32) -> u32;
    pub fn luaL_checkvector(L: *mut lua_State, narg: c_int) -> *const f32;
    pub fn luaL_optvector(L: *mut lua_State, narg: c_int, def: *const f32) -> *const f32;
    pub fn luaL_checkstack(L: *mut lua_State, sz: c_int, msg: *const c_char);
    pub fn luaL_checktype(L: *mut lua_State, narg: c_int, t: c_int);
    pub fn luaL_checkany(L: *mut lua_State, narg: c_int);
    pub fn luaL_newmetatable(L: *mut lua_State, tname: *const c_char) -> c_int;
    pub fn luaL_checkudata(L: *mut lua_State, ud: c_int, tname: *const c_char) -> *mut c_void;
    pub fn luaL_checkudatatagged(L: *mut lua_State, ud: c_int, tag: c_int) -> *mut c_void;
    pub fn luaL_checkbuffer(L: *mut lua_State, narg: c_int, len: *mut usize) -> *mut c_void;
    pub fn luaL_where(L: *mut lua_State, lvl: c_int);
    pub fn luaL_errorL(L: *mut lua_State, fmt: *const c_char, ...) -> !;
    pub fn luaL_checkoption(L: *mut lua_State, narg: c_int, def: *const c_char, lst: *const *const c_char) -> c_int;
    pub fn luaL_tolstring(L: *mut lua_State, idx: c_int, len: *mut usize) -> *const c_char;
    pub fn luaL_newstate() -> *mut lua_State;
    pub fn luaL_findtable(L: *mut lua_State, idx: c_int, fname: *const c_char, szhint: c_int) -> *const c_char;
    pub fn luaL_typename(L: *mut lua_State, idx: c_int) -> *const c_char;
    pub fn luaL_traceback(L: *mut lua_State, L1: *mut lua_State, msg: *const c_char, level: c_int);
    pub fn luaL_buffinit(L: *mut lua_State, B: *mut luaL_Strbuf);
    pub fn luaL_buffinitsize(L: *mut lua_State, B: *mut luaL_Strbuf, size: usize) -> *mut c_char;
    pub fn luaL_prepbuffsize(B: *mut luaL_Buffer, size: usize) -> *mut c_char;
    pub fn luaL_addlstring(B: *mut luaL_Strbuf, s: *const c_char, l: usize);
    pub fn luaL_addvalue(B: *mut luaL_Strbuf);
    pub fn luaL_addvalueany(B: *mut luaL_Strbuf, idx: c_int);
    pub fn luaL_pushresult(B: *mut luaL_Strbuf);
    pub fn luaL_pushresultsize(B: *mut luaL_Strbuf, size: usize);
    pub fn luaopen_base(L: *mut lua_State) -> c_int;
    pub fn luaopen_coroutine(L: *mut lua_State) -> c_int;
    pub fn luaopen_table(L: *mut lua_State) -> c_int;
    pub fn luaopen_os(L: *mut lua_State) -> c_int;
    pub fn luaopen_string(L: *mut lua_State) -> c_int;
    pub fn luaopen_bit32(L: *mut lua_State) -> c_int;
    pub fn luaopen_buffer(L: *mut lua_State) -> c_int;
    pub fn luaopen_utf8(L: *mut lua_State) -> c_int;
    pub fn luaopen_class(L: *mut lua_State) -> c_int;
    pub fn luaopen_math(L: *mut lua_State) -> c_int;
    pub fn luaopen_debug(L: *mut lua_State) -> c_int;
    pub fn luaopen_vector(L: *mut lua_State) -> c_int;
    pub fn luaL_openlibs(L: *mut lua_State);
    pub fn luaL_sandbox(L: *mut lua_State);
    pub fn luaL_sandboxthread(L: *mut lua_State);
}
pub type lua_LibraryMemberTypeCallback = unsafe extern "C" fn(library: *const c_char, member: *const c_char) -> c_int;
pub type lua_LibraryMemberConstantCallback =
    unsafe extern "C" fn(library: *const c_char, member: *const c_char, constant: *mut lua_CompileConstant);
#[repr(C)]
#[derive(Clone, Copy)]
pub struct lua_CompileOptions {
    pub optimizationLevel: c_int,
    pub debugLevel: c_int,
    pub typeInfoLevel: c_int,
    pub coverageLevel: c_int,
    pub vectorLib: *const c_char,
    pub vectorCtor: *const c_char,
    pub vectorType: *const c_char,
    pub vectorPrecision: c_int,
    pub mutableGlobals: *const *const c_char,
    pub userdataTypes: *const *const c_char,
    pub librariesWithKnownMembers: *const *const c_char,
    pub libraryMemberTypeCb: Option<lua_LibraryMemberTypeCallback>,
    pub libraryMemberConstantCb: Option<lua_LibraryMemberConstantCallback>,
    pub disabledBuiltins: *const *const c_char,
}
unsafe extern "C-unwind" {
    pub fn luau_compile(
        source: *const c_char,
        size: usize,
        options: *mut lua_CompileOptions,
        outsize: *mut usize,
    ) -> *mut c_char;
    pub fn luau_set_compile_constant_nil(constant: *mut lua_CompileConstant);
    pub fn luau_set_compile_constant_boolean(constant: *mut lua_CompileConstant, b: c_int);
    pub fn luau_set_compile_constant_number(constant: *mut lua_CompileConstant, n: f64);
    pub fn luau_set_compile_constant_vector(constant: *mut lua_CompileConstant, x: f32, y: f32, z: f32, w: f32);
    pub fn luau_set_compile_constant_vectord(constant: *mut lua_CompileConstant, x: f64, y: f64, z: f64, w: f64);
    pub fn luau_set_compile_constant_string(constant: *mut lua_CompileConstant, s: *const c_char, l: usize);
}
#[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
unsafe extern "C-unwind" {
    pub fn luau_codegen_supported() -> c_int;
    pub fn luau_codegen_create(L: *mut lua_State);
    pub fn luau_codegen_compile(L: *mut lua_State, idx: c_int);
    pub fn luau_codegen_set_tiered(L: *mut lua_State, threshold: u32);
    pub fn luau_codegen_set_tiered_load(L: *mut lua_State, enabled: c_int);
    pub fn luau_codegen_set_work_clocked(L: *mut lua_State, enabled: c_int);
    pub fn luau_codegen_is_native(L: *mut lua_State, idx: c_int) -> c_int;
}
#[inline]
pub const fn lua_upvalueindex(n: i32) -> i32 {
    LUA_GLOBALSINDEX - n
}
#[inline]
pub unsafe fn lua_pop(l: *mut lua_State, n: i32) {
    unsafe { lua_settop(l, -n - 1) }
}
#[inline]
pub unsafe fn lua_getref(l: *mut lua_State, r: i32) -> i32 {
    unsafe { lua_rawgeti(l, LUA_REGISTRYINDEX, r) }
}
#[inline]
pub unsafe fn lua_tonumber(l: *mut lua_State, i: i32) -> f64 {
    unsafe { lua_tonumberx(l, i, std::ptr::null_mut()) }
}
#[inline]
pub unsafe fn lua_tointeger(l: *mut lua_State, i: i32) -> i32 {
    unsafe { lua_tointegerx(l, i, std::ptr::null_mut()) }
}
#[inline]
pub unsafe fn lua_tostring(l: *mut lua_State, i: i32) -> *const c_char {
    unsafe { lua_tolstring(l, i, std::ptr::null_mut()) }
}
#[inline]
pub unsafe fn lua_newtable(l: *mut lua_State) {
    unsafe { lua_createtable(l, 0, 0) }
}
#[inline]
pub unsafe fn lua_setglobal(l: *mut lua_State, s: *const c_char) {
    unsafe { lua_setfield(l, LUA_GLOBALSINDEX, s) }
}
#[inline]
pub unsafe fn lua_getglobal(l: *mut lua_State, s: *const c_char) -> i32 {
    unsafe { lua_getfield(l, LUA_GLOBALSINDEX, s) }
}
#[inline]
pub unsafe fn lua_pushlightuserdata(l: *mut lua_State, p: *mut c_void) {
    unsafe { lua_pushlightuserdatatagged(l, p, 0) }
}
#[inline]
pub unsafe fn lua_pushcfunction(l: *mut lua_State, f: lua_CFunction, name: *const c_char) {
    unsafe { lua_pushcclosurek(l, f, name, 0, None) }
}
#[inline]
pub unsafe fn lua_setuseratom(
    l: *mut lua_State,
    f: Option<unsafe extern "C-unwind" fn(*mut lua_State, *const c_char, usize) -> i16>,
) {
    unsafe { (*lua_callbacks(l)).useratom = f }
}

pub use lua_pushfstringL as lua_pushfstring;
pub use luaL_argerrorL as luaL_argerror;
pub use luaL_errorL as luaL_error;
pub use luaL_typeerrorL as luaL_typeerror;
pub const LUAU_COMPILE_FLOATMODE_FLUSH: &std::ffi::CStr = c"@floatmode:flush";

// Require/include/Luau/Require.h. Avoid Rust enums for callback returns at
// the ABI boundary. The navigator and the host context belong to the caller.
pub type luarequire_NavigateResult = c_int;
pub type luarequire_WriteResult = c_int;
pub type luarequire_ConfigStatus = c_int;
pub const NAVIGATE_SUCCESS: c_int = 0;
pub const NAVIGATE_AMBIGUOUS: c_int = 1;
pub const NAVIGATE_NOT_FOUND: c_int = 2;
pub const WRITE_SUCCESS: c_int = 0;
pub const WRITE_BUFFER_TOO_SMALL: c_int = 1;
pub const WRITE_FAILURE: c_int = 2;
pub const CONFIG_ABSENT: c_int = 0;
pub const CONFIG_AMBIGUOUS: c_int = 1;
pub const CONFIG_PRESENT_JSON: c_int = 2;
pub const CONFIG_PRESENT_LUAU: c_int = 3;
type Navigate = unsafe extern "C-unwind" fn(*mut lua_State, *mut c_void, *const c_char) -> luarequire_NavigateResult;
type Write =
    unsafe extern "C-unwind" fn(*mut lua_State, *mut c_void, *mut c_char, usize, *mut usize) -> luarequire_WriteResult;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct luarequire_Configuration {
    pub is_require_allowed: Option<unsafe extern "C-unwind" fn(*mut lua_State, *mut c_void, *const c_char) -> bool>,
    pub reset: Option<Navigate>,
    pub jump_to_alias: Option<Navigate>,
    pub to_alias_override: Option<Navigate>,
    pub to_alias_fallback: Option<Navigate>,
    pub to_parent: Option<unsafe extern "C-unwind" fn(*mut lua_State, *mut c_void) -> luarequire_NavigateResult>,
    pub to_child: Option<Navigate>,
    pub is_module_present: Option<unsafe extern "C-unwind" fn(*mut lua_State, *mut c_void) -> bool>,
    pub get_chunkname: Option<Write>,
    pub get_loadname: Option<Write>,
    pub get_cache_key: Option<Write>,
    pub get_config_status: Option<unsafe extern "C-unwind" fn(*mut lua_State, *mut c_void) -> luarequire_ConfigStatus>,
    pub get_alias: Option<
        unsafe extern "C-unwind" fn(
            *mut lua_State,
            *mut c_void,
            *const c_char,
            *mut c_char,
            usize,
            *mut usize,
        ) -> luarequire_WriteResult,
    >,
    pub get_config: Option<Write>,
    pub get_luau_config_timeout: Option<unsafe extern "C-unwind" fn(*mut lua_State, *mut c_void) -> c_int>,
    pub load: Option<
        unsafe extern "C-unwind" fn(*mut lua_State, *mut c_void, *const c_char, *const c_char, *const c_char) -> c_int,
    >,
}
pub type luarequire_Configuration_init = unsafe extern "C" fn(*mut luarequire_Configuration);
unsafe extern "C-unwind" {
    pub fn luarequire_pushrequire(L: *mut lua_State, init: luarequire_Configuration_init, ctx: *mut c_void) -> c_int;
    pub fn luaopen_require(L: *mut lua_State, init: luarequire_Configuration_init, ctx: *mut c_void);
    pub fn luarequire_pushproxyrequire(
        L: *mut lua_State,
        init: luarequire_Configuration_init,
        ctx: *mut c_void,
    ) -> c_int;
    pub fn luarequire_registermodule(L: *mut lua_State) -> c_int;
    pub fn luarequire_clearcacheentry(L: *mut lua_State) -> c_int;
    pub fn luarequire_clearcache(L: *mut lua_State) -> c_int;
    pub fn luarequire_lockplaceholder(L: *mut lua_State, idx: c_int);
    pub fn luarequire_populateplaceholder(L: *mut lua_State, placeholderIdx: c_int, resultIdx: c_int);
    pub fn luarequire_createplaceholder(L: *mut lua_State);
    // Custom/src/lextra.cpp and lflags.cpp, shipped by the source builder.
    pub fn lua_getmetatablepointer(L: *mut lua_State, objindex: c_int) -> *const c_void;
    pub fn lua_gcdump(L: *mut lua_State, file: *mut c_void, categoryName: Option<lua_CategoryName>);
}
#[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
unsafe extern "C-unwind" {
    pub fn luau_enable_jit_inliner(L: *mut lua_State);
    pub fn luau_disable_jit_inliner(L: *mut lua_State);
}
