//! VideoFrames as Roblox documents them (the VideoFrame page of its API reference, ui/video-frames): Play sets Playing to true and
//! Pause to false, and Played or Paused fires, with the video's content ID, whether a method or a write of Playing did it. A video
//! whose file is on this machine ([`Options::local_file`](crate::Options::local_file): a `file://` URI or a path) loads while its
//! VideoFrame is in a ScreenGui, SurfaceGui or BillboardGui ("must be parented to" one "in order to be playable"): IsLoaded,
//! TimeLength and Resolution from its headers ([`crate::video_info`]), then Loaded. While Playing, its TimePosition moves on with the
//! engine's clock, from where a script's write put it; at its length it starts over and fires DidLoop where it is Looped, else it
//! stops and fires Ended.
//!
//! The documentation leaves these open, and they are r-engine's choice, as its Sounds do them: TimePosition moves without a Changed, reads 0
//! after the end, and no Paused fires there. Not modelled: which videos stand still past the two that can play at once, and the picture
//! and the sound (a host's). A video that is an asset ID isn't downloaded for this (it can be gigabytes): playing one says so.

use std::rc::Rc;

use mlua::prelude::*;
use rbx_dom_weak::types as dom;
use rustc_hash::FxHashMap;

use super::{Behaviors, in_data_model, method};
use crate::{
    ClassId, Engine, InstanceId, NameId, State,
    instance as core,
    lua::{Flow, convert, instance::set_property, none},
    scheduler::{IdleHook, Phase},
    value::{Str, Value},
    video_info::{self, VideoInfo},
};

/// The videos loaded now, and what each file a Video named holds (None: none on this machine)
#[derive(Default)]
pub struct Videos {
    loaded: FxHashMap<InstanceId, Loaded>,
    files: FxHashMap<Str, Option<VideoInfo>>,
}

struct Loaded {
    video: Str,
    length: f64,
    /// The clock at the last step its TimePosition took, or when it began to play
    at: f64,
}

#[derive(Clone, Copy)]
struct Names {
    class: ClassId,
    collector: ClassId,
    playing: NameId,
    video: NameId,
    looped: NameId,
    is_loaded: NameId,
    time_length: NameId,
    time_position: NameId,
    resolution: NameId,
    played: NameId,
    paused: NameId,
    loaded: NameId,
    did_loop: NameId,
    ended: NameId,
}

impl Names {
    fn new(engine: &Engine) -> Option<Names> {
        let reflection = &engine.reflection;
        let n = |name: &str| reflection.name_id(name);
        Some(Names {
            class: reflection.class_id("VideoFrame")?,
            collector: reflection.class_id("LayerCollector")?,
            playing: n("Playing")?,
            video: n("Video")?,
            looped: n("Looped")?,
            is_loaded: n("IsLoaded")?,
            time_length: n("TimeLength")?,
            time_position: n("TimePosition")?,
            resolution: n("Resolution")?,
            played: n("Played")?,
            paused: n("Paused")?,
            loaded: n("Loaded")?,
            did_loop: n("DidLoop")?,
            ended: n("Ended")?,
        })
    }

    fn video(&self, state: &State, id: InstanceId) -> Str {
        match state.dom.raw_get(id, self.video) {
            Some(Value::String(video)) => video.clone(),
            _ => Str::default(),
        }
    }

    fn on(&self, state: &State, id: InstanceId, name: NameId) -> bool {
        matches!(state.dom.raw_get(id, name), Some(Value::Bool(true)))
    }

    /// Whether `id` is in the DataModel with a ScreenGui, SurfaceGui or BillboardGui above it
    fn playable(&self, engine: &Engine, state: &State, id: InstanceId) -> bool {
        let mut at = state.dom.at(id).parent;
        while let Some(above) = at {
            let instance = state.dom.at(above);
            if engine.reflection.class(instance.class).is_a(self.collector) {
                return in_data_model(state, above);
            }
            at = instance.parent;
        }
        false
    }

