//! What the reflection knows about members beyond what the engine runs on: methods, events and callbacks with their
//! parameters, types, permits and display data, rbx-dom's tags and serialization, and the lookups an editor needs
//! (re-exported from [`crate::reflection`], whose module documentation has an example).
//!
//! The engine itself reads none of this. A method's, event's or callback's info is built on the first call that asks for
//! one (the compiled-in dump is read again for it, some milliseconds), so an engine that never asks boots as it did.

use std::{borrow::Cow, fmt, marker::PhantomData, ptr};

use rbx_dom_weak::types::{self as dom, Variant};
use rustc_hash::FxHashMap;
use serde::de::{self, Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};

use super::{
    BEHAVIOR_METHODS, BEHAVIOR_PROPERTIES, ClassId, ClassInfo, DumpEnumItem, EnumId, EnumInfo, EnumItemId, EnumItemInfo, ITEM_ALIASES, NameId,
    PropertyInfo, Reflection, ScriptType, engine_type, list, text,
};
use crate::value::Value;

/// Where the reflection's knowledge of a member comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MemberOrigin {
    /// Studio's ReflectionService, as `data/reflection.json` records it: every field this module describes.
    Dump,
    /// rbx-dom's database, for a class the dump does not list (Player, UserGameSettings): a property's type and
    /// [`DomProperty`] data, but no display data or permits.
    RbxDom,
    /// The engine's own lists: a member the dump leaves out that the engine has (measured, or documented by Roblox), such as
    /// Player's methods (Kick, GetMouse, LoadCharacter), scripts' Source and BindableFunction.OnInvoke. Its name and class are
    /// known, and a property's type; a method's, event's or callback's parameters and types are not (r-engine records none: its
    /// `parameters` are empty and its `returns` is `None`), and it has no permits or display data.
    Engine,
}

/// The kind of a member.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MemberKind {
    Property,
    Method,
    Event,
    Callback,
}

/// Display data as the dump records it (ReflectionService's `Display`): (key, text) pairs. Studio fills two keys:
/// `Category`, the group the Properties panel files a property under (every class and property of the dump has one), and
/// `DeprecationMessage`, present on a deprecated class or member (its text may be empty).
pub type DisplayData = Box<[(Box<str>, Box<str>)]>;

/// The text of `key` in display data.
pub fn display_text<'a>(display: &'a [(Box<str>, Box<str>)], key: &str) -> Option<&'a str> {
    display.iter().find(|(name, _)| &**name == key).map(|(_, text)| &**text)
}

/// Display data from the dump's `display` table (`[]` when empty).
#[doc(hidden)]
pub fn display_from_json(value: Option<&serde_json::Value>) -> DisplayData {
    match value {
        Some(serde_json::Value::Object(display)) => {
            display.iter().filter_map(|(key, value)| Some((key.as_str().into(), value.as_str()?.into()))).collect()
        }
        _ => Box::new([]),
    }
}

macro_rules! display_accessors {
    ($($owner:ty),* $(,)?) => {$(
        impl $owner {
            /// The group Studio's Properties panel and the API reference file it under (`Display.Category`: "Appearance",
            /// "Data", "Behavior"); `None` where the dump records none (members other than properties, classes only
            /// rbx-dom describes).
            pub fn category(&self) -> Option<&str> {
                display_text(&self.display, "Category")
            }

            /// Why it is deprecated and what to use instead (`Display.DeprecationMessage`: "Use `GetChildren` instead."), when
            /// it is deprecated. The text may be empty: a deprecated item need not say why.
            pub fn deprecation_message(&self) -> Option<&str> {
                display_text(&self.display, "DeprecationMessage")
            }

            /// Whether the dump marks it deprecated (it has a [`Self::deprecation_message`], empty or not).
            pub fn is_deprecated(&self) -> bool {
                self.deprecation_message().is_some()
            }
        }
    )*};
}

display_accessors!(ClassInfo, PropertyInfo, MethodInfo, EventInfo, CallbackInfo);

/// The actions the dump records permits for: their names are kept without an allocation of their own.
const ACTIONS: &[&str] = &["New", "GetService", "Read", "Write", "ReadParallel", "WriteParallel", "Call", "CallParallel", "Listen", "ListenParallel"];

/// What a game script may do with a class or member, and the security capabilities each action needs: ReflectionService's
/// `Permits` as the dump records them. The actions are `New` and `GetService` for a class, `Read`, `Write` and
/// `ReadParallel` for a property, `Call` and `CallParallel` for a method and `Listen` for an event. An action a game script
/// may not take is absent: a member only plugins or Roblox's own scripts use permits nothing (Selection:Get), and a
/// read-only property has no `Write`. A method has `CallParallel` when a parallel (desynchronized) thread may call it, as
/// Roblox's API reference marks it thread safe (GetChildren and Raycast have it, WaitForChild and Destroy do not); only 38
/// controller properties have `ReadParallel`, so its absence says nothing about a property (BasePart.Position, read safe in
/// the API reference, has none). Each action's capabilities are the text `tostring` gives its SecurityCapabilities: empty
/// when it needs none, else their names joined by ` | ` (`"Basic | UI"`), which a sandboxed script must have.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Permits(Box<[(Cow<'static, str>, Box<str>)]>);

impl Permits {
    /// The dump's `permits` table (`[]` when empty), in action order.
    #[doc(hidden)]
    pub fn from_json(value: Option<&serde_json::Value>) -> Permits {
        let Some(serde_json::Value::Object(map)) = value else { return Permits::default() };
        let mut permits: Vec<(Cow<'static, str>, Box<str>)> = map
            .iter()
            .filter_map(|(action, capabilities)| {
                let action = match ACTIONS.iter().find(|known| **known == action.as_str()) {
                    Some(known) => Cow::Borrowed(*known),
                    None => Cow::Owned(action.clone()),
                };
                Some((action, capabilities.as_str()?.into()))
            })
            .collect();
        crate::sort::by(&mut permits, |a, b| a.0.cmp(&b.0));
        Permits(permits.into_boxed_slice())
    }

    /// The capabilities text of `action` ("" when it needs none), or `None` when a game script may not take it.
    pub fn get(&self, action: &str) -> Option<&str> {
        self.0.iter().find(|(name, _)| name == action).map(|(_, capabilities)| &**capabilities)
    }

    /// Whether a game script may take `action` (with the capabilities it needs, when sandboxed).
    pub fn allows(&self, action: &str) -> bool {
        self.get(action).is_some()
    }

    /// The names of the capabilities `action` needs (`"Basic | UI"`: Basic, UI); none when it needs none or is not
    /// permitted at all (tell the two apart with [`Self::allows`]).
    pub fn capabilities(&self, action: &str) -> impl Iterator<Item = &str> {
        self.get(action).unwrap_or("").split('|').map(str::trim).filter(|name| !name.is_empty())
    }

    /// Every (action, capabilities text) pair, in action name order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(action, capabilities)| (&**action, &**capabilities))
    }

    /// No action is permitted.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A member's type as ReflectionService gives it (ReflectedType).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TypeInfo {
    /// The type a script sees (`ScriptType`): "number", "string", "Instance", "Instances", "EnumItem", "Tuple",
    /// "RaycastResult?" (`?`: it may be nil). Empty where the dump names none: a method that returns nothing (engine type
    /// "Void") and some engine types scripts see as themselves ("Variant", "User").
    pub script: Box<str>,
    /// The engine's own type (`EngineType`): "float", "int64", "bool", "RefType", "Instance", "Void", "Variant".
    pub engine: Box<str>,
    /// The enum an EnumItem type is of (`EnumType`).
    pub enum_name: Option<Box<str>>,
    /// The class an Instance or Instances type names (`InstanceType`): Model.PrimaryPart's is BasePart, the argument of
    /// BasePart.Touched BasePart, the result of GetChildren Instance.
    pub instance_type: Option<Box<str>>,
}

impl TypeInfo {
    fn from_json(value: Option<&serde_json::Value>) -> TypeInfo {
        let field = |key: &str| text(value.and_then(|value| value.get(key)));
        TypeInfo {
            script: field("script").unwrap_or("").into(),
            engine: field("engine").unwrap_or("").into(),
            enum_name: field("enum").map(Into::into),
            instance_type: field("instance").map(Into::into),
        }
    }
}

/// A parameter of a method, event or callback.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ParameterInfo {
    /// Its name as Roblox's API names it (`recursive`, `timeOut`)
    pub name: Box<str>,
    pub type_info: TypeInfo,
    /// Its `DefaultValue`, encoded as the dump encodes defaults (docs/engine.md "Data files"): a JSON number, string or
    /// boolean, or an object whose `$t` names the type (`{"$t": "EnumItem", "e": "OutfitType", "n": "All"}`, `{"$t":
    /// "Vector3", "v": [0, 0, 0]}`; a table's items under `v`, a datatype r-engine has no encoding for as `tostring` writes it
    /// under `s`). `None` where ReflectionService gives none, which does not make the parameter required: the dump does not
    /// say which are optional (WaitForChild's timeOut has no default). [`Reflection::parameter_default`] decodes it.
    pub default: Option<serde_json::Value>,
}

impl ParameterInfo {
    fn from_json(value: &serde_json::Value) -> ParameterInfo {
        ParameterInfo {
            name: text(value.get("name")).unwrap_or("").into(),
            type_info: TypeInfo::from_json(value.get("type")),
            default: value.get("default").cloned(),
        }
    }

    /// The default as Luau would write it, for a signature (`false`, `1`, `""`, `Enum.OutfitType.All`,
    /// `Vector3.new(0, 0, 0)`, `{}`); `None` where there is none.
    pub fn default_text(&self) -> Option<String> {
        self.default.as_ref().map(luau_text)
    }
}

#[inline(never)]
fn luau_text(value: &serde_json::Value) -> String {
    use serde_json::Value as J;
    match value {
        J::String(text) => format!("{text:?}"),
        J::Object(object) => match (object.get("$t").and_then(J::as_str), object.get("v"), object.get("s")) {
            (Some("EnumItem"), _, _) => format!("Enum.{}.{}", text(object.get("e")).unwrap_or("?"), text(object.get("n")).unwrap_or("?")),
            (Some("number"), _, Some(J::String(special))) => match special.as_str() {
                "inf" => "math.huge".into(),
                "-inf" => "-math.huge".into(),
                _ => "0/0".into(),
            },
            (Some("table"), Some(J::Object(items)), _) => {
                let mut parts: Vec<String> = items.iter().map(|(key, item)| format!("{key} = {}", luau_text(item))).collect();
                crate::sort::ord(&mut parts);
                format!("{{{}}}", parts.join(", "))
            }
            (Some("table"), _, _) => "{}".into(),
            (Some(kind), Some(J::Array(parts)), _) => {
                let parts: Vec<String> = parts.iter().map(luau_text).collect();
                format!("{kind}.new({})", parts.join(", "))
            }
            (Some(kind), Some(part), _) => format!("{kind}.new({})", luau_text(part)),
            (_, _, Some(J::String(written))) => written.clone(),
            _ => value.to_string(),
        },
        other => other.to_string(),
    }
}

