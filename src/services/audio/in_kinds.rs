//! What the crate `kinds` has of `services::audio`, which itself is in `guiserv`

use super::*;
use crate::reflection::EnumItemId;
use std::rc::Rc;

/// What the graph's rules read, interned once.
#[doc(hidden)]
pub struct Names {
    #[doc(hidden)]
    pub wire: ClassId,
    #[doc(hidden)]
    pub player: ClassId,
    #[doc(hidden)]
    pub emitter: ClassId,
    #[doc(hidden)]
    pub listener: ClassId,
    #[doc(hidden)]
    pub connected: NameId,
    #[doc(hidden)]
    pub source_instance: NameId,
    #[doc(hidden)]
    pub source_name: NameId,
    #[doc(hidden)]
    pub target_instance: NameId,
    #[doc(hidden)]
    pub target_name: NameId,
    #[doc(hidden)]
    pub wiring_changed: NameId,
    #[doc(hidden)]
    pub is_playing: NameId,
    #[doc(hidden)]
    pub is_ready: NameId,
    #[doc(hidden)]
    pub time_length: NameId,
    #[doc(hidden)]
    pub time_position: NameId,
    #[doc(hidden)]
    pub playback_speed: NameId,
    #[doc(hidden)]
    pub volume: NameId,
    #[doc(hidden)]
    pub looping: NameId,
    #[doc(hidden)]
    pub playback_region: NameId,
    #[doc(hidden)]
    pub loop_region: NameId,
    #[doc(hidden)]
    pub asset: NameId,
    #[doc(hidden)]
    pub asset_id: NameId,
    #[doc(hidden)]
    pub audio_content: NameId,
    #[doc(hidden)]
    pub auto_load: NameId,
    #[doc(hidden)]
    pub auto_play: NameId,
    #[doc(hidden)]
    pub ended: NameId,
    #[doc(hidden)]
    pub looped: NameId,
    #[doc(hidden)]
    pub group: NameId,
    #[doc(hidden)]
    pub mode: NameId,
    #[doc(hidden)]
    pub bounds: NameId,
    #[doc(hidden)]
    pub cframe: NameId,
    /// DistanceAttenuationMode's items: Custom, InverseTapered, Linear, LinearSquared, Inverse
    #[doc(hidden)]
    pub modes: [Option<EnumItemId>; 5],
}

impl Names {
    #[doc(hidden)]
    pub fn new(reflection: &Reflection) -> Option<Self> {
        let name = |text: &str| reflection.name_id(text);
        let item = |text: &str| reflection.enum_item("DistanceAttenuationMode", text);
        Some(Names {
            wire: reflection.class_id("Wire")?,
            player: reflection.class_id("AudioPlayer")?,
            emitter: reflection.class_id("AudioEmitter")?,
            listener: reflection.class_id("AudioListener")?,
            connected: name("Connected")?,
            source_instance: name("SourceInstance")?,
            source_name: name("SourceName")?,
            target_instance: name("TargetInstance")?,
            target_name: name("TargetName")?,
            wiring_changed: name("WiringChanged")?,
            is_playing: name("IsPlaying")?,
            is_ready: name("IsReady")?,
            time_length: name("TimeLength")?,
            time_position: name("TimePosition")?,
            playback_speed: name("PlaybackSpeed")?,
            volume: name("Volume")?,
            looping: name("Looping")?,
            playback_region: name("PlaybackRegion")?,
            loop_region: name("LoopRegion")?,
            asset: name("Asset")?,
            asset_id: name("AssetId")?,
            audio_content: name("AudioContent")?,
            auto_load: name("AutoLoad")?,
            auto_play: name("AutoPlay")?,
            ended: name("Ended")?,
            looped: name("Looped")?,
            group: name("AudioInteractionGroup")?,
            mode: name("DistanceAttenuationMode")?,
            bounds: name("DistanceAttenuationBounds")?,
            cframe: name("CFrame")?,
            modes: [item("Custom"), item("InverseTapered"), item("Linear"), item("LinearSquared"), item("Inverse")],
        })
    }
}

/// A wire as the graph last worked it out
#[derive(Clone, Copy, Default)]
#[doc(hidden)]
pub struct Wiring {
    /// The wire is in the DataModel
    #[doc(hidden)]
    pub inside: bool,
    /// Listed on its source's output pin / its target's input pin
    #[doc(hidden)]
    pub on_source: bool,
    #[doc(hidden)]
    pub on_target: bool,
    #[doc(hidden)]
    pub connected: bool,
    /// Whether each end was in the DataModel at the last look
    #[doc(hidden)]
    pub source_inside: bool,
    #[doc(hidden)]
    pub target_inside: bool,
}

/// What waits for the next frame's audio step
#[doc(hidden)]
pub enum Later {
    /// A wire's Changed("Connected")
    Connected(InstanceId),
    /// An end's WiringChanged(false, pin, wire, other end) after the other end left the DataModel
    Apart { node: InstanceId, pin: Str, wire: InstanceId, other: InstanceId },
}

/// An AudioPlayer's asset load
#[derive(Clone, Copy, PartialEq)]
#[doc(hidden)]
pub enum Load {
    /// Nothing asked for it
    Idle,
    /// It loads at the next audio step
    Due,
    Ready(f64),
    Failed,
}

/// An AudioPlayer's transport
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Player {
    #[doc(hidden)]
    pub inside: bool,
    /// It has been in the DataModel: AutoPlay starts it "as soon as it enters the DataModel for the first time", and no later time
    #[doc(hidden)]
    pub entered: bool,
    #[doc(hidden)]
    pub load: Load,
    /// The playhead moves: playing, in the DataModel and its asset loading or loaded
    #[doc(hidden)]
    pub advancing: bool,
    /// Where the playhead was at `at` (game time), and its speed since
    #[doc(hidden)]
    pub position: f64,
    #[doc(hidden)]
    pub at: f64,
    #[doc(hidden)]
    pub speed: f64,
    /// A position written before the played part, read until the next step takes the playhead to the part's start
    #[doc(hidden)]
    pub held: Option<f64>,
    /// Counts the playhead's jumps (a start, a hold, a seek): a recording's voice of it is written again ([`graph_voices`])
    #[doc(hidden)]
    pub epoch: u32,
    /// It stopped at its natural end (not by a Stop): a recording closes its voice with `end`
    #[doc(hidden)]
    pub ended: bool,
}

impl Default for Player {
    fn default() -> Self {
        Player { inside: false, entered: false, load: Load::Idle, advancing: false, position: 0.0, at: 0.0, speed: 1.0, held: None, epoch: 0, ended: false }
    }
}

/// A scheduled Play or Stop
#[doc(hidden)]
pub struct Action {
    #[doc(hidden)]
    pub id: i64,
    #[doc(hidden)]
    pub player: InstanceId,
    #[doc(hidden)]
    pub stop: bool,
    #[doc(hidden)]
    pub at: f64,
}

/// An attenuation curve: (distance or angle, volume) points, ascending
#[doc(hidden)]
pub type Curve = Rc<[(f32, f32)]>;
