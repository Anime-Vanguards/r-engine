//! Roblox's default player scripts in a loopback run (player_scripts.rs), from a stand-in Studio install each test writes:
//! the install's layout (the project files, the script files, a character's Animate) holding scripts of these tests' own,
//! never Roblox's.

#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use std::path::{Path, PathBuf};

use crate::{
    launch::Host,
    loopback_tests::{lines, scratch},
    player_scripts,
    record::run,
};

pub(crate) fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// A stand-in install in Studio's layout: the three project files (JSONC, as Studio's are), a PlayerModule whose CameraModule
/// holds children the server lists in its own order (ClassicCamera before BaseCamera, an unknown Extra last), a Folder of
/// utilities, the loader requiring the module, the sounds script with its module, and an R15 Animate
fn install(name: &str) -> crate::test_temp::Temp {
    let root = scratch(name);
    let scripts = "ExtraContent/scripts/PlayerScripts";
    write(&root, "RobloxStudioBeta.exe", "");
    write(
        &root,
        &format!("{scripts}/OldPlayerScripts.rbxp"),
        r#"{
	// the PlayerModule's tree
	"instanceHierarchy": { "tree": { "$className": "DataModel", "StarterPlayer": { "StarterPlayerScripts": { "$className": "StarterPlayerScripts",
		"PlayerModule": { "$className": "ModuleScript", "$path": "StarterPlayerScripts/PlayerModule.module.lua",
			"CameraModule": { "$className": "ModuleScript", "$path": [ "StarterPlayerScripts/PlayerModule.module/CameraModule.lua", "StarterPlayerScripts/PlayerModule.module/CameraModule" ], },
			"ControlModule": { "$className": "ModuleScript", "$path": "StarterPlayerScripts/PlayerModule.module/ControlModule.lua" },
			"CommonUtils": { "$className": "Folder", "$path": "StarterPlayerScripts/PlayerModule.module/CommonUtils" },
		} } } } }
}"#,
    );
    write(
        &root,
        &format!("{scripts}/PlayerScriptsLoader.rbxp"),
        r#"{ "instanceHierarchy": { "tree": { "$className": "DataModel", "StarterPlayer": { "StarterPlayerScripts": {
	"PlayerScriptsLoader": { "$className": "LocalScript", "$path": "StarterPlayerScripts/PlayerScriptsLoader.lua", },
}, } } } }"#,
    );
    write(
        &root,
        &format!("{scripts}/PlayerScriptsCommon.rbxp"),
        r#"{ "instanceHierarchy": { "tree": { "$className": "DataModel", "StarterPlayer": { "StarterPlayerScripts": {
	"RbxCharacterSounds": { "$className": "LocalScript", "$path": "StarterPlayerScriptsCommon/RbxCharacterSounds.lua",
		"AtomicBinding": { "$path": "StarterPlayerScriptsCommon/RbxCharacterSounds/AtomicBinding.lua", }, },
} } } } }"#,
    );
    write(&root, &format!("{scripts}/StarterPlayerScripts/PlayerModule.module.lua"), "print('module', script.Parent.Name)\nreturn { cameras = require(script:WaitForChild('CameraModule')), controls = require(script.ControlModule) }\n");
    write(&root, &format!("{scripts}/StarterPlayerScripts/PlayerModule.module/CameraModule.lua"), "return { name = 'camera', zoom = require(script.ZoomController) }\n");
    for (file, text) in [("BaseCamera.lua", "return 1"), ("ClassicCamera.lua", "return 2"), ("Extra.lua", "return 3"), ("ZoomController.lua", "return 'zoom'")] {
        write(&root, &format!("{scripts}/StarterPlayerScripts/PlayerModule.module/CameraModule/{file}"), text);
    }
    write(&root, &format!("{scripts}/StarterPlayerScripts/PlayerModule.module/ControlModule.lua"), "return { name = 'controls' }\n");
    write(&root, &format!("{scripts}/StarterPlayerScripts/PlayerModule.module/CommonUtils/FlagUtil.lua"), "return {}\n");
    write(&root, &format!("{scripts}/StarterPlayerScripts/PlayerModule.module/CommonUtils/CharacterUtil.lua"), "return {}\n");
    write(&root, &format!("{scripts}/StarterPlayerScripts/PlayerScriptsLoader.lua"), "local Module = require(script.Parent:WaitForChild('PlayerModule'))\nprint('loader', Module.cameras.name, Module.controls.name, Module.cameras.zoom)\n");
    write(&root, &format!("{scripts}/StarterPlayerScriptsCommon/RbxCharacterSounds.lua"), "print('sounds', require(script.AtomicBinding))\n");
    write(&root, &format!("{scripts}/StarterPlayerScriptsCommon/RbxCharacterSounds/AtomicBinding.lua"), "return 'binding'\n");
    write(&root, "content/avatar/scripts/humanoidAnimateR15.lua", "print('animate', script.Parent.Name, script:FindFirstChild('idle') ~= nil)\n");
    root
}

