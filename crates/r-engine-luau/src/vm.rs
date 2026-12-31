// SPDX-License-Identifier: GPL-2.0-or-later
use crate::{
    Error, Result, Table,
    bridge::*,
    ffi::*,
    memory::{Budget, allocate},
};
use std::{
    any::{Any, TypeId},
    cell::{Cell, OnceCell, Ref, RefCell, RefMut},
    collections::HashMap,
    ffi::{c_char, c_void},
    rc::{Rc, Weak},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

type NativeInterrupt = unsafe extern "C-unwind" fn(State, i32);
type Interrupt = Box<dyn Fn() -> Option<&'static str>>;
type CallerPosition = fn(&Lua) -> Option<String>;
type Atom = fn(&[u8]) -> i16;
#[derive(Clone)]
pub struct WeakLua(Weak<Inner>);
impl PartialEq for WeakLua {
    fn eq(&self, other: &Self) -> bool { Weak::ptr_eq(&self.0, &other.0) }
}
impl WeakLua {
    pub fn try_upgrade(&self) -> Option<Lua> {
        self.0.upgrade().map(Lua)
    }
}
pub(crate) struct Inner {
    pub owner: Weak<Inner>,
    named: OnceCell<Table>,
    memory: Box<Budget>,
    app: RefCell<HashMap<TypeId, Box<dyn Any>>>,
    interrupt: RefCell<Option<Interrupt>>,
    native_interrupt: Cell<Option<NativeInterrupt>>,
    watch_poll: Cell<Option<NativeInterrupt>>,
    pub caller_position: Cell<Option<CallerPosition>>,
    pub compiler: RefCell<crate::Compiler>,
    pub main: State,
    pub current: Cell<State>,
    pub destroying: Cell<bool>,
    pub shares: RefCell<Vec<u32>>,
    pub pending_nonempty: Cell<bool>,
    pub pending: RefCell<Vec<i32>>,
    pub live: Cell<usize>,
    pub peak: Cell<usize>,
    pub limit: Cell<usize>,
    pub limit_error: Cell<&'static str>,
    pub thread_limit_error: Cell<Option<(State, &'static str)>>,
    pub tags: RefCell<[Option<crate::userdata::Tag>; LUA_UTAG_LIMIT as usize]>,
    pub array: OnceCell<Table>,
    pub atoms: Cell<Option<Atom>>,
    pub watch: RefCell<Option<(Cancel, &'static str)>>,
    #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
    pub jit: Cell<bool>,
    #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
    pub eager: Cell<bool>,
}
impl Drop for Inner {
    fn drop(&mut self) {
        unsafe {
            let cb = lua_callbacks(self.main);
            (*cb).interrupt = None;
            (*cb).useratom = None;
            (*cb).userdata = std::ptr::null_mut();
            lua_close(self.main);
        }
        debug_assert_eq!(self.memory.used.get(), 0);
    }
}
/// Owner. No implicit locks, no cross-thread VM access, no implicit keepalive in values.
pub struct Lua(pub(crate) Rc<Inner>);
pub type Vm = Lua;

pub(crate) struct Frame(pub State, pub i32);
impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
            lua_settop(self.0, self.1);
        }
    }
}

impl Lua {
    /// Choose the visible caller for positioned errors when the host supplies hidden frames.
    /// Returning None gives the plain error, as when a C function calls directly.
    pub fn set_caller_position(&self, position: CallerPosition) {
        self.0.caller_position.set(Some(position));
    }

