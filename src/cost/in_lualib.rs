//! What the crate `lualib` has of `cost`, which itself is in `base`

use super::{ANCESTOR_STEP, CALL};

/// IsA through NAMECALL replaces one host call with a cheaper C call. A playing Studio 0.751
/// client saved about 5 ns less than the clock predicted. A captured IsA already paid the host call.
pub const ISA_NAMECALL: f64 = 5.0e-9;

/// Recursive FindFirstChildWhichIsA (Studio 0.751, repeated searches on a playing client). A hit ends
/// the walk without descending. A miss scans the siblings and schedules their subtrees. Beyond the
/// receiver, each nonempty list exhausted also costs a setup, even for the same total number of nodes.
pub fn find_class(before_match: usize, exhausted: usize, extra_lists: usize) -> f64 {
    before_match as f64 * 0.4844530279204987e-9 + exhausted as f64 * 1.704854861583339e-9 + extra_lists as f64 * 23.82359958785166e-9
}

/// Work beyond the class search's call price. A 16-byte class cost about 40 ns more than a 15-byte
/// one even on a leaf without a parent. Short walks grew more slowly than long ones. Keep the
/// measured long-chain rate beyond 128 ancestors (Studio 0.751, walk670 and bound676b).
pub fn ancestor_class(bytes: usize, steps: usize, found: bool, namecall: bool) -> f64 {
    let argument = bytes as f64 * 1e-9 + if bytes >= 16 { 40e-9 } else { 0.0 };
    let walk = steps.min(16) as f64 * 0.25e-9
        + steps.saturating_sub(16).min(112) as f64 * 0.83e-9
        + steps.saturating_sub(128) as f64 * ANCESTOR_STEP;
    argument + walk + if found { 19e-9 } else { 0.0 } + if namecall { 4e-9 } else { 0.0 }
}

/// What GetStyled costs a client beyond [`CALL`] on an instance a StyleLink reaches: a styled property's 0.20-0.23 us in all, another
/// property's 0.10-0.11 (two headless 0.747 client sessions, 2,000 calls a sample less an empty loop: styling/probes/reference
/// cost-1.txt, cost-2.txt). An instance no link reaches keeps [`CALL`] (the sessions' 0.18-0.27 there are not charged: a run without
/// styles costs what it did).
pub const GET_STYLED_REACHED: f64 = 0.20e-6 - CALL;
pub const GET_STYLED_UNSTYLED_NAME: f64 = 0.105e-6 - CALL;
/// GetStyled(name, selector) on an instance with active styles, beyond [`CALL`]: blank text (the instance's own) 1.43 times a styled
/// GetStyled, a pseudo-instance's `::Class` 3.4 times (four headless 0.747 client sessions, 25 interleaved rounds of 10,000 calls a
/// case, medians of each session's ratio: blank 1.41-1.65, `::UICorner` 2.99-4.06; the sessions ran on a loaded PC, 0.36-0.48 us
/// for a styled GetStyled against ST0's 0.20, so the ratios price it on ST0's 0.20)
pub const GET_STYLED_BLANK: f64 = 0.29e-6 - CALL;
pub const GET_STYLED_PSEUDO: f64 = 0.68e-6 - CALL;
/// AddTag or RemoveTag of an instance a StyleLink reaches, beyond the call: an add and a remove 2.49-2.51 us there against 1.49-1.83 on
/// an instance no link reaches (the same sessions), half each
pub const TAG_STYLED: f64 = 0.4e-6;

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

/// Studio 0.751 clients setting Name, alternating two prepared strings or reusing one.
/// The extra cost starts at 16 bytes even on the second pass over the same names.
#[doc(hidden)]
pub fn name_input(bytes: usize, changed: bool) -> f64 {
    if bytes < 16 { 0.0 } else if changed { 0.21e-6 } else { 0.17e-6 }
}
