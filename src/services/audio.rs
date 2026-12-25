//! The audio graph (AudioPlayer, the effects, AudioEmitter / AudioListener, AudioDeviceOutput and the Wires between them): what a
//! script reads of it. Measured in Roblox 0.747.0.7471481 playing client and its server (headless, native audio, script
//! identity 2, Workspace.SignalBehavior Deferred; Studio's own `rbxasset://sounds/` files; every case taken twice, kept where both
//! takes agree, client and server alike unless said; tools/parity/probes/audio_*.luau; docs/engine.md "The audio graph"):
//!
//! - **Pins.** Each class has fixed input and output pins (GetInputPins / GetOutputPins: a new table of names each call, in
//!   alphabetical order; an AudioChannelMixer's and AudioChannelSplitter's whatever their Layout): [`PINS`].
//! - **Wires.** SourceInstance and TargetInstance take only an instance of one of those classes; any other stores nil. A wire is
//!   listed on an end (that end's GetConnectedWires(pin)) while the wire and that end are in the DataModel, the end has the pin
//!   (SourceName an output pin of the source, TargetName an input pin of the target, names compared as written) and the other end is
//!   nil or has its pin too; it is Connected when it is listed on both. A wire that would close a loop through Connected wires (to
//!   itself too) or join two pins another Connected wire already joins is listed nowhere. GetConnectedWires(pin) answers every wire
//!   listed on that pin (a pin of no wire or of no name: empty; nil raises `Argument 1 missing or nil`); a client's order is not
//!   fixed between runs, r-engine's is the wires' age.
//! - **WiringChanged(connected, pin, wire, other end)** fires on the source and then the target when a wire connects or comes
//!   apart, and **Changed("Connected")** fires at fixed steps whether the value changed or not ([`rewired`], [`entered`], [`left`]):
//!   a write that changes an end or a pin name of a wire in the DataModel raises it first when the wire was listed on one end only or
//!   had no ends, once after each coming apart and each connecting, and last when an end is left nil, all before the property's own
//!   Changed; a wire that comes into the DataModel the same way, its first one when it is listed somewhere or has no ends. A wire
//!   that leaves the DataModel comes apart at once (WiringChanged on its ends still in it) and raises Changed("Connected") at the next
//!   frame's audio step, as each write to a wire outside it does. An end that leaves the DataModel stops listing its wires, fires its
//!   own WiringChanged(false) at once and the other end's at the next audio step (which keeps listing the wire); one that comes back
//!   connects its wires again (WiringChanged on both ends at once). Neither raises Changed("Connected").
//! - **Attenuation curves** (AudioEmitter's and AudioListener's Get/Set Distance and Angle Attenuation): a table of distance (or
//!   angle) to volume, stored as float32s, keys held to 0 and above (angles 0 to 180) and volumes to 0 to 1 (NaN 0); points that land
//!   on one key keep the one of the greatest key given. A key or volume that is no number nor numeric string raises
//!   `<Class>:<Method>: numeric key expected.` (`value`), more than 400 points `<Class>:<Method> called with too many points`, and the
//!   curve stays; anything but a table empties it. Get answers a new table; neither fires Changed.
//! - **Audibility** (GetAudibilityFor, either way round): 0 unless both are in the DataModel with equal AudioInteractionGroups and the
//!   other is of the other class; else the emitter's distance attenuation times the listener's curve (none: 1) times each one's angle
//!   curve at the angle between its LookVector and the other (none: 1), worked in float32. The emitter's distance attenuation is its
//!   curve (linear between points, the first before them, the last after) in Custom mode, or with no points InverseTapered over 4 to
//!   10,000 studs; the other modes take DistanceAttenuationBounds: 1 up to the minimum, 0 from the maximum, Inverse min/d, Linear
//!   (max-d)/(max-min), LinearSquared that squared, InverseTapered the lesser of Inverse and LinearSquared. Where each is (its parent
//!   part's CFrame, an Attachment's WorldCFrame, a Model's pivot, a Camera's CFrame; nowhere under anything else: 0) is read at each
//!   frame's audio step, and when the emitter or listener itself changes: a property of its own (Parent too), an attribute or a tag, its
//!   own place alone. When one comes into the DataModel, by itself or with its part, a model or a folder above it (also back after it
//!   left), or its AudioInteractionGroup changes, every emitter's and listener's place is read (Studio 0.751, client and server). Not when
//!   its part, a model above or a wire changes or moves within the DataModel (audio_near_writes.luau, audio_place_reads.luau,
//!   audio_place_entry.luau; PositionType Instance changed nothing measured).
//!   GetInteractingListeners / GetInteractingEmitters list the others in the DataModel with the same group.
//! - **AudioPlayer.** It loads its asset (Asset, AssetId and AudioContent are one value) while in the DataModel, AutoLoad or asked to
//!   play: IsReady and TimeLength at the next audio step, at once when a Sound in the DataModel holds the id loaded (a client's: a Studio
//!   0.751 play test's server waits for the step then too, recording parity-server/audio_player/2026-12-18-054359-9203ef); an asset that does
//!   not load fires Changed for both and stays unready. A new asset unloads it (Changed IsReady and TimeLength whatever they held,
//!   then AssetId, Asset and AudioContent; a client's IsReady comes back at once for an asset it loaded a moment before); leaving the DataModel unloads it quietly and fires Changed("IsPlaying"). Play() sets
//!   IsPlaying and plays on from TimePosition (from its region's start, read so at the next step), heard from the call while the
//!   asset loads; Stop() clears it and keeps TimePosition; both answer nil. TimePosition advances by the game time times
//!   PlaybackSpeed while it plays and its asset loads (a read unrounded), reads a write as written; at the end of the played part
//!   (PlaybackRegion, LoopRegion within it, 0 to 60,000 by default) IsPlaying clears, TimePosition goes to 0 quietly and Ended fires,
//!   or with Looping it goes round from LoopRegion's start and Looped fires (no arguments either). PlaybackSpeed holds 0 to 20, Volume
//!   0 to 10, and a NaN write of those or of TimePosition keeps the value. AutoPlay plays it as it comes into the DataModel for the first time.
//! - **Scheduled plays and stops** (a client; a server raises): Play(t) and Stop(t) with t ahead of GetMixerTime() answer an action id
//!   (one count an engine, from 0); Play(t) plays at once and Stop(t) stops at the first audio step at or past t, unless Cancel(id)
//!   (true while the action waits, else false) took it back; t not ahead acts at once and answers nil. (A 0.747 client crashed on a
//!   Cancel of an id it never gave while another waited; r-engine answers false.)
//! - **SoundService:GetMixerTime()** reads the mixer's clock: seconds less 2^32, in blocks of 1,024 samples at 48 kHz (a client's
//!   mixer moves on in real time between and within frames: here os.clock's).
//!
//! Not modelled: what the graph sounds like (effects, AudioAnalyzer's levels and spectrum, AudioFilter:GetGainAt, the recorder's
//! sound log: a recording hears legacy Sounds only), duplicate wires that come into the DataModel in one move (a client connects both
//! there), the edit run's audio step.

use std::rc::{Rc, Weak};

use glam::{Affine3A, Vec3};
use mlua::prelude::*;
use rustc_hash::FxHashMap;

use crate::{
    ClassId, Engine, InstanceId, K, NameId, Reflection, State,
    instance as core,
    lua::{Args, Flow, convert, none, raise, values},
    reflection::EnumItemId,
    services::{getter, method},
    value::{ContentValue, Str, Value},
    world::sound_rules as rules,
};

#[cfg(test)]
#[path = "audio_tests.rs"]
mod tests;

const INPUT: &[&str] = &["Input"];
const OUTPUT: &[&str] = &["Output"];
const MIXER_INPUTS: &[&str] = &[
    "BackLeft", "BackRight", "Center", "Input", "Left", "Right", "Sub", "SurroundLeft", "SurroundRight", "TopBackLeft", "TopBackRight",
    "TopLeft", "TopRight",
];
const SPLITTER_OUTPUTS: &[&str] = &[
    "BackLeft", "BackRight", "Center", "Left", "Output", "Right", "Sub", "SurroundLeft", "SurroundRight", "TopBackLeft", "TopBackRight",
    "TopLeft", "TopRight",
];

/// Each audio graph class's input and output pins, as GetInputPins and GetOutputPins answer them (measured, every class).
const PINS: &[(&str, &[&str], &[&str])] = &[
    ("AudioAnalyzer", INPUT, &[]),
    ("AudioChannelMixer", MIXER_INPUTS, OUTPUT),
    ("AudioChannelSplitter", INPUT, SPLITTER_OUTPUTS),
    ("AudioChorus", INPUT, OUTPUT),
    ("AudioCompressor", &["Input", "Sidechain"], OUTPUT),
    ("AudioDeviceInput", &[], OUTPUT),
    ("AudioDeviceOutput", INPUT, &[]),
    ("AudioDistortion", INPUT, OUTPUT),
    ("AudioEcho", INPUT, OUTPUT),
    ("AudioEmitter", INPUT, &[]),
    ("AudioEqualizer", INPUT, OUTPUT),
    ("AudioFader", INPUT, OUTPUT),
    ("AudioFilter", INPUT, OUTPUT),
    ("AudioFlanger", INPUT, OUTPUT),
    ("AudioGate", INPUT, OUTPUT),
    ("AudioLimiter", INPUT, OUTPUT),
    ("AudioListener", &[], OUTPUT),
    ("AudioPitchShifter", INPUT, OUTPUT),
    ("AudioPlayer", &[], OUTPUT),
    ("AudioRecorder", INPUT, &[]),
    ("AudioReverb", INPUT, OUTPUT),
    ("AudioSpeechToText", INPUT, &[]),
    ("AudioStreamReader", INPUT, &[]),
    ("AudioStreamWriter", &[], OUTPUT),
    ("AudioTextToSpeech", &[], OUTPUT),
    ("AudioTremolo", INPUT, OUTPUT),
    ("AudioWindSynthesizer", &[], OUTPUT),
    ("VideoDisplay", INPUT, &[]),
    ("VideoPlayer", &[], OUTPUT),
];

/// The most points an attenuation curve takes (measured: 400 do, 401 raise)
const MOST_POINTS: usize = 400;
/// GetMixerTime's offset (a 0.747 client and server read seconds less 2^32) and its block (1,024 samples at 48 kHz)
const MIXER_OFFSET: f64 = 4_294_967_296.0;
const MIXER_BLOCK: f64 = 1024.0 / 48_000.0;

/// What the graph's rules read, interned once.
pub(crate) struct Names {
    wire: ClassId,
    player: ClassId,
    emitter: ClassId,
    listener: ClassId,
    connected: NameId,
    source_instance: NameId,
    source_name: NameId,
    target_instance: NameId,
    target_name: NameId,
    wiring_changed: NameId,
    is_playing: NameId,
    is_ready: NameId,
    time_length: NameId,
    time_position: NameId,
    playback_speed: NameId,
    volume: NameId,
    looping: NameId,
    playback_region: NameId,
    loop_region: NameId,
    asset: NameId,
    asset_id: NameId,
    audio_content: NameId,
    auto_load: NameId,
    auto_play: NameId,
    ended: NameId,
    looped: NameId,
    group: NameId,
    mode: NameId,
    bounds: NameId,
    cframe: NameId,
    /// DistanceAttenuationMode's items: Custom, InverseTapered, Linear, LinearSquared, Inverse
    modes: [Option<EnumItemId>; 5],
}

