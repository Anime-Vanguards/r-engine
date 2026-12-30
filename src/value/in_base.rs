//! Data shared by runtime values, reflection defaults and model plans.

use std::{borrow::Cow, fmt, rc::Rc};

use rbx_dom_weak::types::{self as dom, Variant};

use crate::{ids::InstanceId, reflection::{EnumItemId, RawDefault, Reflection, ScriptType}};

/// An immutable byte string (Roblox strings are bytes; almost always UTF-8).
#[derive(Clone, PartialEq, Eq, Hash, Default)]
pub struct Str(#[doc(hidden)] pub Rc<[u8]>);

impl Str {
    pub fn new(bytes: &[u8]) -> Self {
        Self(Rc::from(bytes))
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Whether both hold the same bytes, not a copy of them (a cache's check that a value is still the one it read)
    #[inline]
    pub fn ptr_eq(&self, other: &Str) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    pub fn to_str_lossy(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.0)
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A map by text that a script gives. It hashes with the standard library's keyed hash, so it is as fast with any texts (rustc-hash's
/// maps are for ids and for text of our own). Its order differs from process to process: no answer may follow it.
pub type TextMap<K, V> = std::collections::HashMap<K, V>;
/// A set of text that a script gives ([`TextMap`])
pub type TextSet<K> = std::collections::HashSet<K>;

impl From<&str> for Str {
    fn from(value: &str) -> Self {
        Self::new(value.as_bytes())
    }
}

impl From<String> for Str {
    fn from(value: String) -> Self {
        Self::new(value.as_bytes())
    }
}

impl fmt::Debug for Str {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.to_str_lossy(), f)
    }
}

impl fmt::Display for Str {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_str_lossy())
    }
}

/// `Font` (datatypes.luau FontInfo): family URI plus interned FontWeight / FontStyle items.
#[derive(Clone, Debug, PartialEq)]
pub struct FontValue {
    pub family: Str,
    pub weight: EnumItemId,
    pub style: EnumItemId,
}

/// `Content` (datatypes.luau ContentInfo).
#[derive(Clone, Debug, PartialEq)]
pub enum ContentValue {
    None,
    Uri(Str),
    Object(InstanceId),
    /// An Opaque Content (AssetService:CreateDataModelContentAsync): a copy of an object's data as it was, which scripts
    /// see no Uri or Object of; here the file holding the copy (its `file://` URI) and a serial (each call's Content is
    /// its own: two of the same mesh are not equal)
    Opaque(u64, Str),
}

impl ContentValue {
    /// The Uri a script reads.
    pub fn uri(&self) -> Option<&Str> {
        match self {
            Self::Uri(uri) => Some(uri),
            _ => None,
        }
    }

    /// Where the content's data is: a Uri's URI, an Opaque Content's copy (what loads it, and what a recording names).
    pub fn location(&self) -> Option<&Str> {
        match self {
            Self::Uri(uri) | Self::Opaque(_, uri) => Some(uri),
            _ => None,
        }
    }
}

/// A `TweenInfo` an attribute holds (Instance:SetAttribute takes one: the styling guide keeps transition timings as TweenInfo
/// attributes of a token StyleSheet). Two are the same when every field is: an equal TweenInfo set again changes nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct TweenInfoValue {
    pub time: f64,
    pub easing_style: EnumItemId,
    pub easing_direction: EnumItemId,
    pub repeat_count: f64,
    pub reverses: bool,
    pub delay_time: f64,
}

// Decoding of the JSON value encoding used by data/reflection.json (datatypes.luau Decode).

