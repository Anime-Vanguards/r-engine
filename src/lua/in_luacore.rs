//! What the crate `luacore` has of `lua`, which itself is in `engine`

use super::*;
use mlua::prelude::*;

static SIGNAL_MARKER: u8 = 0;

/// The protocol marker (a light userdata no script can forge).
pub fn signal_marker() -> LuaValue {
    LuaValue::LightUserData(LuaLightUserData(signal_marker_ptr()))
}

#[inline]
pub fn signal_marker_ptr() -> *mut std::ffi::c_void {
    &SIGNAL_MARKER as *const u8 as *mut std::ffi::c_void
}

/// How an engine function ended besides returning values.
#[derive(Debug)]
pub enum Flow {
    /// Raise a string error in the calling script
    Error(ScriptError),
    /// Yield the calling coroutine (its resumption is already registered)
    Yield,
    /// An internal failure (surfaces as an mlua error)
    Fail(LuaError),
    /// Raise a value a script's own code raised while the engine call ran (a dictionary key's `__tostring` during a copy: lua/
    /// bindable.rs), as it was raised: a table as that table, a string with the position it already has
    Raised(LuaValue),
}

impl Flow {
    /// A raised value's text, where an error can only be text (an mlua error, a warning): a string's, else tostring's form
    pub fn raised_text(value: &LuaValue) -> String {
        match value {
            LuaValue::String(text) => text.to_string_lossy(),
            other => other.to_string().unwrap_or_default(),
        }
    }
}

impl From<LuaError> for Flow {
    fn from(error: LuaError) -> Self {
        Flow::Fail(error)
    }
}

impl From<ScriptError> for Flow {
    fn from(error: ScriptError) -> Self {
        Flow::Error(error)
    }
}

pub type Ret = Result<LuaMultiValue, Flow>;

/// Encodes an engine function's outcome for the prelude's `Pass`.
pub fn encode(lua: &Lua, outcome: Ret) -> LuaResult<LuaMultiValue> {
    match outcome {
        Ok(values) => Ok(values),
        Err(Flow::Error(error)) => Ok(LuaMultiValue::from_iter([
            signal_marker(),
            LuaValue::Integer(1),
            LuaValue::String(lua.create_string(&error.message)?),
            LuaValue::Integer(error.level as _),
        ])),
        Err(Flow::Yield) => Ok(LuaMultiValue::from_iter([signal_marker(), LuaValue::Integer(2)])),
        Err(Flow::Fail(error)) => Err(error),
        // (level 0: raised as it is, no position added)
        Err(Flow::Raised(value)) => Ok(LuaMultiValue::from_iter([signal_marker(), LuaValue::Integer(1), value, LuaValue::Integer(0)])),
    }
}

/// An error of the engine's own members (properties, methods, events, services): Roblox raises them without the
/// script's position (`NotAMember is not a valid member of Part "Part"`, `Unable to assign property ClassName.
/// Property is read only`, `'X' is not a valid Service name`; measured in a playing client, Studio 0.744:
/// tools/parity/probes/errors.luau).
pub fn raise<T>(message: impl Into<String>) -> Result<T, Flow> {
    Err(Flow::Error(ScriptError::plain(message)))
}

pub fn raise_plain<T>(message: impl Into<String>) -> Result<T, Flow> {
    Err(Flow::Error(ScriptError::plain(message)))
}

/// An error Luau's own checks would raise, at the calling script line: `invalid argument #2 (string expected, got
/// number)`, `attempt to iterate over a Instance value` (Roblox's are positioned like the VM's).
pub fn raise_at_caller<T>(message: impl Into<String>) -> Result<T, Flow> {
    Err(Flow::Error(ScriptError::at_caller(message)))
}

