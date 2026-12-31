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
fn testing_clock_does_not_scan_the_queue_for_each_timer() -> LuaResult<()> {
    // Count VM interrupts (including loop back edges), not wall time. The clock needs none of the project libraries.
    let lua = Lua::new().expect("VM");
    #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
    lua.set_eager_jit(false);
    lua.globals().unwrap().put("require", lua.create_action(c"", |_, _| Ok(()))?)?;
    let testing: LuaTable = lua.load("=Test", include_str!("../lune_run/testing.luau")).and_then(|f| f.call_one(&[])).and_then(|v| v.read())?;
    lua.globals().unwrap().put("testing", testing)?;
    let work = Rc::new(Cell::new(0usize));
    let count = work.clone();
    lua.set_interrupt(move || {
        count.set(count.get() + 1);
        None
    })?;
    lua.load("=Test", r#"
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
"#).and_then(|f| f.call_void(&[]))?;
    // The reverse sorted array scanned over 8 million entries for this burst.
    assert!(work.get() < 4096 * 100, "{} interrupts for 4096 timers", work.get());
    Ok(())
}

#[test]
fn lune_timer_queue_preserves_slot_order_across_drains() {
    let lua = Lua::new().expect("VM");
    let thread = lua.create_thread(&lua.load("=Test", "return").unwrap()).unwrap();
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

/// Runs `source` with `args` from a temporary folder of its own (`name`: tests run side by side) and checks what it prints
fn check_script(name: &str, source: &str, args: Vec<String>, printed: &str) {
    let dir = crate::test_temp::Temp::new(&format!("lune-{name}"));
    check_script_in(&dir, source, args, printed);
}

fn check_script_in(dir: &std::path::Path, source: &str, args: Vec<String>, printed: &str) {
    let script = dir.join("script.luau");
    fs::write(&script, source).unwrap();
    let out = run_one(&script.to_string_lossy(), args, true, false, None);
    assert_eq!(out.code, 0, "stderr/stdout: {}", out.output);
    assert_eq!(out.output.trim(), printed);
}

#[test]
fn lune_runner_executes_native_vector3_and_serde() {
    check_script(
        "smoke",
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
collectgarbage("stop")
assert(not collectgarbage("isrunning") and collectgarbage("count") > 0)
collectgarbage("restart")
assert(collectgarbage("isrunning") and type(collectgarbage("step", 1)) == "boolean")
assert(serde.encode("json", {1, 2.5, {3}}) == "[1,2.5,[3]]", "dense array and integer encoding")
assert(serde.encode("json", {[1.5] = 4}) == '{"1.5":4}', "fractional keys are not array indices")
assert(serde.decompress("zstd", serde.compress("zstd", "hello world")) == "hello world", "zstd")

local fn = luau.load(luau.compile("return 40 + 2", { optimizationLevel = 2 }))
assert(fn() == 42, "luau load")

local ran = false
task.defer(function() ran = true end)
assert(process.args[1] == "hello", "args")
print("OK")
"#,
        vec!["hello".into()],
        "OK",
    );
}

/// `r-engine lune`'s native Vector3 table keeps `vector_methods`'s distinct lowercase `lerp` C function
/// (named `"lerp"`, not `rawequal` to `Lerp`, naming `'lerp'` in dotted errors) matching the engine.
#[test]
fn lune_runner_vector3_lowercase_lerp_matches_client() {
    check_script(
        "lerp",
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
        vec![],
        "OK",
    );
}

/// Lune's Enum.KeyCode.Unknown reads as in a 0.747 client: the legacy name of KeyCode's value 0, None, which rbx-dom's
/// database lists as None since 741, where 700 listed Unknown. The game's input code and its tools' tests read it.
#[test]
fn lune_enum_keycode_unknown_is_value_zero() {
    check_script(
        "keycode-unknown",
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
        vec![],
        "OK",
    );
}

/// Lune's Enum answers every item name the engine's does (a 0.747 client's items and legacy names: data/reflection.json,
/// reflection.rs ITEM_ALIASES) with the engine's value. An update of the database that drops or renames an item a client
/// still has fails here and names it, as does a dump newer than the database, as 741 did
/// KeyCode.Unknown.
#[test]
fn lune_enum_answers_every_item_name_the_engine_does() {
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
    let unanswered: Vec<&str> = out.output.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    assert!(unanswered.is_empty(), "Lune's Enum does not answer these names a client knows: {unanswered:?}");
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
    check_script(
        "unwritable",
        r#"
local roblox = require("@lune/roblox")
local decal = roblox.Instance.new("Decal")
decal.Name = "D"
decal.Transparency = 0.5
decal.ColorMap = "rbxassetid://1"
local back = roblox.deserializeModel(roblox.serializeModel({ decal }))[1]
print(back.Name, back.Transparency, (pcall(function() return back.ColorMap end)))
"#,
        vec![],
        "D\t0.5\tfalse",
    );
}

/// The codes and the order of what prints are Lune 0.10.2's, its release run on the same scripts
#[test]
fn lune_entry_error_drains_yielding_finalizers() {
    check_entry_error_cleanup("");
}

#[test]
fn lune_entry_error_after_wait_drains_yielding_finalizers_once_with_deadline() {
    check_entry_error_cleanup("task.wait(0.001)");
}

fn check_entry_error_cleanup(before_error: &str) {
    let dir = crate::test_temp::Temp::new("lune-entry-finalizers");
    let script = dir.join("script.luau");
    fs::write(&script, format!(r#"
        local task = require("@lune/task")
        coroutine.finally(coroutine.running(), function(status, err)
            assert(err == "entry-error")
            print("older", status)
        end)
        coroutine.finally(coroutine.running(), function(status, err)
            assert(err == "entry-error")
            print("newer", status)
            task.wait(0.001)
            print("resumed")
        end)
        {before_error}
        task.delay(12, print, "past cleanup deadline")
        error("entry-error", 0)
    "#)).unwrap();
    let start = Instant::now();
    let out = run_one(&script.to_string_lossy(), Vec::new(), true, false, None);
    assert_eq!(out.code, 1);
    assert_eq!(out.output, "newer\terror\nresumed\nolder\terror\nentry-error\n");
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn lune_an_error_nothing_caught_exits_1() {
    let dir = crate::test_temp::Temp::new("lune-uncaught");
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
}

#[test]
fn lune_runner_roblox_datatypes_instance_identity_and_env_isolation() {
    check_script(
        "compat",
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

-- its selectors are the engine's (services/query.rs)
local model = roblox.Instance.new("Model")
model.Name = "Rig"
model.Parent = folder
local arm = roblox.Instance.new("Part")
arm.Name = "Arm"
arm.Transparency = 0.5
arm.Anchored = true
arm:SetAttribute("Side", "Left")
arm:SetAttribute("Disabled", false)
arm:AddTag("Limb")
arm.Parent = model
local weld = roblox.Instance.new("Weld")
weld.Parent = arm
local function query(selector)
    local names = {}
    for _, instance in folder:QueryDescendants(selector) do
        table.insert(names, instance.Name)
    end
    return table.concat(names, " ")
end
for selector, expected in {
    ["Model > Part"] = "Arm",
    ["> Part"] = "Hero",
    [">> Part"] = "Hero Arm",
    ["Model >> Weld"] = "Weld",
    ["Model > Weld"] = "",
    ["Part .Limb"] = "Arm",
    ["Part:not(.Limb)"] = "Hero",
    ["Part:has(> Weld)"] = "Arm",
    ["Model:has(Weld)"] = "Rig",
    ["[Name = Arm]"] = "Arm",
    ["[Transparency = 0.5]"] = "Arm",
    ["Part[Anchored = true]"] = "Arm",
    ["[$Side = Left]"] = "Arm",
    ["[$Side]"] = "Arm",
    ["[$Disabled]"] = "Arm",
    ["[$Disabled = false]"] = "Arm",
    ["Part:not([$Disabled])"] = "Hero",
    ["Weld, #Hero, Weld"] = "Weld Hero Weld",
    [""] = "",
} do
    assert(query(selector) == expected, `{selector}: {query(selector)}`)
end
arm.Material = roblox.Enum.Material.Neon
arm.Size = roblox.Vector3.new(1, 2, 3)
assert(query("Part[Material = Neon]") == "Arm" and query("[Material = Enum.Material.Neon]") == "", "enum filter")
arm:SetAttribute("Count", 17)
arm:SetAttribute("Offset", roblox.Vector3.new(0, 0, 0))
assert(query('[$Count=" 17"]') == "Arm" and query('[$Count=0x11]') == "Arm")
assert(query("[$Missing=nil]") == "" and query('Part[Transparency=""]') == "Hero")
for selector, expected in {
    ['[$Count="17 "]'] = "Cannot compare numerical attribute Count to a value '17 '",
    ["[$Offset=zero]"] = "Attribute Offset of type Vector3 is not supported for comparison",
    ["Part >"] = "",
    ["Part)"] = "Unexpected trailing character: ')'",
    ["Part#Arm[Size = 1]"] = "Property Size of type Vector3 is not supported for comparison",
} do
    local ok, message = pcall(query, selector)
    assert(not ok and string.find(tostring(message), expected, 1, true), `{selector}: {message}`)
end
model:Destroy()
roblox.implementMethod("Instance", "QueryDescendants", function()
    return { "override" }
end)
assert(folder:QueryDescendants("Part")[1] == "override", "overridden QueryDescendants")

-- Enum.GradientType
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
        vec![],
        "COMPAT_OK",
    );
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

/// Runs `source` as a script with the libraries its cases use, in a folder of its own: its code and output
fn run_case(name: &str, source: &str) -> RunOutcome {
    let dir = std::env::temp_dir().join(format!("r-engine-lune-{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let script = dir.join("script.luau");
    fs::write(&script, format!("local task, process, stdio, fs, serde = require('@lune/task'), require('@lune/process'), require('@lune/stdio'), require('@lune/fs'), require('@lune/serde')\n{source}\n")).unwrap();
    let out = run_one(&script.to_string_lossy(), Vec::new(), true, true, None);
    let _ = fs::remove_dir_all(&dir);
    out
}

/// A cancelled thread that ended leaves nothing behind that a later thread at its address would meet; one that cancels itself while
/// it runs goes no further than its next wait
#[test]
fn a_cancelled_thread_is_the_only_one_cancelled() {
    let out = run_case(
        "cancel",
        r#"
        for _ = 1, 3000 do
            local Done = coroutine.create(function() end)
            coroutine.resume(Done)
            task.cancel(Done)
        end
        collectgarbage("collect")
        collectgarbage("collect")
        local Ran = 0
        for _ = 1, 3000 do
            task.defer(function() Ran += 1 end)
        end
        task.cancel(task.defer(function() Ran += 100000 end))
        task.cancel(task.delay(0, function() Ran += 100000 end))
        task.spawn(function()
            task.cancel(coroutine.running())
            task.spawn(coroutine.running()) -- cannot resume itself or clear the pending cancellation
            Ran += 0.5
            task.wait()
            Ran += 100000
        end)
        task.wait(0.05)
        print(Ran)
        "#,
    );
    assert_eq!((out.code, out.output.trim()), (0, "3000.5"));
}

/// A wait or delay past what a clock counts is for ever, as one of `math.huge` says: no panic, and the run ends with its other tasks
#[test]
fn a_wait_for_ever_waits_and_the_run_ends() {
    let out = run_case(
        "forever",
        "task.delay(math.huge, print, 'never') task.delay(1e300, print, 'never') task.spawn(function() task.wait(math.huge) print('never') end) task.wait(0/0) task.wait(0.01) print('end') task.wait(math.huge) print('never')",
    );
    assert_eq!((out.code, out.output.trim()), (0, "end"));
}

/// process.exit never comes back to the script, whatever catches its error, and the first code stands
#[test]
fn process_exit_is_not_caught() {
    for (source, code) in [
        ("local Ok = pcall(function() process.exit(0) end) if not Ok then process.exit(1) end", 0),
        ("pcall(process.exit, 3) print('after')", 3),
        ("coroutine.resume(coroutine.create(function() process.exit(4) end)) print('after') process.exit(5)", 4),
        ("xpcall(process.exit, function() print('handler') end, 6) for _ = 1, 10 do print('after') end", 6),
        ("task.defer(print, 'after') pcall(process.exit, 7) while true do end", 7),
    ] {
        let out = run_case("exit", source);
        assert_eq!((out.code, out.output.as_str()), (code, ""), "{source}");
    }
}

/// `export type` is blanked where it is code, never inside a string or a comment
#[test]
fn an_export_in_a_string_or_comment_stays() {
    let source = "export type A = number\n  export  type B<T> = { T }\nlocal S = [[\nexport type C = 1\n]] local Q = 'a\\\nexport type D'\n--[=[\nexport type E\n]=]\nlocal I = `{ {\n1 } }\nexport type F {\"`\"}\\u{41}`\nexport type G = {}\nexport typeof = 1\nlocal exported = 2";
    let wanted = source.replacen("export type A", "       type A", 1).replacen("export  type B", "        type B", 1).replacen("export type G", "       type G", 1);
    assert_eq!(sanitize_for_wrapper(source), wanted);
    let continued = "local s = 'a\\z\n  export type'\nexport type T = number";
    assert_eq!(sanitize_for_wrapper(continued), "local s = 'a\\z\n  export type'\n       type T = number");
    let out = run_case("export", "export type A = number\nlocal Text = [[\nexport type B = string\n]]\nprint(#Text, (string.gsub(Text, '%s+$', '')))");
    assert_eq!((out.code, out.output.trim()), (0, "23\texport type B = string"));
}

/// What a script writes to `process.env` is there for it and the programs it starts, and for no other job of the process
#[test]
fn a_script_sets_its_own_environment() {
    let print_it = if cfg!(windows) { "process.exec('cmd', {'/C', 'echo %R_ENGINE_LUNE_TEST%'})" } else { "process.exec('sh', {'-c', 'echo $R_ENGINE_LUNE_TEST'})" };
    let out = run_case(
        "env",
        &format!(
            "print(process.env.R_ENGINE_LUNE_TEST) process.env.R_ENGINE_LUNE_TEST = 'mine' print(process.env.R_ENGINE_LUNE_TEST) stdio.write({print_it}.stdout)
             local Found for Name, Value in process.env do if Name == 'R_ENGINE_LUNE_TEST' then Found = Value end end print(Found)
             process.env.R_ENGINE_LUNE_TEST = nil print(process.env.R_ENGINE_LUNE_TEST, (pcall(function() process.env['a=b'] = '1' end)))"
        ),
    );
    assert_eq!(out.output.split_whitespace().collect::<Vec<_>>(), ["nil", "mine", "mine", "mine", "nil", "false"], "{}", out.output);
    assert_eq!(std::env::var_os("R_ENGINE_LUNE_TEST"), None);
}

/// stdio.write takes a string's bytes, UTF-8 or not; an output past what a job keeps says that its start is gone
#[test]
fn output_is_bytes_and_a_cut_one_says_so() {
    let sink = OutputSink::new(true);
    sink.write_stdout(b"\xE2\x82");
    sink.write_stdout(b"\xAC\xFF");
    assert_eq!(*sink.buf.borrow(), b"\xE2\x82\xAC\xFF");
    assert_eq!(sink.take(), "\u{20AC}\u{FFFD}");
    let out = run_case("cut", "print('first') for _ = 1, 700 do print(string.rep('x', 1023)) end print('last')");
    assert!(out.output.starts_with("[r-engine lune: the output passed 512 KiB, its start was cut]\n"), "{}", &out.output[..100]);
    assert!(!out.output.contains("first") && out.output.ends_with("last\n") && out.output.len() < 600 * 1024);
}

/// process.exec's options are Lune's: the input a program reads, where its output goes, and an error for a value of a wrong type
#[test]
fn exec_takes_lunes_options() {
    // (an odd number of bytes: Windows' sort takes a short even one for UTF-16)
    let sort = "process.exec('sort', {}, { stdin = 'bb\\naaa\\n'";
    let out = run_case(
        "exec",
        &format!(
            "local function Lines(Out) return table.concat(string.split((string.gsub(Out, '%s+', ' ')), ' '), ',') end
             print(Lines({sort} }}).stdout), Lines({sort}, stdio = 'none' }}).stdout), Lines({sort}, stdio = {{ stderr = 'inherit' }} }}).stdout))
             print(Lines({sort}, stdio = 'inherit' }}).stdout))
             print(Lines({sort}, stdio = 'forward' }}).stdout))
             for Name, Value in {{ stdin = 5, stdio = 'no such kind', shell = 5, cwd = {{}}, env = 'x' }} do
                 local Ok, Message = pcall(process.exec, 'sort', {{}}, {{ [Name] = Value }})
                 print(Ok, string.find(tostring(Message), `option '{{Name}}'`, 1, true) ~= nil)
             end"
        ),
    );
    assert_eq!(out.code, 0, "{}", out.output);
    let lines: Vec<&str> = out.output.lines().map(str::trim_end).collect();
    assert_eq!(lines[..8], ["aaa,bb,\t\taaa,bb,", "aaa", "bb", "", "aaa", "bb", "aaa,bb,", "false\ttrue"], "{lines:?}");
    assert!(lines[8..].iter().all(|line| *line == "false\ttrue") && lines.len() == 12, "{lines:?}");
}