/// Non-finite numbers: `{ "$t": "number", s = "inf" }` at the top level and
/// `{ t = "numeric", v = "inf" }` inside vectors.
fn decode_number(value: &serde_json::Value) -> f64 {
    match value {
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0),
        serde_json::Value::Object(map) => {
            let text = if map.get("t").and_then(|t| t.as_str()) == Some("numeric") {
                map.get("v")
            } else {
                map.get("s")
            };
            match text.and_then(|t| t.as_str()) {
                Some("inf" | "+inf") => f64::INFINITY,
                Some("-inf") => f64::NEG_INFINITY,
                Some("nan" | "-nan") => f64::NAN,
                Some(other) => other.parse().unwrap_or(0.0),
                None => 0.0,
            }
        }
        serde_json::Value::String(s) => s.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn numbers(value: Option<&serde_json::Value>) -> Vec<f64> {
    match value {
        Some(serde_json::Value::Array(items)) => items.iter().map(decode_number).collect(),
        Some(other) => vec![decode_number(other)],
        None => Vec::new(),
    }
}

fn at(values: &[f64], index: usize) -> f64 {
    values.get(index).copied().unwrap_or(0.0)
}

/// Lune truncates constructor offsets to i32 (`as` saturates; NaN is 0).
fn int32(value: f64) -> i32 {
    value as i32
}

fn font_weight_name(weight: dom::FontWeight) -> &'static str {
    match weight {
        dom::FontWeight::Thin => "Thin",
        dom::FontWeight::ExtraLight => "ExtraLight",
        dom::FontWeight::Light => "Light",
        dom::FontWeight::Regular => "Regular",
        dom::FontWeight::Medium => "Medium",
        dom::FontWeight::SemiBold => "SemiBold",
        dom::FontWeight::Bold => "Bold",
        dom::FontWeight::ExtraBold => "ExtraBold",
        dom::FontWeight::Heavy => "Heavy",
        _ => "Regular",
    }
}

fn font_style_name(style: dom::FontStyle) -> &'static str {
    match style {
        dom::FontStyle::Normal => "Normal",
        dom::FontStyle::Italic => "Italic",
        _ => "Normal",
    }
}

/// The bytes of a property rbx-dom reads as attributes (StyleRule.PropertiesSerialize), as a client writes them: Roblox's attribute
/// encoding, four zero bytes for none (where rbx-dom writes nothing)
#[doc(hidden)]
pub fn attribute_bytes(attributes: &dom::Attributes) -> Vec<u8> {
    let mut bytes = Vec::new();
    if attributes.is_empty() || attributes.to_writer(&mut bytes).is_err() {
        return vec![0; 4];
    }
    bytes
}

/// A default the dump records as text in `s`: a part's ResizeableFaces ("Right, Top, Back, Left, Bottom, Front"), Handles.Faces,
/// ArcHandles.Axes ("X, Y, Z") and RayValue.Value ("{0, 0, 0}, {0, 0, 0}"), which a client reads (measured, Studio 0.747, a client and a
/// server: tools/parity/probes/instance_api_texts.luau, value_read_identity.luau); `kind` is the dump's `$t`.
pub fn text_default(kind: &str, text: &str) -> Option<Variant> {
    match kind {
        "Faces" | "Axes" => {
            let names: &[&str] = if kind == "Faces" { &["Right", "Top", "Back", "Left", "Bottom", "Front"] } else { &["X", "Y", "Z"] };
            let mut bits = 0u8;
            for name in text.split(',').map(str::trim).filter(|name| !name.is_empty()) {
                bits |= 1 << names.iter().position(|known| *known == name)?;
            }
            Some(if kind == "Faces" { Variant::Faces(dom::Faces::from_bits(bits)?) } else { Variant::Axes(dom::Axes::from_bits(bits)?) })
        }
        "Ray" => {
            let numbers: Vec<f32> = text.split([',', '{', '}']).map(str::trim).filter(|part| !part.is_empty()).map(str::parse).collect::<Result<_, _>>().ok()?;
            let &[ox, oy, oz, dx, dy, dz] = numbers.as_slice() else { return None };
            Some(Variant::Ray(dom::Ray::new(dom::Vector3::new(ox, oy, oz), dom::Vector3::new(dx, dy, dz))))
        }
        _ => None,
    }
}

/// The most bytes of an Instance's Name Studio keeps: a longer name is cut to its first 100 bytes when it is set (no error),
/// and what is read back, GetFullName and a script's chunk name hold the cut name. The cut counts bytes, not characters, and
/// leaves a multi-byte character it falls inside as the bytes that came before it. Measured, Studio 0.747, a playing client,
/// a name of 150 ASCII bytes, of 150 two-byte, three-byte and four-byte characters, a character straddling byte 100 and
/// bytes that are no UTF-8, set by a script and read from a saved place: tools/parity/probes/instance_name_length.luau.
/// (Here rather than in dom.rs: a converted bundle holds cut names, and what it was made with is in its digest, build/conversion.rs.)
pub const NAME_LIMIT: usize = 100;

