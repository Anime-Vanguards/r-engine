//! What a loopback client's scripts do to its copies of the server's Sounds: the server's Sound does it too, and so does every other
//! client's copy. The calls' events, `Playing` and `TimePosition` go there, in the order they come, and nothing else (`Volume` and
//! `PlaybackSpeed` stay the client's own); the server hears no `Changed` for `TimePosition`, the other clients do. Not with
//! `SoundService.RespectFilteringEnabled` on, at the server or at that client. A copy out of the client's DataModel, destroyed or not,
//! sends only the events, also those it doesn't fire itself for having no parent. Each side plays and ends a Sound on its own clock,
//! the client's natural end a step or two later than on the server (sound.rs `hold_of`).
//! The client gets nothing back: when the writes of both cross, the server ends with the client's value and the client with the server's.
//! In one frame they cross with a latency of 2 or more, and with 1 too where the server's comes from a call that the client made before its
//! own write; otherwise with 1 the side whose scripts run first in the frame has its write there before the other's run (the client with one
//! client and `--studio true`, otherwise the server), and both end with the other's. (Studio 0.751, a
//! playing client and its server: tools/parity/probes/loopback/studio_client_sound.luau, studio_client_sound_loaded.luau,
//! studio_client_sound_players.luau, studio_client_sound_both.luau, studio_client_sound_loop.luau,
//! studio_client_sound_ends.luau, studio_client_sound_gaps.luau, studio_client_sound_crossing.luau; the other crossing writes in an
//! exploration.)

use super::*;
use crate::loopback::{bridge::{Bridge, Msg, SoundAct}, replicate::in_engine::Change as Logged};
use crate::playback::dom::flags;
use r_engine_kinds::loopback::{in_kinds::Side, replicate::in_kinds::{To, Told}};

/// A client's Sound had its `Playing` or `TimePosition` (`name`) written, by a script or a call.
#[doc(hidden)]
pub fn written(client: &Engine, state: &mut State, names: &Names, id: InstanceId, name: NameId) {
    if !state.ownership.writing_replica_property {
        tell(client, state, names, id, |state, alone| {
            (!alone).then(|| if name == names.playing { SoundAct::Playing(playing(state, names, id)) } else { SoundAct::TimePosition(stored_time_position(state, name, id)) })
        });
    }
}

/// A client's Sound had a call that fires `event`.
pub(super) fn called(client: &Engine, state: &mut State, names: &Names, id: InstanceId, event: NameId) {
    tell(client, state, names, id, |_, alone| Some(SoundAct::Event { name: event, alone }));
}

/// A client: its server hears of `act` (given whether the copy is out of the client's DataModel), if it has the Sound and nothing keeps
/// its clients from it.
fn tell(client: &Engine, state: &mut State, names: &Names, id: InstanceId, act: impl FnOnce(&State, bool) -> Option<SoundAct>) {
    let (Some(teller), Some(endpoint)) = (state.sounds.teller, client.loopback()) else { return };
    // (named by the server's id where the two are paired: the copy may be gone by the time this arrives)
    let mut theirs = endpoint.bridge.ids.borrow().to_server.get(id);
    // (one the client made of the place's snapshot is the server's too, which may not have made it yet: loopback/lazy.rs)
    if theirs.is_none() && !endpoint.lazy.borrow().origin.contains_key(&id) || kept_to_clients(client, state, names) {
        return;
    }
    let alone = !in_data_model(state, client.world().game, id);
    let Some(act) = act(state, alone) else { return };
    if theirs.is_none() {
        (teller.pair)(client, &endpoint, id);
        theirs = endpoint.bridge.ids.borrow().to_server.get(id);
    }
    endpoint.bridge.send(Side::Client, Msg::Sound { sound: id, theirs, act });
}

/// Whether SoundService.RespectFilteringEnabled is on: what a client plays stays there.
fn kept_to_clients(engine: &Engine, state: &mut State, names: &Names) -> bool {
    let Some((class, respects)) = names.respects else { return false };
    let service = state.sounds.service.filter(|&id| state.dom.get(id).is_some()).or_else(|| {
        state.dom.get(engine.world().game)?.children.iter().copied().find(|&child| state.dom.at(child).class == class)
    });
    state.sounds.service = service;
    service.is_some_and(|service| state.dom.boolean(service, respects) == Some(true))
}

