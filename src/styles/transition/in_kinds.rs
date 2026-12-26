//! What the crate `kinds` has of `styles::transition`, which itself is in `engine`

use super::*;

/// How far in a transition starts: a negative delay's length (CSS's), else nothing
#[inline]
#[doc(hidden)]
pub fn head_start(delay: f64) -> f64 {
    if delay < 0.0 { f32r(-delay) } else { 0.0 }
}
