//! What the crate `luacore` has of `lua::convert`, which itself is in `engine`

use super::*;
use lune_roblox::datatypes::create as lune_create;
use lune_roblox::datatypes::types as lune;
use mlua::prelude::*;
use rbx_dom_weak::types as dom;
use rbx_dom_weak::types::Variant;

/// Other rbx-dom datatypes as Lune userdata.
pub fn dom_to_lua(lua: &Lua, variant: &Variant) -> LuaResult<LuaValue> {
    Ok(match variant {
        Variant::Axes(v) => LuaValue::UserData(lune_create::axes(lua, lune::Axes::from(*v))?),
        Variant::BrickColor(v) => LuaValue::UserData(lune_create::brick_color(lua, lune::BrickColor::from(*v))?),
        Variant::CFrame(v) => LuaValue::UserData(lune_create::cframe(lua, lune::CFrame::from(*v))?),
        Variant::Faces(v) => LuaValue::UserData(lune_create::faces(lua, lune::Faces::from(*v))?),
        Variant::Ray(v) => LuaValue::UserData(lune_create::ray(lua, lune::Ray::from(*v))?),
        Variant::Region3(v) => LuaValue::UserData(lune_create::region3(lua, lune::Region3::from(*v))?),
        Variant::Region3int16(v) => LuaValue::UserData(lune_create::region3int16(lua, lune::Region3int16::from(*v))?),
        Variant::UniqueId(v) => LuaValue::UserData(lune_create::unique_id(lua, lune::UniqueId::from(*v))?),
        Variant::Vector2int16(v) => LuaValue::UserData(lune_create::vector2int16(lua, lune::Vector2int16::from(*v))?),
        Variant::Vector3int16(v) => LuaValue::UserData(lune_create::vector3int16(lua, lune::Vector3int16::from(*v))?),
        Variant::PhysicalProperties(dom::PhysicalProperties::Custom(v)) => {
            LuaValue::UserData(lune_create::physical_properties(lua, lune::PhysicalProperties::from(*v))?)
        }
        _ => LuaValue::Nil,
    })
}

/// A script's Vector3 as a property stores it: its float32 components as they are. (lune's conversion rounds each
/// fractional part to 1/65536, which is for the files it writes: a playing client keeps the float, measured with
/// notes/macro/bodyprobe.luau.)
#[doc(hidden)]
pub fn vector3_exact(v: &lune::Vector3) -> dom::Vector3 {
    dom::Vector3::new(v.0.x, v.0.y, v.0.z)
}

/// A script's CFrame as a property stores it: position and rotation rows as the float32s the script made (lune's
/// conversion rounds each to 1/65536: CFrame.Angles(0.001, 0, 0) read back sin 0.001007; a client reads 0.001000).
#[doc(hidden)]
pub fn cframe_exact(v: &lune::CFrame) -> dom::CFrame {
    let (x, y, z, w) = (v.0.x_axis, v.0.y_axis, v.0.z_axis, v.0.w_axis);
    dom::CFrame::new(
        dom::Vector3::new(w.x, w.y, w.z),
        dom::Matrix3::new(dom::Vector3::new(x.x, y.x, z.x), dom::Vector3::new(x.y, y.y, z.y), dom::Vector3::new(x.z, y.z, z.z)),
    )
}

/// An `int` property's value for an assigned number, as a C cast to a 32-bit integer gives it: toward zero, and the
/// minimum for a number out of range or not finite (measured in a playing client, Studio 0.744,
/// tools/parity/probes/coercion.luau: ZIndex = 2.7, -2.7, 2^31, 1e20, NaN, inf read 2, -2, then -2147483648).
#[inline]
#[doc(hidden)]
pub fn int32_for(number: f64) -> f64 {
    // (+ 0.0: an integer has no negative zero; -0.5 reads 0)
    let truncated = number.trunc() + 0.0;
    if truncated >= i32::MIN as f64 && truncated <= i32::MAX as f64 { truncated } else { i32::MIN as f64 }
}

