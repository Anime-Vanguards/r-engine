//! HapticService, from Roblox's reference (create.roblox.com/docs/reference/engine/classes/HapticService):
//!
//! - It is "client-side only": a call of a server's or an edit run's reports itself.
//! - GetMotor returns "the current vibration value set to the specified `UserInputType` and `VibrationMotor` or `nil` if `SetMotor()` has
//!   not been called prior". SetMotor "Only uses the first value in the tuple, which should be a number"; one that is none reports itself.
//! - IsVibrationSupported and IsMotorSupported answer for "gamepad controllers, VR controllers, and mobile devices". A client whose
//!   device has no gamepad, touch screen or headset supports nothing. Whether a device that has one vibrates is its hardware's, which
//!   the client profile doesn't hold: that call reports itself and answers false.
//!
//! Nothing vibrates here, whatever SetMotor sets.

use std::{cell::RefCell, rc::Rc};

use mlua::prelude::*;
use rustc_hash::FxHashMap;

use super::{Behaviors, enum_param, method};
use crate::{
    Engine,
    lua::{Args, Flow, Ret, none, values},
    reflection::EnumItemId,
};

const SERVICE: &str = "HapticService";

type Motors = Rc<RefCell<FxHashMap<(EnumItemId, EnumItemId), f64>>>;

/// The input type and the motor a call names
fn motor(lua: &Lua, engine: &Engine, args: &Args) -> Result<(EnumItemId, EnumItemId), Flow> {
    let motor = enum_param(lua, engine, args.get(2), 2, "VibrationMotor")?;
    Ok((enum_param(lua, engine, args.get(1), 1, "UserInputType")?, motor))
}

pub(super) fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let reflection = &engine.reflection;
    let Some(class) = reflection.class_id(SERVICE) else { return };
    let client = !engine.options.server() && !engine.options.edit_mode();
    let supported = move |lua: &Lua, engine: &Engine, member: &str| -> Ret {
        let profile = engine.profile();
        let device = &profile.device;
        if !client {
            engine.missing(lua, SERVICE, member)?;
        } else if device.gamepad_enabled() || device.touch_enabled() || device.inputs.vr == Some(true) {
            engine.missing(lua, SERVICE, &format!("{member} (a device that may vibrate)"))?;
        }
        Ok(values([LuaValue::Boolean(false)]))
    };
    if let Some(name) = reflection.name_id("IsVibrationSupported") {
        behaviors.add_method(class, name, method(move |lua, engine, _, args| {
            enum_param(lua, engine, args.get(1), 1, "UserInputType")?;
            supported(lua, engine, "IsVibrationSupported")
        }));
    }
    if let Some(name) = reflection.name_id("IsMotorSupported") {
        behaviors.add_method(class, name, method(move |lua, engine, _, args| {
            motor(lua, engine, args)?;
            supported(lua, engine, "IsMotorSupported")
        }));
    }
    let motors = Motors::default();
    if let Some(name) = reflection.name_id("GetMotor") {
        let motors = motors.clone();
        behaviors.add_method(class, name, method(move |lua, engine, _, args| {
            let key = motor(lua, engine, args)?;
            if !client {
                engine.missing(lua, SERVICE, "GetMotor")?;
                return Ok(none());
            }
            Ok(values([motors.borrow().get(&key).map_or(LuaValue::Nil, |&value| LuaValue::Number(value))]))
        }));
    }
    if let Some(name) = reflection.name_id("SetMotor") {
        behaviors.add_method(class, name, method(move |lua, engine, _, args| {
            let key = motor(lua, engine, args)?;
            let value = match args.get(3) {
                LuaValue::Number(value) => Some(*value),
                LuaValue::Integer(value) => Some(*value as f64),
                _ => None,
            };
            match value.filter(|_| client) {
                Some(value) => {
                    motors.borrow_mut().insert(key, value);
                }
                None => engine.missing(lua, SERVICE, if client { "SetMotor (a value that is no number)" } else { "SetMotor" })?,
            }
            Ok(none())
        }));
    }
}