impl Names {
    fn new(reflection: &Reflection) -> Option<Self> {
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
struct Wiring {
    /// The wire is in the DataModel
    inside: bool,
    /// Listed on its source's output pin / its target's input pin
    on_source: bool,
    on_target: bool,
    connected: bool,
    /// Whether each end was in the DataModel at the last look
    source_inside: bool,
    target_inside: bool,
}

/// What waits for the next frame's audio step
enum Later {
    /// A wire's Changed("Connected")
    Connected(InstanceId),
    /// An end's WiringChanged(false, pin, wire, other end) after the other end left the DataModel
    Apart { node: InstanceId, pin: Str, wire: InstanceId, other: InstanceId },
}

/// An AudioPlayer's asset load
#[derive(Clone, Copy, PartialEq)]
enum Load {
    /// Nothing asked for it
    Idle,
    /// It loads at the next audio step
    Due,
    Ready(f64),
    Failed,
}

/// An AudioPlayer's transport
#[derive(Clone, Copy)]
struct Player {
    inside: bool,
    /// It has been in the DataModel: AutoPlay starts it "as soon as it enters the DataModel for the first time", and no later time
    entered: bool,
    load: Load,
    /// The playhead moves: playing, in the DataModel and its asset loading or loaded
    advancing: bool,
    /// Where the playhead was at `at` (game time), and its speed since
    position: f64,
    at: f64,
    speed: f64,
    /// A position written before the played part, read until the next step takes the playhead to the part's start
    held: Option<f64>,
    /// Counts the playhead's jumps (a start, a hold, a seek): a recording's voice of it is written again ([`graph_voices`])
    epoch: u32,
    /// It stopped at its natural end (not by a Stop): a recording closes its voice with `end`
    ended: bool,
}

impl Default for Player {
    fn default() -> Self {
        Player { inside: false, entered: false, load: Load::Idle, advancing: false, position: 0.0, at: 0.0, speed: 1.0, held: None, epoch: 0, ended: false }
    }
}

/// A scheduled Play or Stop
struct Action {
    id: i64,
    player: InstanceId,
    stop: bool,
    at: f64,
}

/// An attenuation curve: (distance or angle, volume) points, ascending
type Curve = Rc<[(f32, f32)]>;

/// GetAudibilityFor from either end: (state, engine, the caller, the other)
type AudibilityFn = fn(&State, &Engine, InstanceId, InstanceId) -> f32;

/// The audio graph's state (world/sound.rs Sounds::audio, made at install)
pub(crate) struct Audio {
    names: Rc<Names>,
    engine: Weak<Engine>,
    /// Wire, AudioPlayer, AudioEmitter, AudioListener: while the DOM has none of them, a move costs four counter reads ([`relevant`])
    classes: [ClassId; 4],
    /// AudioDeviceOutput, AudioFader and the effects' Bypass (what a recording's routes read: [`route`])
    output: ClassId,
    fader: ClassId,
    bypass: Option<NameId>,
    pins: FxHashMap<ClassId, (&'static [&'static str], &'static [&'static str])>,
    wires: FxHashMap<InstanceId, Wiring>,
    later: Vec<Later>,
    players: FxHashMap<InstanceId, Player>,
    /// Each emitter's and listener's distance (false) and angle (true) curves
    curves: FxHashMap<(InstanceId, bool), Curve>,
    /// Where each emitter and listener was at its last read ([`place_of`]): None where it is nowhere
    places: FxHashMap<InstanceId, Option<Affine3A>>,
    next_action: i64,
    actions: Vec<Action>,
    /// The wires in the DataModel before anything looked were worked out quietly ([`sweep`])
    swept: bool,
    /// Every wire, player, emitter and listener, every wire's ends, and all their ancestors: a move of anything else changes nothing
    /// here ([`relevant`]). Worked out again when the counts of those classes change or something marks it stale
    near: rustc_hash::FxHashSet<InstanceId>,
    near_counts: [usize; 4],
    near_stale: bool,
}

fn audio(state: &State) -> Option<&Audio> {
    state.sounds.audio.as_deref()
}

fn audio_mut(state: &mut State) -> Option<&mut Audio> {
    state.sounds.audio.as_deref_mut()
}

/// The most values AudioPlayer:GetWaveformAsync gives (measured: 100,000 asked for gives 8,192)
const WAVEFORM_MOST: usize = 8192;

/// A method's one table result
fn values_of(table: LuaTable) -> LuaMultiValue {
    values([LuaValue::Table(table)])
}

fn in_data_model(state: &State, id: InstanceId) -> bool {
    state.collection.game.is_some_and(|game| id == game || state.dom.is_descendant_of(id, game))
}

fn alive(state: &State, id: InstanceId) -> bool {
    state.dom.get(id).is_some()
}

fn string_of(state: &State, id: InstanceId, name: NameId) -> Str {
    match state.dom.raw_get(id, name) {
        Some(Value::String(text)) => text.clone(),
        _ => Str::from(""),
    }
}

fn instance_of(state: &State, id: InstanceId, name: NameId) -> Option<InstanceId> {
    match state.dom.raw_get(id, name) {
        Some(Value::Instance(other)) if alive(state, *other) => Some(*other),
        _ => None,
    }
}

fn pins_of(audio: &Audio, state: &State, node: InstanceId) -> Option<(&'static [&'static str], &'static [&'static str])> {
    audio.pins.get(&state.dom.at(node).class).copied()
}

/// The wires the DOM keeps, oldest first
fn all_wires(state: &State, names: &Names) -> Vec<InstanceId> {
    state.dom.tracked_slots(names.wire).map(|slots| slots.iter().filter_map(|&slot| state.dom.id_at_slot(slot)).collect()).unwrap_or_default()
}

fn all_of(state: &State, class: ClassId) -> Vec<InstanceId> {
    state.dom.tracked_slots(class).map(|slots| slots.iter().filter_map(|&slot| state.dom.id_at_slot(slot)).collect()).unwrap_or_default()
}

// Wires

/// One end of a wire as it stands
#[derive(Clone, Copy, PartialEq)]
enum End {
    Nil,
    /// An instance without that pin
    Bad,
    Good { node: InstanceId, inside: bool },
}

fn end_of(state: &State, audio: &Audio, wire: InstanceId, source: bool) -> End {
    let names = &audio.names;
    let (instance, pin) = if source { (names.source_instance, names.source_name) } else { (names.target_instance, names.target_name) };
    let Some(node) = instance_of(state, wire, instance) else { return End::Nil };
    let Some((inputs, outputs)) = pins_of(audio, state, node) else { return End::Bad };
    let name = string_of(state, wire, pin);
    let pins = if source { outputs } else { inputs };
    if pins.iter().any(|pin| pin.as_bytes() == name.as_bytes()) { End::Good { node, inside: in_data_model(state, node) } } else { End::Bad }
}

/// What a wire is now: where it is listed, whether it is Connected, and whether an end is nil (both nil)
struct Status {
    wiring: Wiring,
    nil_end: bool,
    no_ends: bool,
}

fn status(state: &State, audio: &Audio, wire: InstanceId) -> Status {
    let inside = in_data_model(state, wire);
    let (source, target) = (end_of(state, audio, wire, true), end_of(state, audio, wire, false));
    let nil_end = source == End::Nil || target == End::Nil;
    let no_ends = source == End::Nil && target == End::Nil;
    let inside_of = |end: End| matches!(end, End::Good { inside: true, .. });
    let mut wiring = Wiring { inside, source_inside: inside_of(source), target_inside: inside_of(target), ..Wiring::default() };
    if !inside || source == End::Bad || target == End::Bad {
        return Status { wiring, nil_end, no_ends };
    }
    if let (End::Good { node: from, .. }, End::Good { node: to, .. }) = (source, target)
        && (from == to || closes_loop(state, audio, wire, from, to) || doubles(state, audio, wire, from, to))
    {
        return Status { wiring, nil_end, no_ends };
    }
    wiring.on_source = inside_of(source);
    wiring.on_target = inside_of(target);
    wiring.connected = wiring.on_source && wiring.on_target;
    Status { wiring, nil_end, no_ends }
}

/// Whether `to` reaches `from` through Connected wires other than `wire`
fn closes_loop(state: &State, audio: &Audio, wire: InstanceId, from: InstanceId, to: InstanceId) -> bool {
    let names = &audio.names;
    let mut seen = vec![to];
    let mut at = 0;
    while at < seen.len() {
        let node = seen[at];
        at += 1;
        for (&other, wiring) in &audio.wires {
            if other == wire || !wiring.connected || instance_of(state, other, names.source_instance) != Some(node) {
                continue;
            }
            if let Some(next) = instance_of(state, other, names.target_instance) {
                if next == from {
                    return true;
                }
                if !seen.contains(&next) {
                    seen.push(next);
                }
            }
        }
    }
    false
}

/// Whether another Connected wire joins the same two pins
fn doubles(state: &State, audio: &Audio, wire: InstanceId, from: InstanceId, to: InstanceId) -> bool {
    let names = &audio.names;
    let (source_pin, target_pin) = (string_of(state, wire, names.source_name), string_of(state, wire, names.target_name));
    audio.wires.iter().any(|(&other, wiring)| {
        other != wire
            && wiring.connected
            && instance_of(state, other, names.source_instance) == Some(from)
            && instance_of(state, other, names.target_instance) == Some(to)
            && string_of(state, other, names.source_name) == source_pin
            && string_of(state, other, names.target_name) == target_pin
    })
}

fn wiring_changed(state: &mut State, names: &Names, node: InstanceId, connected: bool, pin: Str, wire: InstanceId, other: Option<InstanceId>) {
    if !alive(state, node) || !core::has_event_handlers(state, node, names.wiring_changed) {
        return;
    }
    let other = other.map_or(Value::Nil, Value::Instance);
    core::fire_event(state, node, names.wiring_changed, vec![Value::Bool(connected), Value::String(pin), Value::Instance(wire), other]);
}

fn connected_changed(state: &mut State, reflection: &Reflection, names: &Names, wire: InstanceId) {
    if alive(state, wire) {
        core::fire_computed_changed(state, reflection, wire, names.connected);
    }
}

fn store_connected(state: &mut State, reflection: &Reflection, names: &Names, wire: InstanceId, connected: bool) {
    core::raw_set_silent(state, reflection, wire, names.connected, Value::Bool(connected));
}

/// A wire's ends as they were before a write: (source, its pin, target, its pin)
type Ends = (Option<InstanceId>, Str, Option<InstanceId>, Str);

fn ends_of(state: &State, names: &Names, wire: InstanceId) -> Ends {
    (
        instance_of(state, wire, names.source_instance),
        string_of(state, wire, names.source_name),
        instance_of(state, wire, names.target_instance),
        string_of(state, wire, names.target_name),
    )
}

/// A wire's connection coming apart: WiringChanged(false) on its source and target (those `on` says), Connected stored false, and
/// Changed("Connected") when `changed`
fn come_apart(state: &mut State, reflection: &Reflection, names: &Names, wire: InstanceId, ends: &Ends, on: (bool, bool), changed: bool) {
    store_connected(state, reflection, names, wire, false);
    let (source, source_pin, target, target_pin) = ends.clone();
    if on.0
        && let Some(source) = source
    {
        wiring_changed(state, names, source, false, source_pin, wire, target);
    }
    if on.1
        && let Some(target) = target
    {
        wiring_changed(state, names, target, false, target_pin, wire, source);
    }
    if changed {
        connected_changed(state, reflection, names, wire);
    }
}

/// A wire connecting: Connected stored true, WiringChanged(true) on its source and then its target, and Changed("Connected") when
/// `changed`
fn connect(state: &mut State, reflection: &Reflection, names: &Names, wire: InstanceId, changed: bool) {
    store_connected(state, reflection, names, wire, true);
    let (source, source_pin, target, target_pin) = ends_of(state, names, wire);
    if let Some(source) = source {
        wiring_changed(state, names, source, true, source_pin, wire, target);
    }
    if let Some(target) = target {
        wiring_changed(state, names, target, true, target_pin, wire, source);
    }
    if changed {
        connected_changed(state, reflection, names, wire);
    }
}

