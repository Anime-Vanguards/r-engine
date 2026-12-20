//! The three blobs a model file keeps a style's tables in, and the engine keeps them in too (as Path2D keeps its points):
//! `StyleRule.PropertiesSerialize`, `StyleRule.PropertyTransitionsSerialize` and `StyleQuery.ConditionsSerialize`.
//!
//! Measured (Studio 0.747, a model file of style instances SerializationService wrote: tools/parity/expected's style probes and
//! the unit test's styles.rbxm): each blob is Roblox's attribute encoding.
//!
//! - A table ([`encode_table`]): a u32 count, then each entry, sorted by name's bytes: a u32 name length, the name, a type byte and
//!   the value. An empty table is four zero bytes. The types a client writes: 0x02 string (a Content's URI and a token are strings),
//!   0x03 bool, 0x06 double (every number, a whole one too), 0x09 UDim, 0x0A UDim2, 0x0E BrickColor, 0x0F Color3, 0x10 Vector2,
//!   0x11 Vector3, 0x14 CFrame, 0x15 EnumItem (the enum's name, then the item's value as a u32), 0x17 NumberSequence,
//!   0x19 ColorSequence, 0x1B NumberRange, 0x1C Rect, 0x21 Font; 0x04 int32 and 0x05 float32 read as numbers. And (Studio 0.751, an
//!   edit session's SerializationService: recording parity-edit/style_value_bytes/2026-12-20-064227-4a021c) 0x0B Ray (origin, then
//!   direction), 0x0C Faces and 0x0D Axes (their bits as a u32: Right 1, Top 2, Back 4, Left 8, Bottom 16, Front 32; X 1, Y 2, Z 4),
//!   0x12 Vector2int16, 0x13 Vector3int16, 0x1D PhysicalProperties (a byte 1, then density, friction, elasticity, their two weights and
//!   the acoustic absorption as f32), 0x1F Region3 and 0x20 Region3int16 (the low corner, then the high one), 0x24 TweenInfo (as a
//!   transition's) and 0x28 buffer (a u32 length, then its bytes), in a query's conditions as in a rule.
//! - The transitions ([`encode_transitions`]): a u16 version 2, a u32 count, then entries of type 0x24, a TweenInfo of 21 bytes
//!   ([`Transition`]). The rule's default transition is the entry named `*`. No transitions: `02 00 00 00 00 00`.
//!
//! An entry of a type the engine reads but cannot hold (an enum it does not know) is kept as its bytes and written back as read;
//! a type byte it does not know ends the table, as the length of such a value is unknown.

use rbx_dom_weak::types::{self as dom, Variant};

use crate::{
    Reflection,
    value::{ContentValue, FontValue, Str, TweenInfoValue, Value},
};

/// The name of a rule's default transition in [`encode_transitions`]
pub(crate) const DEFAULT_TRANSITION: &[u8] = b"*";

const STRING: u8 = 0x02;
const BOOL: u8 = 0x03;
const INT32: u8 = 0x04;
const FLOAT32: u8 = 0x05;
const DOUBLE: u8 = 0x06;
const UDIM: u8 = 0x09;
const UDIM2: u8 = 0x0A;
const RAY: u8 = 0x0B;
const FACES: u8 = 0x0C;
const AXES: u8 = 0x0D;
const BRICK_COLOR: u8 = 0x0E;
const COLOR3: u8 = 0x0F;
const VECTOR2: u8 = 0x10;
const VECTOR3: u8 = 0x11;
const VECTOR2INT16: u8 = 0x12;
const VECTOR3INT16: u8 = 0x13;
const CFRAME: u8 = 0x14;
const ENUM_ITEM: u8 = 0x15;
const NUMBER_SEQUENCE: u8 = 0x17;
const COLOR_SEQUENCE: u8 = 0x19;
const NUMBER_RANGE: u8 = 0x1B;
const RECT: u8 = 0x1C;
const PHYSICAL_PROPERTIES: u8 = 0x1D;
const REGION3: u8 = 0x1F;
const REGION3INT16: u8 = 0x20;
const FONT: u8 = 0x21;
const TWEEN_INFO: u8 = 0x24;
const BUFFER: u8 = 0x28;

/// The transitions' version
const TRANSITIONS_VERSION: u16 = 2;