/// A method of a class (ReflectedMethod).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MethodInfo {
    pub name: NameId,
    /// The class that declares it
    pub owner: ClassId,
    /// Its parameters in order (none for a [`MemberOrigin::Engine`] method, whose parameters are not recorded)
    pub parameters: Box<[ParameterInfo]>,
    /// What it returns (`ReturnType`); `None` for a [`MemberOrigin::Engine`] method
    pub returns: Option<TypeInfo>,
    /// `Call` and `CallParallel`, with their capabilities ([`Permits`])
    pub permits: Permits,
    /// Its display data ([`DisplayData`]: a DeprecationMessage when deprecated)
    pub display: DisplayData,
    pub origin: MemberOrigin,
}

impl MethodInfo {
    /// A game script may call it from a parallel (desynchronized) thread: the dump permits `CallParallel`, as it does the
    /// methods Roblox's API reference marks thread safe.
    pub fn callable_in_parallel(&self) -> bool {
        self.permits.allows("CallParallel")
    }
}

/// An event of a class (ReflectedEvent): the RBXScriptSignal `instance.<Name>` reads.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct EventInfo {
    pub name: NameId,
    /// The class that declares it
    pub owner: ClassId,
    /// The values it fires with, in order
    pub parameters: Box<[ParameterInfo]>,
    /// `Listen`, with its capabilities ([`Permits`])
    pub permits: Permits,
    /// Its display data ([`DisplayData`]: a DeprecationMessage when deprecated)
    pub display: DisplayData,
    pub origin: MemberOrigin,
}

/// A callback of a class: a function a script assigns for the engine to call (`BindableFunction.OnInvoke`).
/// ReflectionService lists no callbacks (Studio 0.747 has no GetCallbacksOfClass), so every callback is a
/// [`MemberOrigin::Engine`] one, whose parameters and return type are not recorded.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CallbackInfo {
    pub name: NameId,
    /// The class that declares it
    pub owner: ClassId,
    pub parameters: Box<[ParameterInfo]>,
    pub returns: Option<TypeInfo>,
    pub permits: Permits,
    pub display: DisplayData,
    pub origin: MemberOrigin,
}

/// A member of a class, of any kind.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum ReflectedMember<'a> {
    Property(&'a PropertyInfo),
    Method(&'a MethodInfo),
    Event(&'a EventInfo),
    Callback(&'a CallbackInfo),
}

impl PartialEq for ReflectedMember<'_> {
    /// The same member (the same entry of the reflection, not an equal one).
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Property(a), Self::Property(b)) => ptr::eq(*a, *b),
            (Self::Method(a), Self::Method(b)) => ptr::eq(*a, *b),
            (Self::Event(a), Self::Event(b)) => ptr::eq(*a, *b),
            (Self::Callback(a), Self::Callback(b)) => ptr::eq(*a, *b),
            _ => false,
        }
    }
}

impl<'a> ReflectedMember<'a> {
    pub fn kind(&self) -> MemberKind {
        match self {
            Self::Property(_) => MemberKind::Property,
            Self::Method(_) => MemberKind::Method,
            Self::Event(_) => MemberKind::Event,
            Self::Callback(_) => MemberKind::Callback,
        }
    }

    pub fn name(&self) -> NameId {
        match self {
            Self::Property(info) => info.name,
            Self::Method(info) => info.name,
            Self::Event(info) => info.name,
            Self::Callback(info) => info.name,
        }
    }

    /// The class that declares it.
    pub fn owner(&self) -> ClassId {
        match self {
            Self::Property(info) => info.owner,
            Self::Method(info) => info.owner,
            Self::Event(info) => info.owner,
            Self::Callback(info) => info.owner,
        }
    }

    pub fn display(&self) -> &'a [(Box<str>, Box<str>)] {
        match self {
            Self::Property(info) => &info.display,
            Self::Method(info) => &info.display,
            Self::Event(info) => &info.display,
            Self::Callback(info) => &info.display,
        }
    }

    /// `Display.Category` (properties have one; [`DisplayData`]).
    pub fn category(&self) -> Option<&'a str> {
        display_text(self.display(), "Category")
    }

    /// `Display.DeprecationMessage`, when it is deprecated ([`DisplayData`]).
    pub fn deprecation_message(&self) -> Option<&'a str> {
        display_text(self.display(), "DeprecationMessage")
    }

    pub fn is_deprecated(&self) -> bool {
        self.deprecation_message().is_some()
    }

    pub fn permits(&self) -> &'a Permits {
        match self {
            Self::Property(info) => &info.permits,
            Self::Method(info) => &info.permits,
            Self::Event(info) => &info.permits,
            Self::Callback(info) => &info.permits,
        }
    }

    pub fn origin(&self) -> MemberOrigin {
        match self {
            Self::Property(info) => info.origin,
            Self::Method(info) => info.origin,
            Self::Event(info) => info.origin,
            Self::Callback(info) => info.origin,
        }
    }

    /// Its parameters (none for a property).
    pub fn parameters(&self) -> &'a [ParameterInfo] {
        match self {
            Self::Property(_) => &[],
            Self::Method(info) => &info.parameters,
            Self::Event(info) => &info.parameters,
            Self::Callback(info) => &info.parameters,
        }
    }
}

/// A class's tags in rbx-dom's database (rbx_reflection_database, which takes them from an older Roblox API dump than
/// `data/reflection.json`'s: [`Reflection::dom_version`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ClassTags {
    pub deprecated: bool,
    /// Studio's Explorer and object browser hide it
    pub not_browsable: bool,
    pub not_creatable: bool,
    /// The server does not replicate it to clients
    pub not_replicated: bool,
    /// Replicated to its player only
    pub player_replicated: bool,
    pub service: bool,
    /// A `settings()` class
    pub settings: bool,
    /// A `UserSettings()` class
    pub user_settings: bool,
}

/// A property's tags in rbx-dom's database ([`ClassTags`] says which).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct PropertyTags {
    pub deprecated: bool,
    /// Studio's Properties panel does not show it
    pub hidden: bool,
    /// The object browser does not list it
    pub not_browsable: bool,
    /// The server does not replicate it to clients
    pub not_replicated: bool,
    pub not_scriptable: bool,
    pub read_only: bool,
    pub write_only: bool,
}

/// What scripts may do with a property, by rbx-dom's database.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Scriptability {
    None,
    Read,
    Write,
    ReadWrite,
    /// Scripts reach it, but through a path of its own (rbx-dom handles it specially: Model.Scale, Terrain.MaterialColors)
    Custom,
}

/// How a place or model file stores a property, by rbx-dom's database.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Serialization {
    /// Under its own name
    Serializes,
    /// Not at all
    DoesNotSerialize,
    /// Under another name (BasePart.Size as `size`)
    SerializesAs(&'static str),
    /// Files hold it as the properties it is migrated to on load (TextLabel.Font as FontFace, UICorner.CornerRadius as its
    /// four corner radii)
    MigratesTo(&'static [&'static str]),
    /// It is another name of the property named here (BasePart.Color is Color3uint8 in files): files hold that one
    AliasFor(&'static str),
}

/// rbx-dom's description of a property: what its database (an older Roblox API dump, [`Reflection::dom_version`]) adds
/// to the dump's, for reading and writing place and model files.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DomProperty {
    pub name: &'static str,
    /// The class rbx-dom files it under
    pub class: &'static str,
    /// Its datatype as rbx-dom stores it (`Vector3`, `Float32`, `Enum.Material`, `BinaryString`)
    pub data_type: Option<Box<str>>,
    pub tags: PropertyTags,
    pub scriptability: Scriptability,
    pub serialization: Serialization,
}

fn dom_property(class: &'static str, name: &'static str, descriptor: &'static rbx_reflection::PropertyDescriptor<'static>) -> DomProperty {
    use rbx_reflection::{PropertyKind, PropertySerialization, PropertyTag as T};
    let has = |tag| descriptor.tags.contains(&tag);
    DomProperty {
        name,
        class,
        data_type: super::lune_datatype_name(&descriptor.data_type).map(Into::into),
        tags: PropertyTags {
            deprecated: has(T::Deprecated),
            hidden: has(T::Hidden),
            not_browsable: has(T::NotBrowsable),
            not_replicated: has(T::NotReplicated),
            not_scriptable: has(T::NotScriptable),
            read_only: has(T::ReadOnly),
            write_only: has(T::WriteOnly),
        },
        scriptability: match descriptor.scriptability {
            rbx_reflection::Scriptability::None => Scriptability::None,
            rbx_reflection::Scriptability::Read => Scriptability::Read,
            rbx_reflection::Scriptability::Write => Scriptability::Write,
            rbx_reflection::Scriptability::ReadWrite => Scriptability::ReadWrite,
            _ => Scriptability::Custom,
        },
        serialization: match &descriptor.kind {
            PropertyKind::Alias { alias_for } => Serialization::AliasFor(alias_for),
            PropertyKind::Canonical { serialization } => match serialization {
                PropertySerialization::Serializes => Serialization::Serializes,
                PropertySerialization::SerializesAs(other) => Serialization::SerializesAs(other),
                PropertySerialization::Migrate(migration) => Serialization::MigratesTo(migration.new_property_names()),
                _ => Serialization::DoesNotSerialize,
            },
            _ => Serialization::DoesNotSerialize,
        },
    }
}

/// The methods, events and callbacks of every class, and the properties it has only through behaviours, built on first use
/// ([`Reflection::members`]).
#[derive(Debug, Default)]
#[doc(hidden)]
pub struct Members {
    methods: Vec<MethodInfo>,
    events: Vec<EventInfo>,
    callbacks: Vec<CallbackInfo>,
    /// [`BEHAVIOR_PROPERTIES`] as properties ([`MemberOrigin::Engine`])
    properties: Vec<PropertyInfo>,
    /// Per class: where its own methods, events, callbacks and behaviour properties are in the lists above (start, end), in
    /// its order
    own: Vec<[(u32, u32); 4]>,
    /// (declaring class, name) to the index in each list
    declared: [FxHashMap<(ClassId, NameId), u32>; 4],
}

const METHODS: usize = 0;
const EVENTS: usize = 1;
const CALLBACKS: usize = 2;
const PROPERTIES: usize = 3;

/// A class's own entries of one kind in the dump, by name (the first of a name).
fn by_name(list: Option<&serde_json::Value>) -> FxHashMap<&str, &serde_json::Value> {
    let mut found = FxHashMap::default();
    for member in super::list(list) {
        if let Some(name) = text(member.get("name")) {
            found.entry(name).or_insert(member);
        }
    }
    found
}

