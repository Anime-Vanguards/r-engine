// SPDX-License-Identifier: GPL-2.0-or-later
use crate::{Error, Function, Lua, RegistryRef, Result, Table, Thread, UserData, bridge::*, ffi::*};

const INLINE: usize = 4;
#[derive(Clone)]
enum Storage {
    One(Value),
    Inline([Value; INLINE], usize),
    Heap(Vec<Value>),
}

/// An ordered Lua argument or result list. Up to four values fit inline.
#[derive(Clone)]
pub struct MultiValue(Storage);

impl MultiValue {
    #[inline]
    pub fn new() -> Self {
        Self(Storage::Inline([const { Value::Nil }; INLINE], 0))
    }
    pub fn with_capacity(capacity: usize) -> Self {
        if capacity <= INLINE { Self::new() } else { Self(Storage::Heap(Vec::with_capacity(capacity))) }
    }
    pub fn len(&self) -> usize {
        <[Value]>::len(self)
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    // Let a callback move a lone result out without dropping three unused slots.
    #[inline]
    pub(crate) fn into_single(self) -> std::result::Result<Value, Self> {
        match self.0 {
            Storage::One(v) => Ok(v),
            _ => Err(self),
        }
    }
    pub fn prepend(&mut self, value: Value) {
        self.push(value);
        self.rotate_right(1);
    }
    pub fn pop_front(&mut self) -> Option<Value> {
        if self.is_empty() {
            return None;
        }
        match &mut self.0 {
            Storage::One(v) => {
                let v = std::mem::take(v);
                *self = Self::new();
                Some(v)
            }
            Storage::Inline(values, n) => {
                values[..*n].rotate_left(1);
                *n -= 1;
                Some(std::mem::take(&mut values[*n]))
            }
            Storage::Heap(values) => Some(values.remove(0)),
        }
    }
    pub fn first_value(&self) -> Value {
        self.first().cloned().unwrap_or_default()
    }
    pub fn push(&mut self, value: Value) {
        match &mut self.0 {
            Storage::One(first) => {
                self.0 = Storage::Inline([std::mem::take(first), value, Value::Nil, Value::Nil], 2);
            }
            Storage::Heap(values) => values.push(value),
            Storage::Inline(values, n) if *n < INLINE => {
                values[*n] = value;
                *n += 1;
            }
            Storage::Inline(values, _) => {
                let mut heap = Vec::with_capacity(INLINE * 2);
                heap.extend(std::mem::take(values));
                heap.push(value);
                self.0 = Storage::Heap(heap);
            }
        }
    }
}
impl Default for MultiValue {
    fn default() -> Self {
        Self::new()
    }
}
impl std::fmt::Debug for MultiValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self[..].fmt(f)
    }
}
impl std::ops::Deref for MultiValue {
    type Target = [Value];
    #[inline]
    fn deref(&self) -> &[Value] {
        match &self.0 {
            Storage::One(v) => std::slice::from_ref(v),
            Storage::Inline(values, n) => &values[..*n],
            Storage::Heap(values) => values,
        }
    }
}
impl std::ops::DerefMut for MultiValue {
    fn deref_mut(&mut self) -> &mut [Value] {
        match &mut self.0 {
            Storage::One(v) => std::slice::from_mut(v),
            Storage::Inline(values, n) => &mut values[..*n],
            Storage::Heap(values) => values,
        }
    }
}
impl<I: std::slice::SliceIndex<[Value]>> std::ops::IndexMut<I> for MultiValue {
    fn index_mut(&mut self, index: I) -> &mut I::Output {
        std::ops::IndexMut::index_mut(&mut **self, index)
    }
}
impl<I: std::slice::SliceIndex<[Value]>> std::ops::Index<I> for MultiValue {
    type Output = I::Output;
    fn index(&self, index: I) -> &Self::Output {
        std::ops::Index::index(&**self, index)
    }
}
impl<const N: usize> From<[Value; N]> for MultiValue {
    #[inline]
    fn from(values: [Value; N]) -> Self {
        if N == 1 {
            return Self(Storage::One(values.into_iter().next().unwrap()));
        }
        if N > INLINE {
            return Self(Storage::Heap(Vec::from(values)));
        }
        let mut items = [const { Value::Nil }; INLINE];
        for (i, v) in values.into_iter().enumerate() {
            items[i] = v;
        }
        Self(Storage::Inline(items, N))
    }
}
impl From<Vec<Value>> for MultiValue {
    #[inline]
    fn from(mut values: Vec<Value>) -> Self {
        match values.len() {
            0 => Self::new(),
            1 => Self(Storage::One(values.pop().unwrap())),
            2..=INLINE => values.into_iter().collect(),
            _ => Self(Storage::Heap(values)),
        }
    }
}
impl FromIterator<Value> for MultiValue {
    fn from_iter<I: IntoIterator<Item = Value>>(iter: I) -> Self {
        let iter = iter.into_iter();
        let mut out = Self::with_capacity(iter.size_hint().0);
        for value in iter {
            out.push(value);
        }
        out
    }
}
impl<'a> IntoIterator for &'a MultiValue {
    type Item = &'a Value;
    type IntoIter = std::slice::Iter<'a, Value>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for MultiValue {
    type Item = Value;
    type IntoIter = std::iter::Chain<std::iter::Take<std::array::IntoIter<Value, INLINE>>, std::vec::IntoIter<Value>>;
    fn into_iter(self) -> Self::IntoIter {
        let (values, n, heap) = match self.0 {
            Storage::One(v) => ([v, Value::Nil, Value::Nil, Value::Nil], 1, Vec::new()),
            Storage::Inline(values, n) => (values, n, Vec::new()),
            Storage::Heap(heap) => (Default::default(), 0, heap),
        };
        values.into_iter().take(n).chain(heap)
    }
}

