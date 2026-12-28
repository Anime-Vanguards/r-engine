//! What the crate `project` has of `project::plan`, which itself is in `engine`

use super::*;
use crate::reflection::ScriptType;
use rbx_dom_weak::WeakDom;
use rbx_dom_weak::types as dom;
use rbx_dom_weak::types::Ref;
use rbx_dom_weak::types::Variant;
use rustc_hash::FxHashMap;
use std::rc::Rc;
use std::sync::Arc;

/// A range of one of a plan's arrays.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct Span {
    #[doc(hidden)]
    pub start: u32,
    #[doc(hidden)]
    pub len: u32,
}

unsafe impl Pod for Span {}

impl Span {
    #[doc(hidden)]
    pub fn range(self) -> std::ops::Range<usize> {
        self.start as usize..(self.start + self.len) as usize
    }
}

/// How a model property converts: skipped (structure and the members read on their own), kept
/// as read (not modeled for the class) or stored as a property.
#[derive(Clone, Copy)]
#[doc(hidden)]
pub enum PropertyPlan {
    Skip,
    Unmodeled,
    Modeled(NameId),
}

/// One instance of a [`ModelPlan`] (preorder).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct PlanNode {
    #[doc(hidden)]
    pub class: ClassId,
    /// The parent's index ([`NO_PARENT`]: a root, made a child of the instantiation's parent)
    #[doc(hidden)]
    pub parent: u32,
    /// The index after its subtree (its descendants are the nodes between it and this)
    #[doc(hidden)]
    pub end: u32,
    /// Its name in the plan's text
    #[doc(hidden)]
    pub name: Span,
    /// Its properties in the plan's `props`, sorted by name
    #[doc(hidden)]
    pub props: Span,
    /// Its unmodeled values in the plan's `unmodeled`
    #[doc(hidden)]
    pub unmodeled: Span,
    /// Its attributes, tags and source ([`NO_EXTRA`]: none)
    #[doc(hidden)]
    pub extra: u32,
    /// 1 when a property references an instance
    #[doc(hidden)]
    pub refs: u32,
}

unsafe impl Pod for PlanNode {}

/// One of a node's properties: its name and the index of its value in the plan's `values`, or
/// [`NODE_REF`] and the node it references.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct Prop {
    #[doc(hidden)]
    pub name: NameId,
    #[doc(hidden)]
    pub value: u32,
}

unsafe impl Pod for Prop {}

#[doc(hidden)]
pub const NO_PARENT: u32 = u32::MAX;
#[doc(hidden)]
pub const NO_EXTRA: u32 = u32::MAX;
/// A property value that references another node of the plan (its index in the low bits)
#[doc(hidden)]
pub const NODE_REF: u32 = 1 << 31;

impl PlanNode {
    #[doc(hidden)]
    pub fn parent(&self) -> Option<u32> {
        (self.parent != NO_PARENT).then_some(self.parent)
    }
}

/// A property value as a plan keeps it.
#[derive(Clone, Debug)]
#[doc(hidden)]
pub enum PlanVal {
    Nil,
    Bool(bool),
    Number(f64),
    EnumItem(EnumItemId),
    UDim(dom::UDim),
    UDim2(dom::UDim2),
    Vector2(dom::Vector2),
    Vector3(dom::Vector3),
    Color3(dom::Color3),
    Rect(dom::Rect),
    NumberRange(dom::NumberRange),
    /// A string: bytes of the plan's text
    Text(Span),
    CFrame(dom::CFrame),
    /// Any other value (sequences, fonts, content, other datatypes): one of the plan's `others`,
    /// converted as it is made
    Other(u32),
}

/// A [`PlanVal`] as a plan's array holds it: its kind (`PlanVal`'s order) and up to 12 words (a float
/// by its bits, an f64 in two), the rest 0.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct RawVal {
    #[doc(hidden)]
    pub kind: u32,
    #[doc(hidden)]
    pub words: [u32; 12],
}

unsafe impl Pod for RawVal {}

