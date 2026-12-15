//! VideoFrame:Play and Pause, and the events of its Playing, as Roblox documents them (the VideoFrame page of its API reference): Play
//! sets Playing to true and Pause to false, and Played or Paused fires, with the video's content ID, whether a method or a write of
//! Playing did it. No video is decoded here, so its TimePosition stands still and it never loops or ends: playing one says so.

use std::rc::Rc;

use mlua::prelude::*;

use super::{Behaviors, method};
use crate::{
    Engine, InstanceId, NameId,
    instance as core,
    lua::{Flow, convert, instance::set_property, none},
    value::{Str, Value},
};

#[derive(Clone, Copy)]
struct Names {
    playing: NameId,
    video: NameId,
    played: NameId,
    paused: NameId,
}

fn set_playing(lua: &Lua, engine: &Engine, names: Names, id: InstanceId, on: bool) -> Result<(), Flow> {
    let (before, video) = {
        let state = engine.state.borrow();
        let before = matches!(state.dom.raw_get(id, names.playing), Some(Value::Bool(true)));
        let video = match state.dom.raw_get(id, names.video) {
            Some(Value::String(video)) => video.clone(),
            _ => Str::default(),
        };
        (before, video)
    };
    if before == on {
        return Ok(());
    }
    if on && !video.as_bytes().is_empty() {
        engine.missing(lua, "VideoFrame", "Playing (the video's progress, DidLoop and Ended)")?;
    }
    set_property(engine, id, names.playing, Value::Bool(on));
    core::fire_event(&mut engine.state.borrow_mut(), id, if on { names.played } else { names.paused }, vec![Value::String(video)]);
    Ok(())
}

pub fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let reflection = &engine.reflection;
    let n = |name: &str| reflection.name_id(name);
    let (Some(class), Some(playing), Some(video), Some(played), Some(paused)) =
        (reflection.class_id("VideoFrame"), n("Playing"), n("Video"), n("Played"), n("Paused"))
    else {
        return;
    };
    let names = Names { playing, video, played, paused };
    for (member, on) in [("Play", true), ("Pause", false)] {
        if let Some(name) = n(member) {
            behaviors.add_method(class, name, method(move |lua, engine, id, _| {
                set_playing(lua, engine, names, id, on)?;
                Ok(none())
            }));
        }
    }
    behaviors.add_setter(class, playing, Rc::new(move |lua, engine, id, value| {
        let class = engine.state.borrow().dom.at(id).class;
        let Some(info) = engine.reflection.class_property(class, playing).cloned() else { return Ok(()) };
        if let Value::Bool(on) = convert::coerce(lua, engine, &info, &value)? {
            set_playing(lua, engine, names, id, on)?;
        }
        Ok(())
    }));
}