/// Whether `thread`, the running one, may yield where it is: not inside a metamethod, a `table.sort` comparator, a
/// `string.gsub` callback or another function called from C (Luau's `lua_isyieldable`; a method call through a C
/// `__namecall` with a continuation keeps its caller's answer).
pub fn yieldable(thread: &LuaThread) -> bool {
    unsafe { mlua::ffi::lua_isyieldable(thread.state()) != 0 }
}

/// What a yielding engine call raises, without a position, where the running thread cannot yield: it is checked before
/// the call registers anything with the scheduler (a refused yield leaves no resumption behind, so the thread's later
/// waits take their own time and return their own results). `thread is not yieldable` for task.wait, wait, WaitForChild of
/// a missing child, require, a BindableFunction Invoke whose handler yields and the remote invokes; a signal's Wait raises
/// [`NOT_YIELDABLE_WAIT`]. coroutine.yield keeps the VM's own error. Measured in a 0.747 playing client and server, also
/// that task.wait checks it before its argument: tools/parity/probes/yield_refused.luau.
pub const NOT_YIELDABLE: &str = "thread is not yieldable";
/// RBXScriptSignal:Wait's [`NOT_YIELDABLE`]
pub const NOT_YIELDABLE_WAIT: &str = "thread cannot be yielded to Wait";

/// [`NOT_YIELDABLE`] (or `message`) unless `thread` may yield.
pub fn refuse_unyieldable(thread: &LuaThread, message: &str) -> Result<(), Flow> {
    if yieldable(thread) { Ok(()) } else { raise_plain(message) }
}

pub fn values<const N: usize>(items: [LuaValue; N]) -> LuaMultiValue {
    LuaMultiValue::from_iter(items)
}

pub fn none() -> LuaMultiValue {
    LuaMultiValue::new()
}

/// Functions the prelude chunk returns.
pub struct Prelude {
    pub wrap: LuaFunction,
    pub typeof_fn: LuaFunction,
    pub register: LuaFunction,
    pub traceback: LuaFunction,
    pub exports: LuaTable,
}

/// Creates a Lua function backed by a type-erased closure so cold callbacks share one
/// `mlua::Lua::create_function` monomorphization instead of instantiating callback glue per closure.
#[inline(never)]
#[doc(hidden)]
pub fn create_boxed_fn(
    lua: &Lua,
    function: Box<dyn Fn(&Lua, LuaMultiValue) -> LuaResult<LuaMultiValue> + 'static>,
) -> LuaResult<LuaFunction> {
    lua.create_function(move |lua, args: LuaMultiValue| function(lua, args))
}

#[inline(never)]
#[doc(hidden)]
pub fn create_boxed_void(
    lua: &Lua,
    function: Box<dyn Fn(&Lua) -> LuaResult<()> + 'static>,
) -> LuaResult<LuaFunction> {
    lua.create_function(move |lua, _: LuaMultiValue| function(lua))
}

#[inline(never)]
#[doc(hidden)]
pub fn create_boxed_void_val(
    lua: &Lua,
    function: Box<dyn Fn(&Lua, LuaValue) -> LuaResult<()> + 'static>,
) -> LuaResult<LuaFunction> {
    lua.create_function(move |lua, arg: LuaValue| function(lua, arg))
}

#[inline(never)]
#[doc(hidden)]
pub fn create_boxed_unit(
    lua: &Lua,
    function: Box<dyn Fn(&Lua) -> LuaResult<LuaValue> + 'static>,
) -> LuaResult<LuaFunction> {
    lua.create_function(move |lua, ()| function(lua))
}

#[inline(never)]
#[doc(hidden)]
pub fn create_boxed_val(
    lua: &Lua,
    function: Box<dyn Fn(&Lua, LuaValue) -> LuaResult<LuaValue> + 'static>,
) -> LuaResult<LuaFunction> {
    lua.create_function(move |lua, arg: LuaValue| function(lua, arg))
}

