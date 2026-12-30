//! What the crate `engine` has of `record`, which itself is in `record`

use super::*;
use rbx_dom_weak::types as dom;
use rbx_dom_weak::types::Variant;

#[doc(hidden)]
pub fn attribute_variant(engine: &Engine, value: &Value) -> Option<Variant> {
    Some(match value {
        Value::Bool(b) => Variant::Bool(*b),
        Value::Number(n) => Variant::Float64(*n),
        Value::String(s) => Variant::String(s.to_str_lossy().into_owned()),
        Value::Vector3(v) => Variant::Vector3(*v),
        Value::Vector2(v) => Variant::Vector2(*v),
        Value::Color3(c) => Variant::Color3(*c),
        Value::UDim(u) => Variant::UDim(*u),
        Value::UDim2(u) => Variant::UDim2(*u),
        Value::Rect(r) => Variant::Rect(*r),
        Value::NumberRange(r) => Variant::NumberRange(*r),
        Value::NumberSequence(s) => Variant::NumberSequence((**s).clone()),
        Value::ColorSequence(s) => Variant::ColorSequence((**s).clone()),
        Value::EnumItem(item) => Variant::EnumItem(dom::EnumItem {
            ty: engine.reflection.enum_item_type_name(*item).into(),
            value: engine.reflection.enum_item_info(*item).value as u32,
        }),
        Value::Dom(v) => (**v).clone(),
        _ => return None,
    })
}

/// A run samples its selected world on frame zero and after each step.
#[doc(hidden)]
pub trait FrameSampler {
    fn sample(&self, engine: &std::rc::Rc<Engine>, frame: u32);
}
