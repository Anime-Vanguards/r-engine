//! Instances as raw tagged Luau userdata with C metamethods (the hot path of the script API),
//! and their lifetime.
//!
//! An Instance is a 24-byte userdata with tag [`INSTANCE_TAG`] (payload: slot index, generation,
//! creation serial and a pointer to this engine's [`Api`]); the tag's metatable (`lua_setuserdatametatable`) holds
//! C functions for `__index`, `__newindex`, `__namecall` and `__tostring`. They bypass mlua's
//! callback machinery: keys resolve through Luau string atoms (`useratom` maps a string to its
//! interned `NameId` once per string), members through a per-(class, name) dispatch cache, and
//! the common cases (plain property reads and writes of primitive / enum / instance values,
//! datatype values (a new userdata each read), Name / Parent / ClassName, children by name, events, the frequent
//! Instance methods) run without a Luau or mlua call. Everything else falls back to mlua
//! functions (`instance::get` / `instance::assign`, a behaviour method's protocol function)
//! called from C. Script errors are raised from the C function itself with `luaL_where(L, 1)`
//! (the script line), after every Rust value is dropped, exactly where the old Luau wrappers
//! raised them; method yields are `lua_yield` from the C function (it has a continuation, so the
//! Luau stub methods it calls may yield too).
//!
//! Lifetime: weak-valued pages indexed by slot reuse each live userdata. A subtree entering the
//! DataModel keeps its wrappers through the current batch of hierarchy changes, until
//! [`collect`]. Later lookups can make a new wrapper for the same instance. A userdata's
//! destructor counts it out; [`collect`] (run from the frame loop) frees a parentless subtree
//! once none of its instances has a userdata, nothing in the engine references it (instance
//! properties, queued events and timers, pins) and it is not the DataModel.

use std::{cell::{Cell, RefCell}, ffi::{c_char, c_int, c_void}, panic::{AssertUnwindSafe, catch_unwind}, rc::Rc};

use mlua::{ffi, prelude::*};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::{ClassId, Engine, InstanceId, K, NameId, State, dom::flags, instance as core, value::Value};

#[doc(hidden)]
pub use r_engine_base::lua::raw::in_base;
#[doc(hidden)]
pub use r_engine_luacore::lua::raw::in_luacore;
#[doc(hidden)]
pub use r_engine_kinds::lua::raw::in_kinds;
pub use in_base::INSTANCE_TAG;
pub(crate) use in_luacore::BridgeSlot;
use in_luacore::{
    CHILDREN_KEY, EMPTY_MEMBER, ENTRY_CALLS, ENTRY_HANDLER, ENTRY_VALUE, Gc, KEPT_RECHECK_FRAMES, LEN_OFFSET, Member,
    Moved, Out, REGISTRY, Refs, TAG_OFFSET, UTAG_PROXY, ValueCache, guard, lua_settypeofnames, member_ic_key,
    member_ic_slot, push_bytes, replaced_continue, replaced_value, write_refused_price,
};
#[doc(hidden)]
pub use in_luacore::{Base, Call};
use in_kinds::{SYNC_MOVED, SYNC_WALK};

#[repr(C)]
#[doc(hidden)]
pub struct Payload {
    #[doc(hidden)]
    pub index: u32,
    #[doc(hidden)]
    pub generation: u32,
    /// The instance's creation serial: what the patched VM hashes an Instance key by (ltable.cpp `hashuserdata`). A slot is
    /// reused when the collector frees an instance, which depends on the heap, so a slot hash orders `pairs` differently per run.
    serial: u32,
    #[doc(hidden)]
    pub api: *const Api,
}

#[doc(hidden)]
pub const PAYLOAD_SIZE: usize = std::mem::size_of::<Payload>();

/// The instance behind a userdata (no Lua call: reads the Udata header in front of the payload).
#[inline]
pub fn instance_of_ud(ud: &LuaAnyUserData) -> Option<InstanceId> {
    let data = ud.to_pointer() as *const u8;
    if data.is_null() {
        return None;
    }
    unsafe {
        if *data.sub(TAG_OFFSET) as c_int != INSTANCE_TAG
            || std::ptr::read_unaligned(data.sub(LEN_OFFSET) as *const i32) as usize != PAYLOAD_SIZE
        {
            return None;
        }
        let payload = &*(data as *const Payload);
        Some(InstanceId { index: payload.index, generation: payload.generation })
    }
}

/// The instance a script value is, if any.
#[inline]
pub fn instance_id(value: &LuaValue) -> Option<InstanceId> {
    match value {
        LuaValue::UserData(ud) => instance_of_ud(ud),
        _ => None,
    }
}

/// A hole left by collection or detachment can make Luau grow a sparse table by just one
/// slot on every insert. Pre-size each page so every write stays in its array part.
///
/// Wrapper pages are made only by [`Api::create_instance_page`] (weak before the first value, full size) and anchor pages only by
/// [`create_anchor_page`] (strong, cleared by [`collect`], never dropped). Never hold a borrow of `Api::instance_pages` over a Luau
/// call that can allocate: it can raise, and it can run destructors.
const SLOT_PAGE_SHIFT: u32 = 10;
const SLOT_PAGE_SIZE: c_int = 1 << SLOT_PAGE_SHIFT;
const SLOT_PAGE_MASK: u32 = (SLOT_PAGE_SIZE as u32) - 1;

#[inline]
fn slot_page_and_offset(index: u32) -> (usize, c_int) {
    ((index >> SLOT_PAGE_SHIFT) as usize, (index & SLOT_PAGE_MASK) as c_int + 1)
}

/// Per-engine state of the raw Instance API (one per Lua state; payloads point at it).
pub struct Api {
    #[doc(hidden)]
    pub engine: *const Engine,
    #[doc(hidden)]
    pub lua: mlua::WeakLua,
    /// The VM's main thread, for [`Api`]'s drop (used only while `lua` upgrades)
    #[doc(hidden)]
    pub main: *mut ffi::lua_State,
    /// Whether `useratom` maps strings to this reflection's NameIds
    #[doc(hidden)]
    pub atoms: bool,
    #[doc(hidden)]
    pub refs: Refs,
    /// The registry slot of the metatable of an Object that is no Instance ([`set_object_metatable`]; 0 until it is set)
    #[doc(hidden)]
    pub object_metatable: Cell<c_int>,
    /// Weak-valued instance userdata pages (`0..`): direct registry ref (`0` if sparse/absent) and lazily cached `LuaTable`.
    #[doc(hidden)]
    pub instance_pages: RefCell<Vec<(c_int, Option<LuaTable>)>>,
    #[doc(hidden)]
    pub anchors: LuaTable,
    #[doc(hidden)]
    pub values_table: LuaTable,
    #[doc(hidden)]
    pub enums: LuaTable,
    #[doc(hidden)]
    pub enum_ids: LuaTable,
    #[doc(hidden)]
    pub signals: LuaTable,
    #[doc(hidden)]
    pub functions: LuaTable,
    /// Shared registry-rooted bridge table (slot 1) owned alongside `globals::ReuseBridge`
    #[doc(hidden)]
    pub bridge: Rc<BridgeSlot>,
    #[doc(hidden)]
    pub create: RefCell<Option<LuaFunction>>,
    /// Direct-mapped inline cache in front of `members` (avoids RefCell borrow + hash lookup on hits).
    #[doc(hidden)]
    pub member_ic: Box<[Cell<(u64, Member)>]>,
    #[doc(hidden)]
    pub members: RefCell<FxHashMap<(ClassId, NameId), Member>>,
    #[doc(hidden)]
    pub values: RefCell<ValueCache>,
    #[doc(hidden)]
    pub next_function: Cell<c_int>,
    #[doc(hidden)]
    pub gc: RefCell<Gc>,
    #[doc(hidden)]
    pub moved: Rc<RefCell<Vec<Moved>>>,
    /// The scheduler's work clock charges (Scheduler.work)
    #[doc(hidden)]
    pub work: Rc<Cell<f64>>,
    /// While above 0 the engine's own Luau prices itself and the charges are dropped (Scheduler.muted)
    #[doc(hidden)]
    pub muted: Rc<Cell<u32>>,
    #[doc(hidden)]
    pub touched: Rc<RefCell<crate::cost::Touched>>,
    /// The methods Context.Replace replaced, by instance and method: the slot of each one's entry in `replacements`
    #[doc(hidden)]
    pub replaced: RefCell<FxHashMap<(InstanceId, NameId), c_int>>,
    /// Whether any method is replaced: the one check a member read or call makes before it looks in `replaced`
    #[doc(hidden)]
    pub replacing: Cell<bool>,
    /// The replaced methods' entries ([`ENTRY_HANDLER`], [`ENTRY_CALLS`], [`ENTRY_VALUE`])
    #[doc(hidden)]
    pub replacements: LuaTable,
    #[doc(hidden)]
    pub _keys: Vec<LuaRegistryKey>,
    #[doc(hidden)]
    pub _object_metatable: RefCell<Option<LuaRegistryKey>>,
}

