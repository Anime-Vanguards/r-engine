//! Which properties a style styles on each class, and how a rule's value becomes a property's styled value.
//!
//! Measured in a 0.747 playing client and its server (Roblox, script identity 2; tools/parity/probes/style_values.luau,
//! style_properties.luau, style_clamps.luau, style_tokens.luau, twice on each side; the lists are the client's own
//! ReflectionService:GetStyledPropertyNames, data/styled-properties.txt):
//!
//! - A class styles the properties its list names (a class not listed, its nearest listed superclass's); any other name a rule
//!   sets is ignored for it. BackgroundColor, Transparency, TextColor and Font style their current properties (BackgroundColor3,
//!   BackgroundTransparency, TextColor3, FontFace); BorderColor, FontSize and TextWrap style nothing.
//! - A value is cast to the property's type at the pass: a text is the number it starts with (`" 0.5 "`, `"0x10"`, `"7x"`; for an
//!   int property only a whole decimal one alone: style_number_text.luau), a bool 0 or 1; a number
//!   is a bool (0 false), `"true"` and `"false"` are; a number (`%.20g`), a bool, a Color3 (`1, 0, 0`) or an EnumItem (its name) is
//!   text; a BrickColor is a Color3; an int rounds half away from zero and is its least value past its range or for not-a-number;
//!   an enum takes an item of its own enum only. A float is a float32. Then the property's limits apply as for a write
//!   (reflection.rs Limits), but TextSize keeps any number. What does not cast names its reason (`Unable to cast string to
//!   Color3`, `Variant cast failed`).


use crate::gui_state::{
    Engine, Reflection, reflection::{EngineType, Limits, PropertyInfo, ScriptType}, value::{ContentValue, Str, Value},
};
use rbx_dom_weak::types::{self as dom, Variant};
use std::rc::Rc;

#[doc(hidden)]
pub use r_engine_kinds::styles::cast::in_kinds;
pub(crate) use in_kinds::Styled;

/// The type a cast's reason names a value by
fn type_name(value: &Value) -> &'static str {
    match value {
        Value::Nil => "nil",
        Value::Bool(_) => "bool",
        Value::Number(_) => "double",
        Value::String(_) => "string",
        Value::EnumItem(_) => "token",
        Value::Instance(_) | Value::NoInstance => "Object",
        Value::UDim(_) => "UDim",
        Value::UDim2(_) => "UDim2",
        Value::Vector2(_) => "Vector2",
        Value::Vector3(_) => "Vector3",
        Value::Color3(_) => "Color3",
        Value::Rect(_) => "Rect",
        Value::NumberRange(_) => "NumberRange",
        Value::NumberSequence(_) => "NumberSequence",
        Value::ColorSequence(_) => "ColorSequence",
        Value::Font(_) => "Font",
        Value::Content(_) => "Content",
        Value::Dom(variant) => match **variant {
            Variant::BrickColor(_) => "BrickColor",
            Variant::CFrame(_) => "CFrame",
            // (how a buffer a rule holds reaches a cast: resolve.rs)
            Variant::BinaryString(_) => "buffer",
            Variant::Ray(_) => "Ray",
            Variant::Region3(_) => "Region3",
            Variant::Region3int16(_) => "Region3int16",
            Variant::Vector2int16(_) => "Vector2int16",
            Variant::Vector3int16(_) => "Vector3int16",
            Variant::PhysicalProperties(_) => "PhysicalProperties",
            Variant::Faces(_) => "Faces",
            Variant::Axes(_) => "Axes",
            _ => "Variant",
        },
        Value::TweenInfo(_) => "TweenInfo",
        Value::Lua(_) => "Variant",
    }
}

