//! What the crate `kinds` has of `gui::num`, which itself is in `gui`



/// `TextLayout.Float32`: rounds to single precision (round to nearest even, like `buffer.writef32`).
#[inline]
pub fn f32r(value: f64) -> f64 {
    value as f32 as f64
}

/// The next float32 above a non-negative float32 value (`NextFloat32` in runtime/layout/init.luau).
#[inline]
pub fn next_f32(value: f64) -> f64 {
    f32::from_bits((value as f32).to_bits().wrapping_add(1)) as f64
}

/// `math.max(a, b)`: the first argument unless the second is greater (NaN stays when first).
#[inline]
pub fn lmax(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

/// `math.clamp(v, min, max)` (Luau raises when min > max; callers never pass that).
#[inline]
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    let result = if value < min { min } else { value };
    if result > max { max } else { result }
}

/// C `isspace` in the C locale (Lua patterns' `%s`).
#[inline]
pub fn c_isspace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}
