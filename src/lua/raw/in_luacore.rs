//! What the crate `luacore` has of `lua::raw`, which itself is in `engine`

use super::*;
use crate::reflection::Reflection;
use mlua::ffi;
use mlua::prelude::*;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::cell::Cell;
use std::ffi::c_char;
use std::ffi::c_int;
use std::panic::AssertUnwindSafe;
use std::panic::catch_unwind;
use std::sync::Arc;
use std::sync::OnceLock;
use super::super::instance as linstance;

/// A tag only used to check the Udata header layout at startup.
#[doc(hidden)]
pub const PROBE_TAG: c_int = 74;

#[doc(hidden)]
pub const REGISTRY: c_int = ffi::LUA_REGISTRYINDEX;

// Udata header (lobject.h): tt, marked, memcat, tag (u8 each), len (int), metatable, data
#[doc(hidden)]
pub const TAG_OFFSET: usize = 13;
#[doc(hidden)]
pub const LEN_OFFSET: usize = 12;

// Dispatch

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum Read {
    /// A reflected property without a getter: the stored value or the class default
    Plain,
    Name,
    Parent,
    ClassName,
    /// Sound's computed playback reads (world/sound.rs)
    SoundTimePosition,
    SoundIsPlaying,
    SoundIsPaused,
    SoundIsLoaded,
    SoundTimeLength,
    Method,
    Event,
    /// Not a member: a child by name, else an error
    Child,
    /// Getters, callbacks: `instance::get`
    Slow,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum Write {
    /// A writable reflected property without a setter (property index)
    Plain(u32),
    /// A Sound or SoundGroup Volume write: held to 0..10 (NaN kept, -0 kept) inline by `linstance::volume_for`, skipping PRE_STORE
    Volume(u32),
    Parent,
    Name,
    Slow,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum Base {
    FindFirstChild,
    IsA,
    GetChildren,
    GetDescendants,
    FindFirstChildOfClass,
    FindFirstChildWhichIsA,
    FindFirstAncestor,
    FindFirstAncestorOfClass,
    FindFirstAncestorWhichIsA,
    IsDescendantOf,
    IsAncestorOf,
    GetPropertyChangedSignal,
    GetAttribute,
    SetAttribute,
    GetFullName,
    WaitForChild,
    HasTag,
    /// BindableEvent:Fire (services/mod.rs): fires Event with the arguments
    FireBindable,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum Call {
    /// An Instance method implemented inline (the base behaviour, not overridden)
    Base(Base),
    /// Any other method: its function (protocol or Luau) called from C
    Function,
    /// Not a method: `instance[key](instance, ...)`
    NotMethod,
}

#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct Member {
    #[doc(hidden)]
    pub read: Read,
    #[doc(hidden)]
    pub write: Write,
    #[doc(hidden)]
    pub call: Call,
    /// Slot in the functions table of the function `instance[key]` returns (0: not yet made)
    #[doc(hidden)]
    pub index_fn: c_int,
    /// Slot of the function a method call runs (0: not yet made)
    #[doc(hidden)]
    pub call_fn: c_int,
    /// What a call of it costs Studio (crate::cost), charged to the work clock
    #[doc(hidden)]
    pub cost: f32,
    /// What it reads beyond the instance's first touch when that is touched alone in the frame (cost.rs COLD_PLACE, method_alone)
    #[doc(hidden)]
    pub alone: f32,
    /// The name its value is kept under: the key's own, or for a deprecated lower-case property the property it
    /// stands for (`brickColor` -> BrickColor, Engine::member_name)
    #[doc(hidden)]
    pub name: NameId,
    /// A BasePart's read of where it is or how it moves (CFrame, Position, Orientation, Velocity, RotVelocity,
    /// AssemblyAngularVelocity): a client works the part out again and keeps its motion (world/gravity.rs placed_read)
    #[doc(hidden)]
    pub placed: bool,
    /// Precomputed write flags and prices for `Write::Plain` and `Write::Name`
    #[doc(hidden)]
    pub write_plan: linstance::WritePlan,
    /// A `Call::Base` method the reference does not mark Safe: a parallel part's call is refused (lua/thread_safety.rs)
    #[doc(hidden)]
    pub parallel_refused: bool,
    /// A property the reference does not mark Safe: a parallel part's write is refused (lua/thread_safety.rs)
    #[doc(hidden)]
    pub parallel_write: bool,
    /// An event the reference does not mark Safe, or a property it marks Unsafe: a parallel part's read is refused
    /// (lua/thread_safety.rs)
    #[doc(hidden)]
    pub parallel_read: bool,
}

#[doc(hidden)]
pub fn base_method(name: NameId) -> Option<Base> {
    const MAP: &[(K, Base)] = &[
        (K::FindFirstChild, Base::FindFirstChild),
        (K::findFirstChild, Base::FindFirstChild),
        (K::IsA, Base::IsA),
        (K::isA, Base::IsA),
        (K::GetChildren, Base::GetChildren),
        (K::children, Base::GetChildren),
        (K::getChildren, Base::GetChildren),
        (K::GetDescendants, Base::GetDescendants),
        (K::FindFirstChildOfClass, Base::FindFirstChildOfClass),
        (K::FindFirstChildWhichIsA, Base::FindFirstChildWhichIsA),
        (K::FindFirstAncestor, Base::FindFirstAncestor),
        (K::FindFirstAncestorOfClass, Base::FindFirstAncestorOfClass),
        (K::FindFirstAncestorWhichIsA, Base::FindFirstAncestorWhichIsA),
        (K::IsDescendantOf, Base::IsDescendantOf),
        (K::isDescendantOf, Base::IsDescendantOf),
        (K::IsAncestorOf, Base::IsAncestorOf),
        (K::GetPropertyChangedSignal, Base::GetPropertyChangedSignal),
        (K::GetAttribute, Base::GetAttribute),
        (K::SetAttribute, Base::SetAttribute),
        (K::GetFullName, Base::GetFullName),
        (K::WaitForChild, Base::WaitForChild),
        (K::HasTag, Base::HasTag),
    ];
    MAP.iter().find(|(k, _)| *k as NameId == name).map(|(_, base)| *base)
}

/// GetChildren templates in a weak-valued Luau table (key `(instance, CHILDREN_KEY)`, version: its child_version).
/// (Datatype property values are no longer kept: each read is a new userdata, as a client's is.)
#[derive(Default)]
#[doc(hidden)]
pub struct ValueCache {
    #[doc(hidden)]
    pub map: FxHashMap<(InstanceId, NameId), (u32, c_int)>,
    #[doc(hidden)]
    pub free: Vec<c_int>,
    next: c_int,
}

/// The value-cache key of an instance's GetChildren list (version: its child_version).
#[doc(hidden)]
pub const CHILDREN_KEY: NameId = NameId::MAX;

impl ValueCache {
    #[doc(hidden)]
    pub fn slot(&mut self, key: (InstanceId, NameId), version: u32) -> c_int {
        let slot = match self.map.get(&key) {
            Some(&(_, slot)) => slot,
            None => match self.free.pop() {
                Some(slot) => slot,
                None => {
                    self.next += 1;
                    self.next
                }
            },
        };
        self.map.insert(key, (version, slot));
        slot
    }
}

/// Userdata lifetime bookkeeping (touched by the destructor: never allocate Lua memory while
/// this is borrowed).
#[derive(Default)]
#[doc(hidden)]
pub struct Gc {
    /// Live userdata per slot index (0 or 1, 2 while a collected one awaits its destructor)
    #[doc(hidden)]
    pub live: Vec<u32>,
    /// Wrappers of newly attached instances kept until the next engine collection
    #[doc(hidden)]
    pub anchored: FxHashSet<InstanceId>,
    /// Slots whose last userdata was freed since the last collection
    #[doc(hidden)]
    pub dead: Vec<u32>,
    /// Instances that were unparented since the last collection
    #[doc(hidden)]
    pub orphans: Vec<InstanceId>,
    /// Per parentless root a collection found held: the instance that held it (`find_garbage`)
    #[doc(hidden)]
    pub holders: FxHashMap<InstanceId, InstanceId>,
    /// Roots whose tree an instance property or queued work (not a Luau userdata or a pin) kept at the last
    /// collection: nothing signals the day that reference goes, so they are looked at again (`find_garbage`)
    #[doc(hidden)]
    pub kept: Vec<InstanceId>,
    /// Frames since the last collection
    #[doc(hidden)]
    pub frames: u32,
    /// Bytes of pixels kept of the EditableImage in each slot ([`set_pixel_bytes`])
    #[doc(hidden)]
    pub pixels: FxHashMap<u32, usize>,
    /// Those of the images among `dead`
    #[doc(hidden)]
    pub dead_pixels: usize,
}

/// A parent change the anchor table has not seen yet.
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Moved {
    #[doc(hidden)]
    pub id: InstanceId,
    /// The DataModel membership of the subtree changed: re-anchor the whole subtree
    #[doc(hidden)]
    pub subtree: bool,
    #[doc(hidden)]
    pub unparented: bool,
}

/// Registry references (for C) of the Luau tables and functions the fast path uses.
#[derive(Default, Clone, Copy)]
#[doc(hidden)]
pub struct Refs {
    #[doc(hidden)]
    pub anchors: c_int,
    #[doc(hidden)]
    pub weak_values: c_int,
    #[doc(hidden)]
    pub values: c_int,
    #[doc(hidden)]
    pub enums: c_int,
    #[doc(hidden)]
    pub enum_ids: c_int,
    #[doc(hidden)]
    pub signals: c_int,
    #[doc(hidden)]
    pub functions: c_int,
    #[doc(hidden)]
    pub slow_index: c_int,
    #[doc(hidden)]
    pub slow_newindex: c_int,
    #[doc(hidden)]
    pub resolve_call: c_int,
    #[doc(hidden)]
    pub bridge: c_int,
    #[doc(hidden)]
    pub replacements: c_int,
}

#[doc(hidden)]
pub const MEMBER_IC_SIZE: usize = 512;
const MEMBER_IC_MASK: usize = MEMBER_IC_SIZE - 1;

#[doc(hidden)]
pub const EMPTY_MEMBER: Member = Member {
    read: Read::Child,
    write: Write::Slow,
    call: Call::NotMethod,
    index_fn: 0,
    call_fn: 0,
    cost: 0.0,
    alone: 0.0,
    name: 0,
    placed: false,
    write_plan: linstance::EMPTY_WRITE_PLAN,
    parallel_refused: false,
    parallel_write: false,
    parallel_read: false,
};

#[inline]
#[doc(hidden)]
pub fn member_ic_key(class: ClassId, name: NameId) -> u64 {
    ((u64::from(class) + 1) << 32) | u64::from(name)
}

#[inline]
#[doc(hidden)]
pub fn member_ic_slot(class: ClassId, name: NameId) -> usize {
    ((class as usize).wrapping_mul(0x9e37_79b9) ^ (name as usize)) & MEMBER_IC_MASK
}

/// Single-ownership handle to the VM's registry-rooted bridge table (slot 1 transfers values between
/// Rust/mlua and a Luau C stack with zero pcall or closure allocation). Holding an `Rc<BridgeSlot>`
/// keeps the `LuaRegistryKey` alive so `registry_ref` cannot be unreffed or recycled while any holder
/// (`Api` or `globals::ReuseBridge`) still uses it.
#[doc(hidden)]
pub struct BridgeSlot {
    #[doc(hidden)]
    pub table: LuaTable,
    registry_ref: c_int,
    _key: LuaRegistryKey,
}

impl BridgeSlot {
    #[doc(hidden)]
    pub fn new(lua: &Lua) -> LuaResult<Self> {
        let table = lua.create_table_with_capacity(1, 0)?;
        let key = lua.create_registry_value(table.clone())?;
        let registry_ref = key.id();
        Ok(Self { table, registry_ref, _key: key })
    }

    #[inline]
    #[doc(hidden)]
    pub fn registry_ref(&self) -> c_int {
        self.registry_ref
    }

    /// Pushes an mlua value onto `state` through the bridge table (zero Luau heap allocations, zero pcall).
    /// Returns `false` (leaving `state`'s stack height unchanged) if the stack cannot hold 3 slots,
    /// storing into the bridge slot fails, or the registry slot does not hold a table.
    ///
    /// # Safety
    /// `state` must be a live thread of the VM that created this [`BridgeSlot`]. Stack capacity for
    /// 3 slots and the registry slot's table type are checked in-code.
    #[must_use]
    #[doc(hidden)]
    pub unsafe fn push<V: mlua::IntoLua>(&self, state: *mut ffi::lua_State, value: V) -> bool {
        #[cfg(debug_assertions)]
        let top_before = unsafe { ffi::lua_gettop(state) };
        if unsafe { ffi::lua_checkstack(state, 3) } == 0 {
            return false;
        }
        if self.table.raw_set(1, value).is_err() {
            return false;
        }
        unsafe {
            let kind = ffi::lua_rawgeti_(state, REGISTRY, self.registry_ref);
            if kind != ffi::LUA_TTABLE {
                ffi::lua_pop(state, 1);
                let _ = self.table.raw_set(1, LuaValue::Nil);
                return false;
            }
            ffi::lua_rawgeti_(state, -1, 1);
            ffi::lua_pushnil(state);
            ffi::lua_rawseti_(state, -3, 1);
            ffi::lua_remove(state, -2);
            #[cfg(debug_assertions)]
            debug_assert_eq!(ffi::lua_gettop(state), top_before + 1, "BridgeSlot::push must grow stack by 1");
        }
        true
    }

    /// Pops the top value from `state` as an mlua value through the bridge table (zero pcall).
    ///
    /// # Safety
    /// `state` must be a live thread of the VM that created this [`BridgeSlot`] with at least 1 value
    /// on the stack. Stack capacity for 1 free slot and the registry slot's table type are checked in-code.
    #[doc(hidden)]
    pub unsafe fn pop(&self, state: *mut ffi::lua_State) -> LuaResult<LuaValue> {
        #[cfg(debug_assertions)]
        let top_before = unsafe { ffi::lua_gettop(state) };
        #[cfg(debug_assertions)]
        debug_assert!(top_before >= 1, "BridgeSlot::pop requires at least 1 value on the stack");
        if unsafe { ffi::lua_checkstack(state, 1) } == 0 {
            return Err(LuaError::StackError);
        }
        unsafe {
            let kind = ffi::lua_rawgeti_(state, REGISTRY, self.registry_ref);
            if kind != ffi::LUA_TTABLE {
                ffi::lua_pop(state, 1);
                return Err(LuaError::runtime("BridgeSlot registry ref does not hold a table"));
            }
            ffi::lua_insert(state, -2);
            ffi::lua_rawseti_(state, -2, 1);
            ffi::lua_pop(state, 1);
            #[cfg(debug_assertions)]
            debug_assert_eq!(ffi::lua_gettop(state), top_before - 1, "BridgeSlot::pop must shrink stack by 1");
        }
        let value = self.table.raw_get(1);
        let _ = self.table.raw_set(1, LuaValue::Nil);
        value
    }
}

#[doc(hidden)]
pub static ATOM_REFLECTION: OnceLock<Arc<Reflection>> = OnceLock::new();

/// `useratom`: a string's atom is its member NameId (-1: not a member name, -2: look it up). The VM asks once per new string,
/// and the answer is a lookup by its bytes: the member atoms cache's miss (a later read off the string is its hit).
#[doc(hidden)]
pub unsafe extern "C-unwind" fn user_atom(_state: *mut ffi::lua_State, s: *const c_char, len: usize) -> i16 {
    let Some(reflection) = ATOM_REFLECTION.get() else { return -2 };
    crate::profiler::caches::miss(crate::profiler::caches::Cache::Atoms);
    let bytes = unsafe { std::slice::from_raw_parts(s as *const u8, len) };
    match reflection.name_id_bytes(bytes) {
        Some(id) if id < i16::MAX as NameId => id as i16,
        Some(_) => -2,
        None => -1,
    }
}

#[doc(hidden)]
pub fn registry_table(lua: &Lua, keys: &mut Vec<LuaRegistryKey>, mode: Option<&str>) -> LuaResult<(LuaTable, c_int)> {
    let table = lua.create_table()?;
    if let Some(mode) = mode {
        let meta = lua.create_table()?;
        meta.raw_set("__mode", mode)?;
        table.set_metatable(Some(meta))?;
    }
    let key = lua.create_registry_value(table.clone())?;
    let id = key.id();
    keys.push(key);
    Ok((table, id))
}

#[doc(hidden)]
pub fn registry_function(lua: &Lua, keys: &mut Vec<LuaRegistryKey>, function: LuaFunction) -> LuaResult<c_int> {
    let key = lua.create_registry_value(function)?;
    let id = key.id();
    keys.push(key);
    Ok(id)
}

// Replaced methods (Context.Replace, record/run.rs)

/// A replaced method's entry: the handler (nil: the engine's own method runs)
#[doc(hidden)]
pub const ENTRY_HANDLER: c_int = 1;
/// A replaced method's entry: the current spy's calls (nil once restored)
#[doc(hidden)]
pub const ENTRY_CALLS: c_int = 2;
/// A replaced method's entry: the value `instance.Method` reads ([`replaced_value`])
#[doc(hidden)]
pub const ENTRY_VALUE: c_int = 3;

/// Appends the arguments after self (stack 2..=`last`) as a new list, with their count in `n` as table.pack keeps it, to the calls
/// of the replacement entry at stack index `entry`. False once that replacement was restored.
#[doc(hidden)]
pub unsafe fn record_call(state: *mut ffi::lua_State, entry: c_int, last: c_int) -> bool {
    unsafe {
        ffi::lua_rawcheckstack(state, 3);
        let current = ffi::lua_rawgeti_(state, entry, ENTRY_CALLS) == ffi::LUA_TTABLE;
        if current {
            ffi::lua_createtable(state, last - 1, 1);
            for index in 2..=last {
                ffi::lua_pushvalue(state, index);
                ffi::lua_rawseti_(state, -2, index - 1);
            }
            ffi::lua_pushinteger_(state, last - 1);
            ffi::lua_rawsetfield(state, -2, c"n".as_ptr());
            let count = ffi::lua_objlen(state, -2) as c_int;
            ffi::lua_rawseti_(state, -2, count + 1);
        }
        ffi::lua_pop(state, 1);
        current
    }
}

/// The value `instance.Method` reads while the method is replaced on that instance (upvalues: the instance, the engine's own method
/// value, the entry). A call with that instance as self is recorded and runs the handler, or without one the engine's method value.
/// A call with any other self, and every call once restored, runs the engine's method value.
#[doc(hidden)]
pub unsafe extern "C-unwind" fn replaced_value(state: *mut ffi::lua_State) -> c_int {
    unsafe {
        let top = ffi::lua_gettop(state);
        let entry = ffi::lua_upvalueindex(3);
        let recorded = top >= 1 && ffi::lua_rawequal(state, 1, ffi::lua_upvalueindex(1)) != 0 && record_call(state, entry, top);
        if !recorded || ffi::lua_rawgeti_(state, entry, ENTRY_HANDLER) != ffi::LUA_TFUNCTION {
            if recorded {
                ffi::lua_pop(state, 1);
            }
            ffi::lua_pushvalue(state, ffi::lua_upvalueindex(2));
        }
        ffi::lua_insert(state, 1);
        ffi::lua_call(state, top, ffi::LUA_MULTRET);
        if ffi::lua_status(state) != ffi::LUA_OK {
            return -1;
        }
        ffi::lua_gettop(state)
    }
}

/// [`replaced_value`] after its call yielded: the results are the stack ([`namecall_continue`]).
#[doc(hidden)]
pub unsafe extern "C-unwind" fn replaced_continue(state: *mut ffi::lua_State, _status: c_int) -> c_int {
    unsafe {
        ffi::lua_rawcheckstack(state, 1);
        ffi::lua_gettop(state)
    }
}

// C helpers

#[doc(hidden)]
pub enum Out {
    /// Return this many values from the C function
    Ret(c_int),
    /// Raise a script error (level 1: prefixed with the calling line's position)
    Raise(String, u8),
    /// Take the mlua fallback
    Slow,
    /// (namecall) call the member's function
    General,
    /// (namecall) `instance[key](instance, ...)`
    NotMethod,
    /// (namecall) a method Context.Replace replaced on the instance: its entry's slot ([`namecall_replaced`])
    Replaced(c_int),
}

#[inline]
#[doc(hidden)]
pub fn guard(body: impl FnOnce() -> Out) -> Out {
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(out) => out,
        Err(panic) if super::super::refs::is_exhaustion(&*panic) => Out::Raise(super::super::refs::message(), 0),
        Err(panic) => {
            let message = panic
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "panic".into());
            Out::Raise(format!("engine error: {message}"), 0)
        }
    }
}