/// A server: the client on `bridge` did `act` to its copy of `sound`. The other clients hear each act by itself, in the order they came,
/// so several writes in a frame are as many Changed there, and a seek past the end reaches them though the server's Sound ends of it in
/// this very frame; the author gets no echo. What the server itself wrote of it before this in the frame reaches them all with the
/// value it had then, the author too, which so ends with the server's unless it writes again after hearing it, while the others end with the
/// author's (recorded for one write, of `TimePosition` or of `Playing`, of a Sound without an asset in an OnServerInvoke:
/// studio_client_sound_crossing.luau); what it writes after this reaches them all behind it (loopback/replicate.rs `flush_log`).
#[doc(hidden)]
pub fn receive(server: &Engine, bridge: &Bridge, sound: InstanceId, act: SoundAct) {
    let (Some((player, _)), Some(endpoint)) = (bridge.player.get(), server.loopback()) else { return };
    let mut state = server.state.borrow_mut();
    let state = &mut *state;
    let Some(names) = names(state) else { return };
    let there = flags::SENT | flags::REPLICATED;
    if state.dom.get(sound).is_none_or(|instance| instance.class != names.sound || instance.flags & (there | flags::DESTROYED) != there) || kept_to_clients(server, state, &names) {
        return;
    }
    // (a client may keep a copy of one that went out of its view, by itself or with what holds it)
    {
        let hidden = endpoint.hidden.borrow();
        if std::iter::successors(Some(sound), |&at| state.dom.parent_of(at)).any(|at| hidden.is_hidden_for(at, bridge.bit.get())) {
            return;
        }
    }
    let others = endpoint.links.borrow().iter().any(|link| !std::ptr::eq(&**link, bridge) && !link.left.get());
    let forward = |state: &mut State, message: Msg| {
        if others && let Some(log) = state.loopback_log.as_mut() {
            log.push(Logged::Message(message, To::Others(player)));
        }
    };
    let (name, value) = match act {
        SoundAct::Event { name, alone } => {
            replicated_event(server, state, sound, name, alone);
            if others || core::has_event_handlers(state, sound, name) {
                let args = vec![Value::String(sound_id(state, &names, sound))];
                forward(state, Msg::Fire { id: sound, name, values: args.clone(), alone });
                core::fire_event(state, sound, name, args);
            }
            return;
        }
        SoundAct::Playing(on) => (names.playing, Value::Bool(on)),
        SoundAct::TimePosition(at) => (names.time_position, Value::Number(at)),
    };
    // (its Play starts one at rest as a Play. One it stops isn't at rest for the rest of the frame, as a server's is for its clients
    // ([`Sounds::rested`]): a client's calls come one by one, and a Play may follow)
    if matches!(act, SoundAct::Playing(true)) {
        replicated_playing(&mut state.sounds, sound, true);
    }
    let hooks = server.hooks.borrow();
    // (not in the frame's log of the server's own writes, which reach every client as the last of them, this one too; those before
    // this write with what they left: Studio 0.751, tools/parity/probes/loopback/studio_client_sound_crossing.luau)
    let mut log = state.loopback_log.take();
    if let Some(log) = log.as_mut().filter(|log| log.has_props()) {
        let was = if name == names.playing { Value::Bool(playing(state, &names, sound)) }
            else { Value::Number(stored_time_position(state, name, sound)) };
        log.before(sound, name, was);
    }
    // (nor is it a seek of the server's own, for a recording: [`property_changed`])
    state.ownership.writing_replica_property = true;
    if name == names.time_position {
        replicated_seek(state, &server.reflection, sound, &value);
        core::raw_set_unsignalled(state, &server.reflection, &hooks, sound, name, value.clone());
    } else {
        core::raw_set(state, &server.reflection, &hooks, sound, name, value.clone());
    }
    state.ownership.writing_replica_property = false;
    state.loopback_log = log;
    forward(state, Msg::Prop { id: sound, name, value, told: Told::Changed });
}