/// A TweenInfo as a transition keeps it: f32 Time, f32 DelayTime, i32 RepeatCount, u32 EasingStyle, u32 EasingDirection (the enum
/// items' values) and a u8 Reverses, little endian.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Transition {
    pub time: f32,
    pub delay: f32,
    pub repeats: i32,
    pub style: u32,
    pub direction: u32,
    pub reverses: bool,
}

/// One entry's value: one the engine holds, or the bytes of one it does not (its type byte and the bytes after it)
#[derive(Clone, Debug)]
pub(crate) enum Held {
    Value(Value),
    Raw(u8, Box<[u8]>),
}

impl Held {
    /// A script's buffer as a blob keeps it: its length and bytes (no [`Value`] holds a buffer outside the Lua state)
    pub(crate) fn buffer(bytes: &[u8]) -> Held {
        let mut out = Writer(Vec::with_capacity(4 + bytes.len()));
        out.bytes(bytes);
        Held::Raw(BUFFER, out.0.into())
    }

    /// The bytes of a kept buffer, None for any other entry
    pub(crate) fn buffer_bytes(&self) -> Option<&[u8]> {
        match self {
            Held::Raw(BUFFER, bytes) => bytes.get(4..),
            _ => None,
        }
    }
}

/// A table's entries, sorted by name's bytes
pub(crate) type Table = Vec<(Str, Held)>;

/// A transitions blob's entries, sorted by name's bytes (`*` the default)
pub(crate) type Transitions = Vec<(Str, Transition)>;

/// Whether [`encode_table`] can write `value` (else a rule drops it with a warning: rules.rs)
pub(crate) fn holds(value: &Value) -> bool {
    match value {
        Value::Bool(_)
        | Value::Number(_)
        | Value::String(_)
        | Value::EnumItem(_)
        | Value::UDim(_)
        | Value::UDim2(_)
        | Value::Vector2(_)
        | Value::Vector3(_)
        | Value::Color3(_)
        | Value::Rect(_)
        | Value::NumberRange(_)
        | Value::NumberSequence(_)
        | Value::ColorSequence(_)
        | Value::Font(_)
        | Value::TweenInfo(_) => true,
        Value::Content(content) => matches!(**content, ContentValue::None | ContentValue::Uri(_)),
        Value::Dom(variant) => matches!(
            **variant,
            Variant::BrickColor(_)
                | Variant::CFrame(_)
                | Variant::Ray(_)
                | Variant::Faces(_)
                | Variant::Axes(_)
                | Variant::Vector2int16(_)
                | Variant::Vector3int16(_)
                | Variant::PhysicalProperties(dom::PhysicalProperties::Custom(_))
                | Variant::Region3(_)
                | Variant::Region3int16(_)
        ),
        _ => false,
    }
}

/// The entry named `name` of a sorted table, as an index or where it would go
pub(crate) fn find<T>(entries: &[(Str, T)], name: &[u8]) -> Result<usize, usize> {
    entries.binary_search_by(|(held, _)| held.as_bytes().cmp(name))
}

struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, value: u8) {
        self.0.push(value);
    }
    fn u16(&mut self, value: u16) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }
    fn u32(&mut self, value: u32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }
    fn i32(&mut self, value: i32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }
    fn i16(&mut self, value: i16) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }
    fn f32(&mut self, value: f32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }
    fn f64(&mut self, value: f64) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }
    fn bytes(&mut self, bytes: &[u8]) {
        self.u32(bytes.len() as u32);
        self.0.extend_from_slice(bytes);
    }
    fn vector2(&mut self, value: dom::Vector2) {
        self.f32(value.x);
        self.f32(value.y);
    }
    fn vector3(&mut self, value: dom::Vector3) {
        self.f32(value.x);
        self.f32(value.y);
        self.f32(value.z);
    }
    fn color3(&mut self, value: dom::Color3) {
        self.f32(value.r);
        self.f32(value.g);
        self.f32(value.b);
    }
    fn udim(&mut self, value: dom::UDim) {
        self.f32(value.scale);
        self.i32(value.offset);
    }

    fn vector3int16(&mut self, value: dom::Vector3int16) {
        self.i16(value.x);
        self.i16(value.y);
        self.i16(value.z);
    }
    fn tween_info(&mut self, info: &Transition) {
        self.f32(info.time);
        self.f32(info.delay);
        self.i32(info.repeats);
        self.u32(info.style);
        self.u32(info.direction);
        self.u8(info.reverses as u8);
    }

    /// A value's type byte and bytes; false (nothing written) for one [`holds`] refuses
    fn value(&mut self, reflection: &Reflection, value: &Value) -> bool {
        match value {
            Value::Bool(on) => {
                self.u8(BOOL);
                self.u8(*on as u8);
            }
            Value::Number(number) => {
                self.u8(DOUBLE);
                self.f64(*number);
            }
            Value::String(text) => {
                self.u8(STRING);
                self.bytes(text.as_bytes());
            }
            Value::Content(content) => match &**content {
                ContentValue::None => {
                    self.u8(STRING);
                    self.bytes(b"");
                }
                ContentValue::Uri(uri) => {
                    self.u8(STRING);
                    self.bytes(uri.as_bytes());
                }
                _ => return false,
            },
            Value::EnumItem(item) => {
                self.u8(ENUM_ITEM);
                self.bytes(reflection.enum_item_type_name(*item).as_bytes());
                self.u32(reflection.enum_item_info(*item).value as u32);
            }
            Value::UDim(udim) => {
                self.u8(UDIM);
                self.udim(*udim);
            }
            Value::UDim2(udim2) => {
                self.u8(UDIM2);
                self.udim(udim2.x);
                self.udim(udim2.y);
            }
            Value::Vector2(vector) => {
                self.u8(VECTOR2);
                self.vector2(*vector);
            }
            Value::Vector3(vector) => {
                self.u8(VECTOR3);
                self.vector3(*vector);
            }
            Value::Color3(color) => {
                self.u8(COLOR3);
                self.color3(*color);
            }
            Value::Rect(rect) => {
                self.u8(RECT);
                self.vector2(rect.min);
                self.vector2(rect.max);
            }
            Value::NumberRange(range) => {
                self.u8(NUMBER_RANGE);
                self.f32(range.min);
                self.f32(range.max);
            }
            Value::NumberSequence(sequence) => {
                self.u8(NUMBER_SEQUENCE);
                self.u32(sequence.keypoints.len() as u32);
                for keypoint in &sequence.keypoints {
                    self.f32(keypoint.envelope);
                    self.f32(keypoint.time);
                    self.f32(keypoint.value);
                }
            }
            Value::ColorSequence(sequence) => {
                self.u8(COLOR_SEQUENCE);
                self.u32(sequence.keypoints.len() as u32);
                for keypoint in &sequence.keypoints {
                    // (the envelope a color keypoint has not)
                    self.f32(0.0);
                    self.f32(keypoint.time);
                    self.color3(keypoint.color);
                }
            }
            Value::Font(font) => {
                self.u8(FONT);
                self.u16(reflection.enum_item_info(font.weight).value as u16);
                self.u8(reflection.enum_item_info(font.style).value as u8);
                self.bytes(font.family.as_bytes());
                // (the cached face, which a client writes empty)
                self.bytes(b"");
            }
            Value::TweenInfo(info) => {
                let item = |id| reflection.enum_item_info(id).value as u32;
                self.u8(TWEEN_INFO);
                self.tween_info(&Transition {
                    time: info.time as f32,
                    delay: info.delay_time as f32,
                    repeats: info.repeat_count as i32,
                    style: item(info.easing_style),
                    direction: item(info.easing_direction),
                    reverses: info.reverses,
                });
            }
            Value::Dom(variant) => match &**variant {
                Variant::Ray(ray) => {
                    self.u8(RAY);
                    self.vector3(ray.origin);
                    self.vector3(ray.direction);
                }
                Variant::Faces(faces) => {
                    self.u8(FACES);
                    self.u32(u32::from(faces.bits()));
                }
                Variant::Axes(axes) => {
                    self.u8(AXES);
                    self.u32(u32::from(axes.bits()));
                }
                Variant::Vector2int16(vector) => {
                    self.u8(VECTOR2INT16);
                    self.i16(vector.x);
                    self.i16(vector.y);
                }
                Variant::Vector3int16(vector) => {
                    self.u8(VECTOR3INT16);
                    self.vector3int16(*vector);
                }
                Variant::PhysicalProperties(dom::PhysicalProperties::Custom(physical)) => {
                    self.u8(PHYSICAL_PROPERTIES);
                    self.u8(1);
                    for number in [
                        physical.density(),
                        physical.friction(),
                        physical.elasticity(),
                        physical.friction_weight(),
                        physical.elasticity_weight(),
                        physical.acoustic_absorption(),
                    ] {
                        self.f32(number);
                    }
                }
                Variant::Region3(region) => {
                    self.u8(REGION3);
                    self.vector3(region.min);
                    self.vector3(region.max);
                }
                Variant::Region3int16(region) => {
                    self.u8(REGION3INT16);
                    self.vector3int16(region.min);
                    self.vector3int16(region.max);
                }
                Variant::BrickColor(color) => {
                    self.u8(BRICK_COLOR);
                    self.u32(*color as u32);
                }
                Variant::CFrame(cframe) => {
                    self.u8(CFRAME);
                    self.vector3(cframe.position);
                    match cframe.orientation.to_basic_rotation_id() {
                        Some(id) => self.u8(id),
                        None => {
                            self.u8(0);
                            self.vector3(cframe.orientation.x);
                            self.vector3(cframe.orientation.y);
                            self.vector3(cframe.orientation.z);
                        }
                    }
                }
                _ => return false,
            },
            _ => return false,
        }
        true
    }
}