    pub fn new() -> Result<Self> {
        Self::with_ref_limit(1 << 23)
    }
    pub fn with_ref_limit(limit: usize) -> Result<Self> {
        let memory = Box::<Budget>::default();
        let main = unsafe { lua_newstate(allocate, std::ptr::from_ref(&*memory).cast_mut().cast()) };
        if main.is_null() {
            return Err(Error::Allocation);
        }
        let lua = Self(Rc::new_cyclic(|weak| Inner {
            owner: weak.clone(),
            memory,
            app: RefCell::default(),
            interrupt: RefCell::default(),
            native_interrupt: Cell::default(),
            watch_poll: Cell::default(),
            caller_position: Cell::default(),
            compiler: RefCell::default(),
            main,
            current: Cell::new(main),
            destroying: Cell::new(false),
            pending_nonempty: Cell::new(false),
            pending: RefCell::default(),
            shares: RefCell::default(),
            live: Cell::new(0),
            peak: Cell::new(0),
            limit: Cell::new(limit.min(1 << 23)),
            limit_error: Cell::new("Luau registry reference limit"),
            thread_limit_error: Cell::new(None),
            named: OnceCell::new(),
            tags: RefCell::new([None; LUA_UTAG_LIMIT as usize]),
            array: OnceCell::new(),
            atoms: Cell::new(None),
            watch: RefCell::default(),
            #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
            jit: Cell::new(false),
            #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
            eager: Cell::new(false),
        }));
        unsafe {
            (*lua_callbacks(main)).userdata = Rc::as_ptr(&lua.0).cast_mut().cast();
            Error::check(rl_open(main))?;
        }
        Ok(lua)
    }
    #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
    pub fn set_eager_jit(&self, enabled: bool) {
        self.0.eager.set(enabled);
    }

