//! The Luau-facing engine API: Instance userdata, engine datatypes, globals, per-script
//! environments and require.
//!
//! Engine functions answer a call protocol: a Rust function returns its values, or a marker that makes the C function a script
//! called (lua/cfunction.rs, one named C function per engine function, as a client's are) raise a string error at the right
//! level or yield the calling thread. Scripts therefore see Roblox's string errors, and yields
//! never cross a Rust frame.

pub mod actors {
    #[doc(hidden)]
    pub use r_engine_kinds::lua::actors::in_kinds;
}
#[doc(hidden)]
pub mod arguments {
    pub use r_engine_luacore::lua::arguments::*;
    #[doc(hidden)]
    pub mod in_engine;
    pub use r_engine_kinds::lua::arguments::in_kinds;
    
    pub use crate::lua::arguments::in_engine::is_datatype;
}
pub mod bindable {
    #[doc(hidden)]
    pub use r_engine_kinds::lua::bindable::in_kinds;
}
#[doc(hidden)]
pub mod capabilities;
pub mod tags;
pub mod cfunction {
    #[doc(hidden)]
    pub mod in_engine;
    #[doc(hidden)]
    pub use r_engine_luacore::lua::cfunction::in_luacore;
    #[allow(unused_imports)]
    pub(crate) use r_engine_luacore::lua::cfunction::in_luacore::{Kind, at_caller, interned, raised_into_engine};
    #[allow(unused_imports)]
    pub(crate) use crate::lua::cfunction::in_engine::{charge_error_work, charge_raised, charge_raised_extra};
}
pub mod convert;
pub mod float_mode {
    #[doc(hidden)]
    pub use r_engine_kinds::lua::float_mode::in_kinds;
    #[doc(hidden)]
    pub use r_engine_project::lua::float_mode::in_project;
}
pub mod globals {
    #[doc(hidden)]
    pub mod in_engine;
    #[doc(hidden)]
    pub use r_engine_kinds::lua::globals::in_kinds;
    #[allow(unused_imports)]
    pub(crate) use crate::lua::globals::in_engine::{Call, CallOutcome};
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::lua::globals::in_kinds::memory_categories_set;
}
pub mod holders;
pub mod instance {
    #[doc(hidden)]
    pub use r_engine_luacore::lua::instance::in_luacore;
}
pub mod modules {
    #[doc(hidden)]
    pub mod aliases {
        pub use r_engine_kinds::lua::modules::aliases::in_kinds;
    }
    #[doc(hidden)]
    pub use r_engine_vm::lua::modules::in_base;
    #[doc(hidden)]
    pub mod in_engine;
    #[doc(hidden)]
    pub use r_engine_kinds::lua::modules::in_kinds;
    #[doc(hidden)]
    pub use r_engine_project::lua::modules::in_project;
    #[doc(hidden)]
    pub mod store {
        pub use r_engine_kinds::lua::modules::store::*;
    }
    #[allow(unused_imports)]
    pub(crate) use crate::in_engine::Engine;
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::lua::modules::in_kinds::{LOAD_FAILED, ModuleRecords, NOT_ONE_VALUE, RecordKey, Status};
    #[allow(unused_imports)]
    pub(crate) use crate::lua::modules::in_engine::{chunk_ended, interprets_scripts, note_read};
    #[allow(unused_imports)]
    pub(crate) use r_engine_project::lua::modules::in_project::is_batch_frozen;
    #[allow(unused_imports)]
    pub(crate) use r_engine_vm::lua::modules::in_base::keeping_between_runs;
}
pub mod raw;
pub mod refs {
    pub use r_engine_luacore::lua::refs::*;
    #[doc(hidden)]
    pub mod in_engine;
    pub use crate::lua::refs::in_engine::admit;
}
#[doc(hidden)]
pub mod shared_table {
    #[doc(hidden)]
    pub mod in_engine;
    pub use in_engine::engine_work;
}
#[doc(hidden)]
pub mod sides {
    pub use r_engine_kinds::in_base::Side;