#[inline]
#[doc(hidden)]
pub unsafe fn arg_bytes<'a>(state: *mut ffi::lua_State, index: c_int) -> Option<&'a [u8]> {
    unsafe {
        if ffi::lua_type(state, index) != ffi::LUA_TSTRING {
            return None;
        }
        let mut len = 0usize;
        let data = ffi::lua_tolstring(state, index, &mut len);
        Some(std::slice::from_raw_parts(data as *const u8, len))
    }
}

#[inline]
#[doc(hidden)]
pub unsafe fn push_bytes(state: *mut ffi::lua_State, bytes: &[u8]) {
    unsafe { ffi::lua_pushlstring_(state, bytes.as_ptr() as *const c_char, bytes.len()) }
}

/// What a client spends on a property write it refuses past the error's own price (lua/cfunction.rs charge_raised), told by the
/// error's words (measured, Studio 0.747, a playing client and a server: cost.rs WRITE_REFUSED, WRITE_CAST_REFUSED): a value of the
/// wrong type for a property that is no enum ("Unable to assign property Size. Vector3 expected, got string"), and the other
/// refusals (read only, an enum's unknown item or a value an enum cannot take, an Instance of a class the property does not take, a
/// locked Parent, a circular one). An error raised at the script's line (a Parent written a number) and a member that is not (an
/// unknown member's write) cost the error alone.
#[doc(hidden)]
pub fn write_refused_price(message: &[u8], level: c_int) -> f64 {
    let contains = |text: &[u8], needle: &[u8]| text.windows(needle.len()).any(|window| window == needle);
    if level != 0 {
        return 0.0;
    }
    if let Some(rest) = message.strip_prefix(b"Unable to assign property ") {
        // (the property's name, then ". " and why: "Property is read only", "Invalid value ... for enum", "EnumItem, number, or
        // string expected, got ...", "EnumItem of type ... expected, got ...", "<Type> expected, got <type>")
        let reason = rest.windows(2).position(|pair| pair == b". ").map_or(rest, |at| &rest[at + 2..]);
        let enum_or_rule = reason.starts_with(b"EnumItem") || reason.starts_with(b"Invalid value") || !contains(reason, b" expected, got ");
        return if enum_or_rule { crate::cost::WRITE_REFUSED } else { crate::cost::WRITE_CAST_REFUSED };
    }
    let class = message.starts_with(b"Expected ") && contains(message, b" got ") && message.ends_with(b".");
    if class || message.starts_with(b"The Parent property of ") || contains(message, b" would result in circular reference") {
        crate::cost::WRITE_REFUSED
    } else {
        0.0
    }
}

