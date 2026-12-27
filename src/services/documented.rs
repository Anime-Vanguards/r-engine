//! Property rules Roblox's reference states that no recording covers yet, each with the page it is from. Where Studio is later
//! recorded doing otherwise, the recording wins.
//!
//! - BaseScript.Enabled and Disabled are opposites: a write of either changes both (BaseScript.yaml: Disabled is "the similar but
//!   opposite" property). A file keeps Disabled alone, and Enabled reads it.
//! - Player's and StarterPlayer's CameraMaxZoomDistance below CameraMinZoomDistance "will be increased to" it, a minimum above the
//!   maximum "decreased to" the maximum (Player.yaml, StarterPlayer.yaml).
//! - Player.CharacterAppearanceId is "By default ... the Player.UserId" (Player.yaml).
//! - Camera.CameraSubject "cannot be set to nil. Attempting to do so will revert it to its previous value" (Camera.yaml).
//! - KeyframeSequence.Length: "the Keyframe with the highest Time property, determines the length" (KeyframeSequence.yaml).
//! - CharacterMesh's MeshContent, BaseTextureContent and OverlayTextureContent and its MeshId, BaseTextureId and OverlayTextureId:
//!   "Underlying storage for legacy MeshId: the two stay in sync" (CharacterMesh.yaml).
//! - StringValue.Value: the page's "can't be more than 200,000 characters; anything longer causes a String too long error" is
//!   overruled by Studio 0.751: a play test's client refuses 200,001 with "Unable to assign property Value. Provided string length
//!   (200001) is greater than or equal to max length (200000)" (tools/parity/probes/studio_instance_errors.luau), and our own
//!   automation tool's server refuses 200,000 too (docs_string_value.luau, recording automation/server/docs_string_value).

use std::rc::Rc;

use mlua::prelude::*;
use rbx_dom_weak::types as dom;

use super::{Behaviors, cast_write, set_property};
use crate::{
    InstanceId, NameId, State, instance as core,
    lua::raise,
    reflection::Reflection,
    value::Value,
};

/// StringValue.Value's limit, in bytes: a string this long or longer is refused
const STRING_VALUE_LIMIT: usize = 200_000;

#[inline(never)]
#[doc(hidden)]
pub fn install(behaviors: &mut Behaviors, reflection: &Reflection) {
    enabled(behaviors, reflection);
    zoom_distances(behaviors, reflection);
    tool_grip(behaviors, reflection);
    appearance_id(behaviors, reflection);
    camera_subject(behaviors, reflection);
    sequence_length(behaviors, reflection);
    character_mesh(behaviors, reflection);
    if let Some(class) = reflection.class_id("StringValue") {
        let name = crate::K::Value as NameId;
        behaviors.add_setter(class, name, Rc::new(move |lua, engine, id, value| {
            let cast = cast_write(lua, engine, id, name, &value)?;
            if let Value::String(text) = &cast
                && text.as_bytes().len() >= STRING_VALUE_LIMIT
            {
                return raise(format!(
                    "Unable to assign property Value. Provided string length ({}) is greater than or equal to max length ({STRING_VALUE_LIMIT})",
                    text.as_bytes().len()
                ));
            }
            set_property(engine, id, name, cast);
            Ok(())
        }));
    }
}

fn enabled(behaviors: &mut Behaviors, reflection: &Reflection) {
    let (Some(class), Some(enabled), Some(disabled)) = (reflection.class_id("BaseScript"), reflection.name_id("Enabled"), reflection.name_id("Disabled")) else {
        return;
    };
    let on = move |state: &State, id: InstanceId| state.dom.boolean(id, enabled) != Some(false) && state.dom.boolean(id, disabled) != Some(true);
    for name in [enabled, disabled] {
        behaviors.add_getter(class, name, Rc::new(move |_, engine, id| Ok(LuaValue::Boolean(on(&engine.state.borrow(), id) == (name == enabled)))));
        behaviors.add_setter(class, name, Rc::new(move |lua, engine, id, value| {
            let Value::Bool(written) = cast_write(lua, engine, id, name, &value)? else { return Ok(()) };
            let target = written == (name == enabled);
            if on(&engine.state.borrow(), id) == target {
                return Ok(());
            }
            // (each stored, with its events; where a file's Disabled left the stored Enabled at what is now written, its events alone)
            for (other, value) in [(disabled, !target), (enabled, target)] {
                if !set_property(engine, id, other, Value::Bool(value)) {
                    core::fire_computed_changed(&mut engine.state.borrow_mut(), &engine.reflection, id, other);
                }
            }
            Ok(())
        }));
    }
}

fn zoom_distances(behaviors: &mut Behaviors, reflection: &Reflection) {
    let (Some(minimum), Some(maximum)) = (reflection.name_id("CameraMinZoomDistance"), reflection.name_id("CameraMaxZoomDistance")) else { return };
    for class in ["Player", "StarterPlayer"] {
        let Some(class) = reflection.class_id(class) else { continue };
        for (name, other) in [(minimum, maximum), (maximum, minimum)] {
            behaviors.add_setter(class, name, Rc::new(move |lua, engine, id, value| {
                let mut cast = cast_write(lua, engine, id, name, &value)?;
                let limit = engine.state.borrow().dom.number(id, other);
                if let (Value::Number(number), Some(limit)) = (&mut cast, limit) {
                    let past = if name == minimum { *number > limit } else { *number < limit };
                    if past {
                        *number = limit;
                    }
                }
                set_property(engine, id, name, cast);
                Ok(())
            }));
        }
    }
}