    #[inline]
    pub fn side(engine: &crate::Engine) -> Option<Side> {
        engine.options.side()
    }
}
#[doc(hidden)]
pub mod stand_ins;
pub mod stubs {
    #[doc(hidden)]
    pub use r_engine_kinds::lua::stubs::in_kinds;
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::lua::stubs::in_kinds::{log_error_texts, take_log_error_context, uncaught_log_error};
}
pub mod types {
    #[doc(hidden)]
    pub mod in_engine;
    #[doc(hidden)]
    pub use r_engine_kinds::lua::types::in_kinds;
    #[allow(unused_imports)]
    pub(crate) use r_engine_vm::value::{ContentValue, Str};
    #[allow(unused_imports)]
    pub(crate) use crate::in_engine::Engine;
    #[allow(unused_imports)]
    pub(crate) use crate::lua::types::in_engine::{LContent, apply_pending_pins, new_signal};
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::lua::types::in_kinds::{LEnum, LEnumItem, LFont, LSignal, RandomRegistry};
    #[allow(unused_imports)]
    pub(crate) use r_engine_vm::signal::in_base::SignalId;
}
pub mod users {
    #[doc(hidden)]
    pub use r_engine_kinds::lua::users::in_kinds;
}
pub mod vms {
    #[doc(hidden)]
    pub use r_engine_kinds::lua::vms::in_kinds;
    #[doc(hidden)]
    pub use r_engine_luacore::lua::vms::in_luacore;
    #[allow(unused_imports)]
    pub use r_engine_luacore::lua::vms::in_luacore::HARNESS;
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::lua::vms::in_kinds::Vm;
}


use std::rc::Rc;

use crate::luau::prelude::*;
use rustc_hash::FxHashMap;

use super::{
    ClassId, Engine, InstanceId, NameId,
    reflection::{EnumId, EnumItemId},
    signal::SignalId,
};

#[doc(hidden)]
pub use r_engine_vm::lua::in_base;
#[doc(hidden)]
pub use r_engine_luacore::lua::in_luacore;
use in_luacore::ENV_INDEX_CHAIN;
pub use in_luacore::{Flow, NOT_YIELDABLE, NOT_YIELDABLE_WAIT, Prelude, Ret, encode, none, raise, raise_at_caller, refuse_unyieldable, script_chunk, script_position, script_position_on, script_traceback, script_traceback_on, signal_marker, signal_marker_ptr, values, yieldable};

