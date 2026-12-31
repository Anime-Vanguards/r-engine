//! Live fetches (fetches.rs): no call on the engine's thread waits for a download, and a replay of a run gets its files at the
//! run's own frames.

#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::{
    path::Path,
    rc::Rc,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use crate::luau::prelude::*;

use crate::{
    Engine, Options,
    animation::{
        Loading, enable,
        tests::{run, write_sequence},
    },
    fetches::{self, Arrival, Mode, tests::{begin_for_test, take_all}},
    lua as engine_lua,
};

/// A play engine that downloads, with a state dir of its own
fn start(name: &str) -> (Lua, Rc<Engine>, crate::test_temp::Temp) {
    let repo = crate::test_temp::Temp::new(name);
    let engine = Engine::new(Options { mode: "play".into(), repo: repo.clone(), ..Options::default() }).expect("engine");
    enable(&engine, Loading { directories: Vec::new(), download: true });
    (Lua::new().expect("VM"), engine, repo)
}

/// Downloads that end only once the test lets them, and only when `together` of them run at once
#[derive(Default)]
struct Gate {
    state: Mutex<(usize, bool)>,
    changed: Condvar,
}

impl Gate {
    fn pass(&self, together: usize) -> Result<(), String> {
        let mut state = self.state.lock().unwrap();
        state.0 += 1;
        self.changed.notify_all();
        // (given up after 3,000 waits of 20 ms: a minute, and longer on a PC that holds every thread up)
        for _ in 0..3_000 {
            if state.0 >= together && state.1 {
                return Ok(());
            }
            state = self.changed.wait_timeout(state, Duration::from_millis(20)).unwrap().0;
        }
        Err("the downloads did not run at once".into())
    }

    fn open(&self) {
        self.state.lock().unwrap().1 = true;
        self.changed.notify_all();
    }
}

const FOUR: &str = r#"
    local Model, Animator = Rig()
    shared.Tracks = {}
    for Id = 1, 4 do
        local Animation = Instance.new("Animation")
        Animation.AnimationId = `rbxassetid://{Id}`
        local Track = Animator:LoadAnimation(Animation)
        assert(Track.Length == 0, "on its way")
        Track:Play()
        table.insert(shared.Tracks, Track)
    end
"#;

const ON_THEIR_WAY: &str = r#"for _, Track in shared.Tracks do assert(Track.Length == 0 and Track.IsPlaying and Track.TimePosition == 0, "still on its way") end"#;
const HERE: &str = r#"task.wait() task.wait() for _, Track in shared.Tracks do assert(near(Track.Length, 0.8) and Track.TimePosition > 0, "its clip is here " .. Track.Length) end"#;

fn files(names: &[String]) -> Vec<String> {
    let mut names = names.to_vec();
    names.sort();
    names
}

/// Four LoadAnimations in one handler returned one after another, each after its own download (849 ms on one frame of a played
/// window). Here they return while every download is held, all four download at once, and the clips come when the host takes them.
#[test]
fn animations_download_together_beside_the_frames() {
    let (lua, engine, _repo) = start("animations");
    let gate = Arc::new(Gate::default());
    let held = gate.clone();
    begin_for_test(&engine, Mode::Live, move |_, path| {
        held.pass(4)?;
        write_sequence(path);
        Ok(())
    });
    engine_lua::start(&lua, &engine).expect("start");
    // (past the 0.45 s a client's first fetch takes)
    run(&lua, &engine, FOUR, 0.6);
    assert_eq!(files(&fetches::asked(&engine)), ["animations/1.rbxm", "animations/2.rbxm", "animations/3.rbxm", "animations/4.rbxm"]);
    assert!(fetches::take(&engine).is_empty(), "nothing is here yet");
    gate.open();
    let arrived = take_all(&engine, 4);
    assert!(arrived.iter().all(|arrival| arrival.error.is_none()), "{arrived:?}");
    run(&lua, &engine, HERE, 0.8);
    assert!(fetches::asked(&engine).is_empty() && fetches::take(&engine).is_empty());
}

/// A replay asks where its run asked and gets where the run got, though its cache holds every file from the start; a file the run
/// had is there at once, and an arrival the run logged that nothing here asked for is said.
#[test]
fn a_replay_gets_its_files_where_the_run_did() {
    let (lua, engine, repo) = start("replay");
    let cache = crate::state_dir(&repo).join("animations");
    std::fs::create_dir_all(&cache).unwrap();
    for id in 1..=5 {
        write_sequence(&cache.join(format!("{id}.rbxm")));
    }
    let asked: Vec<String> = (1..=4).map(|id| format!("animations/{id}.rbxm")).collect();
    begin_for_test(&engine, Mode::Replay(asked.clone()), |uri, _| panic!("{uri} is in the cache"));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, FOUR, 0.6);
    assert_eq!(files(&fetches::asked(&engine)), asked);
    run(&lua, &engine, ON_THEIR_WAY, 0.7);
    let arrivals: Vec<Arrival> = asked.iter().map(|file| Arrival { file: file.clone(), error: None }).collect();
    fetches::give(&engine, &arrivals).expect("the run's arrivals");
    run(&lua, &engine, HERE, 0.9);
    run(
        &lua,
        &engine,
        r#"
        local Model, Animator = Rig()
        local Animation = Instance.new("Animation")
        Animation.AnimationId = "rbxassetid://5"
        local Track = Animator:LoadAnimation(Animation)
        task.wait(0.5)
        assert(near(Track.Length, 0.8), "the run had this one")
        "#,
        1.6,
    );
    assert!(fetches::asked(&engine).is_empty());
    let stray = Arrival { file: "animations/9.rbxm".into(), error: None };
    assert!(fetches::give(&engine, &[stray]).is_err_and(|error| error.contains("animations/9.rbxm")));
}