/// A write that changed an end or a pin name of a wire in the DataModel (`before`: its ends as they were): module docs, "Wires"
fn rewired(state: &mut State, reflection: &Reflection, wire: InstanceId, before: &Ends) {
    let Some(names) = audio(state).map(|audio| audio.names.clone()) else { return };
    let old = audio(state).and_then(|audio| audio.wires.get(&wire).copied()).unwrap_or_default();
    if old.on_source != old.on_target || (before.0.is_none() && before.2.is_none()) {
        connected_changed(state, reflection, &names, wire);
    }
    if old.connected {
        come_apart(state, reflection, &names, wire, before, (true, true), true);
    }
    let Some(now) = audio(state).map(|audio| status(state, audio, wire)) else { return };
    if let Some(audio) = audio_mut(state) {
        audio.wires.insert(wire, now.wiring);
    }
    if now.wiring.connected {
        connect(state, reflection, &names, wire, true);
    }
    if now.nil_end {
        connected_changed(state, reflection, &names, wire);
    }
}

/// A wire came into the DataModel
fn entered(state: &mut State, reflection: &Reflection, names: &Names, wire: InstanceId) {
    let Some(now) = audio(state).map(|audio| status(state, audio, wire)) else { return };
    if let Some(audio) = audio_mut(state) {
        audio.wires.insert(wire, now.wiring);
    }
    if now.wiring.on_source || now.wiring.on_target || now.no_ends {
        connected_changed(state, reflection, names, wire);
    }
    if now.wiring.connected {
        connect(state, reflection, names, wire, true);
    }
    if now.nil_end {
        connected_changed(state, reflection, names, wire);
    }
}

/// A wire left the DataModel: it comes apart at once (WiringChanged on the ends still in it), Changed("Connected") at the next step
fn left(state: &mut State, reflection: &Reflection, names: &Names, wire: InstanceId) {
    let Some(old) = audio(state).and_then(|audio| audio.wires.get(&wire).copied()) else { return };
    let ends = ends_of(state, names, wire);
    if old.connected {
        let on = (ends.0.is_some_and(|node| in_data_model(state, node)), ends.2.is_some_and(|node| in_data_model(state, node)));
        come_apart(state, reflection, names, wire, &ends, on, false);
    }
    let source_inside = ends.0.is_some_and(|node| in_data_model(state, node));
    let target_inside = ends.2.is_some_and(|node| in_data_model(state, node));
    if let Some(audio) = audio_mut(state) {
        audio.wires.insert(wire, Wiring { source_inside, target_inside, ..Wiring::default() });
        audio.later.push(Later::Connected(wire));
    }
}

/// An end of `wire` (its source when `source`) left the DataModel: it stops listing the wire and, if the wire was Connected, fires
/// WiringChanged(false) at once and the other end's at the next step
fn end_left(state: &mut State, reflection: &Reflection, names: &Names, wire: InstanceId, source: bool) {
    let Some(mut wiring) = audio(state).and_then(|audio| audio.wires.get(&wire).copied()) else { return };
    let (from, from_pin, to, to_pin) = ends_of(state, names, wire);
    let (node, pin, other, other_pin) = if source { (from, from_pin, to, to_pin) } else { (to, to_pin, from, from_pin) };
    if wiring.connected {
        store_connected(state, reflection, names, wire, false);
        if let Some(node) = node {
            wiring_changed(state, names, node, false, pin, wire, other);
            if let (Some(other), Some(audio)) = (other, audio_mut(state)) {
                audio.later.push(Later::Apart { node: other, pin: other_pin, wire, other: node });
            }
        }
        wiring.connected = false;
    }
    if source {
        (wiring.on_source, wiring.source_inside) = (false, false);
    } else {
        (wiring.on_target, wiring.target_inside) = (false, false);
    }
    if let Some(audio) = audio_mut(state) {
        audio.wires.insert(wire, wiring);
    }
}

/// An end of `wire` came into the DataModel: the wire is worked out again, and connects with WiringChanged alone
fn end_entered(state: &mut State, reflection: &Reflection, names: &Names, wire: InstanceId) {
    let Some(old) = audio(state).and_then(|audio| audio.wires.get(&wire).copied()) else { return };
    let Some(now) = audio(state).map(|audio| status(state, audio, wire)) else { return };
    if let Some(audio) = audio_mut(state) {
        audio.wires.insert(wire, now.wiring);
    }
    if now.wiring.connected && !old.connected {
        connect(state, reflection, names, wire, false);
    }
}

/// Every wire in the DataModel before anything looked (a mount's, a loopback client's copies): worked out quietly
fn sweep(state: &mut State, reflection: &Reflection) {
    let Some(names) = audio(state).filter(|audio| !audio.swept).map(|audio| audio.names.clone()) else { return };
    if let Some(audio) = audio_mut(state) {
        audio.swept = true;
    }
    for wire in all_wires(state, &names) {
        if audio(state).is_some_and(|audio| audio.wires.contains_key(&wire)) || !in_data_model(state, wire) {
            continue;
        }
        let Some(now) = audio(state).map(|audio| status(state, audio, wire)) else { return };
        store_connected(state, reflection, &names, wire, now.wiring.connected);
        if let Some(audio) = audio_mut(state) {
            audio.wires.insert(wire, now.wiring);
        }
    }
}

/// A wire's SourceInstance or TargetInstance written: an instance of no audio class stores nil
fn set_end(lua: &Lua, engine: &Rc<Engine>, wire: InstanceId, name: NameId, value: LuaValue) -> Result<(), Flow> {
    // (what is no Instance the property's own cast refuses, as a client's does)
    let class = engine.state.borrow().dom.at(wire).class;
    if let Some(info) = engine.reflection.class_property(class, name).cloned() {
        convert::coerce(lua, engine, &info, &value)?;
    }
    let node = crate::lua::instance_id(&value);
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let kept = node.filter(|&node| audio(state).is_some_and(|audio| pins_of(audio, state, node).is_some()));
    written(engine, state, wire, name, kept.map_or(Value::Nil, Value::Instance));
    Ok(())
}

/// A wire's SourceName or TargetName written (the property's string cast)
fn set_pin(lua: &Lua, engine: &Rc<Engine>, wire: InstanceId, name: NameId, value: LuaValue) -> Result<(), Flow> {
    let class = engine.state.borrow().dom.at(wire).class;
    let Some(info) = engine.reflection.class_property(class, name).cloned() else { return Ok(()) };
    let text = convert::coerce(lua, engine, &info, &value)?;
    let mut state = engine.state.borrow_mut();
    written(engine, &mut state, wire, name, text);
    Ok(())
}

/// Stores a wire's write and fires what it does, then the property's own Changed
fn written(engine: &Rc<Engine>, state: &mut State, wire: InstanceId, name: NameId, value: Value) {
    let reflection = &engine.reflection;
    sweep(state, reflection);
    let Some(names) = audio(state).map(|audio| audio.names.clone()) else { return };
    let before = ends_of(state, &names, wire);
    if !core::raw_set_silent(state, reflection, wire, name, value) {
        return;
    }
    if let Some(audio) = audio_mut(state) {
        audio.near_stale = true;
    }
    if in_data_model(state, wire) {
        rewired(state, reflection, wire, &before);
    } else if let Some(audio) = audio_mut(state) {
        audio.later.push(Later::Connected(wire));
    }
    core::fire_computed_changed(state, reflection, wire, name);
    let hooks = engine.hooks.borrow();
    hooks.run_property_changed(state, wire, name);
}

/// Something moved in the tree (Parent's property hook: before the move's Changed("Parent")): the wires, their ends, the players,
/// emitters and listeners in the moved subtree that came into the DataModel or left it
fn moved(state: &mut State, engine: &Engine, id: InstanceId) {
    let Some(names) = audio(state).map(|audio| audio.names.clone()) else { return };
    if state.collection.game.is_none() {
        return;
    }
    let reflection = &engine.reflection;
    sweep(state, reflection);
    let leaf = state.dom.at(id).children.is_empty();
    let under = |state: &State, node: InstanceId| node == id || (!leaf && state.dom.is_descendant_of(node, id));
    let inside = in_data_model(state, id);
    // the wires: their own moves first, then their ends'
    let wires = all_wires(state, &names);
    let mut moved_wires = Vec::new();
    for &wire in &wires {
        if under(state, wire) {
            moved_wires.push(wire);
            let was = audio(state).and_then(|audio| audio.wires.get(&wire)).is_some_and(|wiring| wiring.inside);
            if was && !inside {
                left(state, reflection, &names, wire);
            } else if !was && inside {
                entered(state, reflection, &names, wire);
            }
        }
    }
    for &wire in &wires {
        if moved_wires.contains(&wire) || !audio(state).and_then(|audio| audio.wires.get(&wire)).is_some_and(|wiring| wiring.inside) {
            continue;
        }
        for source in [true, false] {
            let end = if source { names.source_instance } else { names.target_instance };
            if !instance_of(state, wire, end).is_some_and(|node| under(state, node)) {
                continue;
            }
            let Some(wiring) = audio(state).and_then(|audio| audio.wires.get(&wire).copied()) else { continue };
            let was = if source { wiring.source_inside } else { wiring.target_inside };
            if was && !inside {
                end_left(state, reflection, &names, wire, source);
            } else if !was && inside {
                end_entered(state, reflection, &names, wire);
            }
        }
    }
    // the players
    for player in all_of(state, names.player) {
        if under(state, player) {
            player_moved(state, engine, &names, player, inside);
        }
    }
    // the emitters and listeners: one that left the DataModel has no place read; one that came into it, by itself or with what is
    // above it, has every emitter and listener in the DataModel read where it is now; one that moved itself within it is read alone
    // (Studio 0.751: audio_place_entry.luau, audio_place_reads.luau)
    let moved_nodes: Vec<InstanceId> =
        [names.emitter, names.listener].into_iter().flat_map(|class| all_of(state, class)).filter(|&node| under(state, node)).collect();
    if !inside {
        if let Some(audio) = audio_mut(state) {
            for node in &moved_nodes {
                audio.places.remove(node);
            }
        }
        return;
    }
    let entered = moved_nodes.iter().any(|node| !audio(state).is_some_and(|audio| audio.places.contains_key(node)));
    if entered {
        read_places(state, engine, &names);
    } else if moved_nodes.contains(&id) {
        read_place(state, engine, &names, id);
    }
}

fn read_place(state: &mut State, engine: &Engine, names: &Names, node: InstanceId) {
    let place = place_of(state, engine, names, node);
    if let Some(audio) = audio_mut(state) {
        audio.places.insert(node, place);
    }
}

/// Every emitter and listener in the DataModel read where it is now
fn read_places(state: &mut State, engine: &Engine, names: &Names) {
    for class in [names.emitter, names.listener] {
        for node in all_of(state, class) {
            if in_data_model(state, node) {
                read_place(state, engine, names, node);
            }
        }
    }
}

/// A property (Parent aside: [`moved`]), an attribute or a tag of `id` changed: an emitter or a listener is read where it is now.
#[inline]
pub(crate) fn touched(state: &mut State, id: InstanceId) {
    touched_by(state, id, false);
}

/// [`touched`]; `regrouped`: its AudioInteractionGroup changed, which has every emitter and listener in the DataModel read where it
/// is now (Studio 0.751: audio_place_reads.luau)
fn touched_by(state: &mut State, id: InstanceId, regrouped: bool) {
    let Some(audio) = audio(state) else { return };
    let class = state.dom.at(id).class;
    if class != audio.names.emitter && class != audio.names.listener || !in_data_model(state, id) {
        return;
    }
    if let Some(engine) = audio.engine.upgrade() {
        let names = audio.names.clone();
        if regrouped {
            read_places(state, &engine, &names);
        } else {
            read_place(state, &engine, &names, id);
        }
    }
}

// Attenuation and audibility

