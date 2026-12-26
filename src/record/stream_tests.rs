//! A streaming recorder's takes against the recording it writes (stream.rs): applied in order, the takes are that
//! recording.

#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use mlua::prelude::*;
use serde_json::{Map, Value as Json};

use super::{DeltaAction, DeltaTarget, DeltaValue, LiveDeltaFrame, Recorder, StreamOptions, Streamed};
use crate::{
    Engine, Options,
    lua::{self as engine_lua, globals::CallOutcome},
    scheduler,
};

/// A part that moves every frame, a part made under it that stays put and later moves on its own, a beam between an
/// attachment of each (one reference to an instance of an earlier take), an emitter switched on, a part that comes and
/// goes, a write that changes once.
const SCRIPT: &str = r#"
local a = Instance.new("Part")
a.Name = "A"
a.Anchored = true
a.Parent = workspace
local a0 = Instance.new("Attachment")
a0.Name = "A0"
a0.Parent = a
local emitter = Instance.new("ParticleEmitter")
emitter.Enabled = false
emitter.Parent = a
local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    a.CFrame = CFrame.new(frame, 5, 0)
    if frame == 3 then
        local b = Instance.new("Part")
        b.Name = "B"
        b.Anchored = true
        b.CFrame = CFrame.new(0, 10, 0)
        b.Parent = a
        local b1 = Instance.new("Attachment")
        b1.Name = "B1"
        b1.Parent = b
        local beam = Instance.new("Beam")
        beam.Attachment0 = a0
        beam.Attachment1 = b1
        beam.Parent = a
    end
    if frame == 4 then
        emitter.Enabled = true
    end
    if frame >= 6 then
        a.B.CFrame = CFrame.new(0, 10, frame)
    end
    if frame == 8 then
        local c = Instance.new("Part")
        c.Name = "C"
        c.Parent = workspace
    end
    if frame == 10 then
        a.Transparency = 0.5
    end
    if frame == 12 then
        workspace.C:Destroy()
    end
end)
"#;

/// The script run `frames` frames, taken after each; the takes and the recording written at the end.
fn takes(frames: u32) -> (Vec<Streamed>, Json, rbx_dom_weak::WeakDom) {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let recorder = Recorder::install(&engine, 60.0);
    recorder.stream();
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Harness")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
    let function = lua.load(SCRIPT).set_name("=Harness").set_environment(env).into_function().expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("harness failed: {message}");
    }
    let mut taken = Vec::new();
    recorder.sample(&engine, 0);
    taken.push(recorder.take().expect("a take"));
    for frame in 1..=frames {
        scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("frame");
        recorder.sample(&engine, frame);
        taken.push(recorder.take().expect("a take"));
    }
    let temp = crate::test_temp::Temp::new("stream-test");
    let out = temp.join("out");
    recorder.write(&engine, &out, Map::new()).expect("write");
    let playback: Json = serde_json::from_str(&std::fs::read_to_string(out.join("playback.json")).unwrap()).unwrap();
    let scene = rbx_binary::from_reader(std::fs::read(out.join("scene.rbxm")).unwrap().as_slice()).expect("scene.rbxm");
    drop(lua);
    engine.teardown();
    (taken, playback, scene)
}

/// The instance at a dotted path of plain names (the test's names hold no dots).
fn at_path(dom: &rbx_dom_weak::WeakDom, path: &str) -> rbx_dom_weak::types::Ref {
    let mut current = dom.root_ref();
    for name in path.split('.').filter(|name| !name.is_empty()) {
        current = dom.get_by_ref(current).unwrap().children().iter().copied().find(|&child| dom.get_by_ref(child).unwrap().name == name).unwrap_or_else(|| panic!("no {path}"));
    }
    current
}

/// The tree as (depth, class, name) in order, and each Ref property as the path of what it names.
fn shape(dom: &rbx_dom_weak::WeakDom) -> Vec<String> {
    fn path_of(dom: &rbx_dom_weak::WeakDom, referent: rbx_dom_weak::types::Ref) -> String {
        let mut names = Vec::new();
        let mut current = referent;
        while current != dom.root_ref() && !current.is_none() {
            let instance = dom.get_by_ref(current).unwrap();
            names.push(instance.name.to_string());
            current = instance.parent();
        }
        names.reverse();
        names.join(".")
    }
    let mut lines = Vec::new();
    let mut stack: Vec<(rbx_dom_weak::types::Ref, usize)> = dom.root().children().iter().rev().map(|&child| (child, 0)).collect();
    while let Some((referent, depth)) = stack.pop() {
        let instance = dom.get_by_ref(referent).unwrap();
        let mut refs: Vec<String> = instance
            .properties
            .iter()
            .filter_map(|(name, value)| match value {
                rbx_dom_weak::types::Variant::Ref(target) if !target.is_none() => Some(format!("{name}={}", path_of(dom, *target))),
                _ => None,
            })
            .collect();
        refs.sort();
        lines.push(format!("{}{} {} {}", " ".repeat(depth), instance.class, instance.name, refs.join(",")));
        stack.extend(instance.children().iter().rev().map(|&child| (child, depth + 1)));
    }
    lines
}

#[test]
fn the_takes_applied_in_order_are_the_written_recording() {
    let (taken, written, scene) = takes(16);
    // the scene: each take's new instances grafted where it says, its references set by path
    let mut dom = rbx_dom_weak::WeakDom::new(rbx_dom_weak::InstanceBuilder::new("DataModel"));
    let mut refs = Vec::new();
    for take in &taken {
        if let Some(bytes) = &take.scene {
            let mut fragment = rbx_binary::from_reader(bytes.as_slice()).expect("a take's scene");
            let tops: Vec<_> = fragment.root().children().to_vec();
            assert_eq!(tops.len(), take.parents.len());
            for (top, parent) in tops.into_iter().zip(&take.parents) {
                let parent = at_path(&dom, parent);
                fragment.transfer(top, &mut dom, parent);
            }
        }
        for (instance, property, named) in &take.refs {
            let (instance, named) = (at_path(&dom, instance), at_path(&dom, named));
            dom.get_by_ref_mut(instance).unwrap().properties.insert(property.as_str().into(), rbx_dom_weak::types::Variant::Ref(named));
        }
        refs.extend(take.refs.iter().cloned());
    }
    assert_eq!(shape(&dom), shape(&scene));
    assert!(refs.iter().any(|(instance, property, named)| instance.ends_with("Beam") && property == "Attachment0" && named.ends_with("A0")), "{refs:?}");
    // the playback: the takes' actions in order, each target's keys in order, the frames
    let (mut actions, mut frames) = (Vec::new(), Vec::new());
    let mut motion: Vec<(String, Vec<Json>)> = Vec::new();
    for take in &taken {
        let entries: Json = serde_json::from_slice(&take.playback).unwrap();
        actions.extend(entries["actions"].as_array().unwrap().iter().cloned());
        frames.extend(entries["frames"].as_array().unwrap().iter().cloned());
        for entry in entries["motion"].as_array().unwrap() {
            let target = entry["target"].as_str().unwrap().to_string();
            let keys = entry["keys"].as_array().unwrap().iter().cloned();
            match motion.iter_mut().find(|(kept, _)| *kept == target) {
                Some((_, kept)) => kept.extend(keys),
                None => motion.push((target, keys.collect())),
            }
        }
    }
    assert_eq!(Json::Array(actions), written["actions"]);
    assert_eq!(Json::Array(frames), written["frames"]);
    assert_eq!(written["tweens"], Json::Array(Vec::new()));
    let written_motion: Vec<(String, Vec<Json>)> = written["motion"].as_array().unwrap().iter().map(|entry| (entry["target"].as_str().unwrap().to_string(), entry["keys"].as_array().unwrap().clone())).collect();
    assert_eq!(motion, written_motion);
    // B stays put under A (pinned at 0) until it moves itself, held at its rest the frame before
    let (_, b) = motion.iter().find(|(target, _)| target == "A.B").expect("B's keys");
    assert_eq!(b[0]["at"].as_f64(), Some(0.0));
    let held = b.iter().position(|key| key["at"].as_f64() == Some(super::encode::round(5.0 / 60.0))).expect("the held key");
    assert_eq!(b[held]["cframe"], b[0]["cframe"]);
    // A moved every frame: a key each (none dropped), after its rest held at frame 0
    let (_, a) = motion.iter().find(|(target, _)| target == "A").expect("A's keys");
    assert_eq!(a.len(), 17);
}

#[test]
fn a_recorder_that_does_not_stream_hands_over_nothing() {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let recorder = Recorder::install(&engine, 60.0);
    recorder.sample(&engine, 0);
    assert!(recorder.take().is_none());
    assert!(recorder.take_typed().is_none());
    drop(lua);
    engine.teardown();
}

fn run_script_typed(script_src: &str, frames: u32, options: StreamOptions) -> (Vec<LiveDeltaFrame>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let recorder = Recorder::install(&engine, 60.0);
    recorder.stream_with(options);
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Harness")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
    let function = lua.load(script_src).set_name("=Harness").set_environment(env).into_function().expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("harness failed: {message}");
    }
    let mut taken = Vec::new();
    recorder.sample(&engine, 0);
    taken.push(recorder.take_typed().expect("a typed take"));
    for frame in 1..=frames {
        scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("frame");
        recorder.sample(&engine, frame);
        taken.push(recorder.take_typed().expect("a typed take"));
    }
    let temp = crate::test_temp::Temp::new("typed-test");
    let out = temp.join("out");
    recorder.write(&engine, &out, Map::new()).expect("write");
    let scene = std::fs::read(out.join("scene.rbxm")).unwrap();
    let playback = std::fs::read(out.join("playback.json")).unwrap();
    let camera = std::fs::read(out.join("camera.json")).unwrap();
    drop(lua);
    engine.teardown();
    (taken, scene, playback, camera)
}

fn run_script_serialized_bytes(script_src: &str, frames: u32, options: StreamOptions) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let (_, scene, playback, camera) = run_script_serialized(script_src, frames, options);
    (scene, playback, camera)
}

fn run_script_serialized(script_src: &str, frames: u32, options: StreamOptions) -> (Vec<Streamed>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let recorder = Recorder::install(&engine, 60.0);
    recorder.stream_with(options);
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Harness")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
    let function = lua.load(script_src).set_name("=Harness").set_environment(env).into_function().expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("harness failed: {message}");
    }
    let mut takes = Vec::new();
    recorder.sample(&engine, 0);
    takes.push(recorder.take().expect("a take"));
    for frame in 1..=frames {
        scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("frame");
        recorder.sample(&engine, frame);
        takes.push(recorder.take().expect("a take"));
    }
    let temp = crate::test_temp::Temp::new("ser-test");
    let out = temp.join("out");
    recorder.write(&engine, &out, Map::new()).expect("write");
    let scene = std::fs::read(out.join("scene.rbxm")).unwrap();
    let playback = std::fs::read(out.join("playback.json")).unwrap();
    let camera = std::fs::read(out.join("camera.json")).unwrap();
    drop(lua);
    engine.teardown();
    (takes, scene, playback, camera)
}

/// The takes hand over a frame's clears and emits in the script's order, as the recording they write holds them.
#[test]
fn a_frames_clears_and_emits_are_handed_over_in_the_scripts_order() {
    let (taken, _, written, _) = run_script_serialized(super::tests::CLEARS_AND_EMITS, 12, StreamOptions::default());
    let actions = taken.iter().flat_map(|take| serde_json::from_slice::<Json>(&take.playback).unwrap()["actions"].as_array().unwrap().clone()).collect();
    super::tests::assert_clears_and_emits(&Json::Array(actions));
    super::tests::assert_clears_and_emits(&serde_json::from_slice::<Json>(&written).unwrap()["actions"]);
    if !super::typed_delta_enabled() {
        return;
    }
    let (taken, _, typed, _) = run_script_typed(super::tests::CLEARS_AND_EMITS, 12, StreamOptions::default());
    assert_eq!(typed, written, "playback.json bytes differed between take_typed and take");
    let paths: Vec<&str> = taken.iter().flat_map(|take| take.instances.iter().map(|instance| &*instance.path)).collect();
    let calls = taken.iter().flat_map(|take| &take.actions).filter_map(|action| match action {
        DeltaAction::Emit { at, record_id, emit, .. } => Some(serde_json::json!({ "at": at, "target": paths[*record_id as usize], "emit": emit })),
        DeltaAction::Clear { at, record_id, .. } => Some(serde_json::json!({ "at": at, "target": paths[*record_id as usize], "clear": true })),
        _ => None,
    });
    super::tests::assert_clears_and_emits(&Json::Array(calls.collect()));
}

/// The takes hand over the velocities particles take over at the frames the written recording has them.
#[test]
fn the_velocities_particles_take_over_are_handed_over_as_written() {
    let script = super::tests::LENT_VELOCITIES.replace("SHARE", "1");
    let velocities = |actions: &[Json]| -> Vec<String> {
        let mut sets: Vec<String> = actions
            .iter()
            .flat_map(|action| ["Velocity", "RotVelocity"].map(|name| (action, name)))
            .filter(|(action, name)| !action["set"][*name].is_null())
            .map(|(action, name)| format!("{} {} {name} {}", action["at"], action["target"], action["set"][name]))
            .collect();
        sets.sort();
        sets
    };
    let (taken, _, written, _) = run_script_serialized(&script, 20, StreamOptions::default());
    let actions: Vec<Json> = taken.iter().flat_map(|take| serde_json::from_slice::<Json>(&take.playback).unwrap()["actions"].as_array().unwrap().clone()).collect();
    let whole = velocities(serde_json::from_slice::<Json>(&written).unwrap()["actions"].as_array().unwrap());
    assert_eq!(whole.len(), 6, "{whole:?}");
    assert_eq!(velocities(&actions), whole);
    if super::typed_delta_enabled() {
        let (_, _, typed, _) = run_script_typed(&script, 20, StreamOptions::default());
        assert_eq!(typed, written, "playback.json bytes differed between take_typed and take");
    }
}

/// The takes' hash tells the order of an emitter's own Clear()s and Emit()s, and nothing else of the order of a take's actions.
#[test]
fn the_takes_hash_holds_the_order_of_an_emitters_clears_and_emits() {
    if !super::typed_delta_enabled() {
        return;
    }
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let hash = |actions: &[DeltaAction]| {
        let recorder = Recorder::install(&engine, 60.0);
        recorder.stream();
        recorder.hash_takes();
        recorder.inner.borrow_mut().hash_take(&LiveDeltaFrame { actions: actions.to_vec(), ..LiveDeltaFrame::default() });
        recorder.takes_hash()
    };
    let class = rbx_dom_weak::ustr("ParticleEmitter");
    let clear = |record_id| DeltaAction::Clear { at: 0.5, record_id, class };
    let emit = |record_id, emit| DeltaAction::Emit { at: 0.5, record_id, class, emit, cframe: None, part_size: None };
    let left = hash(&[clear(1), emit(1, 3)]);
    assert!(left.is_some());
    assert_ne!(left, hash(&[emit(1, 3), clear(1)]));
    assert_ne!(hash(&[emit(1, 3), clear(1), emit(1, 4)]), hash(&[emit(1, 4), clear(1), emit(1, 3)]));
    assert_ne!(hash(&[emit(1, 3), emit(1, 4)]), hash(&[emit(1, 4), emit(1, 3)]), "each burst draws from its place in the list");
    assert_eq!(hash(&[emit(1, 3), emit(2, 4)]), hash(&[emit(2, 4), emit(1, 3)]), "another emitter's");
    assert_eq!(hash(&[clear(1), emit(2, 3)]), hash(&[emit(2, 3), clear(1)]), "another emitter's");
    assert_eq!(hash(&[clear(1), emit(2, 5), emit(1, 3)]), hash(&[emit(2, 5), clear(1), emit(1, 3)]));
    drop(lua);
    engine.teardown();
}

