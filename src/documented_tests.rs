//! Members written from Roblox's public reference alone (create.roblox.com/docs/reference/engine/classes), each checked against the
//! sentence it follows, quoted at the check. What the reference leaves open reports itself (`missing`), which the tests check too.

use mlua::prelude::*;

use super::{
    Engine, Options, RunContext,
    client_profile::ClientProfile,
    lua::{self as engine_lua, globals::CallOutcome},
    scheduler,
};

fn client() -> Options {
    Options { mode: "play".into(), ..Options::default() }
}

/// A client whose profile has this device
fn on_device(device: serde_json::Value) -> Options {
    Options { profile: ClientProfile::from_json(&serde_json::json!({ "device": device })).unwrap(), ..client() }
}

fn server() -> Options {
    Options { mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }
}

/// Runs `source` as a script of a fresh engine, then the clock `seconds` on and the script to its end: what reported itself as not
/// emulated. A script error fails the test.
#[inline(never)]
fn run(options: Options, source: &str, seconds: f64) -> Vec<String> {
    let engine = Engine::new(options).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        super::instance::create_named(&mut state, &engine.reflection, class, "Test")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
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
fn haptic_motors_keep_what_is_set() {
    let missing = run(
        client(),
        r##"
        local Haptics = game:GetService("HapticService")
        local Pad, Large, Small = Enum.UserInputType.Gamepad1, Enum.VibrationMotor.Large, Enum.VibrationMotor.Small
        -- "or nil if SetMotor() has not been called prior"
        assert(Haptics:GetMotor(Pad, Large) == nil)
        -- "The current vibration value set to the specified UserInputType and VibrationMotor"
        Haptics:SetMotor(Pad, Large, 0.5)
        assert(Haptics:GetMotor(Pad, Large) == 0.5 and Haptics:GetMotor(Pad, Small) == nil)
        assert(Haptics:GetMotor(Enum.UserInputType.Gamepad2, Large) == nil)
        -- "Only uses the first value in the tuple"
        Haptics:SetMotor(Pad, Large, 0.25, 1)
        assert(Haptics:GetMotor(Pad, Large) == 0.25)
        -- "Returns true if the specified UserInputType supports haptic feedback": a desktop without a gamepad, a touch screen or a headset
        assert(Haptics:IsVibrationSupported(Pad) == false and Haptics:IsMotorSupported(Pad, Large) == false)
        "##,
        0.0,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn haptics_the_reference_leaves_open_report_themselves() {
    let asks = r##"
        local Haptics = game:GetService("HapticService")
        local Pad, Large = Enum.UserInputType.Gamepad1, Enum.VibrationMotor.Large
        assert(Haptics:IsVibrationSupported(Pad) == false and Haptics:IsMotorSupported(Pad, Large) == false)
        Haptics:SetMotor(Pad, Large, "x")
        assert(Haptics:GetMotor(Pad, Large) == nil)
    "##;
    assert_eq!(
        run(on_device(serde_json::json!({ "kind": "gamepad" })), asks, 0.0),
        [
            "HapticService.IsVibrationSupported (a device that may vibrate) is not emulated",
            "HapticService.IsMotorSupported (a device that may vibrate) is not emulated",
            "HapticService.SetMotor (a value that is no number) is not emulated",
        ]
    );
    // "As this service is client-side only"
    assert_eq!(
        run(server(), asks, 0.0),
        ["IsVibrationSupported", "IsMotorSupported", "SetMotor", "GetMotor"].map(|member| format!("HapticService.{member} is not emulated"))
    );
}

#[test]
fn no_vr_device_is_there_without_vr() {
    // "This method returns true if the specified UserCFrame virtual reality device (VR) is available to be listened to."
    let asks = r##"
        for _, Device in Enum.UserCFrame:GetEnumItems() do
            assert(game:GetService("VRService"):GetUserCFrameEnabled(Device) == false)
        end
    "##;
    assert_eq!(run(client(), asks, 0.0), NOTHING);
    for open in [on_device(serde_json::json!({ "inputs": { "vr": true } })), server()] {
        assert_eq!(run(open, asks, 0.0), ["VRService.GetUserCFrameEnabled is not emulated"]);
    }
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
