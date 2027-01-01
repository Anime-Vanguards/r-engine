//! Recorder checks: a scripted world, run frame by frame, recorded into a scene, a playback, the
//! events and the camera track.

#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInAnim as _;
#[allow(unused_imports)]
use r_engine::services::query::ClassFilterInWorld as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use crate::luau::prelude::*;
use rbx_dom_weak::types::Variant;
use serde_json::{Map, Value as Json, json};

use super::Recorder;
use crate::{
    Engine, Options,
    lua::{self as engine_lua, globals::CallOutcome},
    scheduler,
};

thread_local! {
    /// The camera track (camera.json) of this thread's last recording
    static LAST_CAMERA: std::cell::RefCell<Json> = const { std::cell::RefCell::new(Json::Null) };
    /// This thread's next recording lists the whole world at every walk ([`Recorder::walk_whole`]); and how many walks of its
    /// last recording kept a subtree
    static WHOLE_WALKS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static KEPT_WALKS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// The camera track of this thread's last [`record`]
fn last_camera() -> Json {
    LAST_CAMERA.with(|camera| camera.borrow().clone())
}

/// Runs `source` in a play-mode engine for `frames` frames at 60 a second, recording; returns the
/// output directory's files as read back.
#[inline(never)]
fn record(source: &str, frames: u32) -> (Json, Json, rbx_dom_weak::WeakDom, Json) {
    let (playback, events, scene, summary, _) = record_with(source, frames, false);
    (playback, events, scene, summary)
}

/// [`record`], also returning scene.rbxm's bytes; `walk_always`: the recorder walks the world every
/// frame instead of only after something was parented.
#[inline(never)]
fn record_with(source: &str, frames: u32, walk_always: bool) -> (Json, Json, rbx_dom_weak::WeakDom, Json, Vec<u8>) {
    record_prepared(Options { mode: "play".into(), ..Options::default() }, source, frames, walk_always, &|_| {})
}

/// [`record_with`] with the engine's options, and `prepare` run on the started engine before the harness (a mount, say).
#[inline(never)]
fn record_prepared(options: Options, source: &str, frames: u32, walk_always: bool, prepare: &dyn Fn(&Engine)) -> (Json, Json, rbx_dom_weak::WeakDom, Json, Vec<u8>) {
    let engine = Engine::new(options).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    prepare(&engine);
    let recorder = Recorder::install(&engine, 60.0);
    if walk_always {
        recorder.walk_every_frame();
    }
    if WHOLE_WALKS.with(|whole| whole.replace(false)) {
        recorder.walk_whole();
    }
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Harness")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
    // (a play run's harness Context.Join and Context.Leave: record/run.rs)
    if engine.options.mode == "play" {
        env.put("Context", crate::record::run::players_context(&lua, &engine)).expect("Context");
    }
    let function = lua.load_in("=Harness", source, &env).expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("harness failed: {message}");
    }
    recorder.sample(&engine, 0);
    for frame in 1..=frames {
        scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("frame");
        recorder.sample(&engine, frame);
    }
    // (a harness that fails while the frames are recorded fails the test; one still running after them records its window)
    if let CallOutcome::Failed(message, trace) = call.outcome().unwrap() {
        panic!("harness failed: {message}
{}", trace.unwrap_or_default());
    }
    let temp = crate::test_temp::Temp::new("record-test");
    let out = temp.join("out");
    let summary = recorder.write(&engine, &out, Map::new()).expect("write");
    KEPT_WALKS.with(|kept| kept.set(recorder.kept_walks()));
    let read = |name: &str| -> Json { serde_json::from_str(&std::fs::read_to_string(out.join(name)).unwrap()).unwrap() };
    let playback = read("playback.json");
    let events = read("events.json");
    LAST_CAMERA.with(|camera| *camera.borrow_mut() = read("camera.json"));
    let bytes = std::fs::read(out.join("scene.rbxm")).unwrap();
    let scene = rbx_binary::from_reader(bytes.as_slice()).expect("scene.rbxm");
    drop(lua);
    engine.teardown();
    (playback, events, scene, summary, bytes)
}

fn find<'a>(list: &'a Json, test: impl Fn(&Json) -> bool) -> Vec<&'a Json> {
    find_dyn(list, &test)
}

#[inline(never)]
fn find_dyn<'a>(list: &'a Json, test: &dyn Fn(&Json) -> bool) -> Vec<&'a Json> {
    list.as_array().map(|items| items.iter().filter(|item| test(item)).collect()).unwrap_or_default()
}

/// The moves of `target` in the playback: each one's moment and new parent
fn parents(playback: &Json, target: &str) -> Vec<(f64, String)> {
    find(&playback["actions"], |a| a["target"] == target && a["parent"].is_string())
        .iter()
        .map(|a| (a["at"].as_f64().unwrap(), a["parent"].as_str().unwrap().to_string()))
        .collect()
}

#[inline(never)]
fn instance<'a>(dom: &'a rbx_dom_weak::WeakDom, path: &[&str]) -> &'a rbx_dom_weak::Instance {
    let mut current = dom.root();
    for name in path {
        let child = current.children().iter().map(|r| dom.get_by_ref(*r).unwrap()).find(|c| c.name == *name);
        current = child.unwrap_or_else(|| panic!("no {name} in {path:?}"));
    }
    current
}

#[test]
fn a_scripted_world_plays_back() {
    let (playback, events, scene, summary) = record(
        r#"
        local TweenService = game:GetService("TweenService")
        local Folder = Instance.new("Folder")
        Folder.Name = "Effect"
        Folder.Parent = workspace
        -- in the world from the start, then moved by a tween
        local Mover = Instance.new("Part")
        Mover.Name = "Mover"
        Mover.Anchored = true
        Mover.Size = Vector3.new(2, 2, 2)
        Mover.CFrame = CFrame.new(0, 0, 0)
        Mover.Parent = Folder
        local Emitter = Instance.new("ParticleEmitter")
        Emitter.Rate = 0
        Emitter.Parent = Mover
        TweenService:Create(Mover, TweenInfo.new(0.25, Enum.EasingStyle.Linear), {CFrame = CFrame.new(0, 10, 0)}):Play()
        -- two siblings of one name
        for _ = 1, 2 do
            local Twin = Instance.new("Part")
            Twin.Name = "Twin"
            Twin.Parent = Folder
        end
        -- in the world from the start until Debris takes it
        local Shard = Instance.new("Part")
        Shard.Name = "Shard"
        Shard.Parent = Folder
        game:GetService("Debris"):AddItem(Shard, 0.3)
        task.delay(0.1, function()
            Emitter:Emit(12)
            print("emitted")
        end)
        -- appears later, with a ground decal on its face, then leaves
        task.delay(0.2, function()
            local Plate = Instance.new("Part")
            Plate.Name = "Plate"
            Plate.Transparency = 1
            Plate.Size = Vector3.new(8, 0.1, 8)
            local Gui = Instance.new("SurfaceGui")
            Gui.Face = Enum.NormalId.Top
            local Image = Instance.new("ImageLabel")
            Image.Size = UDim2.fromScale(0.5, 0.5)
            Image.Image = "rbxassetid://1"
            Image.Parent = Gui
            Gui.Parent = Plate
            local Corner = Instance.new("UICorner")
            Corner.CornerRadius = UDim.new(1, 0)
            Corner.Parent = Image
            Plate.Parent = Folder
            TweenService:Create(Image, TweenInfo.new(0.1, Enum.EasingStyle.Linear), {ImageTransparency = 1, Size = UDim2.fromScale(1, 1)}):Play()
            task.delay(0.2, function()
                Plate:Destroy()
            end)
        end)
        workspace.CurrentCamera.CFrame = CFrame.new(0, 5, 20)
        "#,
        36,
    );
    // the scene: every instance as it appeared, siblings of one name told apart
    let mover = instance(&scene, &["Effect", "Mover"]);
    assert!(matches!(mover.properties.get(&"CFrame".into()), Some(Variant::CFrame(c)) if c.position.y == 0.0));
    instance(&scene, &["Effect", "Twin"]);
    instance(&scene, &["Effect", "Twin~2"]);
    let plate = instance(&scene, &["Effect", "Plate"]);
    assert_eq!(plate.properties.get(&"Transparency".into()), Some(&Variant::Float32(1.0)), "hidden until it appears");
    let gui = instance(&scene, &["Effect", "Plate", "SurfaceGui"]);
    assert_eq!(gui.properties.get(&"Enabled".into()), Some(&Variant::Bool(false)), "hidden until it appears");
    let corner = instance(&scene, &["Effect", "Plate", "SurfaceGui", "ImageLabel", "UICorner"]);
    // (saved as its four corners, as rbx-dom's database migrates CornerRadius when a file is read)
    for property in ["TopLeftRadius", "TopRightRadius", "BottomRightRadius", "BottomLeftRadius"] {
        assert_eq!(corner.properties.get(&property.into()), Some(&Variant::UDim(rbx_dom_weak::types::UDim::new(1.0, 0))), "{property}");
    }
    assert_eq!(corner.properties.get(&"CornerRadius".into()), None, "a view no file holds");
    assert!(scene.root().children().iter().all(|r| scene.get_by_ref(*r).unwrap().class != "Camera"), "the camera is not in the scene");

    // motion of the tweened part: keys from 0 to 0.25 s, 10 studs up at the end
    let motion = find(&playback["motion"], |m| m["target"] == "Effect.Mover");
    assert_eq!(motion.len(), 1, "{}", playback["motion"]);
    let keys = motion[0]["keys"].as_array().unwrap();
    let last = keys.last().unwrap();
    assert!((last["at"].as_f64().unwrap() - 0.25).abs() < 0.02 && (last["cframe"][1].as_f64().unwrap() - 10.0).abs() < 1e-3, "{last}");
    // the emit at its frame (a task.delay resumes at the first frame at or after it)
    let emits = find(&playback["actions"], |a| a["emit"].is_number());
    assert_eq!(emits.len(), 1);
    assert_eq!(emits[0]["target"], "Effect.Mover.ParticleEmitter");
    assert_eq!(emits[0]["emit"], 12);
    assert!((emits[0]["at"].as_f64().unwrap() - 0.1).abs() < 0.02);
    // the plate shows at 0.2 s and hides when destroyed, the GUI with it
    let plate_sets = find(&playback["actions"], |a| a["target"] == "Effect.Plate");
    assert!(plate_sets.is_empty(), "a part at Transparency 1 has nothing to show: {plate_sets:?}");
    let gui_sets = find(&playback["actions"], |a| a["target"] == "Effect.Plate.SurfaceGui");
    let enabled: Vec<(f64, bool)> = gui_sets.iter().map(|a| (a["at"].as_f64().unwrap(), a["set"]["Enabled"].as_bool().unwrap())).collect();
    assert_eq!(enabled.len(), 2, "{gui_sets:?}");
    assert!(enabled[0].1 && (enabled[0].0 - 0.2).abs() < 0.02 && !enabled[1].1 && (enabled[1].0 - 0.4).abs() < 0.03, "{enabled:?}");
    // the part Debris removes hides when it goes
    let shard: Vec<(f64, f64)> = find(&playback["actions"], |a| a["target"] == "Effect.Shard").iter().map(|a| (a["at"].as_f64().unwrap(), a["set"]["Transparency"].as_f64().unwrap())).collect();
    assert!(shard.len() == 1 && (shard[0].0 - 0.3).abs() < 0.03 && shard[0].1 == 1.0, "{shard:?}");
    // the image's tweens: UDim2 sizes and transparency keyed while they change
    let tweens = find(&playback["tweens"], |t| t["target"] == "Effect.Plate.SurfaceGui.ImageLabel");
    let size = tweens.iter().find(|t| t["property"] == "Size").expect("a Size tween");
    let size_keys = size["keys"].as_array().unwrap();
    // (the tween's first step lands in the frame the plate appears in, as in Roblox: the file holds it)
    let first = size_keys.first().unwrap()["value"][0].as_f64().unwrap();
    assert!(first > 0.5 && first < 0.7, "{size}");
    assert_eq!(size_keys.last().unwrap()["value"], serde_json::json!([1.0, 0, 1.0, 0]));
    assert!(tweens.iter().any(|t| t["property"] == "ImageTransparency"));
    // events and summary
    let output = find(&events["output"], |o| o["message"] == "emitted");
    assert_eq!(output.len(), 1);
    assert_eq!(summary["frames"], 37);
    assert!(summary["unsupported"].as_array().unwrap().is_empty(), "{summary}");
}

/// WireframeHandleAdornment: it "begins empty"; AddLine adds "a line to the wireframe adornment from a starting point to an ending
/// point, both defined as a Vector3 relative to the center of the Adornee"; AddPath's "path can be closed (ending point connected to
/// starting point) by setting the loop parameter to true"; Color3 and Thickness "only affect subsequent draws and do not update lines
/// already drawn"; Clear "instantly clears all lines and text". The recording carries the lines as `WireframeLines` sets (from the
/// frame the adornment appears, then at each change), which r-object draws.
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/WireframeHandleAdornment
#[test]
fn a_wireframes_lines_are_recorded() {
    let (playback, _, _, _) = record(
        r#"
        local Post = Instance.new("Part")
        Post.Name = "Post"
        Post.Anchored = true
        Post.Parent = workspace
        local Wire = Instance.new("WireframeHandleAdornment")
        Wire.Name = "Wire"
        Wire.Adornee = Post
        Wire.Color3 = Color3.new(1, 0, 0)
        Wire.Thickness = 2
        Wire:AddLine(Vector3.zero, Vector3.new(1, 0, 0))
        Wire.Parent = Post
        task.delay(0.1, function()
            Wire.Color3 = Color3.new(0, 1, 0)
            Wire.Thickness = 3
            Wire:AddPath({ Vector3.zero, Vector3.yAxis, Vector3.zAxis }, true)
        end)
        task.delay(0.2, function()
            Wire:Clear()
        end)
        "#,
        20,
    );
    let sets: Vec<&str> = find(&playback["actions"], |action| action["target"] == "Post.Wire" && action["set"]["WireframeLines"].is_string())
        .iter()
        .map(|action| action["set"]["WireframeLines"].as_str().unwrap())
        .collect();
    let red = "0 0 0 1 0 0 1 0 0 0 2\n";
    let path = "0 0 0 0 1 0 0 1 0 0 3\n0 1 0 0 0 1 0 1 0 0 3\n0 0 1 0 0 0 0 1 0 0 3\n";
    assert_eq!(sets, vec![red.to_string(), format!("{red}{path}"), String::new()]);
}

#[test]
fn lighting_additions_play_in_the_lighting() {
    let (playback, _, scene, _) = record(
        r#"
        local Lighting = game:GetService("Lighting")
        task.delay(0.1, function()
            local Flash = Instance.new("ColorCorrectionEffect")
            Flash.Name = "Flash"
            Flash.Brightness = 0.5
            Flash.Parent = Lighting
            Lighting.ExposureCompensation = 2
            task.delay(0.1, function()
                Flash:Destroy()
                Lighting.ExposureCompensation = 0
            end)
        end)
        "#,
        20,
    );
    instance(&scene, &["~Lighting", "Flash"]);
    let parents = find(&playback["actions"], |a| a["target"] == "~Lighting.Flash" && a["parent"].is_string());
    let moves: Vec<&str> = parents.iter().map(|a| a["parent"].as_str().unwrap()).collect();
    assert_eq!(moves, ["Lighting", "~Lighting"]);
    let exposure = find(&playback["actions"], |a| a["target"] == "Lighting" && a["set"]["ExposureCompensation"].is_number());
    let values: Vec<f64> = exposure.iter().map(|a| a["set"]["ExposureCompensation"].as_f64().unwrap()).collect();
    assert_eq!(values, [2.0, 0.0]);
}

/// The engine's Lighting before the run stands in for the place's, which the renderer's stage draws, so
/// every write of the run plays: what the harness writes before frame 0 (its setup) plays from frame 0,
/// a write of the value the engine held plays too, and a tween holds
/// the stage's value (`{"initial": true}`) until the run first changes the property. GlobalShadows and
/// ShadowSoftness play as the other Lighting properties do.
#[test]
fn lighting_writes_before_the_first_frame_play_from_it() {
    let (playback, _, _, summary) = record(
        r#"
        local Lighting = game:GetService("Lighting")
        local Held = Lighting.GlobalShadows
        Lighting.GlobalShadows = Held
        Lighting.Brightness = 0.5
        Lighting.ShadowSoftness = 0.6
        task.delay(0.1, function()
            Lighting.GlobalShadows = not Held
            Lighting.ShadowSoftness = 1
            Lighting.Brightness = 0.5
            game:GetService("TweenService"):Create(Lighting, TweenInfo.new(0.05, Enum.EasingStyle.Linear), {ExposureCompensation = 1}):Play()
        end)
        "#,
        16,
    );
    let sets = |property: &str| -> Vec<(f64, Json)> {
        find(&playback["actions"], |a| a["target"] == "Lighting" && !a["set"][property].is_null()).iter().map(|a| (a["at"].as_f64().unwrap(), a["set"][property].clone())).collect()
    };
    let shadows = sets("GlobalShadows");
    assert_eq!(shadows.len(), 2, "the held value written back, then its opposite: {shadows:?}");
    assert!(shadows[0].1.is_boolean() && shadows[1].1.is_boolean() && shadows[0].1 != shadows[1].1, "{shadows:?}");
    assert!(shadows[0].0 == 0.0 && shadows[1].0 > 0.0, "{shadows:?}");
    let brightness = sets("Brightness");
    assert_eq!(brightness.len(), 1, "a write of the value the run last wrote plays nothing: {brightness:?}");
    assert_eq!((brightness[0].0, brightness[0].1.as_f64().unwrap()), (0.0, 0.5));
    let softness: Vec<(f64, f64)> = sets("ShadowSoftness").iter().map(|(at, value)| (*at, value.as_f64().unwrap())).collect();
    assert_eq!(softness.len(), 2, "{softness:?}");
    assert_eq!(softness[0].0, 0.0);
    assert!((softness[0].1 - 0.6).abs() < 1e-5 && (softness[1].1 - 1.0).abs() < 1e-5, "{softness:?}");
    let tweens = find(&playback["tweens"], |t| t["target"] == "Lighting");
    assert_eq!(tweens.len(), 1, "{tweens:?}");
    let keys = tweens[0]["keys"].as_array().unwrap();
    assert_eq!(tweens[0]["property"], "ExposureCompensation");
    assert_eq!(keys[0]["value"], serde_json::json!({ "initial": true }), "{keys:?}");
    assert!(keys[0]["at"].as_f64().unwrap() > 0.0, "{keys:?}");
    assert_eq!(keys.last().unwrap()["value"].as_f64(), Some(1.0), "{keys:?}");
    assert!(summary["unsupported"].as_array().unwrap().is_empty(), "{summary}");
}

/// A run whose Lighting no place's stands for (a harness alone here) states it in the scene, as a place file holds a Lighting,
/// as the first frame found it: a 0.747 client's values in a place that saves no Lighting (issue 88; reflection.rs
/// `default_supplement`), with what the harness's setup wrote, and no Technology, UniqueId or HistoryId. r-object drew such a
/// recording in its own default light, where a ClockTime-6.5 sun stood 42 degrees off the run's (latitude 0 against 41.7333).
/// The playback's sets play on it; a world root named Lighting gives the name up. A place's Lighting (a value, a child, an
/// attribute, or clouds in the Terrain) is r-object's stage (`--lighting-from`), and the scene holds none, as before.
#[test]
fn a_run_that_no_place_lights_states_its_lighting() {
    let source = r#"
        local Lighting = game:GetService("Lighting")
        Lighting.ClockTime = 6.5
        local Root = Instance.new("Model")
        Root.Name = "Lighting"
        Root.Parent = workspace
        task.delay(0.04, function()
            Lighting.Brightness = 3
        end)
    "#;
    let (playback, _, scene, _, _) = record_with(source, 6, false);
    let roots: Vec<&rbx_dom_weak::Instance> = scene.root().children().iter().map(|r| scene.get_by_ref(*r).unwrap()).collect();
    let lightings: Vec<&&rbx_dom_weak::Instance> = roots.iter().filter(|root| root.class == "Lighting").collect();
    assert_eq!(lightings.len(), 1, "{:?}", roots.iter().map(|root| (&root.class, &root.name)).collect::<Vec<_>>());
    let lighting = lightings[0];
    assert_eq!(lighting.name, "Lighting");
    assert!(lighting.children().is_empty());
    let value = |name: &str| lighting.properties.get(&rbx_dom_weak::ustr(name)).cloned();
    let grey = Variant::Color3(rbx_dom_weak::types::Color3::new(0.5, 0.5, 0.5));
    let expected = [
        ("GeographicLatitude", Variant::Float32(41.7333)),
        ("TimeOfDay", Variant::String("06:30:00".into())),
        ("Brightness", Variant::Float32(1.0)),
        ("Ambient", grey.clone()),
        ("OutdoorAmbient", grey),
        ("EnvironmentDiffuseScale", Variant::Float32(0.0)),
        ("EnvironmentSpecularScale", Variant::Float32(0.0)),
        ("ShadowSoftness", Variant::Float32(0.5)),
        ("GlobalShadows", Variant::Bool(false)),
        ("ExposureCompensation", Variant::Float32(0.0)),
        ("LightingStyle", Variant::Enum(rbx_dom_weak::types::Enum::from_u32(0))),
        ("PrioritizeLightingQuality", Variant::Bool(true)),
    ];
    for (name, want) in expected {
        assert_eq!(value(name), Some(want), "{name}");
    }
    // (ClockTime is a view of TimeOfDay, which a place file holds: r-object reads a ClockTime first, and a stale one put it at midnight)
    let mut names: Vec<&str> = lighting.properties.keys().map(|name| name.as_str()).collect();
    names.sort_unstable();
    for absent in ["Technology", "UniqueId", "HistoryId", "ClockTime", "ShadowColor"] {
        assert_eq!(value(absent), None, "{absent}: {names:?}");
    }
    assert_eq!(instance(&scene, &["Lighting~2"]).class, "Model", "a world root named Lighting gives the name up");
    // a run that writes no time holds the class default's
    let (_, _, quiet, _, _) = record_with("", 1, false);
    let quiet = instance(&quiet, &["Lighting"]);
    assert_eq!(quiet.properties.get(&rbx_dom_weak::ustr("TimeOfDay")), Some(&Variant::String("14:00:00".into())));
    assert_eq!(quiet.properties.get(&rbx_dom_weak::ustr("ClockTime")), None);
    let sets = |property: &str| -> Vec<(f64, Json)> {
        find(&playback["actions"], |a| a["target"] == "Lighting" && !a["set"][property].is_null()).iter().map(|a| (a["at"].as_f64().unwrap(), a["set"][property].clone())).collect()
    };
    assert_eq!(sets("ClockTime"), [(0.0, json!(6.5))], "the setup's write plays at frame 0 as before");
    let brightness = sets("Brightness");
    assert!(brightness.len() == 1 && brightness[0].0 > 0.0 && brightness[0].1 == json!(3.0), "{brightness:?}");

    // a place's Lighting is r-object's stage
    let lighting_of = |engine: &Engine| crate::services::find_service(engine, engine.world().game, "Lighting").expect("Lighting");
    // (what a place gives, and how the engine gets it before the run)
    type Placed<'a> = (&'a str, &'a dyn Fn(&Engine));
    let placed: [Placed; 4] = [
        ("a value", &|engine: &Engine| {
            let lighting = lighting_of(engine);
            let name = engine.reflection.name_id("GeographicLatitude").unwrap();
            crate::instance::raw_set_silent(&mut engine.state.borrow_mut(), &engine.reflection, lighting, name, crate::value::Value::Number(27.13));
        }),
        ("a child", &|engine: &Engine| {
            let lighting = lighting_of(engine);
            let hooks = engine.hooks.borrow();
            let mut state = engine.state.borrow_mut();
            let sky = crate::instance::create_named(&mut state, &engine.reflection, engine.reflection.class_id("Sky").unwrap(), "Sky");
            crate::instance::set_parent(&mut state, &engine.reflection, &hooks, sky, Some(lighting)).expect("parent");
        }),
        ("an attribute", &|engine: &Engine| {
            let lighting = lighting_of(engine);
            crate::instance::set_attribute(&mut engine.state.borrow_mut(), &engine.reflection, lighting, crate::value::Str::from("Mood"), crate::value::Value::Number(1.0));
        }),
        ("the Terrain's clouds", &|engine: &Engine| {
            let terrain = crate::world::terrain(engine, engine.world().workspace).expect("Terrain");
            let mut state = engine.state.borrow_mut();
            let clouds = crate::instance::create_named(&mut state, &engine.reflection, engine.reflection.class_id("Clouds").unwrap(), "Clouds");
            state.dom.attach(clouds, terrain);
        }),
    ];
    for (what, prepare) in placed {
        let (playback, _, scene, _, _) = record_prepared(Options { mode: "play".into(), ..Options::default() }, source, 6, false, prepare);
        assert!(scene.descendants().all(|instance| instance.class != "Lighting"), "{what}: the scene holds no Lighting");
        assert_eq!(instance(&scene, &["Lighting"]).class, "Model", "{what}: the world root keeps its name");
        assert!(find(&playback["actions"], |a| a["target"] == "Lighting" && a["set"]["ClockTime"] == json!(6.5)).len() == 1, "{what}: the setup's write plays");
    }
}

/// The Terrain's Clouds play on `Workspace.Terrain.Clouds` as Lighting's own properties play on
/// `Lighting`: the place's (a Studio-only placeholder, at the engine's defaults) stand in for the clouds
/// the renderer's stage draws, so every write of the run plays, its setup's at frame 0, a write of the
/// value the engine held too, and a tween holds the stage's value until it first changes the property.
/// A Clouds is never recorded as an instance, and one outside the Terrain draws nothing.
#[test]
fn terrain_cloud_writes_play_on_the_stages_clouds() {
    let run = |source: &str, place_clouds: bool| -> (Json, rbx_dom_weak::WeakDom, Json) {
        let (playback, _, scene, summary, _) = record_prepared(Options { mode: "play".into(), ..Options::default() }, source, 16, false, &|engine| {
            if place_clouds {
                let terrain = crate::world::terrain(engine, engine.world().workspace).expect("Terrain");
                let mut state = engine.state.borrow_mut();
                let class = engine.reflection.class_id("Clouds").unwrap();
                let id = crate::instance::create_named(&mut state, &engine.reflection, class, "Clouds");
                state.dom.at_mut(id).set_flag(crate::dom::flags::STUDIO_ONLY, true);
                state.dom.attach(id, terrain);
            }
        });
        (playback, scene, summary)
    };
    let sets = |playback: &Json, property: &str| -> Vec<(f64, Json)> {
        find(&playback["actions"], |a| a["target"] == "Workspace.Terrain.Clouds" && !a["set"][property].is_null()).iter().map(|a| (a["at"].as_f64().unwrap(), a["set"][property].clone())).collect()
    };
    let (playback, scene, summary) = run(
        r#"
        local Clouds = workspace.Terrain:FindFirstChildOfClass("Clouds")
        local Held = Clouds.Enabled
        Clouds.Enabled = Held
        Clouds.Color = Color3.fromRGB(70, 74, 88)
        Clouds.Cover = 0.95
        local Stray = Instance.new("Clouds")
        Stray.Parent = workspace
        Stray.Cover = 0.1
        task.delay(0.1, function()
            Clouds.Cover = 0.95
            game:GetService("TweenService"):Create(Clouds, TweenInfo.new(0.05, Enum.EasingStyle.Linear), {Density = 0.2}):Play()
        end)
        "#,
        true,
    );
    let enabled = sets(&playback, "Enabled");
    assert_eq!(enabled, vec![(0.0, Json::Bool(true))], "the held value written back plays at frame 0");
    let color = sets(&playback, "Color");
    assert_eq!(color.len(), 1, "{color:?}");
    let rgb: Vec<f64> = color[0].1.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert!(color[0].0 == 0.0 && (rgb[0] - 70.0 / 255.0).abs() < 1e-4 && (rgb[2] - 88.0 / 255.0).abs() < 1e-4, "{color:?}");
    let cover = sets(&playback, "Cover");
    assert_eq!(cover.len(), 1, "a write of the value the run last wrote plays nothing: {cover:?}");
    assert!(cover[0].0 == 0.0 && (cover[0].1.as_f64().unwrap() - 0.95).abs() < 1e-5, "{cover:?}");
    let tweens = find(&playback["tweens"], |t| t["target"] == "Workspace.Terrain.Clouds");
    assert_eq!(tweens.len(), 1, "{tweens:?}");
    assert_eq!(tweens[0]["property"], "Density");
    let keys = tweens[0]["keys"].as_array().unwrap();
    assert_eq!(keys[0]["value"], serde_json::json!({ "initial": true }), "{keys:?}");
    assert!(keys[0]["at"].as_f64().unwrap() > 0.0, "{keys:?}");
    assert!((keys.last().unwrap()["value"].as_f64().unwrap() - 0.2).abs() < 1e-5, "{keys:?}");
    // (but the local player's DisplayName, set at frame 0)
    assert!(find(&playback["actions"], |a| a["target"] != "Workspace.Terrain.Clouds" && a["target"] != "~Players.Player").is_empty(), "the stray Clouds plays nothing: {}", playback["actions"]);
    assert!(scene.descendants().all(|instance| instance.class != "Clouds"), "no Clouds is recorded as an instance");
    assert!(summary["unsupported"].as_array().unwrap().is_empty(), "{summary}");

    // clouds the run makes in the Terrain are the Terrain's too
    let (playback, scene, _) = run(
        r#"
        local Clouds = Instance.new("Clouds")
        Clouds.Cover = 0.3
        Clouds.Parent = workspace.Terrain
        "#,
        false,
    );
    let cover = sets(&playback, "Cover");
    assert!(cover.len() == 1 && cover[0].0 == 0.0 && (cover[0].1.as_f64().unwrap() - 0.3).abs() < 1e-5, "{cover:?}");
    assert!(scene.descendants().all(|instance| instance.class != "Clouds"), "no Clouds is recorded as an instance");
}

/// A Glass part still draws at Transparency 1 when a Highlight is under it (r-object's notes, glass-quirks),
/// so one that appears later and is destroyed leaves the world before and after instead of turning
/// Transparency 1: the house's distortion bubbles (a disabled Highlight under each) otherwise hung on
/// at their last size, hiding the windows, particles and GUIs behind them for the rest of the run.
#[test]
fn glass_parts_leave_the_world_while_they_are_gone() {
    let (playback, _, scene, _) = record(
        r#"
        local Folder = Instance.new("Folder")
        Folder.Name = "Effect"
        Folder.Parent = workspace
        task.delay(0.1, function()
            local Bubble = Instance.new("Part")
            Bubble.Name = "Bubble"
            Bubble.Shape = Enum.PartType.Ball
            Bubble.Material = Enum.Material.Glass
            Bubble.Transparency = 3
            local Highlight = Instance.new("Highlight")
            Highlight.Enabled = false
            Highlight.Parent = Bubble
            Bubble.Parent = Folder
            local Pane = Instance.new("Part")
            Pane.Name = "Pane"
            Pane.Parent = Folder
            task.delay(0.1, function()
                Bubble:Destroy()
                Pane:Destroy()
            end)
        end)
        "#,
        20,
    );
    let bubble = instance(&scene, &["Effect", "Bubble"]);
    assert_eq!(bubble.properties.get(&"Transparency".into()), Some(&Variant::Float32(3.0)), "the file keeps its own transparency");
    let moves: Vec<(f64, String)> = find(&playback["actions"], |a| a["target"] == "Effect.Bubble" && a["parent"].is_string())
        .iter()
        .map(|a| (a["at"].as_f64().unwrap(), a["parent"].as_str().unwrap().to_string()))
        .collect();
    assert_eq!(moves.len(), 3, "out at the start, in when it appears, out when destroyed: {moves:?}");
    assert!(moves[0].0 == 0.0 && moves[0].1.is_empty(), "{moves:?}");
    assert!((moves[1].0 - 0.1).abs() < 0.02 && moves[1].1 == "Effect", "{moves:?}");
    assert!((moves[2].0 - 0.2).abs() < 0.03 && moves[2].1.is_empty(), "{moves:?}");
    let hides = find(&playback["actions"], |a| a["target"] == "Effect.Bubble" && a["set"]["Transparency"].is_number());
    assert!(hides.is_empty(), "Glass is not hidden by Transparency: {hides:?}");
    // a part of another material still hides by Transparency 1
    let pane: Vec<f64> = find(&playback["actions"], |a| a["target"] == "Effect.Pane" && a["set"]["Transparency"].is_number())
        .iter()
        .map(|a| a["set"]["Transparency"].as_f64().unwrap())
        .collect();
    assert_eq!(pane, [0.0, 1.0]);
}

/// A Glass part comes back at the Transparency written while it was out of the world, its own or the client's modifier
#[test]
fn glass_comes_back_at_the_transparency_written_while_it_was_away() {
    let (playback, _, _, _) = record(
        r#"
        local function Pane(Name)
            local Part = Instance.new("Part")
            Part.Name = Name
            Part.Material = Enum.Material.Glass
            Part.Transparency = 0.25
            Part.Parent = workspace
            return Part
        end
        local Own, Modified, Same = Pane("Own"), Pane("Modified"), Pane("Same")
        task.spawn(function()
            for _ = 1, 3 do task.wait() end
            Own.Parent, Modified.Parent, Same.Parent = nil, nil, nil
            task.wait()
            Own.Transparency = 0.75
            Modified.LocalTransparencyModifier = 0.5
            for _ = 1, 3 do task.wait() end
            Own.Parent, Modified.Parent, Same.Parent = workspace, workspace, workspace
        end)
        "#,
        15,
    );
    let sets = |name: &str| -> Vec<f64> { find(&playback["actions"], |a| a["target"] == name && a["set"]["Transparency"].is_number()).iter().map(|a| a["set"]["Transparency"].as_f64().unwrap()).collect() };
    assert_eq!(sets("Own"), [0.75], "{playback}");
    assert_eq!(sets("Modified"), [0.625], "{playback}");
    assert!(sets("Same").is_empty(), "{playback}");
}

#[test]
fn highlights_enter_and_leave_the_world_even_when_disabled() {
    let (playback, _, scene, _) = record(
        r#"
        local model = Instance.new("Model")
        model.Name = "Effect"
        local part = Instance.new("Part")
        part.Anchored = true
        part.Transparency = 1
        part.Parent = model
        local glow = Instance.new("Highlight")
        glow.Enabled = false
        glow.Parent = model
        task.delay(0.06, function() model.Parent = workspace end)
        task.delay(0.12, function() glow.Enabled = true end)
        task.delay(0.18, function() glow.Enabled = false end)
        task.delay(0.24, function() model.Parent = nil end)
        task.delay(0.30, function() model.Parent = workspace end)
        task.delay(0.36, function() model:Destroy() end)
        "#,
        30,
    );
    let glow = instance(&scene, &["Effect", "Highlight"]);
    assert_eq!(glow.properties.get(&"Enabled".into()), Some(&Variant::Bool(false)));
    let target = "Effect.Highlight";
    let moves = find(&playback["actions"], |a| a["target"] == target && a["parent"].is_string());
    let names: Vec<_> = moves.iter().map(|a| a["parent"].as_str().unwrap()).collect();
    assert_eq!(names, ["", "Effect", "", "Effect", ""], "{moves:?}");
    for (action, at) in moves.iter().zip([0.0, 0.06, 0.24, 0.30, 0.36]) {
        assert!((action["at"].as_f64().unwrap() - at).abs() < 0.02, "{action:?}");
    }
    let switches = find(&playback["actions"], |a| a["target"] == target && a["enabled"].is_boolean());
    let values: Vec<_> = switches.iter().map(|a| a["enabled"].as_bool().unwrap()).collect();
    assert_eq!(values, [true, false], "{switches:?}");
    for (action, at) in switches.iter().zip([0.12, 0.18]) {
        assert!((action["at"].as_f64().unwrap() - at).abs() < 0.02, "{action:?}");
    }
}

/// A post effect in the camera draws as one in Lighting (measured in Studio), so it plays there:
/// an effect can light its impact with a BloomEffect in workspace.CurrentCamera. The camera's
/// other children stay roots of the scene.
#[test]
fn camera_post_effects_play_in_the_lighting() {
    let (playback, _, scene, _) = record(
        r#"
        local Camera = workspace.CurrentCamera
        local Bloom = Instance.new("BloomEffect")
        Bloom.Name = "ImpactBloom"
        Bloom.Enabled = false
        Bloom.Parent = Camera
        local Part = Instance.new("Part")
        Part.Name = "Near"
        Part.Parent = Camera
        task.delay(0.1, function()
            Bloom.Enabled = true
            task.delay(0.1, function()
                Bloom:Destroy()
            end)
        end)
        "#,
        20,
    );
    instance(&scene, &["~Lighting", "ImpactBloom"]);
    instance(&scene, &["Near"]);
    let parents = find(&playback["actions"], |a| a["target"] == "~Lighting.ImpactBloom" && a["parent"].is_string());
    let moves: Vec<&str> = parents.iter().map(|a| a["parent"].as_str().unwrap()).collect();
    assert_eq!(moves, ["Lighting", "~Lighting"]);
    assert_eq!(find(&playback["actions"], |a| a["target"] == "~Lighting.ImpactBloom" && a["set"]["Enabled"] == true).len(), 1);
}

/// A Highlight in the camera is over nothing until it names an Adornee (a game marks whose turn it is with one): it is in the recorded world only while it
/// does. At the scene's root it would be over every part.
#[test]
fn a_highlight_in_the_camera_is_there_only_with_an_adornee() {
    let (playback, _, scene, _) = record(
        r#"
        local Unit = Instance.new("Model")
        Unit.Name = "Unit"
        Unit.Parent = workspace
        local Part = Instance.new("Part")
        Part.Anchored = true
        Part.Parent = Unit
        local Marker = Instance.new("Highlight")
        Marker.Name = "Marker"
        Marker.Enabled = false
        Marker.Parent = workspace.CurrentCamera
        local Never = Marker:Clone()
        Never.Name = "Never"
        Never.Parent = workspace.CurrentCamera
        task.delay(0.1, function()
            Marker.Adornee = Unit
            task.delay(0.1, function()
                Marker.Adornee = nil
            end)
        end)
        "#,
        20,
    );
    instance(&scene, &["Marker"]);
    assert!(scene.root().children().iter().all(|&id| scene.get_by_ref(id).unwrap().name != "Never"), "over nothing the whole run");
    let moves = find(&playback["actions"], |a| a["target"] == "Marker" && a["parent"].is_string());
    let times: Vec<f64> = moves.iter().map(|a| a["at"].as_f64().unwrap()).collect();
    assert_eq!(moves.iter().map(|a| a["parent"].as_str().unwrap().is_empty()).collect::<Vec<_>>(), [true, false, true], "{moves:?}");
    assert!(times[0] == 0.0 && (times[1] - 0.1).abs() < 0.02 && (times[2] - 0.2).abs() < 0.03, "{moves:?}");
}

/// The camera track's keys: (time, position, field of view).
fn camera_keys(track: &Json) -> Vec<(f64, [f64; 3], f64)> {
    track
        .as_array()
        .unwrap()
        .iter()
        .map(|key| {
            let cframe = key["cframe"].as_array().unwrap();
            let at = |i: usize| cframe[i].as_f64().unwrap();
            (key["at"].as_f64().unwrap(), [at(0), at(1), at(2)], key["fov"].as_f64().unwrap())
        })
        .collect()
}

/// The camera track follows the camera a client draws from: Workspace.CurrentCamera after the render step, wherever it is. A
/// script's switch to another camera, a camera with no parent made current (drawn that frame; the simulation step puts the
/// engine's new Camera in its place the next), measured on a rendered 0.747 client.
#[test]
fn the_camera_track_follows_the_current_camera() {
    record(
        r#"
        local Start = workspace.CurrentCamera
        Start.CameraType = Enum.CameraType.Scriptable
        Start.CFrame = CFrame.new(0, 5, 20)
        local Other = Instance.new("Camera")
        Other.CFrame = CFrame.new(100, 5, 0)
        Other.FieldOfView = 40
        Other.Parent = workspace
        task.delay(0.05, function()
            workspace.CurrentCamera = Other
        end)
        task.delay(0.1, function()
            local Loose = Instance.new("Camera")
            Loose.CFrame = CFrame.new(-50, 5, 0)
            workspace.CurrentCamera = Loose
        end)
        "#,
        12,
    );
    let keys = camera_keys(&last_camera());
    let at: Vec<f64> = keys.iter().map(|key| (key.0 * 60.0).round()).collect();
    let positions: Vec<[f64; 3]> = keys.iter().map(|key| key.1).collect();
    let fovs: Vec<f64> = keys.iter().map(|key| key.2).collect();
    assert_eq!(positions, [[0.0, 5.0, 20.0], [100.0, 5.0, 0.0], [-50.0, 5.0, 0.0], [0.0, 20.0, 20.0]], "{keys:?}");
    assert_eq!(fovs, [70.0, 40.0, 70.0, 70.0], "{keys:?}");
    assert_eq!(at, [0.0, 3.0, 6.0, 7.0], "the switch's frame, the loose camera's, the engine's camera the frame after: {keys:?}");
}

/// What a client draws of cameras (a rendered 0.747 client): the children of any Camera in the Workspace (current or not, in a
/// folder too), none of a camera out of it, the CurrentCamera's post effects wherever it is, no other camera's; with no
/// CurrentCamera at the render step, the frame is drawn from a new Camera's view.
#[test]
fn what_a_client_draws_of_cameras_is_recorded() {
    let (_, _, scene, _) = record(
        r#"
        local Rig = Instance.new("Folder")
        Rig.Name = "Rig"
        Rig.Parent = workspace
        local Side = Instance.new("Camera")
        Side.Name = "Side"
        Side.Parent = Rig
        local Held = Instance.new("Part")
        Held.Name = "Held"
        Held.Anchored = true
        Held.Parent = Side
        local SideGrade = Instance.new("ColorCorrectionEffect")
        SideGrade.Name = "SideGrade"
        SideGrade.Parent = Side
        local Loose = Instance.new("Camera")
        Loose.CFrame = CFrame.new(0, 50, 0)
        local Away = Instance.new("Part")
        Away.Name = "Away"
        Away.Parent = Loose
        local Grade = Instance.new("ColorCorrectionEffect")
        Grade.Name = "Grade"
        Grade.Parent = Loose
        local Mode = "loose"
        game:GetService("RunService").RenderStepped:Connect(function()
            workspace.CurrentCamera = if Mode == "loose" then Loose else nil
        end)
        task.delay(0.1, function()
            Mode = "nil"
        end)
        "#,
        12,
    );
    instance(&scene, &["Rig"]);
    instance(&scene, &["Held"]);
    instance(&scene, &["~Lighting", "Grade"]);
    let names: Vec<String> = scene.descendants().map(|instance| instance.name.clone()).collect();
    for absent in ["Away", "SideGrade", "Side", "Loose"] {
        assert!(!names.iter().any(|name| name == absent), "{absent} is not drawn: {names:?}");
    }
    let keys = camera_keys(&last_camera());
    let positions: Vec<[f64; 3]> = keys.iter().map(|key| key.1).collect();
    assert_eq!(positions.last(), Some(&[0.0, 20.0, 20.0]), "no CurrentCamera: a new Camera's view: {keys:?}");
    assert!(positions.contains(&[0.0, 50.0, 0.0]), "the loose camera while it is current: {keys:?}");
}

/// The place's own look parked by the run (as a cutscene parks the map's look) takes r-object's
/// stage of its class out of Lighting and back with it; one the run made and parked before a frame
/// showed it does too, and is recorded itself when it comes.
#[test]
fn the_places_own_look_leaves_with_the_run() {
    let (playback, _, scene, _, _) = record_prepared(
        Options { mode: "play".into(), ..Options::default() },
        r#"
        local Lighting = game:GetService("Lighting")
        local Grading = Lighting:FindFirstChild("Grading")
        local Sky = Lighting:FindFirstChild("Sky")
        local Template = Instance.new("BloomEffect")
        Template.Name = "MapBloom"
        Template.Parent = Lighting
        Template.Parent = nil
        task.delay(0.1, function()
            Grading.Parent = nil
            Sky.Parent = nil
            local Own = Instance.new("ColorCorrectionEffect")
            Own.Name = "Cutscene"
            Own.Parent = Lighting
            task.delay(0.1, function()
                Grading.Parent = Lighting
                Template.Parent = Lighting
            end)
        end)
        "#,
        20,
        false,
        &|engine| {
            let lighting = crate::services::find_service(engine, engine.world().game, "Lighting").expect("Lighting");
            let hooks = engine.hooks.borrow();
            let mut state = engine.state.borrow_mut();
            for (class, name) in [("ColorCorrectionEffect", "Grading"), ("Sky", "Sky"), ("Atmosphere", "Air")] {
                let class = engine.reflection.class_id(class).unwrap();
                let id = crate::instance::create_named(&mut state, &engine.reflection, class, name);
                crate::instance::set_parent(&mut state, &engine.reflection, &hooks, id, Some(lighting)).expect("parent");
            }
        },
    );
    let stage: Vec<(String, String, f64)> = find(&playback["actions"], |a| a["target"] == "Lighting" && a["class"].is_string())
        .iter()
        .map(|a| (a["class"].as_str().unwrap().to_string(), a["parent"].as_str().unwrap().to_string(), a["at"].as_f64().unwrap()))
        .collect();
    let stage: Vec<(&str, &str, bool)> = stage.iter().map(|(class, parent, at)| (class.as_str(), parent.as_str(), *at > 0.15)).collect();
    assert_eq!(stage, [("BloomEffect", "", false), ("ColorCorrectionEffect", "", false), ("Sky", "", false), ("ColorCorrectionEffect", "Lighting", true)]);
    instance(&scene, &["~Lighting", "Cutscene"]);
    instance(&scene, &["~Lighting", "MapBloom"]);
}

/// A part that stays put under a moving part is pinned with a still track, but an attachment or a
/// bone under it is not: r-object carries it with its part (pinned bones left a skinned blade
/// and cloth rigs at a walking character's spawn).
#[test]
fn bones_and_attachments_go_with_their_part() {
    let (playback, _, _, _) = record(
        r#"
        local Model = Instance.new("Model")
        Model.Name = "Rig"
        local Root = Instance.new("Part")
        Root.Name = "Root"
        Root.Anchored = true
        Root.Parent = Model
        local Blade = Instance.new("Part")
        Blade.Name = "Blade"
        Blade.Parent = Root
        local Bone = Instance.new("Bone")
        Bone.Name = "Bone"
        Bone.Position = Vector3.new(0, 1, 0)
        Bone.Parent = Blade
        local Tip = Instance.new("Bone")
        Tip.Name = "Tip"
        Tip.Position = Vector3.new(0, 1, 0)
        Tip.Parent = Bone
        local Grip = Instance.new("Attachment")
        Grip.Name = "Grip"
        Grip.Parent = Blade
        Model.Parent = workspace
        task.delay(0.05, function()
            for Step = 1, 5 do
                Root.CFrame = CFrame.new(Step, 0, 0)
                task.wait()
            end
        end)
        "#,
        20,
    );
    let tracked = |target: &str| !find(&playback["motion"], |m| m["target"] == target).is_empty();
    assert!(tracked("Rig.Root"), "the root's motion: {}", playback["motion"]);
    assert!(tracked("Rig.Root.Blade"), "a part under a moving part keeps its still track");
    for target in ["Rig.Root.Blade.Bone", "Rig.Root.Blade.Bone.Tip", "Rig.Root.Blade.Grip"] {
        assert!(!tracked(target), "{target} was pinned where it appeared: {}", playback["motion"]);
    }
}

/// A bone is drawn where its Transform puts it (TransformedWorldCFrame), as an Animator's pose
/// moves skinned meshes: one posed before it appears and one posed every frame after, while the
/// bone under it is carried by its parent bone.
#[test]
fn bones_are_recorded_with_their_transform() {
    let (playback, _, _, _) = record(
        r#"
        local Model = Instance.new("Model")
        Model.Name = "Rig"
        local Root = Instance.new("Part")
        Root.Name = "Root"
        Root.Anchored = true
        Root.CFrame = CFrame.new(10, 0, 0)
        Root.Parent = Model
        local Posed = Instance.new("Bone")
        Posed.Name = "Posed"
        Posed.Position = Vector3.new(0, 1, 0)
        Posed.Transform = CFrame.new(0, 0, 3)
        Posed.Parent = Root
        local Arm = Instance.new("Bone")
        Arm.Name = "Arm"
        Arm.Position = Vector3.new(0, 2, 0)
        Arm.Parent = Root
        local Hand = Instance.new("Bone")
        Hand.Name = "Hand"
        Hand.Position = Vector3.new(0, 1, 0)
        Hand.Parent = Arm
        Model.Parent = workspace
        task.delay(0.05, function()
            for Step = 1, 5 do
                Arm.Transform = CFrame.new(Step, 0, 0)
                task.wait()
            end
        end)
        "#,
        20,
    );
    let keys = |target: &str| find(&playback["motion"], |m| m["target"] == target).first().map(|m| m["keys"].clone()).unwrap_or(Json::Null);
    let position = |key: &Json| [0, 1, 2].map(|i| key["cframe"][i].as_f64().unwrap());
    let posed = keys("Rig.Root.Posed");
    assert!(posed.is_array(), "the pose it appeared in was not recorded: {}", playback["motion"]);
    assert_eq!(position(&posed[0]), [10.0, 1.0, 3.0], "the pose it appeared in: {posed}");
    let arm = keys("Rig.Root.Arm");
    let last = arm.as_array().and_then(|keys| keys.last()).unwrap_or_else(|| panic!("the arm's Transform was not recorded: {}", playback["motion"]));
    assert_eq!(position(last), [15.0, 2.0, 0.0], "{arm}");
    assert!(keys("Rig.Root.Arm.Hand").is_null(), "the hand goes with its parent bone: {}", playback["motion"]);
}

/// A bone whose own track starts late rode its part until then: its track has those frames, not a
/// hold at its first sample while the part walks away.
#[test]
fn a_bone_whose_track_starts_late_rode_its_part_until_then() {
    let (playback, _, _, _) = record(
        r#"
        local Model = Instance.new("Model")
        Model.Name = "Rig"
        local Root = Instance.new("Part")
        Root.Name = "Root"
        Root.Anchored = true
        Root.CFrame = CFrame.new(0, 0, 0)
        Root.Parent = Model
        local Blade = Instance.new("Bone")
        Blade.Name = "Blade"
        Blade.Position = Vector3.new(0, 1, 0)
        Blade.Parent = Root
        Model.Parent = workspace
        task.spawn(function()
            for Step = 1, 18 do
                task.wait()
                Root.CFrame = CFrame.new(Step, 0, 0)
                if Step >= 12 then
                    Blade.Transform = CFrame.new(0, 0, Step - 11)
                end
            end
        end)
        "#,
        24,
    );
    let keys = find(&playback["motion"], |m| m["target"] == "Rig.Root.Blade").first().map(|m| m["keys"].clone()).unwrap_or(Json::Null);
    let keys = keys.as_array().unwrap_or_else(|| panic!("the blade has no track: {}", playback["motion"]));
    // (keys a straight line reproduces are dropped: the playback interpolates)
    let at = |time: f64| {
        let position = |key: &Json| [0, 1, 2].map(|i| key["cframe"][i].as_f64().unwrap());
        let time_of = |key: &Json| key["at"].as_f64().unwrap();
        let after = keys.iter().position(|key| time_of(key) > time).unwrap_or(keys.len());
        if after == 0 {
            return position(&keys[0]);
        }
        if after == keys.len() {
            return position(&keys[keys.len() - 1]);
        }
        let (a, b) = (&keys[after - 1], &keys[after]);
        let alpha = (time - time_of(a)) / (time_of(b) - time_of(a));
        let (pa, pb) = (position(a), position(b));
        [0, 1, 2].map(|i| pa[i] + (pb[i] - pa[i]) * alpha)
    };
    let first = keys[0]["at"].as_f64().unwrap();
    assert!(first <= 1.5 / 60.0, "the track starts where the blade appeared, not where its Transform was first set: {keys:?}");
    let early = at(6.0 / 60.0);
    assert!(early[0] > 3.0 && early[0] < 7.0 && (early[1] - 1.0).abs() < 1e-4 && early[2].abs() < 1e-4, "the blade rode its part before its own track: {early:?} {keys:?}");
    let last = at(1.0);
    assert_eq!(last, [18.0, 1.0, 7.0], "{keys:?}");
}

/// `r-engine run` prints the same bytes whether its output lines are kept or written to a temporary file
/// as they come (the command line's run: a write trace's ~600k lines are not kept in memory).
#[test]
fn a_spooled_run_prints_what_a_kept_one_prints() {
    let root = crate::test_temp::Temp::new("spool-test");
    std::fs::create_dir_all(root.join("none")).unwrap();
    let harness = root.join("Lines.luau");
    std::fs::write(
        &harness,
        "return function(Context)\n\
         print('plain', 1.5, nil, Context.Scenario)\n\
         print('quote \\\" backslash \\\\ tab \\t newline \\n unicode \u{e9} \u{2713} \u{1F600} nul \\0 end')\n\
         warn('a warning')\n\
         task.spawn(function() error('raised in a thread') end)\n\
         for Index = 1, 3000 do print('line', Index, string.rep('x', Index % 97)) end\n\
         task.wait(0.05)\n\
         print('after a wait')\n\
         end",
    )
    .unwrap();
    let args: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.join("none").to_string_lossy(), "--seconds", "0.1", "--context", r#"{"Scenario":"spool"}"#]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let parsed = super::run::parse(&args, false).expect("arguments");
    let host = crate::launch::Host::default();
    let print = |spool: bool| {
        let (done, emulator) = super::run::execute_with(&parsed, &host, false, spool).expect("run");
        assert_eq!(done.output.is_some(), spool, "spooled: {spool}");
        assert!(done.line.contains("3005 output lines; 1 errors"), "{}", done.line);
        let mut bytes = Vec::new();
        done.print(&mut bytes).expect("printed");
        drop(emulator);
        String::from_utf8(bytes).expect("UTF-8")
    };
    let (kept, spooled) = (print(false), print(true));
    assert_eq!(kept, spooled);
    let summary: Json = serde_json::from_str(&kept).expect("one line of JSON");
    let output = summary["output"].as_array().expect("output");
    assert_eq!((output.len(), summary["errors"].as_u64()), (3005, Some(1)));
    assert!(output.iter().any(|line| line["kind"] == "error" && line["trace"].is_string()), "{kept:.2000}");
    assert!(output[1]["message"].as_str().unwrap().contains("\u{1F600}"), "{}", output[1]);
    assert!(kept.ends_with("}\n") && kept.matches('\n').count() == 1);
}

/// `r-engine record --timing-check` probes faster and slower clients: a script whose look turns on a threshold of os.clock within
/// a frame hinges under the probe on the far side of it, whichever direction that is, and the work each frame did is compared too
#[test]
fn a_timing_check_probes_faster_and_slower_clients() {
    let root = crate::test_temp::Temp::new("record-probes-test");
    std::fs::create_dir_all(root.join("none")).unwrap();
    // (the harnesses apart from the recordings: a harness's folder is mounted, and a recording's scene.rbxm in it with it)
    std::fs::create_dir_all(root.join("harness")).unwrap();
    let host = crate::launch::Host::default();
    let record = |harness: &str, name: &str, timing: bool| {
        let path = root.join("harness").join(format!("{name}.luau"));
        std::fs::write(&path, harness).unwrap();
        let out = root.join(name);
        let mut args: Vec<String> = ["--harness", &path.to_string_lossy(), "--out", &out.to_string_lossy(), "--roots", &root.join("none").to_string_lossy(), "--seconds", "0.1", "--fps", "60"].iter().map(|s| s.to_string()).collect();
        if timing {
            args.push("--timing-check".into());
        }
        let parsed = super::run::parse(&args, true).expect("arguments");
        let (done, emulator) = super::run::execute(&parsed, &host, true).expect("record");
        drop(emulator);
        (done, out)
    };
    // how long the work reads on os.clock as modelled (the work clock's prices, whatever they are)
    let work = "local Start = os.clock() local X = 0 for I = 1, 20000 do X += I % 7 end local Elapsed = os.clock() - Start";
    // Measure the same in-frame loop as the probes below.
    let (_, out) = record(&format!("return function(Context) task.wait() {work} print(string.format('%.9f', Elapsed)) end"), "measure", false);
    let events: Json = serde_json::from_str(&std::fs::read_to_string(out.join("events.json")).unwrap()).unwrap();
    let modelled: f64 = events["output"].as_array().unwrap().iter().find_map(|line| line["message"].as_str()?.parse().ok()).expect("the elapsed time printed");
    assert!(modelled > 0.0, "the loop moves os.clock");
    // a threshold at 1.5x the modelled work: only a slower client crosses it; at 0.9x: only a faster one falls short
    let threshold = |name: &str, factor: f64| {
        let harness = format!(
            "return function(Context) local Part = Instance.new('Part') Part.Anchored = true Part.Parent = workspace task.wait() {work} Part.Transparency = if Elapsed > {:.12} then 0.5 else 0 task.wait() end",
            modelled * factor
        );
        record(&harness, name, true).0
    };
    let slower = threshold("slower", 1.5);
    let faster = threshold("faster", 0.9);
    let probes = |done: &super::run::Done| -> Vec<(f64, bool)> { done.summary["timing"]["probes"].as_array().unwrap().iter().map(|probe| (probe["factor"].as_f64().unwrap(), probe["hinges"] == true)).collect() };
    // Current calibration: the inverse fidelity endpoints (1/1.35, 1/0.63).
    assert_eq!(probes(&slower).iter().map(|probe| probe.0).collect::<Vec<_>>(), vec![0.741, 1.587]);
    assert_eq!(probes(&slower).iter().map(|probe| probe.1).collect::<Vec<_>>(), vec![false, true], "{}", slower.summary["timing"]);
    assert_eq!(probes(&faster).iter().map(|probe| probe.1).collect::<Vec<_>>(), vec![true, false], "{}", faster.summary["timing"]);
    assert!(faster.line.contains("hinges on sub-frame timing under 0.74x (the fastest desktop client)") && faster.line.contains("no change at 1.59x"), "{}", faster.line);
    assert_eq!(slower.summary["timing"]["range"]["factors"], serde_json::json!([0.741, 1.587]));
    assert_eq!(faster.summary["timing"]["first"]["list"], "actions");
}

/// `r-engine record --timing-check`: a recording whose script budgets its work on os.clock within a frame hinges on sub-frame
/// timing (a probe recording with the in-frame clock moved differs, from the first changed key, in what it draws and in the
/// work its frames do), one that does not reads no change; the verdict is in the summary and timing.json, and the probes'
/// files are gone.
#[test]
fn a_timing_check_says_whether_a_recording_hinges_on_sub_frame_timing() {
    let root = crate::test_temp::Temp::new("record-timing-test");
    std::fs::create_dir_all(root.join("none")).unwrap();
    // (the harnesses apart from the recordings: a harness's folder is mounted, and a recording's scene.rbxm in it with it)
    std::fs::create_dir_all(root.join("harness")).unwrap();
    let write = |name: &str, body: &str| {
        let path = root.join("harness").join(name);
        std::fs::write(&path, body).unwrap();
        path
    };
    let steady = write(
        "Steady.luau",
        "return function(Context)\n\
         local Part = Instance.new('Part') Part.Anchored = true Part.Parent = workspace\n\
         game:GetService('TweenService'):Create(Part, TweenInfo.new(0.2), {Transparency = 0.5}):Play()\n\
         task.wait(0.25)\n\
         end",
    );
    let budgeted = write(
        "Budgeted.luau",
        "return function(Context)\n\
         local Part = Instance.new('Part') Part.Anchored = true Part.Parent = workspace\n\
         local Steps = 0\n\
         for _ = 1, 10 do\n\
         local Start = os.clock()\n\
         repeat for _ = 1, 200 do local _ = Part.Position end Steps += 1 until os.clock() - Start > 0.0005 or Steps % 50 == 0\n\
         Part.Position = Vector3.new(Steps, 0, 0)\n\
         task.wait()\n\
         end\n\
         end",
    );
    let host = crate::launch::Host::default();
    let check = |harness: &std::path::Path, name: &str| {
        let out = root.join(name);
        let args: Vec<String> = ["--harness", &harness.to_string_lossy(), "--out", &out.to_string_lossy(), "--roots", &root.join("none").to_string_lossy(), "--seconds", "0.3", "--fps", "60", "--timing-check"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let parsed = super::run::parse(&args, true).expect("arguments");
        let (done, emulator) = super::run::execute(&parsed, &host, true).expect("record");
        drop(emulator);
        let written: Json = serde_json::from_str(&std::fs::read_to_string(out.join("timing.json")).unwrap()).unwrap();
        assert_eq!(written, done.summary["timing"]);
        assert!((0..3).all(|index| !out.join(format!("timing-check-{index}")).exists()), "the probes' files are removed");
        done
    };
    let steady = check(&steady, "steady");
    assert_eq!(steady.summary["timing"]["hinges"], Json::Bool(false), "{}", steady.summary["timing"]);
    assert!(steady.line.contains("sub-frame timing: no change (tested 0.74x to 1.59x the modelled clock"), "{}", steady.line);
    let budgeted = check(&budgeted, "budgeted");
    assert_eq!(budgeted.summary["timing"]["hinges"], Json::Bool(true), "{}", budgeted.summary["timing"]);
    assert_eq!(budgeted.summary["timing"]["first"]["what"], "Part");
    assert!(budgeted.line.contains("hinges on sub-frame timing under"), "{}", budgeted.line);
    // (the steps a frame does under the budget: its work moved too)
    let probes = budgeted.summary["timing"]["probes"].as_array().unwrap();
    assert!(probes.iter().any(|probe| probe["differing"]["frame work"].as_u64().unwrap_or(0) > 0), "{}", budgeted.summary["timing"]);
}

/// `r-engine record` writes the same files whether its output lines are kept or written to a temporary file
/// as events.json holds them, as they come (the command line's recording).
#[test]
fn a_spooled_recording_writes_what_a_kept_one_writes() {
    let root = crate::test_temp::Temp::new("record-spool-test");
    std::fs::create_dir_all(root.join("none")).unwrap();
    let harness = root.join("Lines.luau");
    std::fs::write(
        &harness,
        "return function(Context)\n\
         local Part = Instance.new('Part') Part.Anchored = true Part.Parent = workspace\n\
         print('plain', 1.5, nil, Context.Scenario)\n\
         print('quote \\\" backslash \\\\ tab \\t newline \\n unicode \u{e9} \u{2713} \u{1F600} end')\n\
         warn('a warning')\n\
         task.spawn(function() error('raised in a thread') end)\n\
         for Index = 1, 2000 do print('line', Index, string.rep('x', Index % 61)) end\n\
         task.wait(0.05)\n\
         Part.Position = Vector3.new(1, 2, 3)\n\
         game:GetService('TweenService'):Create(Part, TweenInfo.new(0.05), {Transparency = 0.5}):Play()\n\
         game:GetService('RunService').Heartbeat:Connect(function(Step) Part.CFrame = Part.CFrame * CFrame.new(Step, 0, 0) end)\n\
         local Emitter = Instance.new('ParticleEmitter') Emitter.Parent = Part Emitter:Emit(3)\n\
         warn('after a wait')\n\
         end",
    )
    .unwrap();
    let host = crate::launch::Host::default();
    let record = |spool: bool| {
        let out = root.join(if spool { "spooled" } else { "kept" });
        let args: Vec<String> = ["--harness", &harness.to_string_lossy(), "--out", &out.to_string_lossy(), "--roots", &root.join("none").to_string_lossy(), "--seconds", "0.1", "--fps", "30", "--context", r#"{"Scenario":"spool"}"#]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let parsed = super::run::parse(&args, true).expect("arguments");
        let (done, emulator) = super::run::execute_with(&parsed, &host, true, spool).expect("record");
        drop(emulator);
        assert_eq!((done.summary["errors"].as_u64(), done.summary["warnings"].as_u64()), (Some(1), Some(2)), "{}", done.summary);
        ["scene.rbxm", "playback.json", "events.json", "camera.json", "summary.json"].map(|name| {
            let bytes = std::fs::read(out.join(name)).unwrap();
            if name == "summary.json" {
                let mut summary: Json = serde_json::from_slice(&bytes).unwrap();
                summary["out"] = Json::Null;
                return serde_json::to_vec_pretty(&summary).unwrap();
            }
            bytes
        })
    };
    let (kept, spooled) = (record(false), record(true));
    for (index, name) in ["scene.rbxm", "playback.json", "events.json", "camera.json", "summary.json"].iter().enumerate() {
        assert!(kept[index] == spooled[index], "{name} differs:\n{}\n---\n{}", String::from_utf8_lossy(&kept[index][..kept[index].len().min(800)]), String::from_utf8_lossy(&spooled[index][..spooled[index].len().min(800)]));
    }
    let events: Json = serde_json::from_slice(&kept[2]).unwrap();
    assert_eq!(events["output"].as_array().map(Vec::len), Some(2005), "{events:.400}");
    // (written piece by piece: playback.json is the compact JSON of its own value, events.json its pretty JSON)
    let playback_value: Json = serde_json::from_slice(&spooled[1]).unwrap();
    assert!(serde_json::to_vec(&playback_value).unwrap() == spooled[1], "playback.json is not its value's compact JSON");
    let events_value: Json = serde_json::from_slice(&spooled[2]).unwrap();
    assert!(serde_json::to_vec_pretty(&events_value).unwrap() == spooled[2], "events.json is not its value's pretty JSON");
    let playback: Json = serde_json::from_slice(&kept[1]).unwrap();
    for key in ["actions", "tweens", "motion", "frames"] {
        assert!(playback[key].as_array().is_some_and(|list| !list.is_empty()), "{key}: {playback:.600}");
    }
}

#[test]
fn a_harness_requires_its_own_modules() {
    let root = crate::test_temp::Temp::new("harness-test");
    let write = |relative: &str, text: &str| {
        let file = root.join(relative);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    write("Beside.luau", "local Parts = require(script.Parts) return function() print(script.Name, Parts.Name, require(script.Parts.Deep).Value, require(script.Data.Kind).Value, script.Data.ClassName) end");
    write("Beside/Parts/init.luau", "return {Name = 'parts'}");
    write("Beside/Parts/Deep.luau", "return {Value = 3}");
    write("Beside/Data/Kind.luau", "return {Value = 'data'}");
    write("Packed/init.luau", "return function() print(script.Name, require(script.Helper)) end");
    write("Packed/Helper.luau", "return 'helper'");
    write("Alone.luau", "return function() print(script.Name, #script:GetChildren()) end");

    let mut lines = Vec::new();
    for harness in ["Beside.luau", "Packed/init.luau", "Alone.luau"] {
        let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
        let emulator = crate::Emulator::start(engine, &crate::mount::ProjectSpec::default()).expect("emulator");
        let args = super::run::RecordArgs { harness: root.join(harness).to_string_lossy().into_owned(), ..schedule_args(1.0 / 60.0, 60.0, None) };
        let ran = super::run::run(&emulator.lua, &emulator.engine, &args, None).expect("run");
        assert_eq!(ran.status, "ok", "{harness}: {:?}", ran.failure);
        lines.extend(emulator.output().iter().map(|line| format!("{}: {}", line.kind, line.message)));
    }
    assert_eq!(lines, ["print: Beside parts 3 data Folder", "print: Packed helper", "print: Alone 0"]);
}

/// Context.ReadSource(Script) reads a script's text as an allowed Source read does, in a harness's Prepare and Run and in a
/// one-phase harness alike, whatever the harness's identity: a module's file, a Script's and a LocalScript's, a JSON module's
/// generated Luau, "" for a script with no text, and a refused JSON module's error at the harness's line; anything but a script is
/// refused. At identity 2 the harness is refused the Source property itself (a client's game script is), at `--identity 4` the
/// property reads what ReadSource reads, error for error. A stand-in made from the text loads as a module of its own, beside the
/// original. A `--context` field named ReadSource does not replace it, and none named as another member of the Context does.
#[test]
fn a_harness_reads_a_scripts_source_through_its_context() {
    let root = crate::test_temp::Temp::new("read-source-test");
    let write = |relative: &str, text: &str| {
        let file = root.join(relative);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    let reads = r#"
        local function Try(F) local Ok, Result = pcall(F) return if Ok then tostring(Result) else Result end
        local Original = script.Original
        print("module", Context.ReadSource(Original))
        print("property", Try(function() return Original.Source == Context.ReadSource(Original) end))
        Context.StandIn(script.Copy, Context.ReadSource(Original))
        print("copy", require(script.Copy).Name, require(script.Copy) ~= require(Original), require(Original).Name)
        print("json", Context.ReadSource(script.Data))
        print("scripts", Context.ReadSource(script.Starter), Context.ReadSource(script.Viewer))
        print("empty", Context.ReadSource(Instance.new("ModuleScript")) == "")
        local Property, Read = select(2, pcall(function() return script.Bad.Source end)), select(2, pcall(function() return Context.ReadSource(script.Bad) end))
        print("bad", Property == Read, Read)
        print("refused", pcall(function() return Context.ReadSource(workspace) end))
        print("refused", pcall(function() return Context.ReadSource() end))
    "#;
    write("Split.luau", &format!("return {{ Prepare = function(Context) {reads} end, Run = function(Context) print('run', Context.ReadSource(script.Starter), type(Context.StandIn), type(Context.Mount), Context.Scenario) end }}"));
    write("Whole.luau", &format!("return function(Context) {reads} print('whole', type(Context.ReadSource), type(Context.StandIn), type(Context.Mount), Context.Scenario) end"));
    for harness in ["Split", "Whole"] {
        write(&format!("{harness}/Original.luau"), "return { Name = 'original' }");
        write(&format!("{harness}/Copy.luau"), "return { Name = 'copy' }");
        write(&format!("{harness}/Data.json"), r#"{"b": 2, "a": [1]}"#);
        write(&format!("{harness}/Bad.json"), r#"{"a": NaN}"#);
        write(&format!("{harness}/Starter.server.luau"), "print('server')");
        write(&format!("{harness}/Viewer.client.luau"), "print('client')");
    }
    std::fs::create_dir_all(root.join("none")).unwrap();
    let mut lines = Vec::new();
    for (harness, identity) in [("Split", "2"), ("Whole", "2"), ("Whole", "4")] {
        let file = root.join(format!("{harness}.luau")).to_string_lossy().into_owned();
        let none = root.join("none").to_string_lossy().into_owned();
        let args: Vec<String> = ["--harness", &file, "--roots", &none, "--seconds", "0.02", "--mode", "play", "--identity", identity, "--context", r#"{"ReadSource":"a field of the job's","StandIn":1,"Mount":"x","Scenario":"x"}"#]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let parsed = super::run::parse(&args, false).expect("arguments");
        let (done, emulator) = super::run::execute_with(&parsed, &crate::launch::Host::default(), false, false).expect("run");
        let mut bytes = Vec::new();
        done.print(&mut bytes).expect("printed");
        drop(emulator);
        let summary: Json = serde_json::from_str(&String::from_utf8(bytes).expect("UTF-8")).expect("one line of JSON");
        assert_eq!(summary["status"], "ok", "{harness} at {identity}: {summary}");
        lines.extend(summary["output"].as_array().expect("output").iter().map(|line| format!("{harness} {identity} {}: {}", line["kind"].as_str().unwrap_or_default(), line["message"].as_str().unwrap_or_default())));
    }
    let mut wanted = Vec::new();
    for (harness, identity) in [("Split", "2"), ("Whole", "2"), ("Whole", "4")] {
        let bad = format!("ReplicatedStorage.RInterfaceFixtures.{harness}:11: ReplicatedStorage.RInterfaceFixtures.{harness}.Bad: invalid JSON module (File contains malformed JSON: JSONC parse error (Unexpected token on line 1 column 7); Rojo refuses the build)");
        let at_four = identity == "4";
        wanted.extend([
            format!("{harness} {identity} print: module return {{ Name = 'original' }}"),
            if at_four { format!("{harness} {identity} print: property true") } else { format!("{harness} {identity} print: property The current thread cannot read 'Source' (lacking capability PluginOrOpenCloud)") },
            format!("{harness} {identity} print: copy original true original"),
            format!("{harness} {identity} print: json return {{\n\ta = {{1}},\n\tb = 2,\n}}"),
            format!("{harness} {identity} print: scripts print('server') print('client')"),
            format!("{harness} {identity} print: empty true"),
            format!("{harness} {identity} print: bad {at_four} {bad}"),
            format!("{harness} {identity} print: refused false ReplicatedStorage.RInterfaceFixtures.{harness}:13: Context.ReadSource: a Script, LocalScript or ModuleScript expected"),
            format!("{harness} {identity} print: refused false ReplicatedStorage.RInterfaceFixtures.{harness}:14: Context.ReadSource: a Script, LocalScript or ModuleScript expected"),
        ]);
        wanted.push(if harness == "Split" { format!("{harness} {identity} print: run print('server') function function x") } else { format!("{harness} {identity} print: whole function function function x") });
    }
    assert_eq!(lines, wanted);
}

#[test]
fn what_a_client_parents_to_its_camera_is_recorded() {
    let (playback, _, scene, _) = record(
        r#"
        local World = Instance.new("Folder")
        World.Name = "ClientWorld"
        World.Parent = workspace.CurrentCamera
        task.delay(0.05, function()
            local Part = Instance.new("Part")
            Part.Name = "Spark"
            Part.Parent = World
            local Emitter = Instance.new("ParticleEmitter")
            Emitter.Parent = Part
            Emitter:Emit(3)
        end)
        "#,
        10,
    );
    instance(&scene, &["ClientWorld", "Spark", "ParticleEmitter"]);
    assert!(scene.root().children().iter().all(|r| scene.get_by_ref(*r).unwrap().class != "Camera"), "the camera itself is not recorded");
    let emits = find(&playback["actions"], |a| a["emit"].is_number());
    assert_eq!(emits.len(), 1);
    assert_eq!(emits[0]["target"], "ClientWorld.Spark.ParticleEmitter");
}

/// A LocalTransparencyModifier set before a part (or decal) appears is drawn from its first frame: files keep no modifier, so
/// the scene holds the transparency a client draws and shadows it at, 1 - (1 - T)(1 - M) (a 0.747 client: r-object P16 SH-2), and
/// the playback changes nothing for it; one appearing later shows at that transparency.
#[test]
fn a_local_transparency_modifier_set_before_a_part_appears_is_in_the_scene() {
    let (playback, _, scene, _) = record(
        r#"
        local Plate = Instance.new("Part")
        Plate.Name = "Plate"
        Plate.Anchored = true
        Plate.Transparency = 0.5
        Plate.LocalTransparencyModifier = 0.5
        local Face = Instance.new("Decal")
        Face.Name = "Face"
        Face.Transparency = 0.2
        Face.LocalTransparencyModifier = 0.5
        Face.Parent = Plate
        Plate.Parent = workspace
        local Plain = Instance.new("Part")
        Plain.Name = "Plain"
        Plain.Anchored = true
        Plain.Transparency = 0.3
        Plain.Parent = workspace
        task.delay(0.05, function()
            local Late = Instance.new("Part")
            Late.Name = "Late"
            Late.Anchored = true
            Late.LocalTransparencyModifier = 0.6
            Late.Parent = workspace
        end)
        "#,
        10,
    );
    let transparency = |path: &[&str]| instance(&scene, path).properties.get(&"Transparency".into()).cloned();
    assert_eq!(transparency(&["Plate"]), Some(Variant::Float32(0.75)), "drawn: 1 - 0.5 x 0.5");
    assert_eq!(transparency(&["Plate", "Face"]), Some(Variant::Float32(0.6)), "drawn: 1 - 0.8 x 0.5");
    assert_eq!(transparency(&["Plain"]), Some(Variant::Float32(0.3)), "no modifier: as written");
    assert_eq!(transparency(&["Late"]), Some(Variant::Float32(1.0)), "hidden until it appears");
    for target in ["Plate", "Plate.Face", "Plain"] {
        assert!(find(&playback["actions"], |a| a["target"] == target).is_empty(), "{target}: {}", playback["actions"]);
    }
    let late: Vec<(f64, f64)> = find(&playback["actions"], |a| a["target"] == "Late").iter().map(|a| (a["at"].as_f64().unwrap(), a["set"]["Transparency"].as_f64().unwrap())).collect();
    assert!(late.len() == 1 && (late[0].0 - 0.05).abs() < 0.02 && (late[0].1 - 0.6).abs() < 1e-6, "{late:?}");
}

/// What a script parents to workspace.Terrain draws as Studio draws it (an effect module can clone its
/// meshes into Terrain): recorded as roots, the Terrain itself not.
#[test]
fn what_a_script_parents_to_terrain_is_recorded() {
    let (playback, _, scene, _) = record(
        r#"
        task.delay(0.05, function()
            local Ring = Instance.new("Part")
            Ring.Name = "Ring"
            Ring.Material = Enum.Material.Neon
            Ring.Parent = workspace.Terrain
            Ring.Transparency = 0.5
            local Emitter = Instance.new("ParticleEmitter")
            Emitter.Parent = Ring
            Emitter:Emit(2)
        end)
        "#,
        10,
    );
    instance(&scene, &["Ring", "ParticleEmitter"]);
    assert!(scene.root().children().iter().all(|r| scene.get_by_ref(*r).unwrap().class != "Terrain"), "the Terrain itself is not recorded");
    let emits = find(&playback["actions"], |a| a["emit"].is_number());
    assert_eq!(emits.len(), 1);
    assert_eq!(emits[0]["target"], "Ring.ParticleEmitter");
}

/// A portal window built as EgoMoose's ViewportWindow builds one (an effect's portal):
/// a SurfaceGui in the PlayerGui adorned to a part in the world, a ViewportFrame whose camera a
/// script moves every frame. It is recorded under the part it draws on, the frame's camera as Roblox
/// files keep it (CameraCFrame, CameraFieldOfView) and its moves in the playback.
#[test]
fn a_player_gui_window_is_recorded_under_its_adornee() {
    let (playback, _, scene, _) = record(
        r#"
        local Portal = Instance.new("Part")
        Portal.Name = "Portal"
        Portal.Parent = workspace
        local Window = Instance.new("SurfaceGui")
        Window.Name = "Window"
        Window.Adornee = Portal
        Window.Parent = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        local Camera = Instance.new("Camera")
        Camera.Name = "WorldCamera"
        Camera.Parent = Window
        local Frame = Instance.new("ViewportFrame")
        Frame.CurrentCamera = Camera
        Frame.Parent = Window
        local World = Instance.new("WorldModel")
        World.Parent = Frame
        local Inside = Instance.new("Part")
        Inside.Name = "Inside"
        Inside.Parent = World
        game:GetService("RunService").RenderStepped:Connect(function()
            Camera.CFrame = Camera.CFrame + Vector3.new(0, 0, 1)
        end)
        "#,
        8,
    );
    instance(&scene, &["Portal", "Window", "ViewportFrame", "WorldModel", "Inside"]);
    let frame = instance(&scene, &["Portal", "Window", "ViewportFrame"]);
    assert!(matches!(frame.properties.get(&rbx_dom_weak::ustr("CameraFieldOfView")), Some(Variant::Float32(fov)) if *fov == 1.2217306), "{:?}", frame.properties.get(&rbx_dom_weak::ustr("CameraFieldOfView")));
    let moves = playback["tweens"].as_array().unwrap().iter().chain(playback["actions"].as_array().unwrap()).filter(|entry| entry["target"] == "Portal.Window.ViewportFrame" && (entry["property"] == "CameraCFrame" || entry["set"]["CameraCFrame"].is_array())).count();
    assert!(moves > 0, "the camera's moves are in the playback: {playback}");
    assert_eq!(playback["play"], true, "a recording of play");
}

/// A SurfaceGui or BillboardGui of the world that lies in its own Adornee is recorded without one, and a PlayerGui's, which is recorded in
/// its Adornee, with it: what draws the recording can tell them apart, as Studio draws a ViewportFrame in the second alone. An Adornee
/// that names something else stays. The playback follows a GUI that is moved between the two, and one whose Adornee is written.
#[test]
fn a_gui_that_lies_in_its_adornee_is_recorded_without_one() {
    let (playback, _, scene, _) = record(
        r#"
        local PlayerGui = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        local function Block(Name)
            local Block = Instance.new("Part")
            Block.Name = Name
            Block.Parent = workspace
            return Block
        end
        local A, B = Block("A"), Block("B")
        local Hook = Instance.new("Attachment")
        Hook.Name = "Hook"
        Hook.Parent = A
        local function Gui(Class, Name, Adornee, Parent)
            local Gui = Instance.new(Class)
            Gui.Name = Name
            Gui.Adornee = Adornee
            Gui.Parent = Parent
            return Gui
        end
        Gui("SurfaceGui", "Own", A, A)
        Gui("BillboardGui", "OwnTag", A, A)
        Gui("BillboardGui", "OnHook", Hook, Hook)
        Gui("SurfaceGui", "Other", B, A)
        Gui("SurfaceGui", "Players", A, PlayerGui)
        Gui("BillboardGui", "PlayersTag", Hook, PlayerGui)
        local In = Gui("SurfaceGui", "In", A, PlayerGui)
        local Out = Gui("SurfaceGui", "Out", A, A)
        local Away = Gui("SurfaceGui", "Away", A, A)
        local Written = Gui("SurfaceGui", "Written", nil, A)
        local Back = Gui("SurfaceGui", "Back", B, A)
        task.delay(0.1, function()
            In.Parent = A
            Out.Parent = PlayerGui
            Away.Parent = B
            Written.Adornee = A
            Back.Parent = nil
            Back.Adornee = A
        end)
        task.delay(0.15, function()
            Written.Adornee = B
            Back.Parent = A
        end)
        "#,
        12,
    );
    let named = |path: &[&str]| match instance(&scene, path).properties.get(&rbx_dom_weak::ustr("Adornee")) {
        Some(Variant::Ref(target)) => scene.get_by_ref(*target).map(|target| target.name.to_string()),
        _ => None,
    };
    for (path, adornee) in [
        (&["A", "Own"][..], None),
        (&["A", "OwnTag"], None),
        (&["A", "Hook", "OnHook"], None),
        (&["A", "Other"], Some("B")),
        (&["A", "Players"], Some("A")),
        (&["A", "Hook", "PlayersTag"], Some("Hook")),
        (&["A", "In"], Some("A")),
        (&["A", "Out"], None),
        (&["A", "Away"], None),
        (&["A", "Written"], None),
        (&["A", "Back"], Some("B")),
    ] {
        assert_eq!(named(path).as_deref(), adornee, "{path:?}");
    }
    let written = |target: &str| -> Vec<(f64, Option<String>)> {
        find(&playback["actions"], |a| a["target"] == target && a["set"].get("Adornee").is_some()).iter().map(|a| (a["at"].as_f64().unwrap(), a["set"]["Adornee"].as_str().map(str::to_string))).collect()
    };
    let to = |at: f64, adornee: Option<&str>| vec![(at, adornee.map(str::to_string))];
    assert_eq!(written("A.In"), to(0.1, None), "into the part: {playback}");
    assert_eq!(written("A.Out"), to(0.1, Some("A")), "into the PlayerGui: {playback}");
    assert_eq!(written("A.Away"), to(0.1, Some("A")), "into another part: {playback}");
    assert!(!find(&playback["actions"], |a| a["target"] == "A.Away" && a["at"] == 0.1 && a["parent"] == "B").is_empty(), "{playback}");
    assert_eq!(written("A.Written"), to(0.15, Some("B")), "{playback}");
    assert_eq!(written("A.Back").last(), to(0.15, None).last(), "out of the world and back: {playback}");
    for still in ["A.Own", "A.OwnTag", "A.Hook.OnHook", "A.Other", "A.Players", "A.Hook.PlayersTag"] {
        assert_eq!(written(still), [], "{still}");
    }
}

/// What a ViewportFrame's camera holds draws in the frame, as an item icon builds one by cloning its model into the frame's
/// CurrentCamera: a part or a model under the CurrentCamera, a part under another Camera of the frame, under a camera in a
/// Folder or a WorldModel of the frame, in a ScreenGui or in a SurfaceGui in the Workspace, there from the start or cloned in
/// later. Each is recorded under the camera's parent (the camera itself is not), and a spinning one's motion is followed. A
/// part under a CurrentCamera parented outside its frame draws in no frame and is not recorded.
#[test]
fn what_a_viewport_frames_camera_holds_is_recorded_in_the_frame() {
    let (playback, _, scene, _) = record(
        r#"
        local PlayerGui = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        local Icons = Instance.new("ScreenGui")
        Icons.Name = "Icons"
        Icons.Parent = PlayerGui
        local function Make(Class, Name, Parent)
            local Made = Instance.new(Class)
            Made.Name = Name
            if Made:IsA("BasePart") then
                Made.Anchored = true
            end
            Made.Parent = Parent
            return Made
        end
        local function Frame(Name, Parent)
            local Frame = Make("ViewportFrame", Name, Parent or Icons)
            local Lens = Instance.new("Camera")
            Lens.Name = "Lens"
            Frame.CurrentCamera = Lens
            Lens.Parent = Frame
            return Frame, Lens
        end
        local _, Lens = Frame("Current")
        local Spinning = Make("Part", "Block", Lens)
        local _, Lens = Frame("Item")
        local Sword = Make("Model", "Sword", Lens)
        Make("Part", "Blade", Sword)
        Make("Part", "Block", Make("Camera", "Spare", Frame("Other")))
        Make("Part", "Block", Make("Camera", "Spare", Make("Folder", "Cameras", Frame("InFolder"))))
        Make("Part", "Block", Make("Camera", "Spare", Make("WorldModel", "World", Frame("InWorld"))))
        -- a SurfaceGui on a part in the Workspace
        local _, Lens = Frame("Shown", Make("SurfaceGui", "Face", Make("Part", "Sign", workspace)))
        Make("Part", "Block", Lens)
        -- a CurrentCamera parented outside its frame
        local Outside = Make("ViewportFrame", "Outside", Icons)
        local Loose = Make("Camera", "Loose", Icons)
        Outside.CurrentCamera = Loose
        Make("Part", "Stray", Loose)
        task.delay(0.05, function()
            local _, Lens = Frame("Late")
            Sword:Clone().Parent = Lens
        end)
        game:GetService("RunService").RenderStepped:Connect(function(Step)
            Spinning.CFrame = Spinning.CFrame * CFrame.Angles(0, Step, 0)
        end)
        "#,
        10,
    );
    for path in [
        &["PlayerGui", "Icons", "Current", "Block"][..],
        &["PlayerGui", "Icons", "Item", "Sword", "Blade"],
        &["PlayerGui", "Icons", "Other", "Block"],
        &["PlayerGui", "Icons", "InFolder", "Cameras", "Block"],
        &["PlayerGui", "Icons", "InWorld", "World", "Block"],
        &["PlayerGui", "Icons", "Late", "Sword", "Blade"],
        &["Sign", "Face", "Shown", "Block"],
    ] {
        assert_eq!(instance(&scene, path).class, "Part", "{path:?}");
    }
    let mut stack = vec![scene.root_ref()];
    while let Some(at) = stack.pop() {
        let item = scene.get_by_ref(at).unwrap();
        assert!(item.class != "Camera", "a camera is not recorded: {}", item.name);
        assert!(item.name != "Stray", "a part under a camera outside its frame draws in none");
        stack.extend(item.children());
    }
    assert!(instance(&scene, &["PlayerGui", "Icons", "Outside"]).children().is_empty());
    let motion = find(&playback["motion"], |m| m["target"] == "PlayerGui.Icons.Current.Block");
    assert_eq!(motion.len(), 1, "the spinning icon's motion: {}", playback["motion"]);
}

/// The views a ViewportFrame draws through over a recording (its CameraCFrame's place, its CameraFieldOfView in degrees), first the one it
/// appears with in the scene file: `path` its place there.
fn views(playback: &Json, scene: &rbx_dom_weak::WeakDom, path: &[&str]) -> Vec<([f64; 3], f64)> {
    // (playback.json's numbers have five decimals)
    let degrees = |radians: f64| (radians.to_degrees() * 1e3).round() / 1e3;
    let frame = instance(scene, path);
    let Some(Variant::CFrame(cframe)) = frame.properties.get(&rbx_dom_weak::ustr("CameraCFrame")) else { panic!("{path:?}: no CameraCFrame") };
    let Some(Variant::Float32(fov)) = frame.properties.get(&rbx_dom_weak::ustr("CameraFieldOfView")) else { panic!("{path:?}: no CameraFieldOfView") };
    let mut place = [cframe.position.x as f64, cframe.position.y as f64, cframe.position.z as f64];
    let mut fov = degrees(*fov as f64);
    let target = path.join(".");
    let mut changes: Vec<(f64, &str, Json)> = Vec::new();
    for tween in find(&playback["tweens"], |t| t["target"] == target.as_str()) {
        let property = tween["property"].as_str().unwrap();
        changes.extend(tween["keys"].as_array().unwrap().iter().map(|key| (key["at"].as_f64().unwrap(), property, key["value"].clone())));
    }
    for action in find(&playback["actions"], |a| a["target"] == target.as_str() && a["set"].is_object()) {
        changes.extend(action["set"].as_object().unwrap().iter().map(|(property, value)| (action["at"].as_f64().unwrap(), property.as_str(), value.clone())));
    }
    changes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut poses = vec![(place, fov)];
    let mut at = f64::MIN;
    for (time, property, value) in &changes {
        match *property {
            "CameraCFrame" => place = [0usize, 1, 2].map(|axis| value[axis].as_f64().unwrap()),
            "CameraFieldOfView" => fov = degrees(value.as_f64().unwrap()),
            _ => continue,
        }
        // (a frame's changes together are one pose)
        if *time == at {
            poses.pop();
        }
        at = *time;
        poses.push((place, fov));
    }
    poses.dedup();
    poses
}

/// A ViewportFrame keeps the view it draws through itself, in the CameraCFrame and CameraFieldOfView of files (radians): its
/// CurrentCamera's while it has one, and a clone the view its original had, since a clone's CurrentCamera is nil. Written nil, a frame that
/// had a camera draws through a new frame's view, and one that had none keeps its own. As Studio 0.751 saves each.
#[test]
fn a_viewport_frame_keeps_its_view_without_a_camera() {
    let (playback, _, scene, _) = record(
        r#"
        local Board = Instance.new("Part")
        Board.Name = "Board"
        Board.Anchored = true
        local Gui = Instance.new("SurfaceGui")
        Gui.Name = "Gui"
        Gui.Parent = Board
        local function Make(Name: string)
            local Frame = Instance.new("ViewportFrame")
            Frame.Name = Name
            local Camera = Instance.new("Camera")
            Camera.Name = "Lens"
            Camera.CFrame = CFrame.new(0, 0, 12)
            Camera.FieldOfView = 40
            Camera.Parent = Frame
            Frame.CurrentCamera = Camera
            Frame.Parent = Gui
            return Frame, Camera
        end
        local function Copy(Frame: ViewportFrame, Name: string)
            local Clone = Frame:Clone()
            Clone.Name = Name
            Clone.Parent = Gui
            assert(Clone.CurrentCamera == nil)
            return Clone
        end
        local function Move(Camera: Camera)
            Camera.CFrame = CFrame.new(6, 8, 16)
            Camera.FieldOfView = 60
        end
        Instance.new("ViewportFrame", Gui).Name = "Never"
        local Set, SetCamera = Make("Set")
        Copy(Copy(Set, "Copy"), "CopyOfCopy")
        Copy(Set, "CopyNil").CurrentCamera = nil
        Move(SetCamera)
        Copy(Set, "LateCopy")
        local Nil, NilCamera = Make("Nil")
        Nil.CurrentCamera = nil
        Move(NilCamera)
        local Own = Copy(Set, "CopyOwn")
        local OwnCamera = Own:FindFirstChildOfClass("Camera")
        Own.CurrentCamera = OwnCamera
        OwnCamera.CFrame = CFrame.new(1, 2, 3)
        local OwnNil = Copy(Set, "CopyOwnNil")
        OwnNil.CurrentCamera = OwnNil:FindFirstChildOfClass("Camera")
        OwnNil.CurrentCamera = nil
        local _, Gone = Make("Destroyed")
        Move(Gone)
        Gone:Destroy()
        local Again, GoneBefore = Make("GivenDestroyed")
        Again.CurrentCamera = nil
        GoneBefore:Destroy()
        Again.CurrentCamera = GoneBefore
        local _, Loose = Make("Unparented")
        Loose.Parent = nil
        local _, Fine = Make("Fine")
        Fine.FieldOfView = 40.4
        Copy(Gui.Fine, "Rough")
        Fine.FieldOfView = 40.40000534057617
        local Shared, First = Make("Shared")
        local _, Second = Make("SharedToo")
        Shared.CurrentCamera = Second
        Board.Parent = workspace
        task.wait()
        First.CFrame = CFrame.new(-9, -9, -9)
        Second.CFrame = CFrame.new(7, 7, 7)
        Move(NilCamera)
        SetCamera.CFrame = CFrame.new(4, 5, 6)
        for _, Camera in {Gone, GoneBefore, Loose} do
            Camera.CFrame = CFrame.new(3, 3, 3)
        end
        "#,
        6,
    );
    let (new, set, moved) = (([0.0; 3], 70.0), ([0.0, 0.0, 12.0], 40.0), ([6.0, 8.0, 16.0], 60.0));
    for (name, expected) in [
        ("Never", vec![new]),
        ("Set", vec![moved, ([4.0, 5.0, 6.0], 60.0)]),
        ("Copy", vec![set]),
        ("CopyOfCopy", vec![set]),
        ("CopyNil", vec![set]),
        ("LateCopy", vec![moved]),
        ("Nil", vec![new]),
        ("CopyOwn", vec![([1.0, 2.0, 3.0], 60.0)]),
        ("CopyOwnNil", vec![new]),
        ("Destroyed", vec![moved]),
        ("GivenDestroyed", vec![set, ([3.0; 3], 40.0)]),
        ("Unparented", vec![set, ([3.0; 3], 40.0)]),
        ("Shared", vec![set, ([7.0; 3], 40.0)]),
        ("SharedToo", vec![set, ([7.0; 3], 40.0)]),
    ] {
        assert_eq!(views(&playback, &scene, &["Board", "Gui", name]), expected, "{name}: {playback}");
    }
    // (the numbers Studio saves, to the bit; Fine's camera reads the same FieldOfView as when it was copied to Rough)
    let fov = |name: &str| match instance(&scene, &["Board", "Gui", name]).properties.get(&rbx_dom_weak::ustr("CameraFieldOfView")) {
        Some(Variant::Float32(fov)) => *fov,
        other => panic!("{name}: {other:?}"),
    };
    assert_eq!([fov("Never"), fov("Copy"), fov("LateCopy"), fov("Rough"), fov("Fine")], [1.2217306, 0.69813174, std::f32::consts::FRAC_PI_3, 0.70511305, 0.7051131]);
}

/// A ViewportFrame's recorded camera is its CurrentCamera's at every frame: before the camera first moves (the frame's own
/// CameraCFrame and CameraFieldOfView, which no script can read, were recorded as the identity and 0 there), when the frame comes
/// back, moved meanwhile or not, and once it is given another camera, whatever the first one does then.
#[test]
fn a_viewport_frames_recorded_camera_is_its_current_cameras() {
    let (playback, _, scene, _) = record(
        r#"
        local Portal = Instance.new("Part")
        Portal.Name = "Portal"
        Portal.Anchored = true
        Portal.Parent = workspace
        local function Window(Name: string)
            local Gui = Instance.new("SurfaceGui")
            Gui.Name = Name
            Gui.Parent = Portal
            local Camera = Instance.new("Camera")
            Camera.CFrame = CFrame.new(5, 6, 7)
            Camera.FieldOfView = 40
            Camera.Parent = Gui
            local Frame = Instance.new("ViewportFrame")
            Frame.CurrentCamera = Camera
            Frame.Parent = Gui
            return Gui, Camera, Frame
        end
        local _, Moved = Window("Moves")
        local Still = Window("Still")
        local Away, AwayCamera = Window("Away")
        local _, Old, Given = Window("Given")
        task.spawn(function()
            for _ = 1, 3 do task.wait() end
            Still.Parent = nil
            Away.Parent = nil
            local New = Instance.new("Camera")
            New.CFrame = CFrame.new(1, 2, 3)
            New.FieldOfView = 50
            New.Parent = Given
            Given.CurrentCamera = New
            task.wait()
            AwayCamera.CFrame = CFrame.new(8, 6, 7)
            AwayCamera.FieldOfView = 30
            Old.CFrame = CFrame.new(-9, -9, -9)
            task.wait()
            Still.Parent = Portal
            Away.Parent = Portal
            for Step = 1, 3 do
                Moved.CFrame = CFrame.new(5 + Step, 6, 7)
                task.wait()
            end
        end)
        "#,
        12,
    );
    let poses = |window: &str| views(&playback, &scene, &["Portal", window, "ViewportFrame"]);
    let start = ([5.0, 6.0, 7.0], 40.0);
    let moves = poses("Moves");
    assert_eq!((moves[0], *moves.last().unwrap()), (start, ([8.0, 6.0, 7.0], 40.0)), "{playback}");
    assert!(moves.iter().all(|(place, fov)| (5.0..=8.0).contains(&place[0]) && place[1..] == [6.0, 7.0] && *fov == 40.0), "{moves:?}");
    assert_eq!(poses("Still"), [start], "{playback}");
    assert_eq!(poses("Away"), [start, ([8.0, 6.0, 7.0], 30.0)], "{playback}");
    assert_eq!(poses("Given"), [start, ([1.0, 2.0, 3.0], 50.0)], "{playback}");
}

/// BillboardGuis in the PlayerGui draw on whatever they are adorned to in the world, as Roblox draws
/// them: an invisible HumanoidRootPart (an emote can hang its portrait on one), an attachment, a
/// part in the CurrentCamera, a part that enters the world after the GUI. The Adornee may be written
/// after the GUI is parented, in a frame where nothing else moves (it appears then), cleared (it
/// leaves) or changed (the playback names the new one).
#[test]
fn player_gui_billboards_draw_on_any_adornee_in_the_world() {
    let (playback, _, scene, _) = record(
        r#"
        local PlayerGui = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        local function Billboard(Name, Adornee)
            local Gui = Instance.new("BillboardGui")
            Gui.Name = Name
            Gui.Size = UDim2.fromOffset(100, 100)
            Gui.Adornee = Adornee
            Instance.new("Frame").Parent = Gui
            Gui.Parent = PlayerGui
            return Gui
        end
        local Character = Instance.new("Model")
        Character.Name = "Character"
        local Root = Instance.new("Part")
        Root.Name = "HumanoidRootPart"
        Root.Transparency = 1
        Root.Parent = Character
        Instance.new("Humanoid").Parent = Character
        local RootAttachment = Instance.new("Attachment")
        RootAttachment.Name = "RootAttachment"
        RootAttachment.Parent = Root
        Character.Parent = workspace
        local Local = Instance.new("Model")
        Local.Name = "Local"
        local Ghost = Instance.new("Part")
        Ghost.Name = "Ghost"
        Ghost.Transparency = 1
        Ghost.Parent = Local
        Local.Parent = workspace.CurrentCamera
        local Spawned = Instance.new("Part")
        Spawned.Name = "Spawned"
        Billboard("OnRoot", Root)
        Billboard("OnAttachment", RootAttachment)
        Billboard("OnCameraPart", Ghost)
        Billboard("Early", Spawned)
        local Late = Billboard("Late", nil)
        local Cleared = Billboard("Cleared", Root)
        local Moved = Billboard("Moved", Root)
        task.delay(0.05, function() Spawned.Parent = workspace end)
        task.delay(0.1, function()
            Late.Adornee = Root
            Cleared.Adornee = nil
        end)
        task.delay(0.15, function() Moved.Adornee = Ghost end)
        "#,
        12,
    );
    for path in [
        &["Character", "HumanoidRootPart", "OnRoot"][..],
        &["Character", "HumanoidRootPart", "RootAttachment", "OnAttachment"],
        &["Local", "Ghost", "OnCameraPart"],
        &["Spawned", "Early"],
        &["Character", "HumanoidRootPart", "Late", "Frame"],
        &["Character", "HumanoidRootPart", "Cleared"],
        &["Character", "HumanoidRootPart", "Moved"],
    ] {
        assert_eq!(instance(&scene, path).class, if path.last() == Some(&"Frame") { "Frame" } else { "BillboardGui" });
    }
    let enabled = |target: &str| -> Vec<(f64, bool)> {
        find(&playback["actions"], |a| a["target"] == target && a["set"]["Enabled"].is_boolean()).iter().map(|a| (a["at"].as_f64().unwrap(), a["set"]["Enabled"].as_bool().unwrap())).collect()
    };
    assert_eq!(enabled("Spawned.Early"), [(0.05, true)], "{playback}");
    assert_eq!(enabled("Character.HumanoidRootPart.Late"), [(0.1, true)], "appears once adorned: {playback}");
    assert_eq!(enabled("Character.HumanoidRootPart.Cleared"), [(0.1, false)], "leaves once its Adornee is cleared: {playback}");
    let moved = find(&playback["actions"], |a| a["target"] == "Character.HumanoidRootPart.Moved" && a["set"]["Adornee"].is_string());
    assert!(moved.len() == 1 && moved[0]["set"]["Adornee"] == "Local.Ghost" && moved[0]["at"] == 0.15, "{playback}");
}

/// A cutscene's fade (a transition): a ScreenGui parented to the PlayerGui, its full-screen
/// Frame tweened black and back, the GUI destroyed after. It is recorded in the scene's PlayerGui with
/// its tween and hidden (Enabled off) once gone; a ScreenGui in a Folder of the PlayerGui is recorded
/// beside it, and a SurfaceGui inside one adorned to a part still draws on that part.
#[test]
fn player_gui_screen_guis_are_recorded_in_the_scenes_player_gui() {
    let (playback, _, scene, _) = record(
        r#"
        local TweenService = game:GetService("TweenService")
        local PlayerGui = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        local Portal = Instance.new("Part")
        Portal.Name = "Portal"
        Portal.Parent = workspace
        task.delay(0.05, function()
            local Transition = Instance.new("ScreenGui")
            Transition.Name = "Transition"
            Transition.IgnoreGuiInset = true
            Transition.DisplayOrder = 3
            local Loading = Instance.new("Frame")
            Loading.Name = "LOADING"
            Loading.Size = UDim2.fromScale(1, 1)
            Loading.BackgroundColor3 = Color3.new(0, 0, 0)
            Loading.BackgroundTransparency = 1
            Loading.Parent = Transition
            local Window = Instance.new("SurfaceGui")
            Window.Name = "Window"
            Window.Adornee = Portal
            Window.Parent = Transition
            Transition.Parent = PlayerGui
            TweenService:Create(Loading, TweenInfo.new(0.1, Enum.EasingStyle.Linear), { BackgroundTransparency = 0 }):Play()
            task.delay(0.15, Transition.Destroy, Transition)
        end)
        local Folder = Instance.new("Folder")
        Folder.Name = "Screens"
        Folder.Parent = PlayerGui
        local Hud = Instance.new("ScreenGui")
        Hud.Name = "Hud"
        Hud.Parent = Folder
        Instance.new("TextLabel").Parent = Hud
        "#,
        20,
    );
    let player_gui = instance(&scene, &["PlayerGui"]);
    assert_eq!(player_gui.class, "PlayerGui");
    let transition = instance(&scene, &["PlayerGui", "Transition"]);
    assert_eq!(transition.class, "ScreenGui");
    assert!(matches!(transition.properties.get(&rbx_dom_weak::ustr("DisplayOrder")), Some(Variant::Int32(3))));
    assert!(matches!(transition.properties.get(&rbx_dom_weak::ustr("Enabled")), Some(Variant::Bool(false))), "hidden in the file until it appears");
    instance(&scene, &["PlayerGui", "Transition", "LOADING"]);
    instance(&scene, &["PlayerGui", "Hud", "TextLabel"]);
    instance(&scene, &["Portal", "Window"]);
    assert!(scene.root().children().iter().all(|r| scene.get_by_ref(*r).unwrap().name != "Screens"), "the Folder is not recorded");
    let fade = find(&playback["tweens"], |t| t["target"] == "PlayerGui.Transition.LOADING" && t["property"] == "BackgroundTransparency");
    assert_eq!(fade.len(), 1, "{playback}");
    let keys = fade[0]["keys"].as_array().unwrap();
    let last = keys.last().unwrap();
    assert!(last["value"].as_f64() == Some(0.0) && (last["at"].as_f64().unwrap() - 0.15).abs() < 0.03, "{keys:?}");
    let enabled: Vec<(f64, bool)> =
        find(&playback["actions"], |a| a["target"] == "PlayerGui.Transition" && a["set"]["Enabled"].is_boolean()).iter().map(|a| (a["at"].as_f64().unwrap(), a["set"]["Enabled"].as_bool().unwrap())).collect();
    assert!(enabled.len() == 2 && enabled[0].1 && !enabled[1].1 && (enabled[0].0 - 0.05).abs() < 0.03 && (enabled[1].0 - 0.2).abs() < 0.03, "shown, then hidden once destroyed: {enabled:?}");
}

/// A CanvasGroup's GroupTransparency and GroupColor3 are followed (issue 91: a menu that started hidden drew frozen at
/// its first value when it faded in). The file holds the value it appeared with; the tint, written once, is a `set`;
/// the transparency, set and then tweened, is one keyed tween through each value it held.
#[test]
fn a_canvas_groups_fade_and_tint_are_recorded() {
    let (playback, _, scene, _) = record(
        r#"
        local TweenService = game:GetService("TweenService")
        local PlayerGui = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        local Menu = Instance.new("ScreenGui")
        Menu.Name = "Menu"
        local Group = Instance.new("CanvasGroup")
        Group.Name = "Group"
        Group.Size = UDim2.fromScale(0.5, 0.5)
        Group.GroupTransparency = 1
        Group.Parent = Menu
        Menu.Parent = PlayerGui
        task.delay(0.05, function()
            Group.GroupTransparency = 0.5
            Group.GroupColor3 = Color3.new(1, 0, 0)
            task.wait(0.05)
            TweenService:Create(Group, TweenInfo.new(0.1, Enum.EasingStyle.Linear), { GroupTransparency = 0 }):Play()
        end)
        "#,
        20,
    );
    let group = instance(&scene, &["PlayerGui", "Menu", "Group"]);
    assert_eq!(group.class, "CanvasGroup");
    assert_eq!(group.properties.get(&"GroupTransparency".into()), Some(&Variant::Float32(1.0)), "the file holds the value it appeared with");
    let target = "PlayerGui.Menu.Group";
    let tints: Vec<(f64, Vec<f64>)> = find(&playback["actions"], |a| a["target"] == target && a["set"]["GroupColor3"].is_array())
        .iter()
        .map(|a| (a["at"].as_f64().unwrap(), a["set"]["GroupColor3"].as_array().unwrap().iter().map(|c| c.as_f64().unwrap()).collect()))
        .collect();
    assert!(tints.len() == 1 && (tints[0].0 - 0.05).abs() < 0.03 && tints[0].1 == [1.0, 0.0, 0.0], "the tint, written once: {tints:?}");
    let fades = find(&playback["tweens"], |t| t["target"] == target && t["property"] == "GroupTransparency");
    assert_eq!(fades.len(), 1, "{playback}");
    let keys: Vec<(f64, f64)> = fades[0]["keys"].as_array().unwrap().iter().map(|k| (k["at"].as_f64().unwrap(), k["value"].as_f64().unwrap())).collect();
    assert_eq!(keys.first().map(|k| k.1), Some(1.0), "from the file's value: {keys:?}");
    assert!(keys.iter().any(|&(at, value)| value == 0.5 && (at - 0.05).abs() < 0.03), "the set: {keys:?}");
    let last = keys.last().unwrap();
    assert!(last.1 == 0.0 && (last.0 - 0.2).abs() < 0.04, "the tween's end: {keys:?}");
    assert!(find(&playback["actions"], |a| a["target"] == target && !a["set"]["GroupTransparency"].is_null()).is_empty(), "keyed, not set: {playback}");
}

/// A MeshPart bound to an EditableMesh points at a snapshot of it, and a later edit of the mesh is
/// recorded as the part's MeshContent switching to a new snapshot, InitialSize keeping the size the
/// part was made at (r-object scales by it).
#[test]
fn an_editable_mesh_edit_reaches_its_part() {
    let (playback, _, scene, _) = record(
        r#"
        local AssetService = game:GetService("AssetService")
        local Mesh = AssetService:CreateEditableMesh()
        local A = Mesh:AddVertex(Vector3.new(0, 0, 0))
        local B = Mesh:AddVertex(Vector3.new(1, 0, 0))
        local C = Mesh:AddVertex(Vector3.new(0, 1, 0))
        Mesh:AddTriangle(A, B, C)
        local Part = AssetService:CreateMeshPartAsync(Content.fromObject(Mesh))
        Part.Name = "Wave"
        Part.Parent = workspace
        task.delay(0.05, function()
            Mesh:SetPosition(B, Vector3.new(2, 0, 0))
        end)
        "#,
        8,
    );
    let wave = instance(&scene, &["Wave"]);
    let first = match wave.properties.get(&rbx_dom_weak::ustr("MeshContent")) {
        Some(Variant::ContentId(id)) => id.as_str().to_string(),
        Some(Variant::Content(content)) => format!("{content:?}"),
        other => panic!("MeshContent {other:?}"),
    };
    assert!(first.contains("file://"), "{first}");
    assert!(matches!(wave.properties.get(&rbx_dom_weak::ustr("InitialSize")), Some(Variant::Vector3(size)) if size.x == 1.0 && size.y == 1.0), "{:?}", wave.properties.get(&rbx_dom_weak::ustr("InitialSize")));
    let swaps = find(&playback["actions"], |a| a["target"] == "Wave" && a["set"]["MeshContent"].is_string());
    assert!(swaps.len() == 1 && swaps[0]["set"]["MeshContent"].as_str().unwrap().starts_with("file://") && !first.contains(swaps[0]["set"]["MeshContent"].as_str().unwrap()), "{swaps:?}");
}

/// An R15 body's MeshParts are recorded with the InitialSize of their meshes (each part's unscaled size), which r-object scales
/// each mesh by (Size / InitialSize), a scaled body's too: without one r-object took MeshPart's default, 1 x 1 x 1, and drew a
/// player's torso twice as wide as its legs, its arms inside it.
#[test]
fn an_r15_bodys_meshparts_are_recorded_with_their_meshes_size() {
    use rbx_dom_weak::types::Vector3;
    let (_, _, scene, _) = record(
        r#"
        local Body = game:GetService("Players"):CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
        Body.Name = "Body"
        Body.Parent = workspace
        "#,
        2,
    );
    let initial = |part: &str| match instance(&scene, &["Body", part]).properties.get(&rbx_dom_weak::ustr("InitialSize")) {
        Some(Variant::Vector3(size)) => *size,
        other => panic!("{part}'s InitialSize: {other:?}"),
    };
    assert_eq!(initial("UpperTorso"), Vector3::new(2.0, 1.6000004, 1.0));
    assert_eq!(initial("LowerTorso"), Vector3::new(2.0, 0.4001007, 1.0));
    assert_eq!(initial("Head"), Vector3::new(1.1961951, 1.2029438, 1.1979091));
    assert_eq!(initial("RightHand"), Vector3::new(1.0, 0.30010033, 1.0));
    let size = match instance(&scene, &["Body", "UpperTorso"]).properties.get(&rbx_dom_weak::ustr("Size")) {
        Some(Variant::Vector3(size)) => *size,
        other => panic!("Size: {other:?}"),
    };
    assert!(size != initial("UpperTorso"), "the description scales the body: {size:?}");
}

/// A world GUI's content records every property its classes save, not only those drawn as they change: a player's name tag
/// that measured its layout with AutomaticSize and then turned it off (and set its alignment) was drawn auto-sizing in r-object,
/// the name 118 GUI pixels right of the head. An enum is set, never keyed between two items.
#[test]
fn a_world_guis_layout_writes_are_recorded() {
    let (playback, _, _, _) = record(
        r#"
        local Part = Instance.new("Part")
        Part.Name = "Holder"
        Part.Anchored = true
        Part.Parent = workspace
        local Tag = Instance.new("BillboardGui")
        Tag.Name = "Tag"
        Tag.Size = UDim2.fromOffset(200, 50)
        Tag.Parent = Part
        local Lockup = Instance.new("Frame")
        Lockup.Name = "Lockup"
        Lockup.AutomaticSize = Enum.AutomaticSize.XY
        Lockup.Parent = Tag
        local Name = Instance.new("TextLabel")
        Name.Name = "Name"
        Name.Parent = Lockup
        local Button = Instance.new("TextButton")
        Button.Name = "Button"
        Button.Parent = Tag
        task.delay(0.05, function()
            Lockup.AutomaticSize = Enum.AutomaticSize.None
            Lockup.LayoutOrder = 3
            Name.TextXAlignment = Enum.TextXAlignment.Left
            Name.TextWrapped = true
            Button.Text = "Go"
            Tag.SizeOffset = Vector2.new(0, 0.5)
        end)
        "#,
        8,
    );
    let set = |target: &str, property: &str| -> Vec<Json> {
        find(&playback["actions"], |a| a["target"] == target && !a["set"][property].is_null()).iter().map(|a| a["set"][property].clone()).collect()
    };
    assert_eq!(set("Holder.Tag.Lockup", "AutomaticSize"), vec![serde_json::json!(0.0)], "{playback}");
    assert_eq!(set("Holder.Tag.Lockup", "LayoutOrder"), vec![serde_json::json!(3.0)]);
    assert_eq!(set("Holder.Tag.Lockup.Name", "TextXAlignment"), vec![serde_json::json!(0.0)]);
    assert_eq!(set("Holder.Tag.Lockup.Name", "TextWrapped"), vec![serde_json::json!(true)]);
    assert_eq!(set("Holder.Tag.Button", "Text"), vec![serde_json::json!("Go")]);
    assert_eq!(set("Holder.Tag", "SizeOffset"), vec![serde_json::json!([0.0, 0.5])]);
}

/// ApplyMesh of a smaller mesh onto a part already in the world is recorded with the InitialSize it
/// gives the part, so r-object scales the new mesh by Size / its own size (an effect that applies
/// a head-only mesh to a clone of a creature's body: r-object kept the body's InitialSize and drew the
/// head squashed to 0.4 x 0.23 x 0.13).
#[test]
fn apply_mesh_records_the_initial_size() {
    let (playback, _, _, _) = record(
        r#"
        local AssetService = game:GetService("AssetService")
        local function make(size)
            local Mesh = AssetService:CreateEditableMesh()
            local A = Mesh:AddVertex(Vector3.zero)
            local B = Mesh:AddVertex(Vector3.new(size, 0, 0))
            local C = Mesh:AddVertex(Vector3.new(0, size, size))
            Mesh:AddTriangle(A, B, C)
            return AssetService:CreateMeshPartAsync(Content.fromObject(Mesh))
        end
        local Body, Head = make(8), make(2)
        Body.Name = "Body"
        Body.Parent = workspace
        task.delay(0.05, function()
            Body:ApplyMesh(Head)
            Body.Size = Head.MeshSize
        end)
        "#,
        8,
    );
    let sets = find(&playback["actions"], |a| a["target"] == "Body" && a["set"]["InitialSize"].is_array());
    assert!(sets.len() == 1 && sets[0]["set"]["InitialSize"] == serde_json::json!([2.0, 2.0, 2.0]), "{sets:?}");
}

/// A MeshPart from a model file is recorded with the file's InitialSize (r-object scales its mesh by Size / InitialSize): loaded
/// into the world, cloned, and cloned then moved in, with no set of it in the playback.
#[test]
fn a_file_meshparts_initial_size_is_recorded() {
    use rbx_dom_weak::types::Vector3;
    let dir = crate::test_temp::Temp::new("initial-size");
    let mut model = rbx_dom_weak::WeakDom::new(rbx_dom_weak::InstanceBuilder::new("DataModel"));
    let knife = model.insert(
        model.root_ref(),
        rbx_dom_weak::InstanceBuilder::new("MeshPart")
            .with_name("Knife")
            .with_property("MeshId", rbx_dom_weak::types::ContentId::from("rbxassetid://1"))
            .with_property("InitialSize", Vector3::new(0.355, 3.0, 0.768))
            .with_property("Size", Vector3::new(0.71, 6.0, 1.536)),
    );
    let mut file = Vec::new();
    rbx_binary::to_writer(&mut file, &model, &[knife]).unwrap();
    let path = dir.join("Knife.rbxm");
    std::fs::write(&path, file).unwrap();
    let mounts = [format!("ReplicatedStorage/Knife={}", path.to_string_lossy()), format!("Workspace/Loaded={}", path.to_string_lossy())];
    let (playback, _, scene, _, _) = record_prepared(
        Options { mode: "play".into(), ..Options::default() },
        r#"
        local Knife = game:GetService("ReplicatedStorage").Knife
        local Cloned = Knife:Clone()
        Cloned.Name = "Cloned"
        Cloned.Parent = workspace
        local Moved = Knife:Clone()
        Moved.Name = "Moved"
        task.delay(0.05, function()
            Moved.Parent = workspace
        end)
        "#,
        6,
        false,
        &|engine| {
            for mount in &mounts {
                crate::project::mount_at(engine, &crate::project::Mount::parse(mount, false).unwrap()).unwrap();
            }
        },
    );
    for name in ["Loaded", "Cloned", "Moved"] {
        let initial = instance(&scene, &[name]).properties.get(&rbx_dom_weak::ustr("InitialSize"));
        assert!(matches!(initial, Some(Variant::Vector3(size)) if *size == Vector3::new(0.355, 3.0, 0.768)), "{name}: {initial:?}");
    }
    assert!(find(&playback["actions"], |a| a["set"]["InitialSize"].is_array()).is_empty(), "{playback}");
}

/// What r-object draws of a part, its mesh and decal, a sky, a constraint, a force field and a character's clothing reaches
/// the render when a script changes it after the instance appeared: each write is a set at its frame (a skybox face and
/// a shirt's template as the Content the scene holds, a brick colour as its Color3), as the same write before the
/// first frame is in the scene.
#[test]
fn drawn_properties_written_later_are_recorded() {
    let (playback, _, _, _) = record(
        r#"
        local Lighting = game:GetService("Lighting")
        local Sky = Instance.new("Sky")
        Sky.Parent = Lighting
        local Part = Instance.new("Part")
        Part.Name = "Block"
        Part.Anchored = true
        Part.Parent = workspace
        local Mesh = Instance.new("BlockMesh")
        Mesh.Parent = Part
        local Decal = Instance.new("Decal")
        Decal.Parent = Part
        local Rope = Instance.new("RopeConstraint")
        Rope.Parent = Part
        local Field = Instance.new("ForceField")
        Field.Parent = Part
        local Rig = Instance.new("Model")
        Rig.Name = "Rig"
        local Shirt = Instance.new("Shirt")
        Shirt.Parent = Rig
        local Colors = Instance.new("BodyColors")
        Colors.Parent = Rig
        Rig.Parent = workspace
        task.delay(0.1, function()
            Part.CastShadow = false
            Part.Shape = Enum.PartType.Ball
            Part.TopSurface = Enum.SurfaceType.Smooth
            Mesh.Scale = Vector3.new(0.5, 2, 0.5)
            Decal.Face = Enum.NormalId.Top
            Sky.SkyboxBk = "rbxassetid://3"
            Sky.StarCount = 0
            Rope.Visible = true
            Rope.Thickness = 0.5
            Field.Visible = false
            Shirt.ShirtTemplate = "rbxassetid://4"
            Colors.HeadColor = BrickColor.new("Really red")
        end)
        "#,
        12,
    );
    let set = |target: &str, name: &str| find(&playback["actions"], |a| a["target"] == target && !a["set"][name].is_null()).iter().map(|a| (a["at"].as_f64().unwrap(), a["set"][name].clone())).collect::<Vec<_>>();
    for (target, name, value) in [
        ("Block", "CastShadow", json!(false)),
        ("Block", "Shape", json!(0.0)),
        ("Block", "TopSurface", json!(0.0)),
        ("Block.Mesh", "Scale", json!([0.5, 2.0, 0.5])),
        ("Block.Decal", "Face", json!(1.0)),
        ("~Lighting.Sky", "SkyboxBackContent", json!("rbxassetid://3")),
        ("~Lighting.Sky", "StarCount", json!(0.0)),
        ("Block.RopeConstraint", "Visible", json!(true)),
        ("Block.RopeConstraint", "Thickness", json!(0.5)),
        ("Block.ForceField", "Visible", json!(false)),
        ("Rig.Clothing", "ShirtTemplateContent", json!("rbxassetid://4")),
        ("Rig.Body Colors", "HeadColor3", json!([1.0, 0.0, 0.0])),
    ] {
        let sets = set(target, name);
        assert!(sets.len() == 1 && (sets[0].0 - 0.1).abs() < 0.03 && sets[0].1 == value, "{target}.{name}: {sets:?}\n{playback}");
    }
}

/// A limb's Color that a BodyColors and a script write in one step is recorded as the later write left it, whichever that is
#[test]
fn a_limb_written_twice_in_one_step_records_its_last_color() {
    let (playback, _, _, _) = record(
        r#"
        local RED, GREEN = Color3.new(1, 0, 0), Color3.new(0, 1, 0)
        for _, Name in { "Body", "Limb" } do
            local Rig = Instance.new("Model")
            Rig.Name = Name
            local Head = Instance.new("Part")
            Head.Name, Head.Anchored, Head.Parent = "Head", true, Rig
            Instance.new("Humanoid", Rig)
            local Colors = Instance.new("BodyColors", Rig)
            Rig.Parent = workspace
            task.delay(0.1, function()
                if Name == "Body" then
                    Head.Color = GREEN
                    Colors.HeadColor3 = RED
                else
                    Colors.HeadColor3 = RED
                    Head.Color = GREEN
                end
            end)
        end
        "#,
        12,
    );
    for (rig, last) in [("Body", json!([1.0, 0.0, 0.0])), ("Limb", json!([0.0, 1.0, 0.0]))] {
        let sets: Vec<_> = find(&playback["actions"], |action| action["target"] == format!("{rig}.Head") && !action["set"]["Color"].is_null()).iter().map(|action| action["set"]["Color"].clone()).collect();
        assert_eq!(sets, [last], "{rig}: {playback}");
    }
}

/// PivotTo already moves the parts and attachments in their tracks. Playback still needs the primary part's
/// explicit offset to find the model pivot at particle birth.
#[test]
fn a_primary_parts_offset_is_recorded_once_across_model_pivots() {
    let (playback, _, _, _) = record(
        r#"
        local Outer = Instance.new("Model")
        Outer.Name = "Outer"
        local Inner = Instance.new("Model")
        Inner.Name = "Inner"
        Inner.Parent = Outer
        local Part = Instance.new("Part")
        Part.Name = "Block"
        Part.Anchored = true
        Part.Parent = Inner
        Inner.PrimaryPart = Part
        Outer.Parent = workspace
        task.delay(0.1, function()
            Part.PivotOffset = CFrame.new(0, 1, 0)
            for Step = 1, 3 do
                Outer:PivotTo(CFrame.new(Step, 5, 0))
                task.wait()
            end
        end)
        "#,
        12,
    );
    check_steps(&playback, "Outer.Inner.Block", "PivotOffset", &[(6, translated(0.0, 1.0))]);
    assert!(find(&playback["actions"], |a| a["set"].get("WorldPivotData").is_some()).is_empty());
    assert!(find(&playback["tweens"], |t| t["property"] == "WorldPivotData").is_empty());
}

/// A script that swaps a MeshPart's texture through TextureContent (the Content property r-object reads
/// before TextureID) is recorded as a set of TextureContent, so the swap reaches the render.
#[test]
fn a_texture_content_swap_is_recorded() {
    let (playback, _, _, _) = record(
        r#"
        local Part = Instance.new("MeshPart")
        Part.Name = "Skin"
        Part.TextureContent = Content.fromUri("rbxassetid://1")
        Part.Parent = workspace
        task.delay(0.1, function()
            Part.TextureContent = Content.fromUri("rbxassetid://2")
        end)
        "#,
        12,
    );
    let swaps = find(&playback["actions"], |a| a["target"] == "Skin" && a["set"]["TextureContent"].is_string());
    let values: Vec<(f64, &str)> = swaps.iter().map(|a| (a["at"].as_f64().unwrap(), a["set"]["TextureContent"].as_str().unwrap())).collect();
    assert!(values.len() == 1 && (values[0].0 - 0.1).abs() < 0.03 && values[0].1 == "rbxassetid://2", "{values:?}");
}

/// A text's font changed after it appeared reaches the render: a Font or FontFace write is a set of FontFace (its family's
/// URI, its weight's and style's item values) at its frame, as the scene file holds the font it appeared with, and no
/// property is left unsupported.
#[test]
fn a_font_change_is_recorded() {
    let (playback, _, scene, summary) = record(
        r#"
        local PlayerGui = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        local Menu = Instance.new("ScreenGui")
        Menu.Name = "Menu"
        local Label = Instance.new("TextLabel")
        Label.Name = "Label"
        Label.Font = Enum.Font.SourceSans
        Label.Parent = Menu
        Menu.Parent = PlayerGui
        task.delay(0.05, function()
            Label.Font = Enum.Font.Arcade
            task.wait(0.05)
            Label.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.Bold, Enum.FontStyle.Italic)
        end)
        "#,
        12,
    );
    let label = instance(&scene, &["PlayerGui", "Menu", "Label"]);
    assert!(matches!(label.properties.get(&"FontFace".into()), Some(Variant::Font(font)) if font.family == "rbxasset://fonts/families/SourceSansPro.json"), "{:?}", label.properties.get(&"FontFace".into()));
    let sets: Vec<(f64, Json)> = find(&playback["actions"], |a| a["target"] == "PlayerGui.Menu.Label" && !a["set"]["FontFace"].is_null())
        .iter()
        .map(|a| (a["at"].as_f64().unwrap(), a["set"]["FontFace"].clone()))
        .collect();
    assert_eq!(sets.len(), 2, "{playback}");
    assert!((sets[0].0 - 0.05).abs() < 0.03 && sets[0].1 == json!({"family": "rbxasset://fonts/families/PressStart2P.json", "weight": 400, "style": 0}), "{sets:?}");
    assert!((sets[1].0 - 0.1).abs() < 0.04 && sets[1].1 == json!({"family": "rbxasset://fonts/families/GothamSSm.json", "weight": 700, "style": 1}), "{sets:?}");
    assert!(summary["unsupported"].as_array().unwrap().is_empty(), "{summary}");
}

/// A ParticleEmitter's Detail & Warp members (0.749's beta, in the API data since 0.751) reach
/// the render: the scene holds what the emitter appeared with, its defaults too, and the playback sets what a script changes later.
#[test]
fn a_particle_emitters_detail_and_warp_members_are_recorded() {
    let (playback, _, scene, _) = record(
        r#"
        local Part = Instance.new("Part")
        Part.Name = "Smoke"
        Part.Anchored = true
        local Emitter = Instance.new("ParticleEmitter")
        Emitter.DetailEnabled = true
        Emitter.DetailContent = Content.fromUri("rbxassetid://1")
        Emitter.Parent = Part
        Part.Parent = workspace
        task.delay(0.1, function()
            Emitter.WarpEnabled = true
            Emitter.WarpContent = Content.fromUri("rbxassetid://2")
            Emitter.AlphaErosion = NumberSequence.new(0.5)
            Emitter.WarpRotation = NumberRange.new(-30, 45)
        end)
        "#,
        12,
    );
    let emitter = instance(&scene, &["Smoke", "ParticleEmitter"]);
    let property = |name: &str| emitter.properties.get(&rbx_dom_weak::ustr(name));
    let uri = |name: &str| match property(name) {
        Some(Variant::Content(content)) => content.as_uri().map(str::to_string),
        other => panic!("{name}: {other:?}"),
    };
    assert_eq!(property("DetailEnabled"), Some(&Variant::Bool(true)));
    assert_eq!(uri("DetailContent").as_deref(), Some("rbxassetid://1"));
    assert_eq!(property("WarpEnabled"), Some(&Variant::Bool(false)), "a default");
    assert!(matches!(property("WarpSize"), Some(Variant::NumberSequence(size)) if size.keypoints.iter().all(|point| point.value == 1.0)), "a default: {:?}", property("WarpSize"));
    let set = |name: &str| find(&playback["actions"], |a| a["target"] == "Smoke.ParticleEmitter" && !a["set"][name].is_null()).iter().map(|a| (a["at"].as_f64().unwrap(), a["set"][name].clone())).collect::<Vec<_>>();
    for (name, value) in [("WarpEnabled", json!(true)), ("WarpContent", json!("rbxassetid://2")), ("AlphaErosion", json!([[0.0, 0.5, 0.0], [1.0, 0.5, 0.0]])), ("WarpRotation", json!([-30.0, 45.0]))] {
        let sets = set(name);
        assert!(sets.len() == 1 && (sets[0].0 - 0.1).abs() < 0.03 && sets[0].1 == value, "{name}: {sets:?}");
    }
}

/// A script that switches a part's MaterialVariant among named variants (water whose ripples are a run
/// of variants shown one at a time) is recorded as a set of MaterialVariant at the frame of each switch,
/// on a MeshPart made from an EditableMesh and on a plain Part alike: switches in consecutive frames stay
/// set actions (a name is not keyed), a write of the name already shown is none, and the empty name
/// (back to the base material) is one. The scene holds the name a part appeared with. Material, the
/// enum, plays beside it as its item's number.
#[test]
fn a_material_variant_switch_is_recorded() {
    let (playback, _, scene, summary) = record(
        r#"
        local AssetService = game:GetService("AssetService")
        local RunService = game:GetService("RunService")
        local Mesh = AssetService:CreateEditableMesh()
        local A = Mesh:AddVertex(Vector3.new(0, 0, 0))
        local B = Mesh:AddVertex(Vector3.new(1, 0, 0))
        local C = Mesh:AddVertex(Vector3.new(0, 0, 1))
        Mesh:AddTriangle(A, B, C)
        local Sea = AssetService:CreateMeshPartAsync(Content.fromObject(Mesh))
        Sea.Name = "Sea"
        Sea.MaterialVariant = "Water01"
        Sea.Parent = workspace
        local Slab = Instance.new("Part")
        Slab.Name = "Slab"
        Slab.MaterialVariant = "Water01"
        Slab.Parent = workspace
        -- the name shown from each frame on
        local Shown = { [2] = "Water02", [3] = "Water02", [4] = "Water03", [5] = "Water01" }
        local Frame = 0
        RunService.PreRender:Connect(function()
            Frame += 1
            local Name = Shown[Frame]
            if Name then
                Sea.MaterialVariant = Name
                Slab.MaterialVariant = Name
            end
            if Frame == 7 then
                Slab.MaterialVariant = ""
                Slab.Material = Enum.Material.Slate
            end
        end)
        "#,
        10,
    );
    let named = |part: &str| match instance(&scene, &[part]).properties.get(&rbx_dom_weak::ustr("MaterialVariant")) {
        Some(Variant::String(name)) => name.clone(),
        other => panic!("{part}'s MaterialVariant {other:?}"),
    };
    assert_eq!((named("Sea"), named("Slab")), ("Water01".to_string(), "Water01".to_string()), "as each appeared");
    let switches = |part: &str| -> Vec<(f64, String)> {
        find(&playback["actions"], |a| a["target"] == part && a["set"]["MaterialVariant"].is_string())
            .iter()
            .map(|a| ((a["at"].as_f64().unwrap() * 60.0).round(), a["set"]["MaterialVariant"].as_str().unwrap().to_string()))
            .collect()
    };
    let run = [(2.0, "Water02".to_string()), (4.0, "Water03".to_string()), (5.0, "Water01".to_string())];
    assert_eq!(switches("Sea"), run, "{}", playback["actions"]);
    assert_eq!(switches("Slab"), [&run[..], &[(7.0, String::new())]].concat(), "{}", playback["actions"]);
    let materials: Vec<(f64, f64)> = find(&playback["actions"], |a| a["set"]["Material"].is_number())
        .iter()
        .map(|a| ((a["at"].as_f64().unwrap() * 60.0).round(), a["set"]["Material"].as_f64().unwrap()))
        .collect();
    assert_eq!(materials, [(7.0, 800.0)], "Slate, on the Slab: {}", playback["actions"]);
    assert!(find(&playback["tweens"], |t| t["property"] == "MaterialVariant").is_empty(), "{}", playback["tweens"]);
    assert!(summary["unsupported"].as_array().unwrap().is_empty(), "{summary}");
}

/// A MeshPart whose texture a script clears mid-run (TextureID = "" or TextureContent = Content.none)
/// draws untextured from that frame: a part in the world gets a set of the empty texture then, and a
/// textured part that enters the world after the clear is in the scene with none. The parts loaded
/// from a model file keep the file's TextureContent too, which the scene once wrote back over the
/// cleared TextureID.
#[test]
fn a_cleared_mesh_part_texture_is_recorded_as_none() {
    let dir = crate::test_temp::Temp::new("cleared-texture");
    let mut model = rbx_dom_weak::WeakDom::new(rbx_dom_weak::InstanceBuilder::new("DataModel"));
    let textured = |name: &str, uri: &str| {
        rbx_dom_weak::InstanceBuilder::new("MeshPart")
            .with_name(name)
            .with_property("TextureContent", rbx_dom_weak::types::Content::from_uri(uri))
    };
    let top = model.insert(model.root_ref(), rbx_dom_weak::InstanceBuilder::new("Folder").with_name("Parts").with_children([textured("ById", "rbxassetid://2"), textured("ByContent", "rbxassetid://3")]));
    let mut file = Vec::new();
    rbx_binary::to_writer(&mut file, &model, &[top]).unwrap();
    std::fs::write(dir.join("Parts.rbxm"), file).unwrap();
    let mount = crate::project::Mount::parse(&format!("ReplicatedStorage/Fixture={}", dir.to_string_lossy()), false).unwrap();
    let (playback, _, scene, _, _) = record_prepared(
        Options { mode: "play".into(), ..Options::default() },
        r#"
        local Parts = game:GetService("ReplicatedStorage").Fixture.Parts
        local Shown = Instance.new("MeshPart")
        Shown.Name = "Shown"
        Shown.TextureID = "rbxassetid://1"
        Shown.Parent = workspace
        task.delay(0.1, function()
            Shown.TextureID = ""
            local ById = Parts.ById:Clone()
            ById.TextureID = ""
            ById.Parent = workspace
            local ByContent = Parts.ByContent:Clone()
            ByContent.TextureContent = Content.none
            ByContent.Parent = workspace
        end)
        "#,
        12,
        false,
        &|engine| {
            crate::project::mount_at(engine, &mount).unwrap();
        },
    );
    let textures = |name: &str| -> Vec<String> {
        instance(&scene, &[name]).properties.iter().filter_map(|(property, value)| match value {
            Variant::Content(content) => match content.value() {
                rbx_dom_weak::types::ContentType::Uri(uri) => Some(format!("{property}={uri}")),
                _ => None,
            },
            Variant::ContentId(id) => Some(format!("{property}={}", id.as_str())),
            Variant::String(text) if property.as_str() == "TextureID" => Some(format!("{property}={text}")),
            _ => None,
        }).filter(|text| text.contains("rbxassetid://")).collect()
    };
    assert!(textures("Shown").iter().any(|text| text.ends_with("rbxassetid://1")), "{:?}", textures("Shown"));
    assert!(textures("ById").is_empty(), "{:?}", textures("ById"));
    assert!(textures("ByContent").is_empty(), "{:?}", textures("ByContent"));
    let sets: Vec<(f64, &str)> = find(&playback["actions"], |a| a["target"] == "Shown" && a["set"]["TextureContent"].is_string())
        .iter()
        .map(|a| (a["at"].as_f64().unwrap(), a["set"]["TextureContent"].as_str().unwrap()))
        .collect();
    assert!(sets.len() == 1 && (sets[0].0 - 0.1).abs() < 0.03 && sets[0].1.is_empty(), "{sets:?}");
}

/// ParticleEmitter, Beam and Trail keep TextureContent in Studio's dump outside rbx-dom's older
/// database; snapshot() must write TextureContent from the Texture sibling so the default sparkles
/// TextureContent does not shadow a script-assigned Texture (or a cleared empty Texture) in scene.rbxm.
#[test]
fn particle_beam_and_trail_texture_reaches_scene_texture_content() {
    let (_, _, scene, _) = record(
        r#"
        local Host = Instance.new("Part")
        Host.Name = "Host"
        Host.Parent = workspace

        local ByString = Instance.new("ParticleEmitter")
        ByString.Name = "ByString"
        ByString.Texture = "rbxassetid://111"
        ByString.Parent = Host

        local ByContent = Instance.new("ParticleEmitter")
        ByContent.Name = "ByContent"
        ByContent.TextureContent = Content.fromUri("rbxassetid://222")
        ByContent.Parent = Host

        local Cleared = Instance.new("ParticleEmitter")
        Cleared.Name = "Cleared"
        Cleared.Texture = ""
        Cleared.Parent = Host

        local Beam = Instance.new("Beam")
        Beam.Name = "Arc"
        Beam.Texture = "rbxassetid://333"
        Beam.Parent = Host

        local Trail = Instance.new("Trail")
        Trail.Name = "Ribbon"
        Trail.Texture = "rbxassetid://444"
        Trail.Parent = Host
        "#,
        4,
    );
    let content_uri = |name: &str| match instance(&scene, &["Host", name]).properties.get(&rbx_dom_weak::ustr("TextureContent")) {
        Some(Variant::Content(content)) => match content.value() {
            rbx_dom_weak::types::ContentType::Uri(uri) => Some(uri.as_str()),
            rbx_dom_weak::types::ContentType::None => None,
            other => panic!("{name}: unexpected TextureContent {other:?}"),
        },
        other => panic!("{name}: missing TextureContent {other:?}"),
    };
    assert_eq!(content_uri("ByString"), Some("rbxassetid://111"));
    assert_eq!(content_uri("ByContent"), Some("rbxassetid://222"));
    assert_eq!(content_uri("Cleared"), None);
    assert_eq!(content_uri("Arc"), Some("rbxassetid://333"));
    assert_eq!(content_uri("Ribbon"), Some("rbxassetid://444"));
}

/// A texture naming a relative local file the engine read from the project's folder (`checker.png`, `./maps/other.png`)
/// is recorded as that file's absolute `file://` URI, in the scene and in a later set, since r-object reads a relative path from
/// where it runs; an asset id stays as it is. Before, `checker.png` went into the scene unchanged and r-object refused it.
#[test]
fn a_relative_local_texture_is_recorded_as_the_file_read() {
    let project = crate::test_temp::Temp::new("local-texture");
    std::fs::create_dir_all(project.join("maps")).unwrap();
    std::fs::write(project.join("checker.png"), b"png").unwrap();
    std::fs::write(project.join("maps/other.png"), b"png").unwrap();
    let options = Options { mode: "play".into(), project: Some(project.clone()), ..Options::default() };
    let (playback, _, scene, _, _) = record_prepared(
        options,
        r#"
        local Part = Instance.new("MeshPart")
        Part.Name = "Skin"
        Part.TextureID = "checker.png"
        Part.Parent = workspace
        local Asset = Instance.new("MeshPart")
        Asset.Name = "Asset"
        Asset.TextureID = "rbxassetid://5"
        Asset.Parent = workspace
        task.delay(0.1, function()
            Part.TextureID = "./maps/other.png"
        end)
        "#,
        12,
        false,
        &|_| {},
    );
    let file = |relative: &str| format!("file://{}", std::path::absolute(project.join(relative)).unwrap().display());
    let texts = |path: &[&str]| -> Vec<String> {
        instance(&scene, path).properties.values().filter_map(|value| match value {
            Variant::Content(content) => match content.value() {
                rbx_dom_weak::types::ContentType::Uri(uri) => Some(uri.clone()),
                _ => None,
            },
            Variant::ContentId(id) => Some(id.as_str().to_string()),
            _ => None,
        }).filter(|uri| !uri.is_empty()).collect()
    };
    let skin = texts(&["Skin"]);
    assert!(!skin.is_empty() && skin.iter().all(|uri| *uri == file("checker.png")), "{skin:?}");
    assert!(texts(&["Asset"]).iter().all(|uri| uri == "rbxassetid://5"), "{:?}", texts(&["Asset"]));
    let sets: Vec<String> = find(&playback["actions"], |a| a["target"] == "Skin" && a["set"].is_object())
        .iter()
        .flat_map(|a| a["set"].as_object().unwrap().values().filter_map(|v| v.as_str().map(str::to_string)).collect::<Vec<_>>())
        .collect();
    assert!(!sets.is_empty() && sets.iter().all(|uri| *uri == file("maps/other.png")), "{sets:?}");
}

/// A SurfaceAppearance AssetService builds from images loaded from assets draws those assets: its
/// maps are recorded as their ids, and an image drawn into first stays out of the file.
#[test]
fn a_surface_appearance_built_from_asset_images_is_recorded() {
    let (_, _, scene, _) = record(
        r#"
        local AssetService = game:GetService("AssetService")
        local Color = AssetService:CreateEditableImageAsync(Content.fromUri("rbxassetid://7"))
        local Mask = AssetService:CreateEditableImageAsync(Content.fromUri("rbxassetid://8"))
        local Drawn = AssetService:CreateEditableImageAsync(Content.fromUri("rbxassetid://9"))
        Drawn:DrawRectangle(Vector2.zero, Vector2.one, Color3.new(1, 1, 1), 0, Enum.ImageCombineType.Overwrite)
        local Surface = AssetService:CreateSurfaceAppearanceAsync({
            ColorMap = Content.fromObject(Color),
            EmissiveMask = Content.fromObject(Mask),
            NormalMap = Content.fromObject(Drawn),
        })
        Surface.EmissiveStrength = 4
        local Part = Instance.new("MeshPart")
        Part.Name = "Skin"
        Surface.Parent = Part
        Part.Parent = workspace
        assert(not pcall(function() Surface.ColorMapContent = Content.fromUri("rbxassetid://1") end), "still read-only to scripts")
        "#,
        2,
    );
    let surface = instance(&scene, &["Skin", "SurfaceAppearance"]);
    let uri = |name: &str| match surface.properties.get(&name.into()) {
        Some(Variant::Content(content)) => match content.value() {
            rbx_dom_weak::types::ContentType::Uri(uri) => Some(uri.clone()),
            _ => None,
        },
        _ => None,
    };
    assert_eq!(uri("ColorMapContent").as_deref(), Some("rbxassetid://7"));
    assert_eq!(uri("EmissiveMaskContent").as_deref(), Some("rbxassetid://8"));
    assert!(uri("NormalMapContent").is_some_and(|uri| uri.starts_with("file://")), "a drawn image gives its snapshot");
    assert!(matches!(surface.properties.get(&"EmissiveStrength".into()), Some(Variant::Float32(s)) if (s - 4.0).abs() < 1e-6));
}

/// Pixels a script writes into an image a SurfaceAppearance shows are drawn: the map is a snapshot
/// of them, and each later write plays back as the map changing to a new snapshot.
#[test]
fn written_pixels_reach_the_surface_appearance() {
    let (playback, _, scene, _) = record(
        r#"
        local AssetService = game:GetService("AssetService")
        local Image = AssetService:CreateEditableImage({ Size = Vector2.new(2, 1) })
        local function Fill(R, G, B)
            local Pixels = buffer.create(8)
            for Index = 0, 1 do
                buffer.writeu8(Pixels, Index * 4, R)
                buffer.writeu8(Pixels, Index * 4 + 1, G)
                buffer.writeu8(Pixels, Index * 4 + 2, B)
                buffer.writeu8(Pixels, Index * 4 + 3, 255)
            end
            Image:WritePixelsBuffer(Vector2.zero, Image.Size, Pixels)
        end
        Fill(10, 20, 30)
        local Surface = AssetService:CreateSurfaceAppearanceAsync({ ColorMap = Content.fromObject(Image) })
        local Part = Instance.new("MeshPart")
        Part.Name = "Skin"
        Surface.Parent = Part
        Part.Parent = workspace
        local Read = Image:ReadPixelsBuffer(Vector2.new(1, 0), Vector2.new(1, 1))
        assert(buffer.readu8(Read, 2) == 30, "reads back what was written")
        task.delay(0.1, function()
            Fill(200, 100, 50)
        end)
        "#,
        12,
    );
    let read = |uri: &str| crate::images::decode(&std::fs::read(uri.strip_prefix("file://").unwrap()).unwrap()).unwrap();
    let surface = instance(&scene, &["Skin", "SurfaceAppearance"]);
    let first = match surface.properties.get(&"ColorMapContent".into()) {
        Some(Variant::Content(content)) => match content.value() {
            rbx_dom_weak::types::ContentType::Uri(uri) => uri.clone(),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    };
    assert_eq!(&read(&first).rgba[..4], &[10, 20, 30, 255]);
    let sets = find(&playback["actions"], |a| a["target"] == "Skin.SurfaceAppearance" && a["set"]["ColorMapContent"].is_string());
    assert_eq!(sets.len(), 1, "{sets:?}");
    assert!((sets[0]["at"].as_f64().unwrap() - 0.1).abs() < 0.03);
    assert_eq!(&read(sets[0]["set"]["ColorMapContent"].as_str().unwrap()).rgba[4..8], &[200, 100, 50, 255]);
}

/// A part's SurfaceAppearance swapped mid-run plays back as the swap: the new one stays out of the
/// world until it is parented in, the old one leaves, and an emissive ramp is recorded.
#[test]
fn a_surface_appearance_swap_is_recorded() {
    let (playback, _, _, _) = record(
        r#"
        local Part = Instance.new("MeshPart")
        Part.Name = "Skin"
        local Old = Instance.new("SurfaceAppearance")
        Old.Name = "Old"
        Old.Parent = Part
        Part.Parent = workspace
        task.delay(0.1, function()
            Old.Parent = nil
            local New = Instance.new("SurfaceAppearance")
            New.Name = "New"
            New.Parent = Part
            for Step = 1, 3 do
                task.wait()
                New.EmissiveStrength = Step * 2
            end
        end)
        "#,
        16,
    );
    let old = parents(&playback, "Skin.Old");
    assert!(old.len() == 1 && (old[0].0 - 0.1).abs() < 0.03 && old[0].1.is_empty(), "the old one leaves: {old:?}");
    let new = parents(&playback, "Skin.New");
    assert!(new.len() == 2 && new[0] == (0.0, String::new()) && (new[1].0 - 0.1).abs() < 0.03 && new[1].1 == "Skin", "out until parented in: {new:?}");
    let strength = find(&playback["tweens"], |t| t["target"] == "Skin.New" && t["property"] == "EmissiveStrength").len()
        + find(&playback["actions"], |a| a["target"] == "Skin.New" && a["set"]["EmissiveStrength"].is_number()).len();
    assert!(strength > 0, "the emissive ramp is recorded");
}

/// The scene's roots are the Workspace's content, so what comes back to the top of the Workspace, or is parented there while
/// recorded, goes under the scene's empty folder `Workspace`: a parent of "" takes an instance out of the world (a cutscene
/// that stows its map in a ViewportFrame and puts it back played with the map gone for good).
#[test]
fn what_comes_back_to_the_top_of_the_workspace_is_parented_to_the_scenes_workspace() {
    let (playback, _, scene, _) = record(
        r#"
        local Stash = Instance.new("Folder")
        Stash.Name = "Stash"
        Stash.Parent = workspace
        local Map = Instance.new("Part")
        Map.Name = "Map"
        Map.Parent = workspace
        local Bit = Instance.new("Part")
        Bit.Name = "Bit"
        Bit.Parent = Stash
        task.delay(0.1, function()
            Map.Parent = Stash
            task.delay(0.1, function()
                Map.Parent = workspace
                Bit.Parent = workspace
                local Pane = Instance.new("Part")
                Pane.Name = "Pane"
                Pane.Material = Enum.Material.Glass
                Pane.Parent = workspace
            end)
        end)
        "#,
        24,
    );
    let map = parents(&playback, "Map");
    assert!(map.len() == 2 && map[0].1 == "Stash" && map[1].1 == "Workspace", "stowed, then back: {map:?}");
    let bit = parents(&playback, "Stash.Bit");
    assert!(bit.len() == 1 && bit[0].1 == "Workspace", "moved to the top: {bit:?}");
    let pane = parents(&playback, "Pane");
    assert!(pane.len() == 2 && pane[0] == (0.0, String::new()) && pane[1].1 == "Workspace", "out until it appears: {pane:?}");
    let workspace = instance(&scene, &["Workspace"]);
    assert_eq!((workspace.class.as_str(), workspace.children().len()), ("Folder", 0));
}

/// A mesh, a UI component or clothing draws nothing itself but changes how its parent draws, so one parented in
/// mid-run stays out of the world until then, and one a ClearAllChildren takes leaves it: a pooled part used bare,
/// freed (ClearAllChildren) and taken again with a SpecialMesh otherwise drew that mesh from the start of the run,
/// while it was still bare.
#[test]
fn a_mesh_parented_in_mid_run_draws_only_while_it_is_there() {
    let (playback, _, scene, _) = record(
        r#"
        local Pool = Instance.new("Folder")
        Pool.Name = "Pool"
        Pool.Parent = workspace
        local Piece = Instance.new("Part")
        Piece.Name = "Piece"
        Piece.Transparency = 1
        Piece.Parent = Pool
        local Shaped = Instance.new("Part")
        Shaped.Name = "Shaped"
        local Held = Instance.new("BlockMesh")
        Held.Name = "Held"
        Held.Parent = Shaped
        Shaped.Parent = Pool
        task.delay(0.1, function()
            Piece.Transparency = 0
            Shaped:ClearAllChildren()
            task.delay(0.1, function()
                Piece:ClearAllChildren()
                local Mesh = Instance.new("SpecialMesh")
                Mesh.Name = "Mesh"
                Mesh.MeshType = Enum.MeshType.Sphere
                Mesh.Parent = Piece
                local Corner = Instance.new("UICorner")
                Corner.Name = "Corner"
                Corner.Parent = Piece
                task.delay(0.1, function()
                    Piece:ClearAllChildren()
                    Piece.Transparency = 1
                end)
            end)
        end)
        "#,
        30,
    );
    assert_eq!(instance(&scene, &["Pool", "Piece", "Mesh"]).class, "SpecialMesh", "the file keeps the mesh under its part");
    for target in ["Pool.Piece.Mesh", "Pool.Piece.Corner"] {
        let moves = parents(&playback, target);
        assert_eq!(moves.len(), 3, "{target}: out at the start, in when parented, out when cleared: {moves:?}");
        assert!(moves[0] == (0.0, String::new()), "{target}: {moves:?}");
        assert!((moves[1].0 - 0.2).abs() < 0.03 && moves[1].1 == "Pool.Piece", "{target}: {moves:?}");
        assert!((moves[2].0 - 0.3).abs() < 0.04 && moves[2].1.is_empty(), "{target}: {moves:?}");
    }
    let held = parents(&playback, "Pool.Shaped.Held");
    assert!(held.len() == 1 && (held[0].0 - 0.1).abs() < 0.03 && held[0].1.is_empty(), "a mesh there from the start leaves when cleared: {held:?}");
}

/// A Humanoid draws nothing itself but makes its model a character: the renderer dresses the limbs of its
/// RigType in the model's BodyColors, Shirt and Pants, and shows its name by its DisplayDistanceType. So a
/// clothed R6 character's Humanoid is recorded beside its clothing with those properties, without what it
/// holds (its Animator); one parented in mid-run stays out of the world until then, as clothing does, and
/// its later writes play back.
#[test]
fn a_clothed_characters_humanoid_is_recorded() {
    let (playback, _, scene, _) = record(
        r#"
        local function Character(Name)
            local Model = Instance.new("Model")
            Model.Name = Name
            for _, Limb in { "Head", "Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg" } do
                local Part = Instance.new("Part")
                Part.Name = Limb
                Part.Anchored = true
                Part.Parent = Model
            end
            local Humanoid = Instance.new("Humanoid")
            Humanoid.RigType = Enum.HumanoidRigType.R6
            Humanoid.DisplayDistanceType = Enum.HumanoidDisplayDistanceType.None
            Instance.new("Animator").Parent = Humanoid
            Humanoid.Parent = Model
            for _, Class in { "Shirt", "Pants", "BodyColors" } do
                local Appearance = Instance.new(Class)
                Appearance.Name = Class
                Appearance.Parent = Model
            end
            return Model, Humanoid
        end
        Character("Dressed").Parent = workspace
        local Late, LateHumanoid = Character("Late")
        LateHumanoid.Parent = nil
        Late.Parent = workspace
        task.delay(0.1, function() LateHumanoid.Parent = Late end)
        task.delay(0.15, function() LateHumanoid.DisplayDistanceType = Enum.HumanoidDisplayDistanceType.Viewer end)
        "#,
        12,
    );
    let humanoid = instance(&scene, &["Dressed", "Humanoid"]);
    assert_eq!(humanoid.class, "Humanoid");
    assert_eq!(humanoid.properties.get(&"RigType".into()), Some(&Variant::Enum(rbx_dom_weak::types::Enum::from_u32(0))), "R6");
    assert_eq!(humanoid.properties.get(&"DisplayDistanceType".into()), Some(&Variant::Enum(rbx_dom_weak::types::Enum::from_u32(2))), "None");
    assert!(humanoid.children().is_empty(), "its Animator is not recorded");
    for class in ["Shirt", "Pants", "BodyColors"] {
        assert_eq!(instance(&scene, &["Dressed", class]).class, class);
    }
    assert_eq!(instance(&scene, &["Late", "Humanoid"]).class, "Humanoid", "the file keeps it in its model");
    let parents = parents(&playback, "Late.Humanoid");
    assert!(parents.len() == 2 && parents[0] == (0.0, String::new()), "out at the start: {parents:?}");
    assert!((parents[1].0 - 0.1).abs() < 0.03 && parents[1].1 == "Late", "in when parented: {parents:?}");
    let shown = find(&playback["actions"], |a| a["target"] == "Late.Humanoid" && a["set"]["DisplayDistanceType"].is_number());
    assert!(shown.len() == 1 && shown[0]["set"]["DisplayDistanceType"].as_f64() == Some(0.0) && (shown[0]["at"].as_f64().unwrap() - 0.15).abs() < 0.03, "{playback}");
    assert!(find(&playback["actions"], |a| a["target"] == "Dressed.Humanoid").is_empty(), "one there from the start plays nothing: {playback}");
}

/// DrawImage and DrawRectangle combine as Roblox's ImageCombineType says: a crossfade of two images
/// (the second drawn over the first after its alpha was cut with a Subtract rectangle) lands between them.
#[test]
fn draw_operations_combine_pixels() {
    let (_, _, _, _) = record(
        r#"
        local AssetService = game:GetService("AssetService")
        local Size = Vector2.new(2, 2)
        local function Filled(R, G, B)
            local Image = AssetService:CreateEditableImage({ Size = Size })
            Image:DrawRectangle(Vector2.zero, Size, Color3.fromRGB(R, G, B), 0, Enum.ImageCombineType.Overwrite)
            return Image
        end
        local A, B, Out = Filled(0, 0, 0), Filled(200, 100, 0), Filled(9, 9, 9)
        local Tmp = AssetService:CreateEditableImage({ Size = Size })
        Out:DrawImage(Vector2.zero, A, Enum.ImageCombineType.Overwrite)
        Tmp:DrawImage(Vector2.zero, B, Enum.ImageCombineType.Overwrite)
        Tmp:DrawRectangle(Vector2.zero, Size, Color3.new(0, 0, 0), 0.75, Enum.ImageCombineType.Subtract)
        Out:DrawImage(Vector2.zero, Tmp, Enum.ImageCombineType.BlendSourceOver)
        local Pixel = Out:ReadPixelsBuffer(Vector2.new(1, 1), Vector2.one)
        local R, G, Alpha = buffer.readu8(Pixel, 0), buffer.readu8(Pixel, 1), buffer.readu8(Pixel, 3)
        assert(math.abs(R - 150) <= 1 and math.abs(G - 75) <= 1 and Alpha == 255, `crossfade 0.75: {R} {G} {Alpha}`)
        "#,
        1,
    );
}

/// A Decal's UVOffset and UVScale play back: a sheet flipbook on a flat part steps UVOffset across its
/// cells (a baked sheet), where a recording without them drew the sheet's first cell throughout.
#[test]
fn a_decals_uv_offset_and_scale_play_back() {
    let (playback, _, scene, _) = record(
        r#"
        local Part = Instance.new("Part")
        Part.Name = "Plate"
        local Decal = Instance.new("Decal")
        Decal.UVScale = Vector2.new(4, 4)
        Decal.Parent = Part
        Part.Parent = workspace
        task.delay(0.1, function()
            Decal.UVOffset = Vector2.new(2, 1)
        end)
        "#,
        16,
    );
    match instance(&scene, &["Plate", "Decal"]).properties.get(&"UVScale".into()) {
        Some(Variant::Vector2(scale)) => assert_eq!((scale.x, scale.y), (4.0, 4.0)),
        other => panic!("UVScale: {other:?}"),
    }
    let sets = find(&playback["actions"], |a| a["target"] == "Plate.Decal" && a["set"]["UVOffset"].is_array());
    assert!(sets.len() == 1 && (sets[0]["at"].as_f64().unwrap() - 0.1).abs() < 0.03, "{sets:?}");
    let offset = &sets[0]["set"]["UVOffset"];
    assert_eq!((offset[0].as_f64(), offset[1].as_f64()), (Some(2.0), Some(1.0)), "{offset}");
}

/// An EditableImage shown through other Content properties that take images (a MeshPart's
/// TextureContent, a Decal's ColorMapContent, an ImageLabel's ImageContent) is drawn as a snapshot of
/// its pixels, each later write plays back as the property changing, and an image assigned before
/// it is drawn into, or from an asset, shows what it holds then.
#[test]
fn an_editable_image_reaches_every_image_content_property() {
    let (playback, _, scene, _) = record(
        r#"
        local AssetService = game:GetService("AssetService")
        local Image = AssetService:CreateEditableImage({ Size = Vector2.new(4, 4) })
        -- an Object, not an Instance: ClassName and IsA as Roblox's Object has them
        assert(Image.ClassName == "EditableImage" and Image:IsA("EditableImage") and Image:IsA("Object") and not Image:IsA("Instance"))
        Image:DrawRectangle(Vector2.zero, Image.Size, Color3.fromRGB(10, 20, 30), 0, Enum.ImageCombineType.Overwrite)
        local Part = Instance.new("MeshPart")
        Part.Name = "Skin"
        Part.TextureContent = Content.fromObject(Image)
        local Decal = Instance.new("Decal")
        Decal.ColorMapContent = Content.fromObject(Image)
        Decal.Parent = Part
        local Asset = AssetService:CreateEditableImageAsync(Content.fromUri("rbxassetid://7"))
        local Gui = Instance.new("SurfaceGui")
        local Label = Instance.new("ImageLabel")
        Label.ImageContent = Content.fromObject(Asset)
        Label.Parent = Gui
        Gui.Parent = Part
        Part.Parent = workspace
        -- (a script reads the image's Content back, as a client does; the recording holds the snapshot)
        assert(Part.TextureContent.Object == Image and Part.TextureID == "", "reads the image back")
        task.delay(0.1, function()
            Image:DrawCircle(Vector2.new(2, 2), 3, Color3.fromRGB(250, 0, 0), 0, Enum.ImageCombineType.Overwrite)
        end)
        task.delay(0.15, function()
            Part.TextureContent = Content.fromUri("rbxassetid://2")
        end)
        task.delay(0.2, function()
            Image:DrawRectangle(Vector2.zero, Image.Size, Color3.fromRGB(0, 0, 250), 0, Enum.ImageCombineType.Overwrite)
        end)
        "#,
        16,
    );
    let read = |uri: &str| crate::images::decode(&std::fs::read(uri.strip_prefix("file://").unwrap()).unwrap()).unwrap();
    let uri = |path: &[&str], name: &str| match instance(&scene, path).properties.get(&name.into()) {
        Some(Variant::Content(content)) => match content.value() {
            rbx_dom_weak::types::ContentType::Uri(uri) => uri.clone(),
            other => panic!("{other:?}"),
        },
        other => panic!("{name}: {other:?}"),
    };
    let first = uri(&["Skin"], "TextureContent");
    assert!(first.starts_with("file://"), "{first}");
    assert_eq!(&read(&first).rgba[..4], &[10, 20, 30, 255]);
    // (ColorMapContent is a view of the Decal's Texture, recorded as TextureContent and Texture)
    assert_eq!(uri(&["Skin", "Decal"], "TextureContent"), first, "one snapshot for both users");
    assert_eq!(uri(&["Skin", "SurfaceGui", "ImageLabel"], "ImageContent"), "rbxassetid://7", "an unwritten asset image draws its asset");
    // the circle's write at 0.1 s: both users take the new snapshot; the part's swap at 0.15 s leaves the image
    let part_sets = find(&playback["actions"], |a| a["target"] == "Skin" && a["set"]["TextureContent"].is_string());
    let decal_sets = find(&playback["actions"], |a| a["target"] == "Skin.Decal" && a["set"]["TextureContent"].is_string());
    let at = |a: &Json| a["at"].as_f64().unwrap();
    assert!(part_sets.len() == 2 && (at(part_sets[0]) - 0.1).abs() < 0.03, "{part_sets:?}");
    assert_eq!(part_sets[1]["set"]["TextureContent"], "rbxassetid://2");
    assert!(decal_sets.len() == 2 && (at(decal_sets[1]) - 0.2).abs() < 0.03, "{decal_sets:?}");
    let circle = read(decal_sets[0]["set"]["TextureContent"].as_str().unwrap());
    assert_eq!(&circle.rgba[(2 * 4 + 2) * 4..(2 * 4 + 2) * 4 + 4], &[250, 0, 0, 255], "the circle's middle");
    assert_eq!(&read(decal_sets[1]["set"]["TextureContent"].as_str().unwrap()).rgba[..4], &[0, 0, 250, 255]);
}

/// A data-model copy of an EditableImage is recorded as a snapshot in a folder of its own: a 0.751 client draws the copy with
/// mipmaps, and the image itself, or one made from the copy, without (studio-automation parity-inbox-129), and r-object tells them apart
/// by the folder. Copies of an unchanged image share a file, which a later write leaves as it is.
#[test]
fn a_data_model_copy_of_an_image_has_a_folder_of_its_own() {
    let (playback, _, _, _) = record(
        r#"
        local AssetService = game:GetService("AssetService")
        local Image = AssetService:CreateEditableImage({ Size = Vector2.new(2, 2) })
        local function Fill(Color)
            Image:DrawRectangle(Vector2.zero, Image.Size, Color, 0, Enum.ImageCombineType.Overwrite)
        end
        Fill(Color3.fromRGB(10, 20, 30))
        local Parts = {}
        for _, Name in { "Image", "Copy", "Again", "Loaded", "Later" } do
            Parts[Name] = Instance.new("MeshPart")
            Parts[Name].Name = Name
            Parts[Name].Parent = workspace
        end
        task.delay(0.1, function()
            local function Copied()
                local _, Made = AssetService:CreateDataModelContentAsync(Content.fromObject(Image))
                return Made
            end
            local First = Copied()
            Parts.Image.TextureContent = Content.fromObject(Image)
            Parts.Copy.TextureContent = First
            Parts.Again.TextureContent = Copied()
            Parts.Loaded.TextureContent = Content.fromObject(AssetService:CreateEditableImageAsync(First))
            Fill(Color3.fromRGB(0, 0, 250))
            Parts.Later.TextureContent = Copied()
        end)
        "#,
        30,
    );
    let first = |name: &str| {
        let sets = find(&playback["actions"], |a| a["target"] == name && a["set"]["TextureContent"].is_string());
        sets.first().unwrap_or_else(|| panic!("{name}: {}", playback["actions"]))["set"]["TextureContent"].as_str().unwrap().to_string()
    };
    let [image, copy, again, loaded, later] = ["Image", "Copy", "Again", "Loaded", "Later"].map(first);
    for (name, uri, copied, texel) in [
        ("image", &image, false, [10, 20, 30, 255]),
        ("copy", &copy, true, [10, 20, 30, 255]),
        ("loaded", &loaded, false, [10, 20, 30, 255]),
        ("later copy", &later, true, [0, 0, 250, 255]),
    ] {
        assert!(uri.contains("/editable-images/") && uri.contains("/editable-images/copies/") == copied, "{name}: {uri}");
        let file = std::fs::read(uri.strip_prefix("file://").unwrap()).unwrap();
        assert_eq!(&crate::images::decode(&file).unwrap().rgba[..4], &texel, "{name}: {uri}");
    }
    assert_eq!(copy, again, "copies of an unchanged image share a file");
}

/// DrawCircle and DrawLine draw (anti-aliased unless AntiAliasing is Disabled, as a 0.747 client covers their edges) and
/// DrawImageTransformed places a scaled, turned image by its pivot.
#[test]
fn draw_circle_line_and_transformed_images() {
    let (_, _, _, _) = record(
        r#"
        local AssetService = game:GetService("AssetService")
        local function Pixel(Image, X, Y)
            local P = Image:ReadPixelsBuffer(Vector2.new(X, Y), Vector2.one)
            return buffer.readu8(P, 0), buffer.readu8(P, 1), buffer.readu8(P, 2), buffer.readu8(P, 3)
        end
        local Image = AssetService:CreateEditableImage({ Size = Vector2.new(16, 16) })
        Image:DrawCircle(Vector2.new(8, 8), 4, Color3.new(1, 1, 1), 0, Enum.ImageCombineType.Overwrite)
        local R, _, _, A = Pixel(Image, 8, 8)
        assert(R == 255 and A == 255, `inside: {R} {A}`)
        -- (pixel 11, 10 lies 3.6 from the circle's centre pixel: smoothstep(0.4) covered, as a client covers it)
        local _, _, _, Edge = Pixel(Image, 11, 10)
        assert(Edge > 0 and Edge < 255, `a smoothed edge: {Edge}`)
        local _, _, _, Out = Pixel(Image, 14, 8)
        assert(Out == 0, `outside: {Out}`)
        local Hard = AssetService:CreateEditableImage({ Size = Vector2.new(16, 16) })
        Hard:DrawCircle(Vector2.new(8, 8), 4, Color3.new(1, 1, 1), 0, Enum.ImageCombineType.Overwrite, Enum.AntiAliasing.Disabled)
        -- (all of a pixel whose squared distance is at most the radius squared, none past it)
        local _, _, _, HardIn = Pixel(Hard, 11, 10)
        local _, _, _, HardEdge = Pixel(Hard, 12, 11)
        assert(HardIn == 255 and HardEdge == 0, `a hard edge: {HardIn} {HardEdge}`)
        local Line = AssetService:CreateEditableImage({ Size = Vector2.new(16, 16) })
        Line:DrawLine(Vector2.new(0, 5), Vector2.new(15, 5), Color3.new(0, 1, 0), 0, Enum.ImageCombineType.Overwrite)
        local _, G, _, LineA = Pixel(Line, 7, 5)
        assert(G == 255 and LineA == 255, `on the line: {G} {LineA}`)
        local _, _, _, Off = Pixel(Line, 7, 8)
        assert(Off == 0, `off the line: {Off}`)
        local Source = AssetService:CreateEditableImage({ Size = Vector2.new(2, 2) })
        Source:DrawRectangle(Vector2.zero, Vector2.new(2, 2), Color3.new(1, 0, 0), 0, Enum.ImageCombineType.Overwrite)
        local Target = AssetService:CreateEditableImage({ Size = Vector2.new(16, 16) })
        Target:DrawImageTransformed(Vector2.new(8, 8), Vector2.new(4, 4), 45, Source, { SamplingMode = Enum.ResamplerMode.Pixelated })
        local TR, _, _, TA = Pixel(Target, 8, 8)
        assert(TR == 255 and TA == 255, `the pivot lands at the position: {TR} {TA}`)
        local _, _, _, Corner = Pixel(Target, 4, 4)
        assert(Corner == 0, `a corner a 45 degree turn leaves empty: {Corner}`)
        local _, _, _, Tip = Pixel(Target, 8, 3)
        assert(Tip == 255, `the turned square's tip: {Tip}`)
        "#,
        1,
    );
}

/// A UIBlur, which rbx-dom's database knows since 751, and a UIShadow are written with their properties, attributes and tags.
#[test]
fn a_blur_and_a_shadow_are_recorded_with_their_attributes_and_tags() {
    let (_, _, scene, _) = record(
        r#"
        local Gui = Instance.new("BillboardGui")
        Gui.Name = "Bubble"
        local Plate = Instance.new("Frame")
        Plate.Name = "Plate"
        Plate.Parent = Gui
        local Blur = Instance.new("UIBlur")
        Blur.Name = "Glow"
        Blur.Transparency = 0.55
        Blur:SetAttribute("Kind", "glow")
        Blur:AddTag("Glow")
        Blur.Parent = Plate
        local Shadow = Instance.new("UIShadow")
        Shadow.Name = "Shade"
        Shadow.Transparency = 0.25
        Shadow:SetAttribute("Kind", "shade")
        Shadow:AddTag("Shade")
        Shadow.Parent = Plate
        Gui.Parent = workspace
        "#,
        4,
    );
    let blur = instance(&scene, &["Bubble", "Plate", "Glow"]);
    assert_eq!(blur.class, "UIBlur");
    assert!(!blur.properties.contains_key(&"Name".into()), "the name is the instance's, not a property");
    assert!(matches!(blur.properties.get(&"Transparency".into()), Some(Variant::Float32(t)) if (t - 0.55).abs() < 1e-6));
    assert!(blur.properties.contains_key(&"Tags".into()) && blur.properties.contains_key(&"Attributes".into()), "{:?}", blur.properties);
    let shadow = instance(&scene, &["Bubble", "Plate", "Shade"]);
    assert_eq!(shadow.class, "UIShadow");
    assert!(matches!(shadow.properties.get(&"Transparency".into()), Some(Variant::Float32(t)) if (t - 0.25).abs() < 1e-6));
    assert!(shadow.properties.contains_key(&"Tags".into()) && shadow.properties.contains_key(&"Attributes".into()), "{:?}", shadow.properties);
}

/// A line typed out through MaxVisibleGraphemes and a glow fading out are recorded as sets.
#[test]
fn typed_text_and_a_fading_glow_are_recorded() {
    let (playback, _, _, _) = record(
        r#"
        local Gui = Instance.new("BillboardGui")
        Gui.Name = "Bubble"
        local Line = Instance.new("TextLabel")
        Line.Name = "Line"
        Line.Text = "Hello"
        Line.MaxVisibleGraphemes = 0
        Line.Parent = Gui
        local Shadow = Instance.new("UIShadow")
        Shadow.Parent = Line
        Gui.Parent = workspace
        task.delay(0.1, function()
            Line.MaxVisibleGraphemes = 3
            Shadow.Transparency = 1
        end)
        "#,
        12,
    );
    let typed = find(&playback["actions"], |a| a["target"] == "Bubble.Line" && a["set"]["MaxVisibleGraphemes"].as_f64() == Some(3.0));
    assert_eq!(typed.len(), 1, "{}", playback["actions"]);
    let faded = find(&playback["actions"], |a| a["target"] == "Bubble.Line.UIShadow" && a["set"]["Transparency"] == 1.0);
    assert_eq!(faded.len(), 1, "{}", playback["actions"]);
}

/// Clones keep their template's UniqueId; the scene gives a repeated one a replacement made from it
/// (rbx-dom would draw a random one), so recording the same run twice writes the same bytes.
#[test]
fn a_scene_of_clones_is_the_same_bytes_each_time() {
    use rbx_dom_weak::{InstanceBuilder, WeakDom, types::UniqueId};
    let scene = || {
        let source = r#"for Index = 1, 3 do local Copy = game.ReplicatedStorage.Template:Clone() Copy.Name = "Copy" .. Index Copy.Parent = workspace end"#;
        record_prepared(Options { mode: "play".into(), ..Options::default() }, source, 0, false, &|engine| {
            let mut model = WeakDom::new(InstanceBuilder::new("DataModel"));
            let template = InstanceBuilder::new("Part").with_name("Template").with_property("UniqueId", Variant::UniqueId(UniqueId::new(7, 1000, 99)));
            let root = model.root_ref();
            model.insert(root, template);
            let storage = crate::services::get_service(engine, engine.world().game, "ReplicatedStorage").unwrap();
            crate::project::convert_instances(engine, &model, model.root().children(), Some(storage));
        })
        .4
    };
    let first = scene();
    assert_eq!(first, scene(), "the same scene bytes");
    let dom = rbx_binary::from_reader(first.as_slice()).expect("scene.rbxm");
    // (the copies: the scene's roots but its Players, which holds the local player, its StarterGui, the core GUI switches, its
    // Lighting, the run's, which no place lights, and its empty Workspace folder: written without a UniqueId)
    let ids: std::collections::HashSet<String> = dom.root().children().iter().map(|r| dom.get_by_ref(*r).unwrap()).filter(|root| !matches!(root.class.as_str(), "Players" | "StarterGui" | "Lighting") && (root.class.as_str() != "Folder" || root.name != "Workspace")).map(|root| format!("{:?}", root.properties.get(&"UniqueId".into()))).collect();
    assert_eq!(ids.len(), 3, "each copy has its own UniqueId: {ids:?}");
}

/// A rotation comes back from scene.rbxm as a script reads it, to the bit. rbx_types 3.1 wrote one within a float's epsilon of
/// a quarter turn as the exact quarter turn: the cosine of a float32 quarter turn is -4.37e-8, not 0, and which way round
/// `CFrame:Lerp` or a Beam goes between two rotations half a turn apart hangs on such bits.
#[test]
fn a_rotation_near_a_quarter_turn_is_recorded_to_the_bit() {
    // (each part and attachment is named after the nine numbers its CFrame reads)
    let (_, _, scene, _) = record(
        r#"
        local function Place(Object, Turn)
            Object.CFrame = Turn
            local Numbers = { select(4, Object.CFrame:GetComponents()) }
            for Index, Number in Numbers do
                Numbers[Index] = string.format("%.9g", Number)
            end
            Object.Name = table.concat(Numbers, " ")
        end
        local Quarter = math.rad(90)
        for _, Turn in {
            CFrame.Angles(0, 0, Quarter),
            CFrame.Angles(0, 0, -Quarter),
            CFrame.Angles(0, 0, 2 * Quarter),
            CFrame.Angles(Quarter, 0, 0),
            CFrame.Angles(0, Quarter, 0),
            CFrame.Angles(Quarter, Quarter, 0),
            CFrame.Angles(0, -Quarter, Quarter),
            CFrame.Angles(Quarter, 2 * Quarter, -Quarter),
        } do
            local Part = Instance.new("Part")
            Part.Anchored = true
            Place(Part, Turn)
            local Attachment = Instance.new("Attachment")
            Place(Attachment, Turn)
            Attachment.Parent = Part
            Part.Parent = workspace
        end
        "#,
        2,
    );
    let mut turned = std::collections::BTreeSet::new();
    for class in ["Part", "Attachment"] {
        for object in scene.descendants().filter(|object| object.class.as_str() == class) {
            let set: Vec<f32> = object.name.split(' ').map(|number| number.parse().unwrap()).collect();
            assert!(set.iter().any(|number| *number != 0.0 && number.abs() <= f32::EPSILON), "not off a quarter turn: {}", object.name);
            let Some(Variant::CFrame(cframe)) = object.properties.get(&"CFrame".into()) else { panic!("{class} without a CFrame") };
            let m = cframe.orientation;
            let read = [m.x.x, m.x.y, m.x.z, m.y.x, m.y.y, m.y.z, m.z.x, m.z.y, m.z.z];
            assert_eq!(read.map(f32::to_bits).as_slice(), set.iter().map(|number| number.to_bits()).collect::<Vec<_>>(), "{class} of {}, recorded as {read:?}", object.name);
            turned.insert((class, object.name.clone()));
        }
    }
    assert_eq!(turned.len(), 16);
}

/// The recorder walks the world only after something was parented (the dom's structure version): a
/// run that moves, adds, reparents, destroys and brings back instances among frames where nothing is
/// parented records what walking every frame records.
#[test]
fn skipping_the_walk_in_frames_nothing_was_parented_records_the_same() {
    let source = r#"
        local Lighting = game:GetService("Lighting")
        local RunService = game:GetService("RunService")
        local Mover = Instance.new("Part")
        Mover.Name = "Mover"
        Mover.Anchored = true
        Mover.Parent = workspace
        local Elapsed = 0
        RunService.Heartbeat:Connect(function(Step)
            Elapsed += Step
            Mover.CFrame = CFrame.new(Elapsed * 10, 2, 0)
            Mover.Transparency = math.min(Elapsed, 0.9)
        end)
        local Holder = Instance.new("Folder")
        Holder.Name = "Holder"
        local Other = Instance.new("Folder")
        Other.Name = "Other"
        Other.Parent = workspace
        local Kept = Instance.new("Part")
        Kept.Name = "Kept"
        Kept.Anchored = true
        Kept.Parent = Holder
        local Emitter = Instance.new("ParticleEmitter")
        Emitter.Parent = Kept
        task.delay(0.1, function() Holder.Parent = workspace end)
        task.delay(0.15, function()
            local Light = Instance.new("ColorCorrectionEffect")
            Light.Parent = Lighting
        end)
        task.delay(0.2, function() Kept.Parent = Other Emitter:Emit(5) end)
        task.delay(0.25, function() Holder:Destroy() end)
        task.delay(0.3, function() Kept.Parent = nil end)
        task.delay(0.35, function() Kept.Parent = workspace Kept.Color = Color3.new(1, 0, 0) end)
    "#;
    let skipping = record_with(source, 40, false);
    let walking = record_with(source, 40, true);
    assert_eq!(skipping.0, walking.0, "playback");
    assert_eq!(skipping.1, walking.1, "events");
    assert_eq!(skipping.3, walking.3, "summary");
    assert_eq!(skipping.4, walking.4, "scene.rbxm");
    assert!(skipping.0.to_string().contains("Kept"), "{}", skipping.0);
}

/// A run's arguments with only its length, frame rate, and `--frame-times` set
fn schedule_args(seconds: f64, fps: f64, frame_times: Option<Vec<f64>>) -> super::run::RecordArgs {
    super::run::RecordArgs {
        engine: crate::launch::Args::default(),
        harness: String::new(),
        harness_text: None,
        out: None,
        seconds,
        fps,
        context: None,
        model_assets: Default::default(),
        animations: Vec::new(),
        frame_times,
        script_timeout: None,
        script_timeouts: None,
        max_wall_seconds: None,
        max_output_bytes: None,
        timing_check: false,
        clock_probe: None,
        latency: None,
        record_server: false,
        record_client: None,
        receive_buffer: false,
        host_clock: false,
        mouse: false,
    }
}

// The work changes only after the first wait, with no visible change to take precedence in the timing check.
fn recorder_schedule_profile(times: Option<&str>, before: &str, finish: &str) -> (Json, Json) {
    let root = crate::test_temp::Temp::new("record-schedule");
    let (harness, out, profile) = (root.join("Harness.luau"), root.join("out"), root.join("profile"));
    std::fs::create_dir(root.join("none")).unwrap();
    std::fs::write(&harness, format!(r#"return function()
        {before}
        local start = os.clock()
        for _ = 1, 50000 do
            local _ = workspace.Name
            if os.clock() - start > 0.0005 then break end
        end
        {finish}
    end"#)).unwrap();
    let mut args: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.join("none").to_string_lossy(), "--out", &out.to_string_lossy(),
        "--seconds", "1", "--fps", "60", "--timing-check", "--profile", "work", "--profile-out", &profile.to_string_lossy()].iter().map(|s| s.to_string()).collect();
    if let Some(times) = times {
        let path = root.join("times.json");
        std::fs::write(&path, times).unwrap();
        args.extend(["--frame-times".into(), path.to_string_lossy().into_owned()]);
    }
    assert_eq!(super::run::cli_in_process(&args, &crate::launch::Host::default(), true), 0);
    let read = |path| serde_json::from_slice::<Json>(&std::fs::read(path).unwrap()).unwrap();
    (read(profile.join("profile.json"))["run"].take(), read(out.join("timing.json"))["first"].take())
}

#[test]
fn recorder_schedule_listed_duration_and_work() {
    let (run, first) = recorder_schedule_profile(Some("[0.1, 1.0]"), "task.wait()", "task.wait(2)");
    assert_eq!(run["status"], "yielded");
    assert_eq!(run["frames"], 3);
    assert_eq!(first["list"], "frame work");
    assert_eq!((&run["seconds"], &first["at"]), (&json!(1.0), &json!(0.1)));
}

#[test]
fn recorder_schedule_early_stop() {
    let (run, _) = recorder_schedule_profile(Some("[0.1, 1.0]"), "task.wait()", "print('@done')");
    assert_eq!(run["frames"], 2);
    assert_eq!(run["seconds"], 0.1);
}

#[test]
fn recorder_schedule_frame_zero() {
    let (run, first) = recorder_schedule_profile(Some("[0.1, 1.0]"), "", "print('@done')");
    assert_eq!(run["frames"], 1);
    assert_eq!(run["seconds"], 0.0);
    assert_eq!(first["at"], 0.0);
}

#[test]
fn recorder_schedule_regular_work_and_duration_are_exact() {
    let (run, first) = recorder_schedule_profile(None, "task.wait()", "print('@done')");
    assert_eq!(run["frames"], 2);
    assert_eq!(first["list"], "frame work");
    for time in [&run["seconds"], &first["at"]] {
        assert_eq!(time.as_f64().unwrap().to_bits(), (1.0_f64 / 60.0).to_bits());
    }
}

/// `--frame-times`: the listed moments up to --seconds, then one every 1 / --fps.
#[test]
fn frame_times_replay_a_take_then_go_on_at_the_frame_rate() {
    let round = |args: super::run::RecordArgs| args.frame_schedule().moments_from(0).map(|t| (t * 1e4).round() / 1e4).collect::<Vec<_>>();
    assert_eq!(round(schedule_args(0.1, 60.0, Some(vec![0.03, 0.05]))), vec![0.03, 0.05, 0.0667, 0.0833, 0.1]);
    assert_eq!(round(schedule_args(0.1, 60.0, Some(vec![0.04, 0.2]))), vec![0.04, 0.0567, 0.0733, 0.09]);
    assert_eq!(schedule_args(0.1, 60.0, None).frame_schedule().len(), 6);
}

/// The schedule works out the moment of each frame bit for bit as the list of every frame's moment it replaced did,
/// and has as many frames: at a whole number of frames, on a half one, below one, with moments listed past `--seconds`
/// or from 0, at frame rates that leave a remainder, and over a day.
#[test]
fn a_frame_schedule_has_the_moments_the_list_of_them_had() {
    let listed = |args: &super::run::RecordArgs| -> Vec<f64> {
        let given = args.frame_times.as_deref().unwrap_or(&[]);
        let mut times: Vec<f64> = given.iter().copied().take_while(|&t| t <= args.seconds + 1e-9).collect();
        if times.is_empty() && given.is_empty() {
            let frames = (args.seconds * args.fps).round().max(1.0) as u32;
            return (1..=frames).map(|frame| frame as f64 / args.fps).collect();
        }
        let last = times.last().copied().unwrap_or(0.0);
        let mut step = 1;
        while last + step as f64 / args.fps <= args.seconds + 1e-9 {
            times.push(last + step as f64 / args.fps);
            step += 1;
        }
        times
    };
    let same = |args: super::run::RecordArgs| {
        let (schedule, expected) = (args.frame_schedule(), listed(&args));
        let case = format!("{} s at {} fps, --frame-times {:?}", args.seconds, args.fps, args.frame_times);
        assert_eq!(schedule.len(), expected.len(), "{case}");
        let middle = expected.len() / 2;
        for from in [0, middle] {
            assert!(schedule.moments_from(from).map(f64::to_bits).eq(expected[from..].iter().map(|t| t.to_bits())), "{case} from {from}");
        }
    };
    let take = vec![0.017, 0.034, 0.049, 0.067, 0.083];
    let frame_times = [None, Some(vec![]), Some(vec![0.03, 0.05]), Some(vec![0.04, 0.2]), Some(vec![0.0, 1.0 / 60.0]), Some(vec![5000.0]), Some(take), Some(vec![1.0 / 3.0])];
    for seconds in [0.001, 0.1, 0.125, 2.5 / 60.0, 1.0 / 3.0, 1.0, 3.0, 7.3, 100.0] {
        for fps in [60.0, 30.0, 24.0, 7.0, 59.94, 144.0, 1000.0 / 3.0] {
            for times in &frame_times {
                same(schedule_args(seconds, fps, times.clone()));
            }
        }
    }
    same(schedule_args(86400.0, 59.94, None));
    same(schedule_args(86400.0, 59.94, Some(vec![0.01])));
}

/// A schedule of 30 days at 60 fps knows its 155,520,000 frames and the moment of any of them without listing them. Past
/// `--frame-times` its last frame is the last within `--seconds`, also where the moments are too large for the closed
/// form's count to be exact (about 34 years at 60 fps, a year at 59.94).
#[test]
fn a_frame_schedule_of_thirty_days_works_out_its_frames() {
    let seconds = 30.0 * 86400.0;
    let schedule = schedule_args(seconds, 60.0, None).frame_schedule();
    assert_eq!(schedule.len(), 155_520_000);
    assert_eq!((schedule.at(0), schedule.at(77_759_999), schedule.at(155_519_999)), (1.0 / 60.0, 1_296_000.0, seconds));
    let listed = schedule_args(seconds, 60.0, Some(vec![0.01, 0.02])).frame_schedule();
    assert_eq!((listed.len(), listed.at(0), listed.at(1), listed.at(2)), (155_520_000, 0.01, 0.02, 0.02 + 1.0 / 60.0));
    // (more frames than a usize counts: the schedule stops at the most it can count)
    assert_eq!(schedule_args(1e18, 60.0, Some(vec![0.01, 0.02])).frame_schedule().len(), usize::MAX);
    for (seconds, fps, frame_times) in [(seconds, 60.0, vec![0.01, 0.02]), (1073741824.8666666, 60.0, vec![2e9]), (31536001.15115115, 59.94, vec![1e9])] {
        let schedule = schedule_args(seconds, fps, Some(frame_times)).frame_schedule();
        let last = schedule.len() - 1;
        assert!(schedule.at(last) <= seconds + 1e-9 && schedule.at(last + 1) > seconds + 1e-9, "{seconds} s at {fps} fps: {} {}", schedule.at(last), schedule.at(last + 1));
    }
}

#[test]
fn a_part_physics_moves_marks_where_its_motion_turns_physical() {
    let (playback, _, _, _) = record(
        r#"
        local Falling = Instance.new("Part")
        Falling.Name = "Falling"
        Falling.Anchored = true
        Falling.CanCollide = false
        Falling.CFrame = CFrame.new(0, 100, 0)
        Falling.Parent = workspace
        local Moved = Instance.new("Part")
        Moved.Name = "Moved"
        Moved.Anchored = true
        Moved.Parent = workspace
        task.delay(0.1, function()
            Falling.CFrame = CFrame.new(5, 100, 0)
            Moved.CFrame = CFrame.new(0, 10, 0)
        end)
        task.delay(0.25, function()
            Falling.Anchored = false
        end)
        local Steered = Instance.new("Part")
        Steered.Name = "Steered"
        Steered.CanCollide = false
        Steered.CFrame = CFrame.new(20, 100, 0)
        Steered.Parent = workspace
        task.delay(0.3, function()
            Steered.CFrame = CFrame.new(20, 100, 0)
        end)
        "#,
        36,
    );
    let falling = find(&playback["motion"], |m| m["target"] == "Falling");
    assert_eq!(falling.len(), 1, "{}", playback["motion"]);
    let from = falling[0]["physicsFrom"].as_f64().expect("no physicsFrom");
    assert!((0.24..0.32).contains(&from), "physics from {from}");
    let last = falling[0]["keys"].as_array().unwrap().last().unwrap();
    assert!(last["cframe"][1].as_f64().unwrap() < 99.0, "it did not fall: {last}");
    let moved = find(&playback["motion"], |m| m["target"] == "Moved");
    assert!(moved[0].get("physicsFrom").is_none(), "a scripted move marked physical");
    // a falling part a script moves too: its locked particles go with the script's moves
    let steered = find(&playback["motion"], |m| m["target"] == "Steered");
    assert_eq!(steered.len(), 1, "{}", playback["motion"]);
    assert!(steered[0].get("physicsFrom").is_none(), "a steered fall marked physical: {}", steered[0]);
}

/// Parts given velocities, some with emitters whose particles take them over; `SHARE` is what those emitters inherit.
pub(super) const LENT_VELOCITIES: &str = r#"
    local function Made(Name, Under, Share)
        local Part = Instance.new("Part")
        Part.Name, Part.Anchored, Part.CanCollide = Name, true, false
        local Emitter = Instance.new("ParticleEmitter")
        Emitter.Name, Emitter.VelocityInheritance = "Dust", Share
        Emitter.Parent = Part
        if Under then
            local Held = Instance.new("Attachment")
            Held.Name, Held.Parent = "Held", Part
            Emitter.Parent = Held
        end
        Part.Parent = workspace
        return Part, Emitter
    end
    local Set = Made("Set", false, SHARE)
    local Held = Made("Held", true, SHARE)
    local None = Made("None", false, 0)
    local Later, LaterDust = Made("Later", false, 0)
    Later.AssemblyLinearVelocity = Vector3.new(0, 0, 7)
    local Still = Made("Still", false, SHARE)
    local Root, Top = Made("Root", false, 0), Made("Top", false, SHARE)
    Root.RootPriority, Top.Anchored, Top.Position = 100, false, Vector3.new(0, 4, 0)
    local Weld = Instance.new("WeldConstraint")
    Weld.Part0, Weld.Part1, Weld.Parent = Root, Top, Root
    task.delay(0.1, function()
        for _, Part in { Set, Held, None } do
            Part.AssemblyLinearVelocity = Vector3.new(2, 0, 0)
        end
        Root.AssemblyAngularVelocity = Vector3.new(0, 0, 0.5)
        LaterDust.VelocityInheritance = SHARE
        task.wait(0.1)
        Set.AssemblyLinearVelocity = Vector3.zero
        LaterDust.VelocityInheritance = 0
        task.wait()
        Later.AssemblyLinearVelocity = Vector3.new(0, 0, 9)
    end)
"#;

/// A part's Velocity and RotVelocity are recorded while it holds an emitter with a VelocityInheritance, itself or in an attachment, as a
/// script reads them: at the part's own centre, so one welded 4 studs over a turning root is recorded as going. Not a still part's, and
/// not one's whose emitters inherit nothing, which leaves such a recording as it was.
#[test]
fn a_parts_velocity_is_recorded_for_the_particles_that_take_it_over() {
    let (playback, _, _, summary) = record(&LENT_VELOCITIES.replace("SHARE", "1"), 20);
    let sets = |part: &str, name: &str| -> Vec<(f64, Json)> {
        find(&playback["actions"], |action| action["target"] == part && !action["set"][name].is_null())
            .iter()
            .map(|action| (action["at"].as_f64().unwrap(), action["set"][name].clone()))
            .collect()
    };
    let values = |part: &str, name: &str| sets(part, name).into_iter().map(|(_, value)| value).collect::<Vec<_>>();
    assert_eq!(values("Set", "Velocity"), [json!([2.0, 0.0, 0.0]), json!([0.0, 0.0, 0.0])], "{}", playback["actions"]);
    let first = sets("Set", "Velocity")[0].0;
    assert!((first - 0.1).abs() < 0.02, "set at {first}");
    assert_eq!(values("Held", "Velocity"), [json!([2.0, 0.0, 0.0])]);
    // from when its emitter inherits, though it went from the start, and no longer once it doesn't
    assert_eq!(values("Later", "Velocity"), [json!([0.0, 0.0, 7.0])]);
    // 2 studs over its assembly's centre of mass
    assert_eq!(values("Top", "Velocity"), [json!([-1.0, 0.0, 0.0])]);
    assert_eq!(values("Top", "RotVelocity"), [json!([0.0, 0.0, 0.5])]);
    for (part, name) in [("Set", "RotVelocity"), ("Later", "RotVelocity"), ("None", "Velocity"), ("Still", "Velocity"), ("Still", "RotVelocity"), ("Root", "RotVelocity"), ("Root", "Velocity")] {
        assert!(values(part, name).is_empty(), "{part}.{name}");
    }
    assert!(summary["unsupported"].as_array().unwrap().is_empty(), "{summary}");
    let (playback, ..) = record(&LENT_VELOCITIES.replace("SHARE", "0"), 20);
    assert!(!playback.to_string().contains("Velocity\""), "{playback}");
}

/// Each `emit` action carries where its emitter was at the call (`cframe`, `partSize`): an attachment moved to four corners in
/// one frame, emitting after each move, records four bursts at four corners, and a part resized and moved between two emits
/// records each over the part as it was then. The frame's motion holds only the last place. (A client spawns all of a frame's
/// bursts from where the emitter is at the frame's particle step, r-object P20; r-object reads that from the recording at the action's
/// time.)
#[test]
fn each_emit_leaves_from_where_its_emitter_was_at_the_call() {
    let (playback, _, _, summary) = record(
        r#"
        local Plate = Instance.new("Part")
        Plate.Name = "Plate"
        Plate.Anchored = true
        Plate.Transparency = 1
        Plate.CFrame = CFrame.new(0, 2, 0)
        Plate.Parent = workspace
        local Corner = Instance.new("Attachment")
        Corner.Name = "Corner"
        Corner.Parent = Plate
        local Burst = Instance.new("ParticleEmitter")
        Burst.Name = "Burst"
        Burst.Rate = 0
        Burst.Parent = Corner
        local Field = Instance.new("Part")
        Field.Name = "Field"
        Field.Anchored = true
        Field.Transparency = 1
        Field.Parent = workspace
        local Lift = Instance.new("ParticleEmitter")
        Lift.Name = "Lift"
        Lift.Rate = 0
        Lift.Parent = Field
        task.delay(0.1, function()
            for _, corner in { Vector3.new(-6, 0, -4), Vector3.new(6, 0, -4), Vector3.new(6, 0, 4), Vector3.new(-6, 0, 4) } do
                Corner.WorldPosition = corner
                Burst:Emit(8)
            end
            Field.Size = Vector3.new(12, 0.1, 8)
            Field.CFrame = CFrame.new(0, 0.2, 0)
            Lift:Emit(3)
            Field.Size = Vector3.new(4, 0.1, 4)
            Field.CFrame = CFrame.new(10, 0.2, 0) * CFrame.Angles(0, math.pi / 2, 0)
            Lift:Emit(5)
        end)
        "#,
        12,
    );
    let bursts = find(&playback["actions"], |a| a["target"] == "Plate.Corner.Burst" && a["emit"].is_number());
    assert_eq!(bursts.len(), 4, "{}", playback["actions"]);
    let at = bursts[0]["at"].as_f64().unwrap();
    assert!((at - 0.1).abs() < 0.02, "emitted at {at}");
    let corners: Vec<[f64; 3]> = bursts
        .iter()
        .map(|burst| {
            assert_eq!(burst["at"].as_f64(), Some(at), "the four bursts are one frame's");
            assert_eq!(burst["emit"], 8);
            assert!(burst.get("partSize").is_none(), "an attachment has no size: {burst}");
            let cframe = burst["cframe"].as_array().unwrap_or_else(|| panic!("no cframe: {burst}"));
            assert_eq!(cframe.len(), 12);
            let rotation: Vec<f64> = cframe[3..].iter().map(|v| v.as_f64().unwrap()).collect();
            assert_eq!(rotation, [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
            [cframe[0].as_f64().unwrap(), cframe[1].as_f64().unwrap(), cframe[2].as_f64().unwrap()]
        })
        .collect();
    assert_eq!(corners, [[-6.0, 0.0, -4.0], [6.0, 0.0, -4.0], [6.0, 0.0, 4.0], [-6.0, 0.0, 4.0]]);
    // the attachment's own track holds the frame's last place only
    let corner = find(&playback["motion"], |m| m["target"] == "Plate.Corner");
    let last = corner[0]["keys"].as_array().unwrap().last().unwrap()["cframe"].clone();
    assert_eq!((last[0].as_f64(), last[2].as_f64()), (Some(-6.0), Some(4.0)), "{last}");
    // the part's emitter: each burst over the part as it was at its call
    let lifts = find(&playback["actions"], |a| a["target"] == "Field.Lift" && a["emit"].is_number());
    assert_eq!(lifts.len(), 2, "{}", playback["actions"]);
    assert_eq!(lifts[0]["emit"], 3);
    assert_eq!(lifts[0]["partSize"], serde_json::json!([12.0, 0.1, 8.0]));
    assert_eq!(lifts[0]["cframe"], serde_json::json!([0.0, 0.2, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]));
    assert_eq!(lifts[1]["emit"], 5);
    assert_eq!(lifts[1]["partSize"], serde_json::json!([4.0, 0.1, 4.0]));
    let turned = lifts[1]["cframe"].as_array().unwrap();
    assert_eq!((turned[0].as_f64(), turned[5].as_f64(), turned[9].as_f64()), (Some(10.0), Some(1.0), Some(-1.0)), "{}", lifts[1]);
    assert_eq!(summary["emits"], 6);
}

/// An instance reference written after the instance appeared plays as a `set` naming the referenced
/// instance's path (none: null): a beam parented first and given its attachments later, then one of
/// them taken away; a trail given its ends a frame after it appeared; a model given its PrimaryPart.
/// References written before the frame ends are in the file, as before.
#[test]
fn references_written_after_an_instance_appears_play_back() {
    let (playback, _, scene, _) = record(
        r#"
        local Holder = Instance.new("Part")
        Holder.Name = "Holder"
        Holder.Anchored = true
        Holder.Transparency = 1
        Holder.Parent = workspace
        local A = Instance.new("Attachment")
        A.Name = "A"
        A.Position = Vector3.new(-4, 0, 0)
        A.Parent = Holder
        local B = Instance.new("Attachment")
        B.Name = "B"
        B.Position = Vector3.new(4, 0, 0)
        B.Parent = Holder
        -- given its ends in the frame it appears: the file holds them
        local Early = Instance.new("Beam")
        Early.Name = "Early"
        Early.Parent = Holder
        Early.Attachment0 = A
        Early.Attachment1 = B
        local Beam = Instance.new("Beam")
        Beam.Name = "Beam"
        Beam.Parent = Holder
        local Trail = Instance.new("Trail")
        Trail.Name = "Trail"
        Trail.Parent = Holder
        local Model = Instance.new("Model")
        Model.Name = "Rig"
        local Root = Instance.new("Part")
        Root.Name = "Root"
        Root.Anchored = true
        Root.Parent = Model
        Model.Parent = workspace
        -- an attachment that comes into the world later
        local Late = Instance.new("Attachment")
        Late.Name = "Late"
        task.delay(0.05, function()
            Beam.Attachment0 = A
            Beam.Attachment1 = B
            Trail.Attachment0 = A
            Trail.Attachment1 = Late
            Model.PrimaryPart = Root
        end)
        task.delay(0.1, function()
            Late.Parent = Holder
        end)
        task.delay(0.2, function()
            Beam.Attachment1 = nil
            Beam.Attachment1 = B
            Beam.Attachment1 = nil
        end)
        "#,
        20,
    );
    let sets = |target: &str, property: &str| -> Vec<(f64, Json)> {
        find(&playback["actions"], |a| a["target"] == target && a["set"].get(property).is_some()).iter().map(|a| (a["at"].as_f64().unwrap(), a["set"][property].clone())).collect()
    };
    let attachment0 = sets("Holder.Beam", "Attachment0");
    assert_eq!(attachment0.len(), 1, "{}", playback["actions"]);
    assert!((attachment0[0].0 - 0.05).abs() < 0.02 && attachment0[0].1 == "Holder.A", "{attachment0:?}");
    let attachment1 = sets("Holder.Beam", "Attachment1");
    assert_eq!(attachment1.len(), 2, "{attachment1:?}");
    assert_eq!(attachment1[0].1, "Holder.B");
    // taken away, back and away again in one frame: the frame's last
    assert!((attachment1[1].0 - 0.2).abs() < 0.02 && attachment1[1].1.is_null(), "{attachment1:?}");
    assert_eq!(sets("Holder.Trail", "Attachment0")[0].1, "Holder.A");
    // named before it was in the world: its path, which the file has from where it appeared
    assert_eq!(sets("Holder.Trail", "Attachment1")[0].1, "Holder.Late");
    assert_eq!(sets("Rig", "PrimaryPart")[0].1, "Rig.Root");
    assert!(sets("Holder.Early", "Attachment0").is_empty() && sets("Holder.Early", "Attachment1").is_empty(), "{}", playback["actions"]);
    let early = instance(&scene, &["Holder", "Early"]);
    let a = instance(&scene, &["Holder", "A"]).referent();
    assert_eq!(early.properties.get(&rbx_dom_weak::ustr("Attachment0")), Some(&Variant::Ref(a)));
    // the later beam's file has none
    let beam = instance(&scene, &["Holder", "Beam"]);
    assert!(beam.properties.get(&rbx_dom_weak::ustr("Attachment0")).is_none_or(|value| *value == Variant::Ref(rbx_dom_weak::types::Ref::none())));
}

/// Context.TraceWrites reports the Luau line behind a Parent write and a listed property write, whether the
/// write entered or left the Workspace, and nothing for a write the engine made (Debris).
#[test]
fn trace_writes_names_the_line_of_each_write() {
    let root = crate::test_temp::Temp::new("trace-test");
    let harness = root.join("Trace.luau");
    std::fs::write(
        &harness,
        "return function(Context)\n\
         local Drain = Context.TraceWrites({'Size'}, 2)\n\
         local Part = Instance.new('Part')\n\
         local Model = Instance.new('Model')\n\
         Part.Parent = Model\n\
         Model.Parent = workspace\n\
         Part.Size = Vector3.new(3, 3, 3)\n\
         Part.Transparency = 0.5\n\
         Model.Parent = nil\n\
         local Out = {}\n\
         for _, W in Drain() do\n\
         table.insert(Out, W.Kind .. ' ' .. W.Instance.Name .. ' ' .. tostring(W.Add) .. ' ' .. tostring(W.Remove) .. ' ' .. (W.Property or '-') .. ' ' .. (W.Stack[1] or 'none'))\n\
         end\n\
         print(table.concat(Out, '|'))\n\
         end",
    )
    .unwrap();
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let emulator = crate::Emulator::start(engine, &crate::mount::ProjectSpec::default()).expect("emulator");
    let args = super::run::RecordArgs { harness: harness.to_string_lossy().into_owned(), ..schedule_args(1.0 / 60.0, 60.0, None) };
    let ran = super::run::run(&emulator.lua, &emulator.engine, &args, None).expect("run");
    assert_eq!(ran.status, "ok", "{:?}", ran.failure);
    let lines: Vec<String> = emulator.output().iter().map(|line| line.message.clone()).collect();
    // (Part into Model and Model into Workspace and out are Parent writes; only the Size write is listed;
    // each names its line, 5 7 6 9 of the harness, and Add / Remove tell the world's)
    let entries: Vec<&str> = lines.last().expect("output").split('|').collect();
    assert_eq!(entries.len(), 4, "{lines:?}");
    assert!(entries[0].starts_with("parent Part false false - ") && entries[0].ends_with(":5"), "{entries:?}");
    assert!(entries[1].starts_with("parent Model true false - ") && entries[1].ends_with(":6"), "{entries:?}");
    assert!(entries[2].starts_with("property Part nil nil Size ") && entries[2].ends_with(":7"), "{entries:?}");
    assert!(entries[3].starts_with("parent Model false true - ") && entries[3].ends_with(":9"), "{entries:?}");
}
/// Context.TraceWrites names the thread that writes: Instance.new with a parent on a thread another one spawned, and before any
/// metamethod ran; a method called through its value; and nothing for the engine's own writes once a script has written. A
/// script whose path has the word "prelude" is a script.
#[test]
fn trace_writes_follows_the_thread_that_writes() {
    let root = crate::test_temp::Temp::new("trace-thread-test");
    let harness = root.join("Prelude.prelude.luau");
    std::fs::write(
        &harness,
        "return function(Context)\n\
         local Drain = Context.TraceWrites({}, 1)\n\
         local First = Instance.new('Folder', workspace)\n\
         First.Name = 'First'\n\
         task.spawn(function()\n\
         First.Parent = nil\n\
         local Second = Instance.new('Folder', workspace)\n\
         local Destroy = Second.Destroy\n\
         Destroy(Second)\n\
         end)\n\
         First.Parent = workspace\n\
         game:GetService('Debris'):AddItem(First, 0)\n\
         task.wait(0.1)\n\
         local Out = {}\n\
         for _, W in Drain() do\n\
         table.insert(Out, W.Stack[1] or 'none')\n\
         end\n\
         print(table.concat(Out, '|'))\n\
         end",
    )
    .unwrap();
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let emulator = crate::Emulator::start(engine, &crate::mount::ProjectSpec::default()).expect("emulator");
    let args = super::run::RecordArgs { harness: harness.to_string_lossy().into_owned(), ..schedule_args(0.5, 60.0, None) };
    let ran = super::run::run(&emulator.lua, &emulator.engine, &args, None).expect("run");
    assert_eq!(ran.status, "ok", "{:?}", ran.failure);
    let lines: Vec<String> = emulator.output().iter().map(|line| line.message.clone()).collect();
    let sites: Vec<&str> = lines.last().expect("output").split('|').map(|site| site.rsplit(':').next().unwrap()).collect();
    assert_eq!(sites, ["3", "6", "7", "9", "11", "none"], "{lines:?}");
}
/// Context.TraceWrites({'*'}) reports every property write that changes a value, and SetAttribute, with the line of
/// each: CastShadow, a Motor6D's C0, a Color and an attribute; a write of the value a property already holds and an
/// attribute set to what it was report nothing.
#[test]
fn trace_writes_star_names_every_property_and_attribute_write() {
    let root = crate::test_temp::Temp::new("trace-star-test");
    let harness = root.join("TraceStar.luau");
    std::fs::write(
        &harness,
        "return function(Context)\n\
         local Drain = Context.TraceWrites({'*'}, 2)\n\
         local Part = Instance.new('Part')\n\
         local Joint = Instance.new('Motor6D')\n\
         Drain()\n\
         Part.CastShadow = false\n\
         Part.CastShadow = false\n\
         Joint.C0 = CFrame.new(1, 2, 3)\n\
         Part.Color = Color3.new(1, 0, 0)\n\
         Part:SetAttribute('Tier', 2)\n\
         Part:SetAttribute('Tier', 2)\n\
         Part:SetAttribute('Tier', nil)\n\
         local Out = {}\n\
         for _, W in Drain() do\n\
         table.insert(Out, W.Kind .. ' ' .. W.Instance.ClassName .. ' ' .. (W.Property or '-') .. ' ' .. (W.Stack[1] or 'none'))\n\
         end\n\
         print(table.concat(Out, '|'))\n\
         end",
    )
    .unwrap();
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let emulator = crate::Emulator::start(engine, &crate::mount::ProjectSpec::default()).expect("emulator");
    let args = super::run::RecordArgs { harness: harness.to_string_lossy().into_owned(), ..schedule_args(1.0 / 60.0, 60.0, None) };
    let ran = super::run::run(&emulator.lua, &emulator.engine, &args, None).expect("run");
    assert_eq!(ran.status, "ok", "{:?}", ran.failure);
    let lines: Vec<String> = emulator.output().iter().map(|line| line.message.clone()).collect();
    // (the repeated CastShadow and the repeated attribute change nothing; lines 6, 8, 9, 10 and 12 of the harness)
    let entries: Vec<&str> = lines.last().expect("output").split('|').collect();
    assert_eq!(entries.len(), 5, "{lines:?}");
    assert!(entries[0].starts_with("property Part CastShadow ") && entries[0].ends_with(":6"), "{entries:?}");
    assert!(entries[1].starts_with("property Motor6D C0 ") && entries[1].ends_with(":8"), "{entries:?}");
    assert!(entries[2].starts_with("property Part Color ") && entries[2].ends_with(":9"), "{entries:?}");
    assert!(entries[3].starts_with("attribute Part Tier ") && entries[3].ends_with(":10"), "{entries:?}");
    assert!(entries[4].starts_with("attribute Part Tier ") && entries[4].ends_with(":12"), "{entries:?}");
}
/// Context.ProfilePhase names the phase of the allocation profile from there on: the harness's setup stays under
/// `startup`, what it names `steady` is read apart from the frame loop's `frames` before it.
#[test]
fn profile_phase_splits_the_allocation_profile() {
    let root = crate::test_temp::Temp::new("phase-test");
    let harness = root.join("Phase.luau");
    std::fs::write(
        &harness,
        "local Keep = {}\n\
         local function Setup() for I = 1, 2000 do Keep[1] = {I, I, I, I} end end\n\
         local function Frame() for I = 1, 3000 do Keep[1] = {I, I} end end\n\
         local function Steady() for I = 1, 4000 do Keep[1] = {I, I, I, I, I, I} end end\n\
         return function(Context)\n\
         local RunService = game:GetService('RunService')\n\
         Setup()\n\
         RunService.Heartbeat:Wait()\n\
         Frame()\n\
         Context.ProfilePhase('steady')\n\
         RunService.Heartbeat:Wait()\n\
         Steady()\n\
         end",
    )
    .unwrap();
    let profile = root.join("alloc");
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let emulator = crate::Emulator::start(engine, &crate::mount::ProjectSpec::default()).expect("emulator");
    crate::luau_profile::begin_allocations(profile.clone(), 1);
    let guard = crate::luau_profile::ProfileGuard;
    crate::luau_profile::hook_allocations(&emulator.lua);
    let args = super::run::RecordArgs { harness: harness.to_string_lossy().into_owned(), ..schedule_args(1.0, 30.0, None) };
    let ran = super::run::run(&emulator.lua, &emulator.engine, &args, None).expect("run");
    drop(guard);
    assert_eq!(ran.status, "ok", "{:?}", ran.failure);
    let text = std::fs::read_to_string(&profile).expect("profile");
    // bytes the harness's functions allocated, by the phase at the head of their stacks
    let bytes = |phase: &str, function: &str| -> u64 {
        text.lines()
            .filter(|line| line.starts_with(&format!("{phase};")) && line.contains(&format!(";{function} ")))
            .filter_map(|line| line.rsplit_once(' ').and_then(|row| row.1.parse::<u64>().ok()))
            .sum()
    };
    assert!(bytes("startup", "Setup") > 100_000, "{text}");
    assert!(bytes("frames", "Frame") > 100_000, "{text}");
    assert!(bytes("steady", "Steady") > 200_000, "{text}");
    assert_eq!(bytes("steady", "Setup") + bytes("steady", "Frame") + bytes("frames", "Steady") + bytes("startup", "Steady"), 0, "{text}");
}

/// Context.Census files live threads, connections, handler runs, pending timers and instances under the line
/// that made them; what was let go (a finished thread, a disconnected handler, a Destroyed folder) is not
/// counted.
#[test]
fn census_names_the_line_behind_what_accumulates() {
    let root = crate::test_temp::Temp::new("census-test");
    let harness = root.join("Census.luau");
    std::fs::write(
        &harness,
        "local Kept = {}\n\
         return function(Context)\n\
         local Take = Context.Census(1)\n\
         local RunService = game:GetService('RunService')\n\
         for I = 1, 3 do\n\
         RunService.Heartbeat:Connect(function() end)\n\
         task.spawn(function() while true do task.wait(1) end end)\n\
         task.delay(100, function() end)\n\
         table.insert(Kept, coroutine.create(function() coroutine.yield() end))\n\
         local Folder = Instance.new('Folder') Folder.Name = 'Kept' Folder.Parent = workspace\n\
         task.spawn(function() end)\n\
         local Gone = RunService.Heartbeat:Connect(function() end)\n\
         local Dropped = Instance.new('Folder') Dropped.Parent = workspace\n\
         task.wait(0.5)\n\
         Gone:Disconnect() Dropped:Destroy()\n\
         end\n\
         print(Take())\n\
         end",
    )
    .unwrap();
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let emulator = crate::Emulator::start(engine, &crate::mount::ProjectSpec::default()).expect("emulator");
    let args = super::run::RecordArgs { harness: harness.to_string_lossy().into_owned(), ..schedule_args(2.0, 60.0, None) };
    let ran = super::run::run(&emulator.lua, &emulator.engine, &args, None).expect("run");
    assert_eq!(ran.status, "ok", "{:?}", ran.failure);
    let lines: Vec<String> = emulator.output().iter().map(|line| line.message.clone()).collect();
    let census: Json = serde_json::from_str(lines.last().expect("output")).expect("census json");
    let rows = |key: &str| census[key].as_array().cloned().unwrap_or_default();
    let line = |row: &Json, column: usize| row[column].as_str().unwrap_or("").rsplit(':').next().unwrap_or("").to_string();
    let count = |row: &Json| row.as_array().and_then(|r| r.last()).and_then(Json::as_u64).unwrap_or(0);
    // threads: [site, fn, at, status, held, count]
    let threads = rows("threads");
    let thread = |site: &str| threads.iter().find(|row| line(row, 0) == site).cloned();
    let looping = thread("7").expect("the loop's thread");
    assert_eq!((looping[2].as_str().map(|at| at.ends_with(":7")), looping[3].as_str(), looping[4].as_str(), count(&looping)), (Some(true), Some("suspended"), Some("timer"), 3), "{threads:?}");
    let delayed = thread("8").expect("the delayed thread");
    assert_eq!((delayed[4].as_str(), count(&delayed)), (Some("delay"), 3), "{threads:?}");
    let kept = thread("9").expect("the script-held coroutine");
    assert_eq!((kept[4].as_str(), count(&kept)), (Some(""), 3), "{threads:?}");
    assert!(thread("11").is_none(), "a finished thread is not counted: {threads:?}");
    // connections: [site, fn, signal, class, count]; the disconnected one is gone
    let connections = rows("connections");
    assert_eq!(connections.len(), 1, "{connections:?}");
    assert_eq!((line(&connections[0], 0), connections[0][2].as_str(), connections[0][3].as_str(), count(&connections[0])), ("6".to_string(), Some("Heartbeat"), Some("RunService"), 3));
    // runs since the call: each connection ran every Heartbeat it was connected for
    let runs = rows("runs");
    let ran_at = |site: &str| runs.iter().filter(|row| line(row, 0) == site).map(count).sum::<u64>();
    assert!(ran_at("6") > 100 && ran_at("12") > 50, "{runs:?}");
    // timers: [kind, at or fn, count, latest due]
    let timers = rows("timers");
    assert!(timers.iter().any(|row| row[0] == "delay" && line(row, 1) == "8" && row[2].as_u64() == Some(3)), "{timers:?}");
    // instances: [class, root, count]
    let instances = rows("instances");
    let folders: u64 = instances.iter().filter(|row| row[0] == "Folder" && row[1].as_str().is_some_and(|r| r.starts_with("Workspace"))).map(count).sum();
    assert_eq!(folders, 3, "{instances:?}");
}

/// Context.Holders names what keeps each orphan tree alive: a module table's field (the Luau way, printed from its
/// seed), another instance's property, and nothing for a tree no one holds (freed, so not listed); a tree whose
/// property holder let go is freed by the next report.
#[test]
fn holders_name_what_keeps_an_orphan_tree_alive() {
    let root = crate::test_temp::Temp::new("holders-test");
    let harness = root.join("Holders.luau");
    std::fs::write(
        &harness,
        "local Table = {}\n\
         return function(Context)\n\
         Table.Part = Instance.new('Part') Table.Part.Name = 'Planted'\n\
         local Model = Instance.new('Model') Model.Name = 'Owner' Table.Model = Model\n\
         local Primary = Instance.new('Part') Primary.Name = 'Planted'\n\
         Model.PrimaryPart = Primary\n\
         local Value = Instance.new('ObjectValue') Value.Parent = workspace Value.Value = Instance.new('Part')\n\
         Value.Value.Name = 'Planted'\n\
         for I = 1, 5 do Instance.new('Part').Name = 'Planted' end\n\
         local Report = game:GetService('HttpService'):JSONDecode(Context.Holders({'Part Planted'}, 2))\n\
         print(game:GetService('HttpService'):JSONEncode(Report))\n\
         Value.Value = nil\n\
         local Again = game:GetService('HttpService'):JSONDecode(Context.Holders({'Part Planted'}, 2, true))\n\
         print(game:GetService('HttpService'):JSONEncode(Again))\n\
         end",
    )
    .unwrap();
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let emulator = crate::Emulator::start(engine, &crate::mount::ProjectSpec::default()).expect("emulator");
    let args = super::run::RecordArgs { harness: harness.to_string_lossy().into_owned(), ..schedule_args(1.0, 60.0, None) };
    let ran = super::run::run(&emulator.lua, &emulator.engine, &args, None).expect("run");
    assert_eq!(ran.status, "ok", "{:?}", ran.failure);
    let lines: Vec<String> = emulator.output().iter().map(|line| line.message.clone()).collect();
    let reports: Vec<Json> = lines.iter().filter_map(|line| serde_json::from_str(line).ok()).filter(|report: &Json| report["type"] == "holders").collect();
    assert_eq!(reports.len(), 2, "{lines:?}");
    let group = &reports[0]["groups"][0];
    // Table.Part (the module's table), Owner's PrimaryPart and the ObjectValue's part; the five dropped parts are gone
    assert_eq!(group["roots"], 3, "{group}");
    assert_eq!(group["explained"]["lua"], 1, "{group}");
    assert_eq!(group["explained"]["property"], 2, "{group}");
    assert!(group["ways"][0]["way"].as_str().is_some_and(|way| way.contains("upvalue") && way.contains("[\"Part\"]")), "{group}");
    let holders: Vec<&str> = group["otherHolders"].as_array().unwrap().iter().filter_map(|holder| holder["example"].as_str()).collect();
    assert!(holders.iter().any(|holder| holder.contains("PrimaryPart")), "{holders:?}");
    assert!(holders.iter().any(|holder| holder.contains("ObjectValue") && holder.contains("Value")), "{holders:?}");
    // The ObjectValue let go: that part is freed before the second report lists anything, and the others stay
    let again = &reports[1]["groups"][0];
    assert_eq!(again["roots"], 2, "{again}");
    assert_eq!(again["explained"]["unexplained"], serde_json::Value::Null, "{again}");
}

/// Context.SetRandomSeed(Seed) restarts math.random and the unseeded Random.new() sequence from that seed, so one
/// service varies its runs by seed; a server mount gives scripts and folders the Studio names of the project's
/// name map ([`crate::project::STUDIO_NAME_MAP`]: names a file system cannot hold), and a client mount keeps the file names.
#[test]
fn a_harness_reseeds_its_run_and_a_server_mount_takes_studio_names() {
    let root = crate::test_temp::Temp::new("seed-names-test");
    let write = |relative: &str, text: &str| {
        let file = root.join(relative);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    write("place/ServerScriptService/Handlers/A.B.C/init.luau", "return 'handler'");
    write("place/ServerScriptService/Handlers/A.B.C/Events.luau", "return 'events'");
    write("place/ServerScriptService/Handlers/Gaze Stone.luau", "return 'gaze'");
    let entry = |disk: &str, studio: &[&str]| format!("\"{disk}\": {{ \"studioPathParts\": [{}] }}", studio.iter().map(|part| format!("\"{part}\"")).collect::<Vec<_>>().join(", "));
    write(
        crate::project::STUDIO_NAME_MAP,
        &format!(
            "{{ \"version\": 1, \"files\": {{ {}, {}, {}, {} }} }}",
            entry("place/ServerScriptService/Handlers/A.B.C/init.luau", &["place", "ServerScriptService", "Handlers", "A.B.C.", "init.luau"]),
            entry("place/ServerScriptService/Handlers/A.B.C/Events.luau", &["place", "ServerScriptService", "Handlers", "A.B.C.", "Events.luau"]),
            entry("place/ServerScriptService/Handlers/Gaze Stone.luau", &["place", "ServerScriptService", "Handlers", "Gaze: Stone.luau"]),
            entry("other/ServerScriptService/Handlers/Elsewhere.luau", &["other", "ServerScriptService", "Handlers", "Else: where.luau"]),
        ),
    );
    write(
        "Harness.luau",
        "return function(Context)\n\
         local function Draw() return `{math.random(1, 1000000)} {Random.new():NextInteger(1, 1000000)} {Random.new():NextInteger(1, 1000000)}` end\n\
         Context.SetRandomSeed(7)\n\
         local First = Draw()\n\
         Context.SetRandomSeed(7)\n\
         local Again = Draw()\n\
         Context.SetRandomSeed(8)\n\
         local Other = Draw()\n\
         print('seeds', First == Again, First ~= Other, pcall(Context.SetRandomSeed, 0 / 0))\n\
         local Names = {}\n\
         for _, Child in game:GetService('ServerScriptService').Handlers:GetChildren() do table.insert(Names, Child.Name) end\n\
         table.sort(Names)\n\
         print('names', table.concat(Names, ','))\n\
         end",
    );
    let place = root.join("place").to_string_lossy().into_owned();
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let mut printed = Vec::new();
    for run_context in ["server", "client"] {
        let args: Vec<String> = ["--harness", &harness, "--roots", &place, "--seconds", "0.05", "--run-context", run_context].iter().map(|s| s.to_string()).collect();
        let parsed = super::run::parse(&args, false).expect("arguments");
        let (done, emulator) = super::run::execute_with(&parsed, &crate::launch::Host::default(), false, false).expect("run");
        let mut bytes = Vec::new();
        done.print(&mut bytes).expect("printed");
        drop(emulator);
        let summary: Json = serde_json::from_str(&String::from_utf8(bytes).expect("UTF-8")).expect("one line of JSON");
        for line in summary["output"].as_array().expect("output") {
            printed.push(format!("{run_context} {}: {}", line["kind"].as_str().unwrap_or_default(), line["message"].as_str().unwrap_or_default()));
        }
    }
    assert!(printed.iter().any(|line| line.starts_with("server print: seeds true true false ") && line.contains("Context.SetRandomSeed: a finite number expected")), "{printed:?}");
    for wanted in [
        "server print: names A.B.C.,Gaze: Stone",
        "client print: names A.B.C,Gaze Stone",
    ] {
        assert!(printed.iter().any(|line| line == wanted), "{wanted}: {printed:?}");
    }
    assert!(!printed.iter().any(|line| line.starts_with("server error:") || line.starts_with("client error:")), "{printed:?}");
}

/// Context.FireEvent(Instance, Event, ...) fires an engine event nothing here raises (a walking Humanoid's Running) to the
/// connections made to it, with its arguments; an unknown event or a table argument raises.
#[test]
fn a_harness_fires_an_engine_event_to_its_connections() {
    let printed = harness_lines(
        "fire-event",
        "return function(Context)\n\
         local Model = Instance.new('Model')\n\
         local Humanoid = Instance.new('Humanoid')\n\
         Humanoid.Parent = Model\n\
         Model.Parent = workspace\n\
         local Speeds = {}\n\
         Humanoid.Running:Connect(function(Speed) table.insert(Speeds, Speed) end)\n\
         Context.FireEvent(Humanoid, 'Running', 22.5)\n\
         Context.FireEvent(Humanoid, 'Running', 0)\n\
         task.wait()\n\
         local _, Unknown = pcall(Context.FireEvent, Humanoid, 'NoSuchEventAnywhere')\n\
         local _, Table = pcall(Context.FireEvent, Humanoid, 'Running', {})\n\
         print('speeds', table.concat(Speeds, ','), Unknown, Table)\n\
         end",
        false,
        &[],
    );
    let line = printed.iter().find(|line| line.starts_with("speeds ")).unwrap_or_else(|| panic!("{printed:?}"));
    assert!(line.starts_with("speeds 22.5,0 "), "{line}");
    assert!(line.contains("no event named NoSuchEventAnywhere") && line.contains("arguments are nil, booleans"), "{line}");
}

/// A server run's harness delivers a client's remote message with Context.FireEvent: a buffer argument arrives as a remote
/// carries one, a copy of what was fired (writing the harness's buffer afterwards does not reach the handler's).
#[test]
fn a_harness_fires_a_remote_with_a_buffer() {
    let printed = harness_lines(
        "fire-buffer",
        "return function(Context)\n\
         local Remote = Instance.new('RemoteEvent')\n\
         Remote.Parent = game:GetService('ReplicatedStorage')\n\
         local Player = Context.Join()\n\
         local Heard = {}\n\
         Remote.OnServerEvent:Connect(function(From, Data, Tag) table.insert(Heard, `{From == Player} {typeof(Data)} {buffer.tostring(Data)} {Tag}`) end)\n\
         local Data = buffer.fromstring('abc')\n\
         Context.FireEvent(Remote, 'OnServerEvent', Player, Data, 7)\n\
         buffer.writestring(Data, 0, 'xyz')\n\
         task.wait()\n\
         print('heard', table.concat(Heard, ';'))\n\
         end",
        true,
        &[],
    );
    assert!(printed.iter().any(|line| line == "heard true buffer abc 7"), "{printed:?}");
}

/// A Studio-only placeholder (the place's hierarchy snapshot gives it a class and a name and no values) is built when a script
/// first lists its parent. One that draws is never drawn, and a folder or model only once something the run made is under it (an
/// effect parented into the place's Visuals folder keeps its path), so the recording is the same whether they were built before
/// the run or during it.
#[test]
fn studio_only_placeholders_are_not_drawn_whenever_they_are_built() {
    let source = r#"
        local Entities = Instance.new("Folder")
        Entities.Name = "Entities"
        Entities.Parent = workspace
        task.delay(0.1, function()
            local Circle = Instance.new("Part")
            Circle.Name = "Circle"
            Circle.Anchored = true
            Circle.Parent = Entities:WaitForChild("Circles")
            Circle.Position = Vector3.new(4, 0, 0)
        end)
    "#;
    let run = |built_at: u32| -> (Json, Vec<u8>) {
        let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
        let lua = Lua::new().expect("VM");
        engine_lua::start(&lua, &engine).expect("start");
        let recorder = Recorder::install(&engine, 60.0);
        let script = {
            let mut state = engine.state.borrow_mut();
            let class = engine.reflection.class_id("ModuleScript").unwrap();
            crate::instance::create_named(&mut state, &engine.reflection, class, "Harness")
        };
        let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
        let function = lua.load_in("=Harness", source, &env).expect("compile");
        let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
        assert!(!matches!(call.outcome().unwrap(), CallOutcome::Failed(..)), "the harness runs");
        // the place's own: a folder and a highlight in the Workspace's Entities, a blur in Lighting (what project::materialize builds)
        let build = |engine: &Engine| {
            let lighting = crate::services::find_service(engine, engine.world().game, "Lighting").expect("Lighting");
            let entities = engine.state.borrow().dom.find_child(engine.world().workspace, b"Entities").expect("Entities");
            let mut state = engine.state.borrow_mut();
            for (class, name, parent) in
                [("Folder", "Circles", entities), ("Folder", "Empty", entities), ("Highlight", "Highlight", entities), ("BlurEffect", "Blur", lighting)]
            {
                let class = engine.reflection.class_id(class).unwrap();
                let id = crate::instance::create_named(&mut state, &engine.reflection, class, name);
                state.dom.at_mut(id).set_flag(crate::dom::flags::STUDIO_ONLY, true);
                // (as project::materialize attaches a placeholder: silently)
                state.dom.attach(id, parent);
            }
        };
        if built_at == 0 {
            build(&engine);
        }
        recorder.sample(&engine, 0);
        for frame in 1..=12 {
            if frame == built_at {
                build(&engine);
            }
            scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("frame");
            recorder.sample(&engine, frame);
        }
        let temp = crate::test_temp::Temp::new("record-test");
        let out = temp.join("out");
        recorder.write(&engine, &out, Map::new()).expect("write");
        let playback: Json = serde_json::from_str(&std::fs::read_to_string(out.join("playback.json")).unwrap()).unwrap();
        let scene = std::fs::read(out.join("scene.rbxm")).unwrap();
        drop(lua);
        engine.teardown();
        (playback, scene)
    };
    let (before, before_scene) = run(0);
    let (during, during_scene) = run(4);
    assert_eq!(before, during, "the same playback whenever the placeholders were built");
    assert_eq!(before_scene, during_scene, "the same scene whenever the placeholders were built");
    let scene = rbx_binary::from_reader(during_scene.as_slice()).expect("scene.rbxm");
    let names: Vec<String> = scene.descendants().map(|instance| instance.name.clone()).collect();
    for placeholder in ["Empty", "Highlight", "Blur"] {
        assert!(!names.iter().any(|name| name == placeholder), "{placeholder} is not drawn: {names:?}");
    }
    instance(&scene, &["Entities", "Circles", "Circle"]);
    assert!(find(&during["actions"], |a| a["target"].as_str().is_some_and(|t| t.contains("Blur") || t.contains("Highlight"))).is_empty(), "no action for a placeholder");
}

/// A small generator of the same numbers every run (xorshift64*)
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// In [0, 1)
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn below(&mut self, limit: u64) -> u64 {
        self.next() % limit
    }
}

/// Tracks of every kind a recording makes and some it does not: straight and curved motion, noise around a line at
/// every scale against the allowance (far inside, far outside and exactly on it), still keys, repeated and falling
/// times, an end key less than a billionth after its anchor, and numbers that are not finite.
fn reducer_tracks(seed: u64, count: usize) -> Vec<Vec<(f64, [f64; 12])>> {
    let mut numbers = Numbers(seed | 1);
    let mut tracks = Vec::new();
    for track in 0..count {
        let length = 3 + numbers.below(60) as usize;
        let kind = track % 9;
        let scale = [1e-9, 1e-4, 1.0, 400.0, 1e6][numbers.below(5) as usize];
        let step = [1.0 / 60.0, 1.0 / 240.0, 0.5, 1e-10][if kind == 7 { 3 } else { numbers.below(3) as usize }];
        let noise = [0.0, 1e-13, 1e-7, 1.9e-3, 2e-3, 2.1e-3, 0.05][numbers.below(7) as usize];
        let start: [f64; 12] = std::array::from_fn(|_| (numbers.unit() - 0.5) * scale);
        let slope: [f64; 12] = std::array::from_fn(|_| (numbers.unit() - 0.5) * scale);
        let mut at = numbers.unit();
        let mut keys = Vec::with_capacity(length);
        for index in 0..length {
            let t = at;
            let mut cframe: [f64; 12] = std::array::from_fn(|c| match kind {
                // still
                0 => start[c],
                // a curve
                2 => start[c] + slope[c] * t * t,
                // a line that turns now and then
                3 => start[c] + slope[c] * if (index / 7) % 2 == 0 { t } else { -t },
                _ => start[c] + slope[c] * t,
            });
            for (c, value) in cframe.iter_mut().enumerate() {
                match numbers.below(4) {
                    0 => {}
                    // exactly on the allowance of this component, to either side, and a unit in the last place off it
                    1 if noise > 0.0 => {
                        let allowance = super::motion_allowance(c, *value);
                        let edge = *value + if numbers.below(2) == 0 { allowance } else { -allowance };
                        *value = match numbers.below(3) {
                            0 => edge,
                            1 => f64::from_bits(edge.to_bits() + 1),
                            _ => f64::from_bits(edge.to_bits().wrapping_sub(1)),
                        };
                    }
                    _ => *value += (numbers.unit() - 0.5) * 2.0 * noise,
                }
            }
            if kind == 8 && numbers.below(9) == 0 {
                cframe[numbers.below(12) as usize] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY][numbers.below(3) as usize];
            }
            keys.push((t, cframe));
            at += match (kind, numbers.below(8)) {
                // a repeated time, and one that falls
                (5, 0) => 0.0,
                (6, 0) => -step,
                _ => step,
            };
        }
        tracks.push(keys);
    }
    tracks
}

/// The reducer keeps exactly the keys its test decides (`reduce`, which runs the test for every key between, for every
/// key): over tracks of every kind, the same keys, bit for bit.
#[test]
fn the_motion_reducer_keeps_the_keys_its_test_decides() {
    let tracks = reducer_tracks(0x5eed_0001, 4000);
    let (mut kept_all, mut dropped) = (0usize, 0usize);
    for (number, track) in tracks.iter().enumerate() {
        let json: Vec<Json> = track.iter().map(|(at, cframe)| serde_json::json!({ "at": at, "cframe": cframe.to_vec() })).collect();
        // (a number that is not finite has no JSON: such a track is compared with the test run on the numbers)
        let finite = track.iter().all(|(at, cframe)| at.is_finite() && cframe.iter().all(|value| value.is_finite()));
        let keys: Vec<super::MotionKey> = track.iter().map(|&(at, cframe)| super::MotionKey { at, cframe }).collect();
        let reduced = super::reduce_motion(keys);
        let got: Vec<(u64, [u64; 12])> = reduced.iter().map(|key| (key.at.to_bits(), key.cframe.map(f64::to_bits))).collect();
        let wanted: Vec<(u64, [u64; 12])> = if finite {
            super::reduce(json, "cframe", super::motion_allowance)
                .iter()
                .map(|key| (key["at"].as_f64().unwrap().to_bits(), std::array::from_fn(|c| key["cframe"][c].as_f64().unwrap().to_bits())))
                .collect()
        } else {
            let keys: Vec<super::MotionKey> = track.iter().map(|&(at, cframe)| super::MotionKey { at, cframe }).collect();
            let mut kept = vec![0usize];
            let mut anchor = 0usize;
            for index in 1..keys.len() - 1 {
                if !super::motion_fits(&keys, anchor, index) {
                    kept.push(index);
                    anchor = index;
                }
            }
            kept.push(keys.len() - 1);
            kept.into_iter().map(|index| (keys[index].at.to_bits(), keys[index].cframe.map(f64::to_bits))).collect()
        };
        assert_eq!(got, wanted, "track {number} of {} keys", track.len());
        kept_all += usize::from(got.len() == track.len());
        dropped += usize::from(got.len() == 2);
    }
    assert!(kept_all > 100 && dropped > 100, "tracks that keep every key ({kept_all}) and tracks that keep two ({dropped})");
}

/// A tween's reducer keeps the keys its test decides as well: values of any count, keys without numbers and keys of
/// another count than their anchor's among them.
#[test]
fn the_tween_reducer_keeps_the_keys_its_test_decides() {
    let mut numbers = Numbers(0x5eed_0002);
    for (number, track) in reducer_tracks(0x5eed_0003, 3000).iter().enumerate() {
        let dims = 1 + numbers.below(4) as usize;
        let values: Vec<Option<Vec<f64>>> = track
            .iter()
            .map(|(_, cframe)| match numbers.below(40) {
                0 => None,
                1 => Some(cframe[..dims + 1].to_vec()),
                _ => Some(cframe[..dims].to_vec()),
            })
            .collect();
        if values.iter().flatten().flatten().any(|value| !value.is_finite()) || track.iter().any(|(at, _)| !at.is_finite()) {
            continue;
        }
        let json: Vec<Json> = values.iter().map(|value| value.as_ref().map_or(Json::String("none".into()), |value| serde_json::json!(value))).collect();
        let keyed: Vec<Json> = track.iter().zip(&json).map(|((at, _), value)| serde_json::json!({ "at": at, "value": value })).collect();
        let wanted: Vec<u64> = super::reduce(keyed, "value", super::tween_allowance).iter().map(|key| key["at"].as_f64().unwrap().to_bits()).collect();
        let keys: Vec<super::TweenKey> = track.iter().zip(&json).map(|((at, _), value)| super::TweenKey { at: *at, value }).collect();
        let got: Vec<u64> = super::reduce_tween(keys, &values).iter().map(|key| key.at.to_bits()).collect();
        // (two keys of one time are told apart by their place: the counts agree, and so do the times in order)
        assert_eq!(got, wanted, "track {number} of {} keys", track.len());
    }
}

/// A long track costs its length: 36,000 keys of a part that moves straight (ten minutes at 60 Hz) are reduced to their
/// two ends without the test being run for a single key between, where it was run 647,946,001 times; a track that
/// turns every few keys, and one with noise far inside its allowance, cost their length too.
#[test]
fn a_long_motion_track_is_reduced_in_time_proportional_to_its_length() {
    const KEYS: usize = 36_000;
    let rotation = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let track = |position: &dyn Fn(usize) -> [f64; 3]| -> Vec<super::MotionKey> {
        (0..KEYS)
            .map(|frame| {
                let mut cframe = [0.0; 12];
                cframe[..3].copy_from_slice(&position(frame));
                cframe[3..].copy_from_slice(&rotation);
                super::MotionKey { at: frame as f64 / 60.0, cframe }
            })
            .collect()
    };
    let replayed = || super::REPLAYED.with(std::cell::Cell::get);
    let timed = |keys: Vec<super::MotionKey>| {
        let (before, started) = (replayed(), std::time::Instant::now());
        let kept = super::reduce_motion(keys);
        (kept.len(), replayed() - before, started.elapsed())
    };
    // straight: every key fits, which the test answered by going over every key between each time
    let (kept, tests, took) = timed(track(&|frame| [frame as f64 * 0.25, 10.0, -(frame as f64) * 0.125]));
    eprintln!("reduce_motion, {KEYS} keys, straight: kept {kept}, {tests} between-key tests, {took:?}");
    // (the count of between-key tests is the cost's invariant: none here, against the reference's (n - 2)(n - 1) / 2 below; the
    // time is printed, not checked, since a loaded or throttled machine slows it whatever the work)
    assert_eq!((kept, tests), (2, 0), "a straight track's two ends, and no test of a key between");
    // the reference, on a track short enough for it: the same two keys, and what it costs
    let short: Vec<super::MotionKey> = track(&|frame| [frame as f64 * 0.25, 10.0, -(frame as f64) * 0.125]).into_iter().take(2000).collect();
    let (mut anchor, mut reference_tests) = (0usize, replayed());
    for index in 1..short.len() - 1 {
        if !super::motion_fits(&short, anchor, index) {
            anchor = index;
        }
    }
    reference_tests = replayed() - reference_tests;
    assert_eq!((anchor, reference_tests), (0, 1998 * 1999 / 2), "the test alone: (n - 2)(n - 1) / 2 keys between");
    // still, with noise far inside the allowance
    let (kept, tests, took) = timed(track(&|frame| [5.0 + ((frame * 37) % 11) as f64 * 1e-6, 2.0, 3.0]));
    eprintln!("reduce_motion, {KEYS} keys, still with noise: kept {kept}, {tests} between-key tests, {took:?}");
    assert_eq!((kept, tests), (2, 0));
    // a zigzag: a key kept at each turn
    let (kept, tests, took) = timed(track(&|frame| [if (frame / 50) % 2 == 0 { (frame % 50) as f64 } else { 50.0 - (frame % 50) as f64 }, 0.0, 0.0]));
    eprintln!("reduce_motion, {KEYS} keys, a turn every 50: kept {kept}, {tests} between-key tests, {took:?}");
    assert_eq!((kept, tests), (KEYS / 50 + 1, 0));
}

/// A carrier's history over a span of frames is what the search from its track's end gave for each frame: its last key
/// at or before the frame, else its rest; keys of one frame, gaps and a track that starts after the span among them.
/// And a long one costs its frames and its keys, not their product.
#[test]
fn a_carriers_history_is_its_last_key_at_each_frame() {
    use glam::{Affine3A, Vec3};
    let place = |x: f32| Affine3A::from_translation(Vec3::new(x, 0.0, 0.0));
    let searched = |motion: &[(u32, Affine3A)], rest: Option<Affine3A>, from: u32, to: u32| -> Option<Vec<(u32, Affine3A)>> {
        let at = |f: u32| motion.iter().rev().find(|(key, _)| *key <= f).map(|(_, cframe)| *cframe).or(rest);
        at(from)?;
        Some((from..to).filter_map(|f| at(f).map(|cframe| (f, cframe))).collect())
    };
    let mut numbers = Numbers(0x5eed_0004);
    for round in 0..3000 {
        let mut frame = numbers.below(6) as u32;
        let motion: Vec<(u32, Affine3A)> = (0..numbers.below(12))
            .map(|key| {
                // (now and then two keys of one frame, and now and then a gap)
                frame += [0, 1, 1, 1, 4][numbers.below(5) as usize];
                (frame, place(key as f32 + round as f32 * 0.5))
            })
            .collect();
        let rest = (numbers.below(3) > 0).then(|| place(-1.0));
        let from = numbers.below(10) as u32;
        let to = from + numbers.below(24) as u32;
        assert_eq!(super::carrier_history(&motion, rest, from, to), searched(&motion, rest, from, to), "round {round}: {from}..{to} of {motion:?}");
    }
    // ten minutes at 60 Hz of a carrier with a key a frame
    let motion: Vec<(u32, Affine3A)> = (0..36_000).map(|frame| (frame, place(frame as f32))).collect();
    let steps = || super::CARRIER_STEPS.with(std::cell::Cell::get);
    let before = steps();
    let started = std::time::Instant::now();
    let history = super::carrier_history(&motion, None, 0, 36_000).unwrap();
    let took = started.elapsed();
    let taken = steps() - before;
    eprintln!("carrier_history, 36000 frames of 36000 keys: {taken} steps, {took:?}");
    assert_eq!(history.len(), 36_000);
    assert!(history.iter().all(|(frame, cframe)| cframe.translation.x == *frame as f32));
    // (its cost by count, the invariant: a step per frame and per key passed, not a search per frame; the time is printed,
    // not checked, since a loaded or throttled machine slows it whatever the work)
    assert!(taken <= 36_000 + 36_000, "{taken} steps for 36000 frames and 36000 keys");
}

#[test]
fn a_motion_key_is_kept_by_distance_however_far_the_part_is_from_the_origin() {
    let key = |at: f64, x: f64, y: f64, z: f64| {
        let mut cframe = vec![x, y, z];
        cframe.extend([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        serde_json::json!({ "at": at, "cframe": cframe })
    };
    let far = 400.0;
    let curve: Vec<Json> = (0..120)
        .map(|frame| {
            let at = f64::from(frame) / 60.0;
            key(at, far, far + 1.5 * at * at, -far)
        })
        .collect();
    let kept = super::reduce(curve.clone(), "cframe", super::motion_allowance);
    let times: Vec<f64> = kept.iter().map(|kept| kept["at"].as_f64().unwrap()).collect();
    for original in &curve {
        let at = original["at"].as_f64().unwrap();
        let index = times.partition_point(|time| *time <= at).clamp(1, times.len() - 1);
        let alpha = (at - times[index - 1]) / (times[index] - times[index - 1]);
        let (from, to) = (kept[index - 1]["cframe"][1].as_f64().unwrap(), kept[index]["cframe"][1].as_f64().unwrap());
        let strayed = (from + (to - from) * alpha - original["cframe"][1].as_f64().unwrap()).abs();
        assert!(strayed <= super::MOTION_POSITION_STUDS + 1e-9, "at {at} the line strays {strayed} studs");
    }
    let straight: Vec<Json> = (0..120)
        .map(|frame| {
            let at = f64::from(frame) / 60.0;
            key(at, far + at, far, -far)
        })
        .collect();
    assert_eq!(super::reduce(straight, "cframe", super::motion_allowance).len(), 2, "a straight line needs only its ends");
}

/// A harness that fails while its frames are recorded fails its test: the recording checks the harness after its frames.
#[test]
#[should_panic(expected = "checked after the wait")]
fn a_harness_is_checked_after_it_waits() {
    record("task.wait() error('checked after the wait')", 5);
}

/// A failed `scene.rbxm` write reports its error before `playback.json` is written, leaving no partial `playback.json` behind.
#[test]
fn a_failed_scene_write_leaves_no_playback_json() {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    let recorder = Recorder::install(&engine, 60.0);
    recorder.sample(&engine, 0);
    scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("frame");
    recorder.sample(&engine, 1);
    let temp = crate::test_temp::Temp::new("scene-fail");
    let out = temp.join("out");
    std::fs::create_dir_all(out.join("scene.rbxm")).expect("blocking dir");
    let err = recorder.write(&engine, &out, Map::new()).expect_err("scene.rbxm write should fail");
    let playback_exists = out.join("playback.json").exists();
    drop(lua);
    engine.teardown();
    assert!(err.contains("scene.rbxm"), "expected scene.rbxm error, got: {err}");
    assert!(!playback_exists, "playback.json should not be written when scene.rbxm fails");
}

/// `playback.json` is written as compact JSON (exact `serde_json::to_vec` bytes of its parsed value,
/// no pretty-print indentation) so recordings keep identical parsed playback data for old and new
/// `r-object` builds while eliminating ~60% whitespace bloat from 12-float motion keys.
#[test]
fn playback_json_is_compact_and_lossless() {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    let recorder = Recorder::install(&engine, 60.0);
    let script = r#"
        local p = Instance.new("Part")
        p.Name = "Mover"
        p.Anchored = true
        p.CFrame = CFrame.new(0, 1, 0)
        p.Parent = workspace
        local e = Instance.new("ParticleEmitter")
        e.Name = "Sparks"
        e.Enabled = false
        e.Parent = p
        game:GetService("RunService").Heartbeat:Connect(function()
            local t = os.clock()
            p.CFrame = CFrame.new(math.sin(t * 7), 1 + math.cos(t * 5), t * 3) * CFrame.Angles(t, t * 1.3, t * 0.7)
            p.Transparency = (t * 0.5) % 1
        end)
        task.delay(0.05, function() e:Emit(5) end)
    "#;
    let script_id = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "CompactPlayback")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script_id).expect("environment");
    let function = lua.load_in("=CompactPlayback", script, &env).expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("harness failed: {message}");
    }
    recorder.sample(&engine, 0);
    for frame in 1..=20 {
        scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("frame");
        recorder.sample(&engine, frame);
    }
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("harness failed: {message}");
    }
    let temp = crate::test_temp::Temp::new("compact-playback");
    let out = temp.join("out");
    recorder.write(&engine, &out, Map::new()).expect("write");
    let raw = std::fs::read(out.join("playback.json")).expect("read playback.json");
    drop(lua);
    engine.teardown();

    let parsed: Json = serde_json::from_slice(&raw).expect("valid JSON");
    assert_eq!(parsed["play"], Json::Bool(true));
    assert_eq!(parsed["playbackVersion"], 2);
    assert!(!parsed["actions"].as_array().unwrap().is_empty());
    assert!(!parsed["tweens"].as_array().unwrap().is_empty());
    assert!(!parsed["motion"].as_array().unwrap().is_empty());

    let compact = serde_json::to_vec(&parsed).unwrap();
    let pretty = serde_json::to_vec_pretty(&parsed).unwrap();
    assert_eq!(raw, compact, "playback.json must match compact serde_json::to_vec bytes");
    assert!(raw.len() * 2 < pretty.len(), "compact playback.json ({} B) should be <50% of pretty ({} B)", raw.len(), pretty.len());
}

/// The local player is in the scene as the DataModel holds it (REC-LOCAL-CHARACTER: r-object measures name tags from the local
/// character, takes its Humanoid's NameOcclusion and never shows its own name): a Player named as the local player in the
/// scene's Players service `~Players`, its Character the copy of the model it names at the first frame, and a `set` of
/// Character on `~Players.<name>` (the path of the model's copy, or null) at each frame it names another: a second rig, a model
/// that never entered the world (none: the scene holds no copy), nothing, the first again.
#[test]
fn the_local_players_character_is_kept_as_the_data_model_holds_it() {
    let (playback, _, scene, _) = record(
        r#"
        local Me = game:GetService("Players").LocalPlayer
        local function Rig(Name, X)
            local Model = Instance.new("Model")
            Model.Name = Name
            local Head = Instance.new("Part")
            Head.Name = "Head"
            Head.Anchored = true
            Head.CFrame = CFrame.new(X, 5, 0)
            Head.Parent = Model
            Instance.new("Humanoid").Parent = Model
            Model.Parent = workspace
            return Model
        end
        local First = Rig("First", 0)
        local Second = Rig("Second", 10)
        local Elsewhere = Instance.new("Model")
        Elsewhere.Name = "Elsewhere"
        Me.Character = First
        task.delay(0.05, function() Me.Character = Second end)
        task.delay(0.1, function() Me.Character = Elsewhere end)
        task.delay(0.15, function() Me.Character = nil end)
        task.delay(0.2, function() Me.Character = First end)
        "#,
        20,
    );
    let players = instance(&scene, &["~Players"]);
    assert_eq!(players.class, "Players");
    let player = scene.get_by_ref(players.children()[0]).unwrap();
    assert_eq!((player.class.as_str(), players.children().len()), ("Player", 1));
    let first = instance(&scene, &["First"]).referent();
    assert_eq!(player.properties.get(&rbx_dom_weak::ustr("Character")), Some(&Variant::Ref(first)), "the first frame's character");
    let target = format!("~Players.{}", player.name);
    let sets: Vec<(f64, Json)> = find(&playback["actions"], |a| a["target"] == target.as_str() && a["set"].get("Character").is_some()).iter().map(|a| (a["at"].as_f64().unwrap(), a["set"]["Character"].clone())).collect();
    let names: Vec<Json> = sets.iter().map(|(_, named)| named.clone()).collect();
    assert_eq!(names, [Json::from("Second"), Json::Null, Json::from("First")], "{sets:?}");
    assert!(sets.windows(2).all(|pair| pair[0].0 < pair[1].0), "{sets:?}");
    // (a model the world never held names nothing the scene has, as nil does: one set for both)
    assert!((sets[1].0 - 0.1).abs() < 0.02 && (sets[2].0 - 0.2).abs() < 0.02, "{sets:?}");
}

/// A server's recording has no local player, so no Players, Teams or switches either, whoever joins.
#[test]
fn a_recording_without_a_local_player_holds_no_players() {
    let options = Options { mode: "play".into(), run_context: crate::RunContext::Server, local_player: false, ..Options::default() };
    let source = r#"local Part = Instance.new("Part") Part.Parent = workspace local Team = Instance.new("Team") Team.Parent = game:GetService("Teams") Context.Join()"#;
    let (_, _, scene, _, _) = record_prepared(options, source, 2, false, &|_| {});
    assert!(scene.root().children().iter().all(|&child| !matches!(scene.get_by_ref(child).unwrap().class.as_str(), "Players" | "Teams" | "StarterGui")));
}

/// A client's recording keeps what Roblox's own GUI shows over its frames (REC-COREGUI, REC-HUMANOID-HEALTH): the core GUI
/// switches as the scene StarterGui `~StarterGui`'s booleans (each CoreGuiType but All, and TopbarEnabled, which SetCore sets
/// only from a boolean: measured in 0.747 clients running their core scripts) with a `set` where one turns; the local player's
/// DisplayName (a `set` at its first frame: files keep none) and its `leaderstats` with the stats its player list shows (an
/// ObjectValue is not one), their Value followed; and a Humanoid's Health as Studio saves it (Health_XML) and followed.
#[test]
fn a_clients_recording_keeps_its_core_gui_state() {
    let (playback, _, scene, summary) = record(
        r#"
        local Players = game:GetService("Players")
        local StarterGui = game:GetService("StarterGui")
        local Me = Players.LocalPlayer
        local Rig = Instance.new("Model")
        Rig.Name = "Rig"
        local Head = Instance.new("Part")
        Head.Name = "Head"
        Head.Anchored = true
        Head.Parent = Rig
        local Humanoid = Instance.new("Humanoid")
        Humanoid.Parent = Rig
        Rig.Parent = workspace
        Me.Character = Rig
        Humanoid.Health = 80
        local Stats = Instance.new("Folder")
        Stats.Name = "leaderstats"
        local Coins = Instance.new("IntValue")
        Coins.Name = "Coins"
        Coins.Value = 5
        Coins.Parent = Stats
        local Kind = Instance.new("ObjectValue")
        Kind.Name = "Kind"
        Kind.Parent = Stats
        Stats.Parent = Me
        StarterGui:SetCoreGuiEnabled(Enum.CoreGuiType.Chat, false)
        task.delay(0.05, function()
            Humanoid.Health = 40
            Coins.Value = 12
            StarterGui:SetCoreGuiEnabled(Enum.CoreGuiType.PlayerList, false)
            StarterGui:SetCore("TopbarEnabled", false)
        end)
        task.delay(0.1, function()
            local Gems = Instance.new("NumberValue")
            Gems.Name = "Gems"
            Gems.Value = 1.5
            Gems.Parent = Stats
            StarterGui:SetCoreGuiEnabled(Enum.CoreGuiType.All, true)
            StarterGui:SetCore("TopbarEnabled", 1)
        end)
        "#,
        12,
    );
    let switches = instance(&scene, &["~StarterGui"]);
    assert_eq!(switches.class, "StarterGui");
    let switch = |name: &str| switches.properties.get(&rbx_dom_weak::ustr(name)).cloned();
    assert_eq!((switch("Chat"), switch("PlayerList"), switch("Health"), switch("TopbarEnabled")), (Some(Variant::Bool(false)), Some(Variant::Bool(true)), Some(Variant::Bool(true)), Some(Variant::Bool(true))));
    assert!(switch("All").is_none() && switch("Backpack") == Some(Variant::Bool(true)), "{:?}", switches.properties);
    let sets = |target: &str| -> Vec<(f64, String, Json)> {
        find(&playback["actions"], |a| a["target"] == target && a.get("set").is_some())
            .iter()
            .flat_map(|a| a["set"].as_object().unwrap().iter().map(|(k, v)| (a["at"].as_f64().unwrap(), k.clone(), v.clone())))
            .collect()
    };
    let turned: Vec<(String, Json)> = sets("~StarterGui").into_iter().map(|(_, name, value)| (name, value)).collect();
    assert_eq!(turned, [("PlayerList".to_string(), json!(false)), ("TopbarEnabled".to_string(), json!(false)), ("PlayerList".to_string(), json!(true)), ("Chat".to_string(), json!(true))], "{turned:?}");
    let player = instance(&scene, &["~Players", "Player"]);
    assert_eq!(player.properties.get(&rbx_dom_weak::ustr("Character")), Some(&Variant::Ref(instance(&scene, &["Rig"]).referent())));
    assert_eq!(sets("~Players.Player"), [(0.0, "DisplayName".to_string(), json!("Player"))]);
    let stats = instance(&scene, &["~Players", "Player", "leaderstats"]);
    let names: Vec<&str> = stats.children().iter().map(|&child| scene.get_by_ref(child).unwrap().name.as_str()).collect();
    assert_eq!(names, ["Coins", "Gems"], "an ObjectValue is no stat the list shows");
    assert_eq!(instance(&scene, &["~Players", "Player", "leaderstats", "Coins"]).properties.get(&rbx_dom_weak::ustr("Value")), Some(&Variant::Int64(5)));
    let coins = sets("~Players.Player.leaderstats.Coins");
    assert!(coins.len() == 1 && coins[0].2 == json!(12.0) && (coins[0].0 - 0.05).abs() < 0.02, "{coins:?}");
    let gems: Vec<(f64, String)> = find(&playback["actions"], |a| a["target"] == "~Players.Player.leaderstats.Gems" && a.get("parent").is_some()).iter().map(|a| (a["at"].as_f64().unwrap(), a["parent"].as_str().unwrap().to_string())).collect();
    assert!(gems.len() == 2 && gems[0] == (0.0, String::new()) && gems[1].1 == "~Players.Player.leaderstats" && (gems[1].0 - 0.1).abs() < 0.02, "{gems:?}");
    let humanoid = instance(&scene, &["Rig", "Humanoid"]);
    assert_eq!(humanoid.properties.get(&rbx_dom_weak::ustr("Health_XML")), Some(&Variant::Float32(80.0)), "the live Health, as Studio saves it");
    let health = sets("Rig.Humanoid");
    assert!(health.len() == 1 && health[0].1 == "Health" && health[0].2 == json!(40.0) && (health[0].0 - 0.05).abs() < 0.02, "{health:?}");
    assert_eq!(summary["instances"], json!(3), "the players and their stats are not counted as instances drawn");
}

/// A client's recording keeps every player its Players service holds, as the local one (REC-OTHER-PLAYERS): the local player
/// first, the others in the service's order, each with its DisplayName, its Character, its Team (the copy of the team in the
/// scene's Teams `~Teams`) and its stats, a player coming later or leaving parented into and out of `~Players`, a `set` of Team
/// where it names another.
#[test]
fn a_clients_recording_keeps_the_other_players_and_their_teams() {
    let (playback, _, scene, _) = record(
        r#"
        local Players = game:GetService("Players")
        local Teams = game:GetService("Teams")
        local Me = Players.LocalPlayer
        local function Team(Name, Colour)
            local Team = Instance.new("Team")
            Team.Name = Name
            Team.TeamColor = BrickColor.new(Colour)
            Team.AutoAssignable = false
            Team.Parent = Teams
            return Team
        end
        local function Rig(Name, X)
            local Model = Instance.new("Model")
            Model.Name = Name
            local Head = Instance.new("Part")
            Head.Name = "Head"
            Head.Anchored = true
            Head.CFrame = CFrame.new(X, 5, 0)
            Head.Parent = Model
            Instance.new("Humanoid").Parent = Model
            Model.Parent = workspace
            return Model
        end
        local Red, Blue = Team("Red", "Bright red"), Team("Blue", "Bright blue")
        Me.Team = Red
        Me.Character = Rig("Mine", 0)
        local Other
        task.delay(0.05, function()
            Other = Context.Join({ identity = { name = "Other", displayName = "Someone" } })
            Other.Character = Rig("Theirs", 10)
            Other.Team = Blue
            local Stats = Instance.new("Folder")
            Stats.Name = "leaderstats"
            local Kills = Instance.new("IntValue")
            Kills.Name = "Kills"
            Kills.Value = 3
            Kills.Parent = Stats
            Stats.Parent = Other
        end)
        task.delay(0.1, function() Other.Team = Red end)
        task.delay(0.15, function() Context.Leave(Other) end)
        "#,
        15,
    );
    let players = instance(&scene, &["~Players"]);
    let order: Vec<&str> = players.children().iter().map(|&child| scene.get_by_ref(child).unwrap().name.as_str()).collect();
    assert_eq!(order, ["Player", "Other"], "the local player first");
    let teams = instance(&scene, &["~Teams"]);
    assert_eq!(teams.class, "Teams");
    let red = instance(&scene, &["~Teams", "Red"]);
    assert_eq!((red.class.as_str(), red.properties.get(&rbx_dom_weak::ustr("TeamColor"))), ("Team", Some(&Variant::BrickColor(rbx_dom_weak::types::BrickColor::BrightRed))));
    let reference = |path: &[&str], name: &str| instance(&scene, path).properties.get(&rbx_dom_weak::ustr(name)).cloned();
    assert_eq!(reference(&["~Players", "Player"], "Team"), Some(Variant::Ref(red.referent())));
    assert_eq!(reference(&["~Players", "Player"], "Character"), Some(Variant::Ref(instance(&scene, &["Mine"]).referent())));
    assert_eq!(reference(&["~Players", "Other"], "Character"), Some(Variant::Ref(instance(&scene, &["Theirs"]).referent())));
    assert_eq!(reference(&["~Players", "Other"], "Team"), Some(Variant::Ref(instance(&scene, &["~Teams", "Blue"]).referent())));
    assert_eq!(reference(&["~Players", "Other"], "Neutral"), Some(Variant::Bool(false)));
    assert_eq!(instance(&scene, &["~Players", "Other", "leaderstats", "Kills"]).properties.get(&rbx_dom_weak::ustr("Value")), Some(&Variant::Int64(3)));
    let actions = find(&playback["actions"], |a| a["target"] == "~Players.Other");
    let at = |a: &&Json| a["at"].as_f64().unwrap();
    let parents: Vec<(f64, &str)> = actions.iter().filter(|a| a.get("parent").is_some()).map(|a| (at(a), a["parent"].as_str().unwrap())).collect();
    assert!(parents.len() == 3 && parents[0] == (0.0, "") && parents[1].1 == "~Players" && parents[2].1.is_empty(), "{parents:?}");
    assert!((parents[1].0 - 0.05).abs() < 0.02 && parents[2].0 > 0.14, "{parents:?}");
    let named = |property: &str| -> Vec<(f64, Json)> { actions.iter().filter_map(|a| a["set"].get(property).map(|value| (at(a), value.clone()))).collect() };
    assert!(matches!(&named("DisplayName")[..], [(t, name)] if (t - 0.05).abs() < 0.02 && name == "Someone"), "{:?}", named("DisplayName"));
    assert!(matches!(&named("Team")[..], [(t, team)] if (t - 0.1).abs() < 0.02 && team == "~Teams.Red"), "{:?}", named("Team"));
}


/// A player's and a team's TeamColor are recorded as the BrickColor's number, and as `set` actions however often they change: a tween's
/// keys have values between them, which no BrickColor has. A stat's IntConstrainedValue is in the file with its value, under the name
/// files keep it by.
#[test]
fn a_recordings_team_colours_are_brick_color_numbers() {
    let (playback, _, scene, _) = record(
        r#"
        local Me = game:GetService("Players").LocalPlayer
        local Team = Instance.new("Team")
        Team.Name = "Reds"
        Team.TeamColor = BrickColor.new("Bright red")
        Team.Parent = game:GetService("Teams")
        local Stats = Instance.new("Folder")
        Stats.Name = "leaderstats"
        local Mana = Instance.new("IntConstrainedValue")
        Mana.Name = "Mana"
        Mana.MaxValue = 10
        Mana.Value = 70
        Mana.Parent = Stats
        Stats.Parent = Me
        task.delay(0.05, function()
            for _, Name in { "Bright blue", "Bright green", "Bright yellow", "Bright red" } do
                Team.TeamColor = BrickColor.new(Name)
                task.wait()
            end
        end)
        "#,
        15,
    );
    let team = instance(&scene, &["~Teams", "Reds"]);
    assert_eq!(team.properties.get(&rbx_dom_weak::ustr("TeamColor")), Some(&Variant::BrickColor(rbx_dom_weak::types::BrickColor::BrightRed)));
    let sets: Vec<Json> = find(&playback["actions"], |a| a["target"] == "~Teams.Reds" && a["set"].get("TeamColor").is_some()).iter().map(|a| a["set"]["TeamColor"].clone()).collect();
    assert_eq!(sets, [json!(23), json!(37), json!(24), json!(21)]);
    assert!(find(&playback["tweens"], |t| t["target"] == "~Teams.Reds").is_empty());
    let mana = instance(&scene, &["~Players", "Player", "leaderstats", "Mana"]);
    assert_eq!(mana.properties.get(&rbx_dom_weak::ustr("value")), Some(&Variant::Int64(10)), "{:?}", mana.properties);
}

/// Which frame a burst or a write made after the render belongs to (REC-EMIT-AFTER-RENDER; measured by r-object P20 on the harness's
/// rendered 0.747 client on its exact frame clock, four sessions): a client spawns an Emit's particles at the frame's particle
/// step, after its render-step bindings, so an Emit in a binding leaves in that frame and one after the frame's render (a
/// Heartbeat handler) in the next, from where that frame's bindings put the emitter; a write in Heartbeat is drawn in the next
/// frame too. r-engine steps a frame's Heartbeat before its render step and samples after the render step, so both carry the next
/// frame's time: a First binding writes the frame's count into Marker, and the playback stamps each with the frame whose count
/// it holds.
#[test]
fn a_burst_or_a_write_after_the_render_belongs_to_the_next_frame() {
    let (playback, _, _, _) = record(
        r#"
        local RunService = game:GetService("RunService")
        local function Block(Name, X)
            local Part = Instance.new("Part")
            Part.Name = Name
            Part.Anchored = true
            Part.Size = Vector3.new(1, 1, 1)
            Part.CFrame = CFrame.new(X, 0, 0)
            Part.Parent = workspace
            return Part
        end
        local Marker = Block("Marker", 0)
        local Late = Block("Late", 10)
        local Bound = Block("Bound", 20)
        local Plate = Block("Plate", 30)
        for _, Holder in { Late, Bound } do
            local Emitter = Instance.new("ParticleEmitter")
            Emitter.Rate = 0
            Emitter.Parent = Holder
        end
        local Frame = 0
        local Due = {}
        RunService:BindToRenderStep("First", Enum.RenderPriority.First.Value, function()
            Frame += 1
            Marker.Size = Vector3.new(Frame, 1, 1)
        end)
        RunService:BindToRenderStep("Last", Enum.RenderPriority.Last.Value + 2, function()
            local Run = Due[Frame]
            Due[Frame] = nil
            if Run then Run() end
        end)
        local Heard
        Heard = RunService.Heartbeat:Connect(function()
            if Frame >= 5 then
                Heard:Disconnect()
                Late.ParticleEmitter:Emit(1)
                Plate.Transparency = 0.5
                Due[Frame + 1] = function() Late.CFrame = CFrame.new(10, 5, 0) end
            end
        end)
        Due[8] = function()
            Bound.ParticleEmitter:Emit(1)
            local Moved
            Moved = RunService.Heartbeat:Connect(function()
                Moved:Disconnect()
                Bound.CFrame = CFrame.new(20, 5, 0)
            end)
        end
        "#,
        14,
    );
    // the recorded time of the frame whose First binding wrote `count`
    let marker = find(&playback["tweens"], |t| t["target"] == "Marker");
    let keys = marker[0]["keys"].as_array().unwrap();
    let frame_at = |count: f64| -> f64 {
        let size = |key: &Json| key["value"][0].as_f64().unwrap();
        // (keys a straight line reproduces are dropped: the frame lies on the segment)
        let pair = keys.windows(2).find(|pair| size(&pair[0]) <= count && count <= size(&pair[1])).unwrap_or_else(|| panic!("{count} in {keys:?}"));
        let (a, b) = (pair[0]["at"].as_f64().unwrap(), pair[1]["at"].as_f64().unwrap());
        a + (b - a) * (count - size(&pair[0])) / (size(&pair[1]) - size(&pair[0]))
    };
    let at = |target: &str, test: &dyn Fn(&Json) -> bool| -> f64 {
        let found = find(&playback["actions"], |a| a["target"] == target && test(a));
        assert_eq!(found.len(), 1, "{target}: {}", playback["actions"]);
        found[0]["at"].as_f64().unwrap()
    };
    let close = |a: f64, b: f64| (a - b).abs() < 1e-4;
    // after frame 5's render: frame 6's
    assert!(close(at("Late.ParticleEmitter", &|a| a["emit"].is_number()), frame_at(6.0)), "{}", playback["actions"]);
    assert!(close(at("Plate", &|a| a["set"]["Transparency"].is_number()), frame_at(6.0)), "{}", playback["actions"]);
    // in frame 8's binding: frame 8's
    assert!(close(at("Bound.ParticleEmitter", &|a| a["emit"].is_number()), frame_at(8.0)), "{}", playback["actions"]);
}

/// `r-engine run` of `harness` (a server run when `server`) with `extra` arguments: the printed lines
fn harness_lines(name: &str, harness: &str, server: bool, extra: &[&str]) -> Vec<String> {
    harness_lines_with(name, harness, &[], server, extra)
}

#[test]
fn play_client_prices_setup_before_the_first_heartbeat() {
    let code = r#"
        local function measure(ctx)
            local frame = time()
            local elapsed = elapsedTime()
            local wall = tick()
            local start = os.clock()
            local work = ctx.WorkSeconds()
            local total = 0
            for i = 1, 4000000 do total += i % 7 end
            for i = 1, 512 do os.clock() end
            local cost = ctx.WorkSeconds() - work
            local stop = os.clock()
            assert(total > 0 and cost > 1/60 and math.abs(stop - start - cost) < 0.00001)
            assert(time() == frame and elapsedTime() == elapsed and tick() == wall)
            local delayed
            task.delay(0.05, function() delayed = time() end)
            local waited = task.wait(0.05)
            assert(os.clock() >= stop + 0.05 and math.abs(waited - 0.05) < 1e-6)
            assert(math.abs(delayed - frame - 0.05) < 1e-6)
            print("priced")
        end
    "#;
    for (entry, extra) in [
        ("return measure", &[][..]),
        ("return { Client = measure }", &["--run-context", "loopback"][..]),
        ("return { Prepare = function() end, Run = measure }", &[][..]),
    ] {
        assert_eq!(harness_lines("client-setup", &format!("{code}{entry}"), false, extra), ["priced"], "{entry}");
    }
}

/// [`harness_lines`] with files mounted under the harness as its children (`Harness/<file>`: a module, a `.server.luau` Script, a
/// `.client.luau` LocalScript), the scripts a harness at identity 2 cannot make by writing their Source
fn harness_lines_with(name: &str, harness: &str, children: &[(&str, &str)], server: bool, extra: &[&str]) -> Vec<String> {
    let summary: Json = serde_json::from_str(&harness_summary(name, harness, children, server, extra)).expect("one line of JSON");
    summary["output"].as_array().expect("output").iter().filter(|line| line["kind"] == "print").map(|line| line["message"].as_str().unwrap_or_default().to_string()).collect()
}

/// The run summary [`harness_lines_with`] reads, as the run printed it
fn harness_summary(name: &str, harness: &str, children: &[(&str, &str)], server: bool, extra: &[&str]) -> String {
    let root = crate::test_temp::Temp::new(name);
    std::fs::create_dir_all(root.join("place")).unwrap();
    std::fs::write(root.join("Harness.luau"), harness).unwrap();
    if !children.is_empty() {
        std::fs::create_dir_all(root.join("Harness")).unwrap();
    }
    for (file, text) in children {
        std::fs::write(root.join("Harness").join(file), text).unwrap();
    }
    let place = root.join("place").to_string_lossy().into_owned();
    let file = root.join("Harness.luau").to_string_lossy().into_owned();
    let mut args: Vec<String> = ["--harness", &file, "--roots", &place, "--seconds", "1", "--mode", "play"].iter().map(|s| s.to_string()).collect();
    if server {
        args.extend(["--run-context", "server"].map(str::to_owned));
    }
    args.extend(extra.iter().map(|s| s.to_string()));
    let parsed = super::run::parse(&args, false).expect("arguments");
    let (done, emulator) = super::run::execute_with(&parsed, &crate::launch::Host::default(), false, false).expect("run");
    let mut bytes = Vec::new();
    done.print(&mut bytes).expect("printed");
    drop(emulator);
    String::from_utf8(bytes).expect("UTF-8")
}

/// `--identity 4` runs the harness's own code at the command bar's identity (scripts.rs HARNESS; measured in Roblox 0.747, a client
/// and a server: tools/parity/probes/identity_four.luau): it writes RunContext (a change fires Source's Changed and signal, then
/// RunContext's; a LocalScript keeps its own), makes a PluginAction but no Player, writes Lighting.LightingStyle, and what it spawns,
/// defers and connects keeps the identity, whoever fires the handler; a script it starts runs at a game script's, a module's function
/// at its caller's, a module's chunk at its requirer's (the harness's copy in the Studio VM at 4, then the game script's own at 2:
/// `chunk=false` is the last load's). Without the option the harness is a game script.
#[test]
fn the_harnesses_identity_is_a_run_option() {
    let harness = r##"return function(Context)
	local RS = game:GetService("ReplicatedStorage")
	local IS_SERVER = game:GetService("RunService"):IsServer()
	local function try(F) local Ok, Problem = pcall(F) return if Ok then "ok" else (string.gsub(tostring(Problem), "^.-:%d+: ", "")) end
	print("new", try(function() Instance.new("PluginAction") end), try(function() Instance.new("Player") end))
	print("style", try(function() game:GetService("Lighting").LightingStyle = Enum.LightingStyle.Soft end))
	local S = Instance.new("Script")
	local Seen = {}
	S.Changed:Connect(function(Name) table.insert(Seen, Name) end)
	-- (a game script is refused Source's signal, as a client refuses it; identity 4 connects it)
	pcall(function() S:GetPropertyChangedSignal("Source"):Connect(function() table.insert(Seen, "source signal") end) end)
	S:GetPropertyChangedSignal("RunContext"):Connect(function() table.insert(Seen, "signal") end)
	print("write", try(function() S.RunContext = Enum.RunContext.Client S.RunContext = "Client" end), tostring(S.RunContext), try(function() S.RunContext = "Nope" end))
	local L = Instance.new("LocalScript")
	print("local", try(function() L.RunContext = Enum.RunContext.Server end), tostring(L.RunContext))
	task.wait()
	print("changed", table.concat(Seen, " "))
	local Log = Instance.new("Folder")
	Log.Name = "Log"
	Log.Parent = RS
	local Bindable = Instance.new("BindableEvent")
	Bindable.Name = "Bindable"
	Bindable.Parent = RS
	local function attempt(Label) local Ok = pcall(function() Instance.new("Script").RunContext = Enum.RunContext.Client end) Log:SetAttribute(Label, Ok)
	end
	attempt("own")
	task.spawn(function() attempt("spawned") end)
	task.defer(function() attempt("deferred") end)
	Bindable.Event:Connect(function(From) attempt("handler_" .. From) end)
	-- (the module and the game's script are files mounted under the harness, moved into place: a game script cannot write Source)
	local Module = script.Module
	Module.Parent = RS
	require(Module)("function")
	local Game = if IS_SERVER then script.GameServer else script.GameClient
	Game.Parent = if IS_SERVER then game:GetService("ServerScriptService") else game:GetService("ReplicatedFirst")
	task.wait(0.2)
	local Names = {}
	for Name, Ok in Log:GetAttributes() do
		table.insert(Names, Name .. "=" .. tostring(Ok))
	end
	table.sort(Names)
	print("threads", table.concat(Names, " "))
	print("source", try(function() local Made = Instance.new("ModuleScript") Made.Source = "return 7" assert(require(Made) == 7) end))
	print("@done")
end
"##;
    let attempt = "local function attempt(Label) local Ok = pcall(function() Instance.new(\"Script\").RunContext = Enum.RunContext.Client end) game:GetService(\"ReplicatedStorage\").Log:SetAttribute(Label, Ok) end\n";
    let module = format!("{attempt}attempt(\"chunk\") return attempt");
    let game = format!("{attempt}attempt(\"script\") require(game:GetService(\"ReplicatedStorage\").Module)(\"script_calls\") game:GetService(\"ReplicatedStorage\").Bindable:Fire(\"script\")");
    let children = [("Module.luau", module.as_str()), ("GameServer.server.luau", game.as_str()), ("GameClient.client.luau", game.as_str())];
    let refused = |member: &str| format!("The current thread cannot write '{member}' (lacking capability PluginOrOpenCloud)");
    for server in [false, true] {
        let lines = harness_lines_with("identity", harness, &children, server, &["--identity", "4"]);
        assert_eq!(
            lines[..7],
            [
                "new ok The current thread cannot create 'Player' (lacking capability WritePlayer)".to_string(),
                "style ok".into(),
                "write ok Enum.RunContext.Client Unable to assign property RunContext. Invalid value \"Nope\" for enum RunContext".into(),
                "local ok Enum.RunContext.Legacy".into(),
                "changed Source source signal RunContext signal".into(),
                "threads chunk=false deferred=true function=true handler_script=true own=true script=false script_calls=false spawned=true".into(),
                "source ok".into(),
            ],
            "server {server}: {lines:?}"
        );
        let lines = harness_lines_with("game-identity", harness, &children, server, &[]);
        assert_eq!(lines[0], "new The current thread cannot create 'PluginAction' (lacking capability Plugin) The current thread cannot create 'Player' (lacking capability WritePlayer)", "{lines:?}");
        assert!(lines[2].starts_with(&format!("write {}", refused("RunContext"))), "{lines:?}");
        assert!(lines[5].starts_with("threads") && !lines[5].contains("=true"), "{lines:?}");
        assert_eq!(lines[6], format!("source {}", refused("Source")), "{lines:?}");
    }
}

/// The attributes of the folder `VmLog` a harness printed at its end, one `Name=value` a line in name order (the vm_split tests)
fn vm_log(name: &str, harness: &str, game: &str, server: bool, extra: &[&str]) -> Vec<String> {
    let text = format!("{GAME_PUT}{game}");
    let children = [("GameServer.server.luau", text.as_str()), ("GameClient.client.luau", text.as_str())];
    harness_lines_with(name, harness, &children, server, extra).into_iter().filter(|line| line != "@done").collect()
}

/// What each vm_split test's game script starts with: its `RS`, `Log` and `put`, as the harness's
const GAME_PUT: &str = "local RS = game:GetService(\"ReplicatedStorage\") local Log = RS.VmLog local function put(Name, ...) local Parts = table.pack(...) for Index = 1, Parts.n do Parts[Index] = (string.gsub(tostring(Parts[Index]), \"^.-:%d+: \", \"\")) end Log:SetAttribute(Name, table.concat(Parts, \" \", 1, Parts.n)) end\n";

/// The Luau the vm_split tests share: a `VmLog` folder, `put(Name, ...)` (values as text, a position taken off an error) and
/// `finish()` (prints the folder's attributes in name order)
const VM_LOG: &str = r##"local RS = game:GetService("ReplicatedStorage")
local IS_SERVER = game:GetService("RunService"):IsServer()
local Log = Instance.new("Folder")
Log.Name = "VmLog"
Log.Parent = RS
local function put(Name, ...)
	local Parts = table.pack(...)
	for Index = 1, Parts.n do
		Parts[Index] = (string.gsub(tostring(Parts[Index]), "^.-:%d+: ", ""))
	end
	Log:SetAttribute(Name, table.concat(Parts, " ", 1, Parts.n))
end
local function finish()
	local Names = {}
	for Name, Value in Log:GetAttributes() do
		table.insert(Names, Name .. "=" .. tostring(Value))
	end
	table.sort(Names)
	for _, Line in Names do
		print(Line)
	end
	print("@done")
end
local function waitFor(Name)
	while not Log:GetAttribute(Name) do
		task.wait()
	end
end
-- (the game's script: the file vm_log mounts under the harness for this side, as a harness at identity 2 may not write Source)
local function startGame()
	local Game = script[if IS_SERVER then "GameServer" else "GameClient"]
	Game.Parent = if IS_SERVER then game:GetService("ServerScriptService") else game:GetService("ReplicatedFirst")
	return Game
end
"##;

/// Issue 77: in a play run `--identity 4` runs the harness in the DataModel's Studio VM, a game script in the game's (measured,
/// Roblox 0.747, a client and a server alike, three captures: tools/parity/probes/vm_split.luau): `_G` and `shared` are each
/// VM's, a function crosses as one that raises `Attempt to load a function from a different Lua VM`, and each VM loads its own copy
/// of a module (its chunk at its requirer's identity: 4 for the harness's), a failing one and one that yields too. Without the
/// option the harness is in the game's VM and shares all of it.
#[test]
fn identity_four_runs_the_harness_in_the_studio_vm() {
    let game_script = r##"put("GameSlow", require(RS.Slow).ByHere == true)
put("GlobalCall", pcall(function() return _G.FromHere() end))
put("GlobalRead", _G.HereValue, shared.HereShared)
put("HandedCall", pcall(function() return RS.Probe:Invoke()() end))
local Mine = require(RS.Shared)
put("SameTable", Mine.Marked == true)
Mine.ByGame = true
put("GameFail", pcall(require, RS.Fail))
_G.FromGame = function() return "called" end
_G.GameValue = "set by game"
shared.GameShared = "game shared"
local GameProbe = Instance.new("BindableFunction")
GameProbe.Name = "GameProbe"
GameProbe.OnInvoke = function() return function() return "called" end end
GameProbe.Parent = RS
Log:SetAttribute("Done", true)
"##;
    let harness = format!(
        "return function(Context)\n{VM_LOG}{}",
        r##"
	_G.FromHere = function() return "called" end
	_G.HereValue = "set here"
	shared.HereShared = "shared here"
	local Probe = Instance.new("BindableFunction")
	Probe.Name = "Probe"
	Probe.OnInvoke = function() return function() return "called" end end
	Probe.Parent = RS
	local Module = Instance.new("ModuleScript")
	Module.Name = "Shared"
	Context.StandIn(Module, 'local Log = game:GetService("ReplicatedStorage").VmLog local Loads = (Log:GetAttribute("Loads") or 0) + 1 Log:SetAttribute("Loads", Loads) Log:SetAttribute("ChunkIdentity4_" .. Loads, (pcall(function() Instance.new("Script").RunContext = Enum.RunContext.Client end))) return { Loads = Loads }')
	Module.Parent = RS
	local Fail = Instance.new("ModuleScript")
	Fail.Name = "Fail"
	Context.StandIn(Fail, 'local Log = game:GetService("ReplicatedStorage").VmLog Log:SetAttribute("FailLoads", (Log:GetAttribute("FailLoads") or 0) + 1) error("boom")')
	Fail.Parent = RS
	local Slow = Instance.new("ModuleScript")
	Slow.Name = "Slow"
	Context.StandIn(Slow, 'local Log = game:GetService("ReplicatedStorage").VmLog Log:SetAttribute("SlowLoads", (Log:GetAttribute("SlowLoads") or 0) + 1) task.wait(0.1) return {}')
	Slow.Parent = RS
	require(Module).Marked = true
	put("HereFail", pcall(require, Fail))
	task.spawn(function() require(Slow).ByHere = true end)
	startGame()
	waitFor("Done")
	put("GlobalCallBack", pcall(function() return _G.FromGame() end))
	put("GlobalReadBack", _G.GameValue, shared.GameShared)
	put("HandedCallBack", pcall(function() return RS.GameProbe:Invoke()() end))
	put("SameTableBack", require(RS.Shared).Marked == true, require(RS.Shared).ByGame == true)
	finish()
end
"##
    );
    let foreign = "false Attempt to load a function from a different Lua VM";
    let failed = "false Requested module experienced an error while loading";
    for server in [false, true] {
        let studio = vm_log("vm-modules-studio", &harness, game_script, server, &["--identity", "4"]);
        let expected: Vec<String> = [
            "ChunkIdentity4_1=true".to_string(),
            "ChunkIdentity4_2=false".into(),
            "Done=true".into(),
            "FailLoads=2".into(),
            format!("GameFail={failed}"),
            "GameSlow=false".into(),
            "GlobalCall=false attempt to call a nil value".into(),
            "GlobalCallBack=false attempt to call a nil value".into(),
            "GlobalRead=nil nil".into(),
            "GlobalReadBack=nil nil".into(),
            format!("HandedCall={foreign}"),
            format!("HandedCallBack={foreign}"),
            format!("HereFail={failed}"),
            "Loads=2".into(),
            "SameTable=false".into(),
            "SameTableBack=true false".into(),
            "SlowLoads=2".into(),
        ]
        .into();
        assert_eq!(studio, expected, "server {server}");
        let game = vm_log("vm-modules-game", &harness, game_script, server, &[]);
        let expected: Vec<String> = [
            "ChunkIdentity4_1=false".to_string(),
            "Done=true".into(),
            "FailLoads=1".into(),
            format!("GameFail={failed}"),
            "GameSlow=true".into(),
            "GlobalCall=true called".into(),
            "GlobalCallBack=true called".into(),
            "GlobalRead=set here shared here".into(),
            "GlobalReadBack=set by game game shared".into(),
            "HandedCall=true called".into(),
            "HandedCallBack=true called".into(),
            format!("HereFail={failed}"),
            "Loads=1".into(),
            "SameTable=true".into(),
            "SameTableBack=true true".into(),
            "SlowLoads=1".into(),
        ]
        .into();
        assert_eq!(game, expected, "server {server}");
    }
}

/// What crosses between the Studio VM, the game's and an Actor's (measured as above): a function sent through a BindableEvent
/// reaches a handler or a waiting thread of its own VM as it is and one of another VM as a function that raises, in a table too,
/// from an Actor's script too; an Invoke's arguments and results so too (each crossing a new function: not rawequal, read by
/// `debug.info` as a C function), a foreign function sent back is not the original, and a callback the harness set runs at its
/// identity whoever invokes it
#[test]
fn functions_cross_between_vms_as_functions_that_raise() {
    let game_script = r##"local Event = RS.Event
local Own = function() return "called" end
Event.Event:Connect(function(Tag, F, T)
	put("GameGot" .. Tag, type(F), rawequal(F, Own), pcall(F), pcall(T.f), pcall(T.inner.g))
end)
local F, T, F3 = RS.Probe:Invoke(Own, { f = Own })
put("Handed", type(F), rawequal(F, F3), rawequal(F, T.f), pcall(F), pcall(T.f), pcall(T.inner.g))
put("HandedInfo", debug.info(F, "sl"))
Event:Fire("FromGame", Own, { f = Own, inner = { g = Own } })
Event:Fire("Back", F, { f = F, inner = { g = F } })
Log:SetAttribute("GameReady", true)
"##;
    let harness = format!(
        "return function(Context)\n{VM_LOG}{}",
        r##"
	local Mine = function() return "called" end
	local Event = Instance.new("BindableEvent")
	Event.Name = "Event"
	Event.Parent = RS
	Event.Event:Connect(function(Tag, F, T)
		put("HereGot" .. Tag, type(F), rawequal(F, Mine), pcall(F), pcall(T.f), pcall(T.inner.g))
	end)
	task.spawn(function()
		local Tag, F, T = Event.Event:Wait()
		put("HereWaited" .. Tag, pcall(F), pcall(T.f))
	end)
	local Probe = Instance.new("BindableFunction")
	Probe.Name = "Probe"
	Probe.OnInvoke = function(Arg, T)
		put("InvokeArg", type(Arg), pcall(Arg), pcall(T.f))
		put("InvokeIdentity4", (pcall(function() Instance.new("Script").RunContext = Enum.RunContext.Client end)))
		task.wait()
		return Mine, { f = Mine, inner = { g = Mine } }, Mine
	end
	Probe.Parent = RS
	local Actor = Instance.new("Actor")
	local ActorScript = Instance.new("Script")
	if not IS_SERVER then
		ActorScript.RunContext = Enum.RunContext.Client
	end
	ActorScript.Source = 'local RS = game:GetService("ReplicatedStorage") while not RS.VmLog:GetAttribute("Go") do task.wait() end local function F() return "called" end RS.Event:Fire("FromActor", F, { f = F, inner = { g = F } })'
	ActorScript.Parent = Actor
	Actor.Parent = workspace
	startGame()
	waitFor("GameReady")
	Event:Fire("FromHere", Mine, { f = Mine, inner = { g = Mine } })
	Log:SetAttribute("Go", true)
	task.wait(0.2)
	finish()
end
"##
    );
    // (a call's results but the last argument's are its first: `pcall(F), pcall(T.f)` puts `false false <message>`)
    let foreign = "false Attempt to load a function from a different Lua VM";
    let thrice = format!("false false {foreign}");
    for server in [false, true] {
        let lines = vm_log("vm-crossing", &harness, game_script, server, &["--identity", "4"]);
        let expected: Vec<String> = [
            format!("GameGotBack=function false {thrice}"),
            format!("GameGotFromActor=function false {thrice}"),
            "GameGotFromGame=function true true true true called".into(),
            format!("GameGotFromHere=function false {thrice}"),
            "GameReady=true".into(),
            "Go=true".into(),
            format!("Handed=function false false {thrice}"),
            "HandedInfo=[C] -1".into(),
            format!("HereGotBack=function false {thrice}"),
            format!("HereGotFromActor=function false {thrice}"),
            format!("HereGotFromGame=function false {thrice}"),
            "HereGotFromHere=function true true true true called".into(),
            format!("HereWaitedFromGame=false {foreign}"),
            format!("InvokeArg=function false {foreign}"),
            "InvokeIdentity4=true".into(),
        ]
        .into();
        assert_eq!(lines, expected, "server {server}");
    }
}

/// Each VM draws its own math.random stream of the same generator and its own unseeded Random.new() sequence, both from the run's
/// seed (Context.SetRandomSeed restarts both), and every library table is frozen in each (measured as above: a job's reseed and
/// draws between two of a game script's draws in one frame leave the game's second as it was, and a job seeded as the game was
/// draws what it does; isfrozen, a write and rawset refused)
#[test]
fn each_vm_has_its_own_random_stream_and_frozen_libraries() {
    let game_script = r##"put("GameFirst", math.random(1, 1000000))
put("GameFrozen", table.isfrozen(math), pcall(function() math.random = nil end))
math.randomseed(42)
local C1, C2 = math.random(1, 1000000), math.random(1, 1000000)
math.randomseed(42)
local A1 = math.random(1, 1000000)
local Drawn, HereRandom = RS.Reseed:Invoke()
local A2 = math.random(1, 1000000)
math.randomseed(7)
for _ = 1, 10 do
	math.random()
end
put("Rng", A1 == C1, A2 == C2, Drawn == math.random(1, 1000000))
put("GameRandom", Random.new():NextInteger(1, 1000000) == HereRandom)
Log:SetAttribute("Done", true)
"##;
    let harness = format!(
        "return function(Context)\n{VM_LOG}{}",
        r##"
	local Reseed = Instance.new("BindableFunction")
	Reseed.Name = "Reseed"
	Reseed.OnInvoke = function()
		math.randomseed(7)
		for _ = 1, 10 do
			math.random()
		end
		return math.random(1, 1000000), Random.new():NextInteger(1, 1000000)
	end
	Reseed.Parent = RS
	put("HereFrozen", table.isfrozen(math), table.isfrozen(string), table.isfrozen(task), table.isfrozen(Random), table.isfrozen(Vector3), pcall(function() math.Mark = 1 end), pcall(rawset, table, "Mark", 1))
	Context.SetRandomSeed(5)
	local First = math.random(1, 1000000)
	startGame()
	waitFor("Done")
	put("SameFirst", tostring(Log:GetAttribute("GameFirst")) == tostring(First))
	finish()
end
"##
    );
    let frozen = "true true true true true false false attempt to modify a readonly table";
    for server in [false, true] {
        let lines = vm_log("vm-random-studio", &harness, game_script, server, &["--identity", "4"]);
        let expected: Vec<String> = [
            "Done=true".to_string(),
            "GameFirst=".into(),
            "GameFrozen=true false attempt to modify a readonly table".into(),
            "GameRandom=true".into(),
            format!("HereFrozen={frozen}"),
            "Rng=true true true".into(),
            "SameFirst=true".into(),
        ]
        .into();
        let lines: Vec<String> = lines.into_iter().map(|line| if line.starts_with("GameFirst=") { "GameFirst=".into() } else { line }).collect();
        assert_eq!(lines, expected, "server {server}");
        // (one VM: the harness's draws are the game's stream's)
        let lines = vm_log("vm-random-game", &harness, game_script, server, &[]);
        assert!(lines.contains(&"Rng=true false true".to_string()) && lines.contains(&"SameFirst=false".to_string()) && lines.contains(&format!("HereFrozen={frozen}")), "server {server}: {lines:?}");
    }
}

/// A Context.Secret's value reaches the run summary by no route a script has: print, warn, an uncaught error, JSONEncode, or a
/// census. Context.RevealSecret alone reads it.
#[test]
fn a_secrets_value_stays_out_of_the_run_summary() {
    let harness = r##"return function(Context)
	local S = Context.Secret("probe", "fake-root-value", "example.test"):AddPrefix("Bearer ")
	print(S)
	print({ S })
	warn(S)
	task.spawn(error, S)
	print(game:GetService("HttpService"):JSONEncode({ Token = S }))
	local Take = Context.Census()
	print(string.find(Take(), "fake-root-value", 1, true) == nil)
	print(Context.RevealSecret(S) == "Bearer fake-root-value")
	print("@done")
end
"##;
    let summary = harness_summary("secret-summary", harness, &[], true, &[]);
    assert!(!summary.contains("fake-root-value"), "{summary}");
    let summary: Json = serde_json::from_str(&summary).expect("one line of JSON");
    let lines: Vec<String> = summary["output"].as_array().expect("output").iter().map(|line| format!("{} {}", line["kind"].as_str().unwrap_or_default(), line["message"].as_str().unwrap_or_default())).collect();
    for wanted in ["print Bearer Secret(probe)", "warn Bearer Secret(probe)", "error Error occurred, no output from Luau.", "print {\"Token\":null}", "print true", "print @done"] {
        assert!(lines.iter().any(|line| line == wanted), "{wanted}: {lines:?}");
    }
}

/// Context.Replace(Target, Method, Handler) runs the handler for every call of the method on Target: a `:` call, the key with its
/// first letter lower-cased, the value read while replaced and called later or through pcall, from a module the harness requires and
/// from a game script. Each call's entry in Spy.Calls holds its argument count, trailing nils too, in `n`. The handler runs on the
/// caller's thread and yields, and the error it raises reaches the caller as it was raised. A second replacement takes over (a value
/// read under the first calls it) and the first spy stops recording. Restore puts back the engine's method, for the value read while replaced too: GetSecret answers as it did before any replacement, and a
/// method of the engine's own (GetPredictionStatus) answers as it did. An inline Instance method is replaced on its instance alone. A target
/// that is no Instance, a method its class lacks, and a handler that is no function raise.
#[test]
fn a_harness_replaces_one_instances_method() {
    let harness = r##"return function(Context)
	local Http = game:GetService("HttpService")
	local function Answer(...)
		local Ok, Result = pcall(...)
		return `{Ok} {Result}`
	end
	local Engine = Answer(Http.GetSecret, Http, "z")
	local Spy = Context.Replace(Http, "GetSecret", function(Self, Name)
		local Waited = task.wait(0.05)
		return `{Name} {Self == Http} {Waited > 0}`
	end)
	print("colon", Http:GetSecret("a", nil))
	print("lower", Http:getSecret("b"))
	local Read = Http.GetSecret
	print("value", Read(Http, "c", nil))
	print("pcall", pcall(Http.GetSecret, Http, "d"))
	print("module", require(script.Module)("e"))
	script.GameServer.Parent = game:GetService("ServerScriptService")
	task.wait(0.2)
	local Names = {}
	for _, Call in Spy.Calls do
		table.insert(Names, Call[1])
	end
	print("calls", table.concat(Names, " "), #Spy.Calls[1], Spy.Calls[1].n, Spy.Calls[2].n, Spy.Calls[3].n)
	local Thrown = {}
	local Second = Context.Replace(Http, "GetSecret", function()
		error(Thrown)
	end)
	print("thrown", select(2, pcall(function() return Http:GetSecret("x") end)) == Thrown, select(2, pcall(Read, Http, "y")) == Thrown, #Spy.Calls, #Second.Calls)
	Second:Restore()
	print("restored", Answer(function() return Http:GetSecret("z") end) == Engine, Answer(Read, Http, "z") == Engine, Read ~= Http.GetSecret, #Second.Calls)
	local Run = game:GetService("RunService")
	local Status = Context.Replace(Run, "GetPredictionStatus", function(_, Target) return "handled " .. Target.Name end)
	local Replaced = Run.GetPredictionStatus
	print("stand-in", Run:GetPredictionStatus(workspace), Replaced(Run, workspace), #Status.Calls)
	Status:Restore()
	print("stand-in restored", Run:GetPredictionStatus(workspace), Replaced(Run, workspace))
	local A, B = Instance.new("Folder"), Instance.new("Folder")
	Instance.new("Folder", A).Name = "Kid"
	Instance.new("Folder", B).Name = "Kid"
	Context.Replace(A, "FindFirstChild", function(_, Name) return "handled " .. Name end)
	print("inline", A:FindFirstChild("Kid"), B:FindFirstChild("Kid"), A.FindFirstChild(B, "Kid"), A.Name, A:IsA("Folder"))
	print("bad", pcall(Context.Replace, "x", "GetSecret"))
	print("bad", pcall(Context.Replace, Http, "Nope"))
	print("bad", pcall(Context.Replace, Http, "HttpEnabled"))
	print("bad", pcall(Context.Replace, Http, "GetSecret", 5))
end
"##;
    let module = "return function(Name) return game:GetService(\"HttpService\"):GetSecret(Name) end";
    let game = "print(\"game\", game:GetService(\"HttpService\"):GetSecret(\"g\"))";
    let lines = harness_lines_with("replace", harness, &[("Module.luau", module), ("GameServer.server.luau", game)], true, &[]);
    assert_eq!(
        lines,
        [
            "colon a true true",
            "lower b true true",
            "value c true true",
            "pcall true d true true",
            "module e true true",
            "game g true true",
            "calls a b c d e g 1 2 1 2",
            "thrown true true 6 2",
            "restored true true true 2",
            "stand-in handled Workspace handled Workspace 2",
            "stand-in restored Enum.PredictionStatus.Authoritative Enum.PredictionStatus.Authoritative",
            "inline handled Kid Kid Kid Folder true",
            "bad false Context.Replace: an Instance expected, got string",
            "bad false Context.Replace: HttpService has no method Nope",
            "bad false Context.Replace: HttpService has no method HttpEnabled",
            "bad false Context.Replace: a function or nil expected for the handler, got number",
        ],
        "{lines:?}"
    );
}

/// Context.Replace(Target, Method) with no handler spies on the method: LogService:Warn still warns, through a `:` call and through
/// its value, and Spy.Calls holds each call's arguments after self, the context table as the same table. Restore stops the recording.
#[test]
fn a_harness_spies_on_a_method_without_replacing_it() {
    let harness = r##"return function(Context)
	local Log = game:GetService("LogService")
	local Warned = {}
	Log.MessageOut:Connect(function(Message, Kind)
		if Kind == Enum.MessageType.MessageWarning then
			table.insert(Warned, Message)
		end
	end)
	local Spy = Context.Replace(Log, "Warn")
	local Fields = { name = "probe" }
	Log:Warn("refreshed {name}", Fields)
	local Warn = Log.Warn
	Warn(Log, "read {name}", Fields)
	Spy:Restore()
	Log:Warn("restored {name}", Fields)
	task.wait(0.1)
	print("calls", #Spy.Calls, Spy.Calls[1][1], Spy.Calls[1][2] == Fields, Spy.Calls[2][1], Spy.Calls[2][2] == Fields, Log.Warn ~= Warn)
	print("warned", table.concat(Warned, ", "))
end
"##;
    let lines = harness_lines("spy", harness, true, &[]);
    assert_eq!(lines, ["calls 2 refreshed {name} true read {name} true true", "warned refreshed probe, read probe, restored probe"], "{lines:?}");
}

/// A replacement covers the method's deprecated names (`findFirstChild`, `getChildren`, `children`, the DataModel's `service`, a
/// BodyPosition's `lastForce` while physics runs), called or read, whichever name Replace was given. An earlier spy's Restore leaves a later
/// replacement of the method in place.
#[test]
fn a_replacement_covers_deprecated_names_and_an_earlier_spys_restore_keeps_a_later_one() {
    let harness = r##"return function(Context)
	local A = Instance.new("Folder")
	Instance.new("Folder", A).Name = "Kid"
	local Find = Context.Replace(A, "FindFirstChild", function(_, Name) return "handled " .. Name end)
	print("alias", A:findFirstChild("Kid"), A.findFirstChild(A, "Kid"), #Find.Calls)
	local Children = Context.Replace(A, "children", function() return "handled" end)
	print("children", A:GetChildren(), A:getChildren(), A:children(), A.GetChildren(A), #Children.Calls)
	Find:Restore()
	Children:Restore()
	print("restored", A:findFirstChild("Kid").Name, #A:children())
	local Get = Context.Replace(game, "GetService", function(_, Name) return "handled " .. Name end)
	print("service", game:service("Players"), game.service(game, "Players"), #Get.Calls)
	Get:Restore()
	local Service = Context.Replace(game, "service", function(_, Name) return "handled " .. Name end)
	print("GetService", game:GetService("Players"), game.GetService(game, "Players"), #Service.Calls)
	Service:Restore()
	local Body = Instance.new("BodyPosition")
	local Force = Context.Replace(Body, "GetLastForce", function() return "handled" end)
	print("lastForce", Body:lastForce(), Body.lastForce(Body), #Force.Calls)
	Force:Restore()
	local Last = Context.Replace(Body, "lastForce", function() return "handled" end)
	print("GetLastForce", Body:GetLastForce(), #Last.Calls)
	Last:Restore()
	print("restored", game:service("Players") == game:GetService("Players"), Body:lastForce(), Body:GetLastForce())
	local First = Context.Replace(A, "FindFirstChild", function() return "first" end)
	local Second = Context.Replace(A, "FindFirstChild", function() return "second" end)
	First:Restore()
	print("after first", A:FindFirstChild("Kid"), #Second.Calls)
	Second:Restore()
	local Third = Context.Replace(A, "FindFirstChild", function() return "third" end)
	Second:Restore()
	print("after second", A:FindFirstChild("Kid"))
	Third:Restore()
end
"##;
    let lines = harness_lines("replace-names", harness, true, &["--physics", "on"]);
    assert_eq!(
        lines,
        [
            "alias handled Kid handled Kid 2",
            "children handled handled handled handled 4",
            "restored Kid 1",
            "service handled Players handled Players 2",
            "GetService handled Players handled Players 2",
            "lastForce handled handled 2",
            "GetLastForce handled 1",
            "restored true 0, 0, 0 0, 0, 0",
            "after first second 1",
            "after second third",
        ],
        "{lines:?}"
    );
}

/// At `--identity 4` a play run's harness runs in the Studio VM, and Context.Replace raises there: its handler would run on the
/// calling game thread, where game code could reach it.
#[test]
fn a_studio_harness_cannot_replace_a_method() {
    let harness = r##"return function(Context)
	print("replace", pcall(Context.Replace, game:GetService("HttpService"), "GetSecret", function() end))
end
"##;
    let lines = harness_lines("vm-replace", harness, true, &["--identity", "4"]);
    assert_eq!(lines, ["replace false Context.Replace: refused while the harness runs in the Studio VM (a play run at --identity 4 or 5)"], "{lines:?}");
}

/// Context.OnRequest's handler set by a harness in the Studio VM runs in its own VM at identity 4 when a game script's request asks
/// it, the request waiting for it (a yield) and failing with the string it returns; the game's code keeps its own `_G`
#[test]
fn a_studio_harness_answers_the_games_requests_in_its_own_context() {
    let harness = r##"return function(Context)
	_G.HarnessMark = "studio"
	Context.OnRequest(function(Request)
		local Identity4 = pcall(function() Instance.new("Script").RunContext = Enum.RunContext.Client end)
		print("handler", Request.Method, Request.Key, Identity4, _G.HarnessMark)
		task.wait(0.2)
		if Request.Key == "bad" then
			return "denied"
		end
		return nil
	end)
	local Game = Instance.new("Script")
	Game.Source = [[
local Store = game:GetService("DataStoreService"):GetDataStore("S")
local Started = os.clock()
print("get", pcall(Store.GetAsync, Store, "k"))
print("waited", os.clock() - Started >= 0.2)
print("bad", pcall(Store.GetAsync, Store, "bad"))
print("mark", _G.HarnessMark)
print("@done")
]]
	Game.Parent = game:GetService("ServerScriptService")
	task.wait(2)
end
"##;
    let lines = harness_lines("vm-requests", harness, true, &["--identity", "4"]);
    assert_eq!(lines, ["handler GetAsync k true studio", "get true nil", "waited true", "handler GetAsync bad true studio", "bad false denied", "mark nil", "@done"], "{lines:?}");
}

/// `--http-enabled true` turns on HttpService.HttpEnabled, so RequestAsync reaches Context.OnRequest. Without it, or with
/// `--http-enabled false` over a place snapshot or a Rojo project that saved it on, the request is refused before the handler
/// is asked
#[test]
fn http_enabled_flag_lets_requests_reach_the_harness() {
    let harness = r##"return function(Context)
	local Http = game:GetService("HttpService")
	Context.OnRequest(function(Request)
		print("asked", Request.HttpMethod, Request.Url)
		return { Body = "answered" }
	end)
	print(Http.HttpEnabled, pcall(function()
		return Http:RequestAsync({ Url = "https://example.test/v1", Method = "GET" }).Body
	end))
end
"##;
    let snapshot = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests/data/http-enabled.rbxlx").to_string_lossy().into_owned();
    let projects = crate::test_temp::Temp::new("http-enabled-rojo");
    let project = |on: bool| {
        let file = projects.join(format!("{on}.project.json"));
        std::fs::write(&file, format!(r#"{{"name":"g","tree":{{"$className":"DataModel","HttpService":{{"$properties":{{"HttpEnabled":{on}}}}}}}}}"#)).unwrap();
        file.to_string_lossy().into_owned()
    };
    let (rojo_on, rojo_off) = (project(true), project(false));
    let refused = ["false false Http requests are not enabled. Enable via game settings"];
    let answered = ["asked GET https://example.test/v1", "true true answered"];
    for (extra, expected) in [
        (&[][..], &refused[..]),
        (&["--http-enabled", "true"], &answered),
        (&["--snapshot", &snapshot], &answered),
        (&["--snapshot", &snapshot, "--http-enabled", "false"], &refused),
        (&["--roots", "", "--rojo", &rojo_on], &answered),
        (&["--roots", "", "--rojo", &rojo_on, "--http-enabled", "false"], &refused),
        (&["--roots", "", "--rojo", &rojo_off, "--http-enabled", "true"], &answered),
    ] {
        assert_eq!(harness_lines("http-enabled", harness, true, extra), expected, "{extra:?}");
    }
}

/// In a loopback run `--identity 4` puts each side's harness in that side's Studio VM: a game script on either side keeps its own
/// `_G` and its own copy of a module the harness required
#[test]
fn each_loopback_side_has_a_studio_vm_of_its_own() {
    let harness = r##"local function side(Name)
	return function(Context)
		local RS = game:GetService("ReplicatedStorage")
		_G.Mark = Name
		local Module = Instance.new("ModuleScript")
		Module.Name = "Shared" .. Name
		Module.Source = "return {}"
		Module.Parent = RS
		require(Module).Marked = true
		local Game = Instance.new(if Name == "Server" then "Script" else "LocalScript")
		Game.Source = 'print("' .. Name .. '", _G.Mark, require(game:GetService("ReplicatedStorage").Shared' .. Name .. ').Marked)'
		Game.Parent = if Name == "Server" then game:GetService("ServerScriptService") else game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
		task.wait(0.5)
		print(Name .. " own", _G.Mark, require(Module).Marked)
	end
end
return { Server = side("Server"), Client = side("Client") }
"##;
    let mut lines = harness_lines("vm-loopback", harness, false, &["--run-context", "loopback", "--identity", "4"]);
    lines.sort();
    assert_eq!(lines, ["Client nil nil", "Client own Client true", "Server nil nil", "Server own Server true"], "{lines:?}");
}

/// Issue 78: `--identity 5` runs the harness as a plugin's code in a play run (measured in a Studio 0.748 playtest, a local plugin in
/// its server and client, two playtests: tools/parity/probes/plugin_services.luau, script_editor.luau, vm_split.luau): it holds a
/// plugin's capabilities (Plugin and PluginOrOpenCloud, not LocalUser), gets CoreGui, StudioService and ScriptEditorService (the
/// DataModel holds the last two for it from the start), edits a module no editor has open and requires the new text, and the modules
/// it requires get the services at their top level, a nested one too. The callback runs as its caller (identity and VM). A game script
/// it starts afterwards gets nil for each service by every route, its own `_G`, and the edited module's new text.
#[test]
fn identity_five_runs_the_harness_as_plugin_code() {
    let harness = r##"return function(Context)
	local RS = game:GetService("ReplicatedStorage")
	local IS_SERVER = game:GetService("RunService"):IsServer()
	local function try(F) local Ok, Problem = pcall(F) return if Ok then "ok" else (string.gsub(tostring(Problem), "^.-:%d+: ", "")) end
	print("held", typeof(game:FindService("StudioService")), typeof(game:FindFirstChild("ScriptEditorService")), typeof(game:FindFirstChildOfClass("CoreGui")))
	local SES = game:GetService("ScriptEditorService")
	print("services", typeof(SES), typeof(game:GetService("CoreGui")), typeof(game:GetService("StudioService")))
	print("caps", try(function() Instance.new("PluginAction") end), try(function() Instance.new("DebuggerWatch") end))
	print("settings", typeof(settings()), typeof(settings():GetService("RenderSettings")))
	local Main = Instance.new("ModuleScript")
	Main.Name = "PluginMain"
	Main.Source = "return 1"
	Main.Parent = RS
	SES:UpdateSourceAsync(Main, function(Old) return "return 7" end)
	print("edited", require(Main), Main.Source, SES:GetEditorSource(Main))
	local Lib = Instance.new("ModuleScript")
	Lib.Name = "Lib"
	Lib.Source = 'local Inner = require(script.Inner) return { top = typeof(game:GetService("ScriptEditorService")), inner = Inner }'
	local Inner = Instance.new("ModuleScript")
	Inner.Name = "Inner"
	Inner.Source = 'return typeof(game:GetService("CoreGui"))'
	Inner.Parent = Lib
	Lib.Parent = RS
	local Got = require(Lib)
	print("modules", Got.top, Got.inner)
	_G.PluginMark = "plugin"
	SES:UpdateSourceAsync(Main, function() print("callback", try(function() Instance.new("PluginAction") end), _G.PluginMark) return nil end)
	local Game = Instance.new(if IS_SERVER then "Script" else "LocalScript")
	Game.Source = [[
print("game", game:GetService("ScriptEditorService"), game:FindService("CoreGui"), game:FindFirstChild("StudioService"), game:FindFirstChildOfClass("ScriptEditorService"), _G.PluginMark)
local Listed = 0
for _, Child in game:GetChildren() do
	if Child.ClassName == "ScriptEditorService" or Child.ClassName == "CoreGui" or Child.ClassName == "StudioService" then
		Listed += 1
	end
end
print("game listed", Listed, pcall(function() return game.StudioService end))
print("game requires", require(game:GetService("ReplicatedStorage").PluginMain))
print("game settings", pcall(settings))
]]
	Game.Parent = if IS_SERVER then game:GetService("ServerScriptService") else game:GetService("ReplicatedFirst")
	task.wait(0.2)
end
"##;
    for server in [false, true] {
        let lines = harness_lines("plugin-identity", harness, server, &["--identity", "5"]);
        assert_eq!(
            lines,
            [
                "held Instance Instance Instance",
                "services Instance Instance Instance",
                "caps ok The current thread cannot create 'DebuggerWatch' (lacking capability LocalUser)",
                "settings Instance Instance",
                "edited 7 return 7 return 7",
                "modules Instance Instance",
                "callback ok plugin",
                "game nil nil nil nil nil",
                "game listed 0 true nil",
                "game requires 7",
                "game settings false The current thread cannot call 'settings' (lacking capability Plugin)",
            ],
            "server {server}"
        );
    }
    // (a game script's identity 2: none of the three)
    let lines = harness_lines("plugin-identity-game", "return function() print(game:GetService('ScriptEditorService'), game:GetService('StudioService'), game:GetService('CoreGui')) end", false, &[]);
    assert_eq!(lines, ["nil nil nil"]);
}

/// Which of the services a game script gets nil for Studio's own code gets, by its identity and side (measured: identity 4 on
/// Roblox 0.747, 5 in a Studio 0.748 playtest; services/studio_view.rs SEEN), and which the DataModel holds for it from the start
/// (CoreGui at both; StudioService and ScriptEditorService at 5, and at 4 in a Studio 0.751 play test, though not outside Studio).
/// LuaWebService and RemoteDebuggerServer are every script's in a Studio play test (unmodified Studio 0.751,
/// identity 2: tools/parity/probes/service_access.luau)
#[test]
fn studio_code_gets_the_services_of_its_identity() {
    let harness = r##"return function(Context)
	local Held = {}
	for _, Name in { "CoreGui", "StudioService", "ScriptEditorService" } do
		table.insert(Held, typeof(game:FindService(Name)))
	end
	local Got = {}
	for _, Name in { "VersionControlService", "SpawnerService", "LuaWebService", "RemoteDebuggerServer", "AccountService" } do
		table.insert(Got, typeof(game:GetService(Name)))
	end
	print(table.concat(Held, " ") .. " | " .. table.concat(Got, " "))
end
"##;
    let answers = |identity: &str, server: bool| harness_lines(&format!("studio-services-{identity}"), harness, server, &["--identity", identity]);
    assert_eq!(answers("4", false), ["Instance Instance Instance | Instance nil Instance Instance nil"]);
    assert_eq!(answers("4", true), ["Instance Instance Instance | Instance Instance Instance Instance nil"]);
    let live = |server: bool| harness_lines("studio-services-live", harness, server, &["--identity", "4", "--studio", "false"]);
    assert_eq!(live(false), ["Instance nil nil | Instance nil nil nil nil"]);
    assert_eq!(live(true), ["Instance nil nil | Instance Instance nil nil nil"]);
    assert_eq!(answers("5", false), ["Instance Instance Instance | nil nil Instance Instance nil"]);
    assert_eq!(answers("5", true), ["Instance Instance Instance | nil Instance Instance Instance nil"]);
    assert_eq!(answers("2", false), ["nil nil nil | nil nil Instance Instance nil"]);
    assert_eq!(answers("2", true), ["nil nil nil | nil nil Instance Instance nil"]);
}

/// An edit run's code is a plugin's unless the command line gives `--identity 2`, which makes it a game script's (its capabilities
/// and the services a game script gets), with the edit run's clocks and RunService answers; `--identity 4` is the command bar's
/// (LocalUser too), `5` a plugin's as the default
#[test]
fn an_explicit_identity_two_makes_an_edit_runs_code_a_game_scripts() {
    let harness = r##"return function(Context)
	local function try(F) local Ok, Problem = pcall(F) return if Ok then "ok" else (string.gsub(tostring(Problem), "^.-:%d+: ", "")) end
	print(try(function() Instance.new("PluginAction") end), try(function() Instance.new("DebuggerWatch") end), try(settings), typeof(game:GetService("CoreGui")), game:GetService("RunService"):IsRunning())
end
"##;
    let edit = |extra: &[&str]| {
        let mut args = vec!["--mode", "edit", "--run-context", "edit"];
        args.extend_from_slice(extra);
        harness_lines(&format!("edit-identity-{}", extra.join("")), harness, false, &args)
    };
    let plugin = "ok The current thread cannot create 'DebuggerWatch' (lacking capability LocalUser) ok Instance false";
    assert_eq!(edit(&[]), [plugin]);
    assert_eq!(edit(&["--identity", "5"]), [plugin]);
    assert_eq!(edit(&["--identity", "4"]), ["ok ok ok Instance false"]);
    assert_eq!(
        edit(&["--identity", "2"]),
        ["The current thread cannot create 'PluginAction' (lacking capability Plugin) The current thread cannot create 'DebuggerWatch' (lacking capability LocalUser) The current thread cannot call 'settings' (lacking capability Plugin) nil false"]
    );
}

/// printidentity prints the calling thread's identity (measured: Roblox 0.747 at 4 and 2, a Studio 0.748 playtest's local plugin
/// at 5, in edit too: tools/parity/probes/print_identity.luau): the harness's threads, what they spawn and the modules they require at
/// its identity, a game script it starts at 2, a plugin's line followed by "Current asset id is -2"; an edit run's code at a plugin's
/// 5, at 2 when the command line gives `--identity 2`; the prefix the last argument's text, "(null)" for one that is neither a string
/// nor a number
#[test]
fn printidentity_prints_the_calling_threads_identity() {
    let harness = r##"return function(Context)
	printidentity()
	printidentity("root")
	task.spawn(function() printidentity("spawn") end)
	printidentity("a", 7)
	printidentity({})
	local Module = Instance.new("ModuleScript")
	Context.StandIn(Module, 'printidentity("chunk") return 1')
	require(Module)
	-- (a game script it starts, where it may write Source: at 4 and 5)
	local Game = Instance.new(if game:GetService("RunService"):IsServer() then "Script" else "LocalScript")
	if game:GetService("RunService"):IsRunning() and pcall(function() Game.Source = 'printidentity("game")' end) then
		Game.Parent = if game:GetService("RunService"):IsServer() then game:GetService("ServerScriptService") else game:GetService("ReplicatedFirst")
		task.wait(0.1)
	end
end
"##;
    let run = |args: &[&str]| harness_lines(&format!("printidentity-{}", args.join("")), harness, false, args);
    let lines = |identity: &str, game: bool| {
        let plugin = identity == "5";
        let mut lines = Vec::new();
        for prefix in ["Current identity is", "root", "spawn", "7", "(null)", "chunk"] {
            lines.push(format!("{prefix} {identity}"));
            if plugin {
                lines.push("Current asset id is -2".to_string());
            }
        }
        if game {
            lines.push("game 2".to_string());
        }
        lines
    };
    assert_eq!(run(&[]), lines("2", false));
    assert_eq!(run(&["--identity", "4"]), lines("4", true));
    assert_eq!(run(&["--identity", "5"]), lines("5", true));
    assert_eq!(run(&["--mode", "edit", "--run-context", "edit"]), lines("5", false));
    assert_eq!(run(&["--mode", "edit", "--run-context", "edit", "--identity", "2"]), lines("2", false));
    assert_eq!(run(&["--mode", "edit", "--run-context", "edit", "--identity", "4"]), lines("4", false));
}

/// In a loopback run `--identity 5` makes each side's harness a plugin's code on that side
#[test]
fn each_loopback_side_runs_plugin_code() {
    let harness = r##"local function side(Name)
	return function(Context)
		local SES = game:GetService("ScriptEditorService")
		local Module = Instance.new("ModuleScript")
		Module.Source = "return 1"
		SES:UpdateSourceAsync(Module, function() return "return '" .. Name .. "'" end)
		print(Name, typeof(SES), require(Module))
	end
end
return { Server = side("Server"), Client = side("Client") }
"##;
    let mut lines = harness_lines("plugin-loopback", harness, false, &["--run-context", "loopback", "--identity", "5"]);
    lines.sort();
    assert_eq!(lines, ["Client Instance Client", "Server Instance Server"], "{lines:?}");
}

#[test]
fn reduce_motion_falls_back_on_subnormal_slopes() {
    let mut c0 = [0.0f64; 12];
    let mut c1 = [0.0f64; 12];
    let mut c2 = [0.0f64; 12];
    c0[3] = 0.0;
    c1[3] = 1e-6;
    c2[3] = -0.000265333600000021;
    let keys = vec![
        super::MotionKey { at: 0.0, cframe: c0 },
        super::MotionKey { at: 1.2749999999999999e308, cframe: c1 },
        super::MotionKey { at: 1.7e308, cframe: c2 },
    ];
    let reduced = super::reduce_motion(keys);
    assert_eq!(reduced.len(), 3, "subnormal cone slope must fall back to exact residual test and keep middle key");
}

/// Styled GUI is recorded as a client draws it: a styled Frame's BackgroundTransparency is its styled value (the file's and each
/// change's), and the pseudo-instances its rules make (`#Panel::UICorner`, `::UIStroke`) are copies of their class under its copy,
/// their values followed and parented out once no rule makes them.
#[test]
fn styled_gui_is_recorded_as_a_client_draws_it() {
    let (playback, _, scene, _) = record(
        r##"
        local PlayerGui = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        local Gui = Instance.new("ScreenGui")
        Gui.Name = "Hud"
        local Sheet = Instance.new("StyleSheet")
        Sheet.Parent = Gui
        local Rule = Instance.new("StyleRule")
        Rule.Selector = "#Panel"
        Rule:SetProperty("BackgroundTransparency", 0.25)
        Rule.Parent = Sheet
        local Corner = Instance.new("StyleRule")
        Corner.Selector = "#Panel::UICorner"
        Corner:SetProperty("CornerRadius", UDim.new(0, 9))
        Corner.Parent = Sheet
        local Stroke = Instance.new("StyleRule")
        Stroke.Selector = "#Panel::UIStroke"
        Stroke:SetProperty("Thickness", 3)
        Stroke.Parent = Sheet
        local Link = Instance.new("StyleLink")
        Link.StyleSheet = Sheet
        Link.Parent = Gui
        local Panel = Instance.new("Frame")
        Panel.Name = "Panel"
        Panel.Parent = Gui
        Gui.Parent = PlayerGui
        task.delay(0.1, function()
            Rule:SetProperty("BackgroundTransparency", 0.75)
            Stroke:SetProperty("Thickness", 5)
        end)
        task.delay(0.2, function()
            Stroke.Selector = "#Nope::UIStroke"
        end)
        "##,
        20,
    );
    let target = "PlayerGui.Hud.Panel";
    let transparency: Vec<f64> = find(&playback["actions"], |a| a["target"] == target && a["set"]["BackgroundTransparency"].is_number())
        .iter()
        .map(|a| a["set"]["BackgroundTransparency"].as_f64().unwrap())
        .collect();
    assert_eq!(transparency, [0.25, 0.75], "the styled values, not the own 0: {playback}");
    let corner = instance(&scene, &["PlayerGui", "Hud", "Panel", "UICorner"]);
    assert_eq!(corner.class, "UICorner");
    for property in ["TopLeftRadius", "TopRightRadius", "BottomRightRadius", "BottomLeftRadius"] {
        assert!(
            matches!(corner.properties.get(&rbx_dom_weak::ustr(property)), Some(Variant::UDim(radius)) if radius.offset == 9),
            "{property}: {:?}",
            corner.properties
        );
    }
    let stroke = instance(&scene, &["PlayerGui", "Hud", "Panel", "UIStroke"]);
    assert!(matches!(stroke.properties.get(&rbx_dom_weak::ustr("Thickness")), Some(Variant::Float32(thickness)) if *thickness == 3.0), "{:?}", stroke.properties);
    let thickness = find(&playback["actions"], |a| a["target"] == "PlayerGui.Hud.Panel.UIStroke" && a["set"]["Thickness"].is_number());
    assert!(thickness.iter().any(|a| a["set"]["Thickness"].as_f64() == Some(5.0)), "{playback}");
    let parents = parents(&playback, "PlayerGui.Hud.Panel.UIStroke");
    assert!(parents.last().is_some_and(|(at, parent)| parent.is_empty() && (at - 0.2).abs() < 0.04), "parented out once no rule makes it: {parents:?}");
    // (no copy of the Panel's own UICorner: it has none)
    assert_eq!(instance(&scene, &["PlayerGui", "Hud", "Panel"]).children().len(), 2);
}

/// A walk keeps the subtrees of the Workspace whose shape did not change since the last walk, and records what listing everything
/// records: a large static map, and inside and around it parts added and destroyed, a model moved to another folder and back, a
/// subtree taken out and put back, a model built while out of the world and put in, a camera with a part under it, a subtree
/// emptied, a part moved out. Every walk is held to the walk of everything as it goes (record/mod.rs check_walk).
#[test]
fn kept_subtrees_record_what_listing_everything_records() {
    let source = r#"
        local Map = Instance.new("Folder")
        Map.Name = "Map"
        for M = 1, 4 do
            local Model = Instance.new("Model")
            Model.Name = "M" .. M
            for P = 1, 40 do
                local Part = Instance.new("Part")
                Part.Name = "P" .. P
                Part.Anchored = true
                Part.CFrame = CFrame.new(M * 10, P, 0)
                Part.Parent = Model
            end
            Model.Parent = Map
        end
        Map.Parent = workspace
        local Other = Instance.new("Folder")
        Other.Name = "Other"
        Other.Parent = workspace
        local Out, Built
        local Frame = 0
        game:GetService("RunService").Heartbeat:Connect(function()
            Frame += 1
            if Frame == 3 then
                local Part = Instance.new("Part")
                Part.Name = "New"
                Part.Parent = Map.M1
            elseif Frame == 5 then
                Map.M2.P3:Destroy()
            elseif Frame == 7 then
                Map.M3.Parent = Other
            elseif Frame == 9 then
                Out = Map.M4
                Out.Parent = nil
            elseif Frame == 11 then
                Built = Instance.new("Model")
                Built.Name = "Built"
                for P = 1, 40 do
                    local Part = Instance.new("Part")
                    Part.Name = "B" .. P
                    Part.Parent = Built
                end
            elseif Frame == 13 then
                Out.Parent = Map
                Built.Parent = Map.M1
            elseif Frame == 15 then
                local Camera = Instance.new("Camera")
                Camera.Parent = Map.M2
                local Part = Instance.new("Part")
                Part.Name = "Seen"
                Part.Parent = Camera
            elseif Frame == 17 then
                Other.M3.P5.Parent = Map.M1
                Other.M3.Parent = Map
            elseif Frame == 19 then
                Map.M1.Built:ClearAllChildren()
            elseif Frame == 21 then
                Map.M2.P7.Transparency = 0.5
                Map.M2.P8.Parent = Other
            elseif Frame == 23 then
                local Part = Instance.new("Part")
                Part.Name = "Late"
                Part.Parent = Other
            end
        end)
    "#;
    let options = || Options { mode: "play".into(), ..Options::default() };
    WHOLE_WALKS.with(|whole| whole.set(true));
    let (whole_playback, _, _, _, whole_scene) = record_prepared(options(), source, 26, false, &|_| {});
    assert_eq!(KEPT_WALKS.with(std::cell::Cell::get), 0);
    let (playback, _, _, _, scene) = record_prepared(options(), source, 26, false, &|_| {});
    assert!(KEPT_WALKS.with(std::cell::Cell::get) >= 5, "subtrees were kept: {}", KEPT_WALKS.with(std::cell::Cell::get));
    assert_eq!(playback, whole_playback);
    assert_eq!(scene, whole_scene);
}

/// An Adornee written does not make a walk list the whole Workspace again (a lobby's 16,000 instances at every walk while the
/// game moved a GUI's Adornee): only the PlayerGui's world GUIs are drawn at their Adornee, and every walk lists those anew. Each
/// frame here writes a PlayerGui SurfaceGui's Adornee to another part of a kept map, a BillboardGui's and a world Highlight's
/// now and then, and adds a part: what listing everything records. R_ENGINE_RECORD_WALK_INCREMENTAL=0 lists everything after
/// an Adornee write, as before.
#[test]
fn kept_subtrees_after_adornee_writes_record_what_listing_everything_records() {
    let source = r##"
        local PlayerGui = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        local Map = Instance.new("Folder")
        Map.Name = "Map"
        for M = 1, 4 do
            local Model = Instance.new("Model")
            Model.Name = "M" .. M
            for P = 1, 40 do
                local Part = Instance.new("Part")
                Part.Name = "P" .. P
                Part.Anchored = true
                Part.CFrame = CFrame.new(M * 10, P, 0)
                Part.Parent = Model
            end
            Model.Parent = Map
        end
        local Glow = Instance.new("Highlight")
        Glow.Name = "Glow"
        Glow.Parent = Map.M4
        Map.Parent = workspace
        local Holder = Instance.new("ScreenGui")
        Holder.Name = "Holder"
        local Board = Instance.new("SurfaceGui")
        Board.Name = "Board"
        local Text = Instance.new("TextLabel")
        Text.Name = "Text"
        Text.Parent = Board
        Board.Parent = Holder
        local Tag = Instance.new("BillboardGui")
        Tag.Name = "Tag"
        Tag.Parent = Holder
        Holder.Parent = PlayerGui
        local Frame = 0
        game:GetService("RunService").Heartbeat:Connect(function()
            Frame += 1
            Board.Adornee = Map["M" .. (Frame % 4 + 1)]["P" .. Frame]
            if Frame % 3 == 0 then
                Tag.Adornee = if Frame % 6 == 0 then Map.M2.P9 else nil
                Glow.Adornee = Map.M1["P" .. Frame]
            end
            if Frame == 12 then
                Map.M1["P" .. Frame]:Destroy()
            end
            local Part = Instance.new("Part")
            Part.Name = "New" .. Frame
            Part.Parent = Map.M3
        end)
    "##;
    let options = || Options { mode: "play".into(), ..Options::default() };
    WHOLE_WALKS.with(|whole| whole.set(true));
    let (whole_playback, _, _, _, whole_scene) = record_prepared(options(), source, 24, false, &|_| {});
    let (playback, _, _, _, scene) = record_prepared(options(), source, 24, false, &|_| {});
    let kept = KEPT_WALKS.with(std::cell::Cell::get);
    assert!(kept >= 20, "subtrees were kept in the frames an Adornee was written: {kept}");
    assert_eq!(playback, whole_playback);
    assert_eq!(scene, whole_scene);
    let job = crate::env_track::Job::new([("R_ENGINE_RECORD_WALK_INCREMENTAL", Some("0"))]).unwrap();
    let before = {
        let _here = crate::env_track::enter(Some(job));
        record_prepared(options(), source, 24, false, &|_| {})
    };
    assert_eq!(KEPT_WALKS.with(std::cell::Cell::get), 0, "switched off, every walk after an Adornee write lists everything");
    assert_eq!((before.0, before.4), (whole_playback, whole_scene));
    // (the GUI was drawn on the parts its Adornee named)
    let moves = find(&playback["actions"], |a| a["target"].as_str().is_some_and(|target| target.ends_with("Board")) && a["parent"].is_string());
    assert!(moves.len() >= 20, "{}", moves.len());
}

/// A FaceControls' values (the face a client poses a dynamic head's mesh with, E18) reach the playback: files keep none (the
/// scene file's FaceControls holds no value), so the values it has when it appears are `set` at that frame (those at 0 are
/// not: r-object reads 0), a later write is a `set`, and a value written every frame is keyed as a tween.
#[test]
fn a_recording_keeps_a_faces_values() {
    let (playback, _, scene, _) = record(
        r#"
        local Head = Instance.new("MeshPart")
        Head.Name = "Head"
        Head.Anchored = true
        local Face = Instance.new("FaceControls")
        Face.JawDrop = 0.5
        Face.Parent = Head
        Head.Parent = workspace
        task.delay(0.05, function()
            Face.LeftEyeClosed = 1
        end)
        task.delay(0.1, function()
            local Late = Instance.new("FaceControls")
            Late.Name = "Late"
            Late.Pucker = 0.25
            Late.Parent = Head
        end)
        local Step = 0
        game:GetService("RunService").Heartbeat:Connect(function()
            Step += 1
            Face.MouthLeft = Step / 20
        end)
        "#,
        12,
    );
    let face = instance(&scene, &["Head", "FaceControls"]);
    assert_eq!(face.class, "FaceControls");
    assert!(!face.properties.contains_key(&rbx_dom_weak::ustr("JawDrop")), "{:?}", face.properties);
    let sets = |target: &str| -> Vec<(f64, String, f64)> {
        find(&playback["actions"], |a| a["target"] == target && a.get("set").is_some())
            .iter()
            .flat_map(|a| a["set"].as_object().unwrap().iter().map(|(k, v)| (a["at"].as_f64().unwrap(), k.clone(), v.as_f64().unwrap())))
            .collect()
    };
    let face_sets: Vec<(f64, String, f64)> = sets("Head.FaceControls").into_iter().filter(|(_, name, _)| name != "MouthLeft").collect();
    assert!(
        face_sets.len() == 2
            && face_sets[0] == (0.0, "JawDrop".to_string(), 0.5)
            && face_sets[1].1 == "LeftEyeClosed"
            && face_sets[1].2 == 1.0
            && (face_sets[1].0 - 0.05).abs() < 0.02,
        "{face_sets:?}"
    );
    let late = sets("Head.Late");
    assert!(late.len() == 1 && late[0].1 == "Pucker" && late[0].2 == 0.25 && (late[0].0 - 0.1).abs() < 0.02, "{late:?}");
    let tweens: Vec<&Json> = playback["tweens"].as_array().map(|tweens| tweens.iter().filter(|t| t["target"] == "Head.FaceControls" && t["property"] == "MouthLeft").collect()).unwrap_or_default();
    assert_eq!(tweens.len(), 1, "MouthLeft is followed: {}", playback);
}

/// Dirty-dependency filtering over `sampled_sorted` on steady `!walk` frames produces byte-identical
/// playback and scene output to walking every frame across idle/moving bone chains, carrier part motion,
/// late-backfilled attachments/bones, Model-rooted attachments, and mid-recording reparenting.
#[test]
fn dirty_sampled_deps_match_full_walk_for_bones_attachments_and_backfill() {
    let source = r#"
        local RootA = Instance.new("Part")
        RootA.Name = "RootA"
        RootA.Anchored = true
        RootA.CFrame = CFrame.new(0, 5, 0)
        RootA.Parent = workspace

        local Bone0 = Instance.new("Bone")
        Bone0.Name = "Bone0"
        Bone0.CFrame = CFrame.new(0, 1, 0)
        Bone0.Parent = RootA

        local Bone1 = Instance.new("Bone")
        Bone1.Name = "Bone1"
        Bone1.CFrame = CFrame.new(0, 1, 0)
        Bone1.Parent = Bone0

        local Bone2 = Instance.new("Bone")
        Bone2.Name = "Bone2"
        Bone2.CFrame = CFrame.new(0, 1, 0)
        Bone2.Parent = Bone1

        local LateBone = Instance.new("Bone")
        LateBone.Name = "LateBone"
        LateBone.CFrame = CFrame.new(1, 0, 0)
        LateBone.Parent = RootA

        local RootB = Instance.new("Part")
        RootB.Name = "RootB"
        RootB.Anchored = true
        RootB.CFrame = CFrame.new(20, 5, 0)
        RootB.Parent = workspace

        local IdleBones = {}
        for I = 1, 10 do
            local B = Instance.new("Bone")
            B.Name = "Idle" .. I
            B.CFrame = CFrame.new(I, 0, 0)
            B.Transform = CFrame.new(0, 0.25, 0)
            B.Parent = RootB
            IdleBones[I] = B
        end

        local PivotModel = Instance.new("Model")
        PivotModel.Name = "PivotModel"
        PivotModel.Parent = workspace
        local ModelPart = Instance.new("Part")
        ModelPart.Name = "Hull"
        ModelPart.Anchored = true
        ModelPart.CFrame = CFrame.new(-10, 2, 0)
        ModelPart.Parent = PivotModel
        local ModelAtt = Instance.new("Attachment")
        ModelAtt.Name = "ModelAtt"
        ModelAtt.CFrame = CFrame.new(0, 2, 0)
        ModelAtt.Parent = PivotModel

        local Step = 0
        game:GetService("RunService").Heartbeat:Connect(function()
            Step += 1
            if Step == 1 then
                Bone0.Transform = CFrame.Angles(0, 0.2, 0)
                Bone2.Transform = CFrame.new(0, 0.5, 0)
            elseif Step == 3 then
                RootA.CFrame = CFrame.new(Step, 5, 0)
            elseif Step == 5 then
                Bone1.Transform = CFrame.Angles(0.3, 0, 0)
                ModelPart.CFrame = CFrame.new(-10 + Step, 2, 0)
            elseif Step == 7 then
                LateBone.Transform = CFrame.new(0, 0, 2)
            elseif Step == 9 then
                RootA.CFrame = CFrame.new(Step, 6, 0)
            elseif Step == 11 then
                Bone2.Parent = RootB
            elseif Step == 13 then
                RootB.CFrame = CFrame.new(25, 5, 0)
            elseif Step == 15 then
                IdleBones[3].Transform = CFrame.new(0, 1.5, 0)
            end
        end)
    "#;
    let (fast_playback, _, _, _, fast_scene) = record_with(source, 18, false);
    let (walk_playback, _, _, _, walk_scene) = record_with(source, 18, true);
    assert_eq!(fast_playback, walk_playback);
    assert_eq!(fast_scene, walk_scene);
}

#[test]
fn non_finite_values_are_written_as_words() {
    // (each write of a NaN or an infinity, in each datatype a playback value is made of, between finite ones)
    let source = r#"
        local gui = Instance.new("ScreenGui")
        local frame = Instance.new("Frame")
        frame.Size = UDim2.fromOffset(100, 100)
        frame.Parent = gui
        local scale = Instance.new("UIScale")
        scale.Parent = frame
        local image = Instance.new("ImageLabel")
        image.Parent = frame
        local gradient = Instance.new("UIGradient")
        gradient.Parent = image
        gui.Parent = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        local part = Instance.new("Part")
        part.Anchored = true
        part.Parent = workspace
        local light = Instance.new("PointLight")
        light.Parent = part
        local emitter = Instance.new("ParticleEmitter")
        emitter.Parent = part
        local lighting = game:GetService("Lighting")
        task.wait(0.05)
        local nan, inf = 0 / 0, math.huge
        frame.Position = UDim2.new(nan, 0, nan, 0)
        frame.Size = UDim2.new(0, 50, inf, 0)
        frame.AnchorPoint = Vector2.new(nan, 0)
        frame.Rotation = -inf
        frame.BackgroundColor3 = Color3.new(nan, 0, 0)
        frame.BackgroundTransparency = nan
        scale.Scale = nan
        image.SliceCenter = Rect.new(nan, 0, nan, 1)
        gradient.Color = ColorSequence.new(Color3.new(nan, 0, 0))
        gradient.Transparency = NumberSequence.new(nan)
        part.Size = Vector3.new(nan, 1, 1)
        part.Color = Color3.new(0, inf, 0)
        part.Transparency = nan
        light.Brightness = inf
        light.Range = 1e308
        emitter.Lifetime = NumberRange.new(nan, nan)
        emitter.Speed = NumberRange.new(inf, inf)
        emitter.Size = NumberSequence.new(inf)
        emitter.SpreadAngle = Vector2.new(nan, nan)
        emitter.Acceleration = Vector3.new(0, -inf, 0)
        emitter:Emit(inf)
        emitter:Emit(nan)
        emitter:Emit(3)
        lighting.Brightness = nan
        lighting.Ambient = Color3.new(nan, nan, nan)
        task.wait(0.05)
        frame.Position = UDim2.fromOffset(20, 30)
        scale.Scale = 2
        task.wait(0.05)
    "#;
    let (playback, _, _, summary) = record(source, 12);
    fn nulls(value: &Json) -> bool {
        match value {
            Json::Null => true,
            Json::Array(items) => items.iter().any(nulls),
            Json::Object(fields) => fields.values().any(nulls),
            _ => false,
        }
    }
    for list in ["actions", "tweens", "motion"] {
        for entry in playback[list].as_array().unwrap() {
            assert!(!nulls(entry), "{entry}");
        }
    }
    let sets = |property: &str| -> Vec<Json> { playback["actions"].as_array().unwrap().iter().filter_map(|action| action["set"].get(property).cloned()).collect() };
    assert_eq!(sets("Position"), [json!(["nan", 0, "nan", 0]), json!([0.0, 20, 0.0, 30])], "{playback}");
    assert_eq!(sets("Rotation"), [json!("-inf")], "{playback}");
    assert_eq!(sets("AnchorPoint"), [json!(["nan", 0.0])], "{playback}");
    assert_eq!(sets("BackgroundColor3"), [json!(["nan", 0.0, 0.0])], "{playback}");
    assert_eq!(sets("Scale"), [json!("nan"), json!(2.0)], "{playback}");
    let emits: Vec<&Json> = playback["actions"].as_array().unwrap().iter().filter(|action| action.get("emit").is_some()).collect();
    assert_eq!(emits.len(), 1, "{playback}");
    assert_eq!(emits[0]["emit"], 3);
    let warnings = summary["recorderWarnings"].to_string();
    assert!(!warnings.contains("NaN or an infinity"), "{warnings}");
}

#[test]
fn ui_modifier_changes_are_recorded() {
    let source = r#"
        local gui = Instance.new("ScreenGui")
        local function framed(class)
            local frame = Instance.new("Frame")
            frame.Name = class
            frame.Size = UDim2.fromOffset(100, 100)
            local modifier = Instance.new(class)
            modifier.Parent = frame
            frame.Parent = gui
            return modifier
        end
        local padding = framed("UIPadding")
        local corner = framed("UICorner")
        local stroke = framed("UIStroke")
        local list = framed("UIListLayout")
        local grid = framed("UIGridLayout")
        local tabled = framed("UITableLayout")
        local paged = framed("UIPageLayout")
        local limits = framed("UISizeConstraint")
        local aspect = framed("UIAspectRatioConstraint")
        local text = framed("UITextSizeConstraint")
        local flex = framed("UIFlexItem")
        gui.Parent = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        task.wait(0.05)
        padding.PaddingLeft = UDim.new(0, 1)
        padding.PaddingRight = UDim.new(0, 2)
        padding.PaddingTop = UDim.new(0, 3)
        padding.PaddingBottom = UDim.new(0, 4)
        corner.CornerRadius = UDim.new(0, 12)
        stroke.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
        stroke.LineJoinMode = Enum.LineJoinMode.Bevel
        list.Padding = UDim.new(0, 5)
        list.FillDirection = Enum.FillDirection.Horizontal
        list.HorizontalAlignment = Enum.HorizontalAlignment.Right
        grid.CellSize = UDim2.fromOffset(6, 7)
        grid.CellPadding = UDim2.fromOffset(8, 9)
        tabled.Padding = UDim2.fromOffset(10, 11)
        paged.Padding = UDim.new(0, 13)
        limits.MinSize = Vector2.new(14, 15)
        limits.MaxSize = Vector2.new(160, 170)
        aspect.AspectRatio = 2
        text.MaxTextSize = 18
        flex.GrowRatio = 3
        task.wait(0.05)
    "#;
    let (playback, _, _, _) = record(source, 8);
    let set = |class: &str, property: &str| {
        let found = playback["actions"].as_array().unwrap().iter().any(|action| action["target"].as_str().is_some_and(|target| target.ends_with(class)) && action["set"].get(property).is_some());
        assert!(found, "{class}.{property}: {playback}");
    };
    for property in ["PaddingLeft", "PaddingRight", "PaddingTop", "PaddingBottom"] {
        set("UIPadding", property);
    }
    for property in ["TopLeftRadius", "TopRightRadius", "BottomRightRadius", "BottomLeftRadius"] {
        set("UICorner", property);
    }
    set("UIStroke", "ApplyStrokeMode");
    set("UIStroke", "LineJoinMode");
    set("UIListLayout", "Padding");
    set("UIListLayout", "FillDirection");
    set("UIListLayout", "HorizontalAlignment");
    set("UIGridLayout", "CellSize");
    set("UIGridLayout", "CellPadding");
    set("UITableLayout", "Padding");
    set("UIPageLayout", "Padding");
    set("UISizeConstraint", "MinSize");
    set("UISizeConstraint", "MaxSize");
    set("UIAspectRatioConstraint", "AspectRatio");
    set("UITextSizeConstraint", "MaxTextSize");
    set("UIFlexItem", "GrowRatio");
}

/// A value's playback hash made from the engine's value is its playback JSON's: every class's every default, and values of each
/// kind at their edges (what is no number, zero's signs, fractions past the five decimals kept, offsets below zero, no text).
#[test]
fn a_played_values_hash_is_its_jsons() {
    use crate::value::{Str, Value};
    use rbx_dom_weak::types as dom;
    use std::rc::Rc;
    let engine = Engine::new(Options::default()).expect("engine");
    let mut kinds = std::collections::BTreeSet::new();
    let mut compared = 0;
    let mut check = |value: &Value| {
        let json = super::to_json(&engine, value);
        assert_eq!(super::hash_played(&engine, value), json.as_ref().map(super::hash_json), "{value:?} as {json:?}");
        kinds.insert(format!("{:?}", std::mem::discriminant(value)));
        compared += 1;
    };
    for class in 0..engine.reflection.classes.len() {
        let class = class as crate::reflection::ClassId;
        for &name in engine.reflection.class(class).properties.keys() {
            if let Some(value) = engine.reflection.default_value(class, name) {
                check(&value);
            }
        }
    }
    let odd = [0.0f32, -0.0, 1.0, -1.0, 0.1, -0.000_001, 1.234_567_9, 1e30, f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for value in odd {
        check(&Value::Number(f64::from(value)));
        check(&Value::Vector3(dom::Vector3::new(value, 1.0, -value)));
        check(&Value::Vector2(dom::Vector2::new(value, 2.5)));
        check(&Value::Color3(dom::Color3::new(value, 0.5, 1.0)));
        check(&Value::UDim(dom::UDim::new(value, -3)));
        check(&Value::UDim2(dom::UDim2::new(dom::UDim::new(value, -7), dom::UDim::new(0.5, 12))));
        check(&Value::NumberRange(dom::NumberRange::new(value, 4.0)));
        check(&Value::NumberSequence(Rc::new(dom::NumberSequence { keypoints: vec![dom::NumberSequenceKeypoint::new(0.0, value, 0.5), dom::NumberSequenceKeypoint::new(1.0, 2.0, value)] })));
        check(&Value::ColorSequence(Rc::new(dom::ColorSequence { keypoints: vec![dom::ColorSequenceKeypoint::new(0.0, dom::Color3::new(value, 0.0, 1.0)), dom::ColorSequenceKeypoint::new(1.0, dom::Color3::new(1.0, value, 0.0))] })));
    }
    for text in [&b""[..], b"short", b"eight by", b"more than eight bytes", b"\xff\xfe no text"] {
        check(&Value::String(Str::new(text)));
    }
    check(&Value::Bool(true));
    check(&Value::Nil);
    assert!(kinds.len() >= 12 && compared > 2000, "{} kinds, {compared} values", kinds.len());
}

/// A solid-modelling result carries its mesh into scene.rbxm: `REngineMesh` (world/csg.rs mesh_bytes: each part's colour on its
/// pieces) and the `InitialSize` it was made at, which no other property of a PartOperation holds
#[test]
fn a_truss_records_its_style() {
    let (_, _, scene, _) = record(
        r#"
        for Index, Style in { Enum.Style.AlternatingSupports, Enum.Style.BridgeStyleSupports, Enum.Style.NoSupports } do
            local Truss = Instance.new("TrussPart")
            Truss.Name = "Truss" .. Index
            Truss.Anchored = true
            Truss.Style = Style
            Truss.Position = Vector3.new(Index * 4, 10, 0)
            Truss.Parent = workspace
            assert(Truss.Style == Style, tostring(Truss.Style))
        end
        "#,
        3,
    );
    for (index, value) in [(1, 0), (2, 1), (3, 2)] {
        let truss = instance(&scene, &[&format!("Truss{index}")]);
        let style = truss.properties.get(&"Style".into()).or_else(|| truss.properties.get(&"style".into()));
        assert!(matches!(style, Some(Variant::Enum(item)) if item.to_u32() == value), "Truss{index}: {style:?}");
    }
    // (a later write plays as a `style` action, which r-object reads)
    let (playback, _, _, _) = record(
        r#"
        local Truss = Instance.new("TrussPart")
        Truss.Name = "Changing"
        Truss.Anchored = true
        Truss.Parent = workspace
        task.wait()
        Truss.Style = Enum.Style.BridgeStyleSupports
        "#,
        3,
    );
    let text = playback.to_string();
    assert!(text.contains(r#""style":1"#) || text.contains(r#""style": 1"#), "no style action: {text}");
}

#[test]
fn a_solid_modelling_result_records_its_mesh() {
    let (_, _, scene, _) = record(
        r#"
        local function Block(Position, Color)
            local Part = Instance.new("Part")
            Part.Anchored = true
            Part.Size = Vector3.new(4, 4, 4)
            Part.Position = Position
            Part.Color = Color
            Part.Parent = workspace
            return Part
        end
        local Red, Blue = Block(Vector3.new(0, 10, 0), Color3.new(1, 0, 0)), Block(Vector3.new(2, 10, 0), Color3.new(0, 0, 1))
        -- (GeometryService's: a client refuses BasePart:UnionAsync, and a recording's run is a client's)
        local Union = game:GetService("GeometryService"):UnionAsync(Red, { Blue }, { SplitApart = false })[1]
        Union.Name = "Solid"
        Union.Parent = workspace
        Red:Destroy()
        Blue:Destroy()
        "#,
        3,
    );
    let solid = instance(&scene, &["Solid"]);
    let Some(Variant::SharedString(bytes)) = solid.properties.get(&"REngineMesh".into()) else { panic!("no REngineMesh: {:?}", solid.properties.keys()) };
    let triangles = crate::world::csg::mesh_of(bytes.as_ref()).expect("a mesh");
    let colours: std::collections::BTreeSet<[u8; 3]> = triangles.iter().map(|(_, tag)| tag.color).collect();
    assert_eq!(colours.into_iter().collect::<Vec<_>>(), vec![[0, 0, 255], [255, 0, 0]]);
    assert_eq!(solid.properties.get(&"InitialSize".into()), Some(&Variant::Vector3(rbx_dom_weak::types::Vector3::new(6.0, 4.0, 4.0))));
}

/// A MeshPart made from an EditableMesh (a clone of one, as a scene makes several) takes part in solid modelling with its mesh's
/// triangles and UVs in a recording, which runs no physics (it stopped the run before: the mesh was reported as not emulated while
/// the engine's state was borrowed). The result is a MeshPart (GeometryService's page: "If the input contained any MeshParts, then
/// the results will always be MeshParts") whose mesh keeps the main mesh's UVs and gives the block's faces (0, 0) (parts/solid-modeling:
/// "the UVs of faces originating from the other parts are given UVs of (0, 0)").
#[test]
fn a_mesh_parts_solid_modelling_result_records_its_uvs() {
    let (_, _, scene, _) = record(
        r#"
        local AssetService = game:GetService("AssetService")
        local Mesh = AssetService:CreateEditableMesh()
        local Corners = {}
        local function Corner(P)
            local Key = `{P.X},{P.Y},{P.Z}`
            Corners[Key] = Corners[Key] or Mesh:AddVertex(P)
            return Corners[Key]
        end
        local TL, TR, BR, BL = Mesh:AddUV(Vector2.new(0.25, 0.25)), Mesh:AddUV(Vector2.new(0.75, 0.25)), Mesh:AddUV(Vector2.new(0.75, 0.75)), Mesh:AddUV(Vector2.new(0.25, 0.75))
        for _, Face in { { Vector3.zAxis, Vector3.xAxis, Vector3.yAxis }, { -Vector3.zAxis, -Vector3.xAxis, Vector3.yAxis }, { Vector3.xAxis, -Vector3.zAxis, Vector3.yAxis }, { -Vector3.xAxis, Vector3.zAxis, Vector3.yAxis }, { Vector3.yAxis, Vector3.xAxis, -Vector3.zAxis }, { -Vector3.yAxis, Vector3.xAxis, Vector3.zAxis } } do
            local N, R, U = Face[1], Face[2], Face[3]
            local C = N * 2
            local A, B, D, E = Corner(C + (U - R) * 2), Corner(C + (U + R) * 2), Corner(C + (R - U) * 2), Corner(C - (R + U) * 2)
            Mesh:SetFaceUVs(Mesh:AddTriangle(E, D, B), { BL, BR, TR })
            Mesh:SetFaceUVs(Mesh:AddTriangle(E, B, A), { BL, TR, TL })
        end
        local Cube = AssetService:CreateMeshPartAsync(Content.fromObject(Mesh)):Clone()
        Cube.Anchored = true
        Cube.Position = Vector3.new(0, 2, 0)
        Cube.Parent = workspace
        local Cutter = Instance.new("Part")
        Cutter.Anchored = true
        Cutter.Size = Vector3.new(6, 2, 3)
        Cutter.Position = Vector3.new(0, 4, 1.5)
        Cutter.Parent = workspace
        local Result = game:GetService("GeometryService"):SubtractAsync(Cube, { Cutter })[1]
        Result.Name = "Stepped"
        Result.Parent = workspace
        Cube:Destroy()
        Cutter:Destroy()
        "#,
        3,
    );
    let stepped = instance(&scene, &["Stepped"]);
    assert_eq!(stepped.class.as_str(), "MeshPart");
    let Some(Variant::BinaryString(bytes)) = stepped.properties.get(&"REngineMesh".into()) else { panic!("no REngineMesh: {:?}", stepped.properties.keys()) };
    assert_eq!(AsRef::<[u8]>::as_ref(bytes)[8..12], 2u32.to_le_bytes(), "version 2: with UVs");
    let triangles = crate::world::csg::mesh_of(bytes.as_ref()).expect("a mesh");
    // (about the cube's origin, 2 studs above the floor: the step's lower top at y 1, the cube's own top at y 2)
    let flat = |y: f32| triangles.iter().filter(move |(t, _)| t.iter().all(|p| (p.y - y).abs() < 1e-4));
    assert!(flat(1.0).count() >= 2 && flat(1.0).all(|(_, tag)| tag.uv == Some([[0.0; 2]; 3])));
    assert!(flat(2.0).count() >= 2 && flat(2.0).all(|(t, tag)| t.iter().zip(tag.uv.unwrap()).all(|(p, uv)| (uv[0] - (0.25 + (p.x + 2.0) / 8.0)).abs() < 1e-4)));
}

/// A cell each of a part "P" holding an emitter "E" and, between two attachments, a trail "T" and a beam "B", with a part "Q" of its
/// own beside it, and what a script does to it after a third of a second; the part "Mark" emits in that frame.
const OUT_AND_BACK: &str = r#"
local Emitted = Instance.new("ParticleEmitter")
local Mark = Instance.new("Part")
Mark.Name = "Mark"
Emitted.Name = "E"
Emitted.Parent = Mark
Mark.Parent = workspace
local Storage = game:GetService("ReplicatedStorage")
local Changes, Nexts = {}, {}
local function Out(Thing, To)
    local From = Thing.Parent
    Thing.Parent = To
    Thing.Parent = From
end
local function Cell(Name, Change, Next)
    local Cell = { F = Instance.new("Folder") }
    Cell.F.Name = Name
    local function New(Class, Key, Parent)
        local New = Instance.new(Class)
        New.Name = Key
        New.Parent = Parent
        Cell[Key] = New
        return New
    end
    local P = New("Part", "P", Cell.F)
    P.Anchored = true
    New("Part", "Q", Cell.F).Anchored = true
    local A, Z = New("Attachment", "A", P), New("Attachment", "Z", P)
    New("ParticleEmitter", "E", P)
    for _, Ribbon in { New("Trail", "T", P), New("Beam", "B", P) } do
        Ribbon.Attachment0, Ribbon.Attachment1 = A, Z
    end
    Cell.F.Parent = workspace
    table.insert(Changes, function() Change(Cell) end)
    if Next then table.insert(Nexts, function() Next(Cell) end) end
end
CELLS
task.delay(0.3, function()
    for _, Change in Changes do Change() end
    Emitted:Emit(1)
    task.wait()
    for _, Next in Nexts do Next() end
end)
"#;

/// The actions on the effects of `cells` ([`OUT_AND_BACK`]) in the playback's order, each as (target, at, the rest of it), and the
/// moment of the frame the cells are changed in.
fn out_and_back(cells: &str) -> (Vec<(String, f64, Json)>, f64) {
    let (playback, ..) = record(&OUT_AND_BACK.replace("CELLS", cells), 24);
    let mut actions: Vec<(String, f64, Json)> = Vec::new();
    for action in playback["actions"].as_array().unwrap() {
        let mut rest = action.as_object().unwrap().clone();
        let target = rest.remove("target").unwrap().as_str().unwrap().to_string();
        let at = rest.remove("at").unwrap().as_f64().unwrap();
        if target == "Mark.E" || [".E", ".T", ".B"].iter().any(|effect| target.ends_with(effect)) {
            actions.push((target, at, Json::Object(rest)));
        }
    }
    let marked = actions.iter().find(|(target, ..)| target == "Mark.E").expect("the mark's Emit").1;
    (actions, marked)
}

/// An emitter, a trail or a beam that leaves the Workspace and is back in it before the frame is sampled is cleared in that frame,
/// however it left; one moved within the Workspace, or whose attachments alone leave, is not (Studio 0.751: docs/engine.md
/// "Recorder").
#[test]
fn an_effect_out_of_the_world_and_back_within_a_frame_is_cleared() {
    let (actions, marked) = out_and_back(
        r#"
        Cell("Itself", function(C) Out(C.E) Out(C.T) Out(C.B) end)
        Cell("Part", function(C) Out(C.P) end)
        Cell("Above", function(C) Out(C.F, Storage) end)
        Cell("Twice", function(C) Out(C.P) Out(C.E, Storage) Out(C.F) end)
        Cell("Other", function(C) for _, Key in { "E", "T", "B" } do C[Key].Parent = nil C[Key].Parent = C.Q end end)
        Cell("Held", function(C)
            C.P.Parent = nil
            C.E.Parent = C.Q
        end)
        Cell("Switched", function(C) C.E.Enabled = false Out(C.E) end)
        Cell("Late", function(C)
            C.P.Parent = nil
            C.F.Parent = nil
            C.T.Parent = workspace.Straight.Q
        end)
        Cell("Gone", function(C) Out(C.E) C.F:Destroy() end)
        Cell("Straight", function(C) C.E.Parent, C.T.Parent, C.B.Parent = C.Q, C.Q, C.Q end)
        Cell("Camera", function(C) Out(C.E, workspace.CurrentCamera) Out(C.T, workspace.CurrentCamera) Out(C.B, workspace.CurrentCamera) end)
        local World = Instance.new("WorldModel")
        World.Parent = workspace
        Cell("World", function(C) Out(C.P, World) end)
        Cell("Ends", function(C) Out(C.A) Out(C.Z) end)
        Cell("Joining", function(C)
            local New = Instance.new("Part")
            New.Parent = C.F
            C.E.Parent, C.T.Parent, C.B.Parent = New, New, New
        end)
        Cell("Made", function(C)
            local New = Instance.new("ParticleEmitter")
            New.Name = "E"
            New.Parent = C.Q
            Out(New)
        end)
        "#,
    );
    let mut cleared: Vec<&str> = actions.iter().filter(|(_, at, action)| *at == marked && action["clear"] == json!(true)).map(|(target, ..)| target.as_str()).collect();
    cleared.sort_unstable();
    let all = ["Above", "Itself", "Other", "Part", "Twice"].map(|cell| ["B", "E", "T"].map(|effect| format!("{cell}.P.{effect}"))).concat();
    let mut expected: Vec<&str> = all.iter().map(String::as_str).chain(["Held.P.E", "Late.P.T", "Switched.P.E"]).collect();
    expected.sort_unstable();
    assert_eq!(cleared, expected, "{actions:?}");
    // (what left and stayed out is cleared just after the frame, as ever; nothing else is cleared)
    let mut later: Vec<&str> = actions.iter().filter(|(_, at, action)| *at != marked && action["clear"] == json!(true)).map(|(target, ..)| target.as_str()).collect();
    later.sort_unstable();
    assert_eq!(later, ["Gone.P.E", "Gone.P.T", "Held.P.T", "Late.P.E"], "{actions:?}");
}

/// A Fire, a Smoke and a Sparkles start over as an emitter does when they, or their part, are out of the world and back within a frame,
/// and keep their particles when moved straight to another part (Roblox 0.751, pictures of two takes).
#[test]
fn a_fire_a_smoke_and_a_sparkles_back_within_a_frame_are_cleared() {
    let (actions, marked) = out_and_back(
        r#"
        local function Legacy(Name, Change)
            local Held = {}
            Cell(Name, function() for _, E in Held do Change(E) end end)
            for _, Class in { "Fire", "Smoke", "Sparkles" } do
                local Part, E = Instance.new("Part"), Instance.new(Class)
                Part.Name, E.Name = Class, "E"
                E.Parent = Part
                Part.Parent = workspace[Name]
                table.insert(Held, E)
            end
        end
        Legacy("Itself", function(E) Out(E) end)
        Legacy("Part", function(E) Out(E.Parent) end)
        Legacy("Straight", function(E) E.Parent = workspace.Straight.Q end)
        "#,
    );
    let mut cleared: Vec<(&str, &Json, bool)> = actions.iter().filter(|(.., action)| action["clear"] == json!(true)).map(|(target, at, action)| (target.as_str(), &action["class"], *at == marked)).collect();
    cleared.sort_unstable_by_key(|(target, ..)| *target);
    let expected = ["Itself", "Part"].map(|cell| ["Fire", "Smoke", "Sparkles"].map(|class| (format!("{cell}.{class}.E"), json!(class)))).concat();
    assert_eq!(cleared, expected.iter().map(|(target, class)| (target.as_str(), class, true)).collect::<Vec<_>>(), "{actions:?}");
}

/// An emitter that a ViewportFrame of the PlayerGui shows is in the scene and never was in the Workspace: moved there it has left
/// nothing, whatever else left in that frame. One of the Workspace that goes into such a frame has left.
#[test]
fn an_emitter_moved_in_from_a_viewport_frame_is_not_cleared() {
    let (actions, marked) = out_and_back(
        r#"
        local Icons = Instance.new("ScreenGui")
        Icons.Name = "Icons"
        Icons.Parent = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        local function Shown(Name)
            local Frame, Part = Instance.new("ViewportFrame"), Instance.new("Part")
            Frame.Name, Part.Name = Name, "P"
            Part.Parent = Frame
            Frame.Parent = Icons
            return Part
        end
        local In, Under = Shown("In"), Shown("Under")
        local Emitter = Instance.new("ParticleEmitter")
        Emitter.Name = "E"
        Emitter.Parent = In
        Cell("First", function(C) Out(C.P) end)
        Cell("Into", function(C) Emitter.Parent = C.Q end)
        Cell("From", function(C) C.E.Parent = Under end)
        "#,
    );
    let mut cleared: Vec<&str> = actions.iter().filter(|(.., action)| action["clear"] == json!(true)).map(|(target, ..)| target.as_str()).collect();
    cleared.sort_unstable();
    assert_eq!(cleared, ["First.P.B", "First.P.E", "First.P.T", "From.P.E"], "{actions:?}");
    let parents: Vec<&Json> = actions.iter().filter(|(target, at, _)| *at == marked && (target.ends_with("In.P.E") || target == "From.P.E")).map(|(.., action)| &action["parent"]).filter(|parent| !parent.is_null()).collect();
    assert_eq!(parents.len(), 2, "{actions:?}");
}

/// What a script takes out and back over and over in one frame is noted once, and what leaves with a destroyed model and stays out
/// gets no clear of its own.
#[test]
fn what_leaves_often_in_a_frame_is_noted_once() {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    let recorder = Recorder::install(&engine, 60.0);
    let workspace = engine.world().workspace;
    let model = {
        let mut state = engine.state.borrow_mut();
        let mut new = |class: &str, parent: crate::dom::InstanceId| {
            let id = crate::instance::create_named(&mut state, &engine.reflection, engine.reflection.class_id(class).unwrap(), class);
            state.dom.attach(id, parent);
            id
        };
        let model = new("Model", workspace);
        let part = new("Part", model);
        for class in ["ParticleEmitter", "Trail", "Beam"] {
            new(class, part);
        }
        model
    };
    let counts = || {
        let inner = recorder.inner.borrow();
        (inner.left.len(), inner.clears())
    };
    recorder.sample(&engine, 0);
    for _ in 0..50 {
        for parent in [None, Some(workspace)] {
            assert!(crate::lua::instance::set_parent(&engine, model, parent).is_ok());
        }
    }
    assert_eq!(counts(), (3, 0));
    recorder.sample(&engine, 1);
    assert_eq!(counts(), (0, 3));
    assert!(crate::lua::instance::destroy(&lua, &engine, model).is_ok());
    assert_eq!(counts(), (3, 3));
    recorder.sample(&engine, 2);
    assert_eq!(counts(), (0, 3));
    drop(lua);
    engine.teardown();
}

/// The clear comes before what the emitter emitted in that frame: an Emit() that waits goes off, called before the emitter left,
/// while it was out or once it was back.
#[test]
fn an_emitter_back_within_a_frame_keeps_the_frames_emits() {
    let (actions, marked) = out_and_back(
        r#"
        Cell("Before", function(C) C.E:Emit(3) Out(C.E) end)
        Cell("During", function(C) C.P.Parent = nil C.E:Emit(3) C.P.Parent = C.F end)
        Cell("After", function(C) Out(C.P) C.E:Emit(3) end)
        "#,
    );
    for cell in ["Before", "During", "After"] {
        let of: Vec<(bool, &Json, &Json)> = actions.iter().filter(|(target, ..)| *target == format!("{cell}.P.E")).map(|(_, at, action)| (*at == marked, &action["clear"], &action["emit"])).collect();
        assert_eq!(of, [(true, &json!(true), &Json::Null), (true, &Json::Null, &json!(3))], "{cell}: {actions:?}");
    }
}

/// Over two frames nothing changes: out in one and back in the next is hidden, cleared just after its frame and shown again, and
/// straight into another part is a new parent alone.
#[test]
fn an_effect_moved_over_two_frames_is_recorded_as_before() {
    let (actions, marked) = out_and_back(
        r#"
        Cell("Out", function(C) C.E.Parent = nil end, function(C) C.E.Parent = C.P end)
        Cell("Over", function(C) C.E.Parent = C.Q end, function(C) C.E.Parent = C.P end)
        "#,
    );
    let of = |cell: &str| -> Vec<(i64, Json)> { actions.iter().filter(|(target, ..)| *target == format!("{cell}.P.E")).map(|(_, at, action)| (((at - marked) * 1e5).round() as i64, action.clone())).collect() };
    let (out, over) = (of("Out"), of("Over"));
    let next = out.last().unwrap().0;
    assert!((1666..=1668).contains(&next), "{actions:?}");
    assert_eq!(
        out,
        [
            (0, json!({ "class": "ParticleEmitter", "enabled": false })),
            (1, json!({ "class": "ParticleEmitter", "clear": true })),
            (next, json!({ "class": "ParticleEmitter", "enabled": true })),
        ]
    );
    assert_eq!(over, [(0, json!({ "parent": "Over.Q" })), (next, json!({ "parent": "Over.P" }))]);
}

/// An emitter that leaves the world is cleared just after that frame (a renderer's Clear() keeps the particles born in its own
/// frame, which would outlive the emitter); a script's Clear() keeps its frame.
#[test]
fn an_emitter_that_leaves_the_world_is_cleared_just_after_its_frame() {
    let (playback, ..) = record(
        r#"
        local Plate = Instance.new("Part")
        Plate.Name = "Plate"
        Plate.Anchored = true
        Plate.Parent = workspace
        local Gone = Instance.new("ParticleEmitter")
        Gone.Name = "Gone"
        Gone.Parent = Plate
        local Cleared = Instance.new("ParticleEmitter")
        Cleared.Name = "Cleared"
        Cleared.Parent = Plate
        task.delay(0.1, function()
            Gone:Emit(5)
            Gone:Destroy()
            Cleared:Emit(5)
            Cleared:Clear()
        end)
        "#,
        12,
    );
    let at = |target: &str, test: &dyn Fn(&Json) -> bool| -> f64 {
        let found = find(&playback["actions"], |a| a["target"] == target && test(a));
        assert_eq!(found.len(), 1, "{target}: {}", playback["actions"]);
        found[0]["at"].as_f64().unwrap()
    };
    let left = at("Plate.Gone", &|a| a["enabled"] == json!(false));
    let gone = at("Plate.Gone", &|a| a["clear"] == json!(true));
    assert!(gone > left && gone - left < 1e-4, "{gone} after {left}: {}", playback["actions"]);
    let emitted = at("Plate.Cleared", &|a| a["emit"].is_number());
    let cleared = at("Plate.Cleared", &|a| a["clear"] == json!(true));
    assert_eq!(cleared, emitted, "{}", playback["actions"]);
}

/// Emitters under one part, each with its emits and clears of one frame in an order of its own.
pub(super) const CLEARS_AND_EMITS: &str = r#"
local Plate = Instance.new("Part")
Plate.Name = "Plate"
Plate.Anchored = true
Plate.Parent = workspace
local function Emitter(name)
    local new = Instance.new("ParticleEmitter")
    new.Name = name
    new.Rate = 0
    new.Parent = Plate
    return new
end
local Fresh, Wiped, Between, Twice, Gone = Emitter("Fresh"), Emitter("Wiped"), Emitter("Between"), Emitter("Twice"), Emitter("Gone")
task.delay(0.1, function()
    Fresh:Clear()
    Wiped:Emit(2)
    Fresh:Emit(3)
    Wiped:Clear()
    Between:Emit(4)
    Between:Clear()
    Between:Emit(5)
    Twice:Clear()
    Twice:Emit(6)
    Twice:Clear()
    Twice:Emit(7)
    Gone:Clear()
    Gone:Emit(8)
    Gone:Destroy()
end)
"#;

/// [`CLEARS_AND_EMITS`]' emits (their counts) and clears (0), as `actions` lists them for each emitter: the order the script made
/// them in, all in one frame. The one destroyed has no burst, only the clear just after that frame.
#[inline(never)]
pub(super) fn assert_clears_and_emits(actions: &Json) {
    let of = |name: &str| -> Vec<(f64, u64)> {
        let target = format!("Plate.{name}");
        let calls = find(actions, |a| a["target"] == target.as_str() && (a["emit"].is_number() || a["clear"] == json!(true)));
        calls.iter().map(|a| (a["at"].as_f64().unwrap(), a["emit"].as_u64().unwrap_or(0))).collect()
    };
    let at = of("Fresh")[0].0;
    for (name, order) in [("Fresh", &[0, 3][..]), ("Wiped", &[2, 0]), ("Between", &[4, 0, 5]), ("Twice", &[0, 6, 0, 7])] {
        let expected: Vec<(f64, u64)> = order.iter().map(|&count| (at, count)).collect();
        assert_eq!(of(name), expected, "{name}: {actions}");
    }
    let gone = of("Gone");
    assert!(matches!(gone[..], [(after, 0)] if after > at && after - at < 1e-4), "{gone:?}: {actions}");
}

/// Clear() and then Emit() in one frame leaves the burst, Emit() and then Clear() leaves nothing (Studio 0.751.0.7511605), and a
/// renderer goes by the order of a frame's actions: they stand in the order the script made them.
#[test]
fn a_frames_clears_and_emits_are_recorded_in_the_scripts_order() {
    let (playback, ..) = record(CLEARS_AND_EMITS, 12);
    assert_clears_and_emits(&playback["actions"]);
}

/// Clears and emits on both sides of a frame's render: those up to its render-step bindings carry its time, those of the Heartbeat
/// after it the next frame's, each group in the script's order.
#[test]
fn clears_and_emits_around_a_render_keep_their_order_and_their_frames() {
    let (playback, ..) = record(
        r#"
        local RunService = game:GetService("RunService")
        local Plate = Instance.new("Part")
        Plate.Name = "Plate"
        Plate.Anchored = true
        Plate.Parent = workspace
        local Emitter = Instance.new("ParticleEmitter")
        Emitter.Rate = 0
        Emitter.Parent = Plate
        for _ = 1, 3 do
            RunService.Heartbeat:Wait()
        end
        Emitter:Emit(1)
        RunService:BindToRenderStep("Once", Enum.RenderPriority.Last.Value, function()
            RunService:UnbindFromRenderStep("Once")
            Emitter:Clear()
            Emitter:Emit(2)
        end)
        RunService.Heartbeat:Wait()
        Emitter:Clear()
        Emitter:Emit(3)
        "#,
        10,
    );
    let calls = find(&playback["actions"], |a| a["target"] == "Plate.ParticleEmitter" && (a["emit"].is_number() || a["clear"] == json!(true)));
    let counts: Vec<u64> = calls.iter().map(|a| a["emit"].as_u64().unwrap_or(0)).collect();
    assert_eq!(counts, [1, 0, 2, 0, 3], "{}", playback["actions"]);
    let times: Vec<f64> = calls.iter().map(|a| a["at"].as_f64().unwrap()).collect();
    assert!(times[0] == times[1] && times[1] == times[2] && times[3] == times[4], "{times:?}");
    assert!((times[3] - times[2] - 1.0 / 60.0).abs() < 1e-4, "{times:?}");
}

fn check_steps(playback: &Json, target: &str, property: &str, expected: &[(u32, Json)]) {
    let steps: Vec<_> = find(&playback["actions"], |a| a["target"] == target && a["set"].get(property).is_some())
        .iter().map(|a| (a["at"].as_f64().unwrap(), &a["set"][property])).collect();
    let wanted: Vec<_> = expected.iter().map(|(frame, value)| (super::encode::round(*frame as f64 / 60.0), value)).collect();
    assert_eq!(steps, wanted, "{target}.{property}");
    assert!(find(&playback["tweens"], |t| t["target"] == target && t["property"] == property).is_empty(), "{target}.{property}");
}

fn translated(x: f64, y: f64) -> Json {
    json!([x, y, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0])
}

#[test]
fn bridge_visual_writes_and_resets_reach_both_lighting_stages() {
    let source = r#"
        local lighting = game:GetService("Lighting")
        local sky = Instance.new("Atmosphere", lighting)
        local rig = Instance.new("Model", workspace)
        local part = Instance.new("Part", rig)
        part.Anchored = true
        rig.PrimaryPart = part
        local decal = Instance.new("Decal", part)
        local attachment = Instance.new("Attachment", part)
        local mesh = Instance.new("MeshPart", workspace)
        mesh.Anchored = true
        local surface = Instance.new("SurfaceAppearance", mesh)
        local edits = {
            {decal, "Rotation", 37}, {decal, "EmissiveStrength", 2}, {decal, "EmissiveTint", Color3.new(.25,.5,.75)},
            {decal, "ResampleMode", Enum.ResamplerMode.Pixelated}, {surface, "ResampleMode", Enum.ResamplerMode.Pixelated},
            {attachment, "Visible", true}, {part, "PivotOffset", CFrame.new(2,0,0)},
            {lighting, "AmbientOcclusionIntensity", .25}, {sky, "StartDistance", 45},
        }
        local frame = 0
        game:GetService("RunService"):BindToRenderStep("Edit", 1, function()
            frame += 1
            if frame == 2 or frame == 4 then
                for _, edit in edits do
                    local item, key, value = table.unpack(edit)
                    edit[3] = item[key]
                    item[key] = value
                end
            end
        end)
    "#;
    for held in [false, true] {
        let (playback, _, scene, _, _) = record_prepared(Options { mode: "play".into(), ..Options::default() }, source, 5, false, &|engine| {
            if held {
                let lighting = crate::services::find_service(engine, engine.world().game, "Lighting").unwrap();
                crate::instance::set_attribute(&mut engine.state.borrow_mut(), &engine.reflection, lighting, crate::value::Str::from("Placed"), crate::value::Value::Bool(true));
            }
        });
        assert_eq!(scene.root().children().iter().any(|r| scene.get_by_ref(*r).unwrap().class == "Lighting"), !held);
        for (target, key, value, initial) in [
            ("Model.Part.Decal", "Rotation", json!(37.0), json!(0.0)),
            ("Model.Part.Decal", "EmissiveStrength", json!(2.0), json!(1.0)),
            ("Model.Part.Decal", "EmissiveTint", json!([0.25, 0.5, 0.75]), json!([1.0, 1.0, 1.0])),
            ("Model.Part.Decal", "ResampleMode", json!(1.0), json!(0.0)),
            ("MeshPart.SurfaceAppearance", "ResampleMode", json!(1.0), json!(0.0)),
            ("Model.Part.Attachment", "Visible", json!(true), json!(false)),
            ("Model.Part", "PivotOffset", translated(2.0, 0.0), translated(0.0, 0.0)),
            ("Lighting", "AmbientOcclusionIntensity", json!(0.25), json!(1.0)),
            ("~Lighting.Atmosphere", "StartDistance", json!(45.0), json!(0.0)),
        ] {
            check_steps(&playback, target, key, &[(2, value), (4, initial)]);
        }
    }
}

#[test]
fn bridge_mesh_assets_change_discretely_through_both_views() {
    let (playback, _, _, _) = record(r#"
        local part = Instance.new("Part", workspace)
        part.Anchored = true
        local file = Instance.new("FileMesh", part)
        file.Name = "File"
        local special = Instance.new("SpecialMesh", part)
        special.Name = "Special"
        local body = Instance.new("CharacterMesh", Instance.new("Model", workspace))
        body.Name = "Body"
        local frame = 0
        game:GetService("RunService"):BindToRenderStep("Assets", 1, function()
            frame += 1
            if frame == 1 then
                file.MeshId = "rbxassetid://11"
                file.TextureId = "rbxassetid://12"
                special.MeshType = Enum.MeshType.Sphere
                special.Scale = Vector3.new(2,3,4)
                special.Offset = Vector3.new(1,2,3)
            end
            for _, key in {"Mesh", "BaseTexture", "OverlayTexture"} do
                if frame <= 2 then body[key.."Id"] = if frame == 1 then 10 else 30 end
                if frame == 3 then body[key.."Content"] = Content.fromUri("rbxassetid://50") end
            end
        end)
    "#, 4);
    for (target, key, value) in [
        ("Part.File", "MeshContent", json!("rbxassetid://11")),
        ("Part.File", "TextureContent", json!("rbxassetid://12")),
        ("Part.Special", "MeshType", json!(3.0)),
        ("Part.Special", "Scale", json!([2.0, 3.0, 4.0])),
        ("Part.Special", "Offset", json!([1.0, 2.0, 3.0])),
    ] {
        check_steps(&playback, target, key, &[(1, value)]);
    }
    for key in ["MeshId", "BaseTextureId", "OverlayTextureId"] {
        check_steps(&playback, "Model.Body", key, &[(1, json!(10.0)), (2, json!(30.0)), (3, json!(50.0))]);
    }
}

#[test]
fn bridge_enums_step_on_adjacent_frames_while_brightness_interpolates() {
    let (playback, _, scene, _) = record(r#"
        local part = Instance.new("Part", workspace)
        part.Anchored = true
        part.Material = Enum.Material.Plastic
        local dust = Instance.new("ParticleEmitter", part)
        local layout = Instance.new("UIListLayout", Instance.new("SurfaceGui", part))
        local light = Instance.new("PointLight", part)
        local frame = 0
        game:GetService("RunService"):BindToRenderStep("Swap", 1, function()
            frame += 1
            part.Material = if frame == 1 then Enum.Material.Neon else Enum.Material.Glass
            dust.FlipbookMode = if frame == 1 then Enum.ParticleFlipbookMode.OneShot else Enum.ParticleFlipbookMode.PingPong
            layout.FillDirection = if frame == 1 then Enum.FillDirection.Horizontal else Enum.FillDirection.Vertical
            light.Brightness = frame + 1
        end)
    "#, 2);
    assert_eq!(instance(&scene, &["Part"]).properties.get(&"Material".into()), Some(&Variant::Enum(rbx_dom_weak::types::Enum::from_u32(256))));
    for (target, key, first, second) in [
        ("Part", "Material", 288.0, 1568.0),
        ("Part.ParticleEmitter", "FlipbookMode", 1.0, 2.0),
        ("Part.SurfaceGui.UIListLayout", "FillDirection", 0.0, 1.0),
    ] {
        check_steps(&playback, target, key, &[(1, json!(first)), (2, json!(second))]);
    }
    assert_eq!(find(&playback["tweens"], |t| t["target"] == "Part.PointLight" && t["property"] == "Brightness").len(), 1);
}

#[test]
fn bridge_paths_distinguish_named_nil_and_quoted_children_from_detach() {
    let (playback, _, scene, _) = record(r#"
        local root = Instance.new("Part", workspace)
        root.Name = "nil"
        root.Anchored = true
        local function folder(parent, name)
            local f = Instance.new("Folder", parent)
            f.Name = name
            return f
        end
        local a = folder(root, "a\"']")
        local b = folder(a, "b\"]']]=]end]=")
        local leaf = Instance.new("Attachment", b)
        leaf.Name = "Leaf"
        local dot = Instance.new("Attachment", root)
        dot.Name = "A.B"
        local moved = Instance.new("Highlight", workspace)
        moved.Name = "Moved"
        local box = Instance.new("SelectionBox", workspace)
        local frame = 0
        game:GetService("RunService"):BindToRenderStep("Refs", 1, function()
            frame += 1
            moved.Parent = if frame == 1 then root else nil
            box.Adornee = if frame == 1 then root else nil
            leaf.Position = Vector3.new(frame,0,0)
            dot.Position = leaf.Position
        end)
    "#, 2);
    let root = r#"["nil"]"#;
    let leaf = r#"["nil"][=[a"']]=][==[b"]']]=]end]=]==].Leaf"#;
    instance(&scene, &["nil", "a\"']", "b\"]']]=]end]=", "Leaf"]);
    assert_eq!(parents(&playback, "Moved"), [(0.01667, root.into()), (0.03333, String::new())]);
    check_steps(&playback, "SelectionBox", "Adornee", &[(1, json!(root)), (2, Json::Null)]);
    for target in [leaf, r#"["nil"]["A.B"]"#] {
        assert_eq!(find(&playback["motion"], |m| m["target"] == target).len(), 1, "{playback}");
    }
}

#[test]
fn bridge_joint_offsets_and_switches_are_separate_from_solved_motion() {
    let (playback, _, _, _) = record(r#"
        local function mesh(name)
            local p = Instance.new("MeshPart", workspace)
            p.Name = name
            p.Anchored = true
            return p
        end
        local joints = {}
        for _, name in {"Motor6D", "Weld", "ManualWeld"} do
            local joint = Instance.new(name, workspace)
            joint.Name = name
            joint.Part0 = mesh(name.."A")
            joint.Part1 = mesh(name.."B")
            table.insert(joints, joint)
        end
        local frame = 0
        game:GetService("RunService"):BindToRenderStep("Offsets", 1, function()
            frame += 1
            for _, joint in joints do
                if frame == 2 then
                    joint.C0 = CFrame.new(2,0,0)
                    joint.C1 = CFrame.new(0,3,0)
                elseif frame == 4 then joint.Enabled = false end
            end
            joints[1].Transform = CFrame.new(frame,0,0)
        end)
    "#, 5);
    for target in ["Motor6D", "Weld", "ManualWeld"] {
        check_steps(&playback, target, "C0", &[(2, translated(2.0, 0.0))]);
        check_steps(&playback, target, "C1", &[(2, translated(0.0, 3.0))]);
        check_steps(&playback, target, "Enabled", &[(4, json!(false))]);
    }
    check_steps(&playback, "Motor6D", "Transform", &[]);
}

#[test]
fn bridge_adornment_fields_restore_and_late_boxes_leave_the_scene() {
    let blue = json!([0.05098, 0.41176, 0.67451]);
    let mut edits = vec![
        ("SelectionBox", "Color3", "Color3.new(1,0,0)", json!([1.0, 0.0, 0.0]), blue.clone()),
        ("SelectionBox", "Transparency", ".5", json!(0.5), json!(0.0)),
        ("SelectionBox", "Visible", "false", json!(false), json!(true)),
        ("SelectionBox", "LineThickness", ".25", json!(0.25), json!(0.15)),
        ("SelectionPointLasso", "Point", "Vector3.new(1,2,3)", json!([1.0, 2.0, 3.0]), json!([0.0, 0.0, 0.0])),
        ("SurfaceSelection", "TargetSurface", "Enum.NormalId.Top", json!(1.0), json!(0.0)),
        ("Handles", "Style", "Enum.HandlesStyle.Movement", json!(1.0), json!(0.0)),
        ("BoxHandleAdornment", "AlwaysOnTop", "true", json!(true), json!(false)),
        ("BoxHandleAdornment", "CFrame", "CFrame.new(1,0,0)", translated(1.0, 0.0), translated(0.0, 0.0)),
        ("BoxHandleAdornment", "SizeRelativeOffset", "Vector3.new(1,0,0)", json!([1.0, 0.0, 0.0]), json!([0.0, 0.0, 0.0])),
        ("BoxHandleAdornment", "ZIndex", "3", json!(3.0), json!(-1.0)),
        ("BoxHandleAdornment", "Size", "Vector3.new(1,2,3)", json!([1.0, 2.0, 3.0]), json!([1.0, 1.0, 1.0])),
        ("CylinderHandleAdornment", "Angle", "180", json!(180.0), json!(360.0)),
        ("CylinderHandleAdornment", "InnerRadius", ".25", json!(0.25), json!(0.0)),
        ("ConeHandleAdornment", "Hollow", "true", json!(true), json!(false)),
        ("PyramidHandleAdornment", "Sides", "6", json!(6.0), json!(4.0)),
        ("PyramidHandleAdornment", "Size", "2", json!(2.0), json!(1.0)),
        ("LineHandleAdornment", "Length", "4", json!(4.0), json!(5.0)),
        ("LineHandleAdornment", "Thickness", "2", json!(2.0), json!(1.0)),
        ("ImageHandleAdornment", "ImageContent", "Content.fromUri('rbxassetid://9')", json!("rbxassetid://9"), json!("rbxasset://textures/SurfacesDefault.png")),
        ("ImageHandleAdornment", "Size", "Vector2.new(2,3)", json!([2.0, 3.0]), json!([1.0, 1.0])),
        ("WireframeHandleAdornment", "Scale", "Vector3.new(2,2,2)", json!([2.0, 2.0, 2.0]), json!([1.0, 1.0, 1.0])),
    ];
    for class in ["SelectionBox", "SelectionSphere"] {
        edits.push((class, "SurfaceColor3", "Color3.new(0,1,0)", json!([0.0, 1.0, 0.0]), blue.clone()));
        edits.push((class, "SurfaceTransparency", ".4", json!(0.4), json!(1.0)));
    }
    for class in ["BoxHandleAdornment", "SphereHandleAdornment", "CylinderHandleAdornment", "ConeHandleAdornment", "PyramidHandleAdornment", "ImageHandleAdornment"] {
        edits.push((class, "DoubleSided", "true", json!(true), json!(false)));
        if class != "ImageHandleAdornment" {
            edits.push((class, "Shading", "Enum.AdornShading.Shaded", json!(1.0), json!(0.0)));
        }
    }
    for class in ["SphereHandleAdornment", "CylinderHandleAdornment", "ConeHandleAdornment"] {
        edits.push((class, "Radius", "3", json!(3.0), json!(if class == "ConeHandleAdornment" { 0.5 } else { 1.0 })));
    }
    for class in ["CylinderHandleAdornment", "ConeHandleAdornment", "PyramidHandleAdornment"] {
        edits.push((class, "Height", "4", json!(4.0), json!(if class == "CylinderHandleAdornment" { 1.0 } else { 2.0 })));
    }
    let rows: String = edits.iter().map(|(class, key, value, ..)| format!("{{'{class}', '{key}', {value}}},\n")).collect();
    let (playback, _, scene, _) = record(&r#"
        local part = Instance.new("Part", workspace)
        part.Anchored = true
        local edits = { ROWS }
        local objects = {}
        for _, row in edits do
            local class = row[1]
            if not objects[class] then
                local object = Instance.new(class)
                object.Name = class
                if class ~= "SelectionPointLasso" then object.Adornee = part end
                object.Parent = workspace
                objects[class] = object
            end
        end
        local late = Instance.new("SelectionBox")
        late.Name = "Late"
        late.Adornee = part
        local frame = 0
        game:GetService("RunService"):BindToRenderStep("Adorn", 1, function()
            frame += 1
            if frame == 2 then late.Parent = part elseif frame == 3 then late.Parent = nil end
            if frame == 2 or frame == 4 then
                for _, row in edits do
                    local object, key, value = objects[row[1]], row[2], row[3]
                    row[3] = object[key]
                    object[key] = value
                end
            end
        end)
    "#.replace("ROWS", &rows), 5);
    for (class, key, _, value, initial) in edits {
        instance(&scene, &[class]);
        check_steps(&playback, class, key, &[(2, value), (4, initial)]);
    }
    assert_eq!(parents(&playback, "Part.Late"), [(0.0, String::new()), (0.03333, "Part".into()), (0.05, String::new())]);
}

pub(super) const EFFECT_FADES: &str = r#"
    local part = Instance.new("Part", workspace)
    part.Anchored = true
    local decal = Instance.new("Decal", part)
    part.Transparency = .2
    decal.Transparency = .2
    local effects = {}
    local sequence = NumberSequence.new({NumberSequenceKeypoint.new(0,.2,.1), NumberSequenceKeypoint.new(1,.2,.1)})
    for _, class in {"ParticleEmitter", "Beam", "Trail", "Fire", "Explosion"} do
        local effect = Instance.new(class)
        effect.Name = class
        if class ~= "Fire" and class ~= "Explosion" then effect.Transparency = sequence end
        table.insert(effects, effect)
    end
    local clear = Instance.new("ParticleEmitter")
    clear.Name = "Control"
    local frame = 0
    game:GetService("RunService"):BindToRenderStep("Fade", 1, function()
        frame += 1
        local fade = ({[2]=.5, [4]=.75, [6]=0})[frame]
        if fade then
            part.LocalTransparencyModifier = fade
            decal.LocalTransparencyModifier = fade
            for _, effect in effects do
                effect.LocalTransparencyModifier = fade
                if frame == 2 then effect.Parent = part end
            end
            if frame == 2 then clear.Parent = part end
        end
    end)
"#;

#[test]
fn bridge_effect_fades_keep_authored_sequences_and_bake_only_parts_and_decals() {
    let (playback, _, scene, _) = record(EFFECT_FADES, 7);
    for class in ["ParticleEmitter", "Beam", "Trail", "Fire", "Explosion"] {
        let target = format!("Part.{class}");
        check_steps(&playback, &target, "LocalTransparencyModifier", &[(2, json!(0.5)), (4, json!(0.75)), (6, json!(0.0))]);
        if !matches!(class, "Fire" | "Explosion") {
            let item = instance(&scene, &["Part", class]);
            let Some(Variant::NumberSequence(seq)) = item.properties.get(&"Transparency".into()) else { panic!("{class}") };
            assert_eq!(seq.keypoints.len(), 2);
            assert!(seq.keypoints.iter().all(|k| k.value == 0.2 && k.envelope == 0.1));
            check_steps(&playback, &target, "Transparency", &[]);
        }
    }
    check_steps(&playback, "Part.Control", "LocalTransparencyModifier", &[]);
    for target in ["Part", "Part.Decal"] {
        check_steps(&playback, target, "LocalTransparencyModifier", &[]);
        check_steps(&playback, target, "Transparency", &[(2, json!(0.6)), (4, json!(0.8)), (6, json!(0.2))]);
    }
}