/// `name` as an Instance keeps it: its first [`NAME_LIMIT`] bytes.
#[inline]
pub fn cut_name(name: &[u8]) -> &[u8] {
    &name[..name.len().min(NAME_LIMIT)]
}

/// A value a dump or model can encode. Runtime-only references never enter a model plan.
#[derive(Clone, Debug)]
pub enum Decoded {
    Bool(bool),
    Number(f64),
    String(Str),
    EnumItem(EnumItemId),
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
    Dom(Rc<Variant>),
}

pub fn decode_json(reflection: &Reflection, value: &serde_json::Value) -> Option<Decoded> {
    use serde_json::Value as J;
    let map = match value {
        J::Null => return None,
        J::Bool(b) => return Some(Decoded::Bool(*b)),
        J::Number(n) => return Some(Decoded::Number(n.as_f64().unwrap_or(0.0))),
        J::String(s) => return Some(Decoded::String(Str::from(s.as_str()))),
        J::Array(_) => return None,
        J::Object(map) => map,
    };
    let kind = map.get("$t")?.as_str()?;
    let raw = map.get("v");
    let v = || numbers(raw);
    Some(match kind {
        "number" => match map.get("s").and_then(|s| s.as_str()) {
            Some("nan") => Decoded::Number(f64::NAN),
            Some("inf") => Decoded::Number(f64::INFINITY),
            _ => Decoded::Number(f64::NEG_INFINITY),
        },
        "EnumItem" => {
            let enum_name = map.get("e")?.as_str()?;
            let item_name = map.get("n")?.as_str()?;
            Decoded::EnumItem(reflection.enum_item(enum_name, item_name)?)
        }
        "UDim" => {
            let v = v();
            Decoded::UDim(dom::UDim::new(at(&v, 0) as f32, int32(at(&v, 1))))
        }
        "UDim2" => {
            let v = v();
            Decoded::UDim2(dom::UDim2::new(
                dom::UDim::new(at(&v, 0) as f32, int32(at(&v, 1))),
                dom::UDim::new(at(&v, 2) as f32, int32(at(&v, 3))),
            ))
        }
        "Vector2" => {
            let v = v();
            Decoded::Vector2(dom::Vector2::new(at(&v, 0) as f32, at(&v, 1) as f32))
        }
        "Vector2int16" => {
            let v = v();
            Decoded::Dom(Rc::new(Variant::Vector2int16(dom::Vector2int16::new(
                at(&v, 0) as i16,
                at(&v, 1) as i16,
            ))))
        }
        "Vector3" => {
            let v = v();
            Decoded::Vector3(dom::Vector3::new(at(&v, 0) as f32, at(&v, 1) as f32, at(&v, 2) as f32))
        }
        "Vector3int16" => {
            let v = v();
            Decoded::Dom(Rc::new(Variant::Vector3int16(dom::Vector3int16::new(
                at(&v, 0) as i16,
                at(&v, 1) as i16,
                at(&v, 2) as i16,
            ))))
        }
        "Color3" => {
            let v = v();
            Decoded::Color3(dom::Color3::new(at(&v, 0) as f32, at(&v, 1) as f32, at(&v, 2) as f32))
        }
        "BrickColor" => {
            let number = at(&v(), 0);
            let color = dom::BrickColor::from_number(number as u16)
                .unwrap_or(dom::BrickColor::MediumStoneGrey);
            Decoded::Dom(Rc::new(Variant::BrickColor(color)))
        }
        "CFrame" => {
            let v = v();
            let f = |i| at(&v, i) as f32;
            let cframe = if v.len() >= 12 {
                dom::CFrame::new(
                    dom::Vector3::new(f(0), f(1), f(2)),
                    dom::Matrix3::new(
                        dom::Vector3::new(f(3), f(4), f(5)),
                        dom::Vector3::new(f(6), f(7), f(8)),
                        dom::Vector3::new(f(9), f(10), f(11)),
                    ),
                )
            } else {
                dom::CFrame::new(dom::Vector3::new(f(0), f(1), f(2)), dom::Matrix3::identity())
            };
            Decoded::Dom(Rc::new(Variant::CFrame(cframe)))
        }
        "Rect" => {
            let v = v();
            Decoded::Rect(dom::Rect::new(
                dom::Vector2::new(at(&v, 0) as f32, at(&v, 1) as f32),
                dom::Vector2::new(at(&v, 2) as f32, at(&v, 3) as f32),
            ))
        }
        "NumberRange" => {
            let v = v();
            Decoded::NumberRange(dom::NumberRange::new(at(&v, 0) as f32, at(&v, 1) as f32))
        }
        "Faces" | "Axes" | "Ray" => Decoded::Dom(Rc::new(text_default(kind, map.get("s")?.as_str()?)?)),
        "NumberSequence" => {
            let keypoints = match raw {
                Some(J::Array(items)) => items
                    .iter()
                    .map(|item| {
                        let k = numbers(Some(item));
                        dom::NumberSequenceKeypoint::new(
                            at(&k, 0) as f32,
                            at(&k, 1) as f32,
                            at(&k, 2) as f32,
                        )
                    })
                    .collect(),
                _ => Vec::new(),
            };
            Decoded::NumberSequence(Rc::new(dom::NumberSequence { keypoints }))
        }
        "ColorSequence" => {
            let keypoints = match raw {
                Some(J::Array(items)) => items
                    .iter()
                    .map(|item| {
                        let k = numbers(Some(item));
                        dom::ColorSequenceKeypoint::new(
                            at(&k, 0) as f32,
                            dom::Color3::new(at(&k, 1) as f32, at(&k, 2) as f32, at(&k, 3) as f32),
                        )
                    })
                    .collect(),
                _ => Vec::new(),
            };
            Decoded::ColorSequence(Rc::new(dom::ColorSequence { keypoints }))
        }
        "Font" => {
            let parts = match raw {
                Some(J::Array(items)) => items,
                _ => return None,
            };
            let text = |i: usize| parts.get(i).and_then(|p| p.as_str()).unwrap_or("");
            Decoded::Font(Rc::new(FontValue {
                family: Str::from(text(0)),
                weight: reflection.enum_item("FontWeight", text(1))?,
                style: reflection.enum_item("FontStyle", text(2))?,
            }))
        }
        "Content" => match raw {
            Some(J::String(uri)) if !uri.is_empty() => {
                Decoded::Content(Rc::new(ContentValue::Uri(Str::from(uri.as_str()))))
            }
            _ => Decoded::Content(Rc::new(ContentValue::None)),
        },
        _ => return None,
    })
}

