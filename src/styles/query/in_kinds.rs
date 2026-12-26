//! What the crate `kinds` has of `styles::query`, which itself is in `engine`

use super::*;

/// The built-in query selectors, which "can match an instance without a StyleQuery instance" (StyleRule.Selector,
/// https://create.roblox.com/docs/reference/engine/classes/StyleRule#Selector): each holds while its condition, as a StyleQuery
/// of that condition compares it, holds for the device
#[doc(hidden)]
pub const BUILTINS: [(&str, &str, &str); 12] = [
    ("ReducedMotionEnabledFalse", "", "false"),
    ("ReducedMotionEnabledTrue", "", "true"),
    ("PreferredInputGamepad", "PreferredInput", "Gamepad"),
    ("PreferredInputKeyboardAndMouse", "PreferredInput", "KeyboardAndMouse"),
    ("PreferredInputTouch", "PreferredInput", "Touch"),
    ("PreferredTextSizeMedium", "PreferredTextSize", "Medium"),
    ("PreferredTextSizeLarge", "PreferredTextSize", "Large"),
    ("PreferredTextSizeLarger", "PreferredTextSize", "Larger"),
    ("PreferredTextSizeLargest", "PreferredTextSize", "Largest"),
    ("ViewportDisplaySizeSmall", "DisplaySize", "Small"),
    ("ViewportDisplaySizeMedium", "DisplaySize", "Medium"),
    ("ViewportDisplaySizeLarge", "DisplaySize", "Large"),
];

/// A query as the last check found it
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct Held {
    #[doc(hidden)]
    pub parent: Option<InstanceId>,
    #[doc(hidden)]
    pub name: Str,
    #[doc(hidden)]
    pub active: bool,
}
