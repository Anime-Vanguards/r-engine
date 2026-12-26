//! What the crate `kinds` has of `loopback::regions`, which itself is in `sync`

use glam::Vec3;

/// A streaming client's state ([`Endpoint::regions`])
#[doc(hidden)]
pub struct Regions {
    #[doc(hidden)]
    pub frame: u32,
    /// How far from where the last region was streamed around its character may be, where the place pauses the game at all
    #[doc(hidden)]
    pub reach: Option<f32>,
    /// Where the last region was streamed around
    #[doc(hidden)]
    pub around: Option<Vec3>,
    /// The frame the region the character reached arrives in
    #[doc(hidden)]
    pub due: Option<u32>,
}