#[test]
fn typed_takes_match_serialized_takes_and_written_recording_byte_for_byte() {
    if !super::typed_delta_enabled() {
        return;
    }
    let (typed_takes, typed_scene, typed_pb, typed_cam) = run_script_typed(SCRIPT, 16, StreamOptions::default());
    let (ser_scene, ser_pb, ser_cam) = run_script_serialized_bytes(SCRIPT, 16, StreamOptions::default());
    assert_eq!(typed_scene, ser_scene, "scene.rbxm bytes differed between take_typed and take");
    assert_eq!(typed_pb, ser_pb, "playback.json bytes differed between take_typed and take");
    assert_eq!(typed_cam, ser_cam, "camera.json bytes differed between take_typed and take");

    // Reconstruct WeakDom directly from LiveDeltaFrame and compare tree shape & refs to scene.rbxm
    let mut dom = rbx_dom_weak::WeakDom::new(rbx_dom_weak::InstanceBuilder::new("DataModel"));
    let root = dom.root_ref();
    let mut record_refs: Vec<rbx_dom_weak::types::Ref> = Vec::new();
    let mut folders: std::collections::HashMap<&'static str, rbx_dom_weak::types::Ref> = std::collections::HashMap::new();
    let mut all_actions = Vec::new();
    let mut motion_targets: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
    for take in typed_takes {
        let base = record_refs.len();
        for inst in &take.instances {
            if let Some(folder) = inst.create_folder {
                let r = dom.insert(root, rbx_dom_weak::InstanceBuilder::new(folder.class_name).with_name(folder.name));
                folders.insert(folder.name, r);
            }
            assert_eq!(inst.record_id as usize, record_refs.len());
            let parent = match (inst.parent_record, inst.parent_folder) {
                (Some(p), _) => record_refs[p as usize],
                (None, Some(folder)) => folders[folder],
                (None, None) => root,
            };
            let r = dom.insert(parent, rbx_dom_weak::InstanceBuilder::new(&inst.class_name).with_name(&inst.name).with_properties(inst.properties.iter().cloned()));
            record_refs.push(r);
        }
        for (offset, inst) in take.instances.iter().enumerate() {
            for &(prop, target) in &inst.inline_refs {
                dom.get_by_ref_mut(record_refs[base + offset]).unwrap().properties.insert(prop, rbx_dom_weak::types::Variant::Ref(record_refs[target as usize]));
            }
        }
        for builder in take.file_roots {
            dom.insert(root, builder);
        }
        for r in &take.refs {
            dom.get_by_ref_mut(record_refs[r.source_record as usize]).unwrap().properties.insert(r.property, rbx_dom_weak::types::Variant::Ref(record_refs[r.target_record as usize]));
        }
        all_actions.extend(take.actions);
        for m in &take.motion {
            *motion_targets.entry(m.record_id).or_default() += m.keys_len as usize;
        }
    }
    let written_scene = rbx_binary::from_reader(typed_scene.as_slice()).unwrap();
    let written_pb: Json = serde_json::from_slice(&typed_pb).unwrap();
    assert_eq!(shape(&dom), shape(&written_scene));
    let written_actions = written_pb["actions"].as_array().unwrap();
    assert_eq!(all_actions.len(), written_actions.len());
    for (typed_act, written_act) in all_actions.iter().zip(written_actions) {
        if let DeltaAction::Set { property, value, .. } = typed_act {
            assert_eq!(value.to_json(), written_act["set"][property.as_str()], "DeltaValue::to_json mismatch for {property}");
        }
    }
    assert_eq!(motion_targets.len(), written_pb["motion"].as_array().unwrap().len());
}

#[test]
fn skip_screen_gui_omits_screen_guis_while_keeping_adorned_world_guis() {
    if !super::typed_delta_enabled() {
        return;
    }
    const GUI_SCRIPT: &str = r#"
local Players = game:GetService("Players")
local pg = Players.LocalPlayer:FindFirstChildOfClass("PlayerGui")
if not pg then
    pg = Instance.new("PlayerGui")
    pg.Parent = Players.LocalPlayer
end
local board = Instance.new("Part")
board.Name = "Board"
board.Anchored = true
board.Parent = workspace

local hud = Instance.new("ScreenGui")
hud.Name = "Hud"
hud.Parent = pg
local lbl = Instance.new("TextLabel")
lbl.Name = "Shimmer"
lbl.Text = "0"
lbl.Parent = hud

local portal = Instance.new("SurfaceGui")
portal.Name = "PortalSurface"
portal.Adornee = board
portal.Parent = pg
local plbl = Instance.new("TextLabel")
plbl.Name = "PortalLabel"
plbl.Text = "A"
plbl.Parent = portal

local nested = Instance.new("BillboardGui")
nested.Name = "NestedBoard"
nested.Adornee = board
nested.Parent = hud
local nlbl = Instance.new("TextLabel")
nlbl.Name = "NestedLabel"
nlbl.Text = "X"
nlbl.Parent = nested

local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    -- ScreenGui-only mutations and child churn every frame
    lbl.Text = tostring(frame)
    local popup = Instance.new("Frame")
    popup.Name = "Popup" .. tostring(frame)
    popup.Parent = hud
    if frame == 3 then
        plbl.Text = "B"
        nlbl.Text = "Y"
    end
end)
"#;
    let (takes, scene_bytes, _, _) = run_script_typed(GUI_SCRIPT, 6, StreamOptions { skip_screen_gui: true });
    let scene_dom = rbx_binary::from_reader(scene_bytes.as_slice()).unwrap();
    let tree = shape(&scene_dom);
    // ScreenGui, Shimmer, and Popup frames must NOT be recorded
    assert!(!tree.iter().any(|l| l.contains("ScreenGui") || l.contains("Shimmer") || l.contains("Popup")), "ScreenGui leaked into scene: {tree:?}");
    // Both direct SurfaceGui and nested BillboardGui adorned to Board MUST be recorded
    assert!(tree.iter().any(|l| l.contains("SurfaceGui PortalSurface")), "direct adorned SurfaceGui missing: {tree:?}");
    assert!(tree.iter().any(|l| l.contains("BillboardGui NestedBoard")), "nested adorned BillboardGui missing: {tree:?}");
    // Steady-state ScreenGui-only frames (1, 2, 4, 5, 6) must produce zero ScreenGui actions
    let mut saw_portal_update = false;
    let mut saw_nested_update = false;
    let mut id_to_name: std::collections::HashMap<u32, String> = std::collections::HashMap::new();
    for take in &takes {
        for inst in &take.instances {
            id_to_name.insert(inst.record_id, inst.name.clone());
        }
        for action in &take.actions {
            if let DeltaAction::Set { target: DeltaTarget::Record(id), property, .. } = action {
                let name = id_to_name.get(id).map(String::as_str).unwrap_or("");
                assert_ne!(name, "Shimmer", "ScreenGui TextLabel update leaked across bridge");
                if name == "PortalLabel" && property.as_str() == "Text" {
                    saw_portal_update = true;
                }
                if name == "NestedLabel" && property.as_str() == "Text" {
                    saw_nested_update = true;
                }
            }
        }
    }
    assert!(saw_portal_update, "adorned SurfaceGui update was dropped");
    assert!(saw_nested_update, "nested adorned BillboardGui update was dropped");
}

#[test]
fn nested_bone_chain_matches_serialized_take_byte_for_byte() {
    if !super::typed_delta_enabled() {
        return;
    }
    const BONE_SCRIPT: &str = r#"
local root = Instance.new("Part")
root.Name = "RigPart"
root.Anchored = true
root.CFrame = CFrame.new(1, 2, 3)
root.Parent = workspace

local bones = {}
local parent = root
for i = 1, 5 do
    local b = Instance.new("Bone")
    b.Name = "B" .. tostring(i)
    b.CFrame = CFrame.new(0, 1, 0)
    b.Parent = parent
    bones[i] = b
    parent = b
end
local tip = Instance.new("Attachment")
tip.Name = "Tip"
tip.CFrame = CFrame.new(0.5, 0, 0)
tip.Parent = parent

local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    root.CFrame = CFrame.new(frame, 2, 3) * CFrame.Angles(0, frame * 0.1, 0)
    for i = 1, 5 do
        bones[i].Transform = CFrame.Angles(frame * 0.05 * i, 0, 0)
    end
    tip.CFrame = CFrame.new(0.5, frame * 0.02, 0)
end)
"#;
    let (_, typed_scene, typed_pb, typed_cam) = run_script_typed(BONE_SCRIPT, 8, StreamOptions::default());
    let (ser_scene, ser_pb, ser_cam) = run_script_serialized_bytes(BONE_SCRIPT, 8, StreamOptions::default());
    assert_eq!(typed_scene, ser_scene);
    assert_eq!(typed_pb, ser_pb);
    assert_eq!(typed_cam, ser_cam);
}

#[test]
fn typed_delta_actions_preserve_integer_enum_and_float_values() {
    if !super::typed_delta_enabled() {
        return;
    }
    // Direct lossless round-trip check for every serde_json::Number representation
    for (sample, expect_int, expect_uint, expect_float) in [
        (serde_json::json!(-3i64), Some(-3i64), None, Some(-3.0)),
        (serde_json::json!(21u16), Some(21i64), Some(21u64), Some(21.0)),
        (serde_json::json!(u64::MAX), None, Some(u64::MAX), Some(u64::MAX as f64)),
        (serde_json::json!(0.25f64), None, None, Some(0.25)),
        (serde_json::json!(288.0f64), None, None, Some(288.0)),
    ] {
        let roundtripped = DeltaValue::from_json(&sample).to_json();
        assert_eq!(roundtripped, sample, "DeltaValue roundtrip changed JSON representation for {sample}");
        assert_eq!(roundtripped.as_i64(), expect_int);
        assert_eq!(roundtripped.as_u64(), expect_uint);
        assert_eq!(roundtripped.as_f64(), expect_float);
    }

    const VALUE_SCRIPT: &str = r#"
local Players = game:GetService("Players")
local p = Instance.new("Part")
p.Name = "PropPart"
p.Anchored = true
p.Parent = workspace
local bb = Instance.new("BillboardGui")
bb.Name = "PropBoard"
bb.Parent = p
local lbl = Instance.new("TextLabel")
lbl.Name = "PropLabel"
lbl.ZIndex = 1
lbl.Visible = true
lbl.Parent = bb

local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    if frame == 2 then
        p.Material = Enum.Material.Neon
        p.Transparency = 0.25
        lbl.Visible = false
        lbl.ZIndex = -3
        Players.LocalPlayer.TeamColor = BrickColor.new("Bright red")
    end
end)
"#;
    let (typed_takes, _, typed_pb, _) = run_script_typed(VALUE_SCRIPT, 4, StreamOptions::default());
    let written_pb: Json = serde_json::from_slice(&typed_pb).unwrap();
    let written_actions = written_pb["actions"].as_array().unwrap();
    let typed_actions: Vec<DeltaAction> = typed_takes.into_iter().flat_map(|t| t.actions).collect();
    assert_eq!(typed_actions.len(), written_actions.len());

    let mut saw_team_color_int = false;
    let mut saw_material = false;
    let mut saw_zindex = false;
    let mut saw_transparency = false;
    let mut saw_visible_bool = false;
    for (typed_act, written_act) in typed_actions.iter().zip(written_actions) {
        if let DeltaAction::Set { property, value, .. } = typed_act {
            let roundtripped = value.to_json();
            let expected = &written_act["set"][property.as_str()];
            assert_eq!(&roundtripped, expected, "JSON mismatch for {property}");
            match property.as_str() {
                "TeamColor" => {
                    assert!(matches!(value, DeltaValue::Int(21) | DeltaValue::Uint(21)), "BrickColor TeamColor lost integer tag: {value:?}");
                    assert_eq!(roundtripped.as_u64(), Some(21));
                    saw_team_color_int = true;
                }
                "Material" => {
                    assert_eq!(roundtripped.as_f64(), Some(288.0));
                    saw_material = true;
                }
                "ZIndex" => {
                    assert_eq!(roundtripped.as_f64(), Some(-3.0));
                    saw_zindex = true;
                }
                "Transparency" => {
                    assert_eq!(value, &DeltaValue::Float(0.25));
                    assert_eq!(roundtripped.as_f64(), Some(0.25));
                    saw_transparency = true;
                }
                "Visible" => {
                    assert_eq!(value, &DeltaValue::Bool(false));
                    saw_visible_bool = true;
                }
                _ => {}
            }
        }
    }
    assert!(saw_team_color_int, "missing BrickColor TeamColor action");
    assert!(saw_material, "missing Material action");
    assert!(saw_zindex, "missing ZIndex action");
    assert!(saw_transparency, "missing Transparency action");
    assert!(saw_visible_bool, "missing Visible action");
}