impl RawVal {
    #[doc(hidden)]
    pub fn new(value: &PlanVal) -> RawVal {
        let mut words = [0u32; 12];
        let mut put = |values: &[u32]| words[..values.len()].copy_from_slice(values);
        let kind = match value {
            PlanVal::Nil => 0,
            PlanVal::Bool(b) => {
                put(&[*b as u32]);
                1
            }
            PlanVal::Number(n) => {
                let bits = n.to_bits();
                put(&[bits as u32, (bits >> 32) as u32]);
                2
            }
            PlanVal::EnumItem(item) => {
                put(&[*item]);
                3
            }
            PlanVal::UDim(u) => {
                put(&[u.scale.to_bits(), u.offset as u32]);
                4
            }
            PlanVal::UDim2(u) => {
                put(&[u.x.scale.to_bits(), u.x.offset as u32, u.y.scale.to_bits(), u.y.offset as u32]);
                5
            }
            PlanVal::Vector2(v) => {
                put(&[v.x.to_bits(), v.y.to_bits()]);
                6
            }
            PlanVal::Vector3(v) => {
                put(&[v.x.to_bits(), v.y.to_bits(), v.z.to_bits()]);
                7
            }
            PlanVal::Color3(c) => {
                put(&[c.r.to_bits(), c.g.to_bits(), c.b.to_bits()]);
                8
            }
            PlanVal::Rect(r) => {
                put(&[r.min.x.to_bits(), r.min.y.to_bits(), r.max.x.to_bits(), r.max.y.to_bits()]);
                9
            }
            PlanVal::NumberRange(r) => {
                put(&[r.min.to_bits(), r.max.to_bits()]);
                10
            }
            PlanVal::Text(span) => {
                put(&[span.start, span.len]);
                11
            }
            PlanVal::CFrame(c) => {
                let (p, o) = (c.position, c.orientation);
                put(&[p.x, p.y, p.z, o.x.x, o.x.y, o.x.z, o.y.x, o.y.y, o.y.z, o.z.x, o.z.y, o.z.z].map(f32::to_bits));
                12
            }
            PlanVal::Other(index) => {
                put(&[*index]);
                13
            }
        };
        RawVal { kind, words }
    }

    /// The value; None for a kind there is none of (a file that does not hold a plan).
    #[doc(hidden)]
    pub fn get(&self) -> Option<PlanVal> {
        let w = &self.words;
        let f = |index: usize| f32::from_bits(w[index]);
        let vector3 = |at: usize| dom::Vector3::new(f(at), f(at + 1), f(at + 2));
        Some(match self.kind {
            0 => PlanVal::Nil,
            1 => PlanVal::Bool(w[0] != 0),
            2 => PlanVal::Number(f64::from_bits(w[0] as u64 | (w[1] as u64) << 32)),
            3 => PlanVal::EnumItem(w[0]),
            4 => PlanVal::UDim(dom::UDim::new(f(0), w[1] as i32)),
            5 => PlanVal::UDim2(dom::UDim2::new(dom::UDim::new(f(0), w[1] as i32), dom::UDim::new(f(2), w[3] as i32))),
            6 => PlanVal::Vector2(dom::Vector2::new(f(0), f(1))),
            7 => PlanVal::Vector3(vector3(0)),
            8 => PlanVal::Color3(dom::Color3::new(f(0), f(1), f(2))),
            9 => PlanVal::Rect(dom::Rect::new(dom::Vector2::new(f(0), f(1)), dom::Vector2::new(f(2), f(3)))),
            10 => PlanVal::NumberRange(dom::NumberRange::new(f(0), f(1))),
            11 => PlanVal::Text(Span { start: w[0], len: w[1] }),
            12 => PlanVal::CFrame(dom::CFrame::new(vector3(0), dom::Matrix3::new(vector3(3), vector3(6), vector3(9)))),
            13 => PlanVal::Other(w[0]),
            _ => return None,
        })
    }
}

/// An attribute value: a value, or a reference to another node of the plan.
#[derive(Clone, Debug)]
#[doc(hidden)]
pub enum PlanAttribute {
    Value(PlanVal),
    Instance(u32),
}

/// An attribute as a plan's array holds it: its name, and kind 0 with a value or 1 with a node.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct RawAttribute {
    #[doc(hidden)]
    pub name: Span,
    #[doc(hidden)]
    pub kind: u32,
    #[doc(hidden)]
    pub target: u32,
    #[doc(hidden)]
    pub value: RawVal,
}

unsafe impl Pod for RawAttribute {}

impl RawAttribute {
    #[doc(hidden)]
    pub fn new(name: Span, attribute: &PlanAttribute) -> RawAttribute {
        match attribute {
            PlanAttribute::Value(value) => RawAttribute { name, kind: 0, target: 0, value: RawVal::new(value) },
            PlanAttribute::Instance(target) => RawAttribute { name, kind: 1, target: *target, value: RawVal::new(&PlanVal::Nil) },
        }
    }

    #[doc(hidden)]
    pub fn get(&self) -> Option<PlanAttribute> {
        match self.kind {
            0 => self.value.get().map(PlanAttribute::Value),
            1 => Some(PlanAttribute::Instance(self.target)),
            _ => None,
        }
    }
}

/// The attributes, tags and source of a node that has any.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
#[doc(hidden)]
pub struct PlanExtra {
    #[doc(hidden)]
    pub attributes: Span,
    #[doc(hidden)]
    pub tags: Span,
    /// 1 when the node has source (`code`)
    has_code: u32,
    code: Span,
}

unsafe impl Pod for PlanExtra {}

