//! What the crate `guiserv` has of `cost`, which itself is in `base`

/// A part's CollisionGroup written "", which changes nothing (services/physics.rs), beyond a write that changes nothing
/// ([`WRITE_QUIET`](super::WRITE_QUIET)): a playing client (Studio 0.747, a part below 0, 100 and 300 WorldModels in the Workspace and in
/// ReplicatedStorage, the median of 15 less an empty loop) spent 0.89 to 1.32 us a write whatever the levels (median 1.07), where
/// a write of the name the part has cost 0.08 to 0.15.
pub const COLLISION_GROUP_IGNORED: f64 = 1.0e-6;

/// CollisionGroupSetCollidable on a server beyond [`method`](super::method)'s price for the call, and for each part of the Workspace in either of
/// its two groups past `COLLISION_GROUP_PART`, which every part of the Workspace pays (services/physics.rs; Roblox, Studio
/// 0.747, a server, 20 calls a sample, three sessions): 1.1-1.4 us with no parts; 2,000 or 8,000 parts in Default or in a third
/// group 1.2-2.3 ns a part; in one of the pair's groups 10.7 and 16.3 ns a part more (2,000 and 8,000), and 20 and 41 with 2,500
/// and 10,000 of 5,000 and 20,000 parts: the cost grows with the scene, [`COLLISION_MASK_PART`] the middle of those. The same call
/// with the same flag costs the same.
pub const COLLISION_MASK_CALL: f64 = 1.05e-6;
pub const COLLISION_MASK_PART: f64 = 18e-9;