/// Every Instance userdata reaches its Api through a raw pointer ([`Payload`]`::api`), and the VM runs [`instance_dtor`] on each
/// one it frees, so the destructor goes with the Api. An Emulator closes its VM before the engine's teardown drops the Api, but
/// a VM that outlives it (lua/bindable.rs's tests drop `raw` with their VM open) would otherwise free its Instances into the
/// freed Api: each wrote a borrow flag and a count there, over memory the heap had since handed to another thread (a test
/// binary's heap corruption and access violations, 2026-12-03). The destructor is the VM's, so a VM has one Api ([`install`]
/// runs once per VM). An Api dropped while its VM closes cannot tell (the VM no longer upgrades); none is, because the VM's app
/// data holds its engine until after `lua_close`.
impl Drop for Api {
    fn drop(&mut self) {
        if self.lua.try_upgrade().is_some() {
            // SAFETY: the VM upgrades, so it has not begun to close and `main` is its main thread. A tag's destructor is a field
            // of the VM's global state, and `lua_unref` only updates the registry freelist without touching the stack, allocating,
            // or locking mlua (safe even if `Api` drops inside a collection step).
            unsafe {
                ffi::lua_setuserdatadtor(self.main, INSTANCE_TAG, None);
                for (page_ref, _) in self.instance_pages.get_mut() {
                    if *page_ref > 0 {
                        ffi::lua_unref(self.main, *page_ref);
                    }
                }
            }
        }
    }
}

impl Api {
    #[inline]
    #[doc(hidden)]
    pub fn engine(&self) -> &Engine {
        unsafe { &*self.engine }
    }

    #[inline]
    #[doc(hidden)]
    pub fn engine_ref(&self) -> &Engine {
        self.engine()
    }

    #[inline]
    fn instance_page_ref(&self, page_idx: usize) -> c_int {
        self.instance_pages.borrow().get(page_idx).map_or(0, |page| page.0)
    }

    /// Pushes instance userdata page `page_idx` onto `state`, creating and pinning it in the registry if absent (+1).
    #[inline]
    unsafe fn push_instance_page(&self, state: *mut ffi::lua_State, page_idx: usize) {
        let page_ref = self.instance_page_ref(page_idx);
        if page_ref > 0 {
            unsafe { ffi::lua_rawgeti_(state, REGISTRY, page_ref); }
        } else {
            unsafe { self.create_instance_page(state, page_idx); }
        }
    }

    #[cold]
    #[inline(never)]
    unsafe fn create_instance_page(&self, state: *mut ffi::lua_State, page_idx: usize) {
        unsafe {
            ffi::lua_rawcheckstack(state, 2);
            // (page allocation and registry growth are the engine's bookkeeping, not the script's: profiler::memory ENGINE_CACHE)
            let page_ref = crate::profiler::memory::bookkeeping(|| {
                ffi::lua_createtable(state, SLOT_PAGE_SIZE, 0);
                ffi::lua_rawgeti_(state, REGISTRY, self.refs.weak_values);
                ffi::lua_setmetatable(state, -2);
                ffi::lua_ref(state, -1)
            });
            let mut pages = self.instance_pages.borrow_mut();
            if pages.len() <= page_idx {
                pages.resize(page_idx + 1, (0, None));
            }
            debug_assert_eq!(pages[page_idx].0, 0, "instance page {page_idx} registry ref overwritten");
            pages[page_idx].0 = page_ref;
        }
    }

    fn lookup_instance(&self, lua: &Lua, page_idx: usize, slot: c_int, id: InstanceId) -> LuaResult<Option<LuaAnyUserData>> {
        let read_slot = |table: &LuaTable| -> LuaResult<Option<LuaAnyUserData>> {
            match table.raw_get::<LuaValue>(slot)? {
                LuaValue::UserData(ud) if instance_of_ud(&ud) == Some(id) => Ok(Some(ud)),
                _ => Ok(None),
            }
        };
        let page_ref = {
            let pages = self.instance_pages.borrow();
            match pages.get(page_idx) {
                Some((_, Some(table))) => return read_slot(table),
                Some((page_ref, None)) if *page_ref > 0 => *page_ref,
                _ => return Ok(None),
            }
        };
        // The first lookup from Rust must not charge the script a C call for fetching a page.
        // SAFETY: the registry reference and bridge belong to this VM. Reserve space for
        // the page and the bridge, and restore the stack even if the bridge fails.
        let table = unsafe {
            let state = lua.state();
            if ffi::lua_checkstack(state, 2) == 0 {
                return Err(LuaError::StackError);
            }
            let top = ffi::lua_gettop(state);
            ffi::lua_rawgeti_(state, REGISTRY, page_ref);
            let value = self.bridge.pop(state);
            ffi::lua_settop(state, top);
            let LuaValue::Table(page) = value? else {
                return Err(LuaError::runtime("instance cache page is not a table"));
            };
            page
        };
        let hit = read_slot(&table)?;
        self.instance_pages.borrow_mut()[page_idx].1 = Some(table);
        Ok(hit)
    }

    /// Pushes an mlua value onto `state` through the bridge table (zero Luau heap allocations, zero pcall).
    ///
    /// # Safety
    /// `state` must be a live thread of this API's VM. Stack capacity for 3 slots is checked in-code.
    #[must_use]
    #[doc(hidden)]
    pub unsafe fn push_bridged<V: mlua::IntoLua>(&self, state: *mut ffi::lua_State, value: V) -> bool {
        // SAFETY: caller guarantees `state` belongs to this API's VM; `self.bridge` owns its registry key.
        unsafe { self.bridge.push(state, value) }
    }

    /// Pops the top value from `state` as an mlua value through the bridge table (zero pcall).
    ///
    /// # Safety
    /// `state` must be a live thread of this API's VM with at least 1 value on the stack. Stack capacity
    /// for 1 free slot is checked in-code.
    pub(crate) unsafe fn pop_bridged(&self, state: *mut ffi::lua_State) -> LuaResult<LuaValue> {
        // SAFETY: caller guarantees `state` belongs to this API's VM and has at least 1 value on the stack.
        unsafe { self.bridge.pop(state) }
    }

    /// Charges script work to the work clock (crate::cost).
    #[inline]
    #[doc(hidden)]
    pub fn charge(&self, seconds: f64) {
        if self.muted.get() == 0 {
            crate::cost::tally_charge(seconds);
            crate::boundary::charged(seconds);
            self.work.set(self.work.get() + seconds);
        }
    }

    /// A crossing for the boundary profiler (src/boundary.rs): nothing unless profiling, and nothing inside the engine's own
    /// Luau pricing a whole call (muted); `name` None, or `child`, is a child looked up by name.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    #[doc(hidden)]
    pub fn cross(&self, kind: crate::boundary::Kind, class: ClassId, name: Option<NameId>, child: bool, id: InstanceId, cost: f64, changed: bool) {
        if crate::boundary::active() && self.muted.get() == 0 {
            let engine = self.engine();
            let reflection = &engine.reflection;
            // (a read's stamp: its instance's version, which a change of its own properties by a script or the engine bumps, so the next
            // read is a new value; Parent's value is the parent, which a reparent (Destroy's too) changes without touching the
            // instance's own properties; a child looked up by name reads the child list, whose own version a child added or removed
            // bumps, and the children's names, which any rename changes)
            let version = (kind == crate::boundary::Kind::Get)
                .then(|| {
                    engine.state.try_borrow().ok().and_then(|state| {
                        state.dom.get(id).map(|instance| match name {
                            Some(member) if !child && member == K::Parent as NameId => instance.version ^ instance.parent.map_or(u32::MAX, |parent| parent.index).rotate_left(16),
                            Some(_) if !child => instance.version,
                            _ => instance.child_version ^ state.dom.name_version.rotate_left(16),
                        })
                    })
                })
                .flatten();
            crate::boundary::record(kind, class, name.unwrap_or(crate::boundary::NO_MEMBER), id.index, version, cost, changed, || {
                let owner = name.map_or(class, |name| reflection.declaring_class(class, name));
                (reflection.class(owner).name.to_string(), name.map_or_else(|| "[child]".to_string(), |name| reflection.name(name).to_string()))
            });
        }
    }