/// process.create gives the program while it runs: it takes input, answers, and ends when it is told to, the script's other tasks
/// going on meanwhile; one still running when the script ends goes with it
#[test]
fn a_created_process_runs_beside_the_script() {
    let (sort, forever) = if cfg!(windows) { ("'sort', {}", "'ping', {'-n', '60', '127.0.0.1'}") } else { ("'sort', {}", "'sleep', {'60'}") };
    let started = Instant::now();
    let out = run_case(
        "create",
        &format!(
            "local Ticks = 0 task.spawn(function() while true do task.wait(0.005) Ticks += 1 if Ticks > 100000 then break end end end)
             local Sort = process.create({sort})
             Sort.stdin:write('bb\\n') Sort.stdin:write('aaa\\n') Sort.stdin:close()
             local Status = Sort.status()
             print(Status.ok, Status.code, (string.gsub(Sort.stdout:readToEnd(), '%s+', ' ')), Sort.stdout:read())
             local Forever = process.create({forever})
             task.delay(0.1, Forever.kill)
             print(Forever.status().ok, Ticks > 0, type(Forever.pid))
             process.create({forever})
             process.exit(0)"
        ),
    );
    assert_eq!((out.code, out.output.trim()), (0, "true\t0\taaa bb \tnil\nfalse\ttrue\tnumber"), "{}", out.output);
    assert!(started.elapsed() < Duration::from_secs(30), "the program left running was waited for");
}

