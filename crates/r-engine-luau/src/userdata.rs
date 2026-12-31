// SPDX-License-Identifier: GPL-2.0-or-later
use crate::{Error, Lua, RegistryRef, Result, Table, bridge::*, ffi::*, vm::Inner};
use std::{
    any::TypeId,
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
};

#[derive(Clone, Debug)]
pub struct UserData(pub(crate) RegistryRef);

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Tag {
    Raw,
    Typed(TypeId),
}

pub(crate) fn discard_panic(payload: Box<dyn std::any::Any + Send>) {
    if let Err(nested) = catch_unwind(AssertUnwindSafe(|| drop(payload))) {
        std::mem::forget(nested);
    }
}
// Luau promises 8-byte alignment. Reserve padding for SIMD payloads such
// as Mat4 and derive the same aligned address for read, write and destruction.
fn payload<T>(data: *mut c_void) -> *mut T {
    let extra = data.cast::<u8>().align_offset(align_of::<T>());
    data.cast::<u8>().wrapping_add(extra).cast()
}

// During GC a destructor may drop registry handles. Defer those unrefs and
// reject VM entry until the collector is done. No panic crosses the C ABI.
pub(crate) unsafe extern "C" fn destroy<T>(l: State, data: *mut c_void) {
    // The owner clears its pointer immediately before lua_close.
    let inner = unsafe { (*lua_callbacks(l)).userdata.cast::<Inner>().as_ref() };
    let old = inner.is_some_and(|inner| inner.destroying.replace(true));
    if let Err(payload) = catch_unwind(AssertUnwindSafe(|| unsafe { std::ptr::drop_in_place(payload::<T>(data)) })) {
        discard_panic(payload);
    }
    if let Some(inner) = inner {
        inner.destroying.set(old);
    }
}
impl Lua {
    /// Reserve a raw host layout for the lifetime of this VM, before installing
    /// its destructor or metatable. Typed userdata cannot use the same tag.
    pub fn reserve_raw_tag(&self, tag: u8) -> Result<()> {
        self.claim_tag(tag, Tag::Raw, None, None)
    }

    /// Tags are per VM, immutable and reserved for a single type. Zero is
    /// Luau's untyped payload (including the engine random stream).
    pub fn register_userdata<T: 'static>(&self, tag: u8, metatable: &Table) -> Result<()> {
        if size_of::<T>() > 1 << 30 {
            return Err(Error::message("invalid userdata tag, size or alignment"));
        }
        let dtor = std::mem::needs_drop::<T>().then_some(destroy::<T> as lua_Destructor);
        self.claim_tag(tag, Tag::Typed(TypeId::of::<T>()), Some(metatable), dtor)
    }
    fn claim_tag(&self, tag: u8, owner: Tag, metatable: Option<&Table>, dtor: Option<lua_Destructor>) -> Result<()> {
        if tag == 0 || i32::from(tag) >= LUA_UTAG_LIMIT {
            return Err(Error::message("invalid userdata tag, size or alignment"));
        }
        let frame = self.frame(2)?;
        let l = frame.0;
        let mut tags = self.0.tags.borrow_mut();
        let entry = &mut tags[tag as usize];
        if entry.is_some() {
            return Err(Error::message("userdata tag already registered"));
        }
        unsafe {
            lua_getuserdatametatable(l, tag.into());
            if lua_type(l, -1) != LUA_TNIL || lua_getuserdatadtor(l, tag.into()).is_some() {
                return Err(Error::message("userdata tag in use"));
            }
            if let Some(metatable) = metatable {
                metatable.0.push(self, l)?;
                lua_setuserdatametatable(l, tag.into());
            }
            if dtor.is_some() {
                lua_setuserdatadtor(l, tag.into(), dtor);
            }
        }
        *entry = Some(owner);
        Ok(())
    }
    pub fn create_userdata<T: 'static>(&self, tag: u8, value: T) -> Result<UserData> {
        let frame = self.frame(1)?;
        if self.0.tags.borrow().get(tag as usize) != Some(&Some(Tag::Typed(TypeId::of::<T>()))) {
            return Err(Error::message("unregistered userdata type"));
        }
        unsafe {
            let p = rl_userdata(frame.0, size_of::<T>().max(1) + align_of::<T>().saturating_sub(8), tag.into(), None);
            if p.is_null() {
                return Err(Error::Allocation);
            }
            payload::<T>(p).write(value);
        }
        Ok(UserData(self.pin(frame.0, -1)?))
    }
}
impl UserData {
    /// Copy an aligned payload from a live stack slot without rooting it.
    ///
    /// # Safety
    /// `l` must be a live thread, `index` a valid slot, and `tag` exclusively
    /// registered for `T` by this binding on that VM. No mutable borrow may exist.
    pub unsafe fn copy_tagged<T: Copy>(l: State, index: i32, tag: u8) -> Option<T> {
        let data = unsafe { lua_touserdatatagged(l, index, tag.into()) };
        if data.is_null() { None } else { Some(unsafe { payload::<T>(data).read() }) }
    }