    #[doc(hidden)]
    pub fn set_member(&self, class: ClassId, name: NameId, member: Member) {
        self.members.borrow_mut().insert((class, name), member);
        self.member_ic[member_ic_slot(class, name)].set((member_ic_key(class, name), member));
    }

    #[inline]
    #[doc(hidden)]
    pub fn replacement(&self, id: InstanceId, class: ClassId, name: NameId) -> Option<c_int> {
        if !self.replacing.get() {
            return None;
        }
        self.replaced.borrow().get(&(id, replaced_name(self.engine(), class, name))).copied()
    }

    #[doc(hidden)]
    pub fn next_function_slot(&self) -> c_int {
        let slot = self.next_function.get() + 1;
        self.next_function.set(slot);
        slot
    }

    fn note_created(&self, index: u32) {
        let mut gc = self.gc.borrow_mut();
        let index = index as usize;
        if gc.live.len() <= index {
            gc.live.resize(index + 1, 0);
        }
        gc.live[index] += 1;
    }

    #[doc(hidden)]
    pub fn value_slot(&self, key: (InstanceId, NameId), version: u32) -> c_int {
        self.values.borrow_mut().slot(key, version)
    }

    pub fn clear_members(&self) {
        let mut members = self.members.borrow_mut();
        crate::profiler::caches::evicted(crate::profiler::caches::Cache::Members, members.len() as u64);
        members.clear();
        for slot in &*self.member_ic {
            slot.set((0, EMPTY_MEMBER));
        }
    }
}

/// The name id of an atom-carrying string.
#[inline]
#[doc(hidden)]
pub unsafe fn name_of(api: &Api, s: *const c_char, atom: c_int) -> Option<NameId> {
    if api.atoms && atom >= 0 {
        crate::profiler::caches::hit(crate::profiler::caches::Cache::Atoms);
        return Some(atom as NameId);
    }
    if api.atoms && atom == -1 {
        crate::profiler::caches::hit(crate::profiler::caches::Cache::Atoms);
        return None;
    }
    crate::profiler::caches::miss(crate::profiler::caches::Cache::Atoms);
    let bytes = unsafe { std::ffi::CStr::from_ptr(s) }.to_bytes();
    api.engine().reflection.name_id_bytes(bytes)
}

/// The engine's raw API.
#[inline]
pub fn api(engine: &Engine) -> Option<Rc<Api>> {
    engine.lua.borrow().raw.clone()
}

/// Pushes an mlua value onto `state` through the engine's raw bridge table (zero pcall).
///
/// # Safety
/// `state` must be a live thread of `engine`'s VM. Stack capacity for 3 slots is checked in-code.
#[must_use]
#[doc(hidden)]
pub unsafe fn push_bridged<V: mlua::IntoLua>(state: *mut ffi::lua_State, engine: &Engine, value: V) -> bool {
    let refs = engine.lua.borrow();
    let Some(api) = refs.raw.as_deref() else { return false };
    // SAFETY: caller's contract
    unsafe { api.push_bridged(state, value) }
}

/// Pops the top value from `state` as an mlua value through the engine's raw bridge table (zero pcall).
///
/// # Safety
/// `state` must be a live thread of `engine`'s VM with at least 1 value on the stack. Stack capacity
/// for 1 free slot is checked in-code.
#[doc(hidden)]
pub unsafe fn pop_bridged(state: *mut ffi::lua_State, engine: &Engine) -> Option<LuaResult<LuaValue>> {
    let refs = engine.lua.borrow();
    let api = refs.raw.as_deref()?;
    // SAFETY: caller's contract
    Some(unsafe { api.pop_bridged(state) })
}

/// Whether the instance has a live Luau userdata (and whether that userdata is anchored) (diagnostics:
/// `lua::holders`).
pub fn userdata_state(engine: &Engine, id: InstanceId) -> (bool, bool) {
    let Some(api) = api(engine) else { return (false, false) };
    let gc = api.gc.borrow();
    let index = id.index as usize;
    (gc.live.get(index).is_some_and(|&n| n > 0), gc.anchored.contains(&id))
}

/// Queues every tree outside the DataModel for the next collection and forgets the remembered holders, so each is
/// looked at again (diagnostics: `lua::holders`; a tree is otherwise looked at only when one of its userdata dies or
/// it leaves the DataModel). Returns the trees queued.
pub fn requeue_orphans(engine: &Engine) -> usize {
    let Some(api) = api(engine) else { return 0 };
    let state = engine.state.borrow();
    let mut gc = api.gc.borrow_mut();
    let game = state.collection.game;
    let mut queued = 0;
    for index in 0..state.dom.slot_count() as u32 {
        let Some(id) = state.dom.id_at_slot(index) else { continue };
        if state.dom.at(id).parent.is_none() && Some(id) != game {
            gc.orphans.push(id);
            queued += 1;
        }
    }
    gc.holders.clear();
    queued
}

/// The registry slots of the Instance API's tables, by name (diagnostics: `lua::holders`).
pub fn registry_names(engine: &Engine) -> Vec<(c_int, &'static str)> {
    let Some(api) = api(engine) else { return Vec::new() };
    let refs = &api.refs;
    let mut names = vec![
        (refs.anchors, "r-engine anchors of instances in the DataModel"),
        (refs.weak_values, "r-engine weak-value metatable"),
        (refs.values, "r-engine children list cache"),
        (refs.enums, "r-engine enums"),
        (refs.enum_ids, "r-engine enum ids"),
        (refs.signals, "r-engine signal objects"),
        (refs.functions, "r-engine member functions"),
        (refs.slow_index, "r-engine slow index"),
        (refs.slow_newindex, "r-engine slow newindex"),
        (refs.resolve_call, "r-engine resolve call"),
        (refs.bridge, "r-engine bridge"),
        (refs.replacements, "r-engine replaced methods"),
    ];
    names.extend(
        api.instance_pages.borrow().iter().filter(|page| page.0 > 0).map(|page| (page.0, "r-engine instance userdata cache")),
    );
    names
}

/// The metatable of the Objects that are no Instances (an EditableImage, an EditableMesh): the Instance one `metatable` with
/// `typeof`'s name "Object", as a client names them (Studio 0.747 and 0.751, a client and a server:
/// tools/parity/probes/argument_checks_emulated.luau). [`push_instance_miss`] gives it to each as its userdata is made.
pub fn set_object_metatable(lua: &Lua, engine: &Engine, metatable: &LuaTable) -> LuaResult<()> {
    let own = lua.create_table()?;
    metatable.for_each::<LuaValue, LuaValue>(|key, value| own.raw_set(key, value))?;
    own.raw_set("__type", "Object")?;
    let key = lua.create_registry_value(own)?;
    let api = api(engine).expect("raw Instance API not installed");
    api.object_metatable.set(key.id());
    *api._object_metatable.borrow_mut() = Some(key);
    Ok(())
}

/// `typeof`'s name for an instance id's userdata: "Instance", or "Object" for an Object that is no Instance (a freed one, or one
/// asked about while the engine writes its state, reads "Instance")
pub(super) fn object_type_name(engine: &Engine, id: InstanceId) -> &'static str {
    match engine.state.try_borrow().ok().and_then(|state| state.dom.get(id).map(|instance| instance.class)) {
        Some(class) if !engine.reflection.is_k(class, crate::reflection::KClass::Instance) => "Object",
        _ => "Instance",
    }
}

// Rust-side conversions

/// The userdata of an instance (cached; created on first use).
/// The engine's main VM, while it runs (for engine code that calls the engine's Luau from where no Lua is at hand)
#[doc(hidden)]
pub fn engine_lua(engine: &Engine) -> Option<Lua> {
    let api = engine.lua.borrow().raw.clone()?;
    api.lua.try_upgrade()
}

