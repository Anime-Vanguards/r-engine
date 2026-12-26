//! What the crate `luacore` has of `scripts`, which itself is in `engine`

use super::*;
use crate::reflection::ClassId;
use crate::reflection::EnumItemId;
use crate::reflection::Reflection;
use mlua::prelude::*;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::os::raw::c_int;
use std::os::raw::c_uint;
use std::os::raw::c_void;
use std::rc::Rc;

unsafe extern "C" {
    fn lua_setthreadglobals(state: *mut mlua::ffi::lua_State, thread: *mut mlua::ffi::lua_State);
    fn lua_getthreadglobals(state: *mut mlua::ffi::lua_State, thread: *mut mlua::ffi::lua_State) -> c_int;
    fn lua_threadglobalspointer(thread: *mut mlua::ffi::lua_State) -> *const c_void;
    #[doc(hidden)]
    pub fn lua_setthreadowner(thread: *mut mlua::ffi::lua_State, owner: c_uint);
    #[doc(hidden)]
    pub fn lua_getthreadowner(thread: *mut mlua::ffi::lua_State) -> c_uint;
}

/// The side whose scripts run here
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Client,
    Server,
}

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Names {
    #[doc(hidden)]
    pub script: ClassId,
    #[doc(hidden)]
    pub local_script: ClassId,
    #[doc(hidden)]
    pub player: ClassId,
    #[doc(hidden)]
    pub player_gui: ClassId,
    #[doc(hidden)]
    pub backpack: ClassId,
    #[doc(hidden)]
    pub player_scripts: ClassId,
    #[doc(hidden)]
    pub replicated_first: Option<ClassId>,
    #[doc(hidden)]
    pub server_script_service: Option<ClassId>,
    #[doc(hidden)]
    pub enabled: NameId,
    #[doc(hidden)]
    pub disabled: Option<NameId>,
    #[doc(hidden)]
    pub run_context: NameId,
    #[doc(hidden)]
    pub character: NameId,
    #[doc(hidden)]
    pub client: Option<EnumItemId>,
    #[doc(hidden)]
    pub server: Option<EnumItemId>,
    #[doc(hidden)]
    pub plugin: Option<EnumItemId>,
}

/// A script's start or run
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum Run {
    /// Its start is queued (the key of its job)
    Pending(u32),
    /// It runs: the owner tag of its threads and connections
    Running(u32),
}

#[doc(hidden)]
pub struct Pending {
    #[doc(hidden)]
    pub script: InstanceId,
    /// The Source it had at the write, when it has one in memory (a mounted file's is read at the start)
    #[doc(hidden)]
    pub source: Option<Rc<[u8]>>,
}

/// Why a run stops: an Enabled (or Disabled) write disconnects its connections at the next deferred point; the others leave
/// each to its signal's next fire
#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum Stop {
    Disabled,
    Left,
}

/// The scripts of one engine that a running game starts and stops (State::scripts)
#[derive(Default)]
pub struct Scripts {
    #[doc(hidden)]
    pub side: Option<Side>,
    #[doc(hidden)]
    pub names: Option<Names>,
    #[doc(hidden)]
    pub game: Option<InstanceId>,
    #[doc(hidden)]
    pub workspace: Option<InstanceId>,
    #[doc(hidden)]
    pub local_player: Option<InstanceId>,
    /// Starts happen from the run's start on ([`open`])
    #[doc(hidden)]
    pub open: bool,
    /// While above 0, scripts that come to run are left as the boot's ([`Quiet`])
    #[doc(hidden)]
    pub quiet: u32,
    #[doc(hidden)]
    pub runs: FxHashMap<InstanceId, Run>,
    /// The owner tags of the runs going now
    #[doc(hidden)]
    pub live: FxHashSet<u32>,
    #[doc(hidden)]
    pub pending: FxHashMap<u32, Pending>,
    /// The owner tags of runs that stopped: their threads never resume, their connections' handlers never run
    #[doc(hidden)]
    pub retired: FxHashSet<u32>,
    /// The connections each run made (a stop by Enabled false disconnects them)
    #[doc(hidden)]
    pub connections: FxHashMap<u32, Vec<ConnectionId>>,
    next: u32,
}

impl Scripts {
    #[doc(hidden)]
    pub fn tag(&mut self) -> u32 {
        // (a run's tag stays below the owner tag's context bits: lua/vms.rs CONTEXT)
        self.next = ((self.next + 1) & !crate::lua::vms::CONTEXT).max(1);
        self.next
    }

