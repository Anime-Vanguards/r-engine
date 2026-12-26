#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
use std::path::PathBuf;

use crate::{launch::Host, record::run};

const SPAWN: &str = r#"local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
Player.CanLoadCharacterAppearance = false
task.wait(0.3)
Player:LoadCharacter()
task.wait(0.8)
Player:LoadCharacter()
"#;

const LOOK: &str = r#"local SoundService = game:GetService("SoundService")
local Me = game:GetService("Players").LocalPlayer
local function Path(Object)
	local Parts = {}
	while Object and Object ~= game do
		table.insert(Parts, 1, if Object == Me.Character then "Character" else Object.Name)
		Object = Object.Parent
	end
	return table.concat(Parts, "/")
end
local function Survey(Label)
	for _, Root in { workspace, SoundService } do
		for _, Object in Root:GetDescendants() do
			if Object:IsA("AudioListener") then
				print(Label, Object.ClassName, Path(Object), `[{Object.AudioInteractionGroup}]`)
			elseif Object:IsA("AudioDeviceOutput") then
				print(Label, Object.ClassName, Path(Object), Object.Player)
			elseif Object:IsA("Wire") then
				print(Label, Object.ClassName, Path(Object), Path(Object.SourceInstance), Object.SourceName, Path(Object.TargetInstance), Object.TargetName, Object.Connected)
			end
		end
	end
	print(Label, "done")
end
if not Me.Character then Me.CharacterAdded:Wait() end
task.wait(0.4)
print(select(2, pcall(function() return (SoundService :: any).DefaultListenerLocation end)))
Survey("spawn")
local Root = Me.Character:WaitForChild("HumanoidRootPart")
local Listener = Root:FindFirstChildWhichIsA("AudioListener", true)
if Listener then
	local Attachment = Listener.Parent
	local Camera = workspace.CurrentCamera
	Camera.CameraType = Enum.CameraType.Scriptable
	Camera.CFrame = CFrame.new(20, 30, 40) * CFrame.Angles(0.3, 1.1, 0.2)
	task.wait(0.1)
	local _, Angle = Camera.CFrame.Rotation:ToObjectSpace(Attachment.WorldCFrame.Rotation):ToAxisAngle()
	print("faces the camera", math.abs(Angle) < 1e-3, "at the part", (Attachment.WorldPosition - Root.Position).Magnitude < 1e-3)
end
Me.CharacterAdded:Wait()
task.wait(0.4)
Survey("respawn")
"#;

/// What a client of a place whose DefaultListenerLocation is `location` (Enum.ListenerLocation's value; None: the place does not save
/// it) prints: the audio objects it finds after the spawn and after a respawn, and whether the listener's Attachment faces as the camera
/// does once a script turned the camera
fn survey(name: &str, location: Option<u32>) -> Vec<String> {
    let root: PathBuf = std::env::temp_dir().join(format!("ree-default-listener-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let write = |path: &str, text: &str| {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    write("c/ServerScriptService/Spawn.server.luau", SPAWN);
    write("c/StarterPlayerScripts/Look.client.luau", LOOK);
    let sound = location.map_or(String::new(), |location| format!(r#""SoundService": {{"$properties": {{"DefaultListenerLocation": {{"Enum": {location}}}}}}},"#));
    write(
        "default.project.json",
        &format!(
            r#"{{"name": "Listener", "tree": {{"$className": "DataModel", {sound}
            "StarterPlayer": {{"StarterPlayerScripts": {{"$path": "c/StarterPlayerScripts"}}}},
            "ServerScriptService": {{"$path": "c/ServerScriptService"}}}}}}"#
        ),
    );
    let project = root.join("default.project.json").to_string_lossy().into_owned();
    let words: Vec<String> = ["--rojo", &project, "--seconds", "2.5", "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
    let summary = run::run_only(&run::parse(&words, false).unwrap(), &Host::default()).unwrap();
    let lines = crate::loopback_tests::lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:?}");
    let _ = std::fs::remove_dir_all(&root);
    let mut printed = lines.iter().filter_map(|line| line.strip_prefix("client print: ").map(str::to_string));
    // (whatever the place saves, a script may not read it: the recordings' clients said the same)
    let read = printed.next().unwrap_or_default();
    assert!(read.ends_with("The current thread cannot read 'DefaultListenerLocation' (lacking capability PluginOrOpenCloud)"), "{read}");
    printed.collect()
}

/// The lines of one look that finds the listener at `at`, wired to SoundService's output
fn found(label: &str, at: &str) -> Vec<String> {
    vec![
        format!("{label} AudioListener {at} []"),
        format!("{label} Wire {at}/Wire {at} Output SoundService/AudioDeviceOutput Input true"),
        format!("{label} AudioDeviceOutput SoundService/AudioDeviceOutput nil"),
        format!("{label} done"),
    ]
}

#[test]
fn a_place_with_its_default_listener_at_the_camera_hears_from_it() {
    let at = "Workspace/Camera/AudioListener";
    assert_eq!(survey("camera", Some(3)), [found("spawn", at), found("respawn", at)].concat());
}

#[test]
fn a_place_with_its_default_listener_at_the_character_hears_from_each_one() {
    let at = "Workspace/Character/HumanoidRootPart/Attachment/AudioListener";
    let faces = vec!["faces the camera true at the part true".to_string()];
    assert_eq!(survey("character", Some(2)), [found("spawn", at), faces, found("respawn", at)].concat());
}

#[test]
fn a_place_with_no_default_listener_gets_none() {
    for (name, location) in [("none", Some(1)), ("unset", None)] {
        assert_eq!(survey(name, location), ["spawn done", "respawn done"], "{name}");
    }
}
