//! Asset lookup, playback commands and the sound step.

use super::*;

/// Reads the asset's length of a Sound in the DataModel that nothing asked of before: it has been loaded since before any script ran
/// ([`state_of`]). A file read or a download, once an id an engine, outside any state borrow. Any other Sound costs a look.
fn resolve(engine: &Engine, id: InstanceId) {
    let uri = {
        let state = engine.state.borrow();
        let Some(names) = state.sounds.names.as_deref() else { return };
        if state.sounds.kept.contains_key(&id) {
            return;
        }
        let Some(Value::String(uri)) = state.dom.at(id).stored(names.sound_id) else { return };
        if uri.as_bytes().is_empty() || state.sounds.lengths.contains_key(uri) || !in_data_model(&state, engine.world().game, id) {
            return;
        }
        uri.clone()
    };
    let _ = length_of(engine, &uri);
}

/// Sound:Play().
pub fn play(engine: &Rc<Engine>, id: InstanceId) -> Option<super::super::WorldEvent> {
    resolve(engine, id);
    let mut state = engine.state.borrow_mut();
    let names = names(&state)?;
    let state = &mut *state;
    refresh_load(state, &engine.reflection, &names, engine.world().game, id, Look::Asked);
    let was = playing(state, &names, id);
    if !was {
        fire(engine, state, &names, id, names.played);
    }
    // (TimePosition moves to the last one written, Changed when that changes it; a place before the playback region plays, and
    // reads, from the region's start: start_advancing. A client's Play() of a Sound at 0 with a region from 2 fires no Changed.)
    let start = state.sounds.kept.get(&id).map_or(0.0, |kept| kept.start);
    move_time_position(engine, state, &names, id, start);
    {
        // (a playing Sound starts again: heard as a Play of the playback it had; one not loaded yet is heard when it loads)
        let sounds = &mut state.sounds;
        let kept = sounds.kept.entry(id).or_default();
        (kept.loops, kept.pending_play) = (0, true);
        set_advancing(kept, &mut sounds.advancing_count, false);
    }
    set_playing(engine, state, &names, id, true);
    start_advancing(state, &names, id);
    Some(super::super::WorldEvent::SoundPlayed { sound: id, local: false })
}

/// Sound:Resume().
pub fn resume(engine: &Rc<Engine>, id: InstanceId) -> Option<super::super::WorldEvent> {
    {
        let state = engine.state.borrow();
        if playing(&state, names(&state)?.as_ref(), id) {
            return None;
        }
    }
    resolve(engine, id);
    let mut state = engine.state.borrow_mut();
    let names = names(&state)?;
    let state = &mut *state;
    refresh_load(state, &engine.reflection, &names, engine.world().game, id, Look::Asked);
    fire(engine, state, &names, id, names.resumed);
    set_playing(engine, state, &names, id, true);
    start_advancing(state, &names, id);
    Some(super::super::WorldEvent::SoundPlayed { sound: id, local: false })
}

