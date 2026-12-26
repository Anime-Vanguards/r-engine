//! What the crate `services` has of `derived`, which itself is in `services`

use super::*;
use rbx_dom_weak::types as dom;
use std::rc::Rc;
use super::super::instance as core;

/// Methods of `DescriptionParts` that need what only this crate and those above it have
pub(crate) trait DescriptionPartsInServices: ::core::marker::Sized {
    fn install(self: &Rc<Self>, engine: &Rc<Engine>);
}

impl DescriptionPartsInServices for DescriptionParts {
    fn install(self: &Rc<Self>, engine: &Rc<Engine>) {
        let mut behaviors = engine.behaviors.borrow_mut();
        for &(kind, names) in &self.parts {
            for (name, source) in names.into_iter().zip(self.fields) {
                let parts = self.clone();
                behaviors.add_getter(self.parent, name, Rc::new(move |lua, engine, id| {
                    crate::lua::instance::materialize(engine, id);
                    let child = parts.find(&engine.state.borrow(), id, kind);
                    let (object, property) = child.map_or((id, name), |x| (x, source));
                    crate::lua::instance::read_property(lua, engine, object, property)
                }));
                let parts = self.clone();
                let Some(info) = engine.reflection.class_property(self.parent, name).cloned() else { continue };
                behaviors.add_setter(self.parent, name, Rc::new(move |lua, engine, id, value| {
                    let value = convert::coerce(lua, engine, &info, &value)?;
                    crate::lua::instance::materialize(engine, id);
                    let mut state = engine.state.borrow_mut();
                    let r = &engine.reflection;
                    let hooks = engine.hooks.borrow();
                    if let Some(child) = parts.find(&state, id, kind) {
                        core::raw_set(&mut state, r, &hooks, child, source, value);
                    } else {
                        let child = core::create(&mut state, r, parts.child);
                        core::raw_set_silent(&mut state, r, child, parts.kind, Value::EnumItem(kind));
                        for (legacy, key) in names.into_iter().zip(parts.fields) {
                            if let Some(old) = state.dom.at(id).stored(legacy).cloned() {
                                core::raw_set_silent(&mut state, r, child, key, old);
                            }
                        }
                        core::raw_set_silent(&mut state, r, child, source, value);
                        core::set_parent(&mut state, r, &hooks, child, Some(id)).map_err(crate::lua::Flow::Error)?;
                    }
                    Ok(())
                }));
            }
        }
        let parts = self.clone();
        let r = engine.reflection.clone();
        engine.hooks.borrow_mut().add_non_motion_hook(&[self.kind, self.fields[0], self.fields[1]], Box::new(move |state, id, name| {
            let child = state.dom.at(id);
            if child.class == parts.child && let Some(parent) = child.parent {
                parts.notify(state, &r, id, parent, Some(name), false);
            }
        }));
    }
}