    /// Whether a thread of `owner` is one of a stopped run's
    #[inline]
    pub fn retired(&self, owner: u32) -> bool {
        owner != 0 && !self.retired.is_empty() && self.retired.contains(&owner)
    }

    /// Whether any script has started here (a connection then keeps its maker's owner tag)
    #[inline]
    pub fn any_run(&self) -> bool {
        self.next > 0
    }

    /// Whether a change of the tree or of a script's Enabled can start or stop one now
    #[inline]
    #[doc(hidden)]
    pub fn watching(&self) -> bool {
        self.open && self.side.is_some() && self.names.is_some()
    }

    /// The owner tag of `script`'s run, if it runs
    pub fn owner_of(&self, script: InstanceId) -> Option<u32> {
        match self.runs.get(&script) {
            Some(Run::Running(owner)) => Some(*owner),
            _ => None,
        }
    }
}

#[doc(hidden)]
pub fn names(reflection: &Reflection) -> Option<Names> {
    Some(Names {
        script: reflection.class_id("Script")?,
        local_script: reflection.class_id("LocalScript")?,
        player: reflection.class_id("Player")?,
        player_gui: reflection.class_id("PlayerGui")?,
        backpack: reflection.class_id("Backpack")?,
        player_scripts: reflection.class_id("PlayerScripts")?,
        replicated_first: reflection.class_id("ReplicatedFirst"),
        server_script_service: reflection.class_id("ServerScriptService"),
        enabled: reflection.name_id("Enabled")?,
        disabled: reflection.name_id("Disabled"),
        run_context: reflection.name_id("RunContext")?,
        character: reflection.name_id("Character")?,
        client: reflection.enum_item("RunContext", "Client"),
        server: reflection.enum_item("RunContext", "Server"),
        plugin: reflection.enum_item("RunContext", "Plugin"),
    })
}

/// What a script needs above it to run on this side
#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum Need {
    /// A LocalScript: ReplicatedFirst, the local player's containers or character
    Local,
    /// A Legacy Script on a server: the Workspace, ServerScriptService, a player's PlayerGui or Backpack
    Legacy,
    /// A Client Script on a client, a Server Script on a server: the DataModel
    Anywhere,
}

/// Precomputed per-move ancestry facts for `root` (instance.rs `fire_ancestry_changed`), avoiding
/// repeating `old_chain`/`new_chain` container and DataModel walks for every script in `root`'s subtree.
#[doc(hidden)]
pub struct MovePlan {
    #[doc(hidden)]
    pub names: Names,
    #[doc(hidden)]
    pub side: Side,
    #[doc(hidden)]
    pub game: InstanceId,
    #[doc(hidden)]
    pub character: Option<InstanceId>,
    #[doc(hidden)]
    pub old_in_dm: bool,
    #[doc(hidden)]
    pub new_in_dm: bool,
    #[doc(hidden)]
    pub old_above: bool,
    #[doc(hidden)]
    pub new_above: bool,
    #[doc(hidden)]
    pub old_at_or_above: bool,
    #[doc(hidden)]
    pub new_at_or_above: bool,
}

/// Whether the running thread `state` is the harness's own code at the run's harness identity ([`HARNESS`])
///
/// # Safety
/// `state` must be a live thread of the running VM.
pub unsafe fn harness_identity(state: *mut mlua::ffi::lua_State) -> bool {
    // SAFETY: the caller's
    tagged() && unsafe { lua_getthreadowner(state) } & HARNESS != 0
}

