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
//!   not load fires Changed for both and stays unready. One that plays with its asset not there, failed or emptied, keeps IsPlaying and holds
//!   TimePosition where it was, and a good asset plays on from there (Studio 0.751, audio_player_failed.luau). A new asset unloads it (Changed IsReady and TimeLength whatever they held,
//!   then AssetId, Asset and AudioContent; a client's IsReady comes back at once for an asset it loaded a moment before); leaving the DataModel unloads it quietly and fires Changed("IsPlaying"). Play() sets
//!   IsPlaying and plays on from TimePosition (from its region's start, read so at the next step), heard from the call while the
//!   asset loads; Stop() clears it and keeps TimePosition; both answer nil. TimePosition advances by the game time times
//!   PlaybackSpeed while it plays and its asset loads (a read unrounded), reads a write as written; at the end of the played part
//!   (PlaybackRegion, LoopRegion within it, 0 to 60,000 by default) IsPlaying clears, TimePosition goes to 0 quietly and Ended fires,
//!   or with Looping it goes round from LoopRegion's start and Looped fires (no arguments either). PlaybackSpeed holds 0 to 20, Volume
//!   0 to 10, and a NaN write of those or of TimePosition keeps the value. AutoPlay plays it as it comes into the DataModel for the first time, but no copy of a server's on its client.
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

use crate::audio::{
    ClassId, Engine, InstanceId, K, NameId, Reflection, State, instance as core,
    lua::{Args, Flow, convert, none, raise, values}, services::{getter, in_data_model, method},
    value::{ContentValue, Str, Value}, world::sound_rules as rules,
};

#[doc(hidden)]
pub use r_engine_kinds::services::audio::in_kinds;
#[doc(hidden)]
pub use crate::services::audio::in_engine;
#[doc(hidden)]
pub use crate::dispatch::services::audio::in_services;
pub(crate) use in_kinds::Names;
use in_kinds::{Action, Curve, Later, Load, Player, Wiring};
pub(crate) use in_engine::Audio;
use in_services::{all_of, audio, audio_mut, place_of, read_place, read_places, touched_by};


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

/// GetAudibilityFor from either end: (state, engine, the caller, the other)
type AudibilityFn = fn(&State, &Engine, InstanceId, InstanceId) -> f32;

/// The most values AudioPlayer:GetWaveformAsync gives (measured: 100,000 asked for gives 8,192)
const WAVEFORM_MOST: usize = 8192;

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

/// A loopback client's copies of the server's DataModel came in with no hook run (loopback/replicate.rs join
/// and copy_into): the next look takes them in ([`sweep`]).
#[doc(hidden)]
pub fn joined(state: &mut State) {
    let Some(audio) = audio_mut(state) else { return };
    (audio.swept, audio.near_stale) = (false, true);
    let class = audio.names.player;
    let players: Vec<InstanceId> = all_of(state, class).into_iter().filter(|&id| in_data_model(state, id)).collect();
    copied(state, &players);
}

/// Copies of a server's instances that a client is about to take in: AutoPlay starts none of them ("does not apply to AudioPlayers
/// generated via replication", AudioPlayer.AutoPlay's page). One the server plays comes with its IsPlaying, and plays by that.
#[doc(hidden)]
pub fn copied(state: &mut State, copies: &[InstanceId]) {
    let Some(class) = audio(state).map(|audio| audio.names.player) else { return };
    if state.dom.tracked_count(class) == 0 {
        return;
    }
    for &id in copies {
        if state.dom.get(id).is_some_and(|node| node.class == class) {
            let mut kept = player(state, id);
            kept.entered = true;
            put_player(state, id, kept);
        }
    }
}

