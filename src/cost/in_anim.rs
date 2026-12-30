//! What the crate `anim` has of `cost`, which itself is in `base`

/// Shared by the stored and computed property paths.
#[doc(hidden)]
pub const READ_VECTOR2_EXTRA: f64 = 11.0e-9;

/// What a computed property getter adds beyond [`READ`](super::READ). A playing client checks the GUI layout even
/// when nothing moved (Studio 0.751, AbsoluteRotation about 15 ns beyond Rotation). Its rectangle
/// getters also return a Vector2 through the computed path, which skips `read_value`.
#[inline]
pub fn read_property_extra(property: &str) -> f64 {
    match property {
        "AbsolutePosition" | "AbsoluteSize" => 15.0e-9 + READ_VECTOR2_EXTRA,
        "AbsoluteRotation" => 15.0e-9,
        "Orientation" | "Rotation" | "WorldOrientation" | "WorldRotation" => 17.0e-9,
        "WorldPosition" | "WorldAxis" | "WorldSecondaryAxis" => 10.0e-9,
        "WorldCFrame" => 36.0e-9,
        _ => 0.0,
    }
}