#[derive(Debug, Clone)]
pub struct LuaString(pub(crate) RegistryRef);
#[derive(Debug, Clone)]
pub struct Buffer(pub(crate) RegistryRef);
#[derive(Debug, Clone, Default)]
pub enum Value {
    #[default]
    Nil,
    Boolean(bool),
    Number(f64),
    Vector([f32; 3]),
    String(LuaString),
    Table(Table),
    Function(Function),
    Thread(Thread),
    UserData(UserData),
    Buffer(Buffer),
    /// Untagged pointers used as private keys by the host.
    LightUserData(*mut std::ffi::c_void),
    /// Preserve tagged light userdata and class/object values as opaque roots.
    Opaque(RegistryRef),
}
impl Value {
    pub(crate) fn root(&self) -> Option<&RegistryRef> {
        match self {
            Self::String(LuaString(r))
            | Self::Table(Table(r))
            | Self::Function(Function(r))
            | Self::Thread(Thread(r))
            | Self::UserData(UserData(r))
            | Self::Buffer(Buffer(r))
            | Self::Opaque(r) => Some(r),
            _ => None,
        }
    }
    #[inline]
    pub fn as_number(&self) -> Result<f64> {
        match self {
            Self::Number(n) => Ok(*n),
            _ => Err(Error::message("number expected")),
        }
    }
    pub fn as_table(&self) -> Result<&Table> {
        match self {
            Self::Table(v) => Ok(v),
            _ => Err(Error::message("table expected")),
        }
    }
    pub fn as_userdata(&self) -> Result<&UserData> {
        match self {
            Self::UserData(v) => Ok(v),
            _ => Err(Error::message("userdata expected")),
        }
    }
    pub fn as_function(&self) -> Result<&Function> {
        match self {
            Self::Function(v) => Ok(v),
            _ => Err(Error::message("function expected")),
        }
    }
    pub fn to_str(&self) -> Result<String> {
        match self {
            Self::String(v) => v.to_str(),
            _ => Err(Error::message("string expected")),
        }
    }
}
/// An immutable view holds the VM open and borrows the handle rooting its data.
/// Luau does not move live strings or userdata during collection.
pub struct View<'a, T: ?Sized> {
    pub(crate) _vm: Lua,
    pub(crate) data: &'a T,
}
impl<T: ?Sized> std::ops::Deref for View<'_, T> {
    type Target = T;
    fn deref(&self) -> &T { self.data }
}
impl<T: ?Sized> AsRef<T> for View<'_, T> {
    fn as_ref(&self) -> &T { self.data }
}
impl LuaString {
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        Ok(self.bytes()?.to_vec())
    }
    pub fn bytes(&self) -> Result<View<'_, [u8]>> {
        let lua = self.0.lua()?;
        let frame = lua.frame(1)?;
        let l = frame.0;
        self.0.push(&lua, l)?;
        let mut size = 0;
        unsafe {
            let p = lua_tolstring(l, -1, &mut size);
            Ok(View { data: std::slice::from_raw_parts(p.cast(), size), _vm: lua })
        }
    }
    pub fn to_str(&self) -> Result<String> {
        String::from_utf8(self.to_bytes()?).map_err(|_| Error::message("invalid UTF-8"))
    }
}
impl Buffer {
    pub fn len(&self) -> Result<usize> {
        self.access(|data| Ok(data.len()))
    }
    pub fn is_empty(&self) -> Result<bool> {
        Ok(self.len()? == 0)
    }
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        self.access(|data| Ok(data.to_vec()))
    }
    pub fn read_bytes(&self, offset: usize, out: &mut [u8]) -> Result<()> {
        self.access(|data| {
            out.copy_from_slice(
                data.get(offset..offset.saturating_add(out.len()))
                    .ok_or_else(|| Error::message("buffer access out of bounds"))?,
            );
            Ok(())
        })
    }
    pub fn write_bytes(&self, offset: usize, bytes: &[u8]) -> Result<()> {
        self.access(|data| {
            data.get_mut(offset..offset.saturating_add(bytes.len()))
                .ok_or_else(|| Error::message("buffer access out of bounds"))?
                .copy_from_slice(bytes);
            Ok(())
        })
    }
    // Private so the exclusive slice cannot coexist with an intervening Lua call.
    fn access<R>(&self, op: impl FnOnce(&mut [u8]) -> Result<R>) -> Result<R> {
        let lua = self.0.lua()?;
        let frame = lua.frame(1)?;
        let l = frame.0;
        self.0.push(&lua, l)?;
        let mut size = 0;
        unsafe {
            let p = lua_tobuffer(l, -1, &mut size);
            op(std::slice::from_raw_parts_mut(p.cast(), size))
        }
    }
}
impl Lua {
    /// Read a regular stack slot from inside a raw call. Returned objects are rooted.
    pub fn stack_value(&self, index: i32) -> Result<Value> {
        self.ready()?;
        let n = unsafe { lua_gettop(self.state()) };
        if index == 0 || index < -n || index > n {
            return Err(Error::message("invalid stack slot"));
        }
        self.read(self.state(), index)
    }
    /// # Safety
    /// Only call inside a raw scope. The caller owns the new slot and must
    /// balance the stack or return it as a result to Luau.
    pub unsafe fn push_value(&self, value: &Value) -> Result<()> {
        let mut frame = self.frame(1)?;
        self.push(frame.0, value)?;
        frame.1 += 1;
        Ok(())
    }
    /// Push directly to a coroutine belonging to this VM.
    ///
    /// # Safety
    /// The destination must be a live thread. The caller owns the new slot.
    pub unsafe fn push_to(&self, state: State, value: &Value) -> Result<()> {
        self.ready()?;
        if unsafe { lua_mainthread(state) } != self.0.main {
            return Err(Error::WrongVm);
        }
        if unsafe { lua_checkstack(state, 1) } == 0 {
            return Err(Error::Stack);
        }
        self.push(state, value)
    }

