#![allow(clippy::missing_errors_doc)]

use std::{any::type_name, cell::RefCell, fmt, ops};

use crate::bindings::*;

// Utility functions

type ListWriter = dyn Fn(&mut fmt::Formatter<'_>, bool, &str) -> fmt::Result;

pub fn make_list_writer() -> Box<ListWriter> {
    let first = RefCell::new(true);
    Box::new(move |f, flag, literal| {
        if flag {
            if first.take() {
                write!(f, "{literal}")?;
            } else {
                write!(f, ", {literal}")?;
            }
        }
        Ok::<_, fmt::Error>(())
    })
}

/*
    Userdata metamethod implementations

    Note that many of these return [`LuaResult`] even though they don't
    return any errors - this is for consistency reasons and to make it
    easier to add these blanket implementations to [`Datatype`] impls.
*/

pub fn userdata_impl_to_string<D>(_: &Lua, datatype: &D, _: ()) -> LuaResult<String>
where
    D: Datatype + ToString + 'static,
{
    Ok(datatype.to_string())
}

pub fn userdata_impl_eq<D>(_: &Lua, datatype: &D, value: LuaValue) -> LuaResult<bool>
where
    D: Datatype + PartialEq + 'static,
{
    if let LuaValue::UserData(ud) = value {
        if let Ok(value_as_datatype) = ud.snapshot::<D>() { Ok(*datatype == *value_as_datatype) } else { Ok(false) }
    } else {
        Ok(false)
    }
}

pub fn userdata_impl_unm<D>(_: &Lua, datatype: &D, _: ()) -> LuaResult<D>
where
    D: Datatype + ops::Neg<Output = D> + Copy,
{
    Ok(-*datatype)
}

pub fn userdata_impl_add<D>(_: &Lua, datatype: &D, value: Snapshot<D>) -> LuaResult<D>
where
    D: Datatype + ops::Add<Output = D> + Copy,
{
    Ok(*datatype + *value)
}

pub fn userdata_impl_sub<D>(_: &Lua, datatype: &D, value: Snapshot<D>) -> LuaResult<D>
where
    D: Datatype + ops::Sub<Output = D> + Copy,
{
    Ok(*datatype - *value)
}

pub fn userdata_impl_mul_f32<D>(_: &Lua, datatype: &D, rhs: LuaValue) -> LuaResult<D>
where
    D: Datatype + ops::Mul<D, Output = D> + ops::Mul<f32, Output = D> + Copy + 'static,
{
    match &rhs {
        LuaValue::Number(n) => return Ok(*datatype * *n as f32),

        LuaValue::UserData(ud) => {
            if let Ok(vec) = ud.snapshot::<D>() {
                return Ok(*datatype * *vec);
            }
        }
        _ => {}
    }
    let expected = type_name::<D>();
    let got = rhs.type_name();
    Err(LuaError::message(format!(
        "error converting Lua {got} to {expected} (Expected {expected} or number, got {got})"
    )))
}

pub fn userdata_impl_mul_i32<D>(_: &Lua, datatype: &D, rhs: LuaValue) -> LuaResult<D>
where
    D: Datatype + ops::Mul<D, Output = D> + ops::Mul<i32, Output = D> + Copy + 'static,
{
    match &rhs {
        LuaValue::Number(n) => return Ok(*datatype * narrow_integer(*n)),

        LuaValue::UserData(ud) => {
            if let Ok(vec) = ud.snapshot::<D>() {
                return Ok(*datatype * *vec);
            }
        }
        _ => {}
    }
    let expected = type_name::<D>();
    let got = rhs.type_name();
    Err(LuaError::message(format!(
        "error converting Lua {got} to {expected} (Expected {expected} or number, got {got})"
    )))
}

pub fn userdata_impl_div_f32<D>(_: &Lua, datatype: &D, rhs: LuaValue) -> LuaResult<D>
where
    D: Datatype + ops::Div<D, Output = D> + ops::Div<f32, Output = D> + Copy + 'static,
{
    match &rhs {
        LuaValue::Number(n) => return Ok(*datatype / *n as f32),

        LuaValue::UserData(ud) => {
            if let Ok(vec) = ud.snapshot::<D>() {
                return Ok(*datatype / *vec);
            }
        }
        _ => {}
    }
    let expected = type_name::<D>();
    let got = rhs.type_name();
    Err(LuaError::message(format!(
        "error converting Lua {got} to {expected} (Expected {expected} or number, got {got})"
    )))
}

pub trait IDiv<Rhs = Self> {
    type Output;
    fn idiv(self, rhs: Rhs) -> Self::Output;
}

pub fn userdata_impl_idiv_f32<D>(_: &Lua, datatype: &D, rhs: LuaValue) -> LuaResult<D>
where
    D: Datatype + IDiv<D, Output = D> + IDiv<f32, Output = D> + Copy + 'static,
{
    match &rhs {
        LuaValue::Number(n) => return Ok(datatype.idiv(*n as f32)),

        LuaValue::UserData(ud) => {
            if let Ok(vec) = ud.snapshot::<D>() {
                return Ok(datatype.idiv(*vec));
            }
        }
        _ => {}
    }
    let expected = type_name::<D>();
    let got = rhs.type_name();
    Err(LuaError::message(format!(
        "error converting Lua {got} to {expected} (Expected {expected} or number, got {got})"
    )))
}

pub fn userdata_impl_div_i32<D>(_: &Lua, datatype: &D, rhs: LuaValue) -> LuaResult<D>
where
    D: Datatype + ops::Div<D, Output = D> + ops::Div<i32, Output = D> + Copy + 'static,
{
    match &rhs {
        LuaValue::Number(n) => return Ok(*datatype / narrow_integer(*n)),

        LuaValue::UserData(ud) => {
            if let Ok(vec) = ud.snapshot::<D>() {
                return Ok(*datatype / *vec);
            }
        }
        _ => {}
    }
    let expected = type_name::<D>();
    let got = rhs.type_name();
    Err(LuaError::message(format!(
        "error converting Lua {got} to {expected} (Expected {expected} or number, got {got})"
    )))
}
