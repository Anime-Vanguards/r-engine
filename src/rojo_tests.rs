//! `--rojo <file.project.json>` (src/rojo.rs, launch.rs, mount.rs): runs of a Rojo project file's tree through
//! `record::run`, as `r-engine run --rojo` makes them, read from their output.

#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use std::path::{Path, PathBuf};

use crate::{launch::Host, record::run, test_harness::scratch};

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, text) in files {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
}

/// `r-engine run` of `words`: its summary and its output lines as `[side ]kind: message`
fn run_words(words: &[&str]) -> (serde_json::Value, Vec<String>) {
    let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
    let args = run::parse(&words, false).unwrap();
    let summary = run::run_only(&args, &Host::default()).unwrap();
    let lines = summary["output"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| {
            let side = line["side"].as_str().map(|side| format!("{side} ")).unwrap_or_default();
            format!("{side}{}: {}", line["kind"].as_str().unwrap_or("?"), line["message"].as_str().unwrap_or(""))
        })
        .collect();
    (summary, lines)
}

/// A game's place described by one project file whose tree is the DataModel (the shape roblox-ts and Rojo games use): its
/// `$path`s mount where Rojo puts them, as the files would below a `--roots` folder (a folder's init script makes it a
/// ModuleScript, `.server` / `.client` files make Scripts and LocalScripts, a `.model.json` one instance named by its node, a
/// folder under a node with no `$path` of its own, StarterPlayerScripts its class); `$className` nodes become instances, a
/// nested project file's tree mounts at its node; a require crosses the mapped tree; an optional `$path` that is missing is
/// left out quietly and a required one is reported; a service's `$properties` are its own (rojo_properties_tests.rs has the rest)
#[test]
fn a_rojo_project_mounts_its_tree_where_rojo_puts_it() {
    let root = scratch("tree");
    let game = root.join("game");
    write(
        &game,
        &[
            (
                "default.project.json",
                r#"{
	"name": "Sample",
	"tree": {
		"$className": "DataModel",
		"ReplicatedStorage": {
			"$className": "ReplicatedStorage",
			"Shared": { "$path": "src/shared" },
			"Lib": { "Deep": { "$path": "lib/deep" } },
			"Inner": { "$path": "inner/inner.project.json" },
			"Remotes": { "$className": "Folder", "Ping": { "$className": "RemoteEvent" } },
			"Maybe": { "$path": { "optional": "not-there" } },
			"Prop": { "$path": "models/Prop.model.json" }
		},
		"ServerScriptService": { "$className": "ServerScriptService", "Server": { "$path": "src/server" } },
		"ServerStorage": { "Gone": { "$path": "gone" } },
		"StarterPlayer": {
			"$className": "StarterPlayer",
			"StarterPlayerScripts": { "$className": "StarterPlayerScripts", "Client": { "$path": "src/client" } }
		},
		"Workspace": { "$className": "Workspace", "$properties": { "Gravity": 100 } }
	}
}"#,
            ),
            ("src/shared/init.luau", "return { Greeting = require(script.Parent.Lib.Deep.Words).Hello .. ' from shared' }"),
            ("lib/deep/Words.luau", "return { Hello = 'hello' }"),
            ("inner/inner.project.json", r#"{ "name": "Inner", "tree": { "$path": "src" } }"#),
            ("inner/src/Value.luau", "return 42"),
            ("models/Prop.model.json", r#"{ "className": "Part", "properties": { "Anchored": true }, "children": [{ "name": "Tag", "className": "StringValue" }] }"#),
            ("src/server/Main.server.luau", "print('server main')"),
            ("src/client/Main.client.luau", "print('client main')"),
        ],
    );
    write(
        &root,
        &[(
            "Harness.luau",
            "return function(Context)\n\
             local Storage = game:GetService('ReplicatedStorage')\n\
             print('shared', Storage.Shared.ClassName, require(Storage.Shared).Greeting)\n\
             print('inner', Storage.Inner.ClassName, require(Storage.Inner.Value))\n\
             print('remotes', Storage.Remotes.ClassName, Storage.Remotes.Ping.ClassName)\n\
             print('prop', Storage.Prop.ClassName, Storage.Prop.Anchored, Storage.Prop.Tag.ClassName)\n\
             print('maybe', Storage:FindFirstChild('Maybe'), game:GetService('ServerStorage'):FindFirstChild('Gone'))\n\
             local Server = game:GetService('ServerScriptService').Server\n\
             print('server', Server.ClassName, Server.Main.ClassName)\n\
             local Scripts = game:GetService('StarterPlayer').StarterPlayerScripts\n\
             print('client', Scripts.ClassName, Scripts.Client.ClassName, Scripts.Client.Main.ClassName)\n\
             print('gravity', workspace.Gravity)\n\
             local Names = {}\n\
             for _, Child in Storage:GetChildren() do table.insert(Names, Child.Name) end\n\
             print('order', table.concat(Names, ','))\n\
             end",
        )],
    );
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let project = game.join("default.project.json").to_string_lossy().into_owned();
    let (summary, lines) = run_words(&["--harness", &harness, "--rojo", &project, "--seconds", "0.1"]);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    for wanted in [
        "print: shared ModuleScript hello from shared",
        "print: inner Folder 42",
        "print: remotes Folder RemoteEvent",
        "print: prop Part true StringValue",
        "print: maybe nil nil",
        "print: server Folder Script",
        "print: client StarterPlayerScripts Folder LocalScript",
        // (by name, as Rojo orders a project node's children; the harness's own folder after them)
        "print: order Inner,Lib,Prop,Remotes,Shared,RInterfaceFixtures",
    ] {
        assert!(lines.iter().any(|line| line == wanted), "{wanted}: {lines:?}");
    }
    assert!(lines.iter().any(|line| line == "print: gravity 100"), "{lines:?}");
    let warnings: Vec<&String> = lines.iter().filter(|line| line.starts_with("warn:")).collect();
    assert_eq!(warnings, ["warn: default.project.json maps ServerStorage.Gone to gone, which doesn't exist; not mounted"], "{lines:?}");
}

/// StarterPlayer's script folders a project mounts are locked by class, as a place's are (measured in a 0.747 client and
/// server on a place holding both): every Parent write refuses ("Cannot change Parent of type StarterPlayerScripts", the
/// parent they have too) and Destroy refuses naming the full name; what they hold moves freely
#[test]
fn a_projects_starter_player_scripts_are_locked_by_class() {
    let root = scratch("starter-locks");
    let game = root.join("game");
    write(
        &game,
        &[
            (
                "default.project.json",
                r#"{
	"name": "Sample",
	"tree": {
		"$className": "DataModel",
		"StarterPlayer": {
			"$className": "StarterPlayer",
			"StarterPlayerScripts": { "$className": "StarterPlayerScripts", "Client": { "$path": "src/client" } },
			"StarterCharacterScripts": { "$className": "StarterCharacterScripts" }
		}
	}
}"#,
            ),
            ("src/client/Main.client.luau", "print('client main')"),
        ],
    );
    write(
        &root,
        &[(
            "Harness.luau",
            "return function(Context)\n\
             local function Try(F) local Ok, Err = pcall(F) return if Ok then 'ok' else (string.gsub(tostring(Err), '^[^:]*:%d+: ', '')) end\n\
             local Starter = game:GetService('StarterPlayer')\n\
             for _, Class in { 'StarterPlayerScripts', 'StarterCharacterScripts' } do\n\
             local Folder = Starter:FindFirstChildOfClass(Class)\n\
             print(Class, Try(function() Folder.Parent = Starter end), '|', Try(function() Folder.Parent = nil end), '|', Try(function() Folder:Destroy() end), '|', Folder.Parent == Starter)\n\
             end\n\
             local Client = Starter.StarterPlayerScripts.Client\n\
             print('child', Try(function() Client.Parent = workspace end), Client.Parent == workspace)\n\
             end",
        )],
    );
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let project = game.join("default.project.json").to_string_lossy().into_owned();
    let (summary, lines) = run_words(&["--harness", &harness, "--rojo", &project, "--seconds", "0.1"]);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    for wanted in [
        "print: StarterPlayerScripts Cannot change Parent of type StarterPlayerScripts | Cannot change Parent of type StarterPlayerScripts | The Parent property of StarterPlayer.StarterPlayerScripts is locked | true",
        "print: StarterCharacterScripts Cannot change Parent of type StarterCharacterScripts | Cannot change Parent of type StarterCharacterScripts | The Parent property of StarterPlayer.StarterCharacterScripts is locked | true",
        "print: child ok true",
    ] {
        assert!(lines.iter().any(|line| line == wanted), "{wanted}: {lines:?}");
    }
}

