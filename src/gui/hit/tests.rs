//! GetGuiObjectsAtPosition and the screen a ScreenGui is laid out in, through the script API, against recordings of a Studio
//! play test (r-engine tools/parity/probes, recordings under parity/<probe>/ named at each test).

use std::rc::Rc;

use mlua::prelude::*;

use crate::{
    Engine, Options, RunContext,
    lua::{self as engine_lua, globals::CallOutcome},
    scheduler,
};

/// A playing client with Roblox's top bar, a 58 px inset, as a Studio play test's client has it
fn client() -> Options {
    let mut options = Options { mode: "play".into(), ..Options::default() };
    options.profile.device.topbar_inset = Some(58.0);
    options
}

fn server() -> Options {
    Options { mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }
}

/// Runs `source` as a script of a fresh engine to its end (at most a second of the clock): what it printed
fn run(options: Options, source: &str) -> Vec<String> {
    let engine: Rc<Engine> = Engine::new(options).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Test")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
    let function = lua.load(source).set_name("=Test").set_environment(env).into_function().expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("test script failed: {message}");
    }
    let now = engine.state.borrow().sched.now;
    scheduler::run_until(&lua, &engine, now + 1.0).unwrap();
    if let Err(message) = call.finish(&lua, &engine) {
        panic!("test script failed: {message}");
    }
    let lines = engine.state.borrow().output.entries.iter().filter(|entry| entry.kind == "print").map(|entry| entry.message.to_string()).collect();
    drop(lua);
    lines
}

/// The phone of GuiService:GetInsetArea's docs, whose ScreenInsets.None area is "-59, -58, 792, 334" (851 x 392, a 59 px cutout on
/// the left, a 58 px top bar): every other area is in the device safe area, AbsolutePosition counts from the core UI safe area's
/// corner, Camera.ViewportSize is the device safe area's, and ClipToDeviceSafeArea cuts what is hit unless ScreenInsets is None.
#[test]
fn a_screens_cutouts_are_left_out_of_its_safe_areas() {
    let mut options = client();
    options.profile.device.safe_insets = Some([59.0, 0.0, 40.0, 21.0]);
    options.profile.device.viewport = Some((851.0, 392.0));
    let lines = run(
        options,
        r#"
            local function V(Value) return `{Value.X},{Value.Y}` end
            local GuiService = game:GetService("GuiService")
            local PlayerGui = game:GetService("Players").LocalPlayer:FindFirstChildOfClass("PlayerGui")
            local Gui = Instance.new("ScreenGui")
            Gui.Parent = PlayerGui
            for _, Name in { "None", "DeviceSafeInsets", "CoreUISafeInsets", "TopbarSafeInsets" } do
                Gui.ScreenInsets = Enum.ScreenInsets[Name]
                print(`{Name} {V(Gui.AbsolutePosition)} {V(Gui.AbsoluteSize)} {GuiService:GetInsetArea(Enum.ScreenInsets[Name])}`)
            end
            local From, To = GuiService:GetGuiInset()
            print(`{V(From)} {V(To)} {V(workspace.CurrentCamera.ViewportSize)} {GuiService.TopbarInset}`)
            Gui.ScreenInsets = Enum.ScreenInsets.CoreUISafeInsets
            local Wide = Instance.new("Frame")
            Wide.Position, Wide.Size = UDim2.fromOffset(-50, 0), UDim2.fromOffset(100, 100)
            Wide.Parent = Gui
            task.wait()
            task.wait()
            local function Hits() return `{#PlayerGui:GetGuiObjectsAtPosition(-30, 50)} {#PlayerGui:GetGuiObjectsAtPosition(30, 50)}` end
            local Seen = { V(Wide.AbsolutePosition), Hits() }
            Gui.ClipToDeviceSafeArea = false
            table.insert(Seen, Hits())
            Gui.ClipToDeviceSafeArea = true
            table.insert(Seen, Hits())
            Gui.ScreenInsets = Enum.ScreenInsets.None
            Wide.Position = UDim2.fromOffset(9, 58)
            table.insert(Seen, Hits())
            print(table.concat(Seen, " | "))
        "#,
    );
    let expected = [
        "None -59,-58 851,392 -59, -58, 792, 334",
        "DeviceSafeInsets 0,-58 752,371 0, -58, 752, 313",
        "CoreUISafeInsets 0,0 752,313 0, 0, 752, 313",
        "TopbarSafeInsets 164,-58 588,58 164, -58, 752, 0",
        "59,58 40,21 752,371 164, 0, 752, 58",
        "-50,0 | 0 1 | 1 1 | 0 1 | 1 1",
    ];
    assert_eq!(lines, expected);
}