/// A datatype a rule holds as a string property takes it: its text as `tostring` writes it, with no warning (Studio 0.751, a play test's
/// client and server: tools/parity/probes/studio_style_text_values.luau). None for a value that is none of these.
fn datatype_text(reflection: &Reflection, value: &Value) -> Option<String> {
    use lune_roblox::datatypes::types as lune;
    let nine = |component: f32| lune::format_g(f64::from(component), 9);
    let six = |number: f64| lune::format_g(number, 6);
    let item = |id| &*reflection.enum_item_info(id).name;
    Some(match value {
        Value::UDim(udim) => lune::UDim::from(*udim).to_string(),
        Value::UDim2(udim2) => lune::UDim2::from(*udim2).to_string(),
        Value::Vector2(vector) => lune::Vector2::from(*vector).to_string(),
        Value::Vector3(vector) => format!("{}, {}, {}", nine(vector.x), nine(vector.y), nine(vector.z)),
        Value::Rect(rect) => lune::Rect::from(*rect).to_string(),
        Value::NumberRange(range) => lune::NumberRange::from(*range).to_string(),
        Value::NumberSequence(sequence) => lune::NumberSequence::from((**sequence).clone()).to_string(),
        Value::ColorSequence(sequence) => lune::ColorSequence::from((**sequence).clone()).to_string(),
        Value::Font(font) => format!("Font {{ Family = {}, Weight = {}, Style = {} }}", font.family, item(font.weight), item(font.style)),
        Value::TweenInfo(info) => format!(
            "Time:{} DelayTime:{} RepeatCount:{} Reverses:{} EasingDirection:{} EasingStyle:{}",
            six(info.time),
            six(info.delay_time),
            info.repeat_count,
            if info.reverses { "True" } else { "False" },
            item(info.easing_direction),
            item(info.easing_style),
        ),
        Value::Dom(variant) => match &**variant {
            Variant::BrickColor(color) => lune::BrickColor::from(*color).to_string(),
            Variant::CFrame(cframe) => lune::CFrame::from(*cframe).to_string(),
            Variant::Ray(ray) => lune::Ray::from(*ray).to_string(),
            Variant::Region3(region) => lune::Region3::from(*region).to_string(),
            Variant::Region3int16(region) => lune::Region3int16::from(*region).to_string(),
            Variant::Vector2int16(vector) => lune::Vector2int16::from(*vector).to_string(),
            Variant::Vector3int16(vector) => lune::Vector3int16::from(*vector).to_string(),
            Variant::PhysicalProperties(dom::PhysicalProperties::Custom(physical)) => lune::PhysicalProperties::from(*physical).to_string(),
            Variant::Faces(faces) => held(&["Right", "Top", "Back", "Left", "Bottom", "Front"], faces.bits()),
            Variant::Axes(axes) => held(&["X", "Y", "Z"], axes.bits()),
            Variant::BinaryString(bytes) => format!("buffer {{ Size = {} }}", AsRef::<[u8]>::as_ref(bytes).len()),
            _ => return None,
        },
        _ => return None,
    })
}

/// The names of the bits set, the first name the lowest
fn held(names: &[&str], bits: u8) -> String {
    names.iter().enumerate().filter(|(bit, _)| (bits >> bit) & 1 == 1).map(|(_, name)| *name).collect::<Vec<_>>().join(", ")
}

fn failed(from: &Value, to: &str) -> String {
    format!("Unable to cast {} to {to}", type_name(from))
}