/// Where an emitter or a listener is: its parent part's CFrame, an Attachment's WorldCFrame, a Model's pivot, a Camera's CFrame
fn place_of(state: &State, engine: &Engine, names: &Names, node: InstanceId) -> Option<Affine3A> {
    let parent = state.dom.parent_of(node)?;
    let reflection = &engine.reflection;
    let class = state.dom.at(parent).class;
    if reflection.is_a(class, "BasePart") || reflection.is_a(class, "Attachment") {
        Some(crate::world::world_cframe(state, engine, parent))
    } else if reflection.is_a(class, "Model") {
        Some(crate::world::model_pivot(state, engine, parent))
    } else if reflection.is_a(class, "Camera") {
        Some(crate::world::frame::affine_of(state.dom.raw_get(parent, names.cframe)))
    } else {
        None
    }
}

/// A curve at `x`: linear between its points (float32), the first point's value before them and the last one's after
fn curve_at(curve: &[(f32, f32)], x: f32) -> f32 {
    let Some(&(first_key, first)) = curve.first() else { return 1.0 };
    if x <= first_key {
        return first;
    }
    for pair in curve.windows(2) {
        let ((k0, v0), (k1, v1)) = (pair[0], pair[1]);
        if x <= k1 {
            return v0 + (v1 - v0) * ((x - k0) / (k1 - k0));
        }
    }
    curve[curve.len() - 1].1
}

/// A distance attenuation law over `[min, max]` at `d` (module docs)
fn law(mode: usize, min: f32, max: f32, d: f32) -> f32 {
    if d <= min {
        return 1.0;
    }
    if d >= max {
        return 0.0;
    }
    let inverse = min / d;
    let linear = (max - d) / (max - min);
    match mode {
        2 => linear,
        3 => linear * linear,
        4 => inverse,
        _ => inverse.min(linear * linear),
    }
}

/// The angle in degrees between a frame's LookVector and the direction to `to`
fn angle_to(frame: &Affine3A, to: Vec3) -> f32 {
    let look = -Vec3::from(frame.matrix3.z_axis).normalize_or_zero();
    let direction = (to - Vec3::from(frame.translation)).normalize_or_zero();
    if direction == Vec3::ZERO {
        return 0.0;
    }
    look.dot(direction).clamp(-1.0, 1.0).acos().to_degrees()
}

fn curve(audio: &Audio, node: InstanceId, angle: bool) -> Option<Curve> {
    audio.curves.get(&(node, angle)).cloned()
}

/// GetAudibilityFor between an emitter and a listener (module docs, "Audibility")
fn audibility(state: &State, engine: &Engine, emitter: InstanceId, listener: InstanceId) -> f32 {
    let Some(audio) = audio(state) else { return 0.0 };
    let names = &audio.names;
    if !in_data_model(state, emitter) || !in_data_model(state, listener) || string_of(state, emitter, names.group) != string_of(state, listener, names.group) {
        return 0.0;
    }
    let at = |node| audio.places.get(&node).copied().unwrap_or_else(|| place_of(state, engine, names, node));
    let (Some(from), Some(to)) = (at(emitter), at(listener)) else { return 0.0 };
    let d = Vec3::from(from.translation).distance(Vec3::from(to.translation));
    let mode = match state.dom.raw_get(emitter, names.mode) {
        Some(Value::EnumItem(item)) => names.modes.iter().position(|mode| *mode == Some(*item)).unwrap_or(0),
        _ => 0,
    };
    let distance = if mode == 0 {
        match curve(audio, emitter, false).filter(|curve| !curve.is_empty()) {
            Some(curve) => curve_at(&curve, d),
            None => law(1, 4.0, 10_000.0, d),
        }
    } else {
        let (min, max) = match state.dom.raw_get(emitter, names.bounds) {
            Some(Value::NumberRange(range)) => (range.min, range.max),
            _ => (4.0, 10_000.0),
        };
        law(mode, min, max, d)
    };
    let listened = curve(audio, listener, false).map_or(1.0, |curve| curve_at(&curve, d));
    let emitted_angle = curve(audio, emitter, true).map_or(1.0, |curve| curve_at(&curve, angle_to(&from, to.translation.into())));
    let heard_angle = curve(audio, listener, true).map_or(1.0, |curve| curve_at(&curve, angle_to(&to, from.translation.into())));
    distance * listened * emitted_angle * heard_angle
}

/// A curve as Set*Attenuation reads it, or the error it raises (module docs, "Attenuation curves")
fn read_curve(lua: &Lua, value: &LuaValue, angle: bool, method: &str) -> Result<Vec<(f32, f32)>, String> {
    let LuaValue::Table(table) = value else { return Ok(Vec::new()) };
    let number = |value: LuaValue| match value {
        LuaValue::Number(n) => Some(n),
        LuaValue::Integer(n) => Some(n as f64),
        LuaValue::String(_) => lua.coerce_number(value).ok().flatten(),
        _ => None,
    };
    let mut points: Vec<(f64, f64)> = Vec::new();
    for pair in table.clone().pairs::<LuaValue, LuaValue>() {
        let Ok((key, value)) = pair else { continue };
        let key = number(key).ok_or_else(|| format!("{method}: numeric key expected."))?;
        let value = number(value).ok_or_else(|| format!("{method}: numeric value expected."))?;
        points.push((key, value));
    }
    if points.len() > MOST_POINTS {
        return Err(format!("{method} called with too many points"));
    }
    // (in the table's own order, so of keys that are held to one point the last the table gives wins: Studio 0.751, a play test's
    // client and our own automation tool's server, keep 0 = 0.2 of { [-1] = 0.2, [-2] = 0.7 } and 180 = 0.4 of { [200] = 0.2,
    // [190] = 0.7, [181] = 0.4 }, which a Luau table gives as -2, -1 and 190, 200, 181: tools/parity/probes/audio_attenuation.luau)
    let top = if angle { 180.0 } else { f32::MAX };
    let mut curve: Vec<(f32, f32)> = Vec::with_capacity(points.len());
    for (key, value) in points {
        let key = (key as f32).clamp(0.0, top);
        let value = if value.is_nan() { 0.0 } else { (value as f32).clamp(0.0, 1.0) };
        match curve.iter_mut().find(|(held, _)| *held == key) {
            Some(point) => point.1 = value,
            None => curve.push((key, value)),
        }
    }
    curve.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(curve)
}

// AudioPlayer

fn number_of(state: &State, id: InstanceId, name: NameId, default: f64) -> f64 {
    state.dom.number(id, name).unwrap_or(default)
}

fn is_playing(state: &State, names: &Names, id: InstanceId) -> bool {
    matches!(state.dom.raw_get(id, names.is_playing), Some(Value::Bool(true)))
}

/// The asset a player plays: Asset, or a place file's AudioContent
fn asset_of(state: &State, names: &Names, id: InstanceId) -> Str {
    let asset = string_of(state, id, names.asset);
    if !asset.as_bytes().is_empty() {
        return asset;
    }
    match state.dom.at(id).stored(names.audio_content) {
        Some(Value::Content(content)) => content.uri().cloned().unwrap_or_default(),
        _ => asset,
    }
}

fn player(state: &State, id: InstanceId) -> Player {
    audio(state).and_then(|audio| audio.players.get(&id).copied()).unwrap_or_default()
}

fn put_player(state: &mut State, id: InstanceId, player: Player) {
    if let Some(audio) = audio_mut(state) {
        audio.players.insert(id, player);
    }
}

/// The played part: (start, end) of PlaybackRegion held to the asset, and (start, end) of LoopRegion within it
fn window(state: &State, names: &Names, id: InstanceId, length: f64) -> ((f64, f64), (f64, f64)) {
    let range = |name| match state.dom.raw_get(id, name) {
        Some(Value::NumberRange(range)) => (f64::from(range.min), f64::from(range.max)),
        _ => (0.0, 60_000.0),
    };
    let (start, end) = range(names.playback_region);
    let (start, end) = if end > start { (start.clamp(0.0, length), end.clamp(0.0, length)) } else { (0.0, length) };
    let (loop_start, loop_end) = range(names.loop_region);
    let looped = if loop_end > loop_start { (loop_start.clamp(start, end), loop_end.clamp(start, end)) } else { (start, end) };
    ((start, end), looped)
}

/// Where the playhead is now
fn read_position(state: &State, names: &Names, id: InstanceId) -> f64 {
    let player = player(state, id);
    if let Some(held) = player.held {
        return held;
    }
    if player.advancing {
        return player.position + (state.sched.time() - player.at) * player.speed;
    }
    number_of(state, id, names.time_position, 0.0)
}

/// Starts or stops the playhead from where it is
fn set_advancing(state: &mut State, names: &Names, id: InstanceId, on: bool) {
    let mut kept = player(state, id);
    if kept.advancing == on {
        return;
    }
    let now = state.sched.time();
    if on {
        kept.position = number_of(state, id, names.time_position, 0.0);
        kept.speed = number_of(state, id, names.playback_speed, 1.0);
    } else {
        kept.position = read_position(state, names, id);
        kept.held = None;
    }
    kept.at = now;
    kept.advancing = on;
    kept.epoch = kept.epoch.wrapping_add(1);
    if on {
        kept.ended = false;
    }
    put_player(state, id, kept);
}

/// Holds the playhead where it is in TimePosition (no Changed)
fn hold_position(state: &mut State, reflection: &Reflection, names: &Names, id: InstanceId) {
    let at = read_position(state, names, id);
    core::raw_set_silent(state, reflection, id, names.time_position, Value::Number(at));
}

/// Asks for the asset: at the next step, at once on a client while a Sound in the DataModel holds it loaded
fn ask_load(engine: &Engine, state: &mut State, names: &Names, id: InstanceId) {
    let mut kept = player(state, id);
    if !kept.inside || matches!(kept.load, Load::Ready(_) | Load::Due) {
        return;
    }
    let uri = asset_of(state, names, id);
    if uri.as_bytes().is_empty() {
        return;
    }
    if !engine.options.server()
        && crate::world::sound::held_loaded(state, &uri)
        && let Some(length) = crate::world::sound::known_length(state, &uri)
    {
        kept.load = Load::Due;
        put_player(state, id, kept);
        finish_load(engine, state, names, id, Some(length));
        return;
    }
    kept.load = Load::Due;
    put_player(state, id, kept);
}

/// The load completes (`found`: the asset's length): IsReady and TimeLength, or both Changed with nothing loaded
fn finish_load(engine: &Engine, state: &mut State, names: &Names, id: InstanceId, found: Option<f64>) {
    let reflection = &engine.reflection;
    let hooks = engine.hooks.borrow();
    let mut kept = player(state, id);
    match found {
        Some(length) => {
            kept.load = Load::Ready(length);
            put_player(state, id, kept);
            core::raw_set(state, reflection, &hooks, id, names.is_ready, Value::Bool(true));
            core::raw_set(state, reflection, &hooks, id, names.time_length, Value::Number(length));
        }
        None => {
            kept.load = Load::Failed;
            put_player(state, id, kept);
            core::fire_computed_changed(state, reflection, id, names.is_ready);
            core::fire_computed_changed(state, reflection, id, names.time_length);
        }
    }
}

/// A player came into the DataModel or left it
fn player_moved(state: &mut State, engine: &Engine, names: &Names, id: InstanceId, inside: bool) {
    let mut kept = player(state, id);
    if kept.inside == inside {
        return;
    }
    let reflection = &engine.reflection;
    let first = inside && !kept.entered;
    kept.inside = inside;
    kept.entered |= inside;
    put_player(state, id, kept);
    if inside {
        let auto = state.dom.boolean(id, names.auto_load).unwrap_or(true);
        if auto || is_playing(state, names, id) {
            ask_load(engine, state, names, id);
        }
        if first && state.dom.boolean(id, names.auto_play).unwrap_or(false) && !is_playing(state, names, id) {
            ask_load(engine, state, names, id);
            let hooks = engine.hooks.borrow();
            core::raw_set(state, reflection, &hooks, id, names.is_playing, Value::Bool(true));
        }
        if is_playing(state, names, id) && !asset_of(state, names, id).as_bytes().is_empty() {
            set_advancing(state, names, id, true);
        }
    } else {
        if player(state, id).advancing {
            hold_position(state, reflection, names, id);
            set_advancing(state, names, id, false);
        }
        let mut kept = player(state, id);
        kept.load = Load::Idle;
        put_player(state, id, kept);
        core::raw_set_silent(state, reflection, id, names.is_ready, Value::Bool(false));
        core::raw_set_silent(state, reflection, id, names.time_length, Value::Number(0.0));
        if is_playing(state, names, id) {
            core::fire_computed_changed(state, reflection, id, names.is_playing);
        }
    }
}