impl PlanExtra {
    #[doc(hidden)]
    pub fn new(attributes: Span, tags: Span, code: Option<Span>) -> PlanExtra {
        PlanExtra { attributes, tags, has_code: code.is_some() as u32, code: code.unwrap_or_default() }
    }

    #[doc(hidden)]
    pub fn code(&self) -> Option<Span> {
        (self.has_code != 0).then_some(self.code)
    }
}

/// An unmodeled value: an instance's own id (every instance has two) or a distinct value.
#[derive(Clone, Debug)]
#[doc(hidden)]
pub enum UnmodeledValue {
    Id(dom::UniqueId),
    Shared(u32),
}

/// An unmodeled value as a plan's array holds it: its name, and kind 0 with an id (index, time and
/// the random part's two halves) or 1 with a distinct value's index.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct UnmodeledEntry {
    /// In the table's names
    #[doc(hidden)]
    pub name: Span,
    kind: u32,
    words: [u32; 4],
}

unsafe impl Pod for UnmodeledEntry {}

impl UnmodeledEntry {
    #[doc(hidden)]
    pub fn new(name: Span, value: &UnmodeledValue) -> UnmodeledEntry {
        match value {
            UnmodeledValue::Id(id) => {
                let random = id.random() as u64;
                UnmodeledEntry { name, kind: 0, words: [id.index(), id.time(), random as u32, (random >> 32) as u32] }
            }
            UnmodeledValue::Shared(index) => UnmodeledEntry { name, kind: 1, words: [*index, 0, 0, 0] },
        }
    }

    #[doc(hidden)]
    pub fn value(&self) -> Option<UnmodeledValue> {
        let w = &self.words;
        match self.kind {
            0 => Some(UnmodeledValue::Id(dom::UniqueId::new(w[0], w[1], (w[2] as u64 | (w[3] as u64) << 32) as i64))),
            1 => Some(UnmodeledValue::Shared(w[0])),
            _ => None,
        }
    }
}

/// Which of the properties [`ModelPlan::merge_root_into`] reads apart the merged root was given, so that they replace the
/// target's even when empty
#[derive(Clone, Copy, Debug, Default)]
pub struct Given {
    pub attributes: bool,
    pub tags: bool,
}

/// A plan's unmodeled values (instances made of the plan share it).
#[derive(Debug, Default)]
#[doc(hidden)]
pub struct UnmodeledTable {
    #[doc(hidden)]
    pub entries: Array<UnmodeledEntry>,
    #[doc(hidden)]
    pub values: Box<[FlatVariant]>,
    /// Names and string values
    #[doc(hidden)]
    pub text: Array<u8>,
    #[doc(hidden)]
    pub floats: Array<f32>,
}

/// An rbx-dom value kept without data of its own on the heap: strings and sequences are ranges of
/// a plan's text and floats (their own small blocks, live among a decoded file's freed ones, kept
/// whole pages of the decoding thread's heap from being returned).
#[derive(Clone, Debug)]
#[doc(hidden)]
pub enum FlatVariant {
    /// A value with no heap data (numbers, vectors, CFrames, enums, BrickColor, ...)
    Plain(Variant),
    String(Span),
    BinaryString(Span),
    ContentId(Span),
    SharedString(Span),
    /// A Content: its URI, or none
    Content(Option<Span>),
    /// Keypoints: time, value and envelope each
    NumberSequence(Span),
    /// Keypoints: time and r, g, b each
    ColorSequence(Span),
    /// Anything else, as read (fonts, attributes, ...: rare)
    Other(Box<Variant>),
}

impl FlatVariant {
    #[doc(hidden)]
    pub fn new(variant: &Variant, text: &mut Text, floats: &mut Vec<f32>) -> FlatVariant {
        let mut floats_of = |values: &mut dyn Iterator<Item = f32>| {
            let start = floats.len() as u32;
            floats.extend(values);
            Span { start, len: floats.len() as u32 - start }
        };
        match variant {
            Variant::String(s) => FlatVariant::String(text.add(s.as_bytes())),
            Variant::BinaryString(s) => FlatVariant::BinaryString(text.add(s.as_ref())),
            Variant::ContentId(s) => FlatVariant::ContentId(text.add(s.as_str().as_bytes())),
            Variant::SharedString(s) => FlatVariant::SharedString(text.add(s.data())),
            Variant::Content(content) => match content.value() {
                dom::ContentType::None => FlatVariant::Content(None),
                dom::ContentType::Uri(uri) => FlatVariant::Content(Some(text.add(uri.as_bytes()))),
                _ => FlatVariant::Other(Box::new(variant.clone())),
            },
            Variant::NumberSequence(sequence) => FlatVariant::NumberSequence(floats_of(&mut sequence.keypoints.iter().flat_map(|point| [point.time, point.value, point.envelope]))),
            Variant::ColorSequence(sequence) => FlatVariant::ColorSequence(floats_of(&mut sequence.keypoints.iter().flat_map(|point| [point.time, point.color.r, point.color.g, point.color.b]))),
            Variant::Axes(_)
            | Variant::Bool(_)
            | Variant::BrickColor(_)
            | Variant::CFrame(_)
            | Variant::Color3(_)
            | Variant::Color3uint8(_)
            | Variant::Enum(_)
            | Variant::Faces(_)
            | Variant::Float32(_)
            | Variant::Float64(_)
            | Variant::Int32(_)
            | Variant::Int64(_)
            | Variant::NumberRange(_)
            | Variant::OptionalCFrame(_)
            | Variant::PhysicalProperties(_)
            | Variant::Ray(_)
            | Variant::Rect(_)
            | Variant::Region3(_)
            | Variant::Region3int16(_)
            | Variant::UDim(_)
            | Variant::UDim2(_)
            | Variant::UniqueId(_)
            | Variant::Vector2(_)
            | Variant::Vector2int16(_)
            | Variant::Vector3(_)
            | Variant::Vector3int16(_) => FlatVariant::Plain(variant.clone()),
            _ => FlatVariant::Other(Box::new(variant.clone())),
        }
    }

