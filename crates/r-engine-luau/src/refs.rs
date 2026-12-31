// SPDX-License-Identifier: GPL-2.0-or-later
use crate::{Error, Lua, Result, Value, bridge::*, ffi::*, vm::Inner};
use std::rc::{Rc, Weak};

/// Current roots, high-water mark and explicit quota. Copies share one slot.
#[derive(Debug, Clone, Copy)]
pub struct RefStats {
    pub live: usize,
    pub peak: usize,
    pub limit: usize,
}
/// One native slot per root. Clones reuse the same slot. A side vector
/// indexed by native ID avoids an allocation for every short-lived handle.
pub struct RegistryRef {
    owner: Weak<Inner>,
    id: i32,
}
impl Clone for RegistryRef {
    fn clone(&self) -> Self {
        if self.id > 0
            && let Some(inner) = self.owner.upgrade()
        {
            let mut counts = inner.shares.borrow_mut();
            let count = &mut counts[self.id as usize];
            *count = count.checked_add(1).expect("registry reference count overflow");
        }
        Self { owner: self.owner.clone(), id: self.id }
    }
}
impl Drop for RegistryRef {
    fn drop(&mut self) {
        if self.id > 0
            && let Some(inner) = self.owner.upgrade()
        {
            let mut counts = inner.shares.borrow_mut();
            let count = &mut counts[self.id as usize];
            *count -= 1;
            if *count != 0 {
                return;
            }
            drop(counts);
            if inner.destroying.get() {
                inner.pending.borrow_mut().push(self.id);
                inner.pending_nonempty.set(true);
            } else {
                inner.unref(self.id);
            }
        }
    }
}
impl std::fmt::Debug for RegistryRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("RegistryRef").field(&self.id).finish()
    }
}
impl RegistryRef {
    pub(crate) fn lua(&self) -> Result<Lua> {
        let lua = Lua(self.owner.upgrade().ok_or(Error::Closed)?);
        Ok(lua)
    }
    pub(crate) fn check_owner(&self, lua: &Lua) -> Result<()> {
        if self.owner.as_ptr() != Rc::as_ptr(&lua.0) {
            return Err(Error::WrongVm);
        }
        Ok(())
    }
    pub(crate) fn pointer_in(&self, lua: &Lua) -> *const std::ffi::c_void {
        debug_assert!(self.check_owner(lua).is_ok());
        if self.id == LUA_REFNIL {
            return std::ptr::null();
        }
        unsafe { rl_refpointer(lua.state(), self.id) }
    }
    pub(crate) fn push(&self, lua: &Lua, l: State) -> Result<()> {
        self.check_owner(lua)?;
        unsafe {
            if self.id == LUA_REFNIL {
                lua_pushnil(l);
            } else {
                lua_getref(l, self.id);
            }
        }
        Ok(())
    }
    pub fn get(&self) -> Result<Value> {
        let lua = self.lua()?;
        let _frame = lua.frame(1)?;
        self.push(&lua, lua.state())?;
        lua.read(lua.state(), -1)
    }
    pub fn slot(&self) -> i32 {
        self.id
    }
    pub fn pointer(&self) -> Result<*const std::ffi::c_void> {
        let lua = self.lua()?;
        lua.ready()?;
        Ok(self.pointer_in(&lua))
    }
}
impl Inner {
    pub(crate) fn unref(&self, id: i32) {
        if id > 0 {
            unsafe { lua_unref(self.main, id) };
            self.live.set(self.live.get() - 1);
        }
    }
}
impl Lua {
    #[inline]
    pub(crate) fn ready(&self) -> Result<()> {
        if self.0.destroying.get() {
            return Err(Error::InDestructor);
        }
        if self.0.pending_nonempty.get() {
            self.0.pending_nonempty.set(false);
            for id in self.0.pending.borrow_mut().drain(..) {
                self.0.unref(id);
            }
        }
        Ok(())
    }
    pub(crate) fn pin(&self, l: State, index: i32) -> Result<RegistryRef> {
        if self.0.live.get() >= self.0.limit.get() && unsafe { lua_type(l, index) } != LUA_TNIL {
            return Err(self.reference_limit_error());
        }
        let id = unsafe { rl_ref(l, index) };
        self.track_ref(id)
    }
    pub(crate) fn track_ref(&self, id: i32) -> Result<RegistryRef> {
        if id < 0 {
            return Err(Error::Allocation);
        }
        if id > 0 {
            let mut counts = self.0.shares.borrow_mut();
            let i = id as usize;
            if counts.len() <= i {
                counts.resize(i + 1, 0);
            }
            debug_assert_eq!(counts[i], 0);
            counts[i] = 1;
            self.0.live.set(self.0.live.get() + 1);
            self.0.peak.set(self.0.peak.get().max(self.0.live.get()));
        }
        Ok(RegistryRef { owner: Rc::downgrade(&self.0), id })
    }
    pub fn registry_ref(&self, value: &Value) -> Result<RegistryRef> {
        self.ready()?;
        if let Some(source) = value.root() {
            if source.owner.as_ptr() != Rc::as_ptr(&self.0) {
                return Err(Error::WrongVm);
            }
            if source.id == LUA_REFNIL {
                return Ok(source.clone());
            }
            if self.0.live.get() >= self.0.limit.get() {
                return Err(self.reference_limit_error());
            }
            let id = unsafe { rl_copyref(self.state(), source.id) };
            if id > 0 {
                return self.track_ref(id);
            }
        }
        let _frame = self.frame(1)?;
        self.push(self.state(), value)?;
        self.pin(self.state(), -1)
    }
    fn reference_limit_error(&self) -> Error {
        let message = match self.0.thread_limit_error.get() {
            Some((thread, message)) if self.state() == thread => message,
            _ => self.0.limit_error.get(),
        };
        Error::message(message)
    }

    /// Apply a host budget to both new roots and callback arguments. An
    /// embedder with a smaller existing limit keeps that stricter ceiling.
    pub fn limit_references(&self, count: usize, message: &'static str) {
        if count <= self.0.limit.get() {
            self.0.limit.set(count);
            self.0.limit_error.set(message);
        }
    }

    pub fn references(&self) -> RefStats {
        let _ = self.ready();
        RefStats { live: self.0.live.get(), peak: self.0.peak.get(), limit: self.0.limit.get() }
    }
}