/// Play(): IsPlaying, and the playhead on from TimePosition while the asset is in the DataModel and loads
fn play_now(engine: &Engine, state: &mut State, names: &Names, id: InstanceId) {
    if is_playing(state, names, id) {
        return;
    }
    let reflection = &engine.reflection;
    let mut kept = player(state, id);
    kept.inside = in_data_model(state, id);
    put_player(state, id, kept);
    if kept.inside {
        if kept.load == Load::Failed {
            // (a client tries again: Changed IsReady and TimeLength at the next step)
            let mut kept = player(state, id);
            kept.load = Load::Idle;
            put_player(state, id, kept);
        }
        ask_load(engine, state, names, id);
    }
    {
        let hooks = engine.hooks.borrow();
        core::raw_set(state, reflection, &hooks, id, names.is_playing, Value::Bool(true));
    }
    let kept = player(state, id);
    if kept.inside && matches!(kept.load, Load::Ready(_) | Load::Due) {
        set_advancing(state, names, id, true);
        let start = number_of(state, id, names.time_position, 0.0);
        let length = match kept.load {
            Load::Ready(length) => Some(length),
            _ => None,
        };
        let region_start = length.map_or(0.0, |length| window(state, names, id, length).0.0);
        if start < region_start {
            // (read as it is until the next step; heard from the region's start from now)
            let mut kept = player(state, id);
            kept.held = Some(start);
            kept.position = region_start;
            put_player(state, id, kept);
        }
    }
}

/// Stop(): IsPlaying cleared, TimePosition kept where the playhead is
fn stop_now(engine: &Engine, state: &mut State, names: &Names, id: InstanceId) {
    if !is_playing(state, names, id) {
        return;
    }
    let reflection = &engine.reflection;
    if player(state, id).advancing {
        hold_position(state, reflection, names, id);
        set_advancing(state, names, id, false);
    }
    let hooks = engine.hooks.borrow();
    core::raw_set(state, reflection, &hooks, id, names.is_playing, Value::Bool(false));
}

/// GetMixerTime: the mixer's clock (module docs)
fn mixer_time(clock: f64) -> f64 {
    (clock / MIXER_BLOCK).floor() * MIXER_BLOCK - MIXER_OFFSET
}

/// Play(t) / Stop(t): an id for a time ahead of the mixer's, else nothing (module docs, "Scheduled plays and stops")
fn schedule(engine: &Rc<Engine>, id: InstanceId, args: &Args, stop: bool) -> Result<LuaMultiValue, Flow> {
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let Some(names) = audio(state).map(|audio| audio.names.clone()) else { return Ok(none()) };
    let at = args.number(1).filter(|_| !args.get(1).is_nil());
    let now = mixer_time(state.sched.clock());
    let mut answer = None;
    if let Some(at) = at
        && at > now
        && let Some(audio) = audio_mut(state)
    {
        let action = audio.next_action;
        audio.next_action += 1;
        audio.actions.push(Action { id: action, player: id, stop, at });
        answer = Some(action);
    }
    if !stop {
        play_now(engine, state, &names, id);
    } else if answer.is_none() {
        stop_now(engine, state, &names, id);
    }
    Ok(match answer {
        Some(action) => values([LuaValue::Number(action as f64)]),
        None => values([LuaValue::Nil]),
    })
}

/// An asset written (Asset, AssetId or AudioContent): unloaded, IsReady and TimeLength Changed whatever they held, then the three
fn set_asset(engine: &Rc<Engine>, id: InstanceId, uri: Str) {
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let Some(names) = audio(state).map(|audio| audio.names.clone()) else { return };
    if asset_of(state, &names, id) == uri {
        return;
    }
    let reflection = &engine.reflection;
    let content = if uri.as_bytes().is_empty() { ContentValue::None } else { ContentValue::Uri(uri.clone()) };
    core::raw_set_silent(state, reflection, id, names.asset, Value::String(uri.clone()));
    core::raw_set_silent(state, reflection, id, names.audio_content, Value::Content(Rc::new(content)));
    let mut kept = player(state, id);
    kept.inside = in_data_model(state, id);
    if kept.advancing {
        // (it plays on from where it is once the new asset loads)
        let at = read_position(state, &names, id);
        kept.position = at;
        kept.at = state.sched.time();
        kept.held = None;
        core::raw_set_silent(state, reflection, id, names.time_position, Value::Number(at));
    }
    kept.load = Load::Idle;
    put_player(state, id, kept);
    core::raw_set_silent(state, reflection, id, names.is_ready, Value::Bool(false));
    core::raw_set_silent(state, reflection, id, names.time_length, Value::Number(0.0));
    for name in [names.is_ready, names.time_length, names.asset_id, names.asset, names.audio_content] {
        core::fire_computed_changed(state, reflection, id, name);
    }
    {
        let hooks = engine.hooks.borrow();
        hooks.run_property_changed(state, id, names.asset);
    }
    let auto = state.dom.boolean(id, names.auto_load).unwrap_or(true);
    if kept.inside && (auto || is_playing(state, &names, id)) {
        ask_load(engine, state, &names, id);
    }
}

/// The frame's audio step (services/mod.rs, beside the sound step): what waited for it, the players' loads, ends, loops and
/// scheduled stops, and where each emitter and listener is. Whether it fired anything.
pub(crate) fn step(engine: &Rc<Engine>) -> bool {
    // (the loads due read their assets' lengths first, outside the state's borrow: world/sound.rs length_of)
    let loads: Vec<(InstanceId, Str)> = {
        let state = engine.state.borrow();
        match audio(&state) {
            Some(audio) => audio
                .players
                .iter()
                .filter(|(id, kept)| kept.load == Load::Due && kept.inside && alive(&state, **id))
                .map(|(&id, _)| (id, asset_of(&state, &audio.names, id)))
                .collect(),
            None => return false,
        }
    };
    // (one on its way stays due: a live engine's download, crate::fetches)
    let lengths: Vec<(InstanceId, Option<f64>)> = loads.into_iter().filter_map(|(id, uri)| Some((id, crate::world::sound::length_of(engine, &uri)?.ok()))).collect();
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let reflection = &engine.reflection;
    sweep(state, reflection);
    let Some(names) = audio(state).map(|audio| audio.names.clone()) else { return false };
    let mut fired = false;
    // what waited: Changed("Connected") and the other ends' WiringChanged
    let later = audio_mut(state).map(|audio| std::mem::take(&mut audio.later)).unwrap_or_default();
    for entry in later {
        fired = true;
        match entry {
            Later::Connected(wire) => connected_changed(state, reflection, &names, wire),
            Later::Apart { node, pin, wire, other } => wiring_changed(state, &names, node, false, pin, wire, Some(other)),
        }
    }
    // scheduled stops whose time came (and plays, which played at the call)
    let now_mixer = mixer_time(state.sched.frame_clock());
    let due: Vec<Action> = match audio_mut(state) {
        Some(audio) if !audio.actions.is_empty() => {
            let (due, waiting): (Vec<Action>, Vec<Action>) = std::mem::take(&mut audio.actions).into_iter().partition(|action| action.at <= now_mixer);
            audio.actions = waiting;
            due
        }
        _ => Vec::new(),
    };
    for action in due {
        if action.stop && alive(state, action.player) {
            fired = true;
            stop_now(engine, state, &names, action.player);
        }
    }
    // the players
    for (id, found) in lengths {
        if player(state, id).load == Load::Due {
            fired = true;
            finish_load(engine, state, &names, id, found);
        }
    }
    let mut players: Vec<InstanceId> = audio(state).map(|audio| audio.players.keys().copied().collect()).unwrap_or_default();
    players.sort_unstable();
    let now = state.sched.time();
    for id in players {
        if !alive(state, id) {
            continue;
        }
        let kept = player(state, id);
        let Load::Ready(length) = kept.load else { continue };
        if !kept.advancing {
            continue;
        }
        let ((start, end), (loop_start, loop_end)) = window(state, &names, id, length);
        let mut kept = kept;
        if kept.held.take().is_some() {
            put_player(state, id, kept);
        }
        let at = kept.position + (now - kept.at) * kept.speed;
        let at = if at < start { start + (at - kept.position).max(0.0) } else { at };
        let looping = state.dom.boolean(id, names.looping).unwrap_or(false);
        if looping && at >= loop_end && loop_end > loop_start {
            let span = loop_end - loop_start;
            let wrapped = loop_start + (at - loop_end) % span;
            kept.position = wrapped;
            kept.at = now;
            put_player(state, id, kept);
            fired = true;
            core::fire_event(state, id, names.looped, Vec::new());
        } else if !looping && at >= end {
            kept.advancing = false;
            kept.position = 0.0;
            kept.at = now;
            kept.ended = true;
            kept.epoch = kept.epoch.wrapping_add(1);
            put_player(state, id, kept);
            fired = true;
            core::raw_set_silent(state, reflection, id, names.time_position, Value::Number(0.0));
            {
                let hooks = engine.hooks.borrow();
                core::raw_set(state, reflection, &hooks, id, names.is_playing, Value::Bool(false));
            }
            core::fire_event(state, id, names.ended, Vec::new());
        } else if at != kept.position + (now - kept.at) * kept.speed {
            kept.position = at;
            kept.at = now;
            put_player(state, id, kept);
        }
    }
    // where each emitter and listener is now
    read_places(state, engine, &names);
    fired
}

/// Whether the frame's audio step has anything to do
#[inline]
pub(crate) fn due(engine: &Engine) -> bool {
    let state = engine.state.borrow();
    let Some(audio) = audio(&state) else { return false };
    let names = &audio.names;
    !audio.later.is_empty()
        || !audio.actions.is_empty()
        || !audio.players.is_empty()
        || state.dom.tracked_count(names.emitter) > 0
        || state.dom.tracked_count(names.listener) > 0
        || (!audio.swept && state.dom.tracked_count(names.wire) > 0)
}

// What a recording hears

/// An AudioPlayer's voice as a recording hears it ([`graph_voices`]): what reaches an AudioDeviceOutput of it, flat and through
/// emitters and listeners, with what it plays from now.
pub(crate) struct GraphVoice {
    pub player: InstanceId,
    /// The sum over its flat paths to an output of each path's fader gains (a bypassed fader 1); None: no flat path
    pub flat: Option<f64>,
    /// Each ear's share of the source over its paths through an AudioEmitter heard by an AudioListener: each path's gains times
    /// the share its emitter and listener give ([`rules::ear_shares`]); None: no such path
    pub ears: Option<[f64; 2]>,
    /// The classes of the effects on its paths that change the sound (not bypassed), in class order
    pub effects: Vec<ClassId>,
    pub asset: Str,
    pub volume: f64,
    pub speed: f64,
    pub position: f64,
    pub looped: bool,
    pub playback_region: Option<[f64; 2]>,
    pub loop_region: Option<[f64; 2]>,
    /// [`Player::epoch`]: a change here is a jump of the playhead
    pub epoch: u32,
    /// Where it ends when it is not looped: its playback region's end, or its asset's length (infinite while loading)
    pub until: f64,
}

