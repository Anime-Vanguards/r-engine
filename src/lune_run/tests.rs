#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;
use serde_json::json;

#[test]
fn normalize_and_repo_bounds() {
    assert_eq!(normalize_path("tools\\foo/../bar.luau"), "tools/bar.luau");
    assert!(is_inside_repo("tools/bar.luau"));
    assert!(!is_inside_repo("../outside.luau"));
    assert!(!is_inside_repo("/etc/passwd"));
    assert!(!is_inside_repo("C:/Windows/win.ini"));
}

#[test]
fn immutable_git_show_parser() {
    let a = vec!["-C".into(), ".".into(), "show".into(), "abcdef1:tools/a.luau".into()];
    assert_eq!(parse_immutable_git_show("git", &a).as_deref(), Some("abcdef1:tools/a.luau"));
    let b = vec!["show".into(), "HEAD:tools/a.luau".into()];
    assert_eq!(parse_immutable_git_show("git", &b), None);
}

#[test]
fn sha1_matches_rfc3174() {
    assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    assert_eq!(sha1_hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
}

#[test]
fn testing_clock_does_not_scan_the_queue_for_each_timer() -> LuaResult<()> {
    // Count VM interrupts (including loop back edges), not wall time. The clock needs none of the project libraries.
    let lua = Lua::new();
    lua.enable_jit(false);
    lua.globals().set("require", lua.create_function(|_, _: String| Ok(()))?)?;
    let testing: LuaTable = lua.load(include_str!("../lune_run/testing.luau")).eval()?;
    lua.globals().set("testing", testing)?;
    let work = Rc::new(Cell::new(0usize));
    let count = work.clone();
    lua.set_interrupt(move |_| {
        count.set(count.get() + 1);
        Ok(mlua::VmState::Continue)
    });
    lua.load(r#"
local clock = testing.clock()
local seen = 0
local function fire(i)
	seen += 1
	assert(i == seen and clock.now() == math.ceil(i / 4))
end
for i = 1, 4096 do
	clock.task.delay(math.ceil(i / 4), fire, i)
end
clock.advance(1024)
assert(seen == 4096)
"#).exec()?;
    // The reverse sorted array scanned over 8 million entries for this burst.
    assert!(work.get() < 4096 * 100, "{} interrupts for 4096 timers", work.get());
    Ok(())
}

#[test]
fn lune_timer_queue_preserves_slot_order_across_drains() {
    let lua = Lua::new();
    let thread = lua.create_thread(lua.load("return").into_function().unwrap()).unwrap();
    let now = Instant::now();
    let mut timers = TimerQueue::default();
    let mut pending = Vec::new();
    // The old scan chose the first minimum and swapped the last timer into its slot.
    // Exercise ties, pushes during a drain, and reuse after the index empties.
    for buckets in [1, 7, 257] {
        for i in 0..768 {
            let started = now + Duration::from_micros(i);
            let deadline = now + Duration::from_secs(1 + i * 37 % buckets);
            pending.push((deadline, started));
            timers.push(TimerEntry { deadline, started, thread: thread.clone(), args: Vec::new(), is_wait: false });
            if i % 3 != 0 {
                continue;
            }
            let slot = pending.iter().enumerate().min_by_key(|(_, t)| t.0).unwrap().0;
            let timer = timers.pop().unwrap();
            assert_eq!((timer.deadline, timer.started), pending.swap_remove(slot));
        }
        assert_eq!(timers.by_deadline.len(), pending.len());
        while let Some((slot, _)) = pending.iter().enumerate().min_by_key(|(_, t)| t.0) {
            let timer = timers.pop().unwrap();
            assert_eq!((timer.deadline, timer.started), pending.swap_remove(slot));
        }
        assert!(timers.pop().is_none());
    }
}

#[test]
fn lune_testing_project_and_clock() {
    let dir = crate::test_temp::Temp::new("lune-testing");
    let script = dir.join("testing_test.luau");
    fs::write(&script, include_str!("../lune_run/testing_test.luau")).unwrap();
    let out = run_one(&script.to_string_lossy(), vec![dir.to_string_lossy().into_owned()], true, false, None);
    assert_eq!(out.code, 0, "{}", out.output);
    assert_eq!(out.output.trim(), "OK");
}

#[test]
fn lune_runner_executes_native_vector3_and_serde() {
    let dir = crate::test_temp::Temp::new("lune-test");
    let script = dir.join("smoke.luau");
    fs::write(
        &script,
        r#"
local roblox = require("@lune/roblox")
local serde = require("@lune/serde")
local luau = require("@lune/luau")
local task = require("@lune/task")
local process = require("@lune/process")

local v = roblox.Vector3.new(3, 4, 0)
assert(type(v) == "vector", "native vector expected")
assert(typeof(v) == "Vector3", "typeof Vector3 expected")
assert(v.Magnitude == 5, "Magnitude")
local cf = roblox.CFrame.new(1, 2, 3)
local pt = cf:PointToWorldSpace(v)
assert(typeof(pt) == "Vector3" and pt.X == 4 and pt.Y == 6 and pt.Z == 3, "CFrame interop")

local part = roblox.Instance.new("Part")
part.Position = v
assert(typeof(part.Position) == "Vector3" and part.Position.X == 3, "Instance Vector3 prop")

local enc = serde.encode("json", { a = 1, b = "hi" })
local dec = serde.decode("json", enc)
assert(dec.a == 1 and dec.b == "hi", "json roundtrip")
assert(serde.decompress("zstd", serde.compress("zstd", "hello world")) == "hello world", "zstd")

local fn = luau.load(luau.compile("return 40 + 2", { optimizationLevel = 2 }))
assert(fn() == 42, "luau load")

local ran = false
task.defer(function() ran = true end)
assert(process.args[1] == "hello", "args")
print("OK")
"#,
    )
    .unwrap();
    let out = run_one(&script.to_string_lossy(), vec!["hello".into()], true, false, None);
    assert_eq!(out.code, 0, "stderr/stdout: {}", out.output);
    assert_eq!(out.output.trim(), "OK");
}

/// `r-engine lune`'s native Vector3 table keeps `vector_methods`'s distinct lowercase `lerp` C function
/// (named `"lerp"`, not `rawequal` to `Lerp`, naming `'lerp'` in dotted errors) matching the engine.
#[test]
fn lune_runner_vector3_lowercase_lerp_matches_client() {
    let dir = crate::test_temp::Temp::new("lune-lerp-test");
    let script = dir.join("lerp.luau");
    fs::write(
        &script,
        r#"
local roblox = require("@lune/roblox")
local a = roblox.Vector3.new(0, 2, 4)
local b = roblox.Vector3.new(10, 6, 8)
local m1 = a:lerp(b, 0.5)
local m2 = a:Lerp(b, 0.5)
assert(m1 == m2 and m1.X == 5 and m1.Y == 4 and m1.Z == 6, "lerp value")
assert(not rawequal(a.lerp, a.Lerp), "lerp must be distinct from Lerp")
local s1, l1, n1, ar1, v1 = debug.info(a.lerp, "slna")
local s2, l2, n2, ar2, v2 = debug.info(a.Lerp, "slna")
assert(s1 == "[C]" and l1 == -1 and n1 == "lerp" and ar1 == 0 and v1 == true, `bad lerp info: {s1}|{l1}|{n1}|{ar1}|{v1}`)
assert(s2 == "[C]" and l2 == -1 and n2 == "Lerp" and ar2 == 0 and v2 == true, `bad Lerp info: {s2}|{l2}|{n2}|{ar2}|{v2}`)
local ok1, err1 = pcall(a.lerp)
local ok2, err2 = pcall(a.lerp, a)
assert(not ok1 and string.find(tostring(err1), "to 'lerp'", 1, true), `bad err1: {err1}`)
assert(not ok2 and string.find(tostring(err2), "to 'lerp'", 1, true), `bad err2: {err2}`)
local c = roblox.Color3.new(0, 0.5, 1):lerp(roblox.Color3.new(1, 0.25, 0.25), 0.5)
assert(math.abs(c.R - 0.5) < 1e-6 and math.abs(c.G - 0.375) < 1e-6 and math.abs(c.B - 0.625) < 1e-6, "Color3:lerp")
print("OK")
"#,
    )
    .unwrap();
    let out = run_one(&script.to_string_lossy(), Vec::new(), true, false, None);
    assert_eq!(out.code, 0, "stderr/stdout: {}", out.output);
    assert_eq!(out.output.trim(), "OK");
}

/// Lune's Enum.KeyCode.Unknown reads as in a 0.747 client: the legacy name of KeyCode's value 0, None, which rbx-dom's
/// database 741 lists as None where 700 listed Unknown. The game's input code and its tools' tests read it.
#[test]
fn lune_enum_keycode_unknown_is_value_zero() {
    let dir = crate::test_temp::Temp::new("lune-keycode-unknown");
    let script = dir.join("unknown.luau");
    fs::write(
        &script,
        r#"
local Enum = require("@lune/roblox").Enum
local unknown = Enum.KeyCode.Unknown
assert(unknown.Value == 0, `KeyCode.Unknown.Value {unknown.Value}`)
assert(unknown == Enum.KeyCode.None and unknown.EnumType == Enum.KeyCode, "Unknown is None's legacy name")
assert(unknown.Name == "None" and tostring(unknown) == "Enum.KeyCode.None", `{unknown.Name} {unknown}`)
for _, item in Enum.KeyCode:GetEnumItems() do
	assert(item.Name ~= "Unknown", "a legacy name is not enumerated")
end
assert(Enum.RaycastFilterType.Blacklist == Enum.RaycastFilterType.Exclude, "RaycastFilterType.Blacklist")
local ok, err = pcall(function() return Enum.KeyCode.NoSuchKey end)
assert(not ok and string.find(tostring(err), "The enum item 'NoSuchKey' does not exist for enum 'KeyCode'", 1, true), tostring(err))
print("OK")
"#,
    )
    .unwrap();
    let out = run_one(&script.to_string_lossy(), Vec::new(), true, false, None);
    assert_eq!(out.code, 0, "stderr/stdout: {}", out.output);
    assert_eq!(out.output.trim(), "OK");
}

/// Lune's Enum answers every item name the engine's does (a 0.747 client's items and legacy names: data/reflection.json,
/// reflection.rs ITEM_ALIASES) with the engine's value, but for the enums and items newer than rbx-dom's database. An
/// update of the database that drops or renames an item a client still has fails here and names it, as 741 did
/// KeyCode.Unknown.
#[test]
fn lune_enum_answers_every_item_name_the_engine_does() {
    /// The engine's enums rbx-dom's database (741) does not describe, and the items of the others whose value it lists
    /// under no name: newer than the database, so Lune's Enum cannot make them.
    #[rustfmt::skip]
    const NEWER_THAN_DATABASE: &[&str] = &[
        "AccountLinkAvailability", "AudioSortType", "AvatarEffectType", "AvatarSettingsTouchAndQueryDetectionMode",
        "CameraRotateCursorLock", "ContentExportFormat", "ContentExportIssue", "ExperienceRatingResult", "FeatureChannelEncoding",
        "FeatureMatchingSource", "FeatureNormalization", "FeatureSelectionMode", "FollowTwistBoneAxisMode", "GameDownloadPhase",
        "GameDownloadResult", "GameDownloadStartResult", "GuiNavigationDirection", "LightAttenuationMode", "MemoryPressure",
        "MergeConflictType", "MetadataFieldType", "NavigationGenerationScope", "NavigationModifierMode", "NavigationPathFollowerStatus",
        "NavigationPathStatus", "OrthographicMode", "ParticleEmitter2DEmissionMode", "PlayerDeviceTrustDecision",
        "PlayerDeviceTrustLevel", "PlayerPresence", "ProjectionType", "PromptAccountLinkResult", "ReplicationMode",
        "RobuxTransferEligibility", "SerializationFormat", "SlimEligibilityProblemType", "StudioCameraMode", "SyncConflictResolution",
        "TestCaseStatus", "TestRunStatus", "TextChatCommandMatchMode", "UIBlurStrength", "UIInteractionMode", "VRPresentationMode",
        "VirtualFileAccessMode", "WindowFullscreenMethod",
        // items
        "AnimationNodeType.CompositeNode", "AnimationValueNodeType.FeatureMatching", "AppShellActionType.CampaignPageLoaded",
        "AppShellActionType.TapCampaignPageTab", "AssetType.AnimatedImage", "AssetType.ComputeFunction", "AssetType.SpawnEffect",
        "AvatarAssetType.SpawnEffect", "AvatarSettingsHitAndTouchDetectionMode.UseHitbox", "ConnectionError.ServerOutOfMemory",
        "DomainType.Global", "DomainType.Group", "EasingStyle.Bezier", "EasingStyle.Spring", "EngineFolder.ClientSettings",
        "FriendsCallingEndReason.NoReason", "ImageCombineType.Darken", "ImageCombineType.Difference", "ImageCombineType.HardLight",
        "ImageCombineType.Lighten", "ImageCombineType.Overlay", "ImageCombineType.Screen", "ImageCombineType.SoftLight",
        "InputActionType.CFrame", "InternalVideoUsage.InterstitialAd", "KeyCode.Gravity", "KeyCode.LinearAcceleration",
        "KeyCode.PitchRate", "KeyCode.PitchTilt", "KeyCode.RollRate", "KeyCode.RollTilt", "KeyCode.RotationRate",
        "KeyCode.SpatialOrientation", "KeyCode.YawRate", "MergeStatus.Recovering", "ModerationResultLabel.Bullying",
        "ModerationResultLabel.Discrimination", "ModerationResultLabel.HighSeverity", "ModerationResultLabel.RomanticOrSexual",
        "ModerationResultLabel.Violence", "PartType.Capsule", "PioneerSource.RobloxPioneerTest", "TextInputType.AlphanumericCode",
    ];
    let reflection = crate::reflection::Reflection::shared().unwrap();
    let mut names = Vec::new();
    for info in &reflection.enums {
        for (item, &id) in &info.by_name {
            names.push(json!([&*info.name, &**item, reflection.enum_item_info(id).value]));
        }
    }
    assert!(names.len() > 3000, "{} item names", names.len());
    let dir = crate::test_temp::Temp::new("lune-enum-names");
    let list = dir.join("names.json");
    fs::write(&list, Json::Array(names).to_string()).unwrap();
    let script = dir.join("names.luau");
    fs::write(
        &script,
        r#"
local fs = require("@lune/fs")
local serde = require("@lune/serde")
local process = require("@lune/process")
local Enum = require("@lune/roblox").Enum
local missing = {}
for _, entry in serde.decode("json", fs.readFile(process.args[1])) do
	local enumName, itemName, value = entry[1], entry[2], entry[3]
	local enumOk, enum = pcall(function() return Enum[enumName] end)
	if not enumOk then
		missing[enumName] = true
	else
		local ok, item = pcall(function() return enum[itemName] end)
		if not ok then
			missing[`{enumName}.{itemName}`] = true
		elseif item.Value ~= value then
			missing[`{enumName}.{itemName} is {item.Value}, not {value}`] = true
		end
	end
end
for line in missing do
	print(line)
end
"#,
    )
    .unwrap();
    let out = run_one(&script.to_string_lossy(), vec![list.to_string_lossy().into_owned()], true, false, None);
    assert_eq!(out.code, 0, "stderr/stdout: {}", out.output);
    let mut missing: Vec<&str> = out.output.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    missing.sort_unstable();
    let mut newer = NEWER_THAN_DATABASE.to_vec();
    newer.sort_unstable();
    let unanswered: Vec<&str> = missing.iter().filter(|name| !newer.contains(name)).copied().collect();
    assert!(unanswered.is_empty(), "Lune's Enum does not answer these names a client knows: {unanswered:?}");
    let answered: Vec<&str> = newer.iter().filter(|name| !missing.contains(name)).copied().collect();
    assert!(answered.is_empty(), "rbx-dom's database now has these; take them out of NEWER_THAN_DATABASE: {answered:?}");
}

/// roblox.deserializeModel and deserializePlace read a Roblox archive (.rbx) as the file it holds, with the values
/// kept outside its scene put back (a script's Source), and refuse a damaged one with the archive reader's error, and a
/// binary file cut short with one that says so.
#[test]
fn lune_deserializes_archives_with_their_scripts_sources() {
    use rbx_dom_weak::{InstanceBuilder, WeakDom};
    let dir = crate::test_temp::Temp::new("lune-archive");
    let source = format!("return \"{}\"
", "abcdefghij".repeat(40));
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let module = dom.insert(dom.root_ref(), InstanceBuilder::new("ModuleScript").with_name("Module").with_property("Source", source.clone()));
    let mut model = Vec::new();
    rbx_binary::to_writer(&mut model, &dom, &[module]).unwrap();
    let mut place = Vec::new();
    let storage = dom.insert(dom.root_ref(), InstanceBuilder::new("ReplicatedStorage"));
    dom.transfer_within(module, storage);
    rbx_binary::to_writer(&mut place, &dom, &[storage]).unwrap();
    fs::write(dir.join("Cut.rbxm"), &model[..model.len() - 1]).unwrap();
    fs::write(dir.join("Cut.rbxl"), &place[..place.len() / 2]).unwrap();
    let model = r_object_archive::Builder::model(model).externalize(256).build().unwrap();
    let mut damaged = model.clone();
    let at = damaged.windows(10).position(|window| window == b"abcdefghij").unwrap();
    damaged[at] ^= 1;
    fs::write(dir.join("Model.rbx"), &model).unwrap();
    fs::write(dir.join("Damaged.rbx"), &damaged).unwrap();
    fs::write(dir.join("Place.rbx"), r_object_archive::Builder::place(place).externalize(256).build().unwrap()).unwrap();
    let script = dir.join("archive.luau");
    fs::write(
        &script,
        r#"
local fs = require("@lune/fs")
local process = require("@lune/process")
local roblox = require("@lune/roblox")
local dir = process.args[1]
local model = roblox.deserializeModel(fs.readFile(dir .. "/Model.rbx"))
local place = roblox.deserializePlace(fs.readFile(dir .. "/Place.rbx"))
local damaged, message = pcall(roblox.deserializeModel, fs.readFile(dir .. "/Damaged.rbx"))
print(#model[1].Source, #place:GetService("ReplicatedStorage").Module.Source, damaged, string.find(tostring(message), "Roblox archive: invalid .rbx container", 1, true) ~= nil)
for _, read in { { roblox.deserializeModel, "/Cut.rbxm" }, { roblox.deserializePlace, "/Cut.rbxl" } } do
	local ok, message = pcall(read[1], fs.readFile(dir .. read[2]))
	print(ok, string.find(tostring(message), "binary model: the file is cut short", 1, true) ~= nil)
end
"#,
    )
    .unwrap();
    let out = run_one(&script.to_string_lossy(), vec![dir.to_string_lossy().into_owned()], true, false, None);
    assert_eq!(out.code, 0, "stderr/stdout: {}", out.output);
    assert_eq!(out.output.trim(), format!("{0}	{0}	false	true\nfalse	true\nfalse	true", source.len()));
}

/// roblox.serializeModel leaves out a Decal's ColorMap, as the rbx_binary 2 Lune 0.3.4 shipped with did (rbx-dom's database
/// migrates it to ColorMapContent, which it never writes: rbx_binary 3 panics writing it), and writes the rest. The model read
/// back has no ColorMap, and reading it raises as it did with rbx_binary 2 (Lune has no default for it).
#[test]
fn lune_serializes_a_property_rbx_binary_cannot_write_by_leaving_it_out() {
    let dir = crate::test_temp::Temp::new("lune-unwritable");
    let script = dir.join("unwritable.luau");
    fs::write(
        &script,
        r#"
local roblox = require("@lune/roblox")
local decal = roblox.Instance.new("Decal")
decal.Name = "D"
decal.Transparency = 0.5
decal.ColorMap = "rbxassetid://1"
local back = roblox.deserializeModel(roblox.serializeModel({ decal }))[1]
print(back.Name, back.Transparency, (pcall(function() return back.ColorMap end)))
"#,
    )
    .unwrap();
    let out = run_one(&script.to_string_lossy(), Vec::new(), true, false, None);
    assert_eq!(out.code, 0, "stderr/stdout: {}", out.output);
    assert_eq!(out.output.trim(), "D\t0.5\tfalse");
}

/// The codes and the order of what prints are Lune 0.10.2's, its release run on the same scripts
#[test]
fn lune_an_error_nothing_caught_exits_1() {
    let dir = std::env::temp_dir().join(format!("r-engine-lune-uncaught-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let cases: &[(&str, i32, &[&str])] = &[
        ("error('boom')", 1, &["boom"]),
        ("task.wait(0.01) error('boom')", 1, &["boom"]),
        ("task.spawn(function() error('boom') end) print('after')", 1, &["boom", "after"]),
        ("task.defer(function() error('boom') end) print('after')", 1, &["after", "boom"]),
        ("task.delay(0.01, function() error('boom') end) print('after')", 1, &["after", "boom"]),
        ("task.spawn(function() task.wait(0.01) error('boom') end) task.wait(0.05) print('end')", 1, &["boom", "end"]),
        ("coroutine.resume(coroutine.create(function() task.wait(0.01) error('boom') end)) print('after')", 1, &["after", "boom"]),
        // (the error is the task's: a pcall around the spawn catches nothing)
        ("print(pcall(function() task.spawn(function() error('boom') end) return 'fine' end))", 1, &["boom", "true\tfine"]),
        // what the script catches or cancels, and a task given an ended thread, is no failure
        ("task.spawn(function() task.wait(0.01) print((pcall(error, 'boom'))) end)", 0, &["false"]),
        ("print((coroutine.resume(coroutine.create(function() error('boom') end))))", 0, &["false"]),
        ("task.cancel(task.delay(0.01, function() error('boom') end)) print('end')", 0, &["end"]),
        ("local Ended = coroutine.create(function() end) coroutine.resume(Ended) task.spawn(Ended) task.defer(Ended) print('end')", 0, &["end"]),
        // process.exit's code stands whatever was raised before it, and nothing runs after it
        ("task.spawn(function() error('boom') end) task.wait(0.01) process.exit(0)", 0, &["boom"]),
        ("task.spawn(function() error('boom') end) task.wait(0.01) process.exit(3)", 3, &["boom"]),
        ("task.defer(function() error('boom') end) process.exit(0)", 0, &[]),
        ("task.spawn(function() process.exit(5) end) task.wait(0.01) error('boom')", 5, &[]),
    ];
    for (index, (source, code, printed)) in cases.iter().enumerate() {
        let script = dir.join(format!("case-{index}.luau"));
        fs::write(&script, format!("local task, process = require('@lune/task'), require('@lune/process')\n{source}\n")).unwrap();
        let out = run_one(&script.to_string_lossy(), Vec::new(), true, false, None);
        assert_eq!(out.code, *code, "{source}: {:?}", out.output);
        assert_eq!(out.output.contains("boom"), printed.contains(&"boom"), "{source}: {:?}", out.output);
        let mut rest = out.output.as_str();
        for text in *printed {
            let at = rest.find(text).unwrap_or_else(|| panic!("{source}: no {text:?} in its place in {:?}", out.output));
            rest = &rest[at + text.len()..];
        }
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn lune_runner_roblox_datatypes_instance_identity_and_env_isolation() {
    let dir = crate::test_temp::Temp::new("lune-compat");
    let script = dir.join("compat.luau");
    fs::write(
        &script,
        r#"
local roblox = require("@lune/roblox")
local luau = require("@lune/luau")

-- Two-argument ColorSequence and NumberSequence constructors
local cs = roblox.ColorSequence.new(roblox.Color3.fromRGB(255, 127.5, 0), roblox.Color3.new(0, 1, 0))
assert(#cs.Keypoints == 2 and cs.Keypoints[1].Time == 0 and cs.Keypoints[2].Time == 1, "ColorSequence 2-arg")
local ns = roblox.NumberSequence.new(0.25, 0.75)
assert(#ns.Keypoints == 2 and ns.Keypoints[1].Value == 0.25 and ns.Keypoints[2].Value == 0.75, "NumberSequence 2-arg")

-- CFrame.fromMatrix with explicit nil 4th argument
local cf = roblox.CFrame.fromMatrix(roblox.Vector3.new(1, 2, 3), roblox.Vector3.new(1, 0, 0), roblox.Vector3.new(0, 1, 0), nil)
assert(cf.Position.X == 1 and cf.Position.Y == 2 and cf.Position.Z == 3, "CFrame.fromMatrix nil z")

-- Fractional UDim / UDim2 / Color3.fromRGB offsets truncate like Roblox
local u = roblox.UDim.new(0.5, 12.9)
assert(u.Offset == 12, "UDim fractional offset")
local u2 = roblox.UDim2.fromOffset(1.8, -3.7)
assert(u2.X.Offset == 1 and u2.Y.Offset == -3, "UDim2 fractional offset")

-- Instance userdata identity across table keys and property reads
local folder = roblox.Instance.new("Folder")
local child = roblox.Instance.new("Part")
child.Name = "Hero"
child.Parent = folder
local seen = { [child] = 123 }
assert(seen[folder:FindFirstChild("Hero")] == 123, "Instance table key identity")
assert(folder:FindFirstChild("Hero") == child, "Instance equality")

-- Built-in QueryDescendants and implementMethod override
local found = folder:QueryDescendants("Part")
assert(#found == 1 and found[1] == child, "default QueryDescendants")
roblox.implementMethod("Instance", "QueryDescendants", function()
    return { "override" }
end)
assert(folder:QueryDescendants("Part")[1] == "override", "overridden QueryDescendants")

-- Enum fallback (GradientType)
assert(roblox.Enum.GradientType ~= nil, "Enum.GradientType")

-- ReflectionDatabase wrapper matches @lune/roblox API
local db = roblox.getReflectionDatabase()
assert(type(db) == "userdata" and tostring(db) == "ReflectionDatabase", "db tostring")
assert(db == roblox.getReflectionDatabase(), "db equality")
assert(type(db.Version) == "string" and #db.Version > 0, "db.Version")
assert(#db:GetClassNames() > 100 and #db:GetEnumNames() > 100, "db lists")
local partCls = db:GetClass("Part")
assert(partCls ~= nil and partCls == db:FindClass("  part ") and tostring(partCls) == "ReflectionDatabaseClass(Part)", "db class")
assert(partCls.Name == "Part" and partCls.Superclass == "FormFactorPart", "db class fields")
local shapeProp = partCls.Properties.Shape
assert(shapeProp ~= nil and shapeProp.Name == "Shape" and shapeProp.Datatype == "Enum.PartType", "db prop")
assert(tostring(shapeProp) == "ReflectionDatabaseProperty(Part > Shape)", "db prop tostring")
local basePartCls = db:GetClass("BasePart")
assert(basePartCls ~= nil and basePartCls.Properties.Material.Datatype == "Enum.Material", "db basepart prop")
assert(partCls.DefaultProperties.Anchored == false, "db default bool")
assert(partCls.DefaultProperties.Shape == roblox.Enum.PartType.Block, "db default enum")
assert(partCls.DefaultProperties.CFrame ~= nil, "db default cframe")
local matEnum = db:GetEnum("Material")
assert(matEnum ~= nil and matEnum == db:FindEnum("material") and tostring(matEnum) == "ReflectionDatabaseEnum(Material)", "db enum")
assert(matEnum.Name == "Material" and type(matEnum.Items.Plastic) == "number", "db enum items")

-- Top-level coroutine.running() is non-nil
assert(coroutine.running() ~= nil, "top-level coroutine.running")

-- luau.load with env=nil isolates child env so getfenv(fn).os override works without leaking to caller
local bc = luau.compile("return function() return os.clock() end", { optimizationLevel = 2 })
local factory = luau.load(bc, { debugName = "clock_mod", codegenEnabled = false })
local getClock = factory()
getfenv(getClock).os = { clock = function() return 9876.5 end }
assert(getClock() == 9876.5, "getfenv(fn).os override must work")
assert(os.clock() ~= 9876.5, "child env mutation must not leak to globals")

print("COMPAT_OK")
"#,
    )
    .unwrap();
    let out = run_one(&script.to_string_lossy(), vec![], true, false, None);
    assert_eq!(out.code, 0, "stderr/stdout: {}", out.output);
    assert_eq!(out.output.trim(), "COMPAT_OK");
}

#[test]
fn batch_fs_cache_disables_on_in_repo_write() {
    let cache = BatchFsCache::new();
    assert!(!cache.disabled.load(Ordering::Acquire));
    cache.invalidate_if_repo_path("/outside/tmp.txt");
    assert!(!cache.disabled.load(Ordering::Acquire), "outside-repo write must not disable cache");
    cache.invalidate_if_repo_path("tools/some_file.luau");
    assert!(cache.disabled.load(Ordering::Acquire), "in-repo write must disable cache");
}