/// Finding 1: off-tree `Clouds` property writes before parenting to `workspace.Terrain` after frame 0
/// (and temporary unparent + modify + reparent) must be recorded identically to `walk_every_frame`.
#[test]
fn off_tree_clouds_writes_before_parenting_after_frame_zero_are_recorded() {
    const CLOUDS_SCRIPT: &str = r#"
local frame = 0
local clouds
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    if frame == 2 then
        clouds = Instance.new("Clouds")
        clouds.Cover = 0.85
        clouds.Density = 0.25
        clouds.Color = Color3.new(1, 0, 0)
        clouds.Parent = workspace.Terrain
    elseif frame == 4 then
        clouds.Parent = nil
        clouds.Cover = 0.4
        clouds.Parent = workspace.Terrain
    end
end)
"#;
    let (_, ser_pb, _) = run_script_serialized_bytes(CLOUDS_SCRIPT, 5, StreamOptions::default());
    let written_pb: Json = serde_json::from_slice(&ser_pb).unwrap();
    let written_actions = written_pb["actions"].as_array().unwrap();
    let clouds_sets: Vec<(String, Json)> = written_actions
        .iter()
        .filter(|a| a["target"].as_str() == Some("Workspace.Terrain.Clouds"))
        .flat_map(|a| {
            a["set"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(clouds_sets.iter().any(|(k, v)| k == "Cover" && v.as_f64() == Some(0.85)), "missing initial off-tree Clouds.Cover: {clouds_sets:?}");
    assert!(clouds_sets.iter().any(|(k, v)| k == "Density" && v.as_f64() == Some(0.25)), "missing initial off-tree Clouds.Density: {clouds_sets:?}");
    assert!(clouds_sets.iter().any(|(k, _)| k == "Color"), "missing initial off-tree Clouds.Color: {clouds_sets:?}");
    assert!(clouds_sets.iter().any(|(k, v)| k == "Cover" && v.as_f64() == Some(0.4)), "missing re-parented Clouds.Cover: {clouds_sets:?}");

    if !super::typed_delta_enabled() {
        return;
    }
    let (typed_takes, _, typed_pb, _) = run_script_typed(CLOUDS_SCRIPT, 5, StreamOptions::default());
    assert_eq!(typed_pb, ser_pb, "playback.json differed between take_typed and take for off-tree Clouds");
    let typed_clouds_props: Vec<String> = typed_takes
        .iter()
        .flat_map(|t| t.actions.iter())
        .filter_map(|a| match a {
            DeltaAction::Set { target: DeltaTarget::Clouds, property, .. } => Some(property.to_string()),
            _ => None,
        })
        .collect();
    assert!(typed_clouds_props.iter().any(|p| p == "Cover"), "take_typed missed Clouds.Cover: {typed_clouds_props:?}");
    assert!(typed_clouds_props.iter().any(|p| p == "Density"), "take_typed missed Clouds.Density: {typed_clouds_props:?}");
    assert!(typed_clouds_props.iter().any(|p| p == "Color"), "take_typed missed Clouds.Color: {typed_clouds_props:?}");
}

/// Finding 2: a `Visibility::Detach` instance that leaves and returns under another parent
/// (and later leaves and returns again under that new parent) must emit the current `parent_record`,
/// never its stale initial `record.parent`.
#[test]
fn detach_visibility_leave_and_return_under_new_parent_emits_current_parent_record() {
    if !super::typed_delta_enabled() {
        return;
    }
    const DETACH_SCRIPT: &str = r#"
local partA = Instance.new("Part")
partA.Name = "PartA"
partA.Anchored = true
partA.Parent = workspace

local partB = Instance.new("Part")
partB.Name = "PartB"
partB.Anchored = true
partB.Parent = workspace

local mesh = Instance.new("SpecialMesh")
mesh.Name = "MovingMesh"
mesh.Parent = partA

local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    if frame == 1 then
        mesh.Parent = nil
    elseif frame == 2 then
        mesh.Parent = partB
    elseif frame == 3 then
        mesh.Parent = nil
    elseif frame == 4 then
        mesh.Parent = partB
    end
end)
"#;
    let (typed_takes, _, _, _) = run_script_typed(DETACH_SCRIPT, 5, StreamOptions::default());
    let mut name_to_id: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    let mut mesh_parents: Vec<(Option<u32>, String)> = Vec::new();
    for take in &typed_takes {
        for inst in &take.instances {
            name_to_id.insert(inst.name.clone(), inst.record_id);
        }
        let mesh_id = name_to_id["MovingMesh"];
        for action in &take.actions {
            if let DeltaAction::Parent { record_id, parent_record, parent_path, .. } = action
                && *record_id == mesh_id
            {
                mesh_parents.push((*parent_record, parent_path.clone()));
            }
        }
    }
    let part_b_id = name_to_id["PartB"];
    assert!(!mesh_parents.is_empty(), "expected Parent actions for MovingMesh");
    let saw_part_b = mesh_parents.iter().filter(|(_, p)| p == "PartB").count();
    assert!(saw_part_b >= 2, "expected MovingMesh to return under PartB twice, got {mesh_parents:?}");
    for (parent_record, parent_path) in &mesh_parents {
        if parent_path == "PartB" {
            assert_eq!(*parent_record, Some(part_b_id), "stale parent_record emitted for PartB: {mesh_parents:?}");
        } else if parent_path.is_empty() {
            assert_eq!(*parent_record, None, "detach parent_record must be None: {mesh_parents:?}");
        }
    }
}

/// Finding 3: `R_ENGINE_TYPED_DELTA=0` disables `take_typed`, `skip_screen_gui`, and all new recorder fast paths.
#[test]
fn typed_delta_kill_switch_restores_legacy_path() {
    let exe = std::env::current_exe().expect("test executable");
    let output = std::process::Command::new(exe)
        .env("R_ENGINE_TYPED_DELTA", "0")
        .arg("--exact")
        .arg("record::stream_tests::kill_switch_child_check")
        .arg("record::stream_tests::a_reference_written_before_its_target_came_is_handed_over_with_it")
        .arg("--nocapture")
        .output()
        .expect("spawn kill_switch_child_check");
    assert!(
        output.status.success(),
        "R_ENGINE_TYPED_DELTA=0 child check failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn kill_switch_child_check() {
    if std::env::var("R_ENGINE_TYPED_DELTA").ok().as_deref().map(str::trim) != Some("0") {
        return;
    }
    assert!(!super::typed_delta_enabled(), "typed_delta_enabled() must be false when R_ENGINE_TYPED_DELTA=0");
    serialized_terrain_follows_the_recording();
    serialized_terrain_first_read_on_a_later_frame();
    wind_without_a_terrain_lookup();
    terrain_updates_spell_non_finite_numbers();
    forward_only_terrain_keeps_equal_time_edits();

    const SCRIPT_KS: &str = r#"
local Players = game:GetService("Players")
local pg = Players.LocalPlayer:FindFirstChildOfClass("PlayerGui")
if not pg then
    pg = Instance.new("PlayerGui")
    pg.Parent = Players.LocalPlayer
end
local hud = Instance.new("ScreenGui")
hud.Name = "KillSwitchHud"
hud.Parent = pg
local lbl = Instance.new("TextLabel")
lbl.Name = "Status"
lbl.Text = "A"
lbl.Parent = hud

local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    if frame == 2 then
        lbl.Text = "B"
        local c = Instance.new("Clouds")
        c.Cover = 0.7
        c.Parent = workspace.Terrain
    end
end)
"#;
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let recorder = Recorder::install(&engine, 60.0);
    // Even if caller asks for skip_screen_gui: true, R_ENGINE_TYPED_DELTA=0 forces legacy ScreenGui recording.
    recorder.stream_with(StreamOptions { skip_screen_gui: true });
    assert!(!recorder.inner.borrow().fast_paths, "fast_paths must be disabled under R_ENGINE_TYPED_DELTA=0");
    assert!(!recorder.inner.borrow().skip_screen_gui, "skip_screen_gui must be forced off under R_ENGINE_TYPED_DELTA=0");
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Harness")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
    let function = lua.load(SCRIPT_KS).set_name("=Harness").set_environment(env).into_function().expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("harness failed: {message}");
    }
    recorder.sample(&engine, 0);
    assert!(recorder.take_typed().is_none(), "take_typed() must return None when R_ENGINE_TYPED_DELTA=0");
    assert!(recorder.take().is_some(), "take() must still work when R_ENGINE_TYPED_DELTA=0");
    for frame in 1..=3 {
        scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("frame");
        recorder.sample(&engine, frame);
        assert!(recorder.take_typed().is_none(), "take_typed() must stay None on frame {frame}");
        assert!(recorder.take().is_some());
    }
    let temp = crate::test_temp::Temp::new("ks-test");
    let out = temp.join("out");
    recorder.write(&engine, &out, Map::new()).expect("write");
    let scene = rbx_binary::from_reader(std::fs::read(out.join("scene.rbxm")).unwrap().as_slice()).unwrap();
    let playback: Json = serde_json::from_str(&std::fs::read_to_string(out.join("playback.json")).unwrap()).unwrap();
    drop(lua);
    engine.teardown();

    let tree = shape(&scene);
    assert!(tree.iter().any(|l| l.contains("ScreenGui KillSwitchHud")), "R_ENGINE_TYPED_DELTA=0 must keep ScreenGui in scene.rbxm: {tree:?}");
    let actions = playback["actions"].as_array().unwrap();
    assert!(actions.iter().any(|a| a["target"].as_str() == Some("Workspace.Terrain.Clouds")), "R_ENGINE_TYPED_DELTA=0 must record off-tree Clouds: {actions:?}");
}

/// Finding 4: `needs_walk` must not skip `walk_world` when `PlayerGui` is detached (even with only an adorned
/// `BillboardGui` and `skip_screen_gui = false`), when a second `PlayerGui` takes over, or when `Teams`,
/// `Players`, or `Lighting` is detached at the DOM level.
#[test]
fn needs_walk_detects_player_gui_removal_second_player_gui_fallback_and_service_detach() {
    fn run_case(walk_always: bool, mode: &str) -> (Vec<u8>, Vec<u8>) {
        let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
        let lua = Lua::new();
        engine_lua::start(&lua, &engine).expect("start");
        let recorder = Recorder::install(&engine, 60.0);
        if walk_always {
            recorder.walk_every_frame();
        }
        recorder.stream_with(StreamOptions { skip_screen_gui: false });

        let existing_teams = crate::services::find_service(&engine, engine.world().game, "Teams");
        let players_id = crate::services::find_service(&engine, engine.world().game, "Players").unwrap();
        let lighting_id = crate::services::find_service(&engine, engine.world().game, "Lighting").unwrap();
        let (pg1, pg2, teams_id, board, tag1, tag2, adornee_name) = {
            let mut state = engine.state.borrow_mut();
            let world = engine.world();
            let part_cls = engine.reflection.class_id("Part").unwrap();
            let bb_cls = engine.reflection.class_id("BillboardGui").unwrap();
            let pg_cls = engine.reflection.class_id("PlayerGui").unwrap();
            let team_cls = engine.reflection.class_id("Team").unwrap();
            let bloom_cls = engine.reflection.class_id("BloomEffect").unwrap();
            let adornee_name = engine.reflection.name_id("Adornee").unwrap();

            let board = crate::instance::create_named(&mut state, &engine.reflection, part_cls, "Board");
            state.dom.attach(board, world.workspace);

            let local = world.local_player.expect("local player");
            let pg1 = state
                .dom
                .children_of(local)
                .iter()
                .copied()
                .find(|&c| engine.reflection.class(state.dom.at(c).class).name.as_ref() == "PlayerGui")
                .unwrap_or_else(|| {
                    let pg = crate::instance::create_named(&mut state, &engine.reflection, pg_cls, "PlayerGui");
                    state.dom.attach(pg, local);
                    pg
                });
            let tag1 = crate::instance::create_named(&mut state, &engine.reflection, bb_cls, "WorldTag");
            state.dom.attach(tag1, pg1);

            let (pg2, tag2) = if mode == "second_pg" {
                let second = crate::instance::create_named(&mut state, &engine.reflection, pg_cls, "PlayerGui");
                state.dom.attach(second, local);
                let tag2 = crate::instance::create_named(&mut state, &engine.reflection, bb_cls, "BackupTag");
                state.dom.attach(tag2, second);
                (Some(second), Some(tag2))
            } else {
                (None, None)
            };

            let teams_id = existing_teams.unwrap_or_else(|| {
                let t_svc_cls = engine.reflection.class_id("Teams").unwrap();
                let t_svc = crate::instance::create_named(&mut state, &engine.reflection, t_svc_cls, "Teams");
                state.dom.attach(t_svc, world.game);
                t_svc
            });
            let red = crate::instance::create_named(&mut state, &engine.reflection, team_cls, "Red");
            state.dom.attach(red, teams_id);

            let bloom = crate::instance::create_named(&mut state, &engine.reflection, bloom_cls, "Glow");
            state.dom.attach(bloom, lighting_id);

            (pg1, pg2, teams_id, board, tag1, tag2, adornee_name)
        };
        crate::lua::instance::set_property(&engine, tag1, adornee_name, crate::value::Value::Instance(board));
        if let Some(tag2) = tag2 {
            crate::lua::instance::set_property(&engine, tag2, adornee_name, crate::value::Value::Instance(board));
        }

        recorder.sample(&engine, 0);
        if super::typed_delta_enabled() {
            let _ = recorder.take_typed().expect("typed take");
        } else {
            let _ = recorder.take().expect("take");
        }

        {
            let mut state = engine.state.borrow_mut();
            match mode {
                "detach_pg" | "second_pg" => {
                    let _ = pg2;
                    state.dom.detach(pg1);
                }
                "detach_services" => {
                    state.dom.detach(teams_id);
                    state.dom.detach(lighting_id);
                }
                "detach_players" => {
                    state.dom.detach(players_id);
                }
                _ => unreachable!(),
            }
        }
        recorder.sample(&engine, 1);
        if super::typed_delta_enabled() {
            let _ = recorder.take_typed().expect("typed take");
        } else {
            let _ = recorder.take().expect("take");
        }

        let temp = crate::test_temp::Temp::new("nw");
        let out = temp.join("out");
        recorder.write(&engine, &out, Map::new()).expect("write");
        let scene = std::fs::read(out.join("scene.rbxm")).unwrap();
        let playback = std::fs::read(out.join("playback.json")).unwrap();
        drop(lua);
        engine.teardown();
        (scene, playback)
    }

    for mode in ["detach_pg", "second_pg", "detach_services", "detach_players"] {
        let (got_scene, got_pb) = run_case(false, mode);
        let (want_scene, want_pb) = run_case(true, mode);
        assert_eq!(got_scene, want_scene, "needs_walk diverged in scene.rbxm for mode={mode}");
        assert_eq!(
            String::from_utf8_lossy(&got_pb),
            String::from_utf8_lossy(&want_pb),
            "needs_walk diverged in playback.json for mode={mode}"
        );
    }
}

/// Finding 5: calling `sample()` twice for the same `frame` with a `take()`/`take_typed()` in between
/// must keep applied takes and `Recorder::write()` identical (lazy `ActionRef` must not read mutated values).
#[test]
fn resampling_same_frame_keeps_takes_and_written_recording_identical() {
    for use_typed in [false, true] {
        if use_typed && !super::typed_delta_enabled() {
            continue;
        }
        let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
        let lua = Lua::new();
        engine_lua::start(&lua, &engine).expect("start");
        let recorder = Recorder::install(&engine, 60.0);
        recorder.stream();

        let (part_id, beam_id, a0_id, a1_id, trans_name, att0_name) = {
            let mut state = engine.state.borrow_mut();
            let world = engine.world();
            let part_cls = engine.reflection.class_id("Part").unwrap();
            let att_cls = engine.reflection.class_id("Attachment").unwrap();
            let beam_cls = engine.reflection.class_id("Beam").unwrap();
            let p = crate::instance::create_named(&mut state, &engine.reflection, part_cls, "P");
            state.dom.attach(p, world.workspace);
            let a0 = crate::instance::create_named(&mut state, &engine.reflection, att_cls, "A0");
            state.dom.attach(a0, p);
            let a1 = crate::instance::create_named(&mut state, &engine.reflection, att_cls, "A1");
            state.dom.attach(a1, p);
            let beam = crate::instance::create_named(&mut state, &engine.reflection, beam_cls, "B");
            state.dom.attach(beam, p);
            (p, beam, a0, a1, engine.reflection.name_id("Transparency").unwrap(), engine.reflection.name_id("Attachment0").unwrap())
        };

        recorder.sample(&engine, 0);
        let mut taken_trans = Vec::new();
        let mut taken_refs = Vec::new();
        let mut record_take = |rec: &Recorder, id_to_name: &mut std::collections::HashMap<u32, String>| {
            if use_typed {
                let delta = rec.take_typed().expect("typed take");
                for inst in &delta.instances {
                    id_to_name.insert(inst.record_id, inst.name.clone());
                }
                for act in delta.actions {
                    match act {
                        DeltaAction::Set { property, value, .. } if property.as_str() == "Transparency" => {
                            taken_trans.push(value.to_json());
                        }
                        DeltaAction::SetRef { property, target_record, .. } if property.as_str() == "Attachment0" => {
                            taken_refs.push(target_record.and_then(|id| id_to_name.get(&id).cloned()));
                        }
                        _ => {}
                    }
                }
            } else {
                let streamed = rec.take().expect("take");
                let pb: Json = serde_json::from_slice(&streamed.playback).unwrap();
                for act in pb["actions"].as_array().unwrap() {
                    if let Some(v) = act["set"].get("Transparency") {
                        taken_trans.push(v.clone());
                    }
                    if let Some(v) = act["set"].get("Attachment0") {
                        taken_refs.push(v.as_str().map(|s| s.rsplit('.').next().unwrap_or(s).to_string()));
                    }
                }
            }
        };
        let mut id_to_name = std::collections::HashMap::new();
        record_take(&recorder, &mut id_to_name);

        // First sample at frame 1: Transparency = 0.25, Attachment0 = A0
        crate::lua::instance::set_property(&engine, part_id, trans_name, crate::value::Value::Number(0.25));
        crate::lua::instance::set_property(&engine, beam_id, att0_name, crate::value::Value::Instance(a0_id));
        recorder.sample(&engine, 1);
        record_take(&recorder, &mut id_to_name);

        // Second sample at the SAME frame 1: Transparency = 0.75, Attachment0 = A1
        crate::lua::instance::set_property(&engine, part_id, trans_name, crate::value::Value::Number(0.75));
        crate::lua::instance::set_property(&engine, beam_id, att0_name, crate::value::Value::Instance(a1_id));
        recorder.sample(&engine, 1);
        record_take(&recorder, &mut id_to_name);

        let temp = crate::test_temp::Temp::new("resample");
        let out = temp.join("out");
        recorder.write(&engine, &out, Map::new()).expect("write");
        let written: Json = serde_json::from_str(&std::fs::read_to_string(out.join("playback.json")).unwrap()).unwrap();
        drop(lua);
        engine.teardown();

        let written_trans: Vec<Json> = written["actions"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|a| a["set"].get("Transparency").cloned())
            .collect();
        let written_refs: Vec<Option<String>> = written["actions"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|a| a["set"].get("Attachment0").map(|v| v.as_str().map(|s| s.rsplit('.').next().unwrap_or(s).to_string())))
            .collect();
        assert_eq!(taken_trans, written_trans, "use_typed={use_typed}: Transparency takes diverged from written playback.json");
        assert_eq!(taken_refs, written_refs, "use_typed={use_typed}: Attachment0 takes diverged from written playback.json");
    }
}