    /// Copy an unpadded host payload after checking both tag and byte length.
    ///
    /// # Safety
    /// Only the owner of the raw tag may use this. Every payload of this
    /// tag must be an initialized T, with no outstanding mutable borrow.
    pub unsafe fn raw_copy<T: Copy>(&self, tag: i32) -> Result<T> {
        let lua = self.0.lua()?;
        if lua.0.tags.borrow().get(tag as usize) != Some(&Some(Tag::Raw)) {
            return Err(Error::message("unreserved raw userdata tag"));
        }
        let frame = lua.frame(1)?;
        self.0.push(&lua, frame.0)?;
        let p = unsafe { lua_touserdatatagged(frame.0, -1, tag) };
        if p.is_null() || unsafe { lua_objlen(frame.0, -1) } as usize != std::mem::size_of::<T>() {
            return Err(Error::message("unexpected userdata"));
        }
        Ok(unsafe { p.cast::<T>().read_unaligned() })
    }

    /// Read a script-visible property, including its protected __index call.
    pub fn field(&self, name: &str) -> Result<crate::Value> {
        let lua = self.0.lua()?;
        let frame = lua.frame(2)?;
        self.0.push(&lua, frame.0)?;
        lua.push_bytes(frame.0, name.as_bytes())?;
        if unsafe { rl_access(frame.0, 0, 0) } != LUA_OK {
            return Err(lua.raised(frame.0));
        }
        lua.read(frame.0, -1)
    }

    pub fn tag(&self) -> Result<i32> {
        let lua = self.0.lua()?;
        let frame = lua.frame(1)?;
        self.0.push(&lua, frame.0)?;
        Ok(unsafe { lua_userdatatag(frame.0, -1) })
    }
    /// Borrow without exposing the payload after the VM or its root goes away.
    /// Use Cell or RefCell for mutable fields that need reentrancy checks.
    pub fn with<T: 'static, R>(&self, f: impl FnOnce(&T) -> R) -> Result<R> {
        Ok(f(&*self.view::<T>()?))
    }
    pub fn type_id(&self) -> Option<TypeId> {
        let lua = self.0.lua().ok()?;
        let tag = self.tag().ok()?;
        match lua.0.tags.borrow().get(tag as usize) {
            Some(Some(Tag::Typed(id))) => Some(*id),
            _ => None,
        }
    }
    pub fn is<T: 'static>(&self) -> bool {
        self.type_id() == Some(TypeId::of::<T>())
    }
    pub fn view<T: 'static>(&self) -> Result<crate::View<'_, T>> {
        let lua = self.0.lua()?;
        let frame = lua.frame(1)?;
        let l = frame.0;
        self.0.push(&lua, l)?;
        let tag = unsafe { lua_userdatatag(l, -1) };
        if lua.0.tags.borrow().get(tag as usize) != Some(&Some(Tag::Typed(TypeId::of::<T>()))) {
            return Err(Error::message("userdata type mismatch"));
        }
        let p = unsafe { lua_touserdatatagged(l, -1, tag) };
        Ok(crate::View { _vm: lua, data: unsafe { &*payload::<T>(p) } })
    }
}
