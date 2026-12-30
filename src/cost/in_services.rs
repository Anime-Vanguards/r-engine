//! What the crate `services` has of `cost`, which itself is in `base`

/// A playing client's direct Clone of a leaf emitter. Between 80 and 990 copies Studio 0.751
/// took 3.92 us each against 3.11 here. The gap held across parents and for unparented emitters.
pub const CLONE_LEAF_EMITTER: f64 = 0.80e-6;

/// A leaf emitter from nil to a loose Attachment, timed separately from Clone in the same clients
/// as CLONE_LEAF_EMITTER (0.365 us per placement against 0.167).
pub const PARENT_LOOSE_EMITTER: f64 = 0.20e-6;

/// First PreloadAsync of an Animation with a locally registered KeyframeSequence.
/// Studio 0.751 clients, measured inside task.spawn before the preload yields.
#[doc(hidden)]
pub fn prepare_sequence(keys: usize, poses: usize) -> f64 {
    (144.483072 + 2.846875 * keys as f64 + 1.362778 * poses as f64) * 1e-6
}

/// Caller time for a client's first LoadAnimation of an unprepared registered sequence.
/// Studio 0.751, 2 to 224 keyframes. This does not include waiting for a positive Length.
#[doc(hidden)]
pub fn first_sequence_track(keys: usize, poses: usize) -> f64 {
    (359.873 + 1.80 * keys as f64 + 1.8234 * poses as f64) * 1e-6
}