/// A reference written while what it names is out of the scene is set to none, and to that at the frame it comes, unless the property
/// was written again before or in that frame; the written recording names it from the write on. One the scene file holds comes in
/// `refs` with the take that brings what it names. Without typed takes too (the kill switch's child runs it).
#[test]
fn a_reference_written_before_its_target_came_is_handed_over_with_it() {
    const SCRIPT: &str = r#"
        local Base = Instance.new("Part")
        Base.Name, Base.Anchored = "Base", true
        local Waits, Drops, Turns, First, Held = Instance.new("Beam"), Instance.new("Beam"), Instance.new("Beam"), Instance.new("Beam"), Instance.new("Beam")
        Waits.Name, Drops.Name, Turns.Name, First.Name, Held.Name = "Waits", "Drops", "Turns", "First", "Held"
        Waits.Parent, Drops.Parent, Turns.Parent, First.Parent, Held.Parent = Base, Base, Base, Base, Base
        local Here = Instance.new("Attachment")
        Here.Name, Here.Parent = "Here", Base
        local Late = Instance.new("Part")
        Late.Name, Late.Anchored = "Late", true
        local There = Instance.new("Attachment")
        There.Name, There.Parent = "There", Late
        First.Attachment0, Held.Attachment0 = There, There
        Base.Parent = workspace
        task.spawn(function()
            task.wait()
            Waits.Attachment0, Drops.Attachment0, Turns.Attachment0, First.Attachment0 = There, There, There, Here
            task.wait()
            Drops.Attachment0 = nil
            task.wait()
            Late.Parent, Turns.Attachment0 = workspace, Here
        end)
    "#;
    let held = vec![("Base.Held".to_string(), "Attachment0".to_string(), "Late.There".to_string())];
    let sets = |playback: &[u8], beam: &str| -> Vec<(f64, Json)> {
        let playback: Json = serde_json::from_slice(playback).unwrap();
        let actions = playback["actions"].as_array().unwrap();
        let of_beam = actions.iter().filter(|action| action["target"] == beam);
        of_beam.filter_map(|action| Some((action["at"].as_f64().unwrap(), action["set"].get("Attachment0")?.clone()))).collect()
    };
    let names = |sets: &[(f64, Json)]| sets.iter().map(|(_, named)| named.clone()).collect::<Vec<_>>();
    let (takes, _, playback, _) = run_script_serialized(SCRIPT, 6, StreamOptions::default());
    let taken = |beam: &str| takes.iter().flat_map(|take| sets(&take.playback, beam)).collect::<Vec<_>>();
    assert_eq!(takes.iter().flat_map(|take| take.refs.iter().cloned()).collect::<Vec<_>>(), held);
    let came = takes.iter().position(|take| !take.refs.is_empty()).unwrap();
    assert!(came > 0 && takes[came].scene.is_some(), "with the take that brings it");
    assert_eq!(taken("Base.Waits"), [(takes[1].time, Json::Null), (takes[came].time, "Late.There".into())]);
    assert_eq!(names(&taken("Base.Drops")), [Json::Null, Json::Null]);
    assert_eq!(names(&taken("Base.Turns")), [Json::Null, "Base.Here".into()]);
    assert_eq!(names(&taken("Base.First")), ["Base.Here"]);
    assert_eq!(names(&sets(&playback, "Base.Waits")), ["Late.There"]);
    assert_eq!(names(&sets(&playback, "Base.Turns")), ["Late.There", "Base.Here"]);
    assert_eq!(names(&sets(&playback, "Base.First")), ["Base.Here"]);
    assert_eq!((taken("Base.Held"), sets(&playback, "Base.Held")), (Vec::new(), Vec::new()));
    if super::typed_delta_enabled() {
        let (typed, ..) = run_script_typed(SCRIPT, 6, StreamOptions::default());
        let paths: Vec<String> = typed.iter().flat_map(|take| take.instances.iter().map(|instance| instance.path.to_string())).collect();
        let refs: Vec<_> = typed.iter().flat_map(|take| &take.refs).map(|r| (paths[r.source_record as usize].clone(), r.property.to_string(), paths[r.target_record as usize].clone())).collect();
        assert_eq!(refs, held);
        for beam in ["Base.Waits", "Base.Drops", "Base.Turns", "Base.First", "Base.Held"] {
            let actions = typed.iter().flat_map(|take| &take.actions);
            let set: Vec<(f64, Json)> = actions
                .filter_map(|action| match action {
                    DeltaAction::SetRef { at, record_id, property, target_record } if paths[*record_id as usize] == beam && property == "Attachment0" => {
                        Some((*at, target_record.map_or(Json::Null, |found| paths[found as usize].as_str().into())))
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(set, taken(beam), "{beam} in a typed take");
        }
    }
}

/// References to instances not in the scene yet are looked up by who names and by what is named: over a run, each is taken out once and
/// each instance that comes in while some wait is looked at once, however often what they name was written over. One take that covers
/// several frames sets them at the frame what they name came in.
#[test]
fn a_reference_written_before_its_target_came_is_looked_up_once() {
    const BEAMS: usize = 2000;
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let recorder = Recorder::install(&engine, 60.0);
    recorder.stream();
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Harness")
    };
    let source = format!(
        r#"
        local Holder, Ends, Beams, Attachments = Instance.new("Part"), Instance.new("Part"), {{}}, {{}}
        Holder.Anchored, Ends.Anchored = true, true
        for I = 1, {BEAMS} do
            Beams[I], Attachments[I] = Instance.new("Beam"), Instance.new("Attachment")
            Beams[I].Parent, Attachments[I].Parent = Holder, Ends
        end
        Holder.Parent = workspace
        task.spawn(function()
            task.wait()
            for I, Beam in Beams do Beam.Attachment0 = Attachments[1] end
            task.wait()
            for I, Beam in Beams do Beam.Attachment0 = Attachments[I] end
            task.wait()
            Ends.Parent = workspace
        end)"#
    );
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
    let function = lua.load(source).set_name("=Harness").set_environment(env).into_function().expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("harness failed: {message}");
    }
    let steps = || super::stream::PENDING_STEPS.with(std::cell::Cell::get);
    let before = steps();
    let mut takes = Vec::new();
    for frame in 0..=5 {
        if frame > 0 {
            scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("frame");
        }
        recorder.sample(&engine, frame);
        // (Ends comes at frame 3, and the last take covers 3 to 5)
        if !(3..5).contains(&frame) {
            takes.push(recorder.take().expect("a take"));
        }
    }
    drop(lua);
    engine.teardown();
    // the new records: Ends and what is under it
    assert_eq!(steps() - before, BEAMS + (1 + BEAMS));
    assert!(takes.iter().all(|take| take.refs.is_empty()));
    let last: Json = serde_json::from_slice(&takes.last().unwrap().playback).unwrap();
    let sets: Vec<&Json> = last["actions"].as_array().unwrap().iter().filter(|action| action["set"].get("Attachment0").is_some_and(Json::is_string)).collect();
    assert_eq!((sets.len(), last["frames"].as_array().unwrap().len()), (BEAMS, 3));
    assert!(sets.iter().all(|set| set["at"] == last["frames"][0]), "at the frame Ends came in");
}

/// Finding 6: `skip_screen_gui = true` must not descend through `Walk::Skip` (`Configuration`, `LocalScript`)
/// or `Walk::Closed` (`Humanoid`) containers inside a `ScreenGui`, matching `skip_screen_gui = false`.
#[test]
fn skip_screen_gui_respects_walk_skip_and_closed_containers() {
    if !super::typed_delta_enabled() {
        return;
    }
    const CONTAINER_SCRIPT: &str = r#"
local Players = game:GetService("Players")
local pg = Players.LocalPlayer:FindFirstChildOfClass("PlayerGui")
if not pg then
    pg = Instance.new("PlayerGui")
    pg.Parent = Players.LocalPlayer
end
local board = Instance.new("Part")
board.Name = "Board"
board.Anchored = true
board.Parent = workspace

local hud = Instance.new("ScreenGui")
hud.Name = "Hud"
hud.Parent = pg

local cfg = Instance.new("Configuration")
cfg.Name = "Config"
cfg.Parent = hud
local b_cfg = Instance.new("BillboardGui")
b_cfg.Name = "SkippedConfigBoard"
b_cfg.Adornee = board
b_cfg.Parent = cfg

local scr = Instance.new("LocalScript")
scr.Name = "Script"
scr.Parent = hud
local b_scr = Instance.new("BillboardGui")
b_scr.Name = "SkippedScriptBoard"
b_scr.Adornee = board
b_scr.Parent = scr

local hum = Instance.new("Humanoid")
hum.Name = "ClosedHum"
hum.Parent = hud
local b_hum = Instance.new("BillboardGui")
b_hum.Name = "ClosedHumBoard"
b_hum.Adornee = board
b_hum.Parent = hum

local frame = Instance.new("Frame")
frame.Name = "OpenFrame"
frame.Parent = hud
local b_ok = Instance.new("BillboardGui")
b_ok.Name = "AllowedBoard"
b_ok.Adornee = board
b_ok.Parent = frame
"#;
    let (_, skipped_scene, _, _) = run_script_typed(CONTAINER_SCRIPT, 2, StreamOptions { skip_screen_gui: true });
    let (_, full_scene, _, _) = run_script_typed(CONTAINER_SCRIPT, 2, StreamOptions { skip_screen_gui: false });
    let skipped_tree = shape(&rbx_binary::from_reader(skipped_scene.as_slice()).unwrap());
    let full_tree = shape(&rbx_binary::from_reader(full_scene.as_slice()).unwrap());

    let world_boards = |tree: &[String]| -> Vec<String> {
        tree.iter().filter(|l| l.contains("BillboardGui")).cloned().collect()
    };
    assert_eq!(world_boards(&skipped_tree), world_boards(&full_tree), "skip_screen_gui diverged on nested world GUIs");
    assert!(skipped_tree.iter().any(|l| l.contains("BillboardGui AllowedBoard")), "AllowedBoard missing: {skipped_tree:?}");
    assert!(!skipped_tree.iter().any(|l| l.contains("SkippedConfigBoard")), "Walk::Skip Configuration leaked: {skipped_tree:?}");
    assert!(!skipped_tree.iter().any(|l| l.contains("SkippedScriptBoard")), "Walk::Skip LocalScript leaked: {skipped_tree:?}");
    assert!(!skipped_tree.iter().any(|l| l.contains("ClosedHumBoard")), "Walk::Closed Humanoid leaked: {skipped_tree:?}");
}

/// Finding 7: `player_gui_no_world` advances its checked epoch after verifying a mutated `ScreenGui`
/// holds no world GUIs and prunes destroyed `ScreenGui`s so the cache stays bounded.
#[test]
fn player_gui_no_world_prunes_destroyed_screen_guis_and_advances_cache_epoch() {
    if !super::typed_delta_enabled() {
        return;
    }
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let recorder = Recorder::install(&engine, 60.0);
    recorder.stream_with(StreamOptions { skip_screen_gui: true });

    let (pg, hud1, hud2, frame_cls, sg_cls) = {
        let mut state = engine.state.borrow_mut();
        let world = engine.world();
        let local = world.local_player.expect("local player");
        let pg_cls = engine.reflection.class_id("PlayerGui").unwrap();
        let sg_cls = engine.reflection.class_id("ScreenGui").unwrap();
        let frame_cls = engine.reflection.class_id("Frame").unwrap();
        let pg = state
            .dom
            .children_of(local)
            .iter()
            .copied()
            .find(|&c| engine.reflection.class(state.dom.at(c).class).name.as_ref() == "PlayerGui")
            .unwrap_or_else(|| {
                let id = crate::instance::create_named(&mut state, &engine.reflection, pg_cls, "PlayerGui");
                state.dom.attach(id, local);
                id
            });
        let hud1 = crate::instance::create_named(&mut state, &engine.reflection, sg_cls, "Hud1");
        state.dom.attach(hud1, pg);
        let hud2 = crate::instance::create_named(&mut state, &engine.reflection, sg_cls, "Hud2");
        state.dom.attach(hud2, pg);
        (pg, hud1, hud2, frame_cls, sg_cls)
    };
    recorder.sample(&engine, 0);
    let _ = recorder.take_typed();
    let epoch0 = recorder.inner.borrow().player_gui_no_world[&hud1];

    // Frame 1: mutate Hud1 (still no world GUI) -> needs_walk checks Hud1 and advances its cached epoch
    {
        let mut state = engine.state.borrow_mut();
        let child = crate::instance::create_named(&mut state, &engine.reflection, frame_cls, "F1");
        state.dom.attach(child, hud1);
    }
    recorder.sample(&engine, 1);
    let _ = recorder.take_typed();
    let epoch1 = recorder.inner.borrow().player_gui_no_world[&hud1];
    assert!(epoch1 > epoch0, "Hud1 cached epoch did not advance after verification ({epoch0} -> {epoch1})");
    assert!(engine.state.borrow().dom.shape_mark(hud1) < epoch1, "Hud1 would be re-walked on next PlayerGui edit");

    // Frames 2..40: spawn and destroy many temporary ScreenGuis -> cache must prune destroyed ids
    for f in 2..=40u32 {
        let temp = {
            let mut state = engine.state.borrow_mut();
            let sg = crate::instance::create_named(&mut state, &engine.reflection, sg_cls, &format!("Temp{f}"));
            state.dom.attach(sg, pg);
            sg
        };
        recorder.sample(&engine, f);
        let _ = recorder.take_typed();
        {
            let mut state = engine.state.borrow_mut();
            state.dom.detach(temp);
            let f2 = crate::instance::create_named(&mut state, &engine.reflection, frame_cls, &format!("T{f}"));
            state.dom.attach(f2, hud2);
        }
    }
    recorder.sample(&engine, 41);
    let _ = recorder.take_typed();
    let live_count = engine.state.borrow().dom.children_of(pg).len();
    let cache_len = recorder.inner.borrow().player_gui_no_world.len();
    assert!(cache_len <= live_count * 2 + 16, "player_gui_no_world leaked destroyed ScreenGuis: cache={cache_len}, live={live_count}");

    drop(lua);
    engine.teardown();
}

/// A NaN `Camera.FieldOfView` reaches `DeltaCameraKey.fov` as it is: r-object applies its own rule.
#[test]
fn non_finite_camera_fov_is_carried_in_typed_take() {
    if !super::typed_delta_enabled() {
        return;
    }
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let recorder = Recorder::install(&engine, 60.0);
    recorder.stream();
    let (cam_id, fov_name) = {
        let cam = crate::world::camera::current(&engine).expect("camera");
        (cam, engine.reflection.name_id("FieldOfView").unwrap())
    };
    crate::lua::instance::set_property(&engine, cam_id, fov_name, crate::value::Value::Number(f64::NAN));
    recorder.sample(&engine, 0);
    let delta = recorder.take_typed().expect("typed take");
    assert!(!delta.camera.is_empty(), "expected camera key on frame 0");
    for key in &delta.camera {
        assert!(key.fov.is_nan(), "DeltaCameraKey.fov: {}", key.fov);
    }
    drop(lua);
    engine.teardown();
}

/// N2: when `Lighting` is replaced at the DOM level after frame 0, the dirty skip must still pass writes on
/// the current `Lighting` service (not only the install-time `Lighting` id).
#[test]
fn dirty_skip_records_writes_on_dom_replaced_lighting() {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let recorder = Recorder::install(&engine, 60.0);
    recorder.stream();

    let old_lighting = crate::services::find_service(&engine, engine.world().game, "Lighting").expect("Lighting");
    recorder.sample(&engine, 0);
    if super::typed_delta_enabled() {
        let _ = recorder.take_typed().expect("typed take");
    } else {
        let _ = recorder.take().expect("take");
    }

    let (new_lighting, clock_name) = {
        let mut state = engine.state.borrow_mut();
        let lighting_cls = engine.reflection.class_id("Lighting").unwrap();
        let clock_name = engine.reflection.name_id("ClockTime").unwrap();
        state.dom.detach(old_lighting);
        let replacement = crate::instance::create_named(&mut state, &engine.reflection, lighting_cls, "Lighting");
        state.dom.attach(replacement, engine.world().game);
        (replacement, clock_name)
    };
    crate::lua::instance::set_property(&engine, new_lighting, clock_name, crate::value::Value::Number(16.0));
    recorder.sample(&engine, 1);

    if super::typed_delta_enabled() {
        let delta = recorder.take_typed().expect("typed take");
        let saw_clock = delta.actions.iter().any(|a| {
            matches!(a, DeltaAction::Set { target: DeltaTarget::Lighting, property, value, .. } if property.as_str() == "ClockTime" && value.to_json().as_f64() == Some(16.0))
        });
        assert!(saw_clock, "take_typed dropped ClockTime=16 on DOM-replaced Lighting: {:?}", delta.actions);
    } else {
        let _ = recorder.take().expect("take");
    }

    let temp = crate::test_temp::Temp::new("n2-lighting");
    let out = temp.join("out");
    recorder.write(&engine, &out, Map::new()).expect("write");
    let pb: Json = serde_json::from_str(&std::fs::read_to_string(out.join("playback.json")).unwrap()).unwrap();
    drop(lua);
    engine.teardown();

    let saw_written = pb["actions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["target"].as_str() == Some("Lighting") && a["set"].get("ClockTime").and_then(Json::as_f64) == Some(16.0));
    assert!(saw_written, "written playback.json missed ClockTime=16 on DOM-replaced Lighting: {pb}");
}

/// N3: `skip_screen_gui = true` must match `skip_screen_gui = false` for an adorned world GUI placed below a
/// `Walk::Skip` container inside an unadorned world GUI nested inside a `ScreenGui` (including an inner `ScreenGui`).
#[test]
fn skip_screen_gui_matches_false_below_walk_skip_in_unadorned_world_gui() {
    if !super::typed_delta_enabled() {
        return;
    }
    const NESTED_WORLD_GUI_SCRIPT: &str = r#"
local Players = game:GetService("Players")
local pg = Players.LocalPlayer:FindFirstChildOfClass("PlayerGui")
if not pg then
    pg = Instance.new("PlayerGui")
    pg.Parent = Players.LocalPlayer
end
local board = Instance.new("Part")
board.Name = "Board"
board.Anchored = true
board.Parent = workspace

local hud = Instance.new("ScreenGui")
hud.Name = "Hud"
hud.Parent = pg

-- Direct Walk::Skip inside ScreenGui: must still be skipped
local directCfg = Instance.new("Configuration")
directCfg.Name = "DirectCfg"
directCfg.Parent = hud
local directSkipped = Instance.new("BillboardGui")
directSkipped.Name = "DirectSkippedBoard"
directSkipped.Adornee = board
directSkipped.Parent = directCfg

-- Unadorned world GUI inside ScreenGui -> Walk::Skip container -> adorned world GUI: must match skip_screen_gui=false
local outer = Instance.new("BillboardGui")
outer.Name = "UnadornedOuter"
outer.Parent = hud
local innerCfg = Instance.new("Configuration")
innerCfg.Name = "InnerCfg"
innerCfg.Parent = outer
local innerBoard = Instance.new("BillboardGui")
innerBoard.Name = "InnerAdornedBoard"
innerBoard.Adornee = board
innerBoard.Parent = innerCfg

-- Nested ScreenGui inside unadorned world GUI -> Walk::Skip -> adorned world GUI: must also match skip_screen_gui=false
local innerScreen = Instance.new("ScreenGui")
innerScreen.Name = "NestedScreen"
innerScreen.Parent = outer
local deepCfg = Instance.new("Configuration")
deepCfg.Name = "DeepCfg"
deepCfg.Parent = innerScreen
local deepBoard = Instance.new("BillboardGui")
deepBoard.Name = "DeepAdornedBoard"
deepBoard.Adornee = board
deepBoard.Parent = deepCfg
"#;
    let (_, skipped_scene, _, _) = run_script_typed(NESTED_WORLD_GUI_SCRIPT, 2, StreamOptions { skip_screen_gui: true });
    let (_, full_scene, _, _) = run_script_typed(NESTED_WORLD_GUI_SCRIPT, 2, StreamOptions { skip_screen_gui: false });
    let skipped_tree = shape(&rbx_binary::from_reader(skipped_scene.as_slice()).unwrap());
    let full_tree = shape(&rbx_binary::from_reader(full_scene.as_slice()).unwrap());

    let world_boards = |tree: &[String]| -> Vec<String> {
        tree.iter().filter(|l| l.contains("BillboardGui")).cloned().collect()
    };
    assert_eq!(world_boards(&skipped_tree), world_boards(&full_tree), "skip_screen_gui diverged on unadorned world GUI subtree");
    assert!(skipped_tree.iter().any(|l| l.contains("BillboardGui InnerAdornedBoard")), "InnerAdornedBoard missing: {skipped_tree:?}");
    assert!(skipped_tree.iter().any(|l| l.contains("BillboardGui DeepAdornedBoard")), "DeepAdornedBoard missing: {skipped_tree:?}");
    assert!(!skipped_tree.iter().any(|l| l.contains("DirectSkippedBoard")), "DirectSkippedBoard leaked: {skipped_tree:?}");
}

/// A `Camera.FieldOfView` that is not finite, or overflows `round()` (`1e305`), reaches
/// `DeltaCameraKey.fov` as `camera.json` spells it.
#[test]
fn huge_camera_fov_is_carried_as_an_infinity_in_typed_take() {
    if !super::typed_delta_enabled() {
        return;
    }
    for bad_fov in [1e305_f64, -1e305_f64, f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
        let lua = Lua::new();
        engine_lua::start(&lua, &engine).expect("start");
        let recorder = Recorder::install(&engine, 60.0);
        recorder.stream();
        let (cam_id, fov_name) = {
            let cam = crate::world::camera::current(&engine).expect("camera");
            (cam, engine.reflection.name_id("FieldOfView").unwrap())
        };
        crate::lua::instance::set_property(&engine, cam_id, fov_name, crate::value::Value::Number(bad_fov));
        recorder.sample(&engine, 0);
        let delta = recorder.take_typed().expect("typed take");
        assert!(!delta.camera.is_empty(), "expected camera key for fov={bad_fov}");
        for key in &delta.camera {
            assert_eq!(super::encode::number(key.fov), super::encode::number(bad_fov), "input {bad_fov}");
        }
        drop(lua);
        engine.teardown();
    }
}

/// Parts moving every frame, a property set every frame and now and then, an emitter's bursts and switches, a part coming
/// and going: what a recorder hands over each frame, and how much it holds after each.
const BUSY: &str = r#"
local a = Instance.new("Part")
a.Name = "A"
a.Anchored = true
a.Parent = workspace
local a0 = Instance.new("Attachment")
a0.Name = "A0"
a0.Parent = a
local emitter = Instance.new("ParticleEmitter")
emitter.Parent = a0
local b = Instance.new("Part")
b.Name = "B"
b.Anchored = true
b.Parent = workspace
local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    a.CFrame = CFrame.new(frame * 0.1, 5, 0) * CFrame.Angles(0, frame * 0.05, 0)
    b.CFrame = CFrame.new(0, 3 + math.sin(frame * 0.1), 0)
    b.Transparency = (frame % 7) / 10
    if frame % 10 == 0 then
        b.Color = Color3.new((frame % 3) / 3, 0.5, 0.2)
        emitter:Emit(3)
    end
    if frame % 5 == 0 then
        a0.Parent = nil
        a0.Parent = a
    end
    if frame % 25 == 0 then
        emitter.Enabled = not emitter.Enabled
    end
    if frame % 50 == 0 then
        local c = Instance.new("Part")
        c.Name = "C"
        c.Parent = workspace
    end
    if frame % 50 == 25 then
        workspace.C:Destroy()
    end
end)
"#;

/// A take's text with each new instance's referent (random) put as the order it first comes in.
fn without_referents(text: &str) -> String {
    const REF: &str = "Ref(Some(";
    let mut seen: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    let (mut out, mut rest) = (String::with_capacity(text.len()), text);
    while let Some(at) = rest.find(REF) {
        let start = at + REF.len();
        let len = rest[start..].find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len() - start);
        let count = seen.len();
        let index = *seen.entry(&rest[start..start + len]).or_insert(count);
        out.push_str(&rest[..start]);
        out.push_str(&format!("#{index}"));
        rest = &rest[start + len..];
    }
    out.push_str(rest);
    out
}

