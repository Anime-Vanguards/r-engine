//! What the crate `kinds` has of `world::sound`, which itself is in `sound`

use super::*;

/// What the rules read, interned once.
pub struct Names {
    pub sound: ClassId,
    pub sound_id: NameId,
    pub playing: NameId,
    pub time_position: NameId,
    pub playback_speed: NameId,
    pub looped: NameId,
    pub regions_enabled: NameId,
    pub playback_region: NameId,
    pub loop_region: NameId,
    pub is_loaded: NameId,
    pub time_length: NameId,
    pub played: NameId,
    pub paused: NameId,
    pub resumed: NameId,
    pub stopped: NameId,
    pub ended: NameId,
    pub loaded: NameId,
    pub did_loop: NameId,
    /// Whether a removal from the DataModel plays a copy (only a recording hears it)
    pub play_on_remove: NameId,
    /// What only a recording reads: the Sound's own gain, its SoundGroup and the group's (record/mod.rs's sound log)
    pub volume: NameId,
    pub sound_group: NameId,
    pub group: Option<ClassId>,
    /// SoundService and its RespectFilteringEnabled
    pub respects: Option<(ClassId, NameId)>,
}

impl Names {
    #[doc(hidden)]
    pub fn new(reflection: &Reflection) -> Option<Names> {
        let name = |text: &str| reflection.name_id(text);
        Some(Names {
            volume: name("Volume")?,
            sound_group: name("SoundGroup")?,
            group: reflection.class_id("SoundGroup"),
            respects: reflection.class_id("SoundService").zip(name("RespectFilteringEnabled")),
            sound: reflection.class_id("Sound")?,
            sound_id: name("SoundId")?,
            playing: name("Playing")?,
            time_position: name("TimePosition")?,
            playback_speed: name("PlaybackSpeed")?,
            looped: name("Looped")?,
            regions_enabled: name("PlaybackRegionsEnabled")?,
            playback_region: name("PlaybackRegion")?,
            loop_region: name("LoopRegion")?,
            is_loaded: name("IsLoaded")?,
            time_length: name("TimeLength")?,
            played: name("Played")?,
            paused: name("Paused")?,
            resumed: name("Resumed")?,
            stopped: name("Stopped")?,
            ended: name("Ended")?,
            loaded: name("Loaded")?,
            did_loop: name("DidLoop")?,
            play_on_remove: name("PlayOnRemove")?,
        })
    }
}

/// Where a Sound's asset is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Load {
    /// No SoundId
    None,
    /// An id that did not load: tried again for a new id, or when the Sound comes back into the DataModel
    Failed,
    /// A SoundId, outside the DataModel: it loads when it comes in
    Waiting,
    /// In the DataModel: loads at the next sound step
    Due,
    /// Loaded: its length in seconds
    Loaded(f64),
}

impl Load {
    /// The asset's length, once it has loaded.
    #[inline]
    pub fn length(self) -> Option<f64> {
        match self {
            Load::Loaded(length) => Some(length),
            _ => None,
        }
    }
}

/// One Sound's state.
#[derive(Clone, Copy, Debug)]
pub struct Playback {
    pub load: Load,
    /// The playhead (source seconds) at engine time `at`, moving at `speed` while it advances ([`Playback::advancing`])
    pub position: f64,
    pub at: f64,
    pub speed: f64,
    /// Engine time the playhead last started at: the mixer's blocks count from here ([`loudness`])
    #[doc(hidden)]
    pub began: f64,
    /// Whether the playhead moves: Playing, loaded and in the DataModel
    pub advancing: bool,
    /// Where Play starts: the last TimePosition written (0 at first and after a Stop)
    pub start: f64,
    /// DidLoop's count since the last Play or Stop
    pub loops: u32,
    /// Listed for the step ([`Sounds::stepped`])
    #[doc(hidden)]
    pub listed: bool,
    /// A Play() (or a loopback server's, on a client's copy that is Playing) not heard yet: the playhead's next start is a [`Change::Play`]
    #[doc(hidden)]
    pub pending_play: bool,
    /// A recorded loopback client's copy at rest that its server's Played reached, among the messages being taken: the server's Playing that
    /// follows starts it as that Play, a start of its own scripts' in between is theirs ([`super::replicated_playing`])
    #[doc(hidden)]
    pub to_play: bool,
    /// A loopback client's copy that plays on, whose voice its server's calls ended (a Stop and a Resume in one frame) or started over:
    /// heard anew once the frame's messages are in ([`super::Sounds::called`])
    #[doc(hidden)]
    pub anew: bool,
    /// A recorded loopback side's Sound whose playhead the other side's TimePosition moved, among the messages being taken: a Played after
    /// it starts the copy over from there. Not one that got the place it read, nor one its own scripts moved since
    #[doc(hidden)]
    pub sought: bool,
    /// A recorded loopback side's Sound that the other side's Played found playing, among the messages being taken: heard as a Play where one of
    /// them starts it over, not for what its own scripts do in between ([`Playback::pending_play`] is of one that starts yet)
    #[doc(hidden)]
    pub replayed: bool,
    /// How many steps a loopback client's playhead stands at the end it gets to ([`super::hold_of`])
    #[doc(hidden)]
    pub hold: u8,
    /// How many of them it has stood there, since it last was short of its end
    #[doc(hidden)]
    pub stood: u8,
    /// Which of a loopback side's deliveries ([`super::Sounds::delivery`]) had begun last when its playhead started, or when the
    /// other side's Played was heard starting it over: a Sound starts once among the messages of one, and a TimePosition after that moves it
    #[doc(hidden)]
    pub delivery: u32,
    /// Its load completes without Changed or Loaded: a Sound in the DataModel since before anything asked of it (a mount's, a
    /// loopback client's join copy) was loaded before any script could listen ([`refresh_load`])
    #[doc(hidden)]
    pub quiet: bool,
    /// A read gives the playhead's exact place until the next step (a client's read after a LoopRegion wrap of a playhead that started
    /// past the loop's end: [`wrap_of`])
    #[doc(hidden)]
    pub exact: bool,
    /// The anchor is where a start put it (a Play, a Resume, a Playing write, a TimePosition written while it plays): no step has
    /// moved it since ([`wrap_of`])
    #[doc(hidden)]
    pub fresh: bool,
    /// Cached playback/loop window and Looped flag for [`Self::window_version`] (instance.version) and current load
    #[doc(hidden)]
    pub window_version: u32,
    #[doc(hidden)]
    pub window_valid: bool,
    #[doc(hidden)]
    pub looped: bool,
    /// The loop is a LoopRegion within the part played (not the part played itself)
    #[doc(hidden)]
    pub loop_region: bool,
    #[doc(hidden)]
    pub win_start: f64,
    /// `loop_end` when `looped`, else `win_end`
    #[doc(hidden)]
    pub active_end: f64,
    #[doc(hidden)]
    pub loop_start: f64,
}