    fn frames(&self, state: &State) -> Vec<InstanceId> {
        let Some(slots) = state.dom.tracked_slots(self.class) else { return Vec::new() };
        slots.iter().filter_map(|&slot| state.dom.id_at_slot(slot)).collect()
    }
}

fn set_playing(lua: &Lua, engine: &Engine, names: &Names, id: InstanceId, on: bool) -> Result<(), Flow> {
    let (before, video) = {
        let state = engine.state.borrow();
        (names.on(&state, id, names.playing), names.video(&state, id))
    };
    if before == on {
        return Ok(());
    }
    if on && !video.as_bytes().is_empty() && info_of(engine, &video).is_none() {
        engine.missing(lua, "VideoFrame", "Playing (the video's progress, DidLoop and Ended)")?;
    }
    set_property(engine, id, names.playing, Value::Bool(on));
    let mut state = engine.state.borrow_mut();
    let now = state.sched.now;
    if let Some(loaded) = state.videos.loaded.get_mut(&id) {
        loaded.at = now;
    }
    core::fire_event(&mut state, id, if on { names.played } else { names.paused }, vec![Value::String(video)]);
    Ok(())
}

/// What the file `video` names holds, read once an engine
fn info_of(engine: &Engine, video: &Str) -> Option<VideoInfo> {
    if let Some(known) = engine.state.borrow().videos.files.get(video) {
        return *known;
    }
    let info = engine.options.local_file(&String::from_utf8_lossy(video.as_bytes())).and_then(|file| video_info::of_file(&file).ok());
    engine.state.borrow_mut().videos.files.insert(video.clone(), info);
    info
}

fn set(engine: &Engine, id: InstanceId, values: [(NameId, Value); 3]) {
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    for (name, value) in values {
        core::raw_set(&mut state, &engine.reflection, &hooks, id, name, value);
    }
}

fn vector2(x: f32, y: f32) -> Value {
    Value::Vector2(dom::Vector2::new(x, y))
}

/// A frame of one VideoFrame: loads or unloads its video, or moves its playhead on
fn step(engine: &Engine, names: &Names, id: InstanceId) {
    let (video, playable, held, now) = {
        let state = engine.state.borrow();
        let held = state.videos.loaded.get(&id).map(|loaded| (loaded.video.clone(), loaded.length, loaded.at));
        (names.video(&state, id), names.playable(engine, &state, id), held, state.sched.now)
    };
    let wanted = playable && !video.as_bytes().is_empty();
    if let Some((_, length, at)) = held.as_ref().filter(|(held, ..)| wanted && *held == video) {
        let mut state = engine.state.borrow_mut();
        if let Some(loaded) = state.videos.loaded.get_mut(&id) {
            loaded.at = now;
        }
        if !names.on(&state, id, names.playing) || engine.options.edit_mode() {
            return;
        }
        let to = state.dom.number(id, names.time_position).unwrap_or(0.0) + (now - at);
        let ended = to >= *length;
        let looped = names.on(&state, id, names.looped);
        let place = if !ended { to } else if looped { to % length } else { 0.0 };
        core::raw_set_silent(&mut state, &engine.reflection, id, names.time_position, Value::Number(place));
        if !ended {
            return;
        }
        if looped {
            core::fire_event(&mut state, id, names.did_loop, vec![Value::String(video)]);
            return;
        }
        drop(state);
        set_property(engine, id, names.playing, Value::Bool(false));
        core::fire_event(&mut engine.state.borrow_mut(), id, names.ended, vec![Value::String(video)]);
        return;
    }
    if held.is_some() {
        engine.state.borrow_mut().videos.loaded.remove(&id);
        set(engine, id, [(names.is_loaded, Value::Bool(false)), (names.time_length, Value::Number(0.0)), (names.resolution, vector2(0.0, 0.0))]);
        core::raw_set_silent(&mut engine.state.borrow_mut(), &engine.reflection, id, names.time_position, Value::Number(0.0));
    }
    let Some(info) = wanted.then(|| info_of(engine, &video)).flatten() else { return };
    engine.state.borrow_mut().videos.loaded.insert(id, Loaded { video: video.clone(), length: info.seconds, at: now });
    set(engine, id, [
        (names.is_loaded, Value::Bool(true)),
        (names.time_length, Value::Number(info.seconds)),
        (names.resolution, vector2(info.width as f32, info.height as f32)),
    ]);
    core::fire_event(&mut engine.state.borrow_mut(), id, names.loaded, vec![Value::String(video)]);
}