pub fn instance_value(lua: &Lua, engine: &Engine, id: InstanceId) -> LuaResult<LuaValue> {
    let api = api(engine).expect("raw Instance API not installed");
    let (page_idx, slot) = slot_page_and_offset(id.index);
    if let Some(ud) = api.lookup_instance(lua, page_idx, slot, id)? {
        crate::profiler::caches::hit(crate::profiler::caches::Cache::Wrappers);
        return Ok(LuaValue::UserData(ud));
    }
    crate::profiler::caches::miss(crate::profiler::caches::Cache::Wrappers);
    // (a freed instance never gets a userdata: every use of one would be an engine error)
    if engine.state.try_borrow().is_ok_and(|state| state.dom.get(id).is_none()) {
        return Err(LuaError::runtime("engine error: the instance was freed"));
    }
    crate::profiler::caches::instance_touched(id.index, id.generation);
    let create = api.create.borrow().clone().expect("instance factory");
    create.call::<LuaValue>((id.index, id.generation))
}

/// The userdata of an enum item (nil: none yet); `None` without the raw API.
pub fn enum_item_userdata(engine: &Engine, item: u32) -> LuaResult<Option<LuaValue>> {
    match api(engine) {
        Some(api) => Ok(Some(api.enums.raw_get(item as i64 + 1)?)),
        None => Ok(None),
    }
}

/// Mirrors an enum item's userdata into the tables C reads.
pub fn remember_enum_item(engine: &Engine, item: u32, value: &LuaAnyUserData) -> LuaResult<()> {
    if let Some(api) = api(engine) {
        api.enums.raw_set(item as i64 + 1, value.clone())?;
        api.enum_ids.raw_set(value.clone(), item)?;
    }
    Ok(())
}

/// The userdata of a signal (nil: none yet, or collected since no script held it); `None` without the raw API.
pub fn signal_userdata(engine: &Engine, signal: u32) -> LuaResult<Option<LuaValue>> {
    match api(engine) {
        Some(api) => Ok(Some(api.signals.raw_get(signal as i64 + 1)?)),
        None => Ok(None),
    }
}

/// Mirrors a signal's userdata into the table C reads.
pub fn remember_signal(engine: &Engine, signal: u32, value: &LuaAnyUserData) -> LuaResult<()> {
    if let Some(api) = api(engine) {
        api.signals.raw_set(signal as i64 + 1, value.clone())?;
    }
    Ok(())
}

/// Replaces the method `name` of the instance `target` (`id`) for every call of it on that instance, a `:` call ([`namecall_replaced`])
/// or its value read while replaced ([`replaced_value`]): `handler` runs, or without one `original`, the engine's own method value.
/// A method already replaced keeps its entry and value, so a value read under the earlier replacement calls this one. Returns the
/// list each call's arguments are recorded in.
pub fn replace(lua: &Lua, engine: &Engine, target: &LuaValue, id: InstanceId, name: NameId, original: LuaFunction, handler: Option<LuaFunction>) -> LuaResult<LuaTable> {
    let api = api(engine).ok_or_else(|| LuaError::runtime("raw Instance API not installed"))?;
    let slot = api.replaced.borrow().get(&(id, name)).copied();
    let entry = match slot {
        Some(slot) => api.replacements.raw_get::<LuaTable>(slot)?,
        None => {
            let entry = lua.create_table()?;
            let label = super::cfunction::interned(engine.reflection.name(name));
            // SAFETY: the three upvalues are pushed as the arguments and replaced by the closure over them
            let value: LuaFunction = unsafe {
                lua.exec_raw((target.clone(), original, entry.clone()), |state| {
                    ffi::lua_pushcclosurek(state, replaced_value, label, 3, Some(replaced_continue));
                })?
            };
            entry.raw_set(ENTRY_VALUE, value)?;
            let slot = api.next_function_slot();
            api.replacements.raw_set(slot, entry.clone())?;
            api.replaced.borrow_mut().insert((id, name), slot);
            entry
        }
    };
    let calls = lua.create_table()?;
    entry.raw_set(ENTRY_HANDLER, handler)?;
    entry.raw_set(ENTRY_CALLS, calls.clone())?;
    api.replacing.set(true);
    Ok(calls)
}

/// Puts back the engine's own method `name` of the instance `id` when `calls` (a spy's) are still its replacement's: nothing once a
/// later replacement took the method over, or when it is not replaced.
pub fn restore(engine: &Engine, id: InstanceId, name: NameId, calls: &LuaTable) -> LuaResult<()> {
    let Some(api) = api(engine) else { return Ok(()) };
    let Some(slot) = api.replaced.borrow().get(&(id, name)).copied() else { return Ok(()) };
    let entry: LuaTable = api.replacements.raw_get(slot)?;
    if entry.raw_get::<Option<LuaTable>>(ENTRY_CALLS)?.as_ref() != Some(calls) {
        return Ok(());
    }
    entry.raw_set(ENTRY_HANDLER, LuaValue::Nil)?;
    entry.raw_set(ENTRY_CALLS, LuaValue::Nil)?;
    api.replacements.raw_set(slot, LuaValue::Nil)?;
    api.replaced.borrow_mut().remove(&(id, name));
    api.replacing.set(!api.replaced.borrow().is_empty());
    Ok(())
}

/// The name a replacement of the method `name` on an instance of `class` is kept under: for a deprecated lower-case method that
/// stands for the class's own (Reflection::method_alias: `findFirstChild`, `children`) or runs its behaviour (Behaviors::twin:
/// DataModel's `service`, a BodyPosition's `lastForce`), that method's, so both names reach it.
pub fn replaced_name(engine: &Engine, class: ClassId, name: NameId) -> NameId {
    let reflection = &engine.reflection;
    reflection.method_alias(class, name).filter(|&(_, from)| from == class).map(|(twin, _)| twin).or_else(|| engine.behaviors.borrow().twin(reflection, class, name)).unwrap_or(name)
}

/// Raises a string error, charged what a client spends on it (lua/cfunction.rs charge_raised). Every Rust value of the caller
/// must be dropped already (the message is dropped here before `lua_error` unwinds).
#[doc(hidden)]
pub unsafe fn raise(state: *mut ffi::lua_State, message: String, level: u8) -> ! {
    unsafe {
        super::cfunction::charge_raised(state, level > 0);
        if level > 0 {
            ffi::luaL_where(state, 1);
        }
        ffi::lua_pushlstring_(state, message.as_ptr() as *const c_char, message.len());
        drop(message);
        if level > 0 {
            ffi::lua_concat(state, 2);
        }
        ffi::lua_error(state)
    }
}

/// Raises the message on top of the stack (with the calling line's position unless level is 0), charged what a client spends
/// on it (lua/cfunction.rs charge_raised).
#[doc(hidden)]
pub unsafe fn raise_top(state: *mut ffi::lua_State, level: c_int) -> ! {
    unsafe {
        super::cfunction::charge_raised(state, level != 0);
        if level != 0 {
            ffi::luaL_where(state, 1);
            ffi::lua_insert(state, -2);
            ffi::lua_concat(state, 2);
        }
        ffi::lua_error(state)
    }
}

#[inline]
#[doc(hidden)]
pub unsafe fn this<'a>(state: *mut ffi::lua_State) -> Option<(&'a Api, InstanceId)> {
    unsafe {
        let payload = ffi::lua_touserdatatagged(state, 1, INSTANCE_TAG) as *const Payload;
        if payload.is_null() {
            return None;
        }
        let payload = &*payload;
        Some((&*payload.api, InstanceId { index: payload.index, generation: payload.generation }))
    }
}

/// Whether the stack value at `index` is an instance of `class` or of one of its subclasses: a method's check of its self
/// (lua/cfunction.rs over_luau_method, as lua/instance.rs checks a Rust method's). An instance that is gone passes, as there.
#[doc(hidden)]
pub unsafe fn stack_instance_is_a(state: *mut ffi::lua_State, index: c_int, class: ClassId) -> bool {
    unsafe {
        let payload = ffi::lua_touserdatatagged(state, index, INSTANCE_TAG) as *const Payload;
        if payload.is_null() {
            return false;
        }
        let payload = &*payload;
        let engine = &*(*payload.api).engine;
        let id = InstanceId { index: payload.index, generation: payload.generation };
        let Ok(dom_state) = engine.state.try_borrow() else { return true };
        dom_state.dom.get(id).is_none_or(|instance| engine.reflection.class(instance.class).is_a(class))
    }
}

#[inline]
/// The instance the stack value at `index` is, if any.
#[doc(hidden)]
pub unsafe fn stack_instance(state: *mut ffi::lua_State, index: c_int) -> Option<InstanceId> {
    unsafe { arg_instance(state, index) }
}

#[doc(hidden)]
pub unsafe fn arg_instance(state: *mut ffi::lua_State, index: c_int) -> Option<InstanceId> {
    unsafe {
        let payload = ffi::lua_touserdatatagged(state, index, INSTANCE_TAG) as *const Payload;
        if payload.is_null() {
            return None;
        }
        Some(InstanceId { index: (*payload).index, generation: (*payload).generation })
    }
}

