//! What the crate `kinds` has of `cost`, which itself is in `base`

/// A table given to a method, whatever its parameter takes: a client copies it before it casts it (measured likewise, an argument
/// refused after the copy: an empty one 0.19 us more than a Vector3, 10 numbers 0.38, 100 1.37 to 1.47, 1,000 11.96 to 12.06, 100
/// string keys 7.56 to 7.66).
pub const ARGUMENT_TABLE: f64 = 0.19e-6;
pub const ARGUMENT_ITEM: f64 = 0.0118e-6;
pub const ARGUMENT_ENTRY: f64 = 0.0735e-6;
