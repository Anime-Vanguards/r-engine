//! What scripts' property writes cost on the work clock against a 0.747 client's and server's measured prices (cost.rs
//! numeric_string, name_write, replicated_write): each test runs one script on a client engine and a server engine and reads
//! the price of each row (two writes a call, the median call of 50, less an empty call and a quiet write's) from its prints.

#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::{collections::HashMap, rc::Rc};

use crate::luau::prelude::*;

use super::{
    Engine, Options, RunContext,
    lua::{self as engine_lua, globals::CallOutcome},
    test_script,
};

/// The rows' helpers: `Row(Name, Call)` prints `price <Name> <ns>`, the price of one of Call's two writes less a quiet write's
const LIB: &str = r#"
local function Each(Call)
	Call()
	Call()
	local Start = os.clock()
	for _ = 1, 50 do
		Call()
	end
	return (os.clock() - Start) / 50
end
local Holder = Instance.new("Folder")
Holder.Parent = workspace
local QuietPart = Instance.new("Part")
QuietPart.Anchored = true
QuietPart.Parent = Holder
QuietPart.Transparency = 0.1
local Empty = Each(function() end)
local Quiet = Each(function() QuietPart.Transparency = 0.1 QuietPart.Transparency = 0.1 end) - Empty
function Row(Name, Call)
	print(string.format("price %s %.1f", Name, (Each(Call) - Empty - Quiet) / 2 * 1e9))
end
"#;

fn start(server: bool) -> (Lua, Rc<Engine>) {
    let options = if server {
        Options { mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }
    } else {
        Options { mode: "play".into(), ..Options::default() }
    };
    let engine = Engine::new(options).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    (lua, engine)
}

/// Runs `source` (after [`LIB`], in a frame's work) on a client or a server engine: each row's price in ns over a quiet write
#[inline(never)]
fn prices(server: bool, source: &str) -> HashMap<String, f64> {
    let (lua, engine) = start(server);
    let function = test_script::compile(&lua, &format!("task.wait()\n{LIB}\n{source}"), test_script::environment(&lua, &engine));
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    crate::scheduler::run_until(&lua, &engine, 1.0).expect("run");
    match call.outcome().unwrap() {
        CallOutcome::Failed(message, trace) => panic!("test script failed: {message}\n{}", trace.unwrap_or_default()),
        CallOutcome::Pending => panic!("test script did not finish"),
        CallOutcome::Finished(_) => {}
    }
    let state = engine.state.borrow();
    let mut found = HashMap::new();
    for line in &state.output.entries {
        if let Some(rest) = line.message.strip_prefix("price ") {
            let (name, ns) = rest.rsplit_once(' ').expect("a price line");
            found.insert(name.to_string(), ns.parse().expect("a price"));
        }
    }
    found
}

fn near(prices: &HashMap<String, f64>, row: &str, want_ns: f64, within: f64, side: &str) {
    let got = *prices.get(row).unwrap_or_else(|| panic!("{side}: no row {row} in {prices:?}"));
    assert!((got - want_ns).abs() <= within, "{side} {row}: {got} ns over a quiet write, not {want_ns}");
}

