//! Members written from Roblox's public reference alone (create.roblox.com/docs/reference/engine/classes), each checked against the
//! sentence it follows, quoted at the check. What the reference leaves open reports itself (`missing`), which the tests check too.

#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use crate::luau::prelude::*;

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
/// it or lets it go and `Key(name, down)` a key, as a host that replays input does (world/interact.rs); `Press(button, down)`,
/// `Push(stick, x, y)`, `At(pointer, x, y)` and `Moved(code, x, y)` give the InputActions a GuiButton, a thumbstick, a pointer and a movement.
fn run_with_hands(options: Options, source: &str, seconds: f64, hands: bool) -> Vec<String> {
    run_on(Engine::new(options).expect("engine"), source, seconds, hands)
}

/// [`run_with_hands`] on an engine made already
#[inline(never)]
fn run_on(engine: std::rc::Rc<Engine>, source: &str, seconds: f64, hands: bool) -> Vec<String> {
    let lua = Lua::new().expect("VM");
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
        let point = lua.create_action(c"", move |_, input| {
            let x = LuaValue::argument::<f32>(input, 0)?;
            let y = LuaValue::argument::<f32>(input, 1)?;
            interact::pointer(&at, Some((x, y)));
            Ok(())
        });
        let at = engine.clone();
        let button = lua.create_action(c"", move |_, input| {
            let right = LuaValue::argument::<bool>(input, 0)?;
            let down = LuaValue::argument::<bool>(input, 1)?;
            let taken = LuaValue::argument::<bool>(input, 2)?;
            interact::button(&at, right, down, taken);
            Ok(())
        });
        let at = engine.clone();
        let key = lua.create_action(c"", move |_, input| {
            let name = LuaValue::argument::<String>(input, 0)?;
            let down = LuaValue::argument::<bool>(input, 1)?;
            interact::key(&at, at.reflection.enum_item("KeyCode", &name).expect("a KeyCode"), down, false);
            Ok(())
        });
        let at = engine.clone();
        let press_prompt = lua.create_action(c"", move |_, input| {
            let prompt = input.first().cloned().unwrap_or_default();
            let down = LuaValue::argument::<bool>(input, 1)?;
            interact::press_prompt(&at, engine_lua::instance_id(&prompt).expect("a ProximityPrompt"), down);
            Ok(())
        });
        let at = engine.clone();
        let draw_prompts = lua.create_action(c"", move |_, _| {
            interact::draw_prompts(&at);
            Ok(())
        });
        let record: LuaTable = engine.lua.borrow().shared.as_ref().expect("shared").raw_read(super::world::mouse::RECORD).expect("the host's record");
        let mouse = lua.create_action(c"", move |_, input| {
            let x = LuaValue::argument::<f32>(input, 0)?;
            let y = LuaValue::argument::<f32>(input, 1)?;
            record.raw_put("X", x)?;
            record.raw_put("Y", y)
        });
        use super::services::input_actions;
        let at = engine.clone();
        let press = lua.create_action(c"", move |_, input| {
            let button = input.first().cloned().unwrap_or_default();
            let down = LuaValue::argument::<bool>(input, 1)?;
            input_actions::deliver_button(&at, engine_lua::instance_id(&button).expect("a GuiButton"), down);
            Ok(())
        });
        let code = |engine: &Engine, name: &str| engine.reflection.enum_item("KeyCode", name).expect("a KeyCode");
        let at = engine.clone();
        let push = lua.create_action(c"", move |_, input| {
            let stick = LuaValue::argument::<String>(input, 0)?;
            let x = LuaValue::argument::<f32>(input, 1)?;
            let y = LuaValue::argument::<f32>(input, 2)?;
            input_actions::deliver_stick(&at, code(&at, &stick), [x, y]);
            Ok(())
        });
        let at = engine.clone();
        let at_point = lua.create_action(c"", move |_, input| {
            let pointer = LuaValue::argument::<String>(input, 0)?;
            let x = LuaValue::argument::<f32>(input, 1)?;
            let y = LuaValue::argument::<f32>(input, 2)?;
            input_actions::deliver_position(&at, code(&at, &pointer), [x, y]);
            Ok(())
        });
        let at = engine.clone();
        let moved = lua.create_action(c"", move |_, input| {
            let what = LuaValue::argument::<String>(input, 0)?;
            let x = LuaValue::argument::<f32>(input, 1)?;
            let y = LuaValue::argument::<f32>(input, 2)?;
            input_actions::deliver_motion(&at, code(&at, &what), [x, y]);
            Ok(())
        });
        let at = engine.clone();
        let device = lua.create_action(c"", move |_, input| {
            let name = LuaValue::argument::<String>(input, 0)?;
            let down = LuaValue::argument::<bool>(input, 1)?;
            input_actions::deliver(&at, code(&at, &name), down);
            Ok(())
        });
        let at = engine.clone();
        let wheel = lua.create_action(c"", move |_, input| {
            let notches = LuaValue::argument::<f64>(input, 0)?;
            input_actions::deliver_wheel(&at, notches);
            Ok(())
        });
        for (name, function) in [("Device", device), ("Wheel", wheel), ("Moved", moved), ("Point", point), ("Button", button), ("Key", key), ("Mouse", mouse), ("Press", press), ("Push", push), ("At", at_point), ("PressPrompt", press_prompt), ("DrawPrompts", draw_prompts)] {
            env.raw_put(name, function.unwrap()).unwrap();
        }
    }
    let function = lua.load_in("=Test", source, &env).expect("compile");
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
        -- "Changing fog properties FogColor, FogStart, or FogEnd will not fire this event"
        Hears("", function()
            Lighting.FogColor, Lighting.FogStart, Lighting.FogEnd = Color3.new(1, 0, 1), 5, 50
        end)
        -- (GlobalShadows fires, the page's "Changing GlobalShadows will not fire this event" aside: Studio 0.751, the docs_lighting probe)
        Hears("1 false", function() Lighting.GlobalShadows = not Lighting.GlobalShadows end)
        -- (a Sky added fires twice: Studio 0.751, the events_fired probe)
        -- "true when a Sky is added or removed, or when a Sky property other than SkyboxOrientation changes"
        local Sky = Instance.new("Sky")
        Hears("", function() Sky.StarCount = 10 end)
        Hears("1 true, 1 true", function() Sky.Parent = Lighting end)
        Hears("1 true", function() Sky.StarCount = 20 end)
        -- "false for [...] SkyboxOrientation changes"
        Hears("1 false", function() Sky.SkyboxOrientation = Vector3.new(0, 90, 0) end)
        Hears("1 true", function() Sky.Parent = workspace end)
        Hears("", function() Sky.StarCount = 30 end)
        Hears("1 true, 1 true", function() Sky.Parent = Lighting end)
        Hears("1 true", function() Sky:Destroy() end)
        -- (an Atmosphere's changes fire nothing, the page's "false for [...] Atmosphere property changes" aside: Studio 0.751, the
        -- docs_lighting probe)
        local Atmosphere = Instance.new("Atmosphere", Lighting)
        task.wait()
        Hears("", function() Atmosphere.Density = 0.9 end)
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
    let source = [SCENE, r##"
        local Service = game:GetService("ProximityPromptService")
        local Prompt = Instance.new("ProximityPrompt")
        -- (Custom: the game draws it; Roblox's own prompt UI is not drawn, and says so)
        Prompt.Style = Enum.ProximityPromptStyle.Custom
        local Shown = false
        Prompt.PromptShown:Connect(function() Shown = true end)
        Prompt.Parent = Block(workspace)
        -- (a prompt that is not shown yet is not pressed: Studio 0.751 heard nothing from a press in the frame it was made)
        local Early = 0
        local EarlyConnection = Prompt.Triggered:Connect(function() Early += 1 end)
        Prompt:InputHoldBegin()
        Prompt:InputHoldEnd()
        for _ = 1, 30 do
            if Shown then break end
            task.wait()
        end
        assert(Shown, "the prompt never showed")
        assert(Early == 0, "a prompt not shown yet was pressed")
        EarlyConnection:Disconnect()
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
        -- (Studio 0.751 ends the hold just before it triggers, and at the release only the trigger)
        Hears("PromptButtonHoldEnded Triggered", "PromptButtonHoldEnded PromptTriggered")
        Prompt:InputHoldEnd()
        Hears("TriggerEnded", "PromptTriggerEnded")
        -- (let go early: the button wasn't held for that time)
        Prompt:InputHoldBegin()
        task.wait(0.1)
        Prompt:InputHoldEnd()
        task.wait(0.4)
        Hears("PromptButtonHoldBegan PromptButtonHoldEnded", "PromptButtonHoldBegan PromptButtonHoldEnded")
        Prompt:InputHoldEnd()
        Hears("", "")
        "##].concat();
    assert_eq!(run(client(), &source, 3.0), NOTHING);
}

#[test]
fn presses_the_reference_leaves_open_report_themselves() {
    let source = [SCENE, r##"
        local Prompt = Instance.new("ProximityPrompt")
        Prompt.Style = Enum.ProximityPromptStyle.Custom
        Prompt.Triggered:Connect(function() error("triggered") end)
        Prompt:InputHoldBegin()
        Prompt.HoldDuration = 0.1
        local Shown = false
        Prompt.PromptShown:Connect(function() Shown = true end)
        Prompt.Parent = Block(workspace)
        for _ = 1, 30 do
            if Shown then break end
            task.wait()
        end
        Prompt:InputHoldBegin()
        Prompt:InputHoldBegin()
        Prompt.Enabled = false
        task.wait(0.2)
        "##].concat();
    let missing = run(client(), &source, 1.0);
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

/// As r-interface's play session "a held Tool and the detectors under the mouse" has it from Roblox
#[test]
fn a_held_tool_keeps_the_mouse_from_the_detectors() {
    let source = [SCENE, r##"
        local Part = Block(workspace)
        local Detector, Drag = Instance.new("ClickDetector", Part), Instance.new("DragDetector")
        Hear(Detector, { "MouseHoverEnter", "MouseHoverLeave", "MouseClick", "RightMouseClick" })
        Hear(Drag, { "DragStart", "DragEnd" })
        local Tool = Instance.new("Tool")
        Tool.RequiresHandle = false
        local function Click(Right)
            Button(Right, true, false)
            Button(Right, false, false)
        end
        Tool.Parent = Character
        Point(Middle.X, Middle.Y)
        Click(false)
        Click(true)
        Point(1, 1)
        Hears("")
        Tool.Enabled, Tool.ManualActivationOnly = false, true
        Point(Middle.X, Middle.Y)
        Click(false)
        Point(1, 1)
        Hears("")
        Tool.Parent = nil
        Point(Middle.X, Middle.Y)
        Hears("MouseHoverEnter")
        -- (taken up over the detector: the mouse goes and comes back unheard, and is still on it when the Tool is put away)
        Tool.Parent = Character
        Hears("")
        Point(1, 1)
        Hears("")
        Point(Middle.X, Middle.Y)
        Hears("")
        Tool.Parent = nil
        Hears("")
        Click(false)
        Hears("MouseClick")
        Point(1, 1)
        Hears("MouseHoverLeave")
        Detector:Destroy()
        Drag.RunLocally, Drag.Parent = true, Part
        Tool.Parent = Character
        Point(Middle.X, Middle.Y)
        Click(false)
        Hears("")
        Tool.Parent = nil
        Click(false)
        Hears("DragStart DragEnd")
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
fn a_drawn_prompt_takes_a_click_where_it_is_clickable() {
    let source = [SCENE, r##"
        DrawPrompts()
        local Prompt = Instance.new("ProximityPrompt")
        Prompt.MaxActivationDistance = 10
        Hear(Prompt, { "PromptShown", "PromptHidden", "PromptButtonHoldBegan", "PromptButtonHoldEnded", "Triggered", "TriggerEnded" })
        Prompt.Parent = Block(workspace)
        Hears("PromptShown")
        -- "Whether the prompt can be activated by clicking/tapping on the prompt UI"
        PressPrompt(Prompt, true)
        Hears("Triggered")
        PressPrompt(Prompt, false)
        Hears("TriggerEnded")
        -- "When set to false, the prompt cannot be activated by click/tap except on mobile"
        -- (a shown prompt keeps the value it was shown with: Studio 0.751 play tests, parity/play_probe_074 and play_probe_104)
        Prompt.ClickablePrompt = false
        PressPrompt(Prompt, true)
        PressPrompt(Prompt, false)
        Hears("Triggered TriggerEnded")
        Prompt.Enabled = false
        Hears("PromptHidden")
        Prompt.Enabled = true
        Hears("PromptShown")
        PressPrompt(Prompt, true)
        PressPrompt(Prompt, false)
        Hears("")
        Prompt.Enabled = false
        Hears("PromptHidden")
        Prompt.ClickablePrompt = true
        Prompt.Enabled = true
        Hears("PromptShown")
        -- a hold by the pointer, as by the key: "after a specified amount of time holding the button"
        Prompt.HoldDuration = 0.3
        PressPrompt(Prompt, true)
        Hears("PromptButtonHoldBegan")
        task.wait(0.4)
        Hears("PromptButtonHoldEnded Triggered")
        PressPrompt(Prompt, false)
        Hears("TriggerEnded")
        -- (a script's hold is not the pointer's to let go)
        Prompt:InputHoldBegin()
        Hears("PromptButtonHoldBegan")
        PressPrompt(Prompt, false)
        Hears("")
        Prompt:InputHoldEnd()
        Hears("PromptButtonHoldEnded")
        -- (a prompt that hides while the pointer holds it is let go)
        PressPrompt(Prompt, true)
        Hears("PromptButtonHoldBegan")
        Root.Position = Vector3.new(40, 0, 0)
        Hears("PromptButtonHoldEnded PromptHidden")
        -- (a prompt that is not shown takes no press)
        PressPrompt(Prompt, true)
        PressPrompt(Prompt, false)
        Hears("")
        "##].concat();
    assert_eq!(run_with_hands(client(), &source, 5.0, true), NOTHING, "drawn by the host: no note that the prompt UI is not drawn");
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
fn an_editable_mesh_stops_at_its_limits_and_a_fixed_one_is_not_cleared() {
    let missing = run(
        client(),
        r##"
        local AssetService = game:GetService("AssetService")
        local Attr = Enum.MeshAttribute
        -- "a limit of 60,000 vertices and 20,000 triangles"; "each quad counts as 2 triangles toward this limit"
        local Mesh = AssetService:CreateEditableMesh()
        Mesh:BatchAdd(Attr.Vertex, table.create(59999, Vector3.zero))
        assert(not pcall(Mesh.BatchAdd, Mesh, Attr.Vertex, { Vector3.zero, Vector3.zero }))
        Mesh:AddVertex(Vector3.one)
        assert(not pcall(Mesh.AddVertex, Mesh, Vector3.one))
        assert(#Mesh:GetVertices() == 60000)
        Mesh:Destroy()

        local Full = AssetService:CreateEditableMesh()
        local A, B, C, D = table.unpack(Full:BatchAdd(Attr.Vertex, { Vector3.zero, Vector3.xAxis, Vector3.one, Vector3.yAxis }))
        local Quads = Full:BatchAdd(Attr.Face, table.create(9999, { A, B, C, D }))
        Full:AddTriangle(A, B, C)
        assert(not pcall(Full.AddFace, Full, A, B, C, D), "a quad at 19,999")
        Full:AddTriangle(A, B, C)
        assert(not pcall(Full.AddTriangle, Full, A, B, C), "a triangle at 20,000")
        Full:RemoveFace(Quads[1])
        Full:AddFace(A, B, C, D)
        assert(not pcall(Full.AddTriangle, Full, A, B, C), "full again")
        Full:Destroy()

        local Source = AssetService:CreateEditableMesh()
        Source:AddTriangle(Source:AddVertex(Vector3.zero), Source:AddVertex(Vector3.xAxis), Source:AddVertex(Vector3.yAxis))
        local Fixed = AssetService:CreateEditableMeshAsync(Content.fromObject(Source))
        assert(not pcall(Fixed.Clear, Fixed) and #Fixed:GetFaces() == 1, "cannot be called on a fixed-size mesh")
        Source:Clear()
        assert(#Source:GetFaces() == 0)
        "##,
        1.0,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn editable_mesh_batches_keep_to_one_kind_and_one_length() {
    let missing = run(
        client(),
        r##"
        local Attr = Enum.MeshAttribute
        local Mesh = game:GetService("AssetService"):CreateEditableMesh()
        local V = Mesh:BatchAdd(Attr.Vertex, { Vector3.zero, Vector3.xAxis, Vector3.yAxis })
        local N = Mesh:BatchAdd(Attr.Normal, { Vector3.xAxis })
        local K = Mesh:BatchAdd(Attr.Color, { Color3.new(1, 0, 0), Color3.new(0, 0, 1) }, { 1, 0 })
        -- "{Color3}, {number}"; "The second is nil for all attribute types except color"
        local Colors, Alphas = Mesh:BatchGetValues(K)
        assert(Colors[2] == Color3.new(0, 0, 1) and Alphas[1] == 1 and Alphas[2] == 0)
        local _, None = Mesh:BatchGetValues(V)
        assert(None == nil)
        assert(not pcall(Mesh.BatchGetValues, Mesh, { V[1], N[1] }), "mixed ids")
        assert(not pcall(Mesh.BatchSetValues, Mesh, { V[1], N[1] }, { Vector3.one, Vector3.one }), "mixed ids written")
        assert(not pcall(Mesh.BatchSetValues, Mesh, V, { Vector3.one }), "lengths")
        assert(not pcall(Mesh.BatchSetValues, Mesh, K, { Color3.new(), 0.5 }), "mixed values")
        assert(Mesh:GetPosition(V[1]) == Vector3.zero and Mesh:GetColor(K[1]) == Color3.new(1, 0, 0), "nothing written")
        -- "Pass nil for normal IDs to reset each normal to auto-computed values"
        local Face = Mesh:AddTriangle(V[1], V[2], V[3])
        local Corners = Mesh:GetFaceNormals(Face)
        Mesh:BatchSetValues(Corners, { Vector3.xAxis, Vector3.xAxis, Vector3.xAxis })
        assert(Mesh:GetNormal(Corners[1]) == Vector3.xAxis)
        Mesh:BatchSetValues(Corners, nil)
        assert(Mesh:GetNormal(Corners[1]) == Vector3.zAxis)
        assert(not pcall(Mesh.BatchSetValues, Mesh, V, nil), "only normals are reset")
        -- "batching still applies updates to all elements before the invalid ID, then stops"
        local Gone = Mesh:AddVertex(Vector3.zero)
        Mesh:RemoveUnused()
        pcall(Mesh.BatchSetValues, Mesh, { V[1], Gone, V[2] }, { Vector3.one, Vector3.one, Vector3.one })
        assert(Mesh:GetPosition(V[1]) == Vector3.one and Mesh:GetPosition(V[2]) == Vector3.xAxis)

        -- AddBone: "ParentId", an "Optional bone ID of the new bone's parent"; "An error is thrown if ... the parent ID is invalid"
        local Root = Mesh:AddBone({ Name = "root", CFrame = CFrame.identity, Virtual = true })
        local Child = Mesh:AddBone({ Name = "child", CFrame = CFrame.identity, Virtual = true, ParentId = Root })
        assert(Mesh:GetBoneParent(Child) == Root and Mesh:GetBoneParent(Root) == 0)
        assert(not pcall(Mesh.AddBone, Mesh, { Name = "lost", CFrame = CFrame.identity, Virtual = true, ParentId = V[1] }))
        -- "corrective poses that operate on both left and right action units are not currently expressible"
        local Unit = Enum.FacsActionUnit
        assert(not pcall(Mesh.SetFacsCorrectivePose, Mesh, { Unit.LeftCheekPuff, Unit.RightEyeClosed }, { Root }, { CFrame.new(1, 0, 0) }))
        Mesh:SetFacsCorrectivePose({ Unit.LeftCheekPuff, Unit.LeftEyeClosed }, { Root }, { CFrame.new(1, 0, 0) })
        "##,
        1.0,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn an_editable_image_is_made_from_an_object_or_opaque_content() {
    let missing = run(
        client(),
        r##"
        local AssetService = game:GetService("AssetService")
        local Picture = AssetService:CreateEditableImage({ Size = Vector2.new(2, 3) })
        Picture:DrawRectangle(Vector2.zero, Vector2.new(1, 3), Color3.new(1, 0, 0), 0, Enum.ImageCombineType.Overwrite)
        local function Pixels(Image) return buffer.tostring(Image:ReadPixelsBuffer(Vector2.zero, Image.Size)) end
        local Before = Pixels(Picture)
        local Copy = AssetService:CreateEditableImageAsync(Content.fromObject(Picture))
        local _, Opaque = AssetService:CreateDataModelContentAsync(Content.fromObject(Picture))
        Picture:DrawRectangle(Vector2.zero, Vector2.new(2, 3), Color3.new(0, 1, 0), 0, Enum.ImageCombineType.Overwrite)
        assert(Copy ~= Picture and Copy.Size == Vector2.new(2, 3) and Pixels(Copy) == Before, "an object's copy")
        local Again = AssetService:CreateEditableImageAsync(Opaque)
        assert(Again.Size == Vector2.new(2, 3) and Pixels(Again) == Before, "an opaque content's image")
        -- CreateDecalAsync: "at least one must be provided"; "Asset IDs, URI-based content, and Content.none are not accepted"
        assert(not pcall(AssetService.CreateDecalAsync, AssetService, {}))
        assert(not pcall(AssetService.CreateDecalAsync, AssetService, { TextureContent = Content.fromUri("rbxassetid://1") }))
        local Decal = AssetService:CreateDecalAsync({ TextureContent = Content.fromObject(Copy), NormalMapContent = Content.fromObject(Again) })
        assert(Decal.Parent == nil and Decal.TextureContent.Object == Copy and Decal.NormalMapContent.Object == Again)
        "##,
        1.0,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn a_collection_can_be_switched_off_and_walked() {
    let missing = run(
        client(),
        r##"
        local CollectionService = game:GetService("CollectionService")
        local Folder = Instance.new("Folder", workspace)
        for Index = 1, 3 do
            local Part = Instance.new("Part", Folder)
            Part.Name = "P" .. Index
            Part:AddTag("Walked")
        end
        local Found = CollectionService:CreateCollection(".Walked", Folder)
        local Names = {}
        Found:ForEach(function(Item) table.insert(Names, Item.Name) end)
        table.sort(Names)
        assert(table.concat(Names, " ") == "P1 P2 P3", table.concat(Names, " "))
        -- Enabled false lets the members go, true finds them again
        Found.Enabled = false
        assert(not Found.Enabled and Found:GetCount() == 0)
        Found.Enabled = true
        assert(Found.Enabled and Found:GetCount() == 3)
        "##,
        1.0,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn an_invoke_waits_for_its_callback_and_debris_holds_a_thousand() {
    let missing = run(
        client(),
        r##"
        -- "Invocations will yield until this callback is found"
        local Function = Instance.new("BindableFunction")
        local Answer
        task.spawn(function() Answer = Function:Invoke(2) end)
        task.wait()
        assert(Answer == nil)
        Function.OnInvoke = function(Number) return Number * 2 end
        task.wait()
        assert(Answer == 4, "the waiting call")
        -- "the oldest debris will be destroyed instantly to make room"
        local Items = {}
        for Index = 1, 1001 do
            Items[Index] = Instance.new("Folder", workspace)
            game:GetService("Debris"):AddItem(Items[Index], 1000)
        end
        assert(Items[1].Parent == nil and Items[2].Parent == workspace and Items[1001].Parent == workspace)
        "##,
        1.0,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn properties_keep_to_what_their_pages_say() {
    let missing = run(
        client(),
        r##"
        -- BaseScript.Disabled is "the similar but opposite" property of Enabled
        local Script = Instance.new("LocalScript")
        Script.Enabled = false
        assert(Script.Disabled)
        Script.Disabled = false
        assert(Script.Enabled)
        -- a maximum below the minimum "will be increased to" it, a minimum above the maximum "decreased to" it
        local Player = game:GetService("Players").LocalPlayer
        Player.CameraMaxZoomDistance = 20
        Player.CameraMinZoomDistance = 30
        assert(Player.CameraMinZoomDistance == 20)
        Player.CameraMaxZoomDistance = 5
        assert(Player.CameraMaxZoomDistance == 20)
        -- "cannot be set to nil. Attempting to do so will revert it to its previous value"
        local Camera, Part = workspace.CurrentCamera, Instance.new("Part", workspace)
        Camera.CameraSubject = Part
        Camera.CameraSubject = nil
        assert(Camera.CameraSubject == Part)
        -- "the Keyframe with the highest Time property, determines the length"
        local Sequence = Instance.new("KeyframeSequence")
        for _, Time in { 0.5, 2, 1 } do
            Instance.new("Keyframe", Sequence).Time = Time
        end
        assert(Sequence.Length == 2)
        -- (Studio 0.751 refuses 200,000 characters and more, with its own message: studio_instance_errors.luau, docs_string_value.luau's server)
        local Value = Instance.new("StringValue")
        Value.Value = string.rep("a", 199999)
        local Ok, Problem = pcall(function() Value.Value = string.rep("a", 200000) end)
        assert(not Ok and Problem == "Unable to assign property Value. Provided string length (200000) is greater than or equal to max length (200000)", Problem)
        assert(#Value.Value == 199999)
        "##,
        1.0,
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
        -- ("between 0° and 89°"; Studio keeps up to 89.9: tools/parity/probes/studio_property_limits.luau)
        Clamps(Instance.new("Humanoid"), "MaxSlopeAngle", 0, 89.9000015258789)
        Clamps(game:GetService("ProximityPromptService"), "MaxIndicatorsVisible", 0, 64)
        Clamps(game:GetService("UserInputService"), "MouseDeltaSensitivity", 0, 10)
        -- (StarterPlayer.CharacterJumpPower keeps any number, the reference's 0 to 1000 aside: a Studio 0.751 play test's client
        -- reads 2000 and -5 back, tools/parity/probes/studio_players_defaults.luau)
        local Starter = game:GetService("StarterPlayer")
        Starter.CharacterJumpPower = 2000
        assert(Starter.CharacterJumpPower == 2000)
        Starter.CharacterJumpPower = -5
        assert(Starter.CharacterJumpPower == -5)
        -- (a Sound passes over not-a-number, but one it only shows is read only whatever is written)
        local Sound = Instance.new("Sound")
        Sound.PlaybackSpeed = 1.5
        Sound.PlaybackSpeed = 0 / 0
        assert(Sound.PlaybackSpeed == 1.5)
        for _, Name in { "TimeLength", "PlaybackLoudness" } do
            local Ok, Problem = pcall(function() Sound[Name] = 0 / 0 end)
            assert(not Ok and Problem == `Unable to assign property {Name}. Property is read only`, Problem)
        end
        "##,
        0.1,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn terrain_fills_a_cylinder_and_an_empty_text_removes_a_locale() {
    let missing = run(
        client(),
        r##"
        local Terrain = workspace.Terrain
        Terrain:FillCylinder(CFrame.new(0, 10, 0), 16, 8, Enum.Material.Grass)
        local Materials, Occupancy = Terrain:ReadVoxels(Region3.new(Vector3.new(-12, 0, -12), Vector3.new(12, 20, 12)), 4)
        local Size = Materials.Size
        local X, Y, Z = Size.X // 2, Size.Y // 2 + 1, Size.Z // 2
        assert(Materials[X][Y][Z] == Enum.Material.Grass and Occupancy[X][Y][Z] == 1)
        assert(Materials[1][Y][1] == Enum.Material.Air, "a corner is outside the round")

        local Table = Instance.new("LocalizationTable")
        Table:SetEntries({ { Key = "a", Source = "A", Context = "", Example = "", Values = { es = "Uno", fr = "Un" } } })
        Table:SetEntryValue("a", "", "", "es", "")
        local Values = Table:GetEntries()[1].Values
        assert(Values.es == nil and Values.fr == "Un")
        "##,
        1.0,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn the_mouse_looks_through_the_local_character() {
    let source = [SCENE, r##"
        local Wall = Block(workspace)
        Wall.Size = Vector3.new(12, 12, 1)
        local Pointer = Player:GetMouse()
        Mouse(Middle.X, Middle.Y)
        task.wait()
        assert(Pointer.Target == Wall)
        -- "Note that the Character of the Players.LocalPlayer is ignored by the mouse automatically."
        Root.Size, Root.Position = Vector3.new(12, 12, 1), Vector3.new(0, 0, 6)
        task.wait()
        assert(Pointer.Target == Wall, tostring(Pointer.Target))
        assert(math.abs(Pointer.Hit.Position.Z - 0.5) < 0.01, tostring(Pointer.Hit))
        Player.Character = nil
        assert(Pointer.Target == Root, tostring(Pointer.Target))
        "##].concat();
    assert_eq!(run_with_hands(client(), &source, 1.0, true), NOTHING);
}

#[test]
fn backspace_drops_the_tools_that_may_be_dropped() {
    let source = [SCENE, r##"
        Instance.new("Humanoid", Character)
        local Kept, Dropped = Instance.new("Tool"), Instance.new("Tool")
        Kept.CanBeDropped = false
        Kept.Parent, Dropped.Parent = Character, Character
        Key("Backspace", true)
        Key("Backspace", false)
        -- "If true, when the backspace button is pressed, the tool will be parented to Workspace and removed from the player's
        -- Backpack. If false, nothing will happen when backspace is pressed, and the tool will remain equipped."
        assert(Dropped.Parent == workspace and Kept.Parent == Character)
        "##].concat();
    assert_eq!(run_with_hands(client(), &source, 1.0, true), NOTHING);
}

#[test]
fn haptic_motors_and_touchpads_keep_what_a_client_sets() {
    let missing = run(
        client(),
        r##"
        local Haptics, VR = game:GetService("HapticService"), game:GetService("VRService")
        local Pad, Large = Enum.UserInputType.Gamepad1, Enum.VibrationMotor.Large
        -- "This will not return anything if HapticService:SetMotor() has not been called prior."
        assert(Haptics:GetMotor(Pad, Large) == nil)
        Haptics:SetMotor(Pad, Large, 0.5)
        -- (no gamepad is connected: Studio 0.751.630 answers 0, its recording of docs_input_play_2)
        assert(Haptics:GetMotor(Pad, Large) == 0 and Haptics:GetMotor(Pad, Enum.VibrationMotor.Small) == nil)

        local Seen = {}
        VR.TouchpadModeChanged:Connect(function(Which, Mode) table.insert(Seen, Which.Name .. " " .. Mode.Name) end)
        VR.NavigationRequested:Connect(function(At, From) table.insert(Seen, `{At.X} {From.Name}`) end)
        VR:SetTouchpadMode(Enum.VRTouchpad.Left, Enum.VRTouchpadMode.ABXY)
        VR:SetTouchpadMode(Enum.VRTouchpad.Left, Enum.VRTouchpadMode.ABXY)
        assert(VR:GetTouchpadMode(Enum.VRTouchpad.Left) == Enum.VRTouchpadMode.ABXY)
        assert(VR:GetTouchpadMode(Enum.VRTouchpad.Right) ~= Enum.VRTouchpadMode.ABXY)
        VR:RequestNavigation(CFrame.new(3, 0, 0), Enum.UserCFrame.LeftHand)
        task.wait()
        -- "Fires if the VRTouchpadMode of a VRTouchpad is changed"; "It fires with a CFrame coordinate and the specified UserCFrame"
        assert(table.concat(Seen, ",") == "Left ABXY,3 LeftHand", table.concat(Seen, ","))
        "##,
        1.0,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn an_r15_body_part_gives_its_joints_to_the_one_that_replaces_it() {
    let missing = run(
        client(),
        r##"
        local Model = Instance.new("Model", workspace)
        local Humanoid = Instance.new("Humanoid", Model)
        Humanoid.RigType = Enum.HumanoidRigType.R15
        local function Part(Name, Parent)
            local Made = Instance.new("Part")
            Made.Name, Made.Anchored, Made.Parent = Name, true, Parent
            return Made
        end
        local Shin, Old = Part("LeftLowerLeg", Model), Part("LeftFoot", Model)
        Old.CFrame = CFrame.new(3, 4, 5)
        local Ankle = Instance.new("Motor6D")
        Ankle.Name, Ankle.Part0, Ankle.Part1, Ankle.Parent = "LeftAnkle", Shin, Old, Old
        local Foot = Part("LeftFoot")
        -- "returns false if the specified body part could not be found in the character"; "Unknown will fail"
        assert(Humanoid:ReplaceBodyPartR15(Enum.BodyPartR15.RightFoot, Foot) == false)
        assert(Humanoid:ReplaceBodyPartR15(Enum.BodyPartR15.Unknown, Foot) == false)
        assert(Humanoid:ReplaceBodyPartR15(Enum.BodyPartR15.LeftFoot, Foot) == true)
        assert(Foot.Parent == Model and Old.Parent == nil and Foot.Position == Vector3.new(3, 4, 5))
        assert(Ankle.Part0 == Shin and Ankle.Part1 == Foot and Ankle.Parent == Foot)
        "##,
        0.1,
    );
    assert_eq!(missing, NOTHING);
}

/// The new part is sized by the body's scales from the size it came with, and an upgraded rig's joint goes to it (Studio 0.751, client
/// and server: studio_scale_to_kept "replace").
#[test]
fn a_replaced_body_part_takes_the_bodys_scale() {
    let missing = run(
        // (a body takes a scale value written to it in the Humanoid's step)
        Options { physics: true, ..client() },
        r##"
        local Model = game:GetService("Players"):CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
        Model.Parent = workspace
        Model.Humanoid.HeadScale.Value = 1.5
        task.wait()
        local Old, New = Model.Head, Instance.new("Part")
        New.Name, New.Size = "Head", Old.OriginalSize.Value
        local Held = Instance.new("Attachment")
        Held.Name, Held.Position, Held.Parent = "NeckRigAttachment", Old.NeckRigAttachment.OriginalPosition.Value, New
        local Want, At = Old.Size, Old.NeckRigAttachment.Position
        assert(Model.Humanoid:ReplaceBodyPartR15(Enum.BodyPartR15.Head, New))
        assert((New.Size - Want).Magnitude < 1e-5 and New.OriginalSize.Value ~= New.Size, tostring(New.Size))
        assert((Held.Position - At).Magnitude < 1e-5, tostring(Held.Position))
        local Neck = Model:FindFirstChild("Neck", true)
        assert(Neck and Neck.Parent == New, "the joint went with the old head")
        if Neck:IsA("AnimationConstraint") then assert(Neck.Attachment1 == Held) end
        "##,
        0.2,
    );
    assert_eq!(missing, NOTHING);
}

/// After replacing a foot the other leg's pivots move only when the correction is large enough (studio_scale_to_kept).
#[test]
fn a_replaced_foot_levels_the_legs_at_the_current_scale() {
    let missing = run(
        Options { physics: true, ..client() },
        r##"
        for _, scale in { 1, 2 } do
            local model = game:GetService("Players"):CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
            local foot = model.LeftFoot:Clone()
            for _, item in foot:GetDescendants() do
                if item:IsA("JointInstance") or item:IsA("Constraint") or item:IsA("Vector3Value") then item:Destroy() end
            end
            model.HumanoidRootPart.Anchored, model.Parent = true, workspace
            model:ScaleTo(scale)
            model.Head.Size = Vector3.one
            assert(model.Humanoid:ReplaceBodyPartR15(Enum.BodyPartR15.LeftFoot, foot))
            assert(model.Head.Size == Vector3.one)
            local height = model.Humanoid.HipHeight
            assert(height == (if scale == 1 then 2.1924231052398682 else 4.403302192687988), tostring(height))
            model:Destroy()
        end
        "##,
        0.2,
    );
    assert_eq!(missing, NOTHING);
}

/// A scale value written before the body comes into the Workspace sizes it there, an anchored body too (Studio 0.751, client and
/// server: studio_scale_to_kept "head").
#[test]
fn a_body_takes_a_scale_written_before_it_came_in() {
    let missing = run(
        Options { physics: true, ..client() },
        r##"
        for _, Anchored in { true, false } do
            local Model = game:GetService("Players"):CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
            for _, Part in Model:GetChildren() do
                if Part:IsA("BasePart") then Part.Anchored = Anchored end
            end
            local Before, Torso = Model.Head.Size, Model.UpperTorso.Size
            Model.Humanoid.HeadScale.Value = 0.95
            Model.Parent = workspace
            task.wait() task.wait()
            assert((Model.Head.Size - Before * 0.95).Magnitude < 1e-5, `anchored {Anchored}: {Model.Head.Size} of {Before}`)
            assert((Model.UpperTorso.Size - Torso).Magnitude < 1e-5, tostring(Model.UpperTorso.Size))
            Model:Destroy()
        end
        "##,
        0.3,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn a_rig_is_joined_from_its_attachments() {
    let missing = run(
        Options { physics: true, ..client() },
        r##"
        local Model = Instance.new("Model")
        local Humanoid = Instance.new("Humanoid", Model)
        Humanoid.RigType = Enum.HumanoidRigType.R15
        local function Part(Name, Attachments)
            local Made = Instance.new("Part")
            Made.Name, Made.Anchored = Name, true
            for Attachment, At in Attachments do
                local Held = Instance.new("Attachment")
                Held.Name, Held.CFrame, Held.Parent = Attachment, CFrame.new(0, At, 0), Made
            end
            Made.Parent = Model
            return Made
        end
        Part("HumanoidRootPart", { RootRigAttachment = -0.5 })
        Part("LowerTorso", { RootRigAttachment = 0.2, WaistRigAttachment = 0.4, Other = 1 })
        Part("UpperTorso", { WaistRigAttachment = -0.8, Other = 2 })
        Model.Parent = workspace
        Humanoid:BuildRigFromAttachments()
        Humanoid:BuildRigFromAttachments()
        local Joints = {}
        for _, Joint in Model:GetDescendants() do
            if Joint:IsA("Motor6D") then
                table.insert(Joints, `{Joint.Name} {Joint.Part0} {Joint.Part1} {string.format("%.1f", Joint.C0.Y - Joint.C1.Y)}`)
            end
        end
        table.sort(Joints)
        -- "Using those two attachments, a Motor6D joint is generated based on the parts associated with the two attachments and the
        -- CFrame of the attachments."
        local Got = table.concat(Joints, ";")
        assert(Got == "Root HumanoidRootPart LowerTorso -0.7;Waist LowerTorso UpperTorso 1.2", Got)
        "##,
        0.1,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn auto_play_starts_an_audio_player_the_first_time_it_enters_only() {
    let missing = run(
        client(),
        r##"
        -- "Denotes whether this AudioPlayer starts playing as soon as it enters the DataModel for the first time."
        local Player = Instance.new("AudioPlayer")
        Player.AutoPlay = true
        Player.Parent = workspace
        task.wait()
        assert(Player.IsPlaying, "the first time")
        Player:Stop()
        Player.Parent = nil
        Player.Parent = workspace
        task.wait()
        assert(not Player.IsPlaying, "a second time")
        "##,
        0.2,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn an_emote_the_description_does_not_have_errors() {
    let missing = run(
        client(),
        r##"
        local Humanoid = Instance.new("Humanoid", Instance.new("Model", workspace))
        -- "If the emote could not be played because the emoteName is not found in the HumanoidDescription, this method will give an error."
        assert(not pcall(Humanoid.PlayEmoteAsync, Humanoid, "Salute"))
        Instance.new("HumanoidDescription", Humanoid)
        assert(not pcall(Humanoid.PlayEmoteAsync, Humanoid, "Salute"))
        "##,
        0.1,
    );
    assert_eq!(missing, NOTHING);
}

#[test]
fn a_drag_moves_the_detectors_object_in_its_plane() {
    let source = [SCENE, r##"
        local Part = Block(workspace)
        local Detector = Instance.new("DragDetector")
        -- "2D motion in the plane perpendicular to the detector's Axis": here the plane that faces the camera
        Detector.RunLocally, Detector.Axis = true, Vector3.zAxis
        Detector.Parent = Part
        Hear(Detector, { "DragStart", "DragContinue", "DragEnd" })
        Point(Middle.X, Middle.Y)
        Button(false, true, false)
        Hears("DragStart")
        Point(Middle.X + 20, Middle.Y)
        Hears("DragContinue")
        assert(Part.Position.X > 0.1 and math.abs(Part.Position.Z) < 0.01, tostring(Part.Position))
        Button(false, false, false)
        Hears("DragEnd")
        -- "If true, the DragDetector responds to user input; if false, it does not."
        Detector.Enabled = false
        Button(false, true, false)
        Point(Middle.X, Middle.Y)
        Button(false, false, false)
        Hears("")
        "##].concat();
    assert_eq!(run_with_hands(client(), &source, 5.0, true), NOTHING);
}

#[test]
fn gui_buttons_thumbsticks_and_pointers_drive_input_actions() {
    let source = r##"
        local Storage = game:GetService("ReplicatedStorage")
        local Button = Instance.new("TextButton")
        local function Make(Type, Props)
            local Context = Instance.new("InputContext")
            local Action = Instance.new("InputAction")
            Action.Type, Action.Parent = Enum.InputActionType[Type], Context
            local Binding = Instance.new("InputBinding")
            for Name, Value in Props do Binding[Name] = Value end
            Binding.Parent, Context.Parent = Action, Storage
            return Action, Binding, Context
        end
        -- InputBinding.UIButton: "Connects a GuiButton to a boolean action."
        local Action, _, Context = Make("Bool", { UIButton = Button })
        local Seen = {}
        Action.Pressed:Connect(function() table.insert(Seen, "pressed") end)
        Action.Released:Connect(function() table.insert(Seen, "released") end)
        Press(Button, true)
        assert(Action:GetState() == true)
        Press(Button, false)
        assert(Action:GetState() == false)
        Context.Enabled = false
        Press(Button, true)
        assert(Action:GetState() == false)
        Press(Button, false)
        task.wait()
        assert(table.concat(Seen, " ") == "pressed released", table.concat(Seen, " "))

        -- A thumbstick's KeyCode gives a Direction2D action "Vector2 between (-1, -1) and (1, 1)".
        local Stick = Make("Direction2D", { KeyCode = Enum.KeyCode.Thumbstick1 })
        Push("Thumbstick1", 0.5, -1)
        assert(Stick:GetState() == Vector2.new(0.5, -1), tostring(Stick:GetState()))
        Push("Thumbstick2", 1, 1)
        assert(Stick:GetState() == Vector2.new(0.5, -1))
        Push("Thumbstick1", 0, 0)
        assert(Stick:GetState() == Vector2.zero)

        -- InputActionType.ViewportPosition: "the absolute pixel (X, Y) coordinates of a pointer input in the viewport"
        local Pointer = Make("ViewportPosition", { KeyCode = Enum.KeyCode.MousePosition })
        At("MousePosition", 320, 200)
        assert(Pointer:GetState() == Vector2.new(320, 200), tostring(Pointer:GetState()))

        -- InputAction.PreferredBinding: "matches the player's current input device using UserInputService.PreferredInput"
        local Both, Keyboard = Make("Bool", { KeyCode = Enum.KeyCode.E })
        Instance.new("InputBinding", Both).KeyCode = Enum.KeyCode.ButtonA
        assert(Both.PreferredBinding == Keyboard)
        assert(Stick.PreferredBinding == nil)
        "##;
    assert_eq!(run_with_hands(client(), source, 1.0, true), NOTHING);
}

#[test]
fn a_thumbsticks_directions_and_movements_drive_input_actions() {
    let source = r##"
        local Storage = game:GetService("ReplicatedStorage")
        local function Make(Type, Props)
            local Context, Action, Binding = Instance.new("InputContext"), Instance.new("InputAction"), Instance.new("InputBinding")
            Action.Type, Action.Parent = Enum.InputActionType[Type], Context
            for Name, Value in Props do Binding[Name] = Value end
            Binding.Parent, Context.Parent = Action, Storage
            return Action
        end
        local K = Enum.KeyCode
        -- KeyCode.Thumbstick1Up: "Up vector on the gamepad primary thumbstick". InputBinding.Up: "a Vector2 with its Y component
        -- between 0 and 1"
        local Walk = Make("Direction2D", { Up = K.Thumbstick1Up, Down = K.Thumbstick1Down, Left = K.Thumbstick1Left, Right = K.Thumbstick1Right })
        local Lift = Make("Direction1D", { Up = K.Thumbstick1Up, Down = K.Thumbstick1Down })
        -- InputBinding.PressedThreshold: "Numerical value above which to fire an InputAction with a Type of Bool", 0.5 by default;
        -- ReleasedThreshold: "below which", 0.2 by default
        local Far = Make("Bool", { KeyCode = K.Thumbstick1Up })
        Push("Thumbstick1", -0.5, 0.25)
        assert(Walk:GetState() == Vector2.new(-0.5, 0.25), tostring(Walk:GetState()))
        assert(Lift:GetState() == 0.25, tostring(Lift:GetState()))
        assert(Far:GetState() == false)
        Push("Thumbstick1", 0, 0.75)
        assert(Walk:GetState() == Vector2.new(0, 0.75), tostring(Walk:GetState()))
        assert(Far:GetState() == true)
        Push("Thumbstick1", 0, 0.25)
        assert(Far:GetState() == true)
        Push("Thumbstick1", 0, 0.125)
        assert(Far:GetState() == false)
        Push("Thumbstick1", 0, -1)
        assert(Lift:GetState() == -1 and Walk:GetState() == Vector2.new(0, -1))
        Push("Thumbstick2", 1, 1)
        assert(Walk:GetState() == Vector2.new(0, -1))
        Push("Thumbstick1", 0, 0)
        assert(Lift:GetState() == 0 and Walk:GetState() == Vector2.zero)

        -- KeyCode.MouseDelta: "returning a velocity in pixels per second under a Direction2D action type"
        local Look = Make("Direction2D", { KeyCode = K.MouseDelta })
        Moved("MouseDelta", 2, 0)
        local One = Look:GetState()
        Moved("MouseDelta", 1, -3)
        local Both = Look:GetState()
        assert(One.X > 0 and One.Y == 0, tostring(One))
        assert(math.abs(Both.X / One.X - 1.5) < 1e-4 and math.abs(Both.Y / One.X + 1.5) < 1e-4, tostring(Both))
        Moved("TouchDelta", 5, 5)
        assert(Look:GetState() == Both)
        task.wait()
        task.wait()
        assert(Look:GetState() == Vector2.zero, tostring(Look:GetState()))
        "##;
    assert_eq!(run_with_hands(client(), source, 1.0, true), NOTHING);
}

#[test]
fn a_ui_modifier_gates_its_binding() {
    let source = r##"
        local Button = Instance.new("TextButton")
        local Context = Instance.new("InputContext", game:GetService("ReplicatedStorage"))
        local Action = Instance.new("InputAction", Context)
        local Binding = Instance.new("InputBinding")
        Binding.KeyCode, Binding.UIModifier, Binding.Parent = Enum.KeyCode.Thumbstick1, Button, Action
        Action.Type = Enum.InputActionType.Direction2D
        -- "Specifies a GuiButton that must be pressed for the InputBinding to trigger the parent InputAction."
        Push("Thumbstick1", 1, 0)
        assert(Action:GetState() == Vector2.zero)
        Press(Button, true)
        Push("Thumbstick1", 0, 1)
        assert(Action:GetState() == Vector2.yAxis)
        -- the modifier's release ends what it held, as a key modifier's does (tools/parity/probes/loopback/input_action_modifiers.luau)
        Press(Button, false)
        assert(Action:GetState() == Vector2.zero)
        -- a key modifier let go before the stick comes back ends it too
        Binding.UIModifier, Binding.PrimaryModifier = nil, Enum.KeyCode.ButtonL1
        Device("ButtonL1", true)
        Push("Thumbstick1", 1, 0)
        assert(Action:GetState() == Vector2.xAxis)
        Device("ButtonL1", false)
        assert(Action:GetState() == Vector2.zero, tostring(Action:GetState()))
        Push("Thumbstick1", 0, 0)
        assert(Action:GetState() == Vector2.zero)
        -- and the wheel turns nothing while its button is up, nor anything while a button is held down
        local Turn, Notch = Instance.new("InputAction", Context), Instance.new("InputBinding")
        Notch.KeyCode, Notch.UIModifier, Notch.Parent = Enum.KeyCode.MouseWheel, Button, Turn
        Turn.Type = Enum.InputActionType.Direction1D
        Wheel(1)
        assert(Turn:GetState() == 0, tostring(Turn:GetState()))
        Press(Button, true)
        Wheel(1)
        assert(Turn:GetState() == 0, tostring(Turn:GetState()))
        Press(Button, false)
        Notch.UIModifier = nil
        Wheel(1)
        assert(math.abs(Turn:GetState() - 60) < 1e-5, tostring(Turn:GetState()))
        "##;
    assert_eq!(run_with_hands(client(), source, 1.0, true), NOTHING);
}

/// What a Studio 0.751.630 play test's client printed where Roblox's reference reads otherwise or leaves it open (the recordings of
/// docs_input_play_1 and docs_input_play_2, 2026-12-17, three sessions alike)
#[test]
fn members_answer_as_studio_recorded_them() {
    let missing = run(
        client(),
        r##"
        local function near(Got, X, Y, Z) assert((Got - Vector3.new(X, Y, Z)).Magnitude < 1e-3, tostring(Got)) end
        -- "grip forward of the identity", "grip forward of a turned grip"
        local T = Instance.new("Tool")
        near(T.GripForward, 0, 0, -1)
        T.Grip = CFrame.new(1, 2, 3) * CFrame.Angles(0.3, 0.7, -0.4)
        near(T.GripForward, -0.64421767, 0.22602634, -0.73068172)
        near(T.GripRight, 0.70446634, -0.19667456, -0.68194306)
        near(T.GripUp, 0.29784358, 0.95406038, 0.03252672)
        -- "drag detector axes"
        local D = Instance.new("DragDetector")
        near(D.Orientation, 0, 180, 90) near(D.Axis, 0, 1, 0) near(D.SecondaryAxis, 1, 0, 0)
        D.Orientation = Vector3.new(0, 0, 90)
        near(D.Axis, 0, 1, 0) near(D.SecondaryAxis, -1, 0, 0)
        D.Orientation = Vector3.new(30, 45, 0)
        near(D.Axis, 0.70710683, 0, -0.70710683) near(D.SecondaryAxis, 0.35355338, 0.86602539, 0.35355338)
        local Other = Instance.new("DragDetector")
        Other.Axis = Vector3.new(0, 0, 1)
        near(Other.Orientation, -90, -90, 0)
        -- "StarterGui.ScreenOrientation", "SoundService.RespectFilteringEnabled"
        assert(game:GetService("StarterGui").ScreenOrientation == Enum.ScreenOrientation.LandscapeSensor)
        assert(game:GetService("SoundService").RespectFilteringEnabled == false)
        -- "TeleportOptions ... then ...": both set
        local Id = "8c9f0b0e-1111-4c1a-9a55-0123456789ab"
        for _, Pair in { { "ReservedServerId", "ServerInstanceId" }, { "ServerInstanceId", "VipServerId" }, { "VipServerId", "ReservedServerId" }, { "ReservedServerId", "ForcePublicServer" }, { "ForcePublicServer", "ReservedServerId" } } do
            local Options = Instance.new("TeleportOptions") :: any
            for _, Name in Pair do
                Options[Name] = if Name == "ForcePublicServer" then true else Id
            end
            for _, Name in Pair do
                assert(Options[Name] == (if Name == "ForcePublicServer" then true else Id), Name)
            end
        end
        -- "tool icon with no tool", "a lower priority bound to the same key, no press"
        local CAS, Seen = game:GetService("ContextActionService"), {}
        assert(CAS:GetCurrentLocalToolIcon() == "")
        local function Note(Name) return function(_, State) table.insert(Seen, Name .. State.Name) end end
        CAS:BindActionAtPriority("High", Note("High"), false, 3000, Enum.KeyCode.J)
        CAS:BindActionAtPriority("Low", Note("Low"), false, 1000, Enum.KeyCode.J)
        CAS:UnbindAction("Low")
        CAS:UnbindAction("High")
        assert(table.concat(Seen, " ") == "HighCancel LowCancel HighCancel", table.concat(Seen, " "))
        -- "core gui navigation written", "player members"
        local Gui = game:GetService("GuiService") :: any
        Gui.CoreGuiNavigationEnabled = false
        assert(Gui.CoreGuiNavigationEnabled == true)
        assert(#game:GetService("Players").LocalPlayer.LocaleId > 0)
        -- "SetNavigationGamepad with no such gamepad"
        local UIS, Second = game:GetService("UserInputService"), Enum.UserInputType.Gamepad2
        assert(#UIS:GetConnectedGamepads() == 0 and UIS:IsNavigationGamepad(Enum.UserInputType.Gamepad1) and not UIS:IsNavigationGamepad(Second))
        UIS:SetNavigationGamepad(Second, true)
        assert(UIS:IsNavigationGamepad(Second) and table.find(UIS:GetNavigationGamepads(), Second))
        -- "limbs of a part that is none"
        local Model = Instance.new("Model")
        local Humanoid, Part = Instance.new("Humanoid", Model), Instance.new("Part", Model)
        Part.Name = "Something"
        assert(Humanoid:GetLimb(Part) == Enum.Limb.Unknown and Humanoid:GetBodyPartR15(Part) == Enum.BodyPartR15.Unknown)
        "##,
        1.0,
    );
    assert_eq!(missing, NOTHING);
}

/// RUI-PLAY's docs_input_play_5, recorded with our own automation tool on a play test's client: a body scale value other than height
/// resizes a live R15 with AutomaticScalingEnabled true and leaves it with false ("Changing the value of any of these causes the
/// character's body parts and accessories to change size, but only if AutomaticScalingEnabled is true"); a script cannot read
/// StarterGui.VirtualCursorMode; a joined client's Presence is Connected.
#[test]
fn width_scale_virtual_cursor_and_presence_answer_as_recorded() {
    let missing = run(
        client(),
        r##"
        local Ratio = {}
        for _, On in { true, false } do
            local Model = game:GetService("Players"):CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
            local Humanoid = Model:FindFirstChildOfClass("Humanoid")
            Model:PivotTo(CFrame.new(400, 600, 0))
            Model.Parent = workspace
            Model.HumanoidRootPart.Anchored = true
            Humanoid.AutomaticScalingEnabled = On
            local Before = Model.UpperTorso.Size
            Humanoid.BodyWidthScale.Value *= 2
            Ratio[On] = Model.UpperTorso.Size.X / Before.X
            Model:Destroy()
        end
        assert(math.abs(Ratio[true] - 2) < 0.02, tostring(Ratio[true]))
        assert(Ratio[false] == 1, tostring(Ratio[false]))
        local Read, Message = pcall(function() return (game:GetService("StarterGui") :: any).VirtualCursorMode end)
        assert(not Read and Message == "The current thread cannot read 'VirtualCursorMode' (lacking capability PluginOrOpenCloud)", tostring(Message))
        assert(game:GetService("Players").LocalPlayer.Presence == Enum.PlayerPresence.Connected, tostring(game:GetService("Players").LocalPlayer.Presence))
        local Wrote, Refusal = pcall(function() (game:GetService("Players").LocalPlayer :: any).Presence = Enum.PlayerPresence.Loading end)
        assert(not Wrote and Refusal == "The current thread cannot write 'Presence' (lacking capability RobloxEngine)", tostring(Refusal))
        "##,
        1.0,
    );
    assert_eq!(missing, NOTHING);
}

/// A play test's client, recorded with our own automation tool (RUI-KEYS's api_calls_client), and a play test's server: while
/// Workspace.AuthorityMode is Automatic and streaming is off, Player:GetCameraState and Player:RequestStreamAroundAsync raise
#[test]
fn camera_state_and_stream_requests_raise_without_their_features() {
    for options in [client(), Options { mode: "play".into(), run_context: RunContext::Server, ..Options::default() }] {
        let missing = run(
            options,
            r##"
        local Player = game:GetService("Players"):GetPlayers()[1]
        assert(Player, "a player")
        assert(workspace.AuthorityMode == Enum.AuthorityMode.Automatic)
        local Got, Message = pcall(function() return Player:GetCameraState() end)
        assert(not Got and Message == "GetCameraState requires Server Authority to be enabled", tostring(Message))
        Got, Message = pcall(function() return Player:RequestStreamAroundAsync(Vector3.zero) end)
        assert(not Got and Message == "Workspace.StreamingEnabled is false, cannot RequestStreamAroundAsync", tostring(Message))
        "##,
            1.0,
        );
        assert_eq!(missing, NOTHING);
    }
}

/// RUI-FAST's Play probes, recorded with our own automation tool on a Studio 0.751 play test's desktop client: PlayerGui.ScreenOrientation
/// is LandscapeSensor ("This property defaults to Enum.ScreenOrientation|LandscapeSensor") and CurrentScreenOrientation LandscapeLeft
/// (play_probe_041/20261218T120717Z, play_probe_056/20261218T122931Z); the sensor getters answer InputObjects of the sensor's type at a
/// zero Position (play_probe_095/20261218T141219Z), GetDeviceRotation's second value unmeasured. A server still refuses the sensor
/// getters. (Player:GetCameraState on a client: camera_state_and_stream_requests_raise_without_their_features.)
#[test]
fn orientation_and_sensor_getters_answer_as_recorded() {
    let missing = run(
        client(),
        r##"
        local Player = game:GetService("Players").LocalPlayer
        local Gui = Player:WaitForChild("PlayerGui")
        assert(Gui.ScreenOrientation == Enum.ScreenOrientation.LandscapeSensor, tostring(Gui.ScreenOrientation))
        assert(Gui.CurrentScreenOrientation == Enum.ScreenOrientation.LandscapeLeft, tostring(Gui.CurrentScreenOrientation))
        assert(game:GetService("StarterGui").ScreenOrientation == Enum.ScreenOrientation.LandscapeSensor)
        local UIS = game:GetService("UserInputService") :: any
        local Seen = {}
        for _, Name in { "GetDeviceAcceleration", "GetDeviceGravity", "GetDeviceRotation" } do
            local Object = UIS[Name](UIS)
            assert(typeof(Object) == "Instance" and Object.ClassName == "InputObject" and Object.Parent == nil, Name)
            table.insert(Seen, `{Object.UserInputType.Name} {Object.Position}`)
        end
        assert(table.concat(Seen, "; ") == "Accelerometer 0, 0, 0; Accelerometer 0, 0, 0; Gyro 0, 0, 0", table.concat(Seen, "; "))
        local Rotation, Frame = UIS:GetDeviceRotation()
        assert(Rotation.UserInputType == Enum.UserInputType.Gyro and Frame == nil, tostring(Frame))
        assert(UIS:GetDeviceAcceleration() ~= UIS:GetDeviceAcceleration())
        "##,
        0.2,
    );
    // (GetDeviceRotation's second value is not measured, and says so)
    assert_eq!(missing, ["UserInputService.GetDeviceRotation (its second value, the rotation's CFrame, is not measured) is not emulated"]);
    let missing = run(
        server(),
        r##"
        local UIS = game:GetService("UserInputService") :: any
        for _, Name in { "GetDeviceAcceleration", "GetDeviceGravity", "GetDeviceRotation" } do
            local Called, Message = pcall(UIS[Name], UIS)
            assert(not Called and Message == `{Name} data can only be used from local scripts`, tostring(Message))
        end
        "##,
        0.2,
    );
    assert_eq!(missing, NOTHING);
}

/// GuiNavigationDirection.None applies to selection "modified by a script". The navigation cancellations follow the
/// client measurements in context_actions_tests (U-CAS-NAV-CANCEL), here through the actual property write.
#[test]
fn scripted_selection_notifies_buttons_and_cancels_on_navigation_start() {
    let missing = run(
        client(),
        r##"
        local Gui = game:GetService("GuiService")
        local Actions = game:GetService("ContextActionService")
        local Screen = Instance.new("ScreenGui", game:GetService("Players").LocalPlayer.PlayerGui)
        local A, B = Instance.new("TextButton", Screen), Instance.new("TextButton", Screen)
        B.Position = UDim2.fromOffset(150, 0)
        local Events, Cancels, Redirect = {}, {}, false
        for Name, Button in { A = A, B = B } do
            Button.SelectionGained:Connect(function(Direction)
                assert(Direction == Enum.GuiNavigationDirection.None)
                table.insert(Events, Name .. "+")
            end)
            Button.SelectionLost:Connect(function(Direction)
                assert(Direction == Enum.GuiNavigationDirection.None)
                table.insert(Events, Name .. "-")
            end)
        end
        Gui:GetPropertyChangedSignal("SelectedObject"):Connect(function() table.insert(Events, "prop") end)
        Actions:BindAction("Jump", function(_, State)
            if State == Enum.UserInputState.Cancel then
                table.insert(Cancels, Gui.SelectedObject)
                if Redirect then Gui.SelectedObject = B end
            end
        end, false, Enum.KeyCode.ButtonA)
        assert(not pcall(function() Gui.SelectedObject = Screen end))
        Gui.SelectedObject = A
        assert(#Cancels == 1 and Cancels[1] == A)
        Gui.SelectedObject = A
        Gui.SelectedObject = B
        Gui.SelectedObject = nil
        Gui.SelectedObject = nil
        task.wait()
        assert(#Cancels == 1 and Gui.SelectedObject == nil)
        assert(table.concat(Events, " ") == "A+ prop A- B+ prop B- prop", table.concat(Events, " "))
        table.clear(Events)
        local NavigationChanges = 0
        Gui:GetPropertyChangedSignal("GuiNavigationEnabled"):Connect(function() NavigationChanges += 1 end)
        Gui.GuiNavigationEnabled = true
        Gui.GuiNavigationEnabled = false
        Gui.SelectedObject = A
        Gui.GuiNavigationEnabled = true
        Gui.SelectedObject = B
        assert(#Cancels == 1)
        Gui.SelectedObject = nil
        Gui.SelectedObject = B
        assert(#Cancels == 2 and Cancels[2] == B)
        task.wait()
        assert(NavigationChanges == 2)
        assert(table.concat(Events, " ") == "A+ prop A- B+ prop B- prop B+ prop", table.concat(Events, " "))
        Gui.SelectedObject = nil
        task.wait()
        table.clear(Events)
        Redirect = true
        Gui.SelectedObject = A
        assert(#Cancels == 3 and Cancels[3] == A and Gui.SelectedObject == B and #Events == 0)
        task.wait()
        assert(table.concat(Events, " ") == "A+ prop A- B+ prop", table.concat(Events, " "))
        "##,
        0.2,
    );
    assert_eq!(missing, NOTHING);
}

/// UserInputService:GetStringForKeyCode is empty for the micro gamepad's and the TV remote's buttons and for a thumbstick's directions, with
/// a gamepad connected or not, where the other gamepad KeyCodes have a name (recordings parity/glyphs_all_keys/2026-12-20-075513-f6001c, an
/// unmodified Studio 0.752.400 play test, and automation/client/glyphs_all_keys_pad/20261220T063602)
#[test]
fn some_gamepad_keys_have_no_string() {
    use crate::services::{GamepadBrand, key_string};
    for brand in [None, Some(GamepadBrand::Xbox), Some(GamepadBrand::PlayStation)] {
        for key in [
            "ButtonUp", "ButtonDown", "ButtonLeft", "ButtonRight", "ButtonCenter", "ButtonBack", "Thumbstick1Up", "Thumbstick1Down",
            "Thumbstick1Left", "Thumbstick1Right", "Thumbstick2Up", "Thumbstick2Down", "Thumbstick2Left", "Thumbstick2Right",
        ] {
            assert_eq!(key_string(key, false, brand), "", "{key} {brand:?}");
            assert_eq!(key_string(key, true, brand), "", "{key} {brand:?} abbreviated");
        }
        for key in ["DPadUp", "DPadDown", "DPadLeft", "DPadRight", "Thumbstick1", "Thumbstick2"] {
            assert_eq!(key_string(key, false, brand), key, "{key} {brand:?}");
        }
    }
    for key in ["ButtonA", "ButtonL1", "ButtonR3", "ButtonStart", "ButtonSelect"] {
        assert_eq!(key_string(key, false, None), key);
    }
}

/// UserInputService:GetImageForKeyCode with GamepadEnabled false and no connected gamepad brand: measured via the public
/// scripting API in Studio 0.751.0.7511598 on Windows (tools/parity/expected/key_images.txt), identical across all
/// 292 keys in Edit, Play client and Play server (24 DefaultController `@2x.png` content strings, 268 empty strings, no errors)
#[test]
fn get_image_for_key_code_matches_default_desktop_measurement() {
    let source = r##"
        local UIS = game:GetService("UserInputService")
        assert(not UIS.GamepadEnabled, "expected GamepadEnabled false")
        local Mapped = {
            ButtonX = true, ButtonUp = true, ButtonCenter = true, ButtonA = true, ButtonR1 = true, ButtonRight = true,
            DPadRight = true, ButtonLeft = true, ButtonDown = true, DPadDown = true, Thumbstick2 = true, ButtonL2 = true,
            ButtonStart = true, ButtonBack = true, ButtonR2 = true, DPadLeft = true, DPadUp = true, ButtonSelect = true,
            ButtonL1 = true, ButtonR3 = true, Thumbstick1 = true, ButtonL3 = true, ButtonY = true, ButtonB = true,
        }
        local Items = Enum.KeyCode:GetEnumItems()
        assert(#Items == 292, `expected 292 KeyCodes, got {#Items}`)
        local NonEmpty, Empty = 0, 0
        for _, Item in Items do
            local Got = UIS:GetImageForKeyCode(Item)
            assert(typeof(Got) == "string", Item.Name)
            if Mapped[Item.Name] then
                local Expected = `rbxasset://textures/ui/Controls/DefaultController/{Item.Name}@2x.png`
                assert(Got == Expected, `{Item.Name}: {Got}, not {Expected}`)
                NonEmpty += 1
            else
                assert(Got == "", `{Item.Name}: expected empty string, got {Got}`)
                Empty += 1
            end
        end
        assert(NonEmpty == 24 and Empty == 268, `{NonEmpty} / {Empty}`)
        assert(UIS:GetImageForKeyCode(Enum.KeyCode.A) == "")
        assert(UIS:GetImageForKeyCode(Enum.KeyCode.Space) == "")
        assert(UIS:GetImageForKeyCode(Enum.KeyCode.Unknown) == "")
        assert(UIS:GetImageForKeyCode(Enum.KeyCode.Thumbstick1Up) == "")
        assert(UIS:GetImageForKeyCode(Enum.KeyCode.Thumbstick2Right) == "")
        assert(UIS:GetImageForKeyCode("ButtonA") == "rbxasset://textures/ui/Controls/DefaultController/ButtonA@2x.png")
        assert(UIS:GetImageForKeyCode(Enum.KeyCode.ButtonA.Value) == "rbxasset://textures/ui/Controls/DefaultController/ButtonA@2x.png")
        assert(UIS:GetImageForKeyCode("A") == "")

        local function Refused(Expected, ...)
            local Ok, Message = pcall(UIS.GetImageForKeyCode, ...)
            assert(not Ok and Message == Expected, `{Ok} {Message}, not {Expected}`)
        end
        Refused("Argument 1 missing or nil", UIS)
        Refused("Argument 1 missing or nil", UIS, nil)
        Refused("Unable to cast string to KeyCode", UIS, "Nope")
        Refused("Unable to cast double to KeyCode", UIS, 999999)
        Refused("Unable to cast UserInputType to KeyCode", UIS, Enum.UserInputType.Keyboard)
        Refused("Unable to cast bool to KeyCode", UIS, true)
        Refused("Unable to cast Array to KeyCode", UIS, {})
        Refused("Expected ':' not '.' calling member function GetImageForKeyCode", Enum.KeyCode.ButtonA)
    "##;

    let edit = Options { unemulated: crate::UnemulatedMode::Report, ..Options::default() };
    let mut play_client = client();
    play_client.unemulated = crate::UnemulatedMode::Report;
    let mut play_server = server();
    play_server.unemulated = crate::UnemulatedMode::Report;
    let mut strict_client = client();
    strict_client.unemulated = crate::UnemulatedMode::Error;

    for options in [edit, play_client, play_server, strict_client] {
        assert_eq!(run(options, source, 0.0), NOTHING);
    }
}

/// UserInputService:GetImageForKeyCode retains explicit unemulated/stand-in signaling when a gamepad brand is connected or
/// GamepadEnabled is true (unmeasured), without assuming DefaultController results for connected brands, while preserving
/// argument validation and GetStringForKeyCode
#[test]
fn get_image_for_key_code_preserves_unemulated_signaling_for_connected_gamepads_and_brands() {
    use crate::services::{GamepadBrand, key_image, key_string};

    assert_eq!(key_image("ButtonA", None), Some("rbxasset://textures/ui/Controls/DefaultController/ButtonA@2x.png"));
    assert_eq!(key_image("A", None), Some(""));
    assert_eq!(key_image("Thumbstick1Up", None), Some(""));
    for brand in [GamepadBrand::Xbox, GamepadBrand::PlayStation] {
        assert_eq!(key_image("ButtonA", Some(brand)), None);
        assert_eq!(key_image("A", Some(brand)), None);
    }

    let run_with_brand = |options: Options, brand: Option<GamepadBrand>, source: &str| -> Vec<String> {
        let engine = Engine::new(options).expect("engine");
        engine.gamepad_brand.set(brand);
        run_on(engine, source, 0.0, false)
    };

    // Invalid/missing arguments still fail validation before recording missing, even with a connected brand
    let invalid_only = r##"
        local UIS = game:GetService("UserInputService")
        local Ok1, Msg1 = pcall(UIS.GetImageForKeyCode, UIS)
        assert(not Ok1 and Msg1 == "Argument 1 missing or nil", tostring(Msg1))
        local Ok2, Msg2 = pcall(UIS.GetImageForKeyCode, UIS, "Nope")
        assert(not Ok2 and Msg2 == "Unable to cast string to KeyCode", tostring(Msg2))
    "##;
    for brand in [GamepadBrand::Xbox, GamepadBrand::PlayStation] {
        let mut report = client();
        report.unemulated = crate::UnemulatedMode::Report;
        assert_eq!(run_with_brand(report, Some(brand), invalid_only), NOTHING);

        let mut report = client();
        report.unemulated = crate::UnemulatedMode::Report;
        let expected_button_str = key_string("ButtonA", false, Some(brand));
        let source = format!(
            r##"
            local UIS = game:GetService("UserInputService")
            assert(UIS:GetImageForKeyCode(Enum.KeyCode.ButtonA) == "")
            assert(UIS:GetImageForKeyCode(Enum.KeyCode.A) == "")
            assert(UIS:GetStringForKeyCode(Enum.KeyCode.ButtonA) == "{expected_button_str}")
            "##
        );
        assert_eq!(run_with_brand(report, Some(brand), &source), ["UserInputService.GetImageForKeyCode is not emulated"]);

        let mut strict = client();
        strict.unemulated = crate::UnemulatedMode::Error;
        let strict_source = r##"
            local UIS = game:GetService("UserInputService")
            local Suffix = "UserInputService.GetImageForKeyCode is not emulated"
            local Ok, Message = pcall(UIS.GetImageForKeyCode, UIS, Enum.KeyCode.ButtonA)
            assert(not Ok and string.sub(Message, -#Suffix) == Suffix, tostring(Message))
        "##;
        assert_eq!(run_with_brand(strict, Some(brand), strict_source), ["UserInputService.GetImageForKeyCode is not emulated"]);
    }

    // GamepadEnabled = true (gamepad device or explicit input flag) is unmeasured and reports missing
    let configures: [fn(&mut Options); 2] = [
        |o| o.profile.device.kind = Some(crate::client_profile::DeviceKind::Gamepad),
        |o| o.profile.device.inputs.gamepad = Some(true),
    ];
    for configure in configures {
        let mut report = client();
        report.unemulated = crate::UnemulatedMode::Report;
        configure(&mut report);
        let report_source = r##"
            local UIS = game:GetService("UserInputService")
            assert(UIS.GamepadEnabled)
            assert(UIS:GetImageForKeyCode(Enum.KeyCode.ButtonA) == "")
            assert(UIS:GetImageForKeyCode(Enum.KeyCode.A) == "")
        "##;
        assert_eq!(run_with_brand(report, None, report_source), ["UserInputService.GetImageForKeyCode is not emulated"]);

        let mut strict = client();
        strict.unemulated = crate::UnemulatedMode::Error;
        configure(&mut strict);
        let strict_source = r##"
            local UIS = game:GetService("UserInputService")
            local Suffix = "UserInputService.GetImageForKeyCode is not emulated"
            local Ok, Message = pcall(UIS.GetImageForKeyCode, UIS, Enum.KeyCode.ButtonA)
            assert(not Ok and string.sub(Message, -#Suffix) == Suffix, tostring(Message))
        "##;
        assert_eq!(run_with_brand(strict, None, strict_source), ["UserInputService.GetImageForKeyCode is not emulated"]);
    }
}

/// Beam:SetTextureOffset of a part of a texture is said to be missing from the recording; an offset of whole textures draws as none
#[test]
fn a_beams_texture_offset_is_said_to_be_missing() {
    let offset = |by: &str| run(client(), &format!("Instance.new(\"Beam\", workspace):SetTextureOffset({by})"), 0.0);
    assert_eq!(offset(""), NOTHING);
    assert_eq!(offset("2"), NOTHING);
    let missing = offset("0.5");
    assert!(missing.len() == 1 && missing[0].contains("SetTextureOffset"), "{missing:?}");
}
