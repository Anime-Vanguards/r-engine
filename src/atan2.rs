// Single-precision inputs and output, as in cframe_order (Studio 0.751). On Linux,
// rounding atan2 once to float32 matches all 900 measured vector and Euler components.
#[inline]
pub(super) fn atan2(y: f32, x: f32) -> f32 {
    if cfg!(target_os = "windows") { y.atan2(x) } else { f64::from(y).atan2(f64::from(x)) as f32 }
}
