//! A loopback session of several clients (src/loopback, a `--client-profile` roster): each roster entry a real client of its
//! own linked to the one server. Each test runs a harness through `record::run` as `r-engine run --run-context loopback` does.

#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::services::query::ClassFilterInWorld as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::path::Path;

use crate::{
    launch::Host,
    loopback_tests::{has, run_pair, scratch, studio_project},
    record::run,
};

/// The output lines of a summary as `side[userId] kind: message`
fn lines(summary: &serde_json::Value) -> Vec<String> {
    summary["output"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| {
            let user = line["userId"].as_i64().map_or(String::new(), |id| format!("[{id}]"));
            format!("{}{user} {}: {}", line["side"].as_str().unwrap_or("-"), line["kind"].as_str().unwrap_or("?"), line["message"].as_str().unwrap_or(""))
        })
        .collect()
}

/// Both animation getters reject the numeric scheme in the Studio test server paired with
/// a client, before the first yield (api_provider_messages and api_provider_id_forms).
#[test]
fn paired_studio_server_rejects_animation_provider_ids_before_fetching() {
    let dir = scratch("server-animation-scheme");
    let file = dir.join("warm.luau");
    let roots = dir.join("empty");
    let cache = crate::state_dir(&dir).join("animations");
    assert!(cache.starts_with(&dir), "test must use a private cache");
    std::fs::create_dir_all(&roots).unwrap();
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::write(cache.join("737771.rbxm"), attack_clip()).unwrap();
    std::fs::write(
        &file,
        r##"
return {
    Server = function()
        local K = game:GetService("KeyframeSequenceProvider")
        local A = game:GetService("AnimationClipProvider")
        local CP = game:GetService("ContentProvider")
        local function check(uri, id)
            local name = if id == "" then "<error:  missing assetid>" else "rbxassetid://" .. id
            local expected = "Invalid animation id '" .. name .. "': Unrecognized scheme"
            local before = CP:GetAssetFetchStatus(uri)
            local function call(method, provider)
                local ok, message = pcall(method, provider, uri)
                assert(not ok and message == expected, tostring(message))
            end
            table.sort({ 2, 1 }, function(a, b)
                call(K.GetKeyframeSequenceAsync, K)
                call(A.GetAnimationClipAsync, A)
                return a < b
            end)
            assert(CP:GetAssetFetchStatus(uri) == before)
        end
        check("rbxassetid://1", "1")
        check("rbxassetid://0", "0")
        check("rbxassetid://007?version=1", "007")
        check("https://www.roblox.com/asset/?id=0065", "0065")
        check("rbxassetid://", "")
        check("rbxassetid://737771", "737771")
        local url = "http://www.roblox.com/asset/?id=737771"
        assert(K:GetKeyframeSequenceAsync(url):IsA("KeyframeSequence"))
        assert(A:GetAnimationClipAsync(url):IsA("KeyframeSequence"))
        check("rbxassetid://737771", "737771")
        check("https://www.roblox.com/asset/?id=737771", "737771")
        print("providers refused numeric ids")
    end,
    Client = function() end,
}
"##,
    ).unwrap();
    let words = [
        "--harness", &file.to_string_lossy(), "--roots", &roots.to_string_lossy(),
        "--run-context", "loopback", "--studio", "true", "--offline", "--seconds", "2",
    ].map(str::to_string);
    let args = run::parse(&words, false).unwrap();
    let summary = run::run_only(&args, &Host { repo: dir.to_path_buf(), ..Host::default() }).unwrap();
    let output = lines(&summary);
    assert!(has(&output, "server print: providers refused numeric ids"), "{output:#?}");
}