#[inline(never)]
#[doc(hidden)]
pub fn create_boxed_val2(
    lua: &Lua,
    function: Box<dyn Fn(&Lua, LuaValue, LuaValue) -> LuaResult<LuaValue> + 'static>,
) -> LuaResult<LuaFunction> {
    lua.create_function(move |lua, (a, b): (LuaValue, LuaValue)| function(lua, a, b))
}

/// Typed thin wrapper over [`create_boxed_fn`] for cold callbacks.
#[doc(hidden)]
pub fn lua_fn<A, R, F>(lua: &Lua, function: F) -> LuaResult<LuaFunction>
where
    A: FromLuaMulti,
    R: IntoLuaMulti,
    F: Fn(&Lua, A) -> LuaResult<R> + 'static,
{
    create_boxed_fn(
        lua,
        Box::new(move |lua, args| {
            let args = A::from_lua_args(args, 1, None, lua)?;
            function(lua, args)?.into_lua_multi(lua)
        }),
    )
}

/// Where the running script is: the innermost frame of a script's Luau on `lua`'s running thread (the thread of the callback
/// now running), as `<chunk>:<line>`, the chunk written as the VM's own errors write it: the script's path in the DataModel
/// (`ReplicatedStorage.Module:3`), and a `loadstring` chunk's name in `[string "..."]` (`[string "Chunk"]:1`). C functions and the
/// engine's own Luau (the `r-interface.*` and `r-engine.*` chunks: the prelude, the service stubs, the harness wrapper) are skipped; none when
/// no script's frame is on the stack.
pub fn script_position(lua: &Lua) -> Option<String> {
    // SAFETY: the running thread's state, valid while the callback runs
    unsafe { script_position_on(lua.state()) }
}

/// [`script_position`] on the thread `state` (a C metamethod's own: lua/raw.rs).
///
/// # Safety
/// `state` must be a live thread of the running VM.
pub unsafe fn script_position_on(state: *mut mlua::ffi::lua_State) -> Option<String> {
    // SAFETY: the caller's contract
    unsafe { script_frame(state, |_, id, line| format!("{id}:{line}")) }
}

/// The name of [`script_position`]'s chunk as it was loaded, without its `=` or `@` (debug.getmemorycategory's, lua/globals.rs).
pub fn script_chunk(lua: &Lua) -> Option<String> {
    // SAFETY: the running thread's state, valid while the callback runs
    unsafe { script_frame(lua.state(), |chunk, _, _| chunk.to_string()) }
}

