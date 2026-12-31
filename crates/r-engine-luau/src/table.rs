// SPDX-License-Identifier: GPL-2.0-or-later
use crate::{Error, Lua, RegistryRef, Result, Value, bridge::*, ffi::*};

#[derive(Clone, Debug)]
pub struct Table(pub(crate) RegistryRef);
impl Lua {
    pub fn sequence<T: crate::Scalar>(&self, values: impl IntoIterator<Item = T>) -> Result<Table> {
        let values = values.into_iter();
        let table = self.create_table_with_capacity(values.size_hint().0, 0)?;
        for (index, v) in values.enumerate() {
            table.raw_set(&Value::Number((index + 1) as f64), &v.value(self)?)?;
        }
        Ok(table)
    }
    pub fn create_table(&self) -> Result<Table> {
        self.create_table_with_capacity(0, 0)
    }
    pub fn create_table_with_capacity(&self, array: usize, hash: usize) -> Result<Table> {
        if array > 1 << 25 || hash > 1 << 25 {
            return Err(Error::message("table overflow"));
        }
        let frame = self.frame(1)?;
        Error::check(unsafe { rl_table(frame.0, array as i32, hash as i32) })?;
        Ok(Table(self.pin(frame.0, -1)?))
    }
}
impl Table {
    pub fn read<T: crate::ReadValue>(&self, key: impl crate::Scalar) -> Result<T> {
        self.lookup(key)?.read()
    }
    pub fn raw_read<T: crate::ReadValue>(&self, key: impl crate::Scalar) -> Result<T> {
        self.raw_lookup(key)?.read()
    }
    pub fn lookup(&self, key: impl crate::Scalar) -> Result<Value> {
        self.get(&key.value(&self.0.lua()?)?)
    }
    pub fn raw_lookup(&self, key: impl crate::Scalar) -> Result<Value> {
        self.raw_get(&key.value(&self.0.lua()?)?)
    }
    pub fn put(&self, key: impl crate::Scalar, value: impl crate::Scalar) -> Result<()> {
        let lua = self.0.lua()?;
        self.set(&key.value(&lua)?, &value.value(&lua)?)
    }
    pub fn raw_put(&self, key: impl crate::Scalar, value: impl crate::Scalar) -> Result<()> {
        let lua = self.0.lua()?;
        self.raw_set(&key.value(&lua)?, &value.value(&lua)?)
    }
    pub fn is_empty(&self) -> Result<bool> {
        let lua = self.0.lua()?;
        let frame = lua.frame(3)?;
        self.0.push(&lua, frame.0)?;
        Ok(unsafe { lua_rawiter(frame.0, -1, 0) } < 0)
    }
    fn access(&self, key: &Value, value: Option<&Value>, raw: bool) -> Result<Value> {
        let lua = self.0.lua()?;
        let frame = lua.frame(if value.is_some() { 3 } else { 2 })?;
        let l = frame.0;
        self.0.push(&lua, l)?;
        lua.push(l, key)?;
        if let Some(v) = value {
            lua.push(l, v)?;
        }
        if unsafe { rl_access(l, value.is_some() as i32, raw as i32) } != LUA_OK {
            return Err(lua.raised(l));
        }
        if value.is_some() { Ok(Value::Nil) } else { lua.read(l, -1) }
    }
    pub fn get(&self, key: &Value) -> Result<Value> {
        self.access(key, None, false)
    }
    pub fn raw_get(&self, key: &Value) -> Result<Value> {
        if let Value::Number(k) = key {
            let lua = self.0.lua()?;
            lua.ready()?;
            let mut n = 0.;
            let mut id = 0;
            let root = if lua.0.live.get() < lua.0.limit.get() { &mut id } else { std::ptr::null_mut() };
            match unsafe { rl_readnumberkey(lua.state(), self.0.slot(), *k, &mut n, root) } {
                LUA_TNIL => return Ok(Value::Nil),
                LUA_TNUMBER => return Ok(Value::Number(n)),
                LUA_TFUNCTION => return Ok(Value::Function(crate::Function(lua.track_ref(id)?))),
                LUA_TTHREAD => return Ok(Value::Thread(crate::Thread(lua.track_ref(id)?))),
                _ => {}
            }
        }
        self.access(key, None, true)
    }
    pub fn set(&self, key: &Value, v: &Value) -> Result<()> {
        self.access(key, Some(v), false).map(drop)
    }
    pub fn raw_set(&self, key: &Value, v: &Value) -> Result<()> {
        if let Value::Number(k) = key {
            let lua = self.0.lua()?;
            lua.ready()?;
            let (source, number) = match v {
                Value::Number(n) => (LUA_NOREF, *n),
                Value::Nil => (LUA_REFNIL, 0.),
                _ => {
                    let Some(root) = v.root() else { return self.access(key, Some(v), true).map(drop) };
                    root.check_owner(&lua)?;
                    (root.slot(), 0.)
                }
            };
            if unsafe { rl_writenumberkey(lua.state(), self.0.slot(), *k, source, number) } != 0 {
                return Ok(());
            }
        }
        self.access(key, Some(v), true).map(drop)
    }
    pub fn field(&self, name: &str) -> Result<Value> {
        self.get(&Value::String(self.0.lua()?.create_string(name)?))
    }
    pub fn set_field(&self, name: &str, v: Value) -> Result<()> {
        self.set(&Value::String(self.0.lua()?.create_string(name)?), &v)
    }
    pub fn raw_push(&self, value: impl crate::Scalar) -> Result<()> {
        self.raw_put(self.raw_len()? + 1, value)
    }
    pub fn clear(&self) -> Result<()> {
        let lua = self.0.lua()?;
        let frame = lua.frame(1)?;
        self.0.push(&lua, frame.0)?;
        if unsafe { lua_getreadonly(frame.0, -1) } != 0 {
            return Err(Error::message("attempt to modify a readonly table"));
        }
        unsafe {
            lua_cleartable(frame.0, -1);
        }
        Ok(())
    }
    pub fn raw_len(&self) -> Result<usize> {
        let lua = self.0.lua()?;
        let frame = lua.frame(1)?;
        self.0.push(&lua, frame.0)?;
        Ok(unsafe { lua_objlen(frame.0, -1) } as usize)
    }
    /// Consecutive array entries, stopping at the first hole.
    pub fn sequence<T: crate::ReadValue>(&self) -> impl Iterator<Item = Result<T>> + '_ {
        let mut index = 0usize;
        std::iter::from_fn(move || {
            index += 1;
            match self.raw_get(&Value::Number(index as f64)) {
                Ok(Value::Nil) => None,
                Ok(value) => Some(value.read()),
                Err(error) => Some(Err(error)),
            }
        }).fuse()
    }
    pub fn pairs(&self) -> Result<Vec<(Value, Value)>> {
        let lua = self.0.lua()?;
        let frame = lua.frame(3)?;
        let l = frame.0;
        self.0.push(&lua, l)?;
        let mut entries = Vec::new();
        let mut i = 0;
        loop {
            i = unsafe { lua_rawiter(l, -1, i) };
            if i < 0 {
                break;
            }
            entries.push((lua.read(l, -2)?, lua.read(l, -1)?));
            unsafe { lua_pop(l, 2) }
        }
        Ok(entries)
    }
    pub fn set_readonly(&self, readonly: bool) -> Result<()> {
        let lua = self.0.lua()?;
        // Thawing a cached metatable can allocate a new array.
        unsafe {
            lua.with_protected_state(1, |l| {
                self.0.push(&lua, l)?;
                lua_setreadonly(l, -1, readonly as i32);
                Ok(())
            })?
        }
    }
    pub fn set_metatable(&self, mt: Option<&Table>) -> Result<()> {
        let lua = self.0.lua()?;
        let frame = lua.frame(2)?;
        let l = frame.0;
        self.0.push(&lua, l)?;
        if unsafe { lua_getreadonly(l, -1) } != 0 {
            return Err(Error::message("attempt to modify a readonly table"));
        }
        if let Some(mt) = mt {
            mt.0.push(&lua, l)?
        } else {
            unsafe { lua_pushnil(l) }
        }
        unsafe {
            lua_setmetatable(l, -2);
        }
        Ok(())
    }
    pub fn metatable(&self) -> Result<Option<Self>> {
        let lua = self.0.lua()?;
        let frame = lua.frame(2)?;
        self.0.push(&lua, frame.0)?;
        if unsafe { lua_getmetatable(frame.0, -1) } == 0 {
            return Ok(None);
        }
        Ok(Some(Self(lua.pin(frame.0, -1)?)))
    }
    pub fn pointer(&self) -> Result<*const std::ffi::c_void> {
        self.0.pointer()
    }
}