#[test]
fn lune_require_waits_for_a_child_while_another_task_writes() {
    let dir = crate::test_temp::Temp::new("lune-require-child");
    fs::write(dir.join("sorted.luau"), r#"
        local task = require("@lune/task")
        local Sort = require("@lune/process").create("sort", {})
        task.delay(0.01, function()
            Sort.stdin:write("bb\naaa\n")
            Sort.stdin:close()
        end)
        local Text = Sort.stdout:readToEnd()
        local Status = Sort.status()
        print(Status.ok, Status.code, (string.gsub(Text, "%s+", ",")))
        return {}
    "#).unwrap();
    check_script_in(&dir, r#"
        local First = require("./sorted")
        print(type(First), First == require("./sorted"))
    "#, Vec::new(), "true\t0\taaa,bb,\ntable\ttrue");
}

#[test]
fn lune_require_can_retry_a_failed_module_but_rejects_a_cycle() {
    let dir = crate::test_temp::Temp::new("lune-require-retry");
    fs::write(dir.join("state.luau"), "return { Attempts = 0 }").unwrap();
    fs::write(dir.join("cycle.luau"), "return require('./cycle')").unwrap();
    fs::write(dir.join("retry.luau"), r#"
        local State = require("./state")
        State.Attempts += 1
        require("@lune/task").wait()
        if State.Attempts == 1 then error("first attempt") end
        return State.Attempts
    "#).unwrap();
    check_script_in(&dir, r#"
        require("@lune/task").defer(print, "deferred")
        local Ok, Message = pcall(require, "./retry")
        assert(not Ok and string.find(tostring(Message), "first attempt", 1, true), tostring(Message))
        print("retrying")
        print(require("./retry"))
        Ok, Message = pcall(require, "./cycle")
        assert(not Ok and string.find(tostring(Message), "cyclic require of", 1, true), tostring(Message))
        print("done")
    "#, Vec::new(), "deferred\nretrying\n2\ndone");
}

#[test]
fn lune_require_shares_a_yielding_module_across_callers() {
    let dir = crate::test_temp::Temp::new("lune-require-shared");
    fs::write(dir.join("outer.luau"), "return require('./inner')").unwrap();
    fs::write(dir.join("inner.luau"), r#"
        print("once")
        require("@lune/task").wait()
        return { Thread = coroutine.running() }, "second"
    "#).unwrap();
    check_script_in(&dir, r#"
        local task = require("@lune/task")
        local First = task.spawn(function() require("./outer") print("cancelled") end)
        local Second = task.spawn(function() require("./inner") print("also cancelled") end)
        task.cancel(First)
        task.cancel(Second)
        local function check(Path)
            local Result, Extra = require(Path)
            assert(Extra == nil and Result.Thread ~= coroutine.running())
            print(Path, Result == require("./outer"))
        end
        task.spawn(check, "./inner")
        check("./outer")
    "#, Vec::new(), "once\n./inner\ttrue\n./outer\ttrue");
}

#[test]
fn lune_require_wakes_all_waiters_after_a_failed_load() {
    let dir = crate::test_temp::Temp::new("lune-require-errors");
    fs::write(dir.join("shared.luau"), r#"
        print("once")
        require("@lune/task").wait()
        error("shared failure")
    "#).unwrap();
    fs::write(dir.join("first.luau"), "return require('./second')").unwrap();
    fs::write(dir.join("second.luau"), "require('@lune/task').wait() return require('./first')").unwrap();
    check_script_in(&dir, r#"
        local task = require("@lune/task")
        local function check(Path, Expected)
            local Ok, Message = pcall(require, Path)
            assert(not Ok and string.find(tostring(Message), Expected, 1, true), tostring(Message))
            print(Expected)
        end
        task.spawn(check, "./shared", "shared failure")
        check("./shared", "shared failure")
        check("./first", "cyclic require")
    "#, Vec::new(), "once\nshared failure\nshared failure\ncyclic require");
}

#[test]
fn lune_a_refused_wait_leaves_no_wakeup_for_a_later_wait() {
    let dir = crate::test_temp::Temp::new("lune-require-refused");
    fs::write(dir.join("slow.luau"), "require('@lune/task').wait() return 7").unwrap();
    check_script_in(&dir, r#"
        local task = require("@lune/task")
        local function refused(Body)
            local Called = false
            table.sort({ 2, 1 }, function(A, B)
                local Ok, Message = pcall(Body)
                assert(not Ok and string.find(tostring(Message), "yield"))
                Called = true
                return A < B
            end)
            assert(Called)
        end
        refused(function() require("./slow") end)
        refused(task.wait)
        task.delay(0.005, print, "before")
        assert(type(task.wait(0.01)) == "number")
        print("after", require("./slow"))
    "#, Vec::new(), "before\nafter\t7");
}

#[test]
fn lune_require_only_wakes_a_thread_still_waiting_for_it() {
    let dir = crate::test_temp::Temp::new("lune-require-wake");
    fs::write(dir.join("state.luau"), "return {}").unwrap();
    fs::write(dir.join("slow.luau"), r#"
        local task = require("@lune/task")
        local state = require("./state")
        task.wait()
        task.defer(function() assert(coroutine.resume(state.caller)) end)
        return 7
    "#).unwrap();
    check_script_in(&dir, r#"
        local task = require("@lune/task")
        require("./state").caller = coroutine.running()
        print(require("./slow"))
        task.delay(0.005, print, "before")
        assert(type(task.wait(0.01)) == "number")
        print("after")
    "#, Vec::new(), "7\nbefore\nafter");
}

#[test]
fn lune_process_exit_in_a_module_stops_waiting_callers() {
    let dir = crate::test_temp::Temp::new("lune-require-exit");
    fs::write(dir.join("quit.luau"), "require('@lune/task').wait() require('@lune/process').exit(5)").unwrap();
    let script = dir.join("script.luau");
    fs::write(&script, "pcall(require, './quit') print('after')").unwrap();
    let out = run_one(&script.to_string_lossy(), Vec::new(), true, false, None);
    assert_eq!(out.code, 5, "{}", out.output);
    assert!(!out.output.contains("after"), "{}", out.output);
}

#[test]
fn lune_a_module_keeps_its_error_location_after_a_wait() {
    let dir = crate::test_temp::Temp::new("lune-require-trace");
    fs::write(dir.join("fault.luau"), "require('@lune/task').wait()\nerror('broken', 0)").unwrap();
    let script = dir.join("script.luau");
    fs::write(&script, "require('./fault')").unwrap();
    let out = run_one(&script.to_string_lossy(), Vec::new(), true, false, None);
    assert_eq!(out.code, 1, "{}", out.output);
    assert!(out.output.contains("broken") && out.output.contains("fault.luau:2"), "{}", out.output);
}

/// The trace holds a read that failed as well, and a result that rests on a file's times cannot be cached
#[test]
fn a_failed_read_is_in_the_trace() {
    let trace = |source: &str| run_case("trace", source).trace.expect("a trace");
    // (the scripts themselves lie outside the working folder, so `cacheable` is false for all: the sets are what a caller reads)
    let read = trace("pcall(fs.readFile, 'no/such/file.txt') pcall(fs.readDir, 'no/such/folder') pcall(fs.readFile, '.')");
    assert_eq!(read["stats"], json!({ "no/such/file.txt": "missing", "no/such/folder": "missing", ".": "dir" }), "{read}");
    let mut state = TraceState::new(true);
    assert!(state.cacheable);
    state.taint();
    assert!(!state.cacheable);
}

/// The batch's shared reads end with any write that may reach the working folder, however it is named, and with a program that was run
#[test]
fn batch_reads_end_with_an_absolute_write_or_a_program() {
    let here = std::env::current_dir().unwrap();
    let writes = |path: &str| {
        let cache = BatchFsCache::new();
        cache.invalidate_if_repo_path(path);
        cache.disabled.load(Ordering::Acquire)
    };
    let name = here.file_name().unwrap().to_string_lossy().into_owned();
    assert!(writes(&here.join("tools/x").to_string_lossy()) && writes(&format!("../{name}/x")) && writes(&here.to_string_lossy()) && writes(".."));
    assert!(!writes(&here.with_file_name(format!("{name}-other")).join("x").to_string_lossy()) && !writes("../elsewhere-x/y"));
    #[cfg(windows)]
    assert!(writes(&here.join("x").to_string_lossy().to_uppercase()));
    let dir = crate::test_temp::Temp::new("lune-batch-exec");
    let script = dir.join("script.luau");
    fs::write(&script, "require('@lune/process').exec('sort', {})").unwrap();
    let cache = std::sync::Arc::new(BatchFsCache::new());
    let out = run_one(&script.to_string_lossy(), Vec::new(), true, false, Some(cache.clone()));
    assert!(out.code == 0 && cache.disabled.load(Ordering::Acquire), "{}", out.output);
}

/// serde.decode refuses the malformed JSON Lune's serde_json refuses
#[test]
fn json_is_as_strict_as_serde_json() {
    let nested = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let cases = [
        r#""\u+041""#.to_string(), r#""\u004""#.into(), r#""\uD83D""#.into(), r#""\uD83Dx""#.into(), r#""\uD83D\n""#.into(), r#""\uD83DA""#.into(), r#""\uDE00""#.into(), r#""\uD83D\uDE00""#.into(),
        "\"a\tb\"".into(), "\"a\nb\"".into(), "\"a\u{1f}\"".into(), "\"a\u{7f}\"".into(), r#""\u0000\u00e9""#.into(), nested(127), nested(128), nested(127).replace("[]", "[1]"),
    ];
    for text in &cases {
        let ours = crate::lune_json::decode(text).ok();
        assert_eq!(ours, serde_json::from_str::<Json>(text).ok(), "{text}");
    }
}