/// A character's Animate is read from the install's model file, and a file that is cut short gives none
#[test]
fn an_animate_model_that_is_cut_short_gives_none() {
    use rbx_dom_weak::{InstanceBuilder, WeakDom};
    let animate = InstanceBuilder::new("LocalScript").with_name("Animate").with_property("Source", "print('r6')");
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let top = dom.insert(dom.root_ref(), animate);
    let mut model = Vec::new();
    rbx_binary::to_writer(&mut model, &dom, &[top]).unwrap();
    for (name, bytes, source) in [("animate-whole", &model[..], Some(&b"print('r6')"[..])), ("animate-cut", &model[..model.len() - 1], None)] {
        let root = scratch(name);
        let file = root.join("content/avatar/scripts/humanoidAnimatePlayEmote.rbxm");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
        assert_eq!(player_scripts::defaults(&root).unwrap().animate_r6.as_deref(), source, "{name}");
    }
}

/// A place whose server lists StarterPlayerScripts at its start, after its deferred work, as children come and at its first
/// resumption (with the module's tree), and whose own LocalScript lists the client's PlayerScripts
fn place(name: &str, extra: &[(&str, &str)]) -> crate::test_temp::Temp {
    let root = scratch(name);
    write(
        &root,
        "ServerScriptService/Probe.server.luau",
        r#"local SPS = game:GetService("StarterPlayer"):WaitForChild("StarterPlayerScripts")
local function List() local t = {} for _, x in SPS:GetChildren() do table.insert(t, x.Name) end return table.concat(t, ",") end
print("start", List())
task.defer(function() print("defer", List()) end)
SPS.ChildAdded:Connect(function(x) print("added", x.Name, x.ClassName) end)
task.wait()
print("wait1", List())
local Chat = game:GetService("ReplicatedStorage"):FindFirstChild("DefaultChatSystemChatEvents")
print("chat request", Chat ~= nil and Chat:FindFirstChild("SayMessageRequest") ~= nil)
local Module = SPS:FindFirstChild("PlayerModule")
if Module then
	local t = {}
	for _, x in Module:GetDescendants() do table.insert(t, x.Name .. ":" .. x.ClassName) end
	print("tree", table.concat(t, ","))
end"#,
    );
    write(
        &root,
        "StarterPlayer/StarterPlayerScripts/AProbe.client.luau",
        "local t = {} for _, x in script.Parent:GetChildren() do table.insert(t, x.Name) end print('ps', table.concat(t, ','))",
    );
    write(
        &root,
        "StarterPlayer/StarterCharacterScripts/Sounds.client.luau",
        "task.wait(0.2) local n = 0 for _, x in script.Parent:WaitForChild('HumanoidRootPart'):GetChildren() do if x:IsA('Sound') then n += 1 end end print('character sounds', n)",
    );
    for (path, text) in extra {
        write(&root, path, text);
    }
    root
}