impl Members {
    /// The members of every class of `reflection`, from the dump it was read from: its own lists give each class's
    /// members and order (then the methods and properties it has only through behaviours), the dump's entry the rest (an
    /// engine member has none). The load made class n of the dump's n-th entry with a name, so entries are matched by place.
    #[inline(never)]
    pub(super) fn build(reflection: &Reflection, dump: &[u8]) -> Members {
        let classes = serde_json::from_slice::<MemberDump>(dump).map(|dump| dump.classes).unwrap_or_default();
        let entries: Vec<&MemberClass> = classes.iter().filter(|class| text(class.name.as_ref()).is_some()).collect();
        let mut members = Members::default();
        for class in &reflection.classes {
            let entry = if class.reflected { entries.get(class.id as usize).copied() } else { None };
            let parameters = |member: Option<&serde_json::Value>| -> Box<[ParameterInfo]> {
                list(member.and_then(|member| member.get("parameters"))).iter().map(ParameterInfo::from_json).collect()
            };
            let permits = |member: Option<&serde_json::Value>| Permits::from_json(member.and_then(|member| member.get("permits")));
            let display = |member: Option<&serde_json::Value>| display_from_json(member.and_then(|member| member.get("display")));
            let origin = |member: Option<&serde_json::Value>| if member.is_some() { MemberOrigin::Dump } else { MemberOrigin::Engine };
            let mut own = [(0u32, 0u32); 4];

            let dumped = by_name(entry.and_then(|entry| entry.methods.as_ref()));
            own[METHODS].0 = members.methods.len() as u32;
            let behaviour_methods = BEHAVIOR_METHODS
                .iter()
                .filter(|(owner, _)| *owner == &*class.name)
                .flat_map(|(_, names)| names.iter())
                .filter_map(|name| reflection.name_id(name))
                .filter(|name| !class.own_methods.contains(name));
            for name in class.own_methods.iter().copied().chain(behaviour_methods) {
                let member = dumped.get(reflection.name(name)).copied();
                members.declared[METHODS].entry((class.id, name)).or_insert(members.methods.len() as u32);
                members.methods.push(MethodInfo {
                    name,
                    owner: class.id,
                    parameters: parameters(member),
                    returns: member.map(|member| TypeInfo::from_json(member.get("returns"))),
                    permits: permits(member),
                    display: display(member),
                    origin: origin(member),
                });
            }
            own[METHODS].1 = members.methods.len() as u32;

            let dumped = by_name(entry.and_then(|entry| entry.events.as_ref()));
            own[EVENTS].0 = members.events.len() as u32;
            for &name in &class.own_events {
                let member = dumped.get(reflection.name(name)).copied();
                members.declared[EVENTS].entry((class.id, name)).or_insert(members.events.len() as u32);
                members.events.push(EventInfo {
                    name,
                    owner: class.id,
                    parameters: parameters(member),
                    permits: permits(member),
                    display: display(member),
                    origin: origin(member),
                });
            }
            own[EVENTS].1 = members.events.len() as u32;

            let dumped = by_name(entry.and_then(|entry| entry.callbacks.as_ref()));
            own[CALLBACKS].0 = members.callbacks.len() as u32;
            for &name in &class.own_callbacks {
                let member = dumped.get(reflection.name(name)).copied();
                members.declared[CALLBACKS].entry((class.id, name)).or_insert(members.callbacks.len() as u32);
                members.callbacks.push(CallbackInfo {
                    name,
                    owner: class.id,
                    parameters: parameters(member),
                    returns: member.map(|member| TypeInfo::from_json(member.get("returns"))),
                    permits: permits(member),
                    display: display(member),
                    origin: origin(member),
                });
            }
            own[CALLBACKS].1 = members.callbacks.len() as u32;

            own[PROPERTIES].0 = members.properties.len() as u32;
            for &(owner, name, script_type, engine_type_name, read_only, serialized) in BEHAVIOR_PROPERTIES {
                let Some(name) = reflection.name_id(name).filter(|&name| owner == &*class.name && reflection.class_property(class.id, name).is_none())
                else {
                    continue;
                };
                members.declared[PROPERTIES].entry((class.id, name)).or_insert(members.properties.len() as u32);
                members.properties.push(PropertyInfo {
                    name,
                    script_type: ScriptType::parse(script_type),
                    script_type_name: script_type.into(),
                    engine_type: engine_type(engine_type_name),
                    engine_type_name: engine_type_name.into(),
                    enum_name: None,
                    enum_type: None,
                    read_only,
                    scriptable: true,
                    serialized,
                    owner: class.id,
                    instance_type: None,
                    instance_class: None,
                    display: Box::new([]),
                    permits: Permits::default(),
                    origin: MemberOrigin::Engine,
                    limits: super::Limits::None,
                    refuses: super::Refuses::Nothing,
                });
            }
            own[PROPERTIES].1 = members.properties.len() as u32;
            members.own.push(own);
        }
        members
    }
}

impl Reflection {
    /// The methods, events and callbacks, built on the first call.
    fn member_store(&self) -> &Members {
        self.members.get_or_init(|| self.member_source.0.map(|dump| Members::build(self, dump)).unwrap_or_default())
    }

    /// Every class, in id order: the dump's in the dump's order (ReflectionService's, by name), then those only rbx-dom
    /// describes, by name. [`ClassInfo::reflected`] tells them apart.
    pub fn all_classes(&self) -> impl Iterator<Item = &ClassInfo> {
        self.classes.iter()
    }

    /// Every enum, in the dump's order (`Enum:GetEnums()`'s).
    pub fn all_enums(&self) -> impl Iterator<Item = &EnumInfo> {
        self.enums.iter()
    }

    pub fn enum_by_name(&self, name: &str) -> Option<&EnumInfo> {
        self.enum_id(name).map(|id| &self.enums[id as usize])
    }

    /// The items of an enum, in `GetEnumItems` order (legacy names not included: [`Self::legacy_names`]).
    pub fn enum_items_of(&self, id: EnumId) -> impl Iterator<Item = &EnumItemInfo> {
        self.enums[id as usize].items.iter().map(|&item| &self.enum_items[item as usize])
    }

    /// The legacy names that read as `item` (`Enum.Font.Montserrat` is Gotham, `Enum.KeyCode.Unknown` None): Roblox's API
    /// dump's LegacyNames, each measured in a 0.747 client. No enumeration, FromName or FromValue answers one.
    pub fn legacy_names(&self, item: EnumItemId) -> impl Iterator<Item = &'static str> + '_ {
        let info = &self.enum_items[item as usize];
        let enum_info = &self.enums[info.enum_type as usize];
        ITEM_ALIASES
            .iter()
            .filter(move |(name, _)| *name == &*enum_info.name)
            .flat_map(|(_, aliases)| aliases.iter())
            // (a legacy name the load installed for this item: not one an item of the enum already has)
            .filter(move |(alias, _)| enum_info.by_name.get(*alias) == Some(&item))
            .map(|(alias, _)| *alias)
    }

    /// The classes `class` derives from and itself, the root first (Object, Instance, ..., `class`).
    pub fn class_chain(&self, class: ClassId) -> Vec<ClassId> {
        let mut chain = Vec::new();
        let mut current = Some(class);
        while let Some(id) = current {
            chain.push(id);
            current = self.classes[id as usize].superclass;
        }
        chain.reverse();
        chain
    }

    /// The properties `class` declares, in the dump's order (then the ones the engine adds, and those it has only through
    /// behaviours).
    pub fn own_properties(&self, class: ClassId) -> impl Iterator<Item = &PropertyInfo> {
        let (start, end) = self.member_store().own[class as usize][PROPERTIES];
        self.classes[class as usize]
            .own_properties
            .iter()
            .map(|&index| &self.properties[index as usize])
            .chain(self.member_store().properties[start as usize..end as usize].iter())
    }

    /// The methods `class` declares, in the dump's order (then the ones the engine adds, and those it has only through
    /// behaviours: Player's).
    pub fn own_methods(&self, class: ClassId) -> &[MethodInfo] {
        let (start, end) = self.member_store().own[class as usize][METHODS];
        &self.member_store().methods[start as usize..end as usize]
    }

    /// The events `class` declares, in the dump's order (then the ones the engine adds).
    pub fn own_events(&self, class: ClassId) -> &[EventInfo] {
        let (start, end) = self.member_store().own[class as usize][EVENTS];
        &self.member_store().events[start as usize..end as usize]
    }

    /// The callbacks `class` declares.
    pub fn own_callbacks(&self, class: ClassId) -> &[CallbackInfo] {
        let (start, end) = self.member_store().own[class as usize][CALLBACKS];
        &self.member_store().callbacks[start as usize..end as usize]
    }