    /// Private host keys live outside the integer registry used for roots.
    pub fn named(&self) -> Result<&Table> {
        if self.0.named.get().is_none() {
            let _ = self.0.named.set(self.create_table()?);
        }
        Ok(self.0.named.get().expect("initialized private table"))
    }
    pub fn weak(&self) -> WeakLua {
        WeakLua(Rc::downgrade(&self.0))
    }
    pub fn used_memory(&self) -> usize {
        self.0.memory.used.get()
    }
    pub fn set_memory_limit(&self, bytes: usize) -> usize {
        self.0.memory.limit.replace(bytes)
    }
    pub fn set_app_data<T: 'static>(&self, data: T) -> Result<Option<T>> {
        let old = self
            .0
            .app
            .try_borrow_mut()
            .map_err(|_| Error::message("app data borrowed"))?
            .insert(TypeId::of::<T>(), Box::new(data));
        Ok(old.and_then(|v| v.downcast().ok()).map(|b| *b))
    }
    pub fn remove_app_data<T: 'static>(&self) -> Result<Option<T>> {
        let old =
            self.0.app.try_borrow_mut().map_err(|_| Error::message("app data borrowed"))?.remove(&TypeId::of::<T>());
        Ok(old.and_then(|v| v.downcast().ok()).map(|b| *b))
    }
    pub fn app_data_ref<T: 'static>(&self) -> Option<Ref<'_, T>> {
        Ref::filter_map(self.0.app.try_borrow().ok()?, |m| m.get(&TypeId::of::<T>())?.downcast_ref()).ok()
    }
    pub fn app_data_mut<T: 'static>(&self) -> Option<RefMut<'_, T>> {
        RefMut::filter_map(self.0.app.try_borrow_mut().ok()?, |m| m.get_mut(&TypeId::of::<T>())?.downcast_mut()).ok()
    }
    /// Borrowed raw pointer. It is valid only while this Lua handle lives and
    /// the current callback, if any, remains on the stack.
    pub fn state(&self) -> State {
        self.0.current.get()
    }
    #[inline]
    pub(crate) fn frame(&self, slots: usize) -> Result<Frame> {
        self.ready()?;
        let l = self.state();
        // Reading a full C argument list may need temporary slots above it.
        // Limit the request itself, but draw scratch space from the host stack.
        if slots > LUAI_MAXCSTACK as usize || unsafe { lua_hostcheckstack(l, slots as i32) } == 0 {
            return Err(Error::Stack);
        }
        Ok(Frame(l, unsafe { lua_gettop(l) }))
    }
    pub fn stack_top(&self) -> Result<i32> {
        Ok(self.frame(0)?.1)
    }
    /// # Safety
    /// The pointer is borrowed for this invocation. Leave the existing stack
    /// prefix intact. Do not raise or yield through Rust, mutate reserved
    /// callbacks/tags, close the VM, or keep stack addresses across VM calls.
    pub unsafe fn with_state<T>(&self, slots: usize, f: impl FnOnce(State) -> T) -> Result<T> {
        let frame = self.frame(slots)?;
        Ok(f(frame.0))
    }
    /// Run fallible raw operations, restoring the call frame on a Luau error
    /// and the stack height on either outcome. No extra Luau frame is visible.
    ///
    /// # Safety
    /// As for `with_state`, except that Luau may raise on the supplied state.
    /// Use C-unwind declarations and do not catch foreign exceptions in `f`.
    pub unsafe fn with_protected_state<T>(&self, slots: usize, f: impl FnOnce(State) -> T) -> Result<T> {
        unsafe extern "C-unwind" fn run<F: FnMut(State)>(l: State, data: *mut c_void) {
            unsafe { (*data.cast::<F>())(l) };
        }
        unsafe fn invoke<F: FnMut(State)>(l: State, f: &mut F) -> i32 {
            unsafe { rl_protected(l, run::<F>, std::ptr::from_mut(f).cast()) }
        }
        let frame = self.frame(slots.max(1))?;
        let mut result = None;
        let mut f = Some(f);
        // SAFETY: the bridge calls this closure synchronously, exactly once.
        let status = unsafe { invoke(frame.0, &mut |l| result = Some(f.take().unwrap()(l))) };
        match status {
            LUA_OK => Ok(result.expect("protected invocation returned")),
            LUA_ERRMEM => Err(Error::Allocation),
            _ => Err(self.raised(frame.0)),
        }
    }
    pub fn globals(&self) -> Result<Table> {
        let _frame = self.frame(1)?;
        unsafe {
            lua_pushvalue(self.state(), LUA_GLOBALSINDEX);
        }
        Ok(Table(self.pin(self.state(), -1)?))
    }
    /// Freeze libraries and the global base. A writable sandbox proxies reads to it.
    pub fn sandbox(&self) -> Result<()> {
        let _frame = self.frame(5)?;
        unsafe {
            Error::check(rl_sandbox(self.state(), 0))?;
            Error::check(rl_sandbox(self.state(), 1))
        }
    }
    pub fn gc_collect(&self) -> Result<()> {
        let _frame = self.frame(0)?;
        Error::check(unsafe { rl_gc(self.state(), LUA_GCCOLLECT) })?;
        self.ready()
    }
    pub fn gc_running(&self, enabled: bool) -> Result<()> {
        self.ready()?;
        Error::check(unsafe { rl_gc(self.state(), if enabled { LUA_GCRESTART } else { LUA_GCSTOP }) })
    }
    pub fn work_counters(&self) -> Result<lua_WorkCounters> {
        self.ready()?;
        Ok(unsafe { *lua_workcounters(self.state()) })
    }
    pub fn work_counting(&self, on: bool) -> Result<()> {
        self.ready()?;
        unsafe { lua_setworkcounting(self.state(), on as i32) };
        Ok(())
    }
    pub fn work_native(&self, on: bool) -> Result<()> {
        self.ready()?;
        unsafe { lua_setworknative(self.state(), on as i32) };
        Ok(())
    }
    pub fn cold_tracking(&self, on: bool) -> Result<()> {
        self.ready()?;
        unsafe { lua_coldtracking(self.state(), on as i32) };
        Ok(())
    }
    pub fn cold_frame(&self) -> Result<()> {
        self.ready()?;
        unsafe { lua_coldframe(self.state()) };
        Ok(())
    }
    pub fn cold_step(&self) -> Result<()> {
        self.ready()?;
        unsafe { lua_coldstep(self.state()) };
        Ok(())
    }

    pub fn set_vector_metatable(&self, mt: &Table) -> Result<()> {
        let frame = self.frame(2)?;
        unsafe {
            lua_pushvector(frame.0, 0., 0., 0.);
        }
        mt.0.push(self, frame.0)?;
        unsafe {
            lua_setmetatable(frame.0, -2);
        }
        Ok(())
    }
    pub fn set_user_atom(&self, atom: fn(&[u8]) -> i16) -> Result<()> {
        self.ready()?;
        if self.0.atoms.get().is_some() {
            return Err(Error::message("atom mapping already installed"));
        }
        self.0.atoms.set(Some(atom));
        unsafe {
            lua_setuseratom(self.state(), Some(assign_atom));
        }
        Ok(())
    }
    pub fn namecall_atom(&self) -> Result<Option<(String, i32)>> {
        self.ready()?;
        let mut atom = -1;
        let s = unsafe { lua_namecallatom(self.state(), &mut atom) };
        if s.is_null() {
            return Ok(None);
        }
        Ok(Some((unsafe { std::ffi::CStr::from_ptr(s) }.to_string_lossy().into_owned(), atom)))
    }
    /// Poll a deadline or host stop flag. No VM calls are allowed in this hook.
    pub fn set_interrupt(&self, handler: impl Fn() -> Option<&'static str> + 'static) -> Result<()> {
        self.ready()?;
        let old = self.0.interrupt.replace(Some(Box::new(handler)));
        self.refresh_interrupt();
        drop(old);
        Ok(())
    }
    pub fn clear_interrupt(&self) -> Result<()> {
        self.ready()?;
        let old = self.0.interrupt.take();
        self.refresh_interrupt();
        drop(old);
        Ok(())
    }
    /// Install the host's permanent sampling hook. A scoped watch forwards
    /// safepoints to this hook and restores it directly on drop.
    ///
    /// # Safety
    /// The hook must obey Luau's interrupt callback contract for this VM.
    pub unsafe fn set_native_interrupt(&self, hook: NativeInterrupt) {
        self.0.native_interrupt.set(Some(hook));
        self.refresh_interrupt();
    }
    /// Poll an on-demand timeout while a watch owns the interrupt slot.
    /// A permanent sampling hook takes precedence and polls that timeout itself.
    ///
    /// # Safety
    /// The hook must obey Luau's interrupt callback contract for this VM.
    pub unsafe fn set_watch_poll(&self, hook: NativeInterrupt) {
        self.0.watch_poll.set(Some(hook));
    }
    fn refresh_interrupt(&self) {
        let enabled = self.0.watch.borrow().is_some() || self.0.interrupt.borrow().is_some();
        unsafe {
            (*lua_callbacks(self.state())).interrupt = if enabled { Some(rl_interrupt) } else { self.0.native_interrupt.get() };
        }
    }
    /// Only the cancellation flag crosses threads. Cancelling before registration
    /// or after unwatching never touches a stale VM pointer.
    pub fn watch_vm(&self, cancel: Cancel, message: &'static str) -> Result<Watch<'_>> {
        self.ready()?;
        if self.0.watch.borrow().is_some() {
            return Err(Error::message("VM already watched"));
        }
        *self.0.watch.borrow_mut() = Some((cancel, message));
        self.refresh_interrupt();
        Ok(Watch(self))
    }
}
#[derive(Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);
impl Cancel {
    pub fn fire(&self) {
        self.0.store(true, Ordering::Release)
    }
    pub fn fired(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}
#[must_use]
pub struct Watch<'a>(&'a Lua);
impl Drop for Watch<'_> {
    fn drop(&mut self) {
        self.0.0.watch.borrow_mut().take();
        self.0.refresh_interrupt();
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn r_luau_interrupted(
    p: *mut c_void,
    gc: i32,
    len: *mut usize,
    delegate: *mut Option<NativeInterrupt>,
) -> *const c_char {
    let inner = unsafe { &*p.cast::<Inner>() };
    unsafe { *delegate = inner.native_interrupt.get().or(inner.watch_poll.get()) };
    // Forward collector notifications to the same hook without polling
    // cancellation or raising from the middle of a collector step.
    if gc >= 0 {
        return std::ptr::null();
    }
    if let Some((cancel, message)) = &*inner.watch.borrow()
        && cancel.fired()
    {
        unsafe {
            *len = message.len();
        }
        return message.as_ptr().cast();
    }
    if let Some(handler) = inner.interrupt.borrow().as_ref() {
        let old = inner.destroying.replace(true);
        let message = std::panic::catch_unwind(std::panic::AssertUnwindSafe(handler))
            .unwrap_or(Some("interrupt handler panicked"));
        inner.destroying.set(old);
        if let Some(s) = message {
            unsafe {
                *len = s.len();
            }
            return s.as_ptr().cast();
        }
    }
    std::ptr::null()
}
unsafe extern "C-unwind" fn assign_atom(l: State, s: *const c_char, len: usize) -> i16 {
    let inner = unsafe { &*(*lua_callbacks(l)).userdata.cast::<Inner>() };
    let Some(f) = inner.atoms.get() else { return -1 };
    let old = inner.destroying.replace(true);
    let id = std::panic::catch_unwind(|| f(unsafe { std::slice::from_raw_parts(s.cast(), len) })).unwrap_or(-1);
    inner.destroying.set(old);
    id
}
