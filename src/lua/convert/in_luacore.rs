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

/// The number `text` starts with, as C's strtod reads it (white space before it, a hexadecimal or an infinity too; what follows is
/// not read), or None
#[doc(hidden)]
pub fn leading_number(text: &[u8]) -> Option<f64> {
    let start = text.iter().position(|byte| !matches!(byte, b' ' | b'\t'..=b'\r'))?;
    let text = &text[start..];
    let sign = usize::from(matches!(text.first(), Some(b'+' | b'-')));
    let body = &text[sign..];
    let starts = |word: &[u8]| body.len() >= word.len() && body[..word.len()].eq_ignore_ascii_case(word);
    let number = if starts(b"inf") {
        f64::INFINITY
    } else if starts(b"nan") {
        f64::NAN
    } else if starts(b"0x") && body.get(2).is_some_and(u8::is_ascii_hexdigit) {
        body[2..].iter().map_while(|byte| (*byte as char).to_digit(16)).fold(0.0, |sum, digit| sum * 16.0 + f64::from(digit))
    } else {
        let digits = |from: usize| body[from..].iter().take_while(|byte| byte.is_ascii_digit()).count();
        let whole = digits(0);
        let point = usize::from(body.get(whole) == Some(&b'.'));
        let fraction = if point == 1 { digits(whole + 1) } else { 0 };
        if whole + fraction == 0 {
            return None;
        }
        let mut end = whole + point + fraction;
        if matches!(body.get(end), Some(b'e' | b'E')) {
            let exponent = end + 1 + usize::from(matches!(body.get(end + 1), Some(b'+' | b'-')));
            let count = if exponent <= body.len() { digits(exponent) } else { 0 };
            if count > 0 {
                end = exponent + count;
            }
        }
        std::str::from_utf8(&body[..end]).ok()?.parse().ok()?
    };
    Some(if text.first() == Some(&b'-') { -number } else { number })
}