/// A root project whose tree is a `$path` to the code's DataModel project with the world's project beside it (a code project
/// and a world synced on its own) mounts both, as `rojo build` of it does: the code project's services from its own folder,
/// the world's Workspace from its folder
#[test]
fn a_root_project_combines_a_datamodel_project_and_a_workspace_project() {
    let root = scratch("root-path");
    write(
        &root,
        &[
            ("game.project.json", r#"{"name": "Game", "tree": {"$path": "default.project.json", "Workspace": {"$path": "world/workspace.project.json"}}}"#),
            (
                "default.project.json",
                r#"{"name": "Code", "tree": {"$className": "DataModel",
                    "ReplicatedStorage": {"Shared": {"$path": "src/shared"}},
                    "ServerScriptService": {"Server": {"$path": "src/server"}}}}"#,
            ),
            ("src/shared/Answer.luau", "return 7"),
            ("src/server/Main.server.luau", "print('server main')"),
            ("world/workspace.project.json", r#"{"name": "World", "tree": {"$className": "Workspace", "Map": {"$path": "map"}}}"#),
            ("world/map/Floor.model.json", r#"{"className": "Part", "properties": {"Anchored": true}}"#),
            (
                "Harness.luau",
                "return function(Context)\n\
                 print('shared', require(game:GetService('ReplicatedStorage').Shared.Answer))\n\
                 print('server', game:GetService('ServerScriptService').Server.Main.ClassName)\n\
                 print('map', workspace.Map.ClassName, workspace.Map.Floor.ClassName, workspace.Map.Floor.Anchored)\n\
                 end",
            ),
        ],
    );
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let project = root.join("game.project.json").to_string_lossy().into_owned();
    let (summary, lines) = run_words(&["--harness", &harness, "--rojo", &project, "--seconds", "0.05"]);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    for wanted in ["print: shared 7", "print: server Script", "print: map Folder Part true"] {
        assert!(lines.iter().any(|line| line == wanted), "{wanted}: {lines:?}");
    }
    assert!(!lines.iter().any(|line| line.starts_with("warn:") || line.starts_with("error:")), "{lines:?}");
}

/// A tree's StarterPlayerScripts, StarterCharacterScripts and Terrain that name no class take their own, as Rojo builds them (`rojo build`
/// 7.6.1 of this tree, the nodes with a `$path` and those without), and stand for those a session starts with
#[test]
fn a_rojo_tree_names_the_places_own_instances_without_a_class() {
    let root = scratch("own");
    write(
        &root,
        &[
            (
                "place.project.json",
                r#"{"name": "Own", "tree": {"$className": "DataModel",
                    "StarterPlayer": {"StarterPlayerScripts": {"Client": {"$path": "src"}}, "StarterCharacterScripts": {"$path": "src"}},
                    "Workspace": {"Terrain": {"Marker": {"$path": "src"}}}}}"#,
            ),
            ("src/Value.luau", "return 7"),
            (
                "harness.luau",
                "return function()
                 for _, Parent in { game.StarterPlayer, workspace } do
                     for _, Child in Parent:GetChildren() do
                         print(Parent, Child.ClassName, Child.Name, #Child:GetChildren())
                     end
                 end
                 print(workspace.Terrain:FindFirstChild('Marker') ~= nil)
                 end",
            ),
        ],
    );
    let (project, harness) = (root.join("place.project.json").to_string_lossy().into_owned(), root.join("harness.luau").to_string_lossy().into_owned());
    let (_, lines) = run_words(&["--rojo", &project, "--harness", &harness, "--seconds", "0.2", "--mode", "play"]);
    for wanted in [
        "print: StarterPlayer StarterPlayerScripts StarterPlayerScripts 1",
        "print: StarterPlayer StarterCharacterScripts StarterCharacterScripts 1",
        "print: Workspace Terrain Terrain 1",
        "print: true",
    ] {
        assert_eq!(lines.iter().filter(|line| line.ends_with(wanted)).count(), 1, "{wanted}: {lines:?}");
    }
    assert_eq!(lines.iter().filter(|line| line.contains("print: StarterPlayer ")).count(), 2, "{lines:?}");
    assert_eq!(lines.iter().filter(|line| line.contains("Terrain")).count(), 1, "{lines:?}");
}

/// A loopback run with no harness boots the place a Rojo project describes as a play session does: the server runs the
/// Script mapped into ServerScriptService, the client the LocalScript mapped into StarterPlayerScripts (copied into its
/// PlayerScripts), each requiring a module mapped into ReplicatedStorage
#[test]
fn a_rojo_place_boots_its_server_and_client_scripts() {
    let root = scratch("boot");
    write(
        &root,
        &[
            (
                "place.project.json",
                r#"{"name": "Boot", "tree": {"$className": "DataModel",
                    "ReplicatedStorage": {"Common": {"$path": "src/common"}},
                    "ServerScriptService": {"Server": {"$path": "src/server"}},
                    "StarterPlayer": {"StarterPlayerScripts": {"Client": {"$path": "src/client"}}}}}"#,
            ),
            ("src/common/Answer.luau", "return 7"),
            ("src/server/Main.server.luau", "print('server main', game:GetService('RunService'):IsServer(), require(game:GetService('ReplicatedStorage').Common.Answer))"),
            ("src/client/Main.client.luau", "print('client main', game:GetService('RunService'):IsClient(), require(game:GetService('ReplicatedStorage').Common.Answer), script.Parent.Parent.ClassName)"),
        ],
    );
    let project = root.join("place.project.json").to_string_lossy().into_owned();
    let (summary, lines) = run_words(&["--rojo", &project, "--seconds", "0.5", "--run-context", "loopback"]);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    for wanted in ["server print: server main true 7", "client print: client main true 7 PlayerScripts"] {
        assert_eq!(lines.iter().filter(|line| *line == wanted).count(), 1, "{wanted}: {lines:?}");
    }
}