/// Luau-side caches: one userdata per enum item / signal (identity matters: they are table keys
/// and compared with ==), and one function per method implementation. Instance userdata live in
/// the raw API's weak / anchor tables (`raw.rs`).
#[derive(Default)]
pub struct LuaRefs {
    /// The raw Instance API (userdata, dispatch cache, lifetime)
    pub raw: Option<std::rc::Weak<raw::Api>>,
    pub enum_items: Vec<Option<LuaAnyUserData>>,
    pub enums: Vec<Option<LuaAnyUserData>>,
    pub enums_global: Option<LuaAnyUserData>,
    pub signals: Vec<Option<LuaAnyUserData>>,
    /// Behaviour methods by the (class, name) that defines them
    pub methods: FxHashMap<(ClassId, NameId), LuaFunction>,
    /// Behaviour methods as namecall runs them (protocol results, no Luau wrapper)
    pub call_methods: FxHashMap<(ClassId, NameId), LuaFunction>,
    /// Stand-ins for reflected methods without a behaviour (report + return nil), and for those a game script may not call, by the
    /// class that declares each (capabilities.rs: one function on every class that has it)
    pub unimplemented: FxHashMap<(ClassId, NameId), LuaFunction>,
    /// The functions methods the reflection data lists and the engine lacks read as (listed_members.rs), by the class in the
    /// reflection data that declares each and its name
    pub listed: FxHashMap<(u32, &'static str), LuaFunction>,
    /// The signals events the reflection data lists and the engine lacks read as where the code may not connect to them
    /// (listed_members.rs), by instance and event name
    pub listed_signals: FxHashMap<(InstanceId, &'static str), crate::signal::SignalId>,
    /// Behaviour methods in the engine's Luau as scripts call them, one C function each (instance.rs `lua_method`), by the
    /// (class, name) that defines them, with the Luau function each stands for
    pub lua_methods: FxHashMap<(ClassId, NameId), (usize, LuaFunction)>,
    pub prelude: Option<Rc<Prelude>>,
    /// The shared global table every script environment inherits
    pub shared: Option<LuaTable>,
    /// The Rust halves of the scripts' `require` (lua/builtins.rs require_function)
    pub require_begin: Option<LuaFunction>,
    pub require_run: Option<LuaFunction>,
    /// The metatable of the main VM's script environments (modules.rs environment_in)
    pub env_meta: Option<LuaTable>,
    /// A VM other than the game's (lua/vms.rs: the Studio VM, an Actor's by its key): its `_G`, its `shared` and its script
    /// environments' metatable
    pub vm_envs: FxHashMap<vms::Vm, (LuaTable, LuaTable, LuaTable)>,
    /// The Studio VM's math.randomseed, once the VM is made (lua/vms.rs studio_globals: reseeded with the game VM's)
    pub studio_randomseed: Option<LuaFunction>,
    /// Reusable Studio-context thread for cross-VM `Context.OnRequest` handlers, keyed by its registrar thread pointer
    /// (lua/stubs.rs R.RunAs)
    #[doc(hidden)]
    pub request_thread: Option<(usize, LuaThread)>,
    /// Lune's `coroutine.close` (task.cancel)
    pub coroutine_close: Option<LuaFunction>,
    /// `math.randomseed`
    pub randomseed: Option<LuaFunction>,
    /// Library tables of engine datatypes (Font, Content, ...)
    pub libraries: FxHashMap<&'static str, LuaTable>,
    /// The slots the VM holds for scripts (refs.rs)
    pub admission: Option<refs::Admission>,
    /// The instances one of whose properties showed an EditableImage
    pub shows_image: rustc_hash::FxHashSet<crate::InstanceId>,
    /// What services.luau keeps of EditableImages (their pixels), of the instances that show them (which images) and of the plain
    /// values scripts give instances, by slot (stubs.rs R.Kept), and the instances it keeps something of
    pub kept: Option<LuaTable>,
    pub keeps: rustc_hash::FxHashSet<crate::InstanceId>,
    /// What the engine's Luau does for a CustomEvent or a CustomEventReceiver that leaves the DataModel, once a receiver was
    /// attached (stubs.rs events_leave)
    pub event_leaves: Option<LuaFunction>,
    /// What the engine's Luau does for a clone of one of them (services.luau; stubs.rs kept_cloned)
    pub kept_clone: Option<LuaFunction>,
}

impl Engine {
    pub fn prelude(&self) -> Rc<Prelude> {
        self.lua.borrow().prelude.clone().expect("prelude not loaded")
    }
}


/// `debug.traceback(thread)` (diagnostics only).
pub fn traceback(lua: &Lua, thread: &LuaThread) -> Option<String> {
    let engine = lua.app_data_ref::<Rc<Engine>>()?.clone();
    let prelude = engine.lua.borrow().prelude.clone()?;
    let trace = prelude.traceback.call_one(&[thread.into()]).and_then(|v| v.read::<Option<String>>()).ok().flatten()?;
    // SAFETY: `thread` is a live thread of `lua`'s VM, its frames still on it
    Some(unsafe { own_names(&engine, thread.state(), trace) })
}

/// `trace`, `state`'s stack as `debug.traceback` writes it, with each frame of a chunk that took the name of an earlier one of the
/// same source text named by the script it ran for: a Studio 0.751 play test logs a module's error as `Err1:1: ...`, its text's
/// first chunk, over the frame `Script '...Err2', Line 1`, the module itself (tools/parity/probes/chunk_sharing.luau)
///
/// # Safety
/// `state` must be a live thread of the running VM, its stack as it was when `trace` was taken.
pub(crate) unsafe fn own_names(engine: &Engine, state: *mut crate::luau::ffi::lua_State, trace: String) -> String {
    use crate::luau::ffi;
    let modules = engine.modules.borrow();
    if modules.shared_chunks.is_empty() || unsafe { ffi::lua_checkstack(state, 8) } == 0 {
        return trace;
    }
    let mut named = String::with_capacity(trace.len());
    let mut lines = trace.lines();
    unsafe {
        let mut debug: ffi::lua_Debug = std::mem::zeroed();
        let mut level = 0;
        while ffi::lua_getinfo(state, level, c"sf".as_ptr(), &mut debug) != 0 {
            level += 1;
            if debug.what.is_null() || std::ffi::CStr::from_ptr(debug.what).to_bytes() == b"C" {
                ffi::lua_pop(state, 1); // func
                continue;
            }
            ffi::lua_getfenv(state, -1);
            let script = env_script(state);
            ffi::lua_pop(state, 2); // env (or the last table of its chain), func
            let Some(line) = lines.next() else { break };
            let own = script.and_then(|script| modules.shared_chunks.get(&script)).and_then(|(own, first)| {
                let source = (!debug.source.is_null()).then(|| std::ffi::CStr::from_ptr(debug.source).to_string_lossy())?;
                let shown = std::ffi::CStr::from_ptr(debug.short_src).to_string_lossy();
                (source.strip_prefix('=') == Some(&**first)).then(|| line.strip_prefix(&*shown).map(|rest| format!("{own}{rest}")))?
            });
            named.push_str(own.as_deref().unwrap_or(line));
            named.push('\n');
        }
    }
    for line in lines {
        named.push_str(line);
        named.push('\n');
    }
    named
}

/// The innermost script `Instance` on `state`'s call stack (each non-engine Luau frame's environment's `script`, read by
/// [`env_script`]), for `ScriptContext.Error`'s third argument. It runs no Luau, so the error reporters, `task.defer` and the
/// RunAs callbacks call it where no protected call is open, and it uses at most three slots of `state`'s stack, leaving it as
/// it found it.
///
/// # Safety
/// `state` must be a live thread of the running VM.
pub unsafe fn script_of_thread(state: *mut crate::luau::ffi::lua_State) -> Option<InstanceId> {
    unsafe { script_of_thread_on(state, state) }
}

/// Inspect a stopped thread using the protected caller for fallible field lookups.
/// Both states must belong to the same VM and have three spare slots.
pub(crate) unsafe fn script_of_thread_on(state: *mut crate::luau::ffi::lua_State, caller: *mut crate::luau::ffi::lua_State) -> Option<InstanceId> {
    use crate::luau::ffi;
    unsafe {
        let mut debug: ffi::lua_Debug = std::mem::zeroed();
        let mut level = 0;
        while level < 128 && ffi::lua_getinfo(state, level, c"slf".as_ptr(), &mut debug) != 0 {
            level += 1;
            let is_script = debug.currentline >= 0
                && !debug.source.is_null()
                && {
                    let source = std::ffi::CStr::from_ptr(debug.source).to_string_lossy();
                    let chunk = source.strip_prefix('=').or_else(|| source.strip_prefix('@')).unwrap_or(&source);
                    chunk != "[C]" && !chunk.starts_with("r-interface.") && !chunk.starts_with("r-engine.")
                };
            if is_script {
                ffi::lua_getfenv(state, -1);
                if caller != state {
                    ffi::lua_xmove(state, caller, 1);
                    ffi::lua_pop(state, 1); // func
                }
                let found = env_script(caller);
                ffi::lua_pop(caller, if caller == state { 2 } else { 1 });
                if found.is_some() {
                    return found;
                }
                continue;
            }
            ffi::lua_pop(state, 1); // func
        }
    }
    None
}

/// The `script` the environment on top of `state`'s stack names, read raw: where the environment has none of its own, the
/// tables its metatables' `__index` chain to (read raw, up to [`ENV_INDEX_CHAIN`] of them) are asked in turn, as a proxy
/// environment over a script's (`setmetatable({}, {__index = getfenv()})`) reads it. An `__index` that is no table ends the
/// search with none, so no metamethod runs. The top slot is left holding the last table read (one slot more at most while
/// reading), so the caller pops one value either way.
///
/// # Safety
/// `state` must be a live thread of the running VM with the environment (any value) on top.
unsafe fn env_script(state: *mut crate::luau::ffi::lua_State) -> Option<InstanceId> {
    use crate::luau::ffi;
    unsafe {
        for _ in 0..=ENV_INDEX_CHAIN {
            if ffi::lua_type(state, -1) != ffi::LUA_TTABLE {
                return None;
            }
            if ffi::lua_rawgetfield(state, -1, c"script".as_ptr()) != ffi::LUA_TNIL {
                let found = raw::stack_instance(state, -1);
                ffi::lua_pop(state, 1); // script
                return found;
            }
            ffi::lua_pop(state, 1); // nil
            if ffi::lua_getmetatable(state, -1) == 0 {
                return None;
            }
            ffi::lua_replace(state, -2); // (table, metatable) -> (metatable)
            ffi::lua_rawgetfield(state, -1, c"__index".as_ptr());
            ffi::lua_replace(state, -2); // (metatable, __index) -> (__index)
        }
    }
    None
}

/// typeof as scripts see it (registered table types, Vector3 for native vectors).
pub fn typeof_value(engine: &Engine, value: &LuaValue) -> String {
    match value {
        LuaValue::Nil => "nil".into(),
        LuaValue::Boolean(_) => "boolean".into(),
        LuaValue::Number(_) => "number".into(),
        LuaValue::String(_) => "string".into(),
        LuaValue::Function(_) => "function".into(),
        LuaValue::Thread(_) => "thread".into(),
        LuaValue::Vector(_) => "Vector3".into(),
        LuaValue::UserData(ud) if raw::instance_of_ud(ud).is_some() => raw::instance_of_ud(ud).map_or("Instance", |id| raw::object_type_name(engine, id)).into(),
        _ => {
            let prelude = engine.lua.borrow().prelude.clone();
            match prelude {
                Some(prelude) => prelude.typeof_fn.call_one(std::slice::from_ref(value)).and_then(|v| v.to_str()).unwrap_or_else(|_| "userdata".into()),
                None => value.type_name().into(),
            }
        }
    }
}

pub use raw::{instance_id, instance_value};

pub fn enum_item_value(lua: &Lua, engine: &Engine, item: EnumItemId) -> LuaResult<LuaValue> {
    // With the raw Instance API, enum item userdata live in its Luau table (as `signal_value` keeps signals):
    // avoids allocating a dense ~16k-slot Rust vector (~260 KB) per engine and pinning every accessed item in the registry.
    if let Some(existing) = raw::enum_item_userdata(engine, item)? {
        if !existing.is_nil() {
            return Ok(existing);
        }
        let userdata = lua.create_userdata(crate::tags::ENUM_ITEM, types::LEnumItem(item))?;
        raw::remember_enum_item(engine, item, &userdata)?;
        return Ok(LuaValue::UserData(userdata));
    }
    let index = item as usize;
    {
        let refs = engine.lua.borrow();
        if let Some(Some(existing)) = refs.enum_items.get(index) {
            return Ok(LuaValue::UserData(existing.clone()));
        }
    }
    let userdata = lua.create_userdata(crate::tags::ENUM_ITEM, types::LEnumItem(item))?;
    {
        let mut refs = engine.lua.borrow_mut();
        if refs.enum_items.len() <= index {
            refs.enum_items.resize(index + 1, None);
        }
        refs.enum_items[index] = Some(userdata.clone());
    }
    raw::remember_enum_item(engine, item, &userdata)?;
    Ok(LuaValue::UserData(userdata))
}

pub fn enum_value(lua: &Lua, engine: &Engine, id: EnumId) -> LuaResult<LuaValue> {
    let index = id as usize;
    {
        let refs = engine.lua.borrow();
        if let Some(Some(existing)) = refs.enums.get(index) {
            return Ok(LuaValue::UserData(existing.clone()));
        }
    }
    let userdata = lua.create_userdata(crate::tags::ENUM, types::LEnum(id))?;
    let mut refs = engine.lua.borrow_mut();
    if refs.enums.len() <= index {
        refs.enums.resize(index + 1, None);
    }
    refs.enums[index] = Some(userdata.clone());
    Ok(LuaValue::UserData(userdata))
}

pub fn signal_value(lua: &Lua, engine: &Engine, signal: SignalId) -> LuaResult<LuaValue> {
    // With the raw Instance API, the signal userdata are kept in its Luau table only (the C `__index`
    // reads them there): a Rust-side handle each would take a slot of the VM's reference stack per
    // signal a script ever touched
    if let Some(existing) = raw::signal_userdata(engine, signal)? {
        if !existing.is_nil() {
            return Ok(existing);
        }
        let userdata = lua.create_userdata(crate::tags::SIGNAL, types::LSignal(signal, engine.state.borrow().signals.generation(signal)))?;
        raw::remember_signal(engine, signal, &userdata)?;
        return Ok(LuaValue::UserData(userdata));
    }
    let index = signal as usize;
    {
        let refs = engine.lua.borrow();
        if let Some(Some(existing)) = refs.signals.get(index) {
            return Ok(LuaValue::UserData(existing.clone()));
        }
    }
    let userdata = lua.create_userdata(crate::tags::SIGNAL, types::LSignal(signal, engine.state.borrow().signals.generation(signal)))?;
    {
        let mut refs = engine.lua.borrow_mut();
        if refs.signals.len() <= index {
            refs.signals.resize(index + 1, None);
        }
        refs.signals[index] = Some(userdata.clone());
    }
    raw::remember_signal(engine, signal, &userdata)?;
    Ok(LuaValue::UserData(userdata))
}

/// Argument helpers (engine functions parse their own arguments: conversion failures must be
/// Roblox errors, not the binding's).
pub struct Args(pub LuaMultiValue);

impl Args {
    #[inline]
    pub fn new(args: LuaMultiValue) -> Self {
        Self(args)
    }

    #[inline]
    pub fn get(&self, index: usize) -> &LuaValue {
        self.0.get(index).unwrap_or(&LuaValue::Nil)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn number(&self, index: usize) -> Option<f64> {
        match self.get(index) {
            LuaValue::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn string(&self, index: usize) -> Option<LuaString> {
        match self.get(index) {
            LuaValue::String(s) => Some(s.clone()),
            _ => None,
        }
    }

    pub fn boolean(&self, index: usize) -> bool {
        !matches!(self.get(index), LuaValue::Nil | LuaValue::Boolean(false))
    }

    #[inline]
    pub fn instance(&self, index: usize) -> Option<InstanceId> {
        raw::instance_id(self.get(index))
    }

    pub fn rest(&self, from: usize) -> LuaMultiValue {
        LuaMultiValue::from_iter(self.0.iter().skip(from).cloned())
    }
}

