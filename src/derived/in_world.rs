//! What the crate `world` has of `derived`, which itself is in `engine`

use super::*;
use rbx_dom_weak::types as dom;
use rbx_dom_weak::types::Variant;
use std::rc::Rc;

/// A BrickColor's Color as BrickColor.Color reads it, n * (1 / 255) a channel
#[doc(hidden)]
pub fn shown_brick_color(value: &Value) -> Option<dom::Color3> {
    let Value::Dom(variant) = value else { return None };
    let Variant::BrickColor(brick) = &**variant else { return None };
    Some(lune_roblox::datatypes::types::Color3::from(lune_roblox::datatypes::types::BrickColor::from(*brick)).into())
}

#[doc(hidden)]
pub fn raw_set(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, name: NameId, value: Value) {
    core::raw_set(state, reflection, hooks, id, name, value);
}

#[doc(hidden)]
pub fn color_view(wrapper: &mut DeriveWrapper, class_name: &str, name: &str, source: &str, reflection: &Reflection, nearest: fn(Option<&Value>) -> Value) {
    let read: ReadFn = Rc::new(nearest);
    let source_id = reflection.name_id(source);
    // (a part's Color holds n / 255; a GUI object's Color3 takes the BrickColor's Color as it reads: a reset of BorderColor leaves
    // BorderColor3 at 0.105882362, not 27 / 255's 0.105882354; Studio 0.751, a client and a server:
    // tools/parity/probes/reset_views.luau)
    let color3 = if class_name == "BasePart" { brick_color3 } else { shown_brick_color };
    let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
        if let (Some(color), Some(source)) = (color3(&value), source_id) {
            raw_set(state, reflection, hooks, id, source, Value::Color3(color));
        }
    });
    (wrapper.derive)(wrapper.views, class_name, name, source, ViewEvents::EveryBefore, read, write);
}
