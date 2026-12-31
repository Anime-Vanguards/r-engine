//! Property and attribute values held by the engine (no Luau conversion here: see
//! `engine::lua::convert`). The datatypes layout and export read natively are typed variants over
//! rbx-dom's structs (the same single-precision fields Lune's userdata carry); rarer datatypes
//! are kept as rbx-dom variants, and any other script value (tables, functions, other userdata)
//! as a Luau reference. Port of the value side of `runtime/engine/datatypes.luau`.

use std::rc::Rc;

pub use r_engine_base::value::{ContentValue, FontValue, NAME_LIMIT, Str, TextMap, TextSet, TweenInfoValue, attribute_bytes, cut_name, text_default};
use r_engine_base::value::{self as data, Decoded};

use rbx_dom_weak::types::{self as dom, Variant};

use super::{
    dom::InstanceId,
    reflection::{EnumItemId, RawDefault, Reflection, ScriptType},
};

/// A stored property / attribute value.
#[derive(Clone, Debug)]
pub enum Value {
    Nil,
    Bool(bool),
    Number(f64),
    String(Str),
    EnumItem(EnumItemId),
    Instance(InstanceId),
    /// The InstanceHandle of no instance (`InstanceHandle.new(nil)`) an attribute holds: a read gives a handle of none
    /// (lua/types.rs LInstanceHandle), unlike nil, which removes the attribute
    NoInstance,
    UDim(dom::UDim),
    UDim2(dom::UDim2),
    Vector2(dom::Vector2),
    Vector3(dom::Vector3),
    Color3(dom::Color3),
    Rect(dom::Rect),
    NumberRange(dom::NumberRange),
    NumberSequence(Rc<dom::NumberSequence>),
    ColorSequence(Rc<dom::ColorSequence>),
    Font(Rc<FontValue>),
    Content(Rc<ContentValue>),
    /// A TweenInfo, as an attribute holds it (boxed: it is 40 bytes)
    TweenInfo(Rc<TweenInfoValue>),
    /// Other rbx-dom datatypes (CFrame, BrickColor, Ray, Faces, ...), shown as Lune userdata
    Dom(Rc<Variant>),
    /// Any other script value (tables, functions, threads, other userdata); boxed, so a Value is 24
    /// bytes and not 40 (every stored property and attribute is one)
    Lua(Box<crate::luau::Value>),
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(size_of::<Value>() == 24);

impl Default for Value {
    fn default() -> Self {
        Value::Nil
    }
}

impl Value {
    #[inline]
    pub fn is_nil(&self) -> bool {
        matches!(self, Value::Nil)
    }

    /// The instances this value references (instance values, Content objects): what keeps them
    /// from being collected (lua::raw::collect).
    #[inline]
    pub fn visit_instances(&self, visit: &mut dyn FnMut(InstanceId)) {
        // (references_instance: the same values)
        match self {
            Value::Instance(id) => visit(*id),
            Value::Content(content) => {
                if let ContentValue::Object(id) = **content {
                    visit(id);
                }
            }
            _ => {}
        }
    }

    /// Whether [`Value::visit_instances`] visits anything.
    #[inline]
    pub fn references_instance(&self) -> bool {
        match self {
            Value::Instance(_) => true,
            Value::Content(content) => matches!(**content, ContentValue::Object(_)),
            _ => false,
        }
    }

    #[inline]
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }

    #[inline]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    #[inline]
    pub fn as_str(&self) -> Option<&Str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    #[inline]
    pub fn as_enum(&self) -> Option<EnumItemId> {
        match self {
            Value::EnumItem(item) => Some(*item),
            _ => None,
        }
    }

    #[inline]
    pub fn as_instance(&self) -> Option<InstanceId> {
        match self {
            Value::Instance(id) => Some(*id),
            _ => None,
        }
    }

    #[inline]
    pub fn as_udim2(&self) -> Option<dom::UDim2> {
        match self {
            Value::UDim2(v) => Some(*v),
            _ => None,
        }
    }

    #[inline]
    pub fn as_udim(&self) -> Option<dom::UDim> {
        match self {
            Value::UDim(v) => Some(*v),
            _ => None,
        }
    }

    #[inline]
    pub fn as_vector2(&self) -> Option<dom::Vector2> {
        match self {
            Value::Vector2(v) => Some(*v),
            _ => None,
        }
    }

    #[inline]
    pub fn as_color3(&self) -> Option<dom::Color3> {
        match self {
            Value::Color3(v) => Some(*v),
            _ => None,
        }
    }

    #[inline]
    pub fn as_rect(&self) -> Option<dom::Rect> {
        match self {
            Value::Rect(v) => Some(*v),
            _ => None,
        }
    }