/// An `int64` property's value for an assigned number: rounded half away from zero, zero for a number out of range or
/// not finite (measured likewise: IntValue.Value = 2.5, -2.5, 0.5, 1e20, NaN read 3, -3, 1, 0, 0), 2^63 itself the least int64
/// (and the text "9223372036854775807", a number's text being read as a number; 9.3e18 reads 0: Studio 0.747, a client and a server,
/// tools/parity/probes/constrained_values.luau).
#[inline]
#[doc(hidden)]
pub fn int64_for(number: f64) -> f64 {
    const LIMIT: f64 = 9.223372036854775808e18;
    let rounded = number.round() + 0.0;
    if rounded == LIMIT {
        -LIMIT
    } else if rounded >= -LIMIT && rounded < LIMIT {
        rounded
    } else {
        0.0
    }
}

/// A Vector2 property's value for an assigned one, each axis kept within the property's [`Limits`] (AnchorPoint's 0 to 1), or made one
/// long (UIDragDetector.DragAxis)
#[inline]
pub fn vector2_for(info: &PropertyInfo, value: dom::Vector2) -> dom::Vector2 {
    match info.limits {
        Limits::None => value,
        Limits::PointedFrom(_) => {
            let [x, y, _] = info.limits.direction([value.x, value.y, 0.0]);
            dom::Vector2::new(x, y)
        }
        limits => dom::Vector2::new(limits.keep(value.x as f64) as f32, limits.keep(value.y as f64) as f32),
    }
}

/// A NumberRange property's value for an assigned one, each end kept within the property's [`Limits`] (AudioEqualizer.MidRange's 200 to
/// 20,000)
#[inline]
pub fn number_range_for(info: &PropertyInfo, value: dom::NumberRange) -> dom::NumberRange {
    match info.limits {
        Limits::None => value,
        limits => dom::NumberRange::new(limits.keep(value.min as f64) as f32, limits.keep(value.max as f64) as f32),
    }
}

/// What a string property stores of a script's string: what comes before its first NUL (a client's StringValue.Value, Name,
/// TextLabel.Text and Decal.Texture read "a" for "a\0b", and writing "a\0c" over it changes nothing); an attribute and a
/// remote's argument keep every byte. Measured in Roblox 0.747: tools/parity/probes/loopback/replicated_values.luau.
#[inline]
pub fn property_text(bytes: &[u8]) -> Str {
    Str::new(bytes.split(|&byte| byte == 0).next().unwrap_or_default())
}

/// A number as a method's string parameter reads it: up to 20 significant digits, as C's `%.20g` writes them (`0.1` is
/// `0.10000000000000000555`, `1e20` is `1e+20`), and `NAN`, `INF`, `-INF`.
pub fn cast_number_text(number: f64) -> String {
    if number.is_nan() {
        return "NAN".into();
    }
    if number.is_infinite() {
        return if number > 0.0 { "INF" } else { "-INF" }.into();
    }
    let scientific = format!("{number:.19e}");
    let (mantissa, exponent) = scientific.split_once('e').expect("an exponent");
    let exponent: i32 = exponent.parse().expect("a whole exponent");
    let trimmed = |digits: &str| if digits.contains('.') { digits.trim_end_matches('0').trim_end_matches('.').to_string() } else { digits.to_string() };
    if (-4..20).contains(&exponent) {
        trimmed(&format!("{number:.*}", (19 - exponent) as usize))
    } else {
        format!("{}e{}{:02}", trimmed(mantissa), if exponent < 0 { '-' } else { '+' }, exponent.abs())
    }
}

/// A Vector3 as a method's string parameter reads it: each component with nine significant digits, NaN and the infinities
/// as `NAN`, `INF` and `-INF`, as a Vector2's tostring writes its own (measured, Studio 0.748 on a playing client:
/// `0.100000001, 0.333333343, 2` where tostring gives `0.10000000149011612, 0.3333333432674408, 2`, and `NAN, INF, -INF`).
pub fn cast_vector_text(vector: mlua::Vector) -> String {
    let digits = |component: f32| lune_roblox::datatypes::types::format_g(component as f64, 9);
    format!("{}, {}, {}", digits(vector.x()), digits(vector.y()), digits(vector.z()))
}

fn c_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t'..=b'\r')
}