thread_local! {
    /// The method a `:` call is about to run through its member function ([`namecall_general`]), whose price [`namecall_fast`]
    /// charged: a Luau method's function, which a function value shares, takes it ([`namecalled`]) and charges nothing more.
    #[doc(hidden)]
    pub static NAMECALLED: Cell<NameId> = const { Cell::new(NameId::MAX) };
}

/// Whether the running call of method `name`'s function came from a `:` call ([`NAMECALLED`], taken), not from its function value.
#[doc(hidden)]
pub fn namecalled(name: NameId) -> bool {
    NAMECALLED.with(|called| {
        let was = called.get() == name;
        if was {
            called.set(NameId::MAX);
        }
        was
    })
}

/// A base method's string parameter (stack index 2) as the inline call reads it, as a client casts it (services::strings): a string
/// as it is, a number as its `%.20g` text (convert::cast_number_text, which calls nothing in the VM, so the call keeps its price),
/// nil "Argument 1 missing or nil"; any other value is the behaviour's (Out::General), which warns and casts it.
#[doc(hidden)]
#[inline]
pub unsafe fn param_text<'a>(state: *mut ffi::lua_State) -> Result<std::borrow::Cow<'a, [u8]>, Out> {
    unsafe {
        match ffi::lua_type(state, 2) {
            ffi::LUA_TSTRING => Ok(std::borrow::Cow::Borrowed(arg_bytes(state, 2).unwrap_or_default())),
            ffi::LUA_TNUMBER => {
                let number = ffi::lua_tonumberx(state, 2, std::ptr::null_mut());
                Ok(std::borrow::Cow::Owned(super::super::convert::cast_number_text(number).into_bytes()))
            }
            kind if kind <= ffi::LUA_TNIL => Err(Out::Raise("Argument 1 missing or nil".into(), 0)),
            _ => Err(Out::General),
        }
    }
}

