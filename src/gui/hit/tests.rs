//! GetGuiObjectsAtPosition and the screen a ScreenGui is laid out in, through the script API, against recordings of a Studio
//! play test (r-engine tools/parity/probes, recordings under parity/<probe>/ named at each test).

#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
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

/// A BillboardGui sized in studs on a playing client is that many studs at its anchor's depth before the camera, rounded to device
/// pixels: round(scale x (studs x view height / (2 tan(FieldOfView / 2) depth) + offset)) / scale. Recorded in Studio 0.751.630 at
/// device scale 1.5 in a 1920 x 1080 view (ui-world/surface-billboard-values/2026-12-18-030431-eee538, these billboards and camera):
/// (4, 0, 2, 0) reads 151.333 x 75.333 20.4 studs away and 110.667 x 55.333 27.9 away, (4, 10, 2, 20) 161.333 x 95.333 and
/// 120.667 x 75.333; one in pixels alone keeps them.
#[test]
fn a_billboard_sized_in_studs_follows_its_depth() {
    let mut options = client();
    options.pixel_scale = 1.5;
    options.profile.device.camera = Some((1920.0, 1080.0));
    let lines = run(
        options,
        r#"
        local camera = workspace.CurrentCamera
        camera.CameraType = Enum.CameraType.Scriptable
        camera.FieldOfView = 70
        camera.CFrame = CFrame.lookAt(Vector3.new(0, 5, 20.4), Vector3.new(0, 5, 0))
        local post = Instance.new("Part")
        post.Anchored = true
        post.Size = Vector3.new(2, 2, 2)
        post.Position = Vector3.new(0, 5, 0)
        post.Parent = workspace
        local boards = {}
        for _, each in { { "studs", UDim2.fromScale(4, 2) }, { "both", UDim2.new(4, 10, 2, 20) }, { "pixels", UDim2.fromOffset(200, 100) } } do
            local gui = Instance.new("BillboardGui")
            gui.Size = each[2]
            gui.Parent = post
            table.insert(boards, { each[1], gui })
        end
        local function show(when)
            for _, each in boards do
                local size = each[2].AbsoluteSize
                print(string.format("%s %s %.9g %.9g", each[1], when, size.X, size.Y))
            end
        end
        for _ = 1, 20 do
            task.wait()
        end
        show("near")
        camera.CFrame = CFrame.lookAt(Vector3.new(0, 5, 27.9), Vector3.new(0, 5, 0))
        for _ = 1, 20 do
            task.wait()
        end
        show("far")
    "#,
    );
    assert_eq!(
        lines,
        [
            "studs near 151.333328 75.3333359",
            "both near 161.333328 95.3333359",
            "pixels near 200 100",
            "studs far 110.666664 55.3333321",
            "both far 120.666664 75.3333359",
            "pixels far 200 100",
        ]
    );
}

/// BillboardGui.CurrentDistance on a playing client follows the camera each frame: the distance in float32 from the camera to the
/// part or Adornee it sits on (StudsOffset left out), DistanceStep's nearest multiple when that is above 0, 0 before its first frame.
/// Recorded in a Studio 0.751 play test's client: r-interface's scene ui-world/surface-billboard-values (recording
/// ui-world/surface-billboard-values/2026-12-18-030431-eee538), whose billboards and camera these are. "A changed event does not fire for
/// this property unless DistanceStep is more than 0" (create.roblox.com/docs/reference/engine/classes/BillboardGui#CurrentDistance).
#[test]
fn a_billboards_current_distance_follows_the_camera() {
    let lines = run(
        client(),
        r#"
        local camera = workspace.CurrentCamera
        camera.CameraType = Enum.CameraType.Scriptable
        camera.CFrame = CFrame.lookAt(Vector3.new(0, 5, 20.4), Vector3.new(0, 5, 0))
        local function part(position)
            local p = Instance.new("Part")
            p.Anchored = true
            p.Size = Vector3.new(2, 2, 2)
            p.Position = position
            p.Parent = workspace
            return p
        end
        local post = part(Vector3.new(0, 5, 0))
        local far = part(Vector3.new(0, 5, -10))
        local boards, changes = {}, {}
        local function board(name, props)
            local gui = Instance.new("BillboardGui")
            gui.Size = UDim2.fromOffset(200, 100)
            for key, value in props do
                gui[key] = value
            end
            gui.Parent = post
            print(name .. " at once " .. gui.CurrentDistance)
            changes[name] = 0
            gui:GetPropertyChangedSignal("CurrentDistance"):Connect(function()
                changes[name] += 1
            end)
            table.insert(boards, { name, gui })
        end
        board("plain", {})
        board("offset", { StudsOffset = Vector3.new(2, 1, 0) })
        board("step1", { DistanceStep = 1 })
        board("step4", { DistanceStep = 4 })
        board("adorned", { Adornee = far })
        local function show(when)
            for _, each in boards do
                print(string.format("%s %s %.9g %d", each[1], when, each[2].CurrentDistance, changes[each[1]]))
            end
        end
        for _ = 1, 20 do
            task.wait()
        end
        show("near")
        camera.CFrame = CFrame.lookAt(Vector3.new(0, 5, 27.9), Vector3.new(0, 5, 0))
        for _ = 1, 20 do
            task.wait()
        end
        show("far")
    "#,
    );
    assert_eq!(
        lines,
        [
            "plain at once 0",
            "offset at once 0",
            "step1 at once 0",
            "step4 at once 0",
            "adorned at once 0",
            "plain near 20.3999996 0",
            "offset near 20.3999996 0",
            "step1 near 20 1",
            "step4 near 20 1",
            "adorned near 30.3999996 0",
            "plain far 27.8999996 0",
            "offset far 27.8999996 0",
            "step1 far 28 2",
            "step4 far 28 2",
            "adorned far 37.9000015 0",
        ]
    );
}