    /// The value as rbx-dom's (`text` and `floats` the arrays its ranges are in).
    #[doc(hidden)]
    pub fn variant(&self, text: &[u8], floats: &[f32]) -> Variant {
        let string = |span: &Span| String::from_utf8_lossy(&text[span.range()]).into_owned();
        match self {
            FlatVariant::Plain(variant) => variant.clone(),
            FlatVariant::String(span) => Variant::String(string(span)),
            FlatVariant::BinaryString(span) => Variant::BinaryString(text[span.range()].to_vec().into()),
            FlatVariant::ContentId(span) => Variant::ContentId(string(span).into()),
            FlatVariant::SharedString(span) => Variant::SharedString(dom::SharedString::new(text[span.range()].to_vec())),
            FlatVariant::Content(None) => Variant::Content(dom::Content::none()),
            FlatVariant::Content(Some(span)) => Variant::Content(dom::Content::from_uri(string(span))),
            FlatVariant::NumberSequence(span) => Variant::NumberSequence(dom::NumberSequence {
                keypoints: floats[span.range()].chunks_exact(3).map(|point| dom::NumberSequenceKeypoint::new(point[0], point[1], point[2])).collect(),
            }),
            FlatVariant::ColorSequence(span) => Variant::ColorSequence(dom::ColorSequence {
                keypoints: floats[span.range()].chunks_exact(4).map(|point| dom::ColorSequenceKeypoint::new(point[0], dom::Color3::new(point[1], point[2], point[3]))).collect(),
            }),
            FlatVariant::Other(variant) => (**variant).clone(),
        }
    }
}

/// What one conversion learns once per class or property (the same answers as asking for each
/// instance, without its string lookups): plans by (class, property), enum items by (rbx-dom
/// class, property, value), each class's string asset ids with their Content siblings (both
/// names), and whether it holds source.
#[derive(Default)]
#[doc(hidden)]
pub struct ConvertMemo {
    #[doc(hidden)]
    pub classes: FxHashMap<rbx_dom_weak::Ustr, Option<ClassId>>,
    plans: FxHashMap<(ClassId, rbx_dom_weak::Ustr), PropertyPlan>,
    enums: FxHashMap<(rbx_dom_weak::Ustr, rbx_dom_weak::Ustr, u32), Option<EnumItemId>>,
    content: FxHashMap<ClassId, Rc<[ContentSibling]>>,
    scripts: FxHashMap<ClassId, bool>,
}

impl ConvertMemo {
    #[doc(hidden)]
    pub fn plan(&mut self, reflection: &Reflection, class: ClassId, name: rbx_dom_weak::Ustr) -> PropertyPlan {
        *self.plans.entry((class, name)).or_insert_with(|| {
            let text = name.as_str();
            if matches!(text, "Parent" | "ClassName" | "Name" | "Attributes" | "Tags" | "Source") {
                return PropertyPlan::Skip;
            }
            // (a place does not save a ViewportFrame's CurrentCamera: one a file holds reads nil once loaded (measured, Studio 0.751,
            // a server: tools/parity/probes/loopback/camera_not_replicated.luau))
            if text == "CurrentCamera" && &*reflection.class(class).name == "ViewportFrame" {
                return PropertyPlan::Skip;
            }
            // (a file keeps a constrained value's Value as `value`)
            let text = if text == "value" && crate::reflection::is_constrained_value(&reflection.class(class).name) { "Value" } else { text };
            // (a name the engine stores that no script reaches, a MeshPart's InitialSize, is stored as the engine stores it, so a
            // Clone, a loopback client's copy and the recorder carry the file's value as they carry any other)
            // (a NetAssetRef, a solid's mesh in SolidMeshHolder, has no engine value: kept as the file holds it, not dropped)
            let modeled = |text: &str| {
                reflection.name_id(text).filter(|&name_id| {
                    reflection.class_property(class, name_id).is_some_and(|property| &*property.engine_type_name != "NetAssetRef")
                        || crate::reflection::ENGINE_ONLY.contains(&text)
                })
            };
            // (a name rbx-dom files the file's property under that the engine does not have, under the name the file holds it
            // as when the engine has that one: StyleRule.Properties as PropertiesSerialize, StarterPlayer.AvatarJointUpgrade as
            // AvatarJointUpgrade_SerializedRollout, the names a 0.747 engine stores, which rbx-dom's database makes aliases since 741)
            match modeled(text).or_else(|| dom_serialized_name(&reflection.class(class).name, text).and_then(modeled)) {
                Some(name_id) => PropertyPlan::Modeled(name_id),
                None => PropertyPlan::Unmodeled,
            }
        })
    }