    /// # Safety
    /// The source must be a live thread. Only ordinary stack indices are accepted.
    pub unsafe fn value_at(&self, state: State, index: i32) -> Result<Value> {
        self.ready()?;
        if unsafe { lua_mainthread(state) } != self.0.main {
            return Err(Error::WrongVm);
        }
        let n = unsafe { lua_gettop(state) };
        if index == 0 || index < -n || index > n {
            return Err(Error::message("invalid stack slot"));
        }
        self.read(state, index)
    }

    pub fn coerce_number(&self, value: &Value) -> Result<Option<f64>> {
        let frame = self.frame(1)?;
        self.push(frame.0, value)?;
        let mut valid = 0;
        let number = unsafe { lua_tonumberx(frame.0, -1, &mut valid) };
        Ok((valid != 0).then_some(number))
    }
    pub fn coerce_string(&self, value: &Value) -> Result<Option<LuaString>> {
        let frame = self.frame(1)?;
        self.push(frame.0, value)?;
        if unsafe { lua_isstring(frame.0, -1) } == 0 {
            return Ok(None);
        }
        Error::check(unsafe { rl_tostring(frame.0) })?;
        Ok(Some(LuaString(self.pin(frame.0, -1)?)))
    }
    pub(crate) fn read(&self, l: State, index: i32) -> Result<Value> {
        unsafe {
            Ok(match lua_type(l, index) {
                LUA_TNIL => Value::Nil,
                LUA_TBOOLEAN => Value::Boolean(lua_toboolean(l, index) != 0),
                LUA_TNUMBER => Value::Number(lua_tonumber(l, index)),
                LUA_TVECTOR => Value::Vector(*lua_tovector(l, index).cast::<[f32; 3]>()),
                LUA_TSTRING => Value::String(LuaString(self.pin(l, index)?)),
                LUA_TTABLE => Value::Table(Table(self.pin(l, index)?)),
                LUA_TFUNCTION => Value::Function(Function(self.pin(l, index)?)),
                LUA_TUSERDATA => Value::UserData(UserData(self.pin(l, index)?)),
                LUA_TTHREAD => Value::Thread(Thread(self.pin(l, index)?)),
                LUA_TBUFFER => Value::Buffer(Buffer(self.pin(l, index)?)),
                LUA_TLIGHTUSERDATA if lua_lightuserdatatag(l, index) == 0 => Value::LightUserData(lua_tolightuserdata(l, index)),
                LUA_TLIGHTUSERDATA | LUA_TCLASS | LUA_TOBJECT => Value::Opaque(self.pin(l, index)?),
                _ => return Err(Error::message("invalid Luau value")),
            })
        }
    }
    pub(crate) fn read_all(&self, l: State, start: i32) -> Result<MultiValue> {
        (start..=unsafe { lua_gettop(l) }).map(|i| self.read(l, i)).collect()
    }
    pub(crate) fn raised(&self, l: State) -> Error {
        match self.read(l, -1) {
            Ok(v) => Error::Raised(v),
            Err(e) => e,
        }
    }
    pub(crate) fn push(&self, l: State, v: &Value) -> Result<()> {
        unsafe {
            match v {
                Value::Nil => lua_pushnil(l),
                Value::LightUserData(p) => lua_pushlightuserdata(l, *p),
                Value::Boolean(b) => lua_pushboolean(l, *b as i32),
                Value::Number(n) => lua_pushnumber(l, *n),
                Value::Vector([x, y, z]) => lua_pushvector(l, *x, *y, *z),
                _ => v.root().expect("rooted value").push(self, l)?,
            }
        }
        Ok(())
    }
    pub(crate) fn push_bytes(&self, l: State, s: &[u8]) -> Result<()> {
        if s.len() > i32::MAX as usize {
            return Err(Error::Allocation);
        }
        Error::check(unsafe { rl_string(l, s.as_ptr().cast(), s.len()) })
    }
    pub fn create_string(&self, bytes: impl AsRef<[u8]>) -> Result<LuaString> {
        let bytes = bytes.as_ref();
        let frame = self.frame(1)?;
        self.push_bytes(frame.0, bytes)?;
        Ok(LuaString(self.pin(frame.0, -1)?))
    }
    pub fn create_buffer(&self, bytes: impl AsRef<[u8]>) -> Result<Buffer> {
        let bytes = bytes.as_ref();
        if bytes.len() > 1 << 30 {
            return Err(Error::Allocation);
        }
        let frame = self.frame(1)?;
        unsafe {
            let p = rl_buffer(frame.0, bytes.len());
            if p.is_null() {
                return Err(Error::Allocation);
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p.cast(), bytes.len());
        }
        Ok(Buffer(self.pin(frame.0, -1)?))
    }
    pub fn raw_equal(&self, a: &Value, b: &Value) -> Result<bool> {
        let frame = self.frame(2)?;
        self.push(frame.0, a)?;
        self.push(frame.0, b)?;
        Ok(unsafe { lua_rawequal(frame.0, -1, -2) != 0 })
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Nil, Self::Nil) => true,
            (Self::Boolean(a), Self::Boolean(b)) => a == b,
            (Self::Number(a), Self::Number(b)) => a == b,
            (Self::Vector(a), Self::Vector(b)) => a == b,
            (Self::LightUserData(a), Self::LightUserData(b)) => a == b,
            _ => self.root().and_then(|r| r.lua().ok()).is_some_and(|lua| lua.raw_equal(self, other).unwrap_or(false)),
        }
    }
}

