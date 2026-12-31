#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use crate::{Options, RunContext, world::tests::check_with};

fn check(source: &str) {
    check_on(RunContext::Client, source);
}

fn check_on(side: RunContext, source: &str) {
    let setup = r#"
            local post = game:GetService("RunService").PostSimulation
            local function step(n) for _ = 1, n do post:Wait() end end
            local function near(actual, wanted, tolerance)
                assert(math.abs(actual - wanted) < tolerance, tostring(actual) .. " versus " .. tostring(wanted))
            end
            local function block(position, size, anchored)
                local p = Instance.new("Part")
                p.Size, p.CFrame, p.Anchored = size, CFrame.new(position), anchored
                p.CustomPhysicalProperties = PhysicalProperties.new(1, 1, 0)
                p.Parent = workspace
                return p
            end
            local function rig(kind, position)
                local root = block(position, Vector3.new(2, 2, 2), false)
                local manager, moves = Instance.new("ControllerManager"), Instance.new(kind)
                local sensor = Instance.new("ControllerPartSensor")
                sensor.SearchDistance, sensor.Parent = 10, root
                moves.Parent = manager
                manager.RootPart, manager.ActiveController, manager.GroundSensor = root, moves, sensor
                manager.FacingDirection = Vector3.new(0, 0, -1)
                manager.Parent = workspace
                return root, manager, moves
            end
        "#;
    let local_player = side == RunContext::Client;
    check_with(Options { physics: true, mode: "play".into(), run_context: side, local_player, ..Options::default() }, &format!("{setup}\n{source}"), 10.0);
}