/// C's strtod: the number `text` starts with (white space before it, hexadecimal with a fraction and a `p` exponent, infinities and NaN
/// too) and how many bytes it is, the space included; None when it starts with none. What follows is not read. The one reader of
/// number text of this kind: method arguments, `tonumber` and the text of datatypes go through it.
#[doc(hidden)]
pub fn strtod(text: &[u8]) -> Option<(f64, usize)> {
    let mut index = 0;
    while index < text.len() && c_space(text[index]) {
        index += 1;
    }
    let mut negative = false;
    if index < text.len() && (text[index] == b'+' || text[index] == b'-') {
        negative = text[index] == b'-';
        index += 1;
    }
    let sign = |value: f64| if negative { -value } else { value };
    let rest = &text[index..];
    let lower = |count: usize| -> Vec<u8> { rest.iter().take(count).map(|byte| byte.to_ascii_lowercase()).collect() };

    // Hexadecimal floating constant.
    if rest.len() >= 2 && rest[0] == b'0' && (rest[1] | 0x20) == b'x' {
        let mut cursor = 2;
        let mut mantissa: f64 = 0.0;
        let mut digits = 0;
        let mut exponent: i64 = 0;
        while cursor < rest.len() && (rest[cursor] as char).is_ascii_hexdigit() {
            mantissa = mantissa * 16.0 + (rest[cursor] as char).to_digit(16).unwrap() as f64;
            digits += 1;
            cursor += 1;
        }
        if cursor < rest.len() && rest[cursor] == b'.' {
            cursor += 1;
            while cursor < rest.len() && (rest[cursor] as char).is_ascii_hexdigit() {
                mantissa = mantissa * 16.0 + (rest[cursor] as char).to_digit(16).unwrap() as f64;
                exponent -= 4;
                digits += 1;
                cursor += 1;
            }
        }
        if digits > 0 {
            if cursor < rest.len() && (rest[cursor] | 0x20) == b'p' {
                let mut probe = cursor + 1;
                let mut exponent_negative = false;
                if probe < rest.len() && (rest[probe] == b'+' || rest[probe] == b'-') {
                    exponent_negative = rest[probe] == b'-';
                    probe += 1;
                }
                let exponent_start = probe;
                let mut value: i64 = 0;
                while probe < rest.len() && rest[probe].is_ascii_digit() {
                    value = value.saturating_mul(10).saturating_add((rest[probe] - b'0') as i64);
                    probe += 1;
                }
                if probe > exponent_start {
                    exponent += if exponent_negative { -value } else { value };
                    cursor = probe;
                }
            }
            let value = mantissa * 2f64.powi(exponent.clamp(-2000, 2000) as i32);
            return Some((sign(value), index + cursor));
        }
        // "0x" without digits: strtod reads the "0".
        return Some((sign(0.0), index + 1));
    }

    if lower(8) == b"infinity" {
        return Some((sign(f64::INFINITY), index + 8));
    }
    if lower(3) == b"inf" {
        return Some((sign(f64::INFINITY), index + 3));
    }
    if lower(3) == b"nan" {
        let mut cursor = 3;
        if cursor < rest.len() && rest[cursor] == b'(' {
            let mut probe = cursor + 1;
            while probe < rest.len() && (rest[probe].is_ascii_alphanumeric() || rest[probe] == b'_') {
                probe += 1;
            }
            if probe < rest.len() && rest[probe] == b')' {
                cursor = probe + 1;
            }
        }
        return Some((f64::NAN, index + cursor));
    }

    let mut cursor = 0;
    let mut digits = 0;
    while cursor < rest.len() && rest[cursor].is_ascii_digit() {
        cursor += 1;
        digits += 1;
    }
    if cursor < rest.len() && rest[cursor] == b'.' {
        cursor += 1;
        while cursor < rest.len() && rest[cursor].is_ascii_digit() {
            cursor += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    if cursor < rest.len() && (rest[cursor] | 0x20) == b'e' {
        let mut probe = cursor + 1;
        if probe < rest.len() && (rest[probe] == b'+' || rest[probe] == b'-') {
            probe += 1;
        }
        let exponent_start = probe;
        while probe < rest.len() && rest[probe].is_ascii_digit() {
            probe += 1;
        }
        if probe > exponent_start {
            cursor = probe;
        }
    }
    let literal = std::str::from_utf8(&rest[..cursor]).ok()?;
    let value: f64 = literal.parse().ok()?;
    Some((sign(value), index + cursor))
}

/// The number `text` starts with, as [`strtod`] reads it, or None
#[doc(hidden)]
pub fn leading_number(text: &[u8]) -> Option<f64> {
    strtod(text).map(|(number, _)| number)
}