impl Value {
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Nil => "nil",
            Self::Boolean(_) => "boolean",
            Self::Number(_) => "number",
            Self::Vector(_) => "vector",
            Self::String(_) => "string",
            Self::Table(_) => "table",
            Self::Function(_) => "function",
            Self::Thread(_) => "thread",
            Self::Buffer(_) => "buffer",
            Self::UserData(_) | Self::LightUserData(_) => "userdata",
            Self::Opaque(_) => "other",
        }
    }

    pub fn is_boolean(&self) -> bool { matches!(self, Self::Boolean(_)) }
    pub fn is_nil(&self) -> bool { matches!(self, Self::Nil) }
    pub fn is_table(&self) -> bool { matches!(self, Self::Table(_)) }
    pub fn is_string(&self) -> bool { matches!(self, Self::String(_)) }
    pub fn as_boolean(&self) -> Option<bool> {
        if let Self::Boolean(b) = self { Some(*b) } else { None }
    }
    pub fn as_string(&self) -> Option<&LuaString> {
        if let Self::String(s) = self { Some(s) } else { None }
    }
}

impl LuaString {
    pub fn to_string_lossy(&self) -> String {
        self.to_bytes().map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
    }
}

macro_rules! handles {
    ($($kind:ident: $ty:ty),*) => {$(
        impl PartialEq for $ty {
            fn eq(&self, other: &Self) -> bool {
                Value::$kind(self.clone()) == Value::$kind(other.clone())
            }
        }
        impl From<$ty> for Value {
            fn from(v: $ty) -> Self { Self::$kind(v) }
        }
        impl From<&$ty> for Value {
            fn from(v: &$ty) -> Self { Self::$kind(v.clone()) }
        }
        impl $ty {
            /// Stable identity while the rooted object is alive.
            pub fn identity(&self) -> *const std::ffi::c_void {
                self.0.pointer().expect("live Luau object")
            }
        }
    )*};
}
handles!(Thread: Thread, Function: Function, Buffer: Buffer, String: LuaString, Table: Table, UserData: UserData);