    /// The members `class` declares: its properties, then its methods, events and callbacks, each kind in the dump's order.
    pub fn own_members(&self, class: ClassId) -> impl Iterator<Item = ReflectedMember<'_>> {
        self.own_properties(class)
            .map(ReflectedMember::Property)
            .chain(self.own_methods(class).iter().map(ReflectedMember::Method))
            .chain(self.own_events(class).iter().map(ReflectedMember::Event))
            .chain(self.own_callbacks(class).iter().map(ReflectedMember::Callback))
    }

    /// Every member of `class`, its own and inherited, in a stable order: class by class from the root of its chain to
    /// `class` itself ([`Self::class_chain`]: Object's first, then Instance's), each class's as [`Self::own_members`] lists
    /// them. A member a class declares again (a value object's Changed, CollectionService's AddTag) is listed once, where
    /// that class lists it, as [`Self::member`] finds it.
    pub fn members(&self, class: ClassId) -> impl Iterator<Item = ReflectedMember<'_>> {
        self.class_chain(class)
            .into_iter()
            .flat_map(move |owner| self.own_members(owner))
            .filter(move |member| self.member_of_kind(class, member.kind(), member.name()) == Some(*member))
    }

    fn declared<'a, T>(&'a self, kind: usize, list: &'a [T], class: ClassId, name: NameId) -> Option<&'a T> {
        let declared = &self.member_store().declared[kind];
        let mut current = Some(class);
        while let Some(id) = current {
            if let Some(&index) = declared.get(&(id, name)) {
                return list.get(index as usize);
            }
            current = self.classes[id as usize].superclass;
        }
        None
    }

    /// The method `name` of `class`, its own or inherited (the nearest class's that declares it), the ones it has only through
    /// behaviours included.
    pub fn class_method(&self, class: ClassId, name: NameId) -> Option<&MethodInfo> {
        self.declared(METHODS, &self.member_store().methods, class, name)
    }

    /// The event `name` of `class`, its own or inherited (the nearest class's that declares it).
    pub fn class_event(&self, class: ClassId, name: NameId) -> Option<&EventInfo> {
        self.declared(EVENTS, &self.member_store().events, class, name)
    }

    /// The callback `name` of `class`, its own or inherited.
    pub fn class_callback(&self, class: ClassId, name: NameId) -> Option<&CallbackInfo> {
        self.declared(CALLBACKS, &self.member_store().callbacks, class, name)
    }

    fn member_of_kind(&self, class: ClassId, kind: MemberKind, name: NameId) -> Option<ReflectedMember<'_>> {
        match kind {
            MemberKind::Property => self
                .class_property(class, name)
                .or_else(|| self.declared(PROPERTIES, &self.member_store().properties, class, name))
                .map(ReflectedMember::Property),
            MemberKind::Method => self.class_method(class, name).map(ReflectedMember::Method),
            MemberKind::Event => self.class_event(class, name).map(ReflectedMember::Event),
            MemberKind::Callback => self.class_callback(class, name).map(ReflectedMember::Callback),
        }
    }

    /// The member `name` of `class`, its own or inherited, of any kind: a property, else a method, an event or a callback.
    /// The ones the class has only through the engine's behaviours are found too (Player's Kick, scripts' Source). Unlike an
    /// instance's member read, this finds a property scripts cannot read as well (PVInstance.Origin, where a script's
    /// `part.Origin` finds a child named Origin: [`PropertyInfo::scriptable`] says which), and a deprecated lower-case member
    /// as itself (`brickColor`, which a script's read takes for BrickColor: [`Self::property_alias`], [`Self::method_alias`]).
    pub fn member(&self, class: ClassId, name: NameId) -> Option<ReflectedMember<'_>> {
        [MemberKind::Property, MemberKind::Method, MemberKind::Event, MemberKind::Callback]
            .into_iter()
            .find_map(|kind| self.member_of_kind(class, kind, name))
    }

    /// [`Self::member`] by names: `member_by_name("Part", "Anchored")`.
    pub fn member_by_name(&self, class: &str, name: &str) -> Option<ReflectedMember<'_>> {
        self.member(self.class_id(class)?, self.name_id(name)?)
    }

    /// The value a new instance of `class` reads for property `name` (Studio's default in the dump, rbx-dom's for a class
    /// the dump does not list, else the zero value of the property's type), as the engine gives it.
    pub fn default_value(&self, class: ClassId, name: NameId) -> Option<Value> {
        crate::dom::compute_default(self, class, name)
    }

    /// A parameter's default as an engine value, where the engine has its datatype (`None` for a table, a RaycastParams
    /// or OverlapParams, or no default).
    pub fn parameter_default(&self, parameter: &ParameterInfo) -> Option<Value> {
        let encoded = parameter.default.as_ref()?;
        crate::value::decode_default(self, &super::RawDefault::Json(encoded.clone()))
    }

    /// The version of rbx-dom's database ([`ClassTags`], [`DomProperty`]): the Roblox release its API dump came from.
    pub fn dom_version(&self) -> Option<[u32; 4]> {
        rbx_reflection_database::get().ok().map(|database| database.version)
    }

    /// rbx-dom's tags of `class`, where its database has the class.
    pub fn dom_class_tags(&self, class: ClassId) -> Option<ClassTags> {
        use rbx_reflection::ClassTag as T;
        let descriptor = rbx_reflection_database::get().ok()?.classes.get(&*self.classes[class as usize].name)?;
        let has = |tag| descriptor.tags.contains(&tag);
        Some(ClassTags {
            deprecated: has(T::Deprecated),
            not_browsable: has(T::NotBrowsable),
            not_creatable: has(T::NotCreatable),
            not_replicated: has(T::NotReplicated),
            player_replicated: has(T::PlayerReplicated),
            service: has(T::Service),
            settings: has(T::Settings),
            user_settings: has(T::UserSettings),
        })
    }

    /// rbx-dom's description of a property, where its database has it: the property's class's entry, else the nearest of its
    /// superclasses' that has the name (rbx-dom's older dump may file it higher up).
    pub fn dom_property(&self, property: &PropertyInfo) -> Option<DomProperty> {
        let database = rbx_reflection_database::get().ok()?;
        let name = self.name(property.name);
        let mut class = database.classes.get(&*self.classes[property.owner as usize].name);
        while let Some(descriptor) = class {
            if let Some((key, found)) = descriptor.properties.get_key_value(name) {
                return Some(dom_property(descriptor.name, key, found));
            }
            class = descriptor.superclass.as_ref().and_then(|superclass| database.classes.get(superclass));
        }
        None
    }

    /// Every property rbx-dom's database lists for `class` itself (not its superclasses), by name: the ones files hold that
    /// no script reaches as well (BasePart's `size`, `Color3uint8`; Instance's `Tags`, `AttributesSerialize`).
    #[inline(never)]
    pub fn dom_properties(&self, class: ClassId) -> Vec<DomProperty> {
        let Some(descriptor) = rbx_reflection_database::get().ok().and_then(|database| database.classes.get(&*self.classes[class as usize].name)) else {
            return Vec::new();
        };
        let mut properties: Vec<DomProperty> =
            descriptor.properties.iter().map(|(name, property)| dom_property(descriptor.name, name, property)).collect();
        crate::sort::by(&mut properties, |a, b| a.name.cmp(b.name));
        properties
    }
}

// The dump as the engine reads it at load. Every field is streamed directly into typed structures without building
// intermediate `serde_json::Value` trees or `BTreeMap`s. Any shape of JSON reads as the JSON values did: a value of
// another type than expected reads as empty, a repeated key's last value counts, an entry without a string name is
// skipped, and a string reads the same with escapes as without. The member info built on first use ([`Members::build`])
// reads the dump by the same rules.

/// An enum entry of the dump (`enums` array).
#[doc(hidden)]
pub struct DumpEnum {
    #[doc(hidden)]
    pub name: String,
    #[doc(hidden)]
    pub items: Vec<DumpEnumItem>,
}

/// A permits object of the dump, together with the presence of the keys the engine checks on raw permits.
#[derive(Default)]
#[doc(hidden)]
pub struct DumpPermits {
    #[doc(hidden)]
    pub permits: Permits,
    #[doc(hidden)]
    pub has_new: bool,
    #[doc(hidden)]
    pub has_get_service: bool,
    #[doc(hidden)]
    pub has_read: bool,
    #[doc(hidden)]
    pub has_write: bool,
}

/// A property entry of the dump (`properties` array).
#[doc(hidden)]
pub struct DumpProperty {
    #[doc(hidden)]
    pub name: String,
    #[doc(hidden)]
    pub script: Option<String>,
    #[doc(hidden)]
    pub engine: Option<String>,
    #[doc(hidden)]
    pub enum_name: Option<String>,
    #[doc(hidden)]
    pub instance_type: Option<String>,
    #[doc(hidden)]
    pub read_only: bool,
    #[doc(hidden)]
    pub scriptable: bool,
    #[doc(hidden)]
    pub serialized: bool,
    #[doc(hidden)]
    pub display: DisplayData,
    #[doc(hidden)]
    pub permits: Permits,
}

/// A default entry of the dump (`defaults` object), decoded directly into its typed form without `serde_json::Value`.
#[doc(hidden)]
pub enum ParsedDefault {
    Dom(Variant),
    EnumItem(String, String),
    Font(String, String, String),
    None,
}

/// A class entry of the dump: the fields the load reads, directly typed, and the member lists' names.
#[derive(Default)]
#[doc(hidden)]
pub struct DumpClass {
    #[doc(hidden)]
    pub name: Option<String>,
    #[doc(hidden)]
    pub superclass: Option<String>,
    #[doc(hidden)]
    pub serialized: bool,
    #[doc(hidden)]
    pub permits: DumpPermits,
    #[doc(hidden)]
    pub display: DisplayData,
    #[doc(hidden)]
    pub properties: Vec<DumpProperty>,
    #[doc(hidden)]
    pub defaults: Option<Vec<(String, ParsedDefault)>>,
    /// The `name` of each entry of `events`, `methods` and `callbacks` that has a string one, in order
    #[doc(hidden)]
    pub events: Vec<String>,
    #[doc(hidden)]
    pub methods: Vec<String>,
    #[doc(hidden)]
    pub callbacks: Vec<String>,
}

/// The dump's top level as the initial load reads it (an entry that is no object reads as one without a name).
#[derive(Default)]
#[doc(hidden)]
pub struct DumpLoad {
    #[doc(hidden)]
    pub version: Option<String>,
    #[doc(hidden)]
    pub enums: Vec<DumpEnum>,
    #[doc(hidden)]
    pub classes: Vec<DumpClass>,
}

/// The dump's top level as the lazy member info reads it (skips `version` and `enums`).
#[derive(Default)]
struct MemberDump {
    classes: Vec<MemberClass>,
}

/// A class entry as the member info is built from it: its name and its member lists as JSON values (the rest skipped).
#[derive(Default)]
struct MemberClass {
    name: Option<serde_json::Value>,
    events: Option<serde_json::Value>,
    methods: Option<serde_json::Value>,
    callbacks: Option<serde_json::Value>,
}

/// A key of an object the load reads, matched without an allocation.
enum Key {
    Name,
    Superclass,
    Serialized,
    Permits,
    Display,
    Properties,
    Defaults,
    Events,
    Methods,
    Callbacks,
    Version,
    Enums,
    Classes,
    Items,
    Value,
    Type,
    Script,
    Engine,
    Enum,
    Instance,
    Other,
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Key, D::Error> {
        struct KeyVisitor;
        impl Visitor<'_> for KeyVisitor {
            type Value = Key;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a key")
            }
            fn visit_str<E: de::Error>(self, key: &str) -> Result<Key, E> {
                Ok(match key {
                    "name" => Key::Name,
                    "superclass" => Key::Superclass,
                    "serialized" => Key::Serialized,
                    "permits" => Key::Permits,
                    "display" => Key::Display,
                    "properties" => Key::Properties,
                    "defaults" => Key::Defaults,
                    "events" => Key::Events,
                    "methods" => Key::Methods,
                    "callbacks" => Key::Callbacks,
                    "version" => Key::Version,
                    "enums" => Key::Enums,
                    "classes" => Key::Classes,
                    "items" => Key::Items,
                    "value" => Key::Value,
                    "type" => Key::Type,
                    "script" => Key::Script,
                    "engine" => Key::Engine,
                    "enum" => Key::Enum,
                    "instance" => Key::Instance,
                    _ => Key::Other,
                })
            }
        }
        deserializer.deserialize_identifier(KeyVisitor)
    }
}

/// Implements the visits of every scalar for a reader that takes arrays or objects: each reads as `Default`.
macro_rules! scalars_read_empty {
    ($value:ty) => {
        fn visit_bool<E: de::Error>(self, _: bool) -> Result<$value, E> {
            Ok(Default::default())
        }
        fn visit_i64<E: de::Error>(self, _: i64) -> Result<$value, E> {
            Ok(Default::default())
        }
        fn visit_u64<E: de::Error>(self, _: u64) -> Result<$value, E> {
            Ok(Default::default())
        }
        fn visit_f64<E: de::Error>(self, _: f64) -> Result<$value, E> {
            Ok(Default::default())
        }
        fn visit_str<E: de::Error>(self, _: &str) -> Result<$value, E> {
            Ok(Default::default())
        }
        fn visit_unit<E: de::Error>(self) -> Result<$value, E> {
            Ok(Default::default())
        }
        fn visit_none<E: de::Error>(self) -> Result<$value, E> {
            Ok(Default::default())
        }
    };
}

fn skip_seq<'de, A: SeqAccess<'de>>(mut seq: A) -> Result<(), A::Error> {
    while seq.next_element::<IgnoredAny>()?.is_some() {}
    Ok(())
}

fn skip_map<'de, A: MapAccess<'de>>(mut map: A) -> Result<(), A::Error> {
    while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
    Ok(())
}

/// A string value, or `None` for any other JSON value.
struct OptText(Option<String>);