/// Whether an instance is in the DataModel (its root is the game).
#[doc(hidden)]
pub fn rooted(state: &State, id: InstanceId, game: Option<InstanceId>) -> bool {
    let Some(game) = game else { return false };
    let mut current = id;
    loop {
        match state.dom.get(current).and_then(|i| i.parent) {
            Some(parent) => current = parent,
            None => return current == game,
        }
    }
}

#[cold]
#[inline(never)]
unsafe fn create_anchor_page(state: *mut ffi::lua_State, directory: c_int, page: c_int) {
    unsafe {
        ffi::lua_rawcheckstack(state, 2);
        // (page allocation and directory growth are the engine's bookkeeping, not the script's: profiler::memory ENGINE_CACHE)
        crate::profiler::memory::bookkeeping(|| {
            ffi::lua_createtable(state, SLOT_PAGE_SIZE, 0);
            ffi::lua_pushvalue(state, -1);
            ffi::lua_rawseti_(state, directory, page);
        });
    }
}

/// Pushes the userdata of an instance (the cached one, or a new one).
#[inline]
#[doc(hidden)]
pub unsafe fn push_instance(state: *mut ffi::lua_State, api: &Api, dom_state: Option<&State>, id: InstanceId) {
    unsafe {
        let (page_idx, slot) = slot_page_and_offset(id.index);
        api.push_instance_page(state, page_idx);
        let page = ffi::lua_gettop(state);
        push_instance_in_page(state, api, dom_state, id, page, slot);
        ffi::lua_remove(state, page);
    }
}

/// Pushes the userdata of an instance using its page table already at stack index `page`.
#[inline]
unsafe fn push_instance_in_page(state: *mut ffi::lua_State, api: &Api, dom_state: Option<&State>, id: InstanceId, page: c_int, slot: c_int) {
    unsafe {
        if ffi::lua_rawgeti_(state, page, slot) == ffi::LUA_TUSERDATA {
            let payload = ffi::lua_touserdatatagged(state, -1, INSTANCE_TAG) as *const Payload;
            if !payload.is_null() && (*payload).generation == id.generation {
                crate::profiler::caches::hit(crate::profiler::caches::Cache::Wrappers);
                return;
            }
        }
        push_instance_miss(state, api, dom_state, id, page, slot);
    }
}

#[inline(never)]
unsafe fn push_instance_miss(state: *mut ffi::lua_State, api: &Api, dom_state: Option<&State>, id: InstanceId, page: c_int, slot: c_int) {
    unsafe {
        crate::profiler::caches::miss(crate::profiler::caches::Cache::Wrappers);
        crate::profiler::caches::instance_touched(id.index, id.generation);
        ffi::lua_pop(state, 1);
        let payload = ffi::lua_newuserdatataggedwithmetatable(state, PAYLOAD_SIZE, INSTANCE_TAG) as *mut Payload;
        let made = match dom_state {
            Some(dom_state) => dom_state.dom.get(id).map(|instance| (instance.serial, instance.class)),
            None => api.engine().state.try_borrow().ok().and_then(|s| s.dom.get(id).map(|instance| (instance.serial, instance.class))),
        };
        payload.write(Payload { index: id.index, generation: id.generation, serial: made.map_or(0, |(serial, _)| serial), api });
        if made.is_some_and(|(_, class)| !api.engine().reflection.is_k(class, crate::reflection::KClass::Instance)) {
            ffi::lua_rawgeti_(state, REGISTRY, api.object_metatable.get());
            ffi::lua_setmetatable(state, -2);
        }
        ffi::lua_pushvalue(state, -1);
        debug_assert!((1..=SLOT_PAGE_SIZE).contains(&slot));
        // (every page is pre-sized to SLOT_PAGE_SIZE so this writes in-bounds without rehashing or allocating)
        ffi::lua_rawseti_(state, page, slot);
        api.note_created(id.index);
    }
}

/// `create(index, generation)`: the userdata factory Rust callers use.
#[doc(hidden)]
#[inline(never)]
pub unsafe extern "C-unwind" fn create_instance(state: *mut ffi::lua_State) -> c_int {
    unsafe {
        let api = &*(ffi::lua_touserdata(state, ffi::lua_upvalueindex(1)) as *const Api);
        let index = ffi::lua_tonumberx(state, 1, std::ptr::null_mut()) as u32;
        let generation = ffi::lua_tonumberx(state, 2, std::ptr::null_mut()) as u32;
        push_instance(state, api, None, InstanceId { index, generation });
        1
    }
}

#[doc(hidden)]
pub unsafe extern "C" fn instance_dtor(_state: *mut ffi::lua_State, data: *mut c_void) {
    unsafe {
        let payload = &*(data as *const Payload);
        let api = &*payload.api;
        crate::profiler::caches::evicted(crate::profiler::caches::Cache::Wrappers, 1);
        if let Ok(mut gc) = api.gc.try_borrow_mut() {
            let index = payload.index as usize;
            if let Some(count) = gc.live.get_mut(index) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    gc.dead.push(payload.index);
                    gc.dead_pixels += gc.pixels.get(&payload.index).copied().unwrap_or(0);
                }
            }
        }
    }
}

/// What a read's value adds to its price (cost.rs `read_value`), charged and booked to the read's boundary crossing
#[doc(hidden)]
#[inline]
pub fn read_extra(api: &Api, seconds: f64) {
    if seconds > 0.0 {
        api.charge(seconds);
        crate::boundary::add_cost(seconds);
    }
}

/// What a call that walks the children of `id` pays when its touch found `id` cold and alone (cost.rs FIND_ALONE and after): `first`,
/// and `each` for a child, nothing with none. Charged and booked to the call.
#[doc(hidden)]
pub fn charge_children_alone(api: &Api, engine: &Engine, id: InstanceId, class: ClassId, first: f64, each: f64) {
    let children = engine.state.borrow().dom.at(id).children.len();
    if children > 0 {
        let seconds = api.touched.borrow_mut().alone_more(first + children as f64 * each, id.index, class);
        read_extra(api, seconds);
    }
}

#[doc(hidden)]
pub unsafe fn index_slow(state: *mut ffi::lua_State) -> c_int {
    unsafe {
        let Some((api, _)) = this(state) else { raise(state, "invalid Instance".into(), 0) };
        ffi::lua_settop(state, 2);
        ffi::lua_rawgeti_(state, REGISTRY, api.refs.slow_index);
        ffi::lua_pushvalue(state, 1);
        ffi::lua_pushvalue(state, 2);
        ffi::lua_call(state, 2, 3);
        if ffi::lua_type(state, -2) == ffi::LUA_TNIL {
            ffi::lua_pop(state, 2);
            return 1;
        }
        let level = ffi::lua_tonumberx(state, -1, std::ptr::null_mut()) as c_int;
        ffi::lua_pop(state, 1);
        raise_top(state, level)
    }
}

/// Coerce of the value at `index` (passed to Rust through the bridge table); `None` when it
/// fails (the fallback raises the error).
#[doc(hidden)]
pub unsafe fn bridged_coerce(
    state: *mut ffi::lua_State,
    api: &Api,
    engine: &Engine,
    info: &crate::reflection::PropertyInfo,
    index: c_int,
) -> Option<Value> {
    unsafe {
        if ffi::lua_checkstack(state, 2) == 0 {
            return None;
        }
        let kind = ffi::lua_rawgeti_(state, REGISTRY, api.bridge.registry_ref());
        if kind != ffi::LUA_TTABLE {
            ffi::lua_pop(state, 1);
            return None;
        }
        ffi::lua_pushvalue(state, index);
        ffi::lua_rawseti_(state, -2, 1);
        ffi::lua_pop(state, 1);
    }
    let value: Option<LuaValue> = api.bridge.table.raw_get(1).ok();
    let _ = api.bridge.table.raw_set(1, LuaValue::Nil);
    let lua = api.lua.try_upgrade()?;
    let value = value?;
    super::convert::coerce(&lua, engine, info, &value).ok()
}

