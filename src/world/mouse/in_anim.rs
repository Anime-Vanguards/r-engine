//! The `world::mouse` operations compiled in `r-engine-world`.

use super::*;
use crate::views::lua::convert;
use crate::views::lua::enum_item_value;
use crate::views::services::in_engine::GetterFn;
use glam::Affine3A;
use lune_roblox::datatypes::types as lune;
use mlua::prelude::*;
use rbx_dom_weak::types as dom;
use std::rc::Rc;

fn cframe_value(lua: &Lua, engine: &Engine, transform: &Affine3A) -> LuaResult<LuaValue> {
    convert::to_lua(lua, engine, &super::super::frame::cframe_value(transform))
}

/// The members read from the record and the ones computed from the camera, as getters of Mouse.
pub fn install(engine: &Rc<Engine>) {
    let Some(mouse_class) = engine.reflection.class_id("Mouse") else { return };
    let filter = engine.reflection.name_id("TargetFilter");
    let (right, normal_id) = (engine.reflection.enum_item("NormalId", "Right"), engine.reflection.enum_id("NormalId"));
    let mut members: Vec<(&str, GetterFn)> = Vec::new();
    for (key, default) in [("X", -1000.0), ("Y", -1000.0), ("ViewSizeX", 0.0), ("ViewSizeY", 0.0)] {
        members.push((key, Rc::new(move |_, engine, _| {
            query::charge_query(engine, crate::views::cost::MOUSE_READ);
            Ok(LuaValue::Number(recorded(engine, key, default)))
        })));
    }
    members.push(("UnitRay", Rc::new(|lua, engine, _| {
        query::charge_query(engine, crate::views::cost::MOUSE_READ + crate::views::cost::MOUSE_UNIT_RAY);
        let (origin, direction) = unit_ray(engine);
        let ray = lune::Ray::from(dom::Ray::new(dom::Vector3::new(origin.x, origin.y, origin.z), dom::Vector3::new(direction.x, direction.y, direction.z)));
        Ok(LuaValue::UserData(lune_roblox::datatypes::create::ray(lua, ray)?))
    })));
    members.push(("Origin", Rc::new(|lua, engine, _| {
        query::charge_query(engine, crate::views::cost::MOUSE_READ + crate::views::cost::MOUSE_ORIGIN);
        let (origin, direction) = unit_ray(engine);
        Ok(cframe_value(lua, engine, &aimed(origin, direction))?)
    })));
    // Icon is a plain property, read at what a client spends on it
    let icon = engine.reflection.name_id("Icon");
    members.push(("Icon", Rc::new(move |lua, engine, id| {
        query::charge_query(engine, crate::views::cost::MOUSE_READ + crate::views::cost::MOUSE_ICON);
        let value = icon.and_then(|name| engine.state.borrow().dom.raw_get(id, name).cloned());
        Ok(match value {
            Some(value) => convert::to_lua(lua, engine, &value)?,
            None => LuaValue::Nil,
        })
    })));
    let hit: GetterFn = Rc::new(move |lua, engine, id| {
        let (origin, direction) = unit_ray(engine);
        let mut frame = aimed(origin, direction);
        frame.translation = pointed(engine, filter, id, origin, direction, crate::views::cost::MOUSE_FRAME).0.into();
        Ok(cframe_value(lua, engine, &frame)?)
    });
    members.push(("Hit", hit.clone()));
    members.push(("hit", hit));
    let target: GetterFn = Rc::new(move |lua, engine, id| {
        let (origin, direction) = unit_ray(engine);
        match pointed(engine, filter, id, origin, direction, 0.0).1 {
            Some((part, _)) => Ok(instance_value(lua, engine, part)?),
            None => Ok(LuaValue::Nil),
        }
    });
    members.push(("Target", target.clone()));
    members.push(("target", target));
    members.push(("TargetSurface", Rc::new(move |lua, engine, id| {
        let (origin, direction) = unit_ray(engine);
        let item = match pointed(engine, filter, id, origin, direction, 0.0).1 {
            Some((_, local)) => normal_id.and_then(|_| engine.reflection.enum_item("NormalId", surface(local))),
            None => right,
        };
        match item {
            Some(item) => Ok(enum_item_value(lua, engine, item)?),
            None => Ok(LuaValue::Nil),
        }
    })));
    let mut behaviors = engine.behaviors.borrow_mut();
    for (member, getter) in members {
        if let Some(name) = engine.reflection.name_id(member) {
            behaviors.add_getter(mouse_class, name, getter);
        }
    }
}
