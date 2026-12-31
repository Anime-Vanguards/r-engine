//! FloatCurveKey and RotationCurveKey: the keys scripts hand to and get from a FloatCurve and a
//! RotationCurve (crate::dispatch::animation::curves). Measured in Studio 0.747 (2026-11-11):
//!
//! - `new(time, value, interpolation?)` takes two or three arguments ("FloatCurveKey.new expects 2
//!   or 3 input arguments"); without the third the key is Cubic. A time or value that is not a
//!   number (or a string of one) is 0; a RotationCurveKey's value that is not a CFrame is the
//!   identity. The third must be an Enum.KeyInterpolationMode item: another enum's item raises
//!   "Invalid type 'Material' for enum 'KeyInterpolationMode'", anything else (a name, a number,
//!   nil) "Invalid value for enum 'KeyInterpolationMode'".
//! - Time, Value, Interpolation, LeftTangent and RightTangent read and write; numbers are float32. A
//!   Time or Value written as something that is no number reads nil afterwards. A FloatCurveKey's
//!   tangents start unset (nil) and writing nil leaves a set one as it is; a RotationCurveKey's
//!   start at 0 and writing nil unsets one. Writing RightTangent on a key that is not Cubic raises;
//!   making a key not Cubic unsets its right tangent.
//! - A RotationCurveKey keeps only its CFrame's rotation, as a unit quaternion.
//! - tostring is `{Linear, 0, 1, nil, nil}` (mode, time, value, tangents) and, for a rotation, the
//!   CFrame's twelve components in the value's place; numbers print with nine significant digits
//!   (`0.100000001`, `1e+09`, `NAN`, `INF`). Two keys with the same fields are equal, unless a Time
//!   or Value among them reads nil (such a key does not equal itself).

use std::rc::Rc;

use glam::Affine3A;
use crate::luau::prelude::*;

use super::{Args, Ret, none, raise, values, wrapped};
use crate::dispatch::{Engine, world::frame};

#[doc(hidden)]
pub use crate::runtime::lua::curve_keys::in_script;
#[doc(hidden)]
pub use crate::members::lua::curve_keys::in_anim;
use in_script::{digits, member, mode_name, mode_value, number_of, optional, optional_digits};
use in_anim::{new_arguments, write_shared};
pub use in_anim::{
    LFloatCurveKey, LRotationCurveKey, float_key_value, rotation_key_value, rotation_of, rotation_value,
};

fn library(lua: &Lua, engine: &Rc<Engine>, name: &'static str, new: impl Fn(&Lua, LuaMultiValue) -> Ret + 'static) -> LuaResult<()> {
    let library = lua.create_table()?;
    library.put("new", wrapped(lua, "new", new)?)?;
    library.set_readonly(true)?;
    engine.lua.borrow_mut().libraries.insert(name, library);
    Ok(())
}