/// An rbx-dom value (Lune default or snapshot property) as the engine stores it
/// (datatypes.luau FromLune): enums interned by name, Font / Content as engine values,
/// primitives unwrapped, other datatypes kept as rbx-dom variants. `None` where Lune would
/// produce no value (null refs, missing optional values, unsupported types).
pub fn from_dom(reflection: &Reflection, value: &Variant) -> Option<Decoded> {
    Some(match value {
        Variant::Bool(b) => Decoded::Bool(*b),
        Variant::Int32(n) => Decoded::Number(*n as f64),
        Variant::Int64(n) => Decoded::Number(*n as f64),
        Variant::Float32(n) => Decoded::Number(*n as f64),
        Variant::Float64(n) => Decoded::Number(*n),
        Variant::String(s) => Decoded::String(Str::from(s.as_str())),
        Variant::BinaryString(s) => Decoded::String(Str::new(s.as_ref())),
        // (a property rbx-dom reads as attributes, StyleRule.PropertiesSerialize: kept as the bytes the file held, styles/codec.rs)
        Variant::Attributes(attributes) => Decoded::String(Str::new(&attribute_bytes(attributes))),
        // (Terrain.MaterialColors: the 69 bytes a file holds, world/terrain_colors.rs)
        Variant::MaterialColors(colors) => Decoded::String(Str::new(&colors.encode())),
        Variant::ContentId(s) => Decoded::String(Str::from(s.as_str())),
        Variant::Content(content) => Decoded::Content(Rc::new(match content.as_uri() {
            Some(uri) if !uri.is_empty() => ContentValue::Uri(Str::from(uri)),
            _ => ContentValue::None,
        })),
        Variant::Font(font) => Decoded::Font(Rc::new(FontValue {
            family: Str::from(font.family.as_str()),
            weight: reflection.enum_item("FontWeight", font_weight_name(font.weight))?,
            style: reflection.enum_item("FontStyle", font_style_name(font.style))?,
        })),
        Variant::UDim(v) => Decoded::UDim(*v),
        Variant::UDim2(v) => Decoded::UDim2(*v),
        Variant::Vector2(v) => Decoded::Vector2(*v),
        Variant::Vector3(v) => Decoded::Vector3(*v),
        Variant::Color3(v) => Decoded::Color3(*v),
        Variant::Color3uint8(v) => Decoded::Color3(dom::Color3::new(
            v.r as f32 / 255.0,
            v.g as f32 / 255.0,
            v.b as f32 / 255.0,
        )),
        Variant::Rect(v) => Decoded::Rect(*v),
        Variant::NumberRange(v) => Decoded::NumberRange(*v),
        Variant::NumberSequence(v) => Decoded::NumberSequence(Rc::new(v.clone())),
        Variant::ColorSequence(v) => Decoded::ColorSequence(Rc::new(v.clone())),
        Variant::OptionalCFrame(None) => return None,
        Variant::OptionalCFrame(Some(cframe)) => Decoded::Dom(Rc::new(Variant::CFrame(*cframe))),
        Variant::PhysicalProperties(dom::PhysicalProperties::Default) => return None,
        Variant::Axes(_)
        | Variant::BrickColor(_)
        | Variant::CFrame(_)
        | Variant::Faces(_)
        | Variant::Ray(_)
        | Variant::Region3(_)
        | Variant::Region3int16(_)
        | Variant::UniqueId(_)
        | Variant::Vector2int16(_)
        | Variant::Vector3int16(_)
        | Variant::PhysicalProperties(_) => Decoded::Dom(Rc::new(value.clone())),
        _ => return None,
    })
}