/// Each frame's take (as text) of two recorders on one engine running `BUSY`, one keeping its history and one keeping none
/// ([`Recorder::keep_no_history`]), and the entries each holds after each frame.
fn busy_takes(frames: u32) -> [(Vec<String>, Vec<usize>); 2] {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let recorders = [Recorder::install(&engine, 60.0), Recorder::install(&engine, 60.0)];
    for recorder in &recorders {
        recorder.stream_with(StreamOptions::default());
    }
    recorders[1].keep_no_history();
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Harness")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
    let function = lua.load(BUSY).set_name("=Harness").set_environment(env).into_function().expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("harness failed: {message}");
    }
    let mut out: [(Vec<String>, Vec<usize>); 2] = Default::default();
    for frame in 0..=frames {
        if frame > 0 {
            scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("frame");
        }
        for (recorder, (taken, held)) in recorders.iter().zip(out.iter_mut()) {
            recorder.sample(&engine, frame);
            taken.push(without_referents(&format!("{:?}", recorder.take_typed().expect("a typed take"))));
            held.push(recorder.held());
        }
    }
    let dir = crate::test_temp::Temp::new("keep-none");
    assert!(recorders[1].write(&engine, &dir, Map::new()).is_err(), "a recorder that keeps no history writes no recording");
    assert!(
        recorders[1].inner.borrow().records.iter().all(|r| r.properties.is_empty() && r.references.is_empty()),
        "keep_no_history sheds already-streamed record properties and references"
    );
    assert!(
        recorders[1].inner.borrow().records.iter().all(|r| r.file.is_empty()),
        "keep_no_history compacts already-streamed record file maps into file_hashes"
    );
    drop(recorders);
    drop(lua);
    engine.teardown();
    out
}

#[test]
fn a_recorder_that_keeps_no_history_hands_over_the_same_takes_and_holds_a_frames_worth() {
    if !super::typed_delta_enabled() {
        return;
    }
    let frames = 400;
    let [(kept, kept_held), (forgot, forgot_held)] = busy_takes(frames);
    for (frame, (a, b)) in kept.iter().zip(&forgot).enumerate() {
        if a != b {
            let at = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
            panic!("frame {frame}: the takes differ at byte {at}: {} / {}", &a[at.saturating_sub(120)..(at + 120).min(a.len())], &b[at.saturating_sub(120)..(at + 120).min(b.len())]);
        }
    }
    // (keeping it all, it grows by the frames' keys and changes; keeping none, by the last key of each part that came,
    // fell and went: one every 50 frames)
    assert!(kept_held[frames as usize] > kept_held[100] + 600, "kept: {} after 100 frames, {} after {frames}", kept_held[100], kept_held[frames as usize]);
    let most = *forgot_held[50..].iter().max().unwrap();
    assert!(most <= forgot_held[50] + 16, "keeping none: {} after 50 frames, at most {most} after", forgot_held[50]);
}

/// The Emit() and Clear() calls of a take, in its order: (the moment, "clear" or "emit <count>", the class, the target's path).
type Calls = Vec<(f64, String, String, String)>;

/// The [`Calls`] in a playback's actions
fn calls_in(playback: &[u8]) -> Calls {
    let playback: Json = serde_json::from_slice(playback).unwrap();
    let text = |value: &Json| value.as_str().unwrap().to_string();
    let call = |action: &Json| if action["clear"] == Json::Bool(true) { Some("clear".to_string()) } else { action["emit"].as_u64().map(|count| format!("emit {count}")) };
    playback["actions"].as_array().unwrap().iter().filter_map(|action| Some((action["at"].as_f64().unwrap(), call(action)?, text(&action["class"]), text(&action["target"])))).collect()
}