#[doc(hidden)]
pub unsafe fn newindex_slow(state: *mut ffi::lua_State) {
    unsafe {
        let Some((api, _)) = this(state) else { raise(state, "invalid Instance".into(), 0) };
        ffi::lua_settop(state, 3);
        ffi::lua_rawgeti_(state, REGISTRY, api.refs.slow_newindex);
        ffi::lua_pushvalue(state, 1);
        ffi::lua_pushvalue(state, 2);
        ffi::lua_pushvalue(state, 3);
        ffi::lua_call(state, 3, 2);
        if ffi::lua_type(state, -2) == ffi::LUA_TNIL {
            ffi::lua_pop(state, 2);
            return;
        }
        let level = ffi::lua_tonumberx(state, -1, std::ptr::null_mut()) as c_int;
        ffi::lua_pop(state, 1);
        if ffi::lua_type(state, -1) == ffi::LUA_TSTRING {
            let mut length = 0usize;
            let text = ffi::lua_tolstring(state, -1, &mut length);
            let price = write_refused_price(std::slice::from_raw_parts(text.cast::<u8>(), length), level);
            super::cfunction::charge_raised_extra(state, price);
        }
        raise_top(state, level)
    }
}

#[doc(hidden)]
pub unsafe fn push_optional_instance(state: *mut ffi::lua_State, api: &Api, engine: &Engine, id: Option<InstanceId>) -> Out {
    unsafe {
        match id {
            Some(id) => {
                let dom_state = engine.state.borrow();
                push_instance(state, api, Some(&dom_state), id);
            }
            None => ffi::lua_pushnil(state),
        }
        Out::Ret(1)
    }
}

#[doc(hidden)]
pub unsafe fn push_instance_list(state: *mut ffi::lua_State, api: &Api, dom_state: &State, ids: &[InstanceId]) -> Out {
    unsafe {
        api.charge(ids.len() as f64 * crate::cost::LISTED);
        crate::boundary::add_cost(ids.len() as f64 * crate::cost::LISTED);
        ffi::lua_createtable(state, ids.len() as c_int, 0);
        let Some(&first) = ids.first() else { return Out::Ret(1) };
        ffi::lua_rawcheckstack(state, 5);
        let list = ffi::lua_gettop(state);
        let mut active_page_idx = (first.index >> SLOT_PAGE_SHIFT) as usize;
        api.push_instance_page(state, active_page_idx);
        let active_page = ffi::lua_gettop(state);
        for (index, &child) in ids.iter().enumerate() {
            let (page_idx, slot) = slot_page_and_offset(child.index);
            if page_idx != active_page_idx {
                api.push_instance_page(state, page_idx);
                ffi::lua_replace(state, active_page);
                active_page_idx = page_idx;
            }
            push_instance_in_page(state, api, Some(dom_state), child, active_page, slot);
            ffi::lua_rawseti_(state, list, index as c_int + 1);
        }
        ffi::lua_pop(state, 1);
        Out::Ret(1)
    }
}

#[doc(hidden)]
pub fn class_name_is(engine: &Engine, class: ClassId, wanted: Option<&[u8]>) -> bool {
    wanted == Some(engine.reflection.class(class).name.as_bytes())
}

#[doc(hidden)]
#[inline]
pub fn is_a_bytes(engine: &Engine, class: ClassId, wanted: Option<&[u8]>) -> bool {
    match wanted.and_then(|w| std::str::from_utf8(w).ok()) {
        Some(wanted) => engine.reflection.is_a(class, wanted),
        None => false,
    }
}

/// `typeof` (prelude.luau Typeof): a registered table / proxy type, Vector3 for native vectors,
/// else Luau's typeof (a userdata's `__type`, an Instance's too, except for newproxy proxies). Upvalue: the registry.
#[doc(hidden)]
#[inline(never)]
pub unsafe extern "C-unwind" fn typeof_c(state: *mut ffi::lua_State) -> c_int {
    unsafe {
        // `typeof()` raises "missing argument #1", as type() does, at the line that called it, none from pcall(typeof) (measured
        // in a playing client, Studio 0.744: tools/parity/probes/values.luau, and 0.747: engine_functions.luau)
        if ffi::lua_gettop(state) == 0 {
            raise(state, "missing argument #1".into(), 1);
        }
        ffi::lua_settop(state, 1);
        let kind = ffi::lua_type(state, 1);
        let instance = kind == ffi::LUA_TUSERDATA && ffi::lua_userdatatag(state, 1) == INSTANCE_TAG;
        if instance && ffi::luaL_getmetafield(state, 1, c"__type".as_ptr()) == ffi::LUA_TSTRING {
            return 1;
        }
        if kind == ffi::LUA_TUSERDATA || kind == ffi::LUA_TTABLE {
            ffi::lua_pushvalue(state, 1);
            if ffi::lua_rawget(state, ffi::lua_upvalueindex(1)) == ffi::LUA_TSTRING {
                return 1;
            }
            ffi::lua_pop(state, 1);
            if kind == ffi::LUA_TUSERDATA && ffi::lua_userdatatag(state, 1) != UTAG_PROXY {
                if ffi::luaL_getmetafield(state, 1, c"__type".as_ptr()) == ffi::LUA_TSTRING {
                    return 1;
                }
                ffi::lua_settop(state, 1);
            }
        }
        if kind == ffi::LUA_TVECTOR {
            push_bytes(state, b"Vector3");
            return 1;
        }
        ffi::lua_pushstring_(state, ffi::lua_typename(state, kind.max(ffi::LUA_TNIL)));
        1
    }
}

/// [`typeof_c`] as the `typeof` global; the VM's builtin typeof, which a script's `typeof(x)` calls directly in a safe
/// environment (a fast call, as in Roblox), is given the same names: the registry, and Vector3 for vectors (Instances and the
/// engine's other userdata carry their `__type`)
pub fn typeof_function(lua: &Lua, registry: LuaTable) -> LuaResult<LuaFunction> {
    unsafe {
        lua.exec_raw(registry, |state| {
            lua_settypeofnames(state, -1, c"Vector3".as_ptr());
            ffi::lua_pushcclosurek(state, typeof_c, c"typeof".as_ptr(), 1, None);
        })
    }
}

// __tostring

#[doc(hidden)]
#[inline(never)]
pub unsafe extern "C-unwind" fn meta_tostring(state: *mut ffi::lua_State) -> c_int {
    let out = guard(|| unsafe {
        let Some((api, id)) = this(state) else { return Out::Raise("invalid Instance".into(), 0) };
        let engine = api.engine();
        let dom_state = engine.state.borrow();
        push_bytes(state, dom_state.dom.at(id).name.as_bytes());
        Out::Ret(1)
    });
    match out {
        Out::Ret(count) => count,
        Out::Raise(message, level) => unsafe { raise(state, message, level) },
        _ => 0,
    }
}

#[doc(hidden)]
pub unsafe fn sync_if_moved(state: *mut ffi::lua_State, api: &Api) {
    if api.moved.borrow().is_empty() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| unsafe { sync(state, api) }));
}

