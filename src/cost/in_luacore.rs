//! What the crate `luacore` has of `cost`, which itself is in `base`

/// A property write a client refuses, past [`RAISED`](super::RAISED) (lua/raw.rs write_refused_price, from the error's words): read only, an
/// enum's unknown item or a value an enum cannot take, a locked or circular Parent ([`WRITE_REFUSED`]: 4.34-4.87 us in all, past an
/// empty pcall, measured as [`SCRIPT_ERROR`](super::SCRIPT_ERROR): read only 4.52-4.59, "Nope" for Material 4.59-4.87, a function for Material 4.56-4.70,
/// a destroyed part's Parent 4.34-4.46, a circular Parent 4.66-4.67), an Instance of a class the property does not take (a Folder for a
/// Beam's Attachment0 4.47-4.60, a Weld's Part0 4.32-4.63, the read-only Humanoid.RootPart 4.09-4.63, and for CurrentCamera 4.59-4.71:
/// two headless clients and two servers, each row scaled by its session's FindFirstChild(nil)); a value of the wrong type for any
/// other property ([`WRITE_CAST_REFUSED`]: 7.47-7.83 in all: a string for Size 7.47-7.76, a function for Name 7.55-7.70, a number
/// for an ObjectValue's Value 7.73-7.79, a Vector3 for Color 7.64-7.73, a string for CFrame 7.50-7.83; a table or a Content for a
/// ContentId, a string for a Content and a number for a Ray or a SecurityCapabilities property likewise, 7.8 to 8.4 calm). A
/// Parent written a number raises at the script's line (2.67-2.79, RAISED_AT_CALLER), and an unknown member's write costs RAISED
/// alone (3.15-3.18).
pub const WRITE_REFUSED: f64 = 1.2e-6;
pub const WRITE_CAST_REFUSED: f64 = 4.2e-6;
