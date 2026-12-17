//! Members written from Roblox's public reference alone (create.roblox.com/docs/reference/engine/classes), each checked against the
//! sentence it follows, quoted at the check. What the reference leaves open reports itself (`missing`), which the tests check too.

use mlua::prelude::*;

use super::{
    Engine, Options, RunContext,
    lua::{self as engine_lua, globals::CallOutcome},
    scheduler,
};

fn client() -> Options {
    Options { mode: "play".into(), ..Options::default() }
}

fn server() -> Options {
    Options { mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }
}

/// Runs `source` as a script of a fresh engine, then the clock `seconds` on and the script to its end: what reported itself as not
/// emulated. A script error fails the test.
fn run(options: Options, source: &str, seconds: f64) -> Vec<String> {
    run_with_hands(options, source, seconds, false)
}

/// [`run`] for a player with a mouse and a keyboard when `hands`: `Point(x, y)` moves the mouse, `Button(right, down, taken)` presses
/// it or lets it go and `Key(name, down)` a key, as a host that replays input does (world/interact.rs).
#[inline(never)]
fn run_with_hands(options: Options, source: &str, seconds: f64, hands: bool) -> Vec<String> {
    let engine = Engine::new(options).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        super::instance::create_named(&mut state, &engine.reflection, class, "Test")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
    if hands {
        use super::world::interact;
        let at = engine.clone();
        let point = lua.create_function(move |_, (x, y): (f32, f32)| {
            interact::pointer(&at, Some((x, y)));
            Ok(())
        });
        let at = engine.clone();
        let button = lua.create_function(move |_, (right, down, taken): (bool, bool, bool)| {
            interact::button(&at, right, down, taken);
            Ok(())
        });
        let at = engine.clone();
        let key = lua.create_function(move |_, (name, down): (String, bool)| {
            interact::key(&at, at.reflection.enum_item("KeyCode", &name).expect("a KeyCode"), down, false);
            Ok(())
        });
        for (name, function) in [("Point", point), ("Button", button), ("Key", key)] {
            env.raw_set(name, function.unwrap()).unwrap();
        }
    }
    let function = lua.load(source).set_name("=Test").set_environment(env).into_function().expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("test script failed: {message}");
    }
    let now = engine.state.borrow().sched.now;
    scheduler::run_until(&lua, &engine, now + seconds).unwrap();
    if let Err(message) = call.finish(&lua, &engine) {
        panic!("test script failed: {message}");
    }
    let output = &engine.state.borrow().output;
    let errors: Vec<_> = output.entries.iter().filter(|entry| entry.kind == "error").map(|entry| entry.message.to_string()).collect();
    assert!(errors.is_empty(), "{errors:?}");
    output.entries.iter().filter(|entry| entry.kind == "missing").map(|entry| entry.message.to_string()).collect()
}

const NOTHING: [&str; 0] = [];

