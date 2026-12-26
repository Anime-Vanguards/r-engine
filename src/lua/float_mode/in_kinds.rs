//! What the crate `kinds` has of `lua::float_mode`, which itself is in `script`



/// The compiler's mutable global that asks luau_compile to fold constants in the flushing mode (luacode.h
/// LUAU_COMPILE_FLOATMODE_FLUSH; no source can name it, so it makes no global mutable)
pub const COMPILE_FLUSH: &str = "@floatmode:flush";

/// Whether this build can flush subnormal results without reading subnormal operands as zero (x86-64).
pub fn supported() -> bool {
    cfg!(target_arch = "x86_64")
}