/// Applies queued parent changes to the anchor table: userdata of instances that entered the
/// DataModel are anchored, those that left it are released (and their roots become collection
/// candidates).
unsafe fn sync(state: *mut ffi::lua_State, api: &Api) {
    unsafe {
        if api.moved.borrow().is_empty() {
            return;
        }
        let engine = api.engine();
        let Ok(dom_state) = engine.state.try_borrow() else {
            return;
        };
        let game = dom_state.collection.game;
        SYNC_MOVED.with(|moved_cell| {
            let mut moved_guard = moved_cell.try_borrow_mut();
            let mut fallback_moved = Vec::new();
            let moved: &mut Vec<Moved> = match &mut moved_guard {
                Ok(vec) => vec,
                Err(_) => &mut fallback_moved,
            };
            moved.clear();
            {
                let mut src = api.moved.borrow_mut();
                moved.extend_from_slice(&src);
                src.clear();
            }
            SYNC_WALK.with(|walk_cell| {
                let mut walk_guard = walk_cell.try_borrow_mut();
                let mut fallback_walk = Vec::new();
                let walk: &mut Vec<InstanceId> = match &mut walk_guard {
                    Ok(vec) => vec,
                    Err(_) => &mut fallback_walk,
                };
                for &entry in moved.iter() {
                    if dom_state.dom.get(entry.id).is_none() {
                        continue;
                    }
                    if entry.unparented && dom_state.dom.at(entry.id).parent.is_none() {
                        api.gc.borrow_mut().orphans.push(entry.id);
                    }
                    let in_game = rooted(&dom_state, entry.id, game);
                    let drop_children = entry.subtree && !in_game && !api.values.borrow().map.is_empty();
                    let mut freed_slots: Vec<c_int> = Vec::new();
                    walk.clear();
                    walk.push(entry.id);
                    let mut gc = Some(api.gc.borrow_mut());
                    while let Some(node) = walk.pop() {
                        if entry.subtree {
                            let children = &dom_state.dom.at(node).children;
                            if !children.is_empty() {
                                walk.extend(children.iter().rev().copied());
                            }
                        }
                        if drop_children {
                            let mut cache = api.values.borrow_mut();
                            if let Some((_, slot)) = cache.map.remove(&(node, CHILDREN_KEY)) {
                                cache.free.push(slot);
                                freed_slots.push(slot);
                            }
                        }
                        let index = node.index as usize;
                        let gc_ref = gc.get_or_insert_with(|| api.gc.borrow_mut());
                        if gc_ref.live.get(index).copied().unwrap_or(0) == 0
                            || gc_ref.anchored.contains(&node) == in_game
                        {
                            continue;
                        }
                        drop(gc.take());
                        let (page_idx, slot) = slot_page_and_offset(node.index);
                        let anchor_page = page_idx as c_int + 1;
                        ffi::lua_rawcheckstack(state, 5);
                        ffi::lua_rawgeti_(state, REGISTRY, api.refs.anchors);
                        let anchors_dir = ffi::lua_gettop(state);
                        if in_game {
                            let inst_ref = api.instance_page_ref(page_idx);
                            if inst_ref <= 0 {
                                ffi::lua_pop(state, 1);
                                continue;
                            }
                            ffi::lua_rawgeti_(state, REGISTRY, inst_ref);
                            if ffi::lua_rawgeti_(state, -1, slot) != ffi::LUA_TUSERDATA {
                                ffi::lua_pop(state, 3);
                                continue;
                            }
                            ffi::lua_remove(state, -2);
                            if ffi::lua_rawgeti_(state, anchors_dir, anchor_page) != ffi::LUA_TTABLE {
                                ffi::lua_pop(state, 1);
                                create_anchor_page(state, anchors_dir, anchor_page);
                            }
                            ffi::lua_insert(state, -2);
                            ffi::lua_rawseti_(state, -2, slot);
                            ffi::lua_pop(state, 2);
                        } else {
                            if ffi::lua_rawgeti_(state, anchors_dir, anchor_page) == ffi::LUA_TTABLE {
                                ffi::lua_pushnil(state);
                                ffi::lua_rawseti_(state, -2, slot);
                            }
                            ffi::lua_pop(state, 2);
                        }
                        if in_game {
                            api.gc.borrow_mut().anchored.insert(node);
                        } else {
                            api.gc.borrow_mut().anchored.remove(&node);
                        }
                    }
                    drop(gc);
                    if !freed_slots.is_empty() {
                        ffi::lua_rawgeti_(state, REGISTRY, api.refs.values);
                        for slot in freed_slots {
                            ffi::lua_pushnil(state);
                            ffi::lua_rawseti_(state, -2, slot);
                        }
                        ffi::lua_pop(state, 1);
                    }
                }
                walk.clear();
                if walk.capacity() > 4096 {
                    walk.shrink_to(4096);
                }
            });
            moved.clear();
            if moved.capacity() > 4096 {
                moved.shrink_to(4096);
            }
        });
    }
}

/// Bytes of pixels in EditableImages no script refers to any more at which the next frame collects: an image keeps its pixels
/// until then (services.luau ImageData), so ten new images of 512 x 512 a frame would pile up 512 MB before 512 are pending.
pub(crate) const DUE_PIXEL_BYTES: usize = 64 << 20;

/// `bytes` of pixels are kept of the EditableImage `id` from now on (stubs.rs R.PixelBytes)
pub fn set_pixel_bytes(engine: &Engine, id: InstanceId, bytes: usize) {
    if let Some(api) = api(engine) {
        api.gc.borrow_mut().pixels.insert(id.index, bytes);
    }
}

/// Collects when enough garbage candidates piled up (called once per rendered frame).
pub fn collect_if_due(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let Some(api) = api(engine) else { return Ok(()) };
    let due = {
        let mut gc = api.gc.borrow_mut();
        gc.frames += 1;
        let unpinned = engine.state.try_borrow().map_or(0, |state| state.dom.unpinned_len());
        let pending = gc.dead.len() + gc.orphans.len() + gc.anchored.len() + api.moved.borrow().len() + unpinned;
        pending >= 512 || gc.dead_pixels >= DUE_PIXEL_BYTES || (pending > 0 && gc.frames >= 30) || (!gc.kept.is_empty() && gc.frames >= KEPT_RECHECK_FRAMES)
    };
    if due {
        collect(lua, engine)?;
    }
    Ok(())
}

/// How many of the next frames [`collect_if_due`] would only count, while nothing changes (scheduler.rs skip_idle)
pub fn frames_before_collect(engine: &Engine) -> u32 {
    let Some(api) = api(engine) else { return u32::MAX };
    let gc = api.gc.borrow();
    let state = engine.state.borrow();
    let pending = gc.dead.len() + gc.orphans.len() + gc.anchored.len() + api.moved.borrow().len() + state.dom.unpinned_len();
    // (the frame that counts to a threshold collects: the ones before it only count)
    let before = |threshold: u32| threshold.saturating_sub(gc.frames + 1);
    match (pending, gc.kept.is_empty()) {
        _ if gc.dead_pixels >= DUE_PIXEL_BYTES => 0,
        (512.., _) => 0,
        (0, true) => u32::MAX,
        (0, false) => before(KEPT_RECHECK_FRAMES),
        (_, true) => before(30),
        (_, false) => before(30).min(before(KEPT_RECHECK_FRAMES)),
    }
}

/// `frames` frames skipped, each of which [`collect_if_due`] would have counted without collecting ([`frames_before_collect`])
pub fn skip_collect_frames(engine: &Engine, frames: u32) {
    if let Some(api) = api(engine) {
        api.gc.borrow_mut().frames += frames;
    }
}

/// Recycles slots for out-of-date GetChildren lists, even if Luau already collected the template.
fn prune_children_lists(api: &Api, engine: &Engine) -> LuaResult<()> {
    let stale: Vec<c_int> = {
        let state = engine.state.borrow();
        let mut cache = api.values.borrow_mut();
        let mut stale = Vec::new();
        cache.map.retain(|&(id, name), &mut (version, slot)| {
            if name != CHILDREN_KEY {
                return true;
            }
            let current = state.dom.get(id).is_some_and(|i| i.child_version == version);
            if !current {
                stale.push(slot);
            }
            current
        });
        cache.free.extend(stale.iter().copied());
        stale
    };
    for slot in stale {
        api.values_table.raw_set(slot, LuaValue::Nil)?;
    }
    Ok(())
}

/// Frees unreachable instances: parentless subtrees (not the DataModel, not pinned, not
/// Studio-only placeholders) none of whose instances has a Luau userdata or is referenced by
/// another instance's property or by queued work. Must run where no engine borrow is held.
pub fn collect(lua: &Lua, engine: &Engine) -> LuaResult<usize> {
    let Some(api) = api(engine) else { return Ok(0) };
    if !api.moved.borrow().is_empty() {
        unsafe { lua.exec_raw::<()>((), |state| sync(state, &api))? };
    }
    // The DataModel itself is a root in find_garbage. Drop the temporary strong references
    // even if nothing else died. The weak cache still returns any wrapper a script holds.
    if !api.gc.borrow().anchored.is_empty() {
        for pair in api.anchors.pairs::<LuaValue, LuaValue>() {
            if let LuaValue::Table(page) = pair?.1 {
                page.clear()?;
            }
        }
        api.gc.borrow_mut().anchored.clear();
    }
    prune_children_lists(&api, engine)?;
    super::types::apply_pending_pins(engine);
    let (dead, orphans) = {
        let mut gc = api.gc.borrow_mut();
        (gc.frames, gc.dead_pixels) = (0, 0);
        let kept = std::mem::take(&mut gc.kept);
        let mut orphans = std::mem::take(&mut gc.orphans);
        orphans.extend(kept);
        orphans.extend(engine.state.borrow_mut().dom.take_unpinned());
        (std::mem::take(&mut gc.dead), orphans)
    };
    if dead.is_empty() && orphans.is_empty() {
        return Ok(0);
    }
    let freed = {
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        let garbage = find_garbage(engine, &api, &state, &dead, &orphans);
        for &id in &garbage {
            core::disconnect_all(&mut state, id);
            for hook in &hooks.instance_freed {
                hook(&mut state, id);
            }
        }
        let mut signals = Vec::new();
        for &id in &garbage {
            if let Some(instance) = state.dom.free(id) {
                if let Some(instance_signals) = &instance.cold().signals {
                    signals.extend(instance_signals.all());
                }
            }
        }
        // (their slots are reused; a script still holding one of these signals holds a dead one)
        for &signal in &signals {
            state.signals.free(signal);
        }
        // (with the signals the hooks freed)
        (garbage, state.signals.take_freed())
    };
    let (garbage, signals) = freed;
    forget(&api, engine, &garbage, &signals)?;
    Ok(garbage.len())
}

