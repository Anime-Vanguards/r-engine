//! Luau number semantics the text engine relies on: every Luau number is an f64, `//` is floor
//! division, `math.max` / `math.min` / `math.clamp` keep their NaN behaviour,
//! float32 round trips go through `buffer.writef32`, and `tonumber` parses like `luaO_str2d`.


#[doc(hidden)]
pub use r_engine_kinds::gui::num::in_kinds;
pub use in_kinds::{clamp, f32r, lmax, next_f32};

/// `math.min(a, b)`.
#[inline]
pub fn lmin(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

/// Luau `a // b`.
#[inline]
pub fn idiv(a: f64, b: f64) -> f64 {
    (a / b).floor()
}

/// C `isspace` in the C locale (Lua patterns' `%s`).
#[inline]
pub fn c_isspace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

/// `tonumber(s)` for a string: `luaO_str2d` (strtod, which reads hexadecimal numbers too; trailing
/// whitespace allowed). The string ends at its first NUL like the C string it is read as.
pub fn tonumber(source: &[u8]) -> Option<f64> {
    let end = source.iter().position(|&byte| byte == 0).unwrap_or(source.len());
    let text = &source[..end];
    let (value, consumed) = crate::lua::convert::in_luacore::strtod(text)?;
    if text[consumed..].iter().all(|&byte| c_isspace(byte)) {
        Some(value)
    } else {
        None
    }
}