    #[doc(hidden)]
    pub fn enum_value(&mut self, reflection: &Reflection, class_name: rbx_dom_weak::Ustr, property: rbx_dom_weak::Ustr, item: u32) -> Option<EnumItemId> {
        *self.enums.entry((class_name, property, item)).or_insert_with(|| match dom_enum_value(reflection, class_name.as_str(), property.as_str(), item) {
            Some(Value::EnumItem(item)) => Some(item),
            _ => None,
        })
    }

    #[doc(hidden)]
    pub fn content(&mut self, reflection: &Reflection, class: ClassId) -> Rc<[ContentSibling]> {
        self.content
            .entry(class)
            .or_insert_with(|| {
                let sibling = |id: NameId, content: &str, number: bool| ContentSibling {
                    id,
                    name: rbx_dom_weak::ustr(reflection.name(id)),
                    content: rbx_dom_weak::ustr(content),
                    number,
                };
                let mut siblings: Vec<ContentSibling> =
                    reflection.content_siblings(class).into_iter().map(|(string, content)| sibling(string, reflection.name(content), false)).collect();
                // (an asset id rbx-dom's database migrates to a Content property on read that the name rule above does not pair:
                // CharacterMesh's numeric MeshId, BaseTextureId and OverlayTextureId, which a 0.747 engine reads from MeshContent,
                // BaseTextureContent and OverlayTextureContent, so a file's value reaches them)
                for (old, new) in dom_content_migrations(&reflection.class(class).name) {
                    let Some(id) = reflection.name_id(old) else { continue };
                    let number = match reflection.class_property(class, id).map(|info| info.script_type) {
                        Some(ScriptType::String) => false,
                        Some(ScriptType::Number) => true,
                        _ => continue,
                    };
                    if !siblings.iter().any(|known| known.id == id) {
                        siblings.push(sibling(id, new, number));
                    }
                }
                siblings.into()
            })
            .clone()
    }

    #[doc(hidden)]
    pub fn script(&mut self, reflection: &Reflection, class: ClassId) -> bool {
        *self.scripts.entry(class).or_insert_with(|| reflection.is_a(class, "LuaSourceContainer"))
    }
}

/// A string or numeric asset id property and the Content property a file may hold its value in instead.
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct ContentSibling {
    #[doc(hidden)]
    pub id: NameId,
    #[doc(hidden)]
    pub name: rbx_dom_weak::Ustr,
    #[doc(hidden)]
    pub content: rbx_dom_weak::Ustr,
    /// An asset number (CharacterMesh.MeshId), read from an `rbxassetid://` uri
    #[doc(hidden)]
    pub number: bool,
}

/// The (old, new) property names of `class` that rbx-dom's database migrates from an asset id to one Content property when a
/// file is read (ContentIdToContent, Int64ToContent: a file's Decal.Texture lands in TextureContent, a CharacterMesh's MeshId in
/// MeshContent).
fn dom_content_migrations(class: &str) -> Vec<(&'static str, &'static str)> {
    use rbx_dom_weak::types::VariantType;
    use rbx_reflection::{DataType, PropertyKind, PropertySerialization};
    let Ok(database) = rbx_reflection_database::get() else { return Vec::new() };
    let Some(class) = database.classes.get(class) else { return Vec::new() };
    let mut pairs = Vec::new();
    for class in database.superclasses_iter(class) {
        for (&old, descriptor) in &class.properties {
            let PropertyKind::Canonical { serialization: PropertySerialization::Migrate(migration) } = &descriptor.kind else {
                continue;
            };
            let from_asset_id = matches!(descriptor.data_type, DataType::Value(VariantType::ContentId | VariantType::Int64));
            if let (true, &[new]) = (from_asset_id, migration.new_property_names())
                && class.properties.get(new).is_some_and(|target| matches!(target.data_type, DataType::Value(VariantType::Content)))
            {
                pairs.push((old, new));
            }
        }
    }
    crate::sort::ord(&mut pairs);
    pairs
}

