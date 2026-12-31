//! One concrete callback signature. Argument presence and colon syntax are explicit.
pub(crate) use crate::dispatch::*;
pub(crate) use r_engine_luau::{
    Error as LuaError, Function as LuaFunction, Lua, MultiValue, Result as LuaResult, Table as LuaTable,
    UserData as LuaAnyUserData, Value as LuaValue,
};
use std::ops::Deref;

pub type Call = fn(&Lua, Args<'_>) -> LuaResult<MultiValue>;

#[derive(Clone, Copy)]
pub struct Args<'a> {
    pub lua: &'a Lua,
    pub values: &'a [LuaValue],
    pub owner: &'static str,
    pub name: &'static str,
    pub colon: bool,
}
impl Deref for Args<'_> {
    type Target = [LuaValue];
    fn deref(&self) -> &Self::Target {
        self.values
    }
}
impl Args<'_> {
    pub fn read<T: Input>(&self, lua: &Lua, index: usize) -> LuaResult<T> {
        let result = match self.get(index - 1) {
            Some(value) => T::from_lua(value.clone(), lua),
            None => T::absent(lua),
        };
        result.map_err(|error| match error {
            LuaError::Message(reason) => self.argument_error(index, &reason),
            other => other,
        })
    }
    #[cold]
    fn argument_error(&self, index: usize, reason: &str) -> LuaError {
        let name = self.name;
        let owner = self.owner;
        if owner.is_empty() {
            return LuaError::message(format!("bad argument #{index}: {reason}"));
        }
        if index == 1 {
            return LuaError::message(format!("bad argument `self` to `{owner}.{name}`: {reason}"));
        }
        let index = if owner == "Font" { 2 } else { index };
        LuaError::message(format!("bad argument #{index} to `{owner}.{name}`: {reason}"))
    }
    pub fn receiver<T: Datatype>(&self) -> LuaResult<T> {
        let Some(value) = self.first() else {
            return Err(self.argument_error(1, "error converting Lua missing argument to userdata"));
        };
        match value {
            LuaValue::UserData(ud) => T::read(ud).map_err(|e| match e {
                LuaError::Message(_) => self.argument_error(1, "userdata is not expected type"),
                other => other,
            }),
            _ => Err(self.argument_error(1, &userdata_error::<T>(value))),
        }
    }
}

fn userdata_error<T: Datatype>(v: &LuaValue) -> String {
    format!("error converting Lua {} to userdata (expected userdata of type '{}')", v.type_name(), T::NAME)
}

pub trait Input: Sized {
    fn from_lua(value: LuaValue, lua: &Lua) -> LuaResult<Self>;
    fn absent(lua: &Lua) -> LuaResult<Self> {
        Self::from_lua(LuaValue::Nil, lua)
    }
}
impl<T: Input> Input for Option<T> {
    fn from_lua(value: LuaValue, lua: &Lua) -> LuaResult<Self> {
        if matches!(value, LuaValue::Nil) { Ok(None) } else { T::from_lua(value, lua).map(Some) }
    }
}
impl Input for LuaValue {
    fn from_lua(value: LuaValue, _: &Lua) -> LuaResult<Self> {
        Ok(value)
    }
}
impl Input for String {
    fn from_lua(v: LuaValue, lua: &Lua) -> LuaResult<Self> {
        lua.coerce_string(&v)?
            .ok_or_else(|| {
                LuaError::message(format!(
                    "error converting Lua {} to String (expected string or number)",
                    v.type_name()
                ))
            })?
            .to_str()
    }
}
impl Input for Vec<u8> {
    fn from_lua(v: LuaValue, lua: &Lua) -> LuaResult<Self> {
        lua.coerce_string(&v)?
            .ok_or_else(|| {
                LuaError::message(format!(
                    "error converting Lua {} to BString (expected string or number)",
                    v.type_name()
                ))
            })?
            .to_bytes()
    }
}
impl Input for bool {
    fn from_lua(v: LuaValue, _: &Lua) -> LuaResult<Self> {
        Ok(!matches!(v, LuaValue::Nil | LuaValue::Boolean(false)))
    }
}
fn number(lua: &Lua, v: &LuaValue, target: &str) -> LuaResult<f64> {
    if let LuaValue::Number(n) = v {
        return Ok(*n);
    }
    lua.coerce_number(v)?.ok_or_else(|| {
        LuaError::message(format!(
            "error converting Lua {} to {target} (expected number or string coercible to number)",
            v.type_name()
        ))
    })
}
impl Input for f64 {
    fn from_lua(v: LuaValue, lua: &Lua) -> LuaResult<Self> {
        number(lua, &v, "f64")
    }
}
impl Input for f32 {
    fn from_lua(v: LuaValue, lua: &Lua) -> LuaResult<Self> {
        Ok(number(lua, &v, "f32")? as f32)
    }
}
impl Input for i32 {
    fn from_lua(v: LuaValue, lua: &Lua) -> LuaResult<Self> {
        let n = number(lua, &v, "i32")?.trunc();
        if !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&n) {
            return Err(LuaError::message("out of range"));
        }
        Ok(n as i32)
    }
}

