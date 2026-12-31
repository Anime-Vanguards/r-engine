//! The `loopback::wire` operations compiled in `r-engine-engine`.

use super::in_kinds::{Key, Wire};
use crate::runtime::{Engine, InstanceId, value::Value};
use crate::luau::prelude::*;
use rbx_dom_weak::types as dom;
use std::rc::Rc;

/// A received table each handler rebuilds (copier.rs), its instances already the receiver's
pub struct Delivered(pub Rc<Wire>);


/// Whether `entries` contains any `Instance` or `Handle` that must be mapped per receiver
fn has_instances(entries: &[(Key, Wire)]) -> bool {
    entries.iter().any(|(_, item)| match item {
        Wire::Instance(_) | Wire::Handle(_) => true,
        Wire::Table(inner) => has_instances(inner),
        _ => false,
    })
}

/// `wire`'s instances made the receiver's (`map`): in a table, an instance it lacks nil; a handle's, one it lacks none
#[doc(hidden)]
pub fn map_instances(wire: &mut Wire, map: &dyn Fn(InstanceId) -> Option<InstanceId>) {
    match wire {
        Wire::Handle(target) => *target = target.and_then(map),
        Wire::Table(entries) => {
            if !has_instances(entries) {
                return;
            }
            if let Some(entries) = Rc::get_mut(entries) {
                for (_, item) in entries.iter_mut() {
                    match item {
                        Wire::Instance(id) => *item = map(*id).map_or(Wire::Nil, Wire::Instance),
                        Wire::Table(_) | Wire::Handle(_) => map_instances(item, map),
                        _ => {}
                    }
                }
                return;
            }
            let mapped: Vec<(Key, Wire)> = entries
                .iter()
                .map(|(key, item)| {
                    let mut item = item.clone();
                    match &mut item {
                        Wire::Instance(id) => item = map(*id).map_or(Wire::Nil, Wire::Instance),
                        Wire::Table(_) | Wire::Handle(_) => map_instances(&mut item, map),
                        _ => {}
                    }
                    (key.clone(), item)
                })
                .collect();
            *entries = Rc::from(mapped);
        }
        _ => {}
    }
}

/// [`delivered`] from a shared `&Wire` (avoids cloning primitive, string, instance and object variants for each client of a session)
#[doc(hidden)]
pub fn delivered_ref(lua: &Lua, engine: &Engine, wire: &Wire, map: &dyn Fn(InstanceId) -> Option<InstanceId>) -> LuaResult<Value> {
    Ok(match wire {
        Wire::Nil => Value::Nil,
        Wire::Bool(flag) => Value::Bool(*flag),
        Wire::Number(number) => Value::Number(*number),
        Wire::Vector([x, y, z]) => Value::Vector3(dom::Vector3::new(*x, *y, *z)),
        Wire::String(text) => Value::String(text.clone()),
        Wire::Instance(id) => map(*id).map_or(Value::Nil, Value::Instance),
        Wire::Value(value) => value.clone(),
        Wire::Table(_) | Wire::Numbers(_) | Wire::Buffer(_) | Wire::Handle(_) => {
            let mut kept = wire.clone();
            map_instances(&mut kept, map);
            Value::Lua(Box::new(LuaValue::UserData(lua.create_userdata(crate::tags::DELIVERED, Delivered(Rc::new(kept)))?)))
        }
        Wire::Random(_) | Wire::TweenInfo { .. } | Wire::DateTime(_) | Wire::User(_) | Wire::ColorKeypoint(_) | Wire::NumberKeypoint(_) | Wire::Proxy { .. } => {
            Value::Lua(Box::new(object(lua, engine, wire)?))
        }
    })
}

/// A value rebuilt now in the receiver's VM (a RemoteFunction's results and arguments go straight to their thread)
pub fn rebuilt(lua: &Lua, engine: &Engine, wire: &Wire, map: &dyn Fn(InstanceId) -> Option<InstanceId>) -> LuaResult<LuaValue> {
    match wire {
        Wire::Table(_) | Wire::Numbers(_) => super::super::copier::rebuild_table(lua, engine, wire, map),
        Wire::Buffer(bytes) => lua.create_buffer(&bytes[..]).map(LuaValue::Buffer),
        Wire::Nil => Ok(LuaValue::Nil),
        Wire::Bool(flag) => Ok(LuaValue::Boolean(*flag)),
        Wire::Number(number) => Ok(LuaValue::Number(*number)),
        Wire::String(text) => lua.create_string(text.as_bytes()).map(LuaValue::String),
        Wire::Handle(target) => crate::runtime::lua::types::instance_handle(lua, engine, target.and_then(map)),
        other => {
            let value = delivered_ref(lua, engine, other, map)?;
            crate::runtime::lua::convert::to_lua(lua, engine, &value)
        }
    }
}

/// A Random, TweenInfo, DateTime, User, keypoint or prelude proxy made in the receiver's VM (a value of its own: no handler shares
/// another's)
fn object(lua: &Lua, engine: &Engine, wire: &Wire) -> LuaResult<LuaValue> {
    use crate::runtime::lua::types::{LDateTime, LTweenInfo};
    Ok(match wire {
        Wire::Random(state) => LuaValue::UserData(lua.create_userdata(crate::tags::RANDOM, crate::runtime::lua::types::new_random(engine, *state))?),
        Wire::TweenInfo { time, style, direction, repeats, reverses, delay } => LuaValue::UserData(lua.create_userdata(crate::tags::TWEEN_INFO, LTweenInfo {
            time: LuaValue::Number(*time),
            easing_style: *style,
            easing_direction: *direction,
            no_direction: false,
            repeat_count: LuaValue::Number(*repeats),
            reverses: *reverses,
            delay_time: LuaValue::Number(*delay),
        })?),
        Wire::DateTime(millis) => LuaValue::UserData(lua.create_userdata(crate::tags::DATE_TIME, LDateTime(*millis))?),
        Wire::User(user) => crate::runtime::lua::users::value(lua, *user)?,
        Wire::ColorKeypoint(keypoint) => LuaValue::UserData(lune_roblox::Datatype::store(*keypoint, lua)?),
        Wire::NumberKeypoint(keypoint) => LuaValue::UserData(lune_roblox::Datatype::store(*keypoint, lua)?),
        Wire::Proxy { kind, fields } => {
            let list = lua.create_table_with_capacity(fields.len(), 0)?;
            for (index, field) in fields.iter().enumerate() {
                list.raw_put(index + 1, rebuilt(lua, engine, field, &|_| None)?)?;
            }
            let make: LuaFunction = engine.prelude().exports.read("ProxyFromFields")?;
            crate::runtime::lua::shared_table::engine_work(engine, || make.call_one(&[lua.create_string(&**kind)?.into(), list.into()]))?
        }
        _ => LuaValue::Nil,
    })
}