/// Whether a frame has nothing to do for `id`
fn still(engine: &Engine, state: &State, names: &Names, id: InstanceId) -> bool {
    let video = names.video(state, id);
    let wanted = !video.as_bytes().is_empty() && names.playable(engine, state, id);
    match state.videos.loaded.get(&id) {
        Some(loaded) => wanted && loaded.video == video && (!names.on(state, id, names.playing) || engine.options.edit_mode()),
        None => !wanted || state.videos.files.get(&video).is_some_and(Option::is_none),
    }
}

pub fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let Some(names) = Names::new(engine) else { return };
    for (member, on) in [("Play", true), ("Pause", false)] {
        if let Some(name) = engine.reflection.name_id(member) {
            behaviors.add_method(names.class, name, method(move |lua, engine, id, _| {
                set_playing(lua, engine, &names, id, on)?;
                Ok(none())
            }));
        }
    }
    behaviors.add_setter(names.class, names.playing, Rc::new(move |lua, engine, id, value| {
        let class = engine.state.borrow().dom.at(id).class;
        let Some(info) = engine.reflection.class_property(class, names.playing).cloned() else { return Ok(()) };
        if let Value::Bool(on) = convert::coerce(lua, engine, &info, &value)? {
            set_playing(lua, engine, &names, id, on)?;
        }
        Ok(())
    }));
    // A script's write of Volume is held within 0 and 10, and of RollOffMinDistance or RollOffMaxDistance at 0 or more, neither held
    // against the other (the reference says Volume "can be set to a number between 0 and 100"; measured in two sim sessions alike,
    // r-interface's recording rui-gui-2/video-values/20261219T173650: 50, 100 and 1000 read 10, -1 reads 0; a distance of -5 reads 0,
    // 20,000 is kept, and a minimum of 50 with a maximum of 20 keeps both)
    for (member, top) in [("Volume", 10.0), ("RollOffMinDistance", f64::INFINITY), ("RollOffMaxDistance", f64::INFINITY)] {
        let Some(member) = engine.reflection.name_id(member) else { continue };
        behaviors.add_setter(names.class, member, Rc::new(move |lua, engine, id, value| {
            let class = engine.state.borrow().dom.at(id).class;
            let Some(info) = engine.reflection.class_property(class, member).cloned() else { return Ok(()) };
            let Value::Number(number) = convert::coerce(lua, engine, &info, &value)? else { return Ok(()) };
            let hooks = engine.hooks.borrow();
            let mut state = engine.state.borrow_mut();
            core::raw_set(&mut state, &engine.reflection, &hooks, id, member, Value::Number(number.clamp(0.0, top)));
            Ok(())
        }));
    }
    engine.hooks.borrow_mut().instance_freed.push(Box::new(|state: &mut State, id| {
        if !state.videos.loaded.is_empty() {
            state.videos.loaded.remove(&id);
        }
    }));
    let mut state = engine.state.borrow_mut();
    state.dom.count_of_class(names.class);
    state.sched.add_idle_hook(
        Phase::Heartbeat,
        Rc::new(move |_, engine, _| {
            let frames = names.frames(&engine.state.borrow());
            for id in frames {
                step(engine, &names, id);
            }
            Ok(())
        }),
        IdleHook {
            idle: Rc::new(move |engine| {
                let state = engine.state.borrow();
                names.frames(&state).into_iter().all(|id| still(engine, &state, &names, id))
            }),
            skipped: None,
        },
    );
}
