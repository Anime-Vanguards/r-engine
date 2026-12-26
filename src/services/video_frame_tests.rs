//! A VideoFrame's video through the script API (video_frame.rs), from Roblox's documentation of the class

#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
use std::rc::Rc;

use mlua::prelude::*;

use crate::{
    Engine, Options, RunContext,
    lua::{self as engine_lua, globals::CallOutcome},
    scheduler,
};

/// An MP4 file of nothing but headers: `seconds` of a `width` x `height` video
fn video_file(name: &str, seconds: f64, width: u32, height: u32) -> std::path::PathBuf {
    let boxed = |kind: &[u8; 4], contents: &[u8]| [&(contents.len() as u32 + 8).to_be_bytes()[..], kind, contents].concat();
    let header = [&[0; 12][..], &1000_u32.to_be_bytes(), &((seconds * 1000.0) as u32).to_be_bytes(), &[0; 80]].concat();
    let track = [&[0; 76][..], &(width << 16).to_be_bytes(), &(height << 16).to_be_bytes()].concat();
    let movie = [boxed(b"mvhd", &header), boxed(b"trak", &boxed(b"tkhd", &track))].concat();
    let file = std::env::temp_dir().join(format!("r-engine-videos-{}", std::process::id())).join(name);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, [boxed(b"ftyp", b"isom0000"), boxed(b"moov", &movie)].concat()).unwrap();
    file
}

fn printed(options: Options, source: &str) -> Vec<String> {
    let engine: Rc<Engine> = Engine::new(options).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Test")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
    let function = lua.load(source).set_name("=Test").set_environment(env).into_function().expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("test script failed: {message}");
    }
    let now = engine.state.borrow().sched.now;
    scheduler::run_until(&lua, &engine, now + 6.0).unwrap();
    if let Err(message) = call.finish(&lua, &engine) {
        panic!("test script failed: {message}");
    }
    let lines = engine.state.borrow().output.entries.iter().filter(|entry| entry.kind == "print").map(|entry| entry.message.to_string()).collect();
    drop(lua);
    lines
}

/// A video loads once its VideoFrame is in a ScreenGui, plays to its length and stops with Ended, loops with DidLoop, stands still
/// while paused and goes on from a written TimePosition; without a Video, or out of a ScreenGui, it is not loaded
#[test]
fn a_video_loads_plays_loops_and_ends() {
    let file = video_file("clip.mp4", 1.0, 640, 360);
    let source = format!("local File = {:?}\n{}", format!("file:///{}", file.to_string_lossy().replace('\\', "/").trim_start_matches('/')), r#"
        local Gui = Instance.new("ScreenGui")
        Gui.Parent = game:GetService("StarterGui")
        local Video = Instance.new("VideoFrame")
        local Log = {}
        for _, Name in { "Loaded", "Played", "Paused", "DidLoop", "Ended" } do
            (Video :: any)[Name]:Connect(function(Content)
                assert(Content == File, Name)
                table.insert(Log, Name)
            end)
        end
        local function Seen(Step)
            task.wait()
            print(Step, Video.IsLoaded, Video.TimeLength, Video.Resolution, Video.Playing, math.round(Video.TimePosition * 10) / 10, table.concat(Log, " "))
            table.clear(Log)
        end
        Video.Video = File
        task.wait(0.1)
        Seen("in nothing")
        Video.Parent = Gui
        task.wait(0.1)
        Seen("in a ScreenGui")
        Video:Play()
        task.wait(0.5)
        Seen("half way")
        Video:Pause()
        task.wait(0.5)
        Seen("paused")
        Video.TimePosition = 0.2
        Video:Play()
        task.wait(0.5)
        Seen("from 0.2 s")
        task.wait(0.5)
        Seen("at its end")
        Video.Looped = true
        Video:Play()
        task.wait(1.5)
        Seen("looped")
        Video.Video = ""
        task.wait(0.1)
        print(Video.IsLoaded, Video.TimeLength, Video.Resolution)
    "#);
    let wanted = [
        "in nothing false 0 0, 0 false 0 ",
        "in a ScreenGui true 1 640, 360 false 0 Loaded",
        "half way true 1 640, 360 true 0.5 Played",
        "paused true 1 640, 360 false 0.5 Paused",
        "from 0.2 s true 1 640, 360 true 0.7 Played",
        "at its end true 1 640, 360 false 0 Ended",
        "looped true 1 640, 360 true 0.5 Played DidLoop",
        "false 0 0, 0",
    ];
    assert_eq!(printed(Options { mode: "play".into(), ..Options::default() }, &source), wanted, "a client");
    // (ui/video-frames: a server's script waits for IsLoaded, then plays it)
    let server = Options { mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() };
    assert_eq!(printed(server, &source), wanted, "a server");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

/// A script's writes of Volume are held within 0 and 10 and of the roll-off distances at 0 or more, the two distances not held against
/// each other, and MaximumResolution refuses a game script's read and write (two sim sessions alike, r-interface's recording
/// rui-gui-2/video-values/20261219T173650)
#[test]
fn volume_and_roll_off_writes_are_held_and_maximum_resolution_is_internal() {
    let source = r#"
        local function Read(Writes)
            local Video = Instance.new("VideoFrame")
            for _, Write in Writes do
                (Video :: any)[Write[1]] = Write[2]
            end
            return string.format("%g %g %g", Video.Volume, Video.RollOffMinDistance, Video.RollOffMaxDistance)
        end
        print(Read({}))
        for _, Volume in { 0.5, 10, 50, 1000, -1 } do
            print("Volume", Volume, Read({ { "Volume", Volume } }))
        end
        print("Min -5", Read({ { "RollOffMinDistance", -5 } }))
        print("Min 20000", Read({ { "RollOffMinDistance", 20000 } }))
        print("Max -5", Read({ { "RollOffMaxDistance", -5 } }))
        print("Min 50 Max 20", Read({ { "RollOffMinDistance", 50 }, { "RollOffMaxDistance", 20 } }))
        local Video = Instance.new("VideoFrame") :: any
        print(pcall(function() return Video.MaximumResolution end))
        print(pcall(function() Video.MaximumResolution = Enum.VideoSampleSize.Small end))
    "#;
    let wanted = [
        "1 1 10000",
        "Volume 0.5 0.5 1 10000",
        "Volume 10 10 1 10000",
        "Volume 50 10 1 10000",
        "Volume 1000 10 1 10000",
        "Volume -1 0 1 10000",
        "Min -5 1 0 10000",
        "Min 20000 1 20000 10000",
        "Max -5 1 1 0",
        "Min 50 Max 20 1 50 20",
        "false The current thread cannot read 'MaximumResolution' (lacking capability InternalTest)",
        "false The current thread cannot write 'MaximumResolution' (lacking capability InternalTest)",
    ];
    assert_eq!(printed(Options { mode: "play".into(), ..Options::default() }, source), wanted, "a client");
    let server = Options { mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() };
    assert_eq!(printed(server, source), wanted, "a server");
}