fn register_float(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let e = engine.clone();
    let index = wrapped(lua, "__index", move |lua, args| {
        let args = Args::new(args);
        let LuaValue::UserData(ud) = args.get(0) else { return raise("invalid FloatCurveKey") };
        let key = *ud.view::<std::cell::RefCell<LFloatCurveKey>>()?.borrow();
        if let LuaValue::String(name) = args.get(1) {
            match &*name.bytes().expect("live string") {
                b"Time" => return Ok(values([optional(key.time)])),
                b"Value" => return Ok(values([optional(key.value)])),
                b"Interpolation" => return Ok(values([mode_value(lua, &e, key.mode)?])),
                b"LeftTangent" => return Ok(values([optional(key.left)])),
                b"RightTangent" => return Ok(values([optional(key.right)])),
                _ => {}
            }
        }
        raise(format!("'{}' is not a valid member of FloatCurveKey", member(args.get(1))))
    })?;
    let e = engine.clone();
    let newindex = wrapped(lua, "__newindex", move |lua, args| {
        let args = Args::new(args);
        let LuaValue::UserData(ud) = args.get(0) else { return raise("invalid FloatCurveKey") };
        let storage = ud.view::<std::cell::RefCell<LFloatCurveKey>>()?;
        let mut key = storage.try_borrow_mut().map_err(|_| LuaError::message("curve key in use"))?;
        let key = &mut *key;
        let name = match args.get(1) {
            LuaValue::String(name) => name.bytes().expect("live string").to_vec(),
            _ => Vec::new(),
        };
        let value = args.get(2);
        if name == b"Value" {
            key.value = number_of(lua, value);
            return Ok(none());
        }
        let not_cubic = "Attempting to set a right tangent value on a curve key for which the interpolation mode is not Cubic";
        if write_shared(lua, &e, &name, value, &mut key.time, &mut key.mode, &mut key.left, &mut key.right, false, not_cubic)? {
            return Ok(none());
        }
        raise(format!("{} is not a valid member of FloatCurveKey", member(args.get(1))))
    })?;
    let tostring = lua.create_scalar(c"", |_, input| {
        let this = LuaValue::argument::<LuaAnyUserData>(input, 0)?;
        let key = *this.view::<std::cell::RefCell<LFloatCurveKey>>()?.borrow();
        Ok(format!(
            "{{{}, {}, {}, {}, {}}}",
            mode_name(key.mode),
            optional_digits(key.time),
            optional_digits(key.value),
            optional_digits(key.left),
            optional_digits(key.right)
        ))
    })?;
    let eq = super::create_boxed_val2(lua, Box::new(|_, a, b| {
        let (LuaValue::UserData(a), LuaValue::UserData(b)) = (a, b) else { return Ok(LuaValue::Boolean(false)) };
        let (Ok(a), Ok(b)) = (a.view::<std::cell::RefCell<LFloatCurveKey>>(), b.view::<std::cell::RefCell<LFloatCurveKey>>()) else { return Ok(LuaValue::Boolean(false)) };
        let (a, b) = (a.borrow(), b.borrow());
        Ok(LuaValue::Boolean(*a == *b && a.time.is_some() && a.value.is_some()))
    }))?;
    {
        let mt = lua.create_table()?;
        mt.raw_put("__metatable", "The metatable is locked")?;
        mt.raw_put("__type", "FloatCurveKey")?;
        mt.raw_put("__index", index)?;
        mt.raw_put("__newindex", newindex)?;
        mt.raw_put("__tostring", tostring)?;
        mt.raw_put("__eq", eq)?;
        lua.register_userdata::<std::cell::RefCell<LFloatCurveKey>>(crate::tags::FLOAT_CURVE_KEY, &mt)?;
    }
    let e = engine.clone();
    library(lua, engine, "FloatCurveKey", move |lua, args| {
        let args = Args::new(args);
        let (time, value, mode) = new_arguments(lua, &e, "FloatCurveKey", &args)?;
        let key = LFloatCurveKey { time: Some(time), value: Some(number_of(lua, value).unwrap_or(0.0)), mode, left: None, right: None };
        let userdata = lua.create_userdata(crate::tags::FLOAT_CURVE_KEY, std::cell::RefCell::new(key))?;
        Ok(values([LuaValue::UserData(userdata)]))
    })
}