/// A Rojo project file's folder stands for the place's root, as a `--roots` folder holding the place's project file
/// does: a server run gives the mounted scripts the Studio names of the project's name map
/// ([`crate::project::STUDIO_NAME_MAP`]), a client run keeps the file names
#[test]
fn a_rojo_project_folder_is_the_place_root_for_studio_names() {
    let root = scratch("names");
    write(
        &root,
        &[
            ("place/default.project.json", r#"{"name": "Place", "tree": {"$className": "DataModel", "ServerScriptService": {"$path": "ServerScriptService"}}}"#),
            ("place/ServerScriptService/Handlers/Gaze Stone.luau", "return 'gaze'"),
            (
                crate::project::STUDIO_NAME_MAP,
                r#"{ "version": 1, "files": { "place/ServerScriptService/Handlers/Gaze Stone.luau": { "studioPathParts": ["place", "ServerScriptService", "Handlers", "Gaze: Stone.luau"] } } }"#,
            ),
            (
                "Harness.luau",
                "return function(Context)\n\
                 local Names = {}\n\
                 for _, Child in game:GetService('ServerScriptService').Handlers:GetChildren() do table.insert(Names, Child.Name) end\n\
                 print('names', table.concat(Names, ','))\n\
                 end",
            ),
        ],
    );
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let project = root.join("place/default.project.json").to_string_lossy().into_owned();
    let mut printed = Vec::new();
    for run_context in ["server", "client"] {
        let (_, lines) = run_words(&["--harness", &harness, "--rojo", &project, "--seconds", "0.05", "--run-context", run_context]);
        printed.extend(lines.into_iter().map(|line| format!("{run_context} {line}")));
    }
    for wanted in ["server print: names Gaze: Stone", "client print: names Gaze Stone"] {
        assert!(printed.iter().any(|line| line == wanted), "{wanted}: {printed:?}");
    }
}

/// tests/data/rojo-properties: Rojo projects whose nodes give `$properties` and `$attributes` (every value form, services,
/// `$className` and `$path` nodes, meta files, model files, nested projects, emitLegacyScripts), each with the values of the place
/// `rojo build` 7.6.1 made of it (expected.txt: the fixture's dump.luau run on that place in Lune 0.10.5, as spec.json says,
/// but for TagsI's tag held twice, which a client reads once, and RayE's direction (0, 0, 1): Rojo 7.6.1's rbx_binary 2.0.0 wrote
/// a Ray's direction.x where its z goes, so its place held (0, 0, 0); rbx_binary 3 and Rojo 7.7 write the value the project
/// gives, and the game's places never go through `rojo build` (they are published from Studio), so the value Roblox holds is
/// the project's)
fn properties_data() -> PathBuf {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests/data/rojo-properties")
}

fn copy_tree(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            std::fs::create_dir_all(&target).unwrap();
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// The model file `x.rbxm` the paths fixtures `$path` to, as Rojo built it for the probe (a Part, Anchored, Transparency 0.75,
/// attribute m = 1): fixtures keep no built files
fn write_part_model(file: &Path) {
    use rbx_dom_weak::{
        InstanceBuilder, WeakDom,
        types::{Attributes, Variant},
    };
    let mut attributes = Attributes::new();
    attributes.insert("m".into(), Variant::Float64(1.0));
    let part = InstanceBuilder::new("Part").with_name("X").with_property("Anchored", true).with_property("Transparency", 0.75f32).with_property("Attributes", attributes);
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let top = dom.insert(dom.root_ref(), part);
    let mut bytes = Vec::new();
    rbx_binary::to_writer(&mut bytes, &dom, &[top]).unwrap();
    std::fs::write(file, bytes).unwrap();
}

/// The model file `r.rbxm` the refs fixture `$path`s to, as Rojo built it for the probe: a Folder holding a Part whose `Rojo_Id`
/// is rbxm1 and an ObjectValue whose `Rojo_Target_Value` is node1
fn write_ref_model(file: &Path) {
    use rbx_dom_weak::{
        InstanceBuilder, WeakDom,
        types::{Attributes, Variant},
    };
    let attributes = |name: &str, value: &str| {
        let mut list = Attributes::new();
        list.insert(name.into(), Variant::String(value.into()));
        list
    };
    let folder = InstanceBuilder::new("Folder")
        .with_name("M")
        .with_child(InstanceBuilder::new("Part").with_name("P").with_property("Attributes", attributes("Rojo_Id", "rbxm1")))
        .with_child(InstanceBuilder::new("ObjectValue").with_name("V").with_property("Attributes", attributes("Rojo_Target_Value", "node1")));
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let top = dom.insert(dom.root_ref(), folder);
    let mut bytes = Vec::new();
    rbx_binary::to_writer(&mut bytes, &dom, &[top]).unwrap();
    std::fs::write(file, bytes).unwrap();
}

/// A fixture case copied to a scratch folder, with the model file it names
fn properties_case(case: &str) -> crate::test_temp::Temp {
    let root = scratch(&format!("properties-{case}"));
    copy_tree(&properties_data().join(case), &root);
    match case {
        "paths" => write_part_model(&root.join("x.rbxm")),
        "nested" => write_part_model(&root.join("nest/x.rbxm")),
        "refs" => write_ref_model(&root.join("r.rbxm")),
        _ => {}
    }
    root
}

/// What a run of `words` over fixture copy `root` dumps, the lines `rojo build`'s place gives (expected.txt), of the lines `kept`,
/// and all the run said
fn dumped_beside_rojos(root: &Path, words: &[&str], kept: impl Fn(&str) -> bool) -> (Vec<String>, Vec<String>, Vec<String>) {
    let dump = std::fs::read_to_string(properties_data().join("dump.luau")).unwrap().replace("\r\n", "\n");
    let dump = dump.trim_end().strip_suffix("return dump").expect("dump.luau returns dump");
    let spec = std::fs::read_to_string(root.join("spec.json")).unwrap();
    let harness = format!(
        "{dump}\nreturn function(Context)\n\tlocal spec = game:GetService(\"HttpService\"):JSONDecode([==[{spec}]==])\n\tlocal root = if spec.root then game:GetService(spec.root) else game\n\tfor _, line in dump(root, spec) do\n\t\tprint(\"@@\" .. line)\n\tend\nend\n"
    );
    std::fs::write(root.join("Dump.luau"), harness).unwrap();
    let harness = root.join("Dump.luau").to_string_lossy().into_owned();
    let (summary, lines) = run_words(&[&["--harness", &harness, "--mode", "edit", "--seconds", "0.05"], words].concat());
    assert_eq!(summary["status"], "ok", "{lines:?}");
    // (compared where Rojo's place says something: r-engine's own instances (a Camera, the run's player) and the properties Lune
    // reads none of (a part's Position, which its CFrame holds; ContentId properties) are left out)
    let key = |line: &str| -> String { if line.contains(" = ") { line.split(" = ").next().unwrap_or(line).to_string() } else { line.split(' ').next().unwrap_or(line).to_string() } };
    let expected = std::fs::read_to_string(root.join("expected.txt")).unwrap().replace("\r\n", "\n");
    let expected: Vec<String> = expected.lines().filter(|line| kept(line)).map(str::to_string).collect();
    let keys: std::collections::HashSet<String> = expected.iter().map(|line| key(line)).collect();
    let dumped = lines.iter().filter_map(|line| line.strip_prefix("print: @@")).filter(|line| keys.contains(&key(line))).map(str::to_string).collect();
    (dumped, expected, lines)
}

/// Each fixture's project mounted by `r-engine run --rojo` has the values `rojo build` 7.6.1 wrote into its place, property by
/// property (the --rojo mounts, and a folder's own default.project.json that a `$path` names: "nested"), and says what Rojo warns
/// of (a `Name` given); an empty Tags or Attributes given over a meta or model file's empties them ("emptyValues"); a node
/// whose optional `$path` is missing is its `$className`'s instance, or a service's, with its values and children ("optional");
/// a node named as something its parent's `$path` made is another instance, after it ("sameName", "paths" F15, "nested");
/// `Rojo_Target_<Property>` attributes set Ref properties to the instances whose `$id`, meta or model `id` or `Rojo_Id` they
/// name ("refs"); a folder that a service's `$path` names gives the service the values of its init.meta.json, under the node's own
/// ("serviceMeta"); a folder of Terrain, StarterPlayerScripts or StarterCharacterScripts gives it what its init.meta.json has for a
/// Folder, or, with the instance's className in it, all it has ("placeMeta")
#[test]
fn a_rojo_projects_properties_and_attributes_are_what_rojo_build_writes() {
    let cases: [(&str, &[&str]); 16] = [
        ("implicit", &[]),
        ("explicit", &[]),
        ("attributes", &[]),
        ("errors", &["NameExplicit", "NameProp"]),
        ("paths", &["F14"]),
        ("nested", &["F14"]),
        ("emitFalse", &[]),
        ("emitTrue", &[]),
        ("modelRoot", &[]),
        ("modelClass", &[]),
        ("emptyValues", &[]),
        ("optional", &[]),
        ("sameName", &[]),
        ("refs", &["Attribute Rojo_Target_Value is of type Float64 when it was expected to be a String"]),
        ("serviceMeta", &[]),
        ("placeMeta", &[]),
    ];
    for (case, named) in cases {
        let root = properties_case(case);
        let project = root.join("default.project.json").to_string_lossy().into_owned();
        let (dumped, expected, lines) = dumped_beside_rojos(&root, &["--rojo", &project], |_| true);
        assert_eq!(dumped, expected, "{case}");
        // (Rojo warns of a Name it ignores and of a Ref attribute that is no string, and of nothing else these projects give)
        let warnings: Vec<&String> = lines.iter().filter(|line| line.starts_with("warn:")).collect();
        assert_eq!(warnings.len(), named.len(), "{case}: {warnings:?}");
        for (warning, name) in warnings.iter().zip(named) {
            let wanted = if name.contains(' ') { format!("warn: {name}") } else { format!("warn: Property 'Name' cannot be set manually, ignoring. Attempted to set in '{name}' at ") };
            assert!(warning.starts_with(&wanted), "{case}: {warning}");
        }
    }
}

/// The folders of a `--roots` root give their services their init.meta.json's values as Rojo gives them to a service whose `$path`
/// names the folder ("serviceMeta", but for what its project file adds)
#[test]
fn a_roots_service_folder_gives_the_service_its_meta_file() {
    let root = properties_case("serviceMeta");
    let src = root.join("src").to_string_lossy().into_owned();
    let (dumped, expected, lines) = dumped_beside_rojos(&root, &["--roots", &src], |line| !line.starts_with("ServerStorage") && !line.starts_with("SoundService .DistanceFactor"));
    assert!(expected.iter().any(|line| line == "Workspace .Gravity = 50"), "{expected:?}");
    assert_eq!(dumped, expected);
    for own in ["ServerStorage @fromMeta = boolean:true", "ServerStorage #tags = meta", "SoundService .DistanceFactor = 2"] {
        assert!(lines.iter().any(|line| line.strip_prefix("print: @@") == Some(own)), "{own}: {lines:?}");
    }
    assert!(!lines.iter().any(|line| line.starts_with("warn:")), "{lines:?}");
}

/// Service folder fixture `case` run by `--rojo`, and by `--roots` but for the lines that start with one of `nodes` (what only the
/// project file adds), has what `rojo build` 7.6.1 wrote, and says of each of `made` (a file or folder below src, the service, the class)
/// that Rojo makes that instance of it, not the service; nothing else
fn service_folders_are_rojos(case: &str, nodes: &[&str], made: &[(&str, &str, &str)]) {
    for roots in [false, true] {
        let root = properties_case(case);
        let at = root.join(if roots { "src" } else { "default.project.json" }).to_string_lossy().into_owned();
        let (dumped, expected, lines) = dumped_beside_rojos(&root, &[if roots { "--roots" } else { "--rojo" }, &at], |line| !roots || !nodes.iter().any(|node| line.starts_with(node)));
        assert_eq!(dumped, expected, "{case}, --roots: {roots}");
        let mut warnings: Vec<String> = lines.iter().filter_map(|line| line.strip_prefix("warn: ")).map(|line| line.replace('\\', "/")).collect();
        warnings.sort();
        assert_eq!(warnings.len(), made.len(), "{warnings:?}");
        for (warning, (at, service, class)) in warnings.iter().zip(made) {
            let wanted = format!("/src/{at}: Rojo makes this a {class} named {service}, not the service; mounted so, beside the service, which gets nothing of it");
            assert!(warning.ends_with(&wanted), "{warning}");
        }
    }
}

/// A service's folder that Rojo makes another instance of (an init script, an init.csv, an init.meta.json that names another class) is
/// that instance, named as the service and beside it, with the folder's contents, the tree's nodes below the service and the meta
/// files' values, as `rojo build` 7.6.1, 7.7.0 and 7.7.1 write it ("serviceInit"). The service gets nothing of it, which is said once for
/// each folder; `--roots` does the same
#[test]
fn a_services_folder_rojo_makes_another_instance_of_stands_beside_the_service() {
    let made = [
        ("Lighting", "Lighting", "Model"),
        ("ReplicatedFirst", "ReplicatedFirst", "LocalScript"),
        ("ServerScriptService", "ServerScriptService", "Script"),
        ("ServerStorage", "ServerStorage", "LocalizationTable"),
        ("SoundService", "SoundService", "ModuleScript"),
        ("StarterPlayer", "StarterPlayer", "ModuleScript"),
        ("Workspace", "Workspace", "ModuleScript"),
    ];
    service_folders_are_rojos("serviceInit", &["Workspace/M#2", "Workspace/Spawn", "ServerScriptService @own", "StarterPlayer/StarterCharacterScripts"], &made);
}

/// A service's folder that holds a default.project.json is that project, as `rojo build` 7.6.1, 7.7.0 and 7.7.1 write it
/// ("serviceProject"): its tree's `$path`, `$className`, values, `$id` and child nodes are the service's, under the values and beside the
/// child nodes of the outer project's node; its globIgnorePaths and emitLegacyScripts are its own; a project in the project, a project
/// file and a model file count as they do elsewhere; the folder's other files, init scripts and meta file are not read. A tree of
/// another class is that instance beside the service. A node named as an instance of the place (Terrain, StarterPlayerScripts,
/// StarterCharacterScripts) is that instance over a `$path` that makes a Folder, one that says Folder too, or an optional one that is missing
#[test]
fn a_services_folder_with_its_own_project_is_that_project() {
    let made = [
        ("Chat/default.project.json", "Chat", "Script"),
        ("StarterPack/default.project.json", "StarterPack", "ModuleScript"),
        ("Teams/default.project.json", "Teams", "Model"),
    ];
    service_folders_are_rojos("serviceProject", &["Lighting .Brightness", "Lighting @own", "ReplicatedStorage/K#2", "ReplicatedStorage/L#3", "Workspace/Terrain"], &made);
}

/// What `rojo build` (7.6.1, 7.7.0 and 7.7.1 alike) refuses of a service's folder, or of Terrain's, StarterPlayerScripts' and
/// StarterCharacterScripts' (tests/data/rojo-properties/serviceRefused.json, each with Rojo's words) is reported with its reason, and
/// the project runs without it: `wanted` has the warnings each gives, and the lines a harness prints of what is there
#[test]
fn what_rojo_refuses_of_a_services_folder_is_reported() {
    let refused: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(properties_data().join("serviceRefused.json")).unwrap()).unwrap();
    let beside = "src/Workspace: Rojo makes this a ModuleScript named Workspace, not the service";
    let pair = "which is a ModuleScript: Rojo takes both only when the $path is a Folder (Rojo refuses the build); mounted as the ModuleScript";
    let init = "Gravity 196, a nil, M nil; beside: ModuleScript M";
    // (the folder's own contents on the service, and those of the folder its project names)
    let as_it_is = "Gravity 196, a nil, M ModuleScript; beside: nil";
    let lib = "Gravity 196, a nil, M nil; beside: nil";
    let placed = |folder: &str, property: &str, class: &str| {
        format!(r#"{folder}/init.meta.json: error applying meta file (Unknown property Folder.{property}; Rojo refuses the build: it reads the file's properties as a Folder's without "className": "{class}" in it); not applied"#)
    };
    let wanted: &[(&str, &[&str], &str)] = &[
        ("init.luau, $properties of the service", &[beside, "Unresolvable property in project at path default.project.json (Unknown property ModuleScript.Gravity; Rojo refuses the build)"], init),
        ("init.luau, $className of the service", &[beside, pair], init),
        ("init.luau, $className ModuleScript", &[beside, pair], init),
        ("init.luau, meta names the service", &["className in init.meta.json can only be specified if the affected directory would turn into a Folder instance (Rojo refuses the build)", beside], init),
        ("init.luau, meta gives a property of the service", &["src/Workspace/init.meta.json: error applying meta file (Unknown property ModuleScript.Gravity; Rojo refuses the build); not applied", beside], init),
        ("init.csv that is no table", &["src/Workspace/init.csv: not a valid LocalizationTable CSV file ("], as_it_is),
        (
            "project, $properties of the service on a Folder",
            &[r#"Unresolvable property in project at path src/Workspace/default.project.json (Unknown property Folder.Gravity; Rojo refuses the build: it reads the $properties as a Folder's without "$className": "Workspace" beside them)"#],
            lib,
        ),
        ("project, meta of its $path gives a property of the service", &["src/Workspace/lib/init.meta.json: error applying meta file (Unknown property Folder.Gravity; Rojo refuses the build: "], lib),
        ("project, $path to nothing", &["src/Workspace/default.project.json: $path gone names nothing r-engine can mount; not mounted"], as_it_is),
        (
            "project, $className beside a $path that names the service",
            &[r#"src/Workspace/default.project.json: Workspace has "$className": "Workspace" and a $path to lib, which is a Workspace: Rojo takes both only when the $path is a Folder"#],
            "Gravity 50, a nil, M nil; beside: nil",
        ),
        (
            "project, $className beside a $path to a script",
            &[r#"has "$className": "Workspace" and a $path to M.luau, which is a ModuleScript: Rojo takes both only"#, "src/Workspace/default.project.json: Rojo makes this a ModuleScript named Workspace, not the service"],
            "Gravity 196, a nil, M nil; beside: ModuleScript",
        ),
        ("project, $className of the service in both", &["which is a Workspace: Rojo takes both only when the $path is a Folder (Rojo refuses the build); mounted as the Workspace"], "Gravity 50, a nil, M nil; beside: nil"),
        ("project, neither $className nor $path", &["src/Workspace/default.project.json: the tree is missing some required information, a $className or a $path (Rojo refuses the build); mounted on the service"], lib),
        ("project, not JSON", &[r#"src/Workspace/default.project.json: not a project r-engine can read (JSON with a "tree" object); the directory mounts as it is"#], "Gravity 196, a 1, M ModuleScript; beside: nil"),
        // (the folder mounts as it is, and the file the $path names is in it: reported for each)
        (
            "project, a project file that has no tree",
            &[
                r#"src/Workspace/x.project.json: not a valid Rojo project (JSON with a "tree" object; Rojo refuses the build); not mounted"#,
                "$path x.project.json names nothing r-engine can mount; not mounted",
                r#"src/Workspace/x.project.json: not a valid Rojo project (JSON with a "tree" object; Rojo refuses the build); not mounted"#,
            ],
            as_it_is,
        ),
        ("project, a model file of two instances", &["Rojo currently only supports model files with one top-level instance (this one has 2)", "$path Two.rbxmx names nothing r-engine can mount; not mounted", "Rojo currently only supports model files with one top-level instance (this one has 2)"], as_it_is),
        ("project, a file of no type", &["$path x.png names nothing r-engine can mount; not mounted"], as_it_is),
        ("Terrain, no className", &[&placed("terrain", "WaterWaveSize", "Terrain")], lib),
        ("Terrain, no className beside a $className", &[&placed("terrain", "WaterWaveSize", "Terrain")], lib),
        ("Terrain folder in the service's folder", &[&placed("src/Workspace/Terrain", "WaterWaveSize", "Terrain")], as_it_is),
        ("StarterPlayerScripts, no className", &[&placed("sps", "Nope", "StarterPlayerScripts")], lib),
        ("StarterCharacterScripts, no className", &[&placed("scs", "Nope", "StarterCharacterScripts")], lib),
    ];
    assert_eq!(refused.iter().map(|entry| entry["name"].as_str().unwrap()).collect::<Vec<_>>(), wanted.iter().map(|(name, ..)| *name).collect::<Vec<_>>());
    for (entry, (name, words, there)) in refused.iter().zip(wanted) {
        let root = scratch("service-refused");
        write(&root, &entry["files"].as_object().unwrap().iter().map(|(file, text)| (file.as_str(), text.as_str().unwrap())).collect::<Vec<_>>());
        let project = serde_json::json!({ "name": "Refused", "tree": entry["tree"] }).to_string();
        write(
            &root,
            &[
                ("default.project.json", &project),
                (
                    "Harness.luau",
                    "return function()\n\
                     local beside, held = nil, ''\n\
                     for _, child in game:GetChildren() do if child.Name == 'Workspace' and child ~= workspace then beside = child end end\n\
                     for _, child in if beside then beside:GetChildren() else {} do held ..= ' ' .. child.Name end\n\
                     local M, a = workspace:FindFirstChild('M'), workspace:GetAttribute('a')\n\
                     local StarterPlayer = game:GetService('StarterPlayer')\n\
                     for _, placed in { workspace.Terrain :: Instance, StarterPlayer.StarterPlayerScripts, StarterPlayer.StarterCharacterScripts } do a = a or placed:GetAttribute('a') end\n\
                     if math.abs(workspace.Terrain.WaterWaveSize - 0.15) > 1e-3 then a = 'WaterWaveSize' end\n\
                     print(`there: Gravity {math.round(workspace.Gravity)}, a {a}, M {if M then M.ClassName else nil}; beside: {if beside then beside.ClassName else nil}{held}`)\n\
                     end",
                ),
            ],
        );
        let (summary, lines) = run_words(&["--harness", &root.join("Harness.luau").to_string_lossy(), "--rojo", &root.join("default.project.json").to_string_lossy(), "--mode", "edit", "--seconds", "0.05"]);
        assert_eq!(summary["status"], "ok", "{name}: {lines:?}");
        let folder = format!("{}/", root.to_string_lossy().replace('\\', "/"));
        let warnings: Vec<String> = lines.iter().filter_map(|line| line.strip_prefix("warn: ")).map(|line| line.replace('\\', "/").replace(&folder, "")).collect();
        assert_eq!(warnings.len(), words.len(), "{name}: {warnings:#?}");
        for (warning, word) in warnings.iter().zip(*words) {
            assert!(warning.contains(word), "{name}: {warning}");
        }
        assert!(lines.iter().any(|line| line.strip_prefix("print: there: ") == Some(*there)), "{name}: {lines:?}");
    }
}

/// The init.meta.json of a service's folder where `rojo build` (7.6.1, 7.7.0 and 7.7.1 alike) refuses the project: reported,
/// none of its values applied, and the folder's contents mounted, from `--rojo` and `--roots`. A service's property in a file that
/// names no className (the folder is a Folder when Rojo applies the file), a file that doesn't read, a property the service lacks; a
/// `$className` beside a folder whose file names the service's class is refused too, and the file still applied. A class r-engine
/// doesn't know, which Rojo makes, is reported so too. One beside a default.project.json is not read
#[test]
fn a_services_meta_file_rojo_refuses_is_reported() {
    let root = scratch("service-meta-refused");
    write(
        &root,
        &[
            (
                "default.project.json",
                r#"{ "name": "Refused", "tree": { "$className": "DataModel",
                    "Workspace": { "$path": "src/Workspace" }, "Lighting": { "$path": "src/Lighting" },
                    "ReplicatedFirst": { "$path": "src/ReplicatedFirst" }, "StarterGui": { "$path": "src/StarterGui" },
                    "StarterPlayer": { "$path": "src/StarterPlayer" }, "SoundService": { "$path": "src/SoundService" },
                    "Teams": { "$className": "Teams", "$path": "src/Teams" } } }"#,
            ),
            ("src/Workspace/init.meta.json", r#"{ "properties": { "Gravity": 50 }, "attributes": { "a": 1 } }"#),
            ("src/Workspace/M.luau", "return 1"),
            ("src/Lighting/init.meta.json", r#"{ "className": "NoSuchClass", "attributes": { "a": 1 } }"#),
            ("src/ReplicatedFirst/init.meta.json", r#"{ "attributes": { "a": 1 } }"#),
            ("src/ReplicatedFirst/default.project.json", r#"{ "name": "In", "tree": { "$path": "lib" } }"#),
            ("src/ReplicatedFirst/lib/M.luau", "return 1"),
            ("src/StarterGui/init.meta.json", r#"{ "ignoreUnknownInstances": true }"#),
            ("src/StarterPlayer/init.meta.json", r#"{ "className": "StarterPlayer", "attributes": { "a": null } }"#),
            ("src/SoundService/init.meta.json", r#"{ "className": "SoundService", "properties": { "DistanceFactor": 2, "Nope": 1 } }"#),
            ("src/Teams/init.meta.json", r#"{ "className": "Teams", "attributes": { "a": 1 } }"#),
            (
                "Harness.luau",
                "return function(Context)\n\
                 for _, name in { 'Workspace', 'Lighting', 'ReplicatedFirst', 'StarterGui', 'StarterPlayer', 'SoundService', 'Teams' } do\n\
                 if game:GetService(name):GetAttribute('a') then print('given', name) end\n\
                 end\n\
                 print('values', math.round(workspace.Gravity), math.round(game:GetService('SoundService').DistanceFactor * 100), workspace.M.ClassName)\n\
                 end",
            ),
        ],
    );
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let project = root.join("default.project.json").to_string_lossy().into_owned();
    let src = root.join("src").to_string_lossy().into_owned();
    let runs = [["--rojo", &project], ["--roots", &src]].map(|words| run_words(&[&["--harness", &harness, "--mode", "edit", "--seconds", "0.05"], &words[..]].concat()));
    let folder = root.to_string_lossy().replace('\\', "/");
    let refused = [
        ("Lighting", "className NoSuchClass is no class r-engine knows (Rojo builds an instance of that class name, named Lighting, not the service); not applied"),
        ("SoundService", "error applying meta file (Unknown property SoundService.Nope; Rojo refuses the build); not applied"),
        ("StarterPlayer", "File contained malformed init.meta.json data ("),
        (
            "Workspace",
            r#"error applying meta file (Unknown property Folder.Gravity; Rojo refuses the build: it reads the file's properties as a Folder's without "className": "Workspace" in it); not applied"#,
        ),
    ];
    for (index, (summary, lines)) in runs.iter().enumerate() {
        assert_eq!(summary["status"], "ok", "{lines:?}");
        let printed: Vec<&str> = lines.iter().filter_map(|line| line.strip_prefix("print: ")).collect();
        assert_eq!(printed, ["given Teams", "values 196 333 ModuleScript"], "{lines:?}");
        let mut warnings: Vec<String> = lines.iter().filter_map(|line| line.strip_prefix("warn: ")).map(|line| line.replace('\\', "/").replace(&format!("{folder}/"), "")).collect();
        warnings.sort();
        if index == 0 {
            let pair = warnings.iter().position(|line| line.contains(r#"Teams has "$className": "Teams" and a $path to "#) && line.contains("Rojo refuses the build"));
            warnings.remove(pair.unwrap_or_else(|| panic!("{warnings:?}")));
        }
        assert_eq!(warnings.len(), refused.len(), "{warnings:?}");
        for (warning, (service, why)) in warnings.iter().zip(refused) {
            assert!(warning.starts_with(&format!("src/{service}/init.meta.json: {why}")), "{warning}");
        }
    }
}

/// What a script can't read (a client refuses it too) is on the instances as Rojo wrote it: services' values and a Model's,
/// those the engine models as properties and the one it keeps for the recorder (Lighting's Technology)
#[test]
fn a_rojo_projects_values_no_script_reads_are_on_the_instances() {
    let root = properties_case("implicit");
    let tree = crate::rojo::Tree::read(&root.join("default.project.json"), None).unwrap();
    let engine = crate::Engine::new(crate::Options::default()).unwrap();
    let lua = crate::luau::Lua::new().expect("VM");
    crate::lua::start(&lua, &engine).unwrap();
    for mount in &tree.mounts {
        crate::project::mount_at(&engine, mount).unwrap();
    }
    let game = engine.world().game;
    let state = engine.state.borrow();
    let reflection = &engine.reflection;
    let value = |path: &[&str], property: &str| -> String {
        let id = path.iter().fold(game, |parent, name| state.dom.find_child(parent, name.as_bytes()).unwrap_or_else(|| panic!("{path:?}")));
        let kept = state.dom.at(id).cold().unmodeled.as_ref().and_then(|unmodeled| unmodeled.iter().find(|(name, _)| *name == property).map(|(_, value)| value));
        if let Some(kept) = kept {
            return match kept {
                rbx_dom_weak::types::Variant::Enum(item) => format!("enum {}", item.to_u32()),
                other => format!("{other:?}"),
            };
        }
        match reflection.name_id(property).and_then(|name| state.dom.raw_get(id, name)) {
            Some(crate::value::Value::EnumItem(item)) => reflection.enum_item_info(*item).name.to_string(),
            Some(crate::value::Value::Bool(value)) => value.to_string(),
            other => format!("{other:?}"),
        }
    };
    // (Enum.Technology.Future is 4)
    assert_eq!(value(&["Lighting"], "Technology"), "enum 4");
    assert_eq!(value(&["Workspace"], "SignalBehavior"), "Deferred");
    assert_eq!(value(&["ServerScriptService"], "LoadStringEnabled"), "true");
    assert_eq!(value(&["ReplicatedStorage", "ModelI"], "LevelOfDetail"), "Disabled");
    assert_eq!(value(&["Players"], "CharacterAutoLoads"), "false");
}

/// The values Rojo refuses (tests/data/rojo-properties/refused.json, each refused alone by `rojo build` 7.6.1) are reported in
/// Rojo's words: one it resolves as it builds (an unknown property, a wrong type, an attribute it can't tell the type of, one
/// rbx_binary won't write) names the project file and Rojo's reason, and the node's other values are not applied; one no value
/// form reads ("Failed to deserialize JSON") refuses the project: a `--rojo` file, and a folder's own default.project.json, whose
/// folder then mounts as it is
#[test]
fn a_rojo_projects_values_rojo_refuses_are_reported_in_its_words() {
    let data = properties_data();
    let refused: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(data.join("refused.json")).unwrap()).unwrap();
    let root = scratch("properties-refused");
    // (the files a $path names: emitFalse's)
    copy_tree(&data.join("emitFalse"), &root);
    let place = |entries: &[&serde_json::Value]| -> serde_json::Value {
        let mut tree = serde_json::json!({ "$className": "DataModel" });
        for entry in entries {
            let name = entry["name"].as_str().unwrap();
            match entry["at"].as_str() {
                None => tree[name] = entry["node"].clone(),
                Some(at) => {
                    if tree.get(at).is_none() {
                        tree[at] = serde_json::json!({});
                    }
                    tree[at][name] = entry["node"].clone();
                }
            }
        }
        serde_json::json!({ "name": "Probe", "tree": tree })
    };
    let (resolved, read): (Vec<&serde_json::Value>, Vec<&serde_json::Value>) = refused.iter().partition(|entry| entry["kind"] != "project");
    let project = root.join("default.project.json");
    std::fs::write(&project, place(&resolved).to_string()).unwrap();
    std::fs::write(root.join("Harness.luau"), "return function() end").unwrap();
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let (summary, lines) = run_words(&["--harness", &harness, "--rojo", &project.to_string_lossy(), "--mode", "edit", "--seconds", "0.05"]);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    let file = crate::rojo::resolve(Path::new(""), &project.to_string_lossy()).display().to_string();
    for entry in &resolved {
        let name = entry["name"].as_str().unwrap();
        let reason = entry["reason"].as_str().unwrap();
        let wanted = match entry["kind"].as_str().unwrap() {
            "property" => format!("warn: Unresolvable property in project at path {file} ({reason}; Rojo refuses the build); the $properties and $attributes of {name} not applied"),
            "attribute" => format!("warn: Unresolvable attribute in project at path {file} ({reason}; Rojo refuses the build); the $properties and $attributes of {name} not applied"),
            _ => format!("warn: {file}: {reason} (Rojo refuses the build); the $properties and $attributes of {name} not applied"),
        };
        assert!(lines.contains(&wanted), "{wanted}\n{lines:#?}");
    }
    assert_eq!(lines.iter().filter(|line| line.starts_with("warn:")).count(), resolved.len(), "{lines:#?}");
    for entry in read {
        std::fs::write(&project, place(&[entry]).to_string()).unwrap();
        let refused = crate::rojo::Tree::read(&project, None).unwrap_err();
        assert!(refused.contains("default.project.json: not a valid Rojo project (Failed to deserialize JSON: "), "{refused}");
    }
    std::fs::create_dir_all(root.join("pkg/src")).unwrap();
    std::fs::write(root.join("pkg/default.project.json"), r#"{"name": "Pkg", "tree": {"$path": "src", "$properties": 5}}"#).unwrap();
    std::fs::write(root.join("pkg/src/m.luau"), "return 1").unwrap();
    std::fs::write(&project, r#"{"name": "Probe", "tree": {"$className": "DataModel", "ReplicatedStorage": {"Pkg": {"$path": "pkg"}}}}"#).unwrap();
    std::fs::write(root.join("Harness.luau"), "return function() print('pkg', game:GetService('ReplicatedStorage').Pkg.src.m.ClassName) end").unwrap();
    let (_, lines) = run_words(&["--harness", &harness, "--rojo", &project.to_string_lossy(), "--mode", "edit", "--seconds", "0.05"]);
    assert!(lines.iter().any(|line| line == "print: pkg ModuleScript"), "{lines:?}");
    let refusal = "default.project.json: not a valid Rojo project (Failed to deserialize JSON: tree's $properties is not an object; Rojo refuses the build); the directory mounts as it is";
    assert!(lines.iter().any(|line| line.starts_with("warn: ") && line.ends_with(refusal)), "{lines:?}");
}

/// A folder's own default.project.json (project.rs mount_project_node, the nested mount) takes a node whose optional `$path` is
/// missing as `rojo build` 7.6.1 does: one with a `$className` is that instance with its values and children, one without is left
/// out with its children
#[test]
fn a_folders_own_project_keeps_a_node_whose_optional_path_is_missing() {
    let root = scratch("optional-nested");
    write(
        &root,
        &[
            ("place/default.project.json", r#"{"name": "Place", "tree": {"$className": "DataModel", "ReplicatedStorage": {"Kit": {"$path": "kit"}}}}"#),
            (
                "place/kit/default.project.json",
                r#"{"name": "Kit", "tree": {"$className": "Folder",
                    "Config": {"$className": "Configuration", "$path": {"optional": "missing"}, "$attributes": {"o": 1}, "Kid": {"$className": "BoolValue"}},
                    "Gone": {"$path": {"optional": "missing"}, "Kid": {"$className": "BoolValue"}}}}"#,
            ),
            (
                "Harness.luau",
                "return function(Context)\n\
                 local Kit = game:GetService('ReplicatedStorage').Kit\n\
                 print('config', Kit.Config.ClassName, Kit.Config:GetAttribute('o'), Kit.Config.Kid.ClassName, Kit:FindFirstChild('Gone'))\n\
                 end",
            ),
        ],
    );
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let project = root.join("place/default.project.json").to_string_lossy().into_owned();
    let (_, lines) = run_words(&["--harness", &harness, "--rojo", &project, "--mode", "edit", "--seconds", "0.05"]);
    assert!(lines.iter().any(|line| line == "print: config Configuration 1 BoolValue nil"), "{lines:?}");
    assert!(!lines.iter().any(|line| line.starts_with("warn:")), "{lines:?}");
}

/// A `Rojo_Target_<Property>` attribute naming a property that is no Ref is reported in rbx_binary's words, as `rojo build` 7.6.1
/// refuses the build ("Property type mismatch: ... but it was of type Ref on instance ..."), and sets nothing; a harness's
/// Context.Mount sizes the rigs it brings into the Workspace, as the project's own mount does for the place's, and leaves the others there
/// the joints and sizes a script gave them
#[test]
fn a_later_mount_sizes_the_rigs_it_brings() {
    let root = scratch("later-rigs");
    let rig = r#"{"className": "Model", "children": [
        {"name": "HumanoidRootPart", "className": "Part", "properties": {"Size": [2, 2, 1], "Anchored": true}},
        {"name": "Humanoid", "className": "Humanoid", "properties": {"RigType": "R15"}, "children": [{"name": "BodyHeightScale", "className": "NumberValue", "properties": {"Value": 1.5}}]}
    ]}"#;
    write(
        &root,
        &[
            ("place/Workspace/First.model.json", rig),
            ("Second.model.json", rig),
            (
                "Harness.luau",
                "return function(Context)
                    print('first', workspace.First.HumanoidRootPart.Size)
                    workspace.First.HumanoidRootPart.Size = Vector3.new(2, 7, 1)
                    print('at once', Context.Mount('Workspace/Second', Context.Rig).HumanoidRootPart.Size, workspace.First.HumanoidRootPart.Size)
                    task.wait(0.1)
                    print('later', Context.Mount('Workspace/Third', Context.Rig).HumanoidRootPart.Size, workspace.First.HumanoidRootPart.Size)
                    print('outside', Context.Mount('ReplicatedStorage/Fourth', Context.Rig).HumanoidRootPart.Size)
                end",
            ),
        ],
    );
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let place = root.join("place").to_string_lossy().into_owned();
    let context = serde_json::json!({ "Rig": root.join("Second.model.json").to_string_lossy() }).to_string();
    let (_, lines) = run_words(&["--harness", &harness, "--roots", &place, "--mode", "play", "--run-context", "server", "--physics", "on", "--seconds", "0.3", "--context", &context]);
    let printed: Vec<&str> = lines.iter().filter_map(|line| line.strip_prefix("print: ")).collect();
    assert_eq!(printed, ["first 2, 3, 1", "at once 2, 3, 1 2, 7, 1", "later 2, 3, 1 2, 7, 1", "outside 2, 2, 1"], "{lines:?}");
}

/// A rig that a mount made in the Workspace has been there from then on: it listens to the last value of each scale name until the first
/// of them leaves, also when that is before the first step, and a scale sizes it once it is out of the Workspace too
#[test]
fn a_mounted_rig_listens_to_its_scales_from_then_on() {
    let root = scratch("listening-rigs");
    let rig = |scales: &str| {
        format!(
            r#"{{"className": "Model", "children": [
        {{"name": "HumanoidRootPart", "className": "Part", "properties": {{"Size": [2, 2, 1], "Anchored": true}}}},
        {{"name": "Humanoid", "className": "Humanoid", "properties": {{"RigType": "R15"}}, "children": [{scales}]}}
    ]}}"#
        )
    };
    let two = rig(
        r#"{"name": "BodyHeightScale", "className": "NumberValue", "properties": {"Value": 1.5}},
        {"name": "BodyHeightScale", "className": "NumberValue", "properties": {"Value": 3}}"#,
    );
    let none = rig("");
    write(
        &root,
        &[
            ("place/Workspace/First.model.json", two.as_str()),
            ("Two.model.json", two.as_str()),
            ("None.model.json", none.as_str()),
            (
                "Harness.luau",
                "return function(Context)
                    local function last(model)
                        local scales = model.Humanoid:GetChildren()
                        scales[2]:Destroy()
                        model.HumanoidRootPart.Size = Vector3.new(2, 7, 1)
                        return scales[1]
                    end
                    local second = Context.Mount('Workspace/Second', Context.Two)
                    local rest = { last(workspace.First), last(second) }
                    task.wait(0.1)
                    for _, scale in rest do scale:Destroy() end
                    print('after the first left', workspace.First.HumanoidRootPart.Size, second.HumanoidRootPart.Size)
                    for _, name in { 'Two', 'None' } do
                        local model = Context.Mount('Workspace/' .. name, Context[name])
                        model.Parent = nil
                        local scale = model.Humanoid:GetChildren()[2] or Instance.new('NumberValue')
                        if name == 'None' then scale.Name = 'BodyHeightScale' end
                        scale.Value = 2
                        scale.Parent = model.Humanoid
                        if name == 'Two' then model.Humanoid:GetChildren()[1]:Destroy() end
                        print(name, 'outside', model.HumanoidRootPart.Size)
                    end
                end",
            ),
        ],
    );
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let place = root.join("place").to_string_lossy().into_owned();
    let context = serde_json::json!({ "Two": root.join("Two.model.json").to_string_lossy(), "None": root.join("None.model.json").to_string_lossy() }).to_string();
    for physics in ["on", "off"] {
        let (_, lines) = run_words(&["--harness", &harness, "--roots", &place, "--mode", "play", "--run-context", "server", "--physics", physics, "--seconds", "0.3", "--context", &context]);
        let printed: Vec<&str> = lines.iter().filter_map(|line| line.strip_prefix("print: ")).collect();
        assert_eq!(printed, ["after the first left 2, 7, 1 2, 7, 1", "Two outside 2, 4, 1", "None outside 2, 4, 1"], "{lines:?}");
    }
}

/// Context.Mount of a project folder resolves the Ref attributes of what it mounted too
#[test]
fn a_rojo_target_on_a_property_that_is_no_ref_is_reported_in_rojos_words() {
    let root = scratch("ref-refused");
    write(
        &root,
        &[
            (
                "place/default.project.json",
                r#"{"name": "M", "tree": {"$className": "DataModel", "ReplicatedStorage": {"T": {"$className": "Part", "$id": "t"}, "S": {"$className": "StringValue", "$attributes": {"Rojo_Target_Value": "t"}}}}}"#,
            ),
            ("kit/default.project.json", r#"{"name": "Kit", "tree": {"$className": "Folder", "P": {"$className": "Part", "$id": "p"}, "V": {"$className": "ObjectValue", "$attributes": {"Rojo_Target_Value": "p"}}}}"#),
            ("Harness.luau", "return function(Context)\n local Kit = Context.Mount('ReplicatedStorage/Kit', Context.KitPath)\n print('kit', Kit.V.Value == Kit.P, game:GetService('ReplicatedStorage').S.Value)\n end"),
        ],
    );
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let project = root.join("place/default.project.json").to_string_lossy().into_owned();
    let context = serde_json::json!({ "KitPath": root.join("kit").to_string_lossy() }).to_string();
    let (_, lines) = run_words(&["--harness", &harness, "--rojo", &project, "--mode", "edit", "--seconds", "0.05", "--context", &context]);
    let warnings: Vec<&String> = lines.iter().filter(|line| line.starts_with("warn:")).collect();
    assert_eq!(
        warnings,
        ["warn: Property type mismatch: Expected StringValue.Value to be of type String, ContentId, Tags, Attributes, MaterialColors, or BinaryString, but it was of type Ref on instance ReplicatedStorage.S (Rojo refuses the build); Rojo_Target_Value not applied"],
        "{lines:?}"
    );
    assert!(lines.iter().any(|line| line == "print: kit true "), "{lines:?}");
}

/// A ViewportFrame's CurrentCamera is in no place Studio reads: a frame whose project gives it one by a Ref attribute has none, beside an
/// ObjectValue that has its own
#[test]
fn a_rojo_target_gives_a_viewport_frame_no_camera() {
    let root = scratch("ref-camera");
    let tree = r#"{"$className": "Folder", "Lens": {"$className": "Camera", "$id": "lens"}, "Frame": {"$className": "ViewportFrame", "$attributes": {"Rojo_Target_CurrentCamera": "lens"}}, "Value": {"$className": "ObjectValue", "$attributes": {"Rojo_Target_Value": "lens"}}}"#;
    write(
        &root,
        &[
            ("place/default.project.json", &format!(r#"{{"name": "P", "tree": {{"$className": "DataModel", "ReplicatedStorage": {{"Built": {tree}}}}}}}"#)),
            ("kit/default.project.json", &format!(r#"{{"name": "Kit", "tree": {tree}}}"#)),
            (
                "Harness.luau",
                "return function(Context)\n for _, Views in { game:GetService('ReplicatedStorage').Built, Context.Mount('ReplicatedStorage/Kit', Context.KitPath) } do\n print(Views.Name, Views.Frame.CurrentCamera, Views.Value.Value)\n end\n end",
            ),
        ],
    );
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let project = root.join("place/default.project.json").to_string_lossy().into_owned();
    let context = serde_json::json!({ "KitPath": root.join("kit").to_string_lossy() }).to_string();
    let (_, lines) = run_words(&["--harness", &harness, "--rojo", &project, "--mode", "edit", "--seconds", "0.05", "--context", &context]);
    let printed: Vec<&str> = lines.iter().filter_map(|line| line.strip_prefix("print: ")).map(str::trim_end).collect();
    assert_eq!(printed, ["Built nil Lens", "Kit nil Lens"], "{lines:?}");
}

/// A character a project writes out as nodes, or as files of their own in a folder, loads as the one built from them does: its BodyColors
/// writes the parts before it, when the Humanoid is before it too. A harness's Context.Mount does so for what it mounted alone, also into
/// a service where other characters are. A file with brick colours only gives the BodyColors their Color3s, so a clone and a later write
/// keep them (tools/parity/probes/body_colors.luau; the brick colours: Studio 0.751, SerializationService).
#[test]
fn a_rojo_projects_body_colors_write_the_parts_before_them() {
    let root = scratch("body-colors");
    let old = r#"<roblox version="4"><Item class="Model" referent="A"><Properties><string name="Name">Old</string></Properties>
        <Item class="Part" referent="B"><Properties><string name="Name">Head</string></Properties></Item>
        <Item class="Humanoid" referent="C"><Properties><string name="Name">Humanoid</string></Properties></Item>
        <Item class="BodyColors" referent="D"><Properties><string name="Name">Body Colors</string><int name="HeadColor">23</int></Properties></Item></Item></roblox>"#;
    write(
        &root,
        &[
            (
                "place/default.project.json",
                r#"{"name": "M", "tree": {"$className": "DataModel", "ReplicatedStorage": {
                    "Last": {"$className": "Model", "Head": {"$className": "Part", "$properties": {"Color": [0, 0, 1]}}, "Humanoid": {"$className": "Humanoid"}, "ZColors": {"$className": "BodyColors", "$properties": {"HeadColor3": [1, 0, 0]}}},
                    "First": {"$className": "Model", "BodyColors": {"$className": "BodyColors", "$properties": {"HeadColor3": [1, 0, 0]}}, "Head": {"$className": "Part", "$properties": {"Color": [0, 0, 1]}}, "Humanoid": {"$className": "Humanoid"}},
                    "Files": {"$path": "../rig"}, "Old": {"$path": "../Old.rbxmx"}
                }}}"#,
            ),
            ("rig/init.meta.json", r#"{"className": "Model"}"#),
            ("rig/Head.model.json", r#"{"ClassName": "Part", "Properties": {"Color": [0, 0, 1]}}"#),
            ("rig/Humanoid.model.json", r#"{"ClassName": "Humanoid"}"#),
            ("rig/ZColors.model.json", r#"{"ClassName": "BodyColors", "Properties": {"HeadColor3": [1, 0, 0]}}"#),
            ("Old.rbxmx", old),
            ("more/Another/init.meta.json", r#"{"className": "Model"}"#),
            ("more/Another/Head.model.json", r#"{"ClassName": "Part", "Properties": {"Color": [0, 0, 1]}}"#),
            ("more/Another/Humanoid.model.json", r#"{"ClassName": "Humanoid"}"#),
            ("more/Another/ZColors.model.json", r#"{"ClassName": "BodyColors", "Properties": {"HeadColor3": [1, 0, 0]}}"#),
            (
                "Harness.luau",
                "return function(Context)
                    local Store = game:GetService('ReplicatedStorage')
                    local function See(Model) local C = Model.Head.Color return `{math.round(C.R * 255)},{math.round(C.G * 255)},{math.round(C.B * 255)}` end
                    print('mounted', See(Store.Last), See(Store.First), See(Store.Files), See(Store.Old))
                    Store.Last.Head.Color = Color3.new(0, 1, 0)
                    print('later', See(Context.Mount('ReplicatedStorage/Later', Context.Rig)), See(Store.Last))
                    Store.Later.Head.Color = Color3.new(0, 1, 0)
                    Context.Mount('ReplicatedStorage', Context.More)
                    print('more', See(Store.Another), See(Store.Last), See(Store.Later))
                    Store.Old['Body Colors'].TorsoColor3 = Color3.new(1, 1, 1)
                    print('old', See(Store.Old), See(Store.Old:Clone()))
                end",
            ),
        ],
    );
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let project = root.join("place/default.project.json").to_string_lossy().into_owned();
    let context = serde_json::json!({ "Rig": root.join("rig").to_string_lossy(), "More": root.join("more").to_string_lossy() }).to_string();
    let (_, lines) = run_words(&["--harness", &harness, "--rojo", &project, "--mode", "edit", "--seconds", "0.05", "--context", &context]);
    let printed: Vec<&str> = lines.iter().filter_map(|line| line.strip_prefix("print: ")).collect();
    assert_eq!(printed, ["mounted 255,0,0 0,0,255 255,0,0 13,105,172", "later 255,0,0 0,255,0", "more 255,0,0 0,255,0 0,255,0", "old 13,105,172 13,105,172"], "{lines:?}");
}

/// A property rbx-dom's database migrates to one it never writes (Decal.ColorMap, to ColorMapContent) is left out of the place,
/// as `rojo build` 7.6.1's rbx_binary 2.0.0 leaves it out (rbx_binary 3 panics writing it): a project node's and a
/// `.model.json`'s instance is made with its other values and no warning, as before the move to rbx_binary 3.
#[test]
fn a_rojo_property_rbx_binary_cannot_write_is_left_out() {
    let root = scratch("unwritable");
    write(
        &root,
        &[
            (
                "place/default.project.json",
                r#"{"name": "M", "tree": {"$className": "DataModel", "ReplicatedStorage": {
                    "Node": {"$className": "Decal", "$properties": {"ColorMap": "rbxassetid://1", "Transparency": 0.5}},
                    "Kept": {"$className": "Decal", "$properties": {"Transparency": 0.25}},
                    "Model": {"$path": "Model.model.json"}}}}"#,
            ),
            ("place/Model.model.json", r#"{"className": "Decal", "properties": {"ColorMap": "rbxassetid://2"}}"#),
            ("Harness.luau", "return function(Context)\n local R = game:GetService('ReplicatedStorage')\n print('decals', R.Node.Transparency, R.Kept.Transparency, R:FindFirstChild('Model'))\n end"),
        ],
    );
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let project = root.join("place/default.project.json").to_string_lossy().into_owned();
    let (_, lines) = run_words(&["--harness", &harness, "--rojo", &project, "--mode", "edit", "--seconds", "0.05"]);
    let lines: Vec<String> = lines.iter().map(|line| line.replace(&*root.to_string_lossy(), "<root>")).collect();
    assert_eq!(lines, ["print: decals 0.5 0.25 Model"], "{lines:#?}");
}

/// A service whose `$path` is a model file is that model's top instance, as `rojo build` 7.8.0 builds it (snapshot_project_node
/// takes the class, properties and children of the file's snapshot): a `.model.json` or `.rbxmx` whose top instance is of the
/// service's class gives the service its values and children, the node's `$properties` over them and its child nodes beside
/// them; a Folder model gives the service its children (Rojo gives a Folder the service's class); a `$className` beside such a
/// `$path` is reported, as Rojo refuses the pair
#[test]
fn a_services_path_to_a_model_file_gives_the_service_its_contents() {
    let root = scratch("service-model");
    let game = root.join("game");
    write(
        &game,
        &[
            (
                "default.project.json",
                r#"{
	"name": "World",
	"tree": {
		"$className": "DataModel",
		"Workspace": { "$path": "world/Workspace.model.json", "$properties": { "Gravity": 80 }, "Spawn": { "$className": "SpawnLocation" } },
		"ServerStorage": { "$path": "world/ServerStorage.rbxmx" },
		"ReplicatedStorage": { "$path": "world/Shared.model.json" },
		"Teams": { "$className": "Teams", "$path": "world/Teams.model.json" }
	}
}"#,
            ),
            (
                "world/Workspace.model.json",
                r#"{ "className": "Workspace", "properties": { "Gravity": 50, "FallenPartsDestroyHeight": -100 }, "attributes": { "Biome": "desert" },
                     "children": [{ "name": "Floor", "className": "Part", "properties": { "Anchored": true } }] }"#,
            ),
            (
                "world/ServerStorage.rbxmx",
                r#"<roblox version="4"><Item class="ServerStorage" referent="RBX0"><Properties><string name="Name">ServerStorage</string></Properties><Item class="StringValue" referent="RBX1"><Properties><string name="Name">Note</string><string name="Value">hi</string></Properties></Item></Item></roblox>"#,
            ),
            ("world/Shared.model.json", r#"{ "className": "Folder", "children": [{ "name": "Remote", "className": "RemoteEvent" }] }"#),
            ("world/Teams.model.json", r#"{ "className": "Teams", "children": [{ "name": "Red", "className": "Team" }] }"#),
        ],
    );
    write(
        &root,
        &[(
            "Harness.luau",
            "return function(Context)\n\
             print('workspace', workspace.Gravity, workspace.FallenPartsDestroyHeight, workspace:GetAttribute('Biome'), workspace.Floor.ClassName, workspace.Floor.Anchored, workspace.Spawn.ClassName)\n\
             print('storage', game:GetService('ServerStorage').Note.Value)\n\
             print('shared', game:GetService('ReplicatedStorage').ClassName, game:GetService('ReplicatedStorage').Remote.ClassName)\n\
             print('teams', game:GetService('Teams').Red.ClassName)\n\
             end",
        )],
    );
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let project = game.join("default.project.json").to_string_lossy().into_owned();
    let (summary, lines) = run_words(&["--harness", &harness, "--rojo", &project, "--seconds", "0.1"]);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    for wanted in [
        "print: workspace 80 -100 desert Part true SpawnLocation",
        "print: storage hi",
        "print: shared ReplicatedStorage RemoteEvent",
        "print: teams Team",
    ] {
        assert!(lines.iter().any(|line| line == wanted), "{wanted}: {lines:?}");
    }
    let warnings: Vec<&String> = lines.iter().filter(|line| line.starts_with("warn:")).collect();
    assert!(warnings.len() == 1 && warnings[0].contains(r#"Teams has "$className": "Teams" and a $path to "#) && warnings[0].contains("Rojo refuses the build"), "{lines:?}");
}

/// A model file's SpecialMesh with a TextureId is a FileMesh whatever MeshType the file or a project over it gives it, and one with a
/// MeshId alone keeps it, as Studio reads a file's properties in the order of their names (Studio 0.751, an edit session's
/// SerializationService, two sessions: a Sphere and a Head with each id, both and none)
#[test]
fn a_model_files_special_mesh_with_a_texture_is_a_file_mesh() {
    let root = scratch("special-mesh-file");
    let game = root.join("game");
    let mesh = |name: &str, ids: &[&str]| {
        let ids: String = ids.iter().map(|id| format!(r#"<Content name="{id}"><url>rbxassetid://1</url></Content>"#)).collect();
        format!(r#"<Item class="SpecialMesh" referent="{name}"><Properties><string name="Name">{name}</string><token name="MeshType">3</token>{ids}</Properties></Item>"#)
    };
    let meshes = [mesh("Mesh", &["MeshId"]), mesh("Texture", &["TextureId"]), mesh("Both", &["MeshId", "TextureId"]), mesh("None", &[])].concat();
    let model = format!(r#"<roblox version="4"><Item class="Folder" referent="Root"><Properties><string name="Name">Meshes</string></Properties>{meshes}</Item></roblox>"#);
    let shaped = format!(r#"<roblox version="4">{}</roblox>"#, mesh("Shaped", &["TextureId"]));
    write(
        &game,
        &[
            ("default.project.json", r#"{ "name": "Meshes", "tree": { "$className": "DataModel", "ReplicatedStorage": { "Meshes": { "$path": "Meshes.rbxmx" }, "Shaped": { "$path": "Shaped.rbxmx", "$properties": { "MeshType": "Brick" } } } } }"#),
            ("Meshes.rbxmx", &model),
            ("Shaped.rbxmx", &shaped),
        ],
    );
    write(
        &root,
        &[(
            "Harness.luau",
            "return function(Context)\n\
             local Storage = game:GetService('ReplicatedStorage')\n\
             local Meshes = Storage.Meshes\n\
             print(Meshes.Mesh.MeshType.Name, Meshes.Texture.MeshType.Name, Meshes.Both.MeshType.Name, Meshes.None.MeshType.Name, Storage.Shaped.MeshType.Name)\n\
             end",
        )],
    );
    let harness = root.join("Harness.luau").to_string_lossy().into_owned();
    let project = game.join("default.project.json").to_string_lossy().into_owned();
    let (summary, lines) = run_words(&["--harness", &harness, "--rojo", &project, "--seconds", "0.1"]);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(lines.iter().any(|line| line == "print: Sphere FileMesh FileMesh Sphere FileMesh"), "{lines:?}");
}

/// What Rojo builds as something other than the service, when a service's `$path` is a file, is refused, saying so: a script (an
/// instance of its class named after the service), a model whose top instance is another class's (a Model named Workspace), a
/// `.rbxmx` with two top instances (Rojo refuses it); a `.model.json` of white space leaves the service as it is
#[test]
fn a_services_path_to_another_file_is_refused() {
    let root = scratch("service-file");
    write(
        &root,
        &[
            ("Main.server.luau", "print('main')"),
            ("Model.model.json", r#"{ "className": "Model" }"#),
            (
                "Two.rbxmx",
                r#"<roblox version="4"><Item class="Workspace" referent="RBX0"><Properties><string name="Name">A</string></Properties></Item><Item class="Workspace" referent="RBX1"><Properties><string name="Name">B</string></Properties></Item></roblox>"#,
            ),
            ("Empty.model.json", " \n"),
        ],
    );
    let engine = crate::Engine::new(crate::Options::default()).unwrap();
    let lua = crate::luau::Lua::new().expect("VM");
    crate::lua::start(&lua, &engine).unwrap();
    let mount = |file: &str| crate::project::mount_at(&engine, &crate::project::Mount::parse(&format!("Workspace={}", root.join(file).to_string_lossy()), false).unwrap());
    let script = mount("Main.server.luau").unwrap_err();
    let model = mount("Model.model.json").unwrap_err();
    let two = mount("Two.rbxmx").unwrap_err();
    let empty = mount("Empty.model.json");
    assert!(script.contains("only a model file (.model.json, .rbxm, .rbxmx) whose top instance is a Workspace can stand for a service"), "{script}");
    assert!(model.contains("the model's top instance is a Model, not a Workspace; Rojo builds a Model named Workspace, not the service"), "{model}");
    assert!(two.contains("Rojo currently only supports model files with one top-level instance (this one has 2)"), "{two}");
    assert!(empty.is_ok(), "{empty:?}");
}
