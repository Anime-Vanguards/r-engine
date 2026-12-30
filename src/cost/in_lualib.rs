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

/// A playing client's IsAncestorOf or IsDescendantOf with an Instance argument, beyond
/// method dispatch. Studio 0.751 took about 52 ns through eight parents, 69 at 32 and
/// 145 at 128 after subtracting the empty loop. Keep the long-chain rate above that.
pub fn relationship(steps: usize) -> f64 {
    26e-9 + steps.min(128).saturating_sub(10) as f64 * 0.8e-9 + steps.saturating_sub(128) as f64 * ANCESTOR_STEP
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

/// GetPropertyChangedSignal beyond the call (0.42 us in all).
pub const PROPERTY_SIGNAL: f64 = 0.34e-6;

/// What a method or a child lookup reads beyond an instance touched alone in the frame: its attributes, its list of children, the
/// children themselves, each a miss of its own where the instance was made apart from the last one ([`super::COLD_TOUCH_ALONE`]; made
/// together, castprobe read none of it: GetAttribute and FindFirstChild 0.10 and 0.11 us in all). Client 0.751, three to four sessions
/// at the speed of cold data in each, less the lone first touch: GetAttribute of an attribute a folder has 0.41 us (0.55 to 0.59 in
/// all; one it lacks 0.2 with another there and nothing with none: neither priced); FindFirstChild over 1, 3 and 10 children 0.25 to
/// 0.63, the first of ten 0.39 (none for a folder without children), GetChildren
/// of 1, 5 and 20 0.29, 0.64 and 1.4; GetDescendants of 5 and 20 children 0.47 and 1.2. IsA, IsDescendantOf, Name and Parent
/// read nothing more. FindFirstChildOfClass and FindFirstChildWhichIsA walk the same children and are priced as FindFirstChild, not measured.
pub const ATTRIBUTE_ALONE: f64 = 0.41e-6;
/// GetAttribute of an attribute the instance lacks while it has others (the same sessions): in a game only ([`super::EngineUses::apart`])
pub const ATTRIBUTE_LACKING: f64 = 0.35e-6;
pub const FIND_ALONE: f64 = 0.33e-6;

/// An attribute set to another value, beyond the call: SetAttribute of a string 0.43 us, a new key and its removal 0.43 a call, in
/// the parity bench (a Studio playtest read 0.77-0.83: its Properties window listens); to the value it holds 0.077
/// in all ([`ATTRIBUTE_SAME`] beyond the call)
pub const ATTRIBUTE_CHANGED: f64 = 0.38e-6;
/// What [`ATTRIBUTE_CHANGED`] (a DataModel's) costs less out of the DataModel, on a client and a server alike: a Folder's SetAttribute
/// 0.27-0.285 us in a Folder of ReplicatedStorage, ServerStorage or the Workspace against 0.195-0.235 with no parent or in a parentless
/// Folder (Roblox 0.747, two sessions of each side, the least of 15 samples, as [`super::DATA_MODEL_WRITE`])
pub const ATTRIBUTE_OUT_OF_DATA_MODEL: f64 = 0.063e-6;
pub const ATTRIBUTE_SAME: f64 = 0.032e-6;
/// One attribute GetAttributes lists (the same bench: five 0.205 us beyond the luau)
pub const ATTRIBUTE_LISTED: f64 = 0.032e-6;

/// Listing children on first use and the cost per child (see the measurements at [`ATTRIBUTE_ALONE`]).
pub const LIST_ALONE: f64 = 0.28e-6;
pub const LISTED_ALONE: f64 = 0.06e-6;
/// GetDescendants pays more for results below the immediate children in a Studio play client (Studio 0.751,
/// lists856 and lists860, flat and nested trees with the same result counts).
pub const INDIRECT_DESCENDANT: f64 = 4.54e-9;
/// The extra cost of a nested list beyond [`super::LISTED`]. Broad trees step up just after a power of two, then
/// fall back towards the cost per indirect result (Studio 0.751, lists863 and lists871). Use empty slots as
/// a measure of that step. This models the call, independently of the VM's own table allocations.
pub fn nested_list(results: usize, indirect: usize) -> f64 {
    let spare = if results > 64 && indirect > 0 {
        results.next_power_of_two().saturating_sub(results + indirect)
    } else {
        0
    };
    indirect as f64 * INDIRECT_DESCENDANT + spare as f64 * 2.24e-9
}

/// What os.clock does beyond its C call: it reads the system's timer. The parity bench's `loop.os.clock`, a read a step: 25.0 ns
/// (Studio 0.744), 27.8 (0.747) and 27.0 (client 0.751, the best of four runs, whose other loops ran 1.05 times the reference), where
/// r-engine read 12.5. The public tick() call reads the same timer at a different epoch. The parity bench's loop.tick
/// takes 25.2 ns on Studio 0.744 and 28.1 ns on 0.747.
pub const OS_CLOCK: f64 = 13e-9;
/// Public time() in client play, beyond its C call. The time value itself stays fixed for the frame.
pub const FRAME_TIME_READ: f64 = 20e-9;
