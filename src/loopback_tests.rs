//! A loopback run's pair (src/loopback): a server and its client in one process. Each test runs a harness with Server and
//! Client sides through `record::run` as `r-engine run --run-context loopback` does, and reads both sides' output.

#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::skateboard::BoardInEngine as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::path::{Path, PathBuf};

use crate::{
    launch::Host,
    player_scripts_tests::write as write_file,
    record::run::{self, RecordArgs},
};

pub(crate) use crate::test_harness::scratch;

/// `r-engine run --run-context loopback` of `harness` (and `extra` arguments) with the project `roots` (none: an empty one), 2 seconds
/// long unless `extra` says `--seconds`: its summary
#[inline(never)]
pub(crate) fn run_pair(name: &str, harness: &str, roots: Option<&Path>, extra: &[&str]) -> serde_json::Value {
    let dir = scratch(name);
    let file = dir.join(format!("{name}.luau"));
    std::fs::write(&file, harness).unwrap();
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let roots = roots.map(Path::to_path_buf).unwrap_or(empty);
    let mut words: Vec<String> = ["--harness", &file.to_string_lossy(), "--roots", &roots.to_string_lossy(), "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
    if !extra.contains(&"--seconds") {
        words.extend(["--seconds".to_string(), "2".to_string()]);
    }
    words.extend(extra.iter().map(|s| s.to_string()));
    let args = run::parse(&words, false).unwrap();
    run::run_only(&args, &Host::default()).unwrap()
}

/// The summary of a loopback run of the project at `path` (`flag`: `--roots` or `--rojo`) with no harness, `seconds` long
fn run_project(flag: &str, path: &Path, seconds: &str) -> serde_json::Value {
    let words: Vec<String> = [flag, &path.to_string_lossy(), "--seconds", seconds, "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
    run::run_only(&run::parse(&words, false).unwrap(), &Host::default()).unwrap()
}

/// The output lines of a summary as `side kind: message`
#[inline(never)]
pub(crate) fn lines(summary: &serde_json::Value) -> Vec<String> {
    summary["output"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| format!("{} {}: {}", line["side"].as_str().unwrap_or("-"), line["kind"].as_str().unwrap_or("?"), line["message"].as_str().unwrap_or("")))
        .collect()
}

#[inline(never)]
pub(crate) fn has(lines: &[String], wanted: &str) -> bool {
    lines.iter().any(|line| line == wanted)
}

fn check_image_clients(name: &str, harness: &str, extra: &[&str], clients: usize) {
    let summary = run_pair(name, harness, None, extra);
    let output = lines(&summary);
    assert_eq!(summary["status"], "ok", "{name}: {output:#?}");
    assert_eq!(output.iter().filter(|line| line.as_str() == "client print: @done").count(), clients, "{name}: {output:#?}");
}

#[test]
fn images_in_a_tree_published_after_join_wait_for_the_first_draw() {
    let harness = r##"
local Storage = game:GetService("ReplicatedStorage")
local Run = game:GetService("RunService")
local Uri = "rbxasset://textures/face.png"
return {
    Server = function()
        local Publish = Instance.new("RemoteEvent", Storage)
        Publish.OnServerEvent:Once(function()
            local Gui = Instance.new("ScreenGui")
            Gui.Enabled = false
            Instance.new("ImageLabel", Gui).Image = Uri
            Instance.new("ImageButton", Gui).Image = Uri
            Gui.Parent = Storage
        end)
    end,
    Client = function()
        local PlayerGui = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui", 2)
        Run.PreRender:Wait()
        Storage.RemoteEvent:FireServer()
        local Gui = Storage:WaitForChild("ScreenGui", 1)
        local Label, Button = Gui.ImageLabel, Gui.ImageButton
        assert(Label.Image == Uri and Button.Image == Uri)
        assert(not Label.IsLoaded and not Button.IsLoaded)
        Gui.Parent = PlayerGui
        Run.PreRender:Wait()
        assert(not Label.IsLoaded and not Button.IsLoaded)
        Gui.Enabled = true
        Run.Heartbeat:Wait()
        assert(not Label.IsLoaded and not Button.IsLoaded)
        Run.Heartbeat:Wait()
        assert(Label.IsLoaded and Button.IsLoaded)
        Run.PreRender:Wait()
        local SecondLabel = Instance.new("ImageLabel", Gui)
        local SecondButton = Instance.new("ImageButton", Gui)
        SecondLabel.Image, SecondButton.Image = Uri, Uri
        assert(not SecondLabel.IsLoaded and not SecondButton.IsLoaded)
        Run.Heartbeat:Wait()
        assert(SecondLabel.IsLoaded and SecondButton.IsLoaded)
        Run.PreRender:Wait()
        SecondLabel.Image, SecondButton.Image = "", ""
        assert(SecondLabel.IsLoaded and SecondButton.IsLoaded)
        Run.Heartbeat:Wait()
        assert(not SecondLabel.IsLoaded and not SecondButton.IsLoaded)
        assert(Label.IsLoaded and Button.IsLoaded)
        print("@done")
    end,
}
"##;
    check_image_clients("published-images", harness, &[], 1);
    check_image_clients("published-images-shared", harness, &["--client-profile", r#"[{"identity":{"userId":1}},{"identity":{"userId":2}}]"#], 2);
    let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2")), ("R_ENGINE_LOOPBACK_THREADS", Some("1"))]).unwrap();
    let _here = crate::env_track::enter(Some(job));
    check_image_clients("published-images-threaded", harness, &[], 1);
}

#[test]
fn joined_images_start_unloaded_and_prime_the_client_on_first_draw() {
    let harness = r##"
local Storage = game:GetService("ReplicatedStorage")
local Run = game:GetService("RunService")
local Uri = "rbxasset://textures/face.png"
return {
    Server = function()
        local Gui = Instance.new("ScreenGui", Storage)
        Instance.new("ImageLabel", Gui).Image = Uri
        Instance.new("ImageButton", Gui).Image = Uri
    end,
    Client = function()
        local Gui = Storage.ScreenGui
        local Label, Button = Gui.ImageLabel, Gui.ImageButton
        assert(Label.Image == Uri and Button.Image == Uri)
        assert(not Label.IsLoaded and not Button.IsLoaded)
        local PlayerGui = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui", 2)
        Run.PreRender:Wait()
        Gui.Parent = PlayerGui
        Run.Heartbeat:Wait()
        assert(not Label.IsLoaded and not Button.IsLoaded)
        Run.Heartbeat:Wait()
        assert(Label.IsLoaded and Button.IsLoaded)
        Run.PreRender:Wait()
        local Sibling = Instance.new("ImageLabel", Gui)
        Sibling.Image = Uri
        assert(not Sibling.IsLoaded)
        Run.Heartbeat:Wait()
        assert(Sibling.IsLoaded)
        print("@done")
    end,
}
"##;
    check_image_clients("joined-images", harness, &[], 1);
    check_image_clients("joined-images-late", harness, &["--client-profile", r#"[{"identity":{"userId":1}},{"identity":{"userId":2},"joinAt":0.1}]"#], 2);
    let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2")), ("R_ENGINE_LOOPBACK_THREADS", Some("1"))]).unwrap();
    let _here = crate::env_track::enter(Some(job));
    check_image_clients("joined-images-threaded", harness, &[], 1);
}

fn authority_place(dir: &Path) -> PathBuf {
    let path = dir.join("authority.rbxlx");
    std::fs::write(&path, r#"<roblox version="4"><Item class="Workspace" referent="W"><Properties>
        <string name="Name">Workspace</string><token name="AuthorityMode">0</token><token name="UseFixedSimulation">2</token>
    </Properties></Item></roblox>"#).unwrap();
    path
}

#[test]
fn server_authority_reports_the_limits_before_registering_in_strict_mode() {
    let dir = scratch("authority-modes");
    let place = authority_place(&dir);
    for mode in ["report", "error", "ordinary"] {
        let harness = r#"
local Run = game:GetService("RunService")
local function Check(Context)
	if Run:IsServer() then Context.HoldJoin() Context.Join() end
	local Count = 0
	local Ok, Result = pcall(function() return Run:BindToSimulation(function() Count += 1 end) end)
	local Read, Replay = pcall(function() return Run:IsResimulating() end)
	local Unsupported = Instance.new("ObjectValue", workspace)
	local Set, Why = pcall(function() Run:SetPredictionMode(Unsupported, Enum.PredictionMode.On) end)
	assert(Set == Ok)
	if not Set then assert(string.find(Why, "Workspace.AuthorityMode", 1, true)) end
	print(workspace.AuthorityMode.Name, Ok, Read, Replay == false)
	if not Ok then
		assert(string.find(Result, "Workspace.AuthorityMode", 1, true))
		assert(string.find(Replay, "Workspace.AuthorityMode", 1, true))
	end
	task.wait(0.1)
	print("called", Count > 0)
end
return { Server = Check, Client = Check }
"#;
        let summary = if mode == "ordinary" {
            run_pair(mode, harness, None, &["--unemulated", "error", "--seconds", "0.2"])
        } else {
            run_pair(mode, harness, None, &["--snapshot", &place.to_string_lossy(), "--unemulated", mode, "--seconds", "0.2"])
        };
        let output = lines(&summary);
        let expected = match mode {
            "ordinary" => "Automatic true true true",
            "report" => "Server true true true",
            _ => "Server false false false",
        };
        for side in ["client", "server"] {
            assert!(has(&output, &format!("{side} print: {expected}")), "{output:#?}");
            assert!(has(&output, &format!("{side} print: called {}", mode != "error")), "{output:#?}");
            assert_eq!(output.iter().any(|line| line.starts_with(&format!("{side} missing: Workspace.AuthorityMode")) && line.contains("prediction") && line.contains("replay")), mode != "ordinary", "{output:#?}");
        }
    }
}

/// Server Authority recordings in docs/engine.md: only the server groups signals by 60 Hz
/// steps. A Heartbeat with no batch still fires and leaves DistributedGameTime untouched.
#[test]
fn server_authority_batches_simulation_events_only_on_the_server() {
    let dir = scratch("authority-events");
    let place = authority_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local function Check(Context)
	local Server = Run:IsServer()
	if Server then Context.HoldJoin() Context.Join() end
	local Order, Delta, End, Calls = "", 0, 0, 0
	local Previous = workspace.DistributedGameTime
	local function Ticks(t) return math.round(t * 240) end
	local function Float(N) return (string.unpack("f", string.pack("f", N))) end
	Run.PreAnimation:Connect(function(dt)
		assert(workspace.DistributedGameTime == Previous and Ticks(time()) == Ticks(Previous))
		Order ..= "A"
		Delta = dt
	end)
	Run.Stepped:Connect(function(at, dt)
		assert(dt == Delta and at == Float(Previous + dt))
		End = Previous + dt
		Order ..= "S"
	end)
	Run.PreSimulation:Connect(function(dt)
		assert(dt == Delta and workspace.DistributedGameTime == Previous and Ticks(time()) == Ticks(Previous))
		Order ..= "P"
	end)
	local Bound = pcall(function()
		Run:BindToSimulation(function()
			assert(not Run:IsResimulating() and Order == "ASP")
			assert(workspace.DistributedGameTime == End)
			if Server then assert(Ticks(time()) == Ticks(Previous) + 4 * Calls) end
			Calls += 1
		end)
	end)
	Run.PostSimulation:Connect(function(dt)
		assert(dt == Delta and workspace.DistributedGameTime == End and Ticks(time()) == Ticks(End))
		Order ..= "T"
	end)
	local i = 0
	Run.Heartbeat:Connect(function(Beat)
		i += 1
		local FPS = math.round(1/Beat)
		local Rate = if Server then 60 else 240
		local Count = math.floor(i*Rate/FPS) - math.floor((i-1)*Rate/FPS)
		assert(Order == (if Count == 0 then "" else "ASPT"), `frame {i} {Order}`)
		assert(Delta == Float(Count * Float(1/Rate)), `frame {i} {Delta}`)
		assert(workspace.DistributedGameTime == Previous + Delta and Ticks(time()) == Ticks(Previous + Delta))
		local Steps = math.floor(i*60/FPS) - math.floor((i-1)*60/FPS)
		assert(Calls == (if Bound then Steps else 0))
		Previous = workspace.DistributedGameTime
		Order, Delta, Calls = "", 0, 0
		if i == 12 then print("cadence", Bound) end
	end)
end
return { Server = Check, Client = Check }
"#;
    for fps in ["240", "144", "30"] {
        for mode in ["report", "error"] {
            let summary = run_pair("cadence", harness, None, &["--snapshot", &place.to_string_lossy(), "--fps", fps, "--unemulated", mode, "--seconds", "0.5"]);
            let output = lines(&summary);
            for side in ["client", "server"] {
                assert!(has(&output, &format!("{side} print: cadence {}", mode == "report")), "{fps} {mode}: {output:#?}");
            }
            assert!(!output.iter().any(|line| line.contains(" error: ")), "{fps} {mode}: {output:#?}");
        }
    }
}

// Server authority requires Deferred signals. Test the order between action events
// and fixed callbacks with the same place settings as the client/server recordings.
fn input_place(dir: &Path) -> PathBuf {
    let path = dir.join("inputs.rbxlx");
    std::fs::write(&path, r#"<roblox version="4"><Item class="Workspace" referent="W"><Properties>
        <string name="Name">Workspace</string><token name="AuthorityMode">0</token>
        <token name="SignalBehavior2">2</token><token name="UseFixedSimulation">2</token>
        <token name="PlayerScriptsUseInputActionSystem">2</token><token name="NextGenerationReplication">2</token>
        <bool name="StreamingEnabled">true</bool>
    </Properties></Item></roblox>"#).unwrap();
    path
}

#[test]
fn server_authority_delivers_scripted_inputs_before_the_same_fixed_callbacks() {
    let dir = scratch("input-phase");
    let place = input_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local Storage = game:GetService("ReplicatedStorage")
local Players = game:GetService("Players")
local Active = workspace.AuthorityMode == Enum.AuthorityMode.Server
local function Observe(P)
	local X = P.Inputs.Play
	local A = X.Key
	local Order, N = "", 0
	A.Pressed:Connect(function() Order ..= "P" end)
	A.Released:Connect(function() Order ..= "R" end)
	A.StateChanged:Connect(function(V)
		assert(V == A:GetState())
		Order ..= "C"
	end)
	if Active then
		Run:BindToAnimation(function()
			if N == 0 or N == 1 then
				assert(A:GetState() == (N == 0) and Order == (if N == 0 then "" else "APCS"), `{N} {A:GetState()} {Order}`)
				Order ..= "A"
			end
		end)
	end
	Run:BindToSimulation(function()
		N += 1
		if Run:IsServer() then
			assert(not Storage.Shared.Free:GetState() and not P.Bare:GetState())
		end
		if Active then
			if N <= 2 then
				assert(Order == (if N == 1 then "APC" else "APCSARC"), Order)
				Order ..= "S"
				assert(A:GetState() == (N == 1))
				assert(X.Axis:GetState() == (if N == 1 then 0.75 else 0))
				assert(X.Stick:GetState() == (if N == 1 then Vector2.new(0.25, -0.5) else Vector2.zero))
				assert(X.Move:GetState() == (if N == 1 then Vector3.new(0.125, -0.25, 0.5) else Vector3.zero))
				assert(X.Screen:GetState() == (if N == 1 then Vector2.new(12, 65) else Vector2.new(-1, -1)))
			end
			if N == 1 and Run:IsClient() then
				A:Fire(false)
				X.Axis:Fire(0)
				X.Stick:Fire(Vector2.zero)
				X.Move:Fire(Vector3.zero)
				X.Screen:Fire(Vector2.new(-1, -1))
				assert(A:GetState())
			elseif N == 3 and Run:IsClient() then
				A:Fire(true)
				A:Fire(false)
			end
		elseif Run:IsServer() then
			assert(not A:GetState())
		end
		if N == 6 then print("input", Order, A:GetState()) end
	end)
end
return {
	Server = function(Context)
		Context.HoldJoin()
		local P = Context.Join()
		local F = Instance.new("Folder", P)
		F.Name = "Inputs"
		local X = Instance.new("InputContext", F)
		X.Name = "Play"
		for Name, Kind in {Key="Bool", Axis="Direction1D", Stick="Direction2D", Move="Direction3D", Screen="ViewportPosition"} do
			local A = Instance.new("InputAction", X)
			A.Name, A.Type = Name, Enum.InputActionType[Kind]
			local B = Instance.new("InputBinding", A)
			B.Name, B.Type = "Trigger", Enum.InputBindingType.Scriptable
		end
		local Shared = Instance.new("InputContext", Storage)
		Shared.Name = "Shared"
		Instance.new("InputAction", Shared).Name = "Free"
		Instance.new("InputAction", P).Name = "Bare"
		Observe(P)
	end,
	Client = function()
		local P = Players.LocalPlayer
		local X = P.Inputs.Play
		Observe(P)
		P.Bare:Fire(true)
		Storage.Shared.Free:Fire(true)
		assert(P.Bare:GetState() and Storage.Shared.Free:GetState())
		X.Key.Trigger:Fire(true)
		X.Axis:Fire(0.75)
		X.Stick:Fire(Vector2.new(0.25, -0.5))
		X.Move:Fire(Vector3.new(0.125, -0.25, 0.5))
		X.Screen:Fire(Vector2.new(12, 65))
		assert(X.Key:GetState() == not Active)
		task.wait(0.3)
		print("@done")
	end,
}
"#;
    for fps in ["30", "60", "240"] {
        let summary = run_pair("input-phase", harness, None, &[
            "--snapshot", &place.to_string_lossy(), "--fps", fps, "--latency", "3", "--studio", "true",
        ]);
        let output = lines(&summary);
        assert!(!output.iter().any(|line| line.contains(" error: ")), "{fps}: {output:#?}");
        for side in ["client", "server"] {
            assert!(has(&output, &format!("{side} print: input APCSARCS false")), "{fps}: {output:#?}");
        }
    }
    let output = lines(&run_pair("input-ordinary", harness, None, &["--unemulated", "error"]));
    assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
    assert!(has(&output, "server print: input  false"), "{output:#?}");
    assert!(has(&output, "client print: input PC true"), "{output:#?}");
}

#[test]
fn server_authority_isolates_inputs_through_a_late_join_and_disconnect() {
    let dir = scratch("input-players");
    let place = input_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local Players = game:GetService("Players")
return {
	Server = function(Context)
		local Counters = {}
		local function Add(P)
			local X = Instance.new("InputContext", P)
			X.Name = "Play"
			local A = Instance.new("InputAction", X)
			A.Name = "Key"
			local Axis = Instance.new("InputAction", X)
			Axis.Name, Axis.Type = "Axis", Enum.InputActionType.Direction1D
			local Folder = Instance.new("Folder", X)
			Instance.new("InputAction", Folder).Name = "Nested"
			local Id = P.UserId
			local Events, Steps = 0, 0
			A.Pressed:Connect(function() Events += 1 end)
			Run:BindToSimulation(function()
				if A:GetState() then
					assert(Events == 1 and Axis:GetState() == Id/100)
					Steps += 1
				end
				Counters[Id] = {Events, Steps}
			end)
		end
		Players.PlayerAdded:Connect(Add)
		for _, P in Players:GetPlayers() do Add(P) end
		task.wait(0.65)
		local A, B = Counters[25], Counters[75]
		print("players", #Players:GetPlayers(), A[1], A[2], B[1], B[2])
	end,
	Client = function()
		local Me = Players.LocalPlayer
		local X = Me:WaitForChild("Play")
		local Local = Instance.new("InputAction", X)
		local N = 0
		if Me.UserId == 25 then
			Players.PlayerAdded:Connect(function(Other)
				local Key = Other:WaitForChild("Play"):WaitForChild("Key")
				Key.StateChanged:Connect(function() error("received a peer's state") end)
			end)
		end
		Run:BindToSimulation(function()
			N += 1
			if N == 1 then
				X.Key:Fire(true)
				X.Axis:Fire(Me.UserId/100)
			elseif N == 2 then
				assert(X.Key:GetState())
				X.Key:Fire(false)
				X.Axis:Fire(0)
			elseif N == 4 or N == 5 then
				X.Key:Fire(N == 4)
				X.Folder.Nested:Fire(N == 4)
			elseif N == 6 or N == 7 then
				assert(X.Key:GetState() == (N == 7))
				X.Key:Fire(N == 6)
				Local:Fire(N == 6)
			end
		end)
		task.wait(0.14)
		if Me.UserId == 75 then
			local Other = Players:GetPlayerByUserId(25)
			assert(not Other.Play.Key:GetState())
			Other.Play.Key:Fire(true)
			assert(Other.Play.Key:GetState())
			X.Key:Fire(true)
			Me:Kick("done")
		else
			task.wait(0.65)
			print("@done")
		end
	end,
}
"#;
    let summary = run_pair("input-players", harness, None, &[
        "--snapshot", &place.to_string_lossy(), "--fps", "60", "--latency", "3", "--studio", "true",
        "--client-profile", r#"[{"identity":{"userId":25}},{"identity":{"userId":75},"joinAt":0.25}]"#,
    ]);
    let output = lines(&summary);
    assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
    assert!(has(&output, "server print: players 1 1 1 1 1"), "{output:#?}");
}

#[test]
fn server_authority_split_links_keep_step_history_and_inputs() {
    for threaded in [false, true] {
        let job = crate::env_track::Job::new([
            ("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("20")),
            ("R_ENGINE_LOOPBACK_THREADS", threaded.then_some("1")),
        ]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        server_authority_delivers_scripted_inputs_before_the_same_fixed_callbacks();
        server_authority_does_not_send_scripted_input_again_during_replay();
        server_authority_replays_only_corrected_free_flight_with_pending_impulses();
        server_authority_restores_pose_and_velocity_before_rollback();
        server_authority_drops_stale_value_confirmations();
        server_authority_rewinds_script_state_and_replays_each_deferred_post_at_240_fps();
        server_authority_automatically_predicts_nearby_roots_and_models();
        server_authority_tracks_welded_members_across_models();
        server_authority_batches_simulation_events_only_on_the_server();
    }
}

// A CLI pair can cross in Send form without running a separate server thread.
// Exercise the host's actual threaded link too, including two samples per reply.
#[test]
fn server_authority_threaded_server_returns_every_fixed_step() {
    use crate::{Options, RunContext, mount::ProjectSpec};
    let dir = scratch("authority-thread");
    let file = dir.join("Thread.luau");
    std::fs::write(&file, r#"
local Run = game:GetService("RunService")
return {
	Server = function(Context)
		Context.HoldJoin()
		local P = Context.Join()
		local X = Instance.new("InputContext", P)
		local A = Instance.new("InputAction", X)
		local V = Instance.new("NumberValue", workspace)
		X.Name, A.Name, V.Name = "Play", "Key", "Meter"
		local N = 0
		Run:BindToSimulation(function()
			N += 1
			if N == 1 then V.Value = 5 end
			if N == 2 then V.Value = 9 end
			if N <= 2 then print("input", N, A:GetState(), Run:IsResimulating()) end
		end)
	end,
	Client = function()
		local V = workspace.Meter
		local A = game.Players.LocalPlayer.Play.Key
		Run:SetPredictionMode(V, Enum.PredictionMode.On)
		A:Fire(true)
		Run.Rollback:Connect(function(t)
			print("correct", math.round(t*60) + 1, V.Value, Run:IsResimulating())
		end)
		Run:BindToSimulation(function()
			if Run:IsResimulating() then print("repeat", V.Value, A:GetState()) end
		end)
	end,
}
"#).unwrap();
    let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2")), ("R_ENGINE_LOOPBACK_THREADS", Some("1"))]).unwrap();
    let _here = crate::env_track::enter(Some(job));
    let spec = ProjectSpec { snapshots: vec![input_place(&dir).to_string_lossy().into_owned()], ..ProjectSpec::default() };
    for studio in [false, true] {
        let options = Options { mode: "play".into(), run_context: RunContext::Loopback, studio, ..Options::default() };
        let client = linked(true, &options, &spec);
        assert!(client.engine.server_threaded());
        let calls = run::begin_session(&client.lua, &client.engine, Some(&file), 1.0 / 30.0, 60).unwrap();
        for _ in 0..4 {
            crate::scheduler::step(&client.lua, &client.engine, Some(1.0 / 30.0)).unwrap();
        }
        assert_eq!(calls.finish().unwrap(), None);
        let output: Vec<_> = client.engine.state.borrow().output.entries.iter().map(|entry| entry.message.clone()).collect();
        for line in ["input 1 true false", "input 2 true false", "correct 1 5 false", "repeat 5 true", "correct 2 9 false"] {
            assert_eq!(output.iter().filter(|message| message.as_str() == line).count(), 1, "{studio}: {output:#?}");
        }
    }
}

#[test]
fn server_authority_does_not_send_scripted_input_again_during_replay() {
    let dir = scratch("input-replay");
    let place = input_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local Players = game:GetService("Players")
return {
	Server = function(Context)
		Context.HoldJoin()
		local P = Context.Join()
		local X = Instance.new("InputContext", P)
		X.Name = "Play"
		local A = Instance.new("InputAction", X)
		A.Name = "Key"
		local State = Instance.new("Folder", workspace)
		State.Name = "State"
		local N, Changes = 0, 0
		A.StateChanged:Connect(function() Changes += 1 end)
		Run:BindToSimulation(function()
			N += 1
			if N == 1 then
				A:Fire(true)
				assert(not A:GetState())
			end
			if N == 2 then State:SetAttribute("Step", N) end
			assert(A:GetState() == (N == 3))
		end)
		task.wait(0.25)
		print("server changes", Changes)
	end,
	Client = function()
		local A = Players.LocalPlayer.Play.Key
		Run:SetPredictionMode(workspace.State, Enum.PredictionMode.On)
		local N, Changes, Replays = 0, 0, 0
		A.StateChanged:Connect(function() Changes += 1 end)
		Run:BindToSimulation(function()
			if Run:IsResimulating() then
				Replays += 1
				assert(A:GetState() == (Replays == 1))
				A:Fire(true)
				return
			end
			N += 1
			assert(A:GetState() == (N == 3))
			if N == 2 or N == 3 then A:Fire(N == 2) end
		end)
		task.wait(0.3)
		print("client changes", Changes, Replays)
		print("@done")
	end,
}
"#;
    let summary = run_pair("input-replay", harness, None, &[
        "--snapshot", &place.to_string_lossy(), "--fps", "60", "--latency", "3", "--studio", "true",
    ]);
    let output = lines(&summary);
    assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
    assert!(has(&output, "server print: server changes 2"), "{output:#?}");
    assert!(has(&output, "client print: client changes 2 2"), "{output:#?}");
}

#[test]
fn server_authority_replays_only_corrected_free_flight_with_pending_impulses() {
    let dir = scratch("authority-flight");
    let place = authority_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local function Check(Context)
	local Server = Run:IsServer()
	local function Make(Name, Speed)
		local P = Instance.new("Part")
		P.Name, P.Anchored, P.CanCollide = Name, false, false
		P.Position = Vector3.new(0, 40, 0)
		P.Parent = workspace
		P.AssemblyLinearVelocity = Vector3.new(Speed, 0, 0)
		return P
	end
	if Server then
		Context.HoldJoin() Context.Join()
		Make("Courier", 12)
	end
	workspace.Gravity = 0
	local Part = workspace.Courier
	local Other = if not Server then Make("Control", 6) else nil
	local Live, Replays, Posts, Frame = 0, 0, 0, 0
	local function Close(a, b) return math.abs(a-b) < 0.0001 end
	local function X(n)
		return (12*n + 6*math.max(0,n-5) + 12*math.max(0,n-7))/60
	end
	local function Control(n)
		return (6*n + 6*math.max(0,n-7))/60
	end
	if not Server then
		Run:SetPredictionMode(Part, Enum.PredictionMode.On)
		Run.Rollback:Connect(function(t)
			local Step = math.round(t*60) + 1
			print("rollback", Step, Part.Position.X, Part.AssemblyLinearVelocity.X, Other.Position.X)
			assert(not Run:IsResimulating() and Close(Part.Position.X, X(Step)))
			assert(Close(Other.Position.X, Control(Frame-1)))
		end)
	end
	Run.PreSimulation:Connect(function()
		Frame += 1
		if Frame == 6 or Frame == 8 then
			Part:ApplyImpulse(Vector3.new(if Frame == 6 then 6 else 12, 0, 0) * Part.AssemblyMass)
		end
		if Other and Frame == 8 then Other:ApplyImpulse(Vector3.new(6,0,0) * Other.AssemblyMass) end
	end)
	Run:BindToSimulation(function()
		local Step = math.round(time()*60) + 1
		if Run:IsResimulating() then
			Replays += 1
			assert(Close(Other.Position.X, Control(Frame-1)))
		else
			Live += 1
		end
		if Server and (Step == 4 or Step == 5 or Step == 12) then Part:SetAttribute("Event", Step) end
		assert(Close(Part.Position.X, X(Step-1)))
	end)
	Run.PostSimulation:Connect(function()
		local Step = math.round(time()*60)
		if Run:IsResimulating() then
			Posts += 1
			assert(Close(Other.Position.X, Control(Frame-1)))
		elseif Other then
			assert(Close(Other.Position.X, Control(Frame)))
		end
		assert(Close(Part.Position.X, X(Step)), string.format("step %d, x %g, speed %g", Step, Part.Position.X, Part.AssemblyLinearVelocity.X))
	end)
	Run.Heartbeat:Connect(function()
		if Frame == 24 then
			print("flight", Live, Replays, Posts, math.round(Part.Position.X*10), math.round(Part.AssemblyLinearVelocity.X))
			if Other then print("control", math.round(Other.Position.X*10), math.round(Other.AssemblyLinearVelocity.X)) end
		end
	end)
end
return { Server = Check, Client = Check }
"#;
    let summary = run_pair("flight", harness, None, &[
        "--snapshot", &place.to_string_lossy(), "--fps", "60", "--latency", "4", "--studio", "true", "--seconds", "0.5",
    ]);
    let output = lines(&summary);
    assert!(!output.iter().any(|line| line.contains(" error: ")), "{:#?}", &output[..output.len().min(14)]);
    assert!(has(&output, "client print: flight 24 9 9 101 30"), "{output:#?}");
    assert!(has(&output, "client print: control 41 12"), "{output:#?}");
    assert!(has(&output, "server print: flight 24 0 0 101 30"), "{output:#?}");
    assert_eq!(output.iter().filter(|line| line.starts_with("client print: rollback ")).count(), 3, "{output:#?}");
}

#[test]
fn server_authority_replays_free_flight_only_on_fixed_steps_at_240_fps() {
    let dir = scratch("authority-fast-flight");
    let place = authority_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local function Check(Context)
	local Server = Run:IsServer()
	workspace.Gravity = 0
	if Server then
		Context.HoldJoin() Context.Join()
		local Part = Instance.new("Part")
		Part.Name, Part.CanCollide, Part.Position = "Parcel", false, Vector3.new(0,40,0)
		Part.Parent = workspace
	end
	local Part = workspace.Parcel
	local Live, Replays, Posts, Beats, Corrections = 0, 0, 0, 0, 0
	local function Position(n) return n*(n+1)/2 end
	if not Server then
		Run:SetPredictionMode(Part, Enum.PredictionMode.On)
		Run.Rollback:Connect(function(t)
			assert(not Run:IsResimulating() and math.round(t*60) + 1 == 10)
			assert(Part.Position.X == Position(10) and Part.AssemblyLinearVelocity.X == 600)
			Corrections += 1
		end)
	end
	Run:BindToSimulation(function()
		local Step = math.round(time()*60) + 1
		if Run:IsResimulating() then Replays += 1 else Live += 1 end
		assert(Part.Position.X == Position(Step-1) and Part.AssemblyLinearVelocity.X == (Step-1)*60)
		Part.AssemblyLinearVelocity = Vector3.new(60*Step,0,0)
		if Server and Step == 10 then Part:SetAttribute("Event", Step) end
	end)
	Run.PostSimulation:Connect(function()
		if Run:IsResimulating() then
			Posts += 1
			assert(Part.Position.X == Position(math.round(time()*60)))
		end
	end)
	Run.Heartbeat:Connect(function()
		Beats += 1
		assert(not Run:IsResimulating() and Live == math.floor(Beats/4))
		assert(Part.Position.X == Position(Live))
		if Beats == 96 then print("flight", Live, Corrections, Replays, Posts, Part.Position.X) end
	end)
end
return { Server = Check, Client = Check }
"#;
    let summary = run_pair("fast-flight", harness, None, &[
        "--snapshot", &place.to_string_lossy(), "--fps", "240", "--latency", "14", "--studio", "true", "--seconds", "0.5",
    ]);
    let output = lines(&summary);
    assert!(!output.iter().any(|line| line.contains(" error: ")), "{:#?}", &output[..output.len().min(14)]);
    assert!(has(&output, "client print: flight 24 1 3 3 300"), "{output:#?}");
    assert!(has(&output, "server print: flight 24 0 0 0 300"), "{output:#?}");
}

#[test]
fn server_authority_automatically_predicts_nearby_roots_and_models() {
    let dir = scratch("authority-auto");
    let place = authority_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local function Check(Context)
	local Server = Run:IsServer()
	if Server then
		Context.HoldJoin()
		local Player = Context.Join()
		workspace.Gravity = 0
		local Rig = Instance.new("Model", workspace)
		Rig.Name = "Pilot"
		local Root = Instance.new("Part")
		Root.Name, Root.CanCollide = "HumanoidRootPart", false
		Root.Position = Vector3.new(0, 40, 0)
		Root.Parent = Rig
		Rig.PrimaryPart = Root
		local Humanoid = Instance.new("Humanoid")
		Humanoid.RequiresNeck = false
		Humanoid.EvaluateStateMachine = false
		Humanoid.Parent = Rig
		Player.Character = Rig
		local Lab = Instance.new("Model", workspace)
		Lab.Name = "Lab"
		for Name, X in {Near = 4, Fixed = 6, Far = 2100} do
			local Part = Instance.new("Part")
			Part.Name, Part.Anchored, Part.CanCollide = Name, Name == "Fixed", false
			Part.Position = Vector3.new(X, 40, 0)
			Part.Parent = Lab
		end
	end
	local Rig, Lab = workspace.Pilot, workspace.Lab
	local Root, Humanoid, Near = Rig.HumanoidRootPart, Rig.Humanoid, Lab.Near
	local N, Replays = 0, 0
	local function Status(Tag)
		local Result = {}
		for _, Part in {Rig, Root, Humanoid, Lab, Near, Lab.Fixed, Lab.Far} do
			table.insert(Result, Run:GetPredictionStatus(Part).Name)
		end
		print(Tag, table.concat(Result, ","))
	end
	if not Server then
		Run.Rollback:Connect(function(t)
			print("rollback", math.round(t*60) + 1, Root:GetAttribute("Code"), Near:GetAttribute("Code"))
		end)
	end
	Run:BindToSimulation(function()
		if Run:IsResimulating() then Replays += 1 else N += 1 end
		if Server and N == 4 then Root:SetAttribute("Code", 8) end
		if Server and N == 9 then Near:SetAttribute("Code", 17) end
	end)
	Run.Heartbeat:Connect(function()
		if N == 2 then Status("auto") end
		if N == 14 and not Server then
			Run:SetPredictionMode(Near, Enum.PredictionMode.Off)
			Status("off")
		end
		if N == 15 and not Server then assert(Run:GetPredictionStatus(Near) == Enum.PredictionStatus.None) end
		if N == 16 and not Server then Run:SetPredictionMode(Near, Enum.PredictionMode.Automatic) end
		if N == 24 then
			Status("resumed")
			print("steps", N, Replays)
			Near.Position = Lab.Far.Position
		end
		if N == 26 and not Server then Status("left") end
	end)
end
return { Server = Check, Client = Check }
"#;
    let summary = run_pair("auto", harness, None, &[
        "--snapshot", &place.to_string_lossy(), "--fps", "60", "--latency", "4", "--studio", "true", "--seconds", "0.5",
    ]);
    let output = lines(&summary);
    assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
    for tag in ["auto", "resumed"] {
        assert!(has(&output, &format!("client print: {tag} Predicted,Predicted,Predicted,Predicted,Predicted,None,None")), "{output:#?}");
    }
    assert!(has(&output, "client print: off Predicted,Predicted,Predicted,Predicted,None,None,None"), "{output:#?}");
    assert!(has(&output, "client print: left Predicted,Predicted,Predicted,None,None,None,None"), "{output:#?}");
    assert!(has(&output, "server print: auto Authoritative,Authoritative,Authoritative,Authoritative,Authoritative,Authoritative,Authoritative"), "{output:#?}");
    assert!(has(&output, "client print: rollback 4 8 nil") && has(&output, "client print: rollback 9 8 17"), "{output:#?}");
    assert!(has(&output, "client print: steps 24 6") && has(&output, "server print: steps 24 0"), "{output:#?}");
}

#[test]
fn server_authority_tracks_welded_members_across_models() {
    let dir = scratch("authority-assembly");
    let place = authority_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
return {
	Server = function(Context)
		Context.HoldJoin()
		local Player = Context.Join()
		workspace.Gravity = 0
		local function Part(Model, Name, X)
			local P = Instance.new("Part")
			P.Name, P.CanCollide = Name, false
			P.Position = Vector3.new(X, 40, 0)
			P.Parent = Model
			return P
		end
		local Rig = Instance.new("Model", workspace)
		Rig.Name = "Pilot"
		local Root = Part(Rig, "HumanoidRootPart", 0)
		Root.RootPriority = 100
		Rig.PrimaryPart = Root
		Player.Character = Rig
		local Gear = Instance.new("Model", workspace)
		Gear.Name = "Gear"
		local Handle = Part(Gear, "Handle", 3)
		local Tip = Part(Gear, "Tip", 5)
		Part(Gear, "Separate", 14)
		local Weld = Instance.new("WeldConstraint", Handle)
		Weld.Part0, Weld.Part1 = Root, Handle
		local Joint = Instance.new("Weld", Tip)
		Joint.C0 = CFrame.new(2, 0, 0)
		Joint.Part0, Joint.Part1 = Handle, Tip
		local N = 0
		Run:BindToSimulation(function()
			N += 1
			if N == 4 or N == 12 then Handle:SetAttribute("Count", N) end
		end)
	end,
	Client = function()
		local Gear = workspace.Gear
		local Handle, Tip = Gear.Handle, Gear.Tip
		local function Status(Tag)
			local Names = {}
			for _, Item in {workspace.Pilot.HumanoidRootPart, Gear, Handle, Tip, Gear.Separate} do
				table.insert(Names, Run:GetPredictionStatus(Item).Name)
			end
			print(Tag, table.concat(Names, ","))
		end
		Run.Rollback:Connect(function(t)
			print("member", math.round(t*60) + 1, Handle:GetAttribute("Count"))
		end)
		for _ = 1, 10 do Run.Heartbeat:Wait() end
		assert(Tip.AssemblyRootPart == workspace.Pilot.HumanoidRootPart)
		Status("joined")
		assert(Handle:GetAttribute("Count") == 4)
		Run:SetPredictionMode(Handle, Enum.PredictionMode.On)
		for _ = 1, 6 do Run.Heartbeat:Wait() end
		Status("on")
		Run:SetPredictionMode(Handle, Enum.PredictionMode.Automatic)
		Run.Heartbeat:Wait()
		Status("auto")
		Handle.WeldConstraint:Destroy()
		Tip.Weld:Destroy()
		Run.Heartbeat:Wait()
		Status("apart")
		print("@done")
	end,
}
"#;
    let output = lines(&run_pair("assembly", harness, None, &[
        "--snapshot", &place.to_string_lossy(), "--fps", "60", "--latency", "3", "--studio", "true",
    ]));
    assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
    assert_eq!(output.iter().filter(|l| l.starts_with("client print: member ")).count(), 1, "{output:#?}");
    assert!(has(&output, "client print: member 12 12"), "{output:#?}");
    for tag in ["joined", "auto"] {
        assert!(has(&output, &format!("client print: {tag} Predicted,None,None,None,None")), "{output:#?}");
    }
    assert!(has(&output, "client print: on Predicted,None,Predicted,None,None"), "{output:#?}");
    assert!(has(&output, "client print: apart Predicted,Predicted,Predicted,Predicted,None"), "{output:#?}");
}

#[test]
fn server_authority_restores_pose_and_velocity_before_rollback() {
    let dir = scratch("authority-pose");
    let harness = r#"
local Run = game:GetService("RunService")
local function Check(Context)
	local Server = Run:IsServer()
	if Server then
		Context.HoldJoin() Context.Join()
		workspace.Gravity = 0
		local Part = Instance.new("Part")
		Part.Name, Part.Anchored, Part.CanCollide = "Marker", true, false
		Part.CFrame = CFrame.new(0, 40, 0)
		Part.Parent = workspace
	end
	local Part = workspace.Marker
	local Live, Replays, Posts = 0, 0, 0
	local Signal = Instance.new("BindableEvent")
	local Seen = false
	Signal.Event:Connect(function() Seen = true end)
	Signal:Fire()
	assert(not Seen)
	local function Log(Name, Step)
		print(Name, Step, Part.Position.X, Part.AssemblyLinearVelocity.X, Part.AssemblyAngularVelocity.Y, Part:GetAttribute("Count"))
	end
	if not Server then
		Run:SetPredictionMode(Part, Enum.PredictionMode.On)
		Run.Rollback:Connect(function(t)
			local Step = math.round(t*60) + 1
			Log("restore", Step)
			assert(Part:GetAttribute("Count") == Step and Part:GetAttribute("Extra") == nil)
			assert(Part.Position.X == 15 and Part.CFrame.LookVector.X < -0.99)
			assert(Part.AssemblyLinearVelocity.X == (if Step >= 9 then 12 else 0))
			assert(Part.AssemblyAngularVelocity.Y == (if Step >= 14 then 2 else 0))
			assert(not Run:IsResimulating())
		end)
	end
	Run:BindToSimulation(function()
		local Step = math.round(time()*60) + 1
		if Run:IsResimulating() then Replays += 1 else Live += 1 end
		Part:SetAttribute("Count", Step)
		if Step == 4 and Server then Part.CFrame = CFrame.new(15, 40, 0) * CFrame.Angles(0, math.pi/2, 0) end
		if Step == 9 and Server then Part.AssemblyLinearVelocity = Vector3.new(12, 0, 0) end
		if Step == 14 and Server then Part.AssemblyAngularVelocity = Vector3.new(0, 2, 0) end
		if Step == 19 and not Server then Part:SetAttribute("Extra", 1) end
		if Step >= 24 then
			Part.Position = Vector3.new(Step, 40, 0)
			Part.AssemblyLinearVelocity = Vector3.new(Step, 0, 0)
			Part.AssemblyAngularVelocity = Vector3.new(0, Step, 0)
		end
	end)
	Run.PostSimulation:Connect(function()
		if Run:IsResimulating() then Posts += 1 end
	end)
	Run.Heartbeat:Connect(function()
		if Live == 32 then
			assert(Seen)
			Log("end", Live)
			print("replayed", Replays, Posts)
		end
	end)
end
return { Server = Check, Client = Check }
"#;
    for place in [authority_place(&dir), input_place(&dir)] {
        let summary = run_pair("pose", harness, None, &[
            "--snapshot", &place.to_string_lossy(), "--fps", "60", "--latency", "4", "--studio", "true", "--seconds", "0.6",
        ]);
        let output = lines(&summary);
        assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
        for step in [4, 9, 14, 19] {
            assert!(output.iter().any(|line| line.starts_with(&format!("client print: restore {step} "))), "{output:#?}");
        }
        assert!(has(&output, "client print: replayed 12 12") && has(&output, "server print: replayed 0 0"), "{output:#?}");
        for side in ["client", "server"] {
            assert!(has(&output, &format!("{side} print: end 32 32 32 32 32")), "{output:#?}");
        }
    }
}

#[test]
fn server_authority_samples_replayed_steps_before_post_simulation_writes() {
    let dir = scratch("authority-post-sampling");
    let place = input_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local function Check(Context)
	local Server = Run:IsServer()
	if Server then
		Context.HoldJoin() Context.Join()
		local Part = Instance.new("Part")
		Part.Name, Part.Anchored = "Meter", true
		Part:SetAttribute("Score", 0)
		Part.Parent = workspace
	end
	local Part = workspace.Meter
	local Axis = Instance.new("InputAction")
	Axis.Type = Enum.InputActionType.Direction1D
	Axis.Parent = game:GetService("ReplicatedStorage")
	local Live, Before, After, Replays, Posts = 0, 0, 0, 0, 0
	local Targets, Pending, Phase = {}, 0, ""
	if not Server then
		Run:SetPredictionMode(Part, Enum.PredictionMode.On)
		Run.Rollback:Connect(function(t)
			local Step = math.round(t*60) + 1
			assert(not Run:IsResimulating() and Phase == "pre" and Live == Step + 3)
			assert(Part:GetAttribute("Mark") == Step and Part:GetAttribute("Extra") == nil)
			table.insert(Targets, Step)
			Pending = Live - Step
		end)
	end
	Run.PreSimulation:Connect(function()
		assert(not Run:IsResimulating() and Phase == "")
		Before += 1
		Axis:Fire(Before)
		Phase = "pre"
	end)
	Run:BindToAnimation(function()
		assert(Phase == "pre" and Run:IsResimulating() == (Pending > 0))
		assert(math.round(time()*60) == Live - Pending and Axis:GetState() == Live - Pending + 1)
		Phase = "animation"
	end)
	Run:BindToSimulation(function()
		local Step = Live - Pending + 1
		assert(Phase == "animation" and Run:IsResimulating() == (Pending > 0))
		assert(math.round(time()*60) == Step - 1 and Axis:GetState() == Step)
		if Run:IsResimulating() then Replays += 1 else Live += 1 end
		Part:SetAttribute("Mark", Step)
		local Bonus = if Server and (Step == 4 or Step == 5) then 10 else 0
		Part:SetAttribute("Score", Part:GetAttribute("Score") + 1 + Bonus)
		if not Server and Step == 12 then Part:SetAttribute("Extra", true) end
		Phase = "simulation"
	end)
	Run.PostSimulation:Connect(function(dt)
		local Step = Live - math.max(0, Pending - 1)
		assert(Phase == "simulation" and Run:IsResimulating() == (Pending > 0))
		assert(math.abs(dt - 1/60) < 1e-6 and math.round(time()*60) == Step)
		assert(Part:GetAttribute("Mark") == Step and Axis:GetState() == Step)
		Part:SetAttribute("Mark", -Step)
		if Run:IsResimulating() then
			Posts += 1
			Pending -= 1
			Phase = "pre"
		else
			After += 1
			Phase = ""
		end
	end)
	Run.Heartbeat:Connect(function()
		assert(not Run:IsResimulating() and Phase == "" and Before == Live and After == Live)
		assert(Part:GetAttribute("Mark") == -Live and Axis:GetState() == Live)
		if Live == 30 then
			print("counts", Before, Live, After, Replays, Posts, Part:GetAttribute("Score"), Part:GetAttribute("Mark"))
			if not Server then print("targets", table.concat(Targets, ",")) end
		end
	end)
end
return { Server = Check, Client = Check }
"#;
    let summary = run_pair("post-sampling", harness, None, &[
        "--snapshot", &place.to_string_lossy(), "--fps", "60", "--latency", "4", "--studio", "true", "--seconds", "0.55",
    ]);
    let output = lines(&summary);
    assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
    // Steps 6 and 7 replay twice. The post write remains live but must not cause another correction.
    assert!(has(&output, "client print: targets 4,5,12"), "{output:#?}");
    assert!(has(&output, "client print: counts 30 30 30 9 9 50 -30"), "{output:#?}");
    assert!(has(&output, "server print: counts 30 30 30 0 0 50 -30"), "{output:#?}");
}

#[test]
fn server_authority_rewinds_script_state_and_replays_each_deferred_post_at_240_fps() {
    let dir = scratch("authority-sustained");
    let place = input_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local function Check(Context)
	local Server = Run:IsServer()
	if Server then
		Context.HoldJoin() Context.Join()
		local Meter = Instance.new("Part")
		Meter.Name = "Meter"
		Meter.Anchored = true
		Meter:SetAttribute("Count", 0)
		Meter:SetAttribute("Step", 0)
		Meter.Parent = workspace
	end
	local Meter = workspace.Meter
	assert(Meter.Anchored)
	local Live, Corrections, Replays, Posts, Beats = 0, 0, 0, 0, 0
	local LocalSum, History, LastChange = 0, {}, 0
	local Phase, Pending, GameTime = "", 0, 0
	local function Float(n) return (string.unpack("f", string.pack("f", n))) end
	local StepTime = Float(1/60)
	if not Server then
		Run:SetPredictionMode(Meter, Enum.PredictionMode.On)
		assert(Run:GetPredictionStatus(Meter) == Enum.PredictionStatus.Predicted)
		Meter:GetAttributeChangedSignal("Step"):Connect(function()
			LastChange = Meter:GetAttribute("Step")
		end)
		Run.Rollback:Connect(function(t)
			local Step = Meter:GetAttribute("Step")
			assert(not Run:IsResimulating() and Phase == "pre" and LastChange == Step)
			assert(t == (Step - 1) * StepTime and Step == Live - 3)
			assert(Step == 35 or Step % 10 == 0 and Step <= 100)
			assert(Meter:GetAttribute("Count") == Step + 10 * math.floor(Step/10))
			assert(Meter:GetAttribute("Extra") == nil)
			LocalSum = History[math.round(t * 60) + 1]
			Pending, GameTime = Live - Step, workspace.DistributedGameTime
			Corrections += 1
			task.defer(function() Phase = "restored" end)
		end)
	end
	Run.PreSimulation:Connect(function()
		assert(not Run:IsResimulating() and Phase == "")
		Phase = "pre"
	end)
	Run:BindToAnimation(function()
		local Replay = Run:IsResimulating()
		assert(Replay == (Pending > 0) and Phase == (if Replay then "restored" else "pre"))
		assert(time() == Float((Live - Pending) * StepTime))
		Phase = "animation"
	end)
	Run:BindToSimulation(function(dt)
		local Replay = Run:IsResimulating()
		assert(Phase == "animation" and Replay == (Pending > 0) and math.abs(dt - 1/60) < 1e-6)
		local Step = Live - Pending + 1
		assert(time() == Float((Step - 1) * StepTime) and Meter:GetAttribute("Step") == Step - 1)
		if Replay then
			assert(workspace.DistributedGameTime == GameTime)
			Replays += 1
		else
			Live += 1
		end
		local Bonus = if Server and Step % 10 == 0 and Step <= 100 then 10 else 0
		if not Server and Step == 35 then Meter:SetAttribute("Extra", true) end
		Meter:SetAttribute("Count", Meter:GetAttribute("Count") + 1 + Bonus)
		Meter:SetAttribute("Step", Step)
		LocalSum += Step
		History[Step] = LocalSum
		Phase = "simulation"
	end)
	Run.PostSimulation:Connect(function(dt)
		if Run:IsResimulating() then
			assert(not Server and Phase == "simulation" and Pending > 0 and dt == StepTime)
			assert(workspace.DistributedGameTime == GameTime and time() == Float((Live - Pending + 1) * StepTime))
			Pending -= 1
			Phase = if Pending > 0 then "restored" else "pre"
		else
			assert(Pending == 0 and Phase == (if Server or (Beats + 1) % 4 == 0 then "simulation" else "pre"))
			assert(time() == Float((Beats + 1) * Float(1/240)))
			Posts += 1
			Phase = ""
		end
	end)
	Run.Heartbeat:Connect(function()
		Beats += 1
		assert(not Run:IsResimulating() and Phase == "" and Live == math.floor(Beats/4))
		if Beats == 480 then
			print("result", Live, Corrections, Replays, Posts, LocalSum, Meter:GetAttribute("Count"))
		end
	end)
end
return { Server = Check, Client = Check }
"#;
    // Confirm between steps and just before a live step. Each correction has three later steps.
    for (place, delay) in [(&place, "14"), (&place, "16"), (&authority_place(&dir), "14")] {
        let summary = run_pair("sustained", harness, None, &[
            "--snapshot", &place.to_string_lossy(), "--fps", "240", "--latency", delay, "--studio", "true", "--seconds", "2.1",
        ]);
        let output = lines(&summary);
        assert!(!output.iter().any(|line| line.contains(" error: ")), "{delay}: {:#?}", &output[..output.len().min(12)]);
        assert!(has(&output, "server print: result 120 0 0 120 7260 220"), "{delay}: {output:#?}");
        assert!(has(&output, "client print: result 120 11 33 480 7260 220"), "{delay}: {output:#?}");
    }
}

#[test]
fn server_authority_matching_clocks_avoid_corrections_between_fixed_steps() {
    let dir = scratch("authority-clock");
    let place = input_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local function Check(Context)
	if Run:IsServer() then
		Context.HoldJoin() Context.Join()
		local State = Instance.new("Folder", workspace)
		State.Name = "State"
	else
		Run:SetPredictionMode(workspace.State, Enum.PredictionMode.On)
		Run.Rollback:Connect(function() error("matched clocks must agree") end)
	end
	local N = 0
	Run:BindToSimulation(function()
		assert(not Run:IsResimulating() and math.round(time()*240) == 4*N)
		workspace.State:SetAttribute("Tick", time())
		N += 1
		if N == 60 then print("matched") end
	end)
end
return { Server = Check, Client = Check }
"#;
    for fps in ["75", "144", "240"] {
        let summary = run_pair("matched", harness, None, &[
            "--snapshot", &place.to_string_lossy(), "--fps", fps, "--latency", "14", "--studio", "true", "--seconds", "1.2",
        ]);
        let output = lines(&summary);
        assert!(!output.iter().any(|line| line.contains(" error: ")), "{fps}: {:#?}", &output[..output.len().min(12)]);
        assert!(has(&output, "server print: matched") && has(&output, "client print: matched"), "{fps}: {output:#?}");
    }
}

#[test]
fn server_authority_replays_only_unconfirmed_client_steps_after_an_attribute_mismatch() {
    let dir = scratch("authority-replay");
    // Exercise the immediate-signal path explicitly. Default now defers in Server Authority places.
    let place = dir.join("immediate.rbxlx");
    std::fs::write(&place, r#"<roblox version="4"><Item class="Workspace" referent="W"><Properties>
        <string name="Name">Workspace</string><token name="AuthorityMode">0</token><token name="UseFixedSimulation">2</token>
        <token name="SignalBehavior2">1</token>
    </Properties></Item></roblox>"#).unwrap();
    let harness = r#"
local Run = game:GetService("RunService")
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		local State = Instance.new("Folder", workspace)
		State.Name = "State"
		State:SetAttribute("Count", 0)
		State:SetAttribute("Gone", true)
		local N = 0
		Run:BindToSimulation(function()
			assert(not Run:IsResimulating())
			N += 1
			State:SetAttribute("Count", State:GetAttribute("Count") + (if N == 2 then 10 else 1))
			if N == 2 then State:SetAttribute("Gone", nil) end
		end, Enum.StepFrequency.Hz60)
		task.wait(0.2)
		print("server forward", N > 5)
	end,
	Client = function()
		local State = workspace.State
		Run:SetPredictionMode(State, Enum.PredictionMode.On)
		assert(Run:GetPredictionStatus(State) == Enum.PredictionStatus.Predicted)
		local N, Rollbacks, Replays, Before, After = 0, 0, 0, 0, 0
		local Times, Previous, Order = {}, {}, ""
		local Button = Instance.new("InputAction", Storage)
		local Axis = Instance.new("InputAction")
		Axis.Type = Enum.InputActionType.Direction1D
		Axis.Parent = Storage
		local Changes = 0
		Button.StateChanged:Connect(function() Changes += 1 end)
		Run:BindToAnimation(function()
			if Run:IsResimulating() then
				assert(Axis:GetState() == 3 + Replays)
				Order ..= "A"
			end
		end, Enum.StepFrequency.Hz60)
		State:GetAttributeChangedSignal("Count"):Connect(function()
			if Run:IsResimulating() then Order ..= "C" end
		end)
		Run.PreSimulation:Connect(function()
			assert(not Run:IsResimulating())
			Before += 1
			Button:Fire(Before == 3)
			Axis:Fire(Before)
		end)
		Run.PostSimulation:Connect(function()
			assert(not Run:IsResimulating() and Before == After + 1)
			assert(Axis:GetState() == Before and Button:GetState() == (Before == 3))
			After += 1
		end)
		Run.Rollback:Connect(function(Target)
			assert(not Run:IsResimulating() and math.abs(Target - Times[2]) < 1e-6)
			assert(State:GetAttribute("Count") == 11 and State:GetAttribute("Gone") == nil)
			assert(State:GetAttribute("Extra") == nil)
			Rollbacks += 1
		end)
		Run:BindToSimulation(function(Delta)
			assert(math.abs(Delta - 1/60) < 1e-6)
			if Run:IsResimulating() then
				Order ..= "S"
				Replays += 1
				assert(Rollbacks == 1 and math.abs(time() - Times[2 + Replays]) < 1e-6)
				assert(workspace.DistributedGameTime == Previous[2 + Replays])
				assert(Button:GetState() == (Replays == 1) and Axis:GetState() == 2 + Replays)
			else
				N += 1
				Times[N], Previous[N] = time(), workspace.DistributedGameTime
				if N == 2 then State:SetAttribute("Extra", 1) end
			end
			State:SetAttribute("Count", State:GetAttribute("Count") + 1)
		end, Enum.StepFrequency.Hz60)
		task.wait(0.25)
		assert(Order == "ASCASC", Order)
		assert(Changes == 2 and not Button:GetState() and Axis:GetState() == Before)
		print("correction", Rollbacks, Replays, State:GetAttribute("Count") == N + 9, Before == After, not Run:IsResimulating())
		Run:SetPredictionMode(State, Enum.PredictionMode.Off)
		assert(Run:GetPredictionStatus(State) == Enum.PredictionStatus.None)
		print("@done")
	end,
}
"#;
    let summary = run_pair("replay", harness, None, &["--snapshot", &place.to_string_lossy(), "--latency", "3", "--fps", "60", "--studio", "true"]);
    let output = lines(&summary);
    assert!(!output.iter().any(|line| line.contains("missing: RunService.Rollback")), "{output:#?}");
    assert!(has(&output, "server print: server forward true") && has(&output, "client print: correction 1 2 true true true"), "{output:#?}");
    assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
}

#[test]
fn server_authority_separates_matching_and_mismatched_player_predictions() {
    let dir = scratch("authority-two");
    let place = authority_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local Players = game:GetService("Players")
return {
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		local Score = Instance.new("NumberValue", workspace)
		local Still = Instance.new("IntValue", workspace)
		Score.Name, Still.Name = "NumberValue", "IntValue"
		local N = 0
		Run:BindToSimulation(function()
			N += 1
			Score.Value += if N == 2 then 10.5 else 1
		end)
		task.wait(0.25)
		print("server", Score.Value == N + 9.5, Still.Value)
	end,
	Client = function()
		local Id = Players.LocalPlayer.UserId
		local Score, Still = workspace.NumberValue, workspace.IntValue
		Run:SetPredictionMode(Score, Enum.PredictionMode.On)
		Run:SetPredictionMode(Still, Enum.PredictionMode.On)
		assert(Run:GetPredictionStatus(Score) == Enum.PredictionStatus.Predicted)
		local N, Order, Times, Pending = 0, "", {}, 0
		Score.Changed:Connect(function(V)
			if V == 11.5 then Order ..= "C" end
		end)
		Run.Rollback:Connect(function(T)
			assert(not Run:IsResimulating() and T == Times[2])
			assert(Score.Value == 11.5 and Still.Value == 0 and Order == "C")
			Pending = N - 2
			assert(Pending > 0 and Id == 41)
			Order ..= "R"
		end)
		Run:BindToSimulation(function()
			if Run:IsResimulating() then
				Order ..= "S"
				assert(time() == Times[#Order])
				Score.Value += 1
			else
				N += 1
				Times[N] = time()
				if N == 1 then Still.Value = 7 end
				Score.Value += if N == 2 and Id == 93 then 10.5 else 1
			end
		end)
		task.wait(0.3)
		local Expected = if Id == 41 then "CR" .. string.rep("S", Pending) else "C"
		print("result", Id, Order == Expected, Score.Value == N + 9.5, Still.Value)
		print("@done")
	end,
}
"#;
    let summary = run_pair("values-two", harness, None, &[
        "--snapshot", &place.to_string_lossy(), "--latency", "3", "--fps", "60", "--studio", "true", "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#,
    ]);
    let output = lines(&summary);
    assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
    assert!(has(&output, "server print: server true 0"), "{output:#?}");
    assert!(has(&output, "client print: result 41 true true 0"), "{output:#?}");
    assert!(has(&output, "client print: result 93 true true 7"), "{output:#?}");
}

#[test]
fn server_authority_restores_each_measured_plain_value_before_replay() {
    let dir = scratch("authority-types");
    let place = authority_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local Cases = {
	{"NumberValue", 4.25},
	{"IntValue", -7},
	{"BoolValue", true},
	{"Vector3Value", Vector3.new(1, 2, 3)},
	{"CFrameValue", CFrame.new(5, 6, 7)},
	{"Color3Value", Color3.new(0, 1, 0)},
	{"BrickColorValue", BrickColor.new("Bright blue")},
	{"RayValue", Ray.new(Vector3.one, Vector3.yAxis)},
}
return {
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		local Values = {}
		for I, Case in Cases do
			local V = Instance.new(Case[1], workspace)
			V.Name = Case[1]
			Values[I] = V
		end
		local Text = Instance.new("StringValue", workspace)
		Text.Name = "Text"
		local N = 0
		Run:BindToSimulation(function()
			N += 1
			if N == 1 then Text.Value = "ordinary" end
			if N % 5 == 0 and Values[N/5] then Values[N/5].Value = Cases[N/5][2] end
		end)
	end,
	Client = function()
		local Rollbacks, Replays = 0, 0
		for _, Case in Cases do
			Run:SetPredictionMode(workspace[Case[1]], Enum.PredictionMode.On)
		end
		Run:SetPredictionMode(workspace.Text, Enum.PredictionMode.On)
		Run.Rollback:Connect(function()
			Rollbacks += 1
			assert(workspace.Text.Value == "ordinary")
			local Case = Cases[Rollbacks]
			assert(workspace[Case[1]].Value == Case[2], Case[1])
		end)
		Run:BindToSimulation(function()
			if Run:IsResimulating() then Replays += 1 end
		end)
		task.wait(0.85)
		print("types", Rollbacks, Replays)
		print("@done")
	end,
}
"#;
    let summary = run_pair("values-types", harness, None, &[
        "--snapshot", &place.to_string_lossy(), "--latency", "3", "--fps", "60", "--studio", "true",
    ]);
    let output = lines(&summary);
    assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
    assert!(has(&output, "client print: types 8 16"), "{output:#?}");
}

#[test]
fn server_authority_drops_stale_value_confirmations() {
    let dir = scratch("authority-stale");
    let place = authority_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
return {
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		local A = Instance.new("NumberValue", workspace)
		local B = Instance.new("IntValue", workspace)
		local C = Instance.new("BoolValue", workspace)
		local D = Instance.new("NumberValue", game:GetService("ReplicatedStorage"))
		A.Name, B.Name, C.Name, D.Name = "A", "B", "C", "D"
		local N = 0
		Run:BindToSimulation(function()
			N += 1
			if N == 2 then A.Value, B.Value, C.Value, D.Value = 11, 12, true, 14 end
		end)
	end,
	Client = function()
		local A, B, C = workspace.A, workspace.B, workspace.C
		local D = game:GetService("ReplicatedStorage").D
		local Rollbacks = 0
		local function On(V) Run:SetPredictionMode(V, Enum.PredictionMode.On) end
		for _, V in {A,B,C} do On(V) end
		assert(not pcall(On, D))
		assert(Run:GetPredictionStatus(D) == Enum.PredictionStatus.None)
		Run.Rollback:Connect(function() Rollbacks += 1 end)
		for _ = 1, 3 do Run.Heartbeat:Wait() end
		A:Destroy()
		local Replacement = Instance.new("NumberValue", workspace)
		Replacement.Name, Replacement.Value = "A", 44
		Run:SetPredictionMode(B, Enum.PredictionMode.Off)
		C.Parent = nil
		task.wait(0.2)
		print("stale", Rollbacks, workspace.A.Value, B.Value, C.Value, D.Value)
		print("@done")
	end,
}
"#;
    let summary = run_pair("values-stale", harness, None, &[
        "--snapshot", &place.to_string_lossy(), "--latency", "3", "--fps", "60", "--studio", "true",
    ]);
    let output = lines(&summary);
    assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
    assert!(has(&output, "client print: stale 0 44 12 true 14"), "{output:#?}");
}

#[test]
fn server_authority_corrects_a_client_only_write_even_with_no_server_binding() {
    let dir = scratch("authority-static");
    let place = authority_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
return {
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		local State = Instance.new("Folder", workspace)
		State.Name = "State"
		State:SetAttribute("Score", 7)
	end,
	Client = function()
		local State = workspace.State
		Run:SetPredictionMode(State, Enum.PredictionMode.On)
		local N, Rollbacks, Replays = 0, 0, 0
		Run.Rollback:Connect(function()
			assert(State:GetAttribute("Score") == 7)
			Rollbacks += 1
		end)
		Run:BindToSimulation(function()
			if Run:IsResimulating() then
				Replays += 1
			else
				N += 1
				if N == 1 then State:SetAttribute("Score", 8) end
			end
		end, Enum.StepFrequency.Hz60)
		task.wait(0.1)
		print("static", Rollbacks, Replays, State:GetAttribute("Score"))
		print("@done")
	end,
}
"#;
    let summary = run_pair("static", harness, None, &["--snapshot", &place.to_string_lossy(), "--latency", "1", "--studio", "false"]);
    let output = lines(&summary);
    assert!(has(&output, "client print: static 1 0 7"), "{output:#?}");
    assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
}

/// Paired recordings in docs/engine.md: only changes of the limits cause rollback.
/// The reference and the numbers they constrain still use ordinary delivery.
#[test]
fn server_authority_restores_limits_but_not_object_references_or_constrained_numbers() {
    let dir = scratch("authority-limits");
    let place = authority_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		local Ref = Instance.new("ObjectValue", workspace)
		local I = Instance.new("IntConstrainedValue", workspace)
		local D = Instance.new("DoubleConstrainedValue", workspace)
		Ref.Name, I.Name, D.Name = "Ref", "I", "D"
		I.MinValue, D.MinValue = -100, -100
		I.MaxValue, D.MaxValue = 100, 100
		local Target = Instance.new("Folder", Storage)
		Target.Name = "Target"
		local N = 0
		Run:BindToSimulation(function()
			N += 1
			if N == 2 then
				Ref.Value, I.Value, D.Value = Target, 121, -122.5
			elseif N == 5 then
				Ref.Value = nil
			elseif N == 12 then
				I.MinValue = -90
			elseif N == 18 then
				I.MaxValue = 80
			elseif N == 24 then
				D.MinValue = -70.25
			elseif N == 30 then
				D.MaxValue = 65.5
			end
		end)
	end,
	Client = function()
		local Ref, I, D = workspace.Ref, workspace.I, workspace.D
		for _, X in {Ref, I, D} do
			Run:SetPredictionMode(X, Enum.PredictionMode.On)
			assert(Run:GetPredictionStatus(X) == Enum.PredictionStatus.Predicted)
		end
		local Targets = ""
		Ref.Changed:Connect(function(V)
			assert(V == nil or V == Storage.Target or V == I)
			Targets ..= if V then "T" else "N"
		end)
		local Rollbacks, Replays = 0, 0
		Run.Rollback:Connect(function()
			assert(not Run:IsResimulating())
			Rollbacks += 1
			assert(I.MinValue == -90 and I.MaxValue == (if Rollbacks >= 2 then 80 else 100))
			assert(D.MinValue == (if Rollbacks >= 3 then -70.25 else -100))
			assert(D.MaxValue == (if Rollbacks >= 4 then 65.5 else 100))
			assert(Ref.Value == I and I.Value == 55 and D.Value == 32.25)
		end)
		local N = 0
		Run:BindToSimulation(function()
			if Run:IsResimulating() then
				Replays += 1
				assert(Rollbacks > 0 and I.MinValue == -90 and Ref.Value == I)
				return
			end
			N += 1
			if N == 9 then
				assert(Rollbacks == 0 and Targets == "TN" and Ref.Value == nil)
				assert(I.Value == 100 and D.Value == -100)
				Ref.Value, I.Value, D.Value = I, 55, 32.25
				D.MaxValue = 75
			end
		end)
		task.wait(0.7)
		print("limits", Rollbacks, Replays)
		print("@done")
	end,
}
"#;
    let summary = run_pair("limits", harness, None, &[
        "--snapshot", &place.to_string_lossy(), "--latency", "3", "--fps", "60", "--studio", "true",
    ]);
    let output = lines(&summary);
    assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
    assert!(has(&output, "client print: limits 4 8"), "{output:#?}");
}

#[test]
fn server_authority_restores_script_settings_and_keeps_unsynchronized_edits() {
    let dir = scratch("authority-settings");
    let place = authority_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local Cases = {
	{"Tool", "Enabled", true, false},
	{"Tool", "Grip", CFrame.identity, CFrame.new(5, 6, 7)},
	{"InputAction", "Enabled", true, false},
	{"InputAction", "Type", Enum.InputActionType.Bool, Enum.InputActionType.Direction1D},
	{"Attachment", "CFrame", CFrame.identity, CFrame.new(2, 3, 4)},
	{"Humanoid", "AutoJumpEnabled", true, false},
	{"Humanoid", "AutoRotate", true, false},
	{"Humanoid", "EvaluateStateMachine", true, false},
	{"Humanoid", "HipHeight", 2, 3},
	{"Humanoid", "JumpHeight", 6, 7},
	{"Humanoid", "JumpPower", 48, 52},
	{"Humanoid", "UseJumpPower", true, false},
	{"Humanoid", "WalkSpeed", 16, 20},
	{"Humanoid", "WalkToPoint", Vector3.zero, Vector3.new(2, 3, 4)},
	{"Humanoid", "Sit", false, true},
	{"IKControl", "Enabled", true, false},
	{"IKControl", "Weight", 0.5, 0.75},
	{"IKControl", "Type", Enum.IKControlType.Position, Enum.IKControlType.Rotation},
}
local Refs = {"ChainRoot", "EndEffector", "Target"}
return {
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		local Root = Instance.new("Folder", workspace)
		Root.Name = "Settings"
		for _, Case in Cases do
			local X = Root:FindFirstChild(Case[1]) or Instance.new(Case[1], Root)
			X.Name = Case[1]
			X[Case[2]] = Case[3]
		end
		local A = Instance.new("Attachment", Root)
		A.Name = "A"
		local Matched = Instance.new("Tool", Root)
		Matched.Name = "Matched"
		local N = 0
		Run:BindToSimulation(function()
			N += 1
			if N == 2 then
				Root.InputAction.DisplayName = "Server"
				for _, Key in Refs do Root.IKControl[Key] = A end
			elseif N == 4 then
				Matched.Enabled = false
			elseif N >= 12 and N % 4 == 0 then
				local Case = Cases[(N - 8)/4]
				if Case then Root[Case[1]][Case[2]] = Case[4] end
			end
		end)
	end,
	Client = function()
		local Root = workspace.Settings
		for _, X in Root:GetChildren() do Run:SetPredictionMode(X, Enum.PredictionMode.On) end
		local Rollbacks, Replays, N = 0, 0, 0
		local function Check()
			for I, Case in Cases do
				local X = Root[Case[1]]
				assert(X[Case[2]] == Case[if I <= Rollbacks then 4 else 3], Case[2])
			end
			assert(not Root.Matched.Enabled and Root.InputAction.DisplayName == "Client")
			for _, Key in Refs do assert(Root.IKControl[Key] == Root.Attachment) end
		end
		Run.Rollback:Connect(function()
			assert(not Run:IsResimulating() and N >= 12)
			Rollbacks += 1
			Check()
		end)
		Run:BindToSimulation(function()
			if Run:IsResimulating() then
				Replays += 1
				Check()
				return
			end
			N += 1
			if N == 4 then
				Root.Matched.Enabled = false
			elseif N == 5 then
				Root.Matched.Enabled = true
			elseif N == 8 then
				assert(Root.Matched.Enabled and Rollbacks == 0)
				assert(Root.InputAction.DisplayName == "Server")
				for _, Key in Refs do
					assert(Root.IKControl[Key] == Root.A)
					Root.IKControl[Key] = Root.Attachment
				end
				Root.InputAction.DisplayName = "Client"
				for I, Case in Cases do
					if I > 1 then Root[Case[1]][Case[2]] = Case[4] end
				end
			elseif N == 12 then
				assert(Rollbacks == 0 and Root.Humanoid.WalkSpeed == 20)
			end
		end)
		task.wait(1.5)
		print("settings", Rollbacks, Replays)
		print("@done")
	end,
}
"#;
    let summary = run_pair("authority-settings", harness, None, &[
        "--snapshot", &place.to_string_lossy(), "--latency", "3", "--fps", "60", "--studio", "true",
    ]);
    let output = lines(&summary);
    assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
    assert!(has(&output, "client print: settings 18 36"), "{output:#?}");
}

#[test]
fn server_authority_tracks_attachment_writes_through_their_shared_transform() {
    let dir = scratch("authority-transforms");
    let place = authority_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local Predict = workspace.AuthorityMode == Enum.AuthorityMode.Server
return {
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		local A = Instance.new("Attachment", workspace)
		local B = Instance.new("Attachment", workspace)
		A.Name, B.Name = "Tracked", "Ordinary"
		local N = 0
		Run:BindToSimulation(function()
			N += 1
			if N == 2 then B.Position = Vector3.yAxis end
			if N == 8 then A.Position = Vector3.xAxis end
			if N == 14 then A.WorldCFrame = CFrame.new(3, 4, 5) end
		end)
	end,
	Client = function()
		local A, B = workspace.Tracked, workspace.Ordinary
		Run:SetPredictionMode(A, Enum.PredictionMode.On)
		Run:SetPredictionMode(B, Enum.PredictionMode.Off)
		local Count = 0
		Run.Rollback:Connect(function()
			Count += 1
			assert(Predict and B.Position == Vector3.yAxis)
			local P = if Count == 1 then Vector3.xAxis else Vector3.new(3, 4, 5)
			assert(A.Position == P and A.WorldCFrame == CFrame.new(P))
		end)
		task.wait(0.4)
		assert(A.CFrame == CFrame.new(3, 4, 5) and B.Position == Vector3.yAxis)
		print("transforms", Count)
		print("@done")
	end,
}
"#;
    for predicted in [false, true] {
        let path = place.to_string_lossy();
        let mut args = vec!["--latency", "3", "--fps", "60", "--studio", "true"];
        if predicted {
            args.extend(["--snapshot", &path]);
        } else {
            args.extend(["--unemulated", "error"]);
        }
        let output = lines(&run_pair("authority-transforms", harness, None, &args));
        assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
        let expected = if predicted { "client print: transforms 2" } else { "client print: transforms 0" };
        assert!(has(&output, expected), "{output:#?}");
    }
}

#[test]
fn server_authority_checks_workspace_when_enabling_prediction() {
    let dir = scratch("authority-scope");
    let place = authority_place(&dir);
    let harness = r#"
local Run = game:GetService("RunService")
local Storage = game:GetService("ReplicatedStorage")
local Mode = Enum.PredictionMode
local Status = Enum.PredictionStatus
local ServerAuthority = workspace.AuthorityMode == Enum.AuthorityMode.Server
return {
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		for _, Class in {"Folder", "NumberValue", "ObjectValue", "StringValue", "IntConstrainedValue", "DoubleConstrainedValue"} do
			local V = Instance.new(Class, Storage)
			V.Name = Class .. "Test"
			Run:SetPredictionMode(V, Mode.On)
			assert(Run:GetPredictionStatus(V) == Status.Authoritative)
		end
		local V = Instance.new("NumberValue", workspace)
		V.Name = "Moving"
		local N = 0
		Run:BindToSimulation(function()
			N += 1
			if N == 6 then V.Value = 42 end
		end)
		for _ = 1, 3 do Run.Heartbeat:Wait() end
		V.Parent = Storage
	end,
	Client = function()
		local function On(X) Run:SetPredictionMode(X, Mode.On) end
		local function Outside(X)
			local Ok, Err = pcall(On, X)
			if ServerAuthority then
				assert(not Ok and Err == "Cannot predict instance " .. X.Name .. ": Only instances under Workspace can be predicted.", tostring(Err))
			else
				assert(Ok)
			end
		end
		for _, Class in {"Folder", "NumberValue", "ObjectValue", "StringValue", "IntConstrainedValue", "DoubleConstrainedValue"} do
			local V = Storage[Class .. "Test"]
			Outside(V)
			assert(Run:GetPredictionStatus(V) == Status.None)
			Run:SetPredictionMode(V, Mode.Off)
			Run:SetPredictionMode(V, Mode.Automatic)
		end
		Outside(workspace)
		Outside(Instance.new("IntValue"))
		Outside(Instance.new("NumberValue", game:GetService("Players").LocalPlayer))
		local Local = Instance.new("Folder", workspace)
		local V = workspace.Moving
		On(Local)
		On(V)
		local Expected = if ServerAuthority then Status.Predicted else Status.None
		assert(Run:GetPredictionStatus(Local) == Expected and Run:GetPredictionStatus(V) == Expected)
		local Rollbacks = 0
		Run.Rollback:Connect(function()
			assert(V.Parent == Storage and V.Value == 42)
			Rollbacks += 1
		end)
		task.wait(0.25)
		assert(Storage.Moving == V and V.Value == 42)
		Outside(V)
		assert(Run:GetPredictionStatus(V) == Expected)
		Local.Parent = nil
		V.Parent = nil
		Run.Heartbeat:Wait()
		Run.Heartbeat:Wait()
		assert(Run:GetPredictionStatus(Local) == Status.None and Run:GetPredictionStatus(V) == Status.None)
		print("scope", Rollbacks)
		print("@done")
	end,
}
"#;
    for authority in [false, true] {
        let path = place.to_string_lossy();
        let mut args = vec!["--latency", "3", "--fps", "60", "--studio", "true"];
        if authority {
            args.extend(["--snapshot", &path]);
        } else {
            args.extend(["--unemulated", "error"]);
        }
        let summary = run_pair("scope", harness, None, &args);
        let output = lines(&summary);
        assert!(!output.iter().any(|line| line.contains(" error: ")), "{output:#?}");
        assert!(has(&output, if authority { "client print: scope 1" } else { "client print: scope 0" }), "{output:#?}");
    }
}

/// A place saved with Workspace.NextGenerationPhysicsSolver Enabled says once that it runs on the standard solver: the server
/// says it for both sides, and only with physics on
#[test]
fn a_place_that_asks_for_the_other_solver_is_warned_about_once() {
    let place = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests/data/physics-fluid.rbxlx");
    let harness = r#"return { Server = function() end, Client = function() print("@done") end }"#;
    for (physics, expected) in [("on", 1), ("off", 0)] {
        let summary = run_pair("other-solver", harness, None, &["--physics", physics, "--snapshot", &place.to_string_lossy()]);
        let lines = lines(&summary);
        let said = lines.iter().filter(|line| line.starts_with("server warn: Workspace.NextGenerationPhysicsSolver is Enabled")).count();
        assert_eq!((said, lines.iter().filter(|line| line.contains("NextGenerationPhysicsSolver")).count()), (expected, expected), "physics {physics}\n{lines:#?}");
    }
}

/// A temporary server focus must expire without any later move, property write or streaming request.
#[test]
fn a_stationary_player_loses_a_temporary_streaming_focus() {
    let place = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests/data/stream-out.rbxlx");
    let harness = r##"
return {
    Server = function(Context)
        local Home, Far = Instance.new("Part"), Instance.new("Part")
        Home.Name, Home.Anchored, Home.Parent = "Home", true, workspace
        Far.Name, Far.Anchored, Far.Position = "Far", true, Vector3.new(5000, 0, 0)
        Far.Parent = workspace
        Context.Player.ReplicationFocus = Home
        task.wait(0.5)
        Context.Player:RequestStreamAroundAsync(Far.Position)
    end,
    Client = function()
        local Beat = game:GetService("RunService").Heartbeat
        local Home = workspace.Home
        assert(not workspace:FindFirstChild("Far"))
        repeat Beat:Wait() until workspace:FindFirstChild("Far")
        local Copy = workspace.Far
        for Frame = 1, 599 do
            Beat:Wait()
            assert(workspace.Home == Home and workspace.Far == Copy, "lost focus at " .. Frame)
        end
        Beat:Wait()
        assert(workspace.Home == Home and not Copy.Parent and not workspace:FindFirstChild("Far"), "expired focus at 600")
        task.wait(0.25)
        assert(workspace.Home == Home and not Copy.Parent and not workspace:FindFirstChild("Far"), "stable after expiry")
        print("@done")
    end,
}
"##;
    let summary = run_pair("expiry", harness, None, &["--streaming", "128", "--snapshot", &place.to_string_lossy(), "--fps", "60", "--seconds", "12"]);
    let output = lines(&summary);
    assert!(has(&output, "client print: @done") && summary["status"] == "ok", "{output:#?}");
}

/// https://create.roblox.com/docs/workspace/streaming: a persistent model follows the player everywhere.
/// A distant part and its children enter together when the player's focus moves. Other services are unaffected.
#[test]
fn workspace_streaming_follows_the_players_focus() {
    let harness = r##"
local Storage = game:GetService("ReplicatedStorage")
local function Part(Parent, Name, X)
    local P = Instance.new("Part")
    P.Name, P.Anchored, P.Position = Name, true, Vector3.new(X, 0, 0)
    P.Parent = Parent
    return P
end
return {
    Server = function(Context)
        local Focus = Part(workspace, "Focus", 0)
        local Far = Part(workspace, "Far", 5000)
        Instance.new("Folder", Far).Name = "Child"
        Part(Storage, "Stored", 5000)
        local Always = Instance.new("Model")
        Always.ModelStreamingMode = Enum.ModelStreamingMode.Persistent
        Always.Name, Always.Parent = "Always", workspace
        Part(Always, "P", 5000)
        local Group = Instance.new("Model")
        Group.ModelStreamingMode = Enum.ModelStreamingMode.Atomic
        Group.Name, Group.Parent = "Group", workspace
        Part(Group, "A", 5000)
        Part(Group, "B", 9000)
        Context.Player.ReplicationFocus = Focus
        task.wait(0.2)
        Far:SetAttribute("Count", 3)
        local Folder = Instance.new("Folder")
        Folder.Name = "Bundle"
        Part(Folder, "Nearby", 5)
        Part(Folder, "Later", 5000)
        Folder.Parent = workspace
        task.wait(0.2)
        Focus.Position = Far.Position
        task.wait(0.2)
        Far.Child.Name = "Updated"
    end,
    Client = function()
        assert(workspace.Focus and workspace.Always.P and Storage.Stored)
        assert(not workspace:FindFirstChild("Far") and not workspace:FindFirstChild("Group"), "distant objects at join")
        task.wait(0.3)
        assert(workspace.Bundle.Nearby and not workspace.Bundle:FindFirstChild("Later"), "new parts")
        task.wait(0.5)
        assert(workspace.Far.Updated and workspace.Far:GetAttribute("Count") == 3)
        assert(workspace.Bundle.Later and workspace.Group.A and workspace.Group.B)
        print("@done")
    end,
}
"##;
    let summary = run_pair("streaming", harness, None, &["--streaming", "128"]);
    let output = lines(&summary);
    assert!(has(&output, "client print: @done") && summary["status"] == "ok", "{output:#?}");
}

/// On a move from storage the client joins accessories beside the server's joints. The initial copy comes joined
/// (loopback/accessory_rigs_saved_more.luau).
#[test]
fn a_client_joins_accessories_on_a_rig_moved_from_storage() {
    let harness = r##"
local function Count(model)
    local count = 0
    local handle = model.Hat.Handle
    local originals = 0
    for _, child in handle:GetChildren() do
        if child.Name == "OriginalSize" then originals += 1 end
        if child:IsA("Weld") and child.Part1 == model.Head then
            assert(child.C0.X == 0.375, tostring(child.C0))
            count += 1
        end
    end
    assert(originals == 1, tostring(originals))
    return count
end
return {
    Server = function()
        local model, head, person = Instance.new("Model"), Instance.new("Part"), Instance.new("Humanoid")
        head.Name, head.Anchored, head.Parent = "Head", true, model
        person.RigType, person.Parent = Enum.HumanoidRigType.R6, model
        local hat, handle = Instance.new("Accessory"), Instance.new("Part")
        handle.Name, handle.Anchored, handle.Parent = "Handle", true, hat
        hat.Name, hat.Parent = "Hat", model
        local scale = Instance.new("NumberValue")
        scale.Name, scale.Value, scale.Parent = "HeadScale", 1.5, person
        local mine, theirs = Instance.new("Attachment"), Instance.new("Attachment")
        mine.Name, mine.Position, mine.Parent = "HatAttachment", Vector3.new(0.25, 0, 0), handle
        theirs.Name, theirs.Parent = "HatAttachment", head
        local placed = model:Clone()
        placed.Name, placed.Parent = "Placed", workspace
        model.Name, model.Parent = "Stored", game:GetService("ReplicatedStorage")
        task.wait(0.5)
        model.Parent = workspace
        print("welds", Count(placed), Count(model))
    end,
    Client = function()
        task.wait(1)
        print("welds", Count(workspace.Placed), Count(workspace.Stored))
    end,
}
"##;
    let lines = lines(&run_pair("accessory-move", harness, None, &["--physics", "on"]));
    assert!(has(&lines, "server print: welds 1 1") && has(&lines, "client print: welds 1 2"), "{lines:?}");
}

/// What a server's write to a part its joints hold is to its client: a CFrame write the root's move, a Position write nothing, or where
/// WeldConstraints hold it their new offsets, which place the client's parts, and its Changed; the C0 and C1 it rewrites stay the server's
/// own (Roblox 0.751: tools/parity/probes/loopback/weld_writes_heard.luau, weld_writes_told.luau).
#[test]
fn a_client_hears_of_a_write_to_a_joined_part_as_its_roots() {
    let harness = r##"
local Step = Vector3.new(0, 0, 4)
local Ways = {
    { "Weld CFrame", function(_, B) B.CFrame += Step end },
    { "Weld Position", function(_, B) B.Position += Step end },
    { "Weld root", function(A) A.Position += Step end },
    { "WeldConstraint CFrame", function(_, B) B.CFrame += Step end },
    { "WeldConstraint Position", function(_, B) B.Position += Step end },
}
local function Where(M)
    return string.format("%.0f %.0f", M.A.Position.Z, M.B.Position.Z)
end
return {
    Server = function()
        for Index, Way in Ways do
            local M = Instance.new("Model")
            M.Name = Way[1]
            for Name, Z in { A = 0, B = 6 } do
                local Part = Instance.new("Part")
                Part.Name, Part.Anchored, Part.Position, Part.Parent = Name, Name == "A", Vector3.new(Index * 30, 50, Z), M
            end
            local Joint = Instance.new(string.match(Way[1], "%a+"))
            Joint.Part0, Joint.Part1 = M.A, M.B
            if Joint:IsA("Weld") then
                Joint.C0 = CFrame.new(0, 0, 6)
            end
            Joint.Parent = M
            M.Parent = workspace
        end
        task.wait(0.5)
        for _, Way in Ways do
            local M = workspace[Way[1]]
            Way[2](M.A, M.B)
        end
        task.wait(0.3)
        for _, Way in Ways do
            print(Way[1], Where(workspace[Way[1]]))
        end
    end,
    Client = function()
        local Heard = {}
        for _, Way in Ways do
            local M, List = workspace:WaitForChild(Way[1]), { "heard" }
            Heard[Way[1]] = List
            for _, Name in { "A", "B" } do
                M:WaitForChild(Name):GetPropertyChangedSignal("CFrame"):Connect(function() table.insert(List, Name) end)
            end
        end
        task.wait(1.2)
        for _, Way in Ways do
            print(Way[1], Where(workspace[Way[1]]), table.concat(Heard[Way[1]], " "))
        end
    end,
}
"##;
    let output = lines(&run_pair("joined-part-writes", harness, None, &["--physics", "off"]));
    let expected = [
        ("Weld CFrame", "4 10", "4 10 heard A"),
        ("Weld Position", "0 10", "0 6 heard"),
        ("Weld root", "4 6", "4 10 heard A"),
        ("WeldConstraint CFrame", "4 10", "4 10 heard A"),
        ("WeldConstraint Position", "0 10", "0 10 heard B"),
    ];
    for (way, server, client) in expected {
        assert!(has(&output, &format!("server print: {way} {server}")), "{way}\n{output:#?}");
        assert!(has(&output, &format!("client print: {way} {client}")), "{way}\n{output:#?}");
    }
}

/// A server's joint that goes in the frame it came, or in which it moved its part: the client puts the part back as the server does, before
/// a handler runs, and where a read kept the server's part, or its write moved the joint's other part, the client has those places a
/// frame later with no Changed (Roblox 0.751: tools/parity/probes/loopback/weld_places_same_frame.luau, weld_places_heard.luau).
#[test]
fn a_joint_that_goes_in_the_frame_it_came_leaves_both_sides_parts_alike() {
    let harness = r##"
local Ways = {
    { "out", function(Joint, A) Joint.Parent = A Joint.Parent = nil end },
    { "destroyed", function(Joint, A) Joint.Parent = A Joint:Destroy() end },
    { "twice", function(Joint, A) Joint.Parent = A Joint.Parent = nil Joint.Parent = A Joint.Parent = nil end },
    { "read and out", function(Joint, A, B) Joint.Parent = A local _ = B.CFrame Joint.Parent = nil end },
    { "written and out", function(Joint, A, B) Joint.Parent = A B.CFrame = CFrame.new(B.Position.X, 0, 20) Joint.Parent = nil end },
    { "stays", function(Joint, A) Joint.Parent = A end },
}
local function Where(M)
    return string.format("%.1f", M.B.Position.Z - M.A.Position.Z)
end
return {
    Server = function()
        local Joints = {}
        for Index, Way in Ways do
            local M = Instance.new("Model")
            M.Name = Way[1]
            for Name, Z in { A = 0, B = 13 } do
                local Part = Instance.new("Part")
                Part.Name, Part.Anchored, Part.Size, Part.Position = Name, Name == "A", Vector3.one * 2, Vector3.new(Index * 30, 0, Z)
                Part.Parent = M
            end
            local Joint = Instance.new("Weld")
            Joint.Part0, Joint.Part1, Joint.C0 = M.A, M.B, CFrame.new(0, 0, 3)
            Joints[Index] = Joint
            M.Parent = workspace
        end
        task.wait(0.5)
        for Index, Way in Ways do
            local M = workspace[Way[1]]
            Way[2](Joints[Index], M.A, M.B)
        end
        task.wait(0.3)
        for _, Way in Ways do
            print(Way[1], Where(workspace[Way[1]]))
        end
    end,
    Client = function()
        local Heard = {}
        for _, Way in Ways do
            local M = workspace:WaitForChild(Way[1])
            local List = {}
            Heard[Way[1]] = List
            M:WaitForChild("A").ChildAdded:Connect(function() table.insert(List, "+" .. Where(M)) end)
            M:WaitForChild("B").Changed:Connect(function(Key) table.insert(List, Key) end)
        end
        task.wait(1.2)
        for _, Way in Ways do
            print(Way[1], Where(workspace[Way[1]]), table.concat(Heard[Way[1]], " "))
        end
    end,
}
"##;
    let output = lines(&run_pair("joint-same-frame", harness, None, &["--physics", "off"]));
    let expected = [
        ("out", "13.0", "+13.0"),
        ("destroyed", "13.0", "+13.0"),
        ("twice", "13.0", "+13.0 +13.0"),
        ("read and out", "3.0", "+13.0"),
        ("stays", "3.0", "+3.0"),
    ];
    for (way, place, heard) in expected {
        assert!(has(&output, &format!("server print: {way} {place}")), "{way}\n{output:#?}");
        assert!(has(&output, &format!("client print: {way} {place} {heard}")), "{way}\n{output:#?}");
    }
    assert!(has(&output, "server print: written and out -14.0"), "{output:#?}");
    assert!(output.iter().any(|line| line.starts_with("client print: written and out -14.0")), "{output:#?}");
}

/// A player with no focus (no character and no ReplicationFocus) is sent no part while Workspace.StreamingEnabled is on, but for a
/// persistent model's (https://create.roblox.com/docs/workspace/streaming/techniques: "the client's character hasn't spawned yet, so
/// there's no replication focus, and the spatial map instance never streams in"); with it off the client has the whole Workspace at join.
#[test]
fn only_a_streaming_place_withholds_parts_from_a_player_with_no_focus() {
    let root = scratch("no-focus");
    let scripts = root.join("client");
    std::fs::create_dir_all(&scripts).unwrap();
    std::fs::write(
        scripts.join("Look.client.luau"),
        r#"local function Here()
	local Found = {}
	for _, Name in { "Near", "Far", "Held", "Folder", "InFolder" } do
		if workspace:FindFirstChild(Name, true) then
			table.insert(Found, Name)
		end
	end
	return table.concat(Found, " ")
end
print("at join:", Here())
task.wait(1)
print("later:", Here(), game:GetService("Players").LocalPlayer.Character)
"#,
    )
    .unwrap();
    for (streaming, here) in [(true, "Held Folder"), (false, "Near Far Held Folder InFolder")] {
        let part = |x: i32| format!(r#"{{"$className": "Part", "$properties": {{"Anchored": true, "Position": [{x}, 10, 0]}}}}"#);
        let project = format!(
            r#"{{"name": "NoFocus", "tree": {{"$className": "DataModel",
                "Players": {{"$properties": {{"CharacterAutoLoads": false}}}},
                "StarterPlayer": {{"StarterPlayerScripts": {{"$path": "client"}}}},
                "Workspace": {{"$properties": {{"StreamingEnabled": {streaming}}},
                    "Near": {}, "Far": {},
                    "Always": {{"$className": "Model", "$properties": {{"ModelStreamingMode": "Persistent"}}, "Held": {}}},
                    "Folder": {{"$className": "Folder", "InFolder": {}}}}}}}}}"#,
            part(5),
            part(5000),
            part(5000),
            part(5)
        );
        let file = root.join("default.project.json");
        std::fs::write(&file, project).unwrap();
        let summary = run_project("--rojo", &file, "2");
        let lines = lines(&summary);
        assert!(has(&lines, &format!("client print: at join: {here}")), "streaming {streaming}\n{lines:#?}");
        assert!(has(&lines, &format!("client print: later: {here} nil")), "streaming {streaming}\n{lines:#?}");
    }
}

/// A harness's client has its copies of StarterPlayerScripts' children when its Client part starts, as a joining client does (Studio
/// 0.751: tools/parity/probes/loopback/player_join.luau), and starts none of the place's scripts among them, then or later
#[test]
fn a_harness_client_has_its_player_scripts_and_starts_none() {
    let root = scratch("harness-player-scripts");
    std::fs::create_dir_all(root.join("client/Lib")).unwrap();
    std::fs::write(root.join("client/Main.client.luau"), "print('the place\'s script ran')").unwrap();
    std::fs::write(root.join("client/Lib/Value.luau"), "return { Of = script:GetFullName() }").unwrap();
    std::fs::write(
        root.join("default.project.json"),
        r#"{"name": "Copies", "tree": {"$className": "DataModel", "StarterPlayer": {"StarterPlayerScripts": {"$path": "client"}}}}"#,
    )
    .unwrap();
    let harness = r#"
return {
	Server = function() end,
	Client = function()
		local Scripts = game:GetService("Players").LocalPlayer.PlayerScripts
		local Names = {}
		for _, Child in Scripts:GetChildren() do
			table.insert(Names, Child.ClassName .. " " .. Child.Name)
		end
		table.sort(Names)
		print("copies:", table.concat(Names, ", "))
		print("module:", require(Scripts.Lib.Value).Of)
		task.wait(0.5)
		print("later:", #Scripts:GetChildren())
	end,
}
"#;
    let file = root.join("Copies.luau");
    std::fs::write(&file, harness).unwrap();
    let words: Vec<String> = ["--harness", &file.to_string_lossy(), "--rojo", &root.join("default.project.json").to_string_lossy(), "--run-context", "loopback", "--seconds", "1"].iter().map(|s| s.to_string()).collect();
    let summary = run::run_only(&run::parse(&words, false).unwrap(), &Host::default()).unwrap();
    let lines = lines(&summary);
    assert!(has(&lines, "client print: copies: Folder Lib, LocalScript Main"), "{lines:#?}");
    assert!(has(&lines, "client print: module: Players.Player.PlayerScripts.Lib.Value"), "{lines:#?}");
    assert!(has(&lines, "client print: later: 2"), "{lines:#?}");
    assert!(!lines.iter().any(|line| line.contains("the place's script ran")), "{lines:#?}");
}

/// Each side answers RunService and Players as its own: the server has the joining player in Players and no LocalPlayer,
/// the client its LocalPlayer of the same name and UserId; PlayerAdded fires on the server for the join
#[test]
fn each_side_is_its_own_and_the_player_joins_the_server() {
    let summary = run_pair(
        "sides",
        r##"
local RunService = game:GetService("RunService")
local Players = game:GetService("Players")
return {
	Server = function(Context)
		Players.PlayerAdded:Connect(function(Player)
			print("added", Player.Name, Player.UserId, Player == Context.Player)
		end)
		print("server", Context.Side, RunService:IsServer(), RunService:IsClient(), Players.LocalPlayer, #Players:GetPlayers())
		game:GetService("Players").PlayerAdded:Wait()
		task.wait()
		print("players", #Players:GetPlayers(), Players:GetPlayers()[1].Name)
	end,
	Client = function(Context)
		print("client", Context.Side, RunService:IsServer(), RunService:IsClient(), Players.LocalPlayer.Name, Players.LocalPlayer.UserId)
		task.wait(0.1)
		print("@done")
	end,
}
"##,
        None,
        &["--player", "Tester"],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "server print: server server true false nil 0"), "{lines:?}");
    assert!(has(&lines, "server print: added Tester 1 true"), "{lines:?}");
    assert!(has(&lines, "server print: players 1 Tester"), "{lines:?}");
    assert!(has(&lines, "client print: client client false true Tester 1"), "{lines:?}");
    assert_eq!(summary["runContext"], "loopback");
}

/// Both sides of a pair refuse the fast-flag methods to a game script (lua/capabilities.rs), so a scheduler that
/// reads its frame budget through a define-under-pcall helper takes its default on each side, where the define answered
/// nil and the budget then divided by the nil the getter read
#[test]
fn each_side_refuses_the_fast_flag_methods_and_a_scheduler_takes_its_default() {
    let summary = run_pair(
        "fast-flags",
        r##"
local function IntGetter(Name, Default)
	local Ok, Problem = pcall(function()
		return game:DefineFastInt(Name, Default)
	end)
	if Ok then
		return function()
			return game:GetFastInt(Name)
		end
	end
	print("define", Problem)
	return function()
		return Default
	end
end
local function Budget(Side)
	local TargetFps = IntGetter("TestTargetFps", 50)
	print(Side, "budget", 1000 / TargetFps(), select(2, pcall(game.GetFastInt, game, "TestTargetFps")))
end
return {
	Server = function(Context)
		Budget("server")
	end,
	Client = function(Context)
		Budget("client")
		task.wait()
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    for side in ["server", "client"] {
        assert!(has(&lines, &format!("{side} print: define The current thread cannot call 'DefineFastInt' (lacking capability RobloxScript)")), "{lines:?}");
        assert!(has(&lines, &format!("{side} print: {side} budget 20 The current thread cannot call 'GetFastInt' (lacking capability LocalUser)")), "{lines:?}");
    }
}

/// A loopback run refuses edit mode and a harness of another shape; `--latency` is a loopback run's
#[test]
fn launch_refuses_what_a_loopback_run_cannot_be() {
    let words = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(run::parse(&words(&["--harness", "x.luau", "--latency", "2"]), false).unwrap_err().contains("loopback run's"));
    assert!(run::parse(&words(&["--harness", "x.luau", "--receive-buffer"]), false).unwrap_err().contains("loopback run's"));
    assert!(run::parse(&words(&["--run-context", "loopback", "--receive-buffer"]), false).unwrap().receive_buffer);
    assert!(run::parse(&words(&["--harness", "x.luau", "--run-context", "loopback", "--latency", "0"]), false).unwrap_err().contains("1 or more"));
    assert!(run::parse(&words(&["--harness", "x.luau", "--record-side", "server"]), true).is_err());
    let args: RecordArgs = run::parse(&words(&["--run-context", "loopback", "--mode", "edit"]), false).unwrap();
    assert!(run::run_only(&args, &Host::default()).unwrap_err().contains("needs --mode play"));
    let summary = run_pair("shape", "return function(Context) print('one side') end", None, &[]);
    assert_eq!(summary["status"], "error");
    assert!(summary["failure"].as_str().unwrap_or_default().contains("a loopback harness returns { Server"), "{summary}");
}

/// Check both orders against a print on the failing resumption. A later print keeps the run going past both failures.
fn check_harness_errors(name: &str, server: f64, client: f64, first: &str, second: &str) {
    let harness = format!(
        r#"local function Fail(Delay, Message)
	task.wait(Delay)
	print("before", Message)
	error(Message, 0)
end
return {{
	Server = function(Context)
		Context.HoldJoin()
		Context.Join()
		Fail({server}, "server stopped")
	end,
	Client = function()
		task.delay(0.35, print, "after")
		Fail({client}, "client stopped")
	end,
}}
"#
    );
    let summary = run_pair(name, &harness, None, &["--seconds", "0.5"]);
    assert_eq!(summary["status"], "error");
    assert_eq!(summary["errors"], 2);
    let output = summary["output"].as_array().unwrap();
    assert_eq!(output.len(), 5, "{output:?}");
    for (pair, side, time) in [(&output[..2], first, 0.05), (&output[2..4], second, 0.2)] {
        let (before, error) = (&pair[0], &pair[1]);
        assert_eq!(before["message"], format!("before {side} stopped"));
        assert_eq!(error["kind"], "error");
        assert_eq!(error["side"], side);
        assert_eq!(error["message"], format!("{side} stopped"));
        assert_eq!(error["time"], before["time"]);
        assert!((error["time"].as_f64().unwrap() - time).abs() < 1e-9);
        let trace = error["trace"].as_str().unwrap();
        assert!(trace.contains(&format!("{name}:4 ")) && trace.contains("function CallBody"), "{trace}");
    }
    assert_eq!(output[4]["message"], "after");
}

#[test]
fn harness_errors_server_first() {
    check_harness_errors("server-first", 0.05, 0.2, "server", "client");
}

#[test]
fn harness_errors_client_first() {
    check_harness_errors("client-first", 0.2, 0.05, "client", "server");
}

#[test]
fn harness_errors_exclude_a_deferred_threads_failure() {
    let harness = r#"return {
	Server = function(Context) Context.HoldJoin() Context.Join() end,
	Client = function()
		task.defer(function()
			task.wait(0.1)
			print("before worker")
			error("worker stopped", 0)
		end)
		task.wait(0.3)
		print("after worker")
	end,
}"#;
    let summary = run_pair("ordinary", harness, None, &["--seconds", "0.5"]);
    assert_eq!(summary["status"], "ok");
    assert_eq!(summary["errors"], 1);
    assert_eq!(lines(&summary), ["client print: before worker", "client error: worker stopped", "client print: after worker"]);
    let output = &summary["output"];
    assert_eq!(output[1]["time"], output[0]["time"]);
    assert!((output[1]["time"].as_f64().unwrap() - 0.1).abs() < 1e-9);
    assert!(output[1]["trace"].as_str().unwrap().contains("ordinary:7"));
}

/// A frame is the client's, then the server's in a run in Studio (the server's first with `--studio false`), with the same dt; a
/// run ends when either side prints `@done`, and both sides' lines come in one list in the order written, each with its side
#[test]
fn the_pair_steps_together_and_either_side_ends_the_run() {
    let harness = r##"
local RunService = game:GetService("RunService")
return {
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		local Frames = 0
		RunService.Heartbeat:Connect(function(Delta)
			Frames += 1
			print("server beat", Frames, string.format("%.4f", Delta))
			if Frames == 3 then
				print("@done")
			end
		end)
	end,
	Client = function(Context)
		local Frames = 0
		RunService.Heartbeat:Connect(function(Delta)
			Frames += 1
			print("client beat", Frames, string.format("%.4f", Delta))
		end)
	end,
}
"##;
    let summary = run_pair("steps", harness, None, &[]);
    let lines = lines(&summary);
    let beats: Vec<&String> = lines.iter().filter(|line| line.contains(" beat ")).collect();
    assert_eq!(
        beats,
        [
            "client print: client beat 1 0.0167",
            "server print: server beat 1 0.0167",
            "client print: client beat 2 0.0167",
            "server print: server beat 2 0.0167",
            "client print: client beat 3 0.0167",
            "server print: server beat 3 0.0167",
        ],
        "{lines:?}"
    );
    assert_eq!(summary["done"], true);
    assert_eq!(summary["frames"], 4, "frame 0 and three frames");
    let live = self::lines(&run_pair("steps-live", harness, None, &["--studio", "false"]));
    let beats: Vec<&String> = live.iter().filter(|line| line.contains(" beat ")).collect();
    assert_eq!(beats[..2], ["server print: server beat 1 0.0167", "client print: client beat 1 0.0167"], "{live:?}");
}

/// A project with a shared module in ReplicatedStorage, a secret in ServerStorage and a server script: the join copies
/// what replicates, keeps what does not, and the harness's own RInterfaceFixtures stays each side's
#[inline(never)]
fn project(name: &str) -> crate::test_temp::Temp {
    let root = scratch(name);
    for (path, text) in [
        ("ReplicatedStorage/Shared/Counter.luau", "local Count = 0 return { Bump = function() Count += 1 return Count end }"),
        ("ServerStorage/Secret.luau", "return 'secret'"),
        ("ServerScriptService/Boot.server.luau", "print('server boot')"),
        ("Workspace/Spot.model.json", "{\"className\": \"Part\", \"properties\": {\"Anchored\": true}}"),
    ] {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    root
}

/// The join: the client has a copy of the replicated containers (a project module it requires, a rename and an attribute
/// the server's harness made before the join), nothing of ServerStorage or ServerScriptService, and its own RInterfaceFixtures;
/// each side requires its own copy of a shared module
#[test]
fn the_join_copies_the_replicated_containers() {
    let root = project("join");
    let summary = run_pair(
        "join",
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function(Context)
		local Counter = require(Storage.Shared.Counter)
		print("server bumps", Counter.Bump(), Counter.Bump())
		workspace.Spot.Name = "Renamed"
		workspace.Renamed:SetAttribute("Mark", 7)
		local Folder = Instance.new("Folder")
		Folder.Name = "MadeBeforeJoin"
		Folder.Parent = Storage
	end,
	Client = function(Context)
		local Counter = require(Storage.Shared.Counter)
		print("client bumps", Counter.Bump())
		print("renamed", workspace:FindFirstChild("Renamed") ~= nil, workspace.Renamed:GetAttribute("Mark"), workspace.Renamed.Anchored)
		print("made", Storage:FindFirstChild("MadeBeforeJoin") ~= nil)
		print("server storage", #game:GetService("ServerStorage"):GetChildren(), "scripts", #game:GetService("ServerScriptService"):GetChildren())
		print("fixtures", #Storage.RInterfaceFixtures:GetChildren(), Storage.RInterfaceFixtures:GetChildren()[1].Name)
		print("@done")
	end,
}
"##,
        Some(&root),
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "server print: server bumps 1 2"), "{lines:?}");
    assert!(has(&lines, "client print: client bumps 1"), "{lines:?}");
    assert!(has(&lines, "client print: renamed true 7 true"), "{lines:?}");
    assert!(has(&lines, "client print: made true"), "{lines:?}");
    assert!(has(&lines, "client print: server storage 0 scripts 0"), "{lines:?}");
    assert!(has(&lines, "client print: fixtures 1 join"), "{lines:?}");
}

/// A host that makes its own client (r-interface's stories): the server started alone, the host's client readied, started with
/// no project and linked; `begin_server` starts the server's part of the harness, which holds the join for a few frames,
/// and the player joins once it lets it in. An error the server's harness raises at once is returned.
#[test]
fn a_host_links_its_own_client_and_the_servers_harness_holds_the_join() {
    use crate::{Emulator, Engine, Options, RunContext, loopback, mount::ProjectSpec};
    let dir = scratch("host");
    let harness = dir.join("Host.luau");
    std::fs::write(&harness, "return { Server = function(Context) Context.HoldJoin() print('server holds') task.wait(0.05) Context.Join() print('server lets in') end }").unwrap();
    let failing = dir.join("Failing.luau");
    std::fs::write(&failing, "return { Server = function(Context) error('the server harness failed') end }").unwrap();
    let options = Options { mode: "play".into(), run_context: RunContext::Loopback, ..Options::default() };
    let pair = |harness: &Path| {
        let server = loopback::start_server(&Engine::new, &options, &ProjectSpec::default(), &|_| {}).unwrap();
        let seed = server.engine.state.borrow().sched.random_seed;
        let engine = Engine::new(loopback::side_options(&options, loopback::Side::Client)).unwrap();
        loopback::ready_client(&engine);
        assert_eq!(engine.state.borrow().sched.random_seed, seed + 1.0, "the client's own sequence");
        let client = Emulator::start(engine, &ProjectSpec::default()).unwrap();
        loopback::link(server, &client.lua, &client.engine, loopback::Spec::default()).unwrap();
        let begun = run::begin_server(&client.lua, &client.engine, Some(harness), 1.0 / 60.0, 600);
        (client, begun)
    };
    let (client, begun) = pair(&harness);
    begun.unwrap();
    let bridge = client.engine.loopback().unwrap().bridge.clone();
    assert!(bridge.joined.get(), "the player joined");
    assert!(bridge.joined_at.get() >= 3, "the server stepped alone until it let the player in (joined at {})", bridge.joined_at.get());
    let printed: Vec<String> = client.engine.state.borrow().output.entries.iter().map(|entry| entry.message.clone()).collect();
    assert!(printed.iter().any(|line| line == "server holds") && printed.iter().any(|line| line == "server lets in"), "{printed:?}");
    let (_failed, begun) = pair(&failing);
    assert!(begun.is_err_and(|message| message.contains("the server harness failed")));
}

/// A client of `options` linked to its server of `spec`'s project, the server on a thread of its own (`threaded`) or on this one
fn linked(threaded: bool, options: &crate::Options, spec: &crate::mount::ProjectSpec) -> crate::Emulator {
    use crate::{Emulator, Engine, loopback, mount::ProjectSpec};
    let engine = Engine::new(loopback::side_options(options, loopback::Side::Client)).unwrap();
    loopback::ready_client(&engine);
    if threaded {
        let server = loopback::start_threaded(loopback::ThreadedServer { new_engine: std::sync::Arc::new(Engine::new), setup: Box::new(|_| {}) }, options, spec).unwrap();
        let client = Emulator::start(engine, &ProjectSpec::default()).unwrap();
        loopback::link_threaded(server, &client.lua, &client.engine, loopback::Spec::default()).unwrap();
        client
    } else {
        let server = loopback::start_server(&Engine::new, options, spec, &|_| {}).unwrap();
        let client = Emulator::start(engine, &ProjectSpec::default()).unwrap();
        loopback::link(server, &client.lua, &client.engine, loopback::Spec::default()).unwrap();
        client
    }
}

/// A host that drops the server's harness entry leaves none of it on a server's own thread, as none is left on the host's: the
/// entry's values kept there for the run moved where that server's collector stepped. A session keeps it until it finishes.
#[test]
fn a_dropped_server_entry_leaves_its_servers_thread() {
    use crate::{Options, RunContext, mount::ProjectSpec};
    let dir = scratch("entry");
    let harness = dir.join("Entry.luau");
    std::fs::write(&harness, "return { Server = function(Context) print('server entry') end, Client = function() end }").unwrap();
    let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2")), ("R_ENGINE_LOOPBACK_THREADS", Some("1"))]).unwrap();
    let _here = crate::env_track::enter(Some(job));
    let options = Options { mode: "play".into(), run_context: RunContext::Loopback, ..Options::default() };
    let pair = || {
        let client = linked(true, &options, &ProjectSpec::default());
        assert!(client.engine.server_threaded());
        client
    };
    let client = pair();
    run::begin_server(&client.lua, &client.engine, Some(&harness), 1.0 / 60.0, 600).unwrap();
    assert!(!run::server_entry_kept(&client.engine), "begin_server's host keeps no entry");
    let client = pair();
    let calls = run::begin_session(&client.lua, &client.engine, Some(&harness), 1.0 / 60.0, 600).unwrap();
    assert!(run::server_entry_kept(&client.engine), "the session holds its entry");
    assert_eq!(calls.finish().unwrap(), None);
    assert!(!run::server_entry_kept(&client.engine), "the session finished");
}

/// A client counts the looks at its server that its own step waited for (Engine::take_server_waits: the frames a server on a thread of
/// its own gains nothing in), and none of a host's between frames
#[test]
fn a_client_counts_the_looks_its_step_waited_for() {
    use crate::{Options, RunContext, mount::ProjectSpec};
    use crate::luau::prelude::*;
    let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2")), ("R_ENGINE_LOOPBACK_THREADS", Some("1"))]).unwrap();
    let _here = crate::env_track::enter(Some(job));
    let options = Options { mode: "play".into(), run_context: RunContext::Loopback, ..Options::default() };
    let client = linked(true, &options, &ProjectSpec::default());
    run::begin_server(&client.lua, &client.engine, None, 1.0 / 60.0, 600).unwrap();
    let script = {
        let mut state = client.engine.state.borrow_mut();
        let class = client.engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &client.engine.reflection, class, "Looks")
    };
    let env = crate::lua::modules::environment(&client.lua, &client.engine, script).unwrap();
    let looking = std::rc::Rc::downgrade(&client.engine);
    let look = client.lua.create_scalar(c"", move |_, _| Ok(looking.upgrade().and_then(|engine| engine.with_server(|_, server| server.state.borrow().sched.frame)))).unwrap();
    env.put("Look", look).unwrap();
    let source = "local Frame = 0 game:GetService('RunService').Heartbeat:Connect(function() Frame += 1 if Frame == 3 then Look() Look() end end)";
    let function = client.lua.load_in("=Looks", source, &env).unwrap();
    crate::lua::globals::call(&client.lua, &client.engine, function, LuaMultiValue::new()).unwrap();
    client.engine.take_server_waits();
    let mut waits = Vec::new();
    for _ in 0..5 {
        crate::scheduler::step(&client.lua, &client.engine, Some(1.0 / 60.0)).unwrap();
        assert!(client.engine.with_server(|_, _| ()).is_some(), "a host's look between frames");
        waits.push(client.engine.take_server_waits());
    }
    assert_eq!(waits, [0, 0, 2, 0, 0]);
}

/// A capture of a pair whose server steps on a thread of its own holds the server's work, named as the server's, and the client's wait
/// for it: the times a host reads (Engine::take_server_times), the server's buckets and counts beside the client's, the MicroProfiler's
/// lanes, and the server's own Luau profile, whose stacks do not carry the time its thread stood idle.
#[test]
fn a_capture_holds_the_work_of_a_server_on_its_own_thread() {
    use crate::{Options, RunContext, luau_profile, microprofile, mount::ProjectSpec, profile};
    use crate::luau::prelude::*;
    let dir = scratch("captured");
    let harness = dir.join("Busy.luau");
    let source = r#"
return {
	Server = function()
		local function Busy() shared.Work() local n = 0 for i = 1, 2000 do n += i end return n end
		game:GetService("RunService").Heartbeat:Connect(function() Busy() end)
	end,
}
"#;
    std::fs::write(&harness, source).unwrap();
    let wait_for_ticks = |ticks: u64| {
        let before = luau_profile::ticks();
        crate::test_wait::until("the host-time ticker's ticks", || luau_profile::ticks().saturating_sub(before) >= ticks);
    };
    let options = Options { mode: "play".into(), run_context: RunContext::Loopback, ..Options::default() };
    for threaded in [false, true] {
        let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2")), ("R_ENGINE_LOOPBACK_THREADS", threaded.then_some("1"))]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let client = linked(threaded, &options, &ProjectSpec::default());
        let worked = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let counted = worked.clone();
        client.engine.with_server(move |lua, server| {
            let work = lua.create_action(c"", move |_, _| {
                counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                std::thread::sleep(std::time::Duration::from_millis(5));
                Ok(())
            });
            let globals = server.lua.borrow().shared.clone().expect("shared globals");
            globals.read::<LuaTable>("shared").expect("shared").put("Work", work.unwrap()).unwrap();
        });
        run::begin_server(&client.lua, &client.engine, Some(&harness), 1.0 / 60.0, 600).unwrap();
        for _ in 0..3 {
            crate::scheduler::step(&client.lua, &client.engine, Some(1.0 / 60.0)).unwrap();
        }
        client.engine.take_server_times();
        let before = worked.load(std::sync::atomic::Ordering::Relaxed);
        let recording = microprofile::recording();
        let from = microprofile::now();
        profile::begin(Box::new(|| 0.0), None);
        crate::scheduler::step(&client.lua, &client.engine, Some(1.0 / 60.0)).unwrap();
        let own = profile::finish().unwrap();
        assert_eq!(worked.load(std::sync::atomic::Ordering::Relaxed), before + 1, "the server's handler ran in the frame");
        let lanes = microprofile::window(from, microprofile::now());
        drop(recording);
        let sum = |report: &profile::Report| report.parts.iter().map(|(_, seconds)| seconds).sum::<f64>();
        let times = client.engine.take_server_times();
        assert!(times.step >= 0.005, "the server's step took {} s", times.step);
        assert_eq!(client.engine.take_server_times().step, 0.0, "taken once");
        let lane_of = |scope: &str| -> Vec<String> { lanes.iter().filter(|lane| lane.events.iter().any(|event| event.name == scope)).map(|lane| lane.name.clone()).collect() };
        // (the recorder is the process's: tests beside this one have lanes in it too)
        let here = std::thread::current().name().unwrap().to_string();
        let stepped_on = if threaded { "loopback server" } else { &here };
        assert!(lane_of("Server step").iter().any(|lane| lane == stepped_on), "{:?}", lane_of("Server step"));
        if !threaded {
            assert_eq!((times.wait, times.detail.is_none(), own.part("serverWait")), (0.0, true, None), "the client's thread steps the server: its parts are the client's");
            assert!(sum(&own) >= 0.005, "{:?}", own.parts);
            // the client's Luau profile has the server's stacks in it, named as the server's, and what passes between frames is neither's
            let path = dir.join("both.folded");
            assert!(luau_profile::begin_time_at(path.clone(), false, false));
            let guard = luau_profile::ProfileGuard;
            luau_profile::install(&client.lua);
            client.engine.with_server(|lua, _| luau_profile::install_server(lua));
            for _ in 0..3 {
                wait_for_ticks(1000);
                crate::scheduler::step(&client.lua, &client.engine, Some(1.0 / 60.0)).unwrap();
            }
            drop(guard);
            let text = std::fs::read_to_string(&path).expect("the pair's profile");
            let of = |part: &str| -> u64 { text.lines().filter(|line| line.contains(part)).map(|line| line.rsplit_once(' ').unwrap().1.parse::<u64>().unwrap()).sum() };
            assert!((5..1000).contains(&of(";(loopback server);")) && of("Busy") > 0, "{text}");
            assert!(text.lines().filter(|line| line.contains("Busy")).all(|line| line.contains(";(loopback server);")), "{text}");
            assert!(of("outside the pair's steps") >= 2000, "{text}");
            continue;
        }
        assert!(times.wait > 0.0 && own.part("serverWait").is_some_and(|wait| wait > 0.0), "the client's wait: {} s, {:?}", times.wait, own.parts);
        assert!(lane_of("serverWait").contains(&here) && !lane_of("Server step").contains(&here), "the client's wait in its lane, and no step of the server's");
        let detail = times.detail.expect("the server's parts");
        assert!(sum(&detail) >= 0.005, "{:?}", detail.parts);
        // the server's Luau profile, on its thread, in the client's phase: a frame's handler, then a long time with nothing to do before the next
        assert!(luau_profile::begin_time_at(dir.join("client.folded"), false, false));
        let guard = luau_profile::ProfileGuard;
        luau_profile::mark_frames();
        let path = dir.join("server.folded");
        let at = path.clone();
        client.engine.with_server(move |lua, _| {
            assert!(luau_profile::begin_time_unclaimed(at));
            luau_profile::install(lua);
        });
        for _ in 0..3 {
            wait_for_ticks(1000);
            crate::scheduler::step(&client.lua, &client.engine, Some(1.0 / 60.0)).unwrap();
        }
        client.engine.with_server(|_, _| drop(luau_profile::ProfileGuard));
        let text = std::fs::read_to_string(&path).expect("the server's profile");
        drop(guard);
        let busy: u64 = text.lines().filter(|line| line.starts_with("frames;") && line.contains("Busy")).map(|line| line.rsplit_once(' ').unwrap().1.parse::<u64>().unwrap()).sum();
        assert!((5..1000).contains(&busy), "the server's handler carries {busy} ms of 15 ms\n{text}");
    }
}

/// What a recorder hands a renderer of a client is the same whether its server is on the client's thread or its own: the server's
/// Lighting among it (its values, its Sky, Atmosphere and effects), which the recorder asks the server for. The client's own Lighting
/// is right either way, so a look at the client alone does not tell: with the server on its thread the recorder found none, left the
/// Lighting out, and the owner's lobby was drawn without its haze, in other colours and shadows.
#[test]
fn a_recorder_hands_on_the_lighting_of_a_server_on_its_own_thread() {
    use crate::{Options, RunContext, mount::ProjectSpec, record::{Recorder, StreamOptions}};
    let dir = scratch("lighting");
    let harness = dir.join("Lighting.luau");
    let source = r##"
return {
	Server = function()
		local Lighting = game:GetService("Lighting")
		Lighting.Ambient = Color3.fromRGB(90, 40, 120)
		Lighting.ClockTime = 7.5
		Lighting.GeographicLatitude = 33
		local Air = Instance.new("Atmosphere") Air.Density = 0.45 Air.Haze = 2 Air.Parent = Lighting
		local Sky = Instance.new("Sky") Sky.SkyboxBk = "rbxassetid://6444884337" Sky.Parent = Lighting
		local Tint = Instance.new("ColorCorrectionEffect") Tint.TintColor = Color3.new(1, 0.8, 0.9) Tint.Parent = Lighting
		local Part = Instance.new("Part") Part.Anchored = true Part.Parent = workspace
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		Lighting.ClockTime = 9
		Air.Density = 0.2
	end,
}
"##;
    std::fs::write(&harness, source).unwrap();
    let options = Options { mode: "play".into(), run_context: RunContext::Loopback, ..Options::default() };
    let handed = |threaded: bool| -> (Vec<String>, Vec<[Option<u64>; 2]>) {
        let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2")), ("R_ENGINE_LOOPBACK_THREADS", threaded.then_some("1"))]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let client = linked(threaded, &options, &ProjectSpec::default());
        assert_eq!(client.engine.server_threaded(), threaded);
        run::begin_server(&client.lua, &client.engine, Some(&harness), 1.0 / 60.0, 600).unwrap();
        let recorder = Recorder::install(&client.engine, 60.0);
        recorder.stream_with(StreamOptions { skip_screen_gui: false });
        recorder.hash_takes();
        assert_eq!(recorder.light_hash(), None, "nothing handed on yet");
        let mut hashes = Vec::new();
        let takes = (0..20u32)
            .map(|frame| {
                if frame > 0 {
                    crate::scheduler::step(&client.lua, &client.engine, Some(1.0 / 60.0)).unwrap();
                }
                recorder.sample(&client.engine, frame);
                let take = format!("{:?}", recorder.take_typed().expect("a typed take"));
                hashes.push([recorder.light_hash(), recorder.takes_hash()]);
                // (rbx-dom names each file root with a random referent)
                take.split("Ref(Some(").map(|part| part.trim_start_matches(|c: char| c.is_ascii_digit())).collect::<String>()
            })
            .collect();
        (takes, hashes)
    };
    let ((one, hashes), (own, own_hashes)) = (handed(false), handed(true));
    for part in ["Atmosphere", "Sky", "ColorCorrectionEffect", "GeographicLatitude"] {
        assert!(one[0].contains(part), "{part}: {}", one[0]);
        assert!(own[0].contains(part), "{part} of a server on its own thread: {}", own[0]);
    }
    for (frame, (one, own)) in one.iter().zip(&own).enumerate() {
        assert_eq!(one, own, "what frame {frame} hands on");
    }
    // (and by the hashes a replay is checked by: the light's moves when the server's Lighting does, and only then)
    assert_eq!(hashes, own_hashes);
    let lights: std::collections::BTreeSet<_> = hashes.iter().map(|[light, _]| light.expect("a light")).collect();
    assert_eq!(lights.len(), 2, "the Lighting the server starts with and the one it changes to: {hashes:x?}");
    let all: std::collections::BTreeSet<_> = hashes.iter().map(|[_, all]| all.expect("a running hash")).collect();
    assert_eq!(all.len(), hashes.len(), "every take moves the running hash");
}

/// A server stepped at its own rate (step_sides) stands in the client's frames between its own, and steps its own duration
#[test]
fn a_server_at_its_own_rate_stands_between_its_frames() {
    use crate::{Engine, Options, RunContext, loopback, mount::ProjectSpec};
    let dir = scratch("sides");
    let harness = dir.join("Sides.luau");
    std::fs::write(&harness, "return { Server = function(Context) end }").unwrap();
    let options = Options { mode: "play".into(), run_context: RunContext::Loopback, ..Options::default() };
    let client = linked(false, &options, &ProjectSpec::default());
    run::begin_server(&client.lua, &client.engine, Some(&harness), 1.0 / 60.0, 600).unwrap();
    let (_, server) = client.engine.peer_server().unwrap();
    let clock = |engine: &Engine| {
        let state = engine.state.borrow();
        (state.sched.frame, state.sched.now)
    };
    let (server_frame, server_now) = clock(&server);
    let (client_frame, client_now) = clock(&client.engine);
    for _ in 0..3 {
        loopback::step_sides(&client.lua, &client.engine, None, 0.004).unwrap();
    }
    assert_eq!(clock(&server), (server_frame, server_now), "the server stood");
    let (frame, now) = clock(&client.engine);
    assert_eq!(frame, client_frame + 3);
    assert!((now - client_now - 0.012).abs() < 1e-9, "the client stepped its own frames ({now} from {client_now})");
    loopback::step_sides(&client.lua, &client.engine, Some(1.0 / 60.0), 0.004).unwrap();
    let (frame, now) = clock(&server);
    assert_eq!(frame, server_frame + 1);
    assert!((now - server_now - 1.0 / 60.0).abs() < 1e-9, "the server stepped its own frame ({now} from {server_now})");
    assert_eq!(clock(&client.engine).0, client_frame + 4);
}

/// A module both sides require is compiled once in the run: the second side loads the bytecode the first one's compile
/// made (each side still runs its own copy of it)
#[test]
fn a_shared_module_compiles_once() {
    let root = project("compile");
    let dir = scratch("compile-run");
    let harness = dir.join("Compile.luau");
    std::fs::write(&harness, "local Storage = game:GetService('ReplicatedStorage') return { Server = function() print('server', require(Storage.Shared.Counter).Bump()) end, Client = function() print('client', require(Storage.Shared.Counter).Bump()) print('@done') end }").unwrap();
    let words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.to_string_lossy(), "--seconds", "1", "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
    let args = run::parse(&words, false).unwrap();
    let (done, emulator) = run::execute(&args, &Host::default(), false).unwrap();
    let lines = lines(&done.summary);
    assert!(has(&lines, "server print: server 1") && has(&lines, "client print: client 1"), "{lines:?}");
    let (_, server) = emulator.engine.peer_server().unwrap();
    assert_eq!(emulator.engine.modules.borrow().text_compiles, 0, "the client compiled a module's text");
    assert_eq!(server.modules.borrow().text_compiles, 0, "the server's require loaded the process's bytecode too");
    drop(server);
    drop(emulator);
}

/// A project whose place has a Studio hierarchy snapshot: Studio-only placeholders below ReplicatedStorage and the Workspace
/// (a Folder of remotes, an asset, a map), and one module on disk. Returns the root to mount.
#[inline(never)]
pub(crate) fn studio_project(name: &str) -> (crate::test_temp::Temp, PathBuf) {
    let dir = scratch(name);
    let root = dir.join("place");
    std::fs::create_dir_all(root.join("ReplicatedStorage")).unwrap();
    std::fs::write(root.join("ReplicatedStorage/Note.luau"), "return 'note'").unwrap();
    std::fs::create_dir_all(dir.join(crate::project::SNAPSHOTS_DIR)).unwrap();
    std::fs::write(dir.join(crate::project::PLACES_FILE), r#"{"environments":[{"name":"Lobby","projectFile":"place/default.project.json"}]}"#).unwrap();
    let node = |name: &str, class: &str, parent: i64| format!(r#"{{"name":"{name}","className":"{class}","parent":{parent}}}"#);
    let nodes = [
        node("game", "DataModel", -1),
        node("ReplicatedStorage", "ReplicatedStorage", 0),
        node("Workspace", "Workspace", 0),
        node("Remotes", "Folder", 1),
        node("Ping", "RemoteEvent", 3),
        node("Assets", "Folder", 1),
        node("Sword", "Model", 5),
        node("Handle", "Part", 6),
        node("Map", "Model", 2),
        node("Door", "Part", 8),
        node("Lamp", "Part", 8),
        node("Bulb", "Part", 10),
        node("Props", "Folder", 1),
        node("Crate", "Part", 12),
        node("Lid", "Part", 13),
        node("Kart", "VehicleSeat", 12),
    ];
    std::fs::write(dir.join(crate::project::SNAPSHOTS_DIR).join("Lobby.json"), format!(r#"{{"nodes":[{}]}}"#, nodes.join(","))).unwrap();
    (dir, root)
}

/// [`studio_project`] with a Sound, Assets.Chime (named Plain so repo place-content for Lobby does not override SoundService)
fn chime_project(name: &str) -> (crate::test_temp::Temp, PathBuf) {
    let (project, root) = studio_project(name);
    std::fs::write(project.join(crate::project::PLACES_FILE), r#"{"environments":[{"name":"Plain","projectFile":"place/default.project.json"}]}"#).unwrap();
    let old = project.join(crate::project::SNAPSHOTS_DIR).join("Lobby.json");
    let snapshot = project.join(crate::project::SNAPSHOTS_DIR).join("Plain.json");
    let nodes = std::fs::read_to_string(&old).unwrap();
    std::fs::remove_file(&old).unwrap();
    std::fs::write(&snapshot, nodes.replace("]}", r#",{"name":"Chime","className":"Sound","parent":5}]}"#)).unwrap();
    (project, root)
}

/// What a client did to a Sound arrives though its copy is gone by then: destroyed and collected on the way.
#[test]
fn a_sound_a_client_plays_and_lets_go_plays_on_its_server() {
    use crate::{Emulator, Engine, Options, RunContext, loopback, mount::ProjectSpec, test_script};
    let options = Options { mode: "play".into(), run_context: RunContext::Loopback, ..Options::default() };
    let engine = Engine::new(loopback::side_options(&options, loopback::Side::Client)).unwrap();
    loopback::ready_client(&engine);
    let server = loopback::start_server(&Engine::new, &options, &ProjectSpec::default(), &|_| {}).unwrap();
    let client = Emulator::start(engine, &ProjectSpec::default()).unwrap();
    loopback::link(server, &client.lua, &client.engine, loopback::Spec { latency: 3, ..loopback::Spec::default() }).unwrap();
    run::begin_server(&client.lua, &client.engine, None, 1.0 / 60.0, 600).unwrap();
    let on_server = |source: &'static str| client.engine.with_server(move |lua, server| drop(test_script::begin(lua, server, source, test_script::environment(lua, server)))).unwrap();
    let on_client = |source: &str| drop(test_script::begin(&client.lua, &client.engine, source, test_script::environment(&client.lua, &client.engine)));
    let step = |frames: u32| (0..frames).for_each(|_| loopback::step_sides(&client.lua, &client.engine, Some(1.0 / 60.0), 1.0 / 60.0).unwrap());
    on_server("Instance.new('Sound', workspace).Name = 'Bell'");
    step(8);
    on_client("do local Bell = workspace.Bell Bell:Play() Bell:Destroy() end");
    client.lua.gc_collect().unwrap();
    client.lua.gc_collect().unwrap();
    crate::lua::raw::collect(&client.lua, &client.engine).unwrap();
    let class = client.engine.reflection.class_id("Sound").unwrap();
    assert_eq!(client.engine.state.borrow_mut().dom.count_of_class(class), 0, "the copy is collected");
    step(8);
    on_server("workspace:SetAttribute('Playing', workspace.Bell.Playing)");
    step(8);
    on_client("assert(workspace:GetAttribute('Playing') == true, 'the one on the server does not play')");
}

/// What a client did in an earlier frame than the one it kicks itself in still arrives, on the way as its connection closes.
#[test]
fn a_sound_a_client_plays_before_its_kick_plays_on_its_server() {
    let summary = run_pair(
        "sound-kick",
        r##"
return {
	Server = function(Context)
		local Bell = Instance.new("Sound")
		Bell.Name = "Bell"
		Bell.Parent = workspace
		task.wait(1.5)
		print("plays", Bell.Playing, #game:GetService("Players"):GetPlayers())
	end,
	Client = function(Context)
		local Bell = workspace:WaitForChild("Bell")
		Bell:Play()
		task.wait()
		game:GetService("Players").LocalPlayer:Kick("bye")
	end,
}
"##,
        None,
        &["--latency", "3"],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "server print: plays true 0"), "{lines:?}");
}

/// A Studio-only Sound that only a client has looked at, played there: the server makes its own for it, and another client that looks
/// at it then finds it playing. With one client the server pairs the two as the message comes, with two the client does as it goes.
#[test]
fn a_studio_only_sound_a_client_plays_plays_on_the_server() {
    let (_project, root) = chime_project("studio-sound");
    let dir = scratch("studio-sound-run");
    let harness = dir.join("Studio.luau");
    std::fs::write(
        &harness,
        r##"
local Storage, Players = game:GetService("ReplicatedStorage"), game:GetService("Players")
return {
	Server = function(Context)
		task.wait(1)
		local Chime = Storage.Assets.Chime
		print("server's", Chime.Playing, Chime.TimePosition)
	end,
	Client = function(Context)
		if Players.LocalPlayer.UserId == 41 then
			local Chime = Storage.Assets.Chime
			Chime:Play()
			Chime.TimePosition = 3
		else
			task.wait(1.2)
			local Chime = Storage.Assets.Chime
			print("other's", Chime.Playing, Chime.TimePosition)
		end
	end,
}
"##,
    )
    .unwrap();
    for profile in [r#"[{"identity":{"userId":41}}]"#, r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#] {
        let words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.to_string_lossy(), "--seconds", "2", "--run-context", "loopback", "--client-profile", profile].iter().map(|s| s.to_string()).collect();
        let args = run::parse(&words, false).unwrap();
        let (done, _) = run::execute(&args, &Host::default(), false).unwrap();
        let lines = lines(&done.summary);
        assert!(lines.iter().any(|line| line.ends_with("server's true 3")), "{profile}: {lines:?}");
        assert!(!profile.contains("93") || lines.iter().any(|line| line.ends_with("other's true 3")), "{profile}: {lines:?}");
    }
}

/// One that a client plays while the server has its folder out: the folder comes back with the client's copies, not with new ones beside them.
#[test]
fn a_studio_only_sound_played_while_its_folder_is_away_stays_one() {
    let (_project, root) = chime_project("studio-sound-away");
    let dir = scratch("studio-sound-away-run");
    let harness = dir.join("Studio.luau");
    std::fs::write(
        &harness,
        r##"
local Storage, Players = game:GetService("ReplicatedStorage"), game:GetService("Players")
return {
	Server = function(Context)
		task.wait(1)
		local Assets = Storage.Assets
		Assets.Parent = nil
		task.wait(0.5)
		Assets.Parent = Storage
		task.wait(0.2)
		print("server's", Assets.Chime.Playing)
	end,
	Client = function(Context)
		local Assets = Storage.Assets
		local Chime = Assets.Chime
		task.wait(1.2)
		if Players.LocalPlayer.UserId == 41 then
			Chime:Play()
		end
		task.wait(0.8)
		print(Players.LocalPlayer.UserId, #Assets:GetChildren(), Assets.Chime == Chime)
	end,
}
"##,
    )
    .unwrap();
    for profile in [r#"[{"identity":{"userId":41}}]"#, r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#] {
        let words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.to_string_lossy(), "--seconds", "3", "--run-context", "loopback", "--client-profile", profile].iter().map(|s| s.to_string()).collect();
        let args = run::parse(&words, false).unwrap();
        let (done, _) = run::execute(&args, &Host::default(), false).unwrap();
        let lines = lines(&done.summary);
        for wanted in ["server's false", "41 2 true", "93 2 true"].iter().filter(|wanted| !wanted.starts_with("93") || profile.contains("93")) {
            assert!(lines.iter().any(|line| line.ends_with(wanted)), "{profile}, no {wanted}: {lines:?}");
        }
    }
}

/// The place's Studio-only instances stay lazy at the join: the client makes those its scripts look at itself, as a plain
/// client run does, and the server's own (made after the join, when its scripts look) pair with the client's when a
/// message names them: a remote both sides found, a part the server passes and writes, a part the client passes back
/// that the server had not made. The server never makes what only the client looked at.
#[test]
fn studio_only_instances_stay_lazy_and_pair_as_they_are_named() {
    let (_project, root) = studio_project("studio");
    let dir = scratch("studio-run");
    let harness = dir.join("Studio.luau");
    std::fs::write(
        &harness,
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function(Context)
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		local Ping = Storage.Remotes.Ping
		Ping.OnServerEvent:Connect(function(Player, Part, Same)
			print("server got", Part and Part:GetFullName(), Part == Storage.Props.Crate.Lid, Same == Ping)
		end)
		local Crate = Storage.Props.Crate
		Crate.Transparency = 0.5
		Crate:SetAttribute("Open", true)
		Ping:FireAllClients(Crate, Ping)
	end,
	Client = function(Context)
		local Map = workspace:WaitForChild("Map")
		local Names = {}
		for _, Part in Map:GetDescendants() do
			table.insert(Names, Part.Name)
		end
		table.sort(Names)
		print("client map", table.concat(Names, " "))
		local Sword = Storage.Assets.Sword
		print("client sword", Sword.Handle.ClassName)
		local Ping = Storage.Remotes.Ping
		Ping.OnClientEvent:Connect(function(Crate, Same)
			task.wait()
			print("client got", Crate == Storage.Props.Crate, Crate.Transparency, Crate:GetAttribute("Open"), Same == Ping)
			Ping:FireServer(Crate.Lid, Ping)
		end)
	end,
}
"##,
    )
    .unwrap();
    let words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.to_string_lossy(), "--seconds", "1", "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
    let args = run::parse(&words, false).unwrap();
    let (done, emulator) = run::execute(&args, &Host::default(), false).unwrap();
    let lines = lines(&done.summary);
    assert!(has(&lines, "client print: client map Bulb Door Lamp"), "{lines:?}");
    assert!(has(&lines, "client print: client sword Part"), "{lines:?}");
    assert!(has(&lines, "client print: client got true 0.5 true true"), "{lines:?}");
    assert!(has(&lines, "server print: server got ReplicatedStorage.Props.Crate.Lid true true"), "{lines:?}");
    // the server never made the asset only the client looked at; both sides made Studio-only instances after the join
    let (_, server) = emulator.engine.peer_server().unwrap();
    assert!(server.loopback().unwrap().lazy.borrow().made() >= 3, "the server made its remote, the crate and its lid after the join");
    assert!(emulator.engine.loopback().unwrap().lazy.borrow().made() >= 5, "the client made its own");
    {
        let state = server.state.borrow();
        let storage = crate::services::find_service(&server, server.world().game, "ReplicatedStorage").unwrap();
        let sword = state.dom.find_child(storage, b"Assets").and_then(|assets| state.dom.find_child(assets, b"Sword"));
        assert!(sword.is_none_or(|sword| state.dom.find_child(sword, b"Handle").is_none()), "the server made the client's asset");
    }
    drop(server);
    drop(emulator);
}

/// A client's first write to an input of a VehicleSeat of the place's Studio hierarchy reaches the server though no message ever named
/// the seat, which the client alone has looked at, in a pair whose sides step at once too; one the client made itself has no
/// counterpart and drives nothing
#[test]
fn a_clients_first_write_drives_a_studio_only_seat_nothing_named_before() {
    let (_project, root) = studio_project("studio-seat");
    let dir = scratch("studio-seat-run");
    let harness = dir.join("Seat.luau");
    std::fs::write(
        &harness,
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function()
		task.wait(0.7)
		local Kart = Storage.Props.Kart
		print("server reads", Kart.ThrottleFloat, Kart.Throttle, Kart.SteerFloat)
		Kart.ThrottleFloat = -1
	end,
	Client = function()
		task.wait(0.2)
		local Kart = Storage.Props.Kart
		local Own = Instance.new("VehicleSeat")
		Own.Parent = Storage
		Own.ThrottleFloat, Kart.ThrottleFloat = 1, 0.5
		task.wait(0.7)
		print("client reads", Kart.ThrottleFloat, Kart.Throttle, Own.ThrottleFloat)
	end,
}
"##,
    )
    .unwrap();
    let words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.to_string_lossy(), "--seconds", "1.2", "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
    for ahead in [None, Some("2")] {
        let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", ahead)]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let (done, emulator) = run::execute(&run::parse(&words, false).unwrap(), &Host::default(), false).unwrap();
        assert_eq!(emulator.engine.loopback().unwrap().bridge.ahead(), ahead.is_some());
        let lines = lines(&done.summary);
        assert!(has(&lines, "server print: server reads 0.5 1 0"), "{ahead:?}: {lines:?}");
        assert!(has(&lines, "client print: client reads -1 -1 1"), "{ahead:?}: {lines:?}");
    }
}

/// A VehicleSeat of the place's Studio hierarchy that no message named goes by where the client had it as its folder, or one around that, left the
/// server's containers, as any other: it drives nothing until that is back, whether a side had looked at it before or not.
#[test]
fn a_studio_only_seat_nothing_named_drives_nothing_while_its_folder_is_away() {
    let (project, root) = studio_project("studio-seat-away");
    // (a seat in a folder of a folder too)
    let snapshot = project.join(crate::project::SNAPSHOTS_DIR).join("Lobby.json");
    let more = r#",{"name":"Rack","className":"Folder","parent":1},{"name":"Shelf","className":"Folder","parent":16},{"name":"Cart","className":"VehicleSeat","parent":17}]}"#;
    let nodes = std::fs::read_to_string(&snapshot).unwrap();
    std::fs::write(&snapshot, nodes.strip_suffix("]}").unwrap().to_string() + more).unwrap();
    let dir = scratch("studio-seat-away-run");
    let script = r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function()
		local Props, Rack = Storage.Props, Storage.Rack
		if SERVER then assert(Props.Kart and Rack.Shelf.Cart) end
		task.wait(0.5)
		Props.Parent, Rack.Parent = game:GetService("ServerStorage"), game:GetService("ServerStorage")
		task.wait(0.3)
		Props.Parent, Rack.Parent = Storage, Storage
		local Kart, Cart = Props.Kart, Rack.Shelf.Cart
		print("back", Kart.ThrottleFloat, Cart.ThrottleFloat)
		task.wait(0.4)
		print("again", Kart.ThrottleFloat, Cart.ThrottleFloat)
	end,
	Client = function()
		task.wait(0.2)
		local Props, Rack = Storage.Props, Storage.Rack
		if LOOKED then assert(Props.Kart and Rack.Shelf.Cart) end
		Rack.AncestryChanged:Once(function() Props.Kart.ThrottleFloat, Rack.Shelf.Cart.ThrottleFloat = 0.75, 0.75 end)
		task.wait(0.8)
		print("client back", Props.Kart.ThrottleFloat, Rack.Shelf.Cart.ThrottleFloat)
		Props.Kart.ThrottleFloat, Rack.Shelf.Cart.ThrottleFloat = 0.25, 0.25
	end,
}
"##;
    for case in 0..8 {
        let ahead = (case & 4 != 0).then_some("2");
        let looks = [("SERVER", 1), ("LOOKED", 2)].map(|(name, bit)| (name, case & bit != 0));
        let harness = dir.join(format!("Away{case}.luau"));
        std::fs::write(&harness, looks.iter().fold(script.to_string(), |script, (name, on)| script.replace(name, &on.to_string()))).unwrap();
        let words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.to_string_lossy(), "--seconds", "1.5", "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
        let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", ahead)]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let (done, emulator) = run::execute(&run::parse(&words, false).unwrap(), &Host::default(), false).unwrap();
        assert_eq!(emulator.engine.loopback().unwrap().bridge.ahead(), ahead.is_some());
        let lines = lines(&done.summary);
        for wanted in ["server print: back 0 0", "client print: client back 0 0", "server print: again 0.25 0.25"] {
            assert!(has(&lines, wanted), "{looks:?}, ahead {ahead:?}, no {wanted}: {lines:?}");
        }
    }
}

/// The removal of a folder of the place's Studio hierarchy is heard by the client with the folder out already: what it writes there to a VehicleSeat
/// of it that no message named doesn't count, whether it takes the seat out of its copy of the folder before that or after, or an inner folder with
/// the seat, looks at the seat there for the first time or not, and the folder is back by the time the write could arrive or not. The seat that
/// is back has the server's inputs on the client too, and drives again, also if no script of the server ever looked at it. Neither side makes more
/// of the hierarchy than its scripts look at.
#[test]
fn a_studio_only_seat_the_client_takes_out_as_its_folder_leaves_drives_nothing_until_it_is_back() {
    let (project, root) = studio_project("studio-seat-taken");
    let snapshot = project.join(crate::project::SNAPSHOTS_DIR).join("Lobby.json");
    let more = r#",{"name":"Short","className":"Folder","parent":1},{"name":"First","className":"VehicleSeat","parent":16},{"name":"Second","className":"VehicleSeat","parent":16},{"name":"Long","className":"Folder","parent":1},{"name":"Inner","className":"Folder","parent":19},{"name":"First","className":"VehicleSeat","parent":20},{"name":"Second","className":"VehicleSeat","parent":20},{"name":"Whole","className":"Folder","parent":1},{"name":"Inner","className":"Folder","parent":23},{"name":"Cart","className":"VehicleSeat","parent":24},{"name":"Still","className":"Folder","parent":1},{"name":"Rim","className":"Part","parent":26},{"name":"Cart","className":"VehicleSeat","parent":26}]}"#;
    let nodes = std::fs::read_to_string(&snapshot).unwrap();
    std::fs::write(&snapshot, nodes.strip_suffix("]}").unwrap().to_string() + more).unwrap();
    let dir = scratch("studio-seat-taken-run");
    let script = r##"
local Storage, Away = game:GetService("ReplicatedStorage"), game:GetService("ServerStorage")
local Heartbeat = game:GetService("RunService").Heartbeat
local function Frames(Count) for _ = 1, Count do Heartbeat:Wait() end end
local function Read(Short, Inner) return Short.First.ThrottleFloat, Short.Second.ThrottleFloat, Inner.First.ThrottleFloat, Inner.Second.ThrottleFloat end
local function At(Seats) return Seats.Short[1], Seats.Short[2], Seats.Long[1], Seats.Long[2] end
return {
	Server = function()
		local Short, Long, Whole, Still = Storage.Short, Storage.Long, Storage.Whole, Storage.Still
		if SERVER then Read(Short, Long.Inner) end
		task.wait(0.6)
		-- (four frames each way: a write as the client hears of it would arrive two frames after the first folder is back)
		Short.Parent, Long.Parent, Whole.Parent, Still.Parent = Away, Away, Away, Away
		Frames(6)
		Short.Parent, Whole.Parent, Still.Parent = Storage, Storage, Storage
		Frames(24)
		if SERVER then print("away", Read(Short, Long.Inner)) end
		Long.Parent = Storage
		Frames(40)
		print("again", Read(Short, Long.Inner))
		print("whole", Whole.Inner.Cart.ThrottleFloat)
	end,
	Client = function()
		task.wait(0.3)
		local Short, Long, Whole, Seats = Storage.Short, Storage.Long, Storage.Whole, {}
		if LOOKED then Read(Short, Long.Inner) end
		for Folder, Name in { [Short] = "Short", [Long] = "Long" } do
			Folder.AncestryChanged:Once(function()
				local Inside = if Folder == Long then Folder.Inner else Folder
				local First, Second = Inside.First, Inside.Second
				Seats[Name] = { First, Second }
				First.ThrottleFloat = 0.75
				First.Parent, Second.Parent = nil, nil
				Second.ThrottleFloat = 0.75
			end)
		end
		-- (an inner folder that leaves its copy before anything looks into it)
		local Taken
		Whole.AncestryChanged:Once(function()
			local Inner = Whole.Inner
			Inner.Parent = nil
			Taken = Inner.Cart
			Taken.ThrottleFloat = 0.75
		end)
		Frames(1)
		while not Seats.Long do Heartbeat:Wait() end
		while Long.Parent ~= Storage do Heartbeat:Wait() end
		Frames(2)
		local First, Second, Third, Fourth = At(Seats)
		print("client back", First.ThrottleFloat, Second.ThrottleFloat, Third.ThrottleFloat, Fourth.ThrottleFloat, Taken.ThrottleFloat)
		if SERVER then print("the same ones", Short.First == First, Short.Second == Second, Long.Inner.First == Third, Long.Inner.Second == Fourth) end
		for _, Pair in Seats do Pair[1].ThrottleFloat, Pair[2].ThrottleFloat = 0.75, 0.25 end
		Taken.ThrottleFloat = 0.75
	end,
}
"##;
    for case in 0..8 {
        // (above the latency: the pair steps ahead)
        let ahead = (case & 4 != 0).then_some("5");
        let looks = [("SERVER", 1), ("LOOKED", 2)].map(|(name, bit)| (name, case & bit != 0));
        let harness = dir.join(format!("Taken{case}.luau"));
        std::fs::write(&harness, looks.iter().fold(script.to_string(), |script, (name, on)| script.replace(name, &on.to_string()))).unwrap();
        let words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.to_string_lossy(), "--seconds", "2.5", "--run-context", "loopback", "--latency", "4"].iter().map(|s| s.to_string()).collect();
        let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", ahead)]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let (done, emulator) = run::execute(&run::parse(&words, false).unwrap(), &Host::default(), false).unwrap();
        assert_eq!(emulator.engine.loopback().unwrap().bridge.ahead(), ahead.is_some());
        let lines = lines(&done.summary);
        for wanted in ["client print: client back 0 0 0 0 0", "server print: again 0.75 0.25 0.75 0.25", "server print: whole 0.75"] {
            assert!(has(&lines, wanted), "{looks:?}, ahead {ahead:?}, no {wanted}: {lines:?}");
        }
        // (what the server never looked at stays where the client put it)
        for (line, on) in [("server print: away 0 0 0 0", looks[0].1), ("client print: the same ones true true true true", looks[0].1)] {
            assert_eq!(has(&lines, line), on, "{looks:?}, ahead {ahead:?}, {line}: {lines:?}");
        }
        let (_, server) = emulator.engine.peer_server().unwrap();
        for side in [&server, &emulator.engine] {
            let state = side.state.borrow();
            let still = state.dom.find_child(crate::services::find_service(side, side.world().game, "ReplicatedStorage").unwrap(), b"Still").unwrap();
            assert!(state.dom.children_of(still).is_empty(), "{looks:?}, ahead {ahead:?}: a side made what no script looked at");
        }
    }
}

/// A VehicleSeat of the place's Studio hierarchy whose folder left a client's view is heard again as it is back, with the server's inputs: from
/// another player's PlayerGui, whether a script of the server never looked at it, or did there for the first time, out of the folder that came
/// back in the frame it did, and out of a folder that stays in the PlayerGui, where the server first looked at it, by itself or in a folder. One the
/// server first looks at there and takes elsewhere, out of the clients' view too, isn't in the folder that comes back.
#[test]
fn a_studio_only_seat_is_heard_again_however_its_folder_comes_back() {
    let (project, root) = studio_project("studio-seat-views");
    let snapshot = project.join(crate::project::SNAPSHOTS_DIR).join("Lobby.json");
    let more: String = ["Rack", "Bay", "Dock", "Loft", "Nook", "Shed", "Den"].iter().zip([16, 19, 22, 25, 28, 31, 34]).map(|(name, at)| {
        format!(r#",{{"name":"{name}","className":"Folder","parent":1}},{{"name":"Shelf","className":"Folder","parent":{at}}},{{"name":"Cart","className":"VehicleSeat","parent":{}}}"#, at + 1)
    }).collect();
    let nodes = std::fs::read_to_string(&snapshot).unwrap();
    std::fs::write(&snapshot, nodes.strip_suffix("]}").unwrap().to_string() + &more + "]}").unwrap();
    let dir = scratch("studio-seat-views-run");
    let script = r##"
local Players, Storage = game:GetService("Players"), game:GetService("ReplicatedStorage")
return {
	Server = function()
		local Rack, Bay, Dock, Loft, Nook, Shed, Den = Storage.Rack, Storage.Bay, Storage.Dock, Storage.Loft, Storage.Nook, Storage.Shed, Storage.Den
		task.wait(0.5)
		local Gui = Players:GetPlayerByUserId(41).PlayerGui
		Rack.Parent, Bay.Parent, Dock.Parent = Gui, Gui, game:GetService("ServerStorage")
		Loft.Parent, Nook.Parent, Shed.Parent, Den.Parent = Gui, Gui, Gui, Gui
		task.wait(0.2)
		local Gone, Lost = Shed.Shelf, Den.Shelf
		Gone.Parent, Lost.Parent = game:GetService("ServerStorage"), game:GetService("ServerStorage")
		Bay.Shelf.Cart.ThrottleFloat = 0.5
		task.wait(0.1)
		Rack.Parent, Bay.Parent, Dock.Parent = Storage, Storage, Storage
		local Shelf, High, Low = Dock.Shelf, Loft.Shelf, Nook.Shelf.Cart
		Shelf.Parent, High.Parent, Low.Parent = Storage, Storage, Storage
		Shed.Parent, Den.Parent = Storage, Storage
		task.wait(0.1)
		Gone.Parent = workspace
		task.wait(0.7)
		print("driven", Rack.Shelf.Cart.ThrottleFloat, Bay.Shelf.Cart.ThrottleFloat, Shelf.Cart.ThrottleFloat, High.Cart.ThrottleFloat, Low.ThrottleFloat, Gone.Cart.ThrottleFloat)
	end,
	Client = function()
		if Players.LocalPlayer.UserId ~= 93 then return end
		local Seats = {}
		for _, Name in { "Rack", "Bay", "Dock", "Loft", "Nook", "Shed" } do
			local Folder = Storage:WaitForChild(Name)
			if LOOKED then assert(Folder.Shelf.Cart) end
			Folder.AncestryChanged:Once(function()
				Seats[Name] = Folder.Shelf.Cart
				Seats[Name].ThrottleFloat = 0.75
			end)
		end
		task.wait(1.1)
		print("back", Seats.Rack.ThrottleFloat, Seats.Bay.ThrottleFloat, Seats.Dock.ThrottleFloat, Seats.Loft.ThrottleFloat, Seats.Nook.ThrottleFloat, Seats.Shed.ThrottleFloat)
		print("in", Seats.Rack:GetFullName(), Seats.Bay:GetFullName(), Seats.Dock:GetFullName())
		print("out of the other's", Seats.Loft:GetFullName(), Seats.Nook:GetFullName(), Seats.Shed:GetFullName())
		print("left there", #Storage.Shed:GetChildren(), #Storage.Den:GetChildren())
		Seats.Rack.ThrottleFloat, Seats.Bay.ThrottleFloat, Seats.Dock.ThrottleFloat = 0.25, 0.75, 0.25
		Seats.Loft.ThrottleFloat, Seats.Nook.ThrottleFloat, Seats.Shed.ThrottleFloat = 0.25, 0.5, 0.25
	end,
}
"##;
    for looked in ["false", "true"] {
        let harness = dir.join(format!("Views-{looked}.luau"));
        std::fs::write(&harness, script.replace("LOOKED", looked)).unwrap();
        let words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.to_string_lossy(), "--seconds", "1.9", "--run-context", "loopback", "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#].iter().map(|s| s.to_string()).collect();
        let (done, _) = run::execute(&run::parse(&words, false).unwrap(), &Host::default(), false).unwrap();
        let lines = lines(&done.summary);
        for wanted in [
            "back 0 0.5 0 0 0 0", "in ReplicatedStorage.Rack.Shelf.Cart ReplicatedStorage.Bay.Shelf.Cart ReplicatedStorage.Shelf.Cart",
            "out of the other's ReplicatedStorage.Shelf.Cart ReplicatedStorage.Cart Workspace.Shelf.Cart", "left there 0 0",
            "server print: driven 0.25 0.75 0.25 0.25 0.5 0.25",
        ] {
            assert!(lines.iter().any(|line| line.ends_with(wanted)), "looked {looked}, no {wanted}: {lines:?}");
        }
    }
}

/// A VehicleSeat of the place's Studio hierarchy whose Atomic model came back out of a client's streaming range stays unheard while the model is
/// out of it, also as the server moves it within the model there, first looked at only then or known to it before, and is heard once the model
/// streams in. (Where the client's copy of the seat is then isn't looked at.)
#[test]
fn a_studio_only_seat_moved_in_a_model_out_of_range_drives_once_that_streams_in() {
    let (project, root) = studio_project("studio-seat-streamed");
    let snapshot = project.join(crate::project::SNAPSHOTS_DIR).join("Lobby.json");
    let more = r#",{"name":"Rig","className":"Model","parent":2},{"name":"Shelf","className":"Folder","parent":16},{"name":"Cart","className":"VehicleSeat","parent":17},{"name":"Side","className":"Folder","parent":16},{"name":"Inner","className":"Folder","parent":19}]}"#;
    let nodes = std::fs::read_to_string(&snapshot).unwrap();
    std::fs::write(&snapshot, nodes.strip_suffix("]}").unwrap().to_string() + more).unwrap();
    let dir = scratch("studio-seat-streamed-run");
    let harness = |known: bool| {
        let harness = dir.join(format!("Streamed{known}.luau"));
        let text = r##"
return {
	Server = function(Context)
		local function Place(Name, X, Parent)
			local New = Instance.new("Part")
			New.Name, New.Anchored, New.Position, New.Parent = Name, true, Vector3.new(X, 0, 0), Parent
			return New
		end
		local Home, Far = Place("Home", 0, workspace), Place("Far", 5000, workspace)
		local Rig = workspace.Rig
		Rig.ModelStreamingMode = Enum.ModelStreamingMode.Atomic
		Context.Player.ReplicationFocus = Far
		task.wait(.3)
		if KNOWN then Rig.Shelf.Cart.Anchored = true end
		Rig.Parent = game:GetService("ServerStorage")
		task.wait(.2)
		Place("Frame", 20, Rig)
		Rig.Parent = workspace
		task.wait(.2)
		local Cart = Rig.Shelf.Cart
		Cart.Anchored = true
		Cart.Parent = Rig.Side.Inner
		task.wait(.2)
		workspace:SetAttribute("Do", "write")
		task.wait(.2)
		print("out of range", Cart.ThrottleFloat)
		Context.Player.ReplicationFocus = Home
		task.wait(.2)
		workspace:SetAttribute("Do", "write again")
		task.wait(.2)
		print("streamed in", Cart.ThrottleFloat)
	end,
	Client = function()
		if game:GetService("Players").LocalPlayer.UserId ~= 41 then return end
		local Rig = workspace:WaitForChild("Rig")
		local Seat = Rig.Shelf.Cart
		workspace:GetAttributeChangedSignal("Do"):Connect(function()
			print(workspace:GetAttribute("Do"), Rig.Parent, Seat:IsDescendantOf(workspace), Seat.Parent, Seat.ThrottleFloat)
			Seat.ThrottleFloat += .5
		end)
	end,
}
"##;
        std::fs::write(&harness, text.replace("KNOWN", &known.to_string())).unwrap();
        harness
    };
    let (one, two) = (r#"[{"identity":{"userId":41}}]"#, r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#);
    for (clients, known) in [(one, false), (one, true), (two, false), (two, true)] {
        let words: Vec<String> = ["--harness", &harness(known).to_string_lossy(), "--roots", &root.to_string_lossy(), "--seconds", "2", "--run-context", "loopback", "--streaming", "128", "--client-profile", clients].iter().map(|s| s.to_string()).collect();
        let (done, _) = run::execute(&run::parse(&words, false).unwrap(), &Host::default(), false).unwrap();
        let lines = lines(&done.summary);
        for wanted in ["print: write nil false Inner 0", "server print: out of range 0", "server print: streamed in 0.5"] {
            assert!(lines.iter().any(|line| line.ends_with(wanted)), "{clients}, known before: {known}, no {wanted}: {lines:?}");
        }
    }
}

/// [`run_pair`] of the project at `root`, and whether the pair stepped ahead
fn run_pair_ahead(name: &str, harness: &str, root: &Path) -> (serde_json::Value, bool) {
    let dir = scratch(name);
    let file = dir.join("Pair.luau");
    std::fs::write(&file, harness).unwrap();
    let words: Vec<String> = ["--harness", &file.to_string_lossy(), "--roots", &root.to_string_lossy(), "--seconds", "2", "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
    let (done, emulator) = run::execute(&run::parse(&words, false).unwrap(), &Host::default(), false).unwrap();
    (done.summary, emulator.engine.loopback().unwrap().bridge.ahead())
}

/// A VehicleSeat goes unheard for as long as it is away, whatever the client's scripts look at in it or around it before they write, one of the
/// place's Studio hierarchy too.
#[test]
fn a_look_into_a_vehicle_seat_that_is_away_does_not_make_it_heard() {
    let (_project, root) = studio_project("seat-look");
    let script = r##"
local Storage, Away = game:GetService("ReplicatedStorage"), game:GetService("ServerStorage")
local Names = { "Descendants", "Child", "Children", "Clone", "Studio" }
return {
	Server = function()
		local Cars, Seats = { Studio = Storage.Props }, { Studio = Storage.Props.Kart }
		for _, Name in { "Descendants", "Child", "Children", "Clone" } do
			local Car, Seat = Instance.new("Folder"), Instance.new("VehicleSeat")
			Car.Name, Seat.Name, Seat.Anchored = Name, "Seat", true
			Seat.Parent, Car.Parent, Cars[Name], Seats[Name] = Car, Storage, Car, Seat
		end
		local function Say(Title)
			local Read = {}
			for At, Name in Names do Read[At] = Seats[Name].ThrottleFloat end
			print(Title, table.unpack(Read))
		end
		task.wait(0.5)
		for _, Car in Cars do Car.Parent = Away end
		task.wait(0.3)
		Say("away")
		for _, Car in Cars do Car.Parent = Storage end
		task.wait(0.3)
		Say("back")
		task.wait(0.4)
		Say("again")
	end,
	Client = function()
		local Seats, Read = {}, {}
		local Looks = {
			Descendants = function(Car, Seat) for _, Item in Car:GetDescendants() do if Item == Seat then Item.ThrottleFloat = 0.75 end end end,
			Child = function(_, Seat) if not Seat:FindFirstChild("Weld") then Seat.ThrottleFloat = 0.75 end end,
			Children = function(_, Seat) if #Seat:GetChildren() == 0 then Seat.ThrottleFloat = 0.75 end end,
			Clone = function(Car, Seat) if Car:Clone() then Seat.ThrottleFloat = 0.75 end end,
			Studio = function(Car, Seat) if #Seat:GetDescendants() == 0 and Car:FindFirstChild("Kart") then Seat.ThrottleFloat = 0.75 end end,
		}
		for Name, Look in Looks do
			local Car = Storage:WaitForChild(if Name == "Studio" then "Props" else Name)
			Seats[Name] = Car:FindFirstChildWhichIsA("VehicleSeat")
			Car.AncestryChanged:Once(function()
				Look(Car, Seats[Name])
				Read[Name] = Seats[Name].ThrottleFloat
			end)
		end
		task.wait(1.2)
		for _, Name in Names do
			print(Name, "wrote", Read[Name], "and has", Seats[Name].ThrottleFloat)
			Seats[Name].ThrottleFloat = 0.25
		end
	end,
}
"##;
    for ahead in [None, Some("2")] {
        let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", ahead)]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let (summary, stepped_ahead) = run_pair_ahead("seat-look-run", script, &root);
        assert_eq!(stepped_ahead, ahead.is_some());
        let lines = lines(&summary);
        for name in ["Descendants", "Child", "Children", "Clone", "Studio"] {
            assert!(has(&lines, &format!("client print: {name} wrote 0.75 and has 0")), "ahead {ahead:?}, {name}: {lines:?}");
        }
        for wanted in ["server print: away 0 0 0 0 0", "server print: back 0 0 0 0 0", "server print: again 0.25 0.25 0.25 0.25 0.25"] {
            assert!(has(&lines, wanted), "ahead {ahead:?}, no {wanted}: {lines:?}");
        }
    }
}

/// A VehicleSeat of the place's Studio hierarchy that the client took out as its folder left is heard again as that is back, also if the client has
/// destroyed the folder it was in since, or its copy of the whole one, and whether a script of the server ever looked at it or not.
#[test]
fn a_studio_only_seat_is_heard_again_after_the_client_destroyed_its_folder() {
    let (project, root) = studio_project("studio-seat-gone");
    let snapshot = project.join(crate::project::SNAPSHOTS_DIR).join("Lobby.json");
    let more: String = ["Rack", "Bay", "Dock", "Loft"].iter().zip([16, 19, 22, 25]).map(|(name, at)| {
        format!(r#",{{"name":"{name}","className":"Folder","parent":1}},{{"name":"Shelf","className":"Folder","parent":{at}}},{{"name":"Cart","className":"VehicleSeat","parent":{}}}"#, at + 1)
    }).collect();
    let nodes = std::fs::read_to_string(&snapshot).unwrap();
    std::fs::write(&snapshot, nodes.strip_suffix("]}").unwrap().to_string() + &more + "]}").unwrap();
    let script = r##"
local Storage, Away = game:GetService("ReplicatedStorage"), game:GetService("ServerStorage")
return {
	Server = function()
		local Rack, Bay, Dock, Loft = Storage.Rack, Storage.Bay, Storage.Dock, Storage.Loft
		assert(Rack.Shelf.Cart and Dock.Shelf.Cart)
		task.wait(0.5)
		Rack.Parent, Bay.Parent, Dock.Parent, Loft.Parent = Away, Away, Away, Away
		task.wait(0.3)
		Rack.Parent, Bay.Parent, Dock.Parent, Loft.Parent = Storage, Storage, Storage, Storage
		task.wait(0.7)
		print("driven", Rack.Shelf.Cart.ThrottleFloat, Bay.Shelf.Cart.ThrottleFloat, Dock.Shelf.Cart.ThrottleFloat, Loft.Shelf.Cart.ThrottleFloat)
	end,
	Client = function()
		local Seats = {}
		for _, Name in { "Rack", "Bay", "Dock", "Loft" } do
			local Folder = Storage:WaitForChild(Name)
			Folder.AncestryChanged:Once(function()
				local Shelf = Folder.Shelf
				local Cart = Shelf.Cart
				Seats[Name], Cart.Parent = Cart, workspace
				if Name == "Rack" or Name == "Bay" then Shelf:Destroy() else Folder:Destroy() end
				Cart.ThrottleFloat = 0.75
			end)
		end
		task.wait(1.2)
		print("back", Seats.Rack.ThrottleFloat, Seats.Bay.ThrottleFloat, Seats.Dock.ThrottleFloat, Seats.Loft.ThrottleFloat)
		for _, Seat in Seats do Seat.ThrottleFloat = 0.25 end
	end,
}
"##;
    for ahead in [None, Some("2")] {
        let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", ahead)]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let (summary, stepped_ahead) = run_pair_ahead("studio-seat-gone-run", script, &root);
        assert_eq!(stepped_ahead, ahead.is_some());
        let lines = lines(&summary);
        for wanted in ["client print: back 0 0 0 0", "server print: driven 0.25 0.25 0.25 0.25"] {
            assert!(has(&lines, wanted), "ahead {ahead:?}, no {wanted}: {lines:?}");
        }
    }
}

/// A client's first write to a VehicleSeat of the place's Studio hierarchy that arrives as the server has its folder out is lost, but the seat
/// stays one: it drives once the folder is back. One the server first looks at after a call in the frame of the return has the server's
/// inputs in that call already, and what the client writes there counts, also if the folder came back inside something new, or moves on after the
/// call, by itself or without the folder it came back in. A call the server
/// makes before the seat's own folder is back is one while the seat is away: what the client writes there is gone.
#[test]
fn a_studio_only_seat_named_around_a_move_of_its_folder_stays_one() {
    let (project, root) = studio_project("studio-seat-around");
    let snapshot = project.join(crate::project::SNAPSHOTS_DIR).join("Lobby.json");
    let more = r#",{"name":"Rack","className":"Folder","parent":1},{"name":"Shelf","className":"Folder","parent":16},{"name":"Cart","className":"VehicleSeat","parent":17},{"name":"Bay","className":"Folder","parent":1},{"name":"Cab","className":"VehicleSeat","parent":19},{"name":"Bin","className":"Folder","parent":1},{"name":"Van","className":"VehicleSeat","parent":21},{"name":"Dock","className":"Folder","parent":1},{"name":"Truck","className":"VehicleSeat","parent":23},{"name":"Hall","className":"Folder","parent":1},{"name":"Bus","className":"VehicleSeat","parent":25},{"name":"Yard","className":"Folder","parent":1},{"name":"Inner","className":"Folder","parent":27},{"name":"Tram","className":"VehicleSeat","parent":28}]}"#;
    let nodes = std::fs::read_to_string(&snapshot).unwrap();
    std::fs::write(&snapshot, nodes.strip_suffix("]}").unwrap().to_string() + more).unwrap();
    let dir = scratch("studio-seat-around-run");
    let harness = dir.join("Around.luau");
    std::fs::write(&harness, r##"
local Storage, Away = game:GetService("ReplicatedStorage"), game:GetService("ServerStorage")
local Players, Heartbeat = game:GetService("Players"), game:GetService("RunService").Heartbeat
return {
	Server = function()
		local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
		local Props, Rack, Call = Storage.Props, Storage.Rack, Instance.new("RemoteFunction")
		Call.Name, Call.Parent = "Call", Storage
		local Bay, Bin, Outer = Storage.Bay, Storage.Bin, Instance.new("Folder")
		local Dock, Hall, Yard = Storage.Dock, Storage.Hall, Storage.Yard
		Outer.Name, Outer.Parent = "Outer", Storage
		task.wait(0.4)
		Bay.Parent, Bin.Parent, Outer.Parent, Dock.Parent, Hall.Parent, Yard.Parent = Away, Away, Away, Away, Away, Away
		workspace:SetAttribute("Do", "write")
		for _ = 1, 2 do Heartbeat:Wait() end
		Rack.Parent = Away
		task.wait(0.3)
		Rack.Parent = Storage
		task.wait(0.3)
		workspace:SetAttribute("Do", "write again")
		task.wait(0.3)
		print("crossed", Rack.Shelf.Cart.ThrottleFloat)
		Props.Parent = Away
		task.wait(0.3)
		Props.Parent = Storage
		task.spawn(function() print("in the call", Call:InvokeClient(Player)) end)
		local Kart = Props.Kart
		task.wait(0.4)
		print("called", Kart.ThrottleFloat)
		workspace:SetAttribute("Do", "say")
		task.wait(0.3)
		local Map = Instance.new("Model")
		Map.Name = "Map"
		Bay.Parent = Map
		Map.Parent = Storage
		task.spawn(function() print("in the call, inside a new model", Call:InvokeClient(Player, "Cab")) end)
		local Cab = Bay.Cab
		Outer.Parent = Storage
		task.spawn(function() Call:InvokeClient(Player, "Van") end)
		Bin.Parent = Outer
		local Van = Bin.Van
		task.wait(0.4)
		print("called, inside a new model", Cab.ThrottleFloat, "before its folder was back", Van.ThrottleFloat)
		workspace:SetAttribute("Do", "say both")
		task.wait(0.2)
		local Later, Case = Instance.new("Folder"), Instance.new("Folder")
		Later.Name, Case.Name = "Later", "Case"
		Dock.Parent = Storage
		task.spawn(function() print("in the call, before it moves on", Call:InvokeClient(Player, "Truck")) end)
		Later.Parent = Storage
		Dock.Parent = Later
		Hall.Parent = Case
		Case.Parent = Storage
		task.spawn(function() print("in the call, before it moves out", Call:InvokeClient(Player, "Bus")) end)
		Hall.Parent = Storage
		Yard.Parent = Storage
		task.spawn(function() print("in the call, one folder further down", Call:InvokeClient(Player, "Tram")) end)
		local Deep = Yard.Inner
		Deep.Parent = Later
		local Truck, Bus, Tram = Dock.Truck, Hall.Bus, Deep.Tram
		task.wait(0.4)
		print("moved on", Truck.ThrottleFloat, Bus.ThrottleFloat, Tram.ThrottleFloat)
		workspace:SetAttribute("Do", "say moved")
	end,
	Client = function()
		local Props, Rack = Storage.Props, Storage.Rack
		local Kart, Cart, Seats = Props.Kart, Rack.Shelf.Cart, {Cab = Storage.Bay.Cab, Van = Storage.Bin.Van}
		Seats.Truck, Seats.Bus, Seats.Tram = Storage.Dock.Truck, Storage.Hall.Bus, Storage.Yard.Inner.Tram
		for _, Seat in Seats do Seat.Parent.AncestryChanged:Once(function() Seat.ThrottleFloat = 0.75 end) end
		local function Count(Parent, Name)
			local Found = 0
			for _, Child in Parent:GetChildren() do if Child.Name == Name then Found += 1 end end
			return Found
		end
		Props.AncestryChanged:Connect(function() if not Props.Parent then Kart.ThrottleFloat = 0.75 end end)
		Storage:WaitForChild("Call").OnClientInvoke = function(Name)
			local Seat = Seats[Name] or Kart
			local Had = Seat.ThrottleFloat
			Seat.ThrottleFloat = 0.375
			return Had
		end
		workspace:GetAttributeChangedSignal("Do"):Connect(function()
			local Do = workspace:GetAttribute("Do")
			if Do == "write" then Cart.ThrottleFloat = 0.5
			elseif Do == "write again" then Cart.ThrottleFloat = 0.25
			elseif Do == "say both" then print("both", Seats.Cab.ThrottleFloat, Seats.Van.ThrottleFloat, Seats.Cab:GetFullName(), Seats.Van:GetFullName())
			elseif Do == "say moved" then print("moved", Seats.Truck.ThrottleFloat, Seats.Bus.ThrottleFloat, Seats.Tram.ThrottleFloat, Seats.Truck:GetFullName(), Seats.Bus:GetFullName(), Seats.Tram:GetFullName())
			else print("say", Count(Props, "Kart"), Count(Rack, "Shelf"), Count(Rack.Shelf, "Cart"), Kart.ThrottleFloat, Cart.ThrottleFloat) end
		end)
	end,
}
"##).unwrap();
    for (ahead, latency) in [(None, None), (None, Some("4")), (Some("2"), None)] {
        let mut words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.to_string_lossy(), "--seconds", "4.4", "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
        words.extend(latency.iter().flat_map(|latency| ["--latency".to_string(), latency.to_string()]));
        let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", ahead)]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let (done, _) = run::execute(&run::parse(&words, false).unwrap(), &Host::default(), false).unwrap();
        let lines = lines(&done.summary);
        for wanted in [
            "server print: crossed 0.25", "server print: in the call 0", "server print: called 0.375", "client print: say 1 1 1 0.375 0.25",
            "server print: in the call, inside a new model 0", "server print: called, inside a new model 0.375 before its folder was back 0",
            "client print: both 0.375 0 ReplicatedStorage.Map.Bay.Cab ReplicatedStorage.Outer.Bin.Van",
            "server print: in the call, before it moves on 0", "server print: in the call, before it moves out 0", "server print: in the call, one folder further down 0",
            "server print: moved on 0.375 0.375 0.375",
            "client print: moved 0.375 0.375 0.375 ReplicatedStorage.Later.Dock.Truck ReplicatedStorage.Hall.Bus ReplicatedStorage.Later.Inner.Tram",
        ] {
            assert!(has(&lines, wanted), "ahead {ahead:?}, latency {latency:?}, no {wanted}: {lines:?}");
        }
    }
}

/// A client that goes on after its player was kicked, by the server or by itself, drives nothing more once its connection is closed (a second
/// after the server's Kick): none of what it writes to a VehicleSeat's inputs goes out, waits for an answer or pairs a seat of the place's
/// Studio hierarchy that it first writes to then.
#[test]
fn a_kicked_client_forgets_what_it_writes_to_a_vehicle_seat() {
    let (_project, root) = studio_project("studio-seat-kick");
    let dir = scratch("studio-seat-kick-run");
    let script = r##"
local Storage = game:GetService("ReplicatedStorage")
local Players = game:GetService("Players")
return {
	Server = function()
		local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
		local Seat = Instance.new("VehicleSeat")
		Seat.Name, Seat.Parent = "Seat", Storage
		task.wait(0.5)
		print("driven", Seat.ThrottleFloat > 0)
		if SERVER then Player:Kick() end
	end,
	Client = function()
		local Seat, Kart = Storage:WaitForChild("Seat"), Storage.Props.Kart
		task.delay(0.5, function() if not SERVER then Players.LocalPlayer:Kick() end end)
		for Count = 1, 150 do
			Seat.ThrottleFloat = Count / 256
			if Count > 110 then Kart.ThrottleFloat = Count / 256 end
			game:GetService("RunService").Heartbeat:Wait()
		end
		print("wrote", Seat.ThrottleFloat, Kart.ThrottleFloat)
	end,
}
"##;
    for (by, latency) in [("true", "1"), ("true", "6"), ("false", "1"), ("false", "6")] {
        let harness = dir.join(format!("Kick-{by}-{latency}.luau"));
        std::fs::write(&harness, script.replace("SERVER", by)).unwrap();
        let words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.to_string_lossy(), "--seconds", "2.8", "--run-context", "loopback", "--latency", latency].iter().map(|s| s.to_string()).collect();
        let (done, emulator) = run::execute(&run::parse(&words, false).unwrap(), &Host::default(), false).unwrap();
        let lines = lines(&done.summary);
        for wanted in ["server print: driven true", "client print: wrote 0.5859375 0.5859375"] {
            assert!(has(&lines, wanted), "by the server {by}, latency {latency}, no {wanted}: {lines:?}");
        }
        let bridge = emulator.engine.loopback().unwrap().bridge.clone();
        assert!(bridge.cut.get(), "by the server {by}, latency {latency}: {lines:?}");
        let client = bridge.client.borrow().upgrade().unwrap();
        let mut state = client.state.borrow_mut();
        assert!(state.ownership.driven.is_empty() && state.ownership.driving.is_empty(), "by the server {by}, latency {latency}: {} waiting", state.ownership.driving.len());
        let seat = client.reflection.class_id("VehicleSeat").unwrap();
        let kart = state.dom.instances_of_class(seat).into_iter().find(|&seat| state.dom.at(seat).name.as_bytes() == b"Kart").unwrap();
        assert!(bridge.ids.borrow().to_server.get(kart).is_none(), "by the server {by}, latency {latency}: paired after the kick");
    }
}

/// After the join every change the server makes in the replicated containers arrives at the client's next frame, as its
/// value when the server's frame ended: three writes give one Changed with the last, a made child arrives whole, a move
/// out of the containers leaves the client's copy unparented (the same instance comes back, its child taken out and put
/// back as a client takes a tree it knows: replication_reentry_tree.luau), a destroy destroys it; a write to ServerStorage
/// sends nothing, and a client's own write stays until the server writes the property again
#[test]
fn the_servers_changes_arrive_at_the_clients_next_frame() {
    let summary = run_pair(
        "changes",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local function Frames(Count)
	for _ = 1, Count do
		RunService.Heartbeat:Wait()
	end
end
return {
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		local Value = Instance.new("IntValue")
		Value.Name = "Value"
		Value.Parent = Storage
		local Hidden = Instance.new("IntValue")
		Hidden.Parent = game:GetService("ServerStorage")
		Frames(3)
		Value.Value = 1
		Value.Value = 2
		Value.Value = 3
		Hidden.Value = 9
		Frames(3)
		local Child = Instance.new("IntValue")
		Child.Name = "Child"
		Child.Parent = Value
		Child.Value = 5
		Frames(3)
		Value.Parent = game:GetService("ServerStorage")
		Frames(3)
		Value.Parent = Storage
		Frames(3)
		Value.Value = 4
		Frames(3)
		Value:Destroy()
	end,
	Client = function(Context)
		local Value = Storage:WaitForChild("Value")
		local Seen = {}
		Value.Changed:Connect(function(New)
			table.insert(Seen, "Changed " .. New)
		end)
		Value.ChildAdded:Connect(function(Child)
			table.insert(Seen, "ChildAdded " .. Child.Name .. " " .. Child.Value)
		end)
		Value.AncestryChanged:Connect(function(_, Parent)
			table.insert(Seen, "Parent " .. tostring(Parent))
		end)
		Value.Destroying:Connect(function()
			table.insert(Seen, "Destroying")
		end)
		Value.Value = 100
		Frames(20)
		print("seen", table.concat(Seen, " / "))
		print("gone", Storage:FindFirstChild("Value") == nil, Value.Parent)
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(
        has(&lines, "client print: seen Changed 100 / Changed 3 / ChildAdded Child 5 / Parent nil / Parent ReplicatedStorage / ChildAdded Child 5 / Changed 4 / Destroying / Parent nil"),
        "{lines:?}"
    );
    assert!(has(&lines, "client print: gone true nil"), "{lines:?}");
}

/// Some properties never reach a client, some only with the whole instance: at the join, in a new instance and in one that comes back,
/// silently, while a later write isn't sent. A part's velocity in the Workspace arrives, as its physics do. For a lone client, each of
/// a session, one of a streaming place and one that shows physics late (Studio 0.751: tools/parity/probes/loopback/unsent_properties.luau
/// has every property)
#[test]
fn some_properties_stay_on_the_server_and_some_arrive_with_the_whole_instance_alone() {
    let harness = r##"
local Storage = game:GetService("ReplicatedStorage")
local Offset = Vector3.new(1, 2, 3)
local ROWS = {
	{ "Part", { Transparency = 0.5, Elasticity = 0.875, AssemblyLinearVelocity = Offset } },
	{ "Humanoid", { WalkSpeed = 20, CameraOffset = Offset } },
	{ "FaceControls", { JawDrop = 0.5, Archivable = false } },
	{ "Motor6D", { MaxVelocity = 0.5, CurrentAngle = 0.5 } },
	{ "BuoyancySensor", { FullySubmerged = true } },
}
return {
	Server = function(Context)
		local function Write(Folder)
			for _, Row in ROWS do
				for Name, Value in Row[2] do
					Folder[Row[1]][Name] = Value
				end
			end
		end
		local function Set(Tag, Written)
			local Folder = Instance.new("Folder")
			Folder.Name = Tag
			for _, Row in ROWS do
				local Item = Instance.new(Row[1])
				Item.Name = Row[1]
				Item.Parent = Folder
			end
			if Written then
				Write(Folder)
			end
			Folder.Parent = Storage
			return Folder
		end
		Set("Join", true)
		local Later, Away = Set("Later"), Set("Away")
		local Belts = {}
		for Name, Place in { Model = workspace, WorldModel = Storage, Tool = Storage } do
			local Belt = Instance.new("Part")
			Belt.Name = "Belt"
			Belt.Anchored = true
			local Holder = Instance.new(Name)
			if Name == "Model" then
				Holder.ModelStreamingMode = Enum.ModelStreamingMode.Persistent
			end
			Belt.Parent = Holder
			Holder.Parent = Place
			table.insert(Belts, Belt)
		end
		task.wait(0.3)
		Set("Made", true)
		Write(Later)
		for _, Belt in Belts do
			Belt.AssemblyLinearVelocity = Offset
		end
		Away.Parent = game:GetService("ServerStorage")
		task.wait(0.1)
		Write(Away)
		Away.Parent = Storage
	end,
	Client = function(Context)
		local Heard = {}
		for _, Tag in { "Later", "Away" } do
			for _, Row in ROWS do
				Storage[Tag][Row[1]].Changed:Connect(function(Name)
					Heard[Tag .. Row[1] .. Name] = true
				end)
			end
		end
		Storage.ChildAdded:Connect(function(Child)
			if Child.Name == "Away" then
				print("as it comes back", Child.Part.AssemblyLinearVelocity)
			end
		end)
		task.wait(0.7)
		for _, Row in ROWS do
			local Names = {}
			for Name in Row[2] do
				table.insert(Names, Name)
			end
			table.sort(Names)
			for _, Name in Names do
				local Ways = {}
				for _, Tag in { "Join", "Made", "Later", "Away" } do
					local Arrived = Storage[Tag][Row[1]][Name] == Row[2][Name]
					table.insert(Ways, (if Arrived then Tag else "-") .. if Heard[Tag .. Row[1] .. Name] then "+" else "")
				end
				print(Row[1] .. "." .. Name, table.concat(Ways, " "))
			end
		end
		print("Belt", workspace.Model.Belt.AssemblyLinearVelocity)
		print("in a WorldModel", Storage.WorldModel.Belt.AssemblyLinearVelocity)
		print("in no world", Storage.Tool.Belt.AssemblyLinearVelocity)
	end,
}
"##;
    let roster = r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#;
    for extra in [&[][..], &["--client-profile", roster], &["--streaming", "128"], &["--physics", "on", "--receive-buffer"]] {
        let summary = run_pair("ways", harness, None, extra);
        let lines = lines(&summary);
        let clients = if extra.contains(&"--client-profile") { 2 } else { 1 };
        for wanted in [
            "Part.AssemblyLinearVelocity Join Made - Away",
            "Part.Elasticity - - - -",
            "Part.Transparency Join Made Later+ Away+",
            "Humanoid.CameraOffset Join Made - Away",
            "Humanoid.WalkSpeed Join Made Later+ Away+",
            "FaceControls.Archivable Join Made Later+ Away+",
            "FaceControls.JawDrop - - - -",
            "Motor6D.CurrentAngle - - - -",
            "Motor6D.MaxVelocity Join Made Later+ Away+",
            "BuoyancySensor.FullySubmerged Join Made - Away+",
            "Belt 1, 2, 3",
            "in a WorldModel 1, 2, 3",
            "in no world 0, 0, 0",
            "as it comes back 1, 2, 3",
        ] {
            assert_eq!(lines.iter().filter(|line| line.strip_prefix("client print: ") == Some(wanted)).count(), clients, "{extra:?}: {wanted:?} in {lines:#?}");
        }
    }
}

/// What comes back into the containers has the server's values as it enters, also where the client put its copy into the Workspace
/// meanwhile and shows physics late: a FloorWire's Velocity is no part's, and a part's comes with the part, not as a move of it
/// (Studio 0.751: tools/parity/probes/loopback/unsent_properties.luau)
#[test]
fn a_copy_the_client_moved_into_the_workspace_has_the_servers_velocity_as_it_comes_back() {
    let harness = r##"
local Storage = game:GetService("ReplicatedStorage")
local Speed = Vector3.new(1, 2, 3)
return {
	Server = function()
		local Wire, Part = Instance.new("FloorWire"), Instance.new("Part")
		Wire.Parent, Part.Parent = Storage, Storage
		task.wait(0.3)
		Wire.Parent, Part.Parent = game:GetService("ServerStorage"), game:GetService("ServerStorage")
		task.wait(0.3)
		Wire.Velocity, Part.AssemblyLinearVelocity = 5, Speed
		Wire.Parent, Part.Parent = Storage, Storage
	end,
	Client = function()
		local Wire, Part = Storage:WaitForChild("FloorWire"), Storage:WaitForChild("Part")
		task.wait(0.4)
		Wire.Parent, Part.Parent = workspace, workspace
		Storage.ChildAdded:Connect(function(Child)
			print(Child.Name, if Child == Wire then Wire.Velocity else Child.AssemblyLinearVelocity, Child == Wire or Child == Part)
		end)
		task.wait(0.6)
		print("later", Wire.Velocity, Part.AssemblyLinearVelocity)
	end,
}
"##;
    for extra in [&["--physics", "on"][..], &["--physics", "on", "--receive-buffer"]] {
        let lines = lines(&run_pair("back-from-the-workspace", harness, None, extra));
        for wanted in ["FloorWire 5 true", "Part 1, 2, 3 true", "later 5 1, 2, 3"] {
            assert!(has(&lines, &format!("client print: {wanted}")), "{extra:?}: {wanted:?} in {lines:#?}");
        }
    }
}

/// A sensor's SensedPart that names a part the client lacks takes it once that arrives, silently, also where the server has cleared it
/// or named another part since, which the client never hears. An ObjectValue's Value goes by what the server wrote last, with its
/// Changed (Studio 0.751: tools/parity/probes/loopback/unsent_properties.luau)
#[test]
fn a_sensed_part_the_client_lacks_comes_silently_whatever_the_server_wrote_since() {
    let harness = r##"
local Storage = game:GetService("ReplicatedStorage")
local CASES = {}
for _, What in { { "ControllerPartSensor", "SensedPart" }, { "ObjectValue", "Value" } } do
	for _, How in { "left", "cleared", "renamed", "later", "back" } do
		table.insert(CASES, { What[1] .. " " .. How, What[1], What[2], How })
	end
end
return {
	Server = function()
		local Away = game:GetService("ServerStorage")
		local Other = Instance.new("Part")
		Other.Name, Other.Parent = "Other", Storage
		local Items, Parts = {}, {}
		for _, Case in CASES do
			local Item, Part = Instance.new(Case[2]), Instance.new("Part")
			Item.Name, Part.Name, Part.Parent = Case[1], "Late", Away
			if Case[4] ~= "back" then
				Item[Case[3]] = Part
			end
			if Case[4] ~= "later" then
				Item.Parent = Storage
			end
			Items[Case[1]], Parts[Case[1]] = Item, Part
		end
		task.wait(0.3)
		for _, Case in CASES do
			local Item = Items[Case[1]]
			if Case[4] == "cleared" then
				Item[Case[3]] = nil
			elseif Case[4] == "renamed" then
				Item[Case[3]] = Other
			elseif Case[4] == "later" then
				Item.Parent = Storage
			elseif Case[4] == "back" then
				Item.Parent = Away
			end
		end
		task.wait(0.2)
		for _, Case in CASES do
			if Case[4] == "back" then
				Items[Case[1]][Case[3]] = Parts[Case[1]]
				Items[Case[1]].Parent = Storage
			end
		end
		task.wait(0.5)
		for _, Part in Parts do
			Part.Parent = Storage
		end
	end,
	Client = function()
		local Items, Heard = {}, {}
		local function Hear(Case)
			local Item = Storage:WaitForChild(Case[1])
			Items[Case[1]], Heard[Case[1]] = Item, ""
			Item:GetPropertyChangedSignal(Case[3]):Connect(function()
				Heard[Case[1]] ..= " Changed"
			end)
		end
		for _, Case in CASES do
			if Case[4] ~= "later" then
				Hear(Case)
			end
		end
		task.wait(0.45)
		for _, Case in CASES do
			if Case[4] == "later" then
				Hear(Case)
			end
		end
		task.wait(0.2)
		for _, Case in CASES do
			Heard[Case[1]] ..= " " .. tostring(Items[Case[1]][Case[3]]) .. ","
		end
		task.wait(0.7)
		for _, Case in CASES do
			print(Case[1] .. ":" .. Heard[Case[1]] .. " " .. tostring(Items[Case[1]][Case[3]]))
		end
	end,
}
"##;
    let roster = r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#;
    for extra in [&[][..], &["--client-profile", roster]] {
        let lines = lines(&run_pair("sensed", harness, None, extra));
        let clients = if extra.is_empty() { 1 } else { 2 };
        for wanted in [
            "ControllerPartSensor left: nil, Late",
            "ControllerPartSensor cleared: nil, Late",
            "ControllerPartSensor renamed: nil, Late",
            "ControllerPartSensor later: nil, Late",
            "ControllerPartSensor back: nil, Late",
            "ObjectValue left: nil, Changed Late",
            "ObjectValue cleared: nil, nil",
            "ObjectValue renamed: Changed Other, Other",
            "ObjectValue later: nil, Changed Late",
            "ObjectValue back: nil, Changed Late",
        ] {
            assert_eq!(lines.iter().filter(|line| line.strip_prefix("client print: ") == Some(wanted)).count(), clients, "{extra:?}: {wanted:?} in {lines:#?}");
        }
    }
}

/// A destroy out of the containers reaches no client: a client keeps the copy of a folder the server unparents and destroys in
/// one frame, with what is still in it, and what it took out of it into a folder of its own; a destroy in the containers
/// takes the copy of every instance below it, the one the client took out too (Studio 0.747: replication_client_moved.luau,
/// a game's asset delivery: the client keeps what it unpacked from a delivery folder the server then destroys)
#[test]
fn a_destroy_out_of_the_containers_leaves_the_clients_copies() {
    let summary = run_pair(
        "destroyed-out",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local function Frames(Count)
	for _ = 1, Count do
		RunService.Heartbeat:Wait()
	end
end
local function Delivery(Name)
	local Folder = Instance.new("Folder")
	Folder.Name = Name
	local Item = Instance.new("Model")
	Item.Name = "Item"
	local Root = Instance.new("Part")
	Root.Name = "Root"
	Root.Parent = Item
	Item.PrimaryPart = Root
	Item.Parent = Folder
	local Left = Instance.new("Folder")
	Left.Name = "Left"
	Left.Parent = Folder
	Folder.Parent = Storage
	return Folder
end
return {
	Server = function(Context)
		local Moved = Instance.new("RemoteEvent")
		Moved.Name = "Moved"
		Moved.Parent = Storage
		local Out, In = Delivery("Out"), Delivery("In")
		Moved.OnServerEvent:Wait()
		Out.Parent = nil
		Out:Destroy()
		In:Destroy()
	end,
	Client = function(Context)
		local Out, In = Storage:WaitForChild("Out"), Storage:WaitForChild("In")
		local Kept, Taken = Out:WaitForChild("Item"), In:WaitForChild("Item")
		local Left = Out:WaitForChild("Left")
		Kept:WaitForChild("Root")
		Taken:WaitForChild("Root")
		In:WaitForChild("Left")
		local Mine = Instance.new("Folder")
		Kept.Parent = Mine
		Taken.Parent = Mine
		Storage:WaitForChild("Moved"):FireServer()
		Frames(20)
		print("out", Out.Parent, Left.Parent == Out, Kept.Parent == Mine, Kept.PrimaryPart ~= nil, #Kept:GetChildren())
		print("in", In.Parent, Taken.Parent, #Taken:GetChildren())
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "client print: out nil true true true 1"), "{lines:?}");
    assert!(has(&lines, "client print: in nil nil 0"), "{lines:?}");
}

/// Remote events each way: OnServerEvent gets the player first; the arguments arrive as the call left them (a table, a
/// buffer, an instance the client has, nil for one it lacks); the wrong side's calls raise with the measured texts;
/// events that reach a remote nothing listens to wait for its first connection
#[test]
fn remote_events_cross_each_way() {
    let summary = run_pair(
        "remotes",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
return {
	Server = function(Context)
		local Remote = Instance.new("RemoteEvent")
		Remote.Name = "Remote"
		Remote.Parent = Storage
		local Late = Instance.new("RemoteEvent")
		Late.Name = "Late"
		Late.Parent = Storage
		local Shared = Instance.new("Part")
		Shared.Name = "Shared"
		Shared.Parent = workspace
		local Hidden = Instance.new("Part")
		Hidden.Parent = game:GetService("ServerStorage")
		Remote.OnServerEvent:Connect(function(Player, Text, Table)
			print("server got", Player.Name, Text, Table.a, Table[1])
			local Data = { 1, 2, x = 3 }
			Remote:FireClient(Player, Data, buffer.fromstring("ab"), Shared, Hidden, nil)
			Data[1] = 9
		end)
		print("server FireServer", pcall(Remote.FireServer, Remote))
		-- (before the join nobody is there to get it; after it the client's Late waits for a connection)
		Late:FireAllClients(0)
		game:GetService("Players").PlayerAdded:Wait()
		task.wait()
		for Index = 1, 3 do
			Late:FireAllClients(Index)
		end
	end,
	Client = function(Context)
		local Remote = Storage:WaitForChild("Remote")
		Remote.OnClientEvent:Connect(function(...)
			local Data, Buffer, Shared, Hidden = ...
			print("client got", Data[1], Data[2], Data.x, buffer.tostring(Buffer), Shared and Shared.Name, Hidden, select("#", ...))
		end)
		print("client FireClient", pcall(Remote.FireClient, Remote, game.Players.LocalPlayer))
		print("client connect", pcall(function() Remote.OnServerEvent:Connect(print) end))
		Remote:FireServer("hello", { a = 1 })
		for _ = 1, 10 do
			RunService.Heartbeat:Wait()
		end
		local Got = {}
		Storage.Late.OnClientEvent:Connect(function(Index)
			table.insert(Got, Index)
		end)
		Storage.Late.OnClientEvent:Connect(function(Index)
			table.insert(Got, "second " .. Index)
		end)
		RunService.Heartbeat:Wait()
		print("late", table.concat(Got, " "))
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "server print: server FireServer false FireServer can only be called from the client"), "{lines:?}");
    assert!(has(&lines, "client print: client FireClient false FireClient can only be called from the server"), "{lines:?}");
    assert!(has(&lines, "client print: client connect false OnServerEvent can only be used on the server"), "{lines:?}");
    assert!(has(&lines, "server print: server got Player hello 1 nil"), "{lines:?}");
    assert!(has(&lines, "client print: client got 1 2 nil ab Shared nil 5"), "{lines:?}");
    assert!(has(&lines, "client print: late 1 2 3"), "{lines:?}");
}

/// A SharedTable sent through a remote arrives as nil, each way, as a client and its server measured (Studio 0.748, two runs:
/// loopback/wire.rs): alone, and inside a table, where it leaves a hole in an array and drops its dictionary entry. On main,
/// where SharedTable was a Lua table, it arrived as a copied table.
#[test]
fn shared_tables_cross_remotes_as_nil_each_way() {
    let summary = run_pair(
        "shared-table-remotes",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local function Show(...)
	local Alone, Array, Dictionary = ...
	return `{tostring(Alone)} [{tostring(Array[1])} {tostring(Array[2])} {tostring(Array[3])}] [{tostring(Dictionary.s)} {tostring(Dictionary.n)}] {select("#", ...)}`
end
return {
	Server = function(Context)
		local Remote = Instance.new("RemoteEvent")
		Remote.Name = "SharedTables"
		Remote.Parent = Storage
		Remote.OnServerEvent:Connect(function(Player, ...)
			print("server got", Show(...))
			local S = SharedTable.new({ x = 1 })
			Remote:FireClient(Player, S, { 1, S, 3 }, { s = S, n = 2 })
		end)
	end,
	Client = function(Context)
		local Remote = Storage:WaitForChild("SharedTables")
		Remote.OnClientEvent:Connect(function(...)
			print("client got", Show(...))
		end)
		local S = SharedTable.new({ x = 1 })
		Remote:FireServer(S, { 1, S, 3 }, { s = S, n = 2 })
		for _ = 1, 10 do
			RunService.Heartbeat:Wait()
		end
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "server print: server got nil [1 nil 3] [nil 2] 3"), "{lines:?}");
    assert!(has(&lines, "client print: client got nil [1 nil 3] [nil 2] 3"), "{lines:?}");
}

/// What a table's copy over a remote decides, each way: of two number keys of the same text the one the sender's loop meets last, and
/// neither when that one's value doesn't arrive; each datatype after them in its own place; a subnormal as it is; and a byte for each
/// value of an array that doesn't arrive, over an UnreliableRemoteEvent's 1,000 (Roblox 0.751, a server and its client alike:
/// tools/parity/probes/loopback/remote_table_edges.luau).
#[test]
fn a_tables_values_cross_remotes_in_their_own_places() {
    let summary = run_pair(
        "remote-table-edges",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local function Name(Value)
	return if typeof(Value) == "Color3" then `C{math.round(Value.R * 10)}` elseif typeof(Value) == "UDim" then `U{Value.Offset}` else tostring(Value)
end
local function C(Number) return Color3.new(Number / 10, 0, 0) end
-- (the values under the key met first and the one met last)
local function Two(First, Last)
	local Keys = {}
	for Key in { [1.2] = true, [1.8] = true } do table.insert(Keys, Key) end
	return { [Keys[1]] = First, [Keys[2]] = Last }
end
local function Send(Fire, Loose)
	Fire("datatypes", { Two(C(1), C(2)), C(3), UDim.new(0, 4) })
	Fire("lost first", { Two(SharedTable.new(), C(2)), C(3), UDim.new(0, 4) })
	Fire("lost last", { Two(C(1), print), C(3), UDim.new(0, 4) })
	Fire("lost last object", { Two(C(1), RaycastParams.new()), C(3), UDim.new(0, 4) })
	local Sub = { 5e-324, x = nil }
	Fire("subnormal", { Sub, { s = 5e-324 }, 5e-324 })
	Loose(table.create(997, print))
	Loose(table.create(998, print))
end
local function Got(Case, Value)
	if Case == "subnormal" then
		print("got", Case, Value[1][1] == 5e-324, Value[2].s == 5e-324, Value[3] > 0)
	else
		print("got", Case, Name(Value[1]["1"]), Name(Value[2]), Name(Value[3]))
	end
end
return {
	Server = function(Context)
		local Remote, Loose = Instance.new("RemoteEvent"), Instance.new("UnreliableRemoteEvent")
		Remote.Name, Loose.Name = "Edges", "Loose"
		Loose.OnServerEvent:Connect(function() print("got an array") end)
		Remote.OnServerEvent:Connect(function(Player, Case, Value)
			Got(Case, Value)
			if Case == "subnormal" then
				Send(function(...) Remote:FireClient(Player, ...) end, function(...) Loose:FireClient(Player, ...) end)
			end
		end)
		Loose.Parent, Remote.Parent = Storage, Storage
	end,
	Client = function(Context)
		local Loose, Remote = Storage:WaitForChild("Loose"), Storage:WaitForChild("Edges")
		Loose.OnClientEvent:Connect(function() print("got an array") end)
		Remote.OnClientEvent:Connect(Got)
		Send(function(...) Remote:FireServer(...) end, function(...) Loose:FireServer(...) end)
		for _ = 1, 15 do task.wait() end
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:#?}");
    for side in ["server", "client"] {
        for got in ["datatypes C2 C3 U4", "lost first C2 C3 U4", "lost last nil C3 U4", "lost last object nil C3 U4", "subnormal true true true"] {
            assert!(has(&lines, &format!("{side} print: got {got}")), "{side}: {got}\n{lines:#?}");
        }
        assert_eq!(lines.iter().filter(|line| line.as_str() == format!("{side} print: got an array")).count(), 1, "{side}\n{lines:#?}");
        assert!(lines.iter().any(|line| line.starts_with(side) && line.contains("Payload went over by: 1 bytes")), "{side}\n{lines:#?}");
    }
}

/// Colliding numeric/string dictionary keys with nested datatypes, non-sendable userdata (`SharedTable`,
/// `RaycastParams`), and fast-path tables are sent as separate arguments so each table is captured
/// independently, keeping sibling and tail objects aligned, leaving no entry for keys of the same text when the
/// last of them holds an unsupported value (tools/parity/probes/loopback/remote_table_edges.luau), pruning a
/// dictionary's unsupported values before `UnreliableRemoteEvent`'s 1000-byte check, and invoking key
/// `__tostring` once, each way.
#[test]
fn remote_tables_preserve_object_alignment_and_prune_unsupported_values_each_way() {
    let summary = run_pair(
        "remote-copier-fallback",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local function Send(Reliable, Unreliable, Player)
	local Hits = 0
	local Key1 = setmetatable({}, { __tostring = function() Hits += 1 return "k1" end })
	local Key2 = setmetatable({}, { __tostring = function() Hits += 1 return "k2" end })
	local A1 = { { [1.2] = Color3.new(1, 0, 0), [1.8] = Color3.new(0, 1, 0) }, Enum.Material.Wood }
	local A2 = { { [2] = Color3.new(0, 0, 1), ["2"] = CFrame.new(1, 2, 3) }, CFrame.new(3, 4, 5) }
	local A3 = { { [1.2] = { Color3.new(1, 0, 0) }, [1.8] = 42 }, BrickColor.new("Really red") }
	local A4 = { { [1.8] = { Color3.new(0, 1, 0) }, [1.2] = 99 }, BrickColor.new("Really red") }
	-- (A5 to A8 and A10's third: the last of the two keys, as they are written, holds what doesn't arrive, and no entry does)
	local A5 = { { [1.2] = "keepA", [1.8] = SharedTable.new({ x = 1 }) }, Enum.Material.Wood }
	local A6 = { { [1.8] = "keepB", [1.2] = SharedTable.new({ x = 2 }) }, Enum.Material.Wood }
	local A7 = { { [1.2] = Color3.new(1, 0, 0), [1.8] = RaycastParams.new() }, CFrame.new(3, 4, 5) }
	local A8 = { { [1.8] = Color3.new(0, 1, 0), [1.2] = RaycastParams.new() }, CFrame.new(3, 4, 5) }
	local A9 = { Color3.new(1, 0, 0), SharedTable.new(), RaycastParams.new(), Enum.Material.Wood }
	local A10 = { { [42] = CFrame.new(7, 8, 9) }, { [1.2] = "a", [1.8] = "b" }, { [1.2] = Color3.new(1, 0, 0), [1.8] = print }, Enum.Material.Wood }
	local Single1 = { { SharedTable.new() }, { [Key1] = 1 }, Enum.Material.Wood }
	local Single2 = { { [1.2] = Color3.new(1, 0, 0), [1.8] = Color3.new(0, 1, 0) }, { [Key2] = 1 }, Enum.Material.Wood }
	local EmptyDict = { [string.rep("x", 995)] = SharedTable.new({ a = 1 }) }
	if Player then
		Reliable:FireClient(Player, A1, A2, A3, A4, A5, A6, A7, A8, A9, A10, Enum.Material.Wood, CFrame.new(3, 4, 5), { BrickColor.new("Really red") }, Single1, Single2)
		Unreliable:FireClient(Player, "dict", EmptyDict)
	else
		Reliable:FireServer(A1, A2, A3, A4, A5, A6, A7, A8, A9, A10, Enum.Material.Wood, CFrame.new(3, 4, 5), { BrickColor.new("Really red") }, Single1, Single2)
		Unreliable:FireServer("dict", EmptyDict)
	end
	print("tostring", Hits)
end
local function Check(Side, A1, A2, A3, A4, A5, A6, A7, A8, A9, A10, Wood, Cf, Brick, Single1, Single2)
	assert(typeof(A1[1]["1"]) == "Color3" and A1[2] == Enum.Material.Wood)
	assert((A2[1]["2"] == Color3.new(0, 0, 1) or A2[1]["2"] == CFrame.new(1, 2, 3)) and A2[2] == CFrame.new(3, 4, 5))
	assert((A3[1]["1"] == 42 or (type(A3[1]["1"]) == "table" and A3[1]["1"][1] == Color3.new(1, 0, 0))) and A3[2] == BrickColor.new("Really red"))
	assert((A4[1]["1"] == 99 or (type(A4[1]["1"]) == "table" and A4[1]["1"][1] == Color3.new(0, 1, 0))) and A4[2] == BrickColor.new("Really red"))
	assert(A5[1]["1"] == nil and A5[2] == Enum.Material.Wood)
	assert(A6[1]["1"] == nil and A6[2] == Enum.Material.Wood)
	assert(A7[1]["1"] == nil and A7[2] == CFrame.new(3, 4, 5))
	assert(A8[1]["1"] == nil and A8[2] == CFrame.new(3, 4, 5))
	assert(A9[1] == Color3.new(1, 0, 0) and A9[2] == nil and A9[3] == nil and A9[4] == Enum.Material.Wood)
	assert(A10[1]["42"] == CFrame.new(7, 8, 9) and (A10[2]["1"] == "a" or A10[2]["1"] == "b") and A10[3]["1"] == nil and A10[4] == Enum.Material.Wood)
	assert(Wood == Enum.Material.Wood and Cf == CFrame.new(3, 4, 5) and Brick[1] == BrickColor.new("Really red"))
	assert(next(Single1[1]) == nil and Single1[2]["<Table> (k1)"] == 1 and Single1[3] == Enum.Material.Wood)
	assert(typeof(Single2[1]["1"]) == "Color3" and Single2[2]["<Table> (k2)"] == 1 and Single2[3] == Enum.Material.Wood)
	print(Side .. " reliable ok")
end
return {
	Server = function()
		local Reliable = Instance.new("RemoteEvent")
		Reliable.Name, Reliable.Parent = "Reliable", Storage
		local Unreliable = Instance.new("UnreliableRemoteEvent")
		Unreliable.Name, Unreliable.Parent = "Unreliable", Storage
		Reliable.OnServerEvent:Connect(function(Player, ...)
			Check("server", ...)
			Send(Reliable, Unreliable, Player)
		end)
		Unreliable.OnServerEvent:Connect(function(_, Tag, Value)
			print("server unreliable", Tag, next(Value) == nil)
		end)
	end,
	Client = function()
		local Reliable = Storage:WaitForChild("Reliable")
		local Unreliable = Storage:WaitForChild("Unreliable")
		Reliable.OnClientEvent:Connect(function(...)
			Check("client", ...)
		end)
		Unreliable.OnClientEvent:Connect(function(Tag, Value)
			print("client unreliable", Tag, next(Value) == nil)
		end)
		Send(Reliable, Unreliable)
		for _ = 1, 10 do
			RunService.Heartbeat:Wait()
		end
		print("@done")
	end,
}
"##,
        None,
        &["--physics", "off"],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    for wanted in [
        "client print: tostring 2",
        "server print: server reliable ok",
        "server print: server unreliable dict true",
        "server print: tostring 2",
        "client print: client reliable ok",
        "client print: client unreliable dict true",
    ] {
        assert!(has(&lines, wanted), "{wanted}: {lines:?}");
    }
    assert!(!lines.iter().any(|line| line.contains("warn:") || line.contains("error:")), "{lines:?}");
}

/// Over remotes, each way: Axes, Faces, PathWaypoint, SecurityCapabilities and the sequence keypoints arrive with the same text,
/// alone and in a table, a key with a client's own type name arrives so named, and a key whose `__tostring` fails raises from
/// the sending call and sends nothing; an error a RemoteFunction's callback raises before it first yields is logged on the
/// callback's side as an uncaught error is, one after a yield is not (measured, a 0.747 play session's server and client:
/// tools/parity/probes/loopback/remote_keys.luau, remote_callback_errors.luau). On main those values arrived as nil, the key as
/// `<Table> ()`, and the server logged nothing.
#[test]
fn remotes_carry_proxy_values_and_callbacks_log_their_errors() {
    let summary = run_pair(
        "remote-proxies-and-errors",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local function Values()
	return Axes.new(Enum.Axis.X, Enum.NormalId.Top), Faces.new(Enum.NormalId.Top, Enum.NormalId.Back),
		PathWaypoint.new(Vector3.new(1, 2, 3), Enum.PathWaypointAction.Jump, "label"),
		SecurityCapabilities.new(Enum.SecurityCapability.UI, Enum.SecurityCapability.Basic), ColorSequenceKeypoint.new(0.5, Color3.new(0, 0, 1)),
		{ W = NumberSequenceKeypoint.new(0.5, 2, 0.25), [CFrame.new()] = Faces.new(Enum.NormalId.Left) }
end
local function Show(...)
	local Parts = {}
	for Index = 1, select("#", ...) do
		local Value = select(Index, ...)
		if type(Value) == "table" then
			local Keys = {}
			for Key, Item in Value do
				table.insert(Keys, `{Key}={typeof(Item)} {Item}`)
			end
			table.sort(Keys)
			Value = table.concat(Keys, ",")
		end
		table.insert(Parts, `{typeof(Value)} {Value}`)
	end
	return table.concat(Parts, " | ")
end
local Failing = setmetatable({}, { __tostring = function() return nil end })
return {
	Server = function(Context)
		local Remote = Instance.new("RemoteEvent")
		Remote.Name = "Values"
		Remote.Parent = Storage
		local Callback = Instance.new("RemoteFunction")
		Callback.Name = "Callback"
		Callback.OnServerInvoke = function(_, Kind)
			if Kind == "later" then
				task.wait()
				error("failed later", 0)
			end
			error("callback failed", 0)
		end
		Callback.Parent = Storage
		Remote.OnServerEvent:Connect(function(Player, ...)
			print("server got", Show(...))
			Remote:FireClient(Player, Values())
			print("server sent", pcall(Remote.FireClient, Remote, Player, { [Failing] = 1 }))
		end)
	end,
	Client = function(Context)
		local Remote = Storage:WaitForChild("Values")
		local Callback = Storage:WaitForChild("Callback")
		Remote.OnClientEvent:Connect(function(...)
			print("client got", Show(...))
		end)
		Remote:FireServer(Values())
		print("client sent", pcall(Remote.FireServer, Remote, { [Failing] = 1 }))
		print("invoked", pcall(Callback.InvokeServer, Callback, "now"))
		print("invoked", pcall(Callback.InvokeServer, Callback, "later"))
		for _ = 1, 10 do
			RunService.Heartbeat:Wait()
		end
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    let got = "got Axes X, Y | Faces Top, Back | PathWaypoint {1, 2, 3}, Jump, label | SecurityCapabilities Basic | UI | ColorSequenceKeypoint 0.5 0 0 1 0  | string <CoordinateFrame> (0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1)=Faces Left,W=NumberSequenceKeypoint 0.5 2 0.25 ";
    assert!(has(&lines, &format!("server print: server {got}")), "{lines:?}");
    assert!(has(&lines, &format!("client print: client {got}")), "{lines:?}");
    assert!(has(&lines, "server print: server sent false '__tostring' must return a string"), "{lines:?}");
    assert!(has(&lines, "client print: client sent false '__tostring' must return a string"), "{lines:?}");
    assert!(has(&lines, "client print: invoked false callback failed"), "{lines:?}");
    assert!(has(&lines, "client print: invoked false failed later"), "{lines:?}");
    assert!(has(&lines, "server error: callback failed"), "{lines:?}");
    assert!(!lines.iter().any(|line| line.contains("error: failed later")), "{lines:?}");
}

/// An InstanceHandle crosses a remote as the receiver's own (measured, Studio 0.748, a play session's server and client:
/// tools/parity/probes/loopback/remote_instance_handles.luau, loopback/wire.rs): a new handle of the receiver's copy, or of
/// none when the receiver lacks the instance, alone and in a table, each way, a key named `<InstanceRef> (Name)`; and an
/// attribute holding an instance or a handle reaches the client as a handle of its copy, or of none (loopback/replicate.rs),
/// set before the join and after. On main a handle arrived as nil and the attribute held the server's instance.
#[test]
fn instance_handles_cross_remotes_and_attributes_as_the_receivers_own() {
    let summary = run_pair(
        "instance-handle-remotes",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local function Show(Value)
	if typeof(Value) ~= "InstanceHandle" then
		return typeof(Value)
	end
	local Got = Value:Get()
	return if Got then Got.Name else "none"
end
local function Shows(Alone, List, Keyed)
	return Show(Alone) .. " [" .. Show(List[1]) .. " " .. Show(List[2]) .. "] " .. tostring(next(Keyed))
end
local function Attributes(Holder)
	local Names = {}
	for Name, Value in Holder:GetAttributes() do
		table.insert(Names, Name .. "=" .. Show(Value))
	end
	table.sort(Names)
	return table.concat(Names, " ")
end
return {
	Server = function(Context)
		local Shared = Instance.new("Part")
		Shared.Name = "Shared"
		Shared.Parent = workspace
		local Mine = Instance.new("Folder")
		Mine.Name = "ServerOnly"
		Mine.Parent = game:GetService("ServerStorage")
		local Joined = Instance.new("Folder")
		Joined.Name = "Joined"
		Joined:SetAttribute("Shared", InstanceHandle.new(Shared))
		Joined:SetAttribute("Own", Mine)
		Joined:SetAttribute("Empty", InstanceHandle.new(nil))
		Joined.Parent = Storage
		local Later = Instance.new("Folder")
		Later.Name = "Later"
		Later.Parent = Storage
		local Remote = Instance.new("RemoteEvent")
		Remote.Name = "Handles"
		Remote.Parent = Storage
		Remote.OnServerEvent:Connect(function(Player, ...)
			print("server got", Shows(...))
			Later:SetAttribute("Shared", Shared)
			Later:SetAttribute("Own", InstanceHandle.new(Mine))
			Remote:FireClient(Player, InstanceHandle.new(Shared), { InstanceHandle.new(Mine), InstanceHandle.new(nil) }, { [InstanceHandle.new(Shared)] = 1 })
		end)
	end,
	Client = function(Context)
		local Remote = Storage:WaitForChild("Handles")
		print("client joined", Attributes(Storage:WaitForChild("Joined")))
		Remote.OnClientEvent:Connect(function(...)
			print("client got", Shows(...))
		end)
		local Mine = Instance.new("Folder")
		Mine.Name = "ClientOnly"
		Mine.Parent = Storage
		Remote:FireServer(InstanceHandle.new(workspace:WaitForChild("Shared")), { InstanceHandle.new(Mine), InstanceHandle.new(nil) }, { [InstanceHandle.new(Mine)] = 1 })
		for _ = 1, 10 do
			RunService.Heartbeat:Wait()
		end
		print("client later", Attributes(Storage.Later))
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "client print: client joined Empty=none Own=none Shared=Shared"), "{lines:?}");
    assert!(has(&lines, "server print: server got Shared [none none] <InstanceRef> (ClientOnly)"), "{lines:?}");
    assert!(has(&lines, "client print: client got Shared [none none] <InstanceRef> (Shared)"), "{lines:?}");
    assert!(has(&lines, "client print: client later Own=none Shared=Shared"), "{lines:?}");
}

/// A User crosses a remote as one of the same text that a method takes for the same user, alone and in a table, a key named `<User>
/// (text)`, and the server's Player.User carries the player's user id where the client's in a place with no GameId does not
/// (tools/parity/probes/loopback/user_remotes.luau). On main a User (Player.User) arrived as nil.
#[test]
fn users_cross_remotes() {
    let summary = run_pair(
        "user-remotes",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local Players = game:GetService("Players")
local function Show(Value)
	return if typeof(Value) == "User" then `{Value} {Players:GetPlayerByUserId(Value) ~= nil}` else typeof(Value)
end
local function Shows(Own, Made, Read, List, Keyed)
	return `{Show(Own)} | {Show(Made)} | {Show(Read)} | {Show(List[1])} | {next(Keyed)}`
end
local function Sent(Player)
	local Made = User.fromId(Player.UserId, Enum.DomainType:FromValue(3), 7)
	return Player.User, Made, User.fromString(Made:ToString()), { Made }, { [Made] = 1 }
end
return {
	Server = function(Context)
		local Remote = Instance.new("RemoteEvent")
		Remote.Name = "Users"
		Remote.Parent = Storage
		Remote.OnServerEvent:Connect(function(Player, ...)
			print("server got", Shows(...))
			Remote:FireClient(Player, Sent(Player))
		end)
	end,
	Client = function(Context)
		local Remote = Storage:WaitForChild("Users")
		Remote.OnClientEvent:Connect(function(...)
			print("client got", Shows(...))
			print("@done")
		end)
		Remote:FireServer(Sent(Players.LocalPlayer))
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    let rest = "U1.AwAAAAAAAAAHAAAAAAAAAAE true | U1.AwAAAAAAAAAHAAAAAAAAAAE false | U1.AwAAAAAAAAAHAAAAAAAAAAE true | <User> (U1.AwAAAAAAAAAHAAAAAAAAAAE)";
    assert!(has(&lines, &format!("server print: server got U1.AQAAAAAAAAAAAAAAAAAAAAA false | {rest}")), "{lines:?}");
    assert!(has(&lines, &format!("client print: client got U1.AQAAAAAAAAAAAAAAAAAAAAA true | {rest}")), "{lines:?}");
}

/// A remote copies a table once for each place it appears, as Roblox does (a 0.747 session carried one table of 1,000
/// numbers held 1,000 times each way, and an UnreliableRemoteEvent's warning counted every byte of it), and r-engine stops a copy
/// past its guard (lua/bindable.rs `COPY_VALUES`) at the sender with its own error. The big table holds 200 references to a
/// table of 100,000 functions first (functions arrive as nil, so their slots make nothing) and then 100,000 references to a
/// table of 100,000 numbers, 10^10 numbers without the guard: FireServer, an unreliable FireServer, InvokeServer, a
/// callback's results and FireClient raise the guard's error before a number is copied. A copy below it arrives whole.
#[test]
fn remotes_stop_at_rees_guard_on_a_table_copied_for_each_place_it_appears() {
    let summary = run_pair(
        "remote-breadth",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local function Huge()
	local Functions = table.create(100000, print)
	local Numbers = table.create(100000, 1)
	local Value = table.create(100200)
	for Index = 1, 200 do
		Value[Index] = Functions
	end
	for Index = 201, 100200 do
		Value[Index] = Numbers
	end
	return Value
end
return {
	Server = function(Context)
		local Event = Instance.new("RemoteEvent")
		Event.Name = "Breadth"
		Event.Parent = Storage
		local Unreliable = Instance.new("UnreliableRemoteEvent")
		Unreliable.Name = "BreadthUnreliable"
		Unreliable.Parent = Storage
		local Call = Instance.new("RemoteFunction")
		Call.Name = "BreadthCall"
		Call.OnServerInvoke = function(_, Value)
			if Value == "huge" then
				return Huge()
			end
			return #Value
		end
		Call.Parent = Storage
		Event.OnServerEvent:Connect(function(Player, Value)
			print("got", #Value, #Value[#Value], Value[1] ~= Value[2])
			print("client huge", pcall(Event.FireClient, Event, Player, Huge()))
		end)
	end,
	Client = function(Context)
		local Event = Storage:WaitForChild("Breadth")
		local Unreliable = Storage:WaitForChild("BreadthUnreliable")
		local Call = Storage:WaitForChild("BreadthCall")
		print("server huge", pcall(Event.FireServer, Event, Huge()))
		print("unreliable huge", pcall(Unreliable.FireServer, Unreliable, Huge()))
		print("invoke huge", pcall(Call.InvokeServer, Call, Huge()))
		print("invoke result huge", pcall(Call.InvokeServer, Call, "huge"))
		print("invoke fan", pcall(Call.InvokeServer, Call, table.create(300, table.create(1000, 1))))
		Event:FireServer(table.create(300, table.create(1000, 1)))
		for _ = 1, 10 do
			task.wait()
		end
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    let past = crate::lua::bindable::too_large(crate::lua::bindable::COPY_VALUES, "values");
    for wanted in [
        format!("client print: server huge false {past}"),
        format!("client print: unreliable huge false {past}"),
        format!("client print: invoke huge false {past}"),
        format!("client print: invoke result huge false {past}"),
        "client print: invoke fan true 300".into(),
        "server print: got 300 1000 true".into(),
        format!("server print: client huge false {past}"),
    ] {
        assert!(has(&lines, &wanted), "{wanted}: {lines:?}");
    }
}

/// A remote's tables are walked on the Lua stack as an event's are (bindable.rs `nested_height`), from the call's frame:
/// `self` and the arguments (the player among them for FireClient), a callback's results alone. So a dictionary nests half
/// as deep as an array, each further argument takes a level, and a callback may return an array 300 deep (measured each
/// way in a 0.747 play session, tools/parity/probes/loopback/remote_nesting.luau); 100,000 levels raise the same error
#[test]
fn remotes_refuse_tables_nested_past_the_lua_stack() {
    let summary = run_pair(
        "remote-depth",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local function Nest(Depth, Key)
	local Root = {}
	local At = Root
	for _ = 2, Depth do
		local Inner = {}
		At[Key or 1] = Inner
		At = Inner
	end
	return Root
end
local function Height(Value)
	local Count = 0
	while type(Value) == "table" do
		Count += 1
		Value = Value[1]
	end
	return Count
end
return {
	Server = function(Context)
		local Event = Instance.new("RemoteEvent")
		Event.Name = "Depth"
		Event.Parent = Storage
		local Call = Instance.new("RemoteFunction")
		Call.Name = "DepthCall"
		Call.OnServerInvoke = function(_, Depth)
			return Nest(Depth)
		end
		Call.Parent = Storage
		local Ready = Instance.new("RemoteEvent")
		Ready.Name = "Ready"
		Ready.Parent = Storage
		local Player = Ready.OnServerEvent:Wait()
		print("client dict 149", pcall(Event.FireClient, Event, Player, Nest(149, "a")))
		print("client dict 150", pcall(Event.FireClient, Event, Player, Nest(150, "a")))
		print("all 299", pcall(Event.FireAllClients, Event, Nest(299)))
		print("all 300", pcall(Event.FireAllClients, Event, Nest(300)))
		print("client 100000", pcall(Event.FireClient, Event, Player, Nest(100000)))
	end,
	Client = function(Context)
		local Event = Storage:WaitForChild("Depth")
		local Call = Storage:WaitForChild("DepthCall")
		print("server dict 150", pcall(Event.FireServer, Event, Nest(150, "a")))
		print("server dict 151", pcall(Event.FireServer, Event, Nest(151, "a")))
		print("server 2nd 298", pcall(Event.FireServer, Event, 1, Nest(298)))
		print("server 2nd 299", pcall(Event.FireServer, Event, 1, Nest(299)))
		print("invoke arg 300", pcall(Call.InvokeServer, Call, Nest(300)))
		print("invoke 300", pcall(function() return Height(Call:InvokeServer(300)) end))
		print("invoke 301", pcall(function() return Height(Call:InvokeServer(301)) end))
		print("server 100000", pcall(Event.FireServer, Event, Nest(100000)))
		Storage:WaitForChild("Ready"):FireServer()
		for _ = 1, 10 do
			task.wait()
		end
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    let deep = "Max lua stack size reached";
    for wanted in [
        "client print: server dict 150 true".to_string(),
        format!("client print: server dict 151 false {deep}"),
        "client print: server 2nd 298 true".into(),
        format!("client print: server 2nd 299 false {deep}"),
        format!("client print: invoke arg 300 false {deep}"),
        "client print: invoke 300 true 300".into(),
        format!("client print: invoke 301 false {deep}"),
        format!("client print: server 100000 false {deep}"),
        "server print: client dict 149 true".into(),
        format!("server print: client dict 150 false {deep}"),
        "server print: all 299 true".into(),
        format!("server print: all 300 false {deep}"),
        format!("server print: client 100000 false {deep}"),
    ] {
        assert!(has(&lines, &wanted), "{wanted}: {lines:?}");
    }
}

/// RemoteFunction both ways: results and nils kept, the callback's error raised in the caller with its position, a call
/// that waits for the callback to be set; when the player leaves the server's InvokeClient calls raise, and no call is
/// left held by either side
#[test]
fn remote_functions_answer_and_nothing_is_left_waiting() {
    let summary = run_pair(
        "invokes",
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function(Context)
		local Function = Instance.new("RemoteFunction")
		Function.Name = "Function"
		Function.OnServerInvoke = function(Player, Kind)
			if Kind == "error" then
				error("server failed")
			end
			task.wait(0.05)
			return Kind, nil, Player.Name
		end
		Function.Parent = Storage
		local Later = Instance.new("RemoteFunction")
		Later.Name = "Later"
		Later.Parent = Storage
		task.delay(0.2, function()
			Later.OnServerInvoke = function(_, Value)
				return Value * 2
			end
		end)
		local Stuck = Instance.new("RemoteFunction")
		Stuck.Name = "Stuck"
		Stuck.Parent = Storage
		task.wait(0.4)
		task.spawn(function()
			print("stuck", pcall(Stuck.InvokeClient, Stuck, Context.Player))
		end)
		task.wait(0.1)
		Context.Leave()
		task.wait(0.1)
		print("@done")
	end,
	Client = function(Context)
		local Function = Storage:WaitForChild("Function")
		Storage:WaitForChild("Stuck").OnClientInvoke = function()
			task.wait(100)
		end
		print("ok", select("#", Function:InvokeServer("plain")), Function:InvokeServer("plain"))
		local Ok, Message = pcall(Function.InvokeServer, Function, "error")
		print("error", Ok, (string.gsub(Message, "^.-:%d+: ", "<position>: ")))
		print("later", Storage:WaitForChild("Later"):InvokeServer(21))
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "client print: ok 3 plain nil Player"), "{lines:?}");
    assert!(has(&lines, "client print: error false <position>: server failed"), "{lines:?}");
    assert!(has(&lines, "client print: later 42"), "{lines:?}");
    assert!(has(&lines, "server print: stuck false Player Player disconnected during remote call to ReplicatedStorage.Stuck"), "{lines:?}");
}


/// With no harness a loopback run boots both sides from the place's own scripts: the server's Scripts (Legacy under
/// ServerScriptService and Workspace, Server-context anywhere), the client's LocalScripts (ReplicatedFirst, StarterPlayerScripts'
/// copies in PlayerScripts) and Client-context Scripts; each once per side, a shared module once per side, and a script on the
/// wrong side never (a Legacy Script in ServerStorage, a LocalScript in ReplicatedStorage)
#[test]
fn a_place_boots_both_sides_from_its_own_scripts() {
    let root = scratch("boot");
    for (path, text) in [
        ("ReplicatedStorage/Shared/Counter.luau", "local Count = 0 return { Bump = function() Count += 1 return Count end }"),
        ("ServerScriptService/Main.server.luau", "local Counter = require(game:GetService('ReplicatedStorage').Shared.Counter) print('server main', game:GetService('RunService'):IsServer(), Counter.Bump())"),
        ("Workspace/Spinner.server.luau", "print('workspace script', game:GetService('RunService'):IsServer())"),
        ("ServerStorage/Stored.server.luau", "print('WRONG: a ServerStorage script ran')"),
        ("ReplicatedStorage/Stray.client.luau", "print('WRONG: a LocalScript in ReplicatedStorage ran')"),
        ("ReplicatedFirst/First.client.luau", "print('client first', game:GetService('RunService'):IsClient())"),
        ("StarterPlayer/StarterPlayerScripts/Main.client.luau", "local Counter = require(game:GetService('ReplicatedStorage').Shared.Counter) print('client main', Counter.Bump(), script.Parent.ClassName) task.wait(0.1) print('@done')"),
    ] {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let summary = run_project("--roots", &root, "1");
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    for wanted in ["server print: server main true 1", "server print: workspace script true", "client print: client first true", "client print: client main 1 PlayerScripts"] {
        assert_eq!(lines.iter().filter(|line| *line == wanted).count(), 1, "{wanted}: {lines:?}");
    }
    assert!(!lines.iter().any(|line| line.contains("WRONG")), "{lines:?}");
}

/// With no harness a loopback run starts a Rojo project's scripts where a 0.747 play session starts the place `rojo build` 7.6.1
/// makes of it (Roblox, a LocalScript L and a Legacy, Client and Server Script G, C and S in each container, the RunContexts
/// by meta files; two captures alike): the server's Server Scripts anywhere (ServerStorage and the Starter containers too) and its
/// Legacy ones under the Workspace and ServerScriptService; the client's Client Scripts anywhere (StarterPlayerScripts' in place and
/// as its PlayerScripts copy, StarterCharacterScripts', StarterGui's, StarterPack's), its LocalScripts under ReplicatedFirst and in
/// PlayerScripts, ReplicatedFirst's first. Each starts once. The session's player also spawns (offline, 125 frames into its join's
/// load: server.luau R.AppearanceWait), and its PlayerGui, Backpack and character copies of the Starter containers' scripts start then, by the
/// same rules. The client starts them in a session's order (loopback/mod.rs load_order: the same in every capture); the server's
/// differs between sessions of the file.
#[test]
fn a_rojo_place_boots_its_run_context_scripts_where_a_session_does() {
    let root = scratch("boot-run-context");
    let logger = "local Kind = script.ClassName if Kind == 'Script' then Kind ..= '/' .. script.RunContext.Name end print('start', script:GetFullName(), Kind)";
    let write = |path: &str, text: &str| write_file(&root, path, text);
    let containers = ["ReplicatedStorage", "ReplicatedFirst", "StarterPlayerScripts", "StarterCharacterScripts", "StarterGui", "StarterGui/Gui", "StarterPack", "Workspace", "Workspace/Inner", "ServerScriptService", "ServerStorage", "Lighting"];
    for container in containers {
        write(&format!("c/{container}/L.client.luau"), logger);
        write(&format!("c/{container}/G.server.luau"), logger);
        for (name, context) in [("C", "Client"), ("S", "Server")] {
            write(&format!("c/{container}/{name}.server.luau"), logger);
            write(&format!("c/{container}/{name}.meta.json"), &format!(r#"{{"properties": {{"RunContext": "{context}"}}}}"#));
        }
    }
    write("c/StarterGui/Gui/init.meta.json", r#"{"className": "ScreenGui"}"#);
    write(
        "default.project.json",
        r#"{"name": "Starts", "tree": {"$className": "DataModel",
            "ReplicatedStorage": {"$path": "c/ReplicatedStorage"}, "ReplicatedFirst": {"$path": "c/ReplicatedFirst"},
            "StarterPlayer": {"StarterPlayerScripts": {"$path": "c/StarterPlayerScripts"}, "StarterCharacterScripts": {"$path": "c/StarterCharacterScripts"}},
            "StarterGui": {"$path": "c/StarterGui"}, "StarterPack": {"$path": "c/StarterPack"}, "Workspace": {"$path": "c/Workspace"},
            "ServerScriptService": {"$path": "c/ServerScriptService"}, "ServerStorage": {"$path": "c/ServerStorage"}, "Lighting": {"$path": "c/Lighting"}}}"#,
    );
    let summary = run_project("--rojo", &root.join("default.project.json"), "3");
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    let started = |side: &str| -> Vec<String> { lines.iter().filter_map(|line| line.strip_prefix(&format!("{side} print: start "))).map(str::to_string).collect() };
    let sorted = |mut list: Vec<String>| {
        list.sort();
        list
    };
    let server = [
        "Lighting.S Script/Server", "Players.Player.Backpack.G Script/Legacy", "Players.Player.Backpack.S Script/Server",
        "Players.Player.PlayerGui.G Script/Legacy", "Players.Player.PlayerGui.Gui.G Script/Legacy", "Players.Player.PlayerGui.Gui.S Script/Server",
        "Players.Player.PlayerGui.S Script/Server", "ReplicatedFirst.S Script/Server", "ReplicatedStorage.S Script/Server", "ServerScriptService.G Script/Legacy",
        "ServerScriptService.S Script/Server", "ServerStorage.S Script/Server", "StarterGui.Gui.S Script/Server", "StarterGui.S Script/Server",
        "StarterPack.S Script/Server", "StarterPlayer.StarterCharacterScripts.S Script/Server", "StarterPlayer.StarterPlayerScripts.S Script/Server",
        "Workspace.G Script/Legacy", "Workspace.Inner.G Script/Legacy", "Workspace.Inner.S Script/Server", "Workspace.Player.G Script/Legacy",
        "Workspace.Player.S Script/Server", "Workspace.S Script/Server",
    ];
    assert_eq!(sorted(started("server")), server, "{lines:?}");
    let client = started("client");
    let player = lines.iter().find_map(|line| line.strip_prefix("client print: start Players.")).and_then(|rest| rest.split('.').next()).unwrap_or("?").to_string();
    // (two sessions' order, the same; the player's own name for the session's "Player")
    let wanted: Vec<String> = [
        "ReplicatedFirst.C Script/Client", "ReplicatedFirst.L LocalScript", "Workspace.Inner.C Script/Client", "StarterPlayer.StarterPlayerScripts.C Script/Client",
        "Players.Player.PlayerScripts.C Script/Client", "Players.Player.PlayerScripts.L LocalScript", "StarterPlayer.StarterCharacterScripts.C Script/Client",
        "StarterGui.Gui.C Script/Client", "ReplicatedStorage.C Script/Client", "Workspace.C Script/Client", "StarterGui.C Script/Client", "StarterPack.C Script/Client",
        "Lighting.C Script/Client", "Players.Player.Backpack.C Script/Client", "Players.Player.Backpack.L LocalScript", "Players.Player.PlayerGui.C Script/Client",
        "Players.Player.PlayerGui.Gui.C Script/Client", "Players.Player.PlayerGui.Gui.L LocalScript", "Players.Player.PlayerGui.L LocalScript",
        "Workspace.Player.C Script/Client", "Workspace.Player.L LocalScript",
    ]
    .iter()
    .map(|line| line.replace("Players.Player.", &format!("Players.{player}.")).replace("Workspace.Player.", &format!("Workspace.{player}.")))
    .collect();
    assert_eq!(client, wanted, "{lines:?}");
}

/// A respawn on the client, as a 0.747 client has it (parity-backlog probe/r-interface-U16, three sessions, Immediate and Deferred): the
/// removal of the old character stops its LocalScripts at once (Character still names it then): their Heartbeat handlers stop and
/// the new character script's bind of their action name calls none of their handlers; and CharacterAdded's handlers run before
/// the new character's LocalScripts start. Before, the old ones ran on (taking two Cancels at that bind) past the old model's
/// destroy a second later, and the new ones started first.
#[test]
fn a_respawn_stops_the_old_characters_local_scripts() {
    let root = scratch("respawn-scripts");
    let write = |path: &str, text: &str| write_file(&root, path, text);
    write(
        "c/StarterCharacterScripts/L.client.luau",
        r#"local Me = game:GetService("Players").LocalPlayer
local N = (Me:GetAttribute("N") or 0) + 1
Me:SetAttribute("N", N)
Me:SetAttribute("Seq", (Me:GetAttribute("Seq") or "") .. "S" .. N)
game:GetService("RunService").Heartbeat:Connect(function()
	Me:SetAttribute("Beat" .. N, (Me:GetAttribute("Beat" .. N) or 0) + 1)
end)
game:GetService("ContextActionService"):BindAction("CharAct", function(_, State)
	print("handler", N, State.Name)
	return Enum.ContextActionResult.Sink
end, false, Enum.KeyCode.E)
print("bound", N)
"#,
    );
    write(
        "c/ServerScriptService/Respawn.server.luau",
        r#"local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
Player.CanLoadCharacterAppearance = false
for _ = 1, 3 do
	Player:LoadCharacter()
	task.wait(0.5)
end
"#,
    );
    write(
        "c/StarterPlayerScripts/Watch.client.luau",
        r#"local Me = game:GetService("Players").LocalPlayer
Me.CharacterAdded:Connect(function()
	Me:SetAttribute("Seq", (Me:GetAttribute("Seq") or "") .. "A")
end)
task.wait(1.7)
local Before = { Me:GetAttribute("Beat1"), Me:GetAttribute("Beat2"), Me:GetAttribute("Beat3") }
task.wait(0.3)
print("old ones stopped", Me:GetAttribute("Beat1") == Before[1], Me:GetAttribute("Beat2") == Before[2], "new one runs", Me:GetAttribute("Beat3") ~= Before[3])
print("order", Me:GetAttribute("Seq"))
"#,
    );
    write(
        "default.project.json",
        r#"{"name": "Respawn", "tree": {"$className": "DataModel",
            "StarterPlayer": {"StarterPlayerScripts": {"$path": "c/StarterPlayerScripts"}, "StarterCharacterScripts": {"$path": "c/StarterCharacterScripts"}},
            "ServerScriptService": {"$path": "c/ServerScriptService"}}}"#,
    );
    let summary = run_project("--rojo", &root.join("default.project.json"), "2.5");
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    for n in 1..=3 {
        assert!(has(&lines, &format!("client print: bound {n}")), "{lines:?}");
    }
    assert!(!lines.iter().any(|line| line.contains("print: handler")), "{lines:?}");
    assert!(has(&lines, "client print: old ones stopped true true new one runs true"), "{lines:?}");
    // (each respawn's CharacterAdded handler, then its character's script)
    assert!(lines.iter().any(|line| line.starts_with("client print: order ") && line.ends_with("AS2AS3")), "{lines:?}");
}

/// Automatic R15 loads after death, with and without appearance (Studio 0.751, automatic_respawn_waits).
#[test]
fn keyboard_lifecycle_automatic_respawn_waits_for_appearance() {
    let summary = run_pair("automatic-respawn", r#"
return {
    Server = function()
        local Players = game:GetService("Players")
        local Player = Players.PlayerAdded:Wait()
        local Character = Player.Character or Player.CharacterAdded:Wait()
        for _, Case in {{0.5, true}, {1.25, true}, {0.5, false}} do
            local Humanoid = Character:WaitForChild("Humanoid")
            Character:WaitForChild("HumanoidRootPart").Anchored = true
            Players.RespawnTime = Case[1]
            Player.CanLoadCharacterAppearance = Case[2]
            task.wait(0.35)
            local Death
            Humanoid.Died:Once(function() Death = time() end)
            Humanoid.Health = 0
            Character = Player.CharacterAdded:Wait()
            local Extra = time() - Death - Players.RespawnTime
            print("respawn", Case[1], Case[2], if Case[2] then Extra >= 0.44 and Extra <= 0.7 else math.abs(Extra) <= 0.02)
        end
    end,
    Client = function() end,
}"#, None, &["--physics", "on", "--seconds", "12"]);
    let output = lines(&summary);
    for expected in ["0.5 true", "1.25 true", "0.5 false"] {
        assert!(has(&output, &format!("server print: respawn {expected} true")), "{output:?}");
    }
}

/// A terminal pose may outlive its client copy. Inspect the receive queue before physics or
/// the later ownership check can hide a wrong association.
#[test]
fn a_fallen_pose_requires_the_same_grant_and_client_generation() {
    use crate::loopback::{Bridge, Side};
    use crate::world::ownership::{Motion, Packet, in_kinds::Grant, receive};
    use crate::{Engine, InstanceId, Options, RunContext};
    use glam::{Affine3A, Vec3};

    let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }).unwrap();
    let link = Bridge::new(1);
    let id = |index| InstanceId { index, generation: 1 };
    let (player, body, other, old) = (id(1), id(2), id(3), id(4));
    let reused = InstanceId { generation: 2, ..old };
    link.player.set(Some((player, id(5))));
    link.joined.set(true);
    {
        let mut ids = link.ids.borrow_mut();
        ids.pair_both(body, old);
        ids.forget_client(old);
        ids.pair_both(other, reused);
        let mut state = engine.state.borrow_mut();
        state.ownership.receive_buffer = true;
        state.ownership.grants.insert(body, Grant { player, serial: 8 });
        state.ownership.grants.insert(other, Grant { player, serial: 9 });
    }
    let motion = Motion { frame: Affine3A::from_translation(Vec3::new(0.0, -510.0, 0.0)), linear: Vec3::ZERO, angular: Vec3::ZERO, state: None };
    let deliver = |serial, fallen| receive(&engine, &link, Side::Server, &Packet::Pose { root: old, serial, motion, fallen });
    deliver(7, Some(body)); // A prior grant to the same player.
    deliver(9, Some(other)); // Right grant, wrong generation of the client slot.
    deliver(8, None); // An ordinary pose has no recovery hint.
    assert!(engine.state.borrow().ownership.buffered.is_empty());

    deliver(8, Some(body));
    let state = engine.state.borrow();
    assert_eq!(state.ownership.buffered.len(), 1);
    assert_eq!(state.ownership.buffered[&body].poses.len(), 1);
}

/// Studio 0.751, automation/paired/fall_higher295: the server can rescue an explicitly
/// granted falling part by teleporting it when the client reports its first crossing.
#[test]
fn a_fallen_grant_returns_before_the_marker_and_allows_rescue() {
    let harness = r#"
local Wire = game:GetService("ReplicatedStorage")
local Run = game:GetService("RunService")
return {
    Server = function()
        local Player = game:GetService("Players").PlayerAdded:Wait()
        local Character = Player.Character or Player.CharacterAdded:Wait()
        local Root = Character:WaitForChild("HumanoidRootPart")
        Root.Anchored = true
        Root.CFrame = CFrame.new(0, -380, 0)
        local Parts = {}
        for I = 1, 4 do
            local P = Instance.new("Part")
            P.Name = "Drop" .. I
            P.Size = Vector3.new(2, 2, 2)
            P.CanCollide = false
            P.Anchored = true
            P.CFrame = CFrame.new(I * 12, -380, 0)
            P.Parent = workspace
            Parts[I] = P
        end
        local Event = Instance.new("RemoteEvent")
        Event.Name = "Crossed"
        local Seen = 0
        Event.OnServerEvent:Connect(function(From, I)
            if From ~= Player then return end
            if I == 0 then
                for _, P in Parts do
                    P.Anchored = false
                    P:SetNetworkOwner(Player)
                end
                return
            end
            local P = Parts[I]
            if P.Parent == workspace and P:GetNetworkOwner() == nil and P.Position.Y >= workspace.FallenPartsDestroyHeight then
                Seen += 1
            end
            if I == 1 then return end
            if I == 3 then P.Anchored = true end
            P.CFrame = CFrame.new(I * 12, 300, 0)
            if I == 4 then P:SetNetworkOwner(Player) end
        end)
        Event.Parent = Wire
        task.wait(2.4)
        print("returned", Seen, Parts[1].Parent == nil, Parts[2]:GetNetworkOwner() == nil, Parts[3].Anchored, Parts[4]:GetNetworkOwner() == Player)
    end,
    Client = function()
        local Event = Wire:WaitForChild("Crossed")
        local Parts, Sent = {}, {}
        for I = 1, 4 do Parts[I] = workspace:WaitForChild("Drop" .. I) end
        Run.PostSimulation:Connect(function()
            for I, P in Parts do
                if P.Parent and P.Position.Y < workspace.FallenPartsDestroyHeight and not Sent[I] then
                    Sent[I] = true
                    Event:FireServer(I)
                end
            end
        end)
        Event:FireServer(0)
        task.wait(2.4)
        local B, C, D = Parts[2], Parts[3], Parts[4]
        print("rescued", Parts[1].Parent == nil, B.Parent == workspace and B.Position.Y > -380,
            C.Parent == workspace and C.Position.Y == 300, D.Parent == workspace and D.Position.Y > -380 and D.Position.Y < 300)
    end,
}"#;
    for delivery in [&[][..], &["--latency", "6"]] {
        let args = [&["--physics", "on", "--seconds", "6"][..], delivery].concat();
        let summary = run_pair("fallen-return", harness, None, &args);
        let output = lines(&summary);
        assert!(has(&output, "server print: returned 4 true true true true"), "{delivery:?} {output:?}");
        assert!(has(&output, "client print: rescued true true true true"), "{delivery:?} {output:?}");
    }
}

/// Studio 0.751, automation/paired/fall_crossing285: the player sees two attached
/// below-plane poses. A longer round trip extends the hold without adding a third.
#[test]
fn a_fallen_player_root_holds_the_second_pose_until_removal() {
    let harness = r#"
return {
    Server = function(Context)
        local Player = game:GetService("Players").PlayerAdded:Wait()
        local First = Player.Character or Player.CharacterAdded:Wait()
        local Root = First:WaitForChild("HumanoidRootPart")
        Root.AncestryChanged:Wait()
        print("removed", Root.Parent == nil, Root.Position.Y < workspace.FallenPartsDestroyHeight)
    end,
    Client = function()
        local Player = game:GetService("Players").LocalPlayer
        local First = Player.Character or Player.CharacterAdded:Wait()
        local Root = First:WaitForChild("HumanoidRootPart")
        local Last, Velocity
        local Samples, Poses = 0, 0
        game:GetService("RunService").PostSimulation:Connect(function()
            local Y = Root.Position.Y
            if Root.Parent and Y < workspace.FallenPartsDestroyHeight then
                Samples += 1
                local V = Root.AssemblyLinearVelocity.Y
                if Y ~= Last or V ~= Velocity then
                    Poses += 1
                    Last, Velocity = Y, V
                end
            end
        end)
        Root.AncestryChanged:Wait()
        print("removed", Root.Parent == nil, Poses, Last == Root.Position.Y, Velocity == Root.AssemblyLinearVelocity.Y)
        print("held", Samples > 2)
    end,
}"#;
    for delivery in [&[][..], &["--latency", "6"], &["--receive-buffer"]] {
        let args = [&["--physics", "on", "--seconds", "5"][..], delivery].concat();
        let summary = run_pair("fallen-held", harness, None, &args);
        let output = lines(&summary);
        assert!(has(&output, "server print: removed true true"), "{delivery:?} {output:?}");
        assert!(has(&output, "client print: removed true 2 true true"), "{delivery:?} {output:?}");
        if !delivery.is_empty() {
            assert!(has(&output, "client print: held true"), "{delivery:?} {output:?}");
        }
    }
}

/// The same fall must reach the server when no script keeps a reference to the character's parts.
#[test]
fn keyboard_lifecycle_falling_character_respawns_without_part_references() {
    let harness = r#"
local Players = game:GetService("Players")
local function Watch(Player)
    local First = Player.Character or Player.CharacterAdded:Wait()
    print("replaced", Player.CharacterAdded:Wait() ~= First)
end
return {
    Server = function(Context)
        Players.RespawnTime = 0.5
        Context.Player.CanLoadCharacterAppearance = false
        Watch(Players.PlayerAdded:Wait())
    end,
    Client = function() Watch(Players.LocalPlayer) end,
}"#;
    for delivery in [&[][..], &["--latency", "6"], &["--receive-buffer"]] {
        let args = [&["--physics", "on", "--seconds", "5"][..], delivery].concat();
        let summary = run_pair("fallen-unread", harness, None, &args);
        let output = lines(&summary);
        for side in ["client", "server"] {
            assert!(has(&output, &format!("{side} print: replaced true")), "{delivery:?} {output:?}");
        }
    }
}

/// A player's falling character loses its parts on both sides, dies in the Workspace and
/// respawns on the server's clock (Studio 0.751, automation/paired/keyboard_fall_respawn).
#[test]
fn keyboard_lifecycle_falling_character_respawns_on_both_sides() {
    let summary = run_pair("fallen-character", r#"
local Players = game:GetService("Players")
local function Watch(Player)
    local First = Player.Character or Player.CharacterAdded:Wait()
    local Humanoid = First:WaitForChild("Humanoid")
    local Root = First:WaitForChild("HumanoidRootPart")
    Humanoid.Died:Wait()
    local At = time()
    print("fell", Root.Parent == nil, First.Parent == workspace, Player.Character == First)
    local Next = Player.CharacterAdded:Wait()
    print("respawn", Next ~= First, time() - At >= 0.4)
end
return {
    Server = function(Context)
        Players.RespawnTime = 0.5
        Context.Player.CanLoadCharacterAppearance = false
        Watch(Players.PlayerAdded:Wait())
    end,
    Client = function() Watch(Players.LocalPlayer) end,
}"#, None, &["--physics", "on", "--seconds", "5"]);
    let output = lines(&summary);
    for side in ["client", "server"] {
        assert!(has(&output, &format!("{side} print: fell true true true")), "{output:?}");
        assert!(has(&output, &format!("{side} print: respawn true true")), "{output:?}");
    }
}

/// A loopback client's PlayerGui gets StarterGui's guis from its server's spawn only, each once, as a client does: before the
/// spawn FindFirstChild finds none and WaitForChild waits for the spawn's copy; a respawn copies again only the guis that
/// reset on spawn, in place of the old ones. Before, a lookup before the spawn copied the gui on the client too (the copy a
/// story with no server needs, lua/globals.rs missing_child), so the spawn's copy made it two (r-interface play's Play scenarios,
/// boot/joins: PlayRespawn, PlayHud, PlayHud).
#[test]
fn a_loopback_clients_starter_guis_come_once_from_the_spawn() {
    let root = scratch("starter-guis-once");
    let write = |path: &str, text: &str| write_file(&root, path, text);
    write(
        "c/ServerScriptService/Spawn.server.luau",
        r#"local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
Player.CanLoadCharacterAppearance = false
task.wait(0.3)
Player:LoadCharacter()
task.wait(0.6)
Player:LoadCharacter()
"#,
    );
    write(
        "c/StarterPlayerScripts/Look.client.luau",
        r#"local Me = game:GetService("Players").LocalPlayer
local Gui = Me:WaitForChild("PlayerGui")
local function Names()
	local Out = {}
	for _, Child in Gui:GetChildren() do table.insert(Out, Child.Name) end
	table.sort(Out)
	return table.concat(Out, ",")
end
print("before the spawn", Gui:FindFirstChild("Hud"), Gui:FindFirstChild("Keep"), Me.Character)
local Hud = Gui:WaitForChild("Hud")
print("waited for the spawn", Me.Character ~= nil)
task.wait(0.2)
print("first spawn", Names())
Me.CharacterAdded:Wait()
task.wait(0.2)
print("respawn", Names(), Hud.Parent)
"#,
    );
    write(
        "default.project.json",
        r#"{"name": "StarterGuis", "tree": {"$className": "DataModel",
            "StarterGui": {"Hud": {"$className": "ScreenGui"}, "Keep": {"$className": "ScreenGui", "$properties": {"ResetOnSpawn": false}}},
            "StarterPlayer": {"StarterPlayerScripts": {"$path": "c/StarterPlayerScripts"}},
            "ServerScriptService": {"$path": "c/ServerScriptService"}}}"#,
    );
    let summary = run_project("--rojo", &root.join("default.project.json"), "2");
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    let printed: Vec<&str> = lines.iter().filter_map(|line| line.strip_prefix("client print: ")).collect();
    assert_eq!(printed, ["before the spawn nil nil nil", "waited for the spawn true", "first spawn Hud,Keep", "respawn Hud,Keep nil"], "{lines:?}");
}

/// Client-made GUI children survive the first spawn. Only the ones that reset are destroyed
/// on respawn (Studio 0.751, automation/paired/keyboard_fall_respawn).
#[test]
fn keyboard_lifecycle_respawn_resets_local_guis() {
    let summary = run_pair("local-reset", r#"
return {
    Server = function(Context)
        Context.Player.CanLoadCharacterAppearance = false
        game.Players.PlayerAdded:Wait()
        task.wait(0.5)
        Context.Player:LoadCharacter()
    end,
    Client = function()
        local Player = game.Players.LocalPlayer
        local Gui = Player.PlayerGui
        local Before = Instance.new("Folder", Gui)
        Player.CharacterAdded:Wait()
        print("first", Before.Parent == Gui)
        local Reset = Instance.new("ScreenGui", Gui)
        local Keep = Instance.new("ScreenGui", Gui)
        Keep.ResetOnSpawn = false
        local Box = Instance.new("TextBox", Reset)
        Box:CaptureFocus()
        Player.CharacterAdded:Wait()
        task.wait()
        print("next", Before.Parent == nil, Reset.Parent == nil, Keep.Parent == Gui, Box.Parent == nil, Box:IsFocused())
    end,
}"#, None, &[]);
    let output = lines(&summary);
    assert!(has(&output, "client print: first true") && has(&output, "client print: next true true true true false"), "{output:?}");
}

/// A respawn's new character reaches a loopback client before the PlayerGui's new copies of the guis that reset on spawn, as on a
/// 0.747 client (r-interface play's GUI/screen guis: "CHAR added; GUI added PlayRespawn"): the server makes them again once the
/// character is in the Workspace. Before, it made them before placing the character, so the client got the copies first and its
/// PlayerGui.ChildAdded ran before CharacterAdded.
/// A local screen leaves before CharacterAdded, and before CharacterRemoving runs when deferred
/// (Studio 0.751, fall_ownership267 Deferred and battle298 and hub298 with the place default).
#[test]
fn a_loopback_clients_character_comes_before_its_reset_guis() {
    let root = scratch("respawn-gui-order");
    let write = |path: &str, text: &str| write_file(&root, path, text);
    write(
        "c/ServerScriptService/Spawn.server.luau",
        r#"local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
Player.CanLoadCharacterAppearance = false
task.wait(0.3)
Player:LoadCharacter()
task.wait(0.6)
Player:LoadCharacter()
"#,
    );
    write(
        "c/StarterPlayerScripts/Look.client.luau",
        r#"local Me = game:GetService("Players").LocalPlayer
local Gui = Me:WaitForChild("PlayerGui")
Gui:WaitForChild("Hud")
task.wait(0.2)
local Order = {}
local Local = Instance.new("ScreenGui")
Local.Parent = Gui
local Kept = Instance.new("ScreenGui")
Kept.ResetOnSpawn = false
Kept.Parent = Gui
Me.CharacterRemoving:Connect(function()
	table.insert(Order, if Local.Parent == Gui then "attached" else "detached")
end)
Gui.ChildRemoved:Connect(function(Child)
	if Child == Local then table.insert(Order, "local removed") end
	if Child == Kept then table.insert(Order, "persistent removed") end
end)
Me.CharacterAdded:Connect(function()
	table.insert(Order, if Local.Parent == nil and Kept.Parent == Gui then "CharacterAdded" else "reset missing")
end)
Gui.ChildAdded:Connect(function(Child)
	table.insert(Order, "gui " .. Child.Name)
end)
task.wait(0.6)
print(table.concat(Order, ", "))
"#,
    );
    let project = r#"{"name": "RespawnGuis", "tree": {"$className": "DataModel",
            "StarterGui": {"Hud": {"$className": "ScreenGui"}, "Keep": {"$className": "ScreenGui", "$properties": {"ResetOnSpawn": false}}},
            "StarterPlayer": {"StarterPlayerScripts": {"$path": "c/StarterPlayerScripts"}},
            "ServerScriptService": {"$path": "c/ServerScriptService"}}}"#;
    for (mode, expected) in [("unset", "detached"), ("Default", "attached"), ("Immediate", "attached"), ("Deferred", "detached")] {
        let mut tree: serde_json::Value = serde_json::from_str(project).unwrap();
        if mode != "unset" {
            tree["tree"]["Workspace"] = serde_json::json!({"$className": "Workspace", "$properties": {"SignalBehavior": mode}});
        }
        write("default.project.json", &tree.to_string());
        let summary = run_project("--rojo", &root.join("default.project.json"), "2");
        let lines = lines(&summary);
        assert_eq!(summary["status"], "ok", "{lines:?}");
        let printed: Vec<&str> = lines.iter().filter_map(|line| line.strip_prefix("client print: ")).collect();
        assert_eq!(printed, [format!("{expected}, local removed, CharacterAdded, gui Hud")], "{mode}: {lines:?}");
    }
}

/// A Rojo project with no harness, each file a Client Script (`C`, `A`, `Inside`; `init` makes its folder one), a LocalScript
/// (`L`) or the ScreenGui `Gui`, `G1` or `G2`'s: the full names of the scripts the client starts, in order, before the spawn
fn boot_order(name: &str, files: &[&str]) -> Vec<String> {
    let root = scratch(name);
    let logger = "print('start', script:GetFullName())";
    let write = |path: &str, text: &str| write_file(&root, path, text);
    let mut services: Vec<String> = Vec::new();
    for file in files {
        let (dir, script) = file.rsplit_once('/').unwrap();
        if script == "L" {
            write(&format!("c/{dir}/L.client.luau"), logger);
        } else {
            write(&format!("c/{dir}/{script}.server.luau"), logger);
            write(&format!("c/{dir}/{script}.meta.json"), r#"{"properties": {"RunContext": "Client"}}"#);
        }
        for gui in ["Gui", "G1", "G2"] {
            if dir.ends_with(&format!("StarterGui/{gui}")) {
                write(&format!("c/StarterGui/{gui}/init.meta.json"), r#"{"className": "ScreenGui"}"#);
            }
        }
        let service = dir.split('/').next().unwrap().to_string();
        if !services.contains(&service) {
            services.push(service);
        }
    }
    let mut tree: Vec<String> = services
        .iter()
        .filter(|service| !service.starts_with("Starter") || service.as_str() == "StarterGui" || service.as_str() == "StarterPack")
        .map(|service| format!(r#""{service}": {{"$path": "c/{service}"}}"#))
        .collect();
    tree.push(r#""StarterPlayer": {"StarterPlayerScripts": {"$path": "c/StarterPlayerScripts"}, "StarterCharacterScripts": {"$path": "c/StarterCharacterScripts"}}"#.into());
    write("default.project.json", &format!(r#"{{"name": "Order", "tree": {{"$className": "DataModel", {}}}}}"#, tree.join(", ")));
    // (the spawn's copies start 0.7 s on)
    let summary = run_project("--rojo", &root.join("default.project.json"), "0.3");
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    let player = lines.iter().find_map(|line| line.strip_prefix("client print: start Players.")).and_then(|rest| rest.split('.').next()).unwrap_or("?").to_string();
    lines.iter().filter_map(|line| line.strip_prefix("client print: start ")).map(|line| line.replace(&format!("Players.{player}."), "Players.Player.")).collect()
}

/// A 0.747 client starts a place's scripts at its load in an order of its own, the same in every session of a place and whatever
/// the file's order (Roblox, places `rojo build` 7.6.1 made; each order below is two sessions', alike; loopback/mod.rs
/// load_order): what the services' containers hold first, service by service (TextChatService, ReplicatedStorage,
/// LocalizationService, Chat, Teams, the Workspace, StarterPlayer, StarterGui, StarterPack, SoundService, MaterialService,
/// Lighting), the last child first and a container's containers before its own scripts, StarterPlayerScripts' PlayerScripts
/// copies after its own; then the services' own scripts, the last first, a script after the scripts it holds.
#[test]
fn a_client_starts_a_places_scripts_in_a_sessions_order() {
    let base = [
        "ReplicatedFirst/C", "ReplicatedFirst/L", "StarterPlayerScripts/C", "StarterPlayerScripts/L", "StarterCharacterScripts/C", "StarterGui/C", "StarterGui/Gui/C",
        "StarterPack/C", "Lighting/C", "ReplicatedStorage/C", "Workspace/C",
    ];
    let with = |more: &[&'static str]| -> Vec<&'static str> { base.iter().copied().chain(more.iter().copied()).collect() };
    let deep = boot_order("order-deep", &with(&["ReplicatedStorage/AAA/C", "ReplicatedStorage/AAA/BBB/C", "Workspace/Inner/C", "Workspace/Inner/Deep/C", "StarterPack/Kit/C"]));
    assert_eq!(
        deep,
        [
            "ReplicatedFirst.C", "ReplicatedFirst.L", "ReplicatedStorage.AAA.BBB.C", "ReplicatedStorage.AAA.C", "Workspace.Inner.Deep.C", "Workspace.Inner.C",
            "StarterPlayer.StarterPlayerScripts.C", "Players.Player.PlayerScripts.C", "Players.Player.PlayerScripts.L", "StarterPlayer.StarterCharacterScripts.C",
            "StarterGui.Gui.C", "StarterPack.Kit.C", "ReplicatedStorage.C", "Workspace.C", "StarterGui.C", "StarterPack.C", "Lighting.C",
        ]
    );
    let services = with(&[
        "ReplicatedStorage/Holder/init", "ReplicatedStorage/Holder/Sub/C", "Workspace/Inner/A", "Workspace/Inner/C", "Workspace/Inner/Zed/C", "SoundService/C",
        "SoundService/Box/C", "Teams/C", "Teams/Box/C", "Chat/C", "Chat/Box/C", "TextChatService/C", "TextChatService/Box/C", "MaterialService/C", "MaterialService/Box/C",
        "LocalizationService/C", "LocalizationService/Box/C",
    ]);
    assert_eq!(
        boot_order("order-services", &services),
        [
            "ReplicatedFirst.C", "ReplicatedFirst.L", "TextChatService.Box.C", "ReplicatedStorage.Holder.Sub.C", "LocalizationService.Box.C", "Chat.Box.C", "Teams.Box.C",
            "Workspace.Inner.Zed.C", "Workspace.Inner.C", "Workspace.Inner.A", "StarterPlayer.StarterPlayerScripts.C", "Players.Player.PlayerScripts.C",
            "Players.Player.PlayerScripts.L", "StarterPlayer.StarterCharacterScripts.C", "StarterGui.Gui.C", "SoundService.Box.C", "MaterialService.Box.C",
            "TextChatService.C", "ReplicatedStorage.Holder", "ReplicatedStorage.C", "LocalizationService.C", "Chat.C", "Teams.C", "Workspace.C", "StarterGui.C",
            "StarterPack.C", "SoundService.C", "MaterialService.C", "Lighting.C",
        ]
    );
    let multi = with(&[
        "ReplicatedStorage/B1/C", "ReplicatedStorage/B2/C", "ReplicatedStorage/Holder/init", "ReplicatedStorage/Holder/Inside", "Workspace/Inner/A", "Workspace/Inner/C",
        "Workspace/Inner/Y1/C", "Workspace/Inner/Y2/C", "StarterGui/G1/C", "StarterGui/G2/C",
    ]);
    assert_eq!(
        boot_order("order-multi", &multi),
        [
            "ReplicatedFirst.C", "ReplicatedFirst.L", "ReplicatedStorage.B2.C", "ReplicatedStorage.B1.C", "Workspace.Inner.Y2.C", "Workspace.Inner.Y1.C",
            "Workspace.Inner.C", "Workspace.Inner.A", "StarterPlayer.StarterPlayerScripts.C", "Players.Player.PlayerScripts.C", "Players.Player.PlayerScripts.L",
            "StarterPlayer.StarterCharacterScripts.C", "StarterGui.Gui.C", "StarterGui.G2.C", "StarterGui.G1.C", "ReplicatedStorage.Holder.Inside", "ReplicatedStorage.Holder",
            "ReplicatedStorage.C", "Workspace.C", "StarterGui.C", "StarterPack.C", "Lighting.C",
        ]
    );
}

/// A script that a ReplicatedFirst script disables or takes out in what it deferred (after the load, before the starts the load
/// queued) does not start, as a queued start's script disabled or moved out before its turn does not (scripts.rs)
#[test]
fn what_replicated_first_turns_off_does_not_start_at_the_load() {
    let root = scratch("boot-off");
    let write = |path: &str, text: &str| write_file(&root, path, text);
    write("c/ReplicatedFirst/A.client.luau", "task.defer(function()\n\tworkspace.W.Enabled = false\n\tgame:GetService('ReplicatedStorage').Q.Parent = nil\nend)");
    for (dir, name) in [("ReplicatedStorage", "Q"), ("Workspace", "W"), ("Workspace", "Z")] {
        write(&format!("c/{dir}/{name}.server.luau"), "print('start', script.Name)");
        write(&format!("c/{dir}/{name}.meta.json"), r#"{"properties": {"RunContext": "Client"}}"#);
    }
    write(
        "default.project.json",
        r#"{"name": "Off", "tree": {"$className": "DataModel", "ReplicatedFirst": {"$path": "c/ReplicatedFirst"}, "ReplicatedStorage": {"$path": "c/ReplicatedStorage"}, "Workspace": {"$path": "c/Workspace"}}}"#,
    );
    let summary = run_project("--rojo", &root.join("default.project.json"), "0.2");
    let lines = lines(&summary);
    let started: Vec<&String> = lines.iter().filter(|line| line.starts_with("client print: start")).collect();
    assert_eq!(started, ["client print: start Z"], "{lines:?}");
}

/// A client's game loads right after its ReplicatedFirst scripts start (IsLoaded false in them, true from their first
/// resumption); then its other scripts' starts and its Loaded's handlers (the newest first, a Wait among them) run in the deferred
/// queue after what those scripts queued. A server's game is never loaded and its Loaded never fires. (Roblox 0.747, a place
/// `rojo build` made, Deferred: two sessions alike, line for line but for the frame phases left out here; services/starting.rs.)
#[test]
fn a_clients_replicated_first_starts_before_its_game_loads() {
    let root = scratch("boot-loaded");
    let write = |path: &str, text: &str| write_file(&root, path, text);
    let lib = "local function L(Text) print('trace', script:GetFullName(), Text, game:IsLoaded()) end\n";
    let client = r#"{"properties": {"RunContext": "Client"}}"#;
    let a = "L('start')\ngame.Loaded:Connect(function() L('Loaded A1') end)\ngame.Loaded:Connect(function() L('Loaded A2') end)\ntask.defer(function() L('defer A') end)\ntask.wait()\nL('wait')";
    write("c/ReplicatedFirst/A.client.luau", &format!("{lib}{a}"));
    let b = "L('start')\ntask.defer(function() L('defer B') end)\nif not game:IsLoaded() then game.Loaded:Wait() L('Loaded:Wait') end\nL('after')";
    write("c/ReplicatedFirst/B.client.luau", &format!("{lib}{b}"));
    for (dir, name) in [("ReplicatedFirst", "C"), ("ReplicatedStorage", "Q"), ("Workspace", "W")] {
        write(&format!("c/{dir}/{name}.server.luau"), &format!("{lib}L('start')"));
        write(&format!("c/{dir}/{name}.meta.json"), client);
    }
    write("c/StarterPlayerScripts/P.client.luau", &format!("{lib}L('start')\ntask.defer(function() L('defer P') end)"));
    let s = "L('start')\ngame.Loaded:Connect(function() L('Loaded') end)\ngame:GetService('Players').PlayerAdded:Connect(function() L('PlayerAdded') end)\n\
             task.defer(function() L('defer') end)\ntask.wait()\nL('wait')\ntask.wait(0.5)\nL('later')";
    write("c/ServerScriptService/S.server.luau", &format!("{lib}{s}"));
    write(
        "default.project.json",
        r#"{"name": "Loaded", "tree": {"$className": "DataModel", "ReplicatedFirst": {"$path": "c/ReplicatedFirst"}, "ReplicatedStorage": {"$path": "c/ReplicatedStorage"},
            "Workspace": {"$path": "c/Workspace"}, "StarterPlayer": {"StarterPlayerScripts": {"$path": "c/StarterPlayerScripts"}},
            "ServerScriptService": {"$path": "c/ServerScriptService"}}}"#,
    );
    let summary = run_project("--rojo", &root.join("default.project.json"), "1");
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    let player = lines.iter().find_map(|line| line.strip_prefix("client print: trace Players.")).and_then(|rest| rest.split('.').next()).unwrap_or("?").to_string();
    let traced = |side: &str| -> Vec<String> {
        lines.iter().filter_map(|line| line.strip_prefix(&format!("{side} print: trace "))).map(|line| line.replace(&format!("Players.{player}."), "Players.Player.")).collect()
    };
    assert_eq!(
        traced("client"),
        [
            "ReplicatedFirst.A start false", "ReplicatedFirst.B start false", "ReplicatedFirst.C start false", "ReplicatedFirst.A defer A true",
            "ReplicatedFirst.B defer B true", "Players.Player.PlayerScripts.P start true", "ReplicatedStorage.Q start true", "Workspace.W start true",
            "ReplicatedFirst.B Loaded:Wait true", "ReplicatedFirst.B after true", "ReplicatedFirst.A Loaded A2 true", "ReplicatedFirst.A Loaded A1 true",
            "Players.Player.PlayerScripts.P defer P true", "ReplicatedFirst.A wait true",
        ],
        "{lines:?}"
    );
    // (the player joins a real server some frames on, r-engine's before the first: their order is the join's)
    let mut server = traced("server");
    server.sort();
    assert_eq!(
        server,
        [
            "ServerScriptService.S PlayerAdded false", "ServerScriptService.S defer false", "ServerScriptService.S later false", "ServerScriptService.S start false",
            "ServerScriptService.S wait false",
        ],
        "{lines:?}"
    );
}

/// A client's ReplicatedFirst scripts start in a place that has not arrived: the Workspace holds its Camera, the other containers
/// nothing, the services their starting values, the player its PlayerGui and an empty PlayerScripts, its Team nil; the load brings
/// the rest with its events (the services' changed values, their children, a team's Team, the tagged instances, WaitForChild),
/// then the starts and Loaded, then the player's StarterGear and Backpack. (Roblox 0.747, two takes alike, kit
/// parity-backlog/probe/boot-rf-tree; replicate.rs stage.)
#[test]
fn replicated_first_starts_in_a_place_that_has_not_arrived() {
    let root = scratch("boot-rf-tree");
    let write = |path: &str, text: &str| write_file(&root, path, text);
    let a = r#"local Players = game:GetService("Players")
local LP = Players.LocalPlayer
local CS = game:GetService("CollectionService")
local function L(...) print("trace", ...) end
local function Kids(P) local T = {} for _, C in P:GetChildren() do table.insert(T, C.Name) end table.sort(T) return "{" .. table.concat(T, ",") .. "}" end
local Added = 0
game.DescendantAdded:Connect(function() Added += 1 end)
for _, N in { "Lighting", "Workspace", "StarterPlayer", "Teams", "ReplicatedStorage" } do
	local S = game:GetService(N)
	S.ChildAdded:Connect(function(C) L(N .. ".ChildAdded " .. C.Name) end)
	S.Changed:Connect(function(P) L(N .. ".Changed " .. P) end)
	S.AttributeChanged:Connect(function(A) L(N .. ".AttributeChanged " .. A) end)
end
LP.ChildAdded:Connect(function(C) L("LocalPlayer.ChildAdded " .. C.Name) end)
LP:GetPropertyChangedSignal("Team"):Connect(function() L("LocalPlayer.Team " .. tostring(LP.Team)) end)
LP.PlayerScripts.ChildAdded:Connect(function(C) L("PlayerScripts.ChildAdded " .. C.Name) end)
CS:GetInstanceAddedSignal("T"):Connect(function(I) L("tagged " .. I.Name) end)
task.spawn(function() workspace:WaitForChild("Marker") L("WaitForChild Marker") end)
task.spawn(function() LP:WaitForChild("Backpack") L("WaitForChild Backpack") end)
local function Snap(Tag)
	L(Tag, "ws=" .. Kids(workspace), "rs=" .. Kids(game:GetService("ReplicatedStorage")), "teams=" .. Kids(game:GetService("Teams")),
		"lp=" .. Kids(LP), "ps=" .. Kids(LP.PlayerScripts), "grav=" .. workspace.Gravity, "clock=" .. game:GetService("Lighting").ClockTime,
		"zoom=" .. game:GetService("StarterPlayer").CameraMaxZoomDistance, "lpzoom=" .. LP.CameraMaxZoomDistance, "attr=" .. tostring(workspace:GetAttribute("WsAttr")),
		"team=" .. tostring(LP.Team), "tagged=" .. #CS:GetTagged("T"), "added=" .. Added, "loaded=" .. tostring(game:IsLoaded()))
end
Snap("start")
game.Loaded:Connect(function() Snap("Loaded") end)
task.defer(function() L("defer A") end)
"#;
    write("c/ReplicatedFirst/A.client.luau", a);
    write("c/StarterPlayerScripts/P.client.luau", "print('trace', 'P start', #workspace:GetChildren())");
    write("c/ReplicatedStorage/Q.server.luau", "print('trace', 'Q start')");
    write("c/ReplicatedStorage/Q.meta.json", r#"{"properties": {"RunContext": "Client"}}"#);
    write("c/Workspace/Marker.model.json", r#"{"className": "Part", "properties": {"Anchored": true, "Tags": ["T"]}}"#);
    write("c/StarterPack/Gear.model.json", r#"{"className": "Tool", "properties": {"RequiresHandle": false}}"#);
    write(
        "default.project.json",
        r#"{"name": "RfTree", "tree": {"$className": "DataModel", "ReplicatedFirst": {"$path": "c/ReplicatedFirst"}, "ReplicatedStorage": {"$path": "c/ReplicatedStorage"},
            "Workspace": {"$path": "c/Workspace", "$properties": {"Gravity": 100}, "$attributes": {"WsAttr": 7}}, "Lighting": {"$properties": {"ClockTime": 3}},
            "StarterPlayer": {"$properties": {"CameraMaxZoomDistance": 50}, "StarterPlayerScripts": {"$path": "c/StarterPlayerScripts"}}, "StarterPack": {"$path": "c/StarterPack"},
            "Teams": {"Red": {"$className": "Team", "$properties": {"TeamColor": {"BrickColor": 21}, "AutoAssignable": true}}}}}"#,
    );
    let summary = run_project("--rojo", &root.join("default.project.json"), "0.2");
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    let traced: Vec<&str> = lines.iter().filter_map(|line| line.strip_prefix("client print: trace ")).collect();
    assert_eq!(
        traced,
        [
            "start ws={Camera} rs={} teams={} lp={PlayerGui,PlayerScripts} ps={} grav=196.1999969482422 clock=14 zoom=400 lpzoom=50 attr=nil team=nil tagged=0 added=0 loaded=false",
            "defer A",
            "Lighting.Changed TimeOfDay",
            "Lighting.Changed ClockTime",
            "StarterPlayer.Changed CameraMaxZoomDistance",
            "StarterPlayer.ChildAdded StarterPlayerScripts",
            "StarterPlayer.ChildAdded StarterCharacterScripts",
            "Workspace.Changed Gravity",
            "Workspace.ChildAdded Terrain",
            "tagged Marker",
            "Workspace.ChildAdded Marker",
            "Teams.ChildAdded Red",
            "LocalPlayer.Team Red",
            "ReplicatedStorage.ChildAdded Q",
            "PlayerScripts.ChildAdded P",
            "P start 3",
            "Q start",
            "Loaded ws={Camera,Marker,Terrain} rs={Q} teams={Red} lp={Backpack,PlayerGui,PlayerScripts,StarterGear} ps={P} grav=100 clock=3 zoom=50 lpzoom=50 attr=7 team=Red tagged=1 added=13 loaded=true",
            "LocalPlayer.ChildAdded StarterGear",
            "LocalPlayer.ChildAdded Backpack",
            "WaitForChild Marker",
            "WaitForChild Backpack",
        ],
        "{lines:?}"
    );
}

/// A place with a Studio hierarchy snapshot: its Studio-only instances arrive with the load too, so a ReplicatedFirst script's
/// look before it makes none on the client (replicate.rs stage materializes the containers first and takes them out)
#[test]
fn a_places_studio_only_instances_arrive_with_the_load() {
    let (_project, root) = studio_project("boot-rf-studio");
    std::fs::create_dir_all(root.join("ReplicatedFirst")).unwrap();
    let a = r#"local Storage = game:GetService("ReplicatedStorage")
local function Kids(P) local T = {} for _, C in P:GetChildren() do table.insert(T, C.Name) end table.sort(T) return "{" .. table.concat(T, ",") .. "}" end
print("trace", "start", Kids(workspace), Kids(Storage))
workspace.ChildAdded:Connect(function(C) print("trace", "Workspace+", C.Name) end)
Storage.ChildAdded:Connect(function(C) print("trace", "Storage+", C.Name) end)
game.Loaded:Wait()
print("trace", "loaded", Kids(workspace), Kids(Storage), Storage.Remotes.Ping.ClassName)
"#;
    std::fs::write(root.join("ReplicatedFirst/A.client.luau"), a).unwrap();
    let summary = run_project("--roots", &root, "0.2");
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    let traced: Vec<&str> = lines.iter().filter_map(|line| line.strip_prefix("client print: trace ")).collect();
    assert_eq!(
        traced,
        [
            "start {Camera} {}",
            "Workspace+ Terrain",
            "Workspace+ Map",
            "Storage+ Note",
            "Storage+ Remotes",
            "Storage+ Assets",
            "Storage+ Props",
            "loaded {Camera,Map,Terrain} {Assets,Note,Props,Remotes} RemoteEvent",
        ],
        "{lines:?}"
    );
}

/// `--latency 2`: what one side sends reaches the other a frame later than by default (an echo from the other side takes
/// two frames more in all); the default is the next frame (measured: an echo comes back at the sender's next frame start)
#[test]
fn latency_delays_each_way_by_its_frames() {
    let harness = r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
return {
	Server = function(Context)
		local Echo = Instance.new("RemoteEvent")
		Echo.Name = "Echo"
		Echo.Parent = Storage
		Echo.OnServerEvent:Connect(function(Player, Index)
			Echo:FireClient(Player, Index)
		end)
	end,
	Client = function(Context)
		local Echo = Storage:WaitForChild("Echo")
		local Frame = 0
		RunService.PreSimulation:Connect(function()
			Frame += 1
		end)
		local Sent
		Echo.OnClientEvent:Connect(function()
			print("round trip", Frame - Sent)
			print("@done")
		end)
		RunService.Heartbeat:Once(function()
			Sent = Frame
			Echo:FireServer(1)
		end)
	end,
}
"##;
    let plain = lines(&run_pair("latency1", harness, None, &[]));
    assert!(has(&plain, "client print: round trip 0"), "{plain:?}");
    let slow = lines(&run_pair("latency2", harness, None, &["--latency", "2"]));
    assert!(has(&slow, "client print: round trip 2"), "{slow:?}");
    // (R_ENGINE_LOOPBACK_CLIENT_LATENCY=2: the pair steps ahead, its round trip a frame more)
    let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2"))]).unwrap();
    let here = crate::env_track::enter(Some(job));
    let uplink = lines(&run_pair("latency-client2", harness, None, &[]));
    drop(here);
    assert!(has(&uplink, "client print: round trip 1"), "{uplink:?}");
}

/// Context.HoldJoin keeps the player out until the server's harness calls Context.Join: the server steps alone meanwhile,
/// and the client's harness starts at the join, its clock from 0 then (a client's DataModel starts after the server's). Join
/// returns the client's Player (Context.Player), which comes in at the frame's end.
#[test]
fn a_held_join_waits_for_the_servers_harness() {
    let summary = run_pair(
        "held",
        r##"
local RunService = game:GetService("RunService")
local Players = game:GetService("Players")
return {
	Server = function(Context)
		Context.HoldJoin()
		for _ = 1, 5 do
			RunService.Heartbeat:Wait()
		end
		print("players before the join", #Players:GetPlayers(), math.floor(time() * 60 + 0.5))
		local Joined = Context.Join()
		print("joins", Joined == Context.Player, Joined.Parent)
		RunService.Heartbeat:Wait()
		RunService.Heartbeat:Wait()
		print("players after", #Players:GetPlayers())
	end,
	Client = function(Context)
		print("client starts at", math.floor(time() * 60 + 0.5))
		task.wait(0.1)
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "server print: players before the join 0 5"), "{lines:?}");
    assert!(has(&lines, "server print: joins true nil"), "{lines:?}");
    assert!(has(&lines, "server print: players after 1"), "{lines:?}");
    assert!(has(&lines, "client print: client starts at 0"), "{lines:?}");
}

/// What the client's harness defers as it starts runs before the next frame, and a recording's first frame is the world the harness
/// left, whether the player joined at once or after frames the server ran alone
#[test]
fn a_held_join_starts_the_clients_harness_as_an_early_one_does() {
    let run = |name: &str, hold: &str| {
        let harness = format!(
            r##"
local RunService = game:GetService("RunService")
return {{
	Server = function(Context)
		{hold}
	end,
	Client = function(Context)
		local Frames = 0
		RunService.RenderStepped:Connect(function()
			Frames += 1
		end)
		task.defer(function()
			print("deferred before frame", Frames + 1, time() == Context.StartedAt, os.clock() > Context.StartClock)
		end)
		Context.StartedAt = time()
		Context.StartClock = os.clock()
		local Part = Instance.new("Part")
		Part.Name = "Made"
		Part.Anchored = true
		Part.Parent = workspace
		task.wait(0.05)
		Part.Transparency = 0.5
	end,
}}
"##
        );
        let dir = scratch(name);
        let (file, out, none) = (dir.join("Held.luau"), dir.join("out"), dir.join("none"));
        std::fs::write(&file, harness).unwrap();
        std::fs::create_dir_all(&none).unwrap();
        let words = ["--harness", &file.to_string_lossy(), "--roots", &none.to_string_lossy(), "--out", &out.to_string_lossy(), "--run-context", "loopback", "--seconds", "0.5"].map(String::from);
        let summary = run::record(&run::parse(&words, true).unwrap(), &Host::default()).unwrap();
        assert_eq!(summary["status"], "ok", "{summary}");
        let events: serde_json::Value = serde_json::from_slice(&std::fs::read(out.join("events.json")).unwrap()).unwrap();
        events.to_string()
    };
    for (name, hold) in [("held-at-once", ""), ("held-for-frames", "Context.HoldJoin() for _ = 1, 3 do RunService.Heartbeat:Wait() end Context.Join()")] {
        let events = run(name, hold);
        assert!(events.contains("deferred before frame 1 true true"), "{name}: {events}");
    }
}

/// A server that answers only once its first Heartbeat ran hears what its client sends as it starts and on its first frame: the
/// server runs frames alone before the player joins (loopback/mod.rs `lead`), in a run in Studio and out of it
#[test]
fn a_server_that_starts_on_its_first_heartbeat_answers_its_clients_first_messages() {
    for extra in [&[][..], &["--studio", "false"][..]] {
        let summary = run_pair(
            "first-messages",
            r##"
local RunService = game:GetService("RunService")
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function(Context)
		local Started = false
		RunService.Heartbeat:Once(function()
			Started = true
		end)
		local Ask = Instance.new("RemoteEvent")
		Ask.Name = "Ask"
		Ask.OnServerEvent:Connect(function(Player, Kind)
			if Started then
				Ask:FireClient(Player, Kind)
			end
		end)
		Ask.Parent = Storage
	end,
	Client = function(Context)
		local Ask = Storage:WaitForChild("Ask")
		Ask.OnClientEvent:Connect(function(Kind)
			print("answered", Kind)
		end)
		Ask:FireServer("at its start")
		RunService.Heartbeat:Once(function()
			Ask:FireServer("on its first frame")
		end)
		task.wait(0.2)
		print("@done")
	end,
}
"##,
            None,
            extra,
        );
        let lines = lines(&summary);
        assert_eq!(summary["status"], "ok", "{extra:?} {lines:?}");
        for kind in ["at its start", "on its first frame"] {
            assert!(has(&lines, &format!("client print: answered {kind}")), "{extra:?} {kind}: {lines:?}");
        }
    }
}

/// The server's frames alone come before the run's own: the run steps as many frames as one whose server's harness let the player in
/// before frame 1 (Context.HoldJoin, then Context.Join at once), which gets none of them. The client's clocks start beside its
/// server's, after a long start of the server's too. A HoldJoin after the server's first yield is too late, as ever
#[test]
fn the_servers_frames_alone_are_no_frames_of_the_run() {
    let run = |join: &str, later: &str| {
        let source = r##"
local RunService = game:GetService("RunService")
return {
	Server = function(Context)
		--JOIN--
		local Beats = 0
		RunService.Heartbeat:Connect(function()
			Beats += 1
		end)
		game:GetService("Players").PlayerAdded:Connect(function()
			print("joined after", Beats)
		end)
		local Now = Instance.new("RemoteEvent")
		Now.Name = "Now"
		Now.Parent = game:GetService("ReplicatedStorage")
		local Exact = Instance.new("RemoteFunction")
		Exact.Name = "Exact"
		Exact.Parent = game:GetService("ReplicatedStorage")
		task.delay(0.5, function()
			Now:FireClient(Context.Player, workspace:GetServerTimeNow(), time())
			local Same = true
			for _ = 1, 20 do
				Same = Same and Exact:InvokeClient(Context.Player) == workspace.DistributedGameTime
				task.wait()
			end
			print("its client's game time to the bit", Same)
		end)
		--LATER--
	end,
	Client = function(Context)
		print("client starts at", math.floor(time() * 60 + 0.5), workspace.DistributedGameTime == time())
		game:GetService("ReplicatedStorage"):WaitForChild("Exact").OnClientInvoke = function()
			return workspace.DistributedGameTime
		end
		game:GetService("ReplicatedStorage"):WaitForChild("Now").OnClientEvent:Once(function(Server, Time)
			print("beside its server", math.abs(workspace:GetServerTimeNow() - Server) < 0.04, math.abs(time() - Time) < 0.04)
		end)
	end,
}
"##;
        run_pair("lead", &source.replace("--JOIN--", join).replace("--LATER--", later), None, &[])
    };
    let (led, at_once) = (run("", ""), run("Context.HoldJoin() Context.Join()", ""));
    let long = run("local Until = os.clock() + 1.5 while os.clock() < Until do end", "");
    let late = run("", "task.wait() Context.HoldJoin()");
    let lead = crate::loopback::JOIN_LEAD_FRAMES;
    assert_eq!(led["loopback"]["joinedAt"], lead);
    assert_eq!(at_once["loopback"]["joinedAt"], 0);
    assert!(has(&lines(&led), &format!("server print: joined after {lead}")), "{:?}", lines(&led));
    assert!(has(&lines(&at_once), "server print: joined after 0"), "{:?}", lines(&at_once));
    assert_eq!(late["loopback"]["joinedAt"], lead, "a HoldJoin after the first yield");
    for summary in [&led, &at_once, &long, &late] {
        assert_eq!(summary["status"], "ok", "{:?}", lines(summary));
        assert!(has(&lines(summary), "client print: beside its server true true"), "{:?}", lines(summary));
        assert!(has(&lines(summary), "server print: its client's game time to the bit true"), "{:?}", lines(summary));
    }
    assert!(has(&lines(&led), &format!("client print: client starts at {lead} true")), "{:?}", lines(&led));
    assert!(has(&lines(&at_once), "client print: client starts at 0 true"), "{:?}", lines(&at_once));
    assert_eq!(led["frames"], at_once["frames"], "the run's frames are its client's");
}

/// The server's frames alone move no time a run reports: every line of either side, and the recordings of both, have the times they have
/// when the player joins before frame 1 (Context.HoldJoin, then Context.Join at once), to the bit. A line of those frames is at 0
#[test]
fn the_servers_frames_alone_move_no_reported_time() {
    let source = r##"
return {
	Server = function(Context)
		--JOIN--
		print("starts")
		game:GetService("RunService").Heartbeat:Once(function()
			print("first heartbeat")
		end)
		game:GetService("Players").PlayerAdded:Wait()
		print("player in")
		for Index = 1, 20 do
			task.wait()
			print("frame", Index)
		end
	end,
	Client = function(Context)
		for Index = 1, 20 do
			print("frame", Index)
			task.wait()
		end
	end,
}
"##;
    let run = |join: &str| run_pair("reported-times", &source.replace("--JOIN--", join), None, &[]);
    let (led, at_once) = (run(""), run("Context.HoldJoin() Context.Join()"));
    let times = |summary: &serde_json::Value, heartbeat: bool| -> Vec<(String, String, u64)> {
        let entries = summary["output"].as_array().unwrap().iter().map(|entry| (entry["side"].as_str().unwrap().to_string(), entry["message"].as_str().unwrap().to_string(), entry["time"].as_f64().unwrap().to_bits()));
        let mut kept: Vec<_> = entries.filter(|(_, message, _)| (message == "first heartbeat") == heartbeat).collect();
        kept.sort();
        kept
    };
    assert_eq!(times(&led, false).len(), 42, "{:?}", lines(&led));
    assert_eq!(times(&led, false), times(&at_once, false));
    assert_eq!(times(&led, true), [("server".to_string(), "first heartbeat".to_string(), 0f64.to_bits())]);
}

/// Two loopback recordings of one harness are byte-identical (scene, playback, events, camera, summary); events.json holds
/// both sides' lines, each with its side; `--record-side server` records the server's world
#[test]
fn loopback_recordings_are_deterministic() {
    let dir = scratch("record");
    let harness = dir.join("Recorded.luau");
    std::fs::write(
        &harness,
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function(Context)
		local Remote = Instance.new("RemoteEvent")
		Remote.Name = "Remote"
		Remote.Parent = Storage
		local Part = Instance.new("Part")
		Part.Name = "Mover"
		Part.Anchored = true
		Part.Parent = workspace
		Remote.OnServerEvent:Connect(function(Player, X)
			Part.Position = Vector3.new(X, 0, 0)
			print("moved", X)
		end)
	end,
	Client = function(Context)
		local Remote = Storage:WaitForChild("Remote")
		for X = 1, 5 do
			Remote:FireServer(X)
			task.wait(0.05)
		end
		local Own = Instance.new("Part")
		Own.Name = "ClientOnly"
		Own.Parent = workspace
	end,
}
"##,
    )
    .unwrap();
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let record = |out: &Path, extra: &[&str]| {
        let mut words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &empty.to_string_lossy(), "--seconds", "0.5", "--run-context", "loopback", "--out", &out.to_string_lossy()]
            .iter()
            .map(|s| s.to_string())
            .collect();
        words.extend(extra.iter().map(|s| s.to_string()));
        let args = run::parse(&words, true).unwrap();
        run::record(&args, &Host::default()).unwrap()
    };
    let (a, b, server) = (dir.join("a"), dir.join("b"), dir.join("server"));
    let summary = record(&a, &[]);
    record(&b, &[]);
    for file in ["scene.rbxm", "playback.json", "events.json", "camera.json", "summary.json"] {
        let bytes = |root: &Path| std::fs::read(root.join(file)).unwrap();
        // (summary.json names its folder)
        if file == "summary.json" {
            let text = |root: &Path| String::from_utf8(bytes(root)).unwrap().replace(&root.to_string_lossy().replace('\\', "\\\\"), "OUT");
            assert_eq!(text(&a), text(&b), "{file}");
        } else {
            assert_eq!(bytes(&a), bytes(&b), "{file}");
        }
    }
    assert_eq!(summary["runContext"], "loopback");
    assert_eq!(summary["loopback"]["latency"], 1);
    let events = std::fs::read_to_string(a.join("events.json")).unwrap();
    assert!(events.contains("\"side\": \"server\"") && events.contains("moved"), "{events}");
    let scene = |root: &Path| std::fs::read(root.join("scene.rbxm")).unwrap();
    let has_name = |bytes: &[u8], name: &str| bytes.windows(name.len()).any(|window| window == name.as_bytes());
    assert!(has_name(&scene(&a), "ClientOnly") && has_name(&scene(&a), "Mover"), "the client's world holds both");
    record(&server, &["--record-side", "server"]);
    assert!(has_name(&scene(&server), "Mover") && !has_name(&scene(&server), "ClientOnly"), "the server's world has no client part");
}

/// A place file's MaterialService reaches the recording of a loopback client as the place saves it: which generation of the
/// built-in materials it draws, the override of a material and the MaterialVariants, from .rbxl and .rbxlx alike. The recording
/// held none, so r-object drew every played place with the 2022 materials. A service that saves no generation states none.
/// Scripts read what they read before: neither the setting nor the overrides.
#[test]
fn a_place_files_materials_reach_the_clients_recording() {
    use rbx_dom_weak::types::{Enum, Variant};
    use rbx_dom_weak::{InstanceBuilder, WeakDom};
    let dir = scratch("place-materials");
    let harness = dir.join("Materials.luau");
    std::fs::write(
        &harness,
        r##"
local Service = game:GetService("MaterialService")
local function Read(Side)
	local Setting, Why = pcall(function() return Service.Use2022Materials end)
	local Saved = pcall(function() return Service.Use2022MaterialsXml end)
	local Override = pcall(function() return Service.GrassName end)
	print(Side, Setting, string.find(Why, "lacking capability") ~= nil, Saved, Override)
end
return {
	Server = function() Read("server") end,
	Client = function() Read("client") end,
}
"##,
    )
    .unwrap();
    let service = |generation: Option<bool>| {
        let service = InstanceBuilder::new("MaterialService");
        match generation {
            Some(on) => service.with_property("Use2022MaterialsXml", on),
            None => service,
        }
    };
    let record = |name: &str, service: Option<InstanceBuilder>, xml: bool| -> WeakDom {
        let mut dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Workspace").with_child(InstanceBuilder::new("Part"))));
        if let Some(service) = service {
            let root = dom.root_ref();
            dom.insert(root, service);
        }
        let place = dir.join(format!("{name}.{}", if xml { "rbxlx" } else { "rbxl" }));
        let file = std::fs::File::create(&place).unwrap();
        if xml {
            rbx_xml::to_writer_default(file, &dom, dom.root().children()).unwrap();
        } else {
            rbx_binary::to_writer(file, &dom, dom.root().children()).unwrap();
        }
        let out = dir.join(format!("{name}-{xml}"));
        let mut words: Vec<String> =
            ["--harness", &harness.to_string_lossy(), "--snapshot", &place.to_string_lossy(), "--seconds", "0.1", "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
        let read = lines(&run::run_only(&run::parse(&words, false).unwrap(), &Host::default()).unwrap());
        for side in ["server", "client"] {
            assert!(has(&read, &format!("{side} print: {side} false true false false")), "{name}: {read:?}");
        }
        words.extend(["--out".to_string(), out.to_string_lossy().into_owned()]);
        let summary = run::record(&run::parse(&words, true).unwrap(), &Host::default()).unwrap();
        assert_eq!(summary["status"], "ok", "{summary}");
        rbx_binary::from_reader(std::fs::read(out.join("scene.rbxm")).unwrap().as_slice()).unwrap()
    };
    let stated = |scene: &WeakDom| scene.root().children().iter().copied().find(|&root| scene.get_by_ref(root).unwrap().class == "MaterialService");
    let value = |scene: &WeakDom, name: &str| stated(scene).and_then(|service| scene.get_by_ref(service).unwrap().properties.get(&rbx_dom_weak::ustr(name)).cloned());
    for xml in [false, true] {
        for on in [false, true] {
            let scene = record(if on { "on" } else { "off" }, Some(service(Some(on))), xml);
            assert_eq!(value(&scene, "Use2022MaterialsXml"), Some(Variant::Bool(on)), "xml {xml}");
        }
        assert!(stated(&record("none", None, xml)).is_none(), "a place without the service states none");
        let variant = InstanceBuilder::new("MaterialVariant").with_name("Meadow").with_property("BaseMaterial", Enum::from_u32(1280)).with_property("StudsPerTile", 3.0f32);
        let varied = service(Some(false)).with_property("GrassName", "Meadow").with_child(InstanceBuilder::new("Folder").with_child(variant));
        let scene = record("varied", Some(varied), xml);
        assert_eq!(value(&scene, "GrassName"), Some(Variant::String("Meadow".into())), "xml {xml}");
        let service = scene.get_by_ref(stated(&scene).unwrap()).unwrap();
        let variants: Vec<_> = service.children().iter().map(|&child| scene.get_by_ref(child).unwrap()).collect();
        assert_eq!(variants.len(), 1);
        assert_eq!((variants[0].class.as_str(), variants[0].name.as_str()), ("MaterialVariant", "Meadow"));
        assert_eq!(variants[0].properties.get(&rbx_dom_weak::ustr("StudsPerTile")), Some(&Variant::Float32(3.0)));
        assert_eq!(variants[0].properties.get(&rbx_dom_weak::ustr("BaseMaterial")), Some(&Variant::Enum(Enum::from_u32(1280))));
    }
}

/// AutoPlay starts no copy of a server's AudioPlayer on a client: one the server stopped is silent there, whether it came with the join
/// or later
#[test]
fn a_clients_copy_of_an_audio_player_does_not_auto_play() {
    use rbx_dom_weak::{InstanceBuilder, WeakDom};
    let dir = scratch("copied-audio");
    crate::test_harness::cache_tones(&dir, &[("two_44k_mono.ogg", 9100000007)]);
    let music = InstanceBuilder::new("AudioPlayer").with_name("Music").with_property("AudioContent", rbx_dom_weak::types::Content::from_uri("rbxassetid://9100000007")).with_property("AutoPlay", true);
    let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Workspace").with_child(music)));
    let place = dir.join("place.rbxl");
    rbx_binary::to_writer(std::fs::File::create(&place).unwrap(), &dom, dom.root().children()).unwrap();
    let harness = dir.join("Audio.luau");
    std::fs::write(
        &harness,
        r#"
local function Look(Side)
	for _, Name in { "Music", "Late", "Heard" } do
		local Player = workspace:WaitForChild(Name)
		for _ = 1, 20 do task.wait() end
		print(Side, Name, Player.AutoPlay, Player.IsReady, Player.IsPlaying, Player.TimePosition > 0)
	end
end
return {
	Server = function()
		workspace.Music:Stop()
		workspace.Music.TimePosition = 0
		for _ = 1, 10 do task.wait() end
		for _, Name in { "Late", "Heard" } do
			local Player = workspace.Music:Clone()
			Player.Name = Name
			Player.Parent = workspace
			if Name == "Late" then
				Player:Stop()
			end
		end
		Look("server")
	end,
	Client = function() Look("client") end,
}
"#,
    )
    .unwrap();
    let words: Vec<String> =
        ["--harness", &harness.to_string_lossy(), "--repo", &dir.to_string_lossy(), "--offline", "--snapshot", &place.to_string_lossy(), "--seconds", "2", "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
    let read = lines(&run::run_only(&run::parse(&words, false).unwrap(), &Host::default()).unwrap());
    for side in ["server", "client"] {
        for name in ["Music true true false false", "Late true true false false", "Heard true true true true"] {
            assert!(has(&read, &format!("{side} print: {side} {name}")), "{side} {name}: {read:?}");
        }
    }
}

/// An AudioPlayer saved in a place loads and auto-plays as one a script made does, and its wire connects, on both sides of a
/// loopback run
#[test]
fn a_places_audio_players_load_and_play() {
    use rbx_dom_weak::{InstanceBuilder, WeakDom};
    let dir = scratch("place-audio");
    crate::test_harness::cache_tones(&dir, &[("two_44k_mono.ogg", 9100000007)]);
    let out = InstanceBuilder::new("AudioDeviceOutput").with_name("Out");
    let music = InstanceBuilder::new("AudioPlayer").with_name("Music").with_property("AudioContent", rbx_dom_weak::types::Content::from_uri("rbxassetid://9100000007")).with_property("AutoPlay", true);
    let wire = InstanceBuilder::new("Wire").with_property("SourceInstance", music.referent()).with_property("TargetInstance", out.referent());
    let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Workspace").with_children([out, music.with_child(wire)])));
    let place = dir.join("place.rbxl");
    rbx_binary::to_writer(std::fs::File::create(&place).unwrap(), &dom, dom.root().children()).unwrap();
    let harness = dir.join("Audio.luau");
    std::fs::write(
        &harness,
        r#"
local function Look(Side)
	return function()
		local Music = workspace:WaitForChild("Music")
		for _ = 1, 20 do task.wait() end
		print(Side, Music.IsReady, Music.IsPlaying, Music.TimePosition > 0, Music.Wire.Connected)
	end
end
return { Server = Look("server"), Client = Look("client") }
"#,
    )
    .unwrap();
    let words: Vec<String> =
        ["--harness", &harness.to_string_lossy(), "--repo", &dir.to_string_lossy(), "--offline", "--snapshot", &place.to_string_lossy(), "--seconds", "1", "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
    let read = lines(&run::run_only(&run::parse(&words, false).unwrap(), &Host::default()).unwrap());
    for side in ["server", "client"] {
        assert!(has(&read, &format!("{side} print: {side} true true true true")), "{read:?}");
    }
}

/// The materials a recording leaves drawn as its takes or its file are applied in order: each override that names another than its
/// own material, and each MaterialVariant in the scene as `name/base material@StudsPerTile`
#[derive(Default)]
struct DrawnMaterials {
    instances: Vec<RecordedInstance>,
}

struct RecordedInstance {
    class: String,
    name: String,
    parent: Option<usize>,
    present: bool,
    values: std::collections::BTreeMap<String, String>,
}

impl DrawnMaterials {
    fn add(&mut self, class: &str, name: &str, parent: Option<usize>, properties: &mut dyn Iterator<Item = (String, rbx_dom_weak::types::Variant)>) {
        use rbx_dom_weak::types::Variant;
        let values = properties.filter_map(|(name, value)| match value {
            Variant::String(text) => Some((name, text)),
            Variant::Float32(number) => Some((name, number.to_string())),
            Variant::Enum(item) => Some((name, item.to_u32().to_string())),
            _ => None,
        });
        self.instances.push(RecordedInstance { class: class.to_string(), name: name.to_string(), parent, present: true, values: values.collect() });
    }

    fn set(&mut self, index: usize, property: &str, value: &serde_json::Value) {
        let text = value.as_str().map(str::to_string).unwrap_or_else(|| value.to_string().trim_end_matches(".0").to_string());
        self.instances[index].values.insert(property.to_string(), text);
    }

    fn apply(&mut self, take: &crate::record::LiveDeltaFrame) {
        use crate::record::{DeltaAction, DeltaTarget};
        for instance in &take.instances {
            assert_eq!(instance.record_id as usize, self.instances.len());
            self.add(&instance.class_name, &instance.name, instance.parent_record.map(|parent| parent as usize), &mut instance.properties.iter().map(|(name, value)| (name.to_string(), value.clone())));
        }
        for action in &take.actions {
            match action {
                DeltaAction::Set { target: DeltaTarget::Record(record), property, value, .. } => self.set(*record as usize, property, &value.to_json()),
                DeltaAction::Parent { record_id, parent_record, parent_path, .. } => {
                    let instance = &mut self.instances[*record_id as usize];
                    instance.present = !parent_path.is_empty();
                    if instance.present {
                        instance.parent = parent_record.map(|parent| parent as usize);
                    }
                }
                _ => {}
            }
        }
    }

    /// The recording in `out`, played to its end
    fn written(out: &Path) -> Self {
        let scene = rbx_binary::from_reader(std::fs::read(out.join("scene.rbxm")).unwrap().as_slice()).unwrap();
        let playback: serde_json::Value = serde_json::from_slice(&std::fs::read(out.join("playback.json")).unwrap()).unwrap();
        let mut drawn = Self::default();
        let mut paths: std::collections::HashMap<String, usize> = Default::default();
        let mut stack: Vec<(rbx_dom_weak::types::Ref, Option<usize>, String)> = scene.root().children().iter().map(|&root| (root, None, String::new())).collect();
        while let Some((at, parent, above)) = stack.pop() {
            let instance = scene.get_by_ref(at).unwrap();
            let path = if above.is_empty() { instance.name.clone() } else { format!("{above}.{}", instance.name) };
            let index = drawn.instances.len();
            drawn.add(&instance.class, &instance.name, parent, &mut instance.properties.iter().map(|(name, value)| (name.to_string(), value.clone())));
            let twin = paths.insert(path.clone(), index);
            assert!(twin.is_none() || !path.starts_with("MaterialService"), "two instances at {path}");
            stack.extend(instance.children().iter().map(|&child| (child, Some(index), path.clone())));
        }
        for action in playback["actions"].as_array().unwrap() {
            let Some(&index) = action["target"].as_str().and_then(|target| paths.get(target)) else { continue };
            for (property, value) in action["set"].as_object().into_iter().flatten() {
                drawn.set(index, property, value);
            }
            if let Some(parent) = action["parent"].as_str() {
                drawn.instances[index].present = !parent.is_empty();
            }
        }
        drawn
    }

    fn read(&self) -> String {
        let service = self.instances.iter().position(|instance| instance.class == "MaterialService").expect("a MaterialService");
        let root = &self.instances[service];
        assert_eq!((root.name.as_str(), root.parent), ("MaterialService", None), "the service is a root, as a place file has it");
        let mut read: Vec<String> = root.values
            .iter()
            .filter_map(|(property, variant)| property.strip_suffix("Name").filter(|material| !variant.is_empty() && material != variant).map(|material| format!("{material}={variant}")))
            .collect();
        read.push("|".into());
        let inside = |index: usize| {
            let mut at = Some(index);
            while let Some(here) = at {
                if here == service {
                    return true;
                }
                let instance = &self.instances[here];
                at = if instance.present { instance.parent } else { None };
            }
            false
        };
        let mut variants: Vec<String> = (0..self.instances.len())
            .filter(|&index| self.instances[index].class == "MaterialVariant" && inside(index))
            .map(|index| {
                let variant = &self.instances[index];
                let value = |name: &str, default: &str| variant.values.get(name).cloned().unwrap_or(default.to_string());
                format!("{}/{}@{}", variant.name, value("BaseMaterial", "256"), value("StudsPerTile", "10"))
            })
            .collect();
        variants.sort();
        read.extend(variants);
        read.join(" ")
    }
}

/// A label a place saves is loaded by the image it has now, as one a script makes: cleared, neither is (Studio 0.751, a play test's
/// client: false half a second on). The saved one kept the file's ImageContent beside its Image, where no later write reached it,
/// and answered true. A write of ImageContent is a write of Image on both.
#[test]
fn a_saved_label_is_loaded_by_the_image_it_has_now() {
    use rbx_dom_weak::{InstanceBuilder, WeakDom, types::Content};
    let label = InstanceBuilder::new("ImageLabel").with_name("Saved").with_property("ImageContent", Content::from_uri("rbxassetid://1"));
    let wall = InstanceBuilder::new("Part").with_name("Wall").with_property("Anchored", true).with_child(InstanceBuilder::new("SurfaceGui").with_name("Sign").with_child(label));
    let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Workspace").with_child(wall)));
    let dir = scratch("saved-label");
    let place = dir.join("place.rbxl");
    rbx_binary::to_writer(std::fs::File::create(&place).unwrap(), &dom, dom.root().children()).unwrap();
    let harness = r#"
return {
	Client = function()
		local Saved = workspace:WaitForChild("Wall").Sign.Saved
		local Made = Instance.new("ImageLabel")
		Made.Image = "rbxassetid://1"
		Made.Parent = Saved.Parent
		for _, Label in { Saved, Made } do
			print("shown", Label.IsLoaded)
			Label.Image = ""
			print("cleared", Label.IsLoaded, Label.ImageContent == Content.none)
			Label.ImageContent = Content.fromUri("rbxassetid://2")
			print("another", Label.IsLoaded, Label.Image)
			Label.ImageContent = Content.none
			print("none", Label.IsLoaded, Label.Image == "")
		end
	end,
}
"#;
    let summary = run_pair("saved-label-loaded", harness, None, &["--snapshot", &place.to_string_lossy()]);
    assert_eq!(summary["status"], "ok", "{summary}");
    let lines: Vec<&str> = summary["output"].as_array().unwrap().iter().filter(|line| line["kind"] == "print").map(|line| line["message"].as_str().unwrap()).collect();
    let each = ["shown true", "cleared false true", "another true rbxassetid://2", "none false true"];
    assert_eq!(lines, [each, each].concat(), "{summary}");
}

/// A loopback client's recording draws its place's materials as scripts leave them: an override set and cleared
/// (MaterialService:SetBaseMaterialOverride; the reference page: a name that no matching variant has draws the built-in material), a
/// MaterialVariant renamed, taken out, put back and added, of two with one name and material the one
/// made last, wherever it is, and two of one name for two materials, each with its own ("Name" and "BaseMaterial"
/// together are the key: MaterialVariant's reference page). GetBaseMaterialOverride reads what the place saves. The variants are
/// looked at again only when they came, left or were renamed: not on a still frame, nor for what else the world gains.
#[test]
fn a_clients_recording_follows_its_materials_as_scripts_change_them() {
    use crate::{Options, RunContext, lua::globals::CallOutcome, mount::ProjectSpec, record::{Recorder, StreamOptions}};
    use rbx_dom_weak::types::Enum;
    use rbx_dom_weak::{InstanceBuilder, WeakDom};
    const STEPS: &[(&str, &str)] = &[
        ("assert(Service:GetBaseMaterialOverride(Brick) == 'Worn' and Service:GetBaseMaterialOverride('Grass') == 'Grass')", "Brick=Worn | Moss/1280@10 Worn/800@10 Worn/848@10"),
        ("Service:SetBaseMaterialOverride(Brick, 'Absent') Service:SetBaseMaterialOverride('Grass', 'Moss')", "Brick=Absent Grass=Moss | Moss/1280@10 Worn/800@10 Worn/848@10"),
        ("Service:SetBaseMaterialOverride(Brick, 'Brick') Service:SetBaseMaterialOverride('Grass', '')", "| Moss/1280@10 Worn/800@10 Worn/848@10"),
        ("Worn.Name = 'Late'", "| Late/848@10 Moss/1280@10 Worn/800@10"),
        ("Worn.Name = 'Worn'", "| Moss/1280@10 Worn/800@10 Worn/848@10"),
        ("Worn.StudsPerTile = 6", "| Moss/1280@10 Worn/800@10 Worn/848@6"),
        ("Worn.Parent = nil", "| Moss/1280@10 Worn/800@10"),
        ("Worn.StudsPerTile = 5 Worn.Parent = Service.Held", "| Moss/1280@10 Worn/800@10 Worn/848@5"),
        ("local Fresh = Worn:Clone() Fresh.Name = 'Fresh' Fresh.Parent = Service", "| Fresh/848@5 Moss/1280@10 Worn/800@10 Worn/848@5"),
        ("local Twin = Worn:Clone() Twin.StudsPerTile = 4 Twin.Parent = Service", "| Fresh/848@5 Moss/1280@10 Worn/800@10 Worn/848@4"),
        ("Worn.Parent = Service", "| Fresh/848@5 Moss/1280@10 Worn/800@10 Worn/848@4"),
        ("Service:GetMaterialVariant(Brick, 'Worn').Name = 'Other'", "| Fresh/848@5 Moss/1280@10 Other/848@4 Worn/800@10 Worn/848@5"),
        ("Service.Other.Name = 'Worn'", "| Fresh/848@5 Moss/1280@10 Worn/800@10 Worn/848@4"),
        ("Service:GetMaterialVariant(Brick, 'Worn'):Destroy()", "| Fresh/848@5 Moss/1280@10 Worn/800@10 Worn/848@5"),
        ("Service.Fresh:Destroy() Worn:Destroy() Service:SetBaseMaterialOverride(Brick, 'Worn')", "Brick=Worn | Moss/1280@10 Worn/800@10"),
        ("local New = Instance.new('MaterialVariant') New.Name = 'Worn' New.Parent = Service", "Brick=Worn | Moss/1280@10 Worn/256@10 Worn/800@10"),
    ];
    let dir = scratch("materials-followed");
    let harness = dir.join("Materials.luau");
    std::fs::write(&harness, "return { Server = function() end }").unwrap();
    let variant = |name: &str, material: u32| InstanceBuilder::new("MaterialVariant").with_name(name).with_property("BaseMaterial", Enum::from_u32(material));
    let service = InstanceBuilder::new("MaterialService")
        .with_property("Use2022MaterialsXml", false)
        .with_property("BrickName", "Worn")
        .with_children([variant("Worn", 848), variant("Worn", 800), InstanceBuilder::new("Folder").with_name("Held").with_child(variant("Moss", 1280))]);
    let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(service));
    let place = dir.join("place.rbxl");
    rbx_binary::to_writer(std::fs::File::create(&place).unwrap(), &dom, dom.root().children()).unwrap();

    let options = Options { mode: "play".into(), run_context: RunContext::Loopback, ..Options::default() };
    let spec = ProjectSpec { snapshots: vec![place.to_string_lossy().into_owned()], ..ProjectSpec::default() };
    let client = linked(false, &options, &spec);
    run::begin_server(&client.lua, &client.engine, Some(&harness), 1.0 / 60.0, 600).unwrap();
    let recorder = Recorder::install(&client.engine, 60.0);
    recorder.stream_with(StreamOptions::default());
    let script = {
        let class = client.engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut client.engine.state.borrow_mut(), &client.engine.reflection, class, "Step")
    };
    let run_step = |source: &str| {
        let env = crate::lua::modules::environment(&client.lua, &client.engine, script).unwrap();
        let function = client.lua.load_in("=Step", source, &env).unwrap();
        let call = crate::lua::globals::call(&client.lua, &client.engine, function, crate::luau::MultiValue::new()).unwrap();
        if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
            panic!("{source}: {message}");
        }
    };
    let mut drawn = DrawnMaterials::default();
    let mut frame = 0;
    let mut sample = |drawn: &mut DrawnMaterials| {
        if frame > 0 {
            crate::scheduler::step(&client.lua, &client.engine, Some(1.0 / 60.0)).unwrap();
        }
        recorder.sample(&client.engine, frame);
        drawn.apply(&recorder.take_typed().expect("a typed take"));
        frame += 1;
    };
    sample(&mut drawn);
    run_step("shared.Worn = game:GetService('MaterialService'):GetMaterialVariant(Enum.Material.Brick, 'Worn')");
    for (source, expected) in STEPS {
        run_step(&format!("local Service, Brick, Worn = game:GetService('MaterialService'), Enum.Material.Brick, shared.Worn\n{source}"));
        sample(&mut drawn);
        assert_eq!(drawn.read().trim(), *expected, "after {source}");
        let listed = recorder.materials_epoch().expect("the materials are followed");
        run_step("local Part = Instance.new('Part') Part.Parent = workspace game:GetService('MaterialService'):SetBaseMaterialOverride('Slate', 'Slate')");
        for _ in 0..3 {
            sample(&mut drawn);
        }
        assert_eq!(recorder.materials_epoch(), Some(listed), "nothing of the materials changed after {source}");
        assert_eq!(drawn.read().trim(), *expected, "frames after {source}");
    }
    let out = dir.join("out");
    recorder.write(&client.engine, &out, serde_json::Map::new()).unwrap();
    assert_eq!(DrawnMaterials::written(&out).read(), drawn.read(), "the written recording ends as the takes do");
}

/// A loopback client's recording states the run's Lighting (issue 88) as the client read it at its first frame: its server's
/// values, which it took at the join (a write of the server's harness before it among them), so r-object draws the sun its
/// scripts read. A place's are stated too, here a Rojo project's that gives Lighting a value.
#[test]
fn a_loopback_clients_recording_states_the_lighting_it_starts_with() {
    use rbx_dom_weak::types::Variant;
    let dir = scratch("starting-lighting");
    let harness = dir.join("Light.luau");
    std::fs::write(
        &harness,
        r##"
local Lighting = game:GetService("Lighting")
return {
	Server = function(Context)
		Lighting.ClockTime = 6.5
	end,
	Client = function(Context)
		print("client", Lighting.ClockTime, Lighting.GeographicLatitude)
	end,
}
"##,
    )
    .unwrap();
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let place = dir.join("place");
    std::fs::create_dir_all(&place).unwrap();
    std::fs::write(place.join("default.project.json"), r#"{ "name": "Lit", "tree": { "$className": "DataModel", "Lighting": { "$properties": { "GeographicLatitude": 27.13 } } } }"#).unwrap();
    let record = |out: &Path, project: &[&str]| -> rbx_dom_weak::WeakDom {
        let mut words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--seconds", "0.1", "--run-context", "loopback", "--out", &out.to_string_lossy()].iter().map(|s| s.to_string()).collect();
        words.extend(project.iter().map(|s| s.to_string()));
        let summary = run::record(&run::parse(&words, true).unwrap(), &Host::default()).unwrap();
        assert_eq!(summary["status"], "ok", "{summary}");
        rbx_binary::from_reader(std::fs::read(out.join("scene.rbxm")).unwrap().as_slice()).unwrap()
    };
    let lighting = |scene: &rbx_dom_weak::WeakDom| -> Option<(Option<Variant>, Option<Variant>)> {
        let found = scene.root().children().iter().map(|r| scene.get_by_ref(*r).unwrap()).find(|instance| instance.class == "Lighting")?;
        let value = |name: &str| found.properties.get(&rbx_dom_weak::ustr(name)).cloned();
        Some((value("TimeOfDay"), value("GeographicLatitude")))
    };
    let unplaced = record(&dir.join("unplaced"), &["--roots", &empty.to_string_lossy()]);
    assert_eq!(lighting(&unplaced), Some((Some(Variant::String("06:30:00".into())), Some(Variant::Float32(41.7333)))), "the server's values the client took at the join");
    let placed = record(&dir.join("placed"), &["--rojo", &place.join("default.project.json").to_string_lossy()]);
    assert_eq!(lighting(&placed), Some((Some(Variant::String("06:30:00".into())), Some(Variant::Float32(27.13)))), "the place's latitude, the server's time");
}

/// A loopback client's recording holds its place's sky and effects as instances of its own, so at frame 0 the stage's of their
/// classes (those of a Lighting r-object is lent) leave: without that, both were drawn, two skies and every effect twice.
#[test]
fn a_loopback_clients_recording_takes_the_stages_effects_of_its_places_classes_out() {
    let dir = scratch("stage-effects");
    let harness = dir.join("Idle.luau");
    std::fs::write(&harness, "return { Server = function() end, Client = function() end }").unwrap();
    let place = dir.join("place");
    std::fs::create_dir_all(&place).unwrap();
    std::fs::write(
        place.join("default.project.json"),
        r#"{ "name": "Lit", "tree": { "$className": "DataModel", "Lighting": {
            "Sky": { "$className": "Sky" }, "Grade": { "$className": "ColorCorrectionEffect" }, "Flash": { "$className": "ColorCorrectionEffect" },
            "Configuration": { "$className": "Configuration" } } } }"#,
    )
    .unwrap();
    let out = dir.join("out");
    let words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--seconds", "0.1", "--run-context", "loopback", "--out", &out.to_string_lossy(), "--rojo", &place.join("default.project.json").to_string_lossy()].iter().map(|s| s.to_string()).collect();
    let summary = run::record(&run::parse(&words, true).unwrap(), &Host::default()).unwrap();
    assert_eq!(summary["status"], "ok", "{summary}");
    let playback: serde_json::Value = serde_json::from_slice(&std::fs::read(out.join("playback.json")).unwrap()).unwrap();
    let actions = playback["actions"].as_array().unwrap();
    let leaving: Vec<(f64, &str)> = actions.iter().filter(|a| a["target"] == "Lighting" && a["parent"] == "").map(|a| (a["at"].as_f64().unwrap(), a["class"].as_str().unwrap())).collect();
    assert_eq!(leaving, [(0.0, "ColorCorrectionEffect"), (0.0, "Sky")], "{actions:?}");
    let held = actions.iter().filter(|a| a["parent"] == "Lighting" && a["target"].as_str().is_some_and(|t| t.starts_with("~Lighting."))).count();
    assert_eq!(held, 3, "the place's own come as instances the recording holds: {actions:?}");
}

/// A place file's saved Lighting reaches its scripts and the recording of a loopback client: the server and the client read the
/// file's values, the scene states them, and a script that keeps them, changes them and writes them back (the game's inventory
/// preview) ends on them. Formerly only the service's children were mounted: both sides read the class defaults (GlobalShadows
/// false), the recording stated no Lighting, and writing back what was read turned the place's shadows off. The same process
/// then plays a place whose Lighting says nothing (a teleport to another place): a new Lighting's values, none of the first's.
/// Both places save no Technology, so both are Compatibility places to Studio and their Brightness is its converted value
/// (`a_compatibility_place_gives_studios_color_grading_and_bloom`): 3 gives 3.135266, the unsaved 1 gives 1.98125.
#[test]
fn a_place_files_lighting_reaches_its_scripts_and_the_clients_recording() {
    use rbx_dom_weak::types::{Attributes, Color3, Variant};
    use rbx_dom_weak::{InstanceBuilder, WeakDom};
    let dir = scratch("place-lighting");
    let save = |name: &str, lighting: InstanceBuilder| -> std::path::PathBuf {
        let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(lighting));
        let path = dir.join(name);
        rbx_binary::to_writer(std::fs::File::create(&path).unwrap(), &dom, dom.root().children()).unwrap();
        path
    };
    let lit = save(
        "lit.rbxl",
        InstanceBuilder::new("Lighting")
            .with_property("GlobalShadows", true)
            .with_property("Brightness", 3.0f32)
            .with_property("Ambient", Color3::new(0.25, 0.5, 0.75))
            .with_property("GeographicLatitude", -15.5f32)
            .with_property("TimeOfDay", "09:30:00")
            .with_property("FogEnd", 5000.0f32)
            .with_property("Attributes", Attributes::new().with("WindSpeed", 8.0f64))
            .with_child(InstanceBuilder::new("Sky").with_name("PlaceSky")),
    );
    let plain = save("plain.rbxl", InstanceBuilder::new("Lighting"));
    let harness = dir.join("Preview.luau");
    std::fs::write(
        &harness,
        r##"
local Lighting = game:GetService("Lighting")
local Names = { "GlobalShadows", "Brightness", "Ambient", "GeographicLatitude", "ClockTime", "FogEnd" }
local function Read(Side)
	local Values = { Side }
	for _, Name in Names do
		table.insert(Values, tostring(Lighting[Name]))
	end
	print(table.concat(Values, "|"), Lighting:GetAttribute("WindSpeed"), Lighting:FindFirstChild("PlaceSky") ~= nil)
end
return {
	Server = function()
		Read("server")
	end,
	Client = function()
		Read("client")
		local Kept = {}
		for _, Name in Names do
			Kept[Name] = Lighting[Name]
		end
		task.wait(0.1)
		Lighting.GlobalShadows = not Kept.GlobalShadows
		Lighting.Brightness = 0.5
		Lighting.ClockTime = 20
		task.wait(0.1)
		for Name, Value in Kept do
			Lighting[Name] = Value
		end
		Read("restored")
	end,
}
"##,
    )
    .unwrap();
    let record = |out: &str, place: &Path, extra: &[&str]| -> (Vec<String>, WeakDom, serde_json::Value) {
        let out = dir.join(out);
        let mut words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--snapshot", &place.to_string_lossy(), "--seconds", "0.5", "--run-context", "loopback"].iter().chain(extra).map(|s| s.to_string()).collect();
        let read = run::run_only(&run::parse(&words, false).unwrap(), &Host::default()).unwrap();
        words.extend(["--out".to_string(), out.to_string_lossy().into_owned()]);
        let summary = run::record(&run::parse(&words, true).unwrap(), &Host::default()).unwrap();
        assert_eq!(summary["status"], "ok", "{summary}");
        let scene = rbx_binary::from_reader(std::fs::read(out.join("scene.rbxm")).unwrap().as_slice()).unwrap();
        let playback = serde_json::from_slice(&std::fs::read(out.join("playback.json")).unwrap()).unwrap();
        (lines(&read), scene, playback)
    };
    let stated = |scene: &WeakDom, name: &str| -> Option<Variant> {
        let lighting = scene.root().children().iter().map(|r| scene.get_by_ref(*r).unwrap()).find(|instance| instance.class == "Lighting").expect("the scene states the Lighting");
        lighting.properties.get(&rbx_dom_weak::ustr(name)).cloned()
    };
    let last = |playback: &serde_json::Value, name: &str| -> serde_json::Value {
        let mut sets = playback["actions"].as_array().unwrap().iter().filter(|a| a["target"] == "Lighting" && !a["set"][name].is_null());
        sets.next_back().unwrap_or_else(|| panic!("no write of {name}: {playback}"))["set"][name].clone()
    };
    let lit_brightness = crate::project::compatibility_brightness(3.0);
    let plain_brightness = f64::from(crate::project::compatibility_brightness(1.0));
    // (twice: the snapshot's plan made from the file, then the one kept of it)
    for out in ["lit", "lit-kept"] {
        let (read, scene, playback) = record(out, &lit, &[]);
        for (side, label) in [("server", "server"), ("client", "client"), ("client", "restored")] {
            assert!(has(&read, &format!("{side} print: {label}|true|{}|0.25, 0.5, 0.75|-15.5|9.5|5000 8 true", f64::from(lit_brightness))), "{out}: {label}: {read:?}");
        }
        for (name, value) in [
            ("GlobalShadows", Variant::Bool(true)),
            ("Brightness", Variant::Float32(lit_brightness)),
            ("GeographicLatitude", Variant::Float32(-15.5)),
            ("TimeOfDay", Variant::String("09:30:00".into())),
            ("FogEnd", Variant::Float32(5000.0)),
        ] {
            assert_eq!(stated(&scene, name), Some(value), "{out}: {name}");
        }
        assert_eq!(scene.descendants().filter(|instance| instance.class == "Sky").count(), 1, "{out}: the place's sky is in the scene once");
        assert_eq!(last(&playback, "GlobalShadows"), serde_json::json!(true), "{out}: the place's shadows come back");
        assert_eq!(last(&playback, "Brightness"), serde_json::json!(crate::record::encode::round(f64::from(lit_brightness))), "{out}");
    }
    // (a recorder installed once the client has joined, as r-interface's play does, holds the place's sky too)
    let words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--snapshot", &lit.to_string_lossy(), "--seconds", "0.5", "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
    let (_, emulator) = run::execute(&run::parse(&words, false).unwrap(), &Host::default(), false).unwrap();
    let recorder = crate::record::Recorder::install(&emulator.engine, 60.0);
    recorder.sample(&emulator.engine, 0);
    recorder.write(&emulator.engine, &dir.join("late"), serde_json::Map::new()).unwrap();
    let scene = rbx_binary::from_reader(std::fs::read(dir.join("late").join("scene.rbxm")).unwrap().as_slice()).unwrap();
    assert_eq!(stated(&scene, "Brightness"), Some(Variant::Float32(lit_brightness)));
    assert_eq!(scene.descendants().filter(|instance| instance.class == "Sky").count(), 1, "the sky the client joined with");
    drop(emulator);
    let (read, scene, playback) = record("plain", &plain, &[]);
    for (side, label) in [("server", "server"), ("client", "client"), ("client", "restored")] {
        assert!(read.iter().any(|line| line.starts_with(&format!("{side} print: {label}|false|{plain_brightness}|0.5")) && line.ends_with("|14|100000 nil false")), "{label}: {read:?}");
    }
    assert_eq!(stated(&scene, "GlobalShadows"), Some(Variant::Bool(false)));
    assert_eq!(stated(&scene, "TimeOfDay"), Some(Variant::String("14:00:00".into())));
    // (a place without the migration marker: the client's style, which the renderer draws, not the server's)
    assert_eq!(stated(&scene, "LightingStyle"), Some(Variant::Enum(rbx_dom_weak::types::Enum::from_u32(1))));
    assert_eq!(stated(&scene, "PrioritizeLightingQuality"), Some(Variant::Bool(false)));
    assert_eq!(last(&playback, "GlobalShadows"), serde_json::json!(false), "a place without shadows gets none");
    // (with the place's Studio hierarchy too, as a game's checkout has, the place file still says what its Lighting is)
    // (a place of another name: the Lobby's place content would give its Lighting the published lobby's values)
    let (_project, root) = studio_project("place-lighting-studio");
    let top = root.parent().unwrap();
    std::fs::write(top.join(crate::project::PLACES_FILE), r#"{"environments":[{"name":"Plain","projectFile":"place/default.project.json"}]}"#).unwrap();
    std::fs::rename(top.join(crate::project::SNAPSHOTS_DIR).join("Lobby.json"), top.join(crate::project::SNAPSHOTS_DIR).join("Plain.json")).unwrap();
    let (read, scene, _) = record("plain-studio", &plain, &["--roots", &root.to_string_lossy()]);
    assert_eq!(stated(&scene, "GlobalShadows"), Some(Variant::Bool(false)), "{read:?}");
}

/// A Compatibility place file whose Lighting lacks the migration marker gets what Studio does to its Lighting as it opens it: a
/// ColorGradingEffect "ColorGrading" (Retro) and a BloomEffect "Bloom" (Intensity 0, Size 24, Threshold 0.95), both enabled, where it
/// saves no effect or only a disabled BloomEffect (kept), none where it saves an enabled BloomEffect and a ColorGradingEffect (kept, the
/// ColorGradingEffect's preset 0 read as Retro),
/// and Brightness 1.98125 for an unsaved or saved Brightness of 1 at exposure 0. The server holds them and the client takes them with
/// the server's Lighting (a Studio play test, 0.751.0.7511587: the server's Script and the client's LocalScript read the same two);
/// a Lighting that saves no Technology is Compatibility's; nothing changes with the marker or for another Technology (project.rs
/// `migrate_compatibility`).
#[test]
fn a_compatibility_place_gives_studios_color_grading_and_bloom() {
    use rbx_dom_weak::types::{Attributes, Enum, Variant};
    use rbx_dom_weak::{InstanceBuilder, WeakDom};
    let dir = scratch("compatibility-effects");
    let save = |name: &str, technology: Option<u32>, marker: bool, saved: Vec<InstanceBuilder>| -> String {
        let mut lighting = InstanceBuilder::new("Lighting").with_property("LightingStyle", Variant::Enum(Enum::from_u32(0))).with_property("PrioritizeLightingQuality", true);
        if let Some(technology) = technology {
            lighting = lighting.with_property("Technology", Variant::Enum(Enum::from_u32(technology)));
        }
        if marker {
            lighting = lighting.with_property("Attributes", Attributes::new().with("RBX_LightingTechnologyUnifiedMigration", true));
        }
        for child in saved {
            lighting = lighting.with_child(child);
        }
        let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("ReplicatedStorage")).with_child(lighting));
        let path = dir.join(name);
        rbx_binary::to_writer(std::fs::File::create(&path).unwrap(), &dom, dom.root().children()).unwrap();
        path.to_string_lossy().into_owned()
    };
    let read = r##"
local Lighting = game:GetService("Lighting")
local function Read(Side)
	local Names = {}
	for _, Child in Lighting:GetChildren() do
		local Text = Child.ClassName .. ":" .. Child.Name .. ":" .. tostring(Child.Enabled)
		if Child:IsA("ColorGradingEffect") then
			Text ..= ":" .. Child.TonemapperPreset.Name
		elseif Child:IsA("BloomEffect") then
			Text ..= string.format(":%g:%g:%g", Child.Intensity, Child.Size, Child.Threshold)
		end
		table.insert(Names, Text)
	end
	table.sort(Names)
	print(Side .. " [" .. table.concat(Names, " ") .. "]")
	print(string.format("%s brightness %g exposure %g", Side, Lighting.Brightness, Lighting.ExposureCompensation))
	local Attributes = {}
	for _, Name in { "RBX_LightingTechnologyUnifiedMigration", "RBX_OriginalTechnologyOnFileLoad", "RBX_LightingCompatibilityMigrated", "RBX_BackupBrightness", "RBX_BackupExposureCompensation" } do
		table.insert(Attributes, tostring(Lighting:GetAttribute(Name)))
	end
	print(Side .. " attributes " .. table.concat(Attributes, " "))
end
"##;
    let both = dir.join("Both.luau");
    std::fs::write(&both, format!("{read}return {{ Server = function() Read(\"server\") end, Client = function() Read(\"client\") end }}")).unwrap();
    let run_place = |place: &str| -> Vec<String> {
        let words: Vec<String> = ["--harness", &both.to_string_lossy(), "--seconds", "0.1", "--run-context", "loopback", "--snapshot", place]
            .iter()
            .map(|s| s.to_string())
            .collect();
        lines(&run::run_only(&run::parse(&words, false).unwrap(), &Host::default()).unwrap())
    };
    let check = |label: &str, read: &[String], children: &str, brightness: Option<&str>| {
        for side in ["server", "client"] {
            assert!(has(read, &format!("{side} print: {side} [{children}]")), "{label}: the {side} [{children}]: {read:?}");
            if let Some(brightness) = brightness {
                assert!(has(read, &format!("{side} print: {side} brightness {brightness} exposure 0")), "{label}: the {side}'s Brightness {brightness}: {read:?}");
            }
        }
    };
    let added = "BloomEffect:Bloom:true:0:24:0.95 ColorGradingEffect:ColorGrading:true:Retro";
    let compatibility = run_place(&save("compatibility.rbxl", Some(2), false, Vec::new()));
    check("Compatibility", &compatibility, added, Some("1.98125"));
    let unsaved = run_place(&save("none.rbxl", None, false, Vec::new()));
    check("no Technology saved", &unsaved, added, Some("1.98125"));
    let disabled = || InstanceBuilder::new("BloomEffect").with_name("SavedBloom").with_property("Enabled", false).with_property("Intensity", 0.4f32);
    check(
        "Compatibility with a saved disabled Bloom",
        &run_place(&save("disabled.rbxl", Some(2), false, vec![disabled()])),
        "BloomEffect:Bloom:true:0:24:0.95 BloomEffect:SavedBloom:false:0.4:24:0.95 ColorGradingEffect:ColorGrading:true:Retro",
        None,
    );
    let enabled_bloom = || InstanceBuilder::new("BloomEffect").with_name("SavedBloom").with_property("Intensity", 0.25f32).with_property("Size", 12.0f32).with_property("Threshold", 1.5f32);
    let both_saved = || vec![enabled_bloom(), InstanceBuilder::new("ColorGradingEffect").with_name("SavedGrading").with_property("TonemapperPreset", Enum::from_u32(0))];
    check(
        "Compatibility with a saved enabled Bloom and ColorGrading",
        &run_place(&save("saved.rbxl", Some(2), false, both_saved())),
        "BloomEffect:SavedBloom:true:0.25:12:1.5 ColorGradingEffect:SavedGrading:true:Retro",
        Some("1.98125"),
    );
    // (each of Studio's single-effect places)
    let grading = |enabled: bool| InstanceBuilder::new("ColorGradingEffect").with_name("SavedGrading").with_property("Enabled", enabled).with_property("TonemapperPreset", Enum::from_u32(0));
    for (label, saved, children) in [
        ("an enabled ColorGrading", vec![grading(true)], "BloomEffect:Bloom:true:0:24:0.95 ColorGradingEffect:SavedGrading:true:Retro"),
        ("a disabled ColorGrading", vec![grading(false)], "BloomEffect:Bloom:true:0:24:0.95 ColorGradingEffect:SavedGrading:true:Retro"),
        ("an enabled Bloom", vec![enabled_bloom()], "BloomEffect:SavedBloom:true:0.25:12:1.5 ColorGradingEffect:ColorGrading:true:Retro"),
    ] {
        check(&format!("Compatibility with {label}"), &run_place(&save("single.rbxl", Some(2), false, saved)), children, None);
    }
    let correction = || InstanceBuilder::new("ColorCorrectionEffect").with_name("SavedCorrection").with_property("Enabled", true);
    let read = run_place(&save("correction.rbxl", Some(2), false, vec![correction()]));
    for side in ["server", "client"] {
        let line = read.iter().find(|line| line.starts_with(&format!("{side} print: {side} ["))).expect("Lighting's children");
        assert!(line.contains("ColorGradingEffect:ColorGrading:true:Retro") && line.contains("BloomEffect:Bloom:true:0:24:0.95"), "a ColorCorrection counts for neither: {line}");
    }
    let marked = run_place(&save("marked.rbxl", Some(2), true, Vec::new()));
    check("Compatibility with the marker", &marked, "", None);
    // (the attributes Studio leaves: the marker and the file's Technology everywhere, Legacy as 1 and none as 2; Compatibility's
    // backups of what it had)
    let attributes = |label: &str, read: &[String], wanted: &str| {
        for side in ["server", "client"] {
            assert!(has(read, &format!("{side} print: {side} attributes {wanted}")), "{label}: the {side}'s attributes {wanted}: {read:?}");
        }
    };
    attributes("Compatibility", &compatibility, "true 2 true 1 0");
    attributes("no Technology saved", &unsaved, "true 2 true 1 0");
    attributes("the marker", &marked, "true nil nil nil nil");
    for (technology, left) in [(0, Some(("Legacy", "true 1 nil nil nil"))), (1, Some(("Voxel", "true 1 nil nil nil"))), (3, None), (4, Some(("Future", "true 4 nil nil nil"))), (5, None)] {
        let read = run_place(&save(&format!("technology-{technology}.rbxl"), Some(technology), false, Vec::new()));
        check(&format!("Technology {technology}"), &read, "", None);
        if let Some((label, wanted)) = left {
            attributes(label, &read, wanted);
        }
    }
}

/// A loopback client's recording states the clouds its place's Terrain draws, from the first frame and as the run changes them
/// (public issue 50): the client takes them at the join, before the recorder is there, so no write of them was seen and a played
/// place had none. The clouds drawn are the first enabled Clouds in the Terrain, whatever its name (its documentation: they draw as
/// the Terrain's child, `Enabled` switches between several). A run that never draws clouds sets nothing.
#[test]
fn a_loopback_clients_recording_states_the_clouds_its_terrain_draws() {
    use rbx_dom_weak::{InstanceBuilder, WeakDom};
    let dir = scratch("place-clouds");
    let clouds = |name: &str, enabled: bool, cover: f32| InstanceBuilder::new("Clouds").with_name(name).with_property("Enabled", enabled).with_property("Cover", cover).with_property("Density", 0.375f32);
    let place = |name: &str, held: Option<Vec<InstanceBuilder>>| -> std::path::PathBuf {
        let workspace = InstanceBuilder::new("Workspace").with_children(held.map(|held| InstanceBuilder::new("Terrain").with_children(held)));
        let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(workspace).with_child(InstanceBuilder::new("Lighting").with_property("Brightness", 3.0f32)));
        let path = dir.join(name);
        let file = std::fs::File::create(&path).unwrap();
        if name.ends_with(".rbxl") { rbx_binary::to_writer(file, &dom, dom.root().children()).unwrap() } else { rbx_xml::to_writer_default(file, &dom, dom.root().children()).unwrap() }
        path
    };
    // the playback's sets of the clouds in a run whose client makes `change` after 0.2 seconds
    // (a harness file of its own each: a process that keeps its sources reads a path once)
    let runs = std::cell::Cell::new(0);
    let record = |place: &Path, change: &str| -> Vec<serde_json::Value> {
        runs.set(runs.get() + 1);
        let harness = dir.join(format!("Clouds{}.luau", runs.get()));
        let source = format!(
            r#"
local Terrain = workspace.Terrain
return {{
	Client = function()
		local Clouds = Terrain:FindFirstChildOfClass("Clouds")
		task.wait(0.2)
		{change}
		print("changed {}")
	end,
}}
"#,
            runs.get()
        );
        std::fs::write(&harness, source).unwrap();
        let out = dir.join("out");
        let words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--snapshot", &place.to_string_lossy(), "--seconds", "0.5", "--run-context", "loopback", "--out", &out.to_string_lossy()].iter().map(|s| s.to_string()).collect();
        let summary = run::record(&run::parse(&words, true).unwrap(), &Host::default()).unwrap();
        assert_eq!(summary["status"], "ok", "{change}: {summary}");
        let events = std::fs::read_to_string(out.join("events.json")).unwrap();
        assert!(events.contains(&format!("changed {}", runs.get())), "{change}: its script ran to its end: {events}");
        let playback: serde_json::Value = serde_json::from_slice(&std::fs::read(out.join("playback.json")).unwrap()).unwrap();
        playback["actions"].as_array().unwrap().iter().filter(|action| action["target"] == "Workspace.Terrain.Clouds").cloned().collect()
    };
    // what they leave the clouds at by a second: Enabled, Cover and Density; None: nothing was set
    let shown = |actions: &[serde_json::Value], until: f64| -> Option<(bool, f64, f64)> {
        let last = |name: &str| actions.iter().rfind(|action| action["at"].as_f64().unwrap() <= until && !action["set"][name].is_null()).map(|action| action["set"][name].clone());
        Some((last("Enabled")?.as_bool()?, last("Cover")?.as_f64()?, last("Density")?.as_f64()?))
    };
    let on = (true, 0.5, 0.375);
    let off = (false, 0.5, 0.375);
    for name in ["saved.rbxl", "saved.rbxlx"] {
        let saved = place(name, Some(vec![clouds("Weather", true, 0.5)]));
        // (Cover 0.5 is a new Clouds' own value: it is stated all the same)
        assert_eq!(shown(&record(&saved, ""), 0.0), Some(on), "{name}: the place's clouds from the first frame");
    }
    let saved = dir.join("saved.rbxl");
    for (change, ends) in [
        ("Clouds:Destroy()", off),
        ("Clouds.Parent = game.ReplicatedStorage", off),
        ("Clouds.Enabled = false", off),
        ("Clouds.Name = \"Other\"", on),
        ("Clouds.Parent = nil Clouds.Parent = Terrain", on),
        ("Clouds.Parent = nil task.wait(0.1) Clouds.Parent = Terrain", on),
        ("Clouds.Cover = 0.25 Clouds.Density = 0.75", (true, 0.25, 0.75)),
        ("Clouds.Parent = nil Clouds.Cover = 0.25 task.wait(0.1) Clouds.Parent = Terrain", (true, 0.25, 0.375)),
        ("local New = Instance.new(\"Clouds\") New.Cover = 0.75 New.Density = 0.25 New.Parent = Terrain Clouds:Destroy()", (true, 0.75, 0.25)),
    ] {
        let actions = record(&saved, change);
        assert_eq!((shown(&actions, 0.1), shown(&actions, 1.0)), (Some(on), Some(ends)), "{change}: {actions:?}");
    }
    // the one switched on of several, then the other
    let two = place("two.rbxl", Some(vec![clouds("Storm", false, 0.875), clouds("Fair", true, 0.25)]));
    let actions = record(&two, "Terrain.Storm.Enabled = true Terrain.Fair.Enabled = false");
    assert_eq!((shown(&actions, 0.1), shown(&actions, 1.0)), (Some((true, 0.25, 0.375)), Some((true, 0.875, 0.375))), "{actions:?}");
    // none drawn at the start: nothing is set until some are, and then every value they hold
    for (name, held) in [("off.rbxl", Some(vec![clouds("Clouds", false, 0.25)])), ("none.rbxl", Some(Vec::new())), ("no-terrain.rbxl", None)] {
        let place = place(name, held);
        assert!(record(&place, "").is_empty(), "{name}");
        let change = if name == "off.rbxl" { "Clouds.Enabled = true" } else { "Clouds = Instance.new(\"Clouds\") Clouds.Cover = 0.25 Clouds.Density = 0.375 Clouds.Parent = Terrain" };
        let actions = record(&place, change);
        assert_eq!((shown(&actions, 0.1), shown(&actions, 1.0)), (None, Some((true, 0.25, 0.375))), "{name}: {actions:?}");
    }
}

/// A client takes a Compatibility place's converted Lighting as its server has it, whichever way it joins: at the start, in a session in
/// progress (`joinAt`), and beside a server on a thread of its own. The last two ran the conversion again on the server's result.
#[test]
fn a_compatibility_places_lighting_is_converted_once_for_every_client() {
    use rbx_dom_weak::types::{Enum, Variant};
    use rbx_dom_weak::{InstanceBuilder, WeakDom};
    let dir = scratch("compatibility-joins");
    let place = dir.join("compatibility.rbxl");
    let lighting = InstanceBuilder::new("Lighting").with_property("Technology", Variant::Enum(Enum::from_u32(2)));
    let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("ReplicatedStorage")).with_child(lighting));
    rbx_binary::to_writer(std::fs::File::create(&place).unwrap(), &dom, dom.root().children()).unwrap();
    let harness = dir.join("Read.luau");
    let source = r#"
local Lighting = game:GetService("Lighting")
local function Read(Side)
	print(string.format("%s %g %g %s %d", Side, Lighting.Brightness, Lighting:GetAttribute("RBX_BackupBrightness"), Lighting.LightingStyle.Name, #Lighting:GetChildren()))
end
return { Server = function() Read("server") end, Client = function() Read("client") end }
"#;
    std::fs::write(&harness, source).unwrap();
    let run_with = |extra: &[&str]| -> Vec<String> {
        let mut words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--seconds", "0.5", "--run-context", "loopback", "--snapshot", &place.to_string_lossy()].iter().map(|s| s.to_string()).collect();
        words.extend(extra.iter().map(|s| s.to_string()));
        lines(&run::run_only(&run::parse(&words, false).unwrap(), &Host::default()).unwrap())
    };
    let late = run_with(&["--client-profile", r#"[{"identity":{"userId":1,"name":"A"}},{"identity":{"userId":2,"name":"B"},"joinAt":0.1}]"#]);
    let (server, client) = ("server print: server 1.98125 1 Soft 2", "client print: client 1.98125 1 Soft 2");
    assert_eq!(late, [server, client, client], "the client there from the start and the one that joins later");
    let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2")), ("R_ENGINE_LOOPBACK_THREADS", Some("1"))]).unwrap();
    let _here = crate::env_track::enter(Some(job));
    let threaded = run_with(&[]);
    for line in [server, client] {
        assert!(has(&threaded, line), "a threaded pair: {line}: {threaded:?}");
    }
}

/// A place file whose Lighting lacks the engine's migration marker (RBX_LightingTechnologyUnifiedMigration) gives a client and
/// Studio's edit view the LightingStyle and PrioritizeLightingQuality its Technology becomes, whatever it saves, a Studio play test's
/// server those too, and a live game's server the file's (project.rs `migrate_place_lighting`: the table, measured on 0.750, and a
/// play test's server on 0.751); one that has it, as the places Studio saves, gives
/// every side the file's. A project's own values are the run's on both sides, and a run with no place file has none of it.
#[test]
fn a_place_files_technology_becomes_the_clients_lighting_style() {
    use rbx_dom_weak::types::{Attributes, Enum, Variant};
    use rbx_dom_weak::{InstanceBuilder, WeakDom};
    let dir = scratch("lighting-migration");
    let save = |name: &str, lighting: Option<InstanceBuilder>| -> String {
        let mut root = InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("ReplicatedStorage"));
        if let Some(lighting) = lighting {
            root = root.with_child(lighting);
        }
        let dom = WeakDom::new(root);
        let path = dir.join(name);
        rbx_binary::to_writer(std::fs::File::create(&path).unwrap(), &dom, dom.root().children()).unwrap();
        path.to_string_lossy().into_owned()
    };
    let saved = |soft: bool, prioritize: bool, technology: Option<u32>, marker: Option<bool>| -> InstanceBuilder {
        let mut lighting = InstanceBuilder::new("Lighting")
            .with_property("LightingStyle", Variant::Enum(Enum::from_u32(u32::from(soft))))
            .with_property("PrioritizeLightingQuality", prioritize);
        if let Some(technology) = technology {
            lighting = lighting.with_property("Technology", Variant::Enum(Enum::from_u32(technology)));
        }
        if let Some(marker) = marker {
            lighting = lighting.with_property("Attributes", Attributes::new().with("RBX_LightingTechnologyUnifiedMigration", marker));
        }
        lighting
    };
    let read = r##"
local Lighting = game:GetService("Lighting")
local function Read(Side)
	print(Side .. " " .. Lighting.LightingStyle.Name .. " " .. tostring(Lighting.PrioritizeLightingQuality))
end
"##;
    let both = dir.join("Both.luau");
    std::fs::write(&both, format!("{read}return {{ Server = function() Read(\"server\") end, Client = function() Read(\"client\") end }}")).unwrap();
    let one = dir.join("One.luau");
    std::fs::write(&one, format!("{read}return function() Read(\"run\") end")).unwrap();
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let run_of = |harness: &Path, context: &str, extra: &[&str]| -> Vec<String> {
        let mut words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--seconds", "0.1", "--run-context", context].iter().map(|s| s.to_string()).collect();
        words.extend(extra.iter().map(|s| s.to_string()));
        lines(&run::run_only(&run::parse(&words, false).unwrap(), &Host::default()).unwrap())
    };
    // (`server` is a live game's; a play test's server reads what its client does, the values Studio made of the place it opened)
    let sides = |label: &str, extra: &[&str], server: &str, client: &str| {
        for (studio, server) in [("false", server), ("true", client)] {
            let mut words = vec!["--studio", studio];
            words.extend(extra);
            let read = run_of(&both, "loopback", &words);
            assert!(has(&read, &format!("server print: server {server}")), "{label}, studio {studio}: the server {server}: {read:?}");
            assert!(has(&read, &format!("client print: client {client}")), "{label}, studio {studio}: the client {client}: {read:?}");
        }
    };

    // (Technology -> what a client has of it, over both of the file's saved pairs)
    for (technology, client) in [
        (None, "Soft false"),
        (Some(0), "Soft false"),
        (Some(1), "Soft false"),
        (Some(2), "Soft false"),
        (Some(3), "Soft true"),
        (Some(4), "Realistic true"),
        (Some(5), "Soft false"),
    ] {
        for (soft, prioritize, server) in [(true, true, "Soft true"), (false, false, "Realistic false")] {
            let place = save("technology.rbxl", Some(saved(soft, prioritize, technology, None)));
            sides(&format!("Technology {technology:?}"), &["--snapshot", &place], server, client);
        }
    }
    let unsaved = save("unsaved.rbxl", Some(InstanceBuilder::new("Lighting")));
    sides("a Lighting that saves nothing", &["--snapshot", &unsaved], "Realistic true", "Soft false");
    let without = save("without.rbxl", None);
    sides("a place without a Lighting", &["--snapshot", &without], "Realistic true", "Soft false");

    let marked = save("marked.rbxl", Some(saved(true, false, Some(4), Some(true))));
    sides("the marker", &["--snapshot", &marked], "Soft false", "Soft false");
    let marked_false = save("marked-false.rbxl", Some(saved(true, true, Some(4), Some(false))));
    sides("the marker false", &["--snapshot", &marked_false], "Soft true", "Realistic true");

    // (a run of one side: a client, Studio's edit view and a play test's server have the migrated values, a live server the file's)
    let future = save("future.rbxl", Some(saved(true, false, Some(4), None)));
    for (context, mode, studio, wanted) in [
        ("client", "play", "true", "Realistic true"),
        ("edit", "edit", "true", "Realistic true"),
        ("server", "play", "true", "Realistic true"),
        ("server", "play", "false", "Soft false"),
    ] {
        let read = run_of(&one, context, &["--mode", mode, "--studio", studio, "--snapshot", &future]);
        assert!(read.iter().any(|line| line.ends_with(&format!("run {wanted}"))), "{context}, studio {studio}: {wanted}: {read:?}");
    }

    // (what a project gives stays: both values, then one of them beside the place's other; the file's own value given too)
    let project = |name: &str, properties: &str| -> String {
        let root = dir.join(name);
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("default.project.json");
        std::fs::write(&file, format!(r#"{{ "name": "Lit", "tree": {{ "$className": "DataModel", "Lighting": {{ "$properties": {{ {properties} }} }} }} }}"#)).unwrap();
        file.to_string_lossy().into_owned()
    };
    let given = project("given", r#""LightingStyle": "Soft", "PrioritizeLightingQuality": false"#);
    sides("a project's values over the place's", &["--snapshot", &future, "--rojo", &given], "Soft false", "Soft false");
    let style = project("style", r#""LightingStyle": "Soft""#);
    sides("a project's style beside the place's quality", &["--snapshot", &future, "--rojo", &style], "Soft false", "Soft true");
    sides("a project alone", &["--rojo", &style], "Soft true", "Soft true");
    sides("no place", &["--roots", &empty.to_string_lossy()], "Realistic true", "Realistic true");
}

/// A MeshPart from a model file reaches the client's recording with the file's InitialSize, which r-object scales its mesh by
/// (Size / InitialSize), whichever way it came: in the client's first copy of the world (mounted, or cloned by the server
/// before the join), as a new tree after it (cloned, or made before and moved in), and cloned by the client from its copy; from
/// a .rbxm and from a Rojo .model.json alike. The client's copies had none (the file's value was kept beside the properties,
/// where replication does not look), so the scene file gave them 0, 0, 0 and r-object drew a game's knife prefab Size times its mesh:
/// a long rod of a handle and a thin blade. A script still reads no InitialSize.
#[test]
fn a_file_meshparts_initial_size_reaches_the_clients_recording() {
    use rbx_dom_weak::{InstanceBuilder, WeakDom, types::{Variant, Vector3}};
    let dir = scratch("initial-size");
    let knife = dir.join("Knife.rbxm");
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let root = dom.root_ref();
    let part = dom.insert(
        root,
        InstanceBuilder::new("MeshPart")
            .with_name("Knife")
            .with_property("MeshId", rbx_dom_weak::types::ContentId::from("rbxassetid://1"))
            .with_property("InitialSize", Vector3::new(0.355, 3.0, 0.768))
            .with_property("Size", Vector3::new(0.71, 6.0, 1.536))
            .with_property("Anchored", true),
    );
    let mut bytes = Vec::new();
    rbx_binary::to_writer(&mut bytes, &dom, &[part]).unwrap();
    std::fs::write(&knife, bytes).unwrap();
    let json = dir.join("JsonKnife.model.json");
    std::fs::write(&json, r#"{ "className": "MeshPart", "properties": { "InitialSize": [0.355, 3.0, 0.768], "Size": [0.71, 6.0, 1.536], "Anchored": true, "MeshId": "rbxassetid://1" } }"#).unwrap();
    let harness = dir.join("Knives.luau");
    std::fs::write(
        &harness,
        r##"
local Storage = game:GetService("ReplicatedStorage")
local ServerStorage = game:GetService("ServerStorage")
return {
	Server = function(Context)
		assert(not pcall(function() return Storage.Knife.InitialSize end), "a script reads no InitialSize")
		for _, Name in { "Knife", "JsonKnife" } do
			local Early = Storage[Name]:Clone()
			Early.Name = "Early" .. Name
			Early.Parent = workspace
		end
		local Held = Storage.Knife:Clone()
		Held.Name = "Moved"
		Held.Parent = ServerStorage
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.05)
		local Late = Storage.Knife:Clone()
		Late.Name = "Late"
		Late.Parent = workspace
		Held.Parent = workspace
	end,
	Client = function(Context)
		local Own = Storage:WaitForChild("Knife"):Clone()
		Own.Name = "ClientClone"
		Own.Parent = workspace
		assert(not pcall(function() return Own.InitialSize end), "a script reads no InitialSize")
	end,
}
"##,
    )
    .unwrap();
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let out = dir.join("out");
    let mounts = [format!("ReplicatedStorage/Knife={}", knife.to_string_lossy()), format!("ReplicatedStorage/JsonKnife={}", json.to_string_lossy()), format!("Workspace/Loaded={}", knife.to_string_lossy())];
    let mut words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &empty.to_string_lossy(), "--seconds", "0.2", "--run-context", "loopback", "--out", &out.to_string_lossy()].iter().map(|s| s.to_string()).collect();
    for mount in &mounts {
        words.extend(["--mount".to_string(), mount.clone()]);
    }
    let summary = run::record(&run::parse(&words, true).unwrap(), &Host::default()).unwrap();
    assert_eq!(summary["status"], "ok", "{summary}");
    let scene = rbx_binary::from_reader(std::fs::read(out.join("scene.rbxm")).unwrap().as_slice()).unwrap();
    let wrong: Vec<String> = ["Loaded", "EarlyKnife", "EarlyJsonKnife", "Late", "Moved", "ClientClone"]
        .into_iter()
        .filter_map(|name| {
            let part = scene.descendants().find(|instance| instance.name == name && instance.class == "MeshPart").unwrap_or_else(|| panic!("{name} recorded"));
            let initial = part.properties.get(&rbx_dom_weak::ustr("InitialSize"));
            (!matches!(initial, Some(Variant::Vector3(size)) if *size == Vector3::new(0.355, 3.0, 0.768))).then(|| format!("{name}: {initial:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// A client draws a server's ViewportFrame through the server's camera, which it has no copy of (CurrentCamera reads nil there), and
/// follows it; a file's frame, which holds a view and no CurrentCamera, and the clones of either side keep theirs. A camera the client
/// gives the frame is its own: the server's writes to CurrentCamera leave it, and the frame has what either side gave it last, the server
/// only the property of the view that changed, the client's camera both with any change of its own. A frame back from ServerStorage takes the server's view, and its Changed names none of it (Studio 0.751).
#[test]
fn a_viewport_frames_view_reaches_the_clients_recording() {
    use rbx_dom_weak::{InstanceBuilder, WeakDom, types::{CFrame, Matrix3, Variant, Vector3}};
    let dir = scratch("viewport-view");
    let saved = dir.join("Saved.rbxm");
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let root = dom.root_ref();
    let frame = dom.insert(
        root,
        InstanceBuilder::new("ViewportFrame")
            .with_name("Saved")
            .with_property("CameraCFrame", CFrame::new(Vector3::new(2.0, 3.0, 4.0), Matrix3::identity()))
            .with_property("CameraFieldOfView", 0.5f32),
    );
    let mut bytes = Vec::new();
    rbx_binary::to_writer(&mut bytes, &dom, &[frame]).unwrap();
    std::fs::write(&saved, bytes).unwrap();
    let harness = dir.join("Views.luau");
    std::fs::write(
        &harness,
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function(Context)
		local Board = Instance.new("Part")
		Board.Name = "Board"
		Board.Anchored = true
		local Gui = Instance.new("SurfaceGui")
		Gui.Name = "Gui"
		Gui.Parent = Board
		Board.Parent = workspace
		local function Make(Name)
			local Frame = Instance.new("ViewportFrame")
			Frame.Name = Name
			local Camera = Instance.new("Camera")
			Camera.CFrame = CFrame.new(0, 0, 12)
			Camera.FieldOfView = 40
			Camera.Parent = Frame
			Frame.CurrentCamera = Camera
			Frame.Parent = Gui
			return Frame, Camera
		end
		local Early, EarlyCamera = Make("Early")
		local Nil = Make("Nil")
		local _, BothCamera = Make("Both")
		local Mine = Make("Mine")
		local _, PlaceCamera = Make("Place")
		local Back, BackCamera = Make("Back")
		local Bare, Again = Instance.new("ViewportFrame"), Instance.new("ViewportFrame")
		Bare.Name, Again.Name = "Bare", "Again"
		Bare.Parent, Again.Parent = Gui, Gui
		local Changed = {}
		for _, Name in { "Angle", "Focus", "Parent", "Same" } do
			local _, Camera = Make(Name)
			table.insert(Changed, Camera)
		end
		local EarlyClone = Early:Clone()
		EarlyClone.Name = "EarlyClone"
		EarlyClone.Parent = Gui
		Storage.Saved:Clone().Parent = Gui
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		local _, LateCamera = Make("Late")
		task.wait(0.2)
		EarlyCamera.CFrame = CFrame.new(6, 8, 16)
		LateCamera.FieldOfView = 60
		BothCamera.CFrame = CFrame.new(6, 8, 16)
		PlaceCamera.CFrame = CFrame.new(6, 8, 16)
		for _, Camera in Changed do
			Camera.CFrame = CFrame.new(6, 8, 16)
			Camera.FieldOfView = 50
		end
		Nil.CurrentCamera = nil
		Mine.CurrentCamera = nil
		for _, Frame in { Back, Bare, Again } do
			Frame.Parent = game:GetService("ServerStorage")
		end
		task.wait(0.1)
		BackCamera.CFrame = CFrame.new(6, 8, 16)
		for _, Frame in { Back, Bare, Again } do
			Frame.Parent = Gui
		end
	end,
	Client = function(Context)
		local Gui = workspace:WaitForChild("Board"):WaitForChild("Gui")
		local Early = Gui:WaitForChild("Early")
		assert(Early.CurrentCamera == nil)
		local Own = Early:Clone()
		Own.Name = "ClientClone"
		Own.Parent = Gui
		local function Give(Name)
			local Camera = Instance.new("Camera")
			Camera.CFrame = CFrame.new(1, 2, 3)
			Camera.FieldOfView = 60
			Gui:WaitForChild(Name).CurrentCamera = Camera
			return Camera
		end
		local Both, Mine = Give("Both"), Give("Mine")
		Give("Place")
		local Back, Bare, Again = Give("Back"), Give("Bare"), Give("Again")
		local Angle, Focus, Parent, Same = Give("Angle"), Give("Focus"), Give("Parent"), Give("Same")
		local Named = {}
		for _, Name in { "Back", "Bare" } do
			Gui[Name].Changed:Connect(function(Property)
				table.insert(Named, `{Name}.{Property}`)
			end)
		end
		task.wait(0.5)
		table.sort(Named)
		assert(table.concat(Named, " ") == "Back.Parent Back.Parent Bare.Parent Bare.Parent", table.concat(Named, " "))
		assert(Gui.Back.CurrentCamera == Back and Gui.Bare.CurrentCamera == Bare and Gui.Again.CurrentCamera == Again, "a frame back has the client's")
		Again.FieldOfView = 30
		assert(Gui.Both.CurrentCamera == Both and Gui.Mine.CurrentCamera == Mine, "the client's own cameras stay")
		Both.CFrame = CFrame.new(-1, -2, -3)
		Angle.FieldOfView = 30
		Focus.Focus = CFrame.new(4, 4, 4)
		Parent.Parent = Gui
		Same.CFrame = CFrame.new(1, 2, 3)
		Same.FieldOfView = 60
	end,
}
"##,
    )
    .unwrap();
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let out = dir.join("out");
    let mount = format!("ReplicatedStorage/Saved={}", saved.to_string_lossy());
    let words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &empty.to_string_lossy(), "--seconds", "0.8", "--run-context", "loopback", "--out", &out.to_string_lossy(), "--mount", &mount]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let summary = run::record(&run::parse(&words, true).unwrap(), &Host::default()).unwrap();
    assert_eq!(summary["status"], "ok", "{summary}");
    let scene = rbx_binary::from_reader(std::fs::read(out.join("scene.rbxm")).unwrap().as_slice()).unwrap();
    let playback: serde_json::Value = serde_json::from_slice(&std::fs::read(out.join("playback.json")).unwrap()).unwrap();
    // each frame's view as it appears, and what the playback last sets of it
    let view = |name: &str| {
        let frame = scene.descendants().find(|instance| instance.name == name && instance.class == "ViewportFrame").unwrap_or_else(|| panic!("{name} recorded"));
        let (Some(Variant::CFrame(cframe)), Some(&Variant::Float32(fov))) =
            (frame.properties.get(&rbx_dom_weak::ustr("CameraCFrame")), frame.properties.get(&rbx_dom_weak::ustr("CameraFieldOfView")))
        else {
            panic!("{name} holds no view")
        };
        let target = format!("Board.Gui.{name}");
        let last = |property: &str| {
            let sets = playback["actions"].as_array().unwrap().iter().filter(|a| a["target"] == target.as_str() && !a["set"][property].is_null()).map(|a| (a["at"].as_f64().unwrap(), a["set"][property].clone()));
            let keys = playback["tweens"].as_array().unwrap().iter().filter(|t| t["target"] == target.as_str() && t["property"] == property);
            let keys = keys.flat_map(|t| t["keys"].as_array().unwrap().iter().map(|key| (key["at"].as_f64().unwrap(), key["value"].clone())));
            sets.chain(keys).max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, value)| value)
        };
        let place = last("CameraCFrame").map_or([cframe.position.x, cframe.position.y, cframe.position.z], |value| [0usize, 1, 2].map(|axis| value[axis].as_f64().unwrap() as f32));
        // (degrees, as far as playback.json's five decimals tell)
        let degrees = |radians: f64| (radians.to_degrees() * 1e3).round() / 1e3;
        ([cframe.position.x, cframe.position.y, cframe.position.z], degrees(f64::from(fov)), place, degrees(last("CameraFieldOfView").map_or(f64::from(fov), |value| value.as_f64().unwrap())))
    };
    let (start, wide, narrow) = ([0.0, 0.0, 12.0], 70.0, 40.0);
    for (name, expected) in [
        ("Early", (start, narrow, [6.0, 8.0, 16.0], narrow)),
        ("EarlyClone", (start, narrow, start, narrow)),
        ("ClientClone", (start, narrow, start, narrow)),
        ("Late", (start, narrow, start, 60.0)),
        ("Nil", (start, narrow, [0.0; 3], wide)),
        ("Both", ([1.0, 2.0, 3.0], 60.0, [-1.0, -2.0, -3.0], 60.0)),
        ("Mine", ([1.0, 2.0, 3.0], 60.0, [0.0; 3], wide)),
        ("Place", ([1.0, 2.0, 3.0], 60.0, [6.0, 8.0, 16.0], 60.0)),
        ("Back", ([1.0, 2.0, 3.0], 60.0, [6.0, 8.0, 16.0], narrow)),
        ("Bare", ([1.0, 2.0, 3.0], 60.0, [0.0; 3], wide)),
        ("Again", ([1.0, 2.0, 3.0], 60.0, [1.0, 2.0, 3.0], 30.0)),
        ("Angle", ([1.0, 2.0, 3.0], 60.0, [1.0, 2.0, 3.0], 30.0)),
        ("Focus", ([1.0, 2.0, 3.0], 60.0, [1.0, 2.0, 3.0], 60.0)),
        ("Parent", ([1.0, 2.0, 3.0], 60.0, [1.0, 2.0, 3.0], 60.0)),
        ("Same", ([1.0, 2.0, 3.0], 60.0, [6.0, 8.0, 16.0], 50.0)),
        ("Saved", ([2.0, 3.0, 4.0], 28.648, [2.0, 3.0, 4.0], 28.648)),
    ] {
        assert_eq!(view(name), expected, "{name}: {playback}");
    }
}

/// CollisionGroups replicate from server to client at join and on later register/rename/unregister/collidable mutations,
/// and Players.PlayerAdded fires before Players.ChildAdded for a joining player (with Team already assigned).
#[test]
fn loopback_replicates_collision_groups_and_orders_player_added_before_child_added() {
    let summary = run_pair(
        "cg-team-order",
        r##"
local PhysicsService = game:GetService("PhysicsService")
local Players = game:GetService("Players")
local Teams = game:GetService("Teams")
local RunService = game:GetService("RunService")
return {
	Server = function()
		local Team = Instance.new("Team")
		Team.Name = "Red"
		Team.TeamColor = BrickColor.new("Bright red")
		Team.AutoAssignable = true
		Team.Parent = Teams
		local Order = {}
		Players.PlayerAdded:Connect(function(Player)
			table.insert(Order, "PlayerAdded:" .. (Player.Team and Player.Team.Name or "nil"))
		end)
		Players.ChildAdded:Connect(function(Child)
			if Child:IsA("Player") then
				table.insert(Order, "ChildAdded:" .. (Child.Team and Child.Team.Name or "nil"))
			end
		end)
		PhysicsService:RegisterCollisionGroup("Early")
		PhysicsService:CollisionGroupSetCollidable("Default", "Early", false)
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		print("order", table.concat(Order, ","))
		PhysicsService:RegisterCollisionGroup("Late")
		PhysicsService:CollisionGroupSetCollidable("Early", "Late", false)
		task.wait(0.1)
		PhysicsService:RenameCollisionGroup("Early", "Renamed")
		PhysicsService:UnregisterCollisionGroup("Late")
	end,
	Client = function()
		print("join", PhysicsService:IsCollisionGroupRegistered("Early"), PhysicsService:CollisionGroupsAreCollidable("Default", "Early"))
		for _ = 1, 10 do
			RunService.Heartbeat:Wait()
		end
		print("late", PhysicsService:IsCollisionGroupRegistered("Late"), PhysicsService:CollisionGroupsAreCollidable("Early", "Late"))
		for _ = 1, 10 do
			RunService.Heartbeat:Wait()
		end
		print("changed", PhysicsService:IsCollisionGroupRegistered("Renamed"), PhysicsService:IsCollisionGroupRegistered("Early"), PhysicsService:IsCollisionGroupRegistered("Late"))
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "server print: order PlayerAdded:Red,ChildAdded:Red"), "{lines:?}");
    assert!(has(&lines, "client print: join true false"), "{lines:?}");
    assert!(has(&lines, "client print: late true false"), "{lines:?}");
    assert!(has(&lines, "client print: changed true false false"), "{lines:?}");
}

/// A frame's collision-group changes reach the client as one snapshot of the registry as the frame left it: 20 registers and
/// unregisters of a part's group and one more register change the client's copy of its CollisionGroupId once (it changed 41
/// times, a snapshot a change, the client taking every part's id in each time). A snapshot in which no group's name changed (a
/// collidable pair) leaves the ids, as CollisionGroupSetCollidable leaves them on the server: a client script's write stays.
#[test]
fn a_frames_collision_group_changes_reach_the_client_once() {
    let summary = run_pair(
        "cg-once",
        r##"
local PhysicsService = game:GetService("PhysicsService")
local RunService = game:GetService("RunService")
return {
	Server = function()
		local Part = Instance.new("Part")
		Part.Name = "Grouped"
		Part.Anchored = true
		Part.CollisionGroup = "G"
		Part.Parent = workspace
		task.wait(0.2)
		for _ = 1, 20 do
			PhysicsService:RegisterCollisionGroup("G")
			PhysicsService:UnregisterCollisionGroup("G")
		end
		PhysicsService:RegisterCollisionGroup("G")
		task.wait(0.3)
		PhysicsService:CollisionGroupSetCollidable("G", "Default", false)
	end,
	Client = function()
		local Part = workspace:WaitForChild("Grouped")
		local Changes = 0
		Part:GetPropertyChangedSignal("CollisionGroupId"):Connect(function()
			Changes += 1
		end)
		print("start", Part.CollisionGroupId)
		while not PhysicsService:IsCollisionGroupRegistered("G") do
			RunService.Heartbeat:Wait()
		end
		for _ = 1, 3 do
			RunService.Heartbeat:Wait()
		end
		print("registered", Part.CollisionGroupId, Changes)
		Part.CollisionGroupId = 9
		while PhysicsService:CollisionGroupsAreCollidable("G", "Default") do
			RunService.Heartbeat:Wait()
		end
		for _ = 1, 3 do
			RunService.Heartbeat:Wait()
		end
		print("collidable", Part.CollisionGroupId)
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "client print: start -1"), "{lines:?}");
    assert!(has(&lines, "client print: registered 1 1"), "{lines:?}");
    assert!(has(&lines, "client print: collidable 9"), "{lines:?}");
}

/// A server WorldModel's own collision groups reach the client's copy of it (Studio 0.748, a playing client and its server):
/// at the join, when it comes into the Workspace, and when they change later; the client may not change them.
#[test]
fn loopback_replicates_a_world_models_own_collision_groups() {
    let summary = run_pair(
        "cg-world-model",
        r##"
local RunService = game:GetService("RunService")
local function Groups(Root)
	local Parts = {}
	for _, Group in Root:GetRegisteredCollisionGroups() do
		table.insert(Parts, Group.name .. "=" .. Group.mask)
	end
	return table.concat(Parts, " ")
end
return {
	Server = function()
		local Early = Instance.new("WorldModel")
		Early.Name = "Early"
		Early:RegisterCollisionGroup("EarlyA")
		Early.Parent = workspace
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		local World = Instance.new("WorldModel")
		World.Name = "World"
		World:RegisterCollisionGroup("RepA")
		World:RegisterCollisionGroup("RepB")
		World:CollisionGroupSetCollidable("RepA", "RepB", false)
		World.Parent = workspace
		task.wait(0.2)
		World:RegisterCollisionGroup("RepC")
		World:UnregisterCollisionGroup("RepA")
	end,
	Client = function()
		print("join", Groups(workspace:WaitForChild("Early")))
		local World = workspace:WaitForChild("World")
		print("came", Groups(World))
		for _ = 1, 20 do
			RunService.Heartbeat:Wait()
		end
		print("later", Groups(World), select(2, pcall(World.RegisterCollisionGroup, World, "X")))
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "client print: join Default=-1 EarlyA=-1"), "{lines:?}");
    assert!(has(&lines, "client print: came Default=-1 RepA=-5 RepB=-3"), "{lines:?}");
    assert!(has(&lines, "client print: later Default=-1 RepB=-1 RepC=-1 This API can only be used on the server!"), "{lines:?}");
}

/// A client's copy of a server WorldModel takes its parts' ids again only when a group's name changed, as the DataModel's
/// registry does: a client script's CollisionGroupId write on a part of the copy stays through the server's change of a
/// collidable pair there, and the rename of another group, which leaves the part's id on the server (so nothing replicates
/// it), works the id out again on the client: the server's 1 replaces the 9 the client wrote.
#[test]
fn a_world_models_collidable_pair_leaves_a_clients_ids_and_a_rename_does_not() {
    let summary = run_pair(
        "cg-world-pairs",
        r##"
local RunService = game:GetService("RunService")
local function Frames(Count)
	for _ = 1, Count do
		RunService.Heartbeat:Wait()
	end
end
return {
	Server = function()
		local World = Instance.new("WorldModel")
		World.Name = "Pairs"
		World:RegisterCollisionGroup("G")
		World:RegisterCollisionGroup("K")
		local Part = Instance.new("Part")
		Part.Name = "P"
		Part.Anchored = true
		Part.CollisionGroup = "G"
		Part.Parent = World
		World.Parent = workspace
		task.wait(0.3)
		World:CollisionGroupSetCollidable("G", "Default", false)
		task.wait(0.3)
		World:RenameCollisionGroup("K", "L")
	end,
	Client = function()
		local World = workspace:WaitForChild("Pairs")
		local Part = World:WaitForChild("P")
		Frames(3)
		print("start", Part.CollisionGroupId)
		Part.CollisionGroupId = 9
		while World:CollisionGroupsAreCollidable("G", "Default") do
			RunService.Heartbeat:Wait()
		end
		Frames(3)
		print("collidable", Part.CollisionGroupId)
		while not World:IsCollisionGroupRegistered("L") do
			RunService.Heartbeat:Wait()
		end
		Frames(3)
		print("renamed", Part.CollisionGroupId)
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "client print: start 1"), "{lines:?}");
    assert!(has(&lines, "client print: collidable 9"), "{lines:?}");
    assert!(has(&lines, "client print: renamed 1"), "{lines:?}");
}

/// A WorldModel's own groups reach a loopback client in the place of their first change in a frame, as the DataModel's do,
/// and a copy coming back into the replicated containers takes the groups it has now before it enters, so a client that
/// follows groups fires a part's CollisionGroupId Changed as often as its server does. In one server frame a WorldModel in the
/// Workspace registers X and a Workspace part of group X moves into it: the server fires Changed once, and the client did three
/// times (the replicated id, the move worked out against the copy's old groups, then the groups sent at the batch's end). A
/// WorldModel taken to ServerStorage registers W, which reaches its part there, and comes back: the client's copy has W (before,
/// it never got W), and the 9 a client script wrote to the part's id while it was away changes once, to 1, as the copy takes
/// W before it enters (with W after its Parent, the part took -1 from the old groups as it entered, then the replicated 1).
#[test]
fn a_world_models_groups_reach_a_client_in_their_place_and_its_parts_change_as_often_as_on_the_server() {
    let summary = run_pair(
        "cg-world-order",
        r##"
local RunService = game:GetService("RunService")
local PhysicsService = game:GetService("PhysicsService")
local function Frames(Count)
	for _ = 1, Count do
		RunService.Heartbeat:Wait()
	end
end
local function Counted(Part)
	local Count = 0
	Part:GetPropertyChangedSignal("CollisionGroupId"):Connect(function()
		Count += 1
	end)
	return function()
		return Count
	end
end
return {
	Server = function()
		-- (the client follows groups from the first snapshot that holds more than Default)
		PhysicsService:RegisterCollisionGroup("Y")
		local World = Instance.new("WorldModel")
		World.Name = "Order"
		World.Parent = workspace
		local Part = Instance.new("Part")
		Part.Name = "P"
		Part.Anchored = true
		Part.CollisionGroup = "X"
		Part.Parent = workspace
		local Away = Instance.new("WorldModel")
		Away.Name = "Away"
		local Kept = Instance.new("Part")
		Kept.Name = "K"
		Kept.Anchored = true
		Kept.CollisionGroup = "W"
		Kept.Parent = Away
		Away.Parent = workspace
		local Moved, KeptChanged = Counted(Part), Counted(Kept)
		task.wait(0.5)
		World:RegisterCollisionGroup("X")
		Part.Parent = World
		task.wait(0.3)
		Away.Parent = game:GetService("ServerStorage")
		task.wait(0.3)
		Away:RegisterCollisionGroup("W")
		task.wait(0.3)
		Away.Parent = workspace
		-- (before the client's run ends: it waits for this move)
		print("moved", Moved(), Part.CollisionGroupId)
		print("back", KeptChanged(), Kept.CollisionGroupId)
	end,
	Client = function()
		local World = workspace:WaitForChild("Order")
		local Part = workspace:WaitForChild("P")
		local Away = workspace:WaitForChild("Away")
		local Kept = Away:WaitForChild("K")
		Frames(3)
		local Moved, KeptChanged = Counted(Part), Counted(Kept)
		print("before", Part.CollisionGroupId, Kept.CollisionGroupId)
		while Part.Parent ~= World do
			RunService.Heartbeat:Wait()
		end
		Frames(3)
		print("moved", Moved(), Part.CollisionGroupId)
		while Away.Parent ~= nil do
			RunService.Heartbeat:Wait()
		end
		-- (a client script's write while the copy is away, counted from after its own Changed)
		Kept.CollisionGroupId = 9
		Frames(1)
		local Away9 = KeptChanged()
		while Away.Parent ~= workspace do
			RunService.Heartbeat:Wait()
		end
		Frames(3)
		print("back", KeptChanged() - Away9, Kept.CollisionGroupId, Away:IsCollisionGroupRegistered("W"))
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "server print: moved 1 1"), "{lines:?}");
    assert!(has(&lines, "server print: back 1 1"), "{lines:?}");
    assert!(has(&lines, "client print: before -1 -1"), "{lines:?}");
    assert!(has(&lines, "client print: moved 1 1"), "{lines:?}");
    assert!(has(&lines, "client print: back 1 1 true"), "{lines:?}");
}

/// A manifest bundle source for the bundle tests: a model file per key, uploaded bundles, and each fetch noted
#[cfg(feature = "bundles")]
struct Bundles {
    files: std::rc::Rc<Vec<(String, PathBuf)>>,
    fetched: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    /// The keys asked for without fetching ([`BundleSource::cached`])
    peeked: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    /// What the source's files hold
    shape: crate::project::model_assets::BundleShape,
    /// Whether it names a bundle's file before it holds it ([`BundleSource::expected`])
    names_files: bool,
    /// The files it downloaded: a missing file with a `<file>.download` beside it is copied from that when fetched
    downloads: std::rc::Rc<std::cell::RefCell<Vec<PathBuf>>>,
}

#[cfg(feature = "bundles")]
impl crate::project::model_assets::BundleSource for Bundles {
    fn catalog(&mut self, _: &Path) -> Result<Vec<String>, String> {
        Ok(self.files.iter().map(|(key, _)| key.clone()).collect())
    }

    fn bundle(&mut self, _: &Path, key: &str) -> Result<PathBuf, String> {
        self.fetched.borrow_mut().push(key.to_string());
        let file = self.files.iter().find(|(held, _)| held == key).map(|(_, file)| file.clone()).ok_or_else(|| format!("no bundle {key}"))?;
        // (one the source cannot fetch while its file is missing)
        if key.ends_with("Offline") && !file.is_file() {
            return Err("offline and not cached".into());
        }
        let download = PathBuf::from(format!("{}.download", file.display()));
        if !file.is_file() && download.is_file() {
            std::fs::copy(&download, &file).map_err(|error| error.to_string())?;
            self.downloads.borrow_mut().push(file.clone());
        }
        Ok(file)
    }

    fn cached(&mut self, _: &Path, key: &str) -> Option<PathBuf> {
        self.peeked.borrow_mut().push(key.to_string());
        self.files.iter().find(|(held, _)| held == key).map(|(_, file)| file.clone()).filter(|file| file.is_file())
    }

    fn expected(&mut self, _: &Path, key: &str) -> Option<PathBuf> {
        self.files.iter().find(|(held, _)| held == key).map(|(_, file)| file.clone()).filter(|_| self.names_files)
    }

    fn shape(&self) -> crate::project::model_assets::BundleShape {
        self.shape
    }
}

/// A project with an asset manifest (its bundles come from [`Bundles`]): a machine (a Model with a PrimaryPart, an attribute
/// and a tag) at three paths and a loose bundle of a model and a part. Returns the folder, the root to mount and the files.
#[cfg(feature = "bundles")]
#[inline(never)]
fn bundle_project(name: &str) -> (crate::test_temp::Temp, PathBuf, Vec<(String, PathBuf)>) {
    use rbx_dom_weak::{
        InstanceBuilder, WeakDom,
        types::{Attributes, Tags, Variant, Vector3},
    };
    let dir = scratch(name);
    let project = dir.join("project");
    let manifest = project.join(crate::project::model_assets::MANIFEST);
    std::fs::create_dir_all(manifest.parent().unwrap()).unwrap();
    std::fs::write(&manifest, "return {}\n").unwrap();
    let root = project.join("src");
    std::fs::create_dir_all(&root).unwrap();
    let write = |file: &Path, dom: &WeakDom| {
        let mut bytes = Vec::new();
        rbx_binary::to_writer(&mut bytes, dom, dom.root().children()).unwrap();
        std::fs::write(file, bytes).unwrap();
    };
    let machine = dir.join("machine.rbxm");
    {
        let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
        let mut attributes = Attributes::new();
        attributes.insert("Reach".into(), Variant::Float64(5.0));
        let mut tags = Tags::new();
        tags.push("Machine");
        let model = dom.insert(dom.root_ref(), InstanceBuilder::new("Model").with_name("Machine").with_property("Attributes", attributes).with_property("Tags", tags));
        let body = dom.insert(model, InstanceBuilder::new("Part").with_name("Body").with_property("Size", Vector3::new(4., 5., 6.)));
        dom.insert(model, InstanceBuilder::new("Part").with_name("Lamp"));
        dom.get_by_ref_mut(model).unwrap().properties.insert("PrimaryPart".into(), Variant::Ref(body));
        write(&machine, &dom);
    }
    let loose = dir.join("loose.rbxm");
    {
        let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
        let content = dom.insert(dom.root_ref(), InstanceBuilder::new("Folder").with_name("Content"));
        dom.insert(content, InstanceBuilder::new("Model").with_name("Sword"));
        dom.insert(content, InstanceBuilder::new("Part").with_name("Shield"));
        write(&loose, &dom);
    }
    // a folder bundle (a Folder with an attribute and a model) and a bundle at a path below it
    let units = dir.join("units.rbxm");
    {
        let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
        let mut attributes = Attributes::new();
        attributes.insert("Version".into(), Variant::Float64(3.0));
        let folder = dom.insert(dom.root_ref(), InstanceBuilder::new("Folder").with_name("Units").with_property("Attributes", attributes));
        let old = dom.insert(folder, InstanceBuilder::new("Model").with_name("Old"));
        dom.insert(old, InstanceBuilder::new("Part").with_name("Torso"));
        write(&units, &dom);
    }
    let nested = dir.join("nested.rbxm");
    {
        let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
        let model = dom.insert(dom.root_ref(), InstanceBuilder::new("Model").with_name("Nested"));
        dom.insert(model, InstanceBuilder::new("Part").with_name("Head"));
        write(&nested, &dom);
    }
    let files = vec![
        ("Models/Items/_Loose".to_string(), loose),
        // (a bundle whose file is missing: it does not load)
        ("Models/Machines/Broken".to_string(), dir.join("missing.rbxm")),
        ("Models/Machines/ServerFirst".to_string(), machine.clone()),
        ("Models/Machines/Touched".to_string(), machine.clone()),
        ("Models/Machines/Untouched".to_string(), machine),
        ("Models/Units".to_string(), units),
        ("Models/Units/Nested".to_string(), nested),
    ];
    (dir, root, files)
}

/// `r-engine run --run-context loopback` of `harness` on [`bundle_project`]'s project with its bundles mounted at `mount`
/// (`--assets-at`): the run, its emulator (which holds the server) and the bundles fetched, in order
#[cfg(feature = "bundles")]
fn run_bundles(name: &str, harness: &str, mount: &str, extra: &[&str]) -> (run::Done, crate::Emulator, Vec<String>, crate::test_temp::Temp) {
    run_bundles_in(name, harness, mount, extra, "1", true)
}

/// [`run_bundles`] for `seconds`, a loopback run or a plain one
#[cfg(feature = "bundles")]
fn run_bundles_in(name: &str, harness: &str, mount: &str, extra: &[&str], seconds: &str, loopback: bool) -> (run::Done, crate::Emulator, Vec<String>, crate::test_temp::Temp) {
    let (dir, root, files) = bundle_project(name);
    let fetched = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let host = bundle_host(files, &fetched);
    let extra = [&["--seconds", seconds, "--assets-at", mount][..], extra].concat();
    let (done, emulator) = execute_on(&dir, &root, &host, harness, loopback, &extra);
    let fetched = fetched.borrow().clone();
    (done, emulator, fetched, dir)
}

/// The instance at `path` (names from the service `service`) of `engine`, as its dom holds it (no script's look)
#[cfg(feature = "bundles")]
fn at_path(engine: &crate::Engine, service: &str, path: &[&str]) -> Option<crate::InstanceId> {
    let start = crate::services::find_service(engine, engine.world().game, service)?;
    let state = engine.state.borrow();
    path.iter().try_fold(start, |at, name| state.dom.find_child(at, name.as_bytes()))
}

/// The class name and child count of `id` in `engine`
#[cfg(feature = "bundles")]
fn shape(engine: &crate::Engine, id: crate::InstanceId) -> (String, usize) {
    let state = engine.state.borrow();
    let instance = state.dom.at(id);
    (engine.reflection.class(instance.class).name.to_string(), instance.children.len())
}

/// A test host whose engines take their bundles from [`Bundles`], each fetch noted in `fetched`
#[cfg(feature = "bundles")]
fn bundle_host(files: Vec<(String, PathBuf)>, fetched: &std::rc::Rc<std::cell::RefCell<Vec<String>>>) -> Host {
    bundle_host_peeking(files, fetched, &Default::default())
}

/// [`bundle_host`], noting in `peeked` each key the source is asked for without fetching
#[cfg(feature = "bundles")]
fn bundle_host_peeking(files: Vec<(String, PathBuf)>, fetched: &std::rc::Rc<std::cell::RefCell<Vec<String>>>, peeked: &std::rc::Rc<std::cell::RefCell<Vec<String>>>) -> Host {
    bundle_host_as(files, fetched, peeked, crate::project::model_assets::BundleShape::Uploaded, true, &Default::default())
}

/// [`bundle_host_peeking`] of a source whose files hold `shape`, that names its files or not (`names_files`), noting in
/// `downloads` the files it downloads
#[cfg(feature = "bundles")]
fn bundle_host_as(
    files: Vec<(String, PathBuf)>, fetched: &std::rc::Rc<std::cell::RefCell<Vec<String>>>, peeked: &std::rc::Rc<std::cell::RefCell<Vec<String>>>, shape: crate::project::model_assets::BundleShape, names_files: bool,
    downloads: &std::rc::Rc<std::cell::RefCell<Vec<PathBuf>>>,
) -> Host {
    let files = std::rc::Rc::new(files);
    let (fetched, peeked, downloads) = (fetched.clone(), peeked.clone(), downloads.clone());
    Host {
        new_engine: std::rc::Rc::new(move |options| {
            let engine = crate::Engine::new(options)?;
            engine.set_bundle_source(Box::new(Bundles { files: files.clone(), fetched: fetched.clone(), peeked: peeked.clone(), shape, names_files, downloads: downloads.clone() }));
            Ok(engine)
        }),
        ..Host::default()
    }
}

/// [`execute_on`]: its summary's lines, and the emulator
#[cfg(feature = "bundles")]
fn run_on(dir: &Path, root: &Path, host: &Host, text: &str, loopback: bool, extra: &[&str]) -> (Vec<String>, crate::Emulator) {
    let (done, emulator) = execute_on(dir, root, host, text, loopback, extra);
    let mut lines = lines(&done.summary);
    lines.insert(0, format!("status {}", done.summary["status"].as_str().unwrap_or("?")));
    (lines, emulator)
}

/// `r-engine run` of the harness `text` (a plain run, or a loopback one) on the project at `root`, with `host`'s bundles mounted at
/// ReplicatedStorage.Library
#[cfg(feature = "bundles")]
fn execute_on(dir: &Path, root: &Path, host: &Host, text: &str, loopback: bool, extra: &[&str]) -> (run::Done, crate::Emulator) {
    // (`--assets-at` and `--seconds` among `extra` take the place of the defaults)
    let harness = dir.join(format!("Harness-{}.luau", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::write(&harness, text).unwrap();
    let given = |flag: &str| extra.iter().position(|word| *word == flag).and_then(|at| extra.get(at + 1)).copied();
    let (mount, seconds) = (given("--assets-at").unwrap_or("ReplicatedStorage.Library"), given("--seconds").unwrap_or("1"));
    let extra: Vec<&str> = extra.chunks(2).filter(|pair| pair[0] != "--assets-at" && pair[0] != "--seconds").flatten().copied().collect();
    let mut words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.to_string_lossy(), "--seconds", seconds, "--assets-at", mount, "--assets", "Models"].iter().map(|s| s.to_string()).collect();
    if loopback {
        words.extend(["--run-context".to_string(), "loopback".to_string()]);
    }
    words.extend(extra.iter().map(|s| s.to_string()));
    let args = run::parse(&words, false).unwrap();
    run::execute(&args, host, false).unwrap()
}

/// The manifest of [`bundle_project`]'s project at `root`, rewritten to pin an asset version (ids from `base`) for each of `keys`
#[cfg(feature = "bundles")]
fn pin_versions(root: &Path, base: u64, keys: &[&str]) {
    let manifest = root.parent().unwrap().join(crate::project::model_assets::MANIFEST);
    let lines: Vec<String> = keys.iter().enumerate().map(|(at, key)| format!("\t[\"{key}\"] = {{ AssetId = {}, Version = 1 }},", base + at as u64)).collect();
    std::fs::write(manifest, format!("return {{\n{}\n}}\n", lines.join("\n"))).unwrap();
}

/// An asset id base no other run of the tests uses (the tag index in the state dir is shared)
#[cfg(feature = "bundles")]
fn fresh_asset_ids() -> u64 {
    9_000_000_000 + (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() % 1_000_000_000) as u64 * 100
}

/// Manifest bundles stay lazy across the pair: the join copies a waiting bundle's placeholder and fetches nothing. What the
/// client finds or looks inside, the server imports then, and the client's copy takes what it made at once (the class,
/// values, attributes, tags and children a plain client run finds, a loose bundle's members in their folder); what the server
/// finds first goes to the client's copy as it is made, and its write after it at the client's next frame; each side's bundle
/// instances are the other's counterparts (a remote's argument maps), and the server's writes to them replicate. A bundle
/// nothing looked at is never fetched or made on either side.
#[cfg(feature = "bundles")]
#[test]
fn bundles_stay_lazy_and_the_server_imports_what_either_side_looks_at() {
    let (done, emulator, fetched, _dir) = run_bundles(
        "bundles",
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function(Context)
		local Remote = Instance.new("RemoteEvent")
		Remote.Name = "Ping"
		Remote.Parent = Storage
		Remote.OnServerEvent:Connect(function(Player, Body)
			local Touched = Storage.Library.Models.Machines.Touched
			print("server got", Body == Touched.Body, Body:GetFullName())
			Body.Transparency = 0.5
			Remote:FireAllClients("written")
		end)
		task.wait(0.2)
		local Machine = Storage.Library.Models.Machines.ServerFirst
		Machine.Lamp.Transparency = 0.25
		Remote:FireAllClients("server first")
	end,
	Client = function(Context)
		local Remote = Storage:WaitForChild("Ping")
		local Machines = Storage.Library.Models.Machines
		local Touched = Machines.Touched
		print("client touched", Touched.ClassName, Touched.PrimaryPart == Touched.Body, Touched.Body.Size, Touched:GetAttribute("Reach"), Touched:HasTag("Machine"), #Touched:GetChildren(), Machines:FindFirstChild("Touched") == Touched)
		local Names = {}
		for _, Item in Storage.Library.Models.Items:GetChildren() do
			table.insert(Names, Item.Name .. ":" .. Item.ClassName)
		end
		table.sort(Names)
		print("client items", table.concat(Names, " "))
		Remote.OnClientEvent:Connect(function(Tag)
			if Tag == "written" then
				print("client written", Touched.Body.Transparency)
			else
				local Machine = Machines.ServerFirst
				print("client server first", Machine.ClassName, Machine.Lamp.Transparency, Machine.PrimaryPart == Machine.Body, Machine:GetAttribute("Reach"))
				print("@done")
			end
		end)
		Remote:FireServer(Touched.Body)
	end,
}
"##,
        "ReplicatedStorage.Library",
        &[],
    );
    let lines = lines(&done.summary);
    assert_eq!(done.summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "client print: client touched Model true 4, 5, 6 5 true 2 true"), "{lines:?}");
    assert!(has(&lines, "client print: client items Shield:Part Sword:Model"), "{lines:?}");
    assert!(has(&lines, "server print: server got true ReplicatedStorage.Library.Models.Machines.Touched.Body"), "{lines:?}");
    assert!(has(&lines, "client print: client written 0.5"), "{lines:?}");
    assert!(has(&lines, "client print: client server first Model 0.25 true 5"), "{lines:?}");
    // fetched in the order looked at, each once: nothing at the join, the untouched one never
    assert_eq!(fetched, ["Models/Machines/Touched", "Models/Items/_Loose", "Models/Machines/ServerFirst"], "fetched");
    let (_, server) = emulator.engine.peer_server().unwrap();
    let client = &emulator.engine;
    let untouched = |engine: &crate::Engine| at_path(engine, "ReplicatedStorage", &["Library", "Models", "Machines", "Untouched"]).unwrap();
    let (server_untouched, client_untouched) = (untouched(&server), untouched(client));
    for (side, engine, id) in [("server", &server, server_untouched), ("client", client, client_untouched)] {
        let state = engine.state.borrow();
        let instance = state.dom.at(id);
        assert!(instance.has(crate::dom::flags::BUNDLE_ROOT) && &*engine.reflection.class(instance.class).name == "Folder", "the {side}'s untouched bundle was made");
        assert!(instance.children.is_empty(), "the {side}'s untouched bundle has children");
    }
    assert!(server.state.borrow().project.model_assets.waits_at(server_untouched), "the server's untouched bundle waits no more");
    assert!(client.state.borrow().project.model_assets.waits_remotely(client_untouched), "the client's copy waits no more");
    assert_eq!(client.loopback().unwrap().bridge.ids.borrow().map(crate::loopback::Side::Server, client_untouched), Some(server_untouched));
    drop(server);
    drop(emulator);
}

/// A bundle that waits in a world (here the Workspace) is imported at the join and copied whole, as before: a world's walks,
/// queries and recorder read it with no script looking, so the client's copy is the bundle's own from the start
#[cfg(feature = "bundles")]
#[test]
fn a_bundle_waiting_in_a_world_is_imported_at_the_join() {
    let (done, emulator, fetched, _dir) = run_bundles("bundles-world", "return { Server = function(Context) end, Client = function(Context) print('@done') end }", "Workspace.Library", &[]);
    assert_eq!(done.summary["status"], "ok", "{:?}", lines(&done.summary));
    assert_eq!(fetched.len(), 7, "every bundle in the Workspace was imported at the join: {fetched:?}");
    let client = &emulator.engine;
    let untouched = at_path(client, "Workspace", &["Library", "Models", "Machines", "Untouched"]).unwrap();
    let state = client.state.borrow();
    let instance = state.dom.at(untouched);
    assert_eq!(&*client.reflection.class(instance.class).name, "Model", "the client's copy is the bundle's root");
    assert!(!instance.has(crate::dom::flags::BUNDLE_ROOT) && instance.children.len() == 2, "the client's copy is whole");
    assert!(!state.project.model_assets.waits_remotely(untouched), "the client's copy waits for its server");
    drop(state);
    drop(emulator);
}

/// A child a server script parents into a folder where loose bundles wait arrives as the server's changes do (its ChildAdded at
/// the client's next frame), and the bundles' members come first in both lists, as in the game, where they are in place: the
/// parenting imports them, and the client's copy takes them at once (no event); the import copies only what it made
#[cfg(feature = "bundles")]
#[test]
fn a_script_child_in_a_bundle_folder_arrives_as_a_change_after_the_bundles_members() {
    let (done, emulator, fetched, _dir) = run_bundles(
        "bundles-script-child",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local function Frames(Count)
	for _ = 1, Count do
		RunService.Heartbeat:Wait()
	end
end
local function Names(Folder)
	local Out = {}
	for _, Child in Folder:GetChildren() do
		table.insert(Out, Child.Name)
	end
	return table.concat(Out, " ")
end
return {
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		Frames(3)
		local Items = Storage.Library.Models.Items
		local Made = Instance.new("Model")
		Made.Name = "Made"
		Made.Parent = Items
		print("server", Names(Items))
	end,
	Client = function(Context)
		local Items = Storage.Library.Models.Items
		local Added = {}
		Items.ChildAdded:Connect(function(Child)
			table.insert(Added, Child.Name)
		end)
		Frames(6)
		print("client", Names(Items), "added", table.concat(Added, " "))
		print("@done")
	end,
}
"##,
        "ReplicatedStorage.Library",
        &[],
    );
    let lines = lines(&done.summary);
    assert_eq!(done.summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "server print: server Sword Shield Made"), "{lines:?}");
    assert!(has(&lines, "client print: client Sword Shield Made added Made"), "{lines:?}");
    assert_eq!(fetched, ["Models/Items/_Loose"]);
    drop(emulator);
}

/// A bundle the server imports while its client's copy is on its way reaches the client with it (two frames of latency): one
/// revealed in the frame its folder came into the containers goes whole in that frame's tree, and one revealed in the next
/// frame, after that tree was sealed, is taken by the copy when the tree arrives, before it enters (its ChildAdded and
/// DescendantAdded include the bundle's instances)
#[cfg(feature = "bundles")]
#[test]
fn a_bundle_imported_before_its_tree_reaches_the_client_arrives_with_it() {
    let (done, emulator, fetched, _dir) = run_bundles(
        "bundles-tree",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
return {
	Server = function(Context)
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		game:GetService("ServerStorage").Library.Models.Parent = Storage
		local Touched = Storage.Models.Machines.Touched
		print("server touched", Touched.ClassName, #Touched:GetChildren())
		task.wait()
		local Late = Storage.Models.Machines.ServerFirst
		print("server late", Late.ClassName, #Late:GetChildren())
	end,
	Client = function(Context)
		local Added = 0
		Storage.DescendantAdded:Connect(function()
			Added += 1
		end)
		local Machines = Storage:WaitForChild("Models"):WaitForChild("Machines")
		local Touched, Late = Machines.Touched, Machines.ServerFirst
		print("client", Touched.ClassName, #Touched:GetChildren(), Late.ClassName, #Late:GetChildren(), Late.PrimaryPart == Late.Body)
		task.wait()
		print("client added", Added)
		print("@done")
	end,
}
"##,
        "ServerStorage.Library",
        &["--latency", "2"],
    );
    let lines = lines(&done.summary);
    assert_eq!(done.summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "server print: server touched Model 2"), "{lines:?}");
    assert!(has(&lines, "server print: server late Model 2"), "{lines:?}");
    assert!(has(&lines, "client print: client Model 2 Model 2 true"), "{lines:?}");
    // (the tree's Models, Items, Units and their folders, the three machines, Broken, both machines' two parts each)
    assert!(lines.iter().any(|line| line.starts_with("client print: client added ") && line != "client print: client added 0"), "{lines:?}");
    assert_eq!(fetched, ["Models/Machines/Touched", "Models/Machines/ServerFirst"]);
    drop(emulator);
}

/// A subtree holding waiting bundles that enters a world after the join imports them first, on either side, as a world's walks
/// and recorder read it whole with no script looking: the server's move into its Workspace (its client's copy moving with it),
/// and the client's own move of its copy into its Workspace (its server imports, the copy takes the members)
#[cfg(feature = "bundles")]
#[test]
fn a_bundle_entering_a_world_after_the_join_is_imported_on_either_side() {
    let (done, emulator, fetched, _dir) = run_bundles(
        "bundles-world-entry",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
return {
	Server = function(Context)
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		Storage.Library.Models.Machines.Parent = workspace
	end,
	Client = function(Context)
		Storage.Library.Models.Items.Parent = workspace
		workspace:WaitForChild("Machines")
		task.wait()
		print("@done")
	end,
}
"##,
        "ReplicatedStorage.Library",
        &[],
    );
    let lines = lines(&done.summary);
    assert_eq!(done.summary["status"], "ok", "{lines:?}");
    let (_, server) = emulator.engine.peer_server().unwrap();
    let client = &emulator.engine;
    for (side, engine) in [("server", &server), ("client", client)] {
        for name in ["Touched", "Untouched", "ServerFirst"] {
            let id = at_path(engine, "Workspace", &["Machines", name]).unwrap_or_else(|| panic!("{side} {name}"));
            assert_eq!(shape(engine, id), ("Model".to_string(), 2), "the {side}'s {name} in its world");
        }
    }
    let items = at_path(client, "Workspace", &["Items"]).unwrap();
    assert_eq!(shape(client, items), ("Folder".to_string(), 2), "the client's Items in its world");
    let server_items = at_path(&server, "ReplicatedStorage", &["Library", "Models", "Items"]).unwrap();
    assert_eq!(shape(&server, server_items), ("Folder".to_string(), 2), "the server's Items, imported for the client's move");
    assert!(fetched.iter().any(|key| key == "Models/Machines/Untouched") && fetched.iter().any(|key| key == "Models/Items/_Loose"), "{fetched:?}");
    assert!(!fetched.iter().any(|key| key == "Models/Units"), "a bundle that stayed out of the worlds: {fetched:?}");
    drop(server);
    drop(emulator);
}

/// A rig in a bundle that waits in the Workspace is resized as the bundle is imported, as the place's own rigs are before the first script,
/// and the client's copy comes sized; one that waits outside the Workspace is not
#[cfg(feature = "bundles")]
#[test]
fn a_rig_in_a_bundle_waiting_in_the_workspace_is_sized_as_it_is_imported() {
    use rbx_dom_weak::types::{Enum, Variant, Vector3};
    use rbx_dom_weak::{InstanceBuilder, WeakDom};
    let (dir, root, mut files) = bundle_project("bundles-rigs");
    let rig = dir.join("rig.rbxm");
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let model = dom.insert(dom.root_ref(), InstanceBuilder::new("Model").with_name("Rig"));
    dom.insert(model, InstanceBuilder::new("Part").with_name("HumanoidRootPart").with_property("Size", Vector3::new(2.0, 2.0, 1.0)).with_property("Anchored", true));
    let humanoid = dom.insert(model, InstanceBuilder::new("Humanoid").with_name("Humanoid").with_property("RigType", Variant::Enum(Enum::from_u32(1))));
    dom.insert(humanoid, InstanceBuilder::new("NumberValue").with_name("BodyHeightScale").with_property("Value", 1.5f64));
    let mut bytes = Vec::new();
    rbx_binary::to_writer(&mut bytes, &dom, dom.root().children()).unwrap();
    std::fs::write(&rig, bytes).unwrap();
    files.push(("Models/Rig".to_string(), rig));
    let host = bundle_host(files, &Default::default());
    for (mount, size) in [("Workspace.Library", "2, 3, 1"), ("ReplicatedStorage.Library", "2, 2, 1")] {
        let harness = format!("return {{
            Server = function()
                game:GetService('Players').PlayerAdded:Wait()
                task.wait(0.1)
                print('server', game.{mount}.Models.Rig.HumanoidRootPart.Size)
            end,
            Client = function()
                task.wait(0.5)
                print('client', game.{mount}.Models.Rig.HumanoidRootPart.Size)
            end,
        }}");
        let (lines, emulator) = run_on(&dir, &root, &host, &harness, true, &["--assets-at", mount, "--physics", "on"]);
        for side in ["server", "client"] {
            assert!(lines.iter().any(|line| line.ends_with(&format!("print: {side} {size}"))), "{mount}, {side}: {lines:?}");
        }
        drop(emulator);
    }
}


/// CollectionService lists what waiting bundles hold as the game has them in place: GetTagged imports first the waiting bundles
/// whose instances carry the tag (and none other), GetAllTags those carrying any tag, on either side; a placeholder passed to
/// an engine method (AddTag) is the bundle's instance first
#[cfg(feature = "bundles")]
#[test]
fn collection_service_finds_the_tags_waiting_bundles_hold() {
    let (done, emulator, fetched, _dir) = run_bundles(
        "bundles-tags",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local CollectionService = game:GetService("CollectionService")
return {
	Server = function(Context)
		task.wait(0.2)
		print("server tagged", #CollectionService:GetTagged("Machine"))
	end,
	Client = function(Context)
		local Tagged = CollectionService:GetTagged("Machine")
		local Names = {}
		for _, Machine in Tagged do
			table.insert(Names, Machine.Name .. ":" .. Machine.ClassName)
		end
		table.sort(Names)
		print("client tagged", table.concat(Names, " "))
		print("client none", #CollectionService:GetTagged("Nothing"), table.find(CollectionService:GetAllTags(), "Machine") ~= nil)
		-- (the folder bundle's first child is the nested bundle's placeholder, listed, not touched)
		local Placeholder = Storage.Library.Models.Units:GetChildren()[1]
		CollectionService:AddTag(Placeholder, "Seen")
		local Items = #Storage.Library.Models.Items:GetChildren()
		print("client added", Placeholder.ClassName, Placeholder:HasTag("Seen"), #Placeholder:GetChildren(), Items)
		task.wait(0.3)
		print("@done")
	end,
}
"##,
        "ReplicatedStorage.Library",
        &[],
    );
    let lines = lines(&done.summary);
    assert_eq!(done.summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "server print: server tagged 3"), "{lines:?}");
    assert!(has(&lines, "client print: client tagged ServerFirst:Model Touched:Model Untouched:Model"), "{lines:?}");
    assert!(has(&lines, "client print: client none 0 true"), "{lines:?}");
    assert!(has(&lines, "client print: client added Model true 1 2"), "{lines:?}");
    // (each machine imported once, the tags read from the files the source holds; the placeholder AddTag took imported then,
    // before the look inside Items)
    assert_eq!(fetched.iter().filter(|key| *key == "Models/Machines/Untouched").count(), 1, "{fetched:?}");
    let last = |key: &str| fetched.iter().rposition(|held| held == key).unwrap_or_else(|| panic!("{key} was not fetched: {fetched:?}"));
    assert!(last("Models/Units") < last("Models/Units/Nested") && last("Models/Units/Nested") < last("Models/Items/_Loose"), "{fetched:?}");
    drop(emulator);
}

/// A bundle's copy takes it with no event, in the step the server imports it and as it was then (with two frames of latency, the
/// server's write right after the import reaches the client a step later), once (a look inside on the server, which runs the
/// Studio-children pass, makes no second copy)
#[cfg(feature = "bundles")]
#[test]
fn a_bundles_copy_fires_no_event_and_takes_it_in_the_step_it_is_imported() {
    let (done, emulator, fetched, _dir) = run_bundles(
        "bundles-step",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local function Frames(Count)
	for _ = 1, Count do
		RunService.Heartbeat:Wait()
	end
end
return {
	Server = function(Context)
		Context.HoldJoin() Context.Join()
		Frames(5)
		local Machine = Storage.Library.Models.Machines.ServerFirst
		Machine.Lamp.Transparency = 0.25
		print("server children", #Machine:GetChildren())
	end,
	Client = function(Context)
		local Added = 0
		Storage.Library.DescendantAdded:Connect(function()
			Added += 1
		end)
		local Touched = Storage.Library.Models.Machines.Touched
		print("client touched", #Touched:GetChildren())
		Frames(5)
		local Machine = Storage.Library.Models.Machines.ServerFirst
		print("client same step", Machine.ClassName, Machine.Lamp.Transparency, #Machine:GetChildren())
		Frames(1)
		print("client next step", Machine.Lamp.Transparency, #Machine:GetChildren())
		Frames(2)
		print("client added", Added)
		print("@done")
	end,
}
"##,
        "ReplicatedStorage.Library",
        // (the step counts with the server's frame first, as outside Studio)
        &["--latency", "2", "--studio", "false"],
    );
    let lines = lines(&done.summary);
    assert_eq!(done.summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "client print: client touched 2"), "{lines:?}");
    assert!(has(&lines, "server print: server children 2"), "{lines:?}");
    assert!(has(&lines, "client print: client same step Model 0 2"), "{lines:?}");
    assert!(has(&lines, "client print: client next step 0.25 2"), "{lines:?}");
    assert!(has(&lines, "client print: client added 0"), "{lines:?}");
    assert_eq!(fetched, ["Models/Machines/Touched", "Models/Machines/ServerFirst"]);
    drop(emulator);
}

/// A tag's signal says nothing of a bundle that is imported into a copy the client has already, in a pair that steps ahead too
#[cfg(feature = "bundles")]
#[test]
fn a_bundles_import_fires_no_tag_signal() {
    let (done, emulator, _fetched, _dir) = run_bundles(
        "bundles-tags",
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function()
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.3)
		print("server", Storage.Library.Models.Machines.ServerFirst:HasTag("Machine"))
	end,
	Client = function()
		local Signals = 0
		game:GetService("CollectionService"):GetInstanceAddedSignal("Machine"):Connect(function()
			Signals += 1
		end)
		local Touched = Storage.Library.Models.Machines.Touched
		print("client touched", #Touched:GetChildren())
		task.wait(0.6)
		local Late = Storage.Library.Models.Machines.ServerFirst
		print("client signals", Signals, Touched:HasTag("Machine"), Late:HasTag("Machine"))
		print("@done")
	end,
}
"##,
        "ReplicatedStorage.Library",
        &[],
    );
    let lines = lines(&done.summary);
    assert_eq!(done.summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "server print: server true"), "{lines:?}");
    assert!(has(&lines, "client print: client touched 2"), "{lines:?}");
    assert!(has(&lines, "client print: client signals 0 true true"), "{lines:?}");
    drop(emulator);
}

/// A bundle that does not load leaves its copy a Folder (the server's warning, fetched once), a bundle at a path below a folder
/// bundle lands in it on both sides and pairs with the server's, and a copy the client destroyed takes nothing when the server
/// imports it later
#[cfg(feature = "bundles")]
#[test]
fn a_broken_a_nested_and_a_destroyed_bundle_copy() {
    let (done, emulator, fetched, _dir) = run_bundles(
        "bundles-edges",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
return {
	Server = function(Context)
		local Remote = Instance.new("RemoteEvent")
		Remote.Name = "Ping"
		Remote.Parent = Storage
		Remote.OnServerEvent:Connect(function(Player, Head, Torso)
			local Units = Storage.Library.Models.Units
			print("server got", Head == Units.Nested.Head, Torso == Units.Old.Torso)
		end)
		task.wait(0.2)
		local Machine = Storage.Library.Models.Machines.ServerFirst
		Machine.Lamp.Transparency = 0.5
		print("server after", Machine.ClassName, #Machine:GetChildren())
	end,
	Client = function(Context)
		local Remote = Storage:WaitForChild("Ping")
		local Machines = Storage.Library.Models.Machines
		local Broken = Machines.Broken
		print("client broken", Broken.ClassName, #Broken:GetChildren(), Machines.Broken.ClassName)
		local Units = Storage.Library.Models.Units
		local Head = Units.Nested.Head
		print("client units", Units.ClassName, Units:GetAttribute("Version"), #Units:GetChildren(), Units.Nested.ClassName, Units.Old.Torso.ClassName)
		Remote:FireServer(Head, Units.Old.Torso)
		Machines:Destroy()
		task.wait(0.4)
		print("@done")
	end,
}
"##,
        "ReplicatedStorage.Library",
        &[],
    );
    let lines = lines(&done.summary);
    assert_eq!(done.summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "client print: client broken Folder 0 Folder"), "{lines:?}");
    assert!(lines.iter().any(|line| line.starts_with("server warn: modelAssets Models/Machines/Broken")), "{lines:?}");
    assert!(has(&lines, "client print: client units Folder 3 2 Model Part"), "{lines:?}");
    assert!(has(&lines, "server print: server got true true"), "{lines:?}");
    assert!(has(&lines, "server print: server after Model 2"), "{lines:?}");
    assert_eq!(fetched.iter().filter(|key| *key == "Models/Machines/Broken").count(), 1, "{fetched:?}");
    let (_, server) = emulator.engine.peer_server().unwrap();
    let machine = at_path(&server, "ReplicatedStorage", &["Library", "Models", "Machines", "ServerFirst"]).unwrap();
    let copy = server.loopback().unwrap().bridge.ids.borrow().map(crate::loopback::Side::Client, machine);
    assert!(copy.is_none_or(|copy| emulator.engine.state.borrow().dom.get(copy).is_none_or(|instance| instance.has(crate::dom::flags::DESTROYED) && instance.children.is_empty())), "the destroyed copy took the bundle");
    drop(server);
    drop(emulator);
}

/// A waiting bundle a script destroyed (its folder cleared, the placeholders freed by the collector) is gone for
/// CollectionService: GetTagged and GetAllTags neither read nor import it, and nothing fails
#[cfg(feature = "bundles")]
#[test]
fn a_destroyed_bundle_is_gone_for_collection_service() {
    let (done, emulator, fetched, _dir) = run_bundles_in(
        "bundles-destroyed",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local CollectionService = game:GetService("CollectionService")
return {
	Run = function(Context)
		Storage.Library.Models:ClearAllChildren()
		task.wait(1.5)
		print("tagged", #CollectionService:GetTagged("Machine"), #CollectionService:GetAllTags())
		print("@done")
	end,
}
"##,
        "ReplicatedStorage.Library",
        &[],
        "3",
        false,
    );
    let lines = lines(&done.summary);
    assert_eq!(done.summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "- print: tagged 0 0"), "{lines:?}");
    assert!(fetched.is_empty(), "a destroyed bundle was read: {fetched:?}");
    drop(emulator);
}

/// A bundle the server imports while its client copy is on its way (two frames of latency) reaches the client as it was at the
/// import, and what the server did after it in that frame follows as its changes: a child made under one of the bundle's
/// instances arrives once (its ChildAdded), a part moved out of it arrives where it went, a write arrives with its Changed
#[cfg(feature = "bundles")]
#[test]
fn an_import_while_its_copy_is_on_its_way_arrives_as_it_was_then() {
    let (done, emulator, _, _dir) = run_bundles(
        "bundles-in-flight",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
return {
	Server = function(Context)
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		game:GetService("ServerStorage").Library.Models.Parent = Storage
		task.wait()
		local Machine = Storage.Models.Machines.ServerFirst
		local Extra = Instance.new("Part")
		Extra.Name = "Extra"
		Extra.Parent = Machine.Body
		Machine.Lamp.Parent = Storage
		Machine.Body.Transparency = 0.5
	end,
	Client = function(Context)
		local Machine = Storage:WaitForChild("Models"):WaitForChild("Machines"):WaitForChild("ServerFirst")
		local Body = Machine:WaitForChild("Body")
		local Changed, Added = 0, 0
		Body.Changed:Connect(function()
			Changed += 1
		end)
		Body.ChildAdded:Connect(function()
			Added += 1
		end)
		print("client arrived", Machine.ClassName, #Machine:GetChildren(), Body.Transparency, #Body:GetChildren())
		for _ = 1, 4 do
			RunService.Heartbeat:Wait()
		end
		print("client after", #Machine:GetChildren(), Body.Transparency, #Body:GetChildren(), Storage:FindFirstChild("Lamp") ~= nil, Changed > 0, Added)
		print("@done")
	end,
}
"##,
        "ServerStorage.Library",
        &["--latency", "2"],
    );
    let lines = lines(&done.summary);
    assert_eq!(done.summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "client print: client arrived Model 2 0 0"), "{lines:?}");
    assert!(has(&lines, "client print: client after 1 0.5 1 true true 1"), "{lines:?}");
    drop(emulator);
}

/// `Instance.new` with a parent where loose bundles wait imports them first, as a Parent write does: the bundles' members come
/// before the new instance on both sides
#[cfg(feature = "bundles")]
#[test]
fn instance_new_into_a_bundle_folder_comes_after_the_bundles_members() {
    let (done, emulator, _, _dir) = run_bundles(
        "bundles-instance-new",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local function Names(Folder)
	local Out = {}
	for _, Child in Folder:GetChildren() do
		table.insert(Out, Child.Name)
	end
	return table.concat(Out, " ")
end
return {
	Server = function(Context)
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		local Items = Storage.Library.Models.Items
		Instance.new("Model", Items).Name = "Made"
		print("server", Names(Items))
	end,
	Client = function(Context)
		-- (no look inside Items before the server's Instance.new: the parenting is what imports)
		task.wait(0.3)
		print("client", Names(Storage.Library.Models.Items))
		print("@done")
	end,
}
"##,
        "ReplicatedStorage.Library",
        &[],
    );
    let lines = lines(&done.summary);
    assert_eq!(done.summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "server print: server Sword Shield Made"), "{lines:?}");
    assert!(has(&lines, "client print: client Sword Shield Made"), "{lines:?}");
    drop(emulator);
}

/// A placeholder passed to an engine method read as a value and called later is the bundle's instance first, as a `:` call's is
#[cfg(feature = "bundles")]
#[test]
fn a_method_read_as_a_value_takes_a_placeholder_as_its_bundle() {
    let (done, emulator, fetched, _dir) = run_bundles(
        "bundles-method-value",
        r##"
local Storage = game:GetService("ReplicatedStorage")
local CollectionService = game:GetService("CollectionService")
return {
	Client = function(Context)
		-- (the machines in their mount's order: Broken, ServerFirst, Touched, Untouched; listed, not touched)
		local Placeholder = Storage.Library.Models.Machines:GetChildren()[3]
		local AddTag = CollectionService.AddTag
		AddTag(CollectionService, Placeholder, "Seen")
		local Items = #Storage.Library.Models.Items:GetChildren()
		print("client", Placeholder.Name, Placeholder.ClassName, Placeholder:HasTag("Seen"), Items)
		print("@done")
	end,
}
"##,
        "ReplicatedStorage.Library",
        &[],
    );
    let lines = lines(&done.summary);
    assert_eq!(done.summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "client print: client Touched Model true 2"), "{lines:?}");
    assert_eq!(fetched, ["Models/Machines/Touched", "Models/Items/_Loose"]);
    drop(emulator);
}

/// Context.Replace of a placeholder is the bundle's instance first, so it replaces a method of the bundle's own class (a Model's)
#[cfg(feature = "bundles")]
#[test]
fn a_placeholder_replaced_by_the_harness_is_its_bundle_first() {
    let (done, emulator, fetched, _dir) = run_bundles(
        "bundles-replace",
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Client = function(Context)
		local Placeholder = Storage.Library.Models.Machines:GetChildren()[3]
		local Spy = Context.Replace(Placeholder, "GetExtentsSize", function() return "handled" end)
		print("client", Placeholder.ClassName, Placeholder:GetExtentsSize(), #Spy.Calls)
		print("@done")
	end,
}
"##,
        "ReplicatedStorage.Library",
        &[],
    );
    let lines = lines(&done.summary);
    assert_eq!(done.summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "client print: client Model handled 1"), "{lines:?}");
    assert_eq!(fetched, ["Models/Machines/Touched"]);
    drop(emulator);
}

/// A client script asking for a manifest alias's path gets the alias as the game's installer makes it on a client: a copy of the
/// model of its own (its bundle imported on the server first), in the key's folders, which the server does not have; a server
/// script's request makes the server's, which reaches the client as the server's new instances do
#[cfg(feature = "bundles")]
#[test]
fn a_loopback_client_asking_for_a_manifest_alias_gets_the_alias() {
    let (dir, root, files) = bundle_project("bundles-alias-client");
    let manifest = dir.join("project").join(crate::project::model_assets::MANIFEST);
    std::fs::write(&manifest, "return {\n\t[\"Models/Racing/Steed\"] = { AliasOf = \"Models/Machines/Touched\" },\n\t[\"Models/Parade/Pony\"] = { AliasOf = \"Models/Machines/Untouched\" },\n}\n").unwrap();
    let fetched = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let host = bundle_host(files, &fetched);
    let (done, emulator) = execute_on(
        &dir,
        &root,
        &host,
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function(Context)
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.05)
		local Pony = Storage.Library.Models.Parade.Pony
		local Names = {}
		for _, Child in Storage.Library.Models:GetChildren() do
			table.insert(Names, Child.Name)
		end
		table.sort(Names)
		print("server pony", Pony.ClassName, #Pony:GetChildren(), table.concat(Names, " "))
	end,
	Client = function(Context)
		local Models = Storage.Library.Models
		local Steed = Models.Racing.Steed
		print("client steed", Steed.ClassName, Steed.Name, Steed.Parent.Name, #Steed:GetChildren(), Steed.PrimaryPart and Steed.PrimaryPart.Name, Steed:GetAttribute("Reach"), Models.Machines.Touched ~= Steed)
		task.wait(0.2)
		local Pony = Models:FindFirstChild("Parade") and Models.Parade:FindFirstChild("Pony")
		print("client pony", Pony and Pony.ClassName, Pony and #Pony:GetChildren())
		print("@done")
	end,
}
"##,
        true,
        &[],
    );
    let lines = lines(&done.summary);
    assert_eq!(done.summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "client print: client steed Model Steed Racing 2 Body 5 true"), "{lines:?}");
    assert!(has(&lines, "server print: server pony Model 2 Items Machines Parade Units"), "{lines:?}");
    assert!(has(&lines, "client print: client pony Model 2"), "{lines:?}");
    let fetched = fetched.borrow().clone();
    assert!(fetched.contains(&"Models/Machines/Touched".to_string()) && fetched.contains(&"Models/Machines/Untouched".to_string()), "{fetched:?}");
    drop(emulator);
}

/// A placeholder passed to a method the engine implements in Luau is the bundle's instance before the method runs, as a Rust
/// method's argument is: its bundle is fetched at the call, before a later look at another placeholder
#[cfg(feature = "bundles")]
#[test]
fn a_placeholder_passed_to_a_luau_method_is_its_bundle_first() {
    for loopback in [false, true] {
        let ending = if loopback { "return { Server = function() end, Client = function() Run() end }" } else { "return function() Run() end" };
        let harness = format!("{}{ending}
", r##"
local Storage = game:GetService("ReplicatedStorage")
local function Run()
	-- (the machines in their mount's order: Broken, ServerFirst, Touched, Untouched; listed, not touched)
	local Machines = Storage.Library.Models.Machines:GetChildren()
	local Humanoid = Instance.new("Humanoid")
	pcall(Humanoid.ApplyDescription, Humanoid, Machines[3])
	local Later = #Machines[4]:GetChildren()
	print("ran", Machines[3].ClassName, Later)
	print("@done")
end
"##);
        let (done, emulator, fetched, _dir) = run_bundles_in(
            if loopback { "bundles-luau-method-loopback" } else { "bundles-luau-method" },
            &harness,
            "ReplicatedStorage.Library",
            &[],
            "1",
            loopback,
        );
        let lines = lines(&done.summary);
        assert_eq!(done.summary["status"], "ok", "{lines:?}");
        assert!(lines.iter().any(|line| line.ends_with("ran Model 2")), "{lines:?}");
        assert_eq!(fetched.first().map(String::as_str), Some("Models/Machines/Touched"), "loopback {loopback}: {fetched:?}");
        drop(emulator);
    }
}

/// A bundle whose tags cannot be read (one the source cannot fetch, one whose file does not load) is named in one warning, and
/// its missing file is noted among the run's reads, so a run prepared from it goes stale once the file is there
#[cfg(feature = "bundles")]
#[test]
fn a_bundle_whose_tags_cannot_be_read_is_warned_and_noted() {
    let (dir, root, mut files) = bundle_project("bundles-tags-unread");
    let offline = dir.join("offline.rbxm");
    files.push(("Models/Machines/Offline".to_string(), offline.clone()));
    let machine = files.iter().find(|(key, _)| key == "Models/Machines/Touched").map(|(_, file)| file.clone()).unwrap();
    let fetched = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let host = bundle_host(files, &fetched);
    crate::files::start_noting();
    let (done, emulator) = execute_on(&dir, &root, &host, "return function(Context) print('tagged', #game:GetService('CollectionService'):GetTagged('Machine')) print('@done') end", false, &[]);
    let noted = crate::files::stop_noting();
    let lines = lines(&done.summary);
    assert_eq!(done.summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "- print: tagged 3"), "{lines:?}");
    let warnings: Vec<&String> = lines.iter().filter(|line| line.starts_with("- warn: modelAssets: the tags of")).collect();
    assert_eq!(warnings.len(), 1, "{lines:?}");
    assert!(warnings[0].contains("the tags of 2 bundle(s)") && warnings[0].contains("Models/Machines/Offline") && warnings[0].contains("Models/Machines/Broken"), "{warnings:?}");
    assert!(noted.changed().is_none_or(|why| !why.contains("offline.rbxm")), "{:?}", noted.changed());
    std::fs::copy(&machine, &offline).unwrap();
    assert!(noted.changed().is_some_and(|why| why.contains("offline.rbxm")), "{:?}", noted.changed());
    drop(emulator);
}

/// The bundles a run imported decode ahead in the next run of the same scene (the mount queues their files), a loopback run's
/// apart from a plain one's of the same harness: a loopback run, a plain run that looks at another bundle (on its first run,
/// the mount's list), then the loopback run again, which queues its own scene's
#[cfg(feature = "bundles")]
#[test]
fn a_loopback_runs_bundles_decode_ahead_apart_from_a_plain_runs() {
    let (dir, root, files) = bundle_project("bundles-ahead");
    let fetched = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let peeked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let host = bundle_host_peeking(files, &fetched, &peeked);
    let harness = dir.join("Harness.luau");
    std::fs::write(
        &harness,
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Run = function(Context)
		print("plain", Storage.Library.Models.Machines.Untouched.ClassName)
		print("@done")
	end,
	Client = function(Context)
		print("client", Storage.Library.Models.Machines.Touched.ClassName)
		print("@done")
	end,
}
"##,
    )
    .unwrap();
    let run_once = |loopback: bool| -> (Vec<String>, Vec<String>, Vec<String>) {
        let mut words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.to_string_lossy(), "--seconds", "1", "--assets-at", "ReplicatedStorage.Library", "--assets", "Models"].iter().map(|s| s.to_string()).collect();
        if loopback {
            words.extend(["--run-context".to_string(), "loopback".to_string()]);
        }
        fetched.borrow_mut().clear();
        peeked.borrow_mut().clear();
        let args = run::parse(&words, false).unwrap();
        let (done, emulator) = run::execute(&args, &host, false).unwrap();
        drop(emulator);
        (lines(&done.summary), fetched.borrow().clone(), peeked.borrow().clone())
    };
    // (the first: nothing to decode ahead)
    let (first, first_fetched, first_peeked) = run_once(true);
    assert!(has(&first, "client print: client Model"), "{first:?}");
    assert_eq!(first_fetched, ["Models/Machines/Touched"]);
    assert!(first_peeked.is_empty(), "{first_peeked:?}");
    // (a plain run's first: the mount's list, which the loopback run wrote)
    let (plain, plain_fetched, plain_peeked) = run_once(false);
    assert!(has(&plain, "- print: plain Model"), "{plain:?}");
    assert!(plain_fetched.iter().any(|key| key == "Models/Machines/Untouched"), "{plain_fetched:?}");
    assert_eq!(plain_peeked, ["Models/Machines/Touched"]);
    // (the loopback scene's own list, which the plain run did not overwrite)
    let (again, _, again_peeked) = run_once(true);
    assert!(has(&again, "client print: client Model"), "{again:?}");
    assert_eq!(again_peeked, ["Models/Machines/Touched"], "the loopback run decoded ahead another scene's bundles");
}

/// A destroyed placeholder a script still holds is its bundle's root, as the game's destroyed instance is: its class, values,
/// attributes and tags, none of its children, no event; in a plain run, on a loopback client that destroyed its own copy, and
/// on one whose server destroyed the instance (and freed it) before the client looked
#[cfg(feature = "bundles")]
#[test]
fn a_destroyed_placeholder_a_script_holds_is_its_bundles_root() {
    let (dir, root, files) = bundle_project("bundles-destroyed-held");
    let fetched = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let host = bundle_host(files, &fetched);
    let held = r##"
		local Machines = game:GetService("ReplicatedStorage").Library.Models.Machines
		local Held = Machines:GetChildren()[3]
		Machines:ClearAllChildren()
		print("held", Held.ClassName, Held:GetAttribute("Reach"), #Held:GetChildren(), Held:HasTag("Machine"), Held.Parent == nil)
"##;
    let (plain, emulator) = run_on(&dir, &root, &host, &format!("return {{ Run = function(Context) {held} print('@done') end }}"), false, &[]);
    drop(emulator);
    assert!(has(&plain, "- print: held Model 5 0 true true"), "{plain:?}");
    let (pair, emulator) = run_on(
        &dir,
        &root,
        &host,
        &format!(
            r##"
local Storage = game:GetService("ReplicatedStorage")
return {{
	Server = function(Context)
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		Storage.Library.Models.Units:Destroy()
	end,
	Client = function(Context)
		local Nested = Storage.Library.Models.Units:GetChildren()[1]
		{held}
		task.wait(1.5)
		print("nested", Nested.ClassName, #Nested:GetChildren(), Nested.Parent == nil)
		print("@done")
	end,
}}
"##
        ),
        true,
        &["--seconds", "3"],
    );
    drop(emulator);
    assert!(has(&pair, "client print: held Model 5 0 true true"), "{pair:?}");
    assert!(has(&pair, "client print: nested Model 0 true"), "{pair:?}");
}

/// Bundle tags are kept apart by the source's shape: a members file holds the root's children alone, without the root's tags,
/// so a run on a members source, then one on an uploaded source of the same asset versions, each finds its own
#[cfg(feature = "bundles")]
#[test]
fn the_tags_of_an_asset_version_are_kept_apart_by_the_sources_shape() {
    use crate::project::model_assets::BundleShape;
    use rbx_dom_weak::{InstanceBuilder, WeakDom};
    let (dir, root, files) = bundle_project("bundles-shapes");
    pin_versions(&root, fresh_asset_ids(), &["Models/Machines/ServerFirst", "Models/Machines/Touched", "Models/Machines/Untouched"]);
    // (a members file of the machine: its body and lamp, the model's tag not among them)
    let members = dir.join("members.rbxm");
    {
        let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
        dom.insert(dom.root_ref(), InstanceBuilder::new("Part").with_name("Body"));
        dom.insert(dom.root_ref(), InstanceBuilder::new("Part").with_name("Lamp"));
        let mut bytes = Vec::new();
        rbx_binary::to_writer(&mut bytes, &dom, dom.root().children()).unwrap();
        std::fs::write(&members, bytes).unwrap();
    }
    let member_files: Vec<(String, PathBuf)> = files.iter().map(|(key, file)| (key.clone(), if key.starts_with("Models/Machines/") && file.ends_with("machine.rbxm") { members.clone() } else { file.clone() })).collect();
    let none = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let text = "return function(Context) print('tagged', #game:GetService('CollectionService'):GetTagged('Machine')) print('@done') end";
    let (first, emulator) = run_on(&dir, &root, &bundle_host_as(member_files, &none, &none, BundleShape::Members, true, &Default::default()), text, false, &[]);
    drop(emulator);
    assert!(has(&first, "- print: tagged 0"), "{first:?}");
    let (second, emulator) = run_on(&dir, &root, &bundle_host(files, &none), text, false, &[]);
    drop(emulator);
    assert!(has(&second, "- print: tagged 3"), "{second:?}");
}

/// Two imports at one instance while its client copy is on its way (a placeholder that is also where a loose bundle's members
/// go): the copy takes the root as the first import left it, so the server's write between the two reaches it as a change
/// (its AttributeChanged), with both imports' instances
#[cfg(feature = "bundles")]
#[test]
fn two_imports_at_a_copy_on_its_way_keep_the_first_imports_root() {
    let (dir, root, mut files) = bundle_project("bundles-two-imports");
    let machine = files.iter().find(|(key, _)| key == "Models/Machines/Touched").map(|(_, file)| file.clone()).unwrap();
    files.push(("Models/Items".to_string(), machine));
    let none = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let (lines, emulator) = run_on(
        &dir,
        &root,
        &bundle_host(files, &none),
        r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
return {
	Server = function(Context)
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		game:GetService("ServerStorage").Library.Models.Parent = Storage
		task.wait()
		local Items = Storage.Models.Items
		local _ = Items.ClassName
		Items:SetAttribute("Owner", 1)
		print("server", #Items:GetChildren())
	end,
	Client = function(Context)
		local Items = Storage:WaitForChild("Models"):WaitForChild("Items")
		local Changed = 0
		Items:GetAttributeChangedSignal("Owner"):Connect(function()
			Changed += 1
		end)
		print("client arrived", Items.ClassName, Items:GetAttribute("Owner"), #Items:GetChildren())
		for _ = 1, 4 do
			RunService.Heartbeat:Wait()
		end
		print("client after", Items:GetAttribute("Owner"), Changed)
		print("@done")
	end,
}
"##,
        true,
        &["--latency", "2", "--assets-at", "ServerStorage.Library"],
    );
    drop(emulator);
    assert!(has(&lines, "server print: server 4"), "{lines:?}");
    assert!(has(&lines, "client print: client arrived Model nil 4"), "{lines:?}");
    assert!(has(&lines, "client print: client after 1 1"), "{lines:?}");
}

/// An import kept for a client copy on its way stays when the server destroys and frees the instance before the copy's tree
/// arrives (forty frames of latency): the copy arrives as the bundle (its Destroy follows)
#[cfg(feature = "bundles")]
#[test]
fn an_import_kept_for_a_copy_on_its_way_outlives_the_servers_instance() {
    let (dir, root, files) = bundle_project("bundles-kept-freed");
    let none = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let (lines, emulator) = run_on(
        &dir,
        &root,
        &bundle_host(files, &none),
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function(Context)
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		game:GetService("ServerStorage").Library.Models.Parent = Storage
		task.wait()
		-- (the machines imported as they enter the Workspace, with no script holding one: destroyed, the collector frees them)
		local Models = Storage.Models
		Models.Parent = workspace
		Models.Machines:ClearAllChildren()
		print("server gave them up")
	end,
	Client = function(Context)
		local Machine = Storage:WaitForChild("Models"):WaitForChild("Machines"):WaitForChild("ServerFirst")
		print("client arrived", Machine.ClassName, #Machine:GetChildren())
		print("@done")
	end,
}
"##,
        true,
        &["--latency", "40", "--seconds", "3", "--assets-at", "ServerStorage.Library"],
    );
    drop(emulator);
    assert!(has(&lines, "client print: client arrived Model 2"), "{lines:?}");
}

/// A tag read that fails on a source that cannot name a bundle's file before it holds it (host sources that do not implement
/// `expected`) leaves the run unchecked: a prepared run could not tell when the file came, so none is made from it
#[cfg(feature = "bundles")]
#[test]
fn a_failed_tag_read_on_a_source_that_cannot_name_its_files_leaves_the_run_unchecked() {
    let (dir, root, mut files) = bundle_project("bundles-unnamed");
    files.push(("Models/Machines/Offline".to_string(), dir.join("offline.rbxm")));
    let none = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let host = bundle_host_as(files, &none, &none, crate::project::model_assets::BundleShape::Uploaded, false, &Default::default());
    crate::files::start_noting();
    let (lines, emulator) = run_on(&dir, &root, &host, "return function(Context) print('tagged', #game:GetService('CollectionService'):GetTagged('Machine')) print('@done') end", false, &[]);
    let noted = crate::files::stop_noting();
    drop(emulator);
    assert!(has(&lines, "- print: tagged 3"), "{lines:?}");
    assert_eq!(noted.changed().as_deref(), Some("a bundle's tags could not be read"));
}

/// Two manifest lines that pin one asset version name one file, which a tag lookup fetches once
#[cfg(feature = "bundles")]
#[test]
fn a_tag_lookup_fetches_a_file_two_keys_share_once() {
    let (dir, root, mut files) = bundle_project("bundles-shared-file");
    let machine = files.iter().find(|(key, _)| key == "Models/Machines/Touched").map(|(_, file)| file.clone()).unwrap();
    let shared = dir.join("shared.rbxm");
    std::fs::copy(&machine, dir.join("shared.rbxm.download")).unwrap();
    files.push(("Models/Spares/One".to_string(), shared.clone()));
    files.push(("Models/Spares/Two".to_string(), shared));
    let fetched = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let none = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let downloads = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let host = bundle_host_as(files, &fetched, &none, crate::project::model_assets::BundleShape::Uploaded, true, &downloads);
    let (lines, emulator) = run_on(&dir, &root, &host, "return function(Context) print('tagged', #game:GetService('CollectionService'):GetTagged('Machine')) print('@done') end", false, &[]);
    drop(emulator);
    assert!(has(&lines, "- print: tagged 5"), "{lines:?}");
    assert_eq!(downloads.borrow().len(), 1, "{:?}", downloads.borrow());
    // (fetched for the tags once, through the first key; each imported after)
    let count = |key: &str| fetched.borrow().iter().filter(|held| *held == key).count();
    assert_eq!((count("Models/Spares/One"), count("Models/Spares/Two")), (2, 1), "{:?}", fetched.borrow());
}

/// A client that connects GetInstanceAddedSignal for a tag gets it for the tagged instances of the waiting bundles a tree brings
/// into its DataModel, as a client of the game does: the bundles carrying the tag import before the tree enters
#[cfg(feature = "bundles")]
#[test]
fn a_tree_bringing_waiting_bundles_fires_the_added_signal_of_their_tags() {
    let (dir, root, files) = bundle_project("bundles-added-signal");
    let none = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let (lines, emulator) = run_on(
        &dir,
        &root,
        &bundle_host(files, &none),
        r##"
local Storage = game:GetService("ReplicatedStorage")
local CollectionService = game:GetService("CollectionService")
return {
	Server = function(Context)
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		game:GetService("ServerStorage").Library.Models.Parent = Storage
	end,
	Client = function(Context)
		local Added = {}
		CollectionService:GetInstanceAddedSignal("Machine"):Connect(function(Machine)
			table.insert(Added, Machine.Name)
		end)
		Storage:WaitForChild("Models")
		task.wait()
		table.sort(Added)
		print("client added", table.concat(Added, " "))
		print("@done")
	end,
}
"##,
        true,
        &["--assets-at", "ServerStorage.Library"],
    );
    drop(emulator);
    assert!(has(&lines, "client print: client added ServerFirst Touched Untouched"), "{lines:?}");
}

/// A script that connects GetInstanceRemovedSignal for a tag gets it for the tagged instances of the waiting bundles in a subtree
/// that leaves the DataModel, whichever way it leaves (`Parent = nil`, Remove, Destroy, ClearAllChildren of its parent), as the
/// game's does: the bundles carrying the tag import before it leaves, and the others stay waiting
#[cfg(feature = "bundles")]
#[test]
fn a_subtree_leaving_with_waiting_bundles_fires_the_removed_signal_of_their_tags() {
    let mut wrong = Vec::new();
    for (at, leave) in ["Machines.Parent = nil", "Machines:Remove()", "Machines:Destroy()", "Models:ClearAllChildren()"].into_iter().enumerate() {
        let (dir, root, files) = bundle_project(&format!("bundles-removed-signal-{at}"));
        let fetched = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let (lines, emulator) = run_on(
            &dir,
            &root,
            &bundle_host(files, &fetched),
            &format!(
                r##"
local CollectionService = game:GetService("CollectionService")
return function(Context)
	local Removed = {{}}
	CollectionService:GetInstanceRemovedSignal("Machine"):Connect(function(Machine)
		table.insert(Removed, Machine.Name)
	end)
	local Models = game:GetService("ReplicatedStorage").Library.Models
	local Machines = Models.Machines
	{leave}
	task.wait()
	table.sort(Removed)
	print("removed", table.concat(Removed, " "))
	print("@done")
end
"##
            ),
            false,
            &[],
        );
        drop(emulator);
        if !has(&lines, "- print: removed ServerFirst Touched Untouched") {
            wrong.push(format!("{leave}: {lines:?}"));
        }
        // (the bundles carrying no such tag were not imported)
        if fetched.borrow().iter().any(|key| key.starts_with("Models/Units") || key.starts_with("Models/Items")) {
            wrong.push(format!("{leave} imported others: {:?}", fetched.borrow()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A loopback client that connects GetInstanceRemovedSignal for a tag gets it for the tagged instances of the waiting bundles
/// below a server instance that leaves (the server destroys it, or parents it to nil), as a client of the game does, though
/// nothing on the server listens: the bundles carrying the tag import at the client's copy before it leaves (from the server's
/// source when the server's instance is destroyed, else by the server, whose import the copy takes)
#[cfg(feature = "bundles")]
#[test]
fn a_loopback_client_gets_the_removed_signal_of_waiting_bundles_its_server_takes_out() {
    let mut wrong = Vec::new();
    for (at, leave) in ["Machines:Destroy()", "Machines.Parent = nil"].into_iter().enumerate() {
        let (dir, root, files) = bundle_project(&format!("bundles-client-removed-{at}"));
        let none = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let (lines, emulator) = run_on(
            &dir,
            &root,
            &bundle_host(files, &none),
            &format!(
                r##"
local Library = game:GetService("ReplicatedStorage"):WaitForChild("Library")
local CollectionService = game:GetService("CollectionService")
return {{
	Server = function(Context)
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		local Machines = Library.Models.Machines
		{leave}
	end,
	Client = function(Context)
		local Removed = {{}}
		CollectionService:GetInstanceRemovedSignal("Machine"):Connect(function(Machine)
			table.insert(Removed, Machine.Name)
		end)
		local Machines = Library:WaitForChild("Models"):WaitForChild("Machines")
		Machines.AncestryChanged:Wait()
		task.wait()
		table.sort(Removed)
		print("client removed", table.concat(Removed, " "))
		print("@done")
	end,
}}
"##
            ),
            true,
            &[],
        );
        drop(emulator);
        if !has(&lines, "client print: client removed ServerFirst Touched Untouched") {
            wrong.push(format!("{leave}: {lines:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A loopback client leaving (Context.Leave) takes its player's character with it on the server, as a leave does
/// (services/players.rs): CharacterRemoving there, the character out of the Workspace and Character nil before PlayerRemoving,
/// the character destroyed a second on; the server's scripts pay nothing for it (it is the engine's own step).
#[test]
fn a_loopback_client_leaving_takes_its_character_with_it() {
    let summary = run_pair(
        "leave-character",
        r##"
local Players = game:GetService("Players")
return {
	Server = function(Context)
		local Player = Context.Player
		local Body = Instance.new("Model")
		Body.Name = "Body"
		local Part = Instance.new("Part")
		Part.Anchored = true
		Part.Parent = Body
		Body.Parent = workspace
		task.wait(0.2)
		Player.Character = Body
		local Order = {}
		Player.CharacterRemoving:Connect(function(Model) table.insert(Order, "CharacterRemoving " .. Model.Name) end)
		Body.AncestryChanged:Connect(function(_, Parent) table.insert(Order, "Body.AncestryChanged " .. tostring(Parent)) end)
		Player:GetPropertyChangedSignal("Character"):Connect(function() table.insert(Order, "Character " .. tostring(Player.Character)) end)
		Players.PlayerRemoving:Connect(function() table.insert(Order, "PlayerRemoving") end)
		local Gone
		Body.Destroying:Connect(function() Gone = time() end)
		task.wait(0.2)
		Context.Leave()
		task.wait()
		local Left = time()
		task.wait()
		print("order", table.concat(Order, ", "))
		print("after", Player.Parent, Player.Character, Body.Parent)
		task.wait(1.2)
		print("destroyed", Gone ~= nil and string.format("%.2f", Gone - Left))
		print("@done")
	end,
	Client = function(Context)
		task.wait(5)
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    for wanted in [
        "server print: order CharacterRemoving Body, Body.AncestryChanged nil, Character nil, PlayerRemoving",
        "server print: after nil nil nil",
    ] {
        assert!(has(&lines, wanted), "{wanted}: {lines:?}");
    }
    assert!(lines.iter().any(|line| line.starts_with("server print: destroyed 0.9") || line.starts_with("server print: destroyed 1.0")), "{lines:?}");
}

/// A loopback client's user is refused another player while that client is connected (waiting to join, then in), and may join
/// again under the same UserId once the client left, as a player with no client (as Roblox lets a user who left join the same
/// server again); Context.Join() with no profile does not bring the client back. The left client's user used to stay refused,
/// in a message that named a --client-profile the run did not have.
#[test]
fn a_loopback_clients_user_joins_again_after_it_left() {
    let summary = run_pair(
        "rejoin",
        r##"
local Players = game:GetService("Players")
return {
	Server = function(Context)
		Context.HoldJoin()
		local Player = Context.Player
		local Ann = { identity = { name = "Ann", userId = Player.UserId } }
		print("waiting", pcall(Context.Join, Ann))
		Context.Join()
		task.wait(0.1)
		print("in", Player.Parent == Players, pcall(Context.Join, Ann))
		Context.Leave()
		repeat task.wait() until Player.Parent == nil
		print("again", pcall(Context.Join))
		local Back = Context.Join(Ann)
		print("back", Back.Name, Back.UserId == Player.UserId, Back ~= Player, Back.Parent == Players, #Players:GetPlayers())
		print("twice", pcall(Context.Join, Ann))
		print("@done")
	end,
	Client = function()
		task.wait(5)
	end,
}
"##,
        None,
        &["--player", "Ann"],
    );
    let lines = lines(&summary);
    let printed = |start: &str| lines.iter().find(|line| line.starts_with(start)).cloned().unwrap_or_else(|| panic!("{start}: {lines:?}"));
    let waiting = printed("server print: waiting false");
    assert!(waiting.contains("is the run's loopback client: give the player an identity.userId of its own") && !waiting.contains("--client-profile"), "{waiting}");
    assert!(printed("server print: in true false").contains("is in the game already (Ann)"), "{lines:?}");
    assert!(printed("server print: again false").contains("the run's player left; a loopback pair's client does not come back"), "{lines:?}");
    assert!(has(&lines, "server print: back Ann true true true 1"), "{lines:?}");
    assert!(printed("server print: twice false").contains("is in the game already (Ann)"), "{lines:?}");
}

/// What the other side sent runs at the receiving side's frame start, before PreAnimation, and reads that side's last frame's
/// time() (the time() of its Heartbeat before), equal to its DistributedGameTime: a RemoteEvent's handlers, a RemoteFunction's
/// callback and the call's return, on both sides (Studio 0.747, tools/parity/probes/loopback/remote_time.luau)
#[test]
fn remote_handlers_read_the_last_frames_time() {
    let harness = r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local function Watch()
	local Beat
	RunService.Heartbeat:Connect(function()
		Beat = time()
	end)
	return function(Kind)
		print(Kind, time() == Beat, workspace.DistributedGameTime == time())
	end
end
return {
	Server = function(Context)
		local Note = Watch()
		local Call = Instance.new("RemoteFunction")
		Call.Name = "Call"
		Call.OnServerInvoke = function()
			Note("OnServerInvoke")
			return true
		end
		Call.Parent = Storage
		local Echo = Instance.new("RemoteEvent")
		Echo.Name = "Echo"
		Echo.OnServerEvent:Connect(function(Player)
			Note("OnServerEvent")
			Echo:FireClient(Player)
			Call:InvokeClient(Player)
			Note("InvokeClient returned")
		end)
		Echo.Parent = Storage
	end,
	Client = function(Context)
		local Note = Watch()
		local Echo = Storage:WaitForChild("Echo")
		local Call = Storage:WaitForChild("Call")
		Call.OnClientInvoke = function()
			Note("OnClientInvoke")
			return true
		end
		Echo.OnClientEvent:Connect(function()
			Note("OnClientEvent")
		end)
		-- (two Heartbeats: in a run in Studio the client's frame comes first, so its first frame's call would reach the server
		-- before the server's own first Heartbeat)
		RunService.Heartbeat:Wait()
		RunService.Heartbeat:Wait()
		Echo:FireServer()
		Call:InvokeServer()
		Note("InvokeServer returned")
		task.wait(0.2)
		print("@done")
	end,
}
"##;
    let lines = lines(&run_pair("remote-time", harness, None, &[]));
    for kind in ["server print: OnServerEvent", "server print: OnServerInvoke", "server print: InvokeClient returned", "client print: OnClientEvent", "client print: OnClientInvoke", "client print: InvokeServer returned"] {
        assert!(has(&lines, &format!("{kind} true true")), "{kind}: {lines:?}");
    }
}

/// A loopback client sees another player leave as a real client does: its character's removal first, then CharacterRemoving
/// and Character's change (from the replicated Character change: services/players.rs set_character), then PlayerRemoving.
#[test]
fn a_loopback_client_sees_another_players_character_leave() {
    let summary = run_pair(
        "other-leaves",
        r##"
local Players = game:GetService("Players")
return {
	Server = function(Context)
		local Other = Context.Join({ identity = { name = "Other" } })
		local Body = Instance.new("Model")
		Body.Name = "Body"
		Body.Parent = workspace
		Other.Character = Body
		task.wait(0.3)
		Other.Parent = nil
	end,
	Client = function(Context)
		local Other = Players:WaitForChild("Other")
		local Body = workspace:WaitForChild("Body")
		task.wait(0.1)
		local Order = {}
		Other.CharacterRemoving:Connect(function(X) table.insert(Order, "CharacterRemoving " .. X.Name) end)
		Other:GetPropertyChangedSignal("Character"):Connect(function() table.insert(Order, "Character " .. tostring(Other.Character)) end)
		Body.AncestryChanged:Connect(function(X, P) if X == Body then table.insert(Order, "Body.AncestryChanged " .. tostring(P)) end end)
		Players.PlayerRemoving:Connect(function(X) table.insert(Order, "PlayerRemoving " .. X.Name) end)
		task.wait(0.5)
		print("order " .. table.concat(Order, ", "))
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    let wanted = "client print: order Body.AncestryChanged nil, CharacterRemoving Body, Character nil, PlayerRemoving Other";
    assert!(has(&lines, wanted), "{wanted}: {lines:?}");
}

/// The server takes a loopback client's player out (here Parent = nil): the client sees its own leave as a real client did
/// (its character's removal, CharacterRemoving, Character nil, its PlayerGui destroyed, PlayerRemoving of its own player, its
/// AncestryChanged), and what the server sent in that frame; then it hears nothing more (a later FireClient), and nothing it
/// sends reaches the server (FireServer; an InvokeServer never returns); it keeps stepping, and the server's InvokeClient waiting
/// on it raises. Measured in 0.747 sessions of one server and four clients, each leaver's client reporting.
#[test]
fn a_loopback_client_its_server_took_out_hears_nothing_more() {
    let summary = run_pair(
        "cut",
        r##"
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
return {
	Server = function(Context)
		local Player = Context.Player
		local Tick = Instance.new("RemoteEvent")
		Tick.Name = "Tick"
		Tick.Parent = Storage
		local Call = Instance.new("RemoteFunction")
		Call.Name = "Call"
		Call.OnServerInvoke = function() return "answer" end
		Call.Parent = Storage
		Tick.OnServerEvent:Connect(function(_, Text) print("heard " .. Text) end)
		local Body = Instance.new("Model")
		Body.Name = "Body"
		Body.Parent = workspace
		Player.Character = Body
		task.wait(0.3)
		task.spawn(function() print("InvokeClient", pcall(Call.InvokeClient, Call, Player)) end)
		task.wait()
		Tick:FireClient(Player, "before")
		Player.Parent = nil
		Tick:FireClient(Player, "after the call")
		task.wait()
		Tick:FireAllClients("next frame")
		task.wait(0.5)
	end,
	Client = function(Context)
		local Me = Players.LocalPlayer
		local Tick = Storage:WaitForChild("Tick")
		local Call = Storage:WaitForChild("Call")
		Call.OnClientInvoke = function() task.wait(5) return "late" end
		local Body = workspace:WaitForChild("Body")
		local Gui = Me:FindFirstChildOfClass("PlayerGui")
		local Order = {}
		local Heard = {}
		Tick.OnClientEvent:Connect(function(Text) table.insert(Heard, Text) end)
		Body.AncestryChanged:Connect(function(X, P) if X == Body then table.insert(Order, "Body.AncestryChanged " .. tostring(P)) end end)
		Me.CharacterRemoving:Connect(function(X) table.insert(Order, "CharacterRemoving " .. X.Name) end)
		Me:GetPropertyChangedSignal("Character"):Connect(function() table.insert(Order, "Character " .. tostring(Me.Character)) end)
		Gui.Destroying:Connect(function() table.insert(Order, "PlayerGui.Destroying") end)
		Players.PlayerRemoving:Connect(function(X) table.insert(Order, "PlayerRemoving " .. (if X == Me then "me" else X.Name)) end)
		Me.AncestryChanged:Connect(function(X, P) if X == Me then table.insert(Order, "LocalPlayer.AncestryChanged " .. tostring(P)) end end)
		while Me.Parent ~= nil do task.wait() end
		task.wait(0.1)
		Tick:FireServer("after the cut")
		local Answer = "waiting"
		task.spawn(function() Answer = tostring(Call:InvokeServer()) end)
		local Beats = 0
		RunService.Heartbeat:Connect(function() Beats += 1 end)
		task.wait(0.5)
		print("order " .. table.concat(Order, ", "))
		print("heard " .. table.concat(Heard, ", "))
		print("after", Answer, Beats >= 29, Me.Parent, Me.Character)
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    for wanted in [
        "client print: order Body.AncestryChanged nil, CharacterRemoving Body, Character nil, PlayerGui.Destroying, PlayerRemoving me, LocalPlayer.AncestryChanged nil",
        "client print: heard before, after the call",
        "client print: after waiting true nil nil",
        "server print: InvokeClient false Player Player disconnected during remote call to ReplicatedStorage.Call",
    ] {
        assert!(has(&lines, wanted), "{wanted}: {lines:?}");
    }
    assert!(!lines.iter().any(|line| line.contains("heard after the cut")), "{lines:?}");
}

/// The light userdata keys a session's VMs key their registries by were all registered before the first engine VM ran
/// (lua/light_keys.rs): none of a session's (remotes both ways, a RemoteFunction, errors raised and caught, a coroutine, attributes and
/// tags) hashes into the shared slot the vendored Luau keeps for a key first used after registration closed
#[test]
fn a_sessions_light_userdata_keys_are_registered() {
    let harness = r##"
local Storage = game:GetService("ReplicatedStorage")
local CollectionService = game:GetService("CollectionService")
return {
	Server = function(Context)
		local Ping = Instance.new("RemoteEvent") Ping.Name = "Ping" Ping.Parent = Storage
		local Ask = Instance.new("RemoteFunction") Ask.Name = "Ask" Ask.Parent = Storage
		Ask.OnServerInvoke = function(_, n) if n < 0 then error("negative") end return n * 2 end
		Ping.OnServerEvent:Connect(function(player, n) Ping:FireClient(player, n + 1) end)
		local Part = Instance.new("Part") Part:SetAttribute("A", 1) CollectionService:AddTag(Part, "T") Part.Parent = workspace
		print(pcall(error, "caught"), select("#", xpcall(function() error({}) end, debug.traceback)))
	end,
	Client = function(Context)
		local Ping = Storage:WaitForChild("Ping")
		local Ask = Storage:WaitForChild("Ask")
		Ping.OnClientEvent:Connect(function(n) print("heard", n) end)
		Ping:FireServer(1)
		print(Ask:InvokeServer(4), pcall(function() return Ask:InvokeServer(-1) end))
		local Wrapped = coroutine.wrap(function() coroutine.yield(1) end)
		Wrapped()
		task.wait(0.1)
		print("@done")
	end,
}
"##;
    // (the first run registers the keys and closes registration; the second must use none past it)
    run_pair("light-keys-first", harness, None, &[]);
    let seen = crate::lua::light_keys::watch_fallbacks();
    let before = crate::lua::light_keys::fallbacks();
    let lines = lines(&run_pair("light-keys", harness, None, &[]));
    assert!(has(&lines, "client print: heard 2"), "{lines:?}");
    let keys: Vec<String> = seen.lock().unwrap().iter().map(|(at, trace)| format!("key {at:#x} first used at:\n{}", trace.lines().filter(|line| line.contains("r_engine")).take(14).collect::<Vec<_>>().join("\n"))).collect();
    assert_eq!(crate::lua::light_keys::fallbacks(), before, "light userdata keys first used after registration closed:\n{}", keys.join("\n\n"));
}

/// A teleport a play test's client asks for itself fails without an error, whichever method asks: its player's OnTeleport and the
/// client's TeleportInitFailed fire, and the server hears TeleportInitFailed alone, for place 0 and without options (Studio 0.751.0.7511587:
/// parity/play_probe_122/2026-12-28-011200-8ad8f3)
#[test]
fn a_clients_own_teleport_fails_on_both_sides() {
    let summary = run_pair(
        "client-teleports",
        r##"
local TeleportService = game:GetService("TeleportService")
local Players = game:GetService("Players")
local function Hear(Player)
	TeleportService.TeleportInitFailed:Connect(function(Who, Result, Message, PlaceId, Options)
		print("TeleportInitFailed", Who == Player, Result.Name, Message, PlaceId, if Options then `to "{Options.ServerInstanceId}"` else "no options")
	end)
	Player.OnTeleport:Connect(function(State, PlaceId)
		print("OnTeleport", State.Name, PlaceId)
	end)
end
return {
	Server = function(Context)
		Hear(Context.Player)
	end,
	Client = function(Context)
		Hear(Players.LocalPlayer)
		task.wait(0.2)
		print("asked", pcall(TeleportService.Teleport, TeleportService, 11))
		print("asked", pcall(TeleportService.TeleportToPlaceInstance, TeleportService, 12, "00000000-0000-0000-0000-000000000000"))
		print("asked", pcall(TeleportService.TeleportToSpawnByName, TeleportService, 13, "Start"))
		task.wait(0.5)
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    let heard = |side: &str| lines.iter().filter_map(|line| line.strip_prefix(side)).filter(|line| line.contains("eleport") || line.starts_with("asked")).map(str::to_string).collect::<Vec<_>>();
    let failed = |place: u32, options: &str| format!("TeleportInitFailed true Failure Only teleports sent by the server are supported during play testing {place} {options}");
    assert_eq!(heard("server print: "), [0; 3].map(|place| failed(place, "no options")), "{lines:?}");
    let mut client = heard("client print: ");
    client.sort();
    let named = "to \"00000000-0000-0000-0000-000000000000\"";
    let mut expected: Vec<String> = [(11, "to \"\""), (12, named), (13, "to \"\"")]
        .into_iter()
        .flat_map(|(place, options)| [failed(place, options), format!("OnTeleport Failed {place}"), "asked true".to_string()])
        .collect();
    expected.sort();
    assert_eq!(client, expected, "{lines:?}");
}

/// A kicked loopback client hears the server until its connection closes (the first server frame that starts more than a second
/// after the call), then nothing: never its own leave (no PlayerRemoving, its player still in Players, its character still set),
/// as a real kicked client heard (services/players.rs kick).
#[test]
fn a_kicked_loopback_client_hears_nothing_of_its_leave() {
    let summary = run_pair(
        "kicked",
        r##"
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
return {
	Server = function(Context)
		local Player = Context.Player
		local Tick = Instance.new("RemoteEvent")
		Tick.Name = "Tick"
		Tick.Parent = Storage
		local Body = Instance.new("Model")
		Body.Name = "Body"
		Body.Parent = workspace
		Player.Character = Body
		task.wait(0.2)
		local Frame = 0
		RunService.Heartbeat:Connect(function()
			Frame += 1
			if Player.Parent == Players then Tick:FireClient(Player, Frame) end
		end)
		task.wait()
		Frame = 0
		Player:Kick("bye")
		while Player.Parent ~= nil do task.wait() end
		print("left", Frame)
	end,
	Client = function(Context)
		local Me = Players.LocalPlayer
		local Tick = Storage:WaitForChild("Tick")
		local Last = 0
		Tick.OnClientEvent:Connect(function(Frame) Last = Frame end)
		local Removing = false
		Players.PlayerRemoving:Connect(function() Removing = true end)
		task.wait(1.6)
		print("last", Last, Removing, Me.Parent, Me.Character)
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "server print: left 62"), "{lines:?}");
    let last = lines.iter().find_map(|line| line.strip_prefix("client print: last ")).unwrap_or_else(|| panic!("{lines:?}"));
    let mut words = last.split(' ');
    let frame: u32 = words.next().unwrap().parse().unwrap();
    assert!((58..=61).contains(&frame) && words.collect::<Vec<_>>() == ["false", "Players", "Body"], "{last}: {lines:?}");
}

/// A pair that steps ahead plays the same with its server on a thread of its own (R_ENGINE_LOOPBACK_THREADS=1, loopback/thread.rs) as
/// with both sides on one thread: the place's own scripts on both sides, instances made and moved, remote events both ways and a
/// RemoteFunction, the order `pairs` visits tables keyed by tables in on each side, every line of the run's output in the same order,
/// the client's world the same. With each VM's own key ids off (R_ENGINE_LOOPBACK_OWN_HASH_IDS=0: one counter a thread, as before)
/// the two VMs on one thread interleave their ids, and those orders differ.
#[test]
fn a_server_on_its_own_thread_plays_as_on_the_clients() {
    use crate::{Engine, Options, RunContext, loopback, mount::ProjectSpec};
    let root = project("threaded");
    for (path, text) in [
        (
            "ServerScriptService/Main.server.luau",
            r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local Ping = Instance.new("RemoteEvent") Ping.Name = "Ping" Ping.Parent = Storage
local Ask = Instance.new("RemoteFunction") Ask.Name = "Ask" Ask.Parent = Storage
Ask.OnServerInvoke = function(_, n) return n * 2, os.clock() > 0 end
Ping.OnServerEvent:Connect(function(player, n) print("server heard", player.Name, n) Ping:FireClient(player, n + 1) end)
local function Order(Label)
	local Keys = {}
	for Index = 1, 16 do Keys[Index] = { Index } end
	local Set = {}
	for _, Key in Keys do Set[Key] = true end
	local Seen = {}
	for Key in pairs(Set) do table.insert(Seen, Key[1]) end
	print(Label, "order", table.concat(Seen, ","))
end
Order("server boot")
local Frame = 0
RunService.Heartbeat:Connect(function()
	Frame += 1
	if Frame == 30 then Order("server frame 30") end
	if Frame % 7 == 0 then
		local Part = Instance.new("Part") Part.Name = "P" .. Frame Part.Position = Vector3.new(Frame, 5, 0) Part:SetAttribute("Frame", Frame) Part.Parent = workspace
	end
	if Frame % 11 == 0 then
		for _, Child in workspace:GetChildren() do if Child:IsA("Part") and Child.Name:sub(1, 1) == "P" then Child.Position += Vector3.new(0, 1, 0) end end
	end
	if Frame == 40 then print("server frame 40", #workspace:GetChildren()) end
end)
"##,
        ),
        (
            "StarterPlayer/StarterPlayerScripts/Main.client.luau",
            r##"
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local function Order(Label)
	local Keys = {}
	for Index = 1, 16 do Keys[Index] = { Index } end
	local Set = {}
	for _, Key in Keys do Set[Key] = true end
	local Seen = {}
	for Key in pairs(Set) do table.insert(Seen, Key[1]) end
	print(Label, "order", table.concat(Seen, ","))
end
Order("client boot")
local Frames = 0
RunService.Heartbeat:Connect(function()
	Frames += 1
	if Frames == 30 then Order("client frame 30") end
end)
local Ping = Storage:WaitForChild("Ping")
local Ask = Storage:WaitForChild("Ask")
Ping.OnClientEvent:Connect(function(n) print("client heard", n) if n < 9 then Ping:FireServer(n + 1) end end)
Ping:FireServer(1)
print("asked", Ask:InvokeServer(21))
workspace.ChildAdded:Connect(function(Child) print("client sees", Child.Name, Child:GetAttribute("Frame")) end)
"##,
        ),
    ] {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let options = Options { mode: "play".into(), run_context: RunContext::Loopback, ..Options::default() };
    let spec = ProjectSpec { roots: vec![root.to_string_lossy().into_owned()], ..ProjectSpec::default() };
    let run = |threaded: bool, own_ids: bool| -> (Vec<String>, Vec<String>) {
        let job = crate::env_track::Job::new([
            ("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2")),
            ("R_ENGINE_LOOPBACK_THREADS", Some("1")),
            ("R_ENGINE_LOOPBACK_OWN_HASH_IDS", (!own_ids).then_some("0")),
        ])
        .unwrap();
        let _here = crate::env_track::enter(Some(job));
        assert!(loopback::threads_wanted(&options, 1));
        let client = if threaded {
            linked(true, &options, &spec)
        } else {
            loopback::start(&Engine::new, &options, &spec, loopback::Spec::default(), &|_, _| {}).unwrap()
        };
        assert_eq!(client.engine.server_threaded(), threaded);
        client.engine.with_server(|lua, server| loopback::boot(lua, server, loopback::Side::Server)).unwrap().unwrap();
        loopback::join(&client.lua, &client.engine).unwrap();
        loopback::boot(&client.lua, &client.engine, loopback::Side::Client).unwrap();
        for _ in 0..60 {
            crate::scheduler::step(&client.lua, &client.engine, Some(1.0 / 60.0)).unwrap();
        }
        let lines = client.engine.state.borrow().output.entries.iter().map(|entry| format!("{} {}: {}", entry.side.unwrap_or("-"), entry.kind, entry.message)).collect();
        let world = {
            let state = client.engine.state.borrow();
            state.dom.descendants(client.engine.world().workspace).into_iter().map(|id| {
                let instance = state.dom.at(id);
                format!("{:?} {:?}", instance.name, instance.props().iter().map(|(name, value)| format!("{name}={value:?}")).collect::<Vec<_>>())
            }).collect()
        };
        (lines, world)
    };
    let one = run(false, true);
    let two = run(true, true);
    assert!(one.0.iter().any(|line| line == "client print: client heard 10"), "{:#?}", one.0);
    assert!(one.0.iter().any(|line| line.starts_with("server print: server frame 40")), "{:#?}", one.0);
    assert_eq!(one.0.iter().filter(|line| line.contains(" order ")).count(), 4, "{:#?}", one.0);
    assert_eq!(one.0, two.0);
    assert_eq!(one.1, two.1);
    // (one counter a thread: the orders the two VMs see depend on whether they share it)
    let orders = |lines: &[String]| lines.iter().filter(|line| line.contains(" order ")).cloned().collect::<Vec<_>>();
    let (shared, apart) = (run(false, false), run(true, false));
    assert_ne!(orders(&shared.0), orders(&apart.0), "{:#?}", shared.0);
}

/// A split pair's join (R_ENGINE_LOOPBACK_CLIENT_LATENCY=2: each side's part apart, replicate.rs join_split) makes the client the
/// same DataModel the one-bridge copy makes: every instance, its class, values (a plan table's shared or not), attributes, tags and
/// flags, and the pairs, over a place with starting children, a player's containers and a tool, scripts, instance values and
/// attributes, tags, and a project's planned models
#[test]
fn a_split_join_copies_as_one_bridge_does() {
    let root = project("split-join");
    let harness = r##"
local Storage = game:GetService("ReplicatedStorage")
local CollectionService = game:GetService("CollectionService")
return {
	Server = function(Context)
		local Folder = Instance.new("Folder")
		Folder.Name = "Things"
		local Part = Instance.new("Part")
		Part.Name = "Block"
		Part.Size = Vector3.new(2, 3, 4)
		Part:SetAttribute("Speed", 12)
		Part:SetAttribute("Label", "fast")
		CollectionService:AddTag(Part, "Moving")
		Part.Parent = Folder
		local Link = Instance.new("ObjectValue")
		Link.Name = "Link"
		Link.Value = Part
		Link.Parent = Folder
		local Module = Instance.new("ModuleScript")
		Module.Name = "Mod"
		Module.Parent = Folder
		Folder.Parent = Storage
		local Tool = Instance.new("Tool")
		Tool.Name = "Sword"
		Tool.Parent = game:GetService("StarterPack")
		workspace.Gravity = 100
		Context.Player:SetAttribute("Coins", 5)
	end,
	Client = function()
		print("@done")
	end,
}
"##;
    let dump = |name: &str, by_copy: bool| {
        let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2"))]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let _forced = crate::loopback::replicate::JoinByCopy::force(by_copy);
        let dir = scratch(name);
        let harness_file = dir.join("SplitJoin.luau");
        std::fs::write(&harness_file, harness).unwrap();
        let words: Vec<String> = ["--harness", &harness_file.to_string_lossy(), "--roots", &root.to_string_lossy(), "--seconds", "0.05", "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
        let (_, emulator) = run::execute(&run::parse(&words, false).unwrap(), &Host::default(), false).unwrap();
        let engine = &emulator.engine;
        let endpoint = engine.loopback().unwrap();
        assert!(endpoint.bridge.split());
        let state = engine.state.borrow();
        let ids = endpoint.bridge.ids.borrow();
        let mut out = Vec::new();
        for id in state.dom.descendants(engine.world().game) {
            let instance = state.dom.at(id);
            let class = &engine.reflection.class(instance.class).name;
            let plan = matches!(instance.props(), crate::dom::Props::Plan(..));
            let props: Vec<String> = instance.props().iter().map(|(name, value)| format!("{name}={value:?}")).collect();
            let (attributes, tags) = if instance.has_cold() {
                let cold = instance.cold();
                (cold.attributes.iter().map(|(name, value)| format!("{name:?}={value:?}")).collect::<Vec<_>>(), cold.tags.iter().map(|tag| format!("{tag:?}")).collect::<Vec<_>>())
            } else {
                (Vec::new(), Vec::new())
            };
            out.push(format!("{id:?} {class} {:?} plan={plan} flags={} props={props:?} attrs={attributes:?} tags={tags:?} server={:?}", instance.name, instance.flags, ids.to_server.get(id)));
        }
        drop(ids);
        drop(state);
        out
    };
    let split = dump("split-join-a", false);
    let copied = dump("split-join-b", true);
    assert!(split.iter().any(|line| line.contains("\"Block\"")), "{split:#?}");
    assert_eq!(split.len(), copied.len(), "{split:#?}\n{copied:#?}");
    for (a, b) in split.iter().zip(&copied) {
        assert_eq!(a, b);
    }
}

/// A server's Kick in a pair that steps ahead (R_ENGINE_LOOPBACK_CLIENT_LATENCY=2): the connection closes in the same server frame as
/// at one frame each way, and the client learns it at that frame's end boundary. It hears the same last message, its content intact
/// (the server's frame number it carried), one frame later than at one frame each way, as all it hears from the server; what it
/// sent in the closing frame never reaches the server, and it steps on alone. The same every run.
#[test]
fn a_kick_reaches_a_client_stepping_ahead_at_the_next_boundary() {
    let harness = r##"
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
return {
	Server = function(Context)
		local Player = Context.Player
		local Tick = Instance.new("RemoteEvent")
		Tick.Name = "Tick"
		Tick.Parent = Storage
		local Back = Instance.new("RemoteEvent")
		Back.Name = "Back"
		Back.Parent = Storage
		local Heard = 0
		Back.OnServerEvent:Connect(function(_, Frame) Heard = Frame end)
		task.wait(0.2)
		local Frame = 0
		RunService.Heartbeat:Connect(function()
			Frame += 1
			if Player.Parent == Players then Tick:FireClient(Player, "tick-" .. Frame) end
		end)
		task.wait()
		Frame = 0
		Player:Kick("bye")
		while Player.Parent ~= nil do task.wait() end
		print("left", Frame, "heard", Heard)
	end,
	Client = function(Context)
		local Tick = Storage:WaitForChild("Tick")
		local Back = Storage:WaitForChild("Back")
		local Frame, Last, At = 0, nil, 0
		Tick.OnClientEvent:Connect(function(Message) Last, At = Message, Frame end)
		RunService.Heartbeat:Connect(function()
			Frame += 1
			Back:FireServer(Frame)
		end)
		task.wait(1.6)
		print("last", Last, "at", At, "stepping", Frame > At + 10)
		print("@done")
	end,
}
"##;
    let run = |name: &str, ahead: bool| {
        let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", ahead.then_some("2"))]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        // (the two modes compared with the server's frame first, as outside Studio: a pair that steps ahead keeps it first)
        let lines = lines(&run_pair(name, harness, None, &["--studio", "false"]));
        let field = |prefix: &str| lines.iter().find_map(|line| line.strip_prefix(prefix)).map(str::to_string).unwrap_or_else(|| panic!("{prefix}: {lines:?}"));
        (field("server print: left "), field("client print: last "))
    };
    let (left_one, last_one) = run("kick-l1", false);
    let (left_ahead, last_ahead) = run("kick-l2", true);
    assert_eq!(run("kick-l2-again", true), (left_ahead.clone(), last_ahead.clone()));
    // (the server's side: the same leave, and at one frame each way, the client frame the server heard last)
    let words = |text: &str| text.split(' ').map(str::to_string).collect::<Vec<_>>();
    let (one, ahead) = (words(&left_one), words(&left_ahead));
    assert_eq!((one[0].as_str(), ahead[0].as_str()), ("62", "62"), "{left_one} / {left_ahead}");
    // (the client's: the same last message, one client frame later; it steps on)
    let (one, ahead) = (words(&last_one), words(&last_ahead));
    assert_eq!(one[0], ahead[0], "{last_one} / {last_ahead}");
    assert!(one[0].starts_with("tick-"), "{last_one}");
    let at = |words: &[String]| words[2].parse::<u32>().unwrap();
    assert_eq!(at(&ahead), at(&one) + 1, "{last_one} / {last_ahead}");
    assert_eq!((one[4].as_str(), ahead[4].as_str()), ("true", "true"), "{last_one} / {last_ahead}");
    // (what the client sent reached the server up to the frame before the one the cut-off reached it in, a round trip a frame
    // longer: the server heard a client frame no later than at one frame each way)
    let heard = |text: &str| words(text)[2].parse::<u32>().unwrap();
    assert!(heard(&left_ahead) <= heard(&left_one), "{left_one} / {left_ahead}");
}

/// A client's Kick of its own player (services.luau, loopback/mod.rs kicked_itself), as measured in real sessions
/// (tools/parity/probes/loopback/own_kick.luau, client_kick.luau): the call returns nothing, a second one too, and a message that is
/// no string only warns; what the client sent in the call's frame never reaches the server, what it sent the frame before does;
/// it hears nothing more and its calls never return, while its scripts, its output and its view of Players go on; its
/// ClientReplicator is destroyed the next frame; the server's PlayerRemoving fires three frames after the one that took its last
/// event, and the InvokeClient waiting on it raises there, before the deferred handlers. Kick used to report itself missing on a client and do nothing.
#[test]
fn a_client_that_kicks_itself_is_cut_off_and_steps_on() {
    for extra in [&["--seconds", "4"][..], &["--seconds", "4", "--latency", "3"][..]] {
        let summary = run_pair(
            "own-kick",
            r##"
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
return {
	Server = function(Context)
		local Player = Context.Player
		local Talk = Instance.new("RemoteEvent")
		Talk.Name = "Talk"
		local Call = Instance.new("RemoteFunction")
		Call.Name = "Call"
		local Value = Instance.new("IntValue")
		Value.Name = "Value"
		local Body = Instance.new("Model")
		Body.Name = "Body"
		Body.Parent = workspace
		Player.Character = Body
		local Frame, Last, LastFrame, Invoked = 0, 0, 0, 0
		Talk.OnServerEvent:Connect(function(_, Label, N)
			if Label == "stream" then Last, LastFrame = N, Frame else print("server heard", Label) end
		end)
		Call.OnServerInvoke = function(_, Label)
			Invoked += 1
			task.wait(0.2)
			return Label
		end
		Players.PlayerRemoving:Connect(function(Who)
			print("removing", Who == Player, "frames", Frame - LastFrame, "last", Last, "invoked", Invoked, "character", Player.Character)
		end)
		Call.Parent = Storage
		Value.Parent = Storage
		Talk.Parent = Storage
		task.spawn(function()
			task.wait(0.2)
			local Ok, Error = pcall(Call.InvokeClient, Call, Player)
			print("InvokeClient", Ok, Error, "frames", Frame - LastFrame)
		end)
		RunService.Heartbeat:Connect(function()
			Frame += 1
			Value.Value = Frame
			Talk:FireAllClients(Frame)
		end)
	end,
	Client = function(Context)
		local Me = Players.LocalPlayer
		local Talk, Call, Value = Storage:WaitForChild("Talk"), Storage:WaitForChild("Call"), Storage:WaitForChild("Value")
		local Network = game:GetService("NetworkClient")
		local Events, Heard, Sent, Kicked, Returned = {}, 0, 0, false, 0
		Call.OnClientInvoke = function() task.wait(60) end
		Network.ClientReplicator.Destroying:Connect(function() table.insert(Events, "Destroying") end)
		Network.ChildRemoved:Connect(function(Child) table.insert(Events, "ChildRemoved " .. Child.ClassName) end)
		Network.ClientReplicator.AncestryChanged:Connect(function(_, Parent) table.insert(Events, "AncestryChanged " .. tostring(Parent)) end)
		Players.PlayerRemoving:Connect(function() table.insert(Events, "PlayerRemoving") end)
		Me.AncestryChanged:Connect(function() table.insert(Events, "left Players") end)
		Talk.OnClientEvent:Connect(function() Heard += 1 end)
		RunService.PreSimulation:Connect(function()
			if not Kicked then Sent += 1 Talk:FireServer("stream", Sent) end
		end)
		task.wait(0.3)
		task.spawn(function() Call:InvokeServer("before") Returned += 1 end)
		task.wait(0.1)
		Talk:FireServer("same frame, before")
		local First = table.pack(Me:Kick("bye"))
		Kicked = true
		local HeardThen, ValueThen = Heard, Value.Value
		Talk:FireServer("same frame, after")
		local Second, Third = table.pack(pcall(Me.Kick, Me)), table.pack(pcall(Me.Kick, Me, {}))
		print("returned", First.n, Second.n, Second[1], Third.n, Third[1])
		print("same frame", #Events, #Network:GetChildren())
		task.spawn(function() Call:InvokeServer("after") Returned += 1 end)
		task.wait()
		print("next frame", table.concat(Events, ", "), #Network:GetChildren())
		Talk:FireServer("later")
		local Frames = 0
		RunService.Heartbeat:Connect(function() Frames += 1 end)
		task.wait(2)
		print("later", Me.Parent, #Players:GetPlayers(), Me.Character, #Events, Heard - HeardThen, Value.Value - ValueThen, Returned, Frames > 100)
		print("sent", Sent)
		print("@done")
	end,
}
"##,
            None,
            extra,
        );
        let lines = lines(&summary);
        let sent: u32 = lines.iter().find_map(|line| line.strip_prefix("client print: sent ")).unwrap_or_else(|| panic!("{lines:?}")).parse().unwrap();
        // (the call's frame had sent its own event before the call: that one is lost)
        for wanted in [
            "client print: returned 0 1 true 1 true",
            "client print: same frame 0 1",
            "client print: next frame Destroying, ChildRemoved ClientReplicator, AncestryChanged nil 0",
            "client print: later Players 1 Body 3 0 0 0 true",
            &format!("server print: removing true frames 3 last {} invoked 1 character nil", sent - 1),
            "server print: InvokeClient false Player Player disconnected during remote call to ReplicatedStorage.Call frames 3",
        ] {
            assert!(has(&lines, wanted), "{wanted} {extra:?}: {lines:#?}");
        }
        assert!(!lines.iter().any(|line| line.contains("server heard") || line.contains("Player.Kick")), "{lines:#?}");
        let at = |start: &str| lines.iter().position(|line| line.starts_with(start));
        assert!(at("server print: InvokeClient") < at("server print: removing"), "{lines:#?}");
        assert_eq!(lines.iter().filter(|line| line.contains("argument #1 expects a string, but table was passed")).count(), 1, "{lines:#?}");
    }
}

/// Run twice, a session whose client kicks itself prints the same lines
#[test]
fn a_client_kicking_itself_is_the_same_every_run() {
    let run = || {
        lines(&run_pair(
            "own-kick-twice",
            r##"
return {
	Server = function(Context)
		local Frame = 0
		game:GetService("RunService").Heartbeat:Connect(function() Frame += 1 end)
		game:GetService("Players").PlayerRemoving:Connect(function() print("removing", Frame, os.clock(), time()) end)
	end,
	Client = function(Context)
		task.wait(0.2)
		game:GetService("Players").LocalPlayer:Kick()
		task.wait(0.5)
		print("on", os.clock(), time())
		print("@done")
	end,
}
"##,
            None,
            &[],
        ))
    };
    let first = run();
    assert!(first.iter().any(|line| line.starts_with("server print: removing")), "{first:?}");
    assert_eq!(first, run());
}

/// A lone client's copy coming back from ServerStorage takes the server's values before it enters (each changed one's Changed
/// before its AncestryChanged) and the server's attributes in place of its own, with no AttributeChanged (measured in
/// 0.747 sessions of two clients, tools/parity/probes/loopback/clients_private.luau)
#[test]
fn a_copy_coming_back_takes_the_servers_state_before_it_enters() {
    let summary = run_pair(
        "reentry",
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function(Context)
		local Item = Instance.new("StringValue")
		Item.Name = "Item"
		Item.Value = "start"
		Item:SetAttribute("Step", 0)
		Item.Parent = Storage
		task.wait(0.2)
		Item.Parent = game:GetService("ServerStorage")
		task.wait(0.1)
		Item.Value = "written"
		Item:SetAttribute("Step", 1)
		task.wait(0.1)
		Item.Parent = Storage
	end,
	Client = function(Context)
		local Item = Storage:WaitForChild("Item")
		Item:SetAttribute("Mine", true)
		task.wait()
		local Log = {}
		Item.Changed:Connect(function(Value)
			table.insert(Log, "value " .. tostring(Value))
		end)
		Item.AncestryChanged:Connect(function(_, Parent)
			table.insert(Log, "ancestry " .. tostring(Parent and Parent.Name))
		end)
		Item.AttributeChanged:Connect(function(Name)
			table.insert(Log, "attribute " .. Name)
		end)
		task.wait(0.6)
		print("back", Item.Parent == Storage, Item.Value, Item:GetAttribute("Step"), Item:GetAttribute("Mine"), table.concat(Log, ","))
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "client print: back true written 1 nil ancestry nil,value written,ancestry ReplicatedStorage"), "{lines:?}");
}

#[test]
fn a_copy_coming_back_refreshes_when_it_ends_the_frame_in_the_containers() {
    let summary = run_pair(
        "return-at-flush",
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function()
		local Away = game:GetService("ServerStorage")
		local World = Instance.new("WorldModel")
		local Score = Instance.new("IntValue")
		World.Name = "Board"
		Score.Name = "Score"
		Score.Parent = World
		World:SetAttribute("Round", 1)
		World.Parent = Storage
		task.wait(0.2)
		World.Parent = Away
		task.wait(0.2)
		World.Parent = Storage
		World.Parent = Away
		World:SetAttribute("Round", 2)
		World:RegisterCollisionGroup("Tiles")
		Score.Value = 5
		Instance.new("Folder").Parent = World
		Instance.new("Camera").Parent = World
		task.wait(0.4)
		World.Parent = Storage
		Score.Value = 6
	end,
	Client = function()
		local World = Storage:WaitForChild("Board")
		local Score = World:WaitForChild("Score")
		local Moves = {}
		World.AncestryChanged:Connect(function(_, Parent)
			table.insert(Moves, Parent and Parent.Name or "nil")
		end)
		local function Report()
			print(table.concat(Moves, ","), World:GetAttribute("Round"), World:IsCollisionGroupRegistered("Tiles"),
				Score.Parent == World, Score.Value, World:FindFirstChild("Folder") ~= nil, World:FindFirstChild("Camera") == nil)
		end
		task.wait(0.6)
		Report()
		task.wait(0.4)
		Report()
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "client print: nil,ReplicatedStorage,nil 1 false true 0 false true"), "{lines:?}");
    assert!(has(&lines, "client print: nil,ReplicatedStorage,nil,ReplicatedStorage 2 true true 6 true true"), "{lines:?}");
}

/// A property naming an instance that comes into the containers later in the same frame arrives after it (replicate.rs `late`), so
/// the client finds what it names: a Character set to a model before the model's parent, an ObjectValue set to a new Folder before
/// the Folder's (before, both read nil on the client)
#[test]
fn a_write_naming_an_instance_the_frame_brings_in_arrives_after_it() {
    let summary = run_pair(
        "named",
        r##"
local Players = game:GetService("Players")
return {
	Server = function(Context)
		local Player = Context.Player
		local Ref = Instance.new("ObjectValue")
		Ref.Name = "Ref"
		Ref.Parent = workspace
		game:GetService("Players").PlayerAdded:Wait()
		task.wait()
		local Body = Instance.new("Model")
		Body.Name = "Body"
		Player.Character = Body
		Body.Parent = workspace
		local Folder = Instance.new("Folder")
		Folder.Name = "Named"
		Ref.Value = Folder
		Folder.Parent = workspace
	end,
	Client = function(Context)
		local Me = Players.LocalPlayer
		task.wait(0.3)
		print("client", Me.Character and Me.Character.Name, Me.Character and Me.Character.Parent, workspace.Ref.Value and workspace.Ref.Value.Name)
		print("@done")
	end,
}
"##,
        None,
        &["--player", "Tester"],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "client print: client Body Workspace Named"), "{lines:?}");
}

/// What a server's engine takes out of the tree reaches the client even when no script holds it (replicate.rs: kept until the
/// frame's flush): a character the server loads is the client's Character and the spawn's old Backpack leaves the client's
/// player (before, the client kept two Backpacks)
#[test]
fn a_loaded_characters_spawn_reaches_the_client() {
    let summary = run_pair(
        "loaded",
        r##"
local Players = game:GetService("Players")
return {
	Server = function(Context)
		local Player = Context.Player
		Player.CanLoadCharacterAppearance = false
		local Ref = Instance.new("ObjectValue")
		Ref.Name = "Ref"
		Ref.Parent = workspace
		game:GetService("Players").PlayerAdded:Wait()
		task.wait()
		Player:LoadCharacter()
		local Folder = Instance.new("Folder")
		Folder.Name = "Named"
		Ref.Value = Folder
		Folder.Parent = workspace
	end,
	Client = function(Context)
		local Me = Players.LocalPlayer
		task.wait(0.3)
		local Packs = 0
		for _, X in Me:GetChildren() do
			if X:IsA("Backpack") then
				Packs += 1
			end
		end
		print("client", Me.Character and Me.Character.Name, Me.Character and Me.Character.Parent, Packs, workspace.Ref.Value and workspace.Ref.Value.Name)
		print("@done")
	end,
}
"##,
        None,
        &["--player", "Tester"],
    );
    let lines = lines(&summary);
    assert!(has(&lines, "client print: client Tester Workspace 1 Named"), "{lines:?}");
}

/// Each side resolves styles itself: the client styles what the server's join and later changes bring (a token, a sheet that left
/// the replicated containers and came back with another token, a tag), and no styled value crosses the wire
#[test]
fn the_client_restyles_what_replication_brings() {
    let summary = run_pair(
        "styles",
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function(Context)
		local Sheet = Instance.new("StyleSheet")
		Sheet.Name = "Sheet"
		Sheet:SetAttribute("Tok", 0.25)
		local Rule = Instance.new("StyleRule")
		Rule.Selector = ".Tagged"
		Rule:SetProperty("BackgroundTransparency", "$Tok")
		Rule.Parent = Sheet
		Sheet.Parent = Storage
		local Gui = Instance.new("ScreenGui")
		Gui.Name = "Gui"
		Gui.ResetOnSpawn = false
		local F = Instance.new("Frame")
		F.Name = "F"
		F:AddTag("Tagged")
		F.Parent = Gui
		local Link = Instance.new("StyleLink")
		Link.StyleSheet = Sheet
		Link.Parent = Gui
		Gui.Parent = workspace
		task.wait(0.4)
		Sheet.Parent = game:GetService("ServerStorage")
		task.wait(0.1)
		Sheet:SetAttribute("Tok", 0.75)
		Sheet.Parent = Storage
		task.wait(0.4)
		F:RemoveTag("Tagged")
	end,
	Client = function(Context)
		local Gui = workspace:WaitForChild("Gui")
		task.wait(0.2)
		print("joined", Gui.F:GetStyled("BackgroundTransparency"), Gui.F.BackgroundTransparency)
		task.wait(0.5)
		print("token", Gui.F:GetStyled("BackgroundTransparency"))
		task.wait(0.5)
		print("untagged", Gui.F:GetStyled("BackgroundTransparency"))
		print("@done")
	end,
}
"##,
        None,
        &["--player", "Tester"],
    );
    let lines = lines(&summary);
    for wanted in ["client print: joined 0.25 0", "client print: token 0.75", "client print: untagged 0"] {
        assert!(has(&lines, wanted), "{wanted}: {lines:#?}");
    }
}

/// The Studio-only and bundle cases above in a pair that steps ahead (R_ENGINE_LOOPBACK_CLIENT_LATENCY=2): each side pairs the
/// other's Studio-only instances at its receive point, and the server's imports reach the client's copies as messages
#[test]
fn a_pair_stepping_ahead_pairs_studio_instances_and_takes_bundle_imports() {
    let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2"))]).unwrap();
    let _here = crate::env_track::enter(Some(job));
    studio_only_instances_stay_lazy_and_pair_as_they_are_named();
    a_places_studio_only_instances_arrive_with_the_load();
    #[cfg(feature = "bundles")]
    ahead_bundles();
}

#[cfg(feature = "bundles")]
fn ahead_bundles() {
    bundles_stay_lazy_and_the_server_imports_what_either_side_looks_at();
    a_bundle_waiting_in_a_world_is_imported_at_the_join();
    a_bundles_import_fires_no_tag_signal();
    a_script_child_in_a_bundle_folder_arrives_as_a_change_after_the_bundles_members();
    a_bundle_imported_before_its_tree_reaches_the_client_arrives_with_it();
    a_bundle_entering_a_world_after_the_join_is_imported_on_either_side();
    collection_service_finds_the_tags_waiting_bundles_hold();
}

/// What a place saves of a solid (a UnionOperation, an IntersectOperation) reaches the recording of a loopback client: the mesh in
/// the file under each name Studio gives it, or the asset that holds it, with the size it was made at, from .rbxl and .rbxlx alike.
/// The client's copies held none of it, so r-object drew no saved solid of a played place. The mesh is a shared string, so a file of
/// many copies holds it once; what Studio edits a solid from stays out. A clone a client makes and a solid the server makes carry
/// theirs too. Other classes' copies take nothing of the kind: a MeshPart's collision data stays out of the recording.
#[test]
fn a_places_solids_reach_the_clients_recording_with_their_meshes() {
    use rbx_dom_weak::types::{BinaryString, ContentId, NetAssetRef, SharedString, Variant, Vector3};
    use rbx_dom_weak::{InstanceBuilder, WeakDom, ustr};
    let dir = scratch("place-solids");
    let harness = dir.join("Solids.luau");
    std::fs::write(
        &harness,
        r##"
return {
	Server = function()
		local A, B = Instance.new("Part"), Instance.new("Part")
		A.Size, B.Size = Vector3.one * 4, Vector3.one * 4
		B.Position = Vector3.new(2, 0, 0)
		A.Parent, B.Parent = workspace, workspace
		for Name, Method in { Added = "UnionAsync", Cut = "SubtractAsync", Common = "IntersectAsync" } do
			local Made = A[Method](A, { B })
			Made.Name = Name
			Made.Parent = workspace
		end
	end,
	Client = function()
		local Clone = workspace:WaitForChild("Inline"):Clone()
		Clone.Name = "Cloned"
		Clone.Parent = workspace
		workspace:WaitForChild("Common")
		print("made")
	end,
}
"##,
    )
    .unwrap();
    let mesh: Vec<u8> = (0..4096u32).map(|n| (n * 7 % 251) as u8).collect();
    let size = Vector3::new(6.0, 4.0, 2.0);
    let solid = |class: &str, name: &str| InstanceBuilder::new(class).with_name(name).with_property("Anchored", true).with_property("Size", size).with_property("InitialSize", size);
    let shared = |bytes: &[u8]| SharedString::new(bytes.to_vec());
    let world = |xml: bool| {
        let mut workspace = InstanceBuilder::new("Workspace")
            .with_child(solid("UnionOperation", "Inline").with_property("MeshData", BinaryString::from(mesh.clone())).with_property("ChildData", BinaryString::from(b"sources".to_vec())))
            .with_child(solid("IntersectOperation", "Newer").with_property("MeshData2", shared(&mesh)).with_property("ChildData2", shared(b"sources")))
            .with_child(solid("UnionOperation", "Published").with_property("AssetId", ContentId::from("rbxassetid://123456789")))
            .with_child(InstanceBuilder::new("MeshPart").with_name("Mesh").with_property("PhysicalConfigData", shared(b"CSGPHS")));
        if !xml {
            // (rbx-xml knows no such property)
            workspace = workspace.with_child(solid("UnionOperation", "Unpublished").with_property("SolidMeshHolder", NetAssetRef::new(mesh.clone())));
        }
        for copy in 0..200 {
            workspace = workspace.with_child(solid("UnionOperation", &format!("Copy{copy}")).with_property("MeshData", BinaryString::from(mesh.clone())));
        }
        WeakDom::new(InstanceBuilder::new("DataModel").with_child(workspace))
    };
    for (xml, ahead) in [(false, false), (true, false), (false, true)] {
        let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", ahead.then_some("2"))]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let case = format!("xml {xml}, ahead {ahead}");
        let dom = world(xml);
        let place = dir.join(if xml { "solids.rbxlx" } else { "solids.rbxl" });
        let file = std::fs::File::create(&place).unwrap();
        if xml {
            rbx_xml::to_writer_default(file, &dom, dom.root().children()).unwrap();
        } else {
            rbx_binary::to_writer(file, &dom, dom.root().children()).unwrap();
        }
        let out = dir.join(format!("out-{xml}-{ahead}"));
        let words: Vec<String> =
            ["--harness", &harness.to_string_lossy(), "--snapshot", &place.to_string_lossy(), "--seconds", "0.5", "--run-context", "loopback", "--out", &out.to_string_lossy()].iter().map(|s| s.to_string()).collect();
        let summary = run::record(&run::parse(&words, true).unwrap(), &Host::default()).unwrap();
        assert_eq!(summary["status"], "ok", "{summary}");
        let scene = rbx_binary::from_reader(std::fs::read(out.join("scene.rbxm")).unwrap().as_slice()).unwrap();
        let found = |name: &str| scene.descendants().find(|instance| instance.name == name).unwrap_or_else(|| panic!("{case}: no {name}"));
        let value = |name: &str, property: &str| found(name).properties.get(&ustr(property)).cloned();
        for name in ["Inline", "Newer", "Cloned", "Copy0", "Copy199"] {
            assert_eq!(value(name, "MeshData2"), Some(Variant::SharedString(shared(&mesh))), "{case}: {name}");
            assert_eq!(value(name, "InitialSize"), Some(Variant::Vector3(size)), "{case}: {name}");
            for sources in ["ChildData", "ChildData2"] {
                assert!(!matches!(value(name, sources), Some(Variant::BinaryString(ref held)) if !AsRef::<[u8]>::as_ref(held).is_empty()), "{case}: {name} {sources}");
                assert!(!matches!(value(name, sources), Some(Variant::SharedString(ref held)) if !held.data().is_empty()), "{case}: {name} {sources}");
            }
        }
        assert_eq!(found("Newer").class.as_str(), "IntersectOperation");
        // (rbx-dom files AssetId under its newer name)
        assert!(matches!(value("Published", "Content"), Some(Variant::Content(ref content)) if content.as_uri() == Some("rbxassetid://123456789")), "{case}: {:?}", found("Published").properties);
        if !xml {
            assert!(matches!(value("Unpublished", "SolidMeshHolder"), Some(Variant::NetAssetRef(ref held)) if held.data() == mesh), "{case}: {:?}", value("Unpublished", "SolidMeshHolder"));
        }
        for name in ["Added", "Cut", "Common"] {
            let Some(Variant::SharedString(held)) = value(name, "REngineMesh") else { panic!("{case}: {name} has no mesh") };
            assert!(crate::world::csg::mesh_of(held.data()).is_some_and(|triangles| !triangles.is_empty()), "{case}: {name}");
        }
        assert!(!matches!(value("Mesh", "PhysicalConfigData"), Some(Variant::SharedString(ref held)) if !held.data().is_empty()), "{case}: a MeshPart's collision data stays out");
    }
}

/// The maps a place saves of a MaterialVariant reach the recording of a loopback client, which draws the variant's parts by them:
/// under the names rbx-dom gives them (ColorMapContent for an older file's ColorMap), from .rbxl and .rbxlx alike, and a clone's the
/// server makes later. The client's copies held none, so a played place's parts drew in their plain colour. What a script may write
/// of the variant arrives as before, and what else its file gives it that the engine does not model stays on the server
/// (SerializedOverrides, which rbx-dom's database marks NotReplicated).
#[test]
fn a_places_material_variants_reach_the_clients_recording_with_their_maps() {
    use rbx_dom_weak::types::{BinaryString, Content, Enum, Variant};
    use rbx_dom_weak::{InstanceBuilder, WeakDom, ustr};
    let dir = scratch("place-variants");
    let harness = dir.join("Variants.luau");
    std::fs::write(
        &harness,
        r##"
return {
	Server = function()
		task.wait(0.1)
		local Service = game:GetService("MaterialService")
		local Clone = Service.Bricks:Clone()
		Clone.Name = "Later"
		Clone.StudsPerTile = 3
		Clone.Parent = Service
	end,
}
"##,
    )
    .unwrap();
    const MAPS: [(&str, &str); 5] = [
        ("ColorMapContent", "rbxassetid://101"), ("NormalMapContent", "rbxassetid://102"),
        ("RoughnessMapContent", "rbxassetid://103"), ("MetalnessMapContent", "rbxassetid://104"),
        ("EmissiveMaskContent", "rbxassetid://105"),
    ];
    for file in ["variants.rbxl", "variants.rbxlx", "older.rbxlx"] {
        let variant = InstanceBuilder::new("MaterialVariant")
            .with_name("Bricks")
            .with_property("BaseMaterial", Enum::from_u32(256))
            .with_property("StudsPerTile", 7.0f32)
            .with_property("SerializedOverrides", BinaryString::from(b"overrides".to_vec()))
            .with_properties(MAPS.map(|(name, uri)| (name, Content::from_uri(uri))));
        let service = InstanceBuilder::new("MaterialService").with_property("Use2022MaterialsXml", true).with_child(variant);
        let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(service));
        let place = dir.join(file);
        let mut bytes = Vec::new();
        if file.ends_with(".rbxlx") {
            rbx_xml::to_writer_default(&mut bytes, &dom, dom.root().children()).unwrap();
        } else {
            rbx_binary::to_writer(&mut bytes, &dom, dom.root().children()).unwrap();
        }
        if file.starts_with("older") {
            // (a place saved before the Content properties holds the maps as strings, ColorMap and the rest)
            let text = String::from_utf8(bytes).unwrap().replace("MapContent\"", "Map\"").replace("uri>", "url>");
            assert!(text.contains("name=\"ColorMap\""), "{text}");
            bytes = text.into_bytes();
        }
        std::fs::write(&place, bytes).unwrap();
        let out = dir.join(format!("out-{file}"));
        let words: Vec<String> =
            ["--harness", &harness.to_string_lossy(), "--snapshot", &place.to_string_lossy(), "--seconds", "0.5", "--run-context", "loopback", "--out", &out.to_string_lossy()].iter().map(|s| s.to_string()).collect();
        let summary = run::record(&run::parse(&words, true).unwrap(), &Host::default()).unwrap();
        assert_eq!(summary["status"], "ok", "{summary}");
        let scene = rbx_binary::from_reader(std::fs::read(out.join("scene.rbxm")).unwrap().as_slice()).unwrap();
        for (name, studs) in [("Bricks", 7.0f32), ("Later", 3.0)] {
            let held = scene.descendants().find(|instance| instance.class == "MaterialVariant" && instance.name == name).unwrap_or_else(|| panic!("{file}: no {name}"));
            for (map, uri) in MAPS {
                assert!(matches!(held.properties.get(&ustr(map)), Some(Variant::Content(content)) if content.as_uri() == Some(uri)), "{file}: {name}'s {map}: {:?}", held.properties);
            }
            assert_eq!(held.properties.get(&ustr("StudsPerTile")), Some(&Variant::Float32(studs)), "{file}: {name}");
            assert_eq!(held.properties.get(&ustr("SerializedOverrides")), None, "{file}: {name}");
        }
    }
}

/// VARIANT_MAPS is every image property of a MaterialVariant in data/reflection-security.json, in its order
#[test]
fn a_material_variants_maps_are_what_the_security_data_lists() {
    let security: serde_json::Value = serde_json::from_slice(crate::data::REFLECTION_SECURITY).unwrap();
    let variant = security["extend"].as_array().unwrap().iter().find(|class| class["name"] == "MaterialVariant").unwrap();
    let images: Vec<_> = variant["properties"].as_array().unwrap().iter().filter(|property| property["content"] == "Image").map(|property| property["name"].as_str().unwrap()).collect();
    assert_eq!(images, crate::loopback::replicate::in_services::VARIANT_MAPS);
}

/// The solids of a server on a thread of its own reach its client's recording with their meshes: those the place has at the join,
/// and one that arrives later
#[test]
fn a_recorder_hands_on_the_solids_of_a_server_on_its_own_thread() {
    use crate::{Options, RunContext, mount::ProjectSpec, record::{Recorder, StreamOptions}};
    use rbx_dom_weak::{InstanceBuilder, WeakDom, types::{SharedString, Variant, Vector3}};
    let dir = scratch("threaded-solids");
    let harness = dir.join("Solids.luau");
    let source = r##"
return {
	Server = function()
		task.wait(0.1)
		local A, B = Instance.new("Part"), Instance.new("Part")
		local Made = A:UnionAsync({ B })
		Made.Name = "Later"
		Made.Parent = workspace
	end,
}
"##;
    std::fs::write(&harness, source).unwrap();
    let size = Vector3::new(1.0, 2.0, 3.0);
    let saved = InstanceBuilder::new("UnionOperation").with_name("Saved").with_property("Size", size).with_property("MeshData2", SharedString::new(b"a saved mesh".to_vec()));
    let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Workspace").with_child(saved)));
    let place = dir.join("solids.rbxl");
    rbx_binary::to_writer(std::fs::File::create(&place).unwrap(), &dom, dom.root().children()).unwrap();
    let spec = ProjectSpec { snapshots: vec![place.to_string_lossy().into_owned()], ..ProjectSpec::default() };
    let options = Options { mode: "play".into(), run_context: RunContext::Loopback, ..Options::default() };
    let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2")), ("R_ENGINE_LOOPBACK_THREADS", Some("1"))]).unwrap();
    let _here = crate::env_track::enter(Some(job));
    let client = linked(true, &options, &spec);
    assert!(client.engine.server_threaded());
    run::begin_server(&client.lua, &client.engine, Some(&harness), 1.0 / 60.0, 600).unwrap();
    let recorder = Recorder::install(&client.engine, 60.0);
    recorder.stream_with(StreamOptions { skip_screen_gui: false });
    let mut meshes: std::collections::BTreeMap<String, Vec<u8>> = Default::default();
    for frame in 0..30u32 {
        if frame > 0 {
            crate::scheduler::step(&client.lua, &client.engine, Some(1.0 / 60.0)).unwrap();
        }
        recorder.sample(&client.engine, frame);
        for instance in recorder.take_typed().expect("a typed take").instances {
            for (property, value) in instance.properties {
                if let Variant::SharedString(bytes) = value
                    && matches!(property.as_str(), "MeshData2" | "REngineMesh")
                {
                    meshes.insert(instance.name.clone(), bytes.data().to_vec());
                }
            }
        }
    }
    assert_eq!(meshes.get("Saved").map(Vec::as_slice), Some(b"a saved mesh".as_slice()));
    assert!(meshes.get("Later").is_some_and(|mesh| mesh.starts_with(b"RENGMESH")), "{:?}", meshes.keys());
}

/// The cells a place saved on the server and its client, which loads no file of its own: there after the join, and gone from both
/// once the server clears them.
#[test]
fn a_places_saved_terrain_reaches_its_client_and_is_cleared_there() {
    use crate::{Emulator, Engine, Options, RunContext, loopback, mount::ProjectSpec};
    use rbx_dom_weak::{InstanceBuilder, WeakDom, types::BinaryString};
    let dir = scratch("saved-terrain");
    let harness = dir.join("Terrain.luau");
    let source = r##"
return {
	Server = function()
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.2)
		workspace.Terrain:Clear()
	end,
	Client = function() end,
}
"##;
    std::fs::write(&harness, source).unwrap();
    // (one block at the origin, all of it Grass)
    let cells = [vec![1, 5], vec![0; 12], [2 | 128, 255].repeat(128)].concat();
    let terrain = InstanceBuilder::new("Terrain").with_name("Terrain").with_property("SmoothGrid", BinaryString::from(cells));
    let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Workspace").with_child(terrain)));
    let place = dir.join("terrain.rbxl");
    rbx_binary::to_writer(std::fs::File::create(&place).unwrap(), &dom, dom.root().children()).unwrap();
    let spec = ProjectSpec { snapshots: vec![place.to_string_lossy().replace('\\', "/")], ..ProjectSpec::default() };
    let options = Options { mode: "play".into(), run_context: RunContext::Loopback, ..Options::default() };
    let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2"))]).unwrap();
    let _here = crate::env_track::enter(Some(job));
    let engine = Engine::new(loopback::side_options(&options, loopback::Side::Client)).unwrap();
    loopback::ready_client(&engine);
    let server = loopback::start_server(&Engine::new, &options, &spec, &|_| {}).unwrap();
    let client = Emulator::start(engine, &ProjectSpec::default()).unwrap();
    loopback::link(server, &client.lua, &client.engine, loopback::Spec::default()).unwrap();
    run::begin_server(&client.lua, &client.engine, Some(&harness), 1.0 / 60.0, 600).unwrap();
    let filled = || {
        let server = client.engine.with_server(|_, server| server.state.borrow().terrain.count()).unwrap();
        (server, client.engine.state.borrow().terrain.count())
    };
    assert_eq!(filled(), (32 * 32 * 32, 32 * 32 * 32));
    for _ in 0..60 {
        crate::scheduler::step(&client.lua, &client.engine, Some(1.0 / 60.0)).unwrap();
    }
    assert_eq!(filled(), (0, 0));
}

/// The server's Terrain on its client, with both on one thread and with the server on its own (a split pair's join, its messages in
/// their Send form): the cells filled before the join are there at its first frame, those filled, edited and cleared while it plays
/// follow, and after every step the client's cells are the server's of at most a few frames before. A server that never touches the
/// Terrain logs nothing for it.
#[test]
fn the_servers_terrain_reaches_its_client() {
    use crate::{Options, RunContext, mount::ProjectSpec};
    let dir = scratch("terrain");
    let harness = dir.join("Terrain.luau");
    let source = r##"
return {
	Server = function()
		local Terrain = workspace.Terrain
		Terrain:FillBlock(CFrame.new(0, 0, 0), Vector3.new(200, 16, 200), Enum.Material.Grass)
		Terrain:SetMaterialSlot(30, Enum.Material.Brick, "", Color3.fromRGB(10, 20, 30))
		game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.1)
		Terrain:FillBall(Vector3.new(40, 8, 40), 20, Enum.Material.Air)
		task.wait(0.1)
		Terrain:FillBall(Vector3.new(400, 8, 40), 20, Enum.Material.Rock)
		Terrain:SetMaterialSlot(31, Enum.Material.Rock, "", Color3.fromRGB(1, 2, 3))
		task.wait(0.1)
		Terrain:Clear()
		task.wait(0.1)
		Terrain:FillBlock(CFrame.new(0, 0, 0), Vector3.new(16, 16, 16), Enum.Material.Sand)
	end,
	Client = function() end,
}
"##;
    std::fs::write(&harness, source).unwrap();
    let options = Options { mode: "play".into(), run_context: RunContext::Loopback, ..Options::default() };
    for threaded in [false, true] {
        let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2")), ("R_ENGINE_LOOPBACK_THREADS", threaded.then_some("1"))]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let client = linked(threaded, &options, &ProjectSpec::default());
        assert_eq!(client.engine.server_threaded(), threaded);
        run::begin_server(&client.lua, &client.engine, Some(&harness), 1.0 / 60.0, 600).unwrap();
        let servers = || client.engine.with_server(|_, server| server.state.borrow().terrain.encode()).unwrap();
        let clients = || client.engine.state.borrow().terrain.encode();
        let mut seen = vec![servers()];
        assert!(clients().len() > 1000, "the cells filled before the join");
        let mut states = 0;
        for frame in 0..60 {
            crate::scheduler::step(&client.lua, &client.engine, Some(1.0 / 60.0)).unwrap();
            let held = clients();
            let now = servers();
            if seen.last() != Some(&now) {
                states += 1;
                seen.push(now);
            }
            assert!(seen.contains(&held), "frame {frame}, server on its own thread: {threaded}");
        }
        assert_eq!(states, 4, "server on its own thread: {threaded}");
        assert_eq!(clients(), servers(), "server on its own thread: {threaded}");
    }
}

/// The server's Destroy of an instance, or its move back into the containers, takes from the client's copy only the pin the
/// replication itself holds: a clip the client registered from the copy stays what its id stands for
#[test]
fn a_registered_clip_outlives_the_servers_destroy_of_its_original() {
    let summary = run_pair(
        "clip-pin",
        r##"
local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function()
		for _, Name in { "Destroyed", "Moved" } do
			local Clip = Instance.new("KeyframeSequence")
			Clip.Name = Name
			Instance.new("Keyframe", Clip)
			Clip.Parent = Storage
		end
		task.wait(0.5)
		Storage.Destroyed:Destroy()
		local Moved = Storage.Moved
		Moved.Parent = game:GetService("ServerStorage")
		task.wait(0.1)
		Moved.Parent = Storage
		task.wait(0.1)
		Moved:Destroy()
	end,
	Client = function()
		local Clips = game:GetService("AnimationClipProvider")
		local Ids = {}
		for _, Name in { "Destroyed", "Moved" } do
			table.insert(Ids, Clips:RegisterAnimationClip(Storage:WaitForChild(Name)))
		end
		task.wait(1)
		for _ = 1, 3 do
			-- (enough garbage that the clips' own handles are collected)
			for _ = 1, 400 do
				table.create(10000, 0)
			end
			task.wait(0.05)
		end
		for _, Id in Ids do
			local Ok, Clip = pcall(Clips.GetAnimationClipAsync, Clips, Id)
			print(Ok, if Ok then Clip.ClassName else Clip)
		end
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(lines.iter().filter(|line| *line == "client print: true KeyframeSequence").count(), 2, "{lines:#?}");
}

/// A loopback server that prints without end is stopped at the output's cap, which is the client's list's, as a client is
#[test]
fn a_servers_print_loop_ends_at_the_output_cap() {
    let looping = "local Printed = 0 while true do Printed += 1 print('line', Printed) if Printed > 3000000 then break end end";
    for side in ["Server", "Client"] {
        let harness = format!("return {{ {side} = function() task.wait(0.2) {looping} end }}");
        let started = std::time::Instant::now();
        let summary = run_pair("server-cap", &harness, None, &["--max-output-bytes", "20000"]);
        assert_eq!(summary["status"], "error", "{side}");
        assert!(started.elapsed().as_secs_f64() < 8.0, "{side}: ran on past the cap for {:?}", started.elapsed());
    }
}

/// An uncaught error a Context function raises into a harness has the harness's own lines in LogService's text and ScriptContext.Error's
/// trace, not the engine's wrapper that raised it
#[test]
fn a_context_functions_error_names_no_engine_frame() {
    let trace = "r-engine.replace:1 function Replace\nr-interface.lua:3\n[C] function error\nReplicatedStorage.Harness:7 function Client\n";
    assert_eq!(crate::in_base::stack_frames(trace), ["Script 'ReplicatedStorage.Harness', Line 7 - function Client"]);
    assert_eq!(crate::in_base::script_error_trace(trace), "ReplicatedStorage.Harness, line 7 - function Client\n");
}

/// Setting `BUNDLE_ROOT` on an already-parented copy via `fill_joined(..., fresh = false)` must raise
/// `Dom::unready_flags` so any recursive `FindFirstChild` index built over an ancestor is invalidated.
#[test]
fn fill_joined_bundle_root_invalidates_recursive_index() {
    let engine = crate::Engine::new(crate::Options::default()).expect("engine");
    let lua = crate::luau::Lua::new().expect("VM");
    crate::lua::start(&lua, &engine).expect("start");
    let folder = engine.reflection.class_id("Folder").unwrap();
    let (root, child) = {
        let mut state = engine.state.borrow_mut();
        let r = crate::instance::create_named(&mut state, &engine.reflection, folder, "JoinRoot");
        state.dom.attach(r, engine.world().workspace);
        let c = crate::instance::create_named(&mut state, &engine.reflection, folder, "Target");
        state.dom.attach(c, r);
        for i in 0..40 {
            let p = crate::instance::create_named(&mut state, &engine.reflection, folder, &format!("J_{i}"));
            state.dom.attach(p, c);
        }
        (r, c)
    };
    for key in [&b"Warm1"[..], &b"Warm2"[..]] {
        let mut l = 0;
        let _ = crate::lua::instance::find_first_child_counting(&engine, root, Some(key), true, &mut l, None);
    }
    assert_eq!(engine.state.borrow().dom.recursive_index_counts().0, 1);
    let node = crate::loopback::bridge::Node {
        id: child, class: folder, parent: None, props: Vec::new(), plan_props: None, attributes: Vec::new(),
        plan_attributes: None, tags: Vec::new(), source: None, mesh: None, solid: None, json: false,
        studio: crate::dom::StudioNode::None, studio_flags: crate::dom::flags::BUNDLE_ROOT, waits: Vec::new(),
    };
    {
        let mut state = engine.state.borrow_mut();
        let (mut refs, mut attr_refs) = (Vec::new(), Vec::new());
        crate::loopback::replicate::fill_joined(&mut state, &engine.reflection, child, node, false, (&mut refs, &mut attr_refs));
    }
    let before = crate::dom::RECURSIVE_INDEXED_FINDS.with(std::cell::Cell::get);
    let mut l = 0;
    let _ = crate::lua::instance::find_first_child_counting(&engine, root, Some(b"J_0"), true, &mut l, None);
    assert_eq!(crate::dom::RECURSIVE_INDEXED_FINDS.with(std::cell::Cell::get), before, "fill_joined BUNDLE_ROOT must drop built index");
    assert_eq!(engine.state.borrow().dom.recursive_index_counts().0, 0);
}

/// A server's BodyColors reaches its client as the parts' Colors it wrote: the client writes no part for what its server sends (a limb
/// only the client has keeps its colour, parts written after the BodyColors arrive as written), and writes its own parts for its own
/// write (Studio 0.751, a play test's server and client, two takes, R6 and R15).
#[test]
fn a_client_takes_the_parts_colors_from_its_server_and_runs_only_its_own_body_colors_writes() {
    let summary = run_pair(
        "body-colors",
        r##"
local RED, GREEN, BLUE = Color3.fromRGB(230, 20, 20), Color3.fromRGB(20, 200, 20), Color3.fromRGB(20, 20, 230)
return {
	Server = function()
		local Rigs = Instance.new("Folder")
		Rigs.Name = "Rigs"
		for _, Name in { "Written", "Painted", "Added", "Before", "After", "Again", "Own", "Answered", "Called" } do
			local Model = Instance.new("Model")
			Model.Name = Name
			for _, Limb in { "Head", "Torso" } do
				local Part = Instance.new("Part")
				Part.Name, Part.Anchored, Part.Color, Part.Parent = Limb, true, GREEN, Model
			end
			Instance.new("Humanoid").Parent = Model
			if table.find({ "Written", "Painted", "Own", "Answered", "Called" }, Name) then
				local Body = Instance.new("BodyColors")
				Body.HeadColor3, Body.TorsoColor3 = GREEN, GREEN
				Body.Parent = Model
			end
			Model.Parent = Rigs
		end
		Rigs.Parent = workspace
		local Remote = Instance.new("RemoteFunction")
		Remote.OnServerInvoke = function()
			return true
		end
		Remote.Parent = game:GetService("ReplicatedStorage")
		local Player = game:GetService("Players").PlayerAdded:Wait()
		task.wait(0.3)
		Rigs.Written:FindFirstChildOfClass("BodyColors").HeadColor3 = RED
		Rigs.Painted:FindFirstChildOfClass("BodyColors").HeadColor3 = RED
		Rigs.Painted.Head.Color = BLUE
		local Body = Instance.new("BodyColors")
		Body.HeadColor3, Body.LeftArmColor3 = RED, RED
		Body.Parent = Rigs.Added
		-- in one step: the Color before the BodyColors comes in, after it, and after it with another of its colours changed at the end
		for _, Name in { "Before", "After", "Again" } do
			local Model, Its = Rigs[Name], Instance.new("BodyColors")
			Its.HeadColor3, Its.TorsoColor3 = RED, RED
			if Name == "Before" then
				Model.Torso.Color = BLUE
			end
			Its.Parent = Model
			if Name ~= "Before" then
				Model.Torso.Color = BLUE
			end
			if Name == "Again" then
				Its.HeadColor3 = GREEN
			end
		end
		workspace:SetAttribute("Sent", true)
		task.wait(0.4)
		Remote:InvokeClient(Player)
		task.wait(0.1)
		print("own", Rigs.Own.Head.Color == GREEN, Rigs.Answered.Head.Color == GREEN, Rigs.Called.Head.Color == GREEN)
	end,
	Client = function()
		local Rigs = workspace:WaitForChild("Rigs")
		for _, Model in Rigs:GetChildren() do
			local Limb = Instance.new("Part")
			Limb.Name, Limb.Anchored, Limb.Color, Limb.Parent = "Left Arm", true, GREEN, Model
		end
		while not workspace:GetAttribute("Sent") do
			task.wait()
		end
		task.wait(0.1)
		local function See(Name)
			local Model = Rigs[Name]
			local Named = { [RED] = "red", [GREEN] = "green", [BLUE] = "blue" }
			local List = {}
			for _, Limb in { "Head", "Torso", "Left Arm" } do
				local Found = "other"
				for Color, Word in Named do
					if Model[Limb].Color == Color then
						Found = Word
					end
				end
				table.insert(List, Found)
			end
			print(string.lower(Name), table.concat(List, " "))
		end
		See("Written")
		See("Painted")
		See("Added")
		See("Before")
		See("After")
		See("Again")
		local Body = Rigs.Own:FindFirstChildOfClass("BodyColors")
		Body.HeadColor3 = RED
		See("Own")
		-- where a script runs while the client takes what its server sent: a call's answer, and a callback
		local Remote = game:GetService("ReplicatedStorage"):WaitForChild("RemoteFunction")
		Remote.OnClientInvoke = function()
			local Its = Rigs.Called:FindFirstChildOfClass("BodyColors")
			Its.HeadColor3 = RED
			See("Called")
			Its.Parent = nil
			Its.TorsoColor3 = BLUE
			Its.Parent = Rigs.Called
			See("Called")
		end
		Remote:InvokeServer()
		Rigs.Answered:FindFirstChildOfClass("BodyColors").HeadColor3 = RED
		See("Answered")
		task.wait(0.7)
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    for wanted in ["client print: written red green green", "client print: painted blue green green", "client print: before red red green", "client print: after red blue green", "client print: again green red green", "client print: own red green other", "client print: answered red green other", "client print: called red green other", "client print: called red blue other", "server print: own true true true"] {
        assert!(has(&lines, wanted), "{wanted}: {lines:?}");
    }
    // (the server's Torso takes the new BodyColors' class default; the client's own arm stays)
    assert!(has(&lines, "client print: added red other green"), "{lines:?}");
}

/// Both sides hold MarketplaceService from the start, so a server that first asks for it with the player already in the game hears how
/// each of the player's purchase prompts closed, its own and the client's, one the client opened before that too
#[test]
fn a_server_that_first_uses_marketplace_service_after_the_join_hears_every_prompt() {
    let summary = run_pair(
        "late-market",
        r##"
local Players = game:GetService("Players")
return {
	Server = function(Context)
		local Player = Context.Player
		task.wait(0.3)
		local Market = game:GetService("MarketplaceService")
		for _, Name in { "PromptPurchase", "PromptGamePassPurchase", "PromptBundlePurchase", "PromptProductPurchase", "PromptPremiumPurchase", "PromptSubscriptionPurchase", "PromptRobloxSubscriptionPurchase", "PromptBulkPurchase" } do
			Market[Name .. "Finished"]:Connect(function(_, Id, Done)
				print("closed", Name, if type(Id) == "table" or typeof(Id) == "EnumItem" then "bulk" else Id, if type(Done) == "table" then #Done.Items else Done)
			end)
		end
		Players.UserSubscriptionStatusChanged:Connect(function(_, Id)
			print("changed", Id)
		end)
		Market.ProcessReceipt = function(Info)
			print("receipt", Info.ProductId)
			return Enum.ProductPurchaseDecision.PurchaseGranted
		end
		Market:PromptPurchase(Player, 11)
		Market:PromptGamePassPurchase(Player, 12)
		Market:PromptBundlePurchase(Player, 13)
		Market:PromptProductPurchase(Player, 14)
		Market:PromptPremiumPurchase(Player)
		Market:PromptSubscriptionPurchase(Player, "EXP-15")
		Market:PromptCancelSubscription(Player, "EXP-16")
		Market:PromptRobloxSubscriptionPurchase(Player)
		Market:PromptBulkPurchase(Player, { { Type = Enum.MarketplaceProductType.AvatarAsset, Id = "17" } }, {})
		task.wait(1.2)
		print("owns", Market:UserOwnsGamePassAsync(Player.UserId, 12), Market:UserOwnsGamePassAsync(Player.UserId, 21), Player.MembershipType.Name)
	end,
	Client = function()
		game:GetService("MarketplaceService"):PromptGamePassPurchase(Players.LocalPlayer, 21)
		task.wait(1.8)
	end,
}
"##,
        None,
        &["--client-profile", r#"{"prompts":{"accepts":"all"}}"#],
    );
    let lines = lines(&summary);
    for wanted in [
        "closed PromptPurchase 11 true",
        "closed PromptGamePassPurchase 12 true",
        "closed PromptBundlePurchase 13 true",
        "closed PromptProductPurchase 14 true",
        "receipt 14",
        "closed PromptPremiumPurchase nil nil",
        "closed PromptSubscriptionPurchase EXP-15 true",
        "changed EXP-15",
        "changed EXP-16",
        "closed PromptRobloxSubscriptionPurchase true nil",
        "closed PromptBulkPurchase bulk 1",
        "closed PromptGamePassPurchase 21 true",
        "owns true true Premium",
    ] {
        assert!(has(&lines, &format!("server print: {wanted}")), "{wanted}: {lines:?}");
    }
}

/// What a server puts in a service it first asks for with the player already in the game reaches the client, in every service whose
/// children replicate after the join (Studio 0.751: tools/parity/expected/loopback/replicated_services.txt, MarkerAfterJoin), and a
/// remote in one of them carries the client's events
#[test]
fn a_service_first_used_after_the_join_replicates() {
    let harness = r##"
local Names = {
	"Workspace", "ReplicatedStorage", "Lighting", "Players", "StarterGui", "StarterPack", "StarterPlayer", "Teams", "SoundService", "Chat",
	"TextChatService", "LocalizationService", "MaterialService", "TestService", "InsertService", "MarketplaceService", "ProximityPromptService", "PolicyService",
}
return {
	Server = function()
		task.wait(0.3)
		for _, Name in Names do
			local Remote = Instance.new("RemoteEvent")
			Remote.Name = "Late"
			Remote.OnServerEvent:Connect(function(Player)
				print("heard", Name, Player.UserId)
			end)
			Remote.Parent = game:GetService(Name)
		end
		task.wait(1.5)
	end,
	Client = function()
		task.wait(1)
		for _, Name in Names do
			local Remote = game:GetService(Name):FindFirstChild("Late")
			if Remote then
				Remote:FireServer()
			else
				print("missing", Name)
			end
		end
		task.wait(0.6)
	end,
}
"##;
    let names = [
        "Workspace", "ReplicatedStorage", "Lighting", "Players", "StarterGui", "StarterPack", "StarterPlayer", "Teams", "SoundService", "Chat", "TextChatService",
        "LocalizationService", "MaterialService", "TestService", "InsertService", "MarketplaceService", "ProximityPromptService", "PolicyService",
    ];
    // (a client alone, two that join at the start, and one that joins in progress)
    let runs: [(&str, &[&str], &[i64]); 3] = [
        ("late-services", &["--client-profile", r#"{"identity":{"userId":91}}"#], &[91]),
        ("late-services-two", &["--client-profile", r#"[{"identity":{"userId":91}},{"identity":{"userId":92}}]"#], &[91, 92]),
        ("late-services-roster", &["--client-profile", r#"[{"identity":{"userId":91}},{"identity":{"userId":92},"joinAt":0.6}]"#], &[91, 92]),
    ];
    for (run, flags, users) in runs {
        let lines = lines(&run_pair(run, harness, None, &[flags, &["--seconds", "3"]].concat()));
        for name in names {
            for user in users {
                assert!(has(&lines, &format!("server print: heard {name} {user}")), "{run}, {name}, {user}: {lines:?}");
            }
        }
    }
}

/// A tool its client equips right after a RemoteFunction answers it (its thread runs while the client takes its server's messages) is
/// its own equip: the server has it in the character too
#[test]
fn a_tool_equipped_as_a_call_answers_reaches_the_server() {
    let summary = run_pair(
        "equip-after-invoke",
        r##"
return {
	Server = function(Context)
		local Player = Context.Player
		local Remote = Instance.new("RemoteFunction")
		Remote.OnServerInvoke = function()
			return true
		end
		Remote.Parent = game:GetService("ReplicatedStorage")
		while not (Player.Character and Player.Character:FindFirstChild("RightHand") and Player:FindFirstChildOfClass("Backpack")) do
			task.wait()
		end
		task.wait(0.1)
		local Tool = Instance.new("Tool")
		Tool.Name, Tool.RequiresHandle = "Held", false
		Tool.Parent = Player:FindFirstChildOfClass("Backpack")
		while Tool.Parent ~= Player.Character do
			task.wait()
		end
		print("equipped")
	end,
	Client = function()
		local Player = game:GetService("Players").LocalPlayer
		local Humanoid = (Player.Character or Player.CharacterAdded:Wait()):WaitForChild("Humanoid")
		local Tool = Player:WaitForChild("Backpack"):WaitForChild("Held")
		local Remote = game:GetService("ReplicatedStorage"):WaitForChild("RemoteFunction")
		print("answered", Remote:InvokeServer())
		Humanoid:EquipTool(Tool)
		print("held", Tool.Parent == Player.Character)
		task.wait(0.5)
		print("@done")
	end,
}
"##,
        None,
        &["--seconds", "4"],
    );
    let lines = lines(&summary);
    for wanted in ["client print: answered true", "client print: held true", "server print: equipped"] {
        assert!(has(&lines, wanted), "{wanted}: {lines:?}");
    }
}

/// A long run of writes in one resumption takes a bounded number of places in the server's log.
#[test]
fn repeated_writes_in_one_frame_share_the_log() {
    use crate::{Options, RunContext, mount::ProjectSpec, test_script};
    let options = Options { mode: "play".into(), run_context: RunContext::Loopback, ..Options::default() };
    let client = linked(false, &options, &ProjectSpec::default());
    run::begin_server(&client.lua, &client.engine, None, 1.0 / 60.0, 600).unwrap();
    client.engine.with_server(|lua, server| {
        let env = test_script::environment(lua, server);
        let logged = |source: &str| {
            test_script::begin(lua, server, source, env.clone());
            std::mem::take(server.state.borrow_mut().loopback_log.as_mut().unwrap()).len()
        };
        logged(r#"V = Instance.new("IntValue", workspace)"#);
        for source in [
            "for I = 1, 20000 do V.Value = I end",
            "for I = 1, 20000 do V:SetAttribute('Count', I) end",
            "for _ = 1, 10000 do V:AddTag('Here') V:RemoveTag('Here') end",
        ] {
            let count = logged(source);
            assert!((1..=8192).contains(&count), "{count} entries after running {source}");
        }
    }).unwrap();
}

/// A server's MoveTo frees an assembly. Its client hears the new root and carries
/// the other part with it (Studio 0.751, loopback/weld_model_moves_told.luau).
#[test]
fn moving_a_model_off_a_weld_reports_the_new_root_to_the_client() {
    let harness = r##"
return {
    Server = function()
        workspace.Gravity = 0
        local folder, model, inner = Instance.new("Folder"), Instance.new("Model"), Instance.new("Model")
        inner.Name, inner.Parent = "Inner", model
        local a, b, c = Instance.new("Part"), Instance.new("Part"), Instance.new("Part")
        a.Anchored, a.Parent = true, folder
        b.Name, b.Size, b.Position, b.Parent = "B", Vector3.one * 2, Vector3.zAxis * 6, model
        c.Name, c.Size, c.Position, c.Parent = "C", Vector3.one * 2, Vector3.zAxis * 12, inner
        local j, k = Instance.new("$outside"), Instance.new("Weld")
        if j:IsA("Weld") then j.C0 = CFrame.new(0, 0, 6) end
        j.Part0, j.Part1, j.Parent = a, b, folder
        k.Part0, k.Part1, k.C0, k.Parent = b, c, CFrame.new(0, 0, 6), model
        model.Parent = folder
        folder.Parent = workspace
        task.wait(0.3)
        model:$method(model:GetPivot().Position + Vector3.zAxis * 4)
    end,
    Client = function()
        local model = workspace:WaitForChild("Folder").Model
        local b, c = model.B, model.Inner.C
        local heard = {}
        for _, part in {b, c} do
            part:GetPropertyChangedSignal("CFrame"):Connect(function() table.insert(heard, part.Name) end)
        end
        task.wait(0.6)
        print("moved", table.concat(heard), b.Position.Z, c.Position.Z)
        print("@done")
    end,
}
"##;
    let check = |name, outside: &str, method: &str, expected| {
        let script = harness.replace("$outside", outside).replace("$method", method);
        let summary = run_pair(name, &script, None, &[]);
        let lines = lines(&summary);
        assert_eq!(summary["status"], "ok", "{lines:?}");
        assert!(has(&lines, expected), "{lines:?}");
    };
    check("move-welded-model", "Weld", "MoveTo", "client print: moved C 10 16");
    check("move-constrained-model", "WeldConstraint", "MoveTo", "client print: moved C 10 16");
    check("move-and-reconnect", "WeldConstraint", "move", "client print: moved CB 10 16");
}

/// The first write keeps its place across two compactions. Every move and each remote reaches the client in order.
#[test]
fn repeated_writes_keep_their_place_among_moves_and_remotes() {
    let summary = run_pair(
        "many-writes",
        r##"
return {
	Server = function()
		local V = Instance.new("IntValue")
		V.Name, V.Parent = "Count", workspace
		local Other = Instance.new("Folder", workspace)
		local Event = Instance.new("RemoteEvent", workspace)
		task.wait(0.3)
		Event:FireAllClients("before")
		V.Value = 1
		V.Parent = Other
		Event:FireAllClients("middle")
		for I = 2, 20000 do V.Value = I end
		V.Parent = workspace
		Event:FireAllClients("after")
		V.Value = 20001
	end,
	Client = function()
		local V = workspace.Count
		local Seen = {}
		local function Note(What) table.insert(Seen, tostring(What)) end
		V.Changed:Connect(Note)
		V.AncestryChanged:Connect(function(_, Parent) Note(Parent) end)
		workspace.RemoteEvent.OnClientEvent:Connect(Note)
		task.wait(0.6)
		print("seen", table.concat(Seen, " "))
		print("@done")
	end,
}
"##,
        None,
        &[],
    );
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    assert!(has(&lines, "client print: seen before 20001 Folder middle Workspace after"), "{lines:?}");
}

/// A batch reordered for a seat can cross the compaction boundary. Its first write after reordering decides quiet,
/// and a property also written before the batch stays where it was.
#[test]
fn a_reordered_batch_keeps_its_mark_and_the_first_writes_quiet_flag() {
    use crate::loopback::replicate::{Change, Log, in_motion::in_order};
    let (_lua, engine) = crate::test_script::start(crate::Options::default());
    let mut state = engine.state.borrow_mut();
    let id = engine.world().workspace;
    let mut log = Log::default();
    log.push(Change::Prop(id, 1, true));
    log.extend((0..8190).map(|_| Change::Mesh(id, 1)));
    state.loopback_log = Some(log);
    in_order(&mut state, &[(id, Some(1)), (id, Some(2))], |state| {
        let log = state.loopback_log.as_mut().unwrap();
        log.push(Change::Prop(id, 2, false));
        log.push(Change::Prop(id, 1, false));
        log.push(Change::Prop(id, 2, true));
        log.push(Change::Focus);
    });
    let log = state.loopback_log.as_mut().unwrap();
    log.push(Change::Stands(id));
    assert!(matches!(&log[..], [
        Change::Prop(_, 1, true), Change::Mesh(_, 8190), Change::Prop(_, 2, true), Change::Focus, Change::Stands(_),
    ]));
}

/// A repeated mesh binding is stored together but still counted once per application on the link.
#[test]
fn repeated_mesh_applications_keep_their_message_count() {
    let summary = run_pair(
        "many-meshes",
        r##"
return {
	Server = function()
		local V = Instance.new("MeshPart")
		V.Anchored = true
		V.Parent = workspace
		local From = Instance.new("MeshPart")
		task.wait(0.3)
		for I = 1, 20000 do V:ApplyMesh(From) end
	end,
	Client = function()
		task.wait(0.6)
		print("@done")
	end,
}
"##,
        None,
        &["--physics", "on"],
    );
    assert_eq!(summary["status"], "ok", "{summary}");
    assert_eq!(summary["loopback"]["toClient"]["messages"], 20001, "{summary}");
}
