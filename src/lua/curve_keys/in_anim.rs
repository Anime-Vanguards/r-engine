//! The `lua::curve_keys` operations compiled in `r-engine-engine`.

use super::*;
use crate::members::animation::curve::CUBIC;
use crate::members::animation::curve::FloatKey;
use crate::members::animation::curve::RotationKey;
use crate::members::animation::curve::tick_of;
use crate::members::animation::curve::time_of;
use crate::members::value::Value;
use glam::Affine3A;
use glam::Quat;
use crate::luau::prelude::*;
use super::super::Flow;
use super::super::convert;

#[derive(Clone, Copy, PartialEq)]
pub struct LFloatCurveKey {
    pub time: Option<f32>,
    pub value: Option<f32>,
    pub mode: u8,
    pub left: Option<f32>,
    pub right: Option<f32>,
}

#[derive(Clone, Copy, PartialEq)]
pub struct LRotationCurveKey {
    pub time: Option<f32>,
    pub rotation: Quat,
    pub mode: u8,
    pub left: Option<f32>,
    pub right: Option<f32>,
}

impl LFloatCurveKey {
    /// The key as a curve stores it, with the time it was given.
    pub fn stored(&self) -> (f32, FloatKey) {
        let time = self.time.unwrap_or(0.0);
        (time, FloatKey { tick: tick_of(time), value: self.value.unwrap_or(0.0), mode: self.mode, left: self.left, right: self.right })
    }
}

impl LRotationCurveKey {
    pub fn stored(&self) -> (f32, RotationKey) {
        let time = self.time.unwrap_or(0.0);
        (time, RotationKey { tick: tick_of(time), rotation: self.rotation, mode: self.mode, left: self.left, right: self.right })
    }
}

pub fn float_key_value(lua: &Lua, key: &FloatKey) -> LuaResult<LuaValue> {
    let key = LFloatCurveKey { time: Some(time_of(key.tick)), value: Some(key.value), mode: key.mode, left: key.left, right: key.right };
    let userdata = lua.create_userdata(crate::tags::FLOAT_CURVE_KEY, std::cell::RefCell::new(key))?;
    Ok(LuaValue::UserData(userdata))
}

pub fn rotation_key_value(lua: &Lua, key: &RotationKey) -> LuaResult<LuaValue> {
    let key = LRotationCurveKey { time: Some(time_of(key.tick)), rotation: key.rotation, mode: key.mode, left: key.left, right: key.right };
    let userdata = lua.create_userdata(crate::tags::ROTATION_CURVE_KEY, std::cell::RefCell::new(key))?;
    Ok(LuaValue::UserData(userdata))
}

/// A CFrame's rotation as a quaternion; the identity for anything else.
pub fn rotation_of(value: &LuaValue) -> Quat {
    let stored = convert::from_lua(value);
    if !matches!(&stored, Value::Dom(variant) if matches!(&**variant, rbx_dom_weak::types::Variant::CFrame(_))) {
        return Quat::IDENTITY;
    }
    crate::members::animation::curve::kept_rotation(crate::members::animation::turns::from_matrix(&frame::affine_of(Some(&stored)).matrix3))
}

pub fn rotation_value(lua: &Lua, engine: &Engine, rotation: Quat) -> LuaResult<LuaValue> {
    convert::to_lua(lua, engine, &frame::cframe_value(&Affine3A::from_quat(rotation)))
}

/// `new`'s time, its value argument and the mode: two or three arguments.
#[doc(hidden)]
pub fn new_arguments<'a>(lua: &Lua, engine: &Engine, type_name: &str, args: &'a Args) -> Result<(f32, &'a LuaValue, u8), Flow> {
    if args.len() != 2 && args.len() != 3 {
        return raise(format!("{type_name}.new expects 2 or 3 input arguments"));
    }
    let mode = if args.len() == 3 { mode_of(engine, args.get(2))? } else { CUBIC };
    Ok((number_of(lua, args.get(0)).unwrap_or(0.0), args.get(1), mode))
}

/// Writes one of the fields both key types share; false when `name` is not one of them.
#[allow(clippy::too_many_arguments)]
#[doc(hidden)]
pub fn write_shared(
    lua: &Lua,
    engine: &Engine,
    name: &[u8],
    value: &LuaValue,
    time: &mut Option<f32>,
    mode: &mut u8,
    left: &mut Option<f32>,
    right: &mut Option<f32>,
    nil_unsets: bool,
    not_cubic: &str,
) -> Result<bool, Flow> {
    let tangent = |slot: &mut Option<f32>| match number_of(lua, value) {
        Some(number) => *slot = Some(number),
        None if nil_unsets => *slot = None,
        None => {}
    };
    match name {
        b"Time" => *time = number_of(lua, value),
        b"Interpolation" => {
            *mode = mode_of(engine, value)?;
            if *mode != CUBIC {
                *right = None;
            }
        }
        b"LeftTangent" => tangent(left),
        b"RightTangent" => {
            if *mode != CUBIC && number_of(lua, value).is_some() {
                return raise(not_cubic);
            }
            tangent(right);
        }
        _ => return Ok(false),
    }
    Ok(true)
}