#[test]
fn remove_accessories_destroys_what_the_humanoids_parent_wears() {
    let missing = run(
        client(),
        r##"
        local Model = Instance.new("Model")
        local Humanoid = Instance.new("Humanoid", Model)
        local Part = Instance.new("Part", Model)
        local One, Two = Instance.new("Accessory", Model), Instance.new("Accessory", Model)
        local Handle = Instance.new("Part", Two)
        Humanoid:RemoveAccessories()
        -- "This method removes all Accessory objects worn by the humanoid's parent."
        assert(#Humanoid:GetAccessories() == 0 and Humanoid.Parent == Model and Part.Parent == Model)
        -- "by calling Instance:Destroy() on them, meaning the Parent of the accessories are set to nil and locked"
        for _, Accessory in { One, Two } do
            assert(Accessory.Parent == nil and not pcall(function() Accessory.Parent = Model end))
        end
        assert(Handle.Parent == nil)
        Humanoid:RemoveAccessories()
        Instance.new("Humanoid"):RemoveAccessories()
        "##,
        0.1,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn get_message_is_blank() {
    // "This function will always return a blank string."
    assert_eq!(run(client(), r#"assert(game:GetMessage() == "")"#, 0.0), NOTHING);
    assert_eq!(run(server(), r#"assert(game:GetMessage() == "")"#, 0.0), NOTHING);
}

#[test]
fn lighting_changed_says_whether_the_sky_did() {
    let missing = run(
        client(),
        r##"
        local Lighting = game:GetService("Lighting")
        for _, Child in Lighting:GetChildren() do Child:Destroy() end
        task.wait()
        local Heard = {}
        Lighting.LightingChanged:Connect(function(...) table.insert(Heard, `{select("#", ...)} {(...)}`) end)
        local function Hears(Expected, Change)
            table.clear(Heard)
            Change()
            task.wait()
            local Got = table.concat(Heard, ", ")
            if Got ~= Expected then error(`{Got}, not {Expected}`, 2) end
        end
        -- "This event fires when a Lighting property is changed": "false for Lighting property changes"
        Hears("1 false", function() Lighting.Brightness = 7 end)
        Hears("", function() Lighting.Brightness = 7 end)
        Hears("1 false", function() Lighting.Ambient = Color3.new(1, 0, 0) end)
        Hears("1 false", function() Lighting.ClockTime = 3 end)
        -- "Changing GlobalShadows will not fire this event", "Changing fog properties FogColor, FogStart, or FogEnd will not fire this event"
        Hears("", function()
            Lighting.GlobalShadows = not Lighting.GlobalShadows
            Lighting.FogColor, Lighting.FogStart, Lighting.FogEnd = Color3.new(1, 0, 1), 5, 50
        end)
        -- "true when a Sky is added or removed, or when a Sky property other than SkyboxOrientation changes"
        local Sky = Instance.new("Sky")
        Hears("", function() Sky.StarCount = 10 end)
        Hears("1 true", function() Sky.Parent = Lighting end)
        Hears("1 true", function() Sky.StarCount = 20 end)
        -- "false for [...] SkyboxOrientation changes"
        Hears("1 false", function() Sky.SkyboxOrientation = Vector3.new(0, 90, 0) end)
        Hears("1 true", function() Sky.Parent = workspace end)
        Hears("", function() Sky.StarCount = 30 end)
        Hears("1 true", function() Sky.Parent = Lighting end)
        Hears("1 true", function() Sky:Destroy() end)
        -- "false for [...] Atmosphere property changes"
        local Atmosphere = Instance.new("Atmosphere", Lighting)
        task.wait()
        Hears("1 false", function() Atmosphere.Density = 0.9 end)
        "##,
        2.0,
    );
    assert_eq!(missing, NOTHING);
}

/// A Frame in the DataModel and what the tween methods' tests pass
const FRAME: &str = r##"
    local Frame = Instance.new("Frame")
    Frame.Parent = game:GetService("ReplicatedStorage")
    local Out, Linear = Enum.EasingDirection.Out, Enum.EasingStyle.Linear
    local To = UDim2.new(0.5, 100, 1, -40)
"##;

#[test]
fn gui_tween_methods_move_over_their_time() {
    let missing = run(
        client(),
        &(FRAME.to_string() + r##"
        local TweenService = game:GetService("TweenService")
        -- "Smoothly moves a GUI to a new UDim2 position in the specified time using the specified EasingDirection and EasingStyle"
        local Got = {}
        local function Heard(...) table.insert(Got, { select("#", ...), (...), os.clock() }) end
        local Began = os.clock()
        -- "Whether the tween will play."
        assert(Frame:TweenPosition(To, Out, Linear, 0.5, false, Heard) == true)
        assert(Frame.Position == UDim2.new(), "nothing moved yet")
        task.wait(0.25)
        local Middle = Frame.Position
        assert(Middle.X.Scale > 0.15 and Middle.X.Scale < 0.35, tostring(Middle))
        assert(math.abs(Middle.Y.Scale - Middle.X.Scale * 2) < 1e-5 and math.abs(Middle.X.Offset - Middle.X.Scale * 200) <= 1, tostring(Middle))
        assert(#Got == 0)
        task.wait(0.4)
        assert(Frame.Position == To and Frame.Size == UDim2.new())
        -- "A callback function to execute when the tween completes.", a TweenStatus "Passed as an argument to the callback function"
        assert(#Got == 1 and Got[1][1] == 1 and Got[1][2] == Enum.TweenStatus.Completed)
        assert(Got[1][3] - Began >= 0.49 and Got[1][3] - Began < 0.6, Got[1][3] - Began)

        -- "Smoothly resizes a GuiObject to a new UDim2", "Smoothly resizes and moves a GUI to a new UDim2 size and position"
        assert(Frame:TweenSize(UDim2.fromOffset(40, 60), Out, Linear, 0.2))
        task.wait(0.3)
        assert(Frame.Size == UDim2.fromOffset(40, 60) and Frame.Position == To)
        assert(Frame:TweenSizeAndPosition(UDim2.fromOffset(10, 20), UDim2.fromOffset(30, 40), Out, Linear, 0.2))
        task.wait(0.3)
        assert(Frame.Size == UDim2.fromOffset(10, 20) and Frame.Position == UDim2.fromOffset(30, 40))

        -- easingDirection "Out", easingStyle "Quad", time 1: the parameters' defaults
        Frame.Position = UDim2.new()
        assert(Frame:TweenPosition(UDim2.fromScale(1, 0)))
        task.wait(0.5)
        local Scale = Frame.Position.X.Scale
        local Low, High = TweenService:GetValue(0.45, Enum.EasingStyle.Quad, Out), TweenService:GetValue(0.55, Enum.EasingStyle.Quad, Out)
        assert(Scale > Low and Scale < High, Scale)
        task.wait(0.6)
        assert(Frame.Position == UDim2.fromScale(1, 0))
        "##),
        4.0,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn a_gui_tween_gives_way_only_to_an_override() {
    let missing = run(
        client(),
        &(FRAME.to_string() + r##"
        local Got = {}
        local function Hears(Name) return function(Status) table.insert(Got, `{Name} {Status.Name}`) end end
        assert(Frame:TweenPosition(To, Out, Linear, 0.3, false, Hears("first")))
        task.wait(0.1)
        -- "It will not play if another tween is acting on the GuiObject and the override parameter is false."
        assert(Frame:TweenPosition(UDim2.fromScale(9, 9), Out, Linear, 0.1, false, Hears("refused")) == false)
        assert(Frame:TweenPosition(UDim2.fromScale(9, 9), Out, Linear, 0.1) == false, "override is false by default")
        -- "it will return false if another tween is active and override is set to false"
        assert(Frame:TweenSize(UDim2.fromScale(9, 9), Out, Linear, 0.1) == false)
        task.wait(0.3)
        assert(Frame.Position == To and Frame.Size == UDim2.new() and table.concat(Got, ", ") == "first Completed", table.concat(Got, ", "))
        -- "Whether the tween will override an in-progress tween."; Canceled: "The tween was cancelled before completion."
        table.clear(Got)
        assert(Frame:TweenPosition(UDim2.new(), Out, Linear, 0.3, false, Hears("old")))
        task.wait(0.1)
        local From = Frame.Position
        assert(From ~= To and From ~= UDim2.new())
        assert(Frame:TweenPosition(UDim2.fromScale(3, 3), Out, Linear, 0.2, true, Hears("new")) == true)
        assert(Frame.Position == From)
        task.wait(0.4)
        assert(Frame.Position == UDim2.fromScale(3, 3) and table.concat(Got, ", ") == "old Canceled, new Completed", table.concat(Got, ", "))
        -- (no tween acts any more)
        assert(Frame:TweenPosition(To, Out, Linear, 0.1) == true)
        "##),
        3.0,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn an_override_of_another_propertys_tween_reports_itself() {
    let missing = run(
        client(),
        &(FRAME.to_string() + r##"
        assert(Frame:TweenPosition(To, Out, Linear, 0.2))
        assert(Frame:TweenSize(UDim2.fromScale(1, 1), Out, Linear, 0.1, true))
        task.wait(0.4)
        assert(Frame.Position == To and Frame.Size == UDim2.fromScale(1, 1))
        "##),
        1.0,
    );
    assert_eq!(missing, ["GuiObject.TweenSize (an override of a tween of another property) is not emulated"]);
}

#[test]
fn a_held_prompt_triggers_after_its_duration() {
    let missing = run(
        client(),
        r##"
        local Player = game:GetService("Players").LocalPlayer
        local Service = game:GetService("ProximityPromptService")
        local Prompt = Instance.new("ProximityPrompt")
        Prompt.Parent = Instance.new("Part", workspace)
        local Heard = {}
        for _, Name in { "PromptButtonHoldBegan", "PromptButtonHoldEnded", "Triggered", "TriggerEnded" } do
            (Prompt :: any)[Name]:Connect(function(...)
                assert(select("#", ...) == 1 and (...) == Player)
                table.insert(Heard, Name)
            end)
        end
        local ServiceHeard = {}
        for _, Name in { "PromptButtonHoldBegan", "PromptButtonHoldEnded", "PromptTriggered", "PromptTriggerEnded" } do
            (Service :: any)[Name]:Connect(function(...)
                assert(select("#", ...) == 2 and (...) == Prompt and select(2, ...) == Player)
                table.insert(ServiceHeard, Name)
            end)
        end
        local function Hears(Expected, ServiceExpected)
            task.wait()
            local Got, ServiceGot = table.concat(Heard, " "), table.concat(ServiceHeard, " ")
            if Got ~= Expected or ServiceGot ~= ServiceExpected then error(`{Got} / {ServiceGot}`, 2) end
            table.clear(Heard)
            table.clear(ServiceHeard)
        end
        -- "If this property has a value of 0, the proximity prompt's action triggers immediately."
        Prompt:InputHoldBegin()
        Hears("Triggered", "PromptTriggered")
        -- "when the player stops holding down the KeyboardKeyCode key/button while triggering a prompt"
        Prompt:InputHoldEnd()
        Hears("TriggerEnded", "PromptTriggerEnded")
        -- "after a specified amount of time holding the button, if HoldDuration is used"
        Prompt.HoldDuration = 0.3
        Prompt:InputHoldBegin()
        Hears("PromptButtonHoldBegan", "PromptButtonHoldBegan")
        task.wait(0.15)
        Hears("", "")
        task.wait(0.2)
        Hears("Triggered", "PromptTriggered")
        Prompt:InputHoldEnd()
        Hears("PromptButtonHoldEnded TriggerEnded", "PromptButtonHoldEnded PromptTriggerEnded")
        -- (let go early: the button wasn't held for that time)
        Prompt:InputHoldBegin()
        task.wait(0.1)
        Prompt:InputHoldEnd()
        task.wait(0.4)
        Hears("PromptButtonHoldBegan PromptButtonHoldEnded", "PromptButtonHoldBegan PromptButtonHoldEnded")
        Prompt:InputHoldEnd()
        Hears("", "")
        "##,
        3.0,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn presses_the_reference_leaves_open_report_themselves() {
    let missing = run(
        client(),
        r##"
        local Prompt = Instance.new("ProximityPrompt")
        Prompt.Triggered:Connect(function() error("triggered") end)
        Prompt:InputHoldBegin()
        Prompt.HoldDuration = 0.1
        Prompt.Parent = Instance.new("Part", workspace)
        Prompt:InputHoldBegin()
        Prompt:InputHoldBegin()
        Prompt.Enabled = false
        task.wait(0.2)
        "##,
        1.0,
    );
    assert_eq!(
        missing,
        ["a prompt that is not enabled in the Workspace", "a prompt that is held already", "a prompt that went away while held"].map(|open| format!("ProximityPrompt.InputHoldBegin ({open}) is not emulated"))
    );
}

/// A character at (6, 0, 6) and a scriptable camera 20 studs in front of the origin, looking at it
const SCENE: &str = r##"
        local Player = game:GetService("Players").LocalPlayer
        local Camera = workspace.CurrentCamera
        Camera.CameraType = Enum.CameraType.Scriptable
        Camera.CFrame = CFrame.lookAt(Vector3.new(0, 0, 20), Vector3.zero)
        local Middle = Camera.ViewportSize / 2
        local Character = Instance.new("Model")
        local Root = Instance.new("Part")
        Root.Name, Root.Anchored, Root.CanQuery = "HumanoidRootPart", true, false
        Root.Position = Vector3.new(6, 0, 6)
        Root.Parent = Character
        Character.PrimaryPart = Root
        Character.Parent = workspace
        Player.Character = Character
        local function Block(Parent)
            local Part = Instance.new("Part")
            Part.Anchored, Part.Size, Part.Position = true, Vector3.new(4, 4, 1), Vector3.zero
            Part.Parent = Parent
            return Part
        end
        local Heard = {}
        local function Hear(Object, Names, Tag)
            for _, Name in Names do
                Object[Name]:Connect(function() table.insert(Heard, (Tag or "") .. Name) end)
            end
        end
        local function Hears(Expected)
            for _ = 1, 4 do task.wait() end
            local Got = table.concat(Heard, " ")
            if Got ~= Expected then error(`"{Got}", not "{Expected}"`, 2) end
            table.clear(Heard)
        end
"##;

#[test]
fn a_click_detector_hears_the_mouse_over_its_parent() {
    let source = [SCENE, r##"
        local Model = Instance.new("Model", workspace)
        local Part = Block(Model)
        local Events = { "MouseHoverEnter", "MouseHoverLeave", "MouseClick", "RightMouseClick" }
        local Outer, Inner = Instance.new("ClickDetector", Model), Instance.new("ClickDetector")
        Hear(Outer, Events, "Outer.")
        Hear(Inner, Events, "Inner.")
        local function Click(Right, Taken)
            Button(Right, true, Taken)
            Button(Right, false, false)
        end
        -- "They work when parented to BasePart, Model, or Folder objects."
        Point(Middle.X, Middle.Y)
        Hears("Outer.MouseHoverEnter")
        Click(false, false)
        Hears("Outer.MouseClick")
        Click(true, false)
        Hears("Outer.RightMouseClick")
        -- "the action bound with ContextActionService will take priority over the click detector's events"
        Click(false, true)
        Hears("")
        -- "If multiple ClickDetectors may detect user input, only the deepest will fire events."
        Inner.Parent = Part
        Hears("Outer.MouseHoverLeave Inner.MouseHoverEnter")
        Click(false, false)
        Hears("Inner.MouseClick")
        Inner:Destroy()
        for _ = 1, 4 do task.wait() end
        table.clear(Heard)
        -- "the player's Character must be within the MaxActivationDistance of the detector"
        Outer.MaxActivationDistance = 5
        Hears("Outer.MouseHoverLeave")
        Click(false, false)
        Hears("")
        Outer.MaxActivationDistance = 32
        Hears("Outer.MouseHoverEnter")
        Point(1, 1)
        Hears("Outer.MouseHoverLeave")
        Click(false, false)
        Hears("")
        "##].concat();
    assert_eq!(run_with_hands(client(), &source, 5.0, true), NOTHING);
}

#[test]
fn a_prompt_shows_to_a_near_character_and_takes_its_key() {
    let source = [SCENE, r##"
        local Prompt = Instance.new("ProximityPrompt")
        Prompt.Style = Enum.ProximityPromptStyle.Custom
        Prompt.MaxActivationDistance = 10
        Hear(Prompt, { "PromptShown", "PromptHidden", "Triggered", "TriggerEnded" })
        Prompt.Parent = Block(workspace)
        Hears("PromptShown")
        Key("F", true)
        Key("F", false)
        Hears("")
        Key("E", true)
        Hears("Triggered")
        Key("E", false)
        Hears("TriggerEnded")
        -- "this prompt will only be shown if there is a clear path from the camera to the object"
        local Wall = Block(workspace)
        Wall.Position = Vector3.new(0, 0, 10)
        Hears("PromptHidden")
        Key("E", true)
        Key("E", false)
        Hears("")
        Prompt.RequiresLineOfSight = false
        Hears("PromptShown")
        -- "the maximum distance a Player's character can be from the ProximityPrompt for the prompt to appear"
        Root.Position = Vector3.new(40, 0, 0)
        Hears("PromptHidden")
        "##].concat();
    assert_eq!(run_with_hands(client(), &source, 5.0, true), NOTHING);
}

#[test]
fn humanoid_limbs_follow_the_rig() {
    let missing = run(
        client(),
        r##"
        local Model = Instance.new("Model", workspace)
        local Humanoid = Instance.new("Humanoid", Model)
        local function Part(Name)
            local P = Instance.new("Part", Model)
            P.Name = Name
            return P
        end
        assert(Humanoid:GetLimb(Part("Left Arm")) == Enum.Limb.LeftArm)
        assert(Humanoid:GetLimb(Part("Head")) == Enum.Limb.Head)
        assert(Humanoid:GetLimb(Part("Something")) == Enum.Limb.Unknown)
        assert(not pcall(Humanoid.GetLimb, Humanoid, Instance.new("Part", workspace)))
        "##,
        0.1,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn number_properties_keep_to_their_documented_range() {
    let missing = run(
        client(),
        r##"
        local function Clamps(Object, Name, Low, High)
            Object[Name] = High + 1000
            assert(Object[Name] == High, Name)
            Object[Name] = Low - 1000
            assert(Object[Name] == Low, Name)
        end
        Clamps(Instance.new("Humanoid"), "MaxSlopeAngle", 0, 89)
        Clamps(game:GetService("ProximityPromptService"), "MaxIndicatorsVisible", 0, 64)
        Clamps(game:GetService("UserInputService"), "MouseDeltaSensitivity", 0, 10)
        Clamps(game:GetService("StarterPlayer"), "CharacterJumpPower", 0, 1000)
        "##,
        0.1,
    );
    assert_eq!(missing, NOTHING);
}
