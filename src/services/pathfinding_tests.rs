//! PathfindingService and its Paths (pathfinding.rs): what CreatePath answers and refuses, that a computation between points with no
//! route ends in NoPath, what a route is made of, and when and where in the frame a computation answers. Measured rules: tools/parity/probes/pathfinding.luau,
//! pathfinding_compute.luau.

#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::rc::Rc;

use crate::{
    Engine, Options, RunContext,
    test_script::{run_script, start},
};

fn play() -> Options {
    Options { mode: "play".into(), ..Options::default() }
}

fn server() -> Options {
    Options { mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }
}

/// Runs `source` as a script for `seconds` of game time, to its end: the output lines ("kind: message") and what the run used that
/// is not emulated ("member count"). A script error fails the test.
#[inline(never)]
fn run(options: Options, source: &str, seconds: f64) -> (Vec<String>, Vec<String>) {
    let (lua, engine) = start(options);
    run_script(&lua, &engine, source, seconds);
    outcome(&engine)
}

fn outcome(engine: &Rc<Engine>) -> (Vec<String>, Vec<String>) {
    let state = engine.state.borrow();
    let lines = state.output.entries.iter().map(|e| format!("{}: {}", e.kind, e.message)).collect();
    let missing = state.output.unemulated().into_iter().map(|used| format!("{} {}", used.member, used.count)).collect();
    (lines, missing)
}

/// The test script ran to its end ("done" printed last), with no error on the way
#[track_caller]
fn done(lines: &[String]) {
    assert_eq!(lines.last().map(String::as_str), Some("print: done"), "{lines:?}");
    assert!(!lines.iter().any(|line| line.starts_with("error")), "{lines:?}");
}