/// A walker on a floor that moves goes with it, and pushes a floor that is free down with its weight
#[test]
fn a_walker_stands_on_a_moving_and_on_a_free_floor() {
    check(r#"
            local belt = block(Vector3.new(0, 100, 0), Vector3.new(200, 2, 20), true)
            belt.AssemblyLinearVelocity = Vector3.new(6, 0, 0)
            local rider, _, moves = rig("GroundController", Vector3.new(0, 105, 0))
            moves.GroundOffset = 3
            step(90)
            near(rider.AssemblyLinearVelocity.X, 6, 0.2)
            near(rider.Position.Y, 105, 0.05)
            local raft = block(Vector3.new(0, 300, 0), Vector3.new(20, 1, 20), false)
            local hold = Instance.new("AlignPosition")
            hold.Mode, hold.Position, hold.MaxForce = Enum.PositionAlignmentMode.OneAttachment, raft.Position, 400 * 196.2 + 500
            hold.Attachment0, hold.Parent = Instance.new("Attachment", raft), raft
            step(60)
            near(raft.Position.Y, 300, 0.1)
            local _, _, stands = rig("GroundController", Vector3.new(0, 304.5, 0))
            stands.GroundOffset = 3
            step(60)
            assert(raft.Position.Y < 299, "the raft carries no weight: " .. tostring(raft.Position))
        "#);
}

/// Studio 0.751 (three sessions of our own automation tool): a root under its GroundOffset is raised by 9.99 studs a second
/// without gaining speed, to 0.99 of the offset, and a controller without a sensor keeps a floor it stands on down to
/// 1.8 x GroundOffset + 1.4 x half the root's height, where it finds a new one down to 1.4 x both
#[test]
fn a_root_is_raised_to_its_offset_and_keeps_its_floor() {
    check(r#"
            block(Vector3.new(0, 100, 0), Vector3.new(400, 2, 20), true)
            for index, gravity in { 0, 196.2 } do
                workspace.Gravity = gravity
                local root, _, moves = rig("GroundController", Vector3.new(index * 20, 103, 0))
                moves.GroundOffset = 3
                step(6)
                near(root.Position.Y, 103 + 0.1 * 9.99, 0.05)
                near(root.AssemblyLinearVelocity.Y, 0, 0.001)
                step(60)
                near(root.Position.Y, 104.97, 0.001)
            end
            workspace.Gravity = 0
            for index, case in { { 6.7, true }, { 6.9, false } } do
                local root, manager, moves = rig("GroundController", Vector3.new(-index * 20, 105, 0))
                moves.GroundOffset, manager.GroundSensor = 3, nil
                step(6)
                assert(moves.Active)
                root.CFrame = CFrame.new(-index * 20, 101 + case[1], 0)
                step(6)
                assert(moves.Active == case[2], case[1] .. " " .. tostring(moves.Active))
                root.CFrame = CFrame.new(-index * 20, 141, 0)
                step(6)
                root.CFrame = CFrame.new(-index * 20, 101 + case[1], 0)
                step(6)
                assert(not moves.Active, "found anew at " .. case[1])
            end
            -- one that walks up or down a slope goes along it, as fast as on the level (Studio 0.751: 9.4 3.4 0 on 20 degrees)
            workspace.Gravity = 196.2
            for index, turn in { 20, -20 } do
                local floor = block(Vector3.zero, Vector3.new(400, 2, 20), true)
                floor.CFrame = CFrame.new(0, 300, index * 40) * CFrame.Angles(0, 0, math.rad(turn))
                local root, manager, moves = rig("GroundController", floor.CFrame * Vector3.new(0, 4, 0))
                moves.GroundOffset, manager.BaseMoveSpeed, manager.MovingDirection = 2, 10, Vector3.xAxis
                step(60)
                near(root.AssemblyLinearVelocity.X, 9.397, 0.02)
                near(root.AssemblyLinearVelocity.Y, 3.42 * math.sign(turn), 0.02)
            end
        "#);
}

/// A root that comes to rest sleeps, and one whose controller is taken away falls
#[test]
fn a_root_falls_when_its_controller_or_its_floor_goes() {
    check(r#"
            local floor = block(Vector3.new(0, 100, 0), Vector3.new(20, 2, 20), true)
            local root, manager, moves = rig("GroundController", Vector3.new(0, 105, 0))
            moves.GroundOffset = 3
            step(150)
            near(root.Position.Y, 105, 0.05)
            manager.ActiveController = nil
            -- (caught again in the air: a root that has landed rests a twentieth of a stud in its floor, right where its sensor
            -- starts, and whether the floor is found then is not measured)
            step(6)
            assert(root.Position.Y < 104.5, "still held: " .. tostring(root.Position))
            manager.ActiveController = moves
            step(150)
            near(root.Position.Y, 105, 0.1)
            floor:Destroy()
            step(60)
            assert(root.Position.Y < 95, "held by nothing: " .. tostring(root.Position))
            assert(not moves.Active)
        "#);
}

/// Studio 0.751 (recording physics-probes/eng-phys/controller_rules/2026-12-17-085533-b4473f): an AirController that has been
/// active reads Active true from then on, and a SwimController's goes back to false
#[test]
fn an_air_controller_stays_active() {
    check(r#"
            workspace.Gravity = 0
            local root, manager, air = rig("AirController", Vector3.new(0, 300, 0))
            local swim = Instance.new("SwimController")
            swim.Parent = manager
            step(5)
            assert(air.Active and not swim.Active)
            manager.ActiveController = swim
            step(5)
            assert(air.Active and swim.Active)
            manager.ActiveController = nil
            step(5)
            assert(air.Active and not swim.Active)
            manager.RootPart = nil
            air.Parent = nil
            step(5)
            assert(air.Active)
            local never = Instance.new("AirController")
            never.Parent = manager
            step(5)
            assert(not never.Active)
        "#);
}

/// The same recording: a root turned 10 degrees from its truss climbs at 1.4, 7.9, -0.2 for a MovingDirection of 0, 0, -1 at
/// BaseMoveSpeed 8, and stays turned
#[test]
fn a_climber_moves_the_way_its_root_faces() {
    check(r#"
            workspace.Gravity = 196.2
            local truss = Instance.new("TrussPart")
            truss.Size, truss.CFrame, truss.Anchored, truss.Parent = Vector3.new(2, 40, 2), CFrame.new(0, 300, -3.5), true, workspace
            local root, manager, moves = rig("ClimbController", Vector3.new(0, 300, 0))
            root.CFrame = CFrame.new(0, 300, 0) * CFrame.Angles(0, math.rad(10), 0)
            local sensor = root:FindFirstChildOfClass("ControllerPartSensor")
            sensor.SensorMode = Enum.SensorMode.Ladder
            manager.GroundSensor, manager.ClimbSensor = nil, sensor
            manager.BaseMoveSpeed, manager.MovingDirection = 8, Vector3.new(0, 0, -1)
            step(20)
            assert(moves.Active)
            local speed = root.AssemblyLinearVelocity
            near(speed.X, 1.37, 0.1)
            near(speed.Y, 7.88, 0.1)
            near(speed.Z, -0.24, 0.1)
            near(root.CFrame.LookVector.X, -math.sin(math.rad(10)), 0.01)
        "#);
}

/// Studio 0.751 (recordings physics-probes/eng-phys/sensor_ladder_reach/2026-12-17-084917-f623fc and fit_floors/2026-12-17-070010-157f15):
/// a ladder sensor reaches 1.5 SearchDistances from its part's centre, and a floor sensor starts lower under a part that leans
#[test]
fn a_sensor_reaches_as_far_as_studio_s() {
    check(r#"
            local function ladder(x, face)
                local truss = Instance.new("TrussPart")
                truss.Size, truss.CFrame, truss.Anchored, truss.Parent = Vector3.new(2, 20, 2), CFrame.new(x, 300, -face - 1), true, workspace
                local sensor = Instance.new("ControllerPartSensor")
                sensor.SensorMode, sensor.SearchDistance = Enum.SensorMode.Ladder, 2
                sensor.Parent = block(Vector3.new(x, 300, 0), Vector3.new(2, 2, 1), true)
                return sensor.SensedPart == truss
            end
            assert(ladder(0, 2.9), "a truss 2.9 away is out of reach")
            assert(not ladder(40, 3.1), "a truss 3.1 away is in reach")
            local function floor(x, depth)
                local under = block(Vector3.new(x, 500 - depth - 0.5, 0), Vector3.new(16, 1, 16), true)
                local sensor = Instance.new("ControllerPartSensor")
                sensor.SearchDistance = 3
                local part = block(Vector3.new(x, 500, 0), Vector3.new(2, 2, 1), true)
                part.CFrame *= CFrame.Angles(0, 0, math.rad(60))
                sensor.Parent = part
                return sensor.SensedPart == under
            end
            assert(not floor(100, 1.15), "a floor 1.15 under a leaning part is found")
            assert(floor(140, 1.3), "a floor 1.3 under a leaning part is not found")
            assert(floor(180, 4.15), "a floor 4.15 under a leaning part is not found")
            assert(not floor(220, 4.3), "a floor 4.3 under a leaning part is found")
        "#);
}

/// Studio 0.751 (recording physics-probes/eng-phys/controller_rules/2026-12-17-094229-e1d5e7): an AirController leaves a root at
/// rest facing as it does, and turns it to FacingDirection once MovingDirection moves it
#[test]
fn an_air_controller_turns_a_root_that_moves() {
    check(r#"
            workspace.Gravity = 0
            local root, manager = rig("AirController", Vector3.new(0, 300, 0))
            manager.FacingDirection = Vector3.new(1, 0, 0)
            step(120)
            assert(root.CFrame.LookVector.Z < -0.999, "a root at rest turned: " .. tostring(root.CFrame.LookVector))
            manager.MovingDirection = Vector3.new(0, 0.01, 0)
            step(180)
            assert(root.CFrame.LookVector.X > 0.99, "a moving root did not turn: " .. tostring(root.CFrame.LookVector))
        "#);
}

/// Studio 0.751 (tools/parity/probes/studio_physics_controller_no_facing.luau): with no MovingDirection an AirController that keeps its
/// angular momentum leaves a root's turning alone, and one that does not turns it to FacingDirection from rest too. A FacingDirection of
/// zero leaves the one before.
#[test]
fn an_air_controller_that_keeps_its_momentum_turns_nothing_without_a_moving_direction() {
    check(r#"
            workspace.Gravity = 0
            local keeping, keeper, keeps = rig("AirController", Vector3.new(0, 300, 0))
            local turning, turner, turns = rig("AirController", Vector3.new(20, 300, 0))
            local rested, rester, rests = rig("AirController", Vector3.new(40, 300, 0))
            keeps.MaintainAngularMomentum, turns.MaintainAngularMomentum, rests.MaintainAngularMomentum = true, false, false
            for _, manager in { keeper, turner, rester } do
                manager.BaseTurnSpeed = 1
                manager.FacingDirection = Vector3.xAxis
                manager.FacingDirection = Vector3.zero
                assert(manager.FacingDirection == Vector3.xAxis, tostring(manager.FacingDirection))
            end
            keeping.AssemblyAngularVelocity, turning.AssemblyAngularVelocity = Vector3.new(0, 3, 0), Vector3.new(0, 3, 0)
            step(60)
            assert(keeping.AssemblyAngularVelocity.Y > 2, "stopped spinning: " .. tostring(keeping.AssemblyAngularVelocity))
            near(turning.AssemblyAngularVelocity.Y, -1, 0.05)
            near(rested.AssemblyAngularVelocity.Y, -1, 0.05)
            step(120)
            assert(turning.CFrame.LookVector.X > 0.99 and rested.CFrame.LookVector.X > 0.99, tostring(turning.CFrame.LookVector))
        "#);
}

/// Studio 0.751, api_air_ground_fast_late, api_air_opposed and api_air_opposed_limits. A fresh
/// direction on an active root, measured at the end of one 60 Hz step. The sign is about UpDirection.
#[test]
fn an_air_controller_uses_the_side_of_the_goal_and_obeys_both_limits() {
    check(r#"
            workspace.Gravity = 0
            local cases = {}
            local function change(goal, wanted, torque)
                local root, manager, control = rig("AirController", Vector3.new(#cases * 10, 300, 0))
                manager.MovingDirection = Vector3.new(0, 0.01, 0)
                manager.BaseTurnSpeed = 1000
                control.TurnMaxTorque = torque or 100000
                control.MaintainAngularMomentum = false
                table.insert(cases, {root, manager, goal, wanted})
            end
            change(CFrame.Angles(0, math.rad(45), 0).LookVector, 4.033)
            change(CFrame.Angles(0, math.rad(120), 0).LookVector, 5.377)
            change(CFrame.Angles(0, math.rad(-120), 0).LookVector, -5.377)
            change(CFrame.Angles(0, math.rad(170), 0).LookVector, -8.071)
            change(CFrame.Angles(0, math.rad(-170), 0).LookVector, -8.061)
            change(Vector3.zAxis, 0)
            change(Vector3.new(0.0001, 0, 1), -4.033)
            change(Vector3.new(-0.00005, 0, 1), 8.066)
            change(Vector3.new(-0.0001, 0, 1), 31.25, 10000)
            change(Vector3.new(-0.0003, 0, 1), -12.099)
            step(42)
            for _, item in cases do item[2].FacingDirection = item[3] end
            step(1)
            for _, item in cases do near(item[1].AssemblyAngularVelocity.Y, item[4], 0.002) end
        "#);
}

/// Both directions nearly opposite use the same sign in the air. On the floor the root
/// takes the shorter turn. Studio 0.751, api_air_turn_width, api_air_turn_detail and api_turn_band_free.
#[test]
fn an_air_controller_turns_the_long_way_only_in_the_back_arc() {
    for side in [RunContext::Client, RunContext::Server] {
        check_on(side, r#"
            workspace.Gravity = 0
            block(Vector3.new(0, 99, 0), Vector3.new(500, 2, 100), true)
            local rigs = {}
            local function turn(kind, angle, offset, sign, speed)
                local air = kind == "AirController"
                local root, manager, control = rig(kind, Vector3.new(#rigs * 12, air and 180 or 103, 0))
                root.CanCollide = false
                root.CFrame *= CFrame.Angles(0, math.rad(angle + offset), 0)
                manager.MovingDirection = Vector3.new(0, 0.01, 0)
                manager.BaseTurnSpeed = speed
                manager.FacingDirection = CFrame.Angles(0, math.rad(offset), 0).LookVector
                if air then
                    control.TurnMaxTorque = 100000
                    control.MaintainAngularMomentum = false
                else
                    control.GroundOffset = 1
                end
                table.insert(rigs, {root, sign * speed})
            end
            turn("AirController", -162.54, 0, 1, 1)
            turn("AirController", -162.55, 0, -1, 1)
            turn("AirController", -170, 90, -1, 2)
            turn("AirController", 170, -30, -1, 2)
            turn("AirController", -15, 0, 1, 1)
            turn("GroundController", -170, 0, 1, 1)
            step(5)
            for _, item in rigs do near(item[1].AssemblyAngularVelocity.Y, item[2], 0.05) end
        "#);
    }
}

/// A sideways turn against balance rolls the body. As the root rises it briefly turns around
/// the vertical, on either side. Swapping the air controller between steps on that same root
/// keeps this, a step without a turn drops it (Studio 0.751, api_air_roll_lifecycle).
#[test]
fn an_air_turn_against_balance_leaves_a_load_on_its_root() {
    for side in [RunContext::Client, RunContext::Server] {
        check_on(side, r#"
            workspace.Gravity = 0
            local cases = {}
            for _, mode in {"normal", "switch", "idle", "no torque"} do
                for _, sign in {-1, 1} do
                    local root, manager, air = rig("AirController", Vector3.new(20 * #cases, 120, 0))
                    root.CanCollide = false
                    air.TurnMaxTorque, air.MaintainAngularMomentum = 100000, false
                    manager.BaseTurnSpeed, manager.MovingDirection = 1, Vector3.new(0, 0.01, 0)
                    table.insert(cases, {root = root, manager = manager, air = air, sign = sign, mode = mode})
                end
            end
            step(30)
            for _, c in cases do c.manager.UpDirection = Vector3.new(0.01, 1, 0) end
            step(30)
            for _, c in cases do c.manager.FacingDirection = Vector3.xAxis * c.sign end
            step(120)
            for _, c in cases do
                near(c.root.CFrame.UpVector.X, 1, 0.001)
                near(c.root.CFrame.LookVector.Z, -1, 0.001)
                c.manager.FacingDirection = -Vector3.zAxis
                if c.mode == "switch" then
                    local nextAir = c.air:Clone()
                    nextAir.Parent = c.manager
                    c.manager.ActiveController = nextAir
                elseif c.mode == "idle" then
                    c.air.MaintainAngularMomentum = true
                    c.manager.MovingDirection = Vector3.zero
                elseif c.mode == "no torque" then
                    c.air.TurnMaxTorque = 0
                end
            end
            step(1)
            for _, c in cases do
                near(c.root.AssemblyAngularVelocity.Y, 0, 0.01)
                if c.mode == "idle" then c.manager.MovingDirection = Vector3.new(0, 0.01, 0) end
                if c.mode == "no torque" then c.air.TurnMaxTorque = 100000 end
            end
            step(1)
            for _, c in cases do
                local turns = c.mode == "normal" or c.mode == "switch"
                near(c.root.AssemblyAngularVelocity.Y, if turns then -0.967 * c.sign else 0, if turns then 0.15 else 0.01)
            end
        "#);
    }
}

/// Studio 0.751, api_air_roll_torque. At 89 degrees with the goal raised 0.3, a strong enough
/// balance holds the top upright. Otherwise it spends its torque on the roll and cannot stop it.
#[test]
fn the_turn_and_the_balance_each_have_a_torque_limit() {
    check(r#"
        workspace.Gravity = 0
        local cases = {{100, 0.4, 6.55}, {10000, 2.19, 6.45}, {50000, 9.44, 6.03}, {100000, 18.15, 0}}
        for i, t in cases do
            local root, manager, air = rig("AirController", Vector3.new(20 * i, 120, 0))
            air.MaintainAngularMomentum, air.TurnMaxTorque, air.BalanceMaxTorque = false, 100000, t[1]
            manager.BaseTurnSpeed = 1000
            t[4], t[5] = root, manager
        end
        local edge, turner, control = rig("AirController", Vector3.new(120, 120, 0))
        control.MaintainAngularMomentum, control.TurnMaxTorque, control.BalanceMaxTorque = false, 100000, 150000
        turner.BaseTurnSpeed = 1000
        step(42)
        turner.FacingDirection = (CFrame.Angles(0, math.rad(90.01), 0).LookVector + Vector3.new(0, 0.3, 0)).Unit
        local goal = CFrame.Angles(0, math.rad(89), 0).LookVector + Vector3.new(0, 0.3, 0)
        for _, t in cases do t[5].FacingDirection = goal.Unit end
        step(1)
        for _, t in cases do
            local w = t[4].AssemblyAngularVelocity
            near(w.Y, t[2], 0.02)
            near(w.Z, t[3], 0.02)
        end
        near(edge.AssemblyAngularVelocity.Y, 0.182, 0.01)
        step(2)
        assert(math.abs(edge.AssemblyAngularVelocity.Y) < 0.25 and edge.AssemblyAngularVelocity.Z > 0)
    "#);
}

/// A manager ignores small changes of direction before firing a signal. A short movement
/// keeps its length, even when the change in angle alone would leave a unit vector alone.
/// Studio 0.751, api_controller_write, api_controller_write_size and api_controller_write_band.
#[test]
fn a_controller_keeps_its_direction_on_a_small_write() {
    check(r#"
        for _, name in {"MovingDirection", "FacingDirection", "UpDirection"} do
            local m = Instance.new("ControllerManager")
            m[name] = Vector3.yAxis
            local n = 0
            m:GetPropertyChangedSignal(name):Connect(function() n += 1 end)
            m[name] = Vector3.new(0.0014, 1, 0)
            assert(m[name] == Vector3.yAxis, name)
            m[name] = Vector3.new(0.0015, 1, 0)
            assert(m[name].X > 0.0014, name)
            step(2)
            assert(n == 1, name .. " " .. n)
        end
        local m = Instance.new("ControllerManager")
        m.MovingDirection = Vector3.new(0, 0.5, 0)
        m.MovingDirection = Vector3.new(0.0000009, 0.5, 0)
        assert(m.MovingDirection.X == 0)
        m.MovingDirection = Vector3.new(0.0000011, 0.5, 0)
        assert(m.MovingDirection.X > 0)
        m.MovingDirection = Vector3.new(0.99998, 0, 0)
        assert(m.MovingDirection.X < 1)
        m.MovingDirection = Vector3.new(0.99999, 0, 0)
        assert(m.MovingDirection == Vector3.xAxis)
        local sensor = Instance.new("ControllerPartSensor")
        sensor.HitNormal = Vector3.yAxis
        sensor.HitNormal = Vector3.new(0.001, 1, 0)
        assert(sensor.HitNormal.X > 0)
    "#);
}

/// Studio 0.751 (tools/parity/probes/studio_physics_controller_turn_limit.luau): an active
/// AirController turns as fast as BaseTurnSpeed was when it became active. A change of its TurnMaxTorque takes the limit off, also one
/// undone at once, until it is made active again; an anchored root doesn't end that, and MoveMaxForce changes nothing
#[test]
fn an_active_air_controller_keeps_its_turn_speed_until_its_limits_change() {
    check(r#"
            workspace.Gravity = 0
            local roots, managers, airs = {}, {}, {}
            for at = 1, 6 do
                roots[at], managers[at], airs[at] = rig("AirController", Vector3.new(at * 20, 300, 0))
                managers[at].BaseTurnSpeed = 1
                managers[at].MovingDirection = Vector3.new(0, 0.01, 0)
                managers[at].FacingDirection = -Vector3.zAxis
                airs[at].TurnMaxTorque = 100000
            end
            step(5)
            managers[1].BaseTurnSpeed = 3
            airs[2].TurnMaxTorque = 0
            airs[2].TurnMaxTorque = 100000
            airs[3].MoveMaxForce = 500
            for at = 4, 6 do airs[at].TurnMaxTorque = 50000 end
            managers[4].ActiveController = nil
            managers[4].ActiveController = airs[4]
            managers[5].ActiveController = nil
            roots[6].Anchored = true
            step(5)
            managers[5].ActiveController = airs[5]
            roots[6].Anchored = false
            for at = 1, 6 do managers[at].FacingDirection = Vector3.xAxis end
            step(5)
            for at, speed in { -1, -10, -1, -1, -1, -10 } do
                near(roots[at].AssemblyAngularVelocity.Y, speed, if speed == -1 then 0.05 else 2)
            end
        "#);
}

/// Studio 0.751 (recording physics-probes/eng-phys/sensor_floor_lean/2026-12-17-094229-5fd714): where a floor sensor starts under
/// parts of two sizes that lean about Z and about X
#[test]
fn a_floor_sensor_starts_lower_under_a_part_that_leans() {
    check(r#"
            local x = 0
            local function floor(size, turn, depth)
                x += 40
                local under = block(Vector3.new(x, 500 - depth - 0.5, 0), Vector3.new(16, 1, 16), true)
                local sensor = Instance.new("ControllerPartSensor")
                sensor.SearchDistance = 3
                local part = block(Vector3.new(x, 500, 0), size, true)
                part.CFrame *= turn
                sensor.Parent = part
                return sensor.SensedPart == under
            end
            local function starts(size, turn, first)
                assert(not floor(size, turn, first - 0.05), "a floor found over " .. first)
                assert(floor(size, turn, first), "no floor found at " .. first)
            end
            local small, tall = Vector3.new(2, 2, 1), Vector3.new(2, 4, 1)
            local function z(degrees) return CFrame.Angles(0, 0, math.rad(degrees)) end
            local function about_x(degrees) return CFrame.Angles(math.rad(degrees), 0, 0) end
            starts(small, z(30), 1.15)
            starts(small, z(70), 1.2)
            starts(small, about_x(50), 0.85)
            starts(small, about_x(90), 0.5)
            starts(tall, z(50), 1.85)
            starts(tall, z(80), 1.25)
            starts(tall, about_x(30), 1.75)
            starts(tall, about_x(70), 1.05)
        "#);
}

/// Studio 0.751 (recording physics-probes/eng-phys/sensor_reads/2026-12-17-094229-780965): a sensor that has been read, or on a
/// server has seen a step, keeps its outputs until its own inputs change. A client's looks when it is first read, however long
/// ago it was made (tools/parity/probes/studio_physics_sensor_reads.luau).
#[test]
fn a_sensor_keeps_its_outputs_until_its_own_inputs_change() {
    for side in [RunContext::Client, RunContext::Server] {
        check_on(side, &format!("local Server = {}\n{SENSOR_READS}", side == RunContext::Server));
    }
}

const SENSOR_READS: &str = r#"
            local function sensor(x)
                local made = Instance.new("ControllerPartSensor")
                made.SearchDistance = 5
                local part = block(Vector3.new(x, 300, 0), Vector3.new(2, 2, 1), true)
                made.Parent = part
                return made, part
            end
            local function floor(x) return block(Vector3.new(x, 297, 0), Vector3.new(8, 1, 8), true) end
            local new = sensor(0)
            local under = floor(0)
            assert(new.SensedPart == under, "a new sensor misses a floor made right after it")
            local late = sensor(40)
            step(2)
            floor(40)
            assert((late.SensedPart == nil) == Server, "a sensor first read some steps after it was made")
            late = sensor(200)
            assert(late.SensedPart == nil)
            floor(200)
            late.SearchDistance = 5
            assert(late.SensedPart == nil, "the same SearchDistance looked again")
            late.SearchDistance = 6
            assert(late.SensedPart ~= nil, "another SearchDistance did not look again")
            local moved, part = sensor(80)
            assert(moved.SensedPart == nil)
            local under = floor(80)
            step(2)
            assert(moved.SensedPart == nil, "a sensor that was read found a floor made later")
            part.CFrame += Vector3.new(0, 0.01, 0)
            assert(moved.SensedPart == under, "a moved part did not look again")
            under.CFrame -= Vector3.new(0, 50, 0)
            step(2)
            assert(moved.SensedPart == under, "a floor that moved away was noticed")
            local manual = sensor(120)
            manual.UpdateType = Enum.SensorUpdateType.Manual
            step(2)
            floor(120)
            step(2)
            assert(manual.SensedPart == nil)
            manual.UpdateType = Enum.SensorUpdateType.OnRead
            assert(manual.SensedPart ~= nil, "back on OnRead it did not look")
            -- (recording parity-server/docs_sensor_update_type/2026-12-17-111012-60e89f: one that was read before it went Manual
            -- keeps what a script wrote once it is OnRead again)
            local written, holder = sensor(160)
            local slab = floor(160)
            assert(written.SensedPart == slab)
            written.UpdateType = Enum.SensorUpdateType.Manual
            slab:Destroy()
            step(2)
            written.SensedPart = holder
            step(2)
            written.UpdateType = Enum.SensorUpdateType.OnRead
            assert(written.SensedPart == holder, "back on OnRead it looked again")
        "#;

/// Studio 0.751 (recording physics-probes/eng-phys/swim_turns/2026-12-17-101753-06f1e5): a swimming root lying on its side rolls
/// about its length until its right side is level, which the Roll properties limit, and turns its top to a new FacingDirection
/// about its own Z axis, which the Pitch properties limit
#[test]
fn a_swim_controller_rolls_about_its_length() {
    check(r#"
            workspace.Gravity = 0
            local function swimmer(x, turned, facing, change)
                local root = Instance.new("Part")
                root.Size = Vector3.new(2, 2, 2)
                root.CanCollide = false
                root.CFrame = CFrame.new(x, 300, 0) * turned
                root.Parent = workspace
                local manager = Instance.new("ControllerManager")
                manager.RootPart, manager.BaseTurnSpeed, manager.FacingDirection = root, 5, facing
                local swim = Instance.new("SwimController")
                swim.PitchMaxTorque, swim.PitchSpeedFactor, swim.RollMaxTorque, swim.RollSpeedFactor = 100000, 1, 100000, 1
                for name, value in change or {} do swim[name] = value end
                swim.Parent = manager
                manager.ActiveController = swim
                manager.Parent = workspace
                return root
            end
            -- lying with its top ahead, and turned a quarter about its length
            local side = CFrame.Angles(-math.pi / 2, 0, 0) * CFrame.Angles(0, math.pi / 2, 0)
            local ahead = Vector3.new(0, 0, -1)
            local rolls, held = swimmer(0, side, ahead), swimmer(20, side, ahead, { RollMaxTorque = 0 })
            -- lying with its top ahead, and told to face its right
            local lying = CFrame.Angles(-math.pi / 2, 0, 0)
            local turns, free, stays = swimmer(40, lying, Vector3.xAxis), swimmer(60, lying, Vector3.xAxis, { RollMaxTorque = 0 }), swimmer(80, lying, Vector3.xAxis, { PitchMaxTorque = 0 })
            step(150)
            assert(rolls.CFrame.LookVector.Y < -0.999 and rolls.CFrame.UpVector.Z < -0.999, `it did not roll level: {rolls.CFrame.LookVector}`)
            assert(math.abs(held.CFrame.RightVector.Y) > 0.999, `it rolled with no roll torque: {held.CFrame.RightVector}`)
            assert(turns.CFrame.UpVector.X > 0.999 and free.CFrame.UpVector.X > 0.999, `it did not turn its top: {turns.CFrame.UpVector} {free.CFrame.UpVector}`)
            assert(stays.CFrame.UpVector.Z < -0.999, `it turned its top with no pitch torque: {stays.CFrame.UpVector}`)
        "#);
}

/// Studio 0.751 (recording automation/client/zz_turn_left/20261223T190132Z-f359): a swimming root told to face 10 degrees to its
/// right still turns 0.0874 degrees off after 38 frames, and has stopped at its goal 2 frames later
#[test]
fn a_swim_controller_closes_its_last_tenth_of_a_degree_at_once() {
    check(r#"
            workspace.Gravity = 0
            local root = Instance.new("Part")
            root.Size, root.CanCollide, root.CFrame = Vector3.new(2, 2, 2), false, CFrame.new(0, 300, 0) * CFrame.Angles(-math.pi / 2, 0, 0)
            root.Parent = workspace
            local manager = Instance.new("ControllerManager")
            manager.RootPart, manager.BaseTurnSpeed, manager.FacingDirection = root, 5, Vector3.new(0, 0, -1)
            local swim = Instance.new("SwimController")
            swim.PitchMaxTorque, swim.PitchSpeedFactor, swim.RollMaxTorque, swim.RollSpeedFactor = 100000, 1, 100000, 1
            swim.Parent = manager
            manager.ActiveController = swim
            manager.Parent = workspace
            step(60)
            local goal = CFrame.Angles(0, math.rad(-10), 0).LookVector
            local function left() return math.deg(root.CFrame.UpVector:Cross(goal).Magnitude) end
            manager.FacingDirection = goal
            step(30)
            assert(left() > 0.15 and root.AssemblyAngularVelocity.Magnitude > 0.02, `it is still turning: {left()}`)
            step(15)
            assert(left() < 0.002 and root.AssemblyAngularVelocity.Magnitude == 0, `it has stopped at its goal: {left()} {root.AssemblyAngularVelocity.Magnitude}`)
        "#);
}

/// Studio 0.751 (recording physics-probes/eng-phys/controller_rules/2026-12-17-094229-e1d5e7): a ladder sensor on a part turned
/// 10 degrees from a truss finds it and reports the way back along its own look; turned 30 degrees its rays miss the truss
#[test]
fn a_ladder_sensor_turned_from_its_truss() {
    check(r#"
            local function ladder(x, degrees)
                local truss = Instance.new("TrussPart")
                truss.Size, truss.CFrame, truss.Anchored, truss.Parent = Vector3.new(2, 80, 2), CFrame.new(x, 300, -3), true, workspace
                local sensor = Instance.new("ControllerPartSensor")
                sensor.SensorMode, sensor.SearchDistance = Enum.SensorMode.Ladder, 10
                local part = block(Vector3.new(x, 300, 0), Vector3.new(2, 2, 1), true)
                part.CFrame *= CFrame.Angles(0, math.rad(degrees), 0)
                sensor.Parent = part
                return sensor, truss
            end
            local turned, truss = ladder(0, 10)
            assert(turned.SensedPart == truss, "a truss turned 10 degrees is not found")
            assert((turned.HitNormal - Vector3.new(0.174, 0, 0.985)).Magnitude < 0.002, tostring(turned.HitNormal))
            assert((turned.HitFrame.Position - Vector3.new(-0.35, 298.4, -2)).Magnitude < 0.02, tostring(turned.HitFrame.Position))
            assert(ladder(40, 20).SensedPart ~= nil, "a truss turned 20 degrees is not found")
            assert(ladder(80, 30).SensedPart == nil, "a truss turned 30 degrees is found")
        "#);
}