/// The classes a path goes through unchanged (an emitter, a listener and an output are the route's own; anything with no output
/// pin ends a path)
fn is_effect(audio: &Audio, class: ClassId) -> bool {
    let names = &audio.names;
    class != names.emitter && class != names.listener && audio.pins.get(&class).is_some_and(|(inputs, outputs)| !inputs.is_empty() && !outputs.is_empty())
}

/// Each ear's share of `emitter` heard by `listener` ([`rules::ear_shares`]); none when either has no place
fn shares_of(state: &State, engine: &Engine, audio: &Audio, emitter: InstanceId, listener: InstanceId) -> [f64; 2] {
    let names = &audio.names;
    let at = |node| audio.places.get(&node).copied().unwrap_or_else(|| place_of(state, engine, names, node));
    let (Some(from), Some(to)) = (at(emitter), at(listener)) else { return [0.0; 2] };
    rules::ear_shares(f64::from(audibility(state, engine, emitter, listener)), rules::Frame::from(&from).position, &rules::Frame::from(&to))
}

/// What reaches an output of `player`: (flat gain, ears, effects) over its paths along Connected wires to AudioDeviceOutputs
/// (module docs, "What a recording hears"); None when no path reaches one
type Route = (Option<f64>, Option<[f64; 2]>, Vec<ClassId>);

/// Each node's targets along Connected wires, in wire order (one map for every player of a sample)
type Outgoing = FxHashMap<InstanceId, Vec<InstanceId>>;

fn outgoing(state: &State, audio: &Audio) -> Outgoing {
    let names = &audio.names;
    let mut outgoing = Outgoing::default();
    let mut wires: Vec<InstanceId> = audio.wires.iter().filter(|(_, wiring)| wiring.connected).map(|(&wire, _)| wire).collect();
    wires.sort_unstable();
    for wire in wires {
        if let (Some(from), Some(to)) = (instance_of(state, wire, names.source_instance), instance_of(state, wire, names.target_instance)) {
            outgoing.entry(from).or_default().push(to);
        }
    }
    outgoing
}

/// Direct DFS pop budget before switching to depth-layered flat aggregation: small graphs finish
/// directly with zero map allocations.
const ROUTE_DFS_BUDGET: usize = 128;
/// Maximum hop depth walked by [`route`].
const MAX_ROUTE_DEPTH: u8 = 64;
/// Prefix and total ceiling well below `f64::MAX / 1e5`, ruling out intermediate `inf * 0.0 = NaN`
/// and `encode::round` overflow.
const MAX_SAFE_FLAT_GAIN: f64 = 1e300;
/// Maximum `MAX_ROUTE_DEPTH + (nonzero_paths - 1)` for Higham's error bound (`N * 2^-53 <= 2^-5`,
/// so `(1 + u)^N - 1 <= (17/16) * N * u`).
const MAX_CERT_STEPS: u64 = 1u64 << 48;
const UNIT_ROUNDOFF: f64 = f64::EPSILON * 0.5;
const GAMMA_SLACK: f64 = 1.0625;

#[derive(Clone, Copy, PartialEq)]
enum FlatNode {
    Output,
    Sink,
    Pass,
    Fader(f64),
}

#[derive(Clone, Copy)]
struct LayerAcc {
    nonzero_paths: u64,
    lo: f64,
    hi: f64,
    /// Lower bound on every nonzero path prefix reaching this node; sticky `0.0` once subnormal.
    min_gain: f64,
}

impl LayerAcc {
    const START: Self = Self { nonzero_paths: 1, lo: 1.0, hi: 1.0, min_gain: 1.0 };
    const ZERO: Self = Self { nonzero_paths: 0, lo: 0.0, hi: 0.0, min_gain: f64::INFINITY };

    fn merge(&mut self, other: Self) -> Option<()> {
        if other.nonzero_paths == 0 {
            return Some(());
        }
        if self.nonzero_paths == 0 {
            *self = other;
            return Some(());
        }
        self.nonzero_paths = self.nonzero_paths.saturating_add(other.nonzero_paths);
        self.lo = (self.lo + other.lo).next_down().max(0.0);
        self.hi = (self.hi + other.hi).next_up();
        if !self.hi.is_finite() || self.hi > MAX_SAFE_FLAT_GAIN {
            return None;
        }
        self.min_gain = self.min_gain.min(other.min_gain);
        Some(())
    }

    fn apply_fader(self, vol: f64) -> Option<Self> {
        if vol == 0.0 {
            return Some(Self::ZERO);
        }
        if self.nonzero_paths == 0 {
            return Some(self);
        }
        let hi = (self.hi * vol).next_up();
        if !hi.is_finite() || hi > MAX_SAFE_FLAT_GAIN {
            return None;
        }
        let lo = (self.lo * vol).next_down().max(0.0);
        let min_gain = (self.min_gain * vol).next_down().max(0.0);
        let min_gain = if min_gain < f64::MIN_POSITIVE { 0.0 } else { min_gain };
        Some(Self { nonzero_paths: self.nonzero_paths, lo, hi, min_gain })
    }
}

/// Depth-layered flat-route aggregation over depths `0..=MAX_ROUTE_DEPTH` using two reusable
/// node-keyed maps. Returns `Some(None)` when no path reaches an output, `Some(Some(gain))` only
/// when directed-rounded interval bounds plus Higham's DFS multiplication/summation error envelope
/// prove identical 5-decimal `encode::round` output, or `None` to fall back to the untouched DFS.
fn flat_layered_gain<'a, N: Copy + Eq + std::hash::Hash + 'a>(
    root: N,
    mut classify: impl FnMut(N, u8) -> Option<FlatNode>,
    mut outgoing: impl FnMut(N) -> &'a [N],
) -> Option<Option<f64>> {
    use std::collections::hash_map::Entry;

    let (mut cur, mut next): (FxHashMap<N, LayerAcc>, FxHashMap<N, LayerAcc>) = (FxHashMap::default(), FxHashMap::default());
    cur.insert(root, LayerAcc::START);
    let mut total: Option<LayerAcc> = None;

    for depth in 0..=MAX_ROUTE_DEPTH {
        if cur.is_empty() {
            break;
        }
        for (node, acc) in cur.drain() {
            let stepped = match classify(node, depth)? {
                FlatNode::Output => {
                    if let Some(sum) = &mut total {
                        sum.merge(acc)?;
                    } else {
                        total = Some(acc);
                    }
                    continue;
                }
                FlatNode::Sink => continue,
                FlatNode::Pass => acc,
                FlatNode::Fader(_) if depth == MAX_ROUTE_DEPTH => continue,
                FlatNode::Fader(vol) => acc.apply_fader(vol)?,
            };
            if depth < MAX_ROUTE_DEPTH {
                for &to in outgoing(node) {
                    match next.entry(to) {
                        Entry::Occupied(mut slot) => slot.get_mut().merge(stepped)?,
                        Entry::Vacant(slot) => {
                            slot.insert(stepped);
                        }
                    }
                }
            }
        }
        std::mem::swap(&mut cur, &mut next);
    }

    let Some(total) = total else { return Some(None) };
    if total.nonzero_paths == 0 {
        return Some(Some(0.0));
    }
    let n_steps = u64::from(MAX_ROUTE_DEPTH).saturating_add(total.nonzero_paths - 1);
    if total.min_gain < f64::MIN_POSITIVE || n_steps > MAX_CERT_STEPS {
        return None;
    }
    let gamma = ((n_steps as f64 * UNIT_ROUNDOFF).next_up() * GAMMA_SLACK).next_up();
    let err_hi = (total.hi * gamma).next_up();
    let dfs_hi = (total.hi + err_hi).next_up();
    let dfs_lo = if err_hi >= total.lo { 0.0 } else { (total.lo - err_hi).next_down().max(0.0) };
    if dfs_hi.is_finite()
        && dfs_hi <= MAX_SAFE_FLAT_GAIN
        && crate::record::encode::round(dfs_lo).to_bits() == crate::record::encode::round(dfs_hi).to_bits()
    {
        return Some(Some((0.5 * total.lo + 0.5 * total.hi).clamp(dfs_lo, dfs_hi)));
    }
    None
}

/// Attempts depth-layered flat routing for `player` (no active spatial transitions within depth 64).
/// Returns `Some(route_result)` when proven identical after `encode::round`, or `None` to resume DFS.
fn try_flat_layered_route(state: &State, audio: &Audio, outgoing: &Outgoing, listeners: &[InstanceId], player: InstanceId) -> Option<Option<Route>> {
    let names = &audio.names;
    let mut effects = Vec::new();
    let flat = flat_layered_gain(
        player,
        |node, depth| {
            let class = state.dom.at(node).class;
            if class == audio.output {
                return Some(if in_data_model(state, node) { FlatNode::Output } else { FlatNode::Sink });
            }
            if class == names.emitter {
                if depth < MAX_ROUTE_DEPTH && !listeners.is_empty() {
                    let group = string_of(state, node, names.group);
                    if listeners.iter().any(|&listener| string_of(state, listener, names.group) == group) {
                        return None;
                    }
                }
                return Some(FlatNode::Sink);
            }
            if node != player && class != names.listener {
                return if class == audio.fader {
                    if depth == MAX_ROUTE_DEPTH {
                        Some(FlatNode::Sink)
                    } else if audio.bypass.is_some_and(|bypass| state.dom.boolean(node, bypass) == Some(true)) {
                        Some(FlatNode::Pass)
                    } else {
                        let vol = number_of(state, node, names.volume, 1.0);
                        (vol.is_finite() && vol >= 0.0).then_some(if vol == 1.0 { FlatNode::Pass } else { FlatNode::Fader(vol) })
                    }
                } else if is_effect(audio, class) {
                    if !audio.bypass.is_some_and(|bypass| state.dom.boolean(node, bypass) == Some(true)) && !effects.contains(&class) {
                        effects.push(class);
                    }
                    Some(FlatNode::Pass)
                } else {
                    Some(FlatNode::Sink)
                };
            }
            Some(FlatNode::Pass)
        },
        |node| outgoing.get(&node).map_or(&[], Vec::as_slice),
    )?;
    let Some(flat) = flat else { return Some(None) };
    effects.sort_unstable();
    Some(Some((Some(flat), None, effects)))
}

fn route(state: &State, engine: &Engine, audio: &Audio, outgoing: &Outgoing, listeners: &[InstanceId], player: InstanceId) -> Option<Route> {
    let names = &audio.names;
    let (mut flat, mut ears, mut effects) = (None::<f64>, None::<[f64; 2]>, Vec::new());
    // (node, the path's gain, the emitter-listener pair's shares when it went through one, depth)
    let mut stack = vec![(player, 1.0_f64, None::<[f64; 2]>, 0u32)];
    let mut tried_flat = false;
    let mut pops = 0usize;
    while let Some((node, gain, heard, depth)) = stack.pop() {
        pops += 1;
        if !tried_flat && pops > ROUTE_DFS_BUDGET {
            tried_flat = true;
            if let Some(exact) = try_flat_layered_route(state, audio, outgoing, listeners, player) {
                return exact;
            }
        }
        if depth > u32::from(MAX_ROUTE_DEPTH) {
            continue;
        }
        let class = state.dom.at(node).class;
        let mut gain = gain;
        if class == audio.output {
            // (an output out of the DataModel plays nothing)
            if !in_data_model(state, node) {
                continue;
            }
            match heard {
                None => *flat.get_or_insert(0.0) += gain,
                Some([left, right]) => {
                    let sum = ears.get_or_insert([0.0; 2]);
                    sum[0] += gain * left;
                    sum[1] += gain * right;
                }
            }
            continue;
        }
        if class == names.emitter {
            let group = string_of(state, node, names.group);
            for &listener in listeners {
                if string_of(state, listener, names.group) == group {
                    if depth < u32::from(MAX_ROUTE_DEPTH) {
                        tried_flat = true;
                    }
                    stack.push((listener, gain, Some(shares_of(state, engine, audio, node, listener)), depth + 1));
                }
            }
            continue;
        }
        if node != player && class != names.listener {
            let bypassed = audio.bypass.is_some_and(|bypass| state.dom.boolean(node, bypass) == Some(true));
            if class == audio.fader {
                if !bypassed {
                    gain *= number_of(state, node, names.volume, 1.0);
                }
            } else if is_effect(audio, class) {
                if !bypassed && !effects.contains(&class) {
                    effects.push(class);
                }
            } else {
                // (an analyzer, a recorder, a stream reader, ...: no output)
                continue;
            }
        }
        if let Some(next) = outgoing.get(&node) {
            for &to in next.iter().rev() {
                stack.push((to, gain, heard, depth + 1));
            }
        }
    }
    if flat.is_none() && ears.is_none() {
        return None;
    }
    effects.sort_unstable();
    Some((flat, ears, effects))
}

