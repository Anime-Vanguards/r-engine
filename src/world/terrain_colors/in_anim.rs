//! The `world::terrain_colors` operations compiled in `r-engine-world`.

use super::*;
use crate::views::instance as core;
use crate::views::lua::none;
use crate::views::lua::values;
use crate::views::services::in_engine::MethodFn;
use crate::views::value::Str;
use rbx_dom_weak::types::Color3;
use rbx_dom_weak::types::Color3uint8;
use std::rc::Rc;

pub fn install(engine: &Rc<Engine>) {
    let (Some(terrain), Some(colors)) = (engine.reflection.class_id("Terrain"), Colors::of(engine)) else { return };
    let colors = Rc::new(colors);
    let get: MethodFn = {
        let colors = colors.clone();
        Rc::new(move |lua, engine, id, args| {
            let material = colors.material(lua, engine, args)?;
            let color = read(engine, id, colors.property).get_color(material);
            Ok(values([convert::to_lua(lua, engine, &Value::Color3(Color3::from(color)))?]))
        })
    };
    let set: MethodFn = Rc::new(move |lua, engine, id, args| {
        let material = colors.material(lua, engine, args)?;
        let color = color(args)?;
        let mut all = read(engine, id, colors.property);
        all.set_color(material, Color3uint8::new(byte(color.r), byte(color.g), byte(color.b)));
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        core::raw_set_unsignalled(&mut state, &engine.reflection, &hooks, id, colors.property, Value::String(Str::new(&all.encode())));
        Ok(none())
    });
    let mut behaviors = engine.behaviors.borrow_mut();
    for (member, function) in [("GetMaterialColor", get), ("SetMaterialColor", set)] {
        if let Some(name) = engine.reflection.name_id(member) {
            behaviors.add_method(terrain, name, function);
        }
    }
}