/// An emitter, a trail and a beam taken out of the world and back within a frame, in frames 3 to 5, and others that appear in frame
/// 7 and are taken out and back in frame 8, with a take every other frame: the takes hand over a clear for each at that frame's
/// moment, ahead of the emits, typed and serialized alike and as the written recording has them.
#[test]
fn what_comes_back_within_a_frame_is_cleared_in_its_take() {
    if !super::typed_delta_enabled() {
        return;
    }
    const BACK: &str = r#"
        local function New(Name)
            local Part = Instance.new("Part")
            Part.Name = Name
            Part.Anchored = true
            for _, Class in { "ParticleEmitter", "Trail", "Beam" } do
                Instance.new(Class).Parent = Part
            end
            Part.Parent = workspace
            return Part
        end
        local function Out(Part)
            Part.ParticleEmitter:Emit(3)
            Part.Parent = nil
            Part.Parent = workspace
        end
        local Early, Late = New("Early"), nil
        local Frame = 0
        game:GetService("RunService").Heartbeat:Connect(function()
            Frame += 1
            if Frame >= 3 and Frame <= 5 then
                Out(Early)
            elseif Frame == 7 then
                Late = New("Late")
                Late.ParticleEmitter:Emit(2)
            elseif Frame == 8 then
                Out(Late)
            end
        end)
    "#;
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let [typed, serialized] = [Recorder::install(&engine, 60.0), Recorder::install(&engine, 60.0)];
    typed.stream();
    serialized.stream();
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Harness")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
    let function = lua.load(BACK).set_name("=Harness").set_environment(env).into_function().expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("harness failed: {message}");
    }
    let mut paths: std::collections::HashMap<u32, String> = std::collections::HashMap::new();
    let mut takes: Vec<Calls> = Vec::new();
    for frame in 0..=8 {
        if frame > 0 {
            scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("frame");
        }
        typed.sample(&engine, frame);
        serialized.sample(&engine, frame);
        if frame % 2 == 1 {
            continue;
        }
        let take = typed.take_typed().expect("a typed take");
        // (the late ones appear in the take that holds their clears)
        assert_eq!(take.instances.iter().any(|instance| instance.path == "Late.Beam"), frame == 8);
        paths.extend(take.instances.iter().map(|instance| (instance.record_id, instance.path.clone())));
        let calls: Calls = take
            .actions
            .iter()
            .filter_map(|action| match action {
                DeltaAction::Clear { at, record_id, class } => Some((*at, "clear".to_string(), class.to_string(), paths[record_id].clone())),
                DeltaAction::Emit { at, record_id, class, emit, .. } => Some((*at, format!("emit {emit}"), class.to_string(), paths[record_id].clone())),
                _ => None,
            })
            .collect();
        let take = serialized.take().expect("a take");
        assert_eq!(calls, calls_in(&take.playback), "frame {frame}: typed and serialized");
        takes.push(calls);
    }
    let clear = |at: u32, target: &str| (at, format!("clear {target}"));
    let emit = |at: u32, count: u32, target: &str| (at, format!("emit {count} {target}"));
    // (each effect's own calls, frame by frame)
    let expected: [Vec<(u32, String)>; 5] = [
        vec![],
        vec![],
        vec![
            clear(3, "Early.ParticleEmitter"),
            emit(3, 3, "Early.ParticleEmitter"),
            clear(4, "Early.ParticleEmitter"),
            emit(4, 3, "Early.ParticleEmitter"),
            clear(3, "Early.Trail"),
            clear(4, "Early.Trail"),
            clear(3, "Early.Beam"),
            clear(4, "Early.Beam"),
        ],
        vec![clear(5, "Early.ParticleEmitter"), emit(5, 3, "Early.ParticleEmitter"), clear(5, "Early.Trail"), clear(5, "Early.Beam")],
        vec![
            emit(7, 2, "Late.ParticleEmitter"),
            clear(8, "Late.ParticleEmitter"),
            emit(8, 3, "Late.ParticleEmitter"),
            clear(8, "Late.Trail"),
            clear(8, "Late.Beam"),
        ],
    ];
    let named: Vec<Vec<(u32, String)>> = takes.iter().map(|calls| calls.iter().map(|(at, call, _, target)| ((at * 60.0).round() as u32, format!("{call} {target}"))).collect()).collect();
    assert_eq!(named, expected);
    // (a streamed recording is written in its takes' order)
    let handed = takes.concat();
    for (recorder, name) in [(&typed, "typed"), (&serialized, "serialized")] {
        let out = crate::test_temp::Temp::new("back-test");
        recorder.write(&engine, &out, Map::new()).expect("write");
        let written = calls_in(&std::fs::read(out.join("playback.json")).unwrap());
        assert_eq!(handed, written, "{name}");
    }
    drop(lua);
    engine.teardown();
}

/// A change in a ScreenGui makes the recorder look for world GUIs (a SurfaceGui in it can be drawn in the world) in what changed,
/// not through the whole ScreenGui again (a lobby's Windows, 1-2 ms at every change). A HUD of 20 windows of 60 labels changes
/// every frame: a label added, a SurfaceGui put deep in a window found clear before and taken out, a panel built elsewhere with a
/// BillboardGui in it put into a window, the window moved into another ScreenGui and out to the PlayerGui. Every take and the
/// recording are those of walks that list everything; a frame that adds a label looks at a few instances.
/// R_ENGINE_RECORD_WALK_INCREMENTAL=0 looks through every changed ScreenGui whole, as before.
#[test]
fn a_changed_screen_gui_is_looked_through_only_where_it_changed() {
    if !super::typed_delta_enabled() {
        return;
    }
    const SCRIPT: &str = r#"
local Players = game:GetService("Players")
local pg = Players.LocalPlayer:FindFirstChildOfClass("PlayerGui")
if not pg then
    pg = Instance.new("PlayerGui")
    pg.Parent = Players.LocalPlayer
end
local board = Instance.new("Part")
board.Name = "Board"
board.Anchored = true
board.Parent = workspace
local hud = Instance.new("ScreenGui")
hud.Name = "Hud"
local windows = {}
for w = 1, 20 do
    local window = Instance.new("Frame")
    window.Name = "Window" .. w
    for l = 1, 60 do
        local label = Instance.new("TextLabel")
        label.Name = "L" .. l
        Instance.new("UIStroke").Parent = label
        label.Parent = window
    end
    window.Parent = hud
    windows[w] = window
end
hud.Parent = pg
local other = Instance.new("ScreenGui")
other.Name = "Other"
other.Parent = pg
local folder = Instance.new("Folder")
folder.Name = "Folder"
folder.Parent = pg
local sign, panel
local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    if frame == 8 then
        sign = Instance.new("SurfaceGui")
        sign.Name = "Sign"
        Instance.new("TextLabel").Parent = sign
        sign.Adornee = board
        sign.Parent = windows[3].L7
    elseif frame == 12 then
        sign.Parent = nil
    elseif frame == 14 then
        panel = Instance.new("Frame")
        panel.Name = "Panel"
        local tag = Instance.new("BillboardGui")
        tag.Name = "Tag"
        tag.Adornee = board
        Instance.new("Frame").Parent = tag
        tag.Parent = panel
    elseif frame == 16 then
        panel.Parent = windows[5]
    elseif frame == 18 then
        windows[5].Parent = other
    elseif frame == 20 then
        windows[5].Parent = folder
    elseif frame == 22 then
        panel.Parent = nil
        windows[6].Parent = folder
    elseif frame == 24 then
        sign.Parent = windows[6]
    elseif frame == 26 then
        sign:Destroy()
    else
        local label = Instance.new("TextLabel")
        label.Name = "Added" .. frame
        label.Parent = windows[frame % 20 + 1].L1
    end
end)
"#;
    let run = |whole: bool| {
        let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
        let lua = Lua::new();
        engine_lua::start(&lua, &engine).expect("start");
        let recorder = Recorder::install(&engine, 60.0);
        recorder.stream_with(StreamOptions { skip_screen_gui: true });
        if whole {
            recorder.walk_whole();
        }
        let script = {
            let mut state = engine.state.borrow_mut();
            let class = engine.reflection.class_id("ModuleScript").unwrap();
            crate::instance::create_named(&mut state, &engine.reflection, class, "Harness")
        };
        let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
        let function = lua.load(SCRIPT).set_name("=Harness").set_environment(env).into_function().expect("compile");
        let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
        if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
            panic!("harness failed: {message}");
        }
        let mut taken = Vec::new();
        let mut looked = Vec::new();
        let mut last = 0;
        for frame in 0..=30u32 {
            if frame > 0 {
                scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("frame");
            }
            recorder.sample(&engine, frame);
            // (rbx-dom names each file root with a random referent)
            let take = format!("{:?}", recorder.take_typed().expect("a typed take"));
            taken.push(take.split("Ref(Some(").map(|part| part.trim_start_matches(|c: char| c.is_ascii_digit())).collect::<String>());
            let total = recorder.inner.borrow().gui_looked;
            looked.push(total - last);
            last = total;
        }
        let temp = crate::test_temp::Temp::new("typed-test");
        let out = temp.join("out");
        recorder.write(&engine, &out, Map::new()).expect("write");
        let scene = std::fs::read(out.join("scene.rbxm")).unwrap();
        let playback = std::fs::read_to_string(out.join("playback.json")).unwrap();
        drop(lua);
        engine.teardown();
        (taken, scene, playback, looked)
    };
    let (whole_taken, whole_scene, whole_playback, _) = run(true);
    let (taken, scene, playback, looked) = run(false);
    for (frame, (a, b)) in whole_taken.iter().zip(&taken).enumerate() {
        assert_eq!(a, b, "the take of frame {frame}");
    }
    assert_eq!(playback, whole_playback);
    assert_eq!(scene, whole_scene);
    assert!(playback.contains("Sign") && playback.contains("Tag"), "the world GUIs put into the windows were recorded: {playback}");
    // (the HUD is 2,400 instances; a label added is seen through its window's, its siblings' and the windows' marks)
    for frame in [3usize, 5, 9, 10, 28, 29] {
        assert!((1..=200).contains(&looked[frame]), "frame {frame} looked at {}: {looked:?}", looked[frame]);
    }
}

/// A world GUI in its own Adornee was handed out without one; moved into the PlayerGui, drawn in the same place, a later take gives it
/// the Adornee, and moved back, another takes it away again. Beside it stands a model big enough that the walks keep its segment.
#[test]
fn a_handed_out_gui_that_crosses_the_player_gui_gets_its_adornee_and_loses_it() {
    if !super::typed_delta_enabled() {
        return;
    }
    const SCRIPT: &str = r#"
local pg = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
local crowd = Instance.new("Model")
crowd.Name = "Crowd"
for i = 1, 40 do
    local part = Instance.new("Part")
    part.Name = "P" .. i
    part.Anchored = true
    part.Parent = crowd
end
crowd.Parent = workspace
local board = Instance.new("Part")
board.Name = "Board"
board.Anchored = true
board.Parent = workspace
local sign = Instance.new("SurfaceGui")
sign.Name = "Sign"
sign.Adornee = board
Instance.new("ViewportFrame").Parent = sign
sign.Parent = board
local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    if frame == 3 then
        sign.Parent = pg
    elseif frame == 6 then
        sign.Parent = board
    end
end)
"#;
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let [typed, serialized] = [(); 2].map(|()| Recorder::install(&engine, 60.0));
    typed.stream_with(StreamOptions::default());
    serialized.stream_with(StreamOptions::default());
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Harness")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
    let function = lua.load(SCRIPT).set_name("=Harness").set_environment(env).into_function().expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("harness failed: {message}");
    }
    // (each take that names the Adornee: its frame, and whether it gives one)
    let (mut typed_changes, mut serialized_changes) = (Vec::new(), Vec::new());
    let mut names: std::collections::HashMap<u32, String> = std::collections::HashMap::new();
    for frame in 0..=9u32 {
        if frame > 0 {
            scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("frame");
        }
        typed.sample(&engine, frame);
        let take = typed.take_typed().expect("a typed take");
        names.extend(take.instances.iter().map(|instance| (instance.record_id, instance.name.clone())));
        assert!(take.refs.iter().all(|named| named.property.as_str() != "Adornee"), "frame {frame}: {:?}", take.refs);
        for action in &take.actions {
            if let DeltaAction::SetRef { record_id, property, target_record, .. } = action {
                assert_eq!((names[record_id].as_str(), property.as_str()), ("Sign", "Adornee"));
                typed_changes.push((frame, target_record.map(|target| names[&target].clone())));
            }
        }
        serialized.sample(&engine, frame);
        let take = serialized.take().expect("a take");
        assert!(take.refs.iter().all(|(_, property, _)| property != "Adornee"), "frame {frame}: {:?}", take.refs);
        let playback: Json = serde_json::from_slice(&take.playback).unwrap();
        for action in playback["actions"].as_array().unwrap() {
            if let Some(adornee) = action["set"].get("Adornee") {
                assert_eq!(action["target"], "Board.Sign");
                serialized_changes.push((frame, adornee.as_str().map(str::to_string)));
            }
        }
    }
    let kept = typed.kept_walks();
    drop(typed);
    drop(serialized);
    drop(lua);
    engine.teardown();
    let expected = [(3, Some("Board".to_string())), (6, None)];
    assert_eq!(typed_changes, expected, "the typed takes");
    assert_eq!(serialized_changes, expected, "the serialized takes");
    assert!(kept >= 2, "both walks after a move kept the crowd's segment: {kept}");
}

/// The root Terrain's properties in scene.rbxm (None: no root Terrain) and the playback actions on it
fn recorded_terrain(script: &str) -> (Option<rbx_dom_weak::UstrMap<rbx_dom_weak::types::Variant>>, Vec<Json>) {
    let (scene, playback, _) = run_script_serialized_bytes(script, 4, StreamOptions::default());
    let dom = rbx_binary::from_reader(&scene[..]).expect("scene.rbxm");
    let terrain = dom.root().children().iter().filter_map(|&child| dom.get_by_ref(child)).find(|instance| instance.class == "Terrain").map(|instance| instance.properties.clone());
    let playback: Json = serde_json::from_slice(&playback).unwrap();
    let sets = playback["actions"].as_array().unwrap().iter().filter(|action| action["target"].as_str() == Some("Terrain")).cloned().collect();
    (terrain, sets)
}

/// Terrain: "It is based on a 4×4×4 grid of cells, where each cell has a number between 0 and 1 ... and the material of the cell",
/// with WaterColor, WaterTransparency and the rest of its look: a run's terrain reaches its recording, the voxels in RVoxels for
/// r-object, the look as properties of a root Terrain, and later changes as playback actions on it.
#[test]
fn the_terrain_is_recorded() {
    const SCRIPT: &str = r#"
workspace.Terrain:FillBlock(CFrame.new(8, 2, 8), Vector3.new(16, 4, 16), Enum.Material.Grass)
workspace.Terrain.WaterTransparency = 0.5
workspace.Terrain.WaterWaveSize = 0.5
workspace.GlobalWind = Vector3.new(4, 0, 2)
local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    if frame == 2 then
        workspace.Terrain.WaterColor = Color3.new(1, 0, 0)
        workspace.Terrain:FillBlock(CFrame.new(8, 6, 8), Vector3.new(4, 4, 4), Enum.Material.Rock)
    end
end)
"#;
    let (terrain, sets) = recorded_terrain(SCRIPT);
    let terrain = terrain.expect("a root Terrain");
    let voxels = match terrain.get(&rbx_dom_weak::ustr("RVoxels")) {
        Some(rbx_dom_weak::types::Variant::BinaryString(bytes)) => AsRef::<[u8]>::as_ref(bytes).to_vec(),
        Some(rbx_dom_weak::types::Variant::String(text)) => text.as_bytes().to_vec(),
        other => panic!("RVoxels: {other:?}"),
    };
    assert!(voxels.starts_with(b"RTV1") && voxels.len() > 9, "{} bytes", voxels.len());
    assert_eq!(terrain.get(&rbx_dom_weak::ustr("WaterTransparency")), Some(&rbx_dom_weak::types::Variant::Float32(0.5)));
    assert_eq!(terrain.get(&rbx_dom_weak::ustr("WaterWaveSize")), Some(&rbx_dom_weak::types::Variant::Float32(0.5)));
    assert_eq!(terrain.get(&rbx_dom_weak::ustr("GlobalWind")), Some(&rbx_dom_weak::types::Variant::Vector3(rbx_dom_weak::types::Vector3::new(4.0, 0.0, 2.0))));
    assert!(sets.iter().any(|action| action["set"]["WaterColor"] == serde_json::json!([1.0, 0.0, 0.0])), "{sets:?}");
    assert!(sets.iter().any(|action| action["set"]["RVoxels"].as_str().is_some_and(|text| text.starts_with("UlRWMQ"))), "no later voxels: {sets:?}");
}