/// A table's bytes: what PropertiesSerialize and ConditionsSerialize hold. Entries [`holds`] refuses are left out.
pub(crate) fn encode_table(reflection: &Reflection, entries: &[(Str, Held)]) -> Vec<u8> {
    let mut out = Writer(Vec::with_capacity(4 + entries.len() * 24));
    out.u32(0);
    let mut count = 0u32;
    for (name, held) in entries {
        let mark = out.0.len();
        out.bytes(name.as_bytes());
        let written = match held {
            Held::Value(value) => out.value(reflection, value),
            Held::Raw(kind, bytes) => {
                out.u8(*kind);
                out.0.extend_from_slice(bytes);
                true
            }
        };
        if written {
            count += 1;
        } else {
            out.0.truncate(mark);
        }
    }
    out.0[..4].copy_from_slice(&count.to_le_bytes());
    out.0
}

/// The transitions' bytes: what PropertyTransitionsSerialize holds.
pub(crate) fn encode_transitions(entries: &[(Str, Transition)]) -> Vec<u8> {
    let mut out = Writer(Vec::with_capacity(6 + entries.len() * 40));
    out.u16(TRANSITIONS_VERSION);
    out.u32(entries.len() as u32);
    for (name, transition) in entries {
        out.bytes(name.as_bytes());
        out.u8(TWEEN_INFO);
        out.tween_info(transition);
    }
    out.0
}