impl From<bool> for Value {
    fn from(v: bool) -> Self { Self::Boolean(v) }
}
impl From<[f32; 3]> for Value {
    fn from(v: [f32; 3]) -> Self { Self::Vector(v) }
}
impl From<&Value> for Value {
    fn from(v: &Value) -> Self { v.clone() }
}
macro_rules! numbers {
    ($($ty:ty),*) => {$(
        impl From<$ty> for Value {
            fn from(n: $ty) -> Self { Self::Number(n as f64) }
        }
    )*};
}
numbers!(i8, u8, i16, u16, i32, u32, i64, u64, usize, isize, f32, f64);

/// Conversion of one host scalar. Multiple arguments and return values
/// have an explicit order and arity at the call site.
pub trait Scalar {
    fn value(self, lua: &Lua) -> Result<Value>;
}
impl<T: Into<Value>> Scalar for T {
    #[inline]
    fn value(self, _: &Lua) -> Result<Value> { Ok(self.into()) }
}
impl Scalar for &str {
    fn value(self, lua: &Lua) -> Result<Value> { lua.create_string(self).map(Value::String) }
}
impl Scalar for String {
    fn value(self, lua: &Lua) -> Result<Value> { self.as_str().value(lua) }
}
impl Scalar for &String {
    fn value(self, lua: &Lua) -> Result<Value> { self.as_str().value(lua) }
}
impl<T: Scalar> Scalar for Option<T> {
    fn value(self, lua: &Lua) -> Result<Value> {
        self.map_or(Ok(Value::Nil), |v| v.value(lua))
    }
}