/// A run whose Terrain never holds a cell records no Terrain: recordings without terrain stay as they were.
#[test]
fn an_empty_terrain_is_not_recorded() {
    let (terrain, sets) = recorded_terrain("workspace.Terrain.WaterTransparency = 0.5");
    assert!(terrain.is_none() && sets.is_empty(), "{terrain:?} {sets:?}");
}

/// A cell an `RVoxels` value holds: its cell coordinates, its slot and its solid occupancy
type VoxelCell = ((i32, i32, i32), u8, u8);

/// The cells an `RVoxels` value holds (world/terrain.rs `encode`): each cell with any solid occupancy, its slot and occupancy
fn voxel_cells(bytes: &[u8]) -> Vec<VoxelCell> {
    assert!(bytes.starts_with(b"RTV1"), "not RVoxels: {} bytes", bytes.len());
    let mut at = 5;
    for _ in 0..bytes[4] {
        at += 7;
        at += 1 + usize::from(bytes[at]);
    }
    let u32_at = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let chunks = u32_at(at);
    at += 4;
    let mut cells = Vec::new();
    for _ in 0..chunks {
        let [cx, cy, cz] = [0, 4, 8].map(|offset| u32_at(at + offset) as i32);
        at += 12;
        let mut index = 0;
        while index < 4096 {
            let run = usize::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]));
            let (slot, solid) = (bytes[at + 2], bytes[at + 3]);
            at += 5;
            if solid > 0 {
                for cell in index..index + run {
                    let (x, rest) = (cell / 256, cell % 256);
                    cells.push(((cx * 16 + x as i32, cy * 16 + (rest / 16) as i32, cz * 16 + (rest % 16) as i32), slot, solid));
                }
            }
            index += run;
        }
    }
    cells
}

/// The cells of the Terrain a run recorded (its root Terrain's RVoxels), and the cells of each later RVoxels playback action
fn recorded_cells(script: &str) -> (Vec<VoxelCell>, Vec<Vec<VoxelCell>>) {
    let (terrain, sets) = recorded_terrain(script);
    let terrain = terrain.expect("a root Terrain");
    let first = match terrain.get(&rbx_dom_weak::ustr("RVoxels")) {
        Some(rbx_dom_weak::types::Variant::BinaryString(bytes)) => AsRef::<[u8]>::as_ref(bytes).to_vec(),
        Some(rbx_dom_weak::types::Variant::String(text)) => text.as_bytes().to_vec(),
        other => panic!("RVoxels: {other:?}"),
    };
    let later = sets
        .iter()
        .filter_map(|action| action["set"]["RVoxels"].as_str())
        .map(|text| voxel_cells(&base64::decode(text).expect("base64 RVoxels")))
        .collect();
    (voxel_cells(&first), later)
}

/// Terrain:FillBall: "Fills a ball of smooth terrain in a given space": the ball's cells reach the recording, one material, none
/// past the radius from the centre (and the cell holding the centre full).
#[test]
fn a_filled_ball_is_recorded() {
    let (cells, _) = recorded_cells("workspace.Terrain:FillBall(Vector3.new(10, 10, 10), 6, Enum.Material.Rock)");
    assert!(!cells.is_empty());
    assert!(cells.iter().all(|&(_, slot, _)| slot == cells[0].1 && slot > 1), "{cells:?}");
    let centre_of = |(x, y, z): (i32, i32, i32)| ((x * 4 + 2 - 10).pow(2) + (y * 4 + 2 - 10).pow(2) + (z * 4 + 2 - 10).pow(2)) as f32;
    assert!(cells.iter().all(|&(cell, ..)| centre_of(cell).sqrt() <= 6.0 + 3.5), "a cell past the ball: {cells:?}");
    assert!(cells.iter().any(|&(cell, _, solid)| cell == (2, 2, 2) && solid == 255), "{cells:?}");
}

/// Terrain:FillWedge: "Fills a wedge-shaped volume of Terrain": the wedge's cells reach the recording, fewer the higher they are.
#[test]
fn a_filled_wedge_is_recorded() {
    let (cells, _) = recorded_cells("workspace.Terrain:FillWedge(CFrame.new(8, 8, 8), Vector3.new(16, 16, 16), Enum.Material.Grass)");
    let layer = |y: i32| cells.iter().filter(|&&((_, cy, _), ..)| cy == y).count();
    assert!(layer(0) > 0 && layer(0) > layer(3), "layers from the bottom: {:?}", (0..4).map(layer).collect::<Vec<_>>());
}

/// Terrain:FillCylinder: "Fills a cylinder of smooth terrain in a given space": the cylinder's cells reach the recording, none past
/// its radius from the axis or its height.
#[test]
fn a_filled_cylinder_is_recorded() {
    let (cells, _) = recorded_cells("workspace.Terrain:FillCylinder(CFrame.new(8, 8, 8), 8, 4, Enum.Material.Sand)");
    assert!(!cells.is_empty());
    assert!(cells.iter().all(|&((x, y, z), ..)| (((x * 4 + 2 - 8).pow(2) + (z * 4 + 2 - 8).pow(2)) as f32).sqrt() <= 4.0 + 3.5 && (y * 4 + 2 - 8).abs() <= 4 + 2), "{cells:?}");
}

/// Terrain:WriteVoxels: "Sets terrain in a Region3 given the voxel materials and occupancy": the four cells written reach the
/// recording, full, and no others.
#[test]
fn written_voxels_are_recorded() {
    const SCRIPT: &str = r#"
local materials, occupancies = {}, {}
for x = 1, 2 do
    materials[x], occupancies[x] = { {} }, { {} }
    for z = 1, 2 do
        materials[x][1][z] = Enum.Material.Sand
        occupancies[x][1][z] = 1
    end
end
workspace.Terrain:WriteVoxels(Region3.new(Vector3.new(0, 0, 0), Vector3.new(8, 4, 8)), 4, materials, occupancies)
"#;
    let (cells, _) = recorded_cells(SCRIPT);
    let mut at: Vec<(i32, i32, i32)> = cells.iter().map(|&(cell, ..)| cell).collect();
    at.sort_unstable();
    assert_eq!(at, vec![(0, 0, 0), (0, 0, 1), (1, 0, 0), (1, 0, 1)], "{cells:?}");
    assert!(cells.iter().all(|&(_, _, solid)| solid == 255), "{cells:?}");
}

/// Terrain:Clear: "Clears the terrain": a run that fills a block and later clears it records the block, then a playback action
/// whose voxels hold no cell.
#[test]
fn a_cleared_terrain_is_recorded() {
    const SCRIPT: &str = r#"
workspace.Terrain:FillBlock(CFrame.new(8, 2, 8), Vector3.new(16, 4, 16), Enum.Material.Grass)
local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    if frame == 2 then
        workspace.Terrain:Clear()
    end
end)
"#;
    let (cells, later) = recorded_cells(SCRIPT);
    assert!(!cells.is_empty());
    assert!(later.last().is_some_and(Vec::is_empty), "the clear's voxels: {later:?}");
}

/// How many chunks an `RVoxels` value names, the emptied ones among them
fn voxel_chunks(bytes: &[u8]) -> u32 {
    let mut at = 5;
    for _ in 0..bytes[4] {
        at += 7;
        at += 1 + usize::from(bytes[at]);
    }
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

/// The properties of the root Terrain a take brings
fn root_terrain(take: &mut LiveDeltaFrame) -> Option<rbx_dom_weak::UstrMap<rbx_dom_weak::types::Variant>> {
    let dom = rbx_dom_weak::WeakDom::new(rbx_dom_weak::InstanceBuilder::new("DataModel").with_children(take.file_roots.drain(..)));
    dom.root().children().iter().filter_map(|&child| dom.get_by_ref(child)).find(|instance| instance.class == "Terrain").map(|instance| instance.properties.clone())
}

/// The sets a take has for the root Terrain
fn terrain_sets(take: &LiveDeltaFrame) -> Vec<(String, Json)> {
    take.actions
        .iter()
        .filter_map(|action| match action {
            DeltaAction::Set { target: DeltaTarget::Terrain, property, value, .. } => Some((property.to_string(), value.to_json())),
            _ => None,
        })
        .collect()
}

/// Read the serialized transport independently of the recorder's Terrain track.
fn streamed_terrain_root(take: &Streamed) -> Option<rbx_dom_weak::UstrMap<rbx_dom_weak::types::Variant>> {
    let mut root = None;
    if let Some(bytes) = &take.scene {
        let dom = rbx_binary::from_reader(bytes.as_slice()).unwrap();
        assert_eq!(dom.root().children().len(), take.parents.len());
        for (&child, parent) in dom.root().children().iter().zip(&take.parents) {
            let instance = dom.get_by_ref(child).unwrap();
            if instance.class == "Terrain" {
                assert!(parent.is_empty() && root.is_none());
                assert_eq!(instance.name, "Terrain");
                root = Some(instance.properties.clone());
            }
        }
    }
    root
}

fn streamed_terrain(take: &Streamed) -> (Option<Vec<u8>>, Vec<Json>) {
    let root = streamed_terrain_root(take).map(|props| match props.get(&rbx_dom_weak::ustr("RVoxels")) {
        Some(rbx_dom_weak::types::Variant::BinaryString(bytes)) => AsRef::<[u8]>::as_ref(bytes).to_vec(),
        Some(rbx_dom_weak::types::Variant::String(text)) => text.as_bytes().to_vec(),
        other => panic!("RVoxels: {other:?}"),
    });
    let playback: Json = serde_json::from_slice(&take.playback).unwrap();
    let sets = playback["actions"].as_array().unwrap().iter().filter(|action| action["target"] == "Terrain").cloned().collect();
    (root, sets)
}

#[test]
fn terrain_updates_spell_non_finite_numbers() {
    use rbx_dom_weak::types::{Color3, Variant};
    use serde_json::json;

    assert_eq!(super::terrain_json(&Variant::Float32(f32::NAN)), Some(json!("nan")));
    assert_eq!(super::terrain_json(&Variant::Float64(f64::NEG_INFINITY)), Some(json!("-inf")));
    let color = Variant::Color3(Color3::new(0.125, f32::INFINITY, f32::NAN));
    assert_eq!(super::terrain_json(&color), Some(json!([0.125, "inf", "nan"])));

    const SCRIPT: &str = r#"
workspace.GlobalWind = Vector3.new(4, 0, 2)
local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    if frame == 1 then
        workspace.GlobalWind = Vector3.new(math.huge, 0 / 0, -math.huge)
    else
        workspace.GlobalWind = Vector3.new(1, 0, 3)
    end
end)
"#;
    let (serialized, scene, playback, camera) = run_script_serialized(SCRIPT, 2, StreamOptions::default());
    let written: Json = serde_json::from_slice(&playback).unwrap();
    let winds = |entries: &Json| -> Vec<Json> {
        entries["actions"].as_array().unwrap().iter().filter(|action| action["target"] == "Terrain").map(|action| action["set"]["GlobalWind"].clone()).collect()
    };
    let expected = [json!(["inf", "nan", "-inf"]), json!([1.0, 0.0, 3.0])];
    assert_eq!(winds(&written), expected);
    for (take, wind) in serialized[1..].iter().zip(&expected) {
        assert_eq!(winds(&serde_json::from_slice(&take.playback).unwrap()), std::slice::from_ref(wind));
    }
    if super::typed_delta_enabled() {
        let (typed, model, json, track) = run_script_typed(SCRIPT, 2, StreamOptions::default());
        assert_eq!((scene, playback, camera), (model, json, track));
        for (take, wind) in typed[1..].iter().zip(expected) {
            assert_eq!(terrain_sets(take), vec![("GlobalWind".to_string(), wind)]);
        }
    }
}

#[test]
fn serialized_terrain_follows_the_recording() {
    check_terrain_recording("local terrain = workspace.Terrain", "");
}

#[test]
fn serialized_terrain_first_read_on_a_later_frame() {
    check_terrain_recording("", "local terrain = workspace.Terrain");
}

fn check_terrain_recording(start: &str, heartbeat: &str) {
    let script = format!(r#"
{start}
local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    {heartbeat}
    if frame == 1 then
        terrain:FillBlock(CFrame.new(2, 2, 2), Vector3.new(4, 4, 4), Enum.Material.Grass)
        terrain:FillBlock(CFrame.new(66, 2, 2), Vector3.new(4, 4, 4), Enum.Material.Water)
    elseif frame == 2 then
        terrain:ReplaceMaterial(Region3.new(Vector3.zero, Vector3.new(4, 4, 4)), 4, Enum.Material.Grass, Enum.Material.Rock)
        terrain.WaterTransparency = 0.5
    elseif frame == 4 then
        terrain:Clear()
    end
end)
"#);
    let (takes, scene, playback, camera) = run_script_serialized(&script, 5, StreamOptions::default());
    let mut actions = Vec::new();
    for (frame, take) in takes.iter().enumerate() {
        let (root, sets) = streamed_terrain(take);
        assert_eq!(root.is_some(), frame == 1, "frame {frame}");
        if let Some(bytes) = root {
            assert_eq!(voxel_chunks(&bytes), 0);
        }
        assert_eq!(sets.len(), usize::from(matches!(frame, 1 | 2 | 4)), "frame {frame}");
        for action in &sets {
            assert_eq!(action["at"], serde_json::json!(take.time));
            let bytes = base64::decode(action["set"]["RVoxels"].as_str().unwrap()).unwrap();
            let cells = voxel_cells(&bytes);
            match frame {
                1 => assert_eq!(cells, vec![((0, 0, 0), 2, 255), ((16, 0, 0), 1, 255)]),
                2 => {
                    assert_eq!(cells, vec![((0, 0, 0), 8, 255), ((16, 0, 0), 1, 255)]);
                    assert_eq!(action["set"]["WaterTransparency"], 0.5);
                }
                4 => assert_eq!(voxel_chunks(&bytes), 0),
                _ => unreachable!(),
            }
        }
        actions.extend(sets);
    }
    let written: Json = serde_json::from_slice(&playback).unwrap();
    let saved: Vec<_> = written["actions"].as_array().unwrap().iter().filter(|action| action["target"] == "Terrain").cloned().collect();
    assert_eq!(actions, saved);
    if super::typed_delta_enabled() {
        let (typed, model, json, track) = run_script_typed(&script, 5, StreamOptions::default());
        assert_eq!((scene, playback, camera), (model, json, track));
        assert_eq!(voxel_chunks(typed[2].terrain.as_deref().unwrap()), 1);
        assert!(typed[3].terrain.is_none());
        let cleared = typed[4].terrain.as_deref().unwrap();
        assert_eq!(voxel_chunks(cleared), 2);
        assert!(voxel_cells(cleared).is_empty());
    }
}

#[test]
fn serialized_wind_root_gets_the_look_with_the_first_cells() {
    let (takes, ..) = run_script_serialized(r#"
workspace.GlobalWind = Vector3.new(4, 0, 2)
local terrain = workspace.Terrain
terrain.WaterTransparency = 0.5
local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    if frame == 1 then
        terrain.WaterTransparency = 0.25
    elseif frame == 2 then
        terrain:FillBlock(CFrame.new(2, 2, 2), Vector3.new(4, 4, 4), Enum.Material.Water)
    end
end)
"#, 2, StreamOptions::default());
    let dom = rbx_binary::from_reader(takes[0].scene.as_deref().unwrap()).unwrap();
    let terrain = dom.get_by_ref(at_path(&dom, "Terrain")).unwrap();
    assert!(terrain.properties.contains_key(&rbx_dom_weak::ustr("GlobalWind")));
    assert!(!terrain.properties.contains_key(&rbx_dom_weak::ustr("RVoxels")));
    assert_eq!(streamed_terrain(&takes[1]), (None, Vec::new()));
    let (root, sets) = streamed_terrain(&takes[2]);
    assert!(root.is_none());
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0]["set"]["WaterTransparency"], 0.25);
    assert!(sets[0]["set"]["RVoxels"].is_string());
}