impl Default for Playback {
    fn default() -> Self {
        Playback {
            load: Load::None,
            position: 0.0,
            at: 0.0,
            speed: 1.0,
            began: 0.0,
            advancing: false,
            start: 0.0,
            loops: 0,
            listed: false,
            pending_play: false,
            to_play: false,
            anew: false,
            sought: false,
            replayed: false,
            hold: 0,
            stood: 0,
            delivery: 0,
            quiet: false,
            exact: false,
            fresh: false,
            window_version: 0,
            window_valid: false,
            looped: false,
            loop_region: false,
            win_start: 0.0,
            active_end: 0.0,
            loop_start: 0.0,
        }
    }
}

impl Playback {
    /// The playhead at engine time `now` (unrounded).
    #[inline]
    pub fn position_at(&self, now: f64) -> f64 {
        if self.advancing { self.position + (now - self.at) * self.speed } else { self.position }
    }
}

/// Where SoundService hears from (lua/services.luau's SetListener tells it, `R.SoundListener`): the CurrentCamera until set.
/// [`listener_cframe`] gives its frame, which a recording reads each frame (record/mod.rs `listen`): `Camera` the CurrentCamera's
/// CFrame, `CFrame` the one given, `ObjectPosition` the object's position turned as the camera is, `ObjectCFrame` the object's CFrame;
/// a Model's is its pivot, an Attachment's its WorldCFrame. (The CFrame boxed: State's layout as it was.)
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Listener {
    #[default]
    Camera,
    CFrame(Box<glam::Affine3A>),
    ObjectPosition(InstanceId),
    ObjectCFrame(InstanceId),
}

/// What a Sound's playback did that a mixer hears, reported where it happens ([`Sounds::observe`]): the playhead started or stopped
/// moving, the playback closed, or what it plays changed in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The playhead started moving after a Play() (the Sound's, or a loopback server's on a client's copy), at the call or when the
    /// Sound loaded; a Play() of a playing Sound starts it again
    Play,
    /// It started moving otherwise: Resume(), a Playing write, a load or a return to the DataModel while Playing
    Resume,
    /// It stopped moving and holds its place: Pause(), a Playing write, leaving the DataModel, a new SoundId
    Pause,
    /// The playback closed: Stop() of a playing Sound (a loopback server's too, on a client's copy), or its Destroy
    Stop,
    /// It reached its natural end
    End,
    /// What it plays changed in place: a TimePosition write, PlaybackSpeed, Volume, Looped, the regions, its SoundGroup, a new
    /// SoundId while it was not heard
    Set,
    /// SoundService:PlayLocalSound: a copy of the Sound plays once from its TimePosition as a read gives it now, held to the playback
    /// region (never looped)
    Local,
    /// The Sound, with PlayOnRemove set, left the DataModel (it or an ancestor: `from` is the parent that one had): a copy plays as a
    /// local one does, heard from where the Sound's parent is, or `from` when it was the Sound that left
    Removed { from: InstanceId },
}

/// A client's TimePosition read of a playing Sound: whole milliseconds.
#[inline]
pub fn whole_ms(seconds: f64) -> f64 {
    (seconds * 1000.0).round() / 1000.0
}

/// A moving playhead's TimePosition read: whole milliseconds, or its exact place just after a wrap that keeps it ([`Playback::exact`]).
#[inline]
#[doc(hidden)]
pub fn read_of(kept: &Playback, now: f64) -> f64 {
    if kept.exact { kept.position } else { whole_ms(kept.position_at(now)) }
}