/// Whether any AudioPlayer exists (a recording with none asks nothing more)
#[inline]
pub(crate) fn any_players(state: &State) -> bool {
    audio(state).is_some_and(|audio| state.dom.tracked_count(audio.names.player) > 0)
}

/// Whether `player` stopped at its natural end since it last started
pub(crate) fn ended(state: &State, player: InstanceId) -> bool {
    audio(state).and_then(|audio| audio.players.get(&player)).is_some_and(|kept| kept.ended)
}

/// The AudioPlayers a recording hears now, in the DOM's order: each playing in the DataModel with its asset loading or loaded,
/// whose output reaches an AudioDeviceOutput ([`GraphVoice`])
pub(crate) fn graph_voices(state: &State, engine: &Engine) -> Vec<GraphVoice> {
    let Some(audio) = audio(state) else { return Vec::new() };
    let names = &audio.names;
    let mut voices = Vec::new();
    // (the Connected wires' map and the listeners in the DataModel, once a sample: [`route`])
    let mut wires: Option<(Outgoing, Vec<InstanceId>)> = None;
    for id in all_of(state, names.player) {
        let Some(kept) = audio.players.get(&id).copied() else { continue };
        if !kept.advancing || !kept.inside || !is_playing(state, names, id) {
            continue;
        }
        let (wires, listeners) = wires.get_or_insert_with(|| {
            let listeners = if state.dom.tracked_count(names.listener) > 0 {
                all_of(state, names.listener).into_iter().filter(|&listener| in_data_model(state, listener)).collect()
            } else {
                Vec::new()
            };
            (outgoing(state, audio), listeners)
        });
        let Some((flat, ears, effects)) = route(state, engine, audio, wires, listeners, id) else { continue };
        let length = match kept.load {
            Load::Ready(length) => length,
            _ => 60_000.0,
        };
        let region = |name| match state.dom.raw_get(id, name) {
            Some(Value::NumberRange(range)) => (f64::from(range.min), f64::from(range.max)),
            _ => (0.0, 60_000.0),
        };
        let (playback, looped_part) = (region(names.playback_region), region(names.loop_region));
        let held = |part: (f64, f64)| part.1 > part.0 && (part.0 > 0.0 || part.1 < length);
        voices.push(GraphVoice {
            player: id,
            flat,
            ears,
            effects,
            asset: asset_of(state, names, id),
            volume: number_of(state, id, names.volume, 1.0),
            speed: kept.speed,
            position: read_position(state, names, id),
            looped: state.dom.boolean(id, names.looping).unwrap_or(false),
            playback_region: held(playback).then_some([playback.0, playback.1]),
            loop_region: held(looped_part).then_some([looped_part.0, looped_part.1]),
            epoch: kept.epoch,
            until: if matches!(kept.load, Load::Ready(_)) { if held(playback) { playback.1.min(length) } else { length } } else { f64::INFINITY },
        });
    }
    voices
}

// Install

fn table_of(lua: &Lua, items: impl Iterator<Item = LuaValue>) -> LuaResult<LuaValue> {
    let table = lua.create_table()?;
    for (index, item) in items.enumerate() {
        table.raw_set(index + 1, item)?;
    }
    Ok(LuaValue::Table(table))
}

fn instances(lua: &Lua, engine: &Engine, ids: &[InstanceId]) -> Result<LuaMultiValue, Flow> {
    let items: Vec<LuaValue> = ids.iter().map(|&id| crate::lua::instance_value(lua, engine, id)).collect::<LuaResult<_>>()?;
    Ok(values([table_of(lua, items.into_iter())?]))
}