fn datatype(variant: Variant) -> Value {
    Value::Dom(std::rc::Rc::new(variant))
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(count)?;
        let taken = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(taken)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|bytes| bytes[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
    }
    fn word(&mut self) -> Option<[u8; 4]> {
        self.take(4).map(|bytes| [bytes[0], bytes[1], bytes[2], bytes[3]])
    }
    fn u32(&mut self) -> Option<u32> {
        self.word().map(u32::from_le_bytes)
    }
    fn i32(&mut self) -> Option<i32> {
        self.word().map(i32::from_le_bytes)
    }
    fn f32(&mut self) -> Option<f32> {
        self.word().map(f32::from_le_bytes)
    }
    fn i16(&mut self) -> Option<i16> {
        self.take(2).map(|bytes| i16::from_le_bytes([bytes[0], bytes[1]]))
    }
    fn f64(&mut self) -> Option<f64> {
        let bytes = self.take(8)?;
        Some(f64::from_le_bytes(bytes.try_into().ok()?))
    }
    fn bytes(&mut self) -> Option<&'a [u8]> {
        let length = self.u32()? as usize;
        self.take(length)
    }
    fn vector2(&mut self) -> Option<dom::Vector2> {
        Some(dom::Vector2::new(self.f32()?, self.f32()?))
    }
    fn vector3(&mut self) -> Option<dom::Vector3> {
        Some(dom::Vector3::new(self.f32()?, self.f32()?, self.f32()?))
    }
    fn color3(&mut self) -> Option<dom::Color3> {
        Some(dom::Color3::new(self.f32()?, self.f32()?, self.f32()?))
    }
    fn udim(&mut self) -> Option<dom::UDim> {
        Some(dom::UDim::new(self.f32()?, self.i32()?))
    }

    fn vector3int16(&mut self) -> Option<dom::Vector3int16> {
        Some(dom::Vector3int16::new(self.i16()?, self.i16()?, self.i16()?))
    }
    fn tween_info(&mut self) -> Option<Transition> {
        Some(Transition {
            time: self.f32()?,
            delay: self.f32()?,
            repeats: self.i32()?,
            style: self.u32()?,
            direction: self.u32()?,
            reverses: self.u8()? != 0,
        })
    }

    /// The value of type `kind` that follows; None at a type this reader does not know or a value cut short
    fn value(&mut self, reflection: &Reflection, kind: u8) -> Option<Held> {
        let start = self.at;
        let value = match kind {
            STRING => Value::String(Str::new(self.bytes()?)),
            BOOL => Value::Bool(self.u8()? != 0),
            INT32 => Value::Number(self.i32()? as f64),
            FLOAT32 => Value::Number(self.f32()? as f64),
            DOUBLE => Value::Number(self.f64()?),
            UDIM => Value::UDim(self.udim()?),
            UDIM2 => Value::UDim2(dom::UDim2::new(self.udim()?, self.udim()?)),
            BRICK_COLOR => {
                let number = self.u32()?;
                match u16::try_from(number).ok().and_then(dom::BrickColor::from_number) {
                    Some(color) => Value::Dom(std::rc::Rc::new(Variant::BrickColor(color))),
                    None => return Some(self.raw(kind, start)),
                }
            }
            COLOR3 => Value::Color3(self.color3()?),
            VECTOR2 => Value::Vector2(self.vector2()?),
            VECTOR3 => Value::Vector3(self.vector3()?),
            CFRAME => {
                let position = self.vector3()?;
                let orientation = match self.u8()? {
                    0 => dom::Matrix3::new(self.vector3()?, self.vector3()?, self.vector3()?),
                    id => match dom::Matrix3::from_basic_rotation_id(id) {
                        Ok(matrix) => matrix,
                        Err(_) => return Some(self.raw(kind, start)),
                    },
                };
                Value::Dom(std::rc::Rc::new(Variant::CFrame(dom::CFrame::new(position, orientation))))
            }
            ENUM_ITEM => {
                let name = self.bytes()?;
                let number = self.u32()?;
                let item = std::str::from_utf8(name)
                    .ok()
                    .and_then(|name| reflection.enum_id(name))
                    .and_then(|id| reflection.enums[id as usize].by_value.get(&(number as i64)).copied());
                match item {
                    Some(item) => Value::EnumItem(item),
                    None => return Some(self.raw(kind, start)),
                }
            }
            NUMBER_SEQUENCE => {
                let count = self.u32()? as usize;
                let mut keypoints = Vec::with_capacity(count.min(64));
                for _ in 0..count {
                    let (envelope, time, value) = (self.f32()?, self.f32()?, self.f32()?);
                    keypoints.push(dom::NumberSequenceKeypoint::new(time, value, envelope));
                }
                Value::NumberSequence(std::rc::Rc::new(dom::NumberSequence { keypoints }))
            }
            COLOR_SEQUENCE => {
                let count = self.u32()? as usize;
                let mut keypoints = Vec::with_capacity(count.min(64));
                for _ in 0..count {
                    let (_envelope, time, color) = (self.f32()?, self.f32()?, self.color3()?);
                    keypoints.push(dom::ColorSequenceKeypoint::new(time, color));
                }
                Value::ColorSequence(std::rc::Rc::new(dom::ColorSequence { keypoints }))
            }
            NUMBER_RANGE => Value::NumberRange(dom::NumberRange::new(self.f32()?, self.f32()?)),
            RECT => Value::Rect(dom::Rect::new(self.vector2()?, self.vector2()?)),
            RAY => datatype(Variant::Ray(dom::Ray::new(self.vector3()?, self.vector3()?))),
            FACES => match u8::try_from(self.u32()?).ok().and_then(dom::Faces::from_bits) {
                Some(faces) => datatype(Variant::Faces(faces)),
                None => return Some(self.raw(kind, start)),
            },
            AXES => match u8::try_from(self.u32()?).ok().and_then(dom::Axes::from_bits) {
                Some(axes) => datatype(Variant::Axes(axes)),
                None => return Some(self.raw(kind, start)),
            },
            VECTOR2INT16 => datatype(Variant::Vector2int16(dom::Vector2int16::new(self.i16()?, self.i16()?))),
            VECTOR3INT16 => datatype(Variant::Vector3int16(self.vector3int16()?)),
            PHYSICAL_PROPERTIES => {
                // (a script's are always custom, the byte 1; how long any other is has not been measured)
                if self.u8()? != 1 {
                    return None;
                }
                datatype(Variant::PhysicalProperties(dom::PhysicalProperties::Custom(dom::CustomPhysicalProperties::new(
                    self.f32()?,
                    self.f32()?,
                    self.f32()?,
                    self.f32()?,
                    self.f32()?,
                    self.f32()?,
                ))))
            }
            REGION3 => datatype(Variant::Region3(dom::Region3::new(self.vector3()?, self.vector3()?))),
            REGION3INT16 => datatype(Variant::Region3int16(dom::Region3int16::new(self.vector3int16()?, self.vector3int16()?))),
            TWEEN_INFO => {
                let info = self.tween_info()?;
                let item = |enum_name: &str, number: u32| reflection.enum_id(enum_name).and_then(|id| reflection.enums[id as usize].by_value.get(&i64::from(number)).copied());
                match (item("EasingStyle", info.style), item("EasingDirection", info.direction)) {
                    (Some(easing_style), Some(easing_direction)) => Value::TweenInfo(std::rc::Rc::new(TweenInfoValue {
                        time: f64::from(info.time),
                        easing_style,
                        easing_direction,
                        repeat_count: f64::from(info.repeats),
                        reverses: info.reverses,
                        delay_time: f64::from(info.delay),
                    })),
                    _ => return Some(self.raw(kind, start)),
                }
            }
            BUFFER => {
                self.bytes()?;
                return Some(self.raw(kind, start));
            }
            FONT => {
                let weight = self.u16()?;
                let style = self.u8()?;
                let family = Str::new(self.bytes()?);
                let _cached = self.bytes()?;
                let item = |enum_name: &str, number: i64| reflection.enum_id(enum_name).and_then(|id| reflection.enums[id as usize].by_value.get(&number).copied());
                match (item("FontWeight", weight as i64), item("FontStyle", style as i64)) {
                    (Some(weight), Some(style)) => Value::Font(std::rc::Rc::new(FontValue { family, weight, style })),
                    _ => return Some(self.raw(kind, start)),
                }
            }
            _ => return None,
        };
        Some(Held::Value(value))
    }

    /// The bytes read since `start`, kept as they are
    fn raw(&self, kind: u8, start: usize) -> Held {
        Held::Raw(kind, self.bytes[start..self.at].into())
    }
}

