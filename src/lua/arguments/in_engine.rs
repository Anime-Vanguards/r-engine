//! What the crate `engine` has of `lua::arguments`, which itself is in `luacore`

use super::*;
use crate::in_engine::Engine;
use lune_roblox::datatypes::types as lune;
use crate::luau::prelude::*;
use super::super::Flow;
use super::super::convert;
use super::super::raise;
use super::super::typeof_value;

/// The values a client casts to null: an Enum, the Enums, a thread, a newproxy
#[doc(hidden)]
pub fn null(engine: &Engine, value: &LuaValue) -> bool {
    match value {
        LuaValue::Thread(_) => true,
        LuaValue::UserData(_) => matches!(typeof_value(engine, value).as_str(), "Enum" | "Enums" | "userdata"),
        _ => false,
    }
}

/// What an Object parameter of a method that does not yield takes: nil, an Instance, or a value a client casts to null; anything else
/// raises "Unable to cast value to Object". For the behaviours that cast their own player after their arguments' copy, as a client
/// casts it (the remotes' FireClient and InvokeClient: tools/parity/probes/argument_checks_emulated.luau)
#[doc(hidden)]
pub fn object_cast(engine: &Engine, value: &LuaValue) -> Result<(), Flow> {
    if value.is_nil() || super::super::instance_id(value).is_some() || null(engine, value) { Ok(()) } else { raise("Unable to cast value to Object") }
}

/// Whether `value`'s typeof is `of`: the common datatypes by their own type (an emulated method's Vector3, Vector2, Color3, CFrame,
/// UDim2 and Content arguments, in loops that draw or build meshes), anything else by asking typeof, which calls into Luau
#[doc(hidden)]
pub fn is_datatype(engine: &Engine, value: &LuaValue, of: &str) -> bool {
    let quick = match (value, of) {
        (LuaValue::Vector(_), _) => Some(of == "Vector3"),
        (LuaValue::UserData(data), "Vector2") => data.is::<lune::Vector2>().then_some(true),
        (LuaValue::UserData(data), "Color3") => data.is::<lune::Color3>().then_some(true),
        (LuaValue::UserData(data), "CFrame") => data.is::<lune::CFrame>().then_some(true),
        (LuaValue::UserData(data), "UDim2") => data.is::<lune::UDim2>().then_some(true),
        (LuaValue::UserData(data), "Content") => data.is::<super::super::types::LContent>().then_some(true),
        _ => None,
    };
    quick.unwrap_or_else(|| typeof_value(engine, value) == of)
}

/// The vector a client takes a text for ([`Text::Parts`]): `COUNT` numbers or more between commas or semicolons, each what its part
/// starts with, else 0
#[doc(hidden)]
pub fn numbers_text<const COUNT: usize>(text: &[u8]) -> Option<[f32; COUNT]> {
    if !Text::Parts(COUNT).takes(text) {
        return None;
    }
    let mut parts = text.split(|byte| matches!(byte, b',' | b';')).map(|part| convert::in_luacore::leading_number(part).unwrap_or(0.0) as f32);
    Some(std::array::from_fn(|_| parts.next().unwrap_or(0.0)))
}

/// The colour a client takes a text for ([`Text::Color`]): three numbers ("1, 2, 3", measured), or six hex digits after "#" or "0x"
/// (not measured: each pair a byte)
#[doc(hidden)]
pub fn color_text(text: &[u8]) -> Option<[f32; 3]> {
    if !Text::Color.takes(text) {
        return None;
    }
    match text.strip_prefix(b"#").or_else(|| text.strip_prefix(b"0x")).filter(|digits| digits.len() == 6) {
        Some(digits) => Some([0, 2, 4].map(|at| {
            let byte = std::str::from_utf8(&digits[at..at + 2]).ok().and_then(|pair| u8::from_str_radix(pair, 16).ok()).unwrap_or(0);
            f32::from(byte) / 255.0
        })),
        None => numbers_text(text),
    }
}

/// Methods of `Kind` that need what only this crate and those above it have
#[doc(hidden)]
pub trait KindInEngine: ::core::marker::Sized {
    /// A parameter's word in src/lua/method_arguments.rs, its "?" taken off: the engine type, an Instance's or Object's class after ":",
    /// an enum's after "Enum."
    fn parse(engine: &Engine, word: &str) -> Option<Self>;
}

impl KindInEngine for Kind {
    fn parse(engine: &Engine, word: &str) -> Option<Self> {
        if let Some(name) = word.strip_prefix("Enum.") {
            let id = engine.reflection.enum_id(name)?;
            return Some(if LOOSE_ENUMS.contains(&name) { Self::LooseEnum(id) } else { Self::Enum(id) });
        }
        if let Some((of, class)) = word.split_once(':') {
            return Some(Self::Object { class: engine.class_id(class), object: of == "Object" });
        }
        Some(match word {
            "string" => Self::Text,
            "Variant" | "Tuple" => Self::Any,
            "Instance" => Self::Object { class: None, object: false },
            "Object" => Self::Object { class: None, object: true },
            "Instances" => Self::Objects,
            "int64" => Self::Whole("int64"),
            "User" => Self::Whole("User"),
            "int" => Self::Int,
            "float" => Self::Number("float"),
            "double" => Self::Number("double"),
            "bool" => Self::Bool,
            "ValueArray" => Self::Array,
            "ValueTable" => Self::Dictionary,
            "WeakFunctionRef" => Self::Function,
            "ContentId" => Self::ContentId,
            "Content" => Self::Content,
            "Buffer" => Self::Buffer,
            _ => {
                let &(_, of, name, text) = DATATYPES.iter().find(|entry| entry.0 == word)?;
                Self::Datatype(of, name, text)
            }
        })
    }
}