/// The name a file holds `property` of `class` under, when rbx-dom's database names another one (its `SerializesAs`).
fn dom_serialized_name(class: &str, property: &str) -> Option<&'static str> {
    let database = rbx_reflection_database::get().ok()?;
    let class = database.classes.get(class)?;
    database.superclasses_iter(class).find_map(|class| match &class.properties.get(property)?.kind {
        rbx_reflection::PropertyKind::Canonical { serialization: rbx_reflection::PropertySerialization::SerializesAs(name) } => Some(*name),
        _ => None,
    })
}

/// Distinct entries by their bits (-0 and 0, or two NaNs, stay apart): most properties of a model's
/// instances repeat a few values, names and strings.
#[doc(hidden)]
pub struct Distinct<T> {
    #[doc(hidden)]
    pub items: Vec<T>,
    index: FxHashMap<Box<[u8]>, u32>,
}

impl<T> Default for Distinct<T> {
    fn default() -> Self {
        Self { items: Vec::new(), index: FxHashMap::default() }
    }
}

impl<T> Distinct<T> {
    /// `item`'s index: an equal one's when `key` (its bits; None: not shared) was added before.
    #[doc(hidden)]
    pub fn add(&mut self, key: Option<&[u8]>, item: impl FnOnce() -> T) -> u32 {
        if let Some(key) = key {
            if let Some(&found) = self.index.get(key) {
                return found;
            }
            self.index.insert(key.into(), self.items.len() as u32);
        }
        self.items.push(item());
        self.items.len() as u32 - 1
    }
}

/// The text of a plan being converted: distinct byte strings, one after another.
#[derive(Default)]
#[doc(hidden)]
pub struct Text {
    #[doc(hidden)]
    pub bytes: Vec<u8>,
    index: FxHashMap<Box<[u8]>, Span>,
}

impl Text {
    #[doc(hidden)]
    pub fn add(&mut self, bytes: &[u8]) -> Span {
        if let Some(&span) = self.index.get(bytes) {
            return span;
        }
        let span = Span { start: self.bytes.len() as u32, len: bytes.len() as u32 };
        self.bytes.extend_from_slice(bytes);
        self.index.insert(bytes.into(), span);
        span
    }
}

fn put_f32s(key: &mut Vec<u8>, values: &[f32]) {
    for value in values {
        key.extend_from_slice(&value.to_bits().to_le_bytes());
    }
}

/// A plan value's bits in `key` (cleared first); false for a value that is not shared.
#[doc(hidden)]
pub fn value_key(value: &PlanVal, key: &mut Vec<u8>) -> bool {
    key.clear();
    match value {
        PlanVal::Nil => key.push(0),
        PlanVal::Bool(b) => key.extend_from_slice(&[1, *b as u8]),
        PlanVal::Number(n) => {
            key.push(2);
            key.extend_from_slice(&n.to_bits().to_le_bytes());
        }
        PlanVal::EnumItem(item) => {
            key.push(3);
            key.extend_from_slice(&item.to_le_bytes());
        }
        PlanVal::UDim(u) => {
            key.push(4);
            put_f32s(key, &[u.scale]);
            key.extend_from_slice(&u.offset.to_le_bytes());
        }
        PlanVal::UDim2(u) => {
            key.push(5);
            put_f32s(key, &[u.x.scale, u.y.scale]);
            key.extend_from_slice(&u.x.offset.to_le_bytes());
            key.extend_from_slice(&u.y.offset.to_le_bytes());
        }
        PlanVal::Vector2(v) => {
            key.push(6);
            put_f32s(key, &[v.x, v.y]);
        }
        PlanVal::Vector3(v) => {
            key.push(7);
            put_f32s(key, &[v.x, v.y, v.z]);
        }
        PlanVal::Color3(c) => {
            key.push(8);
            put_f32s(key, &[c.r, c.g, c.b]);
        }
        PlanVal::Rect(r) => {
            key.push(9);
            put_f32s(key, &[r.min.x, r.min.y, r.max.x, r.max.y]);
        }
        PlanVal::NumberRange(r) => {
            key.push(10);
            put_f32s(key, &[r.min, r.max]);
        }
        PlanVal::Text(span) => {
            key.push(11);
            key.extend_from_slice(&span.start.to_le_bytes());
            key.extend_from_slice(&span.len.to_le_bytes());
        }
        PlanVal::CFrame(c) => {
            key.push(12);
            let (p, o) = (c.position, c.orientation);
            put_f32s(key, &[p.x, p.y, p.z, o.x.x, o.x.y, o.x.z, o.y.x, o.y.y, o.y.z, o.z.x, o.z.y, o.z.z]);
        }
        PlanVal::Other(index) => {
            key.push(13);
            key.extend_from_slice(&index.to_le_bytes());
        }
    }
    true
}

