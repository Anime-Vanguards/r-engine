//! The `world::camera` operations compiled in `r-engine-world`.

use super::*;
use crate::views::lua::convert;
use crate::luau::prelude::*;
use std::rc::Rc;
use super::super::method;

/// The methods in this module's notes after the projections, and the hooks that keep the rolls: CameraType leaving Scriptable drops a
/// camera's, a freed camera's goes.
#[doc(hidden)]
pub fn install_methods(engine: &Rc<Engine>, add: &mut impl FnMut(&str, super::super::MethodFn)) {
    add("GetRoll", method(|_, engine, id, _| number(roll(engine, id))));
    // (outside Scriptable it warns and changes nothing: measured on a Fixed camera and the CurrentCamera, Custom)
    add("SetRoll", method(|lua, engine, id, args| {
        let roll = float_argument(lua, engine, args, 1)?;
        if scriptable(engine, id) {
            engine.state.borrow_mut().cameras.rolls.insert(id, roll);
        } else {
            engine.warn("SetRoll can only be used on Camera objects with a CameraType of Scriptable");
        }
        Ok(LuaMultiValue::new())
    }));
    add("GetRenderCFrame", method(|lua, engine, id, _| Ok(values([convert::to_lua(lua, engine, &frame::cframe_value(&render_cframe(engine, id)))?]))));
    // (documented as broken: 0 on every camera measured)
    add("GetPanSpeed", method(|_, _, _, _| number(0.0)));
    add("GetTiltSpeed", method(|_, _, _, _| number(0.0)));
    // (no effect on a desktop client; the argument is checked as a CameraPanMode, nil taking the default, an item of another
    // enum named by its enum: "Unable to cast CameraType to CameraPanMode")
    add("SetCameraPanMode", method(|lua, engine, _, args| {
        let value = args.get(1);
        if value.is_nil() || engine.reflection.enum_id("CameraPanMode").and_then(|id| convert::coerce_enum_arg(lua, engine, id, value)).is_some() {
            return Ok(LuaMultiValue::new());
        }
        raise(format!("Unable to cast {} to CameraPanMode", cast_name(engine, value)))
    }));
    add("GetPartsObscuringTarget", Rc::new(parts_obscuring));
    let mut hooks = engine.hooks.borrow_mut();
    if let (Some(camera_type), Some(scriptable)) = (engine.reflection.name_id("CameraType"), engine.reflection.enum_item("CameraType", "Scriptable")) {
        hooks.add_property_hook_for(&[camera_type], Box::new(move |state, id, name| {
            if name == camera_type && state.dom.raw_get(id, camera_type).and_then(Value::as_enum) != Some(scriptable) {
                state.cameras.rolls.remove(&id);
                // (an Interpolate tween is cancelled, InterpolationFinished never fires: measured, a Fixed write mid-tween)
                state.cameras.tweens.remove(&id);
            }
        }));
    }
    hooks.instance_freed.push(Box::new(|state, id| {
        state.cameras.rolls.remove(&id);
        state.cameras.radians.remove(&id);
        state.cameras.tweens.remove(&id);
        state.cameras.screened.remove(&id);
        state.cameras.near.remove(&id);
        view_freed(state, id);
    }));
}
