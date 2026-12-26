//! What the crate `kinds` has of `world::default_listener`, which itself is in `services`

use super::*;

/// A client's default listener (State.default_listener)
#[derive(Default)]
#[doc(hidden)]
pub struct DefaultListener {
    /// The client joined, and its place's property is not looked at yet
    #[doc(hidden)]
    pub joined: bool,
    /// With the property at Character: the character that has its Attachment, and that Attachment
    #[doc(hidden)]
    pub bound: Option<(InstanceId, InstanceId)>,
    /// With the property at Character: the AudioDeviceOutput made
    #[doc(hidden)]
    pub output: Option<InstanceId>,
}
