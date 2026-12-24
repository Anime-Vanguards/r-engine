//! What of a Camera, and of the other classes Roblox tags NotReplicated, reaches a loopback client (loopback/replicate.rs
//! `stays_on_server`): nothing, nor anything in it, by the join's
//! copy, the live changes, a session's view, a streaming place and the place snapshot's instances alike; and what moves in and out of
//! one leaves and enters the client's view (tools/parity/probes/loopback/camera_not_replicated.luau).

#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use crate::loopback_tests::{lines, run_pair};

/// Both sides' helpers: a tree as `Name{children by name}`, and a Camera with a Part, what is in that, and a Folder
const HELPERS: &str = r##"
local Storage = game:GetService("ReplicatedStorage")
local function Tree(Root)
	if not Root then
		return "nil"
	end
	local Parts = {}
	for _, Child in Root:GetChildren() do
		table.insert(Parts, Tree(Child))
	end
	table.sort(Parts)
	return Root.Name .. (if #Parts > 0 then "{" .. table.concat(Parts, ",") .. "}" else "")
end
local function Make(Class, Name, Parent)
	local Object = Instance.new(Class)
	Object.Name = Name
	if Object:IsA("BasePart") then
		Object.Anchored = true
	end
	Object.Parent = Parent
	return Object
end
local function MakeCamera(Name, Parent)
	local Camera = Make("Camera", Name, nil)
	Make("StringValue", "Deeper", Make("Part", "Inner", Camera))
	Make("Folder", "Side", Camera)
	Camera.Parent = Parent
	return Camera
end
"##;

/// The join's path while held: a pair of one bridge, or a split one (a client that steps ahead), joined by its own copy or by the other's
fn join_path(split: bool, by_copy: bool) -> impl Sized {
    let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", split.then_some("2"))]).unwrap();
    (crate::loopback::replicate::JoinByCopy::force(by_copy), crate::env_track::enter(Some(job)))
}

#[track_caller]
fn assert_lines(summary: &serde_json::Value, wanted: &[&str]) {
    let lines = lines(summary);
    assert_eq!(summary["status"], "ok", "{lines:#?}");
    for wanted in wanted {
        assert!(lines.iter().any(|line| line == wanted), "missing {wanted:?} in {lines:#?}");
    }
}

/// A Camera made before the join (the join's copy, by either of its paths) and one made after it (the live changes), in a Part, a
/// Folder, a cloned Model, the Workspace and ReplicatedStorage: the client has what is beside it and nothing of it, and a value
/// naming the Camera or what is in it is nil there
#[test]
fn a_servers_camera_and_what_is_in_it_stay_on_the_server() {
    let harness = HELPERS.to_string()
        + r##"
local function MakeAll(When)
	for _, Parent in { workspace, Storage } do
		local Root = Make("Folder", When, nil)
		local Part = Make("Part", "Part", Root)
		MakeCamera("Cam", Part)
		Make("Folder", "Beside", Part)
		local Camera = MakeCamera("Cam", Make("Folder", "Folder", Root))
		local Model = Make("Model", "Model", nil)
		Make("Part", "Body", Model)
		MakeCamera("Cam", Model)
		Model:Clone().Parent = Root
		Make("ObjectValue", "ToCamera", Root).Value = Camera
		Make("ObjectValue", "ToInner", Root).Value = Camera.Inner
		local View = Make("ViewportFrame", "View", Root)
		View.CurrentCamera = MakeCamera("Cam", View)
		Root.Parent = Parent
		MakeCamera(When .. "Cam", Parent)
		-- (into a Camera that is there already)
		Make("Part", "PutIn", Part.Cam)
	end
end
return {
	Server = function(Context)
		MakeAll("Joined")
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		MakeAll("Later")
	end,
	Client = function(Context)
		task.wait(0.5)
		for _, When in { "Joined", "Later" } do
			for _, Parent in { workspace, Storage } do
				local Root = Parent:FindFirstChild(When)
				print(When, Parent.Name, Tree(Root), Parent:FindFirstChild(When .. "Cam"), Root.ToCamera.Value, Root.ToInner.Value, Root.View.CurrentCamera)
			end
		end
		print("own", workspace.CurrentCamera ~= nil)
		print("@done")
	end,
}
"##;
    for (split, by_copy) in [(false, false), (true, false), (true, true)] {
        let _path = join_path(split, by_copy);
        let summary = run_pair("camera-stays", &harness, None, &[]);
        let tree = "{Folder,Model{Body},Part{Beside},ToCamera,ToInner,View} nil nil nil nil";
        let wanted: Vec<String> = ["Joined", "Later"].iter().flat_map(|when| ["Workspace", "ReplicatedStorage"].map(|parent| format!("client print: {when} {parent} {when}{tree}"))).collect();
        let mut wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
        wanted.push("client print: own true");
        assert_lines(&summary, &wanted);
    }
}

/// Moves: what comes out of a Camera arrives whole, as an instance entering the containers; what the client has that goes into one
/// leaves its DataModel, misses what the server changes meanwhile, and comes back as the same instance with all of it; the Camera's
/// own moves and its destroy reach no client
#[test]
fn what_moves_out_of_a_camera_arrives_and_what_moves_in_leaves() {
    let harness = HELPERS.to_string()
        + r##"
local STEPS = { "start", "out", "in", "out again", "known in", "deeper", "camera moved", "known out", "destroyed" }
return {
	Server = function(Context)
		local Seen = Make("RemoteEvent", "Seen", Storage)
		local Moves = Make("Folder", "Moves", workspace)
		local Away = Make("Folder", "Away", Storage)
		local Camera = Make("Camera", "Cam", Moves)
		local Known = Make("Part", "Known", Moves)
		Make("Folder", "Below", Known)
		local Fresh = Make("Part", "Fresh", Camera)
		Make("Folder", "Below", Fresh)
		local Acts = {
			start = function() end,
			out = function()
				Fresh:SetAttribute("Step", 1)
				Fresh.Parent = Moves
			end,
			["in"] = function()
				Fresh.Parent = Camera
				Fresh:SetAttribute("Step", 2)
			end,
			["out again"] = function()
				Fresh.Parent = Moves
			end,
			["known in"] = function()
				Known.Parent = Camera
				Known.Transparency = 0.5
				Make("Folder", "Added", Known)
			end,
			deeper = function()
				Known.Parent = Make("Folder", "Deep", Camera)
			end,
			["camera moved"] = function()
				Camera.Parent = Away
			end,
			["known out"] = function()
				Known.Parent = Moves
			end,
			destroyed = function()
				Camera:Destroy()
			end,
		}
		Seen.OnServerEvent:Connect(function(_, Step)
			Acts[Step]()
		end)
	end,
	Client = function(Context)
		local Seen = Storage:WaitForChild("Seen")
		local Moves, Away = workspace:WaitForChild("Moves"), Storage:WaitForChild("Away")
		local Known = Moves:WaitForChild("Known")
		local Fresh
		for _, Step in STEPS do
			Seen:FireServer(Step)
			task.wait(0.1)
			Fresh = Fresh or Moves:FindFirstChild("Fresh")
			print(Step .. ":", Tree(Moves), Tree(Away), "fresh", Fresh and Fresh.Parent, Fresh and Fresh:GetAttribute("Step"), "known", Known.Parent, Known.Transparency, #Known:GetChildren())
		end
		print("same", Moves.Known == Known, Moves.Fresh == Fresh)
		print("@done")
	end,
}
"##;
    for (split, by_copy) in [(false, false), (true, false), (true, true)] {
        let _path = join_path(split, by_copy);
        let summary = run_pair("camera-moves", &harness, None, &[]);
        assert_lines(
            &summary,
            &[
                "client print: start: Moves{Known{Below}} Away fresh nil nil known Moves 0 1",
                "client print: out: Moves{Fresh{Below},Known{Below}} Away fresh Moves 1 known Moves 0 1",
                "client print: in: Moves{Known{Below}} Away fresh nil 1 known Moves 0 1",
                "client print: out again: Moves{Fresh{Below},Known{Below}} Away fresh Moves 2 known Moves 0 1",
                "client print: known in: Moves{Fresh{Below}} Away fresh Moves 2 known nil 0 1",
                "client print: deeper: Moves{Fresh{Below}} Away fresh Moves 2 known nil 0 1",
                "client print: camera moved: Moves{Fresh{Below}} Away fresh Moves 2 known nil 0 1",
                "client print: known out: Moves{Fresh{Below},Known{Added,Below}} Away fresh Moves 2 known Moves 0.5 2",
                "client print: destroyed: Moves{Fresh{Below},Known{Added,Below}} Away fresh Moves 2 known Moves 0.5 2",
                "client print: same true true",
            ],
        );
    }
}

/// The same for each client of a session, and in a streaming place, whose far parts a client is sent as it nears them: a part in a
/// Camera is in nobody's view near or far, and one taken out of it arrives and takes the server's later writes
#[test]
fn a_camera_stays_on_the_server_of_a_session_and_of_a_streaming_place() {
    let harness = HELPERS.to_string()
        + r##"
return {
	Server = function(Context)
		local Focus = Make("Part", "Focus", workspace)
		game:GetService("Players").PlayerAdded:Connect(function(Player)
			Player.ReplicationFocus = Focus
		end)
		local Root = Make("Folder", "Root", workspace)
		local Camera = MakeCamera("Cam", Root)
		local Far = Make("Part", "Far", Camera)
		Far.Position = Vector3.new(5000, 0, 0)
		task.wait(0.2)
		Context.Player.ReplicationFocus = Focus
		task.wait(0.2)
		Camera.Inner.Parent = Root
		Far.Position = Vector3.zero
		Far.Parent = Root
		task.wait(0.2)
		Root.Inner.Transparency = 0.5
		Far.Transparency = 0.25
	end,
	Client = function(Context)
		task.wait(0.3)
		local Root = workspace:FindFirstChild("Root")
		print("first", Tree(Root))
		task.wait(0.7)
		print("then", Tree(Root), Root.Inner.Transparency, Root.Far.Transparency)
	end,
}
"##;
    let roster = r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#;
    for extra in [&[][..], &["--client-profile", roster], &["--streaming", "128"], &["--client-profile", roster, "--streaming", "128"]] {
        let summary = run_pair("camera-session", &harness, None, extra);
        let lines = lines(&summary);
        let clients = if extra.contains(&"--client-profile") { 2 } else { 1 };
        for wanted in ["client print: first Root", "client print: then Root{Far,Inner{Deeper}} 0.5 0.25"] {
            assert_eq!(lines.iter().filter(|line| *line == wanted).count(), clients, "{extra:?}: {wanted:?} in {lines:#?}");
        }
    }
}

/// A Camera only the place's snapshot holds: the server makes it when a script looks, the client never does, and a Folder of the
/// Camera's own name beside it is one Folder on the client, made or paired
#[test]
fn a_snapshots_camera_is_made_on_the_server_alone() {
    let dir = crate::test_temp::Temp::new("camera-snapshot");
    let root = dir.join("place");
    std::fs::create_dir_all(root.join("ReplicatedStorage")).unwrap();
    std::fs::create_dir_all(dir.join(crate::project::SNAPSHOTS_DIR)).unwrap();
    std::fs::write(dir.join(crate::project::PLACES_FILE), r#"{"environments":[{"name":"Lobby","projectFile":"place/default.project.json"}]}"#).unwrap();
    let nodes = [
        ("game", "DataModel", -1),
        ("ReplicatedStorage", "ReplicatedStorage", 0),
        ("Map", "Folder", 1),
        ("Twin", "Camera", 2),
        ("Inner", "Part", 3),
        ("Twin", "Folder", 2),
        ("Lid", "Part", 5),
    ];
    let nodes: Vec<String> = nodes.iter().map(|(name, class, parent)| format!(r#"{{"name":"{name}","className":"{class}","parent":{parent}}}"#)).collect();
    std::fs::write(dir.join(crate::project::SNAPSHOTS_DIR).join("Lobby.json"), format!(r#"{{"nodes":[{}]}}"#, nodes.join(","))).unwrap();
    let harness = HELPERS.to_string()
        + r##"
return {
	Server = function(Context)
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		print("server", Tree(Storage.Map))
		Storage.Map:SetAttribute("Looked", true)
	end,
	Client = function(Context)
		print("before", Tree(Storage.Map))
		task.wait(0.3)
		print("after", Storage.Map:GetAttribute("Looked"), Tree(Storage.Map))
		print("@done")
	end,
}
"##;
    let summary = run_pair("camera-snapshot", &harness, Some(&root), &[]);
    assert_lines(&summary, &["server print: server Map{Twin{Inner},Twin{Lid}}", "client print: before Map{Twin{Lid}}", "client print: after true Map{Twin{Lid}}"]);
}

/// The class's own tag decides, with no list of names: every tagged class a script can make stays, a service's children and a
/// subclass of a tagged class arrive
#[test]
fn a_class_tagged_not_replicated_stays_on_the_server() {
    let reflection = crate::Reflection::shared().unwrap();
    let stays = |name: &str| crate::loopback::replicate::stays_on_server(&reflection, reflection.class_id(name).unwrap());
    for name in ["Camera", "AudioSearchParams", "GetTextBoundsParams", "ExperienceInviteOptions", "DataStoreOptions", "DataStoreSetOptions", "DataStoreIncrementOptions", "DataStoreGetOptions", "Path"] {
        assert!(stays(name), "{name}");
    }
    for name in ["Folder", "Part", "Model", "Player", "Terrain", "ChatWindowConfiguration", "Chat", "LocalizationService", "PolicyService", "Workspace"] {
        assert!(!stays(name), "{name}");
    }
    let harness = HELPERS.to_string()
        + r##"
local function MakeAll(When)
	local Root = Make("Folder", When, Storage)
	for _, Class in { "Folder", "AudioSearchParams", "ExperienceInviteOptions", "DataStoreOptions" } do
		Make("Folder", "In", Make(Class, Class, Root))
	end
	game:GetService("PathfindingService"):CreatePath().Parent = Root
	Make("Folder", When, game:GetService("LocalizationService"))
	-- (what left a Camera is listed last: it came into the containers then)
	local Listed = Make("Folder", "Listed", Root)
	local Taken = Make("Folder", "Taken", MakeCamera("Source", Root))
	Make("Folder", "First", Listed)
	Make("Folder", "Second", Listed)
	Taken.Parent = Listed
end
return {
	Server = function(Context)
		MakeAll("Joined")
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		MakeAll("Later")
	end,
	Client = function(Context)
		task.wait(0.4)
		for _, When in { "Joined", "Later" } do
			local Root = Storage[When]
			local Names = {}
			for _, Child in Root.Listed:GetChildren() do
				table.insert(Names, Child.Name)
			end
			print(Tree(Root), game:GetService("LocalizationService"):FindFirstChild(When) ~= nil, table.concat(Names, " "))
		end
		print("@done")
	end,
}
"##;
    let summary = run_pair("tagged-stays", &harness, None, &[]);
    assert_lines(&summary, &["client print: Joined{Folder{In},Listed{First,Second,Taken}} true First Second Taken", "client print: Later{Folder{In},Listed{First,Second,Taken}} true First Second Taken"]);
}

/// A property naming what the client lacks reads nil there and takes the copy as that arrives, its Changed after the copy's
/// ChildAdded and before the server's next event, whether it was named before the join or after it, in a Camera or in ServerStorage;
/// not once the server has written another value, nor over the client's own (camera_moves.luau)
#[test]
fn a_value_takes_what_it_names_when_that_arrives() {
    let harness = HELPERS.to_string()
        + r##"
local NAMES = { "Early", "Late", "Stored", "Dropped", "Mine" }
return {
	Server = function(Context)
		local Remote = Make("RemoteEvent", "Remote", Storage)
		local Root = Make("Folder", "Root", workspace)
		local Camera = Make("Camera", "Cam", Root)
		local Parts, Points = {}, {}
		for _, Name in NAMES do
			Parts[Name] = Make("Part", Name, if Name == "Stored" then game:GetService("ServerStorage") else Camera)
			Points[Name] = Make("ObjectValue", "To" .. Name, Root)
		end
		Points.Early.Value = Parts.Early
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		for _, Name in { "Late", "Stored", "Dropped", "Mine" } do
			Points[Name].Value = Parts[Name]
		end
		Remote.OnServerEvent:Wait()
		Points.Dropped.Value = nil
		task.wait(0.1)
		for _, Name in NAMES do
			Parts[Name].Parent = Root
			Remote:FireClient(Context.Player, Name)
		end
	end,
	Client = function(Context)
		local Root, Remote = workspace:WaitForChild("Root"), Storage:WaitForChild("Remote")
		task.wait(0.3)
		local Log = {}
		Root.ToMine.Value = Remote
		for _, Name in NAMES do
			local Value = Root["To" .. Name]
			print("before", Name, Value.Value)
			Value.Changed:Connect(function(Now)
				table.insert(Log, "changed " .. Name)
			end)
		end
		Root.ChildAdded:Connect(function(Child)
			table.insert(Log, "added " .. Child.Name)
		end)
		Remote.OnClientEvent:Connect(function(Name)
			table.insert(Log, "event " .. Name)
		end)
		task.wait()
		table.clear(Log)
		Remote:FireServer()
		task.wait(0.4)
		print(table.concat(Log, ", "))
		print("after", Root.ToEarly.Value == Root.Early, Root.ToLate.Value == Root.Late, Root.ToStored.Value == Root.Stored, Root.ToDropped.Value, Root.ToMine.Value)
		print("@done")
	end,
}
"##;
    for (split, by_copy) in [(false, false), (true, false), (true, true)] {
        let _path = join_path(split, by_copy);
        let summary = run_pair("values-resolve", &harness, None, &[]);
        assert_lines(
            &summary,
            &[
                "client print: before Early nil",
                "client print: before Late nil",
                "client print: before Stored nil",
                "client print: before Dropped nil",
                "client print: before Mine Remote",
                "client print: added Early, changed Early, event Early, added Late, changed Late, event Late, added Stored, changed Stored, event Stored, added Dropped, event Dropped, added Mine, event Mine",
                "client print: after true true true nil Remote",
            ],
        );
    }
}

/// The destroy of a Camera in the containers destroys the client's copies of what is in it, the frame it went in too; a destroy of
/// what is in the Camera, or of the Camera out in ServerStorage, reaches no client (camera_moves.luau)
#[test]
fn a_cameras_destroy_takes_the_copies_of_what_is_in_it() {
    let harness = HELPERS.to_string()
        + r##"
local NAMES = { "Below", "Quick", "Direct", "Gone" }
return {
	Server = function(Context)
		local Go = Make("RemoteEvent", "Go", Storage)
		local Root = Make("Folder", "Root", workspace)
		local Parts, Cameras = {}, {}
		for _, Name in NAMES do
			Parts[Name] = Make("Part", Name, Root)
			Make("Folder", "Child", Parts[Name])
			Cameras[Name] = Make("Camera", Name .. "Cam", Root)
		end
		Go.OnServerEvent:Wait()
		for _, Name in { "Below", "Direct", "Gone" } do
			Parts[Name].Parent = Cameras[Name]
		end
		task.wait(0.1)
		Cameras.Gone.Parent = game:GetService("ServerStorage")
		task.wait(0.1)
		Cameras.Below:Destroy()
		Parts.Quick.Parent = Cameras.Quick
		Cameras.Quick:Destroy()
		Parts.Direct:Destroy()
		Cameras.Gone:Destroy()
	end,
	Client = function(Context)
		local Root, Go = workspace:WaitForChild("Root"), Storage:WaitForChild("Go")
		local Logs, Parts = {}, {}
		for _, Name in NAMES do
			local Part, Log = Root:WaitForChild(Name), {}
			Parts[Name], Logs[Name] = Part, Log
			Part.AncestryChanged:Connect(function(Changed, Parent)
				if Changed == Part then
					table.insert(Log, if Parent then Parent.Name else "out")
				end
			end)
			Part.Destroying:Connect(function()
				table.insert(Log, "destroying")
			end)
		end
		Go:FireServer()
		task.wait(0.5)
		for _, Name in NAMES do
			print(Name, Parts[Name].Parent, #Parts[Name]:GetChildren(), table.concat(Logs[Name], " "))
		end
		print("@done")
	end,
}
"##;
    for (split, by_copy) in [(false, false), (true, false)] {
        let _path = join_path(split, by_copy);
        let summary = run_pair("camera-destroyed", &harness, None, &[]);
        assert_lines(&summary, &["client print: Below nil 0 out destroying", "client print: Quick nil 0 out destroying", "client print: Direct nil 1 out", "client print: Gone nil 1 out"]);
    }
}