fn appearance_id(behaviors: &mut Behaviors, reflection: &Reflection) {
    let (Some(class), Some(name)) = (reflection.class_id("Player"), reflection.name_id("CharacterAppearanceId")) else { return };
    behaviors.add_getter(class, name, Rc::new(move |_, engine, id| {
        let state = engine.state.borrow();
        let held = if state.dom.at(id).stored(name).is_some() { name } else { crate::K::UserId as NameId };
        Ok(LuaValue::Number(state.dom.number(id, held).unwrap_or(0.0)))
    }));
}

fn camera_subject(behaviors: &mut Behaviors, reflection: &Reflection) {
    let (Some(class), Some(name)) = (reflection.class_id("Camera"), reflection.name_id("CameraSubject")) else { return };
    behaviors.add_setter(class, name, Rc::new(move |lua, engine, id, value| {
        let cast = cast_write(lua, engine, id, name, &value)?;
        if !cast.is_nil() {
            set_property(engine, id, name, cast);
        }
        Ok(())
    }));
}

fn sequence_length(behaviors: &mut Behaviors, reflection: &Reflection) {
    let (Some(class), Some(length), Some(keyframe), Some(time)) =
        (reflection.class_id("KeyframeSequence"), reflection.name_id("Length"), reflection.class_id("Keyframe"), reflection.name_id("Time"))
    else {
        return;
    };
    behaviors.add_getter(class, length, Rc::new(move |_, engine, id| {
        let state = engine.state.borrow();
        let times = state.dom.children_of(id).iter().filter(|&&child| state.dom.class_of(child) == keyframe).filter_map(|&child| state.dom.number(child, time));
        Ok(LuaValue::Number(times.fold(0.0, f64::max)))
    }));
}

/// The asset number a Content's uri names (`rbxassetid://N`), 0 for any other
fn asset_number(uri: &str) -> f64 {
    uri.strip_prefix("rbxassetid://").and_then(|digits| digits.parse::<u64>().ok()).map_or(0.0, |number| number as f64)
}

fn character_mesh(behaviors: &mut Behaviors, reflection: &Reflection) {
    let Some(class) = reflection.class_id("CharacterMesh") else { return };
    for base in ["Mesh", "BaseTexture", "OverlayTexture"] {
        let (Some(content), Some(number)) = (reflection.name_id(&format!("{base}Content")), reflection.name_id(&format!("{base}Id"))) else { continue };
        behaviors.add_setter(class, content, Rc::new(move |lua, engine, id, value| {
            let cast = cast_write(lua, engine, id, content, &value)?;
            let asset = match &cast {
                Value::Content(held) => held.location().map_or(0.0, |uri| asset_number(&uri.to_string())),
                _ => 0.0,
            };
            set_property(engine, id, content, cast);
            set_property(engine, id, number, Value::Number(asset));
            Ok(())
        }));
        behaviors.add_setter(class, number, Rc::new(move |lua, engine, id, value| {
            let cast = cast_write(lua, engine, id, number, &value)?;
            let uri = match cast.as_number() {
                Some(asset) if asset > 0.0 => crate::value::ContentValue::Uri(format!("rbxassetid://{asset:.0}").as_str().into()),
                _ => crate::value::ContentValue::None,
            };
            // (the Content fires first whichever is written: Studio 0.751, a client and a server,
            // tools/parity/probes/second_name_events.luau)
            set_property(engine, id, content, Value::Content(Rc::new(uri)));
            set_property(engine, id, number, cast);
            Ok(())
        }));
    }
}

/// Tool.GripPos, GripRight, GripUp and GripForward: "All of these properties are stored in a single CFrame in the Tool.Grip property"
/// (Tool.yaml). GripRight is the matrix's R00, R10 and R20, GripUp its R01, R11 and R21. GripForward is its R02, R12 and R22 by that
/// page's words, but r-engine's older default for an identity Grip is (0, 0, -1), so until Studio is recorded it stays those three
/// negated (tools/parity/probes/docs_tool_conflict.luau holds the page's sign).
fn tool_grip(behaviors: &mut Behaviors, reflection: &Reflection) {
    let (Some(class), Some(grip)) = (reflection.class_id("Tool"), reflection.name_id("Grip")) else { return };
    for (part, member) in ["GripPos", "GripRight", "GripUp", "GripForward"].into_iter().enumerate() {
        let Some(name) = reflection.name_id(member) else { continue };
        behaviors.add_getter(class, name, Rc::new(move |lua, engine, id| {
            let frame = crate::world::frame::affine_of(engine.state.borrow().dom.raw_get(id, grip));
            let vector = match part {
                0 => glam::Vec3::from(frame.translation),
                1 => glam::Vec3::from(frame.matrix3.x_axis),
                2 => glam::Vec3::from(frame.matrix3.y_axis),
                _ => -glam::Vec3::from(frame.matrix3.z_axis),
            };
            Ok(crate::lua::convert::to_lua(lua, engine, &Value::Vector3(dom::Vector3::new(vector.x, vector.y, vector.z)))?)
        }));
        behaviors.add_setter(class, name, Rc::new(move |lua, engine, id, value| {
            let Value::Vector3(vector) = cast_write(lua, engine, id, name, &value)? else { return Ok(()) };
            let mut frame = crate::world::frame::affine_of(engine.state.borrow().dom.raw_get(id, grip));
            let vector = glam::Vec3A::new(vector.x, vector.y, vector.z);
            match part {
                0 => frame.translation = vector,
                1 => frame.matrix3.x_axis = vector,
                2 => frame.matrix3.y_axis = vector,
                _ => frame.matrix3.z_axis = -vector,
            }
            set_property(engine, id, grip, crate::world::frame::cframe_value(&frame));
            Ok(())
        }));
    }
}