fn register_rotation(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let e = engine.clone();
    let index = wrapped(lua, "__index", move |lua, args| {
        let args = Args::new(args);
        let LuaValue::UserData(ud) = args.get(0) else { return raise("invalid RotationCurveKey") };
        let key = *ud.view::<std::cell::RefCell<LRotationCurveKey>>()?.borrow();
        if let LuaValue::String(name) = args.get(1) {
            match &*name.bytes().expect("live string") {
                b"Time" => return Ok(values([optional(key.time)])),
                b"Value" => return Ok(values([rotation_value(lua, &e, key.rotation)?])),
                b"Interpolation" => return Ok(values([mode_value(lua, &e, key.mode)?])),
                b"LeftTangent" => return Ok(values([optional(key.left)])),
                b"RightTangent" => return Ok(values([optional(key.right)])),
                _ => {}
            }
        }
        raise(format!("'{}' is not a valid member of RotationCurveKey", member(args.get(1))))
    })?;
    let e = engine.clone();
    let newindex = wrapped(lua, "__newindex", move |lua, args| {
        let args = Args::new(args);
        let LuaValue::UserData(ud) = args.get(0) else { return raise("invalid RotationCurveKey") };
        let storage = ud.view::<std::cell::RefCell<LRotationCurveKey>>()?;
        let mut key = storage.try_borrow_mut().map_err(|_| LuaError::message("curve key in use"))?;
        let key = &mut *key;
        let name = match args.get(1) {
            LuaValue::String(name) => name.bytes().expect("live string").to_vec(),
            _ => Vec::new(),
        };
        let value = args.get(2);
        if name == b"Value" {
            key.rotation = rotation_of(value);
            return Ok(none());
        }
        let not_cubic = "Attempting to set a right tangent value on a curve key but the interpolation mode is not Cubic";
        if write_shared(lua, &e, &name, value, &mut key.time, &mut key.mode, &mut key.left, &mut key.right, true, not_cubic)? {
            return Ok(none());
        }
        raise(format!("{} is not a valid member of RotationCurveKey", member(args.get(1))))
    })?;
    let tostring = lua.create_scalar(c"", |_, input| {
        let this = LuaValue::argument::<LuaAnyUserData>(input, 0)?;
        let key = *this.view::<std::cell::RefCell<LRotationCurveKey>>()?.borrow();
        let rows = frame::from_affine(&Affine3A::from_quat(key.rotation)).orientation;
        let mut parts = vec![mode_name(key.mode).to_string(), optional_digits(key.time), "0".into(), "0".into(), "0".into()];
        for row in [rows.x, rows.y, rows.z] {
            parts.extend([digits(row.x), digits(row.y), digits(row.z)]);
        }
        parts.extend([optional_digits(key.left), optional_digits(key.right)]);
        Ok(format!("{{{}}}", parts.join(", ")))
    })?;
    let eq = super::create_boxed_val2(lua, Box::new(|_, a, b| {
        let (LuaValue::UserData(a), LuaValue::UserData(b)) = (a, b) else { return Ok(LuaValue::Boolean(false)) };
        let (Ok(a), Ok(b)) = (a.view::<std::cell::RefCell<LRotationCurveKey>>(), b.view::<std::cell::RefCell<LRotationCurveKey>>()) else { return Ok(LuaValue::Boolean(false)) };
        let (a, b) = (a.borrow(), b.borrow());
        Ok(LuaValue::Boolean(*a == *b && a.time.is_some()))
    }))?;
    {
        let mt = lua.create_table()?;
        mt.raw_put("__metatable", "The metatable is locked")?;
        mt.raw_put("__type", "RotationCurveKey")?;
        mt.raw_put("__index", index)?;
        mt.raw_put("__newindex", newindex)?;
        mt.raw_put("__tostring", tostring)?;
        mt.raw_put("__eq", eq)?;
        lua.register_userdata::<std::cell::RefCell<LRotationCurveKey>>(crate::tags::ROTATION_CURVE_KEY, &mt)?;
    }
    let e = engine.clone();
    library(lua, engine, "RotationCurveKey", move |lua, args| {
        let args = Args::new(args);
        let (time, value, mode) = new_arguments(lua, &e, "RotationCurveKey", &args)?;
        let key = LRotationCurveKey { time: Some(time), rotation: rotation_of(value), mode, left: Some(0.0), right: Some(0.0) };
        let userdata = lua.create_userdata(crate::tags::ROTATION_CURVE_KEY, std::cell::RefCell::new(key))?;
        Ok(values([LuaValue::UserData(userdata)]))
    })
}

pub fn register(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    register_float(lua, engine)?;
    register_rotation(lua, engine)
}