const DETACHED: &str = r#"
    local function V(Value) return `{Value.X},{Value.Y}` end
    local Gui = Instance.new("ScreenGui")
    Gui.Parent = game:GetService("StarterGui")
    local Holder = Instance.new("Frame")
    Holder.Size = UDim2.fromOffset(300, 200)
    Holder.Position = UDim2.fromOffset(100, 50)
    Holder.Parent = Gui
    local Label = Instance.new("TextLabel")
    Label.Position = UDim2.fromOffset(1, 2)
    Label.Size = UDim2.fromOffset(5, 1)
    Label.Parent = Holder
    task.wait()
    print("in a gui", V(Holder.AbsolutePosition), V(Label.AbsolutePosition))
    Gui.Parent = nil
    print("the gui detached", V(Holder.AbsolutePosition), V(Label.AbsolutePosition))
    task.wait()
    print("a frame later", V(Holder.AbsolutePosition), V(Label.AbsolutePosition))
    Gui.Parent = game:GetService("StarterGui")
    print("put back", V(Holder.AbsolutePosition), V(Label.AbsolutePosition))
    local Never = Instance.new("ScreenGui")
    local Frame = Instance.new("Frame")
    Frame.Position = UDim2.fromOffset(100, 50)
    Frame.Parent = Never
    print("never in the game", V(Frame.AbsolutePosition), V(Never.AbsoluteSize))
"#;

/// A ScreenGui taken out of the DataModel keeps the screen's rect it was laid out in, read with the top bar's inset no longer
/// taken off. Recorded in a Studio 0.751 play test (tools/parity/probes/gui_detached.luau, recordings
/// parity/gui_detached/2026-12-16-183053-3a9926 and parity-server/gui_detached/2026-12-16-183313-8d3012): a frame at (100, 50)
/// of a ScreenGui in StarterGui reads (100, 50), then (100, 108) at once when the ScreenGui's Parent is nil, its label at (1, 2)
/// (101, 110), on a client under a 58 px inset; a server, which has none, reads (100, 50) both times. One never in the game is
/// laid out as before, at (0, 0) in 800 x 600, and one put back reads as the screen's again.
#[test]
fn a_screen_gui_taken_out_keeps_the_screen_it_was_laid_out_in() {
    let lines = run(client(), DETACHED);
    assert_eq!(lines, ["in a gui 100,50 101,52", "the gui detached 100,108 101,110", "a frame later 100,108 101,110", "put back 100,50 101,52", "never in the game 100,50 800,600"]);
    let lines = run(server(), DETACHED);
    assert_eq!(lines[..2], ["in a gui 100,50 101,52", "the gui detached 100,50 101,52"]);
}