/// `r-engine run --run-context loopback` of the place `roots` with no harness (the place's own scripts) and `extra` arguments,
/// finding `install`, for 3 seconds (the character comes 2.1 s in, offline: server.luau R.AppearanceWait): its output lines
fn boot(roots: &Path, install: Option<&Path>, extra: &[&str]) -> Vec<String> {
    let mut words: Vec<String> = ["--roots", &roots.to_string_lossy(), "--seconds", "3", "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
    words.extend(extra.iter().map(|s| s.to_string()));
    let args = run::parse(&words, false).unwrap();
    let summary = player_scripts::tests::with_install(install.map(Path::to_path_buf), || run::run_only(&args, &Host::default()).unwrap());
    assert_eq!(summary["status"], "ok", "{:?}", lines(&summary));
    lines(&summary)
}

fn at(lines: &[String], wanted: &str) -> usize {
    lines.iter().position(|line| line == wanted).unwrap_or_else(|| panic!("{wanted}: {lines:?}"))
}

/// A loopback run booting the place's own scripts gets the defaults as a 0.747 session does: its server appends them to
/// StarterPlayerScripts after its scripts' first resumption and their deferred work, before the first frame's resumptions,
/// PlayerModule then PlayerScriptsLoader then RbxCharacterSounds (each ChildAdded), the module's children in the server's
/// order; the client copies them into PlayerScripts after the place's own and starts them after it (the loader requiring
/// the module); the character's Animate runs the install's Animate, with its values
#[test]
fn a_session_gets_the_default_player_scripts() {
    let install = install("install");
    let roots = place("place", &[]);
    let lines = boot(&roots, Some(&install), &[]);
    assert!(has(&lines, "server print: chat request true"), "{lines:?}");
    let order = [
        "server print: start AProbe",
        "server print: defer AProbe",
        "server print: added PlayerModule ModuleScript",
        "server print: added PlayerScriptsLoader LocalScript",
        "server print: added RbxCharacterSounds LocalScript",
        "server print: wait1 AProbe,PlayerModule,PlayerScriptsLoader,RbxCharacterSounds",
    ];
    for pair in order.windows(2) {
        assert!(at(&lines, pair[0]) < at(&lines, pair[1]), "{pair:?}: {lines:?}");
    }
    assert!(lines.contains(&"server print: tree CameraModule:ModuleScript,ClassicCamera:ModuleScript,BaseCamera:ModuleScript,ZoomController:ModuleScript,Extra:ModuleScript,CommonUtils:Folder,CharacterUtil:ModuleScript,FlagUtil:ModuleScript,ControlModule:ModuleScript".to_string()), "{lines:?}");
    let client = ["client print: ps AProbe,PlayerModule,PlayerScriptsLoader,RbxCharacterSounds", "client print: module PlayerScripts", "client print: loader camera controls zoom"];
    for pair in client.windows(2) {
        assert!(at(&lines, pair[0]) < at(&lines, pair[1]), "{pair:?}: {lines:?}");
    }
    assert_eq!(lines.iter().filter(|line| *line == "client print: animate Player true").count(), 1, "{lines:?}");
    // (RbxCharacterSounds comes without its code: r-engine's own character sounds stand in for it, nine Sounds)
    assert!(!lines.iter().any(|line| line.starts_with("client print: sounds")) && has(&lines, "client print: character sounds 9"), "{lines:?}");
    assert!(!lines.iter().any(|line| line.starts_with("server print: animate") || line.starts_with("server print: loader")), "{lines:?}");
}

/// The harness's keyboard, with the player scripts requested, goes through the client's actual bindings
/// even without an install. The focused box or a higher binding can take it before a movement control.
#[test]
fn harness_keyboard_reaches_controls_and_edits_the_focused_box() {
    let harness = r#"return {
    Server = function() end,
    Client = function(Context)
        local UIS, CAS = game:GetService("UserInputService"), game:GetService("ContextActionService")
        local K = Enum.KeyCode
        local Began, Ended, Jumps = {}, {}, 0
        UIS.InputBegan:Connect(function(Input, Used)
            assert(Input.UserInputType == Enum.UserInputType.Keyboard)
            table.insert(Began, {Input, Used})
        end)
        UIS.InputEnded:Connect(function(Input) table.insert(Ended, Input) end)
        CAS:BindAction("Jump", function(_, State, Input)
            if State == Enum.UserInputState.Cancel then return end
            assert(Input.KeyCode == K.Space and State == Input.UserInputState)
            if State == Enum.UserInputState.Begin then Jumps += 1 end
            return Enum.ContextActionResult.Pass
        end, false, Enum.PlayerActions.CharacterJump)
        local function Press(Key)
            Context.Key(Key, true)
            task.wait()
            Context.Key(Key, false)
            task.wait()
            assert(#Began == #Ended and Ended[#Ended] == Began[#Began][1])
            return Began[#Began][2]
        end
        assert(not Press(K.Space) and Jumps == 1)
        CAS:BindActionAtPriority("Block", function() return Enum.ContextActionResult.Sink end, false, 5000, K.Space)
        assert(Press(K.Space) and Jumps == 1)
        CAS:UnbindAction("Block")
        local Gui = Instance.new("ScreenGui", game.Players.LocalPlayer.PlayerGui)
        local Box = Instance.new("TextBox", Gui)
        Box.ClearTextOnFocus, Box.Text = false, "café"
        Box:CaptureFocus()
        assert(Press(K.Space) and Jumps == 1)
        Box.CursorPosition = -1
        assert(not Box:IsFocused() and Press(K.Left))
        assert(Box.CursorPosition == 4 and UIS:GetFocusedTextBox() == Box)
        Box.CursorPosition = -1
        assert(Press(K.Backspace) and Box.Text == "caf" and Box.CursorPosition == 4)
        Box.SelectionStart = 2
        assert(Press(K.Delete) and Box.Text == "c" and Box.SelectionStart == -1)
        Gui:Destroy()
        assert(not Press(K.Space) and Jumps == 2)
        print("keyboard done")
    end,
}"#;
    let summary = crate::loopback_tests::run_pair("keys", harness, None, &["--mouse", "--client-profile", r#"{"playerScripts":true}"#]);
    let output = lines(&summary);
    assert!(summary["errors"] == 0 && has(&output, "client print: keyboard done"), "{output:?}");
}

/// An installed but malformed project is an error reading the defaults, not a missing installation.
#[test]
fn broken_project_does_not_start_the_keyboard_fallback() {
    let install = install("keyboard-broken");
    write(&install, "ExtraContent/scripts/PlayerScripts/OldPlayerScripts.rbxp", "invalid");
    let roots = place("place-broken-scripts", &[]);
    let output = boot(&roots, Some(&install), &["--client-profile", r#"{"playerScripts":true}"#]);
    assert!(output.iter().any(|line| line.contains("could not be read")), "{output:?}");
    assert!(has(&output, "server print: chat request false"), "{output:?}");
    assert!(has(&output, "server print: wait1 AProbe") && has(&output, "client print: ps AProbe"), "{output:?}");
}

/// An install can have an Animate but no readable player script projects. Keep the two independent.
#[test]
fn no_player_script_projects_leave_chat_and_controls_to_the_place() {
    let roots = place("place-no-player-projects", &[]);
    for (name, unreadable) in [("empty", false), ("unreadable", true)] {
        let root = scratch(name);
        let scripts = root.join("ExtraContent/scripts/PlayerScripts");
        std::fs::create_dir_all(&scripts).unwrap();
        if unreadable {
            std::fs::write(scripts.join("OldPlayerScripts.rbxp"), [0xff]).unwrap();
            write(&root, "content/avatar/scripts/humanoidAnimateR15.lua", "print('standalone animate')");
        }
        let output = boot(&roots, Some(&root), &["--client-profile", r#"{"playerScripts":true}"#]);
        assert!(has(&output, "server print: chat request false"), "{name}: {output:?}");
        assert!(has(&output, "server print: wait1 AProbe") && has(&output, "client print: ps AProbe"), "{name}: {output:?}");
        assert_eq!(has(&output, "client print: standalone animate"), unreadable, "{name}: {output:?}");
    }
}

/// Each project is optional. A readable one still loads when the other two are absent.
#[test]
fn one_installed_player_script_project_still_loads() {
    let root = scratch("one-player-project");
    let scripts = root.join("ExtraContent/scripts/PlayerScripts");
    write(
        &scripts,
        "OldPlayerScripts.rbxp",
        r#"{"instanceHierarchy":{"tree":{"StarterPlayer":{"StarterPlayerScripts":{"PlayerModule":{"$path":"module.lua"}}}}}}"#,
    );
    write(&scripts, "module.lua", "return {}");
    let roots = place("place-one-player-project", &[]);
    let output = boot(&roots, Some(&root), &[]);
    assert!(has(&output, "server print: chat request true"), "{output:?}");
    assert!(has(&output, "server print: wait1 AProbe,PlayerModule") && has(&output, "client print: ps AProbe,PlayerModule"), "{output:?}");
}

/// A touch-only client still gets the module but its place remains in control of the character.
#[test]
fn no_keyboard_leaves_the_character_alone() {
    let harness = r#"return {
    Server = function() end,
    Client = function(Context)
        local Player = game:GetService("Players").LocalPlayer
        assert(not game:GetService("UserInputService").KeyboardEnabled)
        assert(not game:GetService("ContextActionService"):GetAllBoundActionInfo().jumpAction)
        local Character = Instance.new("Model", workspace)
        local Humanoid = Instance.new("Humanoid", Character)
        Player.Character = Character
        Player:Move(Vector3.xAxis)
        task.wait()
        task.wait()
        assert(Humanoid.MoveDirection == Vector3.xAxis, "overrode scripted input")
        print("script movement")
    end,
}"#;
    let profile = r#"{"playerScripts":true,"device":{"inputs":{"keyboard":false,"mouse":false,"touch":true,"gamepad":false}}}"#;
    let summary = player_scripts::tests::with_install(None, || crate::loopback_tests::run_pair(
        "keyboard-touch", harness, None, &["--mouse", "--client-profile", profile],
    ));
    let output = lines(&summary);
    assert!(summary["errors"] == 0 && has(&output, "client print: script movement"), "{output:?}");
}

/// The opt-in controls without Studio: exercise their actual input actions and movement, not just the presence of the module.
#[test]
fn keyboard_controls_without_an_install() {
    let harness = r#"return {
    Server = function() end,
    Client = function(Context)
        local Player = game:GetService("Players").LocalPlayer
        local Module = Player.PlayerScripts:FindFirstChild("PlayerModule")
        assert(Module and Module:IsA("ModuleScript"), "missing keyboard module")
        local Controls = require(Module):GetControls()
        local CAS = game:GetService("ContextActionService")
        local K = Enum.KeyCode
        local Jump = CAS:GetBoundActionInfo("jumpAction")
        assert(Jump.priorityLevel == 2000 and Jump.inputTypes[1] == Enum.PlayerActions.CharacterJump)
        local Character = Instance.new("Model", workspace)
        local Humanoid = Instance.new("Humanoid", Character)
        Player.Character = Character
        workspace.CurrentCamera.CameraType = Enum.CameraType.Scriptable
        workspace.CurrentCamera.CFrame = CFrame.identity
        local function Key(Code, Down)
            Context.Key(Code, Down)
            task.wait()
            task.wait()
        end
        Key(K.W, true)
        assert(Controls:GetMoveVector().Z == -1 and Humanoid.MoveDirection.Z < -0.99, "forward")
        Player.Character = nil
        task.wait()
        Player.Character = Character
        task.wait()
        task.wait()
        assert(Humanoid.MoveDirection.Z < -0.99, "held after reattaching")
        Key(K.A, true)
        assert(Humanoid.MoveDirection.X < -0.69 and Humanoid.MoveDirection.Z < -0.69, "diagonal")
        Key(K.W, false)
        assert(Humanoid.MoveDirection.X < -0.99 and Humanoid.MoveDirection.Z == 0, "left")
        CAS:BindActionAtPriority("Block", function() return Enum.ContextActionResult.Sink end, false, 3000, K.A)
        task.wait()
        task.wait()
        assert(Humanoid.MoveDirection == Vector3.zero, "covered action")
        Key(K.A, false)
        CAS:UnbindAction("Block")
        Key(K.D, true)
        Controls:Disable()
        task.wait()
        assert(Humanoid.MoveDirection == Vector3.zero, "disabled while moving")
        Key(K.D, false)
        Key(K.W, true)
        assert(Controls:GetMoveVector() == Vector3.zero, "disabled input")
        Key(K.W, false)
        Controls:Enable()
        Key(K.S, true)
        assert(Humanoid.MoveDirection.Z > 0.99, "enabled")
        Key(K.S, false)
        local Box = Instance.new("TextBox", Instance.new("ScreenGui", Player.PlayerGui))
        Box:CaptureFocus()
        Key(K.A, true)
        Key(K.A, false)
        Key(K.Space, true)
        assert(Humanoid.MoveDirection == Vector3.zero and not Humanoid.Jump, "text input")
        Key(K.Space, false)
        Box:ReleaseFocus()
        task.wait()
        Key(K.Space, true)
        assert(Humanoid.Jump, "Space")
        Key(K.Space, false)
        assert(not Humanoid.Jump, "Space released")
        Key(K.D, true)
        Module:Destroy()
        task.wait()
        task.wait()
        assert(not CAS:GetAllBoundActionInfo().jumpAction and Humanoid.MoveDirection == Vector3.zero, "stale bindings")
        Controls:Enable()
        Key(K.D, false)
        assert(not CAS:GetAllBoundActionInfo().jumpAction, "rebound destroyed module")
        Player:Move(Vector3.xAxis)
        task.wait()
        task.wait()
        assert(Humanoid.MoveDirection == Vector3.xAxis, "orphaned render step")
        print("controls complete")
    end,
}"#;
    let summary = player_scripts::tests::with_install(None, || crate::loopback_tests::run_pair(
        "keyboard-defaults", harness, None, &["--mouse", "--client-profile", r#"{"playerScripts":true}"#],
    ));
    let output = lines(&summary);
    assert!(summary["errors"] == 0 && has(&output, "client print: controls complete"), "{output:?}");
    assert_eq!(output.iter().filter(|line| line.contains(player_scripts::MISSING)).count(), 1);
}

/// A place owning either script keeps the offline pair out. A loader must not start an unexpected module.
#[test]
fn keyboard_controls_leave_a_places_scripts_alone() {
    for name in ["PlayerModule", "PlayerScriptsLoader"] {
        let harness = format!(r#"return {{
    Server = function()
        local Folder = Instance.new("Folder", game:GetService("StarterPlayer").StarterPlayerScripts)
        Folder.Name = "{name}"
        game:GetService("ReplicatedStorage").ChildAdded:Connect(function(Child)
            if Child.Name == "DefaultChatSystemChatEvents" then
                Child:SetAttribute("Observed", true)
            end
        end)
    end,
    Client = function()
        local Events = game:GetService("ReplicatedStorage").DefaultChatSystemChatEvents
        assert(Events.SayMessageRequest:IsA("RemoteEvent") and Events:GetAttribute("Observed"), "chat startup")
        local Scripts = game:GetService("Players").LocalPlayer.PlayerScripts
        assert(Scripts["{name}"]:IsA("Folder"))
        assert(not (Scripts:FindFirstChild("PlayerModule") and Scripts:FindFirstChild("PlayerScriptsLoader")))
        assert(not game:GetService("ContextActionService"):GetAllBoundActionInfo().jumpAction)
        print("own script")
    end,
}}"#);
        let summary = player_scripts::tests::with_install(None, || crate::loopback_tests::run_pair(
            name, &harness, None, &["--mouse", "--client-profile", r#"{"playerScripts":true}"#],
        ));
        let output = lines(&summary);
        assert!(summary["errors"] == 0 && has(&output, "client print: own script"), "{output:?}");
    }
}

/// A place's own child of a default's name, of any class, keeps that default out (measured: a ModuleScript PlayerModule, a
/// Folder PlayerScriptsLoader); its own Animate keeps the character's default code out
#[test]
fn a_place_of_its_own_keeps_a_default_out() {
    let install = install("install-own");
    let roots = place(
        "place-own",
        &[
            ("StarterPlayer/StarterPlayerScripts/PlayerModule.luau", "print('own module') return {}"),
            ("StarterPlayer/StarterPlayerScripts/PlayerScriptsLoader/Keep.txt", "kept"),
            ("StarterPlayer/StarterCharacterScripts/Animate.client.luau", "print('own animate')"),
        ],
    );
    let lines = boot(&roots, Some(&install), &[]);
    assert!(has(&lines, "server print: added RbxCharacterSounds LocalScript"), "{lines:?}");
    assert!(!lines.iter().any(|line| line.starts_with("server print: added Player")), "{lines:?}");
    assert!(has(&lines, "server print: wait1 AProbe,PlayerModule,PlayerScriptsLoader,RbxCharacterSounds"), "{lines:?}");
    assert!(has(&lines, "client print: character sounds 9") && has(&lines, "client print: own animate"), "{lines:?}");
    assert!(!lines.iter().any(|line| line.starts_with("client print: loader") || line.starts_with("client print: animate") || line == "client print: own module"), "{lines:?}");
}

fn has(lines: &[String], wanted: &str) -> bool {
    lines.iter().any(|line| line == wanted)
}

/// With no install a session runs as before and says once that the defaults are missing; a profile's `playerScripts` false
/// keeps them out of a session that would get them
#[test]
fn no_install_or_a_profile_that_says_no_leaves_them_out() {
    let roots = place("place-none", &[]);
    let lines = boot(&roots, None, &[]);
    assert!(has(&lines, "server print: chat request false"), "{lines:?}");
    assert_eq!(lines.iter().filter(|line| line.contains(player_scripts::MISSING)).count(), 1, "{lines:?}");
    assert!(has(&lines, "server print: wait1 AProbe") && has(&lines, "client print: ps AProbe") && has(&lines, "client print: character sounds 9"), "{lines:?}");
    let install = install("install-no");
    let lines = boot(&roots, Some(&install), &["--client-profile", r#"{"playerScripts": false}"#]);
    assert!(has(&lines, "server print: chat request false"), "{lines:?}");
    assert!(has(&lines, "server print: wait1 AProbe") && !lines.iter().any(|line| line.contains(player_scripts::MISSING) || line.contains("loader")), "{lines:?}");
}

/// A harness's loopback run gets the defaults only when its profile says `playerScripts`: its server puts them in after the
/// harness's first resumption, and its client starts its copies in PlayerScripts before the harness's Client runs; with no
/// field nothing changes
#[test]
fn a_harness_run_gets_them_when_its_profile_asks() {
    let install = install("install-harness");
    let harness = r#"return {
	Server = function(Context)
		local t = {}
		for _, x in game:GetService("StarterPlayer").StarterPlayerScripts:GetChildren() do table.insert(t, x.Name) end
		print("server first", table.concat(t, ","))
	end,
	Client = function(Context)
		local t = {}
		for _, x in game:GetService("Players").LocalPlayer:WaitForChild("PlayerScripts"):GetChildren() do table.insert(t, x.Name) end
		print("client ps", table.concat(t, ","))
	end,
}"#;
    let run = |extra: &[&str]| player_scripts::tests::with_install(Some(install.clone()), || lines(&crate::loopback_tests::run_pair("player-scripts", harness, None, extra)));
    let lines = run(&["--client-profile", r#"{"playerScripts": true}"#]);
    assert!(has(&lines, "server print: server first "), "{lines:?}");
    assert!(at(&lines, "client print: loader camera controls zoom") < at(&lines, "client print: client ps PlayerModule,PlayerScriptsLoader,RbxCharacterSounds"), "{lines:?}");
    let lines = run(&[]);
    assert!(has(&lines, "client print: client ps ") && !lines.iter().any(|line| line.contains("loader") || line.contains(player_scripts::MISSING)), "{lines:?}");
}

/// The legacy chat bar submits an ordinary request with the sending Player supplied by the link. Scripts can
/// observe it without installing a chat UI or getting a synthetic Chatted signal.
#[test]
fn legacy_chat_request_reaches_the_server() {
    let source = r#"local Storage = game:GetService("ReplicatedStorage")
return {
	Server = function()
		local Events = Storage:WaitForChild("DefaultChatSystemChatEvents", 0.5)
		if not Events then return end
		Events.SayMessageRequest.OnServerEvent:Connect(function(Who, Text, Channel)
			print("got", Who == game:GetService("Players"):GetPlayers()[1], Text, Channel)
		end)
		task.wait(1)
	end,
	Client = function()
		local Events = Storage:FindFirstChild("DefaultChatSystemChatEvents")
		if not Events then print("absent") return end
		local Me = game:GetService("Players").LocalPlayer
		Me.Chatted:Connect(function() print("unexpected chat") end)
		print("classes", Events.ClassName, Events.SayMessageRequest.ClassName)
		Events.SayMessageRequest:FireServer("first", "All")
		Events.SayMessageRequest:FireServer("second", "Team")
		task.wait(0.5)
	end,
}"#;
    let play = |extra: &[&str]| player_scripts::tests::with_install(None, || lines(&crate::loopback_tests::run_pair("chat_request", source, None, extra)));
    let sent = play(&["--client-profile", r#"{"playerScripts":true}"#]);
    assert!(has(&sent, "client print: classes Folder RemoteEvent"), "{sent:?}");
    assert!(at(&sent, "server print: got true first All") < at(&sent, "server print: got true second Team"));
    assert!(!has(&sent, "client print: unexpected chat"));
    assert!(has(&play(&[]), "client print: absent"));
    assert!(has(&play(&["--client-profile", r#"{"playerScripts":false}"#]), "client print: absent"));
}

#[test]
fn legacy_chat_respects_the_place() {
    let play = |services: &str| {
        let root = scratch("legacy_chat");
        write(&root, "test.project.json", &format!(r#"{{"name":"test","tree":{{"$className":"DataModel",{services}}}}}"#));
        write(&root, "check.luau", r#"return {
	Client = function()
		local Count, Requests = 0, 0
		for _, Item in game:GetService("ReplicatedStorage"):GetChildren() do
			if Item.Name == "DefaultChatSystemChatEvents" then
				Count += 1
				if Item:FindFirstChild("SayMessageRequest") then Requests += 1 end
			end
		end
		print("events", Count, Requests)
	end,
}"#);
        let project = root.join("test.project.json");
        let harness = root.join("check.luau");
        let args = ["--rojo", &project.to_string_lossy(), "--harness", &harness.to_string_lossy(), "--run-context", "loopback",
            "--client-profile", r#"{"playerScripts":true}"#, "--seconds", "1"].map(String::from);
        let args = run::parse(&args, false).unwrap();
        let summary = player_scripts::tests::with_install(None, || run::run_only(&args, &Host::default()).unwrap());
        assert_eq!(summary["status"], "ok", "{:?}", lines(&summary));
        lines(&summary)
    };
    for service in [r#""TextChatService":{"$properties":{"ChatVersion":"TextChatService"}}"#, r#""Chat":{"$properties":{"LoadDefaultChat":false}}"#] {
        let out = play(service);
        assert!(has(&out, "client print: events 0 0"), "{out:?}");
    }
    let out = play(r#""ReplicatedStorage":{"DefaultChatSystemChatEvents":{"$className":"Folder"}}"#);
    assert!(has(&out, "client print: events 1 0"), "{out:?}");
}

/// `playerScripts` is a boolean of the profile's root, and a run other than a loopback one refuses it (no server gives a
/// client run the scripts)
#[test]
fn the_profile_field_is_a_boolean_of_loopback_runs() {
    let profile = crate::client_profile::ClientProfile::parse(r#"{"playerScripts": true}"#).unwrap();
    assert_eq!(profile.player_scripts, Some(true));
    assert_eq!(profile.to_json(), serde_json::json!({ "playerScripts": true }));
    assert_eq!(crate::client_profile::ClientProfile::parse(r#"{"playerScripts": 1}"#).unwrap_err(), "playerScripts: expected true or false, got 1");
    let dir = scratch("refused");
    let harness = dir.join("Probe.luau");
    std::fs::write(&harness, "return function() end").unwrap();
    let words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &dir.to_string_lossy(), "--seconds", "0.1", "--client-profile", r#"{"playerScripts": true}"#].iter().map(|s| s.to_string()).collect();
    let error = run::parse(&words, false).and_then(|args| run::run_only(&args, &Host::default()).map(|_| ())).unwrap_err();
    assert!(error.contains("playerScripts") && error.contains("--run-context loopback"), "{error}");
}

/// The install is the parent of R_INTERFACE_ROBLOX_CONTENT's content folder when it holds the player scripts, else the newest
/// Windows install that does; never one without them
#[test]
fn the_install_is_found_as_r_interface_finds_studio() {
    let base = scratch("find");
    let old = base.join("Roblox/Versions/version-a");
    let new = base.join("Roblox/Versions/version-b");
    for root in [&old, &new] {
        write(root, "RobloxStudioBeta.exe", "");
        std::fs::create_dir_all(root.join("ExtraContent/scripts/PlayerScripts")).unwrap();
    }
    let bare = base.join("Roblox/Versions/version-c");
    write(&bare, "RobloxStudioBeta.exe", "");
    std::thread::sleep(std::time::Duration::from_millis(20));
    let _ = std::fs::write(new.join("touch"), "");
    let set = |content: Option<PathBuf>| {
        let base = base.clone();
        move |name: &str| match name {
            "R_INTERFACE_ROBLOX_CONTENT" => content.clone().map(PathBuf::into_os_string),
            "LOCALAPPDATA" => Some(base.clone().into_os_string()),
            _ => None,
        }
    };
    assert_eq!(player_scripts::install_with(&set(Some(old.join("content"))), "windows"), Some(old.clone()));
    let found = player_scripts::install_with(&set(None), "windows").unwrap();
    assert!(found == new || found == old, "{found:?}");
    assert_ne!(found, bare);
    assert_eq!(player_scripts::install_with(&set(Some(bare.join("content"))), "linux"), None);
}

/// A host's own client (r-interface's stories: `record::run::begin_server`) gets them only when its profile asks: the server puts them in,
/// and the client starts its copies once the player has joined, before the host's story runs
#[test]
fn a_hosts_client_gets_them_when_its_profile_asks() {
    use crate::{Emulator, Engine, Options, RunContext, loopback, mount::ProjectSpec};
    let install = install("install-host");
    let dir = scratch("host");
    let harness = dir.join("Host.luau");
    std::fs::write(&harness, "return { Server = function(Context) print('server up') end }").unwrap();
    let printed = |asks: Option<bool>| {
        let mut options = Options { mode: "play".into(), run_context: RunContext::Loopback, ..Options::default() };
        options.profile.player_scripts = asks;
        player_scripts::tests::with_install(Some(install.clone()), || {
            let server = loopback::start_server(&Engine::new, &options, &ProjectSpec::default(), &|_| {}).unwrap();
            let engine = Engine::new(loopback::side_options(&options, loopback::Side::Client)).unwrap();
            loopback::ready_client(&engine);
            let client = Emulator::start(engine, &ProjectSpec::default()).unwrap();
            loopback::link(server, &client.lua, &client.engine, loopback::Spec::default()).unwrap();
            run::begin_server(&client.lua, &client.engine, Some(&harness), 1.0 / 60.0, 600).unwrap();
            let lines: Vec<String> = client.engine.state.borrow().output.entries.iter().map(|entry| entry.message.clone()).collect();
            lines
        })
    };
    let lines = printed(Some(true));
    assert!(lines.iter().any(|line| line == "loader camera controls zoom"), "{lines:?}");
    let lines = printed(None);
    assert!(lines.iter().any(|line| line == "server up") && !lines.iter().any(|line| line.contains("loader") || line.contains(player_scripts::MISSING)), "{lines:?}");
}