/// An unmodeled value's bits in `key` (cleared first); false for one that is not shared.
#[doc(hidden)]
pub fn variant_key(variant: &Variant, key: &mut Vec<u8>) -> bool {
    key.clear();
    match variant {
        Variant::String(s) => {
            key.push(0);
            key.extend_from_slice(s.as_bytes());
        }
        Variant::BinaryString(s) => {
            key.push(1);
            key.extend_from_slice(s.as_ref());
        }
        Variant::ContentId(s) => {
            key.push(2);
            key.extend_from_slice(s.as_str().as_bytes());
        }
        Variant::SharedString(s) => {
            key.push(3);
            key.extend_from_slice(s.hash().as_bytes());
        }
        // (an unpublished solid's mesh: its copies hold it once)
        Variant::NetAssetRef(s) => {
            key.push(15);
            key.extend_from_slice(s.hash().as_bytes());
        }
        Variant::Bool(b) => key.extend_from_slice(&[4, *b as u8]),
        Variant::Int32(n) => {
            key.push(5);
            key.extend_from_slice(&n.to_le_bytes());
        }
        Variant::Int64(n) => {
            key.push(6);
            key.extend_from_slice(&n.to_le_bytes());
        }
        Variant::Float32(n) => {
            key.push(7);
            put_f32s(key, &[*n]);
        }
        Variant::Float64(n) => {
            key.push(8);
            key.extend_from_slice(&n.to_bits().to_le_bytes());
        }
        Variant::Enum(item) => {
            key.push(9);
            key.extend_from_slice(&item.to_u32().to_le_bytes());
        }
        Variant::Vector3(v) => {
            key.push(10);
            put_f32s(key, &[v.x, v.y, v.z]);
        }
        Variant::Content(content) => {
            key.push(11);
            match content.value() {
                dom::ContentType::None => key.push(0),
                dom::ContentType::Uri(uri) => {
                    key.push(1);
                    key.extend_from_slice(uri.as_bytes());
                }
                _ => return false,
            }
        }
        Variant::NumberSequence(sequence) => {
            key.push(12);
            for point in &sequence.keypoints {
                put_f32s(key, &[point.time, point.value, point.envelope]);
            }
        }
        Variant::ColorSequence(sequence) => {
            key.push(13);
            for point in &sequence.keypoints {
                put_f32s(key, &[point.time, point.color.r, point.color.g, point.color.b]);
            }
        }
        Variant::BrickColor(color) => {
            key.push(14);
            key.extend_from_slice(&(*color as u16).to_le_bytes());
        }
        _ => return false,
    }
    true
}

/// A converted value of a model property: a plan value, a reference to another node, or nothing.
#[doc(hidden)]
pub enum Converted {
    Value(PlanVal),
    Instance(u32),
}

/// `variant` as a plan value (what [`value::from_dom`] makes of it, kept without shared pointers).
#[doc(hidden)]
pub fn plan_val(reflection: &Reflection, text: &mut Text, floats: &mut Vec<f32>, others: &mut Distinct<FlatVariant>, key: &mut Vec<u8>, variant: &Variant) -> Option<PlanVal> {
    Some(match variant {
        Variant::String(s) => PlanVal::Text(text.add(s.as_bytes())),
        Variant::BinaryString(s) => PlanVal::Text(text.add(s.as_ref())),
        // (StyleRule.PropertiesSerialize, which rbx-dom reads as attributes: its bytes, value::attribute_bytes)
        Variant::Attributes(attributes) => PlanVal::Text(text.add(&value::attribute_bytes(attributes))),
        Variant::ContentId(s) => PlanVal::Text(text.add(s.as_str().as_bytes())),
        Variant::CFrame(c) | Variant::OptionalCFrame(Some(c)) => PlanVal::CFrame(*c),
        other => match value::from_dom(reflection, other)? {
            Value::Nil => PlanVal::Nil,
            Value::Bool(b) => PlanVal::Bool(b),
            Value::Number(n) => PlanVal::Number(n),
            Value::EnumItem(item) => PlanVal::EnumItem(item),
            Value::UDim(u) => PlanVal::UDim(u),
            Value::UDim2(u) => PlanVal::UDim2(u),
            Value::Vector2(v) => PlanVal::Vector2(v),
            Value::Vector3(v) => PlanVal::Vector3(v),
            Value::Color3(c) => PlanVal::Color3(c),
            Value::Rect(r) => PlanVal::Rect(r),
            Value::NumberRange(r) => PlanVal::NumberRange(r),
            _ => {
                let shareable = variant_key(other, key);
                PlanVal::Other(others.add(shareable.then_some(key.as_slice()), || FlatVariant::new(other, text, floats)))
            }
        },
    })
}

