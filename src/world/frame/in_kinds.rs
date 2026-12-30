//! What the crate `kinds` has of `world::frame`, which itself is in `world`

use super::*;
use glam::Affine3A;
use glam::Mat3;
use glam::Vec3;
use rbx_dom_weak::types as dom;
use rbx_dom_weak::types::Variant;
use std::rc::Rc;

#[inline]
pub fn to_affine(cframe: &dom::CFrame) -> Affine3A {
    let o = &cframe.orientation;
    // rbx-dom's Matrix3 holds rows
    let matrix = Mat3::from_cols(Vec3::new(o.x.x, o.y.x, o.z.x), Vec3::new(o.x.y, o.y.y, o.z.y), Vec3::new(o.x.z, o.y.z, o.z.z));
    Affine3A::from_mat3_translation(matrix, Vec3::new(cframe.position.x, cframe.position.y, cframe.position.z))
}

/// A CFrame value as a transform (None for anything else).
#[inline]
pub fn cframe_of(value: &Value) -> Option<Affine3A> {
    match value {
        Value::Dom(variant) => match &**variant {
            Variant::CFrame(cframe) => Some(to_affine(cframe)),
            _ => None,
        },
        _ => None,
    }
}

/// A stored CFrame property value as a transform (identity for nil or another type).
#[inline]
pub fn affine_of(value: Option<&Value>) -> Affine3A {
    match value {
        Some(Value::Dom(variant)) => match &**variant {
            Variant::CFrame(cframe) => to_affine(cframe),
            Variant::OptionalCFrame(Some(cframe)) => to_affine(cframe),
            _ => Affine3A::IDENTITY,
        },
        _ => Affine3A::IDENTITY,
    }
}

pub fn cframe_value(transform: &Affine3A) -> Value {
    Value::Dom(Rc::new(Variant::CFrame(from_affine(transform))))
}

pub fn vector_of(value: &Value) -> Option<Vec3> {
    match value {
        Value::Vector3(v) => Some(Vec3::new(v.x, v.y, v.z)),
        _ => None,
    }
}