/// The entries of [`encode_table`]'s bytes, sorted by name. What does not parse (a cut value, a type this reader does not know)
/// holds no entries past it; no bytes at all are an empty table.
pub(crate) fn decode_table(reflection: &Reflection, bytes: &[u8]) -> Table {
    let mut reader = Reader { bytes, at: 0 };
    let Some(count) = reader.u32() else { return Vec::new() };
    let mut entries: Table = Vec::with_capacity((count as usize).min(64));
    for _ in 0..count {
        let Some(name) = reader.bytes() else { break };
        let Some(kind) = reader.u8() else { break };
        let Some(held) = reader.value(reflection, kind) else { break };
        let name = Str::new(name);
        // (a file written elsewhere may not be sorted, or may hold a name twice: the last one is kept)
        match find(&entries, name.as_bytes()) {
            Ok(index) => entries[index].1 = held,
            Err(index) => entries.insert(index, (name, held)),
        }
    }
    entries
}

/// The entries of [`encode_transitions`]' bytes, sorted by name; what does not parse holds no entries past it.
pub(crate) fn decode_transitions(bytes: &[u8]) -> Transitions {
    let mut reader = Reader { bytes, at: 0 };
    let (Some(_version), Some(count)) = (reader.u16(), reader.u32()) else { return Vec::new() };
    let mut entries: Transitions = Vec::with_capacity((count as usize).min(64));
    for _ in 0..count {
        let Some(name) = reader.bytes() else { break };
        if reader.u8() != Some(TWEEN_INFO) {
            break;
        }
        let read = reader.tween_info();
        let Some(transition) = read else { break };
        let name = Str::new(name);
        match find(&entries, name.as_bytes()) {
            Ok(index) => entries[index].1 = transition,
            Err(index) => entries.insert(index, (name, transition)),
        }
    }
    entries
}