/// CreatePath makes a Path on a client and on a server, its members those of a path not computed; its argument is cast as a client
/// casts it, the known entries in their own order; making one reports nothing.
#[test]
fn create_path_answers_a_path_and_checks_its_argument() {
    for options in [play(), server()] {
        let (lines, missing) = run(
            options,
            r##"
            local PS = game:GetService("PathfindingService")
            local p = PS:CreatePath({ AgentRadius = 2, AgentHeight = "5", AgentCanJump = "True", Costs = { Water = 20, Grass = true }, PathSettings = { SupportPartialPath = 1 }, Other = print })
            assert(p.ClassName == "Path" and p.Name == "Instance" and p.Parent == nil and p ~= PS:CreatePath())
            assert(p.Status == Enum.PathStatus.NoPath and p.status == p.Status)
            assert(#p:GetWaypoints() == 0 and p:GetWaypoints() ~= p:GetWaypoints() and #p:GetPointCoordinates() == 0)
            assert(p:CheckOcclusionAsync(1) == -1 and p:CheckOcclusionAsync(" -5 ") == -1 and p:CheckOcclusionAsync(true) == -1)
            local Calls = 0
            p.Blocked:Connect(function() Calls += 1 end)
            local function Fails(Want, F, ...)
                local Ok, Why = pcall(F, ...)
                assert(not Ok and Why == Want, `{Ok} {Why} (wanted {Want})`)
            end
            Fails("Argument 1 missing or nil", p.CheckOcclusionAsync, p)
            for _, Text in { "x", "", "1.5", "5a", "+5", "99999999999" } do
                Fails("Unable to cast string to int", p.CheckOcclusionAsync, p, Text)
            end
            Fails("Unable to assign property Status. Property is read only", function() p.Status = Enum.PathStatus.Success end)
            Fails('Unable to create an Instance of type "Path"', Instance.new, "Path")
            Fails('Unable to create an Instance of type "Path"', Instance.fromExisting, p)
            Fails("ResetPropertyToDefault() cannot be used on Path instances", p.ResetPropertyToDefault, p, "Status")
            Fails("Invalid argument to ResetPropertyToDefault(): Class Path has no property named `Nope`", p.ResetPropertyToDefault, p, "Nope")
            -- nothing copies one
            assert(p:Clone() == nil)
            local Folder = Instance.new("Folder")
            p.Parent = Folder
            Instance.new("Part").Parent = Folder
            local Copy = Folder:Clone()
            assert(#Copy:GetChildren() == 1 and Copy:FindFirstChildOfClass("Part"))

            local function Create(Want, Parameters)
                Fails(Want, PS.CreatePath, PS, Parameters)
            end
            Create("Unable to cast string to Dictionary", "a")
            Create("Unable to cast double to Dictionary", 1)
            Create("Unable to cast Instance to Dictionary", workspace)
            Create("Unable to cast Array to Dictionary", { 1 })
            Create("Invalid table key type used", { [true] = 1 })
            Create("Invalid table key type used", { Other = { [true] = 1 }, AgentRadius = "x" })
            local Cyclic = {}
            Cyclic.a = Cyclic
            Create("tables cannot be cyclic", { Other = Cyclic })
            local Deep = {}
            for _ = 1, 150 do Deep = { a = Deep } end
            Create("Max lua stack size reached", Deep)
            Create("Unable to cast string to float", { AgentRadius = "x" })
            Create("Unable to cast Array to float", { AgentHeight = {} })
            Create("Unable to cast Dictionary to float", { WaypointSpacing = { W = 1 } })
            Create("Unable to cast null to float", { AgentRadius = coroutine.running() })
            Create("Unable to cast string to bool", { AgentCanJump = "1" })
            Create("Unable to cast Function to bool", { AgentCanClimb = print })
            Create("Unable to cast Array to Dictionary", { Costs = { 1 } })
            Create("Unable to cast bool to Dictionary", { PathSettings = true })
            Create("Unable to cast string to bool", { PathSettings = { SupportPartialPath = "x" } })
            Create("The cost for A should be a number.", { Costs = { B = "5", A = "5", C = 1 } })
            Create("The cost for <token> (Enum.Material.Grass) should be a number.", { Costs = { [Enum.Material.Grass] = "5" } })
            -- which of two is refused: the bools, PathSettings, the radius, the height, the costs, the spacing
            Create("Unable to cast Vector3 to bool", { AgentCanJump = Vector3.one, AgentCanClimb = {} })
            Create("Unable to cast Vector3 to bool", { AgentCanClimb = Vector3.one, PathSettings = 5 })
            Create("Unable to cast double to Dictionary", { PathSettings = 5, AgentRadius = "x" })
            Create("Unable to cast Vector3 to float", { AgentRadius = Vector3.one, AgentHeight = {} })
            Create("Unable to cast Vector3 to float", { AgentHeight = Vector3.one, Costs = 5 })
            Create("The cost for W should be a number.", { Costs = { W = "x" }, WaypointSpacing = {} })
            for _, Text in { "5a", " 5", "0x10", ".5", "1e", "-inf", "nanx", "5\0" } do
                PS:CreatePath({ AgentRadius = Text })
            end
            PS:CreatePath(setmetatable({}, { __index = function() return "x" end }))
            PS:CreatePath(nil, 5)
            assert(Calls == 0)
            -- the deprecated cutoff keeps nothing
            PS.EmptyCutoff = 5
            assert(PS.EmptyCutoff == 0)
            print("done")
            "##,
            0.1,
        );
        done(&lines);
        assert_eq!(missing, Vec::<String>::new());
    }
}

/// ComputeAsync and the service's calls check their arguments at once, yield, and leave NoPath with no waypoints and no change
/// signal where no floor is under the points.
#[test]
fn a_computation_without_a_route_ends_in_no_path() {
    for options in [play(), server()] {
        let (lines, missing) = run(
            options,
            r##"
            local PS = game:GetService("PathfindingService")
            local o, f = Vector3.zero, Vector3.new(20, 0, 0)
            local p = PS:CreatePath()
            local function Fails(Want, F, ...)
                local Ok, Why = pcall(F, ...)
                assert(not Ok and Why == Want, `{Ok} {Why} (wanted {Want})`)
            end
            for _, F in { function(...) p:ComputeAsync(...) end, function(...) PS:FindPathAsync(...) end } do
                Fails("Argument 2 missing or nil", F)
                Fails("Argument 2 missing or nil", F, "x")
                Fails("Argument 1 missing or nil", F, nil, f)
                Fails("Unable to cast Array to Vector3", F, "x", {})
                Fails("Unable to cast CoordinateFrame to Vector3", F, CFrame.identity, f)
                Fails("Unable to cast Rect2D to Vector3", F, Rect.new(0, 0, 0, 0), f)
                Fails("Unable to cast string to Vector3", F, "5000, 0", f)
                Fails("PathfindingService: path request is too long.", F, "5000; 0; 0", o)
                Fails("PathfindingService: path request is too long.", F, o, Vector3.new(2000, 2000, 1000.5))
            end
            Fails("Argument 3 missing or nil", PS.ComputeRawPathAsync, PS, "x", {})
            Fails("Unable to cast string to float", PS.ComputeSmoothPathAsync, PS, "x", {}, "x")
            Fails("PathfindingService: path request is too long.", PS.ComputeRawPathAsync, PS, o, Vector3.new(0, 3000.5, 0), "5a")
            local Line
            table.sort({ 2, 1 }, function(A, B)
                if not Line then
                    Line = select(2, pcall(p.ComputeAsync, p, o, f))
                    Fails("PathfindingService: path request is too long.", p.ComputeAsync, p, o, Vector3.new(0, -math.huge, 0))
                end
                return A < B
            end)
            assert(Line == "thread is not yieldable", Line)

            local Changes = 0
            p.Changed:Connect(function() Changes += 1 end)
            for _ = 1, 3 do
                assert(select("#", p:ComputeAsync(o, Vector3.new(2000, 2000, 1000))) == 0)
                assert(p.Status == Enum.PathStatus.NoPath and #p:GetWaypoints() == 0 and p:CheckOcclusionAsync(1) == -1)
            end
            p:ComputeAsync(Vector3.new(0 / 0, 0, 0), f)
            for _, Member in { "FindPathAsync", "ComputeRawPathAsync", "ComputeSmoothPathAsync" } do
                local Found = PS[Member](PS, o, f, 100)
                assert(Found.ClassName == "Path" and Found ~= p and Found.Status == Enum.PathStatus.NoPath and #Found:GetWaypoints() == 0)
            end
            -- destroyed before and while it computes, and cancelled
            local Gone = PS:CreatePath()
            Gone:Destroy()
            Gone:ComputeAsync(o, f)
            task.defer(p.Destroy, p)
            p:ComputeAsync(o, f)
            local Cancelled = task.spawn(function()
                p:ComputeAsync(o, f)
                error("a cancelled thread ran")
            end)
            task.cancel(Cancelled)
            task.wait(0.3)
            assert(coroutine.status(Cancelled) == "dead" and Changes <= 1)
            print("done")
            "##,
            3.0,
        );
        done(&lines);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(missing, Vec::<String>::new());
    }
}

/// A computation answers at a step of a 10 Hz job: 6 frames a call in a row, 2 to 7 frames for a call made at Heartbeat and 1 to 6 for
/// one made at wait()'s resumptions; a step answers its calls in the order they were made, before the frame's wait() resumptions.
#[test]
fn computations_answer_at_the_steps_of_a_ten_hertz_job() {
    for options in [play(), server()] {
        let (lines, _) = run(
            options,
            r##"
            local RunService = game:GetService("RunService")
            local PS = game:GetService("PathfindingService")
            local o, f = Vector3.zero, Vector3.new(20, 0, 0)
            local p = PS:CreatePath()
            local Frame = 0
            RunService.PreAnimation:Connect(function() Frame += 1 end)
            local function Took()
                local From = Frame
                p:ComputeAsync(o, f)
                return Frame - From
            end
            -- (PreAnimation follows a frame's start: a call made at one counts its own frame)
            p:ComputeAsync(o, f)
            for _ = 1, 4 do
                local Frames = Took()
                assert(Frames == 6, Frames)
            end
            local function Range(Wait)
                local Least, Most = math.huge, 0
                for Index = 1, 12 do
                    for _ = 1, Index % 7 do task.wait() end
                    Wait()
                    local Frames = Took()
                    Least, Most = math.min(Least, Frames), math.max(Most, Frames)
                end
                return `{Least} {Most}`
            end
            -- (a call made after PreAnimation does not count its own frame: 2 to 7 frames on are 1 to 6 of these)
            local Beat, Wait = Range(function() RunService.Heartbeat:Wait() end), Range(wait)
            assert(Beat == "1 6", Beat)
            assert(Wait == "1 6", Wait)

            -- (a wait() thread resumes every other frame: of three rounds started a frame apart, some answer in one of its frames)
            local Order = {}
            local Beats
            local Alive = true
            local WithWait = 0
            task.spawn(function() while Alive do wait() table.insert(Order, "wait") end end)
            RunService.PreAnimation:Connect(function() table.insert(Order, "|") end)
            RunService.Heartbeat:Connect(function() Beats = time() end)
            for Round = 1, 3 do
                for _ = 1, Round do RunService.Heartbeat:Wait() end
                table.clear(Order)
                for _, Name in { "a", "b", "c" } do
                    task.spawn(function()
                        if Name == "b" then PS:FindPathAsync(o, f) else p:ComputeAsync(o, f) end
                        assert(time() == Beats, "time() is the last frame's")
                        table.insert(Order, Name)
                        task.defer(table.insert, Order, "deferred " .. Name)
                    end)
                end
                task.wait(0.3)
                local Text = table.concat(Order, " ")
                local Frame = string.match(Text, "| ([^|]*a b c[^|]*)|")
                assert(Frame == "a b c deferred a deferred b deferred c " or Frame == "a b c wait deferred a deferred b deferred c ", Text)
                if string.find(Frame, "wait") then WithWait += 1 end
            end
            Alive = false
            assert(WithWait > 0)
            print("done")
            "##,
            14.0,
        );
        done(&lines);
    }
}

/// Edit mode's scripts (a plugin's) get the same answers, and the call resumes there too.
#[test]
fn an_edit_run_answers_too() {
    let (lines, missing) = run(
        Options::default(),
        r##"
        local p = game:GetService("PathfindingService"):CreatePath()
        p:ComputeAsync(Vector3.zero, Vector3.one)
        assert(p.Status == Enum.PathStatus.NoPath and #p:GetWaypoints() == 0)
        print("done")
        "##,
        0.5,
    );
    done(&lines);
    assert_eq!(missing, Vec::<String>::new());
}

/// The scenes the routes below are found in: a floor at y 0, its top, and what stands on it
const SCENE: &str = r##"
    local PS = game:GetService("PathfindingService")
    local function Part(Size, Position, Class)
        local New = Instance.new(Class or "Part")
        New.Anchored, New.Size, New.Position, New.Parent = true, Size, Position, workspace
        return New
    end
    local function Compute(Parameters, Start, Finish)
        local Path = PS:CreatePath(Parameters)
        Path:ComputeAsync(Start, Finish)
        return Path, Path:GetWaypoints()
    end
    local Floor = Part(Vector3.new(60, 2, 60), Vector3.new(0, -1, 0))
    local A, B = Vector3.new(-20, 3, 0), Vector3.new(20, 3, 0)
"##;

/// A route on an open floor is the straight line between the points on it, cut to WaypointSpacing; its Status changes, and the next
/// computation without one takes it all back.
#[test]
fn an_open_floor_gives_a_straight_route() {
    for options in [play(), server()] {
        let (lines, missing) = run(
            options,
            &format!("{SCENE}{}", r##"
            local Path, Points = Compute(nil, A, B)
            assert(Path.Status == Enum.PathStatus.Success and #Points == 11, #Points)
            for Index, Point in Points do
                assert(Point.Position == Vector3.new(-24 + Index * 4, 0, 0) and Point.Action == Enum.PathWaypointAction.Walk and Point.Label == "", `{Index} {Point}`)
            end
            assert(#select(2, Compute({ WaypointSpacing = math.huge }, A, B)) == 2)
            assert(#select(2, Compute({ WaypointSpacing = 10 }, A, B)) == 5)
            -- a part's material at math.huge is still crossed (Studio 0.751, the docs_pathfinding_routes probe)
            assert(#select(2, Compute({ Costs = { Plastic = math.huge } }, A, B)) == 11)
            -- round a pillar, never nearer it than the agent's clearance: 1 stud for AgentRadius 2 (Studio 0.751, the
            -- studio_pathfinding_door_widths probe: it passes a 2-stud door)
            local Pillar = Part(Vector3.new(6, 20, 6), Vector3.new(0, 10, 0))
            local _, Round = Compute(nil, A, B)
            assert(#Round > 2)
            for _, Point in Round do
                local Away = Vector3.new(math.max(math.abs(Point.Position.X) - 3, 0), 0, math.max(math.abs(Point.Position.Z) - 3, 0))
                assert(math.max(Away.X, Away.Z) >= 1 - 1e-3, tostring(Point))
            end
            Pillar.CanCollide = false
            assert(#select(2, Compute(nil, A, B)) == 11)
            -- a character is no obstacle
            Pillar.CanCollide = true
            local Model = Instance.new("Model")
            Instance.new("Humanoid").Parent = Model
            Pillar.Parent, Model.Parent = Model, workspace
            assert(#select(2, Compute(nil, A, B)) == 11)
            local Statuses = 0
            Path:GetPropertyChangedSignal("Status"):Connect(function() Statuses += 1 end)
            Floor:Destroy()
            Path:ComputeAsync(A, B)
            task.wait()
            assert(Path.Status == Enum.PathStatus.NoPath and #Path:GetWaypoints() == 0 and Statuses == 1)
            print("done")
            "##),
            5.0,
        );
        done(&lines);
        assert_eq!(missing, Vec::<String>::new());
    }
}

/// Studio 0.751 (our automation tool, two sessions each): a turn depends on both sides of the gap, the depth of the wall
/// and the length of the floor. The same geometry repeats at the next tile corner and with X and Z exchanged.
#[test]
fn turns_through_an_opening_at_a_tile_corner() {
    for options in [play(), server()] {
        let (lines, missing) = run(
            options,
            &format!("{SCENE}{}", r##"
            local function Check(Width, Offset, Depth, Radius, Pass, Length, Swap)
                local function Axes(X, Y, Z)
                    return if Swap then Vector3.new(Z, Y, X) else Vector3.new(X, Y, Z)
                end
                local Origin = if Swap then Vector3.new(0, 0, 64) else Vector3.zero
                Floor.Size = Axes(Length, 2, 60)
                Floor.Position = Origin - Vector3.yAxis
                local Left, Right = Offset - Width/2, Offset + Width/2
                local L = Part(Axes(Depth, 20, Left + 30), Origin + Axes(0, 10, (Left - 30)/2))
                local R = Part(Axes(Depth, 20, 30 - Right), Origin + Axes(0, 10, (Right + 30)/2))
                local Path, Points = Compute({ AgentRadius = Radius }, Origin + Axes(-20, 3, 15), Origin + Axes(20, 3, 15))
                assert(Path.Status == (if Pass then Enum.PathStatus.Success else Enum.PathStatus.NoPath),
                    `{Width} {Offset} {Depth} {Radius} {Length} {Path.Status}`)
                assert((#Points > 0) == Pass)
                L:Destroy()
                R:Destroy()
            end
            Check(4, 0, 2, 8, true, 60)
            Check(4, 1, 2, 8, false, 60)
            Check(4, 0, 6, 8, false, 60)
            Check(8, 0.5, 2, 9, true, 60)
            Check(8, 0.5, 2, 9.5, false, 60)
            Check(4, 0, 2, 8, false, 54)
            Check(4, 0, 2, 9, true, 68)
            Check(8, 0, 2, 9.5, true, 60, true)
            Check(8, 0, 2, 10, false, 60, true)
            print("done")
            "##),
            5.0,
        );
        done(&lines);
        assert!(missing.is_empty(), "{missing:?}");
    }
}

/// Points inside a solid block are taken onto its top, where the route runs (Studio 0.751, the docs_path probe: Success, with four
/// waypoints for points 11.3 studs apart).
#[test]
fn points_inside_a_block_route_over_its_top() {
    let (lines, missing) = run(
        play(),
        &format!("{SCENE}{}", r##"
        local Block = Part(Vector3.new(64, 64, 64), Vector3.new(0, 200, 0))
        local Path, Points = Compute(nil, Vector3.new(0, 200, 0), Vector3.new(8, 200, 8))
        assert(Path.Status == Enum.PathStatus.Success and #Points == 4, #Points)
        assert(Points[1].Position == Vector3.new(0, 232, 0) and Points[4].Position == Vector3.new(8, 232, 8), tostring(Points[1].Position))
        print("done")
        "##),
        3.0,
    );
    done(&lines);
    assert_eq!(missing, Vec::<String>::new());
}

/// Jumps up, down and across a gap, none where AgentCanJump is off or over what is not traversable; the Terrain's ground and water
/// with their costs.
#[test]
fn routes_jump_and_cross_the_terrain() {
    let (lines, _) = run(
        play(),
        &format!("{SCENE}{}", r##"
        local function Jumps(Points)
            local Count = 0
            for _, Point in Points do
                if Point.Action == Enum.PathWaypointAction.Jump then
                    assert(Point.Label == "Jump")
                    Count += 1
                end
            end
            return Count
        end
        -- a block to go over, across the whole floor
        local Block = Part(Vector3.new(12, 5, 60), Vector3.new(0, 2.5, 0))
        local Path, Points = Compute(nil, A, B)
        assert(Path.Status.Name == "Success" and Jumps(Points) == 2, Jumps(Points))
        assert(Compute({ AgentCanJump = false }, A, B).Status.Name == "NoPath")
        Block.Size, Block.Position = Vector3.new(12, 9, 60), Vector3.new(0, 4.5, 0)
        assert(Compute(nil, A, B).Status.Name == "NoPath")
        Block:Destroy()
        -- a gap
        Floor:Destroy()
        local Left, Right = Part(Vector3.new(20, 2, 20), Vector3.new(-13, -1, 0)), Part(Vector3.new(20, 2, 20), Vector3.new(13, -1, 0))
        Path, Points = Compute(nil, A, B)
        assert(Path.Status.Name == "Success" and Jumps(Points) == 1, Jumps(Points))
        Right.Position += Vector3.new(10, 0, 0)
        assert(Compute(nil, A, B + Vector3.new(10, 0, 0)).Status.Name == "NoPath")
        Left:Destroy()
        Right:Destroy()
        -- the Terrain: a pond in the grass
        local Terrain = workspace.Terrain
        Terrain:FillBlock(CFrame.new(0, -4, 0), Vector3.new(80, 8, 80), Enum.Material.Grass)
        -- (water fills no solid cell: the pond is dug first)
        Terrain:FillBlock(CFrame.new(0, -4, 0), Vector3.new(16, 8, 40), Enum.Material.Air)
        Terrain:FillBlock(CFrame.new(0, -4, 0), Vector3.new(16, 8, 40), Enum.Material.Water)
        local function Wet(Parameters)
            local Path, Points = Compute(Parameters, A, B)
            assert(Path.Status.Name == "Success")
            for _, Point in Points do
                if math.abs(Point.Position.X) < 7 and math.abs(Point.Position.Z) < 19 then
                    return true
                end
            end
            return false
        end
        assert(Wet(nil) and not Wet({ Costs = { Water = 20 } }) and not Wet({ Costs = { Water = math.huge } }))
        assert(Compute({ Costs = { Grass = math.huge } }, A, B).Status.Name == "NoPath")
        print("done")
        "##),
        6.0,
    );
    done(&lines);
}

/// Blocked and Unblocked fire once for each change, with the waypoint's index, for a Path with a handler; a new computation starts
/// over.
#[test]
fn a_route_tells_when_it_is_blocked() {
    for options in [play(), server()] {
        let (lines, _) = run(
            options,
            &format!("{SCENE}{}", r##"
            local Path = Compute(nil, A, B)
            local Told = {}
            Path.Blocked:Connect(function(Index) table.insert(Told, Index) end)
            Path.Unblocked:Connect(function(Index) table.insert(Told, -Index) end)
            task.wait(0.5)
            local Wall = Part(Vector3.new(1, 10, 60), Vector3.new(0, 5, 0))
            task.wait(0.5)
            assert(table.concat(Told, " ") == "6", table.concat(Told, " "))
            -- (start counts from 0: 5 is the sixth waypoint, and from 6 the blocked sixth is behind)
            assert(Path:CheckOcclusionAsync(1) == 6 and Path:CheckOcclusionAsync(5) == 6 and Path:CheckOcclusionAsync(6) ~= 6)
            assert(Path:CheckOcclusionAsync(8) == -1)
            Wall.CanCollide = false
            task.wait(0.5)
            assert(table.concat(Told, " ") == "6 -6", table.concat(Told, " "))
            Floor.Position -= Vector3.new(0, 10, 0)
            task.wait(0.5)
            assert(table.concat(Told, " ") == "6 -6 1", table.concat(Told, " "))
            Floor.Position += Vector3.new(0, 10, 0)
            Wall.CanCollide = true
            Wall.Position += Vector3.new(40, 0, 0)
            Path:ComputeAsync(A, B)
            task.wait(0.5)
            assert(table.concat(Told, " ") == "6 -6 1", table.concat(Told, " "))
            assert(not pcall(Path.CheckOcclusionAsync, Path, 12) and not pcall(Path.CheckOcclusionAsync, Path, -1))
            print("done")
            "##),
            5.0,
        );
        done(&lines);
    }
}