/// The length of SoundId `uri`, read once an engine: an asset id's from `<id>.ogg` or `<id>.mp3` in an `--animations` folder, else
/// from the download cache, `<state dir>/sounds/<id>` (fetched into it as keyframes are, crate::playback::fetches::have: not `--offline`
/// beyond the worker's own cache); a `rbxasset://sounds/` file from the user's Studio install. None while a live engine
/// downloads it: the Sound loads at a later step.
#[doc(hidden)]
pub fn length_of(engine: &Engine, uri: &Str) -> Option<Result<f64, String>> {
    let cache = {
        let mut state = engine.state.borrow_mut();
        if let Some(known) = state.sounds.lengths.get(uri) {
            return Some(known.clone());
        }
        state.sounds.sounds_dir.get_or_insert_with(|| crate::playback::state_dir(&engine.options.repo).join("sounds")).clone()
    };
    let text = String::from_utf8_lossy(uri.as_bytes());
    let mut fetching = false;
    let found = (|| {
        let trimmed = text.trim_start();
        if trimmed.len() >= 11 && trimmed.as_bytes()[..11].eq_ignore_ascii_case(b"rbxasset://") {
            // (a client's character sounds' content, whose lengths a client reads: world/character_sounds.rs; Studio's others from the
            // user's own install)
            if let Some(seconds) = super::super::character_sounds::length(trimmed) {
                return Ok(seconds);
            }
            let file = asset_file(engine, uri).ok_or_else(|| "no Roblox Studio install here holds this file".to_string())?;
            return crate::playback::sound_length::of_file(&file).map(crate::playback::sound_length::Length::seconds);
        }
        let asset = crate::playback::content_id::asset(&text).ok_or_else(|| "not an asset id".to_string())?;
        if let Some(given) = crate::playback::fetches::given_file(engine, &asset.file_stem(), &["ogg", "mp3"]) {
            return crate::playback::sound_length::of_file(&given).map(crate::playback::sound_length::Length::seconds);
        }
        let cached = cache.join(asset.file_stem());
        let stamp = match crate::playback::files::stamp(&cached) {
            Some(stamp) if !stamp.directory && !crate::playback::fetches::live(engine) => stamp,
            _ => {
                let wanted = crate::playback::fetches::Wanted { uri: &text, asset, cached: &cached, cache: &cache, again: false, fresh: false };
                // (read on the thread that downloaded it: sound_length keeps it)
                let prepare = || Some(Box::new(|path: &std::path::Path| drop(crate::playback::sound_length::of_file(path))) as crate::playback::fetches::Prepare);
                if crate::playback::fetches::have(engine, &wanted, prepare)? == crate::playback::fetches::Have::Fetching {
                    fetching = true;
                    return Err(String::new());
                }
                crate::playback::files::stamp(&cached).filter(|stamp| !stamp.directory).ok_or_else(|| format!("{}: not found", cached.display()))?
            }
        };
        crate::playback::sound_length::of_file_stamped(&cached, stamp).map(crate::playback::sound_length::Length::seconds)
    })();
    if fetching {
        return None;
    }
    engine.state.borrow_mut().sounds.lengths.insert(uri.clone(), found.clone());
    Some(found)
}

/// The file of SoundId `uri` [`length_of`] reads, when it is on this machine: an `--animations` folder's `<id>.ogg` or `<id>.mp3`, else
/// the download cache's `<state dir>/sounds/<id>` (fetched by [`length_of`] as the sound loaded); `rbxasset://sounds/<file>` where the
/// user's own Studio install holds it (player_scripts.rs `install`), read in place
#[doc(hidden)]
pub fn asset_file(engine: &Engine, uri: &Str) -> Option<std::path::PathBuf> {
    const CONTENT_SOUNDS: &str = "rbxasset://sounds/";
    let text = String::from_utf8_lossy(uri.as_bytes());
    let trimmed = text.trim();
    if trimmed.get(..CONTENT_SOUNDS.len()).is_some_and(|start| start.eq_ignore_ascii_case(CONTENT_SOUNDS)) {
        let name = &trimmed[CONTENT_SOUNDS.len()..];
        // (a file of that folder itself, not a path out of it)
        if name.is_empty() || name.contains(['/', '\\', ':']) || name == ".." {
            return None;
        }
        let folder = crate::playback::player_scripts::install()?.join("content").join("sounds");
        // (no install has the Died sound's uuhhh.mp3: a client plays oof.ogg for it, whose length and PlaybackLoudness it reads)
        let other = name.eq_ignore_ascii_case("uuhhh.mp3").then(|| folder.join("oof.ogg"));
        return [Some(folder.join(name)), other].into_iter().flatten().find(|file| file.is_file());
    }
    let asset = crate::playback::content_id::asset(&text)?;
    if let Some(given) = crate::playback::fetches::given_file(engine, &asset.file_stem(), &["ogg", "mp3"]) {
        return Some(given);
    }
    let cache = engine.state.borrow_mut().sounds.sounds_dir.get_or_insert_with(|| crate::playback::state_dir(&engine.options.repo).join("sounds")).clone();
    let cached = cache.join(asset.file_stem());
    cached.is_file().then_some(cached)
}

