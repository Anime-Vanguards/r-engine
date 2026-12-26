//! What the crate `anim` has of `world::part_sensor`, which itself is in `world`

use super::*;
use crate::lua::convert;
use crate::services::in_engine::getter;
use std::rc::Rc;

#[doc(hidden)]
pub fn install(engine: &Rc<Engine>) -> Option<Rc<Names>> {
    let names = Rc::new(Names::new(&engine.reflection)?);
    let sensor = names.sensor;
    {
        let mut behaviors = engine.behaviors.borrow_mut();
        for output in names.outputs() {
            let names = names.clone();
            behaviors.add_getter(sensor, output, getter(move |lua, engine, id| {
                on_read(engine, &names, id);
                let value = engine.state.borrow().dom.raw_get(id, output).cloned().unwrap_or(Value::Nil);
                Ok(convert::to_lua(lua, engine, &value)?)
            }));
        }
    }
    engine.state.borrow_mut().dom.count_of_class(sensor);
    // "Fires when one of the sensor's output properties changes value."
    let changed = names.changed;
    engine.hooks.borrow_mut().add_non_motion_hook(&names.outputs(), Box::new(move |state, id, _| {
        if state.dom.get(id).is_some_and(|object| object.class == sensor) { crate::instance::fire_event(state, id, changed, Vec::new()); }
    }));
    Some(names)
}