/// Whether the engine gave any thread an owner tag or script globals yet (until then no thread has one to pass on)
static TAGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[doc(hidden)]
pub fn tagged() -> bool {
    TAGGED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether `thread` is a script's (an owner tag or script globals): its connections keep it as their connector
pub fn scripted(thread: &LuaThread) -> bool {
    // SAFETY: a live thread of the VM
    tagged() && unsafe { lua_getthreadowner(thread.state()) != 0 || !lua_threadglobalspointer(thread.state()).is_null() }
}

/// Whether the running thread of `lua` is a script's, without allocating an mlua thread handle.
#[inline]
#[doc(hidden)]
pub fn current_scripted(lua: &Lua) -> bool {
    // SAFETY: `lua.state()` is the running thread of the VM
    tagged() && unsafe {
        let state = lua.state();
        lua_getthreadowner(state) != 0 || !lua_threadglobalspointer(state).is_null()
    }
}

/// [`adopt`] from `from`, or, with none, takes away what `thread` inherited from the thread that happened to make it
pub fn adopt_if(lua: &Lua, thread: &LuaThread, from: Option<&LuaThread>) {
    if from.is_some() || scripted(thread) {
        adopt(lua, thread, from);
    }
}

/// A thread's owner tag (0: no script run's)
pub fn owner(thread: &LuaThread) -> u32 {
    // SAFETY: a live thread of the VM
    unsafe { lua_getthreadowner(thread.state()) }
}

/// Gives `target` the owner tag and script globals `source` has, using `state` for stack transfer when globals differ.
///
/// # Safety
/// `state`, `target`, and `source` must be live threads of the same VM.
#[inline]
#[doc(hidden)]
pub unsafe fn adopt_raw(state: *mut mlua::ffi::lua_State, target: *mut mlua::ffi::lua_State, source: *mut mlua::ffi::lua_State) {
    // SAFETY: caller's contract; `lua_getthreadglobals` / `lua_setthreadglobals` do not allocate or raise.
    unsafe {
        lua_setthreadowner(target, lua_getthreadowner(source));
        if lua_threadglobalspointer(source) != lua_threadglobalspointer(target) && mlua::ffi::lua_checkstack(state, 1) != 0 {
            lua_getthreadglobals(state, source);
            lua_setthreadglobals(state, target);
        }
    }
}

/// Gives `thread` the owner tag and script globals `from` has (a handler's thread its connecting thread's, a callback's thread
/// its setter's), or none
pub fn adopt(lua: &Lua, thread: &LuaThread, from: Option<&LuaThread>) {
    let target = thread.state();
    // SAFETY: both threads are live threads of the VM; lua_getthreadglobals / lua_setthreadglobals do not allocate or raise, so
    // direct stack ops on `lua.state()` avoid an `exec_raw` pcall frame and C closure allocation.
    unsafe {
        match from {
            Some(from) => adopt_raw(lua.state(), target, from.state()),
            None => {
                lua_setthreadowner(target, 0);
                if !lua_threadglobalspointer(target).is_null() {
                    let state = lua.state();
                    if mlua::ffi::lua_checkstack(state, 1) != 0 {
                        mlua::ffi::lua_pushnil(state);
                        lua_setthreadglobals(state, target);
                    }
                }
            }
        }
    }
}

/// Gives `thread` `globals` as its script globals (getfenv(0), loadstring's environment) and `owner` as its tag
pub fn set_thread(lua: &Lua, thread: &LuaThread, globals: Option<&LuaTable>, owner: u32) {
    if globals.is_none() && owner == 0 && !scripted(thread) {
        return;
    }
    TAGGED.store(true, std::sync::atomic::Ordering::Relaxed);
    let target = thread.state();
    // SAFETY: a live thread of the VM; the table is pushed onto the running thread and popped by the set
    unsafe {
        lua_setthreadowner(target, owner);
        match globals {
            Some(globals) => {
                if globals.to_pointer() != lua_threadglobalspointer(target) {
                    let _ = lua.exec_raw::<()>(globals, |state| lua_setthreadglobals(state, target));
                }
            }
            None => {
                if !lua_threadglobalspointer(target).is_null() {
                    let state = lua.state();
                    if mlua::ffi::lua_checkstack(state, 1) != 0 {
                        mlua::ffi::lua_pushnil(state);
                        lua_setthreadglobals(state, target);
                    }
                }
            }
        }
    }
}

/// The running thread's script globals, when the engine gave it (or the thread that made it) some
pub fn thread_globals(lua: &Lua) -> Option<LuaTable> {
    let source = lua.state();
    // SAFETY: the running thread's state; a null pointer means none
    if unsafe { lua_threadglobalspointer(source) }.is_null() {
        return None;
    }
    // SAFETY: pushes the table onto the running thread, which exec_raw takes as its result
    unsafe { lua.exec_raw::<LuaValue>((), |state| {
        lua_getthreadglobals(state, source);
    }) }
    .ok()
    .and_then(|value| match value {
        LuaValue::Table(table) => Some(table),
        _ => None,
    })
}