/// The first step after the DataModel was made or a loopback client's copies came in ([`joined`]): each Sound in it that is Playing
/// and that nothing asked of (a mount's saved playing one, a join copy of a playing one) plays from its TimePosition from now, as a
/// 0.747 server and client play those from the place's load, before any script (S02 kit P1-P7, two sessions: in the Workspace, a
/// part, SoundService, ReplicatedStorage, a server's ServerStorage; from a saved TimePosition of 10; their natural ends and loops
/// fire Ended and DidLoop). Its length is read now (a file read or a download, once an id an engine). One in a lazily imported model
/// that is not made yet starts when it is first asked of. Nothing in an edit run (no playhead moves) or an engine with no Sound.
#[cold]
#[inline(never)]
fn sweep(engine: &Rc<Engine>) {
    let found: Vec<InstanceId> = {
        let mut state = engine.state.borrow_mut();
        state.sounds.swept = true;
        let Some(names) = state.sounds.names.clone() else { return };
        if state.sounds.edit || state.dom.count_of_class(names.sound) == 0 {
            return;
        }
        let state = &*state;
        let names = &*names;
        let Some(game) = state.collection.game else { return };
        let Some(slots) = state.dom.tracked_slots(names.sound) else { return };
        slots
            .iter()
            .filter_map(|&slot| state.dom.id_at_slot(slot))
            .filter(|&id| !state.sounds.kept.contains_key(&id) && playing(state, names, id) && has_sound_id(state, names, id) && in_data_model(state, game, id))
            .collect()
    };
    for id in found {
        resolve(engine, id);
        let mut state = engine.state.borrow_mut();
        let state = &mut *state;
        let Some(names) = names(state) else { return };
        if !state.sounds.kept.contains_key(&id) {
            refresh_load(state, &engine.reflection, &names, engine.world().game, id, Look::Asked);
        }
    }
}

/// A loopback client is about to take its server's messages of a frame, or a server one client's ([`Playback::delivery`]).
#[doc(hidden)]
pub fn receiving(engine: &Engine) {
    let sounds = &mut engine.state.borrow_mut().sounds;
    sounds.delivery = sounds.delivery.wrapping_add(1);
}

/// A loopback client has taken its server's messages of a frame, or a server one client's (loopback/mod.rs `receive_due`): the Sounds that
/// play on are heard anew where those ended their voice or started them over ([`replicated_event`]), as a Play after a Played, else as a
/// Resume. A Played that left its Sound playing on from where it was says nothing, and one whose Sound does not play once they are in
/// is over.
#[doc(hidden)]
pub fn hear_called(engine: &Engine) {
    let state = &mut *engine.state.borrow_mut();
    state.sounds.rested.clear();
    if state.sounds.called.is_empty() {
        return;
    }
    let Some(names) = names(state) else { return };
    let mut called = std::mem::take(&mut state.sounds.called);
    for copy in called.drain(..) {
        let playing = state.dom.get(copy).is_some() && playing(state, &names, copy);
        let Some(kept) = state.sounds.kept.get_mut(&copy) else { continue };
        let (anew, play) = (std::mem::take(&mut kept.anew), std::mem::take(&mut kept.replayed));
        (kept.sought, kept.to_play) = (false, false);
        if !kept.advancing {
            // (one whose new asset loads yet: its start is that Played's)
            kept.pending_play = playing && (kept.pending_play || play);
            continue;
        }
        if anew {
            report(state, copy, if play { Change::Play } else { Change::Resume });
        }
    }
    state.sounds.called = called;
}

