//! What a loopback batch is while it crosses from one side's thread to the other's: the same messages, each shared value
//! (an `Rc` the sender's engine holds) copied into a form another thread can own, and made again on the receiver's side
//! when the batch is taken. A value made again is equal to the one sent, field for field; nothing either side's scripts
//! can see changes (the stepping that uses this: `R_ENGINE_LOOPBACK_THREADS`, mod.rs).
//!
//! A script value (`Value::Lua`) is never sent (replicate.rs sends only stored property and attribute values, and a remote's
//! arguments are captured as [`Wire`] values): one met here is a fault of the sender, kept as nil.

use std::sync::Arc;

use rbx_dom_weak::types::{self as dom, Variant};

use super::wire::{Key, Wire};
use crate::{
    InstanceId,
    reflection::EnumItemId,
    value::{ContentValue, FontValue, Str, TweenInfoValue, Value},
};


/// A [`Str`] another thread can own
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct SStr(#[doc(hidden)] pub Arc<[u8]>);

impl SStr {
    pub fn of(text: &Str) -> Self {
        SStr(Arc::from(text.as_bytes()))
    }

    pub fn made(&self) -> Str {
        Str::new(&self.0)
    }
}

/// A [`Value`] another thread can own (no script value: the module's notes)
#[derive(Clone, Debug)]
#[doc(hidden)]
pub enum SValue {
    Nil,
    Bool(bool),
    Number(f64),
    String(SStr),
    EnumItem(EnumItemId),
    Instance(InstanceId),
    NoInstance,
    UDim(dom::UDim),
    UDim2(dom::UDim2),
    Vector2(dom::Vector2),
    Vector3(dom::Vector3),
    Color3(dom::Color3),
    Rect(dom::Rect),
    NumberRange(dom::NumberRange),
    NumberSequence(Arc<dom::NumberSequence>),
    ColorSequence(Arc<dom::ColorSequence>),
    Font { family: SStr, weight: EnumItemId, style: EnumItemId },
    Content(SContent),
    TweenInfo(TweenInfoValue),
    Dom(Arc<Variant>),
}

/// A [`ContentValue`] another thread can own
#[derive(Clone, Debug)]
#[doc(hidden)]
pub enum SContent {
    None,
    Uri(SStr),
    Object(InstanceId),
    Opaque(u64, SStr),
}

impl SValue {
    pub fn of(value: &Value) -> Self {
        match value {
            Value::Nil | Value::Lua(_) => SValue::Nil,
            Value::Bool(v) => SValue::Bool(*v),
            Value::Number(v) => SValue::Number(*v),
            Value::String(v) => SValue::String(SStr::of(v)),
            Value::EnumItem(v) => SValue::EnumItem(*v),
            Value::Instance(v) => SValue::Instance(*v),
            Value::NoInstance => SValue::NoInstance,
            Value::UDim(v) => SValue::UDim(*v),
            Value::UDim2(v) => SValue::UDim2(*v),
            Value::Vector2(v) => SValue::Vector2(*v),
            Value::Vector3(v) => SValue::Vector3(*v),
            Value::Color3(v) => SValue::Color3(*v),
            Value::Rect(v) => SValue::Rect(*v),
            Value::NumberRange(v) => SValue::NumberRange(*v),
            Value::NumberSequence(v) => SValue::NumberSequence(Arc::new((**v).clone())),
            Value::ColorSequence(v) => SValue::ColorSequence(Arc::new((**v).clone())),
            Value::Font(v) => SValue::Font { family: SStr::of(&v.family), weight: v.weight, style: v.style },
            Value::Content(v) => SValue::Content(match &**v {
                ContentValue::None => SContent::None,
                ContentValue::Uri(uri) => SContent::Uri(SStr::of(uri)),
                ContentValue::Object(id) => SContent::Object(*id),
                ContentValue::Opaque(serial, file) => SContent::Opaque(*serial, SStr::of(file)),
            }),
            Value::TweenInfo(v) => SValue::TweenInfo((**v).clone()),
            Value::Dom(v) => SValue::Dom(Arc::new((**v).clone())),
        }
    }

    pub fn made(&self) -> Value {
        use std::rc::Rc;
        match self {
            SValue::Nil => Value::Nil,
            SValue::Bool(v) => Value::Bool(*v),
            SValue::Number(v) => Value::Number(*v),
            SValue::String(v) => Value::String(v.made()),
            SValue::EnumItem(v) => Value::EnumItem(*v),
            SValue::Instance(v) => Value::Instance(*v),
            SValue::NoInstance => Value::NoInstance,
            SValue::UDim(v) => Value::UDim(*v),
            SValue::UDim2(v) => Value::UDim2(*v),
            SValue::Vector2(v) => Value::Vector2(*v),
            SValue::Vector3(v) => Value::Vector3(*v),
            SValue::Color3(v) => Value::Color3(*v),
            SValue::Rect(v) => Value::Rect(*v),
            SValue::NumberRange(v) => Value::NumberRange(*v),
            SValue::NumberSequence(v) => Value::NumberSequence(Rc::new((**v).clone())),
            SValue::ColorSequence(v) => Value::ColorSequence(Rc::new((**v).clone())),
            SValue::Font { family, weight, style } => Value::Font(Rc::new(FontValue { family: family.made(), weight: *weight, style: *style })),
            SValue::Content(v) => Value::Content(Rc::new(match v {
                SContent::None => ContentValue::None,
                SContent::Uri(uri) => ContentValue::Uri(uri.made()),
                SContent::Object(id) => ContentValue::Object(*id),
                SContent::Opaque(serial, file) => ContentValue::Opaque(*serial, file.made()),
            })),
            SValue::TweenInfo(v) => Value::TweenInfo(Rc::new(v.clone())),
            SValue::Dom(v) => Value::Dom(Rc::new((**v).clone())),
        }
    }
}

/// A [`Wire`] value another thread can own
#[derive(Clone, Debug)]
#[doc(hidden)]
pub enum SWire {
    Nil,
    Bool(bool),
    Number(f64),
    Vector([f32; 3]),
    String(SStr),
    Buffer(Arc<[u8]>),
    Instance(InstanceId),
    Handle(Option<InstanceId>),
    Value(SValue),
    Random(crate::lua::types::RandomState),
    TweenInfo { time: f64, style: EnumItemId, direction: EnumItemId, repeats: f64, reverses: bool, delay: f64 },
    DateTime(f64),
    User(crate::lua::users::LUser),
    ColorKeypoint(lune_roblox::datatypes::types::ColorSequenceKeypoint),
    NumberKeypoint(lune_roblox::datatypes::types::NumberSequenceKeypoint),
    Proxy { kind: Box<str>, fields: Box<[SWire]> },
    Table(Arc<[(SKey, SWire)]>),
    Numbers(Arc<[f64]>),
}

/// A [`Key`] another thread can own
#[derive(Clone, Debug)]
#[doc(hidden)]
pub enum SKey {
    Index(u32),
    Name(SStr),
}

impl SWire {
    pub fn of(wire: &Wire) -> Self {
        match wire {
            Wire::Nil => SWire::Nil,
            Wire::Bool(v) => SWire::Bool(*v),
            Wire::Number(v) => SWire::Number(*v),
            Wire::Vector(v) => SWire::Vector(*v),
            Wire::String(v) => SWire::String(SStr::of(v)),
            Wire::Buffer(v) => SWire::Buffer(Arc::from(&**v)),
            Wire::Instance(v) => SWire::Instance(*v),
            Wire::Handle(v) => SWire::Handle(*v),
            Wire::Value(v) => SWire::Value(SValue::of(v)),
            Wire::Random(v) => SWire::Random(*v),
            Wire::TweenInfo { time, style, direction, repeats, reverses, delay } => SWire::TweenInfo {
                time: *time, style: *style, direction: *direction, repeats: *repeats, reverses: *reverses, delay: *delay,
            },
            Wire::DateTime(v) => SWire::DateTime(*v),
            Wire::User(v) => SWire::User(*v),
            Wire::ColorKeypoint(v) => SWire::ColorKeypoint(*v),
            Wire::NumberKeypoint(v) => SWire::NumberKeypoint(*v),
            Wire::Proxy { kind, fields } => SWire::Proxy { kind: kind.clone(), fields: fields.iter().map(SWire::of).collect() },
            Wire::Numbers(numbers) => SWire::Numbers(Arc::from(&**numbers)),
            Wire::Table(entries) => SWire::Table(entries.iter().map(|(key, value)| (SKey::of(key), SWire::of(value))).collect()),
        }
    }

    pub fn made(&self) -> Wire {
        use std::rc::Rc;
        match self {
            SWire::Nil => Wire::Nil,
            SWire::Bool(v) => Wire::Bool(*v),
            SWire::Number(v) => Wire::Number(*v),
            SWire::Vector(v) => Wire::Vector(*v),
            SWire::String(v) => Wire::String(v.made()),
            SWire::Buffer(v) => Wire::Buffer(Rc::from(&**v)),
            SWire::Instance(v) => Wire::Instance(*v),
            SWire::Handle(v) => Wire::Handle(*v),
            SWire::Value(v) => Wire::Value(v.made()),
            SWire::Random(v) => Wire::Random(*v),
            SWire::TweenInfo { time, style, direction, repeats, reverses, delay } => Wire::TweenInfo {
                time: *time, style: *style, direction: *direction, repeats: *repeats, reverses: *reverses, delay: *delay,
            },
            SWire::DateTime(v) => Wire::DateTime(*v),
            SWire::User(v) => Wire::User(*v),
            SWire::ColorKeypoint(v) => Wire::ColorKeypoint(*v),
            SWire::NumberKeypoint(v) => Wire::NumberKeypoint(*v),
            SWire::Proxy { kind, fields } => Wire::Proxy { kind: kind.clone(), fields: fields.iter().map(SWire::made).collect() },
            SWire::Numbers(numbers) => Wire::Numbers(Rc::from(&**numbers)),
            SWire::Table(entries) => Wire::Table(entries.iter().map(|(key, value)| (key.made(), value.made())).collect()),
        }
    }
}

impl SKey {
    fn of(key: &Key) -> Self {
        match key {
            Key::Index(index) => SKey::Index(*index),
            Key::Name(name) => SKey::Name(SStr::of(name)),
        }
    }

    fn made(&self) -> Key {
        match self {
            SKey::Index(index) => Key::Index(*index),
            SKey::Name(name) => Key::Name(name.made()),
        }
    }
}

/// A [`crate::dom::ScriptSource`] another thread can own
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct SSource {
    source: Option<Arc<[u8]>>,
    pinned_source: Option<Arc<[u8]>>,
    pinned_file: Option<Arc<crate::files::FileText>>,
    pinned_hash: Option<u64>,
    source_path: Option<Arc<str>>,
    stand_in: Option<Arc<str>>,
}

impl SSource {
    #[doc(hidden)]
    pub fn of(source: &crate::dom::ScriptSource) -> Self {
        SSource {
            source: source.source.as_deref().map(Arc::from),
            pinned_source: source.pinned_source.clone(),
            pinned_file: source.pinned_file.clone(),
            pinned_hash: source.pinned_hash,
            source_path: source.source_path.as_deref().map(Arc::from),
            stand_in: source.stand_in.as_deref().map(Arc::from),
        }
    }

    #[doc(hidden)]
    pub fn made(&self) -> crate::dom::ScriptSource {
        use std::rc::Rc;
        crate::dom::ScriptSource {
            source: self.source.as_deref().map(Rc::from),
            pinned_source: self.pinned_source.clone(),
            pinned_file: self.pinned_file.clone(),
            pinned_hash: self.pinned_hash,
            source_path: self.source_path.as_deref().map(Rc::from),
            stand_in: self.stand_in.as_deref().map(Rc::from),
        }
    }
}

impl STrack {
    #[doc(hidden)]
    pub fn of(track: &crate::animation::TrackMsg) -> Self {
        STrack { animator: track.animator, asset: SStr::of(&track.asset), op: track.op.clone(), except: track.except }
    }

    #[doc(hidden)]
    pub fn made(&self) -> crate::animation::TrackMsg {
        crate::animation::TrackMsg { animator: self.animator, asset: self.asset.made(), op: self.op.clone(), except: self.except }
    }
}

/// A [`crate::animation::TrackMsg`] another thread can own
#[derive(Clone)]
#[doc(hidden)]
pub struct STrack {
    #[doc(hidden)]
    pub animator: InstanceId,
    #[doc(hidden)]
    pub asset: SStr,
    #[doc(hidden)]
    pub op: crate::animation::TrackOp,
    #[doc(hidden)]
    pub except: Option<InstanceId>,
}