fn find_garbage(engine: &Engine, api: &Api, state: &State, dead: &[u32], orphans: &[InstanceId]) -> Vec<InstanceId> {
    let game = state.collection.game;
    let mut starts: Vec<InstanceId> = orphans.to_vec();
    starts.extend(dead.iter().filter_map(|&index| state.dom.id_at_slot(index)));
    // Candidate roots: parentless, not the DataModel. (A walk up stops at an instance an earlier
    // walk passed: its root is already listed or skipped. Thousands of userdata die together, most
    // of them siblings.)
    let mut roots: Vec<InstanceId> = Vec::new();
    let mut seen_roots: FxHashSet<InstanceId> = FxHashSet::default();
    let mut walked: FxHashSet<u32> = FxHashSet::default();
    for start in starts {
        if state.dom.get(start).is_none() {
            continue;
        }
        let mut root = start;
        let mut known = !walked.insert(root.index);
        while !known {
            match state.dom.at(root).parent {
                Some(parent) => {
                    root = parent;
                    known = !walked.insert(root.index);
                }
                None => break,
            }
        }
        if known || Some(root) == game || !seen_roots.insert(root) {
            continue;
        }
        roots.push(root);
    }
    // Subtrees without userdata, pins or Studio-only placeholders. A subtree is looked at again
    // whenever one of its userdata dies; a tree a script keeps (a removed UI whose connections
    // still reference it) is held by the same instances every time, so the one that held it last
    // time is asked first, and a walk stops at the first holder.
    let mut candidate_root: FxHashMap<InstanceId, InstanceId> = FxHashMap::default();
    let mut subtrees: FxHashMap<InstanceId, Vec<InstanceId>> = FxHashMap::default();
    let mut holders = std::mem::take(&mut api.gc.borrow_mut().holders);
    {
        let gc = api.gc.borrow();
        let holds = |node: InstanceId| {
            gc.live.get(node.index as usize).is_some_and(|&n| n > 0)
                || state.dom.is_pinned(node)
                || state.dom.at(node).has(flags::STUDIO_ONLY)
        };
        for root in roots {
            if let Some(&holder) = holders.get(&root) {
                if state.dom.get(holder).is_some() {
                    let mut top = holder;
                    while let Some(parent) = state.dom.at(top).parent {
                        top = parent;
                    }
                    if top == root && holds(holder) {
                        continue;
                    }
                }
                holders.remove(&root);
            }
            // (the root, then its descendants depth-first: `Dom::descendants`' order)
            let mut nodes = Vec::new();
            let mut stack = vec![root];
            let mut holder = None;
            while let Some(node) = stack.pop() {
                if holds(node) {
                    holder = Some(node);
                    break;
                }
                nodes.push(node);
                stack.extend(state.dom.at(node).children.iter().rev());
            }
            if let Some(holder) = holder {
                holders.insert(root, holder);
                continue;
            }
            for &node in &nodes {
                candidate_root.insert(node, root);
            }
            subtrees.insert(root, nodes);
        }
    }
    // (holders of trees that were freed or joined another tree are dropped when their root is next
    // looked at; the map is also cut back when it outgrows the instances that could be roots)
    if holders.len() > 4096 {
        holders.retain(|root, _| state.dom.get(*root).is_some_and(|instance| instance.parent.is_none()));
    }
    api.gc.borrow_mut().holders = holders;
    if candidate_root.is_empty() {
        return Vec::new();
    }
    // References from outside keep a candidate subtree (and what it references) alive
    let mut pending: Vec<InstanceId> = Vec::new();
    let mut kept_roots: Vec<InstanceId> = Vec::new();
    let mut keep = |target: InstanceId, candidate_root: &mut FxHashMap<InstanceId, InstanceId>, pending: &mut Vec<InstanceId>| {
        if let Some(root) = candidate_root.get(&target).copied() {
            if let Some(nodes) = subtrees.remove(&root) {
                kept_roots.push(root);
                for node in &nodes {
                    candidate_root.remove(node);
                }
                pending.extend(nodes);
            }
        }
    };
    let world = engine.world();
    for id in [Some(world.game), Some(world.workspace), Some(world.camera), world.local_player, state.project.client_gui]
        .into_iter()
        .flatten()
    {
        keep(id, &mut candidate_root, &mut pending);
    }
    let mut referenced = Vec::new();
    state.sched.visit_instance_refs(&mut |id| referenced.push(id));
    crate::services::collections::visit_instance_refs(&state, &mut |id| referenced.push(id));
    for id in referenced {
        keep(id, &mut candidate_root, &mut pending);
    }
    for index in 0..state.dom.slot_count() as u32 {
        let Some(id) = state.dom.id_at_slot(index) else { continue };
        // (only instances that ever stored a reference can hold one)
        if !state.dom.at(id).has(flags::HOLDS_REFS) || candidate_root.contains_key(&id) {
            continue;
        }
        let mut targets = Vec::new();
        for (_, value) in state.dom.at(id).props().iter() {
            value.visit_instances(&mut |target| targets.push(target));
        }
        // (an attribute holding an Instance keeps it too)
        for (_, value) in state.dom.at(id).cold().attributes.iter() {
            value.visit_instances(&mut |target| targets.push(target));
        }
        for target in targets {
            keep(target, &mut candidate_root, &mut pending);
        }
    }
    while let Some(id) = pending.pop() {
        let mut targets = Vec::new();
        for (_, value) in state.dom.at(id).props().iter() {
            value.visit_instances(&mut |target| targets.push(target));
        }
        for (_, value) in state.dom.at(id).cold().attributes.iter() {
            value.visit_instances(&mut |target| targets.push(target));
        }
        for target in targets {
            keep(target, &mut candidate_root, &mut pending);
        }
    }
    // (a tree kept by a property or queued work has no userdata and no pin to signal the day that goes:
    // `collect` offers it again)
    api.gc.borrow_mut().kept = kept_roots;
    candidate_root.into_keys().collect()
}

/// Drops the Luau-side caches of freed instances (converted values, signal userdata).
fn forget(api: &Api, engine: &Engine, garbage: &[InstanceId], signals: &[u32]) -> LuaResult<()> {
    let freed: FxHashSet<InstanceId> = garbage.iter().copied().collect();
    let slots: Vec<c_int> = {
        let mut cache = api.values.borrow_mut();
        let mut slots = Vec::new();
        cache.map.retain(|(id, _), &mut (_, slot)| {
            if freed.contains(id) {
                slots.push(slot);
                false
            } else {
                true
            }
        });
        cache.free.extend(slots.iter().copied());
        slots
    };
    for slot in slots {
        api.values_table.raw_set(slot, LuaValue::Nil)?;
    }
    let mut refs = engine.lua.borrow_mut();
    for &signal in signals {
        if let Some(entry) = refs.signals.get_mut(signal as usize) {
            *entry = None;
        }
        api.signals.raw_set(signal as i64 + 1, LuaValue::Nil)?;
    }
    // (what services.luau kept of them: stubs.rs R.Kept)
    if let Some(kept) = refs.kept.clone() {
        for &id in garbage {
            refs.shows_image.remove(&id);
            if refs.keeps.remove(&id) {
                kept.raw_set(id.index as i64 + 1, LuaValue::Nil)?;
                api.gc.borrow_mut().pixels.remove(&id.index);
            }
        }
    }
    Ok(())
}

/// Entries of the converted-value cache (diagnostics and tests).
pub fn value_cache_len(engine: &Engine) -> usize {
    api(engine).map_or(0, |api| api.values.borrow().map.len())
}

/// Live userdata / anchored / pending counts (diagnostics and tests).
pub fn stats(engine: &Engine) -> (usize, usize, usize) {
    let Some(api) = api(engine) else { return (0, 0, 0) };
    let gc = api.gc.borrow();
    let live = gc.live.iter().filter(|&&n| n > 0).count();
    (live, gc.anchored.len(), gc.dead.len() + gc.orphans.len())
}