/// The frame's sound step (services/mod.rs: at the frame's start, before PreAnimation): due loads complete, unloaded Sounds that
/// left the DataModel let go, playing ones end or go round. Whether it fired anything (the caller flushes then). Nothing to do
/// costs one look at an empty list.
#[doc(hidden)]
pub fn step(engine: &Rc<Engine>) -> bool {
    if !engine.state.borrow().sounds.swept {
        sweep(engine);
    }
    let mut state = engine.state.borrow_mut();
    if state.sounds.stepped.is_empty() {
        return false;
    }
    let Some(names) = names(&state) else { return false };
    let game = engine.world().game;
    let now = state.sched.time();
    let start_structure = state.dom.structure_version;
    let check_tree = state.sounds.checked_structure != start_structure;
    let mut listed = std::mem::take(&mut state.sounds.stepped);
    let mut fired = false;
    let mut write = 0usize;
    for read in 0..listed.len() {
        let id = listed[read];
        let keep = match step_one(&mut state, &engine.reflection, &names, game, now, check_tree, id, &mut fired) {
            StepOut::Keep => true,
            StepOut::Drop => false,
            StepOut::LoadDue(uri) => {
                drop(state);
                let keep = complete_load(engine, &names, &uri, now, id, &mut fired);
                state = engine.state.borrow_mut();
                keep
            }
        };
        if keep {
            listed[write] = id;
            write += 1;
        } else if let Some(kept) = state.sounds.kept.get_mut(&id) {
            kept.listed = false;
        }
    }
    listed.truncate(write);
    if state.dom.structure_version == start_structure {
        state.sounds.checked_structure = start_structure;
    }
    if !state.sounds.stepped.is_empty() {
        listed.append(&mut state.sounds.stepped);
    }
    state.sounds.stepped = listed;
    fired
}

/// Completes a due asset load outside the state borrow, then runs the playing step if the Sound is already Playing.
fn complete_load(engine: &Rc<Engine>, names: &Names, uri: &Str, now: f64, id: InstanceId, fired: &mut bool) -> bool {
    let reflection = &engine.reflection;
    // (the asset's length: a file read or a download, once an id an engine, outside any state borrow; one on its way keeps the
    // Sound due)
    let Some(found) = length_of(engine, uri) else { return true };
    *fired = true;
    let failure = {
        let mut state = engine.state.borrow_mut();
        let state = &mut *state;
        match found {
            Ok(length) => {
                let quiet = {
                    let kept = kept(state, id);
                    (kept.load, kept.window_valid) = (Load::Loaded(length), false);
                    std::mem::take(&mut kept.quiet)
                };
                hold(&mut state.sounds, id, uri);
                if !quiet {
                    loaded_now(state, reflection, names, id);
                }
                if !playing(state, names, id) {
                    return false;
                }
                start_advancing(state, names, id);
                let version = state.dom.at(id).version;
                let fresh = state.sounds.kept.get_mut(&id).is_some_and(|kept| std::mem::take(&mut kept.fresh));
                return matches!(step_loaded(state, reflection, names, now, id, version, length, fresh, fired), StepOut::Keep);
            }
            Err(why) => {
                let quiet = {
                    let kept = kept(state, id);
                    (kept.load, kept.window_valid) = (Load::Failed, false);
                    std::mem::take(&mut kept.quiet)
                };
                if !quiet {
                    core::fire_computed_changed(state, reflection, id, names.time_length);
                }
                state.sounds.warned.insert(uri.clone()).then_some(why)
            }
        }
    };
    if let Some(why) = failure {
        engine.output("error", format!("Failed to load sound {uri}: {why}"), None);
    }
    false
}

/// A Sound's load as a read finds it: one nothing asked of before is looked at now: in the DataModel, it has been loaded since before
/// any script could listen (its length read now; a 0.747 server's Sounds in the place read IsLoaded true from its first script on, a
/// client's from its first job: S02 kit P1-P8), else it loads when it comes in.
#[doc(hidden)]
pub fn state_of(engine: &Rc<Engine>, names: &Names, id: InstanceId) -> Option<Load> {
    resolve(engine, id);
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    if !state.sounds.kept.contains_key(&id) {
        refresh_load(state, &engine.reflection, names, engine.world().game, id, Look::Asked);
    }
    state.sounds.kept.get(&id).map(|kept| kept.load)
}