impl<'de> Deserialize<'de> for OptText {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<OptText, D::Error> {
        struct TextVisitor;
        impl<'de> Visitor<'de> for TextVisitor {
            type Value = Option<String>;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            fn visit_str<E: de::Error>(self, text: &str) -> Result<Option<String>, E> {
                Ok(Some(text.to_string()))
            }
            fn visit_string<E: de::Error>(self, text: String) -> Result<Option<String>, E> {
                Ok(Some(text))
            }
            fn visit_bool<E: de::Error>(self, _: bool) -> Result<Option<String>, E> {
                Ok(None)
            }
            fn visit_i64<E: de::Error>(self, _: i64) -> Result<Option<String>, E> {
                Ok(None)
            }
            fn visit_u64<E: de::Error>(self, _: u64) -> Result<Option<String>, E> {
                Ok(None)
            }
            fn visit_f64<E: de::Error>(self, _: f64) -> Result<Option<String>, E> {
                Ok(None)
            }
            fn visit_unit<E: de::Error>(self) -> Result<Option<String>, E> {
                Ok(None)
            }
            fn visit_none<E: de::Error>(self) -> Result<Option<String>, E> {
                Ok(None)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Option<String>, A::Error> {
                skip_seq(seq).map(|()| None)
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Option<String>, A::Error> {
                skip_map(map).map(|()| None)
            }
        }
        deserializer.deserialize_any(TextVisitor).map(OptText)
    }
}

/// A boolean `true`, or `false` for any other JSON value.
struct IsTrue(bool);

impl<'de> Deserialize<'de> for IsTrue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<IsTrue, D::Error> {
        struct BoolVisitor;
        impl<'de> Visitor<'de> for BoolVisitor {
            type Value = bool;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> Result<bool, E> {
                Ok(v)
            }
            fn visit_i64<E: de::Error>(self, _: i64) -> Result<bool, E> {
                Ok(false)
            }
            fn visit_u64<E: de::Error>(self, _: u64) -> Result<bool, E> {
                Ok(false)
            }
            fn visit_f64<E: de::Error>(self, _: f64) -> Result<bool, E> {
                Ok(false)
            }
            fn visit_str<E: de::Error>(self, _: &str) -> Result<bool, E> {
                Ok(false)
            }
            fn visit_unit<E: de::Error>(self) -> Result<bool, E> {
                Ok(false)
            }
            fn visit_none<E: de::Error>(self) -> Result<bool, E> {
                Ok(false)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<bool, A::Error> {
                skip_seq(seq).map(|()| false)
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<bool, A::Error> {
                skip_map(map).map(|()| false)
            }
        }
        deserializer.deserialize_any(BoolVisitor).map(IsTrue)
    }
}

/// A JSON number as `f64`, or `None` for any other JSON value.
struct OptF64(Option<f64>);

impl<'de> Deserialize<'de> for OptF64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<OptF64, D::Error> {
        struct NumVisitor;
        impl<'de> Visitor<'de> for NumVisitor {
            type Value = Option<f64>;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Option<f64>, E> {
                Ok(Some(v as f64))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Option<f64>, E> {
                Ok(Some(v as f64))
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Option<f64>, E> {
                Ok(Some(v))
            }
            fn visit_bool<E: de::Error>(self, _: bool) -> Result<Option<f64>, E> {
                Ok(None)
            }
            fn visit_str<E: de::Error>(self, _: &str) -> Result<Option<f64>, E> {
                Ok(None)
            }
            fn visit_unit<E: de::Error>(self) -> Result<Option<f64>, E> {
                Ok(None)
            }
            fn visit_none<E: de::Error>(self) -> Result<Option<f64>, E> {
                Ok(None)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Option<f64>, A::Error> {
                skip_seq(seq).map(|()| None)
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Option<f64>, A::Error> {
                skip_map(map).map(|()| None)
            }
        }
        deserializer.deserialize_any(NumVisitor).map(OptF64)
    }
}

/// A JSON `display` object read directly into [`DisplayData`], preserving sorted key order and last-key-wins semantics.
#[derive(Default)]
struct ParsedDisplay(DisplayData);

impl<'de> Deserialize<'de> for ParsedDisplay {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<ParsedDisplay, D::Error> {
        struct DisplayVisitor;
        impl<'de> Visitor<'de> for DisplayVisitor {
            type Value = ParsedDisplay;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(ParsedDisplay);
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<ParsedDisplay, A::Error> {
                skip_seq(seq).map(|()| ParsedDisplay::default())
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<ParsedDisplay, A::Error> {
                let mut entries: Vec<(Box<str>, Box<str>)> = Vec::new();
                while let Some(key) = map.next_key::<Cow<'de, str>>()? {
                    let value = map.next_value::<OptText>()?.0;
                    if let Some(pos) = entries.iter().position(|(k, _)| &**k == &*key) {
                        match value {
                            Some(text) => entries[pos].1 = text.into_boxed_str(),
                            None => {
                                entries.remove(pos);
                            }
                        }
                    } else if let Some(text) = value {
                        entries.push((key.into_owned().into_boxed_str(), text.into_boxed_str()));
                    }
                }
                if entries.len() > 1 {
                    crate::sort::by(&mut entries, |a, b| a.0.cmp(&b.0));
                }
                Ok(ParsedDisplay(entries.into_boxed_slice()))
            }
        }
        deserializer.deserialize_any(DisplayVisitor)
    }
}

impl<'de> Deserialize<'de> for DumpPermits {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<DumpPermits, D::Error> {
        struct PermitsVisitor;
        impl<'de> Visitor<'de> for PermitsVisitor {
            type Value = DumpPermits;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(DumpPermits);
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<DumpPermits, A::Error> {
                skip_seq(seq).map(|()| DumpPermits::default())
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<DumpPermits, A::Error> {
                let mut out = DumpPermits::default();
                let mut entries: Vec<(Cow<'static, str>, Box<str>)> = Vec::new();
                while let Some(key) = map.next_key::<Cow<'de, str>>()? {
                    match &*key {
                        "New" => out.has_new = true,
                        "GetService" => out.has_get_service = true,
                        "Read" => out.has_read = true,
                        "Write" => out.has_write = true,
                        _ => {}
                    }
                    let value = map.next_value::<OptText>()?.0;
                    if let Some(pos) = entries.iter().position(|(k, _)| &**k == &*key) {
                        match value {
                            Some(text) => entries[pos].1 = text.into_boxed_str(),
                            None => {
                                entries.remove(pos);
                            }
                        }
                    } else if let Some(text) = value {
                        let action = match ACTIONS.iter().find(|known| **known == &*key) {
                            Some(known) => Cow::Borrowed(*known),
                            None => Cow::Owned(key.into_owned()),
                        };
                        entries.push((action, text.into_boxed_str()));
                    }
                }
                if entries.len() > 1 {
                    crate::sort::by(&mut entries, |a, b| a.0.cmp(&b.0));
                }
                out.permits = Permits(entries.into_boxed_slice());
                Ok(out)
            }
        }
        deserializer.deserialize_any(PermitsVisitor)
    }
}

/// An enum item entry (`{"name": "...", "value": 0}`), or `None` when malformed.
struct EnumItemEntry(Option<DumpEnumItem>);

impl<'de> Deserialize<'de> for EnumItemEntry {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<EnumItemEntry, D::Error> {
        struct ItemVisitor;
        impl<'de> Visitor<'de> for ItemVisitor {
            type Value = Option<DumpEnumItem>;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(Option<DumpEnumItem>);
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Option<DumpEnumItem>, A::Error> {
                skip_seq(seq).map(|()| None)
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Option<DumpEnumItem>, A::Error> {
                let mut name = None;
                let mut value = None;
                while let Some(key) = map.next_key::<Key>()? {
                    match key {
                        Key::Name => name = map.next_value::<OptText>()?.0,
                        Key::Value => value = map.next_value::<OptF64>()?.0,
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(match (name, value) {
                    (Some(name), Some(value)) => Some(DumpEnumItem { name, value }),
                    _ => None,
                })
            }
        }
        deserializer.deserialize_any(ItemVisitor).map(EnumItemEntry)
    }
}

#[derive(Default)]
struct EnumItems(Vec<DumpEnumItem>);

impl<'de> Deserialize<'de> for EnumItems {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<EnumItems, D::Error> {
        struct ItemsVisitor;
        impl<'de> Visitor<'de> for ItemsVisitor {
            type Value = EnumItems;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(EnumItems);
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<EnumItems, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element::<EnumItemEntry>()? {
                    items.extend(item.0);
                }
                Ok(EnumItems(items))
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<EnumItems, A::Error> {
                skip_map(map).map(|()| EnumItems::default())
            }
        }
        deserializer.deserialize_any(ItemsVisitor)
    }
}

struct EnumEntry(Option<DumpEnum>);

impl<'de> Deserialize<'de> for EnumEntry {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<EnumEntry, D::Error> {
        struct EnumVisitor;
        impl<'de> Visitor<'de> for EnumVisitor {
            type Value = Option<DumpEnum>;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(Option<DumpEnum>);
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Option<DumpEnum>, A::Error> {
                skip_seq(seq).map(|()| None)
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Option<DumpEnum>, A::Error> {
                let mut name = None;
                let mut items = Vec::new();
                while let Some(key) = map.next_key::<Key>()? {
                    match key {
                        Key::Name => name = map.next_value::<OptText>()?.0,
                        Key::Items => items = map.next_value::<EnumItems>()?.0,
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(name.map(|name| DumpEnum { name, items }))
            }
        }
        deserializer.deserialize_any(EnumVisitor).map(EnumEntry)
    }
}

#[derive(Default)]
struct EnumsList(Vec<DumpEnum>);

impl<'de> Deserialize<'de> for EnumsList {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<EnumsList, D::Error> {
        struct EnumsVisitor;
        impl<'de> Visitor<'de> for EnumsVisitor {
            type Value = EnumsList;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(EnumsList);
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<EnumsList, A::Error> {
                let mut enums = Vec::with_capacity(660);
                while let Some(entry) = seq.next_element::<EnumEntry>()? {
                    enums.extend(entry.0);
                }
                Ok(EnumsList(enums))
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<EnumsList, A::Error> {
                skip_map(map).map(|()| EnumsList::default())
            }
        }
        deserializer.deserialize_any(EnumsVisitor)
    }
}

#[derive(Default)]
struct PropType {
    script: Option<String>,
    engine: Option<String>,
    enum_name: Option<String>,
    instance_type: Option<String>,
}

impl<'de> Deserialize<'de> for PropType {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<PropType, D::Error> {
        struct PropTypeVisitor;
        impl<'de> Visitor<'de> for PropTypeVisitor {
            type Value = PropType;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(PropType);
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<PropType, A::Error> {
                skip_seq(seq).map(|()| PropType::default())
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<PropType, A::Error> {
                let mut out = PropType::default();
                while let Some(key) = map.next_key::<Key>()? {
                    match key {
                        Key::Script => out.script = map.next_value::<OptText>()?.0,
                        Key::Engine => out.engine = map.next_value::<OptText>()?.0,
                        Key::Enum => out.enum_name = map.next_value::<OptText>()?.0,
                        Key::Instance => out.instance_type = map.next_value::<OptText>()?.0,
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(out)
            }
        }
        deserializer.deserialize_any(PropTypeVisitor)
    }
}

struct PropertyEntry(Option<DumpProperty>);

impl<'de> Deserialize<'de> for PropertyEntry {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<PropertyEntry, D::Error> {
        struct PropertyVisitor;
        impl<'de> Visitor<'de> for PropertyVisitor {
            type Value = Option<DumpProperty>;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(Option<DumpProperty>);
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Option<DumpProperty>, A::Error> {
                skip_seq(seq).map(|()| None)
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Option<DumpProperty>, A::Error> {
                let mut name = None;
                let mut prop_type = PropType::default();
                let mut permits = DumpPermits::default();
                let mut display = DisplayData::default();
                let mut serialized = false;
                while let Some(key) = map.next_key::<Key>()? {
                    match key {
                        Key::Name => name = map.next_value::<OptText>()?.0,
                        Key::Type => prop_type = map.next_value()?,
                        Key::Permits => permits = map.next_value()?,
                        Key::Display => display = map.next_value::<ParsedDisplay>()?.0,
                        Key::Serialized => serialized = map.next_value::<IsTrue>()?.0,
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(name.map(|name| DumpProperty {
                    name,
                    script: prop_type.script,
                    engine: prop_type.engine,
                    enum_name: prop_type.enum_name,
                    instance_type: prop_type.instance_type,
                    read_only: !permits.has_write,
                    scriptable: permits.has_read,
                    serialized,
                    display,
                    permits: permits.permits,
                }))
            }
        }
        deserializer.deserialize_any(PropertyVisitor).map(PropertyEntry)
    }
}

#[derive(Default)]
struct PropertiesList(Vec<DumpProperty>);

impl<'de> Deserialize<'de> for PropertiesList {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<PropertiesList, D::Error> {
        struct PropsVisitor;
        impl<'de> Visitor<'de> for PropsVisitor {
            type Value = PropertiesList;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(PropertiesList);
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<PropertiesList, A::Error> {
                let mut props = Vec::new();
                while let Some(prop) = seq.next_element::<PropertyEntry>()? {
                    props.extend(prop.0);
                }
                Ok(PropertiesList(props))
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<PropertiesList, A::Error> {
                skip_map(map).map(|()| PropertiesList::default())
            }
        }
        deserializer.deserialize_any(PropsVisitor)
    }
}

/// Parses a numeric element inside a default array/scalar as `value::decode_number` does.
fn parse_special_number(text: &str) -> f64 {
    match text {
        "inf" | "+inf" => f64::INFINITY,
        "-inf" => f64::NEG_INFINITY,
        "nan" | "-nan" => f64::NAN,
        other => other.parse().unwrap_or(0.0),
    }
}

/// Reads a single JSON number, numeric string, or `{"t":"numeric","v":...}` / `{"s":...}` object as `f64`.
struct DefaultNum(f64);

impl<'de> Deserialize<'de> for DefaultNum {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<DefaultNum, D::Error> {
        struct NumVisitor;
        impl<'de> Visitor<'de> for NumVisitor {
            type Value = f64;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<f64, E> {
                Ok(v as f64)
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<f64, E> {
                Ok(v as f64)
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<f64, E> {
                Ok(v)
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<f64, E> {
                Ok(s.parse().unwrap_or(0.0))
            }
            fn visit_bool<E: de::Error>(self, _: bool) -> Result<f64, E> {
                Ok(0.0)
            }
            fn visit_unit<E: de::Error>(self) -> Result<f64, E> {
                Ok(0.0)
            }
            fn visit_none<E: de::Error>(self) -> Result<f64, E> {
                Ok(0.0)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<f64, A::Error> {
                skip_seq(seq).map(|()| 0.0)
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<f64, A::Error> {
                let mut is_numeric = false;
                let mut v_val: Option<String> = None;
                let mut s_val: Option<String> = None;
                while let Some(key) = map.next_key::<Cow<'de, str>>()? {
                    match &*key {
                        "t" => is_numeric = map.next_value::<OptText>()?.0.as_deref() == Some("numeric"),
                        "v" => v_val = map.next_value::<OptText>()?.0,
                        "s" => s_val = map.next_value::<OptText>()?.0,
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                let text = if is_numeric { v_val.as_deref() } else { s_val.as_deref() };
                Ok(text.map_or(0.0, parse_special_number))
            }
        }
        deserializer.deserialize_any(NumVisitor).map(DefaultNum)
    }
}

/// Up to 12 numbers inline (covers Vector2/3, UDim/2, Color3, Rect, NumberRange, CFrame without
/// heap allocation), spilling to a `Vec` for longer sequences.
#[derive(Default)]
struct SmallNums {
    data: [f64; 12],
    len: usize,
    spill: Option<Vec<f64>>,
}

impl SmallNums {
    #[inline]
    fn push(&mut self, value: f64) {
        if let Some(spill) = self.spill.as_mut() {
            spill.push(value);
        } else if self.len < 12 {
            self.data[self.len] = value;
        } else {
            let mut vec = Vec::with_capacity(24);
            vec.extend_from_slice(&self.data);
            vec.push(value);
            self.spill = Some(vec);
        }
        self.len += 1;
    }

    #[inline]
    fn at(&self, index: usize) -> f64 {
        if let Some(spill) = self.spill.as_ref() {
            spill.get(index).copied().unwrap_or(0.0)
        } else if index < self.len {
            self.data[index]
        } else {
            0.0
        }
    }
}

enum DefaultSeqItem {
    Num(f64),
    Str(String),
    Nested([f64; 4]),
    Other,
}

impl<'de> Deserialize<'de> for DefaultSeqItem {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<DefaultSeqItem, D::Error> {
        struct ItemVisitor;
        impl<'de> Visitor<'de> for ItemVisitor {
            type Value = DefaultSeqItem;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<DefaultSeqItem, E> {
                Ok(DefaultSeqItem::Num(v as f64))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<DefaultSeqItem, E> {
                Ok(DefaultSeqItem::Num(v as f64))
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<DefaultSeqItem, E> {
                Ok(DefaultSeqItem::Num(v))
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<DefaultSeqItem, E> {
                Ok(DefaultSeqItem::Str(s.to_string()))
            }
            fn visit_string<E: de::Error>(self, s: String) -> Result<DefaultSeqItem, E> {
                Ok(DefaultSeqItem::Str(s))
            }
            fn visit_bool<E: de::Error>(self, _: bool) -> Result<DefaultSeqItem, E> {
                Ok(DefaultSeqItem::Other)
            }
            fn visit_unit<E: de::Error>(self) -> Result<DefaultSeqItem, E> {
                Ok(DefaultSeqItem::Other)
            }
            fn visit_none<E: de::Error>(self) -> Result<DefaultSeqItem, E> {
                Ok(DefaultSeqItem::Other)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<DefaultSeqItem, A::Error> {
                let mut row = [0.0f64; 4];
                let mut i = 0usize;
                while let Some(n) = seq.next_element::<DefaultNum>()? {
                    if i < 4 {
                        row[i] = n.0;
                    }
                    i += 1;
                }
                Ok(DefaultSeqItem::Nested(row))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<DefaultSeqItem, A::Error> {
                let mut is_numeric = false;
                let mut v_val: Option<String> = None;
                let mut s_val: Option<String> = None;
                while let Some(key) = map.next_key::<Cow<'de, str>>()? {
                    match &*key {
                        "t" => is_numeric = map.next_value::<OptText>()?.0.as_deref() == Some("numeric"),
                        "v" => v_val = map.next_value::<OptText>()?.0,
                        "s" => s_val = map.next_value::<OptText>()?.0,
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                let text = if is_numeric { v_val.as_deref() } else { s_val.as_deref() };
                Ok(DefaultSeqItem::Num(text.map_or(0.0, parse_special_number)))
            }
        }
        deserializer.deserialize_any(ItemVisitor)
    }
}

enum DefaultV {
    Num(f64),
    Str(String),
    Array {
        nums: SmallNums,
        nested: Option<Vec<[f64; 4]>>,
        strings: Option<Vec<Option<String>>>,
    },
    Other,
}

impl<'de> Deserialize<'de> for DefaultV {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<DefaultV, D::Error> {
        struct VVisitor;
        impl<'de> Visitor<'de> for VVisitor {
            type Value = DefaultV;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<DefaultV, E> {
                Ok(DefaultV::Num(v as f64))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<DefaultV, E> {
                Ok(DefaultV::Num(v as f64))
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<DefaultV, E> {
                Ok(DefaultV::Num(v))
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<DefaultV, E> {
                Ok(DefaultV::Str(s.to_string()))
            }
            fn visit_string<E: de::Error>(self, s: String) -> Result<DefaultV, E> {
                Ok(DefaultV::Str(s))
            }
            fn visit_bool<E: de::Error>(self, _: bool) -> Result<DefaultV, E> {
                Ok(DefaultV::Other)
            }
            fn visit_unit<E: de::Error>(self) -> Result<DefaultV, E> {
                Ok(DefaultV::Other)
            }
            fn visit_none<E: de::Error>(self) -> Result<DefaultV, E> {
                Ok(DefaultV::Other)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<DefaultV, A::Error> {
                let mut nums = SmallNums::default();
                let mut nested: Option<Vec<[f64; 4]>> = None;
                let mut strings: Option<Vec<Option<String>>> = None;
                let mut count = 0usize;
                while let Some(item) = seq.next_element::<DefaultSeqItem>()? {
                    match item {
                        DefaultSeqItem::Num(n) => {
                            nums.push(n);
                            if let Some(rows) = nested.as_mut() {
                                rows.push([n, 0.0, 0.0, 0.0]);
                            }
                            if let Some(list) = strings.as_mut() {
                                list.push(None);
                            }
                        }
                        DefaultSeqItem::Str(s) => {
                            let parsed = s.parse().unwrap_or(0.0);
                            nums.push(parsed);
                            if let Some(rows) = nested.as_mut() {
                                rows.push([parsed, 0.0, 0.0, 0.0]);
                            }
                            let list = strings.get_or_insert_with(|| vec![None; count]);
                            list.push(Some(s));
                        }
                        DefaultSeqItem::Nested(row) => {
                            nums.push(0.0);
                            let rows = nested.get_or_insert_with(|| {
                                (0..count).map(|i| [nums.at(i), 0.0, 0.0, 0.0]).collect()
                            });
                            rows.push(row);
                            if let Some(list) = strings.as_mut() {
                                list.push(None);
                            }
                        }
                        DefaultSeqItem::Other => {
                            nums.push(0.0);
                            if let Some(rows) = nested.as_mut() {
                                rows.push([0.0; 4]);
                            }
                            if let Some(list) = strings.as_mut() {
                                list.push(None);
                            }
                        }
                    }
                    count += 1;
                }
                Ok(DefaultV::Array { nums, nested, strings })
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<DefaultV, A::Error> {
                let mut is_numeric = false;
                let mut v_val: Option<String> = None;
                let mut s_val: Option<String> = None;
                while let Some(key) = map.next_key::<Cow<'de, str>>()? {
                    match &*key {
                        "t" => is_numeric = map.next_value::<OptText>()?.0.as_deref() == Some("numeric"),
                        "v" => v_val = map.next_value::<OptText>()?.0,
                        "s" => s_val = map.next_value::<OptText>()?.0,
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                let text = if is_numeric { v_val.as_deref() } else { s_val.as_deref() };
                Ok(DefaultV::Num(text.map_or(0.0, parse_special_number)))
            }
        }
        deserializer.deserialize_any(VVisitor)
    }
}

#[derive(Clone, Copy)]
enum DefaultTag {
    Number,
    EnumItem,
    UDim,
    UDim2,
    Vector2,
    Vector2int16,
    Vector3,
    Vector3int16,
    Color3,
    BrickColor,
    CFrame,
    Rect,
    NumberRange,
    NumberSequence,
    ColorSequence,
    Font,
    Content,
    /// Defaults the dump records as text in `s`: a part's ResizeableFaces ("Right, Top, Back, Left, Bottom, Front"), Handles.Faces,
    /// ArcHandles.Axes ("X, Y, Z"), RayValue.Value ("{0, 0, 0}, {0, 0, 0}"); a client reads them (measured, Studio 0.747, a client and
    /// a server: tools/parity/probes/instance_api_texts.luau, value_read_identity.luau)
    Faces,
    Axes,
    Ray,
    Other,
}

struct OptDefaultTag(Option<DefaultTag>);

impl<'de> Deserialize<'de> for OptDefaultTag {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<OptDefaultTag, D::Error> {
        struct TagVisitor;
        impl<'de> Visitor<'de> for TagVisitor {
            type Value = Option<DefaultTag>;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<Option<DefaultTag>, E> {
                Ok(Some(match s {
                    "number" => DefaultTag::Number,
                    "EnumItem" => DefaultTag::EnumItem,
                    "UDim" => DefaultTag::UDim,
                    "UDim2" => DefaultTag::UDim2,
                    "Vector2" => DefaultTag::Vector2,
                    "Vector2int16" => DefaultTag::Vector2int16,
                    "Vector3" => DefaultTag::Vector3,
                    "Vector3int16" => DefaultTag::Vector3int16,
                    "Color3" => DefaultTag::Color3,
                    "BrickColor" => DefaultTag::BrickColor,
                    "CFrame" => DefaultTag::CFrame,
                    "Rect" => DefaultTag::Rect,
                    "NumberRange" => DefaultTag::NumberRange,
                    "NumberSequence" => DefaultTag::NumberSequence,
                    "ColorSequence" => DefaultTag::ColorSequence,
                    "Font" => DefaultTag::Font,
                    "Content" => DefaultTag::Content,
                    "Faces" => DefaultTag::Faces,
                    "Axes" => DefaultTag::Axes,
                    "Ray" => DefaultTag::Ray,
                    _ => DefaultTag::Other,
                }))
            }
            fn visit_bool<E: de::Error>(self, _: bool) -> Result<Option<DefaultTag>, E> {
                Ok(None)
            }
            fn visit_i64<E: de::Error>(self, _: i64) -> Result<Option<DefaultTag>, E> {
                Ok(None)
            }
            fn visit_u64<E: de::Error>(self, _: u64) -> Result<Option<DefaultTag>, E> {
                Ok(None)
            }
            fn visit_f64<E: de::Error>(self, _: f64) -> Result<Option<DefaultTag>, E> {
                Ok(None)
            }
            fn visit_unit<E: de::Error>(self) -> Result<Option<DefaultTag>, E> {
                Ok(None)
            }
            fn visit_none<E: de::Error>(self) -> Result<Option<DefaultTag>, E> {
                Ok(None)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Option<DefaultTag>, A::Error> {
                skip_seq(seq).map(|()| None)
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Option<DefaultTag>, A::Error> {
                skip_map(map).map(|()| None)
            }
        }
        deserializer.deserialize_any(TagVisitor).map(OptDefaultTag)
    }
}

#[derive(Clone)]
enum SpecialNumTag {
    Nan,
    Inf,
    /// Any other text (a Faces', Axes' or Ray's default)
    Other(String),
}

struct OptSpecialNum(Option<SpecialNumTag>);

impl<'de> Deserialize<'de> for OptSpecialNum {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<OptSpecialNum, D::Error> {
        struct SVisitor;
        impl<'de> Visitor<'de> for SVisitor {
            type Value = Option<SpecialNumTag>;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<Option<SpecialNumTag>, E> {
                Ok(Some(match s {
                    "nan" => SpecialNumTag::Nan,
                    "inf" => SpecialNumTag::Inf,
                    other => SpecialNumTag::Other(other.to_string()),
                }))
            }
            fn visit_bool<E: de::Error>(self, _: bool) -> Result<Option<SpecialNumTag>, E> {
                Ok(None)
            }
            fn visit_i64<E: de::Error>(self, _: i64) -> Result<Option<SpecialNumTag>, E> {
                Ok(None)
            }
            fn visit_u64<E: de::Error>(self, _: u64) -> Result<Option<SpecialNumTag>, E> {
                Ok(None)
            }
            fn visit_f64<E: de::Error>(self, _: f64) -> Result<Option<SpecialNumTag>, E> {
                Ok(None)
            }
            fn visit_unit<E: de::Error>(self) -> Result<Option<SpecialNumTag>, E> {
                Ok(None)
            }
            fn visit_none<E: de::Error>(self) -> Result<Option<SpecialNumTag>, E> {
                Ok(None)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Option<SpecialNumTag>, A::Error> {
                skip_seq(seq).map(|()| None)
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Option<SpecialNumTag>, A::Error> {
                skip_map(map).map(|()| None)
            }
        }
        deserializer.deserialize_any(SVisitor).map(OptSpecialNum)
    }
}

enum DefaultKey {
    Tag,
    V,
    E,
    N,
    S,
    Other,
}

impl<'de> Deserialize<'de> for DefaultKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<DefaultKey, D::Error> {
        struct DKVisitor;
        impl Visitor<'_> for DKVisitor {
            type Value = DefaultKey;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a key")
            }
            fn visit_str<E: de::Error>(self, key: &str) -> Result<DefaultKey, E> {
                Ok(match key {
                    "$t" => DefaultKey::Tag,
                    "v" => DefaultKey::V,
                    "e" => DefaultKey::E,
                    "n" => DefaultKey::N,
                    "s" => DefaultKey::S,
                    _ => DefaultKey::Other,
                })
            }
        }
        deserializer.deserialize_identifier(DKVisitor)
    }
}

fn default_v_nums(v: Option<DefaultV>) -> SmallNums {
    match v {
        Some(DefaultV::Array { nums, .. }) => nums,
        Some(DefaultV::Num(n)) => {
            let mut out = SmallNums::default();
            out.push(n);
            out
        }
        Some(DefaultV::Str(s)) => {
            let mut out = SmallNums::default();
            out.push(s.parse().unwrap_or(0.0));
            out
        }
        Some(DefaultV::Other) => {
            let mut out = SmallNums::default();
            out.push(0.0);
            out
        }
        None => SmallNums::default(),
    }
}

impl<'de> Deserialize<'de> for ParsedDefault {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<ParsedDefault, D::Error> {
        struct DefaultVisitor;
        impl<'de> Visitor<'de> for DefaultVisitor {
            type Value = ParsedDefault;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            fn visit_bool<E: de::Error>(self, b: bool) -> Result<ParsedDefault, E> {
                Ok(ParsedDefault::Dom(Variant::Bool(b)))
            }
            fn visit_i64<E: de::Error>(self, n: i64) -> Result<ParsedDefault, E> {
                Ok(ParsedDefault::Dom(Variant::Float64(n as f64)))
            }
            fn visit_u64<E: de::Error>(self, n: u64) -> Result<ParsedDefault, E> {
                Ok(ParsedDefault::Dom(Variant::Float64(n as f64)))
            }
            fn visit_f64<E: de::Error>(self, n: f64) -> Result<ParsedDefault, E> {
                Ok(ParsedDefault::Dom(Variant::Float64(n)))
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<ParsedDefault, E> {
                Ok(ParsedDefault::Dom(Variant::String(s.to_string())))
            }
            fn visit_string<E: de::Error>(self, s: String) -> Result<ParsedDefault, E> {
                Ok(ParsedDefault::Dom(Variant::String(s)))
            }
            fn visit_unit<E: de::Error>(self) -> Result<ParsedDefault, E> {
                Ok(ParsedDefault::None)
            }
            fn visit_none<E: de::Error>(self) -> Result<ParsedDefault, E> {
                Ok(ParsedDefault::None)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<ParsedDefault, A::Error> {
                skip_seq(seq).map(|()| ParsedDefault::None)
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<ParsedDefault, A::Error> {
                let mut tag: Option<DefaultTag> = None;
                let mut v: Option<DefaultV> = None;
                let mut e: Option<String> = None;
                let mut n: Option<String> = None;
                let mut s: Option<SpecialNumTag> = None;
                while let Some(key) = map.next_key::<DefaultKey>()? {
                    match key {
                        DefaultKey::Tag => tag = map.next_value::<OptDefaultTag>()?.0,
                        DefaultKey::V => v = Some(map.next_value()?),
                        DefaultKey::E => e = map.next_value::<OptText>()?.0,
                        DefaultKey::N => n = map.next_value::<OptText>()?.0,
                        DefaultKey::S => s = map.next_value::<OptSpecialNum>()?.0,
                        DefaultKey::Other => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                let Some(tag) = tag else { return Ok(ParsedDefault::None) };
                Ok(match tag {
                    DefaultTag::Number => ParsedDefault::Dom(Variant::Float64(match s {
                        Some(SpecialNumTag::Nan) => f64::NAN,
                        Some(SpecialNumTag::Inf) => f64::INFINITY,
                        _ => f64::NEG_INFINITY,
                    })),
                    DefaultTag::EnumItem => match (e, n) {
                        (Some(e), Some(n)) => ParsedDefault::EnumItem(e, n),
                        _ => ParsedDefault::None,
                    },
                    DefaultTag::UDim => {
                        let a = default_v_nums(v);
                        ParsedDefault::Dom(Variant::UDim(dom::UDim::new(a.at(0) as f32, a.at(1) as i32)))
                    }
                    DefaultTag::UDim2 => {
                        let a = default_v_nums(v);
                        ParsedDefault::Dom(Variant::UDim2(dom::UDim2::new(
                            dom::UDim::new(a.at(0) as f32, a.at(1) as i32),
                            dom::UDim::new(a.at(2) as f32, a.at(3) as i32),
                        )))
                    }
                    DefaultTag::Vector2 => {
                        let a = default_v_nums(v);
                        ParsedDefault::Dom(Variant::Vector2(dom::Vector2::new(a.at(0) as f32, a.at(1) as f32)))
                    }
                    DefaultTag::Vector2int16 => {
                        let a = default_v_nums(v);
                        ParsedDefault::Dom(Variant::Vector2int16(dom::Vector2int16::new(a.at(0) as i16, a.at(1) as i16)))
                    }
                    DefaultTag::Vector3 => {
                        let a = default_v_nums(v);
                        ParsedDefault::Dom(Variant::Vector3(dom::Vector3::new(a.at(0) as f32, a.at(1) as f32, a.at(2) as f32)))
                    }
                    DefaultTag::Vector3int16 => {
                        let a = default_v_nums(v);
                        ParsedDefault::Dom(Variant::Vector3int16(dom::Vector3int16::new(
                            a.at(0) as i16,
                            a.at(1) as i16,
                            a.at(2) as i16,
                        )))
                    }
                    DefaultTag::Color3 => {
                        let a = default_v_nums(v);
                        ParsedDefault::Dom(Variant::Color3(dom::Color3::new(a.at(0) as f32, a.at(1) as f32, a.at(2) as f32)))
                    }
                    DefaultTag::BrickColor => {
                        let a = default_v_nums(v);
                        let color = dom::BrickColor::from_number(a.at(0) as u16).unwrap_or(dom::BrickColor::MediumStoneGrey);
                        ParsedDefault::Dom(Variant::BrickColor(color))
                    }
                    DefaultTag::CFrame => {
                        let a = default_v_nums(v);
                        let f = |i| a.at(i) as f32;
                        let cframe = if a.len >= 12 {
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
                        ParsedDefault::Dom(Variant::CFrame(cframe))
                    }
                    DefaultTag::Rect => {
                        let a = default_v_nums(v);
                        ParsedDefault::Dom(Variant::Rect(dom::Rect::new(
                            dom::Vector2::new(a.at(0) as f32, a.at(1) as f32),
                            dom::Vector2::new(a.at(2) as f32, a.at(3) as f32),
                        )))
                    }
                    DefaultTag::NumberRange => {
                        let a = default_v_nums(v);
                        ParsedDefault::Dom(Variant::NumberRange(dom::NumberRange::new(a.at(0) as f32, a.at(1) as f32)))
                    }
                    DefaultTag::NumberSequence => {
                        let keypoints = match v {
                            Some(DefaultV::Array { nested: Some(rows), .. }) => rows
                                .into_iter()
                                .map(|k| dom::NumberSequenceKeypoint::new(k[0] as f32, k[1] as f32, k[2] as f32))
                                .collect(),
                            Some(DefaultV::Array { nums, .. }) => (0..nums.len)
                                .map(|i| dom::NumberSequenceKeypoint::new(nums.at(i) as f32, 0.0, 0.0))
                                .collect(),
                            _ => Vec::new(),
                        };
                        ParsedDefault::Dom(Variant::NumberSequence(dom::NumberSequence { keypoints }))
                    }
                    DefaultTag::ColorSequence => {
                        let keypoints = match v {
                            Some(DefaultV::Array { nested: Some(rows), .. }) => rows
                                .into_iter()
                                .map(|k| {
                                    dom::ColorSequenceKeypoint::new(
                                        k[0] as f32,
                                        dom::Color3::new(k[1] as f32, k[2] as f32, k[3] as f32),
                                    )
                                })
                                .collect(),
                            Some(DefaultV::Array { nums, .. }) => (0..nums.len)
                                .map(|i| dom::ColorSequenceKeypoint::new(nums.at(i) as f32, dom::Color3::new(0.0, 0.0, 0.0)))
                                .collect(),
                            _ => Vec::new(),
                        };
                        ParsedDefault::Dom(Variant::ColorSequence(dom::ColorSequence { keypoints }))
                    }
                    DefaultTag::Font => match v {
                        Some(DefaultV::Array { strings, .. }) => {
                            let mut parts = strings.unwrap_or_default().into_iter();
                            let family = parts.next().flatten().unwrap_or_default();
                            let weight = parts.next().flatten().unwrap_or_default();
                            let style = parts.next().flatten().unwrap_or_default();
                            ParsedDefault::Font(family, weight, style)
                        }
                        _ => ParsedDefault::None,
                    },
                    DefaultTag::Content => match v {
                        Some(DefaultV::Str(uri)) if !uri.is_empty() => ParsedDefault::Dom(Variant::Content(dom::Content::from_uri(uri))),
                        _ => ParsedDefault::Dom(Variant::Content(dom::Content::none())),
                    },
                    DefaultTag::Faces | DefaultTag::Axes | DefaultTag::Ray => match s {
                        Some(SpecialNumTag::Other(text)) => {
                            let kind = match tag {
                                DefaultTag::Faces => "Faces",
                                DefaultTag::Axes => "Axes",
                                _ => "Ray",
                            };
                            crate::value::text_default(kind, &text).map_or(ParsedDefault::None, ParsedDefault::Dom)
                        }
                        _ => ParsedDefault::None,
                    },
                    DefaultTag::Other => ParsedDefault::None,
                })
            }
        }
        deserializer.deserialize_any(DefaultVisitor)
    }
}

struct ParsedDefaults(Option<Vec<(String, ParsedDefault)>>);

impl<'de> Deserialize<'de> for ParsedDefaults {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<ParsedDefaults, D::Error> {
        struct DefaultsVisitor;
        impl<'de> Visitor<'de> for DefaultsVisitor {
            type Value = Option<Vec<(String, ParsedDefault)>>;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(Option<Vec<(String, ParsedDefault)>>);
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Option<Vec<(String, ParsedDefault)>>, A::Error> {
                skip_seq(seq).map(|()| Some(Vec::new()))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Option<Vec<(String, ParsedDefault)>>, A::Error> {
                let mut entries = Vec::new();
                while let Some((key, value)) = map.next_entry::<String, ParsedDefault>()? {
                    entries.push((key, value));
                }
                Ok(Some(entries))
            }
        }
        deserializer.deserialize_any(DefaultsVisitor).map(ParsedDefaults)
    }
}

/// A member list entry's `name`: the string value of an object's last `name` key, or `None` (an entry that is no object,
/// or whose name is no string).
struct EntryName(Option<String>);

impl<'de> Deserialize<'de> for EntryName {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<EntryName, D::Error> {
        struct EntryVisitor;
        impl<'de> Visitor<'de> for EntryVisitor {
            type Value = Option<String>;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(Option<String>);
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Option<String>, A::Error> {
                skip_seq(seq).map(|()| None)
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Option<String>, A::Error> {
                let mut name = None;
                while let Some(key) = map.next_key::<Key>()? {
                    match key {
                        Key::Name => name = map.next_value::<OptText>()?.0,
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(name)
            }
        }
        deserializer.deserialize_any(EntryVisitor).map(EntryName)
    }
}

/// A member list: the string `name` of each entry that has one, in order.
#[derive(Default)]
struct Names(Vec<String>);

impl<'de> Deserialize<'de> for Names {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Names, D::Error> {
        struct NamesVisitor;
        impl<'de> Visitor<'de> for NamesVisitor {
            type Value = Names;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(Names);
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Names, A::Error> {
                let mut names = Vec::new();
                while let Some(entry) = seq.next_element::<EntryName>()? {
                    names.extend(entry.0);
                }
                Ok(Names(names))
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Names, A::Error> {
                skip_map(map).map(|()| Names::default())
            }
        }
        deserializer.deserialize_any(NamesVisitor)
    }
}

impl<'de> Deserialize<'de> for DumpClass {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<DumpClass, D::Error> {
        struct ClassVisitor;
        impl<'de> Visitor<'de> for ClassVisitor {
            type Value = DumpClass;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(DumpClass);
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<DumpClass, A::Error> {
                skip_seq(seq).map(|()| DumpClass::default())
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<DumpClass, A::Error> {
                let mut class = DumpClass::default();
                while let Some(key) = map.next_key::<Key>()? {
                    match key {
                        Key::Name => class.name = map.next_value::<OptText>()?.0,
                        Key::Superclass => class.superclass = map.next_value::<OptText>()?.0,
                        Key::Serialized => class.serialized = map.next_value::<IsTrue>()?.0,
                        Key::Permits => class.permits = map.next_value()?,
                        Key::Display => class.display = map.next_value::<ParsedDisplay>()?.0,
                        Key::Properties => class.properties = map.next_value::<PropertiesList>()?.0,
                        Key::Defaults => class.defaults = map.next_value::<ParsedDefaults>()?.0,
                        Key::Events => class.events = map.next_value::<Names>()?.0,
                        Key::Methods => class.methods = map.next_value::<Names>()?.0,
                        Key::Callbacks => class.callbacks = map.next_value::<Names>()?.0,
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(class)
            }
        }
        deserializer.deserialize_any(ClassVisitor)
    }
}

/// A JSON array's items read as `T`, or none for any other value.
struct List<T>(Vec<T>);

impl<T> Default for List<T> {
    fn default() -> Self {
        List(Vec::new())
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for List<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<List<T>, D::Error> {
        struct ListVisitor<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for ListVisitor<T> {
            type Value = List<T>;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(List<T>);
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<List<T>, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element::<T>()? {
                    items.push(item);
                }
                Ok(List(items))
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<List<T>, A::Error> {
                skip_map(map).map(|()| List::default())
            }
        }
        deserializer.deserialize_any(ListVisitor(PhantomData))
    }
}

impl<'de> Deserialize<'de> for MemberClass {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<MemberClass, D::Error> {
        struct ClassVisitor;
        impl<'de> Visitor<'de> for ClassVisitor {
            type Value = MemberClass;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(MemberClass);
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<MemberClass, A::Error> {
                skip_seq(seq).map(|()| MemberClass::default())
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<MemberClass, A::Error> {
                let mut class = MemberClass::default();
                while let Some(key) = map.next_key::<Key>()? {
                    match key {
                        Key::Name => class.name = Some(map.next_value()?),
                        Key::Events => class.events = Some(map.next_value()?),
                        Key::Methods => class.methods = Some(map.next_value()?),
                        Key::Callbacks => class.callbacks = Some(map.next_value()?),
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(class)
            }
        }
        deserializer.deserialize_any(ClassVisitor)
    }
}

impl<'de> Deserialize<'de> for DumpLoad {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<DumpLoad, D::Error> {
        struct DumpVisitor;
        impl<'de> Visitor<'de> for DumpVisitor {
            type Value = DumpLoad;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(DumpLoad);
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<DumpLoad, A::Error> {
                skip_seq(seq).map(|()| DumpLoad::default())
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<DumpLoad, A::Error> {
                let mut dump = DumpLoad::default();
                while let Some(key) = map.next_key::<Key>()? {
                    match key {
                        Key::Version => dump.version = map.next_value::<OptText>()?.0,
                        Key::Enums => dump.enums = map.next_value::<EnumsList>()?.0,
                        Key::Classes => dump.classes = map.next_value::<List<DumpClass>>()?.0,
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(dump)
            }
        }
        deserializer.deserialize_any(DumpVisitor)
    }
}

impl<'de> Deserialize<'de> for MemberDump {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<MemberDump, D::Error> {
        struct MemberDumpVisitor;
        impl<'de> Visitor<'de> for MemberDumpVisitor {
            type Value = MemberDump;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON value")
            }
            scalars_read_empty!(MemberDump);
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<MemberDump, A::Error> {
                skip_seq(seq).map(|()| MemberDump::default())
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<MemberDump, A::Error> {
                let mut dump = MemberDump::default();
                while let Some(key) = map.next_key::<Key>()? {
                    match key {
                        Key::Classes => dump.classes = map.next_value::<List<MemberClass>>()?.0,
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(dump)
            }
        }
        deserializer.deserialize_any(MemberDumpVisitor)
    }
}