/// Every wire and player in the DataModel before anything looked (a mount's, a loopback client's copies): the wires worked out
/// quietly, the players as ones that came into it now
fn sweep(state: &mut State, engine: &Engine) {
    let reflection = &engine.reflection;
    let Some(names) = audio(state).filter(|audio| !audio.swept).map(|audio| audio.names.clone()) else { return };
    if let Some(audio) = audio_mut(state) {
        audio.swept = true;
    }
    for player in all_of(state, names.player) {
        if in_data_model(state, player) {
            player_moved(state, engine, &names, player, true);
        }
    }
    for wire in all_of(state, names.wire) {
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
    let node = crate::audio::lua::instance_id(&value);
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
    sweep(state, engine);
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
    sweep(state, engine);
    let leaf = state.dom.at(id).children.is_empty();
    let under = |state: &State, node: InstanceId| node == id || (!leaf && state.dom.is_descendant_of(node, id));
    let inside = in_data_model(state, id);
    // the wires: their own moves first, then their ends'
    let wires = all_of(state, names.wire);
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
        && crate::audio::world::sound::held_loaded(state, &uri)
        && let Some(length) = crate::audio::world::sound::known_length(state, &uri)
    {
        kept.load = Load::Due;
        put_player(state, id, kept);
        finish_load(engine, state, names, id, Some(length));
    } else {
        kept.load = Load::Due;
        put_player(state, id, kept);
    }
    // (one that plays and had nothing to play goes on from where it is)
    if is_playing(state, names, id) {
        set_advancing(state, names, id, true);
    }
}

/// Nothing is there to play (its asset did not load, or it has none now): the playhead stays where it is, IsPlaying as it was
fn hold_still(state: &mut State, reflection: &Reflection, names: &Names, id: InstanceId) {
    if player(state, id).advancing {
        hold_position(state, reflection, names, id);
        set_advancing(state, names, id, false);
    }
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
            // (TimePosition is still what it was as it played on or its asset changed: the playhead has not moved)
            set_advancing(state, names, id, false);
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
        hold_still(state, reflection, names, id);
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
    hold_still(state, reflection, names, id);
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
    // (one that came with the place started with it: a Stop in the first frame ends that)
    sweep(state, engine);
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
    if player(state, id).load == Load::Idle {
        hold_still(state, reflection, &names, id);
    }
}

/// The frame's audio step (services/mod.rs, beside the sound step): what waited for it, the players' loads, ends, loops and
/// scheduled stops, and where each emitter and listener is. Whether it fired anything.
#[doc(hidden)]
pub fn step(engine: &Rc<Engine>) -> bool {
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
    // (one on its way stays due: a live engine's download, crate::audio::fetches)
    let lengths: Vec<(InstanceId, Option<f64>)> = loads.into_iter().filter_map(|(id, uri)| Some((id, crate::audio::world::sound::length_of(engine, &uri)?.ok()))).collect();
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let reflection = &engine.reflection;
    sweep(state, engine);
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
#[doc(hidden)]
pub fn due(engine: &Engine) -> bool {
    let state = engine.state.borrow();
    let Some(audio) = audio(&state) else { return false };
    let names = &audio.names;
    !audio.later.is_empty()
        || !audio.actions.is_empty()
        || !audio.players.is_empty()
        || state.dom.tracked_count(names.emitter) > 0
        || state.dom.tracked_count(names.listener) > 0
        || (!audio.swept && (state.dom.tracked_count(names.wire) > 0 || state.dom.tracked_count(names.player) > 0))
}

// What a recording hears

/// An AudioPlayer's voice as a recording hears it ([`graph_voices`]): what reaches an AudioDeviceOutput of it, flat and through
/// emitters and listeners, with what it plays from now.
#[doc(hidden)]
pub struct GraphVoice {
    #[doc(hidden)]
    pub player: InstanceId,
    /// The sum over its flat paths to an output of each path's fader gains (a bypassed fader 1); None: no flat path
    #[doc(hidden)]
    pub flat: Option<f64>,
    /// Each ear's share of the source over its paths through an AudioEmitter heard by an AudioListener: each path's gains times
    /// the share its last emitter and listener give ([`rules::ear_shares`]) and what each listener before them heard
    /// ([`route_layers`]); None: no such path
    #[doc(hidden)]
    pub ears: Option<[f64; 2]>,
    /// The classes of the effects on its paths that change the sound (not bypassed), in class order
    #[doc(hidden)]
    pub effects: Vec<ClassId>,
    #[doc(hidden)]
    pub asset: Str,
    #[doc(hidden)]
    pub volume: f64,
    #[doc(hidden)]
    pub speed: f64,
    #[doc(hidden)]
    pub position: f64,
    #[doc(hidden)]
    pub looped: bool,
    #[doc(hidden)]
    pub playback_region: Option<[f64; 2]>,
    #[doc(hidden)]
    pub loop_region: Option<[f64; 2]>,
    /// [`Player::epoch`]: a change here is a jump of the playhead
    #[doc(hidden)]
    pub epoch: u32,
    /// Where it ends when it is not looped: its playback region's end, or its asset's length (infinite while loading)
    #[doc(hidden)]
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

#[doc(hidden)]
pub const MAX_ROUTE_DEPTH: usize = 64;

#[derive(Clone, Copy)]
#[doc(hidden)]
pub enum RouteNode { Output, Sink, Pass, Fader(f64), Emitter }

/// Per-node gains at one depth: flat paths, and paths past an emitter-listener pair (their level, what the listener heard times
/// the faders since, which a later emitter sends on, and each ear's share). None: absent; Some(0): silent.
#[derive(Clone, Copy, Default)]
struct Signal { flat: Option<f64>, spatial: Option<(f64, [f64; 2])> }

impl Signal {
    fn add(&mut self, other: Self) {
        if let Some(g) = other.flat { *self.flat.get_or_insert(0.0) += g; }
        if let Some((g, [l, r])) = other.spatial {
            let (sg, se) = self.spatial.get_or_insert((0.0, [0.0; 2]));
            *sg += g; se[0] += l; se[1] += r;
        }
    }
}

/// What reaches the outputs from `root`: the flat paths' gain, and each ear's share of the paths through emitters. The sound goes
/// from emitters to listeners in rounds: each round is a depth-layered walk along the wires, depths `0..=MAX_ROUTE_DEPTH` in
/// deterministic first-encounter order, that sums what reaches each emitter, and the emitters it reached first send that on
/// together at the next. An emitter sends it once, so a microphone that hears its own loudspeaker adds nothing (a client's echo
/// of it comes later than the sound the log places here), and there are no more rounds than emitters. Layers narrower than 16
/// scan linearly without a hash table, wider ones index slots in O(1).
#[doc(hidden)]
pub fn route_layers<'a, N: Copy + Eq + std::hash::Hash + 'static>(
    root: N,
    mut classify: impl FnMut(N) -> RouteNode,
    mut emit: impl FnMut(N, &mut dyn FnMut(N, [f64; 2])),
    mut next_of: impl FnMut(N) -> &'a [N],
) -> (Option<f64>, Option<[f64; 2]>) {
    use std::collections::hash_map::Entry;
    let mut total = Signal::default();
    let (mut cur, mut next) = (vec![(root, Signal { flat: Some(1.0), spatial: None })], Vec::new());
    // (the emitters reached, with what each sends on: those up to `sent` have)
    let (mut reached, mut sent): (Vec<(N, f64)>, usize) = (Vec::new(), 0);
    let mut index: FxHashMap<N, usize> = FxHashMap::default();
    let push = |layer: &mut Vec<(N, Signal)>, index: &mut FxHashMap<N, usize>, node: N, signal: Signal| {
        if !index.is_empty() {
            match index.entry(node) {
                Entry::Occupied(slot) => layer[*slot.get()].1.add(signal),
                Entry::Vacant(slot) => { slot.insert(layer.len()); layer.push((node, signal)); }
            }
        } else if let Some(entry) = layer.iter_mut().find(|entry| entry.0 == node) {
            entry.1.add(signal);
        } else {
            if layer.len() >= 16 {
                index.extend(layer.iter().enumerate().map(|(i, entry)| (entry.0, i)));
                index.insert(node, layer.len());
            }
            layer.push((node, signal));
        }
    };
    loop {
        for depth in 0..=MAX_ROUTE_DEPTH {
            if cur.is_empty() { break; }
            for &(node, signal) in &cur {
                let mut signal = signal;
                match classify(node) {
                    RouteNode::Output => { total.add(signal); continue; }
                    RouteNode::Sink => continue,
                    RouteNode::Emitter => {
                        let gain = signal.flat.unwrap_or(0.0) + signal.spatial.map_or(0.0, |(g, _)| g);
                        match reached.iter().position(|entry| entry.0 == node) {
                            None => reached.push((node, gain)),
                            Some(slot) if slot >= sent => reached[slot].1 += gain,
                            Some(_) => {}
                        }
                        continue;
                    }
                    RouteNode::Fader(vol) => {
                        if let Some(g) = &mut signal.flat { *g *= vol; }
                        if let Some((g, [l, r])) = &mut signal.spatial { *g *= vol; *l *= vol; *r *= vol; }
                    }
                    RouteNode::Pass => {}
                }
                if depth < MAX_ROUTE_DEPTH {
                    for &to in next_of(node) { push(&mut next, &mut index, to, signal); }
                }
            }
            cur.clear();
            index.clear();
            std::mem::swap(&mut cur, &mut next);
        }
        if sent == reached.len() { break; }
        for &(emitter, gain) in &reached[sent..] {
            // (the ears' shares are the audibility times an equal-power pan, so the root of their squares is what the listener heard)
            emit(emitter, &mut |listener, [l, r]| push(&mut cur, &mut index, listener, Signal { flat: None, spatial: Some((gain * l.hypot(r), [gain * l, gain * r])) }));
        }
        sent = reached.len();
        index.clear();
    }
    (total.flat, total.spatial.map(|(_, ears)| ears))
}

fn route(state: &State, engine: &Engine, audio: &Audio, outgoing: &Outgoing, listeners: &[InstanceId], player: InstanceId) -> Option<Route> {
    let names = &audio.names;
    let mut effects = Vec::new();
    let (flat, ears) = route_layers(
        player,
        |node| {
            let class = state.dom.at(node).class;
            if class == audio.output {
                if in_data_model(state, node) { RouteNode::Output } else { RouteNode::Sink }
            } else if class == names.emitter {
                RouteNode::Emitter
            } else if node != player && class != names.listener {
                let bypassed = audio.bypass.is_some_and(|bypass| state.dom.boolean(node, bypass) == Some(true));
                if class == audio.fader {
                    if bypassed { RouteNode::Pass } else { RouteNode::Fader(number_of(state, node, names.volume, 1.0)) }
                } else if is_effect(audio, class) {
                    if !bypassed && !effects.contains(&class) { effects.push(class); }
                    RouteNode::Pass
                } else {
                    // (an analyzer, a recorder, a stream reader, ...: no output)
                    RouteNode::Sink
                }
            } else {
                RouteNode::Pass
            }
        },
        |node, send: &mut dyn FnMut(InstanceId, [f64; 2])| {
            if listeners.is_empty() { return; }
            let group = string_of(state, node, names.group);
            for &listener in listeners {
                if string_of(state, listener, names.group) == group {
                    send(listener, shares_of(state, engine, audio, node, listener));
                }
            }
        },
        |node| outgoing.get(&node).map_or(&[], Vec::as_slice),
    );
    if flat.is_none() && ears.is_none() { return None; }
    effects.sort_unstable();
    Some((flat, ears, effects))
}

/// Whether any AudioPlayer exists (a recording with none asks nothing more)
#[inline]
#[doc(hidden)]
pub fn any_players(state: &State) -> bool {
    audio(state).is_some_and(|audio| state.dom.tracked_count(audio.names.player) > 0)
}

/// Whether `player` stopped at its natural end since it last started
#[doc(hidden)]
pub fn ended(state: &State, player: InstanceId) -> bool {
    audio(state).and_then(|audio| audio.players.get(&player)).is_some_and(|kept| kept.ended)
}

/// The AudioPlayers a recording hears now, in the DOM's order: each playing in the DataModel with its asset loading or loaded,
/// whose output reaches an AudioDeviceOutput ([`GraphVoice`])
#[doc(hidden)]
pub fn graph_voices(state: &State, engine: &Engine) -> Vec<GraphVoice> {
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

fn instances(lua: &Lua, engine: &Engine, ids: &[InstanceId]) -> Result<LuaMultiValue, Flow> {
    let items: Vec<LuaValue> = ids.iter().map(|&id| crate::audio::lua::instance_value(lua, engine, id)).collect::<LuaResult<_>>()?;
    Ok(values([LuaValue::Table(lua.create_sequence_from(items)?)]))
}

/// The audio graph's behaviours (from world/sound.rs install)
#[doc(hidden)]
pub fn install(engine: &Rc<Engine>) {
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
                    Ok(values([LuaValue::Table(lua.create_sequence_from(list.iter().copied())?)]))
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
                    sweep(&mut state, engine);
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
        sweep(&mut state, engine);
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
                    Some(place) => convert::to_lua(lua, engine, &crate::audio::world::frame::cframe_value(&place))?,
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
                if !args.get(1).is_nil() && crate::audio::lua::instance_id(args.get(1)).is_none() {
                    return raise("Unable to cast value to Object");
                }
                let state = engine.state.borrow();
                let heard = match crate::audio::lua::instance_id(args.get(1)) {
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
            let samples = match length {
                Some(length) if count > 0 && f64::from(range.min) < length => {
                    let wave = crate::audio::world::sound::asset_file(engine, &asset)
                        .and_then(|file| std::fs::read(file).ok())
                        .and_then(|bytes| crate::audio::sound_wave::mono(bytes).ok());
                    match wave {
                        Some((wave, rate)) => crate::audio::sound_wave::sampled(&wave, rate, range.min, range.max.min(length as f32), count),
                        None => Vec::new(),
                    }
                }
                _ => Vec::new(),
            };
            Ok(values([LuaValue::Table(lua.create_sequence_from(samples)?)]))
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
        let n = names.clone();
        behaviors.add_getter(player_class, member, getter(move |lua, engine, id| {
            let uri = asset_of(&engine.state.borrow(), &n, id);
            Ok(LuaValue::String(lua.create_string(uri.as_bytes())?))
        }));
    }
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
    hooks.add_non_motion_hook(&[K::Parent as NameId], Box::new(move |state, id, _| {
        if !relevant(state, id) {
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
    let group = names.group;
    hooks.add_non_motion_hook(&own, Box::new(move |state, id, name| {
        let class = state.dom.at(id).class;
        if class == emitter || class == listener {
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
    all_of(state, names.wire)
        .into_iter()
        .filter(|wire| {
            let Some(wiring) = audio.wires.get(wire) else { return false };
            (wiring.on_source && instance_of(state, *wire, names.source_instance) == Some(node) && &string_of(state, *wire, names.source_name) == pin)
                || (wiring.on_target && instance_of(state, *wire, names.target_instance) == Some(node) && &string_of(state, *wire, names.target_name) == pin)
        })
        .collect()
}