/// The strings an instantiation made of a plan's text, by span, and the values it made of the plan's
/// distinct values, by index (each made once).
#[derive(Default)]
pub struct Texts {
    #[doc(hidden)]
    pub made: FxHashMap<u64, Str>,
    #[doc(hidden)]
    pub values: Vec<Option<Value>>,
}

/// The properties a model file held that the engine does not model (a MeshPart's physics data, ...),
/// kept as read so an instance made of it can be written back out.
#[derive(Clone, Debug)]
pub struct Unmodeled {
    #[doc(hidden)]
    pub table: Arc<UnmodeledTable>,
    #[doc(hidden)]
    pub span: Span,
}

impl Unmodeled {
    fn field(&self, name: &str) -> Option<&FlatVariant> {
        let entry = self.table.entries[self.span.range()].iter()
            .find(|entry| &self.table.text[entry.name.range()] == name.as_bytes())?;
        let UnmodeledValue::Shared(index) = entry.value()? else { return None };
        self.table.values.get(index as usize)
    }

    #[doc(hidden)]
    pub fn plain(&self, name: &str) -> Option<&Variant> {
        match self.field(name)? {
            FlatVariant::Plain(value) => Some(value),
            _ => None,
        }
    }

    /// Borrow a saved physics stream in place, including when its plan is memory-mapped.
    #[doc(hidden)]
    pub fn bytes(&self, name: &str) -> Option<&[u8]> {
        match self.field(name)? {
            FlatVariant::SharedString(span) | FlatVariant::BinaryString(span) => Some(&self.table.text[span.range()]),
            _ => None,
        }
    }

    /// `entries` (name, value), in their order, as values an instance holds
    #[doc(hidden)]
    pub fn of(entries: &[(String, Variant)]) -> Unmodeled {
        let mut text = Text::default();
        let mut floats: Vec<f32> = Vec::new();
        let mut values: Vec<FlatVariant> = Vec::new();
        let mut list: Vec<UnmodeledEntry> = Vec::with_capacity(entries.len());
        for (name, value) in entries {
            let value = match value {
                Variant::UniqueId(id) => UnmodeledValue::Id(*id),
                other => {
                    values.push(FlatVariant::new(other, &mut text, &mut floats));
                    UnmodeledValue::Shared(values.len() as u32 - 1)
                }
            };
            list.push(UnmodeledEntry::new(text.add(name.as_bytes()), &value));
        }
        let span = Span { start: 0, len: list.len() as u32 };
        Unmodeled { table: Arc::new(UnmodeledTable { entries: list.into(), values: values.into(), text: text.bytes.into(), floats: floats.into() }), span }
    }

    /// (name, value) of each, in the file's order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, Variant)> + '_ {
        self.iter_but(|_| false)
    }

    /// [`Unmodeled::iter`] without the names `left` is true for, whose values are not copied out.
    #[doc(hidden)]
    pub fn iter_but<'a>(&'a self, left: impl Fn(&str) -> bool + 'a) -> impl Iterator<Item = (&'a str, Variant)> + 'a {
        self.table.entries[self.span.range()].iter().filter_map(move |entry| {
            let name = std::str::from_utf8(&self.table.text[entry.name.range()]).unwrap_or_default();
            if left(name) {
                return None;
            }
            let value = match entry.value() {
                Some(UnmodeledValue::Id(id)) => Variant::UniqueId(id),
                Some(UnmodeledValue::Shared(index)) => self.table.values[index as usize].variant(&self.table.text, &self.table.floats),
                None => Variant::String(String::new()),
            };
            Some((name, value))
        })
    }
}

/// A reference to a node's instance: nil for a node an import never makes (a loose bundle's root).
#[doc(hidden)]
pub fn made_or_nil(id: InstanceId) -> Value {
    if id == UNMADE { Value::Nil } else { Value::Instance(id) }
}

#[doc(hidden)]
pub const UNMADE: InstanceId = InstanceId { index: u32::MAX, generation: u32::MAX };

/// Where a lazy import puts what it makes at once.
#[doc(hidden)]
pub enum Placing {
    /// The plan's roots, as children of this instance
    Roots(InstanceId),
    /// The plan's one root is this instance (which takes the root's class and values)
    As(InstanceId),
    /// The children of the plan's one root, as children of this instance (the root is not made)
    Members(InstanceId),
}

#[doc(hidden)]
pub fn full_dom_name(model: &WeakDom, referent: Ref) -> String {
    let mut parts = Vec::new();
    let mut current = model.get_by_ref(referent);
    while let Some(instance) = current {
        if instance.referent() == model.root_ref() {
            break;
        }
        parts.push(instance.name.clone());
        current = model.get_by_ref(instance.parent());
    }
    parts.reverse();
    parts.join(".")
}