/// https://create.roblox.com/docs/workspace/streaming: a named player sees a PersistentPerPlayer
/// model as Persistent, so its atomic ancestor must come along for that player only.
#[test]
fn an_atomic_group_follows_its_nested_models_persistent_player() {
    let place = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests/data/stream-out.rbxlx");
    let summary = run_pair(
        "nested-persistence",
        r##"
local Players = game:GetService("Players")
return {
    Server = function(Context)
        local Group = Instance.new("Model")
        Group.Name, Group.ModelStreamingMode = "Group", Enum.ModelStreamingMode.Atomic
        local Inner = Instance.new("Model")
        Inner.Name, Inner.ModelStreamingMode = "Inner", Enum.ModelStreamingMode.PersistentPerPlayer
        Inner.Parent = Group
        for _, Parent in {Group, Inner} do
            local P = Instance.new("Part")
            P.Anchored, P.Position, P.Parent = true, Vector3.new(5000, 0, 0), Parent
        end
        Inner:AddPersistentPlayer(Context.Player)
        Group.Parent = workspace
        local Home = Instance.new("Part")
        Home.Name, Home.Anchored, Home.Parent = "Home", true, workspace
        Players.PlayerAdded:Connect(function(Player)
            Player.ReplicationFocus = Home
        end)
        Players.PlayerAdded:Wait()
        task.wait(0.3)
        Inner:RemovePersistentPlayer(Context.Player)
        Inner:AddPersistentPlayer(Players:GetPlayerByUserId(93))
    end,
    Client = function()
        local function Check(Owner)
            local Group = workspace:FindFirstChild("Group")
            if Players.LocalPlayer.UserId == Owner then
                assert(Group and Group.Part and Group.Inner.Part, "whole atomic group for its player")
            else
                assert(not Group, "no persistence for another player")
            end
        end
        Check(41)
        task.wait(0.15)
        assert(workspace.Home)
        Check(41)
        task.wait(0.4)
        Check(93)
        print("passed")
    end,
}
"##,
        None,
        &["--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#, "--streaming", "128", "--snapshot", &place.to_string_lossy()],
    );
    let output = lines(&summary);
    for who in [41, 93] {
        assert!(has(&output, &format!("client[{who}] print: passed")), "{output:#?}");
    }
}

/// Adding a second focus to one player must leave the other player's view alone. The streamed
/// copy loses its parent on removal and returns with the same identity and current attributes.
#[test]
fn workspace_streaming_tracks_additional_foci_per_player() {
    let place = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests/data/stream-out.rbxlx");
    let summary = run_pair(
        "stream-out",
        r##"
local Players = game:GetService("Players")
local function Part(Name, X)
    local P = Instance.new("Part")
    P.Name, P.Anchored, P.Position = Name, true, Vector3.new(X, 0, 0)
    P.Parent = workspace
    return P
end
return {
    Server = function(Context)
        local Home, Extra = Part("Home", 0), Part("Extra", 5000)
        Players.PlayerAdded:Connect(function(Player)
            Player.ReplicationFocus = Home
        end)
        game:GetService("Players").PlayerAdded:Wait()
        task.wait(0.2)
        Context.Player:AddReplicationFocus(Extra)
        task.wait(0.2)
        Context.Player:RemoveReplicationFocus(Extra)
        task.wait(0.1)
        Extra:SetAttribute("Step", 2)
        task.wait(0.1)
        Context.Player:AddReplicationFocus(Extra)
    end,
    Client = function()
        local First = Players.LocalPlayer.UserId == 41
        task.wait(0.1)
        assert(workspace.Home and not workspace:FindFirstChild("Extra"), "initial view")
        task.wait(0.2)
        local Copy = workspace:FindFirstChild("Extra")
        assert((Copy ~= nil) == First, "extra focus")
        task.wait(0.2)
        assert(not workspace:FindFirstChild("Extra") and (not Copy or not Copy.Parent), "stream out")
        task.wait(0.3)
        if First then
            assert(Copy == workspace.Extra and Copy:GetAttribute("Step") == 2, "stream back in")
        else
            assert(not workspace:FindFirstChild("Extra"), "other player")
        end
        print("passed")
    end,
}
"##,
        None,
        &["--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#, "--streaming", "128", "--snapshot", &place.to_string_lossy()],
    );
    let output = lines(&summary);
    for who in [41, 93] {
        assert!(has(&output, &format!("client[{who}] print: passed")), "{output:#?}");
    }
}

/// A client starts at the server's game time after its lead, or at zero on a held or later join.
/// Only the steps crossed since then belong to its bindings, including on a partial first step.
#[test]
fn step_bindings_start_at_each_clients_join() {
    let source = r##"
local Run = game:GetService("RunService")
local function Check(Context, Start)
	assert(math.abs(time() - Start) < 1e-6, "join clock " .. time())
	local First = math.floor(Start * 60 + 1e-6)
	local Simulation, Animation, Slow = 0, 0, 0
	Run:BindToSimulation(function() Simulation += 1 end)
	Run:BindToAnimation(function() Animation += 1 end)
	Run:BindToSimulation(function() Slow += 1 end, Enum.StepFrequency.Hz30)
	for Frame = 1, 16 do
		Run.Heartbeat:Wait()
		local End = math.floor((Start + Frame / Context.Fps) * 60 + 1e-6)
		assert(Simulation == End - First and Animation == End - First,
			("frame %d expected %d, simulation %d animation %d"):format(Frame, End - First, Simulation, Animation))
		assert(Slow == math.ceil(End / 2) - math.ceil(First / 2), "30 Hz phase")
	end
	print("steps checked")
end
return {
	Server = function(Context)
		--JOIN--
		Check(Context, 0)
	end,
	Client = function(Context)
		local Late = game:GetService("Players").LocalPlayer.UserId == 3
		Check(Context, if Late then 0 else --LEAD-- / Context.Fps)
	end,
}
"##;
    let roster = r#"[{"identity":{"userId":1}},{"identity":{"userId":2}},{"identity":{"userId":3},"joinAt":0.3}]"#;
    for fps in ["30", "60", "240"] {
        for (join, lead) in [("", crate::loopback::JOIN_LEAD_FRAMES), ("Context.HoldJoin() Context.Join()", 0)] {
            let harness = source.replace("--JOIN--", join).replace("--LEAD--", &lead.to_string());
            let summary = run_pair("join-steps", &harness, None, &["--client-profile", roster, "--fps", fps, "--seconds", "1"]);
            let output = lines(&summary);
            for side in ["server", "client[1]", "client[2]", "client[3]"] {
                assert!(has(&output, &format!("{side} print: steps checked")), "{fps} fps, lead {lead}, {side}: {output:?}");
            }
        }
    }
}

/// Each roster entry is a client of its own: the server's harness runs once and each client's once; each client's player is its
/// entry's (its user id, an unset one the lowest free, an unset name `Player<n>`); each client's lines carry its user id, and the
/// summary lists each client's counts in roster order
#[test]
fn a_roster_starts_a_client_for_each_entry() {
    let summary = run_pair(
        "roster",
        r##"
local Players = game:GetService("Players")
return {
	Server = function(Context)
		print("server starts", Context.Player.UserId)
		Players.PlayerAdded:Wait()
		task.wait()
		local Ids = {}
		for _, Player in Players:GetPlayers() do
			table.insert(Ids, Player.Name .. "=" .. Player.UserId)
		end
		print("players", table.concat(Ids, " "))
	end,
	Client = function(Context)
		local Me = Players.LocalPlayer
		print("client", Me.Name, Me.UserId, #Players:GetPlayers(), Context.Side)
		task.wait(0.1)
		if Me.UserId == 41 then
			print("@done")
		end
	end,
}
"##,
        None,
        &["--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93,"name":"Bea"}},{}]"#],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "server print: server starts 41"), "{lines:?}");
    assert!(has(&lines, "server print: players Player=41 Bea=93 Player3=1"), "{lines:?}");
    assert!(has(&lines, "client[41] print: client Player 41 3 client"), "{lines:?}");
    assert!(has(&lines, "client[93] print: client Bea 93 3 client"), "{lines:?}");
    assert!(has(&lines, "client[1] print: client Player3 1 3 client"), "{lines:?}");
    assert_eq!(lines.iter().filter(|line| line.starts_with("server print: server starts")).count(), 1, "{lines:?}");
    let clients = summary["loopback"]["clients"].as_array().unwrap();
    let ids: Vec<i64> = clients.iter().map(|client| client["userId"].as_i64().unwrap()).collect();
    assert_eq!(ids, [41, 93, 1]);
    // (together, after the server's frames alone)
    assert!(clients.iter().all(|client| client["joinedAt"] == crate::loopback::JOIN_LEAD_FRAMES), "{clients:?}");
    let created: u64 = clients.iter().map(|client| client["replicated"]["created"].as_u64().unwrap()).sum();
    assert_eq!(summary["loopback"]["replicated"]["created"].as_u64(), Some(created));
}

/// In a session of several clients a client's Kick of its own player cuts off that client alone, the first of the roster or
/// another: the others hear the server and reach it as before and see the kicked player leave; the kicked one goes on seeing them all.
/// Kicking another player raises and does nothing (measured: tools/parity/probes/loopback/client_kick.luau).
#[test]
fn a_client_kicking_itself_leaves_the_other_clients_connected() {
    for kicked in [1, 2] {
        let harness = r##"
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function(Context)
		local Talk = Instance.new("RemoteEvent")
		Talk.Name = "Talk"
		Talk.OnServerEvent:Connect(function(Player, Label) print("heard", Player.UserId, Label) end)
		Players.PlayerRemoving:Connect(function(Player) print("removing", Player.UserId, #Players:GetPlayers()) end)
		Talk.Parent = Storage
		task.wait(1)
		Talk:FireAllClients()
	end,
	Client = function(Context)
		local Me = Players.LocalPlayer
		local Talk = Storage:WaitForChild("Talk")
		local Heard, Seen = 0, {}
		Talk.OnClientEvent:Connect(function() Heard += 1 end)
		Players.PlayerRemoving:Connect(function(Player) table.insert(Seen, Player.UserId) end)
		task.wait(0.2)
		if Me.UserId == KICKED then
			for _, Player in Players:GetPlayers() do
				if Player ~= Me then print("other", pcall(Player.Kick, Player, "out")) break end
			end
			task.wait(0.2)
			print("before", #Players:GetPlayers(), #Seen)
			Me:Kick("bye")
		end
		task.wait(1.2)
		Talk:FireServer("end")
		print("end", Heard, #Players:GetPlayers(), table.concat(Seen, " "))
		task.wait(0.2)
		if Me.UserId == 3 then print("@done") end
	end,
}
"##
        .replace("KICKED", &kicked.to_string());
        let summary = run_pair("own-kick-roster", &harness, None, &["--client-profile", r#"[{"identity":{"userId":1}},{"identity":{"userId":2}},{"identity":{"userId":3}}]"#]);
        let lines = lines(&summary);
        let staying: Vec<i32> = [1, 2, 3].into_iter().filter(|&id| id != kicked).collect();
        let mut wanted = vec![
            format!("client[{kicked}] print: other false Cannot kick a non-local Player from a LocalScript"),
            format!("client[{kicked}] print: before 3 0"),
            format!("client[{kicked}] print: end 0 3 "),
            format!("server print: removing {kicked} 2"),
        ];
        for id in staying {
            wanted.push(format!("client[{id}] print: end 1 2 {kicked}"));
            wanted.push(format!("server print: heard {id} end"));
        }
        for wanted in wanted {
            assert!(has(&lines, &wanted), "{wanted}: {lines:#?}");
        }
        assert!(!has(&lines, &format!("server print: heard {kicked} end")), "{lines:#?}");
        assert_eq!(lines.iter().filter(|line| line.contains("removing")).count(), 1, "{lines:#?}");
    }
}

/// A roster of one is a run of one client: its lines and summary keep their shape
#[test]
fn a_roster_of_one_keeps_a_lone_clients_shape() {
    let summary = run_pair(
        "roster-one",
        "return { Client = function() print('one', game:GetService('Players').LocalPlayer.UserId) print('@done') end }",
        None,
        &["--client-profile", r#"[{"identity":{"userId":7}}]"#],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "client print: one 7"), "{lines:?}");
    assert!(summary["loopback"].get("clients").is_none(), "{summary}");
}

/// What a roster cannot be is refused before anything boots, naming the entry and the field
#[test]
fn roster_mistakes_are_refused_before_the_run() {
    let refused = |extra: &[&str], record: bool| -> String {
        let mut words: Vec<String> = ["--harness", "x.luau", "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
        if record {
            words.extend(["--out".to_string(), "out".to_string()]);
        }
        words.extend(extra.iter().map(|s| s.to_string()));
        match run::parse(&words, record) {
            Err(error) => error,
            Ok(args) => match crate::launch::prepare(&args.engine, Path::new(".")) {
                Err(error) => error,
                Ok(_) => String::from("accepted"),
            },
        }
    };
    let error = refused(&["--client-profile", r#"[{"identity":{"userId":5}},{"identity":{"userId":5}}]"#], false);
    assert!(error.contains("roster entries 1 and 2 are both user 5"), "{error}");
    let error = refused(&["--client-profile", "[]"], false);
    assert!(error.contains("roster lists one client profile or more"), "{error}");
    let error = refused(&["--client-profile", "[{}]", "--client-profile", "[{}]"], false);
    assert!(error.contains("a second roster"), "{error}");
    let error = refused(&["--client-profile", r#"[{},{"data":{}}]"#], false);
    assert!(error.contains("roster entry 2: data is the server's"), "{error}");
    let error = refused(&["--client-profile", r#"[{},{"identity":{"userId":1.5}}]"#], false);
    assert!(error.contains("roster entry 2: identity.userId"), "{error}");
    // (a join time is a number of seconds, 0 or more; the run's own player, the first entry, joins at the start)
    let error = refused(&["--client-profile", r#"[{},{"joinAt":-1}]"#], false);
    assert!(error.contains("roster entry 2: joinAt: expected 0 or more, got -1"), "{error}");
    let error = refused(&["--client-profile", r#"[{},{"joinAt":"soon"}]"#], false);
    assert!(error.contains("roster entry 2: joinAt: expected a number, got \"soon\""), "{error}");
    let error = refused(&["--client-profile", r#"[{"joinAt":2},{}]"#], false);
    assert!(error.contains("roster entry 1: joinAt 2: the first entry is the run's own player"), "{error}");
    assert_eq!(refused(&["--client-profile", r#"[{"joinAt":0},{"joinAt":1.5},{"joinAt":null}]"#], false), "accepted");
    let words: Vec<String> = ["--harness", "x.luau", "--client-profile", "[{},{}]"].iter().map(|s| s.to_string()).collect();
    let args = run::parse(&words, false).unwrap();
    let error = crate::launch::prepare(&args.engine, Path::new(".")).map(|_| ()).unwrap_err();
    assert!(error.contains("pass --run-context loopback"), "{error}");
    let error = refused(&["--record-side", "client:x"], true);
    assert!(error.contains("--record-side client:<userId>"), "{error}");
    let error = refused(&["--record-side", "client:7"], false);
    assert!(error.contains("a loopback recording's"), "{error}");
    // (a profile's own layers still split around a roster's brackets and semicolons)
    let parts = crate::client_profile::split_spec(r#"phone;[{"identity":{"name":"a;b"}},{}];{"device":{"kind":"touch"}}"#);
    assert_eq!(parts, ["phone", r#"[{"identity":{"name":"a;b"}},{}]"#, r#"{"device":{"kind":"touch"}}"#]);
}

/// One client fires, the server acts, another hears it: FireClient reaches the client of its player alone, FireAllClients each
/// client; calls each client makes at once (each numbering its own from the same start) come back to their callers; the server's
/// calls to each client come back from that client
#[test]
fn one_client_fires_and_another_hears() {
    let summary = run_pair(
        "relay",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local Players = game:GetService("Players")
return {
	Server = function(Context)
		local Relay = Instance.new("RemoteEvent")
		Relay.Name = "Relay"
		Relay.Parent = Storage
		local Ask = Instance.new("RemoteFunction")
		Ask.Name = "Ask"
		Ask.Parent = Storage
		Relay.OnServerEvent:Connect(function(Player, To)
			local Target = Players:GetPlayerByUserId(To)
			Relay:FireClient(Target, "from", Player)
			Relay:FireAllClients("all", Player.UserId)
		end)
		Ask.OnServerInvoke = function(Player, Delay)
			task.wait(Delay)
			return Player.UserId * 10
		end
		task.wait(0.5)
		for _, Player in Players:GetPlayers() do
			task.spawn(function()
				print("InvokeClient", Player.UserId, Ask:InvokeClient(Player))
			end)
		end
	end,
	Client = function(Context)
		local Me = Players.LocalPlayer.UserId
		local Relay = Storage:WaitForChild("Relay")
		local Ask = Storage:WaitForChild("Ask")
		Ask.OnClientInvoke = function()
			return Me + 1000
		end
		local Heard = {}
		Relay.OnClientEvent:Connect(function(Kind, Value)
			table.insert(Heard, Kind .. " " .. (if typeof(Value) == "Instance" then Value.Name .. "#" .. Value.UserId else tostring(Value)))
		end)
		if Me == 1 then
			Relay:FireServer(2)
		end
		local Answers = {}
		task.spawn(function()
			table.insert(Answers, "slow " .. Ask:InvokeServer(0.2))
		end)
		table.insert(Answers, "fast " .. Ask:InvokeServer(0.05))
		task.wait(1)
		print("heard", table.concat(Heard, "; "), "answers", table.concat(Answers, "; "))
		if Me == 1 then
			task.wait(0.1)
			print("@done")
		end
	end,
}
"##,
        None,
        &["--client-profile", r#"[{"identity":{"userId":1,"name":"A"}},{"identity":{"userId":2,"name":"B"}},{"identity":{"userId":3,"name":"C"}}]"#],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "client[1] print: heard all 1 answers fast 10; slow 10"), "{lines:?}");
    assert!(has(&lines, "client[2] print: heard from A#1; all 1 answers fast 20; slow 20"), "{lines:?}");
    assert!(has(&lines, "client[3] print: heard all 1 answers fast 30; slow 30"), "{lines:?}");
    for user in 1..=3 {
        assert!(has(&lines, &format!("server print: InvokeClient {user} {}", user + 1000)), "{lines:?}");
    }
}

/// Another player's PlayerGui is out of a client's view (measured, clients_private.luau): a client has no copy of it; what the
/// server moves in leaves the client's DataModel as for a move out of the containers, misses what changes there and comes back
/// as the same instance holding the server's values and attributes; one made there arrives new when it comes out
#[test]
fn another_players_gui_is_out_of_a_clients_view() {
    let summary = run_pair(
        "private",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local Players = game:GetService("Players")
return {
	Server = function(Context)
		game:GetService("Players").PlayerAdded:Wait()
		task.wait()
		local One = Players:GetPlayerByUserId(1)
		local Marker = Instance.new("Folder")
		Marker.Name = "Marker"
		Marker.Parent = One.PlayerGui
		local Pack = Instance.new("Folder")
		Pack.Name = "Pack"
		Pack.Parent = One.Backpack
		local Roamer = Instance.new("StringValue")
		Roamer.Name = "Roamer"
		Roamer.Value = "start"
		Roamer.Parent = Storage
		task.wait(0.3)
		Roamer.Parent = One.PlayerGui
		task.wait(0.1)
		Roamer.Value = "written"
		Roamer:SetAttribute("Step", 1)
		task.wait(0.1)
		Roamer.Parent = Storage
		task.wait(0.1)
		local Made = Instance.new("Folder")
		Made.Name = "Made"
		Made.Parent = One.PlayerGui
		task.wait(0.1)
		Made.Parent = Storage
	end,
	Client = function(Context)
		local Me = Players.LocalPlayer.UserId
		local Held = Storage:WaitForChild("Roamer")
		Held:SetAttribute("Seen", true)
		local One = Players:GetPlayerByUserId(1)
		local Names = {}
		for _, Child in One:GetChildren() do
			table.insert(Names, Child.Name)
		end
		table.sort(Names)
		print("player1 has", table.concat(Names, ","), "pack", One:WaitForChild("Backpack"):FindFirstChild("Pack") ~= nil)
		local Log = {}
		Held.Changed:Connect(function(Value)
			table.insert(Log, "value " .. tostring(Value))
		end)
		Held.AncestryChanged:Connect(function(_, Parent)
			table.insert(Log, "ancestry " .. tostring(Parent and Parent.Name))
		end)
		task.wait(0.35)
		print("in gui", tostring(Held.Parent and Held.Parent.Name))
		task.wait(0.2)
		print("back", Storage:FindFirstChild("Roamer") == Held, Held.Value, Held:GetAttribute("Step"), Held:GetAttribute("Seen"), table.concat(Log, ","))
		task.wait(0.3)
		print("made", Storage:FindFirstChild("Made") ~= nil)
		if Me == 2 then
			print("@done")
		end
	end,
}
"##,
        None,
        &["--client-profile", r#"[{"identity":{"userId":1}},{"identity":{"userId":2}}]"#],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "client[1] print: player1 has Backpack,PlayerGui,PlayerScripts,StarterGear pack true"), "{lines:?}");
    assert!(has(&lines, "client[2] print: player1 has Backpack,StarterGear pack true"), "{lines:?}");
    assert!(has(&lines, "client[1] print: in gui PlayerGui"), "{lines:?}");
    assert!(has(&lines, "client[2] print: in gui nil"), "{lines:?}");
    assert!(has(&lines, "client[1] print: back true written 1 true ancestry PlayerGui,value written,ancestry ReplicatedStorage"), "{lines:?}");
    assert!(has(&lines, "client[2] print: back true written 1 nil ancestry nil,value written,ancestry ReplicatedStorage"), "{lines:?}");
    assert!(has(&lines, "client[1] print: made true") && has(&lines, "client[2] print: made true"), "{lines:?}");
}

/// The PlayerGui of a player a harness lets in with no client of its own (Context.Join(profile)), before the join or after it, is
/// out of every client's view as another client's player's is: a lone client's as a roster's
#[test]
fn a_player_with_no_client_keeps_its_gui_from_every_client() {
    let harness = r##"
local Storage = game:GetService("ReplicatedStorage")
local Players = game:GetService("Players")
local function Mark(Name, Parent)
	local Folder = Instance.new("Folder")
	Folder.Name = Name
	Folder.Parent = Parent
	return Folder
end
return {
	Server = function(Context)
		local Early = Context.Join({ identity = { userId = 7 } })
		Mark("EarlyMarker", Early.PlayerGui)
		local Roamer = Instance.new("StringValue")
		Roamer.Name = "Roamer"
		Roamer.Value = "start"
		Roamer.Parent = Storage
		game:GetService("Players").PlayerAdded:Wait()
		task.wait()
		local Late = Context.Join({ identity = { userId = 8 } })
		Mark("LateMarker", Late.PlayerGui)
		task.wait(0.3)
		Roamer.Parent = Late.PlayerGui
		task.wait(0.1)
		Roamer.Value = "written"
		Mark("Inside", Late.PlayerGui)
		task.wait(0.1)
		Roamer.Parent = Storage
		task.wait(0.1)
		local Made = Mark("Made", Late.PlayerGui)
		Mark("Below", Made)
		task.wait(0.1)
		Made.Parent = Storage
	end,
	Client = function(Context)
		local Held = Storage:WaitForChild("Roamer")
		while not Players:GetPlayerByUserId(8) do
			task.wait()
		end
		for _, Id in { 7, 8 } do
			local Names = {}
			for _, Child in Players:GetPlayerByUserId(Id):GetChildren() do
				table.insert(Names, Child.Name)
			end
			table.sort(Names)
			print("player" .. Id .. " has", table.concat(Names, ","))
		end
		local Log = {}
		Held.Changed:Connect(function(Value)
			table.insert(Log, "value " .. tostring(Value))
		end)
		Held.AncestryChanged:Connect(function(_, Parent)
			table.insert(Log, "ancestry " .. tostring(Parent and Parent.Name))
		end)
		task.wait(0.35)
		print("in gui", tostring(Held.Parent and Held.Parent.Name))
		task.wait(0.2)
		print("back", Storage:FindFirstChild("Roamer") == Held, Held.Value, table.concat(Log, ","))
		task.wait(0.3)
		local Made = Storage:FindFirstChild("Made")
		print("made", Made ~= nil, Made ~= nil and Made:FindFirstChild("Below") ~= nil, game:FindFirstChild("Inside", true) == nil)
		if Players.LocalPlayer.UserId == Context.Last then
			print("@done")
		end
	end,
}
"##;
    for (roster, users) in [(None, &[1][..]), (Some(r#"[{"identity":{"userId":1}},{"identity":{"userId":2}}]"#), &[1, 2][..])] {
        let last = users[users.len() - 1].to_string();
        let mut extra = vec!["--context", &*format!(r#"{{"Last":{last}}}"#)].into_iter().map(str::to_string).collect::<Vec<_>>();
        if let Some(roster) = roster {
            extra.extend(["--client-profile".to_string(), roster.to_string()]);
        }
        let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
        let summary = run_pair("no-client-gui", harness, None, &extra);
        let lines = lines(&summary);
        for &user in users {
            let side = if roster.is_some() { format!("client[{user}]") } else { "client".to_string() };
            for wanted in [
                "player7 has Backpack,StarterGear",
                "player8 has Backpack,StarterGear",
                "in gui nil",
                "back true written ancestry nil,value written,ancestry ReplicatedStorage",
                "made true true true",
            ] {
                assert!(has(&lines, &format!("{side} print: {wanted}")), "{side} {wanted}: {lines:?}");
            }
        }
    }
}

/// A client its harness lets go (Context.Leave(player)) steps no more and the server's calls waiting on it raise; the others go
/// on, their calls answered and the server's events reaching them
#[test]
fn a_client_that_leaves_lets_the_others_go_on() {
    let summary = run_pair(
        "leave",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local Players = game:GetService("Players")
return {
	Server = function(Context)
		local Ask = Instance.new("RemoteFunction")
		Ask.Name = "Ask"
		Ask.Parent = Storage
		local Talk = Instance.new("RemoteEvent")
		Talk.Name = "Talk"
		Talk.Parent = Storage
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		for _, User in { 1, 2 } do
			task.spawn(function()
				print("InvokeClient", User, pcall(Ask.InvokeClient, Ask, Players:GetPlayerByUserId(User)))
			end)
		end
		task.wait(0.05)
		Context.Leave(Players:GetPlayerByUserId(2))
		task.wait(0.5)
		print("players", #Players:GetPlayers())
		Talk:FireAllClients("after")
	end,
	Client = function(Context)
		local Me = Players.LocalPlayer.UserId
		local Ask = Storage:WaitForChild("Ask")
		Storage:WaitForChild("Talk").OnClientEvent:Connect(function(Label)
			print("heard", Label)
		end)
		Ask.OnClientInvoke = function()
			task.wait(if Me == 2 then 5 else 0.2)
			return "answer" .. Me
		end
		task.wait(1)
		print("still here", Me)
		if Me == 1 then
			print("@done")
		end
	end,
}
"##,
        None,
        &["--client-profile", r#"[{"identity":{"userId":1,"name":"One"}},{"identity":{"userId":2,"name":"Two"}}]"#],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "server print: InvokeClient 2 false Player Two disconnected during remote call to ReplicatedStorage.Ask"), "{lines:?}");
    assert!(has(&lines, "server print: InvokeClient 1 true answer1"), "{lines:?}");
    assert!(has(&lines, "server print: players 1"), "{lines:?}");
    assert!(has(&lines, "client[1] print: heard after") && has(&lines, "client[1] print: still here 1"), "{lines:?}");
    assert!(!has(&lines, "client[2] print: still here 2") && !has(&lines, "client[2] print: heard after"), "{lines:?}");
}

/// A held join holds the whole roster, Join() lets them all in at the frame's end, and a player a harness lets in with a profile
/// of its own never takes a client's user id, nor one it names (a waiting client's included)
#[test]
fn a_held_join_holds_the_roster_and_keeps_its_ids() {
    let summary = run_pair(
        "held",
        r##"
local Players = game:GetService("Players")
return {
	Server = function(Context)
		Context.HoldJoin()
		local Guest = Context.Join({ identity = { name = "Guest" } })
		print("guest", Guest.UserId)
		print("taken", pcall(Context.Join, { identity = { name = "Copy", userId = 2 } }))
		task.wait(0.1)
		print("before", #Players:GetPlayers())
		print("joined", Context.Join().UserId)
		task.wait()
		print("after", #Players:GetPlayers())
	end,
	Client = function(Context)
		print("client", Players.LocalPlayer.UserId, #Players:GetPlayers())
		task.wait(0.1)
		if Players.LocalPlayer.UserId == 1 then
			print("@done")
		end
	end,
}
"##,
        None,
        &["--client-profile", r#"[{"identity":{"userId":1}},{"identity":{"userId":2}}]"#],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "server print: guest 3"), "{lines:?}");
    assert!(lines.iter().any(|line| line.starts_with("server print: taken false") && line.contains("user 2 is a client of the run")), "{lines:?}");
    assert!(has(&lines, "server print: before 1") && has(&lines, "server print: joined 1") && has(&lines, "server print: after 3"), "{lines:?}");
    assert!(has(&lines, "client[1] print: client 1 3") && has(&lines, "client[2] print: client 2 3"), "{lines:?}");
    let clients = summary["loopback"]["clients"].as_array().unwrap();
    assert!(clients.iter().all(|client| client["joinedAt"].as_u64().is_some_and(|frame| frame > 0)), "{clients:?}");
}

/// `--record-side client:<userId>` records the world of the client whose player is that user, wherever it is in the roster;
/// events.json's client lines carry each client's user id
#[test]
fn record_side_names_a_client_by_its_user() {
    let dir = scratch("record");
    let harness = dir.join("Recorded.luau");
    std::fs::write(
        &harness,
        r##"
return {
	Client = function()
		local Me = game:GetService("Players").LocalPlayer.UserId
		local Own = Instance.new("Part")
		Own.Name = "Mine" .. Me
		Own.Parent = workspace
		print("made", Own.Name)
	end,
}
"##,
    )
    .unwrap();
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let record = |out: &Path, roster: &str| {
        let words: Vec<String> = [
            "--harness", &harness.to_string_lossy(), "--roots", &empty.to_string_lossy(), "--seconds", "0.2", "--run-context", "loopback", "--out", &out.to_string_lossy(),
            "--client-profile", roster, "--record-side", "client:93",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let args = run::parse(&words, true).unwrap();
        run::record(&args, &Host::default()).unwrap()
    };
    let has_name = |root: &Path, name: &str| {
        let bytes = std::fs::read(root.join("scene.rbxm")).unwrap();
        bytes.windows(name.len()).any(|window| window == name.as_bytes())
    };
    for (label, roster) in [("first", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#), ("second", r#"[{"identity":{"userId":93}},{"identity":{"userId":41}}]"#)] {
        let out = dir.join(label);
        let summary = record(&out, roster);
        assert!(has_name(&out, "Mine93") && !has_name(&out, "Mine41"), "{label}: the recording is client 93's world");
        let events = std::fs::read_to_string(out.join("events.json")).unwrap();
        assert!(events.contains("\"userId\": 41") && events.contains("\"userId\": 93"), "{events}");
        assert_eq!(summary["loopback"]["clients"].as_array().map(Vec::len), Some(2));
    }
    let words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &empty.to_string_lossy(), "--run-context", "loopback", "--out", &dir.join("none").to_string_lossy(), "--client-profile", "[{},{}]", "--record-side", "client:93"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let error = run::record(&run::parse(&words, true).unwrap(), &Host::default()).unwrap_err();
    assert!(error.contains("no client of the run is user 93"), "{error}");
}

/// At `--identity 4` each client's harness runs in its own client's Studio VM (lua/vms.rs), as the server's runs in the server's:
/// one module the server makes in ReplicatedStorage, required by the tooling and the game on the server and on two clients, is
/// six results, each VM's own, and `_G` is each VM's own
#[test]
fn each_client_has_a_studio_vm_of_its_own() {
    let summary = run_pair(
        "studio-vms",
        r##"
local RS = game:GetService("ReplicatedStorage")
return {
	Server = function(Context)
		_G.Mark = "server"
		local Module = Instance.new("ModuleScript")
		Module.Name = "Shared"
		Module.Source = "return {}"
		Module.Parent = RS
		require(Module).Marked = "server"
		local Game = Instance.new("Script")
		Game.Source = 'print("server game", _G.Mark, require(game:GetService("ReplicatedStorage").Shared).Marked)'
		Game.Parent = game:GetService("ServerScriptService")
		task.wait(0.5)
		print("server tool", _G.Mark, require(Module).Marked)
	end,
	Client = function(Context)
		local Me = game:GetService("Players").LocalPlayer.UserId
		_G.Mark = Me
		local Module = RS:WaitForChild("Shared")
		require(Module).Marked = Me
		local Game = Instance.new("LocalScript")
		Game.Source = 'print("client game", game:GetService("Players").LocalPlayer.UserId, _G.Mark, require(game:GetService("ReplicatedStorage").Shared).Marked)'
		Game.Parent = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
		task.wait(0.5)
		print("client tool", Me, _G.Mark, require(Module).Marked)
	end,
}
"##,
        None,
        &["--identity", "4", "--client-profile", r#"[{"identity":{"userId":1}},{"identity":{"userId":2}}]"#],
    );
    let mut lines: Vec<String> = lines(&summary).into_iter().filter(|line| line.contains(" print: ")).collect();
    lines.sort();
    assert_eq!(
        lines,
        [
            "client[1] print: client game 1 nil nil",
            "client[1] print: client tool 1 1 1",
            "client[2] print: client game 2 nil nil",
            "client[2] print: client tool 2 2 2",
            "server print: server game nil nil",
            "server print: server tool server server",
        ],
        "{lines:?}"
    );
}

/// Edge cases of per-client visibility and hidden tracking: a PlayerGui under ReplicatedStorage is shared (not private),
/// interleaved shared and private writes in one frame reach only their audiences, a hidden item moved into a shared container
/// arrives whole, re-entering after hiding updates properties and attributes cleanly, destroying Lacks/Stale hidden items leaves
/// no stray copies, and mixed reliable/unreliable/targeted remotes in the same frame arrive with intact table/buffer/string payloads.
#[test]
fn views_and_hidden_edge_cases() {
    let summary = run_pair(
        "views-hidden",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local Players = game:GetService("Players")
return {
	Server = function()
		-- A Folder named PlayerGui under ReplicatedStorage is shared (not a Player's PlayerGui).
		local SharedGui = Instance.new("Folder")
		SharedGui.Name = "PlayerGui"
		SharedGui.Parent = Storage
		local SharedVal = Instance.new("IntValue")
		SharedVal.Name = "SharedVal"
		SharedVal.Value = 10
		SharedVal.Parent = SharedGui

		local Rel = Instance.new("RemoteEvent")
		Rel.Name = "Rel"
		Rel.Parent = Storage
		local Unrel = Instance.new("UnreliableRemoteEvent")
		Unrel.Name = "Unrel"
		Unrel.Parent = Storage

		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		local P1 = Players:GetPlayerByUserId(1)
		local P2 = Players:GetPlayerByUserId(2)
		local G1 = P1:WaitForChild("PlayerGui")
		local G2 = P2:WaitForChild("PlayerGui")

		-- Interleaved shared + P1 private + P2 private writes in one frame
		local Priv1 = Instance.new("IntValue")
		Priv1.Name = "Priv1"
		Priv1.Value = 101
		Priv1.Parent = G1
		SharedVal.Value = 20
		local Priv2 = Instance.new("IntValue")
		Priv2.Name = "Priv2"
		Priv2.Value = 202
		Priv2.Parent = G2

		-- Never-seen (Lacks for P2) item born in G1, then moved to Storage
		local BornPrivate = Instance.new("StringValue")
		BornPrivate.Name = "BornPrivate"
		BornPrivate.Value = "secret"
		BornPrivate.Parent = G1

		-- Item to destroy while Lacks for P2
		local DoomedLacks = Instance.new("StringValue")
		DoomedLacks.Name = "DoomedLacks"
		DoomedLacks.Value = "lacks"
		DoomedLacks.Parent = G1

		-- Item to visit G1 (Stale for P2) and be destroyed while hidden
		local DoomedStale = Instance.new("StringValue")
		DoomedStale.Name = "DoomedStale"
		DoomedStale.Value = "stale0"
		DoomedStale.Parent = Storage

		-- Mixed reliable + targeted + unreliable with shared tables/buffers/strings/instances in one frame
		local Payload = { tag = "hello", nums = { 1, 2, 3 }, buf = buffer.fromstring("ABCD"), ref = SharedVal }
		Rel:FireAllClients("all", Payload)
		Rel:FireClient(P2, "only2", Payload)
		Unrel:FireAllClients("unrel", { k = "v", b = buffer.fromstring("XY") })

		task.wait(0.15)
		-- Move BornPrivate out to Storage (P2 transitions Lacks -> visible)
		BornPrivate.Value = "public"
		BornPrivate:SetAttribute("Stage", 1)
		BornPrivate.Parent = Storage
		-- Move DoomedStale into G1 (P2 transitions visible -> Stale)
		DoomedStale.Parent = G1
		DoomedStale.Value = "stale1"
		-- Destroy DoomedLacks while still Lacks for P2
		DoomedLacks:Destroy()

		task.wait(0.15)
		-- Move BornPrivate back to G1 (P2 -> Stale), mutate, then back to Storage next frame
		BornPrivate.Parent = G1
		BornPrivate.Value = "hidden-edit"
		BornPrivate:SetAttribute("Stage", 2)
		-- Destroy DoomedStale while Stale for P2
		DoomedStale:Destroy()

		task.wait(0.15)
		-- Re-entry of BornPrivate into Storage (P2 transitions Stale -> visible with fresh props+attrs)
		BornPrivate.Parent = Storage
	end,
	Client = function()
		local Me = Players.LocalPlayer.UserId
		local MyGui = Players.LocalPlayer:WaitForChild("PlayerGui")
		local SharedGui = Storage:WaitForChild("PlayerGui")
		local SharedVal = SharedGui:WaitForChild("SharedVal")
		local Rel = Storage:WaitForChild("Rel")
		local Unrel = Storage:WaitForChild("Unrel")
		local Events = {}
		Rel.OnClientEvent:Connect(function(Kind, T)
			-- Mutating T must not leak to another client
			T.tag = "mutated-" .. Me
			table.insert(Events, Kind .. ":" .. T.nums[3] .. ":" .. buffer.tostring(T.buf) .. ":" .. tostring(T.ref == SharedVal))
		end)
		Unrel.OnClientEvent:Connect(function(Kind, T)
			table.insert(Events, Kind .. ":" .. T.k .. ":" .. buffer.tostring(T.b))
		end)
		task.wait(0.2)
		local p1 = MyGui:FindFirstChild("Priv1")
		local p2 = MyGui:FindFirstChild("Priv2")
		print("t1", SharedVal.Value, p1 and p1.Value or -1, p2 and p2.Value or -1, table.concat(Events, "|"))
		task.wait(0.2)
		local bp = Storage:FindFirstChild("BornPrivate")
		print("t2", bp and bp.Value or "nil", bp and bp:GetAttribute("Stage") or -1, Storage:FindFirstChild("DoomedStale") ~= nil)
		task.wait(0.35)
		local bp2 = Storage:FindFirstChild("BornPrivate")
		print("t3", bp2 and bp2.Value or "nil", bp2 and bp2:GetAttribute("Stage") or -1, MyGui:FindFirstChild("DoomedLacks") ~= nil, MyGui:FindFirstChild("DoomedStale") ~= nil)
		if Me == 2 then
			print("@done")
		end
	end,
}
"##,
        None,
        &["--client-profile", r#"[{"identity":{"userId":1}},{"identity":{"userId":2}}]"#],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "client[1] print: t1 20 101 -1 all:3:ABCD:true|unrel:v:XY"), "{lines:?}");
    assert!(has(&lines, "client[2] print: t1 20 -1 202 all:3:ABCD:true|only2:3:ABCD:true|unrel:v:XY"), "{lines:?}");
    assert!(has(&lines, "client[1] print: t2 public 1 false"), "{lines:?}");
    assert!(has(&lines, "client[2] print: t2 public 1 false"), "{lines:?}");
    assert!(has(&lines, "client[1] print: t3 hidden-edit 2 false false"), "{lines:?}");
    assert!(has(&lines, "client[2] print: t3 hidden-edit 2 false false"), "{lines:?}");
}

/// A swing of the right arm, made for this test: 0.6 s, the arm turned 1.2 rad at 0.3 s (served as an asset id by `--animations`; the characters load at about 0.9 s)
const ATTACK: &str = r#"<roblox version="4">
	<Item class="KeyframeSequence" referent="RBX0">
		<Properties>
			<string name="Name">Attack</string>
			<bool name="Loop">false</bool>
			<token name="Priority">2</token>
		</Properties>
		@KEYFRAMES@
	</Item>
</roblox>"#;

fn attack_clip() -> String {
    let keyframe = |index: usize, time: f64, angle: f64| {
        let (sin, cos) = angle.sin_cos();
        format!(
            r#"<Item class="Keyframe" referent="K{index}"><Properties><string name="Name">Keyframe</string><float name="Time">{time}</float></Properties>
<Item class="Pose" referent="K{index}a"><Properties><string name="Name">HumanoidRootPart</string><float name="Weight">0</float></Properties>
<Item class="Pose" referent="K{index}b"><Properties><string name="Name">LowerTorso</string><float name="Weight">0</float></Properties>
<Item class="Pose" referent="K{index}c"><Properties><string name="Name">UpperTorso</string><float name="Weight">0</float></Properties>
<Item class="Pose" referent="K{index}d"><Properties><string name="Name">RightUpperArm</string>
<CoordinateFrame name="CFrame"><X>0</X><Y>0</Y><Z>0</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>{cos}</R11><R12>{}</R12><R20>0</R20><R21>{sin}</R21><R22>{cos}</R22></CoordinateFrame>
<float name="Weight">1</float></Properties></Item></Item></Item></Item></Item>"#,
            -sin
        )
    };
    ATTACK.replace("@KEYFRAMES@", &[keyframe(0, 0.0, 0.0), keyframe(1, 0.3, 1.2), keyframe(2, 0.6, 0.0)].join("\n"))
}

/// Another player's animation is in a client's recording (measured in Roblox 0.747 sessions of a server and two clients:
/// animation_replication_owner.luau): the second client swings the arm of its own R15 character, the server's and the first
/// client's copies of the track play on their copies of that character, and the first client's recording has the arm move
#[test]
fn another_players_attack_is_in_a_clients_recording() {
    let dir = scratch("attack");
    let animations = dir.join("animations");
    std::fs::create_dir_all(&animations).unwrap();
    std::fs::write(animations.join("77001.rbxmx"), attack_clip()).unwrap();
    let harness = dir.join("Attack.luau");
    std::fs::write(
        &harness,
        r##"
local Players = game:GetService("Players")
local function Character(UserId)
	local Player = Players:GetPlayerByUserId(UserId)
	while not (Player and Player.Character and Player.Character:FindFirstChild("Humanoid")) do
		task.wait()
		Player = Players:GetPlayerByUserId(UserId)
	end
	return Player.Character
end
local function Swing(Rig)
	local Attack = Instance.new("Animation")
	Attack.AnimationId = "rbxassetid://77001"
	Rig.Humanoid:WaitForChild("Animator", 2):LoadAnimation(Attack):Play(0)
end
-- (the attack's: B's client plays its own character's mood too, world/character_mood.rs)
local function Tracks(Rig)
	local Count = 0
	for _, Track in Rig.Humanoid:WaitForChild("Animator", 2):GetPlayingAnimationTracks() do
		if Track.Animation.AnimationId == "rbxassetid://77001" then
			Count += 1
		end
	end
	return Count
end
return {
	Server = function()
		Players.PlayerAdded:Connect(function(Player)
			Player.CharacterAdded:Connect(function(Rig)
				Rig:WaitForChild("HumanoidRootPart").Anchored = true
			end)
		end)
		local B = Character(2)
		task.wait(0.4)
		print("tracks of B", Tracks(B))
	end,
	Client = function()
		local Me = Players.LocalPlayer.UserId
		local B = Character(2)
		task.wait(0.1)
		if Me == 2 then
			Swing(B)
		end
		task.wait(0.3)
		print("tracks of B", Tracks(B))
	end,
}
"##,
    )
    .unwrap();
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let out = dir.join("out");
    let words: Vec<String> = [
        "--harness", &harness.to_string_lossy(), "--roots", &empty.to_string_lossy(), "--seconds", "3", "--run-context", "loopback", "--offline", "--out", &out.to_string_lossy(),
        "--animations", &animations.to_string_lossy(), "--client-profile", r#"[{"identity":{"userId":1,"name":"A"}},{"identity":{"userId":2,"name":"B"}}]"#, "--record-side", "client:1",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    run::record(&run::parse(&words, true).unwrap(), &Host::default()).unwrap();
    let events: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(out.join("events.json")).unwrap()).unwrap();
    let lines = lines(&events);
    // the server and the first client play the second client's track
    assert!(has(&lines, "server print: tracks of B 1"), "{lines:?}");
    assert!(has(&lines, "client[1] print: tracks of B 1"), "{lines:?}");
    assert!(has(&lines, "client[2] print: tracks of B 1"), "{lines:?}");
    // the first client's recording: B's arm swings
    let playback: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(out.join("playback.json")).unwrap()).unwrap();
    let arm = playback["motion"].as_array().unwrap().iter().find(|motion| motion["target"] == "B.RightUpperArm").unwrap_or_else(|| panic!("B's arm never moved: {}", playback["motion"]));
    let keys: Vec<Vec<f64>> = arm["keys"].as_array().unwrap().iter().map(|key| key["cframe"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect()).collect();
    let swing = keys.iter().map(|key| key.iter().zip(&keys[0]).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max)).fold(0.0, f64::max);
    assert!(swing > 0.3, "B's arm moved {swing}: {arm}");
}

/// In front of a harness: `Character(UserId)`, a player's character once it has its hand
const CHARACTER_OF: &str = r##"
local Players = game:GetService("Players")
local function Character(UserId)
	local Player = Players:GetPlayerByUserId(UserId)
	while not (Player and Player.Character and Player.Character:FindFirstChild("RightHand")) do
		task.wait()
		Player = Players:GetPlayerByUserId(UserId)
	end
	return Player.Character
end"##;

/// In front of a harness: `Character()`, the character of a client's own player or of a server's one, with its hand and
/// Humanoid, and the player
const OWN_CHARACTER: &str = r##"
local Players = game:GetService("Players")
local function Character()
	local Player = Players.LocalPlayer or Players:GetPlayers()[1]
	while not (Player and Player.Character and Player.Character:FindFirstChild("RightHand") and Player.Character:FindFirstChildOfClass("Humanoid")) do
		task.wait()
		Player = Players.LocalPlayer or Players:GetPlayers()[1]
	end
	return Player.Character, Player
end"##;

/// A player's own tool is gripped by its client (services/tools.rs "Who makes it"): the server's copy of the client's grip is paired
/// with it, so the owner holds one grip and takes the server's writes to it, and the session's other clients take the copy whole;
/// the tool leaving takes every side's grip away
#[test]
fn a_clients_own_grip_reaches_its_server_and_the_other_clients() {
    let summary = run_pair(
        "grips",
        &[CHARACTER_OF, r##"
local function Grips(Model)
	local Found = {}
	for _, X in Model:GetDescendants() do
		if X.Name == "RightGrip" then
			table.insert(Found, X.Parent.Name .. ">" .. tostring(X.Part1 and X.Part1.Parent) .. " " .. X.C1.Y)
		end
	end
	return #Found .. (if #Found > 0 then " " .. table.concat(Found, "; ") else "")
end
return {
	Server = function(Context)
		local Shared = Instance.new("IntValue")
		Shared.Name = "Step"
		Shared.Parent = game:GetService("ReplicatedStorage")
		local C = Character(1)
		Character(2)
		task.wait(0.05)
		local Tool = Instance.new("Tool")
		Tool.Name = "Held"
		local Handle = Instance.new("Part")
		Handle.Name = "Handle"
		Handle.Parent = Tool
		Tool.Parent = Players:GetPlayerByUserId(1):FindFirstChildOfClass("Backpack")
		task.wait(0.05)
		C:FindFirstChildOfClass("Humanoid"):EquipTool(Tool)
		print("at the call", Grips(C))
		task.wait(0.1)
		print("held", Grips(C))
		C.RightHand.RightGrip.C1 = CFrame.new(0, 2, 0)
		task.wait(0.1)
		Shared.Value = 1
		task.wait(0.1)
		C:FindFirstChildOfClass("Humanoid"):UnequipTools()
		task.wait(0.1)
		print("unequipped", Grips(C))
		Shared.Value = 2
	end,
	Client = function(Context)
		local Me = Players.LocalPlayer.UserId
		local Step = game:GetService("ReplicatedStorage"):WaitForChild("Step")
		local C = Character(1)
		while Step.Value < 1 do
			task.wait()
		end
		print("held", Me, Grips(C))
		while Step.Value < 2 do
			task.wait()
		end
		task.wait(0.05)
		print("unequipped", Me, Grips(C))
		if Me == 1 then
			task.wait(0.05)
			print("@done")
		end
	end,
}
"##].concat(),
        None,
        &["--seconds", "4", "--client-profile", r#"[{"identity":{"userId":1,"name":"A"}},{"identity":{"userId":2,"name":"B"}}]"#],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "server print: at the call 0"), "{lines:?}");
    assert!(has(&lines, "server print: held 1 RightHand>Held 0"), "{lines:?}");
    assert!(has(&lines, "client[1] print: held 1 1 RightHand>Held 2"), "{lines:?}");
    assert!(has(&lines, "client[2] print: held 2 1 RightHand>Held 2"), "{lines:?}");
    assert!(has(&lines, "server print: unequipped 0"), "{lines:?}");
    assert!(has(&lines, "client[1] print: unequipped 1 0"), "{lines:?}");
    assert!(has(&lines, "client[2] print: unequipped 2 0"), "{lines:?}");
}

/// A tool that is equipped already (services/tools.rs "Equipped"): a client's handler connected then is called at once, while its
/// thread that calls Equipped:Wait() then waits for the next equip; a server's thread is resumed at once
#[test]
fn a_clients_wait_for_equipped_takes_the_next_equip() {
    let summary = run_pair(
        "equipped-wait",
        &[OWN_CHARACTER, r##"
return {
	Server = function()
		local C, Player = Character()
		local T = Instance.new("Tool")
		T.Name = "T"
		T.RequiresHandle = false
		T.Parent = Player:FindFirstChildOfClass("Backpack")
		task.wait(0.1)
		local Equips = 1
		C.Humanoid:EquipTool(T)
		task.wait(0.05)
		task.spawn(function()
			T.Equipped:Wait()
			print("waited", Equips)
		end)
		task.wait(0.4)
		C.Humanoid:UnequipTools()
		task.wait(0.2)
		Equips = 2
		C.Humanoid:EquipTool(T)
	end,
	Client = function()
		local C = Character()
		local T = C:WaitForChild("T")
		local Equips = 1
		C.ChildAdded:Connect(function(X)
			if X == T then
				Equips += 1
			end
		end)
		task.wait(0.05)
		T.Equipped:Connect(function()
			print("heard", Equips)
		end)
		task.spawn(function()
			T.Equipped:Wait()
			print("waited", Equips)
		end)
		while Equips < 2 do
			task.wait()
		end
		task.wait(0.1)
		print("@done")
	end,
}
"##].concat(),
        None,
        &["--seconds", "4"],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "client print: heard 1"), "{lines:?}");
    assert!(has(&lines, "client print: heard 2"), "{lines:?}");
    assert!(has(&lines, "client print: waited 2"), "{lines:?}");
    assert!(!has(&lines, "client print: waited 1"), "{lines:?}");
    assert!(has(&lines, "server print: waited 1"), "{lines:?}");
}

/// A client's grip of its own tool arrives at its server in the frame an event the client fires from Equipped does
/// (services/tools.rs "Who makes it"), each time
#[test]
fn a_clients_grip_arrives_beside_what_it_fires_from_equipped() {
    let summary = run_pair(
        "grip-beside",
        &[OWN_CHARACTER, r##"
return {
	Server = function()
		local Heard = Instance.new("RemoteEvent")
		Heard.Name = "Heard"
		Heard.Parent = game:GetService("ReplicatedStorage")
		local C, Player = Character()
		local T = Instance.new("Tool")
		T.Name = "T"
		local Handle = Instance.new("Part")
		Handle.Name = "Handle"
		Handle.Parent = T
		T.Parent = Player:FindFirstChildOfClass("Backpack")
		local Frame, GripAt, EventAt = 0, nil, nil
		game:GetService("RunService").Heartbeat:Connect(function()
			Frame += 1
		end)
		C.DescendantAdded:Connect(function(X)
			if X.Name == "RightGrip" then
				GripAt = Frame
			end
		end)
		Heard.OnServerEvent:Connect(function()
			EventAt = Frame
		end)
		task.wait(0.2)
		for Trial = 1, 3 do
			GripAt, EventAt = nil, nil
			C.Humanoid:EquipTool(T)
			print("at the call", Trial, GripAt, EventAt)
			task.wait(0.2)
			print("apart", Trial, GripAt and EventAt and GripAt - EventAt)
			C.Humanoid:UnequipTools()
			task.wait(0.1)
		end
	end,
	Client = function()
		local C, Player = Character()
		local Heard = game:GetService("ReplicatedStorage"):WaitForChild("Heard")
		local T = Player:FindFirstChildOfClass("Backpack"):WaitForChild("T")
		T.Equipped:Connect(function()
			Heard:FireServer()
		end)
	end,
}
"##].concat(),
        None,
        &["--seconds", "4"],
    );
    let lines = lines(&summary);
    for trial in 1..=3 {
        assert!(has(&lines, &format!("server print: at the call {trial} nil nil")), "{lines:?}");
        assert!(has(&lines, &format!("server print: apart {trial} 0")), "{lines:?}");
    }
}

/// A client's own moves of its tools (services/tools.rs "A client's own tools"): its equip reaches its server and the session's
/// other client, its unequip the frame after comes after it and is not undone by its own move sent back, and the server's Activated
/// fires for its Activate
#[test]
fn a_clients_own_tool_moves_reach_its_server_and_the_other_clients() {
    let summary = run_pair(
        "client-tools",
        &[CHARACTER_OF, r##"
local function Where(Tool)
	return if Tool.Parent then Tool.Parent.ClassName else "nil"
end
return {
	Server = function(Context)
		local Shared = Instance.new("IntValue")
		Shared.Name = "Step"
		Shared.Parent = game:GetService("ReplicatedStorage")
		Character(1)
		Character(2)
		local Tool = Instance.new("Tool")
		Tool.Name = "Held"
		Tool.RequiresHandle = false
		Tool.Parent = Players:GetPlayerByUserId(1):FindFirstChildOfClass("Backpack")
		local Seen = {}
		Tool.Activated:Connect(function()
			table.insert(Seen, "activated")
		end)
		local C = Character(1)
		C.ChildAdded:Connect(function(X)
			table.insert(Seen, "in " .. X.Name)
		end)
		C.ChildRemoved:Connect(function(X)
			table.insert(Seen, "out " .. X.Name)
		end)
		task.wait(0.1)
		Shared.Value = 1
		task.wait(0.3)
		print("seen", table.concat(Seen, " "), "now in", Where(Tool))
		Shared.Value = 2
	end,
	Client = function(Context)
		local Me = Players.LocalPlayer.UserId
		local Step = game:GetService("ReplicatedStorage"):WaitForChild("Step")
		while Step.Value < 1 do
			task.wait()
		end
		local C = Character(1)
		if Me == 1 then
			local Tool = Players.LocalPlayer:FindFirstChildOfClass("Backpack"):WaitForChild("Held")
			local Moves = {}
			C.ChildAdded:Connect(function(X)
				table.insert(Moves, "in " .. X.Name)
			end)
			C.ChildRemoved:Connect(function(X)
				table.insert(Moves, "out " .. X.Name)
			end)
			C:FindFirstChildOfClass("Humanoid"):EquipTool(Tool)
			Tool:Activate()
			game:GetService("RunService").Heartbeat:Wait()
			C:FindFirstChildOfClass("Humanoid"):UnequipTools()
			while Step.Value < 2 do
				task.wait()
			end
			print("own moves", table.concat(Moves, " "), "now in", Where(Tool))
			task.wait(0.05)
			print("@done")
		else
			local Seen = {}
			C.ChildAdded:Connect(function(X)
				table.insert(Seen, "in " .. X.Name)
			end)
			C.ChildRemoved:Connect(function(X)
				table.insert(Seen, "out " .. X.Name)
			end)
			while Step.Value < 2 do
				task.wait()
			end
			print("seen", table.concat(Seen, " "))
		end
	end,
}
"##].concat(),
        None,
        &["--seconds", "4", "--client-profile", r#"[{"identity":{"userId":1,"name":"A"}},{"identity":{"userId":2,"name":"B"}}]"#],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "server print: seen in Held activated out Held now in Backpack"), "{lines:?}");
    assert!(has(&lines, "client[1] print: own moves in Held out Held now in Backpack"), "{lines:?}");
    assert!(has(&lines, "client[2] print: seen in Held out Held"), "{lines:?}");
}

/// A client's own model that Player.Character names before it comes into the Workspace equips the tool in it as it comes in, and
/// UnequipTools takes that off; one that is no character holds its tool unequipped (Studio 0.751:
/// tools/parity/probes/loopback/client_tool_character.luau)
#[test]
fn a_clients_character_that_comes_in_with_a_tool_has_it_equipped() {
    let summary = run_pair(
        "client-tool-character",
        r##"
local Players = game:GetService("Players")
return {
	Server = function(Context) end,
	Client = function(Context)
		local Player = Players.LocalPlayer
		while not Player.Character do
			task.wait()
		end
		for _, Named in { false, true } do
			local Log = {}
			local Model = Instance.new("Model")
			Instance.new("Humanoid").Parent = Model
			local Tool = Instance.new("Tool")
			Tool.RequiresHandle = false
			Tool.Equipped:Connect(function()
				table.insert(Log, "equipped")
			end)
			Tool.Unequipped:Connect(function()
				table.insert(Log, "unequipped")
			end)
			Tool.Parent = Model
			if Named then
				Player.Character = Model
			end
			Model.Parent = workspace
			task.wait(0.1)
			table.insert(Log, "then")
			if Named then
				Model.Humanoid:UnequipTools()
			end
			task.wait(0.1)
			print("named", Named, table.concat(Log, " "))
		end
		print("@done")
	end,
}
"##,
        None,
        &["--seconds", "4"],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "client print: named false then"), "{lines:?}");
    assert!(has(&lines, "client print: named true equipped then unequipped"), "{lines:?}");
}

/// A host that makes its own first client (r-interface's stories): the server started alone, the host's client linked, then the roster's
/// other clients started and linked after it (`start_others`: a client that cannot start is named by its place in the roster and
/// its user id); `begin_session` starts the server's part of the harness and joins the players, then each client's part, the
/// others' before the first's; the entries' calls stay with the host to its last frame, so an entry that fails after a yield (a
/// late assertion on another client) still fails the run, its error line on that client's side
#[test]
fn a_host_starts_its_own_session_and_keeps_its_entries_to_the_end() {
    use crate::{Emulator, Engine, Options, loopback, mount::ProjectSpec, scheduler};
    if crate::test_harness::ran_without_cache_overrides() {
        return;
    }
    let dir = scratch("host-session");
    let harness = dir.join("Session.luau");
    std::fs::write(
        &harness,
        r##"
local Players = game:GetService("Players")
return {
	Server = function(Context)
		print("server", #Players:GetPlayers())
	end,
	Client = function(Context)
		local Me = Players.LocalPlayer.UserId
		print("client", Me, #Players:GetPlayers())
		task.wait(0.1)
		if Me == 93 then
			error("late on 93")
		end
		print("still fine", Me)
	end,
}
"##,
    )
    .unwrap();
    let words: Vec<String> = ["--harness", "x.luau", "--mode", "play", "--run-context", "loopback", "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}},{"identity":{"userId":7}}]"#]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let args = run::parse(&words, false).unwrap();
    let options: Options = crate::launch::prepare(&args.engine, &dir).unwrap().options;
    assert_eq!(options.roster.len(), 2, "the clients after the first");
    let first = |options: &Options| {
        let server = loopback::start_server(&Engine::new, options, &ProjectSpec::default(), &|_| {}).unwrap();
        let engine = Engine::new(loopback::side_options(options, loopback::Side::Client)).unwrap();
        loopback::ready_client(&engine);
        let client = Emulator::start(engine, &ProjectSpec::default()).unwrap();
        loopback::link(server, &client.lua, &client.engine, loopback::Spec::default()).unwrap();
        client
    };
    // (a client that cannot start: its place in the roster and its user id)
    let client = first(&options);
    let failing = |options: Options| if options.profile.identity.user_id() == 7.0 { Err("no engine for this one".to_string()) } else { Engine::new(options) };
    let error = loopback::start_others(&failing, &options, &client.engine, 1, &|_, _| {}).unwrap_err();
    assert_eq!(error, "roster entry 3 (user 7): no engine for this one");
    drop(client);
    let client = first(&options);
    loopback::start_others(&Engine::new, &options, &client.engine, 1, &|_, _| {}).unwrap();
    let others: Vec<f64> = client.engine.other_clients().iter().map(|(_, engine)| engine.options.profile.identity.user_id()).collect();
    assert_eq!(others, [93.0, 7.0], "the others in roster order");
    let calls = run::begin_session(&client.lua, &client.engine, Some(&harness), 1.0 / 60.0, 600).unwrap();
    assert!(client.engine.loopback().unwrap().bridge.joined.get(), "the players joined");
    for _ in 0..12 {
        scheduler::step(&client.lua, &client.engine, None).unwrap();
    }
    let failure = calls.finish().unwrap();
    assert_eq!(failure.as_deref().map(|message| message.contains("late on 93")), Some(true), "{failure:?}");
    let printed: Vec<String> = client
        .engine
        .state
        .borrow()
        .output
        .entries
        .iter()
        .map(|entry| format!("{}{} {}: {}", entry.side.unwrap_or("-"), entry.user_id.map_or(String::new(), |id| format!("[{id}]")), entry.kind, entry.message))
        .collect();
    let at = |wanted: &str| printed.iter().position(|line| line.starts_with(wanted)).unwrap_or_else(|| panic!("no {wanted}: {printed:?}"));
    // (the server's part first, before the join, then the others' in roster order, then the first's)
    assert!(at("server print: server 0") < at("client[93] print: client 93 3"), "{printed:?}");
    assert!(at("client[93] print: client 93 3") < at("client[7] print: client 7 3"), "{printed:?}");
    assert!(at("client[7] print: client 7 3") < at("client[41] print: client 41 3"), "{printed:?}");
    // (the late failure's line on its own client's side, written once the host checks its entries)
    assert!(at("client[41] print: still fine 41") < at("client[93] error: "), "{printed:?}");
    assert!(printed[at("client[93] error: ")].contains("late on 93"), "{printed:?}");
    assert!(!printed.iter().any(|line| line.starts_with("client[93] print: still fine")), "{printed:?}");
    drop(client);
    // (a join the server's harness never lets in fails the session)
    let holding = dir.join("Holding.luau");
    std::fs::write(&holding, "return { Server = function(Context) Context.HoldJoin() end }").unwrap();
    let client = first(&options);
    loopback::start_others(&Engine::new, &options, &client.engine, 1, &|_, _| {}).unwrap();
    let error = run::begin_session(&client.lua, &client.engine, Some(&holding), 1.0 / 60.0, 5).map(|_| ()).unwrap_err();
    assert!(error.contains("held the join") && error.contains("5 frames"), "{error}");
    drop(client);
}

/// A character the server owns (SetNetworkOwner(nil)) ignores its client's Player:Move on the server (world/ownership.rs
/// `walk_reaches`).
#[test]
fn a_server_owned_character_ignores_its_clients_move() {
    let summary = run_pair(
        "player-move-server-owned",
        r##"
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
return {
    Server = function()
        local floor = Instance.new("SpawnLocation")
        floor.Size, floor.CFrame, floor.Duration, floor.Anchored = Vector3.new(512, 1, 512), CFrame.new(0, -.5, 0), 0, true
        floor.Parent = workspace
        local done = Instance.new("RemoteEvent")
        done.Name = "Done"
        done.Parent = workspace
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local character = player.Character or player.CharacterAdded:Wait()
        local root = character:WaitForChild("HumanoidRootPart")
        task.wait(.5)
        root:SetNetworkOwner(nil)
        local from = root.Position
        workspace:SetAttribute("ServerOwned", true)
        done.OnServerEvent:Wait()
        task.wait(.2)
        assert(math.abs(root.Position.X - from.X) < 1, "a server-owned character walked on its client's Move: " .. tostring(root.Position - from))
        print("verified server")
    end,
    Client = function()
        local player = Players.LocalPlayer
        local _ = player.Character or player.CharacterAdded:Wait()
        while not workspace:GetAttribute("ServerOwned") do RunService.Heartbeat:Wait() end
        for _ = 1, 60 do
            player:Move(Vector3.xAxis)
            RunService.Heartbeat:Wait()
        end
        workspace:WaitForChild("Done"):FireServer()
        print("verified client")
    end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "4"],
    );
    let lines = lines(&summary);
    for marker in ["server print: verified server", "client print: verified client"] {
        assert!(has(&lines, marker), "{lines:?}");
    }
}

/// A client's Player:Move on its own character reaches the server's Humanoid, which walks it, and the motion replicates back.
/// The echo of the client's own command does not overwrite a newer one.
#[test]
fn a_clients_player_move_walks_its_character_on_the_server() {
    let summary = run_pair(
        "player-move-walk",
        r##"
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
return {
    Server = function()
        local floor = Instance.new("SpawnLocation")
        floor.Size, floor.CFrame, floor.Duration, floor.Anchored = Vector3.new(512, 1, 512), CFrame.new(0, -.5, 0), 0, true
        floor.Parent = workspace
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local character = player.Character or player.CharacterAdded:Wait()
        local h = character:WaitForChild("Humanoid")
        local root = character:WaitForChild("HumanoidRootPart")
        while h.MoveDirection.X ~= 1 do RunService.Heartbeat:Wait() end
        task.wait(.5)
        assert(math.abs(root.AssemblyLinearVelocity.X - h.WalkSpeed) < .5, "server did not walk the character: " .. tostring(root.AssemblyLinearVelocity))
        while h.MoveDirection.Z ~= -1 do RunService.Heartbeat:Wait() end
        print("verified server")
    end,
    Client = function()
        local player = Players.LocalPlayer
        local character = player.Character or player.CharacterAdded:Wait()
        local h = character:WaitForChild("Humanoid")
        local root = character:WaitForChild("HumanoidRootPart")
        task.wait(.5)
        local from = root.Position
        for _ = 1, 60 do
            player:Move(Vector3.xAxis)
            RunService.Heartbeat:Wait()
        end
        assert(root.Position.X - from.X > 5, "the client's copy did not move: " .. tostring(root.Position - from))
        h:Move(-Vector3.zAxis)
        for _ = 1, 10 do
            RunService.Heartbeat:Wait()
            assert(h.MoveDirection.Z == -1, "the client received its earlier move as a new command")
        end
        print("verified client")
    end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "4", "--latency", "3"],
    );
    let lines = lines(&summary);
    for marker in ["server print: verified server", "client print: verified client"] {
        assert!(has(&lines, marker), "{lines:?}");
    }
}

/// A server's seating reaches the client whole: SeatPart and Occupant with their events, in the order a real client hears
/// them (Studio 0.747, tools/parity/probes/loopback/seat_replication.luau), Seated naming the seat; standing clears both. A
/// remote the server fires right after Sit finds them set.
#[test]
fn a_servers_seating_and_standing_reach_its_client() {
    let summary = run_pair(
        "seat-replication",
        r##"
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local Names = { "SeatSit", "VehicleSit", "SeatTouch", "VehicleTouch" }
return {
    Server = function()
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local step = Instance.new("RemoteEvent")
        step.Name = "Step"
        step.Parent = Storage
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(400, 2, 40), Vector3.new(1000, -1, 0), workspace
        local seats = {}
        for i, name in Names do
            local seat = Instance.new(if string.sub(name, 1, 4) == "Seat" then "Seat" else "VehicleSeat")
            seat.Name, seat.Anchored, seat.Size = name, true, Vector3.new(2, 1, 2)
            seat.Position, seat.Parent = Vector3.new(900 + i * 40, .5, 0), workspace
            seats[name] = seat
        end
        local model = player.Character or player.CharacterAdded:Wait()
        local root, h = model:WaitForChild("HumanoidRootPart"), model:WaitForChild("Humanoid")
        local function stand(x, y)
            root.CFrame = CFrame.new(x, y or 3.5, 0)
            root.AssemblyLinearVelocity = Vector3.zero
        end
        stand(880)
        step.OnServerEvent:Wait()
        for i, name in Names do
            local seat = seats[name]
            if string.sub(name, -3) == "Sit" then
                stand(895 + i * 40)
                task.wait(.5)
                seat:Sit(h)
                step:FireClient(player, "sat", name)
            else
                stand(900 + i * 40, 4.5)
            end
            task.wait(2)
            assert(h.SeatPart == seat and seat.Occupant == h, name .. " did not seat on the server")
            if name == "VehicleTouch" then
                seat.Disabled = true
            else
                h.Jump = true
            end
            task.wait(.5)
            stand(880)
            task.wait(1)
            step:FireClient(player, "stood", name)
            task.wait(.5)
        end
    end,
    Client = function()
        local player = Players.LocalPlayer
        local model = player.Character or player.CharacterAdded:Wait()
        local h = model:WaitForChild("Humanoid")
        local step = Storage:WaitForChild("Step")
        local log = {}
        local function note(text) table.insert(log, text) end
        h.Changed:Connect(function(key)
            if key == "SeatPart" or key == "Sit" then note(key) end
        end)
        h:GetPropertyChangedSignal("SeatPart"):Connect(function()
            note("part=" .. (if h.SeatPart then h.SeatPart.Name else "nil"))
        end)
        h.Seated:Connect(function(on, seat) note(`Seated({on},{if seat then seat.Name else "nil"})`) end)
        for _, name in Names do
            local seat = workspace:WaitForChild(name)
            seat.Changed:Connect(function(key)
                if key == "Occupant" then note(key) end
            end)
            seat:GetPropertyChangedSignal("Occupant"):Connect(function() note(`occupied={seat.Occupant == h}`) end)
            seat.ChildAdded:Connect(function() note("+weld") end)
            seat.ChildRemoved:Connect(function() note("-weld") end)
        end
        step.OnClientEvent:Connect(function(what, name)
            local seat = workspace[name]
            if what == "sat" then
                print("remote", name, h.SeatPart == seat, seat.Occupant == h)
                return
            end
            print(name, table.concat(log, " "))
            print(name, "end", h.SeatPart, seat.Occupant, h.Sit)
            table.clear(log)
        end)
        step:FireServer()
    end,
}
"##,
        None, &["--physics", "on", "--seconds", "25"],
    );
    let lines = lines(&summary);
    for name in ["SeatSit", "VehicleSit", "SeatTouch", "VehicleTouch"] {
        let sat = format!("client print: {name} Sit Occupant occupied=true SeatPart part={name} +weld Seated(true,{name}) ");
        let events = lines.iter().find(|line| line.starts_with(&sat)).unwrap_or_else(|| panic!("{name}: {lines:#?}"));
        let stood = &events[sat.len()..];
        // (a Disabled seat's release comes in an order of its own: only what it names)
        if name == "VehicleTouch" {
            for wanted in ["part=nil", "occupied=false", "-weld", "Seated(false,nil)"] {
                assert!(stood.contains(wanted), "{name}: no {wanted} in {stood}");
            }
        } else {
            assert_eq!(stood, "SeatPart part=nil Sit -weld Occupant occupied=false Seated(false,nil)", "{name}");
        }
        assert!(has(&lines, &format!("client print: {name} end nil nil false")), "{name}: {lines:#?}");
    }
    for name in ["SeatSit", "VehicleSit"] {
        assert!(has(&lines, &format!("client print: remote {name} true true")), "{name}: {lines:#?}");
    }
}

/// A player's jump on its own client leaves a seat, anchored or loose, in the order Studio 0.751 gives (our own automation tool, a
/// player on an anchored Seat): SeatPart, Sit, Jump, Seated(false, nil), StateChanged, then the weld's removal and Occupant from the
/// server.
#[test]
fn a_clients_jump_leaves_its_seat() {
    let summary = run_pair(
        "seat-client-jump",
        r##"
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local Names = { "LooseSeat", "Seat", "VehicleSeat" }
return {
    Server = function()
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local step = Instance.new("RemoteEvent")
        step.Name = "Step"
        step.Parent = Storage
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(400, 2, 40), Vector3.new(1000, -1, 0), workspace
        local seats = {}
        for i, name in Names do
            local seat = Instance.new(if name == "VehicleSeat" then "VehicleSeat" else "Seat")
            seat.Name, seat.Anchored, seat.Size = name, name ~= "LooseSeat", Vector3.new(2, 1, 2)
            seat.Position, seat.Parent = Vector3.new(900 + i * 40, .5, 0), workspace
            seats[name] = seat
        end
        local model = player.Character or player.CharacterAdded:Wait()
        local root, h = model:WaitForChild("HumanoidRootPart"), model:WaitForChild("Humanoid")
        root.CFrame = CFrame.new(880, 3.5, 0)
        step.OnServerEvent:Wait()
        for _, name in Names do
            local seat = seats[name]
            seat:Sit(h)
            task.wait(1.5)
            assert(h.SeatPart == seat and seat.Occupant == h, name .. " did not seat on the server")
            local top = 0
            local beat = game:GetService("RunService").Heartbeat:Connect(function() top = math.max(top, root.Position.Y) end)
            step:FireClient(player, "jump", name)
            task.wait(1.5)
            beat:Disconnect()
            print(name, "server", h.SeatPart, seat.Occupant, h.Sit, seat:FindFirstChild("SeatWeld"), top > 6)
            step:FireClient(player, "say", name)
            task.wait(.5)
        end
        -- the jumps were taken: a character that a server script takes off an anchored seat now stands, it doesn't jump again
        local seat = seats.Seat
        seat:Sit(h)
        task.wait(1.5)
        assert(h.SeatPart == seat, "not seated again")
        local states = {}
        h.StateChanged:Connect(function(from, to) table.insert(states, `{from.Name}>{to.Name}`) end)
        h.Sit = false
        task.wait(1.5)
        print("stood", h.SeatPart, h.Sit, table.concat(states, " "))
    end,
    Client = function()
        local player = Players.LocalPlayer
        local model = player.Character or player.CharacterAdded:Wait()
        local h = model:WaitForChild("Humanoid")
        local step = Storage:WaitForChild("Step")
        local log = {}
        local function note(text) table.insert(log, text) end
        h.Changed:Connect(function(key)
            if key == "SeatPart" or key == "Sit" or key == "Jump" then note(`{key}={h[key]}`) end
        end)
        h.Seated:Connect(function(on, seat) note(`Seated({on},{seat})`) end)
        h.StateChanged:Connect(function(from, to) note(`{from.Name}>{to.Name}`) end)
        for _, name in Names do
            local seat = workspace:WaitForChild(name)
            seat.Changed:Connect(function(key)
                if key == "Occupant" then note(`Occupant={seat.Occupant}`) end
            end)
            seat.ChildRemoved:Connect(function() note("-weld") end)
        end
        step.OnClientEvent:Connect(function(what, name)
            if what == "jump" then
                table.clear(log)
                h.Jump = true
            else
                print(name, table.concat(log, " "))
                print(name, "end", h.SeatPart, workspace[name].Occupant, h.Sit, h.Jump)
            end
        end)
        step:FireServer()
    end,
}
"##,
        None, &["--physics", "on", "--seconds", "25"],
    );
    let lines = lines(&summary);
    for name in ["Seat", "VehicleSeat", "LooseSeat"] {
        // (each Changed read as it is heard: the signals are deferred, so Jump reads the false it was given in the same step)
        let start = format!("client print: {name} Jump=");
        let events = lines.iter().find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("{name}: {lines:#?}"));
        assert!(events.contains("SeatPart=nil Sit=false Jump=false Seated(false,nil) Seated>Jumping "), "{name}: {events}");
        for wanted in ["-weld", "Occupant=nil", "Freefall>Landed", "Landed>Running"] {
            assert!(events.contains(wanted), "{name}: no {wanted} in {events}");
        }
        assert_eq!(events.matches("Seated").count(), 2, "{name}: {events}");
        assert!(has(&lines, &format!("client print: {name} end nil nil false false")), "{name}: {lines:#?}");
        assert!(has(&lines, &format!("server print: {name} server nil nil false nil true")), "{name}: {lines:#?}");
    }
    assert!(has(&lines, "server print: stood nil false Seated>Running"), "{lines:#?}");
}

/// A player's own client says that its character touched a seat, and the server seats it: from the side, in the air, not with Seated
/// switched off on that client, whatever the server's own switch says, and not while it stays on a seat it left
/// (Studio 0.751: tools/parity/probes/loopback/studio_seat_touch.luau).
#[test]
fn a_player_sits_down_on_a_seat_its_client_says_it_touched() {
    let summary = run_pair(
        "seat-by-touch",
        r##"
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
return {
    Server = function()
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local step = Instance.new("RemoteEvent")
        step.Name, step.Parent = "Step", Storage
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(800, 2, 40), Vector3.new(1000, -1, 0), workspace
        local model = player.Character or player.CharacterAdded:Wait()
        local root, h = model:WaitForChild("HumanoidRootPart"), model:WaitForChild("Humanoid")
        step.OnServerEvent:Wait()
        local x = 700
        local function case(name, size, offset, before, more)
            h.Sit = false
            task.wait(.1)
            x += 20
            root.CFrame, root.AssemblyLinearVelocity = CFrame.new(x, 3.5, 0), Vector3.zero
            if before then before() end
            -- (not so long that the character sleeps, which touches nothing)
            task.wait(.25)
            local seat = Instance.new("Seat")
            seat.Anchored, seat.CanCollide, seat.Size, seat.Position = true, false, size, root.Position + offset
            for key, value in more or {} do seat[key] = value end
            seat.Parent = workspace
            task.wait(.6)
            print(name, seat.Occupant == h, h.SeatPart == seat, h.Sit)
            return seat
        end
        local cube = Vector3.new(1, 1, 1)
        case("head", cube, Vector3.new(0, 1.5, 0))
        case("muted", cube, Vector3.zero, nil, { CanTouch = false })
        case("server off", cube, Vector3.zero, function() h:SetStateEnabled(Enum.HumanoidStateType.Seated, false) end)
        h:SetStateEnabled(Enum.HumanoidStateType.Seated, true)
        case("client off", cube, Vector3.zero, function() step:FireClient(player, false) end)
        step:FireClient(player, true)
        local seat = case("stays", Vector3.new(6, 1, 6), Vector3.new(0, -2.4, 0))
        h.Sit = false
        task.wait(4)
        print("stayed", seat.Occupant, h.SeatPart, h.Sit)
        seat:Sit(h)
        h.Sit = false
        task.wait(.1)
        seat:Sit(h)
        print("again", seat.Occupant == h, h.SeatPart == seat)
        -- (what the client's own copy says counts, wherever the server has the seat)
        local function told(name, more, what)
            h.Sit = false
            task.wait(.1)
            x += 20
            root.CFrame, root.AssemblyLinearVelocity = CFrame.new(x, 3.5, 0), Vector3.zero
            task.wait(.1)
            local chair = Instance.new("Seat")
            chair.Name, chair.Anchored, chair.CanCollide, chair.Size, chair.Position = "Chair", true, false, cube, Vector3.new(x, 5, 60)
            for key, value in more or {} do chair[key] = value end
            chair.Parent = workspace
            task.wait(.1)
            step:FireClient(player, what)
            task.wait(.2)
            if what ~= "bring" then chair.Position = root.Position end
            task.wait(.6)
            print(name, chair.Occupant == h, h.SeatPart == chair, math.abs(root.Position.Z - chair.Position.Z) < 2)
            h.Sit = false
            task.wait(.1)
            chair:Destroy()
        end
        told("brought", nil, "bring")
        told("touch on", { CanTouch = false }, "touch on")
        told("touch off", nil, "touch off")
        told("enabled", { Disabled = true }, "enable")
        told("disabled", nil, "disable")
        -- (its body has no owner then, and the seat is this client's)
        h.Sit = false
        task.wait(.1)
        root.Anchored = true
        local loose = Instance.new("Seat")
        loose.CanCollide, loose.Size, loose.Position, loose.Parent = false, cube, root.Position + Vector3.new(0, 7, 0), workspace
        loose:SetNetworkOwner(player)
        task.wait(1)
        print("anchored", loose.Occupant == h, h.SeatPart == loose)
    end,
    Client = function()
        local model = Players.LocalPlayer.Character or Players.LocalPlayer.CharacterAdded:Wait()
        local h = model:WaitForChild("Humanoid")
        local step = Storage:WaitForChild("Step")
        step.OnClientEvent:Connect(function(what)
            local chair = workspace:FindFirstChild("Chair")
            if what == "bring" then chair.CFrame = model.HumanoidRootPart.CFrame
            elseif what == "touch on" or what == "touch off" then chair.CanTouch = what == "touch on"
            elseif what == "enable" or what == "disable" then chair.Disabled = what == "disable"
            else h:SetStateEnabled(Enum.HumanoidStateType.Seated, what) end
        end)
        step:FireServer()
    end,
}
"##,
        None, &["--physics", "on", "--seconds", "30"],
    );
    let lines = lines(&summary);
    for wanted in ["head true true true", "muted false false false", "server off true true true", "client off false false false", "stays true true true",
        "stayed nil nil false", "again true true", "brought true true true", "touch on true true true", "touch off false false true",
        "enabled true true true", "disabled false false true", "anchored true true"] {
        assert!(has(&lines, &format!("server print: {wanted}")), "{wanted}: {lines:#?}");
    }
}

/// A player that sat down while the server had its Seated off keeps the seat it left in its `SeatPart` on the server, not on its client.
/// From then on its client's word doesn't seat it, `Sit()` on another seat and a touch where the server decides do, and the `SeatPart` goes as the
/// Humanoid leaves the state Seated there (Studio 0.751: tools/parity/probes/loopback/studio_seat_part_kept.luau, but for the jump).
#[test]
fn a_player_never_seated_on_the_server_keeps_its_seat_part() {
    for link in [&[][..], &["--latency", "3"]] {
        let summary = run_pair(
            "seat-part-kept",
            r##"
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local SEATED = Enum.HumanoidStateType.Seated
return {
    Server = function()
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local ask, step = Instance.new("RemoteFunction"), Instance.new("RemoteEvent")
        ask.Name, ask.Parent, step.Name, step.Parent = "Ask", Storage, "Step", Storage
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(800, 2, 40), Vector3.new(1000, -1, 0), workspace
        local model = player.Character or player.CharacterAdded:Wait()
        local root, h = model:WaitForChild("HumanoidRootPart"), model:WaitForChild("Humanoid")
        step.OnServerEvent:Wait()
        local x = 700
        local function place()
            x += 10
            root.CFrame, root.AssemblyLinearVelocity = CFrame.new(x, 3.5, 0), Vector3.zero
            task.wait(.25)
            local seat = Instance.new("Seat")
            seat.Anchored, seat.CanCollide, seat.Size, seat.Position, seat.Parent = true, false, Vector3.one, root.Position, workspace
            return seat
        end
        local function up(seat) h.Sit = false task.wait(.3) seat:Destroy() end
        local function touch(name, stays)
            local seat = place()
            task.wait(.4)
            print(name, seat.Occupant == h)
            if stays then return seat end
            if seat.Occupant then up(seat) else seat:Destroy() end
        end
        local function read(name) print(name, h.SeatPart ~= nil, ask:InvokeClient(player)) end
        local function kept(name, disabled)
            h:SetStateEnabled(SEATED, false)
            local seat = touch(name, true)
            if disabled then seat.Disabled = true else h.Sit = false end
            task.wait(.3)
            assert(not seat.Occupant and h.SeatPart == seat and not h.Sit)
            read(name .. ", up")
            h:SetStateEnabled(SEATED, true)
            return seat
        end
        kept("by Sit"):Destroy()
        touch("a touch")
        touch("one more")
        local seat = place()
        seat:Sit(h)
        task.wait(.3)
        read("Sit()")
        up(seat)
        read("Sit(), up")
        touch("then a touch")
        seat = kept("the same")
        seat:Sit(h)
        task.wait(.3)
        read("the same again")
        print("the same again", seat.Occupant)
        seat:Destroy()
        seat = place()
        seat:Sit(h)
        task.wait(.3)
        up(seat)
        kept("by Disabled", true):Destroy()
        root:SetNetworkOwner(nil)
        task.wait(.2)
        touch("the server moves it")
        root:SetNetworkOwner(player)
        read("the server moved it")
        kept("written"):Destroy()
        h.Sit = true
        task.wait(.3)
        h.Sit = false
        task.wait(.3)
        read("written, up")
        seat = touch("last", true)
        h:SetStateEnabled(SEATED, false)
        step:FireClient(player)
        task.wait(.5)
        print("jumped", seat.Occupant, h.Sit)
        read("jumped, off")
    end,
    Client = function()
        local model = Players.LocalPlayer.Character or Players.LocalPlayer.CharacterAdded:Wait()
        local h = model:WaitForChild("Humanoid")
        local step = Storage:WaitForChild("Step")
        Storage:WaitForChild("Ask").OnClientInvoke = function() return h.SeatPart ~= nil end
        step.OnClientEvent:Connect(function() h.Jump = true end)
        step:FireServer()
    end,
}
"##,
            None, &[&["--physics", "on", "--seconds", "30"][..], link].concat(),
        );
        let lines = lines(&summary);
        for wanted in ["by Sit true", "by Sit, up true false", "a touch false", "one more false", "Sit() true true", "Sit(), up false false", "then a touch true",
            "the same, up true false", "the same again true false", "the same again nil", "by Disabled, up true false", "the server moves it true",
            "the server moved it false false", "written, up true false", "written, up false false", "last true", "jumped nil false", "jumped, off false false"] {
            assert!(has(&lines, &format!("server print: {wanted}")), "{link:?}, {wanted}: {lines:#?}");
        }
    }
}

/// The seat a Humanoid left and kept in its `SeatPart` on the server (the test above) is none of a client's, however the Humanoid gets there:
/// it comes back into the Workspace, it was where clients see nothing until now, or the client joins later.
#[test]
fn no_client_reads_a_seat_part_its_humanoid_kept_on_the_server() {
    for link in [&[][..], &["--latency", "3"]] {
        let summary = run_pair(
            "seat-part-kept-sent",
            r##"
local Storage = game:GetService("ReplicatedStorage")
return {
    Server = function()
        local hidden = Instance.new("Camera")
        hidden.Parent = workspace
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(200, 2, 40), Vector3.new(1000, -1, 0), workspace
        local rigs = {}
        for x, name in { "stays", "returns", "appears", "sits" } do
            local model = Instance.new("Model")
            local root, head, h = Instance.new("Part"), Instance.new("Part"), Instance.new("Humanoid")
            model.Name, root.Name, head.Name = name, "HumanoidRootPart", "Head"
            root.Size, head.Size, root.CFrame, head.CFrame = Vector3.new(2, 2, 1), Vector3.one, CFrame.new(950 + x * 20, 3.5, 0), CFrame.new(950 + x * 20, 5, 0)
            local neck = Instance.new("Motor6D")
            neck.Name, neck.Part0, neck.Part1, neck.C0, neck.Parent = "Neck", root, head, CFrame.new(0, 1.5, 0), root
            root.Parent, head.Parent, h.Parent, model.PrimaryPart = model, model, model, root
            model.Parent = if name == "appears" then hidden else workspace
            h:SetStateEnabled(Enum.HumanoidStateType.Seated, false)
            local seat = Instance.new("Seat")
            seat.Name, seat.Anchored, seat.CanCollide, seat.Position, seat.Parent = name .. " seat", true, false, Vector3.new(950 + x * 20, 1, 10), workspace
            rigs[name] = { model = model, h = h, seat = seat }
        end
        task.wait(.3)
        for _, rig in rigs do rig.seat:Sit(rig.h) end
        task.wait(.3)
        for name, rig in rigs do
            assert(rig.seat.Occupant == rig.h, name)
            if name ~= "sits" then rig.h.Sit = false end
        end
        task.wait(.3)
        rigs.returns.model.Parent = game:GetService("ServerStorage")
        task.wait(.3)
        rigs.returns.model.Parent, rigs.appears.model.Parent = workspace, workspace
        task.wait(.3)
        for name, rig in rigs do print(name, rig.seat.Occupant == rig.h, rig.h.SeatPart == rig.seat) end
        Instance.new("Folder", Storage).Name = "Done"
    end,
    Client = function()
        Storage:WaitForChild("Done")
        task.wait(.5)
        for _, name in { "stays", "returns", "appears", "sits" } do
            local h = workspace:WaitForChild(name):WaitForChild("Humanoid")
            print(name, workspace:WaitForChild(name .. " seat").Occupant == h, h.SeatPart)
        end
    end,
}
"##,
            None, &[&["--physics", "on", "--seconds", "5", "--client-profile", r#"[{"identity":{"userId":1}},{"identity":{"userId":2},"joinAt":3}]"#][..], link].concat(),
        );
        let lines = lines(&summary);
        for wanted in ["server print: stays false true", "server print: returns false true", "server print: appears false true", "server print: sits true true",
            "client[1] print: stays false nil", "client[1] print: returns false nil", "client[1] print: appears false nil", "client[1] print: sits true sits seat",
            "client[2] print: stays false nil", "client[2] print: returns false nil", "client[2] print: appears false nil", "client[2] print: sits true sits seat"] {
            assert!(has(&lines, wanted), "{link:?}, {wanted}: {lines:#?}");
        }
    }
}

/// A character that begins to touch 24 seats at one step: its children are searched a few times on both sides together, not once for every
/// seat, though its client tells the server of each of them. The server hears each once, with one frame each way and with three. Is the
/// character given to its player anew while they are on their way, the client says them all again, in the same order: it sits on the same seat.
#[test]
fn a_character_that_touches_many_seats_is_searched_a_few_times() {
    use r_engine::world::physics::humanoid::seat::in_kinds::{SEARCHES, WORDS};
    let mut runs = Vec::new();
    for (latency, anew) in [("1", false), ("3", false), ("3", true)] {
        SEARCHES.set(0);
        WORDS.set((0, 0));
        let summary = run_pair(
            "many-seats-by-touch",
            &r##"
local RunService = game:GetService("RunService")
return {
    Server = function()
        local Players = game:GetService("Players")
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(100, 2, 100), Vector3.new(0, -1, 0), workspace
        local model = player.Character or player.CharacterAdded:Wait()
        local root, h = model:WaitForChild("HumanoidRootPart"), model:WaitForChild("Humanoid")
        -- (it stands by then: where it falls its client is some frames ahead of the server)
        task.wait(3)
        local seats = {}
        for index = 1, 24 do
            local seat = Instance.new("Seat")
            seat.Anchored, seat.CanCollide, seat.Size, seat.Position, seat.Parent = true, false, Vector3.one, root.Position, workspace
            seats[index] = seat
        end
        if ANEW then
            -- (the client has the seats after three frames, and what it says is here after three more)
            for _ = 1, 4 do RunService.Heartbeat:Wait() end
            assert(not h.Sit)
            root:SetNetworkOwner(nil)
            root:SetNetworkOwner(player)
        end
        task.wait(1)
        local taken = 0
        for index, seat in seats do
            if seat.Occupant == h and h.SeatPart == seat then taken += 1 print("seat", index) end
        end
        print("seats taken", taken)
    end,
    Client = function() end,
}
"##.replace("ANEW", &anew.to_string()),
            None, &["--physics", "on", "--seconds", "7", "--latency", latency],
        );
        let lines = lines(&summary);
        assert!(has(&lines, "server print: seats taken 1"), "{latency}, {anew}: {lines:#?}");
        let searches = SEARCHES.get();
        // (while its words are on their way the client looks at the character once a step)
        assert!((2..=8 + 4 * latency.parse::<u32>().unwrap()).contains(&searches), "{latency}, {anew}: {searches} searches");
        let seat = lines.iter().find(|line| line.starts_with("server print: seat ")).unwrap().clone();
        runs.push((seat, WORDS.get()));
    }
    let (seat, (said, heard)) = &runs[0];
    assert!(*said >= 24 && heard == said, "{runs:?}");
    assert_eq!(runs[1], runs[0]);
    assert_eq!(runs[2], (seat.clone(), (2 * said, *heard)));
}

/// Between a client's word that its character touched a seat and the step that seats it, scripts of the server run (here the seat's
/// `Touched`). Only the character that touched the seat sits down then: nobody once its Humanoid is in another rig, the player has
/// another character, or both at once, though the Humanoid is the player's again. The same character still sits down when only its
/// network owner changed.
#[test]
fn a_player_is_seated_only_with_the_character_that_asked() {
    let summary = run_pair(
        "seat-asked-for",
        r##"
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
return {
    Server = function()
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(400, 2, 60), Vector3.new(0, -1, 0), workspace
        local model = player.Character or player.CharacterAdded:Wait()
        local root, h = model:WaitForChild("HumanoidRootPart"), model:WaitForChild("Humanoid")
        local function rig(z)
            local made = Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
            made.Name, made.Parent = "Other", workspace
            made.Humanoid:Destroy()
            made.HumanoidRootPart.Anchored = true
            made:PivotTo(CFrame.new(0, 3.2, z))
            return made
        end
        local other = rig(20)
        local x = 20
        local function case(name, change)
            x += 20
            model:PivotTo(CFrame.new(x, 3.2, 0))
            task.wait(.5)
            local chair, asked = Instance.new("Seat"), false
            chair.Anchored, chair.CanCollide, chair.Size, chair.CFrame = true, false, Vector3.one, root.CFrame
            local function says(when)
                print(`{name} {when}: {chair.Occupant} {h.SeatPart} {chair:FindFirstChild("SeatWeld")} {h.Sit}`)
            end
            chair.Touched:Connect(function()
                if asked then return end
                asked = true
                says("asked")
                change(chair)
                RunService.Stepped:Wait()
                says("at the step")
            end)
            chair.Parent = workspace
            task.wait(1)
            says("later")
            chair:Destroy()
            h.Sit = false
            task.wait(.1)
        end
        case("same", function() end)
        case("owner", function() root:SetNetworkOwner(nil) end)
        root:SetNetworkOwner(player)
        case("rig", function() h.Parent = other end)
        h.Parent = model
        case("again", function() end)
        case("character", function(chair)
            player.Character = other
            -- (it goes back to where it was, and the server that moves it now isn't to seat it by a touch of its own)
            model.Parent, chair.CanTouch = workspace, false
        end)
        model:Destroy()
        player:LoadCharacter()
        model, other = player.Character, rig(-20)
        root, h = model.HumanoidRootPart, model.Humanoid
        case("both", function()
            h.Parent = other
            player.Character = other
            print("both, the same Humanoid", player.Character == other, h.Parent == other, h:GetState() ~= Enum.HumanoidStateType.Dead)
        end)
    end,
    Client = function() end,
}
"##,
        None, &["--physics", "on", "--seconds", "15"],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "server print: both, the same Humanoid true true true"), "{lines:#?}");
    for (name, sits) in [("same", true), ("owner", true), ("rig", false), ("again", true), ("character", false), ("both", false)] {
        for (when, sits) in [("asked", false), ("at the step", sits), ("later", sits)] {
            let wanted = if sits { "Humanoid Seat SeatWeld true" } else { "nil nil nil false" };
            assert!(has(&lines, &format!("server print: {name} {when}: {wanted}")), "{name} {when} {wanted}: {lines:#?}");
        }
    }
}

/// A client's word that its character touched a seat counts under the grant it was given under. One that is on its way as the server takes
/// the character over seats nobody, also if the player has it again by the time it arrives, under a new grant. Of an anchored character that
/// goes for the seat that comes to it. Only the client moves the seat here, and only for a frame.
#[test]
fn a_word_from_before_a_change_of_owner_seats_nobody() {
    let summary = run_pair(
        "seat-old-word",
        r##"
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local Storage = game:GetService("ReplicatedStorage")
return {
    Server = function()
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local touch = Instance.new("RemoteEvent")
        touch.Name, touch.Parent = "Touch", Storage
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(800, 2, 60), Vector3.new(0, -1, 0), workspace
        local model = player.Character or player.CharacterAdded:Wait()
        local root, h = model:WaitForChild("HumanoidRootPart"), model:WaitForChild("Humanoid")
        touch.OnServerEvent:Wait()
        local function frames(count)
            for _ = 1, count do RunService.Heartbeat:Wait() end
        end
        for _, anchored in { false, true } do
            for _, case in { "kept", "taken", "given back" } do
                model:PivotTo(CFrame.new(0, 3.2, 0))
                task.wait(.3)
                root.Anchored = anchored
                local chair = Instance.new("Seat")
                chair.Name, chair.CanCollide, chair.Size, chair.CFrame = "Chair", false, Vector3.one, CFrame.new(300, 3, 0)
                chair.Anchored = not anchored
                local still = Instance.new("BodyVelocity")
                still.Velocity, still.MaxForce, still.Parent = Vector3.zero, Vector3.one * 1e6, chair
                chair.Parent = workspace
                if anchored then chair:SetNetworkOwner(player) end
                task.wait(.5)
                local body = if anchored then chair else root
                local name = `{if anchored then "anchored, " else ""}{case}`
                local before, seated = body:GetNetworkOwner() == player, 0
                chair:GetPropertyChangedSignal("Occupant"):Connect(function() seated += 1 end)
                -- (six frames each way: the client hears of it in the sixth and its word is here in the twelfth)
                touch:FireClient(player, name)
                frames(8)
                if case ~= "kept" then body:SetNetworkOwner(nil) end
                frames(2)
                local between = body:GetNetworkOwner() == player
                if case == "given back" then body:SetNetworkOwner(player) end
                frames(1)
                local after = body:GetNetworkOwner() == player
                task.wait(.5)
                print(`{name}: {before} {between} {after} | {chair.Occupant} {h.SeatPart} {chair:FindFirstChild("SeatWeld")} {h.Sit} {seated}`)
                h.Sit = false
                task.wait(.1)
                chair:Destroy()
                root.Anchored = false
                root:SetNetworkOwner(player)
            end
        end
    end,
    Client = function()
        local model = Players.LocalPlayer.Character or Players.LocalPlayer.CharacterAdded:Wait()
        local root = model:WaitForChild("HumanoidRootPart")
        local touch = Storage:WaitForChild("Touch")
        touch.OnClientEvent:Connect(function(name)
            local chair, heard = workspace.Chair, 0
            local away = chair.CFrame
            chair.Touched:Connect(function(part) heard += if part.Parent == model then 1 else 0 end)
            chair.CFrame = root.CFrame
            RunService.PostSimulation:Wait()
            RunService.Heartbeat:Wait()
            chair.CFrame = away
            task.wait(.2)
            print(name, "touched", heard > 0)
        end)
        touch:FireServer()
    end,
}
"##,
        None, &["--physics", "on", "--seconds", "14", "--latency", "6"],
    );
    let lines = lines(&summary);
    for (name, kept) in [("kept", true), ("taken", false), ("given back", false)] {
        for name in [name.to_owned(), format!("anchored, {name}")] {
            assert!(has(&lines, &format!("client print: {name} touched true")), "{name}: {lines:#?}");
            let owners = if kept { "true true true" } else if name.ends_with("back") { "true false true" } else { "true false false" };
            let sits = if kept { "Humanoid Chair SeatWeld true 1" } else { "nil nil nil false 0" };
            assert!(has(&lines, &format!("server print: {name}: {owners} | {sits}")), "{name}, {owners} | {sits}: {lines:#?}");
        }
    }
}

/// A client says again under a new grant what it said under one that ended while that was on its way, if the touch goes on: its character
/// was moved into a seat, or on top of one, by the server's scripts, was taken over and given back in one callback, or was welded to a
/// bigger body of the player's. Not of a touch that is over by then, and not what the server heard and didn't do.
#[test]
fn a_touch_that_goes_on_counts_under_the_new_grant() {
    for latency in ["1", "3", "6"] {
        let summary = run_pair(
            "seat-new-grant",
            &r##"
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local Storage = game:GetService("ReplicatedStorage")
local Latency = LATENCY
return {
    Server = function()
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local touch = Instance.new("RemoteEvent")
        touch.Name, touch.Parent = "Touch", Storage
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(800, 2, 60), Vector3.new(0, -1, 0), workspace
        local model = player.Character or player.CharacterAdded:Wait()
        local root, h = model:WaitForChild("HumanoidRootPart"), model:WaitForChild("Humanoid")
        touch.OnServerEvent:Wait()
        local function frames(count)
            for _ = 1, count do RunService.Heartbeat:Wait() end
        end
        for at, case in { "in it", "every frame", "given back", "welded on", "away again", "above it" } do
            h.Sit = false
            model:PivotTo(CFrame.new(0, 3.2, 0))
            task.wait(.5)
            local solid = case == "above it"
            local chair = Instance.new("Seat")
            chair.Name, chair.Anchored, chair.CanCollide = "Chair", true, solid
            chair.Size, chair.CFrame = Vector3.new(4, 1, 4), CFrame.new(40 * at, if solid then .5 else 3.2, 0)
            chair.Parent = workspace
            local big = Instance.new("Part")
            big.Name, big.Size, big.CanCollide, big.Position = "Big", Vector3.one * 6, false, Vector3.new(0, 20, 20)
            big.RootPriority = 127
            local still = Instance.new("BodyVelocity")
            still.Velocity, still.MaxForce, still.Parent = Vector3.zero, Vector3.one * 1e9, big
            big.Parent = workspace
            big:SetNetworkOwner(player)
            task.wait(.5)
            local there = CFrame.new(40 * at, if solid then 1 + root.Position.Y else 3.2, 0)
            local before, seated = root:GetNetworkOwner() == player, 0
            chair:GetPropertyChangedSignal("Occupant"):Connect(function() seated += if chair.Occupant then 1 else 0 end)
            local during = "-"
            if case == "given back" or case == "welded on" then
                -- (the client hears of it after Latency frames, and its word is here after as many again)
                touch:FireClient(player)
                if Latency > 1 then frames(Latency + 1) end
                during = tostring(chair.Occupant)
                if case == "given back" then
                    root:SetNetworkOwner(nil)
                    root:SetNetworkOwner(player)
                else
                    big.CFrame = root.CFrame * CFrame.new(0, 10, 0)
                    local weld = Instance.new("WeldConstraint")
                    weld.Part0, weld.Part1, weld.Parent = big, root, big
                    during ..= ` {root.AssemblyRootPart}`
                end
            else
                model:PivotTo(there)
                if case == "away again" then
                    -- (Heartbeat still comes in this frame, and only the next one's changes go out on their own)
                    frames(2)
                    model:PivotTo(CFrame.new(0, 3.2, 0))
                elseif case == "every frame" then
                    for i = 1, 40 do
                        frames(1)
                        if not h.Sit then root.CFrame = there * CFrame.Angles(0, i / 100, 0) end
                    end
                    during = tostring(chair.Occupant)
                end
            end
            task.wait(.7)
            print(`{case}: {before} {during} | {chair.Occupant} {h.SeatPart} {chair:FindFirstChild("SeatWeld")} {h.Sit} {seated}`)
            big:Destroy()
            if solid then
                -- (it stays on the seat as it gets up, and nobody sits down there by touch for three seconds)
                h.Sit = false
                task.wait(3.5)
                print("got up:", chair.Occupant, (root.Position - there.Position).Magnitude < 1)
                root.CFrame *= CFrame.Angles(0, .5, 0)
                task.wait(.5)
                print("turned:", chair.Occupant, (root.Position - there.Position).Magnitude < 1)
            end
            h.Sit = false
            task.wait(.1)
            chair:Destroy()
        end
    end,
    Client = function()
        local model = Players.LocalPlayer.Character or Players.LocalPlayer.CharacterAdded:Wait()
        local touch = Storage:WaitForChild("Touch")
        touch.OnClientEvent:Connect(function() workspace.Chair.CFrame = model:WaitForChild("HumanoidRootPart").CFrame end)
        touch:FireServer()
    end,
}
"##.replace("LATENCY", latency),
            None, &["--physics", "on", "--seconds", "20", "--latency", latency],
        );
        let lines = lines(&summary);
        for (case, during) in [
            ("in it", "-"), ("every frame", if latency == "1" { "Humanoid" } else { "nil" }), ("given back", "nil"), ("welded on", "nil Big"), ("above it", "-"),
        ] {
            assert!(has(&lines, &format!("server print: {case}: true {during} | Humanoid Chair SeatWeld true 1")), "{case}, {latency}: {lines:#?}");
        }
        // (with 1 the word is here before the character is moved again)
        assert!(latency == "1" || has(&lines, "server print: away again: true - | nil nil nil false 0"), "{latency}: {lines:#?}");
        assert!(has(&lines, "server print: got up: nil true") && has(&lines, "server print: turned: nil true"), "{latency}: {lines:#?}");
    }
}

/// A touch that is muted before the new grant is here isn't said again under it: `CanTouch` of the client's seat goes off in the frame it said
/// so in, or that of its character's parts, of a seat that one walks through, of a solid one and of one that is the character's floor. Switched
/// on again the touch begins anew and counts. Nor is one that is over while the seat is still the floor: that of a paw on the character that
/// leaves the seat, where the root, which can't touch, never landed on it, nor that of a root that could touch only later, when the seat came up to it,
/// nor that of a root that landed and isn't the root any more. Where the paw stays, its touch counts under the new grant.
#[test]
fn a_touch_muted_before_the_new_grant_isnt_said_again() {
    for latency in ["3", "6"] {
        let summary = run_pair(
            "seat-muted-touch",
            &r##"
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local Storage = game:GetService("ReplicatedStorage")
return {
    Server = function()
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local touch = Instance.new("RemoteEvent")
        touch.Name, touch.Parent = "Touch", Storage
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(1200, 2, 60), Vector3.new(0, -1, 0), workspace
        local model = player.Character or player.CharacterAdded:Wait()
        local root, h = model:WaitForChild("HumanoidRootPart"), model:WaitForChild("Humanoid")
        touch.OnServerEvent:Wait()
        for at, case in { "left on", "seat off", "limbs off", "solid left on", "solid seat off", "solid limbs off", "floor left on", "floor seat off", "floor limbs off", "floor paw stays", "floor paw leaves", "floor root leaves", "floor root replaced" } do
            h.Sit = false
            model:PivotTo(CFrame.new(40 * at, 3.2, 0))
            local chair = Instance.new("Seat")
            chair.Name, chair.Anchored, chair.CanCollide, chair.Material = "Chair", true, case:find("floor") ~= nil or case:find("solid") ~= nil, Enum.Material.Neon
            chair.Size, chair.CFrame, chair.Parent = Vector3.new(4, 1, 4), CFrame.new(0, 60, 0), workspace
            task.wait(.7)
            local before = root:GetNetworkOwner() == player
            -- (the client says so after LATENCY frames, and its word is here after as many again)
            touch:FireClient(player, case)
            for _ = 1, LATENCY + if case:find("root leaves") then 3 else 1 do RunService.Heartbeat:Wait() end
            local during = chair.Occupant
            root:SetNetworkOwner(nil)
            root:SetNetworkOwner(player)
            local after = root:GetNetworkOwner() == player
            task.wait(.5)
            print(`{case}: {before} {during} {after} | {chair.Occupant} {h.Sit}`)
            touch:FireClient(player, "on")
            task.wait(.5)
            print(`{case}, on again: {chair.Occupant} {h.Sit}`)
            h.Sit = false
            task.wait(.1)
            chair:Destroy()
        end
    end,
    Client = function()
        local model = Players.LocalPlayer.Character or Players.LocalPlayer.CharacterAdded:Wait()
        local root = model:WaitForChild("HumanoidRootPart")
        local touch = Storage:WaitForChild("Touch")
        touch.OnClientEvent:Connect(function(case)
            local chair = workspace.Chair
            local function set(parts, on)
                for _, part in parts do if part:IsA("BasePart") then part.CanTouch = on end end
            end
            if case == "on" then
                if root.Name == "Before" then
                    model.HumanoidRootPart:Destroy()
                    root.Name = "HumanoidRootPart"
                end
                if model:FindFirstChild("Paw") then model.Paw:Destroy() end
                set(model:GetChildren(), true)
                set({ chair }, true)
                return
            end
            local hold = Instance.new("Weld")
            if case:find("paw") or case:find("root") then set(model:GetChildren(), false) end
            if case:find("replaced") then
                root.CanTouch = true
                local spare = Instance.new("Part")
                spare.Name, spare.Size, spare.CanCollide, spare.CanTouch, spare.Massless = "Spare", root.Size, false, false, true
                hold.Part0, hold.Part1 = root, spare
                hold.Parent, spare.Parent = spare, model
            end
            if case:find("paw") then
                -- (the only part that can touch: from 0.5 below the floor's top to 0.5 above it)
                local paw = Instance.new("Part")
                paw.Name, paw.Size, paw.CanCollide, paw.Massless = "Paw", Vector3.one, false, true
                hold.Part0, hold.Part1, hold.C0 = root, paw, CFrame.new(0, -root.Position.Y, 0)
                hold.Parent, paw.Parent = paw, model
            end
            -- (as a floor it is a little higher than the one there is. A character that sleeps wouldn't notice it)
            root.AssemblyLinearVelocity = Vector3.new(0, -.1, 0)
            chair.CFrame = if case:find("floor") then CFrame.new(root.Position.X, -.4, 0) else root.CFrame
            RunService.PostSimulation:Wait()
            if case:find("limbs off") then set(model:GetChildren(), false) elseif case:find("seat off") then set({ chair }, false) end
            if case:find("paw leaves") then hold.C0 = CFrame.new(0, 6, 0) end
            if case:find("replaced") then
                -- (landed, and said so a step later)
                while model.Humanoid.FloorMaterial ~= chair.Material do RunService.PostSimulation:Wait() end
                RunService.PostSimulation:Wait()
                root.Name, model.Spare.Name = "Before", "HumanoidRootPart"
            end
            if case:find("root leaves") then
                RunService.PostSimulation:Wait()
                print("floor:", model.Humanoid.FloorMaterial.Name)
                root.CanTouch = true
                -- (the seat comes up to the root for a step and is the floor all along: a character put into it would land on it again)
                local up, low = model:GetPivot(), chair.CFrame
                chair.CFrame = low + Vector3.new(0, root.Position.Y - root.Size.Y / 2 - .48 - low.Y, 0)
                RunService.PostSimulation:Wait()
                chair.CFrame = low
                model:PivotTo(up)
                root.AssemblyLinearVelocity = Vector3.zero
            end
        end)
        touch:FireServer()
    end,
}
"##.replace("LATENCY", latency),
            None, &["--physics", "on", "--seconds", "28", "--latency", latency],
        );
        let lines = lines(&summary);
        for (seats, case, says) in [
            (["", "solid ", "floor "].as_slice(), "left on", "Humanoid true"), (&["", "solid ", "floor "], "seat off", "nil false"), (&["", "solid ", "floor "], "limbs off", "nil false"),
            (&["floor "], "paw stays", "Humanoid true"), (&["floor "], "paw leaves", "nil false"), (&["floor "], "root leaves", "nil false"), (&["floor "], "root replaced", "nil false"),
        ] {
            assert!(has(&lines, "client print: floor: Neon"), "{latency}: the root's touch comes before the seat is its floor: {lines:#?}");
            for seat in seats {
                for wanted in [format!("{seat}{case}: true nil true | {says}"), format!("{seat}{case}, on again: Humanoid true")] {
                    assert!(has(&lines, &format!("server print: {wanted}")), "{latency}, {wanted}: {lines:#?}");
                }
            }
        }
    }
}

/// A side that takes a body over sits it down on the seat it touches already, though Touched isn't heard again: the server a client's
/// NPC, and a player's client its own character. The touch then goes on and seats nobody; a new one does. A side that moves the seat itself
/// has seen the touch all along, and seats nobody as it takes the body over
/// (Studio 0.751: tools/parity/probes/loopback/studio_seat_touch_sides.luau and studio_seat_touch_again.luau).
#[test]
fn a_side_that_takes_a_body_over_sits_it_down_on_the_seat_it_touches() {
    let summary = run_pair(
        "seat-taken-over",
        r##"
local Players = game:GetService("Players")
return {
    Server = function()
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(400, 2, 60), Vector3.new(0, -1, 0), workspace
        local model = player.Character or player.CharacterAdded:Wait()
        local own = model:WaitForChild("Humanoid")
        local dummy = Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
        dummy.Name, dummy.Parent = "Dummy", workspace
        dummy:PivotTo(CFrame.new(40, 3.2, 0))
        model:PivotTo(CFrame.new(40, 3.2, 10))
        task.wait(.5)
        local function seat(at)
            local made = Instance.new("Seat")
            made.Anchored, made.CanCollide, made.Size, made.CFrame, made.Parent = true, false, Vector3.one, at, workspace
            return made
        end
        local root, h = dummy.HumanoidRootPart, dummy.Humanoid
        root:SetNetworkOwner(player)
        task.wait(.3)
        local chair, heard = seat(root.CFrame), 0
        chair.Touched:Connect(function() heard += 1 end)
        task.wait(.4)
        print("a client's", chair.Occupant == h, heard > 0)
        heard = 0
        root:SetNetworkOwner(nil)
        task.wait(.4)
        print("taken over", chair.Occupant == h, heard > 0)
        h.Sit = false
        task.wait(3.3)
        print("stays", chair.Occupant == h)
        local spot = root.CFrame
        dummy:PivotTo(spot * CFrame.new(0, 0, 12))
        task.wait(.3)
        dummy:PivotTo(spot)
        task.wait(.3)
        print("comes back", chair.Occupant == h)
        h.Sit = false
        task.wait(.1)
        chair:Destroy()
        -- a loose seat: the side that moves it has seen the touch all along
        for _, case in { { "the server's", nil }, { "the player's", player } } do
            task.wait(.2)
            root:SetNetworkOwner(player)
            task.wait(.3)
            chair = seat(root.CFrame)
            local force = Instance.new("VectorForce")
            force.Attachment0, force.RelativeTo, force.Force = Instance.new("Attachment", chair), Enum.ActuatorRelativeTo.World, Vector3.new(0, chair.Mass * workspace.Gravity, 0)
            force.ApplyAtCenterOfMass, force.Parent = true, chair
            chair.Anchored = false
            chair:SetNetworkOwner(case[2])
            task.wait(.4)
            local before = chair.Occupant == h
            root:SetNetworkOwner(nil)
            task.wait(.4)
            print(`{case[1]} loose seat {before} {chair.Occupant == h} {(chair.Position - root.Position).Magnitude < 2}`)
            h.Sit = false
            task.wait(.1)
            chair:Destroy()
        end
        -- (the other way round)
        root = model.HumanoidRootPart
        root:SetNetworkOwner(nil)
        task.wait(.3)
        own:SetStateEnabled(Enum.HumanoidStateType.Seated, false)
        chair = seat(root.CFrame)
        task.wait(.3)
        print("the server's", chair.Occupant == own)
        root:SetNetworkOwner(player)
        task.wait(.4)
        print("given back", chair.Occupant == own)
    end,
    Client = function() end,
}
"##,
        None, &["--physics", "on", "--seconds", "12"],
    );
    let lines = lines(&summary);
    for wanted in ["a client's false true", "taken over true false", "stays false", "comes back true", "the server's loose seat false false true", "the player's loose seat false true true", "the server's false", "given back true"] {
        assert!(has(&lines, &format!("server print: {wanted}")), "{wanted}: {lines:#?}");
    }
}

/// The side that moves the seat seats an anchored player, by its own Seated switch and its own Disabled; one that isn't anchored goes by
/// its client whoever moves the seat (Studio 0.751: tools/parity/probes/loopback/studio_seat_touch_sides.luau).
#[test]
fn an_anchored_player_goes_by_the_side_that_moves_the_seat() {
    let summary = run_pair(
        "seat-anchored-player",
        r##"
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local SEATED = Enum.HumanoidStateType.Seated
return {
    Server = function()
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local step = Instance.new("RemoteEvent")
        step.Name, step.Parent = "Step", Storage
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(800, 2, 60), Vector3.new(1000, -1, 0), workspace
        local model = player.Character or player.CharacterAdded:Wait()
        local root, h = model:WaitForChild("HumanoidRootPart"), model:WaitForChild("Humanoid")
        step.OnServerEvent:Wait()
        local x = 700
        local function case(name, anchored, owner, server, client, disabled)
            x += 20
            root.CFrame, root.AssemblyLinearVelocity = CFrame.new(x, 3.5, 0), Vector3.zero
            h:SetStateEnabled(SEATED, server)
            step:FireClient(player, "Seated", client)
            task.wait(.2)
            root.Anchored = anchored
            local chair = Instance.new("Seat")
            chair.Name, chair.Anchored, chair.CanCollide, chair.Size, chair.CFrame = "Chair", true, false, Vector3.one, root.CFrame * CFrame.new(0, 0, 5)
            chair.Parent = workspace
            local push = Instance.new("BodyVelocity")
            push.Velocity, push.MaxForce, push.Parent = Vector3.new(0, 0, -10), Vector3.one * 1e6, chair
            task.wait(.1)
            if disabled then step:FireClient(player, "Disabled", true) task.wait(.1) end
            chair.Anchored = false
            chair:SetNetworkOwner(owner)
            task.wait(.7)
            print(name, chair.Occupant == h, h.SeatPart == chair)
            -- (in the state Seated on the server before it gets up, or no client's word would seat it again)
            h:SetStateEnabled(SEATED, true)
            task.wait(.2)
            root.Anchored = false
            h.Sit = false
            task.wait(.1)
            chair:Destroy()
        end
        case("server's seat, server off", true, nil, false, true)
        case("server's seat, client off", true, nil, true, false)
        case("server's seat, client Disabled", true, nil, true, true, true)
        case("client's seat, server off", true, player, false, true)
        case("client's seat, client off", true, player, true, false)
        case("client's seat, client Disabled", true, player, true, true, true)
        case("loose, server off", false, nil, false, true)
        case("loose, client off", false, nil, true, false)
    end,
    Client = function()
        local model = Players.LocalPlayer.Character or Players.LocalPlayer.CharacterAdded:Wait()
        local h = model:WaitForChild("Humanoid")
        local step = Storage:WaitForChild("Step")
        step.OnClientEvent:Connect(function(what, value)
            if what == "Seated" then h:SetStateEnabled(SEATED, value) else workspace.Chair.Disabled = value end
        end)
        step:FireServer()
    end,
}
"##,
        None, &["--physics", "on", "--seconds", "16"],
    );
    let lines = lines(&summary);
    for (wanted, sits) in [("server's seat, server off", false), ("server's seat, client off", true), ("server's seat, client Disabled", true),
        ("client's seat, server off", true), ("client's seat, client off", false), ("client's seat, client Disabled", false),
        ("loose, server off", true), ("loose, client off", false)] {
        assert!(has(&lines, &format!("server print: {wanted} {sits} {sits}")), "{wanted}: {lines:#?}");
    }
}

/// The server senses the floor under a client-driven rider, and seats it when its client says that it touched a seat.
#[test]
fn the_server_senses_the_local_characters_floor_and_seats_it() {
    let summary = run_pair(
        "character-owner-seat",
        r##"
local Players = game:GetService("Players")
return {
    Server = function()
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        Players.CharacterAutoLoads = false
        local floor = Instance.new("Part")
        floor.Anchored = true
        floor.Size = Vector3.new(128, 1, 128)
        floor.Position = Vector3.new(0, -.5, 0)
        floor.Material = Enum.Material.Concrete
        floor.Parent = workspace
        player:LoadCharacter()
        local model = player.Character
        local root = model.HumanoidRootPart
        local h = model.Humanoid
        task.wait(1.5)
        assert(root:GetNetworkOwner() == player and h.FloorMaterial == Enum.Material.Concrete, "server did not sense the owner's floor")
        local chair = Instance.new("Seat")
        chair.Anchored = true
        chair.Size = Vector3.new(8, 1, 8)
        chair.Position = Vector3.new(root.Position.X, -.5, root.Position.Z)
        chair.Parent = workspace
        floor:Destroy()
        task.wait(.5)
        assert(chair.Occupant == h and h.SeatPart == chair and chair:FindFirstChild("SeatWeld"), "owner reached seat without a server weld")
        h.Sit = false
        chair:Destroy()
        h.BreakJointsOnDeath = false
        local deaths = 0
        h.Died:Connect(function() deaths += 1 end)
        h.Health = 0
        task.wait(.5)
        assert(h:GetState() == Enum.HumanoidStateType.Dead and deaths == 1, "late movement changed the dead character's state")
        print("verified floor, seat and death")
    end,
    Client = function() end,
}
"##,
        None, &["--physics", "on", "--seconds", "6", "--latency", "3"],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "server print: verified floor, seat and death"), "{lines:?}");
}

/// `--receive-buffer`: a client shows a body the server simulates some frames late, and the server one the client
/// simulates; without it each side shows the other's motion a frame or so after it was sent. The delays are r-engine's own,
/// unverified in Studio (world/ownership.rs).
#[test]
fn a_receive_buffer_shows_the_other_sides_bodies_late() {
    let harness = r##"
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
-- (frames from `from` until `part` has moved in this side's view)
local function framesUntilMoved(part, from)
    local frames = 0
    while part.Position == from do
        RunService.Heartbeat:Wait()
        frames += 1
    end
    return frames
end
return {
    Server = function()
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        workspace.Gravity = 0
        local go = Instance.new("RemoteEvent")
        go.Name = "Go"
        go.Parent = workspace
        local function part(name, x)
            local made = Instance.new("Part")
            made.Name = name
            made.Position = Vector3.new(x, 50, 0)
            made.Parent = workspace
            return made
        end
        local servers, clients = part("Servers", 0), part("Clients", 20)
        servers:SetNetworkOwner(nil)
        clients:SetNetworkOwner(player)
        task.wait(1)
        go:FireAllClients()
        servers.AssemblyLinearVelocity = Vector3.new(6, 0, 0)
        go.OnServerEvent:Wait()
        print("server saw the client's body move after " .. framesUntilMoved(clients, clients.Position))
    end,
    Client = function()
        local go = workspace:WaitForChild("Go")
        local servers, clients = workspace:WaitForChild("Servers"), workspace:WaitForChild("Clients")
        go.OnClientEvent:Wait()
        print("client saw the server's body move after " .. framesUntilMoved(servers, servers.Position))
        clients.AssemblyLinearVelocity = Vector3.new(6, 0, 0)
        go:FireServer()
    end,
}
"##;
    let seen = |extra: &[&str]| {
        let lines = lines(&run_pair("receive-buffer", harness, None, &[&["--physics", "on", "--seconds", "3"], extra].concat()));
        let after = |prefix: &str| {
            let line = lines.iter().find(|line| line.contains(prefix)).unwrap_or_else(|| panic!("{prefix}: {lines:?}"));
            line.rsplit(' ').next().unwrap().parse::<u32>().unwrap()
        };
        (after("client saw the server's body move after"), after("server saw the client's body move after"))
    };
    // (the event comes a frame after the server's step; the client then shows that step 9 frames after it arrived, and
    // the server shows the client's 13 frames after it arrived, a frame after the client sent it)
    assert_eq!(seen(&[]), (2, 2));
    assert_eq!(seen(&["--receive-buffer"]), (11, 15));
}

/// Automatic ownership by distance: a new part near a player's character goes to the player some frames after it is made, one
/// far away stays the server's, and a server write of the near part's velocity takes it back for a while. The frame counts are
/// r-engine's own, unverified in Studio (world/ownership.rs).
#[test]
fn a_part_near_a_character_goes_to_its_player() {
    let lines = lines(&run_pair(
        "auto-owner-distance",
        r##"
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
-- (PreSimulation steps until `check` holds: the phase the physics scenes note in)
local function frames(check)
    local count = 0
    while not check() do
        RunService.PreSimulation:Wait()
        count += 1
    end
    return count
end
return {
    Server = function()
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        Players.CharacterAutoLoads = false
        local floor = Instance.new("Part")
        floor.Anchored = true
        floor.Size = Vector3.new(256, 1, 256)
        floor.Position = Vector3.new(0, -.5, 0)
        floor.Parent = workspace
        player:LoadCharacter()
        local root = player.Character.HumanoidRootPart
        -- (the character spawns high above the floor: the parts go next to it once it stands)
        repeat RunService.Heartbeat:Wait() until root.Position.Y < 4
        task.wait(.2)
        RunService.PreSimulation:Wait()
        local function part(name, x)
            local made = Instance.new("Part")
            made.Name = name
            made.Size = Vector3.new(2, 1, 2)
            made.Position = Vector3.new(root.Position.X + x, .5, root.Position.Z)
            made.Parent = workspace
            return made
        end
        local near, far = part("Near", 8), part("Far", 60)
        local given = frames(function() return near:GetNetworkOwner() == player end)
        print("near went to the player after " .. given .. ", far stays the server's: " .. tostring(far:GetNetworkOwner() == nil))
        near.AssemblyLinearVelocity = Vector3.new(0, 5, 0)
        local taken = near:GetNetworkOwner() == nil
        local back = frames(function() return near:GetNetworkOwner() == player end)
        print("a velocity write took it back: " .. tostring(taken) .. ", the player's again after " .. back)
    end,
    Client = function() end,
}
"##,
        None, &["--physics", "on", "--seconds", "8"],
    ));
    assert!(has(&lines, "server print: near went to the player after 8, far stays the server's: true"), "{lines:?}");
    assert!(has(&lines, "server print: a velocity write took it back: true, the player's again after 181"), "{lines:?}");
}

/// A velocity the server writes keeps an automatic part from the player for a while, but for one the server gives to the player after it: that
/// one is the player's still once it was anchored and is loose again. One the server kept or gave back to automatic ownership is the
/// server's until those seconds are over (Studio 0.751: tools/parity/probes/loopback/given_after_write.luau).
#[test]
fn a_part_given_to_the_player_after_a_server_write_stays_the_players_once_it_was_anchored() {
    let lines = lines(&run_pair(
        "given-after-write",
        r##"
local Players = game:GetService("Players")
return {
    Server = function()
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        Players.CharacterAutoLoads = false
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(256, 1, 256), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacter()
        task.wait(1)
        local CALLS = {
            nothing = function() end,
            given = function(Part) Part:SetNetworkOwner(Player) end,
            kept = function(Part) Part:SetNetworkOwner(nil) end,
            automatic = function(Part) Part:SetNetworkOwnershipAuto() end,
            ["given, automatic"] = function(Part) Part:SetNetworkOwner(Player) Part:SetNetworkOwnershipAuto() end,
        }
        local At = 0
        for _, Name in { "nothing", "given", "kept", "automatic", "given, automatic" } do
            for _, Way in { "Anchored", "weld" } do
                At += 1
                local Part = Instance.new("Part")
                Part.Size, Part.Position, Part.Parent = Vector3.new(1, 1, 1), Vector3.new(At * 2 - 11, .5, 6), workspace
                task.spawn(function()
                    local Owners = {}
                    local function Note()
                        table.insert(Owners, if Part:GetNetworkOwner() == Player then "player" else "server")
                    end
                    task.wait(.5)
                    Note()
                    Part.AssemblyLinearVelocity = Vector3.new(0, 1, 0)
                    task.wait(.3)
                    Note()
                    CALLS[Name](Part)
                    task.wait(.3)
                    local Box, Anchor, Weld = Instance.new("Folder"), Instance.new("Part"), Instance.new("Weld")
                    if Way == "weld" then
                        Anchor.Anchored, Anchor.CanCollide, Anchor.CFrame = true, false, Part.CFrame
                        Weld.Part0, Weld.Part1, Weld.Parent, Anchor.Parent, Box.Parent = Anchor, Part, Box, Box, workspace
                    else
                        Part.Anchored = true
                    end
                    task.wait(.3)
                    Part.Anchored = false
                    Box:Destroy()
                    Note()
                    task.wait(.3)
                    Note()
                    task.wait(3)
                    Note()
                    print(`{Name}, {Way}: {table.concat(Owners, " ")}`)
                end)
            end
        end
        task.wait(5)
    end,
    Client = function() end,
}
"##,
        None, &["--physics", "on", "--seconds", "9"],
    ));
    for way in ["Anchored", "weld"] {
        for (call, owner) in [("nothing", "server"), ("given", "player"), ("kept", "server"), ("automatic", "server"), ("given, automatic", "player")] {
            let wanted = format!("server print: {call}, {way}: player server {owner} {owner} player");
            assert!(has(&lines, &wanted), "{wanted}: {lines:#?}");
        }
    }
}

/// The three seconds a server's write keeps an automatic part from the player start at the first write: a second one two seconds later doesn't
/// start them again, whether that part was all the player had or not (Studio 0.751: tools/parity/probes/loopback/written_again.luau).
#[test]
fn a_part_the_server_writes_to_twice_is_the_players_again_three_seconds_after_the_first() {
    let lines = lines(&run_pair(
        "written-again",
        r##"
local Players = game:GetService("Players")
return {
    Server = function()
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        Players.CharacterAutoLoads = false
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(512, 1, 512), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacter()
        local Root = Player.Character.HumanoidRootPart
        task.wait(1)
        Root:SetNetworkOwner(nil)
        local function Owner(Part)
            return if Part:GetNetworkOwner() == Player then "player" else "server"
        end
        local function Made(X)
            local Part = Instance.new("Part")
            Part.Size, Part.Position, Part.Parent = Vector3.new(1, 1, 1), Vector3.new(X, .5, 0), workspace
            return Part
        end
        for _, Other in { "nothing else", "a part far away" } do
            local Far = if Other == "nothing else" then nil else Made(180)
            if Far then
                Far:SetNetworkOwner(Player)
            end
            for _, Again in { false, true } do
                local Part = Made(10)
                task.wait(.5)
                local Seen = { Owner(Part) }
                Part.AssemblyLinearVelocity = Vector3.new(0, 5, 0)
                task.wait(2)
                table.insert(Seen, Owner(Part))
                if Again then
                    Part.AssemblyLinearVelocity = Vector3.new(0, 6, 0)
                end
                task.wait(.5)
                table.insert(Seen, Owner(Part))
                task.wait(1)
                table.insert(Seen, Owner(Part))
                print(`{Other}, {if Again then "twice" else "once"}: {table.concat(Seen, " ")}, the character the {Owner(Root)}'s, {if Far then Owner(Far) else "none"}`)
                Part:Destroy()
            end
        end
    end,
    Client = function() end,
}
"##,
        None, &["--physics", "on", "--seconds", "21"],
    ));
    for (other, far) in [("nothing else", "none"), ("a part far away", "player")] {
        for writes in ["once", "twice"] {
            let wanted = format!("server print: {other}, {writes}: player server server player, the character the server's, {far}");
            assert!(has(&lines, &wanted), "{wanted}: {lines:#?}");
        }
    }
}

/// A server's write to a part that just became automatic, because it was held still or by SetNetworkOwnershipAuto, all in one callback:
/// if a script had it as a player's, it is the server's at once and for three seconds. One written before, or the server's already, isn't
/// held back (Studio 0.751: tools/parity/probes/loopback/held_then_written.luau).
#[test]
fn a_part_written_as_it_becomes_automatic_is_the_servers_at_once() {
    let lines = lines(&run_pair(
        "held-then-written",
        r##"
local Players = game:GetService("Players")
return {
    Server = function()
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        Players.CharacterAutoLoads = false
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(256, 1, 256), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacter()
        task.wait(1)
        local WAYS = {
            anchored = function(Part)
                Part.Anchored = true
                Part.Anchored = false
            end,
            welded = function(Part)
                local Anchor, Weld = Instance.new("Part"), Instance.new("Weld")
                Anchor.Anchored, Anchor.CanCollide, Anchor.CFrame, Anchor.Parent = true, false, Part.CFrame, workspace
                Weld.Part0, Weld.Part1, Weld.Parent = Anchor, Part, Anchor
                Weld:Destroy()
                Anchor:Destroy()
            end,
            automatic = function(Part)
                Part:SetNetworkOwnershipAuto()
            end,
        }
        local At = 0
        for Name, Way in WAYS do
            for _, Case in { "player: way, write", "player: write, way", "player: server, way, write", "server: way, write", "server: player, way, write" } do
                At += 1
                local Part = Instance.new("Part")
                Part.Size, Part.Position, Part.Parent = Vector3.new(1, 1, 1), Vector3.new((At % 8) * 2 - 8, .5, if At > 7 then 6 else 8), workspace
                task.spawn(function()
                    local Seen = {}
                    local function Note()
                        table.insert(Seen, (if Part:GetNetworkOwner() == Player then "player" else "server") .. (if Part:GetNetworkOwnershipAuto() then "*" else ""))
                    end
                    task.wait(.3)
                    local First, Steps = Case:match("^(%a+): (.+)$")
                    Part:SetNetworkOwner(if First == "player" then Player else nil)
                    task.wait(.3)
                    Note()
                    for Step in Steps:gmatch("%a+") do
                        if Step == "way" then
                            Way(Part)
                        elseif Step == "write" then
                            Part.AssemblyLinearVelocity = Vector3.new(0, 1, 0)
                        else
                            Part:SetNetworkOwner(if Step == "player" then Player else nil)
                        end
                    end
                    Note()
                    task.wait(.3)
                    Note()
                    task.wait(1.2)
                    Note()
                    task.wait(2)
                    Note()
                    print(`{Name}, {Case}: {table.concat(Seen, " ")}`)
                end)
            end
        end
        task.wait(5)
    end,
    Client = function() end,
}
"##,
        None, &["--physics", "on", "--seconds", "9"],
    ));
    for way in ["anchored", "welded", "automatic"] {
        for (case, owners) in [
            ("player: way, write", "player server* server* server* player*"),
            ("player: write, way", "player player* player* player* player*"),
            ("player: server, way, write", "player server* player* player* player*"),
            ("server: way, write", "server server* player* player* player*"),
            ("server: player, way, write", "server server* server* server* player*"),
        ] {
            let wanted = format!("server print: {way}, {case}: {owners}");
            assert!(has(&lines, &wanted), "{wanted}: {lines:#?}");
        }
    }
}

/// The Workspace's parts beside a player's character are that player's also while the character is in a WorldModel, loose or anchored: they
/// go by where it is (Studio 0.751: tools/parity/probes/loopback/owner_near_world_model.luau).
#[test]
fn a_character_in_a_world_model_still_gets_the_workspaces_parts_beside_it() {
    let lines = lines(&run_pair(
        "near-world-model",
        r##"
local Players = game:GetService("Players")
return {
    Server = function()
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        Players.CharacterAutoLoads = false
        for _, X in { 0, 3000 } do
            local Floor = Instance.new("Part")
            Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(60, 1, 60), Vector3.new(X, -.5, 0), workspace
        end
        local World = Instance.new("WorldModel", workspace)
        Player:LoadCharacter()
        task.wait(1)
        local Character = Player.Character
        local Root = Character.HumanoidRootPart
        local Height = Root.Position.Y
        for _, Step in {
            { "loose, in the WorldModel", function() Character.Parent = World end },
            { "loose, moved there", function() Character:PivotTo(CFrame.new(3000, Height, 0)) end },
            { "anchored, in the Workspace", function() Character.Parent, Root.Anchored = workspace, true end },
            { "anchored, in the WorldModel", function() Character.Parent = World end },
            { "anchored, moved there", function() Character:PivotTo(CFrame.new(0, Height, 0)) end },
        } do
            Step[2]()
            local Parts, Owners = {}, {}
            for At, X in { 0, 3000 } do
                Parts[At] = Instance.new("Part")
                Parts[At].Size, Parts[At].Position, Parts[At].Parent = Vector3.new(2, 2, 2), Vector3.new(X + 10, 1, 0), workspace
            end
            task.wait(1)
            for At, Part in Parts do
                Owners[At] = if Part:GetNetworkOwner() == Player then "player" else "server"
                Part:Destroy()
            end
            print(`{Step[1]}: {table.concat(Owners, " ")}`)
        end
    end,
    Client = function() end,
}
"##,
        None, &["--physics", "on", "--seconds", "9"],
    ));
    for wanted in ["loose, in the WorldModel: player server", "loose, moved there: server player", "anchored, in the Workspace: server player",
        "anchored, in the WorldModel: server player", "anchored, moved there: player server"] {
        assert!(has(&lines, &format!("server print: {wanted}")), "{wanted}: {lines:#?}");
    }
}

/// A local character can send motion upstream. The other client's write to the same copy must stay local.
#[test]
fn the_characters_owner_drives_its_server_and_observer_copies() {
    let summary = run_pair(
        "character-owner",
        r##"
local Players = game:GetService("Players")
local function moving(Root)
    return Root.Position.X > 1 and math.abs(Root.AssemblyLinearVelocity.X - 8) < .01
end
return {
    Server = function()
        workspace.Gravity = 0
        Players.CharacterAutoLoads = false
        local Owner = Players:GetPlayerByUserId(41) or Players.PlayerAdded:Wait()
        local Model = Instance.new("Model")
        Model.Name = "OwnedTest"
        local Root = Instance.new("Part")
        Root.Name = "HumanoidRootPart"
        Root.CanCollide = false
        Root.Position = Vector3.new(0, 100, 0)
        Root.Parent = Model
        Model.PrimaryPart = Root
        local Carrier = Instance.new("Part")
        Carrier.Name = "Carrier"
        Carrier.Size = Root.Size
        Carrier.CFrame = Root.CFrame
        Carrier.CanCollide = false
        Carrier.RootPriority = 127
        Carrier.Parent = Model
        local Weld = Instance.new("WeldConstraint")
        Weld.Part0 = Carrier
        Weld.Part1 = Root
        Weld.Parent = Model
        local H = Instance.new("Humanoid")
        H.RequiresNeck = false
        H.EvaluateStateMachine = false
        H.Parent = Model
        Model.Parent = workspace
        Owner.Character = Model
        task.wait(.25)
        assert(Root.AssemblyRootPart == Carrier and Root:GetNetworkOwnershipAuto() and Root:GetNetworkOwner() == Owner)
        task.wait(1)
        assert(moving(Root), "server did not receive the owner's motion")
        assert(H.MoveDirection.Z == -1, "server did not receive the owner's last move")
        Carrier.CFrame += Vector3.new(0, 0, 24)
        task.wait(.5)
        assert(math.abs(Root.Position.Z - 24) < .01, "a queued owner pose undid the server teleport")
        Root:SetNetworkOwner(nil)
        Root.AssemblyLinearVelocity = Vector3.zero
        local X = Root.Position.X
        task.wait(.5)
        assert(math.abs(Root.Position.X - X) < .01 and Root.AssemblyLinearVelocity.X == 0, "former owner overwrote the handoff")
        print("verified server")
    end,
    Client = function()
        local Root = workspace:WaitForChild("OwnedTest"):WaitForChild("HumanoidRootPart")
        task.wait(.35)
        local Mine = Players.LocalPlayer.UserId == 41
        Root.AssemblyLinearVelocity = Vector3.new(if Mine then 8 else -60, 0, 0)
        if Mine then
            local H = Root.Parent.Humanoid
            H:Move(Vector3.xAxis)
            game:GetService("RunService").Heartbeat:Wait()
            H:Move(-Vector3.zAxis)
            for _ = 1, 10 do
                game:GetService("RunService").Heartbeat:Wait()
                assert(H.MoveDirection.Z == -1, "the owner received its earlier move as a new command")
            end
        end
        task.wait(if Mine then .5 else .7)
        assert(moving(Root), "observer or owner disagrees with the moving root")
        task.wait(.55)
        assert(math.abs(Root.Position.Z - 24) < .01, "server teleport was lost in pose replication")
        task.wait(.45)
        Root.AssemblyLinearVelocity = Vector3.new(-40, 0, 0)
        task.wait(.4)
        assert(math.abs(Root.AssemblyLinearVelocity.X) < .01, "server ownership did not restore the replica velocity")
        print("verified client")
    end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "4", "--latency", "4", "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#],
    );
    let lines = lines(&summary);
    for marker in ["server print: verified server", "client[41] print: verified client", "client[93] print: verified client"] {
        assert!(has(&lines, marker), "{lines:?}");
    }
}

/// Workspace:GetNumAwakeParts counts what each side simulates (r-engine's rule, unverified in Studio: world/ownership.rs): the
/// server its own assemblies, a client those it owns and its local parts, never another owner's. An assembly handed to another
/// owner still counts on the frame of the handover, on the server and on the client it reaches, and drops at the next; one taken
/// over counts at once.
#[test]
fn each_side_counts_the_awake_parts_it_simulates() {
    let summary = run_pair(
        "awake-owners",
        r##"
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
-- `count` 1-stud cubes welded in a row at lane z, drifting at 3 stud/s (awake), owned by `owner`
local function group(count, z, owner)
    local root
    for i = 1, count do
        local Part = Instance.new("Part")
        Part.Size, Part.Position, Part.Parent = Vector3.one, Vector3.new(i * 1.5, 20, z), workspace
        if root then
            local Weld = Instance.new("WeldConstraint")
            Weld.Part0, Weld.Part1, Weld.Parent = root, Part, root
        else
            root = Part
        end
    end
    root.AssemblyLinearVelocity = Vector3.new(3, 0, 0)
    root:SetNetworkOwner(owner)
    return root
end
local function step(n)
    while workspace:GetAttribute("Step") ~= n do RunService.Heartbeat:Wait() end
end
return {
    Server = function()
        workspace.Gravity = 0
        Players.CharacterAutoLoads = false
        while not (Players:GetPlayerByUserId(41) and Players:GetPlayerByUserId(93)) do RunService.Heartbeat:Wait() end
        local First, Second = Players:GetPlayerByUserId(41), Players:GetPlayerByUserId(93)
        local Mine = group(1, 0, nil)
        group(2, 20, First)
        group(4, 40, Second)
        task.wait(.25)
        assert(workspace:GetNumAwakeParts() == 1, "the server counts only its own assembly")
        workspace:SetAttribute("Step", 1)
        task.wait(.25)
        -- (the changes come before a frame's physics, like the handler of a client's request)
        RunService.PreSimulation:Wait()
        Mine:SetNetworkOwner(First)
        workspace:SetAttribute("Step", 2)
        RunService.Heartbeat:Wait()
        assert(workspace:GetNumAwakeParts() == 1, "the server still steps a handed-over assembly on the frame of the handover")
        RunService.Heartbeat:Wait()
        assert(workspace:GetNumAwakeParts() == 0, "a handed-over assembly leaves the server at the end of that frame")
        task.wait(.25)
        RunService.PreSimulation:Wait()
        Mine:SetNetworkOwner(nil)
        workspace:SetAttribute("Step", 3)
        RunService.Heartbeat:Wait()
        assert(workspace:GetNumAwakeParts() == 1, "an assembly taken back counts at once")
        print("verified server")
    end,
    Client = function()
        local First = Players.LocalPlayer.UserId == 41
        local Local = Instance.new("Part")
        Local.Position, Local.Parent = Vector3.new(0, 20, 60), workspace
        Local.AssemblyLinearVelocity = Vector3.new(3, 0, 0)
        step(1)
        assert(workspace:GetNumAwakeParts() == (if First then 3 else 5), `{workspace:GetNumAwakeParts()}: owned and local parts only`)
        step(2)
        assert(workspace:GetNumAwakeParts() == (if First then 4 else 5), "a handover counts on the frame it arrives")
        step(3)
        assert(workspace:GetNumAwakeParts() == (if First then 4 else 5), "the client still steps a taken-back assembly on the frame the change arrives")
        RunService.Heartbeat:Wait()
        assert(workspace:GetNumAwakeParts() == (if First then 3 else 5), "a taken-back assembly leaves the client at the end of that frame")
        print("verified client")
    end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "2", "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#],
    );
    let lines = lines(&summary);
    for marker in ["server print: verified server", "client[41] print: verified client", "client[93] print: verified client"] {
        assert!(has(&lines, marker), "{lines:?}");
    }
}

/// A roster entry's `joinAt` with no harness: its player joins the session in progress at that time of the server's, with the join
/// a client at the start gets: its Player enters the server's Players then (PlayerAdded on the server and on the client that joined
/// before), it is sent the world as the server has it then (a value the server changed before), its own LocalScripts start (its
/// StarterPlayerScripts' copies, and its character's once it spawns) and it takes the server's changes from then on
#[test]
fn a_roster_client_with_a_join_time_joins_the_session_in_progress() {
    let root = scratch("late-join");
    for (path, text) in [
        (
            "ServerScriptService/Main.server.luau",
            "local Players = game:GetService('Players') \
             Players.PlayerAdded:Connect(function(P) print(string.format('added %s %.1f %d', P.Name, time(), #Players:GetPlayers())) \
               P.CharacterAdded:Connect(function() print('character', P.Name) end) end) \
             local V = Instance.new('StringValue') V.Name = 'State' V.Value = 'start' V.Parent = game:GetService('ReplicatedStorage') \
             task.wait(0.5) V.Value = 'changed before' \
             task.wait(1.5) V.Value = 'changed after'",
        ),
        (
            "StarterPlayer/StarterPlayerScripts/Main.client.luau",
            "local Players = game:GetService('Players') local Me = Players.LocalPlayer \
             local State = game:GetService('ReplicatedStorage'):WaitForChild('State') \
             print(string.format('local %s sees %s with %d players', Me.Name, State.Value, #Players:GetPlayers())) \
             Players.PlayerAdded:Connect(function(P) print(string.format('%s saw %s join at %.1f', Me.Name, P.Name, time())) end) \
             State.Changed:Connect(function(Value) print(Me.Name, 'took', Value) end)",
        ),
        ("StarterPlayer/StarterCharacterScripts/Body.client.luau", "print('character script', game:GetService('Players').LocalPlayer.Name, script.Parent.Name)"),
    ] {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let roster = r#"[{"identity":{"userId":1,"name":"A"}},{"identity":{"userId":2,"name":"B"},"joinAt":1}]"#;
    let words: Vec<String> = ["--roots", &root.to_string_lossy(), "--seconds", "4", "--run-context", "loopback", "--client-profile", roster].iter().map(|s| s.to_string()).collect();
    let summary = run::run_only(&run::parse(&words, false).unwrap(), &Host::default()).unwrap();
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    let at = |wanted: &str| lines.iter().position(|line| line == wanted).unwrap_or_else(|| panic!("{wanted}: {lines:#?}"));
    // the server hears B come in at its join time, with A already there; A hears it too
    // (A joined after the server's 6 frames alone, its clock beside the server's)
    at("server print: added A 0.1 1");
    at("server print: added B 1.0 2");
    at("client[1] print: A saw B join at 1.0");
    // B's own LocalScript runs once, at its join, in the world as the server had it (A's change at 0.5 already there)
    assert_eq!(lines.iter().filter(|line| line.starts_with("client[2] print: local ")).count(), 1, "{lines:#?}");
    assert!(at("client[2] print: local B sees changed before with 2 players") > at("client[1] print: A took changed before"), "{lines:#?}");
    // and the server's changes after its join reach it as they reach A
    at("client[1] print: A took changed after");
    at("client[2] print: B took changed after");
    assert!(!has(&lines, "client[2] print: B took changed before"), "{lines:#?}");
    // its character spawns on the server and its character script runs on it
    at("server print: character B");
    at("client[2] print: character script B B");
    assert!(!lines.iter().any(|line| line.contains("never joined")), "{lines:#?}");
}

/// Entire trees join as groups. Two sessions per layout in join-subtrees and join-cohorts,
/// Studio 0.751. Varying the number of siblings added before the tree moves the boundary.
#[test]
fn late_roster_client_copies_incoming_trees_in_runs() {
    let harness = r##"
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local function Add(parent, name)
    local f = Instance.new("Folder")
    f.Name = name
    f.Parent = parent
    return f
end
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local direct = Add(Storage, "Direct")
        local nested = Add(Storage, "Nested")
        local number = 0
        Players.PlayerAdded:Connect(function()
            number += 1
            for i = 1, PRECEDING do Add(direct, tostring(i)) end
            local inner = Add(nil, tostring(number))
            for i = 1, CHILDREN do Add(inner, tostring(i)) end
            inner.Parent = nested
        end)
    end,
    Client = function()
        local nested = Storage:WaitForChild("Nested")
        local seen = {}
        for i = 1, 4 do
            local parent = nested:WaitForChild(tostring(i))
            while #parent:GetChildren() < CHILDREN do task.wait() end
            local names = {}
            for _, item in parent:GetChildren() do table.insert(names, item.Name) end
            table.insert(seen, table.concat(names))
        end
        print(table.concat(seen, "/"))
    end,
}
"##;
    let roster = r#"[{"identity":{"userId":11,"name":"D"}},{"identity":{"userId":25,"name":"B"},"joinAt":0.3},
        {"identity":{"userId":7,"name":"A"},"joinAt":0.6},{"identity":{"userId":22,"name":"C"},"joinAt":0.9}]"#;
    for (before, width, original, grouped) in [("3", "3", "123", "231"), ("4", "3", "123", "312"), ("5", "5", "12345", "45231")] {
        let body = harness.replace("PRECEDING", before).replace("CHILDREN", width);
        let summary = run_pair("admission-trees", &body, None, &["--client-profile", roster]);
        let lines = lines(&summary);
        assert_eq!(summary["status"], "ok", "{lines:#?}");
        for (user, first, second) in [(11, original, original), (25, original, original), (7, grouped, original), (22, original, grouped)] {
            let expected = format!("client[{user}] print: {first}/{second}/{original}/{original}");
            assert!(has(&lines, &expected), "{before} before {width} children: {expected}, {lines:#?}");
        }
    }
}

/// In two sessions each of join-siblings and clients_join_lists (Studio 0.751), the preceding
/// admission's direct siblings arrive in runs. A write between arrivals can lead the next batch.
#[test]
fn late_roster_client_copies_direct_siblings_in_runs() {
    let harness = r##"
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local function Add(Parent, Name)
	local Item = Instance.new("Folder")
	Item.Name = Name
	Item.Parent = Parent
	return Item
end
return {
	Server = function()
		Players.CharacterAutoLoads = false
		local List = Add(Storage, "List")
		local Trees = Add(Storage, "Trees")
		Players.PlayerAdded:Connect(function(Player)
			for _, Suffix in {"a", "b", "c"} do Add(List, Player.Name .. Suffix) end
			local Tree = Add(nil, Player.Name)
			for Index = 1, 3 do Add(Tree, tostring(Index)) end
			Tree.Parent = Trees
			if DELAYED then
				task.delay(0.1, function() Add(List, Player.Name) end)
			end
		end)
	end,
	Client = function()
		local List = Storage:WaitForChild("List")
		while #List:GetChildren() < (if DELAYED then 16 else 12) do task.wait() end
		local Names = {}
		for _, Item in List:GetChildren() do table.insert(Names, Item.Name) end
		print(table.concat(Names, " "))
	end,
}
"##;
    let roster = r#"[{"identity":{"userId":11,"name":"D"}},{"identity":{"userId":22,"name":"C"},"joinAt":0.9},
        {"identity":{"userId":7,"name":"A"},"joinAt":0.6},{"identity":{"userId":25,"name":"B"},"joinAt":0.3}]"#;
    for (delayed, early, middle, late) in [
        ("false", "Da Db Dc Ba Bb Bc Aa Ab Ac Ca Cb Cc", "Ba Bb Bc Db Dc Da Aa Ab Ac Ca Cb Cc", "Aa Ab Ac Da Db Dc Bb Bc Ba Ca Cb Cc"),
        ("true", "Da Db Dc D Ba Bb Bc B Aa Ab Ac A Ca Cb Cc C", "D Ba Bb Bc Db Dc Da B Aa Ab Ac A Ca Cb Cc C", "B Aa Ab Ac Da Db Dc Bb Bc Ba D A Ca Cb Cc C"),
    ] {
        let body = harness.replace("DELAYED", delayed);
        let summary = run_pair("admission-siblings", &body, None, &["--client-profile", roster]);
        let lines = lines(&summary);
        assert_eq!(summary["status"], "ok", "{lines:#?}");
        for (user, expected) in [(11, early), (25, early), (7, middle), (22, late)] {
            assert!(has(&lines, &format!("client[{user}] print: {expected}")), "{lines:#?}");
        }
    }
}

/// Setup runs cross the parent boundary (Studio 0.751, join-scale and join-split,
/// two sessions per layout). A repeated write to the container changes how these runs arrive
/// later (join-roster and join-marked). Wider runs can stay together, as can the same list
/// with fewer or more entries per batch (join-geometry and join-emissions, two sessions each).
#[test]
fn late_roster_client_copies_setup_runs_across_lists() {
    let harness = r##"
local Mark, ShortEnd, LongEnd, Additions = SETTINGS
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local function Add(Parent, Name)
	local Item = Instance.new("Folder")
	Item.Name = tostring(Name)
	Item.Parent = Parent
	return Item
end
local function Read(Parent)
	local Names = {}
	for _, Child in Parent:GetChildren() do table.insert(Names, Child.Name) end
	return table.concat(Names, ",")
end
return {
	Server = function()
		Players.CharacterAutoLoads = false
		Add(Storage, "One")
		Add(Storage, "Two")
		local Short = Add(Storage, "Short")
		for I = 3, ShortEnd do Add(Short, I) end
		local Long = Add(Storage, "Long")
		Add(Long, ShortEnd + 2)
		local Last = Add(Long, LongEnd)
		for I = ShortEnd + 3, LongEnd - 1 do Add(Long, I) end
		Last.Parent = nil
		Last.Parent = Long
		local Direct = Add(Storage, "Direct")
		local Nested = Add(Storage, "Nested")
		local Count, Sequence = 0, ""
		Players.PlayerAdded:Connect(function(Player)
			Count += 1
			local Index = Count
			for I = 1, Additions do Add(Direct, I) end
			local Tree = Add(nil, Player.Name)
			for I = 1, 3 do Add(Tree, I) end
			Tree.Parent = Nested
			Sequence ..= Index
			if Mark then Storage:SetAttribute("Sequence", Sequence) end
			task.delay(0.1, function()
				Add(Direct, Player.Name)
				Sequence ..= string.char(96 + Index)
				if Mark then Storage:SetAttribute("Sequence", Sequence) end
			end)
		end)
	end,
	Client = function()
		print(Read(Storage.Short), Read(Storage.Long))
	end,
}
"##;
    let roster = r#"[{"identity":{"userId":41}},{"identity":{"userId":9},"joinAt":0.9},
        {"identity":{"userId":15},"joinAt":0.3},{"identity":{"userId":3},"joinAt":0.6}]"#;
    let original = "3,4,5,6,7,8 10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31";
    let grouped = "8,3,4,5,6,7 26,27,28,29,30,31,20,21,22,23,24,25,14,15,16,17,18,19,10,11,12,13";
    let split = "8,3,4,5,6,7 20,21,22,23,24,25,14,15,16,17,18,19,26,27,10,11,12,13,28,29,30,31";
    let plain = "3 5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31";
    let regular = "3 26,27,28,29,30,31,20,21,22,23,24,25,14,15,16,17,18,19,8,9,10,11,12,13,5,6,7";
    let pairs = "3 20,21,22,23,24,25,14,15,16,17,18,19,26,27,8,9,10,11,12,13,28,29,5,6,7,30,31";
    let wide = "3 5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,32,33,34,35,36,37,38";
    let together = "3 33,34,35,36,37,38,26,27,28,29,30,31,32,19,20,21,22,23,24,25,12,13,14,15,16,17,18,5,6,7,8,9,10,11";
    for (name, settings, original, grouped, last) in [
        ("setup-runs", "false, 8, 31, 3", original, grouped, split),
        ("setup-marked", "true, 8, 31, 3", original, grouped, grouped),
        ("setup-smaller", "false, 3, 31, 2", plain, regular, regular),
        ("setup-pairs", "false, 3, 31, 3", plain, regular, pairs),
        ("setup-larger", "false, 3, 31, 4", plain, regular, regular),
        ("setup-wide", "false, 3, 38, 3", wide, together, together),
    ] {
        let script = harness.replace("SETTINGS", settings);
        let summary = run_pair(name, &script, None, &["--client-profile", roster]);
        let lines = lines(&summary);
        assert_eq!(summary["status"], "ok", "{lines:#?}");
        for (user, expected) in [(41, original), (15, grouped), (3, original), (9, last)] {
            assert!(has(&lines, &format!("client[{user}] print: {expected}")), "{lines:#?}");
        }
    }
}

/// A list built at PlayerAdded follows the earlier admissions, latest first (clients_order and clients_join_lists).
/// The roster, ids and names have different orders. Changes after the snapshot still append on every client.
#[test]
fn a_late_roster_client_lists_the_latest_admission_first() {
    let harness = r##"
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local function Add(Parent, Name)
	local Child = Instance.new("Folder")
	Child.Name = Name
	Child.Parent = Parent
	return Child
end
local function Names(Parent)
	local Out = {}
	for _, Child in Parent:GetChildren() do
		table.insert(Out, Child.Name)
	end
	return table.concat(Out)
end
return {
	Server = function()
		Players.CharacterAutoLoads = false
		local Marks = Add(Storage, "Marks")
		local Mixed = Add(Storage, "Mixed")
		Add(Mixed, "_")
		local List = Add(Storage, "List")
		for I = 1, 23 do Add(List, tostring(I)) end
		local First = List["1"]
		First.Parent = nil
		First.Parent = List
		Players.PlayerAdded:Connect(function(Player)
			Add(Marks, Player.Name)
			Add(Mixed, Player.Name)
		end)
	end,
	Client = function()
		local List = Storage.List:GetChildren()
		while #Storage.Marks:GetChildren() < 4 do task.wait() end
		print(Names(Storage.Marks), Names(Storage.Mixed))
		assert(List[1].Name == "2" and List[#List].Name == "1", "entry order")
	end,
}
"##;
    let roster = r#"[{"identity":{"userId":70,"name":"D"}},{"identity":{"userId":3,"name":"B"},"joinAt":0.9},
        {"identity":{"userId":44,"name":"A"},"joinAt":0.3},{"identity":{"userId":9,"name":"C"},"joinAt":0.6}]"#;
    let summary = run_pair("late-order", harness, None, &["--client-profile", roster]);
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:#?}");
    for (user, expected) in [(70, "DACB"), (44, "DACB"), (9, "ADCB"), (3, "CDAB")] {
        assert!(has(&lines, &format!("client[{user}] print: {expected} _DACB")), "{lines:#?}");
    }
}

/// With a harness, a roster client that joins later runs the harness's `Client` part when it joins, as one at the start does when
/// the session starts; a join time the run never reaches says so, and nothing of that client runs
#[test]
fn a_late_roster_client_runs_the_harness_client_part_when_it_joins() {
    let harness = r##"
local Players = game:GetService("Players")
return {
	Server = function(Context)
		Players.PlayerAdded:Connect(function(P)
			print(string.format("added %s %.1f", P.Name, time()))
		end)
	end,
	Client = function(Context)
		print(string.format("client part %s with %d players", Players.LocalPlayer.Name, #Players:GetPlayers()))
	end,
}
"##;
    let summary = run_pair(
        "late-harness",
        harness,
        None,
        &["--seconds", "1", "--client-profile", r#"[{"identity":{"userId":1,"name":"A"}},{"identity":{"userId":2,"name":"B"},"joinAt":0.5},{"identity":{"userId":3,"name":"C"},"joinAt":5}]"#],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "client[1] print: client part A with 1 players"), "{lines:#?}");
    assert!(has(&lines, "server print: added B 0.5"), "{lines:#?}");
    assert!(has(&lines, "client[2] print: client part B with 2 players"), "{lines:#?}");
    assert!(!lines.iter().any(|line| line.contains("client part C") || line.contains("added C")), "{lines:#?}");
    assert!(lines.iter().any(|line| line.starts_with("client[1] warn: roster entry 3 (user 3) never joined: its joinAt 5s is past the run's end")), "{lines:#?}");
}

/// A client that joins a session in progress holds the Terrain as the server has it at that moment and hears of each later change
/// once: while the server fills a cell every frame, the client erases the cells it joined with, and at the end those alone are gone,
/// none filled again by a change sent twice and none missing between the join's copy and the first frame's changes.
#[test]
fn a_late_client_joins_the_terrain_as_it_is() {
    let harness = r##"
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local Terrain = workspace.Terrain
local Cells = 60
local function Cell(X)
	return Region3.new(Vector3.new(X * 4, 0, 0), Vector3.new(X * 4 + 4, 4, 4))
end
local function Filled(X)
	return Terrain:ReadVoxels(Cell(X), 4)[1][1][1] == Enum.Material.Sand
end
local function Write(X, Material)
	Terrain:WriteVoxels(Cell(X), 4, { { { Material } } }, { { { if Material == Enum.Material.Air then 0 else 1 } } })
end
return {
	Server = function()
		for X = 1, Cells do
			Write(X, Enum.Material.Sand)
			RunService.Heartbeat:Wait()
		end
	end,
	Client = function()
		local Name = Players.LocalPlayer.Name
		-- the cells it joins with, which it erases at once
		local Joined = 0
		while Filled(Joined + 1) do
			Joined += 1
			Write(Joined, Enum.Material.Air)
		end
		while not Filled(Cells) do
			task.wait()
		end
		local Back, Missing = 0, 0
		for X = 1, Cells do
			if X <= Joined and Filled(X) then
				Back += 1
			elseif X > Joined and not Filled(X) then
				Missing += 1
			end
		end
		print(Name, if Joined > 10 then "joined midway" else "joined early", "back", Back, "missing", Missing)
	end,
}
"##;
    let summary = run_pair("late-terrain", harness, None, &["--seconds", "2", "--client-profile", r#"[{"identity":{"userId":1,"name":"A"}},{"identity":{"userId":2,"name":"B"},"joinAt":0.5}]"#]);
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    for line in ["client[1] print: A joined early back 0 missing 0", "client[2] print: B joined midway back 0 missing 0"] {
        assert!(has(&lines, line), "{line}\n{lines:#?}");
    }
}

/// A client that joins later in a streaming place gets the streaming's own start, as one that joins with the session does:
/// Workspace.PersistentLoaded fires for its player
#[test]
fn a_late_roster_client_is_told_its_persistent_models_are_loaded() {
    let place = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests/data/stream-out.rbxlx");
    let summary = run_pair(
        "late-streaming",
        r##"
local Me = game:GetService("Players").LocalPlayer
return {
    Server = function() end,
    Client = function()
        workspace.PersistentLoaded:Connect(function(Player)
            print("loaded", Player == Me)
        end)
        task.wait(1.5)
    end,
}
"##,
        None,
        &["--snapshot", &place.to_string_lossy(), "--streaming", "128", "--seconds", "4", "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93},"joinAt":1}]"#],
    );
    let lines = lines(&summary);
    for client in ["client[41]", "client[93]"] {
        assert!(has(&lines, &format!("{client} print: loaded true")), "{client}: {lines:?}");
    }
}

/// A client whose profile alone names a group joins it by a prompt on the server as well, where the server's run has no profile
#[test]
fn a_later_clients_own_profile_answers_its_group_prompt() {
    let summary = run_pair(
        "late-group",
        r##"
local Players, Groups = game:GetService("Players"), game:GetService("GroupService")
return {
    Server = function()
        task.wait(1.7)
        for _, Player in Players:GetPlayers() do
            print("in", Player.UserId, Player:IsInGroup(7))
        end
    end,
    Client = function()
        task.wait(0.5)
        if Players.LocalPlayer.UserId == 93 then
            print("prompt", pcall(Groups.PromptJoinAsync, Groups, 7))
        end
        task.wait(1.5)
    end,
}
"##,
        None,
        &["--client-profile", r#"[{},{"identity":{"userId":93},"prompts":{"accepts":"all"},"web":{"groups":{"7":{"Name":"Seven"}}}}]"#],
    );
    let lines = lines(&summary);
    assert!(lines.iter().any(|line| line.starts_with("client[93] print: prompt true")), "{lines:?}");
    assert!(has(&lines, "server print: in 93 true"), "{lines:?}");
}

/// Studio 0.751, studio_vehicle_seat_input: the same copy keeps a local MaxSpeed until the server brings it back.
#[test]
fn returning_vehicle_seat_restores_an_unwritten_max_speed() {
    let script = r##"
return {
    Server = function()
        local away = game:GetService("ServerStorage")
        local first, second = Instance.new("VehicleSeat"), Instance.new("VehicleSeat")
        first.Name, second.Name, second.MaxSpeed = "DefaultCar", "CustomCar", 40
        first.Anchored, second.Anchored = true, true
        first.Parent, second.Parent = workspace, workspace
        local move = Instance.new("RemoteFunction")
        move.OnServerInvoke = function(_, back)
            local parent = if back then workspace else away
            first.Parent, second.Parent = parent, parent
            return first.MaxSpeed, second.MaxSpeed
        end
        move.Name, move.Parent = "MoveCars", workspace
    end,
    Client = function()
        local move = workspace:WaitForChild("MoveCars")
        local first, second = workspace:WaitForChild("DefaultCar"), workspace:WaitForChild("CustomCar")
        first.MaxSpeed, second.MaxSpeed = 77, 77
        local a, b = move:InvokeServer(false)
        while first.Parent or second.Parent do task.wait() end
        print("away", a, b, first.MaxSpeed, second.MaxSpeed)
        move:InvokeServer(true)
        while first.Parent ~= workspace or second.Parent ~= workspace do task.wait() end
        print("back", first.MaxSpeed, second.MaxSpeed)
    end,
}
"##;
    let summary = run_pair("seat-max-speed-back", script, None, &["--physics", "on"]);
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:#?}");
    assert!(has(&lines, "client print: away 25 40 77 77"), "{lines:#?}");
    assert!(has(&lines, "client print: back 25 40"), "{lines:#?}");
}

/// What a client writes to a VehicleSeat's Throttle, Steer and their floats reaches the server, nobody sitting there and with physics
/// off too; its author hears no echo, the server's later write counts, and the seat's MaxSpeed stays the client's own
/// (Studio 0.751: tools/parity/probes/loopback/studio_vehicle_seat_input.luau; that physics may be off is r-engine's own choice).
#[test]
fn a_clients_vehicle_seat_inputs_reach_the_server() {
    let script = r##"
local function hear(seat, log)
    for _, name in { "Throttle", "ThrottleFloat", "Steer", "SteerFloat" } do
        seat:GetPropertyChangedSignal(name):Connect(function() table.insert(log, `{name}={math.round(seat[name] * 10) / 10}`) end)
    end
end
return {
    Server = function()
        for i = 1, 3 do
            local seat = Instance.new("VehicleSeat")
            seat.Name, seat.Anchored, seat.Position, seat.Parent = "Car" .. i, true, Vector3.new(i * 20, 50, 0), workspace
            local log = {}
            hear(seat, log)
            task.delay(3, function() print(seat.Name, table.concat(log, " "), seat.MaxSpeed) end)
        end
        workspace:SetAttribute("Ready", true)
        task.wait(2)
        workspace.Car1.ThrottleFloat = -.5
    end,
    Client = function()
        while not workspace:GetAttribute("Ready") do task.wait() end
        local logs = {}
        for i = 1, 3 do
            local seat = workspace:WaitForChild("Car" .. i)
            logs[i] = {}
            hear(seat, logs[i])
        end
        task.wait(1)
        workspace.Car1.ThrottleFloat, workspace.Car1.MaxSpeed = .6, 77
        workspace.Car2.Steer = -1
        workspace.Car3.SteerFloat = 1
        workspace.Car3.SteerFloat = 0
        task.wait(2)
        for i, log in logs do print("Car" .. i, table.concat(log, " ")) end
    end,
}
"##;
    for physics in ["on", "off"] {
        let summary = run_pair(&format!("seat-inputs-{physics}"), script, None, &["--physics", physics, "--seconds", "6"]);
        let lines = lines(&summary);
        for wanted in ["server print: Car1 ThrottleFloat=0.6 Throttle=1 ThrottleFloat=-0.5 Throttle=-1 25", "server print: Car2 SteerFloat=-1 Steer=-1 25",
            "server print: Car3  25", "client print: Car1 ThrottleFloat=0.6 Throttle=1 ThrottleFloat=-0.5 Throttle=-1", "client print: Car2 SteerFloat=-1 Steer=-1"] {
            assert!(has(&lines, wanted), "physics {physics}, no {wanted}: {lines:#?}");
        }
    }
}

/// A VehicleSeat that comes back from ServerStorage out of a client's streaming range is still away for that client: what it writes to its
/// copy never counts, until the seat streams in with the server's inputs. (That a seat out of range counts as taken out is r-engine's own
/// choice: Studio's isn't measured.)
#[test]
fn a_vehicle_seat_that_comes_back_out_of_range_drives_once_it_streams_in() {
    let place = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests/data/stream-out.rbxlx");
    let script = r##"
return {
    Server = function(Context)
        local function Place(Class, Name, X, Parent)
            local New = Instance.new(Class)
            New.Name, New.Anchored, New.Position, New.Parent = Name, true, Vector3.new(X, 0, 0), Parent
            return New
        end
        local Home, Far = Place("Part", "Home", 0, workspace), Place("Part", "Far", 5000, workspace)
        local Rig = Instance.new("Model")
        Rig.Name, Rig.ModelStreamingMode = "Rig", Enum.ModelStreamingMode.Atomic
        local Seat = Place("VehicleSeat", "Seat", 20, Rig)
        Rig.Parent = workspace
        game:GetService("Players").PlayerAdded:Connect(function(Player) Player.ReplicationFocus = Home end)
        game:GetService("Players").PlayerAdded:Wait()
        task.wait(.3)
        Rig.Parent = game:GetService("ServerStorage")
        task.wait(.2)
        Context.Player.ReplicationFocus = Far
        Rig.Parent = workspace
        task.wait(.2)
        workspace:SetAttribute("Do", "write")
        task.wait(.2)
        print("out of range", Seat.ThrottleFloat)
        Context.Player.ReplicationFocus = Home
        task.wait(.2)
        workspace:SetAttribute("Do", "write again")
        task.wait(.2)
        print("streamed in", Seat.ThrottleFloat)
    end,
    Client = function()
        if game:GetService("Players").LocalPlayer.UserId ~= 41 then return end
        local Rig = workspace:WaitForChild("Rig")
        local Seat = Rig:WaitForChild("Seat")
        workspace:GetAttributeChangedSignal("Do"):Connect(function()
            print(workspace:GetAttribute("Do"), Rig.Parent, Seat:IsDescendantOf(workspace), Seat.ThrottleFloat)
            Seat.ThrottleFloat += .5
        end)
    end,
}
"##;
    for clients in [r#"[{"identity":{"userId":41}}]"#, r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#] {
        let summary = run_pair("seat-inputs-streamed", script, None, &["--client-profile", clients, "--streaming", "128", "--snapshot", &place.to_string_lossy()]);
        let lines = lines(&summary);
        for wanted in ["server print: out of range 0", "server print: streamed in 0.5"] {
            assert!(has(&lines, wanted), "{clients}, no {wanted}: {lines:#?}");
        }
        for wanted in ["print: write nil false 0", "print: write again Workspace true 0"] {
            assert!(lines.iter().any(|line| line.ends_with(wanted)), "{clients}, no {wanted}: {lines:#?}");
        }
    }
}

/// A VehicleSeat whose folder left a lone client's view for the PlayerGui of a player with no client of its own is heard again, with the server's
/// inputs, when that player leaves in the frame the folder comes back, and when it left before.
#[test]
fn a_vehicle_seat_that_comes_back_as_another_player_leaves_drives_again() {
    let script = r##"
local Storage = game:GetService("ReplicatedStorage")
return {
    Server = function(Context)
        local function Made(Class, Name, Parent)
            local New = Instance.new(Class)
            if Class == "VehicleSeat" then New.Anchored = true end
            New.Name, New.Parent = Name, Parent
            return New
        end
        local Racks, Seats = {}, {}
        for Index = 1, 2 do
            Racks[Index] = Made("Folder", `Rack{Index}`, Storage)
            Seats[Index] = Made("VehicleSeat", "Seat", Racks[Index])
        end
        local Guest = Context.Join({ identity = { userId = 7 } })
        task.wait(.5)
        Racks[1].Parent, Racks[2].Parent = Guest.PlayerGui, Guest.PlayerGui
        task.wait(.2)
        Racks[1]:SetAttribute("Told", true)
        Seats[1].SteerFloat, Seats[2].SteerFloat = .5, .5
        Racks[2].Parent = game:GetService("ServerStorage")
        task.wait(.1)
        Racks[1].Parent = Storage
        Guest:Destroy()
        task.wait(.2)
        Racks[2].Parent = Storage
        task.wait(.8)
        print("driven", Seats[1].ThrottleFloat, Seats[2].ThrottleFloat)
        Context.Join({ identity = { userId = 8 } })
        task.wait(.1)
        Seats[2].Parent = Storage
        task.wait(.2)
        print("still driven", Seats[1].ThrottleFloat, Seats[2].ThrottleFloat)
    end,
    Client = function()
        local First, Second = Storage:WaitForChild("Rack1"):WaitForChild("Seat"), Storage:WaitForChild("Rack2"):WaitForChild("Seat")
        task.wait(.65)
        First.ThrottleFloat, Second.ThrottleFloat = .75, .75
        task.wait(.75)
        print("back", First.Parent and First:GetFullName(), First.ThrottleFloat, First.SteerFloat, First.Parent:GetAttribute("Told"), Second:GetFullName(), Second.ThrottleFloat, Second.SteerFloat)
        First.ThrottleFloat, Second.ThrottleFloat = .25, .25
        task.wait(.7)
        print("at the end", First.ThrottleFloat, Second.ThrottleFloat, Second.Parent)
    end,
}
"##;
    let summary = run_pair("seat-inputs-guest", script, None, &["--physics", "on", "--seconds", "3"]);
    let lines = lines(&summary);
    for wanted in ["client print: back ReplicatedStorage.Rack1.Seat 0 0.5 true ReplicatedStorage.Rack2.Seat 0 0.5", "server print: driven 0.25 0.25",
        "server print: still driven 0.25 0.25", "client print: at the end 0.25 0.25 ReplicatedStorage"] {
        assert!(has(&lines, wanted), "no {wanted}: {lines:#?}");
    }
}

/// A server's and a client's write to a VehicleSeat's input that cross on the way leave every side with the client's, which arrives at
/// the server last. A client that keeps a copy of a seat the server took away drives nothing with it, and drives the seat again once it
/// is back. (That crossing writes end with the client's is r-engine's own choice: Studio's isn't measured.)
#[test]
fn crossing_vehicle_seat_inputs_end_alike_on_every_side() {
    let summary = run_pair(
        "seat-inputs-cross",
        r##"
local Players = game:GetService("Players")
local Heartbeat = game:GetService("RunService").Heartbeat
return {
    Server = function()
        local seat = Instance.new("VehicleSeat")
        seat.Name, seat.Anchored, seat.Position, seat.Parent = "Car", true, Vector3.new(0, 50, 0), workspace
        task.wait(1)
        workspace:SetAttribute("Do", "cross")
        for _ = 1, 4 do Heartbeat:Wait() end
        assert(seat.ThrottleFloat == 0, "the client's write is there already")
        seat.ThrottleFloat = 1
        task.wait(.5)
        print("crossed", seat.ThrottleFloat, seat.Throttle)
        seat.Parent = game:GetService("ServerStorage")
        task.wait(.2)
        workspace:SetAttribute("Do", "away")
        task.wait(.5)
        print("away", seat.ThrottleFloat, seat.Throttle)
        seat.Parent = workspace
        task.wait(.2)
        workspace:SetAttribute("Do", "back")
        task.wait(.5)
        print("back", seat.ThrottleFloat, seat.Throttle)
        seat.ThrottleFloat = 0.25
        task.wait(.2)
        workspace:SetAttribute("Do", "say")
    end,
    Client = function()
        local seat = workspace:WaitForChild("Car")
        local first = Players.LocalPlayer.UserId == 41
        local heard = {}
        seat:GetPropertyChangedSignal("ThrottleFloat"):Connect(function() table.insert(heard, seat.ThrottleFloat) end)
        workspace:GetAttributeChangedSignal("Do"):Connect(function()
            local what = workspace:GetAttribute("Do")
            if first and what == "cross" then seat.ThrottleFloat = -1
            elseif first and what == "away" then seat.ThrottleFloat = 0.75
            elseif first and what == "back" then seat.ThrottleFloat = 0.5
            elseif what == "say" then print(Players.LocalPlayer.UserId, seat.ThrottleFloat, seat.Throttle, "heard", table.concat(heard, " ")) end
        end)
    end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "5", "--latency", "4", "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#],
    );
    let lines = lines(&summary);
    for wanted in ["server print: crossed -1 -1", "server print: away -1 -1", "server print: back 0.5 1"] {
        assert!(has(&lines, wanted), "{wanted:?} in {lines:#?}");
    }
    for wanted in ["print: 41 0.25 0 heard -1 0.75 -1 0.5 0.25", "print: 93 0.25 0 heard 1 -1 0.5 0.25"] {
        assert!(lines.iter().any(|line| line.ends_with(wanted)), "{wanted:?} in {lines:#?}");
    }
}

/// What a client writes to its copy of a VehicleSeat the server has put away never counts, though the seat (or the folder it was in) is
/// back by the time it could arrive, and the seat that is back has the server's inputs on both sides, also when nobody ever wrote them
/// there. What the client wrote before it heard that the seat left counts on both sides, whether the seat is back when it arrives or not,
/// whatever the client wrote to the copy after that (Studio 0.751: tools/parity/probes/loopback/studio_vehicle_seat_input.luau). While that
/// one is still on its way as the seat comes back, the copy has the server's inputs all the same, and a call right after the return that
/// writes what the copy had while it was away counts as any other write.
#[test]
fn a_vehicle_seat_that_was_away_has_the_servers_inputs() {
    let script = r##"
local Heartbeat = game:GetService("RunService").Heartbeat
local Away = game:GetService("ServerStorage")
local function Frames(Count) for _ = 1, Count do Heartbeat:Wait() end end
local function Say(Title, Seat, Log) print(`{Title}: {Seat.ThrottleFloat} {Seat.Throttle} {Seat.SteerFloat}{if Log then `, heard {table.concat(Log, " ")}` else ""}`) end
return {
    Server = function()
        local Moved = {}
        local Call = Instance.new("RemoteFunction")
        Call.Name, Call.Parent = "Ask", workspace
        for _, Name in { "Short", "Folder", "Long", "Before", "Call", "Late" } do
            local Seat = Instance.new("VehicleSeat")
            Seat.Name, Seat.Anchored, Seat.Position = "Seat", true, Vector3.new(0, 50, 0)
            if Name == "Folder" then
                Moved[Name] = Instance.new("Folder")
                Seat.Parent = Moved[Name]
            else
                Moved[Name] = Seat
            end
            Moved[Name].Name, Moved[Name].Parent = Name, workspace
        end
        local function Seat(Name) return if Name == "Folder" then Moved[Name].Seat else Moved[Name] end
        local Log = {}
        for Name in Moved do
            Log[Name] = {}
            Seat(Name):GetPropertyChangedSignal("ThrottleFloat"):Connect(function() table.insert(Log[Name], Seat(Name).ThrottleFloat) end)
        end
        workspace:SetAttribute("Ready", true)
        task.wait(1)
        -- (four frames each way: the client hears of the move as the seat has been away for four frames, and writes; that would arrive four
        -- frames later, two after the seat came back)
        Moved.Short.Parent, Moved.Folder.Parent, Moved.Long.Parent = Away, Away, Away
        Frames(6)
        Moved.Short.Parent, Moved.Folder.Parent = workspace, workspace
        Frames(24)
        assert(Seat("Long").ThrottleFloat == 0, "a write to the copy of a seat that is away arrived")
        Moved.Long.Parent = workspace
        -- (the client writes as it hears this, before it hears of the move)
        workspace:SetAttribute("Do", "write")
        Frames(2)
        Moved.Before.Parent, Moved.Call.Parent, Moved.Late.Parent = Away, Away, Away
        Frames(4)
        assert(#Log.Before == 0 and #Log.Call == 0, "the write is there already")
        Moved.Before.Parent, Moved.Call.Parent = workspace, workspace
        task.spawn(function() print("the call read", Call:InvokeClient(game:GetService("Players"):GetPlayers()[1])) end)
        Frames(8)
        assert(Moved.Late.ThrottleFloat == 0.5, "a write on its way as the seat left is lost")
        Moved.Late.Parent = workspace
        Frames(20)
        for _, Name in { "Short", "Folder", "Long", "Before", "Call", "Late" } do Say(`{Name} back`, Seat(Name), Log[Name]) end
        workspace:SetAttribute("Do", "say")
        Frames(20)
        workspace:SetAttribute("Do", "again")
        Frames(20)
        for _, Name in { "Short", "Folder", "Long", "Before", "Call", "Late" } do Say(`{Name} again`, Seat(Name)) end
    end,
    Client = function()
        while not workspace:GetAttribute("Ready") do task.wait() end
        local Seats, Log = {}, {}
        workspace.Ask.OnClientInvoke = function()
            local Seat = Seats.Call
            local Had = Seat.ThrottleFloat
            Seat.ThrottleFloat = .75
            return Had, Seat.SteerFloat
        end
        for _, Name in { "Short", "Folder", "Long", "Before", "Call", "Late" } do
            local Seat = workspace[Name]
            local Top = Seat
            if Name == "Folder" then Seat = Seat.Seat end
            Seats[Name], Log[Name] = Seat, {}
            Seat:GetPropertyChangedSignal("ThrottleFloat"):Connect(function() table.insert(Log[Name], Seat.ThrottleFloat) end)
            Top.AncestryChanged:Connect(function()
                if not Top.Parent then Seat.ThrottleFloat, Seat.SteerFloat = .75, -.75 end
            end)
        end
        workspace:GetAttributeChangedSignal("Do"):Connect(function()
            local Do = workspace:GetAttribute("Do")
            if Do == "write" then
                Seats.Before.ThrottleFloat, Seats.Call.ThrottleFloat, Seats.Late.ThrottleFloat = .5, .5, .5
            elseif Do == "say" then
                for _, Name in { "Short", "Folder", "Long", "Before", "Call", "Late" } do Say(`{Name} back`, Seats[Name], Log[Name]) end
            else
                for _, Seat in Seats do Seat.Throttle = -1 end
            end
        end)
    end,
}
"##;
    let summary = run_pair("seat-inputs-away", script, None, &["--physics", "on", "--seconds", "4", "--latency", "4"]);
    let lines = lines(&summary);
    for name in ["Short", "Folder", "Long"] {
        for wanted in [format!("server print: {name} back: 0 0 0, heard "), format!("client print: {name} back: 0 0 0, heard 0.75 0")] {
            assert!(has(&lines, &wanted), "no {wanted}: {lines:#?}");
        }
    }
    for wanted in [
        "server print: Before back: 0.5 1 0, heard 0.5", "client print: Before back: 0.5 1 0, heard 0.5 0.75 0 0.5",
        "server print: Late back: 0.5 1 0, heard 0.5", "client print: Late back: 0.5 1 0, heard 0.5 0.75 0.5",
        "server print: the call read 0 0", "server print: Call back: 0.75 1 0, heard 0.5 0.75", "client print: Call back: 0.75 1 0, heard 0.5 0.75 0.75 0.75",
    ] {
        assert!(has(&lines, wanted), "no {wanted}: {lines:#?}");
    }
    for name in ["Short", "Folder", "Long", "Before", "Call", "Late"] {
        assert!(has(&lines, &format!("server print: {name} again: -1 -1 0")), "{name}: {lines:#?}");
    }
}

/// What a client writes to many VehicleSeats in one call: of those the server takes out right after it, one by one, nothing goes out; the others'
/// go in the order they were written, and one that is back in that same frame and written in a second call goes after them.
#[test]
fn a_clients_writes_in_a_call_go_out_without_those_of_the_seats_that_leave_after_it() {
    let script = r##"
local Away = game:GetService("ServerStorage")
return {
    Server = function()
        local Player = game:GetService("Players"):GetPlayers()[1] or game:GetService("Players").PlayerAdded:Wait()
        local Call = Instance.new("RemoteFunction")
        Call.Name, Call.Parent = "Call", workspace
        local Seats, Log = {}, {}
        for Index = 1, 12 do
            local Seat = Instance.new("VehicleSeat")
            Seat.Name, Seat.Anchored, Seat.Position, Seat.Parent = `Seat{Index}`, true, Vector3.new(Index * 8, 50, 0), workspace
            Seat:GetPropertyChangedSignal("ThrottleFloat"):Connect(function() table.insert(Log, Index) end)
            Seats[Index] = Seat
        end
        workspace:SetAttribute("Ready", true)
        task.wait(1)
        task.spawn(function() Call:InvokeClient(Player, 0.5) end)
        for Index = 2, 12, 2 do Seats[Index].Parent = Away end
        Seats[4].Parent, Seats[2].Parent = workspace, workspace
        task.spawn(function() Call:InvokeClient(Player, 0.25, 4, 2, 6) end)
        task.wait(0.5)
        print("heard", table.concat(Log, " "))
        for _, Seat in Seats do Seat.Parent = workspace end
        task.wait(0.3)
        local Values = {}
        for Index, Seat in Seats do Values[Index] = Seat.ThrottleFloat end
        print("has", table.concat(Values, " "))
        workspace:SetAttribute("Do", "say")
        task.wait(0.2)
    end,
    Client = function()
        while not workspace:GetAttribute("Ready") do task.wait() end
        local Seats = {}
        for Index = 1, 12 do Seats[Index] = workspace[`Seat{Index}`] end
        workspace.Call.OnClientInvoke = function(Value, ...)
            if ... then
                for _, Index in { ... } do Seats[Index].ThrottleFloat = Value end
            else
                for _, Seat in Seats do Seat.ThrottleFloat = Value end
            end
        end
        workspace:GetAttributeChangedSignal("Do"):Connect(function()
            local Values = {}
            for Index, Seat in Seats do Values[Index] = Seat.ThrottleFloat end
            print("has", table.concat(Values, " "))
        end)
    end,
}
"##;
    for ahead in [None, Some("2")] {
        let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", ahead)]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let lines = lines(&run_pair("seat-inputs-in-a-call", script, None, &["--physics", "on", "--seconds", "3"]));
        let has_all = "has 0.5 0.25 0.5 0.25 0.5 0 0.5 0 0.5 0 0.5 0";
        for wanted in ["server print: heard 1 3 5 7 9 11 4 2".to_string(), format!("server print: {has_all}"), format!("client print: {has_all}")] {
            assert!(has(&lines, &wanted), "ahead {ahead:?}, no {wanted}: {lines:#?}");
        }
    }
}

/// Where the client has a VehicleSeat as it hears that the server took a folder out decides whether its writes still count, not where it
/// puts the seat after that: one in its copy of the folder counts for nothing until the server puts the seat back, also if the client moves
/// it out of there in that same moment. One the client had taken out of the folder before still drives the server's, though that one is away;
/// one the client had put into the folder doesn't drive any more, though the server's never left; and one it puts in there after that, or
/// that only the client removed, drives as ever. All of it whether the folder is back by the time a write arrives (6 frames) or not (14) (Studio 0.751:
/// tools/parity/probes/loopback/studio_vehicle_seat_input.luau).
#[test]
fn where_the_client_has_a_vehicle_seat_as_its_folder_leaves_decides_whether_it_drives() {
    let script = r##"
local Heartbeat = game:GetService("RunService").Heartbeat
local function Frames(Count) for _ = 1, Count do Heartbeat:Wait() end end
local NAMES = { "Stays", "Writes, then out", "Out, then writes", "Writes, then to the Workspace", "Out before", "Out to nil before", "In before", "In after", "Only the client's" }
return {
    Server = function()
        local Folders, Seats, Logs = {}, {}, {}
        for _, Name in NAMES do
            local Folder, Seat, Log = Instance.new("Folder"), Instance.new("VehicleSeat"), {}
            Folder.Name, Seat.Name, Seat.Anchored = Name, Name .. ", the seat", true
            Folder.Parent = workspace
            Seat.Parent = if Name == "In before" or Name == "In after" then workspace else Folder
            Seat:GetPropertyChangedSignal("ThrottleFloat"):Connect(function() table.insert(Log, Seat.ThrottleFloat) end)
            Folders[Name], Seats[Name], Logs[Name] = Folder, Seat, Log
        end
        local function Say(When) for _, Name in NAMES do print(`{Name}, {When}: {Seats[Name].ThrottleFloat} {Seats[Name].SteerFloat}, heard {table.concat(Logs[Name], " ")}`) end end
        workspace:SetAttribute("Do", "early")
        task.wait(1)
        for Name, Folder in Folders do if Name ~= "Only the client's" then Folder.Parent = game:GetService("ServerStorage") end end
        -- (four frames each way: the client hears of it after four frames, and what it writes then would arrive four frames later)
        Frames(AWAY)
        Say("away")
        for _, Folder in Folders do Folder.Parent = workspace end
        Frames(24)
        Say("back")
        workspace:SetAttribute("Do", "again")
        Frames(24)
        Say("again")
    end,
    Client = function()
        while not workspace:GetAttribute("Do") do task.wait() end
        local Seats = {}
        for _, Name in NAMES do
            local Folder = workspace[Name]
            local Seat = Folder:FindFirstChildOfClass("VehicleSeat") or workspace[Name .. ", the seat"]
            local function Write() Seat.ThrottleFloat, Seat.SteerFloat = .75, -.75 end
            Seats[Name] = Seat
            if Name == "Out before" then
                Seat.Parent = workspace
            elseif Name == "Out to nil before" then
                Seat.Parent = nil
            elseif Name == "In before" then
                Seat.Parent = Folder
            elseif Name == "Only the client's" then
                Seat.Parent = nil
                Write()
            end
            Folder.AncestryChanged:Connect(function()
                if Folder.Parent then return end
                if Name == "Out, then writes" then Seat.Parent = nil elseif Name == "In after" then Seat.Parent = Folder end
                Write()
                if Name == "Writes, then out" then Seat.Parent = nil elseif Name == "Writes, then to the Workspace" then Seat.Parent = workspace end
            end)
        end
        workspace:GetAttributeChangedSignal("Do"):Connect(function()
            for _, Name in NAMES do print(`{Name}, back: {Seats[Name].ThrottleFloat} {Seats[Name].SteerFloat}`) end
            Seats["In before"].Parent = workspace
            for _, Seat in Seats do Seat.Throttle = -1 end
        end)
    end,
}
"##;
    for away in ["6", "14"] {
        let summary = run_pair(&format!("seat-inputs-moved-{away}"), &script.replace("AWAY", away), None, &["--physics", "on", "--seconds", "4", "--latency", "4"]);
        let lines = lines(&summary);
        for (name, drives, after) in [("Stays", false, true), ("Writes, then out", false, true), ("Out, then writes", false, true), ("Writes, then to the Workspace", false, true),
            ("Out before", true, true), ("Out to nil before", true, true), ("In before", false, false), ("In after", true, true), ("Only the client's", true, true)] {
            let (values, heard) = if drives { ("0.75 -0.75", "0.75") } else { ("0 0", "") };
            let again = if after { format!("-1 {}, heard {}", if drives { "-0.75" } else { "0" }, format!("{heard} -1").trim_start()) } else { "0 0, heard ".into() };
            for wanted in [format!("server print: {name}, back: {values}, heard {heard}"), format!("server print: {name}, again: {again}")] {
                assert!(has(&lines, &wanted), "away for {away} frames, no {wanted}: {lines:#?}");
            }
            // (a write arrives eight frames after the folder left; the one to the seat only the client removed long before)
            if away == "14" || name == "Only the client's" {
                assert!(has(&lines, &format!("server print: {name}, away: {values}, heard {heard}")), "away for {away} frames, {name}: {lines:#?}");
            }
            // (nothing puts back the copy whose seat never left on the server)
            let own = if name == "In before" { "0.75 -0.75" } else { values };
            assert!(has(&lines, &format!("client print: {name}, back: {own}")), "away for {away} frames, {name}: {lines:#?}");
        }
    }
}

/// What a client writes in a call the server makes right before it takes the seat's folder out doesn't count, as it has not gone out yet
/// when the client hears that the folder left; nor what it writes then. A server's move within the Workspace leaves a seat as heard as it
/// was: one that goes into a folder the client has destroyed its copy of still drives, and one the client had put into the folder that left
/// drives no more, also when it goes into a model that enters with it or comes back so (Studio 0.751: studio_vehicle_seat_input.luau). Here
/// it drives again once the server has taken it out and put it back, also with such a model, in the very frame that entered or came back.
#[test]
fn a_vehicle_seats_writes_count_by_the_removals_the_client_heard_of_not_by_moves() {
    let script = r##"
local Heartbeat = game:GetService("RunService").Heartbeat
local Away = game:GetService("ServerStorage")
local function Frames(Count) for _ = 1, Count do Heartbeat:Wait() end end
local function New(Class, Name, Parent)
    local Made = Instance.new(Class)
    if Class == "VehicleSeat" then Made.Anchored = true end
    Made.Name, Made.Parent = Name, Parent
    return Made
end
return {
    Server = function()
        local Player = game:GetService("Players").PlayerAdded:Wait()
        local Folder, Gone, Other = New("Folder", "Folder", workspace), New("Folder", "Gone", workspace), New("Folder", "Other", workspace)
        local Called, Moved, Put = New("VehicleSeat", "Called", Folder), New("VehicleSeat", "Moved", workspace), New("VehicleSeat", "Put", workspace)
        local Call = New("RemoteFunction", "Call", workspace)
        local Heard = {}
        Called:GetPropertyChangedSignal("ThrottleFloat"):Connect(function() table.insert(Heard, Called.ThrottleFloat) end)
        local function Do(What) workspace:SetAttribute("Do", What) Frames(24) end
        Do("get ready")
        local Answer
        task.spawn(function() Answer = Call:InvokeClient(Player) end)
        Folder.Parent, Moved.Parent = Away, Gone
        Frames(24)
        Do("write 0.75")
        print("away", Answer, Called.ThrottleFloat, Moved.ThrottleFloat, Put.ThrottleFloat)
        Folder.Parent, Moved.Parent, Put.Parent = workspace, workspace, Other
        Frames(24)
        Do("write 0.5")
        print("back", Called.ThrottleFloat, Moved.ThrottleFloat, Put.ThrottleFloat, "heard", table.concat(Heard, " "))
        local Map = New("Folder", "Map", nil)
        local Inner, Rig = New("Model", "Inner", Map), New("Model", "Rig", Folder)
        Map.Parent = workspace
        Put.Parent = Inner
        Inner.Parent = workspace
        Frames(24)
        Do("write 0.75")
        print("in a new model", Put.ThrottleFloat)
        Folder.Parent = Away
        Frames(24)
        Folder.Parent, Put.Parent = workspace, Rig
        Rig.Parent = workspace
        Frames(24)
        Do("write 0.5")
        print("in one that came back", Put.ThrottleFloat)
        Put.Parent = Away
        Frames(2)
        Put.Parent = workspace
        Frames(24)
        Do("write 0.25")
        print("put back", Put.ThrottleFloat)
        local Other = New("Folder", "Other map", nil)
        local Within = New("Model", "Within", Other)
        Other.Parent, Put.Parent = workspace, Within
        Within.Parent = workspace
        Within.Parent = Away
        Within.Parent = workspace
        Frames(24)
        Do("write 0.75")
        print("left with a new model", Put.ThrottleFloat)
        Put.Parent, Rig.Parent = workspace, Folder
        Frames(2)
        Folder.Parent = Away
        Frames(24)
        Folder.Parent, Put.Parent = workspace, Rig
        Rig.Parent = workspace
        Rig.Parent = Away
        Rig.Parent = workspace
        Frames(24)
        Do("write 0.5")
        print("left with one that came back", Put.ThrottleFloat)
    end,
    Client = function()
        while not workspace:GetAttribute("Do") do task.wait() end
        local Folder = workspace.Folder
        local Called, Seats = Folder.Called, { Folder.Called, workspace.Moved, workspace.Put }
        workspace.Gone:Destroy()
        workspace.Put.Parent = Folder
        workspace.Call.OnClientInvoke = function()
            Called.ThrottleFloat = 0.4
            return Folder.Parent == workspace
        end
        Folder.AncestryChanged:Once(function() Called.ThrottleFloat = 0.9 end)
        workspace:GetAttributeChangedSignal("Do"):Connect(function()
            local Value = tonumber(string.match(workspace:GetAttribute("Do"), "^write (.*)$"))
            if Value then for _, Seat in Seats do Seat.ThrottleFloat = Value end end
        end)
    end,
}
"##;
    let summary = run_pair("seat-inputs-heard", script, None, &["--physics", "on", "--seconds", "10", "--latency", "4"]);
    let lines = lines(&summary);
    for wanted in ["away true 0 0.75 0", "back 0.5 0.5 0 heard 0.5", "in a new model 0", "in one that came back 0", "put back 0.25", "left with a new model 0.75", "left with one that came back 0.5"] {
        assert!(has(&lines, &format!("server print: {wanted}")), "no {wanted}: {lines:#?}");
    }
}

/// A VehicleSeat that comes back brings its client the server's inputs as the frame ended, once: what the server wrote after the return is in
/// them, changes them once (a NaN too, which no comparison would call the same), and doesn't come again after a call in which the client
/// wrote its own, which then counts on both sides. A second return in the frame brings them again, also to a seat that leaves its folder right after
/// it. (All in Studio 0.751: tools/parity/probes/loopback/studio_vehicle_seat_input.luau, but for the seat that leaves after the second
/// return.) One that only moved into what comes back never left: it keeps what its client writes in such a call, and the server has that.
#[test]
fn a_returning_vehicle_seat_brings_the_servers_inputs_once() {
    let script = r##"
local Heartbeat = game:GetService("RunService").Heartbeat
local Away = game:GetService("ServerStorage")
local WAYS = { "Written", "No number", "Called", "No number, called", "Twice", "Twice, then out", "Never left" }
local function Frames(Count) for _ = 1, Count do Heartbeat:Wait() end end
local function New(Class, Name, Parent)
    local Made = Instance.new(Class)
    if Class == "VehicleSeat" then Made.Anchored = true end
    Made.Name, Made.Parent = Name, Parent
    return Made
end
local function Hear(Seat, Log)
    Seat:GetPropertyChangedSignal("ThrottleFloat"):Connect(function() table.insert(Log, `{Seat.ThrottleFloat}`) end)
end
return {
    Server = function()
        local Player = game:GetService("Players").PlayerAdded:Wait()
        local Call = New("RemoteFunction", "Call", workspace)
        local Folders, Seats, Logs = {}, {}, {}
        for _, Way in WAYS do
            Folders[Way] = New("Folder", Way, workspace)
            Seats[Way], Logs[Way] = New("VehicleSeat", `{Way}, the seat`, if Way == "Never left" then workspace else Folders[Way]), {}
            Hear(Seats[Way], Logs[Way])
        end
        workspace:SetAttribute("Do", "get ready")
        Frames(24)
        for _, Folder in Folders do Folder.Parent = Away end
        Frames(24)
        for _, Way in WAYS do
            local Folder, Seat = Folders[Way], Seats[Way]
            Folder.Parent = workspace
            if Way == "Never left" then
                Seat.Parent = Folder
            elseif string.find(Way, "Twice") then
                Folder.Parent = Away
            end
            if string.find(Way, "alled") or string.find(Way, "Twice") or Way == "Never left" then
                task.spawn(function() print(`{Way}, in the call`, Call:InvokeClient(Player, Way)) end)
            end
            if string.find(Way, "Twice") then
                Folder.Parent = workspace
                if Way == "Twice, then out" then Seat.Parent = workspace end
            elseif Way ~= "Never left" then
                Seat.ThrottleFloat = if string.find(Way, "No number") then 0 / 0 else 0.75
            end
        end
        Frames(24)
        for _, Way in WAYS do print(`{Way}: {Seats[Way].ThrottleFloat}, heard {table.concat(Logs[Way], " ")}`) end
        workspace:SetAttribute("Do", "say")
        Frames(24)
    end,
    Client = function()
        while not workspace:GetAttribute("Do") do task.wait() end
        local Seats, Logs = {}, {}
        for _, Way in WAYS do
            local Seat = workspace:FindFirstChild(`{Way}, the seat`, true)
            Seats[Way], Logs[Way] = Seat, {}
            Hear(Seat, Logs[Way])
            if Way ~= "Never left" then
                workspace[Way].AncestryChanged:Once(function() Seat.ThrottleFloat = 1 end)
            end
        end
        workspace.Call.OnClientInvoke = function(Way)
            local Had = Seats[Way].ThrottleFloat
            Seats[Way].ThrottleFloat = 0.5
            return Had
        end
        workspace:GetAttributeChangedSignal("Do"):Connect(function()
            for _, Way in WAYS do print(`{Way}: {Seats[Way].ThrottleFloat}, heard {table.concat(Logs[Way], " ")}`) end
        end)
    end,
}
"##;
    for link in [&[][..], &["--latency", "4"]] {
        let summary = run_pair(&format!("seat-inputs-once-{}", link.len()), script, None, &[&["--physics", "on", "--seconds", "4"][..], link].concat());
        // (a NaN's sign is the platform's)
        let lines: Vec<String> = lines(&summary).iter().map(|line| line.replace("-nan", "nan").replace("nan(ind)", "nan")).collect();
        for wanted in ["server print: Written: 0.75, heard 0.75", "client print: Written: 0.75, heard 1 0.75",
            "server print: No number: nan, heard nan", "client print: No number: nan, heard 1 nan",
            "server print: Called, in the call 0.75", "server print: Called: 0.5, heard 0.75 0.5", "client print: Called: 0.5, heard 1 0.5 0.5",
            "server print: No number, called, in the call nan", "server print: No number, called: 0.5, heard nan 0.5", "client print: No number, called: 0.5, heard 1 0.5 0.5",
            "server print: Twice, in the call 0", "server print: Twice: 0, heard ", "client print: Twice: 0, heard 1 0 0 0",
            "server print: Twice, then out: 0, heard ", "client print: Twice, then out: 0, heard 1 0 0 0",
            "server print: Never left, in the call 0", "server print: Never left: 0.5, heard 0.5", "client print: Never left: 0.5, heard 0.5"] {
            assert!(has(&lines, wanted), "{link:?}, no {wanted}: {lines:#?}");
        }
    }
}

/// A VehicleSeat that comes out of another player's PlayerGui, by itself or in a folder, one that the client had a copy of or not, brings that client the
/// server's inputs as the frame ended, once, as one from outside the containers does (that is measured for those: the test above): what the server
/// writes after the return doesn't come again after a call in which the client wrote its own, which then counts on both sides. If it goes out and
/// back once more in the frame, there or to ServerStorage, the inputs come once more. It is the same with one of the place's Studio hierarchy that
/// the server first looked at while it was there, and with streaming.
#[test]
fn a_vehicle_seat_back_from_another_players_gui_brings_the_servers_inputs_once() {
    let (_project, root) = studio_project("seat-inputs-gui");
    let dir = scratch("seat-inputs-gui-run");
    let harness = dir.join("Gui.luau");
    std::fs::write(&harness, r##"
local Heartbeat = game:GetService("RunService").Heartbeat
local Players = game:GetService("Players")
-- (a seat the client had or not, in a folder or alone. "Before": written before it comes back too. "Twice": it goes out and back once more, there or to ServerStorage.
-- "Looked at": one of the place's Studio hierarchy. "Kept": the server writes nothing)
local WAYS = { "Known", "Alone", "New", "New alone", "Before", "Twice", "Twice, by the storage", "New, twice by the storage", "Looked at", "Kept" }
local function Frames(Count) for _ = 1, Count do Heartbeat:Wait() end end
local function New(Class, Name, Parent)
    local Made = Instance.new(Class)
    if Class == "VehicleSeat" then Made.Anchored = true end
    Made.Name, Made.Parent = Name, Parent
    return Made
end
local function Hear(Seat, Log)
    Seat:GetPropertyChangedSignal("ThrottleFloat"):Connect(function() table.insert(Log, `{Seat.ThrottleFloat}`) end)
end
return {
    Server = function()
        repeat task.wait() until #Players:GetPlayers() == 2
        local One, Two = Players:GetPlayerByUserId(41), Players:GetPlayerByUserId(42)
        local Call = New("RemoteFunction", "Call", workspace)
        local Home = New("Part", "Home", workspace)
        Home.Anchored, One.ReplicationFocus, Two.ReplicationFocus = true, Home, Home
        local Roots, Seats, Logs = {}, {}, {}
        Frames(12)
        local Gui = One:WaitForChild("PlayerGui")
        for _, Way in WAYS do
            local First = if string.find(Way, "New") then Gui else workspace
            local Alone = Way == "Alone" or Way == "New alone"
            local Name = `{Way}, the seat`
            if Way == "Looked at" then
                Roots[Way] = game:GetService("ReplicatedStorage"):FindFirstChild("Props")
                continue
            end
            Roots[Way] = if Alone then New("VehicleSeat", Name, First) else New("Folder", Way, First)
            Seats[Way] = if Alone then Roots[Way] else New("VehicleSeat", Name, Roots[Way])
        end
        workspace:SetAttribute("Do", "get ready")
        Frames(24)
        for _, Root in Roots do Root.Parent = Gui end
        Frames(24)
        if Roots["Looked at"] then Seats["Looked at"] = Roots["Looked at"].Kart end
        for Way, Seat in Seats do Logs[Way] = {} Hear(Seat, Logs[Way]) end
        Frames(4)
        for _, Way in WAYS do
            local Root, Seat = Roots[Way], Seats[Way]
            if not Seat then continue end
            local function Ask() task.spawn(function() print(`{Way}, in the call`, Call:InvokeClient(Two, Way, Seat)) end) end
            if Way == "Before" then Seat.ThrottleFloat = 0.25 end
            Root.Parent = workspace
            Ask()
            if string.find(Way, "wice") then
                Root.Parent = if string.find(Way, "storage") then game:GetService("ServerStorage") else Gui
                Root.Parent = workspace
                Ask()
            end
            if Way ~= "Kept" then Seat.ThrottleFloat = 0.75 end
        end
        Frames(24)
        for _, Way in WAYS do if Seats[Way] then print(`{Way}: {Seats[Way].ThrottleFloat}, heard {table.concat(Logs[Way], " ")}`) end end
        workspace:SetAttribute("Do", "say")
        Frames(24)
    end,
    Client = function()
        local Id = Players.LocalPlayer.UserId
        while not workspace:GetAttribute("Do") do task.wait() end
        local Seats, Logs = {}, {}
        workspace.Call.OnClientInvoke = function(Way, Seat)
            Seats[Way] = Seat
            local Had = Seat.ThrottleFloat
            if not Logs[Way] then Logs[Way] = {} Hear(Seat, Logs[Way]) end
            Seat.ThrottleFloat = 0.5
            return Had
        end
        workspace:GetAttributeChangedSignal("Do"):Connect(function()
            for _, Way in WAYS do
                local Seat = Seats[Way] or workspace:FindFirstChild(`{Way}, the seat`, true) or Way == "Looked at" and workspace:FindFirstChild("Kart", true)
                if Seat then print(`{Id} {Way}: {Seat.ThrottleFloat}, heard {table.concat(Logs[Way] or {}, " ")}`) end
            end
        end)
    end,
}
"##).unwrap();
    for more in [&[][..], &["--latency", "4"], &["--streaming", "128"]] {
        let words: Vec<String> = [&["--harness", &*harness.to_string_lossy(), "--roots", &*root.to_string_lossy(), "--run-context", "loopback", "--physics", "on", "--seconds", "3",
            "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":42}}]"#], more].concat().iter().map(|word| word.to_string()).collect();
        let (done, _) = run::execute(&run::parse(&words, false).unwrap(), &Host::default(), false).unwrap();
        let lines = lines(&done.summary);
        assert!(!lines.iter().any(|line| line.contains("in the call 0.5")), "{more:?}, a return without the server's inputs: {lines:#?}");
        for wanted in ["print: Kept, in the call 0", "print: Kept: 0.5, heard 0.5", "print: 42 Kept: 0.5, heard 0.5"] {
            assert!(lines.iter().any(|line| line.ends_with(wanted)), "{more:?}, no {wanted}: {lines:#?}");
        }
        for way in ["Known", "Alone", "New", "New alone", "Before", "Twice", "Twice, by the storage", "New, twice by the storage", "Looked at"] {
            // (the server's own two writes, each heard once the frame has both; the client's write after each return and the return between them)
            let (server, client) = (if way == "Before" { "0.75 0.75 0.5" } else { "0.75 0.5" }, if way.contains("wice") { "0.5 0.5 0.5" } else { "0.5" });
            for wanted in [format!("print: {way}, in the call 0.75"), format!("print: {way}: 0.5, heard {server}"), format!("print: 41 {way}: 0.5, heard "), format!("print: 42 {way}: 0.5, heard {client}")] {
                assert!(lines.iter().any(|line| line.ends_with(&wanted)), "{more:?}, no {wanted}: {lines:#?}");
            }
        }
    }
}

/// With streaming, what holds the VehicleSeats that come back is looked at once a frame for being out of a client's range, however many come back in it
#[test]
fn what_holds_the_vehicle_seats_that_come_back_is_looked_at_once_a_frame() {
    let script = r##"
return {
    Server = function(Context)
        local function New(Class, Name, Parent)
            local Made = Instance.new(Class)
            if Class ~= "Folder" then Made.Anchored = true end
            Made.Name, Made.Parent = Name, Parent
            return Made
        end
        Context.Player.ReplicationFocus = New("Part", "Home", workspace)
        local Top = New("Folder", "Top", nil)
        local Inner = Top
        for Depth = 2, 60 do Inner = New("Folder", `Depth{Depth}`, Inner) end
        local Seats = {}
        for Index = 1, 40 do Seats[Index] = New("VehicleSeat", "Seat", Inner) end
        Top.Parent = workspace
        task.wait(.2)
        for _ = 1, 3 do
            Top.Parent = game:GetService("ServerStorage")
            task.wait(.1)
            Top.Parent = workspace
            task.wait(.1)
        end
        workspace:SetAttribute("Do", "write")
        task.wait(.2)
        local Driven = 0
        for _, Seat in Seats do if Seat.ThrottleFloat == 0.5 then Driven += 1 end end
        print("driven", Driven)
    end,
    Client = function()
        workspace:GetAttributeChangedSignal("Do"):Connect(function()
            for _, Seat in workspace.Top:GetDescendants() do if Seat:IsA("VehicleSeat") then Seat.ThrottleFloat = 0.5 end end
        end)
    end,
}
"##;
    let before = crate::loopback::replicate::LOOKED_ABOVE.with(|looked| looked.get());
    let summary = run_pair("seat-inputs-deep", script, None, &["--physics", "on", "--streaming", "128", "--seconds", "2"]);
    let looked = crate::loopback::replicate::LOOKED_ABOVE.with(|looked| looked.get()) - before;
    let lines = lines(&summary);
    assert!(has(&lines, "server print: driven 40"), "{lines:?}");
    // (three times 40 seats with four messages each, in 60 folders, the Workspace and the DataModel)
    assert!((3 * 40..=3 * (40 + 60 + 2)).contains(&looked), "{looked} looks");
}

/// A seat that came back into the containers with its folder and left it in the same frame is back: the client has the server's inputs and
/// the server hears its next write, by the seat's own move, by that of the folder between, and by a move out of it and in again
/// (Studio 0.751: tools/parity/probes/loopback/studio_vehicle_seat_input.luau). So is one whose folder leaves and comes back once more in that
/// frame, one that came back before with something else in it, and one made in that frame. A seat moved into a folder that leaves in that same
/// frame is away with it, also for the values it has when it is back; if the folder comes back in that frame too, its client's next write counts.
/// A seat made and taken out within a frame has the server's inputs when it is back, and nothing of what the client wrote to it. And the next
/// ordinary return of the seats that left their folder is one as any other.
#[test]
fn a_vehicle_seat_moved_out_of_its_folder_as_that_comes_back_drives_again() {
    let script = r##"
local Heartbeat = game:GetService("RunService").Heartbeat
local Away = game:GetService("ServerStorage")
local function Frames(Count) for _ = 1, Count do Heartbeat:Wait() end end
local function New(Class, Name, Parent)
    local Made = Instance.new(Class)
    if Class == "VehicleSeat" then Made.Anchored = true end
    Made.Name, Made.Parent = Name, Parent
    return Made
end
return {
    Server = function()
        game:GetService("Players").PlayerAdded:Wait()
        local Folder = New("Folder", "Folder", workspace)
        local Mid = New("Folder", "Mid", Folder)
        local Seats = { New("VehicleSeat", "Alone", Folder), New("VehicleSeat", "Within", Mid), New("VehicleSeat", "Again", Folder), New("VehicleSeat", "Stayed", Folder),
            New("VehicleSeat", "Carried", workspace), New("VehicleSeat", "Briefly", workspace) }
        local Crate, Box = New("Folder", "Crate", workspace), New("Folder", "Box", workspace)
        local Twice, Shell = New("Folder", "Twice", workspace), New("Folder", "Shell", workspace)
        table.insert(Seats, New("VehicleSeat", "Out twice", Twice))
        table.insert(Seats, New("VehicleSeat", "Old", workspace))
        local function Say(When)
            local Values = {}
            for Index, Seat in Seats do Values[Index] = Seat.ThrottleFloat end
            print(When, table.concat(Values, " "))
        end
        local function Do(What) workspace:SetAttribute("Do", What) Frames(24) end
        Do("get ready")
        Folder.Parent, Twice.Parent, Seats[8].Parent = Away, Away, Away
        local Flash = New("VehicleSeat", "Flash", workspace)
        Flash.Parent = Away
        Seats[5].Parent, Seats[6].Parent = Crate, Box
        Crate.Parent, Box.Parent = Away, Away
        Box.Parent = workspace
        Frames(24)
        Do("write 0.75")
        Say("away")
        Folder.Parent, Crate.Parent = workspace, workspace
        Seats[1].Parent, Mid.Parent, Seats[3].Parent = workspace, workspace, workspace
        Seats[3].Parent = Folder
        Twice.Parent = workspace
        Seats[7].Parent = workspace
        Seats[7].Parent = Twice
        Twice.Parent = Away
        Twice.Parent = workspace
        Seats[7].Parent = workspace
        table.insert(Seats, New("VehicleSeat", "New", Shell))
        Seats[8].Parent = Shell
        Shell.Parent = Away
        Shell.Parent = workspace
        Seats[8].Parent, Seats[9].Parent = workspace, workspace
        Flash.ThrottleFloat = -.5
        Flash.Parent = workspace
        Frames(24)
        Do("read")
        Do("write 0.5")
        Say("back")
        Seats[1].Parent, Mid.Parent, Seats[3].Parent = Away, Away, Away
        Frames(24)
        Do("write -0.75")
        Say("away once more")
        Seats[1].Parent, Mid.Parent, Seats[3].Parent = workspace, workspace, workspace
        Frames(24)
        Do("read")
        Do("write -0.25")
        Say("back once more")
    end,
    Client = function()
        while not workspace:GetAttribute("Do") do task.wait() end
        local Folder = workspace.Folder
        local Seats = { Folder.Alone, Folder.Mid.Within, Folder.Again, Folder.Stayed, workspace.Carried, workspace.Briefly, workspace.Twice["Out twice"], workspace.Old }
        local Flash
        workspace.ChildAdded:Connect(function(Child)
            if Child.Name == "New" and not table.find(Seats, Child) then table.insert(Seats, Child) end
            if Child.Name == "Flash" and not Flash then
                Flash = Child
                Child.SteerFloat = .75
            end
        end)
        workspace:GetAttributeChangedSignal("Do"):Connect(function()
            local What = workspace:GetAttribute("Do")
            local Value, Values = tonumber(string.match(What, "^write (.*)$")), {}
            for Index, Seat in Seats do
                if Value then Seat.ThrottleFloat = Value end
                Values[Index] = `{Seat.ThrottleFloat} in {Seat.Parent and Seat.Parent.Name}`
            end
            if What == "read" then
                print("back", table.concat(Values, ", "))
                print("Flash", Flash.ThrottleFloat, Flash.SteerFloat, Flash.Parent)
            end
        end)
    end,
}
"##;
    let summary = run_pair("seat-inputs-left", script, None, &["--physics", "on", "--seconds", "6", "--latency", "4"]);
    let lines = lines(&summary);
    for wanted in ["server print: away 0 0 0 0 0 0.75 0 0",
        "client print: back 0 in Workspace, 0 in Mid, 0 in Folder, 0 in Folder, 0 in Crate, 0.75 in Box, 0 in Workspace, 0 in Workspace, 0 in Workspace",
        "client print: Flash -0.5 0 Workspace", "server print: back 0.5 0.5 0.5 0.5 0.5 0.5 0.5 0.5 0.5",
        "server print: away once more 0.5 0.5 0.5 -0.75 -0.75 -0.75 -0.75 -0.75 -0.75",
        "client print: back 0.5 in Workspace, 0.5 in Mid, 0.5 in Workspace, -0.75 in Folder, -0.75 in Crate, -0.75 in Box, -0.75 in Workspace, -0.75 in Workspace, -0.75 in Workspace",
        "server print: back once more -0.25 -0.25 -0.25 -0.25 -0.25 -0.25 -0.25 -0.25 -0.25"] {
        assert!(has(&lines, wanted), "no {wanted}: {lines:#?}");
    }
}

/// What a client's scripts do to a Sound of the server's reaches the server and the other clients: the calls' events, Playing and TimePosition,
/// and nothing else. The other clients' copies fire Changed for TimePosition too, the server's Sound doesn't, and for each of several writes
/// in a frame, which come after one another as they were made. Its author gets no echo, and
/// with SoundService.RespectFilteringEnabled on it all stays there (Studio 0.751: tools/parity/probes/loopback/studio_client_sound.luau,
/// studio_client_sound_players.luau).
#[test]
fn a_sound_a_client_plays_plays_on_the_server_and_the_other_clients() {
    let summary = run_pair(
        "client-sound",
        r##"
local Players, SoundService = game:GetService("Players"), game:GetService("SoundService")
local function hear(sound)
    local log = {}
    for _, name in { "Played", "Paused", "Resumed", "Stopped" } do
        sound[name]:Connect(function() table.insert(log, name) end)
    end
    sound.Changed:Connect(function(name) table.insert(log, `{name}={sound[name]}`) end)
    return function(who)
        print(who, #log == 0 and "nothing" or table.concat(log, " "), "|", sound.Playing, sound.TimePosition, sound.Volume)
        table.clear(log)
    end
end
return {
    Server = function()
        local sound = Instance.new("Sound")
        sound.Name, sound.Parent = "Bell", workspace
        local say = hear(sound)
        task.wait(1)
        for step = 1, 7 do
            if step == 7 then SoundService.RespectFilteringEnabled = true end
            task.wait(.3)
            workspace:SetAttribute("Step", step)
            task.wait(.3)
            say(`{step} server`)
        end
    end,
    Client = function()
        local sound = workspace:WaitForChild("Bell")
        local id = Players.LocalPlayer.UserId
        local say = hear(sound)
        workspace:GetAttributeChangedSignal("Step"):Connect(function()
            local step = workspace:GetAttribute("Step")
            if id == 41 then
                if step == 1 then sound:Play()
                elseif step == 2 then sound.TimePosition, sound.Volume = 3, 2
                elseif step == 3 then sound:Pause() sound.Playing = true
                elseif step == 4 then sound:Pause()
                elseif step == 5 then sound:Resume()
                elseif step == 6 then sound:Stop()
                else sound:Play() end
            end
            task.wait(.3)
            say(`{step} {id}`)
        end)
    end,
}
"##,
        None,
        &["--seconds", "6", "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#],
    );
    let lines = lines(&summary);
    for wanted in ["1 server Played Playing=true | true 0 0.5", "1 41 Played Playing=true | true 0 0.5", "1 93 Played Playing=true | true 0 0.5",
        "2 server nothing | true 3 0.5", "2 41 TimePosition=3 Volume=2 | true 3 2", "2 93 TimePosition=3 | true 3 0.5",
        "3 server Paused Playing=true Playing=true | true 3 0.5", "3 41 Paused Playing=true Playing=true | true 3 2", "3 93 Paused Playing=true Playing=true | true 3 0.5",
        "4 server Paused Playing=false | false 3 0.5", "4 41 Paused Playing=false | false 3 2", "4 93 Paused Playing=false | false 3 0.5",
        "5 server Resumed Playing=true | true 3 0.5", "5 41 Resumed Playing=true | true 3 2", "5 93 Resumed Playing=true | true 3 0.5",
        "6 server Stopped Playing=false | false 0 0.5", "6 41 Stopped Playing=false TimePosition=0 | false 0 2", "6 93 Stopped Playing=false TimePosition=0 | false 0 0.5",
        "7 server nothing | false 0 0.5", "7 41 Played Playing=true | true 0 2", "7 93 nothing | false 0 0.5"] {
        assert!(lines.iter().any(|line| line.ends_with(&format!("print: {wanted}"))), "no {wanted}: {lines:#?}");
    }
}

/// A server's write of a Sound after a client's of the same frame is the last each client hears of it, also where the server had written
/// it before the client's came (from an OnServerInvoke, which runs in its place among them) and however much else that frame changed before, between and after them.
/// What it wrote before goes out as it was then: the other client reads it in a call that the server makes in between, and the client that
/// writes ends with it, unless it writes the Sound again after hearing it (studio_client_sound_crossing.luau).
#[test]
fn a_servers_write_of_a_sound_after_a_clients_is_the_last_everywhere() {
    for (latency, others) in [("1", 0), ("2", 0), ("1", 9000), ("2", 9000)] {
        let harness = r##"
local Players = game:GetService("Players")
local NAMES = { "Seek", "Bell", "Once", "Mid" }
return {
    Server = function()
        local Ask, Look, After, S = Instance.new("RemoteFunction"), Instance.new("RemoteFunction"), Instance.new("RemoteEvent"), {}
        Ask.Name, Look.Name, After.Name = "Ask", "Look", "After"
        for _, Name in NAMES do
            S[Name] = Instance.new("Sound")
            S[Name].Name, S[Name].Parent = Name, workspace
        end
        local function Others(Name) for Count = 1, OTHERS do workspace:SetAttribute(Name, Count) end end
        Ask.OnServerInvoke = function()
            Others("Before")
            S.Seek.TimePosition = 5
            S.Once.TimePosition = 5
            S.Mid.TimePosition = 4
            S.Mid.TimePosition = 5
            S.Bell:Play()
            for _, Player in Players:GetPlayers() do task.spawn(Look.InvokeClient, Look, Player) end
            Others("Between")
        end
        After.OnServerEvent:Connect(function()
            S.Seek.TimePosition = 7
            S.Bell:Play()
            Others("After")
        end)
        Ask.Parent, Look.Parent, After.Parent = workspace, workspace, workspace
        task.wait(1.5)
        print("server", S.Seek.TimePosition, S.Bell.Playing, S.Once.TimePosition, S.Mid.TimePosition)
    end,
    Client = function()
        local Ask, After, S = workspace:WaitForChild("Ask"), workspace:WaitForChild("After"), {}
        for _, Name in NAMES do S[Name] = workspace:WaitForChild(Name) end
        workspace:WaitForChild("Look").OnClientInvoke = function()
            print(Players.LocalPlayer.UserId, "in the call", S.Mid.TimePosition, S.Bell.Playing)
        end
        task.wait(0.5)
        if Players.LocalPlayer.UserId == 41 then
            task.spawn(Ask.InvokeServer, Ask)
            S.Seek.TimePosition = 2
            S.Once.TimePosition = 2
            S.Mid.TimePosition = 2
            S.Mid.TimePosition = 3
            S.Bell:Play()
            S.Bell:Stop()
            After:FireServer()
            task.wait()
            S.Once.TimePosition = 3
        end
        task.wait(1)
        print(Players.LocalPlayer.UserId, S.Seek.TimePosition, S.Bell.Playing, S.Once.TimePosition, S.Mid.TimePosition)
    end,
}
"##;
        let summary = run_pair(
            "client-sound-last",
            &harness.replace("OTHERS", &others.to_string()),
            None,
            &["--latency", latency, "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#],
        );
        let lines = lines(&summary);
        let writer = if latency == "1" { "41 7 true 3 5" } else { "41 7 true 5 5" };
        for line in ["server 7 true 3 3", "93 7 true 3 3", writer, "41 in the call 5 true", "93 in the call 5 true"] {
            assert!(lines.iter().any(|have| have.ends_with(&format!("print: {line}"))), "latency {latency}, {others} others, {line}: {lines:#?}");
        }
    }
}

/// So does a Sound that comes back in that frame from the PlayerGui of the client that writes it, whether the other client had it before or
/// not, and wherever among the writes it comes back.
#[test]
fn a_servers_write_of_a_sound_that_comes_back_is_the_last_everywhere() {
    for latency in ["1", "2"] {
        let summary = run_pair(
            "client-sound-back",
            r##"
local Players = game:GetService("Players")
local function Each(Do)
    for _, Kind in { "New", "Old" } do
        for _, How in { "Before", "Between", "First", "Last" } do Do(Kind .. How, How, Kind == "Old") end
    end
end
return {
    Server = function()
        local Ask, After, S = Instance.new("RemoteFunction"), Instance.new("RemoteEvent"), {}
        Ask.Name, After.Name = "Ask", "After"
        while #Players:GetPlayers() < 2 do task.wait() end
        local Gui = Players:GetPlayerByUserId(41):WaitForChild("PlayerGui")
        Each(function(Name, _, Old)
            S[Name] = Instance.new("Sound")
            S[Name].Name, S[Name].Parent = Name, if Old then workspace else Gui
        end)
        task.wait(0.3)
        Each(function(Name) S[Name].Parent = Gui end)
        local function Write(At, First, Last)
            Each(function(Name, How)
                if How == First then S[Name].Parent = workspace end
                S[Name].TimePosition = At
                S[Name]:Play()
                if How == Last then S[Name].Parent = workspace end
            end)
        end
        Ask.OnServerInvoke = function() Write(5, "Before", "Between") end
        After.OnServerEvent:Connect(function() Write(7, "First", "Last") end)
        Ask.Parent, After.Parent = workspace, workspace
    end,
    Client = function()
        local Ask, After, Me = workspace:WaitForChild("Ask"), workspace:WaitForChild("After"), Players.LocalPlayer
        task.wait(0.8)
        if Me.UserId == 41 then
            local S = {}
            Each(function(Name) S[Name] = Me.PlayerGui[Name] end)
            task.spawn(Ask.InvokeServer, Ask)
            Each(function(Name)
                S[Name].TimePosition = 2
                S[Name]:Play()
                S[Name]:Stop()
            end)
            After:FireServer()
        end
        task.wait(0.7)
        Each(function(Name)
            local Copy = workspace:FindFirstChild(Name)
            print(Me.UserId, Name, Copy and Copy.TimePosition, Copy and Copy.Playing)
        end)
    end,
}
"##,
            None,
            &["--latency", latency, "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#],
        );
        let lines = lines(&summary);
        for who in ["41", "93"] {
            for name in ["NewBefore", "NewBetween", "NewFirst", "NewLast", "OldBefore", "OldBetween", "OldFirst", "OldLast"] {
                assert!(lines.iter().any(|line| line.ends_with(&format!("print: {who} {name} 7 true"))), "latency {latency}, {who} {name}: {lines:#?}");
            }
        }
    }
}

/// The server and a client write one Sound at about the same time. With a latency of 1 the later write finds the earlier one there, and is the
/// last on both sides (here the client's, a frame later); with 2 the two cross, and each side ends with the other's.
#[test]
fn writes_of_a_sound_from_both_sides_at_once_cross_from_a_latency_of_two() {
    for (latency, wait, server, client) in [("1", 4, "2 false", "2 false"), ("2", 3, "2 false", "5 true")] {
        let harness = r##"
return {
    Server = function()
        local Seek, Bell = Instance.new("Sound"), Instance.new("Sound")
        Seek.Name, Bell.Name = "Seek", "Bell"
        Seek.Parent, Bell.Parent = workspace, workspace
        task.wait(1)
        workspace:SetAttribute("Go", true)
        for _ = 1, 4 do task.wait() end
        Seek.TimePosition = 5
        Bell.Playing = true
        task.wait(0.5)
        print("server", Seek.TimePosition, Bell.Playing)
    end,
    Client = function()
        local Seek, Bell = workspace:WaitForChild("Seek"), workspace:WaitForChild("Bell")
        workspace:GetAttributeChangedSignal("Go"):Wait()
        for _ = 1, WAIT + 1 do task.wait() end
        Seek.TimePosition = 2
        Bell.Playing = true
        Bell.Playing = false
        task.wait(0.5)
        print("client", Seek.TimePosition, Bell.Playing)
    end,
}
"##;
        let summary = run_pair("client-sound-cross", &harness.replace("WAIT", &wait.to_string()), None, &["--latency", latency]);
        let lines = lines(&summary);
        for (side, end) in [("server", server), ("client", client)] {
            assert!(has(&lines, &format!("{side} print: {side} {end}")), "latency {latency}, {side}: {lines:#?}");
        }
    }
}

/// A player simulates and moves a part. In one callback the server joins it to another part, or changes a joint or a constraint it has, and
/// takes that back, there or in a later callback before the frame's simulation, with the frame's update of who has which part in between: where the part ends as it began, none of its motion is lost, whatever it was joined to, by which joint and how, with a
/// read in between, an owner set for it or for another part, or nothing. Those that a read left elsewhere aren't looked at.
#[test]
fn what_a_server_does_to_a_joint_and_takes_back_costs_its_player_no_frame() {
    for (latency, from, to) in ["1", "6"].into_iter().flat_map(|latency| [(latency, "Heartbeat", "Heartbeat"), (latency, "PreAnimation", "PreSimulation"), (latency, "Heartbeat", "PreSimulation")]) {
        let summary = run_pair(
            "joint-taken-back",
            &r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local From, To = "FROM", "TO"
return {
    Server = function()
        Players.CharacterAutoLoads = false
        workspace.Gravity = 0
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local All, Count = {}, 0
        local function Part(Name, Size, At, Anchored)
            local Made = Instance.new("Part")
            Made.Name, Made.Size, Made.Position, Made.Anchored, Made.CanCollide, Made.CanTouch, Made.Parent = Name, Size, At, Anchored == true, false, false, workspace
            return Made
        end
        local function Rope(From, To)
            local Made = Instance.new("RopeConstraint")
            Made.Attachment0, Made.Attachment1, Made.Length = Instance.new("Attachment", From), Instance.new("Attachment", To), 1000
            return Made
        end
        for _, Other in { "anchored", "larger", "smaller", "held", "own" } do
            for _, Kind in { "Weld", "Motor6D", "WeldConstraint", "Motor" } do
                for _, Act in { "made, destroyed", "made, disabled", "set, set back", "made, written, destroyed", "written, written back", "written, destroyed", "turned, written, destroyed", "rope" } do
                    local Turned = Act:find("^turned")
                    local Stands = Turned or Act:find("^written") or Act == "rope"
                    if Stands and Other == "anchored" or Act:find("written") and Kind == "WeldConstraint" then continue end
                    if Turned and Kind == "Weld" or not Turned and Kind == "Motor" then continue end
                    for _, Between in { "nothing", "a read", "another's owner", "another's owner left to itself", "its owner" } do
                        Count += 1
                        local At = Vector3.new(Count * 30, 100, 0)
                        local Mover, Pin = Part("Mover", Vector3.new(4, 5, 2), At), Part("Pin", Vector3.one, At + Vector3.new(0, 40, 0), true)
                        local Size = if Other == "larger" then Vector3.new(9, 9, 9) else Vector3.new(3, 1, 3)
                        local To = if Other == "anchored" then Pin else Part("To", Size, At + Vector3.new(0, 20, 0))
                        if Other == "own" then
                            local Own = Instance.new("WeldConstraint")
                            Own.Part0, Own.Part1, Own.Parent = Mover, To, Mover
                        end
                        local Held = Rope(Pin, To)
                        if Other == "held" then Held.Parent = Pin end
                        local Joint = Instance.new(Kind)
                        if Kind ~= "WeldConstraint" then Joint.C0 = CFrame.new(0, 7, 0) end
                        Joint.Part0 = To
                        if Act ~= "set, set back" then Joint.Part1 = Mover else Joint.Parent = To end
                        if Stands then Joint.Parent = To end
                        table.insert(All, { Name = `{Other}, {Kind}, {Act}, {Between}`, Other = Other, Act = Act, Between = Between, Mover = Mover, To = To, Pin = Pin, Joint = Joint, Rope = if Other == "held" then Rope(Pin, Mover) else Held, Still = 0 })
                    end
                end
            end
        end
        local Another = Part("Another", Vector3.one, Vector3.new(0, 200, 0))
        for _ = 1, 10 do RunService.Heartbeat:Wait() end
        for _, Case in All do
            Case.Mover:SetNetworkOwner(Player)
            if Case.Other ~= "anchored" then Case.To:SetNetworkOwner(Player) end
        end
        for _ = 1, 50 do RunService.Heartbeat:Wait() end
        -- (the simulation step turns these before the callback)
        RunService.PreSimulation:Wait()
        for _, Case in All do
            if Case.Joint:IsA("Motor") and Case.Act:find("^turned") then
                if Case.Joint:IsA("Motor6D") then Case.Joint.Transform = CFrame.new(0, 0.05, 0) else Case.Joint.MaxVelocity, Case.Joint.DesiredAngle = 0.03, 3 end
            end
        end
        RunService.Heartbeat:Wait()
        if From ~= "Heartbeat" then RunService[From]:Wait() end
        local function Change(Case)
            local Mover, Joint, Act = Case.Mover, Case.Joint, Case.Act
            local function Between()
                if From ~= To then coroutine.yield() end
                if Case.Between == "a read" then
                    local _ = Mover.Position
                elseif Case.Between == "another's owner" then
                    Another:SetNetworkOwner(Player)
                elseif Case.Between == "another's owner left to itself" then
                    Another:SetNetworkOwnershipAuto()
                elseif Case.Between == "its owner" and Mover:CanSetNetworkOwnership() then
                    Mover:SetNetworkOwner(Player)
                end
            end
            if Act:find("^made") then
                Joint.Parent = Case.To
                Between()
                if Act == "made, disabled" then Joint.Enabled = false end
                if Act == "made, written, destroyed" then Joint.C0 = CFrame.new(0, 9, 0) Between() end
                if Act:find("destroyed") then Joint:Destroy() end
            elseif Act == "set, set back" then
                Joint.Part1 = Mover
                Between()
                Joint.Part1 = nil
            elseif Act == "rope" then
                Case.Rope.Parent = Case.Pin
                Between()
                Case.Rope:Destroy()
            else
                Joint.C0 = CFrame.new(0, 9, 0)
                Between()
                if Act:find("destroyed") then Joint:Destroy() else Joint.C0 = CFrame.new(0, 7, 0) end
            end
        end
        for _, Case in All do
            Case.Up, Case.Thread = Case.Mover.Position.Y, coroutine.create(Change)
            assert(coroutine.resume(Case.Thread, Case))
        end
        if From ~= To then RunService[To]:Wait() end
        for _, Case in All do
            while coroutine.status(Case.Thread) ~= "dead" do assert(coroutine.resume(Case.Thread)) end
            local At = Case.Mover.Position
            Case.Moved, Case.Last, Case.Up = math.abs(At.Y - Case.Up) > 0.01, At.Z, At.Y
        end
        -- (the frame in which a later callback took it back has moved it by then)
        if To ~= "Heartbeat" then RunService.Heartbeat:Wait() end
        for _ = 1, 40 do
            RunService.Heartbeat:Wait()
            for _, Case in All do
                local Z = Case.Mover.Position.Z
                if Z < Case.Last + 0.01 then Case.Still += 1 end
                Case.Last = Z
            end
        end
        local Stay = 0
        for _, Case in All do
            if Case.Moved then continue end
            Stay += 1
            local Up = Case.Mover.Position.Y - Case.Up
            if Case.Still > 0 or math.abs(Up) > 0.1 then print(Case.Name, "lost", if math.abs(Up) > 0.1 then `{Case.Still} and up {math.round(Up)}` else Case.Still) end
        end
        print(Count, "cases,", Stay, "end where they began")
    end,
    Client = function()
        while true do
            for _, Made in workspace:GetChildren() do
                if Made.Name == "Mover" and Made.AssemblyLinearVelocity.Z < 5 then Made.AssemblyLinearVelocity = Vector3.new(0, 0, 10) end
            end
            RunService.Heartbeat:Wait()
        end
    end,
}
"##.replace("FROM", from).replace("TO", to),
            None, &["--physics", "on", "--seconds", "5", "--latency", latency],
        );
        let lines = lines(&summary);
        // (an anchored part takes the owner a script set, however short it holds the other, and that one's player has it anew, which can take a
        // frame: held_briefly_owner.luau has who has it then, and main loses the same frame in the same cases. Read before a later callback lets
        // go, the other has stopped. And a joint that is there as a frame's first messages come holds up the pose in them, as on main where
        // the other hangs from a larger part)
        let lasts = |line: &str| {
            let (name, lost) = line.strip_prefix("server print: ").and_then(|line| line.rsplit_once(" lost ")).expect("a case and its frames");
            match (from, name.split(',').next()) {
                ("Heartbeat", Some("anchored")) if to == "Heartbeat" => latency == "6" && lost == "1",
                (_, Some("anchored")) => from != to && name.contains(", WeldConstraint, ") && name.ends_with(", a read") && lost == "40",
                // (up 27: the client had the joint for a frame, and the part is where that put it)
                ("Heartbeat", Some("larger")) if from != to => ["1", "2", "2 and up 27"].contains(&lost),
                // (the server takes the client's poses from before a `C0` it writes, so until the client has that `C0` the part is where it was: it
                // goes up after the joint is gone)
                // (the client had the joint for a frame, so the place from before it goes out with another grant, a round trip)
                ("Heartbeat", Some("held")) if from != to => lost == "1" || latency == "6" && lost == "11" && (name.contains(", made, ") || name.contains(", set, ")) || latency == "6" && lost == "0 and up 2" && name.contains(" written, destroyed"),
                _ => false,
            }
        };
        let lost: Vec<_> = lines.iter().filter(|line| line.contains(" lost ") && !lasts(line)).collect();
        assert!(lost.is_empty(), "latency {latency}, {from} to {to}: {lost:#?}");
        let stay = lines.iter().find(|line| line.starts_with("server print: 455 cases, ")).unwrap_or_else(|| panic!("latency {latency}, {from} to {to}: {lines:#?}"));
        let began = match (from, to, latency) {
            ("Heartbeat", "PreSimulation", "1") => 391,
            ("Heartbeat", "PreSimulation", _) => 396,
            _ => 423,
        };
        assert!(stay.ends_with(&format!(" {began} end where they began")), "latency {latency}, {from} to {to}: {stay}");
    }
}

/// A server's script joins a part that a rope holds to a larger one that a player simulates and that moves: the rope's part stays and the
/// other goes to it, and the poses the player sent before it heard of the joint don't take them back, nor those of a player who gets the
/// larger part with the joint ("given"). One that is made and destroyed at once ("gone"), also with an owner set for another part in
/// between ("asked"), or written and destroyed ("written"), takes nothing back, and nothing more is sent of a part that its player loses and
/// gets again in between ("taken"), or that leaves the Workspace and comes back ("out") as it does without a joint ("bare"). (Studio 0.751, a play test's server and its client: loopback/studio_weld_to_held.luau "the client's R, which moves".) The
/// player keeps the assembly.
#[test]
fn a_joint_to_a_held_part_is_not_undone_by_poses_from_before_it() {
    for latency in ["1", "6"] {
        let summary = run_pair(
            "weld-to-held-owned",
            r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        workspace.Gravity = 0
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        for _, Case in { "weld", "rope", "motor", "given", "gone", "written", "asked", "taken", "out", "bare" } do
            local function Part(Name, Size, X, Anchored)
                local Made = Instance.new("Part")
                Made.Name, Made.Size, Made.Position, Made.Anchored, Made.CanCollide, Made.Parent = Name, Size, Vector3.new(X, 100, 0), Anchored == true, false, workspace
                return Made
            end
            local Pin, Held, Large = Part("Pin", Vector3.one, 0, true), Part("Held", Vector3.new(3, 1, 3), 0), Part("Large", Vector3.new(4, 5, 2), 10)
            local Other = Part("Other", Vector3.one, 30)
            local Rope, Joint = Instance.new("RopeConstraint"), Instance.new(if Case == "motor" then "Motor6D" else "Weld")
            Rope.Attachment0, Rope.Attachment1, Rope.Length = Instance.new("Attachment", Pin), Instance.new("Attachment", Held), 1000
            Joint.C0, Joint.Part0, Joint.Part1 = CFrame.new(0, 7, 0), Held, Large
            if Case ~= "rope" and Case ~= "given" then Rope.Parent = Pin end
            if Case == "written" then Joint.Parent = Held end
            for _ = 1, 10 do RunService.Heartbeat:Wait() end
            -- (one owner for two that stay joined: different ones would leave them to automatic ownership)
            Held:SetNetworkOwner(if Case == "weld" or Case == "rope" or Case == "motor" or Case == "given" then Player else nil)
            Large:SetAttribute("Case", Case)
            Large:SetNetworkOwner(if Case == "given" then nil else Player)
            for _ = 1, 40 do RunService.Heartbeat:Wait() end
            local Moving, Last, Still = Large.Position.Z > 0.5, Large.Position.Z, 0
            if Case == "given" then Large:SetNetworkOwner(Player) end
            if Case ~= "bare" then Joint.Parent = Held end
            if Case == "rope" or Case == "given" then Rope.Parent = Pin end
            if Case == "written" then Joint.C0 = CFrame.new(0, 9, 0) end
            if Case == "asked" then Other:SetNetworkOwner(Player) end
            if Case == "taken" then Large:SetNetworkOwner(nil) end
            if Case == "out" or Case == "bare" then
                Large.Parent = nil
                Other:SetNetworkOwner(Player)
                Large.Parent = workspace
                Other:SetNetworkOwner(nil)
            end
            if Case == "gone" or Case == "written" or Case == "asked" or Case == "taken" or Case == "out" then Joint:Destroy() end
            if Case == "taken" or Case == "out" or Case == "bare" then Large:SetNetworkOwner(Player) end
            local Off, Apart = 0, 0
            for _ = 1, 40 do
                RunService.Heartbeat:Wait()
                Off = math.max(Off, math.abs(Held.Position.X))
                Apart = math.max(Apart, (Large.Position - Held.Position - Vector3.new(0, 7, 0)).Magnitude)
                if Large.Position.Z < Last + 0.01 then Still += 1 end
                Last = Large.Position.Z
            end
            if Case == "gone" or Case == "written" or Case == "asked" or Case == "out" or Case == "bare" then print(Case, Still, "frames without a move") end
            if Case == "given" then Moving = not Moving and Large.Position.Z > 0.5 end
            print(Case, "moving", Moving, "held", Off < 0.1, "joined", Apart < 0.1, "owner", Large:GetNetworkOwner() == Player, `({Off}, {Apart})`)
            for _, Made in { Pin, Held, Large, Other } do Made:Destroy() end
            for _ = 1, 10 do RunService.Heartbeat:Wait() end
        end
    end,
    Client = function()
        workspace.ChildAdded:Connect(function(Made)
            if Made.Name == "Large" then
                for _ = 1, 30 do RunService.Heartbeat:Wait() end
                local Last = Made.Position
                while Made.Parent do
                    if Made.Position.Z < Last.Z - 0.05 or math.abs(Made.Position.Y - Last.Y) > 1 then print(Made:GetAttribute("Case"), "went from", Last, "to", Made.Position) end
                    Last = Made.Position
                    if Made.AssemblyLinearVelocity.Z < 5 then Made.AssemblyLinearVelocity = Vector3.new(0, 0, 10) end
                    RunService.Heartbeat:Wait()
                end
            end
        end)
    end,
}
"##,
            None, &["--physics", "on", "--seconds", "23", "--latency", latency],
        );
        let lines = lines(&summary);
        for case in ["weld", "rope", "motor", "given"] {
            let wanted = format!("server print: {case} moving true held true joined true owner true");
            assert!(lines.iter().any(|line| line.starts_with(&wanted)), "latency {latency}, {case}: {lines:#?}");
        }
        for case in ["gone", "written", "asked"] {
            assert!(has(&lines, &format!("server print: {case} 0 frames without a move")), "latency {latency}: {lines:#?}");
        }
        assert!(lines.iter().any(|line| line.starts_with("server print: taken ")), "latency {latency}: {lines:#?}");
        assert!(!lines.iter().any(|line| line.contains("taken went from")), "latency {latency}: {lines:#?}");
        let still = ["out", "bare"].map(|case| lines.iter().find_map(|line| line.strip_prefix(&format!("server print: {case} "))?.strip_suffix(" frames without a move")));
        assert!(still[0].is_some() && still[0] == still[1], "latency {latency}: {still:?} {lines:#?}");
    }
}

/// A server builds a model of parts that welds place and anchors them in the same frame: the client gets it as it stands, and nothing is said of the
/// places of its parts a frame later.
#[test]
fn a_model_that_is_anchored_as_it_is_built_comes_in_one_message() {
    let summary = run_pair(
        "anchored-as-built",
        r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local _ = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        for _ = 1, 20 do RunService.Heartbeat:Wait() end
        local Model, Last = Instance.new("Model"), nil
        for Index = 1, 100 do
            local Made = Instance.new("Part")
            Made.Name, Made.Position, Made.Parent = tostring(Index), Vector3.new(Index * 5, 50, 0), Model
            if Last then
                local Weld = Instance.new("Weld")
                Weld.C0, Weld.Part0, Weld.Part1, Weld.Parent = CFrame.new(3, 0, 0), Last, Made, Made
            end
            Last = Made
        end
        Model.Name, Model.Parent = "Built", workspace
        -- (unread, they would stand where they were made)
        for _, Made in Model:GetChildren() do local _ = Made.Position end
        for _, Made in Model:GetChildren() do Made.Anchored = true end
        print("server at", Model["2"].Position.X - Model["1"].Position.X)
    end,
    Client = function()
        local Model = workspace:WaitForChild("Built")
        for _ = 1, 5 do RunService.Heartbeat:Wait() end
        print("client at", Model["2"].Position.X - Model["1"].Position.X)
    end,
}
"##,
        None, &["--physics", "on", "--seconds", "1"],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "server print: server at 3") && has(&lines, "client print: client at 3"), "{lines:#?}");
    assert_eq!(summary["loopback"]["toClient"]["messages"], 1, "{}", summary["loopback"]);
}

/// A player's moving part is joined to one that a rope holds, and the joint's `C0` is written in every Heartbeat after, which nothing reads: the
/// player has it from there as soon as from a joint that stays as it is. One that is made anew with another `C0` each time takes the part back to
/// where the server has it every second frame.
#[test]
fn a_part_whose_joint_is_written_in_every_frame_goes_on() {
    for (latency, seen) in [("1", false), ("1", true), ("6", false)] {
        let summary = run_pair(
            "weld-to-held-every-frame",
            &r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads, workspace.Gravity = false, 0
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local function Part(Size, At, Anchored)
            local Made = Instance.new("Part")
            Made.Size, Made.Position, Made.Anchored, Made.CanCollide, Made.Parent = Size, At, Anchored, false, workspace
            return Made
        end
        local All = {}
        for Index, Way in { "stays", "written", "remade" } do
            local Pin, Held = Part(Vector3.one, Vector3.new(Index * 40, 140, 0), true), Part(Vector3.new(3, 1, 3), Vector3.new(Index * 40, 100, 0), false)
            local Large, Rope = Part(Vector3.new(4, 5, 2), Vector3.new(Index * 40 + 10, 100, 0), false), Instance.new("RopeConstraint")
            Rope.Attachment0, Rope.Attachment1, Rope.Length, Rope.Parent = Instance.new("Attachment", Pin), Instance.new("Attachment", Held), 1000, Pin
            Large.Name = "Large"
            All[Index] = { Way = Way, Held = Held, Large = Large }
        end
        for _ = 1, 10 do RunService.Heartbeat:Wait() end
        for _, Lane in All do
            Lane.Held:SetNetworkOwner(Player)
            Lane.Large:SetNetworkOwner(Player)
        end
        for _ = 1, 30 do RunService.Heartbeat:Wait() end
        local function Weld(Lane, Up)
            Lane.Weld = Instance.new("Weld")
            Lane.Weld.C0, Lane.Weld.Part0, Lane.Weld.Part1, Lane.Weld.Parent = CFrame.new(0, 7 + Up, 0), Lane.Held, Lane.Large, Lane.Held
        end
        for _, Lane in All do Weld(Lane, 0) end
        if SEEN then
            RunService.PreAnimation:Connect(function() end)
            RunService.PostSimulation:Connect(function() for _, Lane in All do local _ = Lane.Large.Position end end)
        end
        for Frame = 1, 60 do
            RunService.Heartbeat:Wait()
            for _, Lane in All do
                if Lane.Way == "written" then Lane.Weld.C0 = CFrame.new(0, 7 + Frame / 20, 0) end
                if Lane.Way == "remade" then
                    Lane.Weld:Destroy()
                    Weld(Lane, Frame / 20)
                end
            end
        end
        -- (frames' worth of its 10 studs a second)
        for _, Lane in All do print(Lane.Way, math.round(Lane.Large.Position.Z * 6)) end
    end,
    Client = function()
        while true do
            for _, Made in workspace:GetChildren() do
                if Made.Name == "Large" and Made.AssemblyLinearVelocity.Z < 5 then Made.AssemblyLinearVelocity = Vector3.new(0, 0, 10) end
            end
            RunService.Heartbeat:Wait()
        end
    end,
}
"##.replace("SEEN", &seen.to_string()),
            None, &["--physics", "on", "--seconds", "3", "--latency", latency],
        );
        let lines = lines(&summary);
        let went = |way: &str| -> i32 { lines.iter().find_map(|line| line.strip_prefix(&format!("server print: {way} "))).unwrap_or_else(|| panic!("{way}: {lines:#?}")).parse().expect("frames") };
        assert!(went("stays") >= if latency == "1" { 57 } else { 47 } && went("written") >= went("stays") - 1, "latency {latency}, seen {seen}: {lines:#?}");
        // (each weld is another grant: at 6 none is heard before the next one)
        assert!(if latency == "1" { went("remade") >= 28 } else { went("remade") == 0 }, "latency {latency}, seen {seen}: {lines:#?}");
    }
}

/// A player's moving part that a joint takes to a held one before the frame's update of who has which part goes on as soon on the server where only
/// the simulation reads where it is as where a script does.
#[test]
fn a_part_that_a_joint_moves_goes_on_as_soon_whether_a_script_reads_it_or_not() {
    for latency in ["1", "6"] {
        let summary = run_pair(
            "weld-to-held-read-late",
            r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads, workspace.Gravity = false, 0
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local function Part(Size, At, Anchored)
            local Made = Instance.new("Part")
            Made.Size, Made.Position, Made.Anchored, Made.CanCollide, Made.Parent = Size, At, Anchored, false, workspace
            return Made
        end
        local All = {}
        for Index = 1, 2 do
            local Pin, Held = Part(Vector3.one, Vector3.new(Index * 40, 140, 0), true), Part(Vector3.new(3, 1, 3), Vector3.new(Index * 40, 100, 0), false)
            local Large, Rope, Weld = Part(Vector3.new(4, 5, 2), Vector3.new(Index * 40 + 10, 100, 0), false), Instance.new("RopeConstraint"), Instance.new("Weld")
            Rope.Attachment0, Rope.Attachment1, Rope.Length, Rope.Parent = Instance.new("Attachment", Pin), Instance.new("Attachment", Held), 1000, Pin
            Weld.C0, Weld.Part0, Weld.Part1 = CFrame.new(0, 7, 0), Held, Large
            Large.Name = "Large"
            All[Index] = { Held = Held, Large = Large, Weld = Weld, Still = 0 }
        end
        for _ = 1, 10 do RunService.Heartbeat:Wait() end
        for _, Lane in All do
            Lane.Held:SetNetworkOwner(Player)
            Lane.Large:SetNetworkOwner(Player)
        end
        for _ = 1, 30 do RunService.Heartbeat:Wait() end
        RunService.PreAnimation:Wait()
        for _, Lane in All do Lane.Weld.Parent = Lane.Held end
        local _ = All[1].Large.Position
        RunService.Heartbeat:Wait()
        for _ = 1, 40 do
            for _, Lane in All do Lane.Last = Lane.Large.Position.Z end
            RunService.Heartbeat:Wait()
            for _, Lane in All do if Lane.Large.Position.Z < Lane.Last + 0.01 then Lane.Still += 1 end end
        end
        print("read", All[1].Still, "not read", All[2].Still, "at", math.round(All[1].Large.Position.Y), math.round(All[2].Large.Position.Y))
    end,
    Client = function()
        while true do
            for _, Made in workspace:GetChildren() do
                if Made.Name == "Large" and Made.AssemblyLinearVelocity.Z < 5 then Made.AssemblyLinearVelocity = Vector3.new(0, 0, 10) end
            end
            RunService.Heartbeat:Wait()
        end
    end,
}
"##,
            None, &["--physics", "on", "--seconds", "3", "--latency", latency],
        );
        let lines = lines(&summary);
        let still = lines.iter().find_map(|line| line.strip_prefix("server print: read ")?.strip_suffix(" at 107 107")?.split_once(" not read ")).unwrap_or_else(|| panic!("latency {latency}: {lines:#?}"));
        assert_eq!(still.0, still.1, "latency {latency}");
    }
}

/// A player's moving part is joined to one that a rope holds, which stays, so that the part goes there, and in the same callback it is taken from its
/// player, given to another or back, held elsewhere meanwhile and let go, and the joint destroyed again: it ends where the joints put it, on every
/// side, once a script's read came while they did, and else where it was. So does one that the server has until then, or that goes to a player in a
/// later callback ("later"). No pose from before puts it elsewhere on the way.
#[test]
fn a_part_that_another_player_gets_while_a_joint_moves_it_ends_where_the_joint_leaves_it() {
    let (was, joined, held, on_larger) = ("10 100", "0 107", "0 47", "0 77");
    let cases = [
        ("joined, given", joined), ("given, joined", joined), ("joined, given, destroyed", was), ("given, joined, destroyed", was),
        ("joined, given, read, destroyed", joined), ("given, joined, read, destroyed", joined), ("joined, read, given, destroyed", joined),
        ("joined, taken, given, read, destroyed", joined), ("joined, read, taken, given, destroyed", joined), ("joined, taken, given, destroyed", was),
        ("joined, taken, returned, read, destroyed", joined), ("joined, read, taken, returned, destroyed", joined), ("joined, taken, returned, destroyed", was),
        ("taken, joined, read, destroyed, given", joined), ("taken, joined, read, destroyed, returned", joined), ("taken, joined, destroyed, given", was),
        ("joined, held, read, let go, destroyed, taken, given", held), ("joined, held, read, destroyed, let go, taken, returned", held),
        ("joined, held, let go, destroyed, taken, given", was), ("held, joined, read, let go, destroyed, taken, given", held),
        ("the server's, joined, read, destroyed, given", joined), ("the server's, joined, destroyed, given", was),
        ("held, read, let go, joined, given, destroyed", held), ("taken, joined, read, destroyed, later, given", joined), ("the server's, joined, read, destroyed, later, given", joined),
        ("the server's, to PreAnimation, joined, read, destroyed, later, given", joined),
        ("joined, moved up, given, read, joined to a larger, destroyed, read, given", on_larger),
        ("automatic, moved up, joined, returned, destroyed", "10 101"),
        ("joined, read, given, anchored", joined), ("the server's, joined, read, anchored", joined), ("joined, anchored", "10 100"),
        ("joined, moved up, given", "0 108"), ("joined, moved up, joined to a larger, given", "0 108"), ("joined, moved up, given, turned up", "0 110"),
        ("joined, read, given, turned up, read", "0 109"), ("joined to a larger, joined, parted from the larger, read, destroyed", joined),
        // (a client hears where a part stands that joints moved and a script then put elsewhere a frame after that)
        ("to PreAnimation, joined, moved up, to PreAnimation, given", "0 108"), ("beside the server's, to PreAnimation, joined, moved up, to PreAnimation, given", "0 108"),
        ("beside the server's, to PreAnimation, joined to a larger, moved up, joined, moved up, to PreAnimation, parted from the larger, destroyed", "0 108"),
        ("the server's, to PreAnimation, moved up, joined, to PostSimulation, moved up", "0 108"),
        // (what the rope holds went along with the part, so its player's poses from before don't take it back)
        ("to PreAnimation, joined, moved up, destroyed, to PreAnimation, joined again", "0 108"),
        // (no place goes out in the callback that takes it from both and gives it away)
        ("beside the server's, to PostSimulation, joined, held, to Heartbeat, destroyed, let go, given, to PreAnimation, joined again", held),
    ];
    // (here nothing waits for PreAnimation, which would read where the parts are: the clients hear of the joint and then that it is gone)
    let undone = [
        ("joined, later, destroyed", was), ("joined, later, destroyed, read", was), ("joined, given, later, destroyed", was), ("joined, later, destroyed, given", was),
        ("joined, later, given, destroyed", was), ("the server's, joined, later, destroyed, given", was), ("joined, later, destroyed, taken, returned", was),
        ("joined, turned up, later, destroyed", was), ("joined, later, turned up, destroyed", was), ("joined, later, destroyed, joined again, destroyed", was),
        ("joined, later, destroyed, joined to a larger", on_larger),
        // (a `C0` written in the frame whose grant told the place from before it)
        ("joined, read, to Heartbeat, turned up", "0 109"), ("joined, given, to Heartbeat, turned up, read", "0 109"),
    ];
    for (latency, cases) in [("1", &cases[..]), ("6", &cases[..]), ("1", &undone[..]), ("6", &undone[..])] {
        let summary = run_pair(
            "weld-to-held-passed-on",
            &r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local function At(Part) return `{math.round((Part.Position.X - Part:GetAttribute("X")) * 10) / 10} {math.round(Part.Position.Y * 10) / 10}` end
return {
    Server = function()
        Players.CharacterAutoLoads = false
        workspace.Gravity = 0
        while #Players:GetPlayers() < 2 do Players.PlayerAdded:Wait() end
        local One, Two, All = Players:GetPlayerByUserId(41), Players:GetPlayerByUserId(93), {}
        for Index, Case in { CASES } do
            local X = Index * 30
            local function Part(Name, Size, At, Anchored)
                local Made = Instance.new("Part")
                Made.Name, Made.Size, Made.Position, Made.Anchored, Made.CanCollide = Name, Size, Vector3.new(X, 0, 0) + At, Anchored == true, false
                Made:SetAttribute("X", X)
                Made:SetAttribute("Case", Case)
                Made.Parent = workspace
                return Made
            end
            local Pin, Post = Part("Pin", Vector3.one, Vector3.new(0, 140, 0), true), Part("Post", Vector3.one, Vector3.new(0, 40, 0), true)
            local Held, Large = Part("Held", Vector3.new(3, 1, 3), Vector3.new(0, 100, 0)), Part("Large", Vector3.new(4, 5, 2), Vector3.new(10, 100, 0))
            local Larger = Part("Larger", Vector3.new(9, 9, 9), Vector3.new(0, 70, 0))
            local Rope = Instance.new("RopeConstraint")
            Rope.Attachment0, Rope.Attachment1, Rope.Length, Rope.Parent = Instance.new("Attachment", Pin), Instance.new("Attachment", Held), 1000, Pin
            local function Weld(To)
                local Made = Instance.new("Weld")
                Made.C0, Made.Part0, Made.Part1 = CFrame.new(0, 7, 0), To, Large
                return Made
            end
            All[Index] = { Case = Case, Held = Held, Large = Large, Post = Post, Larger = Larger, Joint = Weld(Held), Hold = Weld(Post), Other = Weld(Larger) }
        end
        for _ = 1, 10 do RunService.Heartbeat:Wait() end
        for _, Lane in All do
            Lane.Held:SetNetworkOwner(if Lane.Case:find("^beside the server's") then nil else One)
            Lane.Larger:SetNetworkOwner(One)
            Lane.Large:SetNetworkOwner(if Lane.Case:find("^the server's") then nil else One)
        end
        for _ = 1, 30 do RunService.Heartbeat:Wait() end
        for _, Lane in All do task.spawn(function()
            Lane.Moving = Lane.Large.Position.Z > 0.5
            for _, Word in string.split(Lane.Case, ", ") do
                if Word == "later" then RunService.PreSimulation:Wait() end
                local Callback = Word:match("^to (%u%a+)$")
                if Callback then RunService[Callback]:Wait() end
                if Word == "joined" then Lane.Joint.Parent = Lane.Held end
                if Word == "anchored" then Lane.Large.Anchored = true end
                if Word == "turned up" then Lane.Joint.C0 *= CFrame.new(0, 2, 0) end
                if Word == "parted from the larger" then Lane.Other:Destroy() end
                if Word == "moved up" then Lane.Large.CFrame += Vector3.yAxis end
                if Word == "joined to a larger" then Lane.Other.Parent = Lane.Larger end
                if Word == "destroyed" then Lane.Joint:Destroy() end
                if Word == "joined again" then
                    Lane.Joint = Lane.Joint:Clone()
                    Lane.Joint.Parent = Lane.Held
                end
                if Word == "held" then Lane.Hold.Parent = Lane.Post end
                if Word == "let go" then Lane.Hold:Destroy() end
                if Word == "taken" then Lane.Large:SetNetworkOwner(nil) end
                if Word == "automatic" then Lane.Large:SetNetworkOwnershipAuto() end
                if Word == "given" then Lane.Large:SetNetworkOwner(Two) end
                if Word == "returned" then Lane.Large:SetNetworkOwner(One) end
                if Word == "read" then local _ = Lane.Large.Position end
            end
            Lane.Seen = {}
        end) end
        for _ = 1, 40 do
            RunService.Heartbeat:Wait()
            for _, Lane in All do if Lane.Seen then Lane.Seen[At(Lane.Large)] = true end end
        end
        for _, Lane in All do
            local Owner = if Lane.Large.Anchored then nil else Lane.Large:GetNetworkOwner()
            Lane.Seen[At(Lane.Large)] = nil
            print(Lane.Case, "moved", Lane.Moving, "at", At(Lane.Large), "owner", if Owner == One then "one" elseif Owner == Two then "two" else "none", "before", next(Lane.Seen))
        end
        workspace:SetAttribute("Done", true)
        for _ = 1, 10 do RunService.Heartbeat:Wait() end
    end,
    Client = function()
        local Mine, All = Players.LocalPlayer.UserId == 41, {}
        workspace.ChildAdded:Connect(function(Made) if Made.Name == "Large" then table.insert(All, Made) end end)
        workspace:GetAttributeChangedSignal("Done"):Connect(function()
            for _, Made in All do print(Made:GetAttribute("Case"), "at", At(Made)) end
        end)
        while true do
            for _, Made in All do
                if Mine and Made.AssemblyLinearVelocity.Z < 5 then Made.AssemblyLinearVelocity = Vector3.new(0, 0, 10) end
            end
            RunService.Heartbeat:Wait()
        end
    end,
}
"##.replace("CASES", &cases.iter().map(|(case, _)| format!("{case:?}")).collect::<Vec<_>>().join(", ")),
            None, &["--physics", "on", "--seconds", "4", "--latency", latency, "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#],
        );
        let lines = lines(&summary);
        for &(case, at) in cases {
            // (one owner for two that are joined: different ones leave them to automatic ownership)
            let servers = case.contains("the server's") && !case.contains("given");
            let owner = if case.starts_with("given, joined") || case.ends_with("anchored") || servers { "none" } else if case.contains("given") { "two" } else { "one" };
            let moved = !case.starts_with("the server's");
            assert!(has(&lines, &format!("server print: {case} moved {moved} at {at} owner {owner} before nil")), "latency {latency}, {case}: {lines:#?}");
            for client in [41, 93] {
                assert!(has(&lines, &format!("client[{client}] print: {case} at {at}")), "latency {latency}, {case}, client {client}: {lines:#?}");
            }
        }
    }
}