#[test]
fn typed_terrain_reveals_the_look_at_the_first_fill() {
    if !super::typed_delta_enabled() {
        return;
    }
    for change_wind in [false, true] {
        let script = format!(r#"
workspace.GlobalWind = Vector3.new(4.218746, 0, 0)
local terrain = workspace.Terrain
terrain.WaterTransparency = 0.25
local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    if frame == 2 then
        terrain:FillBlock(CFrame.new(2, 2, 2), Vector3.new(4, 4, 4), Enum.Material.Water)
        if {change_wind} then workspace.GlobalWind = Vector3.zero end
    end
end)
"#);
        let (takes, ..) = run_script_typed(&script, 2, StreamOptions::default());
        let fill = &takes[2];
        assert!(fill.terrain.is_some() && fill.time > takes[1].time);
        let sets = terrain_sets(fill);
        assert!(sets.contains(&("WaterTransparency".to_string(), serde_json::json!(0.25))));
        assert_eq!(sets.iter().filter(|(name, _)| name == "GlobalWind").count(), usize::from(change_wind));
        for action in &fill.actions {
            if let DeltaAction::Set { at, target: DeltaTarget::Terrain, .. } = action {
                assert_eq!(*at, fill.time);
            }
        }
    }
}

#[test]
fn forward_only_terrain_moves_the_last_snapshot_into_the_first_typed_take() {
    use crate::world::terrain::Cell;
    use glam::IVec3;
    use rbx_dom_weak::types::Variant;

    if !super::typed_delta_enabled() {
        return;
    }
    for clear in [false, true] {
        let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).unwrap();
        let lua = Lua::new();
        engine_lua::start(&lua, &engine).unwrap();
        let recorder = Recorder::install(&engine, 60.0);
        recorder.stream();
        recorder.keep_no_history();
        let sample = || recorder.sample(&engine, 0);
        sample();
        let terrain = crate::world::terrain(&engine, engine.world().workspace).unwrap();
        for x in [0, 16] {
            engine.state.borrow_mut().terrain.set(IVec3::new(x, 0, 0), Cell { material: 2, occupancy: 255 });
            sample();
        }
        if clear {
            engine.state.borrow_mut().terrain.clear();
            sample();
        }
        let expected = engine.state.borrow().terrain.encode();
        let allocation = {
            let inner = recorder.inner.borrow();
            assert!(inner.terrain.changed_voxels.is_none());
            let (_, values) = inner.terrain.takes.last().unwrap();
            let (_, value) = values.iter().find(|(name, _)| name.as_str() == "RVoxels").unwrap();
            let Variant::BinaryString(bytes) = value else { panic!("expected binary RVoxels") };
            AsRef::<[u8]>::as_ref(bytes).as_ptr()
        };
        let property = engine.reflection.name_id("WaterTransparency").unwrap();
        crate::lua::instance::set_property(&engine, terrain, property, crate::value::Value::Number(0.25));
        sample();
        let mut first = recorder.take_typed().unwrap();
        let bytes = first.terrain.as_deref().unwrap();
        assert_eq!(bytes.as_ptr(), allocation);
        assert_eq!(bytes, expected.as_slice());
        assert_eq!(root_terrain(&mut first).unwrap().get(&rbx_dom_weak::ustr("WaterTransparency")), Some(&Variant::Float32(0.25)));
        assert!(recorder.inner.borrow().terrain.takes.is_empty());

        engine.state.borrow_mut().terrain.set(IVec3::ZERO, Cell { material: 1, occupancy: 255 });
        sample();
        assert_eq!(voxel_chunks(&recorder.take_typed().unwrap().terrain.unwrap()), 1);
        drop(lua);
        engine.teardown();
    }
}

#[test]
fn forward_only_terrain_keeps_equal_time_edits() {
    use crate::world::terrain::Cell;
    use glam::IVec3;

    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).unwrap();
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).unwrap();
    let recorder = Recorder::install(&engine, 60.0);
    recorder.stream();
    recorder.keep_no_history();
    crate::world::terrain(&engine, engine.world().workspace).unwrap();
    let sample = || recorder.sample(&engine, 0);
    let take = || {
        let result = streamed_terrain(&recorder.take().unwrap());
        assert!(recorder.inner.borrow().terrain.takes.is_empty());
        result
    };
    sample();
    assert_eq!(take(), (None, Vec::new()));
    engine.state.borrow_mut().terrain.set(IVec3::ZERO, Cell { material: 2, occupancy: 255 });
    sample();
    let (root, actions) = take();
    let joined = Recorder::install(&engine, 60.0);
    joined.stream();
    joined.keep_no_history();
    joined.sample(&engine, 0);
    assert_eq!(streamed_terrain(&joined.take().unwrap()), (root.clone(), Vec::new()));
    assert_eq!(voxel_cells(&root.unwrap()), vec![((0, 0, 0), 2, 255)]);
    assert!(actions.is_empty());
    engine.state.borrow_mut().terrain.replace(IVec3::ZERO, IVec3::ZERO, 2, 1);
    sample();
    engine.state.borrow_mut().terrain.clear();
    sample();
    let (root, actions) = take();
    assert!(root.is_none());
    assert_eq!(actions.len(), 2);
    assert!(actions.iter().all(|action| action["at"] == 0.0));
    let bytes = |index: usize| base64::decode(actions[index]["set"]["RVoxels"].as_str().unwrap()).unwrap();
    assert_eq!(voxel_cells(&bytes(0)), vec![((0, 0, 0), 1, 255)]);
    assert_eq!(voxel_chunks(&bytes(1)), 0);
    sample();
    assert_eq!(take(), (None, Vec::new()));
    drop(lua);
    engine.teardown();
}

/// A host that draws each take is given the Terrain as the run changes it: nothing while there is none, its root and every filled
/// chunk in the take that first holds a cell, then the changed chunks alone, an emptied one with no cell in it, and its properties
/// as they change. A frame that changes nothing of it hands over nothing.
#[test]
fn typed_takes_hand_over_the_chunks_that_changed() {
    if !super::typed_delta_enabled() {
        return;
    }
    const SCRIPT: &str = r#"
local Terrain = workspace.Terrain
local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    if frame == 2 then
        -- three chunks of 64 studs, one cell of each
        for index = 0, 2 do
            Terrain:FillBlock(CFrame.new(index * 64 + 2, 2, 2), Vector3.new(4, 4, 4), Enum.Material.Grass)
        end
    elseif frame == 4 then
        Terrain:FillBlock(CFrame.new(66, 6, 2), Vector3.new(4, 4, 4), Enum.Material.Rock)
        Terrain.WaterTransparency = 0.5
    elseif frame == 6 then
        Terrain:FillBlock(CFrame.new(130, 2, 2), Vector3.new(8, 8, 8), Enum.Material.Air)
    elseif frame == 7 then
        Terrain:Clear()
    end
end)
"#;
    let (mut takes, ..) = run_script_typed(SCRIPT, 8, StreamOptions::default());
    for quiet in [0, 1, 3, 5, 8] {
        assert!(takes[quiet].terrain.is_none() && terrain_sets(&takes[quiet]).is_empty(), "frame {quiet}: {:?}", takes[quiet].terrain);
        assert!(root_terrain(&mut takes[quiet]).is_none(), "frame {quiet}");
    }
    let root = root_terrain(&mut takes[2]).expect("the root Terrain with the first cells");
    assert!(root.contains_key(&rbx_dom_weak::ustr("WaterColor")) && !root.contains_key(&rbx_dom_weak::ustr("RVoxels")), "{root:?}");
    let voxels = |frame: usize| takes[frame].terrain.as_deref();
    let first = voxels(2).expect("the first cells");
    assert_eq!((voxel_chunks(first), voxel_cells(first).len()), (3, 3));
    let edit = voxels(4).expect("the edited chunk");
    let mut cells = voxel_cells(edit);
    cells.sort_unstable();
    assert_eq!((voxel_chunks(edit), cells.iter().map(|&(cell, ..)| cell).collect::<Vec<_>>()), (1, vec![(16, 0, 0), (16, 1, 0)]));
    assert_eq!(terrain_sets(&takes[4]), vec![("WaterTransparency".to_string(), serde_json::json!(0.5))]);
    let emptied = voxels(6).expect("the emptied chunk");
    assert_eq!((voxel_chunks(emptied), voxel_cells(emptied).len()), (1, 0));
    let cleared = voxels(7).expect("the cleared chunks");
    assert_eq!((voxel_chunks(cleared), voxel_cells(cleared).len()), (2, 0));
}

/// GlobalWind carries particles whether or not a place has terrain: a run whose wind blows records it on a root Terrain that holds
/// nothing else, and a host that draws each take is given it and its changes.
#[test]
fn the_wind_is_recorded_without_terrain() {
    check_wind_recording("workspace.Terrain.WaterTransparency = 0.5");
}

#[test]
fn wind_without_a_terrain_lookup() {
    check_wind_recording("");
}

fn check_wind_recording(start: &str) {
    let script = format!(r#"
{start}
local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    if frame == 2 then
        workspace.GlobalWind = Vector3.new(4, 0, 2)
    elseif frame == 4 then
        workspace.GlobalWind = Vector3.zero
    end
end)
"#);
    let wind = rbx_dom_weak::ustr("GlobalWind");
    let blows = |x: f32, z: f32| Some(rbx_dom_weak::types::Variant::Vector3(rbx_dom_weak::types::Vector3::new(x, 0.0, z)));
    let (terrain, sets) = recorded_terrain(&script);
    let terrain = terrain.expect("a root Terrain for the wind");
    assert_eq!((terrain.len(), terrain.get(&wind).cloned()), (1, blows(0.0, 0.0)), "{terrain:?}");
    let sets: Vec<Json> = sets.iter().map(|action| action["set"].clone()).collect();
    assert_eq!(sets, vec![serde_json::json!({"GlobalWind": [4.0, 0.0, 2.0]}), serde_json::json!({"GlobalWind": [0.0, 0.0, 0.0]})]);
    let (serialized, ..) = run_script_serialized(&script, 5, StreamOptions::default());
    for (frame, take) in serialized.iter().enumerate() {
        let root = streamed_terrain_root(take);
        assert_eq!(root.as_ref(), (frame == 2).then_some(&terrain), "frame {frame}");
        let playback: Json = serde_json::from_slice(&take.playback).unwrap();
        let mut actions = playback["actions"].as_array().unwrap().iter().filter(|action| action["target"] == "Terrain");
        if matches!(frame, 2 | 4) {
            let action = actions.next().expect("a wind change");
            assert_eq!(action["at"], serde_json::json!(take.time));
            assert_eq!(action["set"], sets[frame / 2 - 1]);
        }
        assert!(actions.next().is_none());
    }
    if !super::typed_delta_enabled() {
        return;
    }
    let (mut takes, ..) = run_script_typed(&script, 5, StreamOptions::default());
    let root = root_terrain(&mut takes[2]).expect("the root Terrain once the wind blows");
    assert_eq!((root.len(), root.get(&wind).cloned()), (1, blows(4.0, 2.0)), "{root:?}");
    assert_eq!(terrain_sets(&takes[4]), vec![("GlobalWind".to_string(), serde_json::json!([0.0, 0.0, 0.0]))]);
    assert!(takes.iter().all(|take| take.terrain.is_none()));
    assert!([0, 1, 3, 5].iter().all(|&frame: &usize| root_terrain(&mut takes[frame]).is_none() && terrain_sets(&takes[frame]).is_empty()));
}

/// Takes that bring no instance look nothing up for the scene references that still wait, while a late-arriving target
/// still resolves on the exact take it enters the world.
#[test]
fn pending_references_skip_unchanged_takes() {
    const PENDING_SCRIPT: &str = r#"
local rs = game:GetService("ReplicatedStorage")
local anchor = Instance.new("Part")
anchor.Name, anchor.Anchored, anchor.Parent = "Anchor", true, workspace
local a0 = Instance.new("Attachment")
a0.Name, a0.Parent = "A0", anchor
local function beamTo(name, partName, attName)
    local part = Instance.new("Part")
    part.Name, part.Anchored, part.Parent = partName, true, rs
    local att = Instance.new("Attachment")
    att.Name, att.Parent = attName, part
    local beam = Instance.new("Beam")
    beam.Name, beam.Attachment0, beam.Attachment1, beam.Parent = name, a0, att, anchor
    return part
end
local late = beamTo("BeamLate", "Late", "LateAtt")
beamTo("BeamNever", "Never", "NeverAtt")
local frame = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frame += 1
    if frame == 3 then
        late.Parent = workspace
    end
end)
"#;
    fn check_refs(takes: &[Vec<(&str, &str, &str)>]) {
        assert_eq!(takes.len(), 6);
        for (frame, refs) in takes.iter().enumerate() {
            let expected: &[(&str, &str, &str)] = if frame == 3 { &[("Anchor.BeamLate", "Attachment1", "Late.LateAtt")] } else { &[] };
            assert_eq!(refs.as_slice(), expected, "frame {frame}");
        }
    }

    fn steps<T>(run: impl FnOnce() -> T) -> (T, usize) {
        super::stream::PENDING_STEPS.with(|count| count.set(0));
        let ran = run();
        (ran, super::stream::PENDING_STEPS.with(std::cell::Cell::get))
    }
    // (the first take alone, and up to the one before the part comes in)
    let ((ser_takes, ..), ser_steps) = steps(|| run_script_serialized(PENDING_SCRIPT, 5, StreamOptions::default()));
    let before = [0, 2].map(|frames| steps(|| run_script_serialized(PENDING_SCRIPT, frames, StreamOptions::default())).1);
    let ser_refs: Vec<Vec<(&str, &str, &str)>> = ser_takes.iter().map(|take| take.refs.iter().map(|(s, p, t)| (s.as_str(), p.as_str(), t.as_str())).collect()).collect();
    check_refs(&ser_refs);
    assert_eq!((before[1], ser_steps), (before[0], before[0] + 3), "take() looks at the part, its attachment and the reference to it, on frame 3");

    if !super::typed_delta_enabled() {
        return;
    }
    let ((typed_takes, ..), typed_steps) = steps(|| run_script_typed(PENDING_SCRIPT, 5, StreamOptions::default()));
    let before = [0, 2].map(|frames| steps(|| run_script_typed(PENDING_SCRIPT, frames, StreamOptions::default())).1);
    let paths: std::collections::HashMap<u32, &str> = typed_takes.iter().flat_map(|take| take.instances.iter().map(|inst| (inst.record_id, inst.path.as_str()))).collect();
    let typed_refs: Vec<Vec<(&str, &str, &str)>> = typed_takes.iter().map(|take| take.refs.iter().map(|r| (paths[&r.source_record], r.property.as_str(), paths[&r.target_record])).collect()).collect();
    check_refs(&typed_refs);
    assert_eq!((before[1], typed_steps), (before[0], before[0] + 3), "take_typed() looks at the part, its attachment and the reference to it, on frame 3");
}
