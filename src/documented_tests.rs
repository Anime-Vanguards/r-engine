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
