//! What the crate `lualib` has of `cost`, which itself is in `base`

/// IsA through NAMECALL replaces one host call with a cheaper C call. A playing Studio 0.751
/// client saved about 5 ns less than the clock predicted. A captured IsA already paid the host call.
pub const ISA_NAMECALL: f64 = 5.0e-9;

/// Recursive FindFirstChildWhichIsA (Studio 0.751, repeated searches on a playing client). A hit ends
/// the walk without descending. A miss scans the siblings and schedules their subtrees. Beyond the
/// receiver, each nonempty list exhausted also costs a setup, even for the same total number of nodes.
pub fn find_class(before_match: usize, exhausted: usize, extra_lists: usize) -> f64 {
    before_match as f64 * 0.4844530279204987e-9 + exhausted as f64 * 1.704854861583339e-9 + extra_lists as f64 * 23.82359958785166e-9
}

/// Extra work when setting a text control's font in a 0.751 Studio client.
/// Alternating the same two fonts separates the cost of the setter from the
/// additional work on a change. FontFace values were made before timing.
#[doc(hidden)]
pub fn font_setter(face: bool, changed: bool) -> f64 {
    let setter = if face { 0.27e-6 } else { 0.22e-6 };
    setter + if changed { 0.35e-6 } else { 0.0 }
}

/// Studio 0.751 clients pay a step at 16 incoming UTF-8 bytes. Alternating the
/// old and new lengths isolated the input cost, including on equal writes.
#[doc(hidden)]
pub fn text_input(bytes: usize, changed: bool) -> f64 {
    if bytes < 16 { 0.0 } else if changed { 0.35e-6 } else { 0.13e-6 }
}