/// `read`s the innermost frame of a script's Luau on `state`: its chunk's name without `=` or `@`, the VM's id of the chunk
/// (`short_src`: what its error positions say, long names cut as it cuts them) and the line.
///
/// # Safety
/// `state` must be a live thread of the running VM.
unsafe fn script_frame<T>(state: *mut mlua::ffi::lua_State, read: impl FnOnce(&str, &str, std::ffi::c_int) -> T) -> Option<T> {
    use mlua::ffi;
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

/// The running thread's stack as `debug.traceback()` writes it in the script that called the engine (`<chunk>:<line>[ function
/// <name>]` a Luau frame, C frames left out), read in Rust so that it calls nothing in the VM: the stack an engine warning about
/// the script's call carries (convert::string_param; lib.rs client_error_text keeps the script's own frames).
pub fn script_traceback(lua: &Lua) -> String {
    // SAFETY: the running thread's state, valid while the callback runs
    unsafe { script_traceback_on(lua.state()) }
}

/// [`script_traceback`] on the thread `state` (a C metamethod's own: lua/raw.rs).
///
/// # Safety
/// `state` must be a live thread of the running VM.
pub unsafe fn script_traceback_on(state: *mut mlua::ffi::lua_State) -> String {
    use mlua::ffi;
    let mut trace = String::new();
    unsafe {
        let mut debug: ffi::lua_Debug = std::mem::zeroed();
        let mut level = 0;
        while level < 128 && ffi::lua_getinfo(state, level, c"sln".as_ptr(), &mut debug) != 0 {
            level += 1;
            if debug.what.is_null() || std::ffi::CStr::from_ptr(debug.what).to_bytes() == b"C" {
                continue;
            }
            if !debug.source.is_null() && !debug.short_src.is_null() {
                trace.push_str(&std::ffi::CStr::from_ptr(debug.short_src).to_string_lossy());
            }
            if debug.currentline > 0 {
                trace.push_str(&format!(":{}", debug.currentline));
            }
            if !debug.name.is_null() {
                trace.push_str(" function ");
                trace.push_str(&std::ffi::CStr::from_ptr(debug.name).to_string_lossy());
            }
            trace.push('\n');
        }
    }
    trace
}

/// How many tables [`script_of_thread`] follows past a frame's environment through `__index` for its `script`
#[doc(hidden)]
pub const ENV_INDEX_CHAIN: usize = 8;

/// Replaces mlua's `__metatable = false` with Roblox's locked-metatable string for a registered
/// userdata type (the metatable is shared by every value of the type).
pub fn lock_metatable(lua: &Lua, sample: &LuaAnyUserData) -> LuaResult<()> {
    unsafe {
        lua.exec_raw::<()>(sample, |state| {
            use mlua::ffi;
            if ffi::lua_getmetatable(state, -1) != 0 {
                ffi::lua_pushstring(state, c"The metatable is locked".as_ptr());
                ffi::lua_setfield(state, -2, c"__metatable".as_ptr());
                ffi::lua_pop(state, 1);
            }
        })
    }
}

/// The text a script reads from an error a Rust callback raised through mlua (an mlua error object, caught by pcall) without
/// the traceback mlua writes after the message: a client's errors are one line (`tostring` of the object; the engine's
/// own report of an uncaught error leaves it out already: scheduler::error_message). The engine's datatypes raise plain
/// strings (lune-roblox datatypes::script_error), so this is for any other callback's error. A panic's text has none.
pub fn strip_callback_tracebacks(lua: &Lua) -> LuaResult<()> {
    unsafe extern "C-unwind" fn tostring(state: *mut mlua::ffi::lua_State) -> std::ffi::c_int {
        use mlua::ffi;
        unsafe {
            ffi::lua_settop(state, 1);
            ffi::lua_pushvalue(state, ffi::lua_upvalueindex(1));
            ffi::lua_insert(state, 1);
            ffi::lua_call(state, 1, 1);
            let mut length = 0;
            let text = ffi::lua_tolstring(state, -1, &mut length);
            if !text.is_null() {
                let bytes = std::slice::from_raw_parts(text.cast::<u8>(), length);
                let marker = b"\nstack traceback:";
                if let Some(at) = bytes.windows(marker.len()).position(|window| window == marker) {
                    ffi::lua_pushlstring(state, text, at);
                }
            }
            1
        }
    }
    let failing = create_boxed_unit(lua, Box::new(|_| Err(LuaError::runtime(""))))?;
    unsafe {
        lua.exec_raw::<()>(failing, |state| {
            use mlua::ffi;
            // (the error object pcall leaves is mlua's; its metatable is every such object's)
            if ffi::lua_pcall(state, 0, 0, 0) != ffi::LUA_OK && ffi::lua_type(state, -1) == ffi::LUA_TUSERDATA && ffi::lua_getmetatable(state, -1) != 0 {
                ffi::lua_pushstring(state, c"__tostring".as_ptr());
                ffi::lua_rawget(state, -2);
                if ffi::lua_type(state, -1) == ffi::LUA_TFUNCTION {
                    ffi::lua_pushcclosurek(state, tostring, c"__tostring".as_ptr(), 1, None);
                    ffi::lua_pushstring(state, c"__tostring".as_ptr());
                    ffi::lua_insert(state, -2);
                    ffi::lua_rawset(state, -3);
                } else {
                    ffi::lua_pop(state, 1);
                }
                ffi::lua_pop(state, 1);
            }
            ffi::lua_settop(state, 0);
        })
    }
}