    /// Luau `==` as Roblox compares old and new values to decide whether a write changed anything
    /// (userdata by value through their `__eq`, interned enums and instances by identity, tables by
    /// reference). A NaN is never the same: writing NaN over NaN fires Changed again, for a property,
    /// a NumberValue and an attribute alike (measured in a playing client, Studio 0.744:
    /// tools/parity/probes/changed.luau).
    pub fn same(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Nil, Value::Nil) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number(a), Value::Number(b)) => a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::EnumItem(a), Value::EnumItem(b)) => a == b,
            (Value::Instance(a), Value::Instance(b)) => a == b,
            (Value::NoInstance, Value::NoInstance) => true,
            (Value::UDim(a), Value::UDim(b)) => a == b,
            (Value::UDim2(a), Value::UDim2(b)) => a == b,
            (Value::Vector2(a), Value::Vector2(b)) => a == b,
            (Value::Vector3(a), Value::Vector3(b)) => a == b,
            (Value::Color3(a), Value::Color3(b)) => a == b,
            (Value::Rect(a), Value::Rect(b)) => a == b,
            (Value::NumberRange(a), Value::NumberRange(b)) => a == b,
            (Value::NumberSequence(a), Value::NumberSequence(b)) => a == b,
            (Value::ColorSequence(a), Value::ColorSequence(b)) => a == b,
            (Value::Font(a), Value::Font(b)) => a == b,
            (Value::Content(a), Value::Content(b)) => a == b,
            (Value::TweenInfo(a), Value::TweenInfo(b)) => a == b,
            (Value::Dom(a), Value::Dom(b)) => a == b,
            (Value::Lua(a), Value::Lua(b)) => a == b,
            _ => false,
        }
    }
}

#[inline]
fn stored(value: Decoded) -> Value {
    match value {
        Decoded::Bool(v) => Value::Bool(v),
        Decoded::Number(v) => Value::Number(v),
        Decoded::String(v) => Value::String(v),
        Decoded::EnumItem(v) => Value::EnumItem(v),
        Decoded::UDim(v) => Value::UDim(v),
        Decoded::UDim2(v) => Value::UDim2(v),
        Decoded::Vector2(v) => Value::Vector2(v),
        Decoded::Vector3(v) => Value::Vector3(v),
        Decoded::Color3(v) => Value::Color3(v),
        Decoded::Rect(v) => Value::Rect(v),
        Decoded::NumberRange(v) => Value::NumberRange(v),
        Decoded::NumberSequence(v) => Value::NumberSequence(v),
        Decoded::ColorSequence(v) => Value::ColorSequence(v),
        Decoded::Font(v) => Value::Font(v),
        Decoded::Content(v) => Value::Content(v),
        Decoded::Dom(v) => Value::Dom(v),
    }
}

pub fn decode_json(reflection: &Reflection, value: &serde_json::Value) -> Option<Value> {
    data::decode_json(reflection.metadata(), value).map(stored)
}

/// A snapshot property or Lune default as the engine stores it.
pub fn from_dom(reflection: &Reflection, value: &Variant) -> Option<Value> {
    data::from_dom(reflection.metadata(), value).map(stored)
}

/// A recorded default as a value.
pub fn decode_default(reflection: &Reflection, raw: &RawDefault) -> Option<Value> {
    data::decode_default(reflection.metadata(), raw).map(stored)
}

/// Default value of a property type with no recorded default.
pub fn zero_value(reflection: &Reflection, script_type: ScriptType, script_type_name: &str, enum_type: Option<u32>) -> Option<Value> {
    data::zero_value(reflection.metadata(), script_type, script_type_name, enum_type).map(stored)
}

impl crate::reflection::PropertyValue for Value {
    #[inline]
    fn refused_by(&self, property: &crate::reflection::PropertyInfo) -> bool {
        use crate::reflection::{Limits, Refuses};
        let any = |numbers: &[f32]| property.refuses != Refuses::Nothing && numbers.iter().any(|&number| property.refuses.passes_over(number as f64));
        match self {
            Value::Number(number) => property.refuses.passes_over(*number),
            Value::Vector3(v) => {
                let square = v.x * v.x + v.y * v.y + v.z * v.z;
                any(&[v.x, v.y, v.z])
                    || match property.limits {
                        Limits::Unit(least) => square < least,
                        Limits::UnitTwice => square < f32::MIN_POSITIVE,
                        _ => false,
                    }
            }
            Value::NumberRange(range) => any(&[range.min, range.max]),
            _ => false,
        }
    }
}
