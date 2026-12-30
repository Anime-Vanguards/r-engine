//! What the crate `kinds` has of `world`, which itself is in `world`

use super::*;
use glam::Affine3A;
use glam::Vec3;

/// What the world did that no property records.
#[derive(Clone, Debug, PartialEq)]
pub enum WorldEvent {
    /// `ParticleEmitter:Emit(count)`, from where the emitter was at the call (`from`, when observers
    /// are installed): Roblox spawns the particles in the call (not measured here), so a script that
    /// moves an attachment between calls in one frame leaves a burst at each place
    Emit { emitter: InstanceId, count: f64, from: Option<Emission> },
    /// `ParticleEmitter:Clear()`, `Trail:Clear()`
    Clear { instance: InstanceId },
    /// `Sound:Play()` (which starts or restarts it) or `:Resume()` that started it, or `SoundService:PlayLocalSound(sound)` on a
    /// client (`local`): world/sound.rs
    SoundPlayed { sound: InstanceId, local: bool },
    /// `Sound:Stop()` / `:Pause()` that stopped it (world/sound.rs)
    SoundStopped { sound: InstanceId },
}

/// Where an emit's particles leave from: the world CFrame of the emitter's part or attachment at the
/// call (a bone's where its animation puts it, as the recorder draws attachments), and a part's Size
/// then (a part's emitter spawns over it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Emission {
    pub cframe: Affine3A,
    pub part_size: Option<Vec3>,
}

/// What an attachment hangs from ([`hung_from`])
#[doc(hidden)]
pub enum Holder {
    /// An attachment (a bone too), which hangs from its own holder
    Attachment(InstanceId),
    /// A part, whose CFrame hangs from nothing
    Part(InstanceId),
    /// A model, whose pivot hangs from nothing
    Model(InstanceId),
    /// Nothing with a place
    None,
}