/// The StarterGui's own GetGuiObjectsAtPosition on a playing client lists its ScreenGuis' objects, the point taken below the top
/// bar's inset as a PlayerGui takes it; the PlayerGui's call lists none of them, and a ScreenGui's own call takes the point with
/// the inset included. Recorded in a Studio 0.751 play test's client (tools/parity/probes/gui_objects_at_position.luau,
/// recording parity/gui_objects_at_position/2026-12-16-183053-ff0069): StarterGui:GetGuiObjectsAtPosition(110, 110) answers
/// the 14 frames covering that point that the session's earlier probes left in ScreenGuis of the StarterGui.
#[test]
fn the_starter_guis_own_call_lists_its_screen_guis_on_a_client() {
    let lines = run(
        client(),
        r#"
        local Starter = game:GetService("StarterGui")
        local PlayerGui = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        local function Frame(Name, Parent, X, Y, W, H)
            local Object = Instance.new("Frame")
            Object.Name = Name
            Object.Position = UDim2.fromOffset(X, Y)
            Object.Size = UDim2.fromOffset(W, H)
            Object.Parent = Parent
            return Object
        end
        local function Names(List)
            local Out = {}
            for _, Object in List do
                table.insert(Out, Object.Name)
            end
            return "[" .. table.concat(Out, ",") .. "]"
        end
        local Gui = Instance.new("ScreenGui")
        local A = Frame("A", Gui, 100, 50, 300, 200)
        Frame("B", A, 0, 0, 50, 80)
        Gui.Parent = Starter
        local Mine = Instance.new("ScreenGui")
        Frame("Mine", Mine, 100, 50, 300, 200)
        Mine.Parent = PlayerGui
        task.wait()
        task.wait()
        print(Names(Starter:GetGuiObjectsAtPosition(110, 110)), Names(Starter:GetGuiObjectsAtPosition(110, 52)), Names(Starter:GetGuiObjectsAtPosition(110, 270)))
        print(Names(PlayerGui:GetGuiObjectsAtPosition(110, 110)), Names(Gui:GetGuiObjectsAtPosition(110, 110)), Names(Gui:GetGuiObjectsAtPosition(110, 52)))
        "#,
    );
    assert_eq!(lines, ["[B,A] [B,A] []", "[Mine] [B,A] []"]);
}

/// BillboardGui.CurrentDistance and DistanceStep, from the docs: the studs from the camera to the BillboardGui, in whole steps
/// where there is one, with a changed event only then
#[test]
fn a_billboard_gui_reads_its_distance_in_its_steps() {
    let lines = run(
        client(),
        r#"
        local Camera = workspace.CurrentCamera
        Camera.CameraType = Enum.CameraType.Scriptable
        Camera.CFrame = CFrame.lookAt(Vector3.new(0, 5, 22), Vector3.new(0, 5, 0))
        local Block = Instance.new("Part")
        Block.Anchored = true
        Block.Size = Vector3.one
        Block.Position = Vector3.new(0, 5, 0)
        Block.Parent = workspace
        local function Board(Step)
            local Gui = Instance.new("BillboardGui")
            Gui.Size = UDim2.fromOffset(50, 50)
            Gui.DistanceStep = Step
            Gui.Parent = Block
            return Gui
        end
        local Still, Stepped = Board(0), Board(5)
        task.wait()
        task.wait()
        local Changes = { 0, 0 }
        for Index, Gui in { Still, Stepped } do
            Gui:GetPropertyChangedSignal("CurrentDistance"):Connect(function()
                Changes[Index] += 1
            end)
        end
        print(Still.CurrentDistance, Stepped.CurrentDistance)
        for _, Z in { 23, 31 } do
            Camera.CFrame = CFrame.lookAt(Vector3.new(0, 5, Z), Vector3.new(0, 5, 0))
            task.wait()
            task.wait()
            print(Still.CurrentDistance, Stepped.CurrentDistance, Changes[1], Changes[2])
        end
        Still.StudsOffset = Vector3.new(0, 0, 1)
        print(Still.CurrentDistance, pcall(function() (Still :: any).CurrentDistance = 3 end))
        "#,
    );
    assert_eq!(lines[..3], ["22 20", "23 20 0 0", "31 30 0 1"]);
    assert!(lines[3].starts_with("30 false"), "{lines:?}");
}
