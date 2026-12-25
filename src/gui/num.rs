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
    let (value, consumed) = strtod(text)?;
    if text[consumed..].iter().all(|&byte| c_isspace(byte)) {
        Some(value)
    } else {
        None
    }
}

/// strtod: returns the value and the number of bytes consumed (None when nothing converts).
fn strtod(text: &[u8]) -> Option<(f64, usize)> {
    let mut index = 0;
    while index < text.len() && c_isspace(text[index]) {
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
