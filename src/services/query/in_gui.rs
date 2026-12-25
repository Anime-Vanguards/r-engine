//! What the crate `gui` has of `services::query`, which itself is in `services`



/// The most steps a match of a selector may be in at once ([`Selector::reach`]; r-engine's own limit, a style selector's segments'
/// too: styles/selector.rs)
#[doc(hidden)]
pub const MAX_STEPS: usize = 256;