/// A download that fails: its tracks play without keyframes and the id is warned about once, as with a download at the call; the
/// next LoadAnimation tries it again. A replay fails where the run did, though it could have the file.
#[test]
fn a_failed_download_is_tried_again() {
    let source = r#"
        local Model, Animator = Rig()
        shared.Again = function()
            local Animation = Instance.new("Animation")
            Animation.AnimationId = "rbxassetid://8"
            shared.Track = Animator:LoadAnimation(Animation)
            shared.Track:Play()
        end
        shared.Again()
    "#;
    for replay in [false, true] {
        let (lua, engine, _repo) = start(if replay { "failed-replay" } else { "failed" });
        let tries = AtomicUsize::new(0);
        let mode = if replay { Mode::Replay(vec!["animations/8.rbxm".into()]) } else { Mode::Live };
        begin_for_test(&engine, mode, move |_, path| {
            if !replay && tries.fetch_add(1, Ordering::Relaxed) == 0 {
                return Err("no such asset".into());
            }
            write_sequence(path);
            Ok(())
        });
        engine_lua::start(&lua, &engine).expect("start");
        run(&lua, &engine, source, 0.1);
        let failed = Arrival { file: "animations/8.rbxm".into(), error: Some("no such asset".into()) };
        if replay {
            fetches::give(&engine, std::slice::from_ref(&failed)).unwrap();
        } else {
            assert_eq!(take_all(&engine, 1), [failed]);
        }
        let lines = run(&lua, &engine, "assert(shared.Track.Length == 0) shared.Again()", 0.2);
        assert_eq!(lines.iter().filter(|line| line.contains("Failed to load animation rbxassetid://8: no such asset")).count(), 1, "{lines:?}");
        assert_eq!(fetches::asked(&engine), ["animations/8.rbxm", "animations/8.rbxm"]);
        if replay {
            fetches::give(&engine, &[Arrival { file: "animations/8.rbxm".into(), error: None }]).unwrap();
        } else {
            take_all(&engine, 1);
        }
        run(&lua, &engine, r#"task.wait(0.5) assert(near(shared.Track.Length, 0.8), "the second try")"#, 1.0);
    }
}

#[test]
fn disabling_the_first_requesting_script_leaves_the_other_readers_running() {
    let (lua, engine, _repo) = start("provider-scripts");
    begin_for_test(&engine, Mode::Live, |_, path| {
        write_sequence(path);
        Ok(())
    });
    engine_lua::start(&lua, &engine).expect("start");
    engine_lua::instance::install_test_source_access(&lua, &engine);
    run(&lua, &engine, r#"
        local Gui = game.Players.LocalPlayer.PlayerGui
        local function start(Name, Body)
            local Item = Instance.new("LocalScript")
            Item.Name = Name
            __setSource(Item, Body)
            Item.Parent = Gui
            return Item
        end
        local First = start("FirstRequest", [[
            local Uri = "rbxassetid://736"
            task.spawn(function()
                shared.StoppedSequence = game:GetService("KeyframeSequenceProvider"):GetKeyframeSequenceAsync(Uri)
            end)
            shared.StoppedClip = game:GetService("AnimationClipProvider"):GetAnimationClipAsync(Uri)
        ]])
        task.wait() task.wait()
        start("OtherRequest", [[
            local Uri = "rbxassetid://736"
            shared.Early = game:GetService("KeyframeSequenceProvider"):GetKeyframeSequenceAsync(Uri)
            shared.OtherClip = game:GetService("AnimationClipProvider"):GetAnimationClipAsync(Uri)
        ]])
        task.wait() task.wait()
        assert(shared.Early and #shared.Early:GetChildren() == 0 and not shared.OtherClip)
        First.Enabled = false
        task.wait()
    "#, 0.3);
    assert_eq!(files(&fetches::asked(&engine)), ["animations/736.rbxm"]);
    take_all(&engine, 1);
    let output = run(&lua, &engine, r#"
        task.wait(0.1)
        assert(not shared.StoppedSequence and not shared.StoppedClip)
        assert(shared.OtherClip and #shared.OtherClip:GetChildren() == 2, "second clip")
        assert(#shared.Early:GetChildren() == 2, "remaining sequence")
        assert(game.ContentProvider.RequestQueueSize == 0)
    "#, 0.9);
    assert!(!output.iter().any(|entry| entry.starts_with("error:")), "{output:?}");
}

/// Both spellings share a download and the status of the canonical id. A query
/// suffix does not start a second request or keep the queue nonempty.
#[test]
fn provider_readers_only_resume_at_their_original_wait() {
    let (lua, engine, _repo) = start("provider-reassigned");
    begin_for_test(&engine, Mode::Live, |_, path| {
        write_sequence(path);
        Ok(())
    });
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Clips = game:GetService("AnimationClipProvider")
        local function read() return Clips:GetAnimationClipAsync("rbxassetid://738") end
        local First = task.spawn(function()
            pcall(read)
            shared.First = true
        end)
        task.delay(10, First)
        local Other = task.spawn(function()
            pcall(read)
            shared.Resumed = true
            coroutine.yield()
            shared.Twice = true
        end)
        assert(coroutine.resume(Other))
        assert(shared.Resumed)
        task.spawn(function() shared.Last = read() end)
    "#, 0.1);
    assert_eq!(files(&fetches::asked(&engine)), ["animations/738.rbxm"]);
    take_all(&engine, 1);
    run(&lua, &engine, r#"
        task.wait(0.1)
        assert(shared.Last and shared.Last:IsA("KeyframeSequence"), "last clip reader did not resume")
        assert(not shared.First and not shared.Twice, "an earlier wait was resumed")
        assert(game.ContentProvider.RequestQueueSize == 0)
    "#, 0.6);
}

#[test]
fn resuming_a_mesh_waiter_does_not_resume_its_next_yield() {
    let (lua, engine, _repo) = start("mesh-reassigned");
    begin_for_test(&engine, Mode::Live, |_, _| Err("no mesh".into()));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Mesh = Instance.new("SpecialMesh")
        Mesh.MeshId = "rbxassetid://739"
        local Caller = task.spawn(function()
            game.ContentProvider:PreloadAsync({ Mesh }, function() shared.Callback = true end)
            shared.Resumed = true
            coroutine.yield()
            shared.Twice = true
        end)
        assert(coroutine.resume(Caller))
        assert(shared.Resumed)
    "#, 0.1);
    take_all(&engine, 1);
    run(&lua, &engine, r#"
        task.wait(0.1)
        assert(shared.Callback and not shared.Twice, "mesh delivery resumed another wait")
        assert(game.ContentProvider.RequestQueueSize == 0)
    "#, 0.6);
}

/// A warm animation cache must not swallow a recorded arrival under content/.
#[test]
fn a_direct_preload_replays_even_with_the_animation_on_disk() {
    let (lua, engine, repo) = start("direct-replay-animation");
    let state = crate::state_dir(&repo);
    for kind in ["animations", "content"] {
        std::fs::create_dir_all(state.join(kind)).unwrap();
    }
    write_sequence(&state.join("animations/757.rbxm"));
    write_sequence(&state.join("content/757"));
    let file = "content/757".to_string();
    begin_for_test(&engine, Mode::Replay(vec![file.clone()]), |uri, _| panic!("unexpected download {uri}"));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        task.spawn(function()
            game.ContentProvider:PreloadAsync({ "rbxassetid://757" }, function(_, Status)
                shared.Direct = Status.Name
            end)
        end)
    "#, 0.1);
    assert_eq!(files(&fetches::asked(&engine)), std::slice::from_ref(&file));
    fetches::give(&engine, &[Arrival { file, error: Some("not present".into()) }]).unwrap();
    run(&lua, &engine, "task.wait() task.wait() assert(shared.Direct == 'Failure')", 0.5);
}

/// The animation parser accepts a suffix that isn't a valid bare asset.
#[test]
fn a_direct_query_cannot_see_a_later_replay_animation() {
    let (lua, engine, repo) = start("direct-replay-query");
    let file = "animations/795.rbxm".to_string();
    let cache = crate::state_dir(&repo).join(&file);
    std::fs::create_dir_all(cache.parent().unwrap()).unwrap();
    write_sequence(&cache);
    begin_for_test(&engine, Mode::Replay(vec![file.clone()]), |uri, _| panic!("unexpected download {uri}"));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        task.spawn(function()
            game.ContentProvider:PreloadAsync({ "rbxassetid://795?version=1" }, function(_, Status)
                shared.Query = Status.Name
            end)
        end)
    "#, 0.1);
    assert!(fetches::asked(&engine).is_empty(), "the animation was not requested yet");
    run(&lua, &engine, r#"
        assert(shared.Query == "Failure", "query reported " .. tostring(shared.Query))
        local Anim = Instance.new("Animation")
        Anim.AnimationId = "rbxassetid://795"
        task.spawn(function()
            game.ContentProvider:PreloadAsync({ Anim }, function(_, Status)
                shared.Animation = Status.Name
            end)
        end)
    "#, 0.2);
    assert_eq!(files(&fetches::asked(&engine)), std::slice::from_ref(&file));
    fetches::give(&engine, &[Arrival { file, error: None }]).unwrap();
    // A first clip can take 0.45 s of game time even after its bytes arrive.
    run(&lua, &engine, "task.wait(0.6) assert(shared.Animation == 'Success', 'clip reported ' .. tostring(shared.Animation))", 1.0);
}

#[test]
fn a_warm_direct_preload_keeps_its_submitted_items() {
    let (lua, engine, repo) = start("direct-warm-items");
    let cache = crate::state_dir(&repo).join("content");
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::write(cache.join("798"), b"content").unwrap();
    begin_for_test(&engine, Mode::Replay(vec![]), |uri, _| panic!("unexpected download {uri}"));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Id = "rbxassetid://798"
        -- Studio 0.751 submitted both ids without consulting the list's __iter
        -- or __index, even if the script cleared it before the callbacks ran.
        local Reads = 0
        local Items = setmetatable({ Id, Id }, {
            __iter = function(self) Reads += 1 return next, self end,
            __index = function() Reads += 1 end,
        })
        local Calls = {}
        task.spawn(function()
            game.ContentProvider:PreloadAsync(Items, function(Uri, Status)
                table.insert(Calls, Uri .. ":" .. Status.Name)
            end)
        end)
        table.clear(Items)
        task.wait(0.1)
        assert(#Calls == 2 and Calls[1] == Id .. ":Success" and Calls[2] == Calls[1], table.concat(Calls, ","))
        assert(Reads == 0, "preload consulted the metatable " .. Reads .. " times")
    "#, 0.4);
    assert!(fetches::asked(&engine).is_empty());
}

/// A host may finish a second transfer before the first callback gets a turn.
/// The old callback still reports Failure, but cannot end the retry's wait.
#[test]
fn a_synchronous_animation_retry_keeps_its_queue_entry_until_arrival() {
    for retry in ["Preload", "Track", "Clip", "Sequence"] {
        let (lua, engine, _repo) = start("animation-sync-retry");
        let downloads = Arc::new(AtomicUsize::new(0));
        let calls = downloads.clone();
        engine.set_asset_download(Arc::new(move |_, path| {
            if calls.fetch_add(1, Ordering::SeqCst) == 0 { return Err("unavailable".into()) }
            write_sequence(path);
            Ok(())
        }));
        engine_lua::start(&lua, &engine).expect("start");
        run(&lua, &engine, &r#"
            local Retry = "RETRY_KIND"
            local CP = game.ContentProvider
            local Anim = Instance.new("Animation")
            Anim.AnimationId = "rbxassetid://786"
            local Id = Anim.AnimationId
            local First, Second, Track
            local Signal = {}
            CP:GetAssetFetchStatusChangedSignal(Id):Connect(function(Status)
                table.insert(Signal, Status.Name)
            end)
            task.spawn(function()
                CP:PreloadAsync({ Anim }, function(_, Status) First = Status.Name end)
            end)
            task.spawn(function()
                if Retry == "Track" then
                    local Model, Animator = Rig()
                    Track = Animator:LoadAnimation(Anim)
                elseif Retry == "Clip" then
                    Second = game:GetService("AnimationClipProvider"):GetAnimationClipAsync(Id)
                elseif Retry == "Sequence" then
                    Second = game:GetService("KeyframeSequenceProvider"):GetKeyframeSequenceAsync(Id)
                else
                    CP:PreloadAsync({ Anim }, function(_, Status) Second = Status.Name end)
                end
            end)
            task.wait() task.wait()
            assert(First == "Failure", Retry .. " first caller lost its own failure")
            if Retry == "Preload" or Retry == "Track" then
                assert(not Second and (Retry ~= "Track" or Track.Length == 0), Retry)
                assert(CP:GetAssetFetchStatus(Id).Name == "Loading", Retry .. " first failure cleared retry")
                assert(CP.RequestQueueSize == 1, Retry)
                task.wait(0.7)
                if Track then assert(near(Track.Length, 0.8), Retry) else assert(Second == "Success", Retry) end
            else
                assert(Second and #Second:GetChildren() > 0, Retry)
            end
            assert(CP:GetAssetFetchStatus(Id).Name == "Success" and CP.RequestQueueSize == 0, Retry)
            assert(table.concat(Signal, ",") == "Loading,Success", Retry .. ": " .. table.concat(Signal, ","))
        "#.replace("RETRY_KIND", retry), 1.0);
        assert_eq!(downloads.load(Ordering::SeqCst), 2, "{retry}");
    }
}

/// A preload does not deliver any callbacks until its last file arrives. The
/// first file can already have failed and been requested again in the meantime.
#[test]
fn a_slow_preload_cannot_finish_another_download_of_the_first_animation() {
    let (lua, engine, repo) = start("animation-slow-preload");
    let cache = crate::state_dir(&repo).join("animations");
    std::fs::create_dir_all(&cache).unwrap();
    write_sequence(&cache.join("771.rbxm"));
    write_sequence(&cache.join("772.rbxm"));
    let first = "animations/771.rbxm".to_string();
    let last = "animations/772.rbxm".to_string();
    let expected = vec![first.clone(), last.clone()];
    let downloads = Arc::new(AtomicUsize::new(0));
    let calls = downloads.clone();
    begin_for_test(&engine, Mode::Replay(expected.clone()), move |_, _| {
        calls.fetch_add(1, Ordering::SeqCst);
        Err("unexpected download".into())
    });
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local A, B = Instance.new("Animation"), Instance.new("Animation")
        A.AnimationId, B.AnimationId = "rbxassetid://771", "rbxassetid://772"
        shared.Id = A.AnimationId
        shared.Replies = {}
        task.spawn(function()
            game.ContentProvider:PreloadAsync({ A, B }, function(Id, Final)
                shared.Replies[Id] = Final.Name
            end)
        end)
    "#, 0.1);
    assert_eq!(files(&fetches::asked(&engine)), expected);
    fetches::give(&engine, &[Arrival { file: first.clone(), error: Some("no file".into()) }]).unwrap();
    run(&lua, &engine, r#"
        task.spawn(function()
            shared.Clip = game:GetService("AnimationClipProvider"):GetAnimationClipAsync(shared.Id)
        end)
        assert(not next(shared.Replies))
    "#, 0.25);
    assert_eq!(fetches::asked(&engine), std::slice::from_ref(&first));
    fetches::give(&engine, &[Arrival { file: last, error: Some("no file".into()) }]).unwrap();
    run(&lua, &engine, r#"
        task.wait() task.wait()
        assert(shared.Replies[shared.Id] == "Failure" and shared.Replies["rbxassetid://772"] == "Failure")
        assert(game.ContentProvider:GetAssetFetchStatus(shared.Id).Name == "Loading", "old batch cleared new download")
        assert(game.ContentProvider.RequestQueueSize == 1 and not shared.Clip)
    "#, 0.5);
    fetches::give(&engine, &[Arrival { file: first, error: None }]).unwrap();
    run(&lua, &engine, r#"
        task.wait() task.wait()
        assert(shared.Clip and #shared.Clip:GetChildren() > 0)
        assert(game.ContentProvider:GetAssetFetchStatus(shared.Id).Name == "Success")
        assert(game.ContentProvider.RequestQueueSize == 0)
    "#, 0.9);
    assert_eq!(downloads.load(Ordering::SeqCst), 0);
}

/// One of two callers can start its next request while the original response is
/// still being relayed to the other. The new request must stay in the queue.
#[test]
fn overlapping_provider_failure_cannot_finish_a_new_request() {
    for first in ["sequence", "clip"] {
        retry_after_first_reply(first);
    }
}

fn retry_after_first_reply(first: &str) {
    let (lua, engine, repo) = start("provider-overlap");
    let cache = crate::state_dir(&repo).join("animations");
    std::fs::create_dir_all(&cache).unwrap();
    write_sequence(&cache.join("760.rbxm"));
    let file = "animations/760.rbxm".to_string();
    begin_for_test(&engine, Mode::Replay(vec![file.clone()]), |uri, _| panic!("unexpected download {uri}"));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, &r#"
        shared.Id = "rbxassetid://760"
        local Clips = game:GetService("AnimationClipProvider")
        local First = "FIRST"
        local function Clip()
            shared.Clip = pcall(Clips.GetAnimationClipAsync, Clips, shared.Id)
            if First == "clip" then
                shared.Retry = Clips:GetAnimationClipAsync(shared.Id)
            else
                shared.Joined = Clips:GetAnimationClipAsync(shared.Id)
            end
        end
        local function Sequence()
            shared.Sequence = pcall(Provider.GetKeyframeSequenceAsync, Provider, shared.Id)
            if First == "sequence" then shared.Retry = Clips:GetAnimationClipAsync(shared.Id) end
        end
        if First == "clip" then
            task.spawn(Clip) task.spawn(Sequence)
        else
            task.spawn(Sequence) task.spawn(Clip)
        end
    "#.replace("FIRST", first), 0.1);
    assert_eq!(fetches::asked(&engine), std::slice::from_ref(&file));
    fetches::give(&engine, &[Arrival { file: file.clone(), error: Some("no file".into()) }]).unwrap();
    run(&lua, &engine, r#"
        task.wait() task.wait()
        assert(shared.Clip == false and shared.Sequence == false and not shared.Retry, "expected two original failures")
        assert(game.ContentProvider:GetAssetFetchStatus(shared.Id).Name == "Loading", "stale failure replaced the retry")
        assert(game.ContentProvider.RequestQueueSize == 1)
    "#, 0.4);
    assert_eq!(fetches::asked(&engine), std::slice::from_ref(&file), "no retry after {first}");
    fetches::give(&engine, &[Arrival { file, error: None }]).unwrap();
    run(&lua, &engine, &r#"
        task.wait() task.wait()
        assert(shared.Retry and #shared.Retry:GetChildren() > 0)
        if "FIRST" == "sequence" then assert(shared.Joined == shared.Retry, "two different retries") end
        assert(game.ContentProvider:GetAssetFetchStatus(shared.Id).Name == "Success")
        assert(game.ContentProvider.RequestQueueSize == 0)
    "#.replace("FIRST", first), 0.8);
}

/// Deliver a retry before the getters or the Animation preload polls the first response.
#[test]
fn provider_readers_keep_the_failure_when_a_track_retries() {
    let (lua, engine, repo) = start("provider-retry");
    let cache = crate::state_dir(&repo).join("animations");
    std::fs::create_dir_all(&cache).unwrap();
    write_sequence(&cache.join("758.rbxm"));
    let file = "animations/758.rbxm".to_string();
    begin_for_test(&engine, Mode::Replay(vec![file.clone()]), |uri, _| panic!("unexpected download {uri}"));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        shared.Id = "rbxassetid://758"
        shared.Misses = 0
        game:GetService("LogService").MessageOut:Connect(function(Line)
            if Line == "ContentId: " .. shared.Id .. " failed due to: Request asset was not found" then
                shared.Misses += 1
            end
        end)
        local Clips = game:GetService("AnimationClipProvider")
        task.spawn(function() shared.First = pcall(Provider.GetKeyframeSequenceAsync, Provider, shared.Id) end)
        task.spawn(function() shared.Second = pcall(Clips.GetAnimationClipAsync, Clips, shared.Id) end)
        shared.Partial = Provider:GetKeyframeSequenceAsync(shared.Id)
        task.spawn(function()
            local Asset = Instance.new("Animation")
            Asset.AnimationId = shared.Id
            game.ContentProvider:PreloadAsync({ Asset }, function(_, Result)
                shared.Preloaded = Result.Name
            end)
        end)
    "#, 0.1);
    assert_eq!(files(&fetches::asked(&engine)), std::slice::from_ref(&file));
    fetches::give(&engine, &[Arrival { file: file.clone(), error: Some("rbxassetid://758: Request asset was not found".into()) }]).unwrap();
    assert!(crate::animation::source::fetching(&engine, "rbxassetid://758", true));
    assert_eq!(files(&fetches::asked(&engine)), std::slice::from_ref(&file));
    fetches::give(&engine, &[Arrival { file, error: None }]).unwrap();
    run(&lua, &engine, r#"
        task.wait(0.6)
        assert(shared.First == false and shared.Second == false, "original responses changed")
        assert(shared.Preloaded == "Failure", "preload reported " .. tostring(shared.Preloaded))
        assert(shared.Misses == 2, "wrong delivery message count")
        assert(#shared.Partial:GetChildren() == 0, "a later request filled a failed root")
        local Clip = game:GetService("AnimationClipProvider"):GetAnimationClipAsync(shared.Id)
        assert(Clip and #Clip:GetChildren() > 0)
    "#, 1.0);
}

#[test]
fn provider_rejects_bad_ids_before_trying_to_yield_but_dispatches_zero() {
    let (lua, engine, _repo) = start("provider-validation");
    begin_for_test(&engine, Mode::Live, |uri, _| panic!("unexpected download {uri}"));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Clips = game:GetService("AnimationClipProvider")
        local CP = game.ContentProvider
        table.sort({ 2, 1 }, function(A, B)
            local function Check(Service, Method)
                for _, Id in { "", "wrong", "rbxassetid://wrong", "rbxasset://fonts/parity-missing-animation.rbxmx" } do
                    local Ok, Message = pcall(Method, Service, Id)
                    assert(not Ok and string.find(Message, "Invalid animation id", 1, true), tostring(Message))
                end
                for _, Id in { "rbxassetid://0", "rbxassetid://" } do
                    local Ok, Message = pcall(Method, Service, Id)
                    assert(not Ok and string.find(Message, "thread is not yieldable", 1, true))
                end
            end
            Check(Provider, Provider.GetKeyframeSequenceAsync)
            Check(Clips, Clips.GetAnimationClipAsync)
            return A < B
        end)
        assert(CP:GetAssetFetchStatus("rbxassetid://0").Name == "Loading")
        assert(CP:GetAssetFetchStatus("rbxassetid://").Name == "None")
        task.wait(0.1)
        assert(CP:GetAssetFetchStatus("rbxassetid://0").Name == "Failure")
        assert(CP:GetAssetFetchStatus("rbxassetid://").Name == "None")
        local Zero = Provider:GetKeyframeSequenceAsync("rbxassetid://0")
        assert(Zero == Provider:GetKeyframeSequenceAsync("rbxassetid://0?version=1"))
        assert(Zero ~= Provider:GetKeyframeSequenceAsync("rbxassetid://"))
        assert(Zero:IsA("KeyframeSequence") and #Zero:GetChildren() == 0)
    "#, 0.6);
    assert!(fetches::asked(&engine).is_empty());
}

#[test]
fn supplied_mesh_preloads_and_decodes_without_downloading() {
    let (lua, engine, repo) = start("given-mesh");
    let directory = repo.join("local");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("759.mesh"), crate::meshes::test_mesh_bytes(1.0, 1)).unwrap();
    enable(&engine, Loading { directories: vec![directory], download: true });
    begin_for_test(&engine, Mode::Live, |_, _| Err("no download".into()));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Mesh = Instance.new("SpecialMesh")
        Mesh.MeshId = "rbxassetid://759"
        task.spawn(function()
            game.ContentProvider:PreloadAsync({ Mesh }, function(_, Status)
                shared.Status = Status.Name
            end)
            local Part = game:GetService("AssetService"):CreateEditableMeshAsync(Content.fromUri(Mesh.MeshId))
            shared.Faces = #Part:GetFaces()
        end)
        task.wait(0.8) -- includes the first CreateEditableMeshAsync wait (0.55 s)
        assert(shared.Status == "Success", "local mesh not preloaded")
        assert(shared.Faces == 1, "local mesh not decoded")
    "#, 1.0);
    assert!(fetches::asked(&engine).is_empty());
}

#[test]
fn provider_clip_aliases_share_the_canonical_status() {
    for success in [true, false] {
        let (lua, engine, _repo) = start("provider-aliases");
        begin_for_test(&engine, Mode::Live, move |_, path| {
            if !success {
                return Err("unavailable".into());
            }
            write_sequence(path);
            Ok(())
        });
        engine_lua::start(&lua, &engine).expect("start");
        run(&lua, &engine, r#"
            local Clips = game:GetService("AnimationClipProvider")
            local Id = "rbxassetid://737"
            task.spawn(function() shared.First, shared.Clip = pcall(Clips.GetAnimationClipAsync, Clips, Id.."?version=1") end)
            task.spawn(function() shared.Second, shared.Other = pcall(Clips.GetAnimationClipAsync, Clips, Id) end)
            assert(game.ContentProvider:GetAssetFetchStatus(Id).Name == "Loading")
            assert(game.ContentProvider:GetAssetFetchStatus(Id.."?version=1").Name == "None")
        "#, 0.1);
        assert_eq!(files(&fetches::asked(&engine)), ["animations/737.rbxm"]);
        take_all(&engine, 1);
        run(&lua, &engine, &format!(r#"
            local Expected = {success}
            task.wait(0.1)
            assert(shared.First == Expected and shared.Second == Expected)
            if Expected then assert(shared.Clip == shared.Other) end
            local Status = game.ContentProvider:GetAssetFetchStatus("rbxassetid://737")
            assert(Status.Name == (if Expected then "Success" else "Failure"))
            assert(game.ContentProvider.RequestQueueSize == 0)
        "#), 0.6);
    }
}

/// A failed first call in a non-yieldable thread starts one request per provider
/// (Studio 0.751, arg_checks and api_getter_retries). Only a clip is requested again.
#[test]
fn provider_requests_survive_a_refused_yield_and_retry_only_the_clip() {
    let (lua, engine, _repo) = start("provider-retries");
    begin_for_test(&engine, Mode::Live, |uri, _| Err(format!("{uri}: Request asset was not found")));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Id = "rbxassetid://731"
        local Content = game:GetService("ContentProvider")
        local Clips = game:GetService("AnimationClipProvider")
        shared.Count = 0
        game:GetService("LogService").MessageOut:Connect(function(Line, Kind)
            if Kind == Enum.MessageType.MessageWarning and Line == "ContentId: " .. Id .. " failed due to: Request asset was not found" then
                shared.Count += 1
            end
        end)
        table.sort({ 2, 1 }, function(A, B)
            local function Refused(Ok, Err)
                assert(not Ok and string.find(Err, "thread is not yieldable"))
            end
            Refused(pcall(Provider.GetKeyframeSequenceAsync, Provider, Id))
            Refused(pcall(Clips.GetAnimationClipAsync, Clips, Id))
            Refused(pcall(Clips.GetAnimationClipAsync, Clips, Id))
            return A < B
        end)
        assert(Content:GetAssetFetchStatus(Id).Name == "Loading" and shared.Count == 0)
    "#, 0.1);
    assert_eq!(files(&fetches::asked(&engine)), ["animations/731.rbxm"]);
    take_all(&engine, 1);
    run(&lua, &engine, r#"
        task.wait(0.1)
        local Id = "rbxassetid://731"
        local Clips = game:GetService("AnimationClipProvider")
        assert(shared.Count == 2 and game.ContentProvider:GetAssetFetchStatus(Id).Name == "Failure")
        local Empty = Provider:GetKeyframeSequenceAsync(Id)
        assert(Empty == Provider:GetKeyframeSequenceAsync(Id) and #Empty:GetChildren() == 0)
        local Caller = task.spawn(function()
            pcall(Clips.GetAnimationClipAsync, Clips, Id)
            shared.Returned = true
        end)
        task.cancel(Caller)
        assert(game.ContentProvider:GetAssetFetchStatus(Id).Name == "Loading")
    "#, 0.4);
    assert_eq!(files(&fetches::asked(&engine)), ["animations/731.rbxm"]);
    take_all(&engine, 1);
    run(&lua, &engine, r#"
        task.wait(0.1)
        assert(not shared.Returned and shared.Count == 3)
        assert(game.ContentProvider:GetAssetFetchStatus("rbxassetid://731").Name == "Failure")
    "#, 1.0);
}

/// In Studio 0.751 an overlapping sequence request gets the same, still empty copy.
/// A second clip getter waits too. Cancelling the first caller does not cancel the download.
#[test]
fn provider_requests_fill_the_early_sequence_and_share_a_pending_clip() {
    let (lua, engine, _repo) = start("provider-delivery");
    begin_for_test(&engine, Mode::Live, |_, path| {
        write_sequence(path);
        Ok(())
    });
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Id = "rbxassetid://733"
        local Clips = game:GetService("AnimationClipProvider")
        local Caller = task.spawn(function() shared.First = Provider:GetKeyframeSequenceAsync(Id) end)
        local Empty = Provider:GetKeyframeSequenceAsync(Id)
        assert(#Empty:GetChildren() == 0)
        Empty.Name = "Held"
        Empty:SetAttribute("Note", 17)
        shared.Empty = Empty
        task.spawn(function() shared.FirstKey = Empty:WaitForChild("Keyframe") end)
        task.cancel(Caller)
        task.spawn(function() shared.A = Clips:GetAnimationClipAsync(Id) end)
        task.spawn(function() shared.B = Clips:GetAnimationClipAsync(Id) end)
        assert(not shared.A and not shared.B)
    "#, 0.1);
    assert_eq!(files(&fetches::asked(&engine)), ["animations/733.rbxm"]);
    take_all(&engine, 1);
    run(&lua, &engine, r#"
        task.wait(0.1)
        local Id = "rbxassetid://733"
        local Got = Provider:GetKeyframeSequenceAsync(Id)
        assert(not shared.First and Got == shared.Empty and #Got:GetChildren() == 2 and not Got.Loop)
        assert(Got.Name == "Held" and Got:GetAttribute("Note") == 17)
        assert(shared.FirstKey == Got:FindFirstChild("Keyframe"), "child waiter was left asleep")
        assert(shared.A and shared.A == shared.B and shared.A ~= Got and #shared.A:GetChildren() == 2)
        assert(game.ContentProvider:GetAssetFetchStatus(Id).Name == "Success")
    "#, 1.0);
}

/// A worker in offline mode can still supply files from its own cache. Losing
/// the caller before it can yield must not prevent the worker being asked.
#[test]
fn offline_providers_submit_before_a_wait_can_be_refused_or_cancelled() {
    let repo = crate::test_temp::Temp::new("provider-offline-cache");
    let engine = Engine::new(Options { mode: "play".into(), offline: true, repo: repo.clone(), ..Options::default() }).expect("engine");
    enable(&engine, Loading { directories: Vec::new(), download: true });
    let lua = Lua::new().expect("VM");
    begin_for_test(&engine, Mode::Live, |_, path| {
        write_sequence(path);
        Ok(())
    });
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Id = "rbxassetid://790"
        local Caller = task.spawn(function() shared.Cancelled = Provider:GetKeyframeSequenceAsync(Id) end)
        task.cancel(Caller)
        local Clips = game:GetService("AnimationClipProvider")
        local Ok = pcall(table.sort, {1, 2}, function()
            Clips:GetAnimationClipAsync("rbxassetid://791")
            return false
        end)
        assert(not Ok)
    "#, 0.1);
    assert_eq!(files(&fetches::asked(&engine)), ["animations/790.rbxm", "animations/791.rbxm"]);
    take_all(&engine, 2);
    run(&lua, &engine, r#"
        task.wait(0.1)
        local Clip = game:GetService("AnimationClipProvider"):GetAnimationClipAsync("rbxassetid://791")
        assert(not shared.Cancelled and #Clip:GetChildren() == 2)
        assert(#Provider:GetKeyframeSequenceAsync("rbxassetid://790"):GetChildren() == 2)
        assert(game.ContentProvider.RequestQueueSize == 0)
    "#, 0.9);
    assert!(fetches::asked(&engine).is_empty());
}

/// Another engine can supply a file after our worker failed. A preload retry
/// and a reader of its result must agree about the new file.
#[test]
fn a_warmed_cache_retry_replaces_the_previous_failure_for_readers() {
    for replay in [false, true] {
        warmed_mesh_retry(replay);
    }
}

fn warmed_mesh_retry(replay: bool) {
    let (lua, engine, repo) = start(if replay { "mesh-cache-replay" } else { "mesh-cache-retry" });
    let cache = crate::state_dir(&repo).join("meshes");
    let supply = || {
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("792"), crate::meshes::test_mesh_bytes(1.0, 1)).unwrap();
    };
    let mode = if replay {
        supply();
        Mode::Replay(vec!["meshes/792".into(), "meshes/792".into()])
    } else {
        Mode::Live
    };
    begin_for_test(&engine, mode, |_, _| Err("no mesh".to_owned()));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Mesh = Instance.new("SpecialMesh")
        Mesh.MeshId = "rbxassetid://792"
        shared.Try = function()
            game.ContentProvider:PreloadAsync({ Mesh }, function(_, Status)
                shared.Status = Status.Name
            end)
        end
        task.spawn(shared.Try)
    "#, 0.1);
    assert_eq!(files(&fetches::asked(&engine)), ["meshes/792"]);
    let failed = Arrival { file: "meshes/792".to_owned(), error: Some("no mesh".to_owned()) };
    if replay {
        fetches::give(&engine, &[failed]).unwrap();
    } else {
        assert_eq!(take_all(&engine, 1), [failed]);
    }
    run(&lua, &engine, r#"
        task.wait()
        assert(shared.Status == "Failure")
    "#, 0.3);
    if !replay { supply() }
    run(&lua, &engine, r#"
        task.spawn(function()
            shared.Try()
            assert(shared.Status == "Success")
            local Mesh = game:GetService("AssetService"):CreateEditableMeshAsync(Content.fromUri("rbxassetid://792"))
            shared.Faces = #Mesh:GetFaces()
        end)
        assert(not shared.Faces)
    "#, 0.4);
    assert_eq!(files(&fetches::asked(&engine)), ["meshes/792"]);
    let ready = Arrival { file: "meshes/792".to_owned(), error: None };
    if replay {
        fetches::give(&engine, &[ready]).unwrap();
    } else {
        assert_eq!(take_all(&engine, 1), [ready]);
    }
    run(&lua, &engine, r#"
        task.wait(0.9)
        assert(shared.Faces == 1, "retried mesh had no faces")
    "#, 1.6);
    assert!(fetches::asked(&engine).is_empty());
}

/// The host can deliver twice before the Lua reader takes another turn. It
/// should still see the failure it received, not the file a preload just got.
#[test]
fn asset_service_waits_for_its_own_mesh_and_image_receipts() {
    let (lua, engine, repo) = start("asset-service-delivery");
    let state = crate::state_dir(&repo);
    std::fs::create_dir_all(state.join("images")).unwrap();
    std::fs::create_dir_all(state.join("meshes")).unwrap();
    write_image(&state.join("images/794"));
    std::fs::write(state.join("meshes/795"), crate::meshes::test_mesh_bytes(1.0, 1)).unwrap();
    let expected = vec!["images/794".to_string(), "meshes/795".to_string()];
    begin_for_test(&engine, Mode::Replay(expected.clone()), |_, _| Err("unexpected worker".to_owned()));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Assets = game:GetService("AssetService")
        local Source = Content.fromUri("rbxassetid://795")
        task.spawn(function()
            shared.Part, shared.Message = pcall(Assets.CreateMeshPartAsync, Assets, Source)
        end)
        task.spawn(function() shared.Mesh = Assets:CreateEditableMeshAsync(Source) end)
        task.spawn(function()
            shared.Image = Assets:CreateEditableImageAsync(Content.fromUri("rbxassetid://794"))
        end)
    "#, 0.1);
    assert_eq!(files(&fetches::asked(&engine)), expected);
    let deliver = |error: Option<&str>| {
        let arrivals: Vec<_> = expected.iter().map(|file| Arrival { file: file.clone(), error: error.map(String::from) }).collect();
        fetches::give(&engine, &arrivals).unwrap();
    };
    deliver(Some("first miss"));
    let image = "rbxassetid://794";
    let mut pixel = crate::images::preload(&engine, image, crate::content_id::asset(image).unwrap(), true);
    let mut shape = crate::meshes::preload(&engine, "rbxassetid://795", true);
    assert_eq!(files(&fetches::asked(&engine)), expected);
    deliver(None);
    assert_eq!(shape.poll(), Some(true));
    assert_eq!(pixel.poll(), Some(true));
    run(&lua, &engine, r#"
        task.wait(0.9)
        assert(shared.Part == false and string.find(shared.Message, "first miss"), "mesh part took the retry")
        assert(shared.Mesh and #shared.Mesh:GetFaces() == 0, "editable mesh took the retry")
        assert(shared.Image and shared.Image.Size ~= Vector2.new(2, 1), "image took the retry")
        local Assets = game:GetService("AssetService")
        local Source = Content.fromUri("rbxassetid://795")
        assert(Assets:CreateMeshPartAsync(Source):IsA("MeshPart"))
        assert(#Assets:CreateEditableMeshAsync(Source):GetFaces() == 1)
        assert(Assets:CreateEditableImageAsync(Content.fromUri("rbxassetid://794")).Size == Vector2.new(2, 1))
        shared.Verified = true
    "#, 3.0);
    run(&lua, &engine, "assert(shared.Verified)", 3.1);
}

/// A file another run leaves on disk between requests cannot silently change
/// a bare id to a mesh in live mode and leave replay waiting for content.
#[test]
fn a_direct_retry_keeps_its_recorded_path_after_an_external_mesh_arrives() {
    for replay in [false, true] {
        let (lua, engine, repo) = start(if replay { "retry-path-replay" } else { "retry-path-live" });
        let name = "content/796";
        let state = crate::state_dir(&repo);
        let supply_mesh = || {
            std::fs::create_dir_all(state.join("meshes")).unwrap();
            std::fs::write(state.join("meshes/796"), crate::meshes::test_mesh_bytes(1.0, 1)).unwrap();
        };
        let mode = if replay {
            supply_mesh();
            std::fs::create_dir_all(state.join("content")).unwrap();
            std::fs::write(state.join(name), b"content").unwrap();
            Mode::Replay(vec![name.into(), name.into()])
        } else {
            Mode::Live
        };
        let returns = AtomicUsize::new(0);
        begin_for_test(&engine, mode, move |_, path| {
            if returns.fetch_add(1, Ordering::SeqCst) == 0 { return Err("unavailable".into()) }
            std::fs::write(path, b"content").map_err(|error| error.to_string())
        });
        engine_lua::start(&lua, &engine).expect("start");
        run(&lua, &engine, r#"
            shared.Try = function()
                game.ContentProvider:PreloadAsync({ "rbxassetid://796" }, function(_, Status)
                    shared.Last = Status.Name
                end)
            end
            task.spawn(shared.Try)
        "#, 0.1);
        assert_eq!(files(&fetches::asked(&engine)), [name]);
        let miss = Arrival { file: name.into(), error: Some("unavailable".into()) };
        if replay {
            fetches::give(&engine, &[miss]).unwrap();
        } else {
            assert_eq!(take_all(&engine, 1), [miss]);
            supply_mesh();
        }
        run(&lua, &engine, r#"
            task.wait(0.2)
            assert(shared.Last == "Failure")
            task.spawn(shared.Try)
        "#, 0.5);
        assert_eq!(files(&fetches::asked(&engine)), [name], "retry in replay={replay}");
        let ready = Arrival { file: name.into(), error: None };
        if replay {
            fetches::give(&engine, &[ready]).unwrap();
        } else {
            assert_eq!(take_all(&engine, 1), [ready]);
        }
        run(&lua, &engine, "task.wait(0.2) assert(shared.Last == 'Success')", 1.0);
    }
}

fn write_image(path: &Path) {
    let mut encoder = png::Encoder::new(std::fs::File::create(path).unwrap(), 2, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&[255, 0, 0, 255, 0, 255, 0, 255]).unwrap();
}

/// The calls that wait for their asset yield for it, all at once, and the engine's frames go on; they end once it is here.
#[test]
fn async_calls_yield_until_their_file_is_here() {
    let (lua, engine, _repo) = start("async");
    let gate = Arc::new(Gate::default());
    let held = gate.clone();
    begin_for_test(&engine, Mode::Live, move |uri, path| {
        held.pass(4)?;
        match uri {
            "rbxassetid://23" => write_image(path),
            "rbxassetid://24" => return Err("no such asset".into()),
            _ => write_sequence(path),
        }
        Ok(())
    });
    engine_lua::start(&lua, &engine).expect("start");
    run(
        &lua,
        &engine,
        r#"
        shared.Done, shared.Frames = {}, 0
        game:GetService("RunService").Heartbeat:Connect(function() shared.Frames += 1 end)
        local function Try(Name, Call)
            task.spawn(function()
                shared.Done[Name] = { pcall(Call) }
            end)
        end
        local Animation = Instance.new("Animation")
        Animation.AnimationId = "rbxassetid://21"
        Try("preload", function() game:GetService("ContentProvider"):PreloadAsync({ Animation }) end)
        Try("sequence", function() return Provider:GetKeyframeSequenceAsync("rbxassetid://22") end)
        Try("image", function() return game:GetService("AssetService"):CreateEditableImageAsync(Content.fromUri("rbxassetid://23")) end)
        Try("part", function() return game:GetService("AssetService"):CreateMeshPartAsync(Content.fromUri("rbxassetid://24")) end)
        "#,
        0.7,
    );
    run(&lua, &engine, r#"assert(next(shared.Done) == nil, "every call waits") assert(shared.Frames > 30, "the frames go on")"#, 0.75);
    assert_eq!(files(&fetches::asked(&engine)), ["animations/21.rbxm", "animations/22.rbxm", "images/23", "meshes/24"]);
    gate.open();
    take_all(&engine, 4);
    run(
        &lua,
        &engine,
        r#"
        task.wait(0.1)
        local Done = shared.Done
        assert(Done.preload and Done.preload[1], "the preload ends")
        assert(Done.sequence[1] and Done.sequence[2].ClassName == "KeyframeSequence" and #Done.sequence[2]:GetChildren() == 2, "the sequence")
        assert(Done.image[1] and Done.image[2].Size == Vector2.new(2, 1), "the image")
        assert(not Done.part[1] and string.find(Done.part[2], "Failed to load mesh asset.", 1, true) and string.find(Done.part[2], "no such asset", 1, true), tostring(Done.part[2]))
        "#,
        1.0,
    );
}

/// A host's own download ([`Engine::set_asset_download`]) stands in for the asset worker, at the call and beside the frames: the
/// clip it writes plays, its folder made for it, and what it says of one it cannot have is the warning.
#[test]
fn a_hosts_download_stands_in_for_the_asset_worker() {
    for live in [false, true] {
        let (lua, engine, repo) = start(if live { "host-live" } else { "host" });
        let clip = repo.join("clip.rbxm");
        write_sequence(&clip);
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        engine.set_asset_download(Arc::new(move |uri, path| {
            seen.lock().unwrap().push(uri.to_string());
            if uri.ends_with("52") {
                return Err("the host cannot have it".into());
            }
            std::fs::copy(&clip, path).map(|_| ()).map_err(|error| error.to_string())
        }));
        if live {
            fetches::prepare(&engine);
            fetches::begin(&engine, Mode::Live);
        }
        engine_lua::start(&lua, &engine).expect("start");
        let mut lines = run(
            &lua,
            &engine,
            r#"
            local Model, Animator = Rig()
            shared.Tracks = {}
            for _, Id in { 51, 52 } do
                local Animation = Instance.new("Animation")
                Animation.AnimationId = "rbxassetid://" .. Id
                shared.Tracks[Id] = Animator:LoadAnimation(Animation)
                shared.Tracks[Id].Looped = true
                shared.Tracks[Id]:Play()
            end
            "#,
            0.6,
        );
        if live {
            take_all(&engine, 2);
        }
        lines.extend(run(&lua, &engine, "task.wait(0.5) assert(near(shared.Tracks[51].Length, 0.8) and shared.Tracks[51].TimePosition > 0, shared.Tracks[51].Length) assert(shared.Tracks[52].Length == 0)", 1.6));
        let mut asked = asked.lock().unwrap().clone();
        asked.sort();
        asked.dedup();
        assert_eq!(asked, ["rbxassetid://51", "rbxassetid://52"], "live {live}");
        assert!(lines.iter().any(|line| line.contains("the host cannot have it")), "live {live}: {lines:?}");
        assert!(!lines.iter().any(|line| line.contains("asset worker")), "live {live}: {lines:?}");
    }
}

/// Studio 0.751, api_client_images and api_client_image_signals. The image does not
/// report Loading and a refused yield does not cancel the delivery.
#[test]
fn image_properties_report_the_file_even_when_the_caller_is_gone() {
    for live in [false, true] {
        let (lua, engine, _repo) = start(if live { "images-live" } else { "images" });
        let requests = Arc::new(AtomicUsize::new(0));
        let sent = requests.clone();
        engine.set_asset_download(Arc::new(move |uri, path| {
            sent.fetch_add(1, Ordering::Relaxed);
            if uri == "rbxassetid://770" {
                write_image(path);
                Ok(())
            } else {
                Err("permission denied".into())
            }
        }));
        if live {
            fetches::prepare(&engine);
            fetches::begin(&engine, Mode::Live);
        }
        engine_lua::start(&lua, &engine).expect("start");
        run(&lua, &engine, r#"
            local Provider = game:GetService("ContentProvider")
            shared.Seen = {}
            local function ask(Index)
                local Id = "rbxassetid://77" .. Index
                local Image, Decal = Instance.new("ImageLabel"), Instance.new("Decal")
                Image.Image, Decal.Texture = Id, Id
                local Owner = coroutine.running()
                local Count = 0
                Provider:PreloadAsync({ Image, Decal }, function(Uri, Final)
                    assert(Uri == Id and coroutine.running() ~= Owner)
                    assert(Final.Name == (Index == 0 and "Success" or "Failure"))
                    assert(Provider:GetAssetFetchStatus(Uri) == Final)
                    Count += 1
                    shared.Seen[Index] = Count
                end)
                assert(Index == 0 and Count == 2)
                shared.Returned = true
            end
            task.spawn(ask, 0)
            task.cancel(task.spawn(ask, 1))
            table.sort({ 2, 1 }, function(A, B)
                local Ok, Message = pcall(ask, 2)
                assert(not Ok and string.find(Message, "thread is not yieldable"))
                return A < B
            end)
            for Index = 0, 2 do
                assert(Provider:GetAssetFetchStatus("rbxassetid://77" .. Index).Name == "None")
            end
            assert(not shared.Returned and not next(shared.Seen))
        "#, 0.1);
        if live {
            assert_eq!(files(&fetches::asked(&engine)), ["images/770", "images/771", "images/772"]);
            assert_eq!(take_all(&engine, 3).iter().filter(|a| a.error.is_some()).count(), 2);
        }
        run(&lua, &engine, r#"
            task.wait(0.25)
            assert(shared.Returned)
            for Index = 0, 2 do assert(shared.Seen[Index] == 2) end
        "#, 1.0);
        assert_eq!(requests.load(Ordering::Relaxed), 3);
    }
}

#[test]
fn supplied_image_preloads_and_decodes_without_downloading() {
    let (lua, engine, repo) = start("given-image");
    let directory = repo.join("local");
    std::fs::create_dir_all(&directory).unwrap();
    write_image(&directory.join("776.png"));
    enable(&engine, Loading { directories: vec![directory], download: true });
    begin_for_test(&engine, Mode::Live, |_, _| Err("no download".into()));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Image = Instance.new("ImageLabel")
        Image.Image = "rbxassetid://776"
        task.spawn(function()
            game.ContentProvider:PreloadAsync({ Image }, function(_, Status)
                shared.Status = Status.Name
            end)
            local Loaded = game:GetService("AssetService"):CreateEditableImageAsync(Content.fromUri(Image.Image))
            shared.Size = Loaded.Size
        end)
        task.wait(0.8)
        assert(shared.Status == "Success", "local image not preloaded")
        assert(shared.Size == Vector2.new(2, 1), "local image not decoded")
    "#, 1.0);
    assert!(fetches::asked(&engine).is_empty());
}

#[test]
fn offline_preload_rechecks_missing_files_in_a_partially_warm_tree() {
    let repo = crate::test_temp::Temp::new("partial-preload");
    let engine = Engine::new(Options { mode: "play".into(), offline: true, repo: repo.clone(), ..Options::default() }).unwrap();
    enable(&engine, Loading { directories: Vec::new(), download: false });
    let state = crate::state_dir(&repo);
    std::fs::create_dir_all(state.join("images")).unwrap();
    write_image(&state.join("images/701"));
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Provider = game:GetService("ContentProvider")
        local Root = Instance.new("Folder")
        local Picture = Instance.new("ImageLabel", Root)
        Picture.Image = "rbxassetid://701"
        local Mesh = Instance.new("SpecialMesh", Root)
        Mesh.MeshId = "rbxassetid://702"
        function shared.Check(Expected)
            local Results = {}
            Provider:PreloadAsync({ Root }, function(Id, Status)
                Results[Id] = Status.Name
            end)
            assert(Results[Picture.Image] == "Success")
            assert(Results[Mesh.MeshId] == Expected)
            assert(Provider:GetAssetFetchStatus(Mesh.MeshId).Name == Expected)
            assert(Provider.RequestQueueSize == 0)
        end
        shared.Check("Failure")
    "#, 0.2);
    std::fs::create_dir_all(state.join("meshes")).unwrap();
    std::fs::write(state.join("meshes/702"), crate::meshes::test_mesh_bytes(1.0, 1)).unwrap();
    run(&lua, &engine, r#"shared.Check("Success")"#, 0.4);
}

/// Studio 0.751, studio_preload_properties: even a well-formed mesh id can fail. The
/// callback and the status agree once the host has delivered the asset or reported a miss.
#[test]
fn mesh_properties_wait_for_the_asset_result() {
    for live in [false, true] {
        let (lua, engine, repo) = start(if live { "properties-live" } else { "properties" });
        let state = crate::state_dir(&repo);
        std::fs::create_dir_all(state.join("images")).unwrap();
        write_image(&state.join("images/601"));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        engine.set_asset_download(Arc::new(move |uri, path| {
            seen.lock().unwrap().push(uri.to_string());
            if uri == "rbxassetid://601" {
                return Err("asset not found".into());
            }
            std::fs::write(path, crate::meshes::test_mesh_bytes(1.0, 1)).map_err(|error| error.to_string())
        }));
        if live {
            fetches::prepare(&engine);
            fetches::begin(&engine, Mode::Live);
        }
        engine_lua::start(&lua, &engine).expect("start");
        run(&lua, &engine, r#"
            local Provider = game:GetService("ContentProvider")
            local Missing, Real = Instance.new("SpecialMesh"), Instance.new("SpecialMesh")
            Missing.MeshId = "rbxassetid://601"
            Real.MeshId = "rbxassetid://602&version=3"
            shared.Seen = {}
            shared.Real = Real
            task.spawn(function()
                Provider:PreloadAsync({ Missing, Real }, function(Id, Final)
                    shared.Seen[Id] = Final.Name
                end)
                shared.Done = true
            end)
        "#, 0.1);
        if live {
            run(&lua, &engine, r#"
                assert(not shared.Done and not next(shared.Seen))
                for _, Id in { "rbxassetid://601", shared.Real.MeshId } do
                    assert(game.ContentProvider:GetAssetFetchStatus(Id).Name == "Loading")
                end
            "#, 0.2);
            take_all(&engine, 2);
        }
        run(&lua, &engine, r#"
            task.wait()
            task.wait()
            assert(shared.Done)
            for Id, Status in { ["rbxassetid://601"] = "Failure", [shared.Real.MeshId] = "Success" } do
                assert(shared.Seen[Id] == Status, Id .. " " .. tostring(shared.Seen[Id]))
                assert(game.ContentProvider:GetAssetFetchStatus(Id).Name == Status)
            end
            game.ContentProvider:PreloadAsync({ shared.Real }, function(_, Final)
                assert(Final.Name == "Success")
            end)
        "#, 1.0);
        let asked = files(&asked.lock().unwrap());
        assert_eq!(asked, ["rbxassetid://601", "rbxassetid://602?version=3"]);
        assert!(state.join("meshes/602-v3").is_file());
    }
}

/// Studio 0.751, three client/server sessions per observation. Each submitted item got
/// its own callback, even when the caller could not yield or was cancelled before delivery.
#[test]
fn pending_mesh_callbacks_outlive_the_caller_and_can_yield() {
    for live in [false, true] {
        mesh_callbacks(live);
    }
}

fn mesh_callbacks(live: bool) {
    let (lua, engine, _repo) = start("mesh-callbacks");
    if live {
        begin_for_test(&engine, Mode::Live, |_, _| Err("no such mesh".into()));
    } else {
        engine.set_asset_download(Arc::new(|_, _| Err("no such mesh".into())));
    }
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Provider = game:GetService("ContentProvider")
        shared.Seen = {}
        local function ask(Index)
            local Item = Instance.new("SpecialMesh")
            Item.MeshId = "rbxassetid://64" .. Index
            local Caller, Count, Done = coroutine.running(), 0, 0
            Provider:PreloadAsync(if Index == 3 then { Item, Item } else { Item }, function(Id, Final)
                assert(Id == Item.MeshId and Final.Name == "Failure")
                assert(Provider:GetAssetFetchStatus(Id) == Final)
                assert(coroutine.running() ~= Caller)
                Count += 1
                task.wait(0.1)
                Done += 1
                shared.Seen[Index] = Done
            end)
            assert(Index == 3 and Count == 2 and Done == 0)
            shared.Returned = true
        end
        task.cancel(task.spawn(ask, 1))
        table.sort({ 2, 1 }, function(A, B)
            local Ok, Message = pcall(ask, 2)
            assert(not Ok and string.find(Message, "thread is not yieldable"))
            return A < B
        end)
        task.spawn(ask, 3)
        for Index = 1, 3 do
            assert(Provider:GetAssetFetchStatus("rbxassetid://64" .. Index).Name == "Loading")
        end
        assert(not shared.Returned and not next(shared.Seen))
    "#, 0.1);
    if live {
        take_all(&engine, 3);
    }
    run(&lua, &engine, r#"
        task.wait(0.25)
        assert(shared.Returned)
        assert(shared.Seen[1] == 1 and shared.Seen[2] == 1 and shared.Seen[3] == 2)
    "#, 1.0);
}

#[test]
fn mesh_preload_keeps_the_first_failure_across_a_successful_retry() {
    for retry_before_poll in [false, true] {
        let (lua, engine, repo) = start("mesh-staggered");
        let dir = crate::state_dir(&repo).join("meshes");
        std::fs::create_dir_all(&dir).unwrap();
        for file in ["651", "652"] {
            std::fs::write(dir.join(file), crate::meshes::test_mesh_bytes(1.0, 1)).unwrap();
        }
        let asked = vec!["meshes/651".into(), "meshes/652".into()];
        begin_for_test(&engine, Mode::Replay(asked.clone()), |uri, _| panic!("unexpected download {uri}"));
        engine_lua::start(&lua, &engine).expect("start");
        run(&lua, &engine, r#"
            local A, B = Instance.new("SpecialMesh"), Instance.new("SpecialMesh")
            A.MeshId, B.MeshId = "rbxassetid://651", "rbxassetid://652"
            shared.A = A
            shared.Report = {}
            task.spawn(function()
                game.ContentProvider:PreloadAsync({ A, B }, function(Id, Final)
                    table.insert(shared.Report, {Id, Final.Name})
                end)
            end)
        "#, 0.1);
        assert_eq!(files(&fetches::asked(&engine)), asked);
        fetches::give(&engine, &[Arrival { file: "meshes/651".into(), error: Some("no mesh".into()) }]).unwrap();
        if !retry_before_poll {
            run(&lua, &engine, "task.wait() task.wait()", 0.25);
        }
        run(&lua, &engine, r#"
            task.spawn(function()
                game.ContentProvider:PreloadAsync({ shared.A }, function(_, Final)
                    shared.Retry = Final.Name
                end)
            end)
        "#, 0.4);
        assert_eq!(fetches::asked(&engine), ["meshes/651"]);
        fetches::give(&engine, &[Arrival { file: "meshes/651".into(), error: None }]).unwrap();
        run(&lua, &engine, "task.wait() task.wait() assert(shared.Retry == 'Success' and #shared.Report == 0)", 0.6);
        fetches::give(&engine, &[Arrival { file: "meshes/652".into(), error: None }]).unwrap();
        run(&lua, &engine, r#"
            task.wait() task.wait()
            assert(#shared.Report == 2)
            assert(shared.Report[1][1] == shared.A.MeshId and shared.Report[1][2] == "Failure")
            assert(shared.Report[2][1] == "rbxassetid://652" and shared.Report[2][2] == "Success")
            assert(game.ContentProvider:GetAssetFetchStatus(shared.A.MeshId).Name == "Success")
        "#, 1.0);
    }
}

#[test]
fn mesh_preload_reports_local_errors_once_while_a_remote_file_waits() {
    let (lua, engine, _repo) = start("mesh-mixed");
    begin_for_test(&engine, Mode::Live, |_, _| Err("missing".into()));
    engine_lua::start(&lua, &engine).expect("start");
    let output = run(&lua, &engine, r#"
        local Local, Remote = Instance.new("SpecialMesh"), Instance.new("SpecialMesh")
        Local.MeshId = "rbxasset://fonts/no-local-file.mesh"
        Remote.MeshId = "rbxassetid://653"
        local Video = Instance.new("VideoFrame")
        Video.Video = "rbxasset://textures/no-local-file.webm"
        shared.Count = 0
        task.spawn(function()
            game.ContentProvider:PreloadAsync({ Local, Remote, Video }, function() shared.Count += 1 end)
        end)
        for _ = 1, 6 do task.wait() end
        assert(shared.Count == 0)
    "#, 0.3);
    assert_eq!(output.iter().filter(|line| line.contains("MeshContentProvider failed to process")).count(), 1, "{output:?}");
    assert_eq!(output.iter().filter(|line| line.contains("only supported in Studio")).count(), 1, "{output:?}");
    assert_eq!(output.iter().filter(|line| line.contains("Failed to load video")).count(), 1, "{output:?}");
    take_all(&engine, 1);
    let output = run(&lua, &engine, "task.wait() task.wait() task.wait() assert(shared.Count == 3)", 1.0);
    assert_eq!(output.iter().filter(|line| line.contains("no-local-file")).count(), 3);
}

#[test]
fn a_null_callback_cannot_interrupt_a_mesh_batch() {
    let (lua, engine, _repo) = start("mesh-empty-callback");
    engine.set_asset_download(Arc::new(|_, _| Err("no mesh".into())));
    engine_lua::start(&lua, &engine).expect("start");
    let output = run(&lua, &engine, r#"
        local Provider = game.ContentProvider
        local A, B = Instance.new("SpecialMesh"), Instance.new("SpecialMesh")
        A.MeshId, B.MeshId = "rbxassetid://660", "rbxassetid://661"
        shared.Returned = 0
        for _, Value in { coroutine.running(), Enum, Enum.Material } do
            task.spawn(function()
                Provider:PreloadAsync({ A, B }, Value)
                shared.Returned += 1
            end)
        end
        task.wait(0.1)
        assert(shared.Returned == 3)
        assert(Provider:GetAssetFetchStatus(A.MeshId).Name == "Failure")
        assert(Provider:GetAssetFetchStatus(B.MeshId).Name == "Failure")
        assert(Provider.RequestQueueSize == 0)
    "#, 0.4);
    assert!(!output.iter().any(|entry| entry.starts_with("error:")), "{output:?}");
}

#[test]
fn a_mesh_part_reports_its_download_on_a_client_and_a_server() {
    use rbx_dom_weak::{InstanceBuilder, WeakDom, types::Variant};
    for run_context in [crate::RunContext::Client, crate::RunContext::Server] {
        let repo = crate::test_temp::Temp::new("mesh-part-result");
        let engine = Engine::new(Options { mode: "play".into(), run_context, repo: repo.clone(), ..Options::default() }).unwrap();
        enable(&engine, Loading { directories: Vec::new(), download: true });
        begin_for_test(&engine, Mode::Live, |_, _| Err("missing mesh".into()));
        let lua = Lua::new().expect("VM");
        engine_lua::start(&lua, &engine).expect("start");
        let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
        dom.insert(dom.root_ref(), InstanceBuilder::new("MeshPart")
            .with_name("LoadedPart")
            .with_property("MeshId", Variant::ContentId("rbxassetid://659".into())));
        let plan = crate::project::ModelPlan::new(&engine.reflection, &dom, dom.root().children());
        plan.instantiate(&engine, Some(engine.world().workspace));
        run(&lua, &engine, r#"
            task.spawn(function()
                game.ContentProvider:PreloadAsync({ workspace.LoadedPart }, function(Id, Status)
                    assert(Id == "rbxassetid://659")
                    shared.Part = Status.Name
                end)
                shared.Returned = true
            end)
        "#, 0.1);
        assert_eq!(files(&fetches::asked(&engine)), ["meshes/659"]);
        take_all(&engine, 1);
        run(&lua, &engine, r#"
            task.wait() task.wait()
            assert(shared.Returned and shared.Part == "Failure")
            assert(game.ContentProvider:GetAssetFetchStatus("rbxassetid://659").Name == "Failure")
            assert(game.ContentProvider.RequestQueueSize == 0)
        "#, 0.4);
    }
}

#[test]
fn mesh_delivery_finishes_without_running_a_stopped_scripts_handler() {
    let (lua, engine, _repo) = start("mesh-stopped");
    begin_for_test(&engine, Mode::Live, |_, _| Err("missing mesh".into()));
    engine_lua::start(&lua, &engine).expect("start");
    engine_lua::instance::install_test_source_access(&lua, &engine);
    run(&lua, &engine, r#"
        local Item = Instance.new("LocalScript")
        __setSource(Item, [[
            local Mesh = Instance.new("SpecialMesh")
            Mesh.MeshId = "rbxassetid://658"
            game.ContentProvider:PreloadAsync({ Mesh }, function() shared.Callback = true end)
            shared.Returned = true
        ]])
        Item.Parent = game.Players.LocalPlayer.PlayerGui
        task.wait() task.wait()
        assert(game.ContentProvider:GetAssetFetchStatus("rbxassetid://658").Name == "Loading")
        Item.Enabled = false
        task.wait()
    "#, 0.3);
    take_all(&engine, 1);
    run(&lua, &engine, r#"
        task.wait(0.1)
        assert(not shared.Callback and not shared.Returned)
        assert(game.ContentProvider:GetAssetFetchStatus("rbxassetid://658").Name == "Failure")
        assert(game.ContentProvider.RequestQueueSize == 0)
    "#, 0.8);
}

#[test]
fn cancelling_a_cached_uri_does_not_hide_the_pending_mesh_delivery() {
    let (lua, engine, _repo) = start("mesh-then-cancel");
    engine.set_asset_download(Arc::new(|_, path| {
        std::fs::write(path, crate::meshes::test_mesh_bytes(1.0, 1)).map_err(|error| error.to_string())
    }));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Provider = game.ContentProvider
        local Mesh = Instance.new("SpecialMesh")
        Mesh.MeshId = "rbxassetid://655"
        task.spawn(function()
            Provider:PreloadAsync({ Mesh }, function(_, Status) shared.Mesh = Status.Name end)
        end)
        task.cancel(task.spawn(function()
            Provider:PreloadAsync({ Mesh.MeshId }, function() shared.Cancelled = true end)
        end))
        assert(Provider:GetAssetFetchStatus(Mesh.MeshId).Name == "Loading")
        task.wait() task.wait()
        assert(shared.Mesh == "Success" and not shared.Cancelled)
        assert(Provider:GetAssetFetchStatus(Mesh.MeshId).Name == "Success", "delivery hidden")
        assert(Provider.RequestQueueSize == 0)
    "#, 0.4);
}

#[test]
fn a_replayed_direct_request_precedes_a_mesh_cached_after_recording() {
    let (lua, engine, repo) = start("mesh-after-recording");
    for kind in ["meshes", "content"] {
        let path = crate::state_dir(&repo).join(kind);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("656"), crate::meshes::test_mesh_bytes(1.0, 1)).unwrap();
    }
    let asked = vec!["content/656".into()];
    begin_for_test(&engine, Mode::Replay(asked.clone()), |uri, _| panic!("unexpected download {uri}"));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        task.spawn(function()
            game.ContentProvider:PreloadAsync({ "rbxassetid://656" }, function(_, Status)
                shared.Direct = Status.Name
            end)
        end)
    "#, 0.1);
    assert_eq!(files(&fetches::asked(&engine)), asked);
    fetches::give(&engine, &[Arrival { file: "content/656".into(), error: Some("missing".into()) }]).unwrap();
    run(&lua, &engine, "task.wait() task.wait() task.wait() assert(shared.Direct == 'Failure')", 0.4);
}

fn missing_download(engine: &Rc<Engine>, live: bool) {
    if live {
        begin_for_test(engine, Mode::Live, |_, _| Err("missing".into()));
    } else {
        engine.set_asset_download(Arc::new(|_, _| Err("missing".into())));
    }
}

/// api_direct_request_lifetime: table.sort refuses a yield. Both preload
/// requests still complete, including the callback, on a separate thread.
#[test]
fn a_refused_preload_still_delivers_the_file_and_callback() {
    refused_preload(true);
    refused_preload(false);
}

fn refused_preload(live: bool) {
    let (lua, engine, _repo) = start("preload-refused");
    missing_download(&engine, live);
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local CP = game.ContentProvider
        shared.Status, shared.Result, shared.Cancel = {}, {}, {}
        local Anim = Instance.new("Animation")
        Anim.AnimationId = "rbxassetid://784"
        for _, Item in { "rbxassetid://783", Anim } do
            local Owner = coroutine.running()
            table.sort({ 2, 1 }, function(A, B)
                local Ok, Message = pcall(CP.PreloadAsync, CP, { Item }, function(Id, Final)
                    shared.Result[Id] = if coroutine.running() == Owner then "inline" else Final.Name
                end)
                table.insert(shared.Status, if Ok then "returned" elseif string.find(Message, "yield") then "refused" else "unexpected")
                return A < B
            end)
            task.cancel(task.spawn(function()
                CP:PreloadAsync({ Item }, function(Id, Final)
                    shared.Cancel[Id] = (shared.Cancel[Id] or "") .. Final.Name
                end)
                shared.Resumed = true
            end))
        end
        shared.First = CP:GetAssetFetchStatus("rbxassetid://783").Name
        shared.Second = CP:GetAssetFetchStatus(Anim.AnimationId).Name
    "#, 0.1);
    if live {
        assert_eq!(files(&fetches::asked(&engine)), ["animations/784.rbxm", "content/783"]);
        take_all(&engine, 2);
    }
    run(&lua, &engine, r#"
        task.wait() task.wait()
        assert(game.ContentProvider.RequestQueueSize == 0, "preload left the queue stuck")
        assert(shared.First == "None" and shared.Second == "Loading")
        assert(table.concat(shared.Status, ",") == "refused,refused")
        for _, Id in { "rbxassetid://783", "rbxassetid://784" } do
            assert(shared.Result[Id] == "Failure")
            assert(shared.Cancel[Id] == "Failure" and not shared.Resumed)
            assert(game.ContentProvider:GetAssetFetchStatus(Id).Name == "Failure")
        end
    "#, 0.5);
}

/// The callback starts before the caller returns but need not have finished
/// (three matching runs of api_direct_request_lifetime).
#[test]
fn a_direct_preload_callback_can_yield_past_the_callers_return() {
    direct_callback(true);
    direct_callback(false);
}

fn direct_callback(live: bool) {
    let (lua, engine, _repo) = start("direct-callback");
    missing_download(&engine, live);
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        task.spawn(function()
            local Caller = coroutine.running()
            game.ContentProvider:PreloadAsync({ "rbxassetid://657" }, function(_, Status)
                shared.Inline = coroutine.running() == Caller
                shared.Callback = Status.Name
                task.wait(0.3)
                shared.Finished = true
            end)
            shared.OnReturn = shared.Callback
            shared.Returned = shared.Finished or false
        end)
    "#, 0.1);
    if live { take_all(&engine, 1); }
    run(&lua, &engine, r#"
        task.wait() task.wait()
        assert(shared.Inline == false and shared.OnReturn == "Failure")
        assert(shared.Returned == false and not shared.Finished)
        assert(game.ContentProvider.RequestQueueSize == 0)
        task.wait(0.4)
        assert(shared.Finished)
    "#, 0.8);
}


/// The worker returned the bytes synchronously but the clip still has a
/// simulated arrival time. Losing the caller cannot lose the arrival.
#[test]
fn a_cancelled_preload_releases_a_synchronous_clip_at_arrival() {
    let (lua, engine, _repo) = start("preload-sync-clip");
    engine.set_asset_download(Arc::new(|_, path| {
        write_sequence(path);
        Ok(())
    }));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local CP = game.ContentProvider
        local Anim = Instance.new("Animation")
        Anim.AnimationId = "rbxassetid://785"
        local Calls = 0
        task.cancel(task.spawn(function()
            CP:PreloadAsync({ Anim }, function(Id, Final)
                assert(Id == Anim.AnimationId and Final.Name == "Success")
                Calls += 1
            end)
            error("a cancelled caller resumed")
        end))
        assert(CP:GetAssetFetchStatus(Anim.AnimationId).Name == "Loading")
        assert(Calls == 0 and CP.RequestQueueSize == 1)
        task.wait(0.7)
        assert(CP:GetAssetFetchStatus(Anim.AnimationId).Name == "Success", "clip left loading")
        assert(Calls == 1 and CP.RequestQueueSize == 0)
    "#, 1.0);
}
#[test]
fn a_bare_uri_waits_for_its_recorded_download_despite_a_warm_mesh_file() {
    let (lua, engine, repo) = start("mesh-bare-replay");
    let state = crate::state_dir(&repo);
    for kind in ["meshes", "content"] {
        std::fs::create_dir_all(state.join(kind)).unwrap();
        std::fs::write(state.join(kind).join("654"), crate::meshes::test_mesh_bytes(1.0, 1)).unwrap();
    }
    let asked = vec!["content/654".into(), "meshes/654".into()];
    begin_for_test(&engine, Mode::Replay(asked.clone()), |uri, _| panic!("unexpected download {uri}"));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Mesh = Instance.new("SpecialMesh")
        Mesh.MeshId = "rbxassetid://654"
        local function ask(Item, Key)
            game.ContentProvider:PreloadAsync({ Item }, function(_, Status) shared[Key] = Status.Name end)
        end
        task.spawn(ask, Mesh.MeshId, "Before")
        task.spawn(ask, Mesh, "Mesh")
        task.spawn(ask, Mesh.MeshId, "After")
    "#, 0.2);
    assert_eq!(files(&fetches::asked(&engine)), asked);
    fetches::give(&engine, &[Arrival { file: "meshes/654".into(), error: None }]).unwrap();
    run(&lua, &engine, "task.wait() task.wait() assert(shared.Mesh == 'Success' and not shared.After and not shared.Before)", 0.5);
    fetches::give(&engine, &[Arrival { file: "content/654".into(), error: Some("missing".into()) }]).unwrap();
    run(&lua, &engine, "task.wait() task.wait() assert(shared.Before == 'Failure' and shared.After == 'Failure')", 1.0);
    // After both replies a live client has the mesh and reuses it on a bare
    // request. The recording contains no second delivery of content/654.
    run(&lua, &engine, r#"
        task.spawn(function()
            game.ContentProvider:PreloadAsync({ "rbxassetid://654" }, function(_, Status)
                shared.AfterDelivery = Status.Name
            end)
        end)
        task.wait() task.wait()
        assert(shared.AfterDelivery == "Success", "unexpected second download")
    "#, 1.4);
    assert!(fetches::asked(&engine).is_empty());
}

/// In three Studio 0.751 sessions on both sides, changing or clearing the MeshId, destroying
/// the mesh or emptying the caller's array left one callback for the original id.
#[test]
fn pending_mesh_properties_keep_their_submitted_ids() {
    let (lua, engine, _repo) = start("mesh-snapshot");
    begin_for_test(&engine, Mode::Live, |_, _| Err("no such mesh".into()));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        shared.Seen = {}
        local Provider = game:GetService("ContentProvider")
        for Index = 1, 4 do
            local Mesh = Instance.new("SpecialMesh")
            Mesh.MeshId = "rbxassetid://61" .. Index
            local Items = { Mesh }
            task.spawn(function()
                Provider:PreloadAsync(Items, function(Id, Final)
                    assert(Final.Name == "Failure")
                    shared.Seen[Id] = (shared.Seen[Id] or 0) + 1
                end)
            end)
            if Index == 1 then Mesh.MeshId = "rbxassetid://620"
            elseif Index == 2 then Mesh.MeshId = ""
            elseif Index == 3 then Mesh:Destroy()
            else table.clear(Items) end
        end
        task.wait()
        assert(not next(shared.Seen))
    "#, 0.1);
    take_all(&engine, 4);
    run(&lua, &engine, r#"
        task.wait()
        task.wait()
        local Provider = game:GetService("ContentProvider")
        for Index = 1, 4 do
            local Id = "rbxassetid://61" .. Index
            assert(shared.Seen[Id] == 1, Id)
            assert(Provider:GetAssetFetchStatus(Id).Name == "Failure", Id)
        end
        assert(Provider:GetAssetFetchStatus("rbxassetid://620").Name == "None")
    "#, 1.0);
}

/// Both mesh assets and a local mesh kept waiting for delivery on a cache hit on
/// both sides of three Studio 0.751 sessions. Even duplicate callbacks ran separately.
#[test]
fn mesh_preload_waits_for_a_response_with_warm_bytes_or_a_synchronous_failure() {
    let (lua, engine, _repo) = start("mesh-cache");
    let downloads = Arc::new(AtomicUsize::new(0));
    let calls = downloads.clone();
    engine.set_asset_download(Arc::new(move |uri, path| {
        calls.fetch_add(1, Ordering::SeqCst);
        if uri == "rbxassetid://655" {
            return Err("unavailable".into());
        }
        std::fs::write(path, crate::meshes::test_mesh_bytes(1.0, 1)).map_err(|error| error.to_string())
    }));
    engine_lua::start(&lua, &engine).expect("start");
    run(&lua, &engine, r#"
        local Provider = game:GetService("ContentProvider")
        for Id, Expected in { ["rbxassetid://655"] = "Failure", ["rbxassetid://656"] = "Success",
            ["rbxasset://fonts/no-local-file.mesh"] = "Failure" } do
            local Mesh = Instance.new("SpecialMesh")
            Mesh.MeshId = Id
            for Attempt = 1, 2 do
                local Count, Done, Threads = 0, false, {}
                task.spawn(function()
                    local Caller = coroutine.running()
                    Provider:PreloadAsync({ Mesh, Mesh }, function(Reported, Status)
                        assert(Reported == Id and Status.Name == Expected)
                        assert(coroutine.running() ~= Caller and not Threads[coroutine.running()])
                        Threads[coroutine.running()] = true
                        Count += 1
                        task.wait(0.1)
                    end)
                    Done = true
                end)
                assert(not Done and Count == 0)
                assert(Provider:GetAssetFetchStatus(Id).Name == (if Attempt == 1 then "Loading" else Expected))
                task.wait() task.wait()
                assert(Done and Count == 2 and Provider:GetAssetFetchStatus(Id).Name == Expected)
            end
        end
    "#, 1.0);
    // One download for the good id, one per attempt for the missing id.
    assert_eq!(downloads.load(Ordering::SeqCst), 3);
}

#[test]
fn a_prepared_mesh_preload_tracks_the_downloaded_file_or_the_failure() {
    let (_lua, engine, _repo) = start("mesh-stamps");
    engine.set_asset_download(Arc::new(|uri, path| {
        if uri == "rbxassetid://631" {
            return Err("unavailable".into());
        }
        std::fs::write(path, crate::meshes::test_mesh_bytes(1.0, 1)).map_err(|error| error.to_string())
    }));
    crate::files::start_noting();
    let loaded = crate::meshes::preload(&engine, "rbxassetid://632", true).poll();
    let read = crate::files::stop_noting();
    assert_eq!(loaded, Some(true));
    assert_eq!(read.changed(), None);
    crate::files::start_noting();
    let failed = crate::meshes::preload(&engine, "rbxassetid://631", true).poll();
    let read = crate::files::stop_noting();
    assert_eq!(failed, Some(false));
    assert_eq!(read.changed().as_deref(), Some("a mesh failed to load"));
    crate::files::forget_unchecked();
}

/// A Sound whose file is on its way stays unloaded, its step asking nothing more of it, and says why when it cannot be had.
#[test]
fn a_sound_stays_unloaded_while_its_file_downloads() {
    let (lua, engine, _repo) = start("sound");
    let gate = Arc::new(Gate::default());
    let held = gate.clone();
    begin_for_test(&engine, Mode::Live, move |_, _| {
        held.pass(1)?;
        Err("no such asset".into())
    });
    engine_lua::start(&lua, &engine).expect("start");
    run(
        &lua,
        &engine,
        r#"
        local Sound = Instance.new("Sound")
        Sound.SoundId = "rbxassetid://31"
        Sound.Parent = workspace
        Sound:Play()
        shared.Sound = Sound
        "#,
        0.5,
    );
    let lines = run(&lua, &engine, "assert(not shared.Sound.IsLoaded and shared.Sound.TimeLength == 0)", 0.6);
    assert!(!lines.iter().any(|line| line.contains("Failed to load sound")), "{lines:?}");
    assert_eq!(fetches::asked(&engine), ["sounds/31"]);
    gate.open();
    take_all(&engine, 1);
    let lines = run(&lua, &engine, "task.wait()", 0.8);
    assert_eq!(lines.iter().filter(|line| line.contains("Failed to load sound rbxassetid://31: no such asset")).count(), 1, "{lines:?}");
}

/// Each engine's test downloads run on fetchers of their own. Two engines whose downloads each wait until four of them run at
/// once, asked for in turns, both get their files. Sharing the process's four fetchers, the first two files of each took them
/// all and both engines waited for good: two tests run side by side did that on a CI runner.
#[test]
fn engines_under_test_download_on_fetchers_of_their_own() {
    let engines: Vec<_> = ["own-a", "own-b"]
        .into_iter()
        .map(|name| {
            let (lua, engine, repo) = start(name);
            let gate = Arc::new(Gate::default());
            let held = gate.clone();
            begin_for_test(&engine, Mode::Live, move |_, path| {
                held.pass(4)?;
                write_sequence(path);
                Ok(())
            });
            engine_lua::start(&lua, &engine).expect("start");
            (lua, engine, repo, gate)
        })
        .collect();
    for (turn, (which, ids)) in [(0, "{41, 42}"), (1, "{51, 52, 53, 54}"), (0, "{43, 44}")].into_iter().enumerate() {
        let (lua, engine, ..) = &engines[which];
        let source = format!(
            r#"local Model, Animator = Rig() for _, Id in {ids} do local Animation = Instance.new("Animation") Animation.AnimationId = `rbxassetid://{{Id}}` Animator:LoadAnimation(Animation) end"#
        );
        run(lua, engine, &source, 0.1 * (turn + 1) as f64);
    }
    for (_, _, _, gate) in &engines {
        gate.open();
    }
    for (_, engine, _repo, _) in &engines {
        let arrived = take_all(engine, 4);
        assert!(arrived.iter().all(|arrival| arrival.error.is_none()), "{arrived:?}");
    }
}