impl Extend<Value> for MultiValue {
    fn extend<I: IntoIterator<Item = Value>>(&mut self, values: I) {
        for value in values { self.push(value); }
    }
}

/// Read one value without invoking user code. Missing arguments read as nil.
pub trait ReadValue: Sized {
    fn read(value: &Value) -> Result<Self>;
}
impl Value {
    pub fn argument<T: ReadValue>(args: &[Self], index: usize) -> Result<T> {
        let value = args.get(index).unwrap_or(&Value::Nil);
        value.read().map_err(|error| {
            if let Error::Message(message) = &error && let Some(kind) = message.strip_suffix(" expected") {
                return Error::message(format!("bad argument #{}: error converting Lua {} to {}", index + 1, value.type_name(), kind.to_ascii_lowercase()));
            }
            error
        })
    }
    pub fn read<T: ReadValue>(&self) -> Result<T> { T::read(self) }
}
impl ReadValue for Value {
    fn read(value: &Value) -> Result<Self> { Ok(value.clone()) }
}
impl<T: ReadValue> ReadValue for Option<T> {
    fn read(value: &Value) -> Result<Self> {
        if value.is_nil() { Ok(None) } else { value.read().map(Some) }
    }
}
impl<T: ReadValue> ReadValue for Vec<T> {
    fn read(value: &Value) -> Result<Self> { value.read::<Table>()?.sequence::<T>().collect() }
}
impl ReadValue for String {
    fn read(value: &Value) -> Result<Self> { value.to_str() }
}
impl ReadValue for bool {
    fn read(value: &Value) -> Result<Self> { Ok(!matches!(value, Value::Nil | Value::Boolean(false))) }
}
macro_rules! typed {
    ($($kind:ident: $ty:ty),*) => {$(
        impl ReadValue for $ty {
            fn read(value: &Value) -> Result<Self> {
                match value {
                    Value::$kind(v) => Ok(v.clone()),
                    _ => Err(Error::message(concat!(stringify!($kind), " expected"))),
                }
            }
        }
    )*};
}
typed!(Table: Table, Function: Function, Thread: Thread, String: LuaString, UserData: UserData, Buffer: Buffer, Vector: [f32; 3]);
macro_rules! numeric {
    ($($ty:ty),*) => {$(
        impl ReadValue for $ty {
            fn read(value: &Value) -> Result<Self> {
                let n = value.as_number()?;
                if !n.is_finite() || n.trunc() < <$ty>::MIN as f64 || n.trunc() > <$ty>::MAX as f64 {
                    return Err(Error::message("integer out of range"));
                }
                Ok(n as $ty)
            }
        }
    )*};
}
numeric!(i8, u8, i16, u16, i32, u32, i64, u64, usize, isize);
impl ReadValue for f64 {
    fn read(value: &Value) -> Result<Self> { value.as_number() }
}
impl ReadValue for f32 {
    fn read(value: &Value) -> Result<Self> { Ok(value.as_number()? as f32) }
}

/// Immutable bytes whose root can outlive a temporary argument list.
pub struct StringBytes {
    _lua: Lua,
    _root: LuaString,
    data: *const u8,
    len: usize,
}
impl std::ops::Deref for StringBytes {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        // Luau strings are immutable and stationary. Both the VM and string remain rooted.
        unsafe { std::slice::from_raw_parts(self.data, self.len) }
    }
}
impl LuaString {
    pub fn rooted_bytes(&self) -> Result<StringBytes> {
        let view = self.bytes()?;
        Ok(StringBytes { _lua: view._vm, _root: self.clone(), data: view.data.as_ptr(), len: view.data.len() })
    }
}
