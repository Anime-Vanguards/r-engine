//! What the crate `world` has of `derived`, which itself is in `services`

use super::*;
use crate::dom::in_base::InstanceId;
use crate::in_engine::Hooks;
use crate::in_engine::State;
use crate::reflection::Reflection;
use std::rc::Rc;
use super::super::instance as core;

#[doc(hidden)]
pub fn raw_set(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, name: NameId, value: Value) {
    core::raw_set(state, reflection, hooks, id, name, value);
}

#[doc(hidden)]
pub fn color_view(wrapper: &mut DeriveWrapper, class_name: &str, name: &str, source: &str, reflection: &Reflection, nearest: fn(Option<&Value>) -> Value) {
    let read: ReadFn = Rc::new(nearest);
    let source_id = reflection.name_id(source);
    let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
        if let (Some(color), Some(source)) = (brick_color3(&value), source_id) {
            raw_set(state, reflection, hooks, id, source, Value::Color3(color));
        }
    });
    (wrapper.derive)(wrapper.views, class_name, name, source, ViewEvents::Before, read, write);
}
