//! What the crate `kinds` has of `loopback::wire`, which itself is in `motion`

use super::*;
use crate::dom::in_base::InstanceId;
use crate::value::Value;
use lune_roblox::datatypes::types as lune;
use std::rc::Rc;

/// A sent value.
#[derive(Clone, Debug)]
pub enum Wire {
    Nil,
    Bool(bool),
    Number(f64),
    Vector([f32; 3]),
    String(Str),
    Buffer(Rc<[u8]>),
    /// The sender's instance: the receiver's copy of it, or nil
    Instance(InstanceId),
    /// An InstanceHandle of the sender's instance, or of none: a handle of the receiver's copy, or of none
    Handle(Option<InstanceId>),
    /// A datatype or EnumItem (never `Value::Lua`)
    Value(Value),
    Random(crate::lua::types::RandomState),
    TweenInfo { time: f64, style: crate::reflection::EnumItemId, direction: crate::reflection::EnumItemId, repeats: f64, reverses: bool, delay: f64 },
    DateTime(f64),
    User(crate::lua::users::LUser),
    ColorKeypoint(lune::ColorSequenceKeypoint),
    NumberKeypoint(lune::NumberSequenceKeypoint),
    /// A prelude proxy datatype (Faces, Axes, PathWaypoint, SecurityCapabilities) as its typeof and fields, which the receiver's
    /// prelude makes it again from (lua/prelude.luau `ProxyFields`, `ProxyFromFields`)
    Proxy { kind: Box<str>, fields: Box<[Wire]> },
    Table(Rc<[(Key, Wire)]>),
    /// A table of numbers alone, one after another from index 1 (an array of numbers is the largest thing a script sends): 8 bytes
    /// a number instead of a whole entry each
    Numbers(Rc<[f64]>),
}

#[derive(Clone, Debug)]
pub enum Key {
    Index(u32),
    Name(Str),
}