/// A numeric string written to a number property costs a client and a server its parse more than the number does, by member,
/// changing the value or not (cost.rs numeric_string: measured in Roblox 0.747 client and server); a member not measured,
/// nothing more. Each was charged nothing more before.
#[test]
fn numeric_strings_cost_their_parse_by_member() {
    // (owner class, property, the instance, two values)
    let members: [(&str, &str, &str, &str, &str); 14] = [
        ("BasePart", "Transparency", r#"local X = Instance.new("Part") X.Anchored = true X.Parent = Holder"#, "0.1", "0.2"),
        ("BasePart", "Reflectance", r#"local X = Instance.new("Part") X.Anchored = true X.Parent = Holder"#, "0.1", "0.2"),
        ("NumberValue", "Value", r#"local X = Instance.new("NumberValue") X.Parent = Holder"#, "1", "2"),
        ("IntValue", "Value", r#"local X = Instance.new("IntValue") X.Parent = Holder"#, "1", "2"),
        ("GuiObject", "BackgroundTransparency", r#"local X = Instance.new("Frame")"#, "0.1", "0.2"),
        ("GuiObject", "Rotation", r#"local X = Instance.new("Frame")"#, "10", "20"),
        ("TextLabel", "TextSize", r#"local X = Instance.new("TextLabel")"#, "14", "18"),
        ("TextLabel", "TextTransparency", r#"local X = Instance.new("TextLabel")"#, "0.1", "0.2"),
        ("TextButton", "TextTransparency", r#"local X = Instance.new("TextButton")"#, "0.1", "0.2"),
        ("Humanoid", "WalkSpeed", r#"local M = Instance.new("Model") local X = Instance.new("Humanoid") X.Parent = M M.Parent = Holder"#, "16", "20"),
        ("Camera", "FieldOfView", r#"local X = Instance.new("Camera") X.Parent = Holder"#, "70", "80"),
        ("Light", "Brightness", r#"local Q = Instance.new("Part") Q.Anchored = true Q.Parent = Holder local X = Instance.new("PointLight") X.Parent = Q"#, "1", "2"),
        ("ParticleEmitter", "Rate", r#"local Q = Instance.new("Part") Q.Anchored = true Q.Parent = Holder local X = Instance.new("ParticleEmitter") X.Enabled = false X.Parent = Q"#, "10", "20"),
        ("Beam", "Width0", r#"local Q = Instance.new("Part") Q.Anchored = true Q.Parent = Holder local X = Instance.new("Beam") X.Parent = Q"#, "1", "2"),
    ];
    let mut source = String::new();
    for (owner, property, make, a, b) in members {
        let label = format!("{owner}.{property}");
        source.push_str(&format!(
            "do\n{make}\nRow(\"num {label}\", function() X.{property} = {a} X.{property} = {b} end)\nRow(\"str {label}\", function() X.{property} = \"{a}\" X.{property} = \"{b}\" end)\n\
             X.{property} = {a}\nRow(\"held {label}\", function() X.{property} = \"{a}\" X.{property} = \"{a}\" end)\nRow(\"heldnum {label}\", function() X.{property} = {a} X.{property} = {a} end)\nend\n"
        ));
    }
    // (a member not measured takes a string at its number's price: a Sound's RollOffMinDistance)
    source.push_str("do\nlocal X = Instance.new(\"Sound\") X.Parent = Holder\nRow(\"num other\", function() X.RollOffMinDistance = 10 X.RollOffMinDistance = 20 end)\nRow(\"str other\", function() X.RollOffMinDistance = \"10\" X.RollOffMinDistance = \"20\" end)\nend\n");
    for server in [false, true] {
        let side = if server { "server" } else { "client" };
        let found = prices(server, &source);
        for (owner, property, ..) in members {
            let label = format!("{owner}.{property}");
            let extra = crate::cost::numeric_string(owner, property, server).unwrap_or_else(|| panic!("{label} priced")) * 1e9;
            let num = found[&format!("num {label}")];
            near(&found, &format!("str {label}"), num + extra, 1.0, side);
            let held = found[&format!("heldnum {label}")];
            near(&found, &format!("held {label}"), held + extra, 1.0, side);
        }
        near(&found, "str other", found["num other"], 1.0, side);
    }
}

/// A Name write that changes it costs by class and by whether the instance is in the DataModel (cost.rs name_write, a 0.747
/// client): about 0.21 us inside for most classes, 0.10 out of it, dearer for GUI objects and parts; a class not measured keeps
/// 0.30. A server pays the same, and more in the replicated containers (cost.rs REPLICATED_WRITE; this server has no client).
#[test]
fn name_writes_cost_by_class_and_place() {
    let classes = ["Part", "MeshPart", "Model", "Folder", "Frame", "TextButton", "ScreenGui", "NumberValue", "Sound", "Decal", "Humanoid", "Sky"];
    let mut source = String::new();
    for class in classes {
        source.push_str(&format!(
            "do\nlocal X = Instance.new(\"{class}\") X.Parent = Holder\nRow(\"in {class}\", function() X.Name = \"a\" X.Name = \"b\" end)\n\
             local L = Instance.new(\"{class}\") local F = Instance.new(\"Folder\") L.Parent = F\nRow(\"loose {class}\", function() L.Name = \"a\" L.Name = \"b\" end)\n\
             local N = Instance.new(\"{class}\")\nRow(\"out {class}\", function() N.Name = \"a\" N.Name = \"b\" end)\nend\n"
        ));
    }
    let quiet = crate::cost::WRITE_QUIET * 1e9;
    for server in [false, true] {
        let side = if server { "server" } else { "client" };
        let found = prices(server, &source);
        let replicated = if server { crate::cost::REPLICATED_WRITE[0] * 1e9 } else { 0.0 };
        for class in classes {
            let (inside, outside) = match (crate::cost::name_write(class, true), crate::cost::name_write(class, false)) {
                (Some(inside), Some(outside)) => (inside * 1e9, outside * 1e9),
                _ => (300.0, 300.0),
            };
            // (a GUI object's in the DataModel by side: cost.rs GUI_NAME)
            let inside = if matches!(class, "Frame" | "TextButton") { inside * crate::cost::GUI_NAME[usize::from(server)][1] } else { inside };
            // (a part in the Workspace pays its ancestors' levels on any change too: cost.rs ancestor_levels, about 0.01 us here)
            let levels = if class.ends_with("Part") { 12.0 } else { 1.0 };
            near(&found, &format!("in {class}"), inside + replicated - quiet, levels, side);
            near(&found, &format!("loose {class}"), outside - quiet, 1.0, side);
            near(&found, &format!("out {class}"), outside - quiet, 1.0, side);
        }
    }
}

/// A server's write that changes a property its clients get costs it more (cost.rs replicated_write): an instance in the
/// replicated containers (here ReplicatedStorage and the Workspace) against one in ServerStorage or out of the DataModel; a part's
/// placement and Size and an attribute more again; nothing for a property that stays on the server (LocalTransparencyModifier), a
/// write that changes nothing, a member whose server price is measured whole (a Sound's Volume), or on a client. This server has
/// no client ([`server_writes_with_a_client_cost_more_again`] has one).
#[test]
fn server_writes_cost_more_where_they_replicate() {
    let places = [("rs", "game:GetService(\"ReplicatedStorage\")"), ("ws", "workspace"), ("ss", "game:GetService(\"ServerStorage\")"), ("none", "nil")];
    let mut source = String::from("local CF1, CF2 = CFrame.new(0, 100, 0), CFrame.new(0, 101, 0)\nlocal V1, V2 = Vector3.new(1, 2, 3), Vector3.new(2, 3, 4)\n");
    for (place, parent) in places {
        source.push_str(&format!(
            "do\nlocal P = Instance.new(\"Folder\") P.Parent = {parent}\n\
             local V = Instance.new(\"NumberValue\") V.Parent = P\nRow(\"value {place}\", function() V.Value = 1 V.Value = 2 end)\n\
             Row(\"value held {place}\", function() V.Value = 2 V.Value = 2 end)\n\
             local Q = Instance.new(\"Part\") Q.Anchored = true Q.Parent = P\nRow(\"cframe {place}\", function() Q.CFrame = CF1 Q.CFrame = CF2 end)\n\
             Row(\"size {place}\", function() Q.Size = V1 Q.Size = V2 end)\n\
             Row(\"modifier {place}\", function() Q.LocalTransparencyModifier = 0.1 Q.LocalTransparencyModifier = 0.2 end)\n\
             local S = Instance.new(\"Sound\") S.Parent = P\nRow(\"volume {place}\", function() S.Volume = 0.5 S.Volume = 0.6 end)\n\
             local A = Instance.new(\"Folder\") A.Parent = P\nRow(\"attribute {place}\", function() A:SetAttribute(\"A\", 1) A:SetAttribute(\"A\", 2) end)\nend\n"
        ));
    }
    let ns = |seconds: f64| seconds * 1e9;
    for server in [false, true] {
        let side = if server { "server" } else { "client" };
        let found = prices(server, &source);
        for (place, _) in places {
            let replicated = server && matches!(place, "rs" | "ws");
            let more = |extra: f64| if replicated { ns(extra) } else { 0.0 };
            // (out of the DataModel a write costs less: cost::DATA_MODEL_WRITE and cost::ATTRIBUTE_OUT_OF_DATA_MODEL)
            let less = |extra: f64| if place == "none" { ns(extra) } else { 0.0 };
            // (against the same write in ServerStorage; the Workspace's part is placed, so its CFrame, Size and
            // LocalTransparencyModifier rows have a base of their own and are left out)
            let base = |row: &str| found[&format!("{row} ss")];
            near(&found, &format!("value {place}"), base("value") + more(crate::cost::REPLICATED_WRITE[0]) - less(crate::cost::DATA_MODEL_WRITE), 1.0, side);
            near(&found, &format!("value held {place}"), base("value held"), 1.0, side);
            near(&found, &format!("volume {place}"), base("volume"), 1.0, side);
            near(&found, &format!("attribute {place}"), base("attribute") + more(crate::cost::REPLICATED_ATTRIBUTE) - less(crate::cost::ATTRIBUTE_OUT_OF_DATA_MODEL), 1.0, side);
            if place != "ws" {
                near(&found, &format!("modifier {place}"), base("modifier") - less(crate::cost::part_in_data_model("LocalTransparencyModifier")), 1.0, side);
                near(&found, &format!("cframe {place}"), base("cframe") + more(crate::cost::REPLICATED_PLACEMENT) - less(crate::cost::part_in_data_model("CFrame")), 1.0, side);
                near(&found, &format!("size {place}"), base("size") + more(crate::cost::REPLICATED_SIZE) - less(crate::cost::part_in_data_model("Size")), 1.0, side);
            }
        }
    }
}

/// As [`prices`], on a server with a client connected (a loopback run)
#[inline(never)]
fn prices_with_a_client(source: &str) -> HashMap<String, f64> {
    let dir = crate::test_temp::Temp::new("write-prices");
    std::fs::create_dir_all(dir.join("empty")).unwrap();
    let harness = dir.join("Prices.luau");
    let server = format!("\twhile #game:GetService(\"Players\"):GetPlayers() == 0 do task.wait() end\n\ttask.wait()\n{LIB}\n{source}");
    std::fs::write(&harness, format!("return {{\n\tServer = function(Context)\n{server}\n\tend,\n\tClient = function(Context)\n\t\ttask.wait(2)\n\tend,\n}}\n")).unwrap();
    let words: Vec<String> =
        ["--harness", &harness.to_string_lossy(), "--roots", &dir.join("empty").to_string_lossy(), "--repo", &dir.to_string_lossy(), "--offline", "--seconds", "4", "--run-context", "loopback"]
            .iter()
            .map(|word| word.to_string())
            .collect();
    let summary = crate::record::run::run_only(&crate::record::run::parse(&words, false).unwrap(), &crate::launch::Host::default()).unwrap();
    assert_eq!(summary["status"], "ok", "{summary}");
    let mut found = HashMap::new();
    for line in summary["output"].as_array().unwrap() {
        if line["side"].as_str() != Some("server") {
            continue;
        }
        if let Some(rest) = line["message"].as_str().and_then(|message| message.strip_prefix("price ")) {
            let (name, ns) = rest.rsplit_once(' ').unwrap();
            found.insert(name.to_string(), ns.parse::<f64>().unwrap());
        }
    }
    found
}

/// With a client connected (a loopback run), a server's replicated write costs [`crate::cost::REPLICATED_WRITE`]'s second price;
/// a part's placement and an attribute what they cost with none.
#[test]
fn server_writes_with_a_client_cost_more_again() {
    let found = prices_with_a_client(
        "local CF1, CF2 = CFrame.new(0, 100, 0), CFrame.new(0, 101, 0)\n\
         for _, Place in { \"ReplicatedStorage\", \"ServerStorage\" } do\n\
         local P = Instance.new(\"Folder\") P.Parent = game:GetService(Place)\n\
         local V = Instance.new(\"NumberValue\") V.Parent = P\nRow(\"value \" .. Place, function() V.Value = 1 V.Value = 2 end)\n\
         local Q = Instance.new(\"Part\") Q.Anchored = true Q.Parent = P\nRow(\"cframe \" .. Place, function() Q.CFrame = CF1 Q.CFrame = CF2 end)\n\
         local A = Instance.new(\"Folder\") A.Parent = P\nRow(\"attribute \" .. Place, function() A:SetAttribute(\"A\", 1) A:SetAttribute(\"A\", 2) end)\n\
         local C = Instance.new(\"Part\") C.Anchored = true C.Parent = P\nRow(\"color \" .. Place, function() C.Color = Color3.new(1, 0, 0) C.Color = Color3.new(0, 1, 0) end)\n\
         local G = Instance.new(\"ScreenGui\") G.Parent = P local F = Instance.new(\"Frame\") F.Parent = G\n\
         Row(\"layer \" .. Place, function() F.BackgroundTransparency = 0.1 F.BackgroundTransparency = 0.2 end)\nend\n",
    );
    let ns = |seconds: f64| seconds * 1e9;
    near(&found, "value ReplicatedStorage", found["value ServerStorage"] + ns(crate::cost::REPLICATED_WRITE[1]), 1.0, "loopback server");
    near(&found, "cframe ReplicatedStorage", found["cframe ServerStorage"] + ns(crate::cost::REPLICATED_PLACEMENT), 1.0, "loopback server");
    near(&found, "attribute ReplicatedStorage", found["attribute ServerStorage"] + ns(crate::cost::REPLICATED_ATTRIBUTE), 1.0, "loopback server");
    near(&found, "color ReplicatedStorage", found["color ServerStorage"] + ns(crate::cost::REPLICATED_DEARER[0].2[1]), 1.0, "loopback server");
    let layer = crate::cost::REPLICATED_WRITE[1] * crate::cost::REPLICATED_UNDER_LAYER;
    near(&found, "layer ReplicatedStorage", found["layer ServerStorage"] + ns(layer), 1.0, "loopback server");
}

/// A part's velocities go to a server's clients only while the part is in a world (loopback/replicate.rs WITH_THE_WHOLE), so a write of
/// one costs the server more only there: the same part goes from ReplicatedStorage into a WorldModel there and back, from ServerStorage
/// into one there and back, and into the Workspace, with no client and with one
#[test]
fn a_parts_velocity_costs_more_to_replicate_in_a_world_alone() {
    let source = r#"
local V1, V2 = Vector3.new(1, 2, 3), Vector3.new(2, 3, 4)
for _, Property in { "AssemblyLinearVelocity", "AssemblyAngularVelocity" } do
	local Moved = Instance.new("Part")
	Moved.Anchored = true
	local function Priced(Where, Parent)
		Moved.Parent = Parent
		Row(`{Property} {Where}`, function() Moved[Property] = V1 Moved[Property] = V2 end)
	end
	for _, Place in { "ReplicatedStorage", "ServerStorage" } do
		local Store = game:GetService(Place)
		local World = Instance.new("WorldModel")
		World.Parent = Store
		Priced(`before {Place}`, Store)
		Priced(`in a world {Place}`, World)
		Priced(`after {Place}`, Store)
	end
	Priced("Workspace", workspace)
end
"#;
    let ns = |seconds: f64| seconds * 1e9;
    let client = prices(false, source);
    for (found, clients) in [(prices(true, source), 0), (prices_with_a_client(source), 1)] {
        let side = ["server", "loopback server"][clients];
        let more = ns(crate::cost::REPLICATED_WRITE[clients]);
        for property in ["AssemblyLinearVelocity", "AssemblyAngularVelocity"] {
            for (place, extra) in [("before", 0.0), ("in a world", more), ("after", 0.0)] {
                near(&found, &format!("{property} {place} ReplicatedStorage"), found[&format!("{property} {place} ServerStorage")] + extra, 1.0, side);
            }
            // (the Workspace has no counterpart that stays on the server: what it costs over a WorldModel there on a client, and the replication)
            let over = |found: &HashMap<String, f64>| found[&format!("{property} Workspace")] - found[&format!("{property} in a world ServerStorage")];
            near(&found, &format!("{property} Workspace"), found[&format!("{property} in a world ServerStorage")] + over(&client) + more, 1.0, side);
        }
    }
}

/// The store the place rows use on each side: ReplicatedStorage on a client, ServerStorage on a server (no replication)
const STORE: &str = r#"local Store = game:GetService(if game:GetService("RunService"):IsServer() then "ServerStorage" else "ReplicatedStorage")
local function InStore() local F = Instance.new("Folder") F.Parent = Store return F end
local function Layer(Parent) local G = Instance.new("ScreenGui") G.Parent = Parent return G end
"#;

/// cost.rs GUI_PLAIN's shares, `[client, server]` by place
type Shares = [[f64; 4]; 2];

/// A GUI object's write costs by where it is (cost.rs GUI_PLAIN, GUI_COLOUR, GUI_IMAGE, GUI_NAME): out of the DataModel, in it, and
/// under a layer collector in or out of it, on a client and a server; a TextStrokeColor3 costs what the plain members do.
#[test]
fn gui_writes_cost_by_place() {
    let places = [("out", "nil"), ("in", "InStore()"), ("outlayer", "Layer(Instance.new(\"Folder\"))"), ("inlayer", "Layer(InStore())")];
    // (class, property, two values, the price under a layer collector in the DataModel, its shares by side)
    let members: [(&str, &str, &str, &str, f64, &Shares); 6] = [
        ("Frame", "BackgroundTransparency", "0.1", "0.2", 0.203e-6, &crate::cost::GUI_PLAIN),
        ("Frame", "Size", "UDim2.new(0, 10, 0, 10)", "UDim2.new(0, 20, 0, 20)", 0.245e-6, &crate::cost::GUI_PLAIN),
        ("Frame", "BackgroundColor3", "Color3.new(1, 0, 0)", "Color3.new(0, 1, 0)", 0.318e-6, &crate::cost::GUI_COLOUR),
        ("TextLabel", "TextStrokeColor3", "Color3.new(1, 0, 0)", "Color3.new(0, 1, 0)", 0.203e-6, &crate::cost::GUI_PLAIN),
        ("TextLabel", "Text", "\"1\"", "\"2\"", crate::cost::TEXT_WRITE, &crate::cost::GUI_PLAIN),
        ("ImageLabel", "Image", "\"rbxassetid://1\"", "\"rbxassetid://2\"", 0.78e-6, &crate::cost::GUI_IMAGE),
    ];
    let mut source = String::from(STORE);
    for (place, parent) in places {
        for (class, property, a, b, ..) in members {
            source.push_str(&format!(
                "do\nlocal X = Instance.new(\"{class}\") X.Parent = {parent} local A, B = {a}, {b}\nRow(\"{property} {place}\", function() X.{property} = A X.{property} = B end)\nend\n"
            ));
        }
        source.push_str(&format!("do\nlocal X = Instance.new(\"Frame\") X.Parent = {parent}\nRow(\"Name {place}\", function() X.Name = \"a\" X.Name = \"b\" end)\nend\n"));
    }
    let quiet = crate::cost::WRITE_QUIET * 1e9;
    for server in [false, true] {
        let side = if server { "server" } else { "client" };
        let found = prices(server, &source);
        for (index, (place, _)) in places.iter().enumerate() {
            // (an Image string's conversion to a Content costs each row alike: against the same write out of the DataModel)
            for (_, property, _, _, price, shares) in members {
                let shares = shares[usize::from(server)];
                let out = if property == "Image" { found[&format!("{property} out")] + quiet } else { price * shares[0] * 1e9 };
                near(&found, &format!("{property} {place}"), out + price * (shares[index] - shares[0]) * 1e9 - quiet, 1.0, side);
            }
            let name = [crate::cost::name_write("Frame", false).unwrap(), crate::cost::name_write("Frame", true).unwrap()][index & 1];
            near(&found, &format!("Name {place}"), name * crate::cost::GUI_NAME[usize::from(server)][index] * 1e9 - quiet, 1.0, side);
        }
    }
}

/// A write that changes a property costs more in the DataModel than out of it, on a client and a server alike (see the cost module for
/// DATA_MODEL_WRITE, part_in_data_model, ATTRIBUTE_OUT_OF_DATA_MODEL): an instance with no parent or in a parentless Folder against
/// one in a Folder of the store (ReplicatedStorage on a client, ServerStorage on a server, where nothing replicates) or the
/// Workspace, where a part is placed and priced by that. Each cost the same in and out before, but a part's in the DataModel.
#[test]
fn writes_cost_more_in_the_data_model() {
    let places = [("out", "nil"), ("loose", "Instance.new(\"Folder\")"), ("in", "InStore()")];
    // (row, how X is made in parent P, two writes, what in costs more than out)
    let members: [(&str, &str, &str, f64); 7] = [
        ("value", "local X = Instance.new(\"NumberValue\") X.Parent = P", "X.Value = 1 X.Value = 2", crate::cost::DATA_MODEL_WRITE),
        ("attachment", "local Q = Instance.new(\"Part\") Q.Parent = P local X = Instance.new(\"Attachment\") X.Parent = Q", "X.Position = Vector3.new(1, 2, 3) X.Position = Vector3.new(2, 3, 4)", crate::cost::DATA_MODEL_WRITE),
        ("transparency", "local X = Instance.new(\"Part\") X.Anchored = true X.Parent = P", "X.Transparency = 0.1 X.Transparency = 0.2", crate::cost::part_in_data_model("Transparency")),
        ("cframe", "local X = Instance.new(\"Part\") X.Anchored = true X.Parent = P", "X.CFrame = CFrame.new(0, 100, 0) X.CFrame = CFrame.new(0, 101, 0)", crate::cost::part_in_data_model("CFrame")),
        ("anchored", "local X = Instance.new(\"Part\") X.Parent = P", "X.Anchored = true X.Anchored = false", crate::cost::part_in_data_model("Anchored")),
        ("color", "local X = Instance.new(\"Part\") X.Anchored = true X.Parent = P", "X.Color = Color3.new(1, 0, 0) X.Color = Color3.new(0, 1, 0)", crate::cost::part_in_data_model("Color")),
        ("attribute", "local X = Instance.new(\"Folder\") X.Parent = P", "X:SetAttribute(\"A\", 1) X:SetAttribute(\"A\", 2)", crate::cost::ATTRIBUTE_OUT_OF_DATA_MODEL),
    ];
    let mut source = String::from(STORE);
    for (place, parent) in places {
        for (row, make, writes, _) in members {
            source.push_str(&format!("do\nlocal P = {parent}\n{make}\nRow(\"{row} {place}\", function() {writes} end)\nend\n"));
        }
    }
    // (in the Workspace a Value costs what it does in the store, a part its placed price)
    source.push_str("do\nlocal X = Instance.new(\"NumberValue\") X.Parent = Holder\nRow(\"value ws\", function() X.Value = 1 X.Value = 2 end)\nend\n");
    for server in [false, true] {
        let side = if server { "server" } else { "client" };
        let found = prices(server, &source);
        for (row, .., extra) in members {
            let inside = found[&format!("{row} in")];
            near(&found, &format!("{row} out"), inside - extra * 1e9, 1.0, side);
            near(&found, &format!("{row} loose"), inside - extra * 1e9, 1.0, side);
        }
        if !server {
            near(&found, "value ws", found["value in"], 1.0, side);
        }
    }
}

/// Some members cost a server more to replicate than [`crate::cost::REPLICATED_WRITE`] (cost.rs REPLICATED_DEARER), and a GUI
/// object's under a layer collector less (REPLICATED_UNDER_LAYER): ReplicatedStorage against ServerStorage, with no client.
#[test]
fn server_writes_of_some_members_cost_more_to_replicate() {
    let members: [(&str, &str, &str, &str); 10] = [
        ("Part", "Color", "Color3.new(1, 0, 0)", "Color3.new(0, 1, 0)"),
        ("Part", "BrickColor", "BrickColor.new(\"Bright red\")", "BrickColor.new(\"Bright blue\")"),
        ("Part", "Anchored", "false", "true"),
        ("Part", "Massless", "true", "false"),
        ("Frame", "BackgroundColor3", "Color3.new(1, 0, 0)", "Color3.new(0, 1, 0)"),
        ("Frame", "BorderColor3", "Color3.new(1, 0, 0)", "Color3.new(0, 1, 0)"),
        ("TextLabel", "TextColor3", "Color3.new(1, 0, 0)", "Color3.new(0, 1, 0)"),
        ("TextLabel", "Text", "\"a\"", "\"b\""),
        ("ImageLabel", "Image", "\"rbxassetid://1\"", "\"rbxassetid://2\""),
        ("ObjectValue", "Value", "Target", "nil"),
    ];
    let mut source = String::from("local Target = Instance.new(\"Folder\")\n");
    for store in ["ReplicatedStorage", "ServerStorage"] {
        source.push_str(&format!("do\nlocal P = Instance.new(\"Folder\") P.Parent = game:GetService(\"{store}\")\n"));
        for (class, property, a, b) in members {
            source.push_str(&format!(
                "do local X = Instance.new(\"{class}\") X.Parent = P\nRow(\"{class}.{property} {store}\", function() X.{property} = {a} X.{property} = {b} end) end\n"
            ));
        }
        source.push_str(&format!(
            "do local G = Instance.new(\"ScreenGui\") G.Parent = P local X = Instance.new(\"Frame\") X.Parent = G\n\
             Row(\"layer {store}\", function() X.BackgroundTransparency = 0.1 X.BackgroundTransparency = 0.2 end) end\nend\n"
        ));
    }
    let found = prices(true, &source);
    for (class, property, ..) in members {
        let (owner, .., [no_client, _]) = crate::cost::REPLICATED_DEARER.iter().find(|(_, member, _)| *member == property).unwrap();
        let row = format!("{class}.{property}");
        near(&found, &format!("{row} ReplicatedStorage"), found[&format!("{row} ServerStorage")] + no_client * 1e9, 1.0, &format!("server ({owner})"));
    }
    let layer = crate::cost::REPLICATED_WRITE[0] * crate::cost::REPLICATED_UNDER_LAYER * 1e9;
    near(&found, "layer ReplicatedStorage", found["layer ServerStorage"] + layer, 1.0, "server");
}

/// Each change of a MeshPart in the Workspace that a part holds costs a client more for every child of that part, by how many
/// changes the setter makes (cost.rs mesh_siblings, sibling_changes: measured in Roblox 0.751, in Studio's window and in a client that
/// draws). The same write costs what it did when the MeshPart has a Folder for a parent, when a plain Part is what moves, when the
/// children are further down or beside the holder, outside the Workspace, and on a server, which was not measured. All were charged
/// nothing for the children before.
#[test]
fn a_mesh_part_pays_for_the_children_of_the_part_that_holds_it() {
    let source = r#"
local function Make(Class, Parent)
	local Made = Instance.new(Class)
	if Made:IsA("BasePart") then
		Made.Anchored = true
	end
	Made.Parent = Parent
	return Made
end
local function Fill(Class, Parent, Count)
	for _ = 1, Count do
		Make(Class, Parent)
	end
end
-- a `Moved` in a `Holder` that has 300 children, the moved part one of them
local function Held(Holder, Moved, Where)
	local Root = Make(Holder, Where or workspace)
	local Part = Make(Moved, Root)
	Fill("Attachment", Root, 299)
	return Part
end
local Here, There = CFrame.new(0, 50, 0), CFrame.new(0, 60, 0)
local Setters = {
	CFrame = function(Part) Part.CFrame = Here Part.CFrame = There end,
	Position = function(Part) Part.Position = Here.Position Part.Position = There.Position end,
	Orientation = function(Part) Part.Orientation = Vector3.new(0, 10, 0) Part.Orientation = Vector3.new(0, 20, 0) end,
	PivotTo = function(Part) Part:PivotTo(Here) Part:PivotTo(There) end,
	Size = function(Part) Part.Size = Vector3.one Part.Size = Vector3.one * 2 end,
	Color = function(Part) Part.Color = Color3.new(1, 0, 0) Part.Color = Color3.new(0, 1, 0) end,
	Material = function(Part) Part.Material = Enum.Material.Wood Part.Material = Enum.Material.Metal end,
	PivotOffset = function(Part) Part.PivotOffset = CFrame.new(1, 0, 0) Part.PivotOffset = CFrame.identity end,
	CustomPhysicalProperties = function(Part)
		Part.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0.5)
		Part.CustomPhysicalProperties = PhysicalProperties.new(2, 0.3, 0.5)
	end,
	Massless = function(Part) Part.Massless = true Part.Massless = false end,
	Attribute = function(Part) Part:SetAttribute("Held", 1) Part:SetAttribute("Held", 2) end,
	Transparency = function(Part) Part.Transparency = 0.25 Part.Transparency = 0.5 end,
	BulkMoveTo = function(Part)
		workspace:BulkMoveTo({ Part }, { Here }, Enum.BulkMoveMode.FireCFrameChanged)
		workspace:BulkMoveTo({ Part }, { There }, Enum.BulkMoveMode.FireCFrameChanged)
	end,
	BulkMoveToAll = function(Part)
		workspace:BulkMoveTo({ Part }, { Here })
		workspace:BulkMoveTo({ Part }, { There })
	end,
	Kept = function(Part) Part.CFrame = There Part.CFrame = There end,
}
local function Rows(Name, Part, Only)
	for Setter, Set in Setters do
		if not Only or Setter == Only then
			Set(Part)
			Row(Name .. " " .. Setter, function() Set(Part) end)
		end
	end
end
local Storage = game:GetService("ReplicatedStorage")
Rows("Folder", Held("Folder", "MeshPart"))
Rows("Part", Held("Part", "MeshPart"))
Rows("MeshPart", Held("MeshPart", "MeshPart"), "CFrame")
Rows("plain", Held("Part", "Part"), "CFrame")
-- (a Model's PivotTo counts one change of each part it carries)
for _, Moved in { "Part", "MeshPart" } do
	Rows("Model of a " .. Moved, Held("Part", Moved, Make("Model", workspace)).Parent.Parent, "PivotTo")
end
-- (the Terrain is a part that doesn't)
local Ground = workspace.Terrain
Fill("Attachment", Ground, 300)
Rows("Terrain", Make("MeshPart", Ground), "CFrame")
Rows("stored Folder", Held("Folder", "MeshPart", Storage), "CFrame")
Rows("stored Part", Held("Part", "MeshPart", Storage), "CFrame")
-- (one child of its own holder, 300 more a level down and 300 beside the holder in a part)
local Outer = Make("Part", workspace)
Fill("Attachment", Outer, 300)
local Alone = Make("MeshPart", Make("Folder", Outer))
Rows("Folder in a Part", Alone, "CFrame")
local Single = Make("MeshPart", Make("Part", workspace))
Fill("Attachment", Single, 300)
Rows("only child", Single, "CFrame")
"#;
    let client = prices(false, source);
    let child = crate::cost::MESH_SIBLING * 1e9;
    let folder = |setter: &str| client[&format!("Folder {setter}")];
    for (setter, changes) in [
        ("CFrame", 5.0),
        ("Position", 5.0),
        ("Orientation", 5.0),
        ("PivotTo", 5.0),
        ("Size", 4.0),
        ("Color", 3.0),
        ("Material", 2.0),
        ("PivotOffset", 2.0),
        ("CustomPhysicalProperties", 4.0),
        ("Massless", 2.0),
        ("Attribute", 1.0),
        ("Transparency", 1.0),
        ("BulkMoveTo", 1.0),
        ("BulkMoveToAll", 5.0),
        ("Kept", 0.0),
    ] {
        near(&client, &format!("Part {setter}"), folder(setter) + 300.0 * changes * child, 1.0, "client");
    }
    near(&client, "MeshPart CFrame", folder("CFrame") + 1500.0 * child, 1.0, "client");
    near(&client, "plain CFrame", folder("CFrame"), 1.0, "client");
    near(&client, "Terrain CFrame", folder("CFrame"), 1.0, "client");
    near(&client, "Model of a MeshPart PivotTo", client["Model of a Part PivotTo"] + 300.0 * child, 1.0, "client");
    near(&client, "stored Part CFrame", client["stored Folder CFrame"], 1.0, "client");
    near(&client, "only child CFrame", folder("CFrame") + 5.0 * child, 1.0, "client");
    // (a level further down costs its own walk, cost.rs ANCESTOR_LEVEL, and nothing for the 300)
    near(&client, "Folder in a Part CFrame", folder("CFrame") + 5.0 * crate::cost::ANCESTOR_LEVEL[0] * 1e9, 1.0, "client");
    let server = prices(true, source);
    for setter in ["CFrame", "PivotTo", "Transparency", "BulkMoveToAll"] {
        near(&server, &format!("Part {setter}"), server[&format!("Folder {setter}")], 1.0, "server");
    }
}