/// A recorded default as a value (Reflection.Default's decode step).
pub fn decode_default(reflection: &Reflection, raw: &RawDefault) -> Option<Decoded> {
    match raw {
        RawDefault::Json(json) => decode_json(reflection, json),
        RawDefault::Dom(variant) => from_dom(reflection, variant),
        RawDefault::EnumItem(item) => Some(Decoded::EnumItem(*item)),
        RawDefault::None => None,
    }
}

/// Default ("zero") value of a property type with no recorded default (datatypes.luau ZeroValue).
pub fn zero_value(
    reflection: &Reflection,
    script_type: ScriptType,
    script_type_name: &str,
    enum_type: Option<u32>,
) -> Option<Decoded> {
    Some(match script_type {
        ScriptType::Number => Decoded::Number(0.0),
        ScriptType::String => Decoded::String(Str::default()),
        ScriptType::Boolean => Decoded::Bool(false),
        ScriptType::EnumItem => {
            let id = enum_type?;
            Decoded::EnumItem(*reflection.enums[id as usize].items.first()?)
        }
        ScriptType::UDim => Decoded::UDim(dom::UDim::new(0.0, 0)),
        ScriptType::UDim2 => Decoded::UDim2(dom::UDim2::new(dom::UDim::new(0.0, 0), dom::UDim::new(0.0, 0))),
        ScriptType::Vector2 => Decoded::Vector2(dom::Vector2::new(0.0, 0.0)),
        ScriptType::Vector3 => Decoded::Vector3(dom::Vector3::new(0.0, 0.0, 0.0)),
        ScriptType::Color3 => Decoded::Color3(dom::Color3::new(0.0, 0.0, 0.0)),
        ScriptType::CFrame => Decoded::Dom(Rc::new(Variant::CFrame(dom::CFrame::new(
            dom::Vector3::new(0.0, 0.0, 0.0),
            dom::Matrix3::identity(),
        )))),
        ScriptType::Rect => Decoded::Rect(dom::Rect::new(dom::Vector2::new(0.0, 0.0), dom::Vector2::new(0.0, 0.0))),
        ScriptType::NumberRange => Decoded::NumberRange(dom::NumberRange::new(0.0, 0.0)),
        ScriptType::Font => Decoded::Font(Rc::new(FontValue {
            family: Str::from("rbxasset://fonts/families/LegacyArial.json"),
            weight: reflection.enum_item("FontWeight", "Regular")?,
            style: reflection.enum_item("FontStyle", "Normal")?,
        })),
        ScriptType::Content => Decoded::Content(Rc::new(ContentValue::None)),
        _ => {
            let _ = script_type_name;
            return None;
        }
    })
}