/// A text as an int property's number: whole, with a `-` or none before it and spaces around it, nothing else (`+7`, `7.5` and `0x7`
/// are none); a float property's is read as any float argument's (tools/parity/probes/style_number_text.luau)
fn int_text(text: &[u8]) -> Option<f64> {
    let text = std::str::from_utf8(text.trim_ascii()).ok()?;
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// An int property's styled number: rounded half away from zero, the least int32 past the range or for not-a-number
fn int32_rounded(number: f64) -> f64 {
    let rounded = number.round() + 0.0;
    if rounded >= i32::MIN as f64 && rounded <= i32::MAX as f64 { rounded } else { i32::MIN as f64 }
}

/// A styled number as the property keeps it, None where its limits refuse it (AspectRatio)
fn number_value(info: &PropertyInfo, number: f64) -> Option<f64> {
    let number = match info.engine_type {
        EngineType::Integer => int32_rounded(number),
        EngineType::Int64 => {
            let rounded = number.round() + 0.0;
            if rounded.is_finite() && rounded.abs() < 9.223372036854775808e18 { rounded } else { 0.0 }
        }
        EngineType::Float => number as f32 as f64,
        _ => number,
    };
    if info.limits == Limits::Positive && !(number > 0.0) {
        return None;
    }
    // (a write of less than 0 raises where a rule's is 0)
    Some(if info.limits == Limits::NotNegative { number.max(0.0) } else { info.limits.keep(number) })
}

/// The outcome of a cast: the value, a reason it failed (warned), or a value the property refuses without a word
pub(crate) enum Cast {
    Value(Value),
    Failed(String),
    Refused,
}

/// A rule's value cast to property `info`'s type
pub(crate) fn cast(engine: &Engine, info: &PropertyInfo, value: &Value) -> Cast {
    let reflection = &engine.reflection;
    match info.script_type {
        ScriptType::Number => {
            let number = match value {
                Value::Number(number) => *number,
                Value::Bool(on) => *on as u8 as f64,
                Value::String(text) => {
                    let whole = matches!(info.engine_type, EngineType::Integer | EngineType::Int64);
                    let number = if whole { int_text(text.as_bytes()) } else { r_engine_luacore::lua::convert::in_luacore::leading_number(text.as_bytes()) };
                    let Some(number) = number else { return Cast::Failed(failed(value, &info.engine_type_name)) };
                    number
                }
                _ => return Cast::Failed(failed(value, &info.engine_type_name)),
            };
            match number_value(info, number) {
                Some(number) => Cast::Value(Value::Number(number)),
                None => Cast::Refused,
            }
        }
        ScriptType::Boolean => match value {
            Value::Bool(on) => Cast::Value(Value::Bool(*on)),
            Value::Number(number) => Cast::Value(Value::Bool(*number != 0.0)),
            Value::String(text) if text.as_bytes() == b"true" => Cast::Value(Value::Bool(true)),
            Value::String(text) if text.as_bytes() == b"false" => Cast::Value(Value::Bool(false)),
            _ => Cast::Failed(failed(value, "bool")),
        },
        ScriptType::String => {
            let text = match value {
                Value::String(text) => text.clone(),
                Value::Number(number) => Str::from(crate::gui_state::lua::convert::cast_number_text(*number)),
                Value::Bool(on) => Str::from(if *on { "true" } else { "false" }),
                Value::Color3(color) => {
                    let g = |channel: f32| lune_roblox::datatypes::types::format_g(channel as f64, 6);
                    Str::from(format!("{}, {}, {}", g(color.r), g(color.g), g(color.b)))
                }
                Value::EnumItem(item) => Str::from(&*reflection.enum_item_info(*item).name),
                _ => match datatype_text(reflection, value) {
                    Some(text) => Str::from(text),
                    None => return Cast::Failed(failed(value, "string")),
                },
            };
            Cast::Value(Value::String(text))
        }
        ScriptType::EnumItem => match value {
            Value::EnumItem(item) if Some(reflection.enum_item_info(*item).enum_type) == info.enum_type => Cast::Value(Value::EnumItem(*item)),
            _ => Cast::Failed("Variant cast failed".into()),
        },
        ScriptType::Color3 => match value {
            Value::Color3(color) => Cast::Value(Value::Color3(*color)),
            Value::Dom(variant) => match &**variant {
                Variant::BrickColor(brick) => Cast::Value(Value::Color3(brick_color3(*brick))),
                _ => Cast::Failed(failed(value, "Color3")),
            },
            _ => Cast::Failed(failed(value, "Color3")),
        },
        ScriptType::BrickColor => match value {
            Value::Dom(variant) if matches!(**variant, Variant::BrickColor(_)) => Cast::Value(value.clone()),
            _ => Cast::Failed(failed(value, "BrickColor")),
        },
        ScriptType::Vector2 => match value {
            Value::Vector2(vector) => Cast::Value(Value::Vector2(crate::gui_state::lua::convert::vector2_for(info, *vector))),
            _ => Cast::Failed(failed(value, "Vector2")),
        },
        ScriptType::Content => match value {
            Value::Content(_) => Cast::Value(value.clone()),
            Value::String(uri) if uri.is_empty() => Cast::Value(Value::Content(Rc::new(ContentValue::None))),
            Value::String(uri) => Cast::Value(Value::Content(Rc::new(ContentValue::Uri(uri.clone())))),
            _ => Cast::Failed(failed(value, "Content")),
        },
        ScriptType::Vector3 => match value {
            Value::Vector3(v) => {
                let [x, y, z] = info.limits.direction([v.x, v.y, v.z]);
                Cast::Value(Value::Vector3(rbx_dom_weak::types::Vector3::new(x, y, z)))
            }
            _ => Cast::Failed(failed(value, info.cast_type())),
        },
        ScriptType::Instance => Cast::Failed(failed(value, "Object")),
        ScriptType::Any | ScriptType::Other => Cast::Value(value.clone()),
        kind => {
            let same = matches!(
                (kind, value),
                (ScriptType::UDim2, Value::UDim2(_))
                    | (ScriptType::UDim, Value::UDim(_))
                    | (ScriptType::Rect, Value::Rect(_))
                    | (ScriptType::NumberRange, Value::NumberRange(_))
                    | (ScriptType::NumberSequence, Value::NumberSequence(_))
                    | (ScriptType::ColorSequence, Value::ColorSequence(_))
                    | (ScriptType::Font, Value::Font(_))
            ) || matches!((kind, value), (ScriptType::CFrame, Value::Dom(variant)) if matches!(**variant, Variant::CFrame(_)));
            if same { Cast::Value(value.clone()) } else { Cast::Failed(failed(value, info.cast_type())) }
        }
    }
}

/// A legacy name's value as its current property takes it: BackgroundColor's and TextColor's BrickColor (or Color3) a Color3,
/// Transparency's number as BackgroundTransparency's, Font's EnumItem the face it names
pub(crate) fn cast_legacy(engine: &Engine, legacy: &PropertyInfo, current: &PropertyInfo, value: &Value) -> Cast {
    match legacy.script_type {
        ScriptType::BrickColor => match value {
            Value::Color3(_) | Value::Dom(_) => cast(engine, current, value),
            _ => Cast::Failed(failed(value, "BrickColor")),
        },
        ScriptType::EnumItem => match value {
            Value::EnumItem(item) if Some(engine.reflection.enum_item_info(*item).enum_type) == legacy.enum_type => {
                Cast::Value(Value::Font(Rc::new(crate::gui_state::lua::types::font_from_enum(engine, *item))))
            }
            _ => Cast::Failed("Variant cast failed".into()),
        },
        _ => cast(engine, current, value),
    }
}

fn brick_color3(brick: dom::BrickColor) -> dom::Color3 {
    let c = brick.to_color3uint8();
    dom::Color3::new(c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0)
}

/// A token: a value whose text, spaces, tabs and newlines around it dropped, is `$Name` with Name an identifier (ASCII letters,
/// digits, `-` and `_`); its name
pub(crate) fn token(value: &Value) -> Option<&[u8]> {
    let Value::String(text) = value else { return None };
    let bytes = text.as_bytes();
    let space = |byte: &u8| matches!(byte, b' ' | b'\t' | b'\n' | b'\r');
    let start = bytes.iter().position(|byte| !space(byte))?;
    let end = bytes.iter().rposition(|byte| !space(byte))? + 1;
    let name = bytes[start..end].strip_prefix(b"$")?;
    (!name.is_empty() && name.iter().all(|&byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')).then_some(name)
}
