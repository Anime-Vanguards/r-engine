//! What the crate `kinds` has of `styles::codec`, which itself is in `gui`



/// A TweenInfo as a transition keeps it: f32 Time, f32 DelayTime, i32 RepeatCount, u32 EasingStyle, u32 EasingDirection (the enum
/// items' values) and a u8 Reverses, little endian.
#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub struct Transition {
    #[doc(hidden)]
    pub time: f32,
    #[doc(hidden)]
    pub delay: f32,
    #[doc(hidden)]
    pub repeats: i32,
    #[doc(hidden)]
    pub style: u32,
    #[doc(hidden)]
    pub direction: u32,
    #[doc(hidden)]
    pub reverses: bool,
}