pub struct Snapshot<T> {
    pub value: T,
}
impl<T> Deref for Snapshot<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.value
    }
}
impl<T: Datatype> Input for Snapshot<T> {
    fn from_lua(value: LuaValue, _: &Lua) -> LuaResult<Self> {
        match value {
            LuaValue::UserData(ud) => ud.snapshot().map_err(|e| match e {
                LuaError::Message(_) => LuaError::message("userdata is not expected type"),
                other => other,
            }),
            _ => Err(LuaError::message(userdata_error::<T>(&value))),
        }
    }
    fn absent(_: &Lua) -> LuaResult<Self> {
        Err(LuaError::message(format!(
            "error converting Lua nil to userdata (expected userdata of type {})",
            std::any::type_name::<T>()
        )))
    }
}

pub trait Payload {
    fn snapshot<T: Datatype>(&self) -> LuaResult<Snapshot<T>>;
}
impl Payload for LuaAnyUserData {
    fn snapshot<T: Datatype>(&self) -> LuaResult<Snapshot<T>> {
        T::read(self).map(|value| Snapshot { value })
    }
}

pub trait IntoValue {
    fn into_value(self, lua: &Lua) -> LuaResult<LuaValue>;
}
impl IntoValue for LuaValue {
    fn into_value(self, _: &Lua) -> LuaResult<LuaValue> {
        Ok(self)
    }
}
impl IntoValue for LuaTable {
    fn into_value(self, _: &Lua) -> LuaResult<LuaValue> {
        Ok(LuaValue::Table(self))
    }
}
impl<T: Datatype> IntoValue for T {
    fn into_value(self, lua: &Lua) -> LuaResult<LuaValue> {
        self.store(lua).map(LuaValue::UserData)
    }
}
impl IntoValue for bool {
    fn into_value(self, _: &Lua) -> LuaResult<LuaValue> {
        Ok(LuaValue::Boolean(self))
    }
}
macro_rules! numbers {
    ($($t:ty),+) => {$(
        impl IntoValue for $t {
            fn into_value(self,_:&Lua)->LuaResult<LuaValue>{Ok(LuaValue::Number(self as f64))}
        }
    )+};
}
numbers!(u8, u16, u32, i16, i32, f32, f64);
impl IntoValue for String {
    fn into_value(self, lua: &Lua) -> LuaResult<LuaValue> {
        Ok(LuaValue::String(lua.create_string(self)?))
    }
}
impl IntoValue for &str {
    fn into_value(self, lua: &Lua) -> LuaResult<LuaValue> {
        Ok(LuaValue::String(lua.create_string(self)?))
    }
}
impl<T: IntoValue> IntoValue for Option<T> {
    fn into_value(self, lua: &Lua) -> LuaResult<LuaValue> {
        self.map_or(Ok(LuaValue::Nil), |v| v.into_value(lua))
    }
}
impl<T: IntoValue> IntoValue for Vec<T> {
    fn into_value(self, lua: &Lua) -> LuaResult<LuaValue> {
        let table = lua.create_table_with_capacity(self.len(), 0)?;
        for v in self {
            table.raw_push(&v.into_value(lua)?)?;
        }
        Ok(LuaValue::Table(table))
    }
}
pub trait Output {
    fn results(self, lua: &Lua) -> LuaResult<MultiValue>;
}
impl<T: IntoValue> Output for T {
    fn results(self, lua: &Lua) -> LuaResult<MultiValue> {
        Ok([self.into_value(lua)?].into())
    }
}
impl Output for () {
    fn results(self, _: &Lua) -> LuaResult<MultiValue> {
        Ok(MultiValue::new())
    }
}
impl Output for MultiValue {
    fn results(self, _: &Lua) -> LuaResult<MultiValue> {
        Ok(self)
    }
}
impl Output for (f32, f32, f32) {
    fn results(self, _: &Lua) -> LuaResult<MultiValue> {
        Ok([self.0, self.1, self.2].map(|x| LuaValue::Number(x.into())).into())
    }
}
impl Output for (LuaValue, f32) {
    fn results(self, _: &Lua) -> LuaResult<MultiValue> {
        Ok([self.0, LuaValue::Number(self.1.into())].into())
    }
}
impl Output for (f32, f32, f32, f32, f32, f32, f32, f32, f32, f32, f32, f32) {
    fn results(self, _: &Lua) -> LuaResult<MultiValue> {
        Ok([self.0, self.1, self.2, self.3, self.4, self.5, self.6, self.7, self.8, self.9, self.10, self.11]
            .map(|x| LuaValue::Number(x.into()))
            .into())
    }
}
pub fn finish(lua: &Lua, result: LuaResult<impl Output>) -> LuaResult<MultiValue> {
    result?.results(lua)
}

impl<T: IntoValue> IntoValue for std::collections::HashMap<String, T> {
    fn into_value(self, lua: &Lua) -> LuaResult<LuaValue> {
        let table = lua.create_table_with_capacity(0, self.len())?;
        for (k, v) in self {
            table.set_field(&k, v.into_value(lua)?)?;
        }
        Ok(LuaValue::Table(table))
    }
}

// The previous bridge distinguished exactly representable pointer-width
// integers from floating-point numbers. Preserve -0 and the exclusive upper
// bound (isize::MAX rounds up when converted to f64 on 64-bit targets).
pub fn exact_integer(n: f64) -> Option<isize> {
    let i = n as isize;
    (n < -(isize::MIN as f64) && n.to_bits() == (i as f64).to_bits()).then_some(i)
}

pub fn narrow_integer(n: f64) -> i32 {
    exact_integer(n).map_or(n as i32, |i| i as i32)
}

pub fn conversion_name(value: &LuaValue) -> &'static str {
    match value {
        LuaValue::Number(n) if exact_integer(*n).is_some() => "integer",
        _ => value.type_name(),
    }
}
