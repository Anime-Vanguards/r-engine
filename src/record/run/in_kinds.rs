//! What the crate `kinds` has of `record::run`, which itself is in `record`



/// The stack of a thread that runs an engine: a service worker's, a batch worker's and a one-shot command's
pub const RUN_STACK: usize = 64 << 20;