/// A child search's recursive flag (stack index 3) as the inline call reads it: none or nil false, a boolean, a number true unless
/// 0; any other value is the behaviour's (Out::General), which refuses it as a client does (lua/instance.rs `searching`).
#[doc(hidden)]
pub unsafe fn recursive_flag(state: *mut ffi::lua_State) -> Result<bool, Out> {
    unsafe {
        match ffi::lua_type(state, 3) {
            ffi::LUA_TBOOLEAN => Ok(ffi::lua_toboolean(state, 3) != 0),
            ffi::LUA_TNUMBER => Ok(ffi::lua_tonumberx(state, 3, std::ptr::null_mut()) != 0.0),
            kind if kind <= ffi::LUA_TNIL => Ok(false),
            _ => Err(Out::General),
        }
    }
}

// typeof

unsafe extern "C-unwind" {
    #[doc(hidden)]
    pub fn lua_clonetable(state: *mut ffi::lua_State, index: c_int);
    #[doc(hidden)]
    pub fn lua_settypeofnames(state: *mut ffi::lua_State, index: c_int, vectorname: *const c_char);
}

#[doc(hidden)]
pub const UTAG_PROXY: c_int = ffi::LUA_UTAG_LIMIT + 1;

/// Frames between looks at the trees a property or queued work kept (a tween that ends, an ObjectValue that is
/// cleared): about two seconds at 60 fps.
#[doc(hidden)]
pub const KEPT_RECHECK_FRAMES: u32 = 120;

/// A Luau C-API helper's stack contract, checked where checks are on (a debug build, the library's own tests): runs `body`, the
/// helper's work, and when it returns, by any return in it, checks that the stack is `pushed` slots higher than when it started (0
/// for a helper that leaves the stack as it found it). An error that unwinds out of `body` (a Luau error, an allocation failure)
/// skips the check: what the stack holds in the middle of an error is no helper's contract. Elsewhere it is `body()`.
///
/// # Safety
/// `state` must be a live thread, and stay so while `body` runs.
#[inline(always)]
#[allow(unused_variables)]
#[doc(hidden)]
pub unsafe fn stack_checked<R>(state: *mut mlua::ffi::lua_State, pushed: c_int, body: impl FnOnce() -> R) -> R {
    let checked = cfg!(debug_assertions) || crate::testing::on();
    // SAFETY: the caller's
    let expected = if checked { unsafe { mlua::ffi::lua_gettop(state) + pushed } } else { 0 };
    let result = body();
    if checked {
        // SAFETY: the caller's
        let top = unsafe { mlua::ffi::lua_gettop(state) };
        assert_eq!(top, expected, "a Luau C-API helper left the stack at {top} slots, its contract says {expected}");
    }
    result
}
