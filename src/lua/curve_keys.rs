//! FloatCurveKey and RotationCurveKey: the keys scripts hand to and get from a FloatCurve and a
//! RotationCurve (crate::animation::curves). Measured in Studio 0.747 (2026-11-11):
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
use mlua::prelude::*;

use super::{Args, Ret, lock_metatable, none, raise, values, wrapped};
use crate::{Engine, world::frame};

#[doc(hidden)]
pub use r_engine_script::lua::curve_keys::in_script;
#[doc(hidden)]
pub use r_engine_anim::lua::curve_keys::in_anim;
use in_script::{digits, member, mode_name, mode_value, number_of, optional, optional_digits};
use in_anim::{new_arguments, write_shared};
pub use in_anim::{
    LFloatCurveKey, LRotationCurveKey, float_key_value, rotation_key_value, rotation_of, rotation_value,
};

fn library(lua: &Lua, engine: &Rc<Engine>, name: &'static str, new: impl Fn(&Lua, LuaMultiValue) -> Ret + 'static) -> LuaResult<()> {
    let library = lua.create_table()?;
    library.set("new", wrapped(lua, engine, "new", new)?)?;
    library.set_readonly(true);
    engine.lua.borrow_mut().libraries.insert(name, library);
    Ok(())
}

fn register_float(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let e = engine.clone();
    let index = wrapped(lua, engine, "__index", move |lua, args| {
        let args = Args::new(args);
        let LuaValue::UserData(ud) = args.get(0) else { return raise("invalid FloatCurveKey") };
        let key = *ud.borrow::<LFloatCurveKey>()?;
        if let LuaValue::String(name) = args.get(1) {
            match &*name.as_bytes() {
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
    let newindex = wrapped(lua, engine, "__newindex", move |lua, args| {
        let args = Args::new(args);
        let LuaValue::UserData(ud) = args.get(0) else { return raise("invalid FloatCurveKey") };
        let mut key = ud.borrow_mut::<LFloatCurveKey>()?;
        let key = &mut *key;
        let name = match args.get(1) {
            LuaValue::String(name) => name.as_bytes().to_vec(),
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
    let tostring = super::lua_fn(lua, |_, this: LuaAnyUserData| {
        let key = this.borrow::<LFloatCurveKey>()?;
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
        let (Ok(a), Ok(b)) = (a.borrow::<LFloatCurveKey>(), b.borrow::<LFloatCurveKey>()) else { return Ok(LuaValue::Boolean(false)) };
        Ok(LuaValue::Boolean(*a == *b && a.time.is_some() && a.value.is_some()))
    }))?;
    lua.register_userdata_type::<LFloatCurveKey>(|registry| {
        registry.add_meta_field("__type", "FloatCurveKey");
        registry.add_meta_field("__index", index);
        registry.add_meta_field("__newindex", newindex);
        registry.add_meta_field("__tostring", tostring);
        registry.add_meta_field("__eq", eq);
    })?;
    let e = engine.clone();
    library(lua, engine, "FloatCurveKey", move |lua, args| {
        let args = Args::new(args);
        let (time, value, mode) = new_arguments(lua, &e, "FloatCurveKey", &args)?;
        let key = LFloatCurveKey { time: Some(time), value: Some(number_of(lua, value).unwrap_or(0.0)), mode, left: None, right: None };
        let userdata = lua.create_any_userdata(key)?;
        lock_metatable(lua, &userdata)?;
        Ok(values([LuaValue::UserData(userdata)]))
    })
}

fn register_rotation(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let e = engine.clone();
    let index = wrapped(lua, engine, "__index", move |lua, args| {
        let args = Args::new(args);
        let LuaValue::UserData(ud) = args.get(0) else { return raise("invalid RotationCurveKey") };
        let key = *ud.borrow::<LRotationCurveKey>()?;
        if let LuaValue::String(name) = args.get(1) {
            match &*name.as_bytes() {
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
    let newindex = wrapped(lua, engine, "__newindex", move |lua, args| {
        let args = Args::new(args);
        let LuaValue::UserData(ud) = args.get(0) else { return raise("invalid RotationCurveKey") };
        let mut key = ud.borrow_mut::<LRotationCurveKey>()?;
        let key = &mut *key;
        let name = match args.get(1) {
            LuaValue::String(name) => name.as_bytes().to_vec(),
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
    let tostring = super::lua_fn(lua, |_, this: LuaAnyUserData| {
        let key = this.borrow::<LRotationCurveKey>()?;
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
        let (Ok(a), Ok(b)) = (a.borrow::<LRotationCurveKey>(), b.borrow::<LRotationCurveKey>()) else { return Ok(LuaValue::Boolean(false)) };
        Ok(LuaValue::Boolean(*a == *b && a.time.is_some()))
    }))?;
    lua.register_userdata_type::<LRotationCurveKey>(|registry| {
        registry.add_meta_field("__type", "RotationCurveKey");
        registry.add_meta_field("__index", index);
        registry.add_meta_field("__newindex", newindex);
        registry.add_meta_field("__tostring", tostring);
        registry.add_meta_field("__eq", eq);
    })?;
    let e = engine.clone();
    library(lua, engine, "RotationCurveKey", move |lua, args| {
        let args = Args::new(args);
        let (time, value, mode) = new_arguments(lua, &e, "RotationCurveKey", &args)?;
        let key = LRotationCurveKey { time: Some(time), rotation: rotation_of(value), mode, left: Some(0.0), right: Some(0.0) };
        let userdata = lua.create_any_userdata(key)?;
        lock_metatable(lua, &userdata)?;
        Ok(values([LuaValue::UserData(userdata)]))
    })
}

pub fn register(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    register_float(lua, engine)?;
    register_rotation(lua, engine)
}