/// The audio graph's behaviours (from world/sound.rs install)
pub(crate) fn install(engine: &Rc<Engine>) {
    let reflection = engine.reflection.clone();
    let Some(names) = Names::new(&reflection).map(Rc::new) else { return };
    let mut pins = FxHashMap::default();
    for &(class, inputs, outputs) in PINS {
        if let Some(class) = reflection.class_id(class) {
            pins.insert(class, (inputs, outputs));
        }
    }
    {
        let mut state = engine.state.borrow_mut();
        // (counted from here on, while the arena is small: a move asks whether any is there)
        for class in [names.wire, names.player, names.emitter, names.listener] {
            state.dom.count_of_class(class);
        }
        state.sounds.audio = Some(Box::new(Audio {
            names: names.clone(),
            engine: Rc::downgrade(engine),
            classes: [names.wire, names.player, names.emitter, names.listener],
            output: reflection.class_id("AudioDeviceOutput").unwrap_or(ClassId::MAX),
            fader: reflection.class_id("AudioFader").unwrap_or(ClassId::MAX),
            bypass: reflection.name_id("Bypass"),
            pins: pins.clone(),
            wires: FxHashMap::default(),
            later: Vec::new(),
            players: FxHashMap::default(),
            curves: FxHashMap::default(),
            places: FxHashMap::default(),
            next_action: 0,
            actions: Vec::new(),
            swept: false,
            near: Default::default(),
            near_counts: [usize::MAX; 4],
            near_stale: true,
        }));
    }
    let mut behaviors = engine.behaviors.borrow_mut();
    let name = |text: &str| reflection.name_id(text);
    // Pins and wires
    let (get_inputs, get_outputs, get_wires) = (name("GetInputPins"), name("GetOutputPins"), name("GetConnectedWires"));
    for (&class, &(inputs, outputs)) in &pins {
        for (member, list) in [(get_inputs, inputs), (get_outputs, outputs)] {
            if let Some(member) = member {
                behaviors.add_method(class, member, method(move |lua, _, _, _| {
                    Ok(values([table_of(lua, list.iter().map(|pin| LuaValue::String(lua.create_string(pin).expect("a pin name"))))?]))
                }));
            }
        }
        if let Some(member) = get_wires {
            behaviors.add_method(class, member, method(|lua, engine, id, args| {
                let pin = match args.get(1) {
                    LuaValue::Nil => return raise("Argument 1 missing or nil"),
                    LuaValue::String(text) => Some(Str::new(&text.as_bytes())),
                    value @ (LuaValue::Number(_) | LuaValue::Integer(_)) => lua.coerce_string(value.clone())?.map(|text| Str::new(&text.as_bytes())),
                    _ => None,
                };
                let found = {
                    let mut state = engine.state.borrow_mut();
                    sweep(&mut state, &engine.reflection);
                    listed(&state, id, pin.as_ref())
                };
                instances(lua, engine, &found)
            }));
        }
    }
    let wire = names.wire;
    for (member, is_end) in [(names.source_instance, true), (names.target_instance, true), (names.source_name, false), (names.target_name, false)] {
        behaviors.add_setter(wire, member, Rc::new(move |lua, engine, id, value| if is_end { set_end(lua, engine, id, member, value) } else { set_pin(lua, engine, id, member, value) }));
    }
    behaviors.add_getter(wire, names.connected, getter(|_, engine, id| {
        let mut state = engine.state.borrow_mut();
        sweep(&mut state, &engine.reflection);
        // (from the graph, not the stored value: a clone of a connected wire reads false until it connects itself)
        Ok(LuaValue::Boolean(audio(&state).and_then(|audio| audio.wires.get(&id)).is_some_and(|wiring| wiring.connected)))
    }));
    // Attenuation and audibility
    for class in [names.emitter, names.listener] {
        let class_name: &'static str = if class == names.emitter { "AudioEmitter" } else { "AudioListener" };
        for (angle, get, set) in [(false, "GetDistanceAttenuation", "SetDistanceAttenuation"), (true, "GetAngleAttenuation", "SetAngleAttenuation")] {
            if let Some(member) = name(get) {
                behaviors.add_method(class, member, method(move |lua, engine, id, _| {
                    let held = audio(&engine.state.borrow()).and_then(|audio| curve(audio, id, angle));
                    let table = lua.create_table()?;
                    for &(key, value) in held.as_deref().unwrap_or(&[]) {
                        table.raw_set(f64::from(key), f64::from(value))?;
                    }
                    Ok(values([LuaValue::Table(table)]))
                }));
            }
            if let Some(member) = name(set) {
                let label: &'static str = Box::leak(format!("{class_name}:{set}").into_boxed_str());
                behaviors.add_method(class, member, method(move |lua, engine, id, args| {
                    let curve = match read_curve(lua, args.get(1), angle, label) {
                        Ok(curve) => curve,
                        Err(message) => return raise(message),
                    };
                    if let Some(audio) = audio_mut(&mut engine.state.borrow_mut()) {
                        if curve.is_empty() {
                            audio.curves.remove(&(id, angle));
                        } else {
                            audio.curves.insert((id, angle), curve.into());
                        }
                    }
                    Ok(none())
                }));
            }
        }
        let (other, audibility_of): (ClassId, AudibilityFn) = if class == names.emitter {
            (names.listener, |state, engine, emitter, listener| audibility(state, engine, emitter, listener))
        } else {
            (names.emitter, |state, engine, listener, emitter| audibility(state, engine, emitter, listener))
        };
        // GetWorldCFrame: where the node is, as its parent places it (a part's or an attachment's CFrame, a model's pivot, a
        // camera's CFrame), nil where it has none: a game script calls it (Studio 0.751, a play test's client and our own automation
        // tool's server read nil for a parentless one: tools/parity/probes/audio_attenuation.luau)
        if let Some(member) = name("GetWorldCFrame") {
            let names = names.clone();
            behaviors.add_method(class, member, method(move |lua, engine, id, _| {
                let place = place_of(&engine.state.borrow(), engine, &names, id);
                let value = match place {
                    Some(place) => convert::to_lua(lua, engine, &crate::world::frame::cframe_value(&place))?,
                    None => LuaValue::Nil,
                };
                Ok(values([value]))
            }));
        }
        if let Some(member) = name("GetAudibilityFor") {
            behaviors.add_method(class, member, method(move |_, engine, id, args| {
                // (no argument raises, an explicit nil answers 0, anything else that is no Instance raises: measured, argument_checks)
                if args.len() < 2 {
                    return raise("Argument 1 missing or nil");
                }
                if !args.get(1).is_nil() && crate::lua::instance_id(args.get(1)).is_none() {
                    return raise("Unable to cast value to Object");
                }
                let state = engine.state.borrow();
                let heard = match crate::lua::instance_id(args.get(1)) {
                    Some(target) if alive(&state, target) && state.dom.at(target).class == other => audibility_of(&state, engine, id, target),
                    _ => 0.0,
                };
                Ok(values([LuaValue::Number(f64::from(heard))]))
            }));
        }
        if let Some(member) = name(if class == names.emitter { "GetInteractingListeners" } else { "GetInteractingEmitters" }) {
            let group = names.group;
            behaviors.add_method(class, member, method(move |lua, engine, id, _| {
                let found: Vec<InstanceId> = {
                    let state = engine.state.borrow();
                    if !in_data_model(&state, id) {
                        Vec::new()
                    } else {
                        let mine = string_of(&state, id, group);
                        all_of(&state, other).into_iter().filter(|&node| in_data_model(&state, node) && string_of(&state, node, group) == mine).collect()
                    }
                };
                instances(lua, engine, &found)
            }));
        }
    }
    // AudioPlayer
    let player_class = names.player;
    for (member, stop) in [("Play", false), ("Stop", true)] {
        if let Some(member) = name(member) {
            behaviors.add_method(player_class, member, method(move |_, engine, id, args| schedule(engine, id, args, stop)));
        }
    }
    // AudioPlayer:GetWaveformAsync(timeRange, samples): its loaded asset's samples on one channel over timeRange, by the rule
    // sound_wave.rs `sampled` measured. From a Studio 0.751 play test's client (r-interface's recording parity/play_probe_116 of
    // 2026-12-19, two takes alike, two published sounds): for at most 8192 samples; none for a range that starts past the asset's
    // end; an AudioPlayer out of a DataModel raises. The count is rounded to the nearest (0.4 gives none, 0.5 and 1.2 one, 2.4 two, 2.5
    // three) and the range ends at TimeLength at the latest, where the file may hold more (two sim sessions alike, r-interface's
    // recording automation/client/punch_two_distances/20261220T171741). One not loaded yet gives none.
    if let Some(member) = name("GetWaveformAsync") {
        let n = names.clone();
        behaviors.add_method(player_class, member, method(move |lua, engine, id, args| {
            let (asset, length) = {
                let state = engine.state.borrow();
                if !in_data_model(&state, id) {
                    return raise("GetWaveformAsync cannot be called on AudioPlayers that are not in a DataModel");
                }
                let length = match player(&state, id).load {
                    Load::Ready(length) => Some(length),
                    _ => None,
                };
                (asset_of(&state, &n, id), length)
            };
            let Value::NumberRange(range) = convert::from_lua(args.get(1)) else { return raise("Argument 1 missing or nil") };
            let wanted = args.number(2).unwrap_or(0.0);
            let count = if wanted.is_finite() && wanted >= 0.5 { (wanted.round() as usize).min(WAVEFORM_MOST) } else { 0 };
            let values = match length {
                Some(length) if count > 0 && f64::from(range.min) < length => {
                    let wave = crate::world::sound::asset_file(engine, &asset)
                        .and_then(|file| std::fs::read(file).ok())
                        .and_then(|bytes| crate::sound_wave::mono(bytes).ok());
                    match wave {
                        Some((wave, rate)) => crate::sound_wave::sampled(&wave, rate, range.min, range.max.min(length as f32), count),
                        None => Vec::new(),
                    }
                }
                _ => Vec::new(),
            };
            let table = lua.create_sequence_from(values)?;
            Ok(values_of(table))
        }));
    }
    if let Some(member) = name("Cancel") {
        behaviors.add_method(player_class, member, method(|_, engine, _, args| {
            let wanted = args.number(1);
            let mut state = engine.state.borrow_mut();
            let found = match (audio_mut(&mut state), wanted) {
                (Some(audio), Some(wanted)) => match audio.actions.iter().position(|action| action.id as f64 == wanted) {
                    Some(at) => {
                        audio.actions.remove(at);
                        true
                    }
                    None => false,
                },
                _ => false,
            };
            Ok(values([LuaValue::Boolean(found)]))
        }));
    }
    let n = names.clone();
    behaviors.add_getter(player_class, names.time_position, getter(move |_, engine, id| Ok(LuaValue::Number(read_position(&engine.state.borrow(), &n, id)))));
    let n = names.clone();
    behaviors.add_setter(player_class, names.time_position, Rc::new(move |lua, engine, id, value| {
        let class = engine.state.borrow().dom.at(id).class;
        let Some(info) = engine.reflection.class_property(class, n.time_position).cloned() else { return Ok(()) };
        let Value::Number(at) = convert::coerce(lua, engine, &info, &value)? else { return Ok(()) };
        if at.is_nan() {
            // (NaN keeps the place, playing or not: measured, audio_player)
            return Ok(());
        }
        let mut state = engine.state.borrow_mut();
        let state = &mut *state;
        let mut kept = player(state, id);
        if kept.advancing {
            kept.position = at;
            kept.at = state.sched.time();
            kept.held = None;
            kept.epoch = kept.epoch.wrapping_add(1);
            if let Load::Ready(length) = kept.load {
                let start = window(state, &n, id, length).0.0;
                if at < start {
                    (kept.held, kept.position) = (Some(at), start);
                }
            }
            put_player(state, id, kept);
        }
        let hooks = engine.hooks.borrow();
        core::raw_set(state, &engine.reflection, &hooks, id, n.time_position, Value::Number(at));
        Ok(())
    }));
    for (member, top) in [(names.playback_speed, 20.0), (names.volume, 10.0)] {
        let n = names.clone();
        behaviors.add_setter(player_class, member, Rc::new(move |lua, engine, id, value| {
            let class = engine.state.borrow().dom.at(id).class;
            let Some(info) = engine.reflection.class_property(class, member).cloned() else { return Ok(()) };
            let Value::Number(number) = convert::coerce(lua, engine, &info, &value)? else { return Ok(()) };
            if number.is_nan() {
                return Ok(());
            }
            let number = number.clamp(0.0, top);
            let mut state = engine.state.borrow_mut();
            let state = &mut *state;
            if member == n.playback_speed {
                let mut kept = player(state, id);
                if kept.advancing {
                    kept.position = read_position(state, &n, id);
                    kept.at = state.sched.time();
                    kept.speed = number;
                    put_player(state, id, kept);
                }
            }
            let hooks = engine.hooks.borrow();
            core::raw_set(state, &engine.reflection, &hooks, id, member, Value::Number(number));
            Ok(())
        }));
    }
    for member in [names.asset, names.asset_id] {
        behaviors.add_setter(player_class, member, Rc::new(move |lua, engine, id, value| {
            let class = engine.state.borrow().dom.at(id).class;
            let Some(info) = engine.reflection.class_property(class, member).cloned() else { return Ok(()) };
            let Value::String(uri) = convert::coerce(lua, engine, &info, &value)? else { return Ok(()) };
            set_asset(engine, id, uri);
            Ok(())
        }));
    }
    let n = names.clone();
    behaviors.add_getter(player_class, names.asset_id, getter(move |lua, engine, id| {
        let uri = asset_of(&engine.state.borrow(), &n, id);
        Ok(LuaValue::String(lua.create_string(uri.as_bytes())?))
    }));
    let n = names.clone();
    behaviors.add_getter(player_class, names.asset, getter(move |lua, engine, id| {
        let uri = asset_of(&engine.state.borrow(), &n, id);
        Ok(LuaValue::String(lua.create_string(uri.as_bytes())?))
    }));
    let content_name = names.audio_content;
    behaviors.add_setter(player_class, names.audio_content, Rc::new(move |lua, engine, id, value| {
        // (the property's own cast: a Content and nothing else)
        let class = engine.state.borrow().dom.at(id).class;
        let Some(info) = engine.reflection.class_property(class, content_name).cloned() else { return Ok(()) };
        let uri = match convert::coerce(lua, engine, &info, &value)? {
            Value::Content(content) => content.uri().cloned().unwrap_or_default(),
            _ => Str::from(""),
        };
        set_asset(engine, id, uri);
        Ok(())
    }));
    // SoundService:GetMixerTime
    if let (Some(service), Some(member)) = (reflection.class_id("SoundService"), name("GetMixerTime")) {
        behaviors.add_method(service, member, method(|_, engine, _, _| {
            let clock = engine.state.borrow_mut().sched.clock();
            Ok(values([LuaValue::Number(mixer_time(clock))]))
        }));
    }
    drop(behaviors);

    // Moves into and out of the DataModel: Parent's property hook, which runs before the move's Changed("Parent")
    let weak: Weak<Engine> = Rc::downgrade(engine);
    let mut hooks = engine.hooks.borrow_mut();
    // (neither looks at a part: a part's motion changes nothing here)
    hooks.add_non_motion_hook(&[K::Parent as NameId], Box::new(move |state, id, name| {
        if name != K::Parent as NameId || !relevant(state, id) {
            return;
        }
        if let Some(engine) = weak.upgrade() {
            moved(state, &engine, id);
        }
        // (the chains above the graph changed)
        if let Some(audio) = audio_mut(state) {
            audio.near_stale = true;
        }
    }));
    // The properties of the emitters and listeners themselves
    let (emitter, listener) = (names.emitter, names.listener);
    let mut own: Vec<NameId> = [emitter, listener].into_iter().flat_map(|class| reflection.class(class).properties.keys().copied()).collect();
    own.retain(|&name| name != K::Parent as NameId);
    own.sort_unstable();
    own.dedup();
    let watched = own.clone();
    let group = names.group;
    hooks.add_non_motion_hook(&own, Box::new(move |state, id, name| {
        let class = state.dom.at(id).class;
        if (class == emitter || class == listener) && watched.binary_search(&name).is_ok() {
            touched_by(state, id, name == group);
        }
    }));
    hooks.instance_freed.push(Box::new(|state, id| {
        let Some(audio) = audio_mut(state) else { return };
        if audio.near.contains(&id) {
            audio.near_stale = true;
        }
        if audio.wires.is_empty() && audio.players.is_empty() && audio.curves.is_empty() && audio.places.is_empty() {
            return;
        }
        audio.wires.remove(&id);
        audio.players.remove(&id);
        audio.places.remove(&id);
        audio.curves.remove(&(id, false));
        audio.curves.remove(&(id, true));
        audio.actions.retain(|action| action.player != id);
    }));
}

/// Whether a move of `id` can change the graph: `id` is a wire, a wire's end, a player, an emitter or a listener, or an ancestor of one
/// (the hot path of every reparent: four counter reads in a game without the audio graph, and one set lookup more with it)
#[inline]
fn relevant(state: &mut State, id: InstanceId) -> bool {
    let Some(held) = state.sounds.audio.as_deref() else { return false };
    let counts = held.classes.map(|class| state.dom.tracked_count(class));
    if counts == [0; 4] {
        return false;
    }
    if held.near_stale || counts != held.near_counts {
        refresh_near(state, counts);
    }
    audio(state).is_some_and(|held| held.near.contains(&id))
}

/// Works [`Audio::near`] out again
#[cold]
#[inline(never)]
fn refresh_near(state: &mut State, counts: [usize; 4]) {
    let Some(audio) = state.sounds.audio.as_deref_mut() else { return };
    let mut near = std::mem::take(&mut audio.near);
    near.clear();
    let (classes, names) = (audio.classes, audio.names.clone());
    let mut add = |state: &State, mut at: Option<InstanceId>| {
        while let Some(node) = at {
            if !near.insert(node) {
                break;
            }
            at = state.dom.parent_of(node);
        }
    };
    for class in classes {
        for node in all_of(state, class) {
            add(state, Some(node));
            if class == names.wire {
                add(state, instance_of(state, node, names.source_instance));
                add(state, instance_of(state, node, names.target_instance));
            }
        }
    }
    if let Some(audio) = state.sounds.audio.as_deref_mut() {
        (audio.near, audio.near_counts, audio.near_stale) = (near, counts, false);
    }
}

/// The wires listed on `node`'s pin, oldest first
fn listed(state: &State, node: InstanceId, pin: Option<&Str>) -> Vec<InstanceId> {
    let (Some(audio), Some(pin)) = (audio(state), pin) else { return Vec::new() };
    let names = &audio.names;
    all_wires(state, names)
        .into_iter()
        .filter(|wire| {
            let Some(wiring) = audio.wires.get(wire) else { return false };
            (wiring.on_source && instance_of(state, *wire, names.source_instance) == Some(node) && &string_of(state, *wire, names.source_name) == pin)
                || (wiring.on_target && instance_of(state, *wire, names.target_instance) == Some(node) && &string_of(state, *wire, names.target_name) == pin)
        })
        .collect()
}
