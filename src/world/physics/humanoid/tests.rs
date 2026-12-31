#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::rc::Rc;
use crate::{Engine, Options, RunContext, lua, world::tests::run};
pub(super) use crate::world::tests::scene;

pub(super) const RIG: &str = r#"
    local function part(parent, name, size, pos, collide)
        local p = Instance.new("Part")
        p.Name, p.Size, p.CFrame, p.CanCollide = name, size, CFrame.new(pos), collide
        p.Parent = parent
        return p
    end
    local floor = part(workspace, "Floor", Vector3.new(128, 1, 128), Vector3.new(0, -0.5, 0), true)
    floor.Anchored, floor.Material = true, Enum.Material.Concrete
    local model = Instance.new("Model")
    local root = part(model, "HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(0, 3, 0), false)
    root.RootPriority = 127
    local function limb(name, size, offset, parent, joint)
        local p = part(model, name, size, root.Position + offset, name == "Torso" or name == "Head")
        local m = Instance.new("Motor6D")
        m.Name, m.Part0, m.Part1, m.C0, m.Parent = joint, parent, p, parent.CFrame:ToObjectSpace(p.CFrame), parent
        return p
    end
    local torso = limb("Torso", Vector3.new(2,2,1), Vector3.zero, root, "RootJoint")
    limb("Head", Vector3.new(2,1,1), Vector3.new(0,1.5,0), torso, "Neck")
    for _, sign in {-1, 1} do
        local side = if sign < 0 then "Left" else "Right"
        limb(side .. " Arm", Vector3.new(1,2,1), Vector3.new(sign * 1.5,0,0), torso, side .. " Shoulder")
        limb(side .. " Leg", Vector3.new(1,2,1), Vector3.new(sign * 0.5,-2,0), torso, side .. " Hip")
    end
    local h = Instance.new("Humanoid")
    h.RigType, h.Parent = Enum.HumanoidRigType.R6, model
    model.PrimaryPart, model.Parent = root, workspace
    local post = game:GetService("RunService").PostSimulation
    local function frames(n) for _ = 1, n do post:Wait() end end
"#;

fn check(context: RunContext, case: &str) {
    let (engine, lua) = scene(context);
    run(&lua, &engine, &format!("{RIG}\nframes(75)\n{case}"));
}

#[test]
fn a_ledge_among_the_five_walk_rays_holds_their_mean_height() {
    // Readings of 2026-12-23 (two Roblox 0.751 play tests): a character that stood with one of the five
    // rays over a one-stud box stood 0.2 stud up, and one standing beside a box its rays miss stood on the floor.
    for context in [RunContext::Server, RunContext::Client] {
        check(context, r#"
            local floor = Instance.new("Part")
            floor.Name, floor.Anchored, floor.Size, floor.Position, floor.Parent = "LedgeFloor", true, Vector3.new(60, 1, 60), Vector3.new(500, -.5, 0), workspace
            local box = Instance.new("Part")
            box.Name, box.Anchored, box.Size, box.Parent = "LedgeBox", true, Vector3.new(8, 1, 6), workspace
            for _, case in { { 3.7, .2 }, { 3.3, .4 }, { 2.9, .6 }, { 3.9, 0 } } do
                box.Position = Vector3.new(500, .5, case[1])
                root.CFrame = CFrame.new(500, h.HipHeight + 3 + case[2], 0)
                root.AssemblyLinearVelocity = Vector3.zero
                frames(90)
                local up = root.Position.Y - 3 - h.HipHeight
                assert(math.abs(up - case[2]) < .002, `{case[1]}: {up}`)
            end
        "#);
    }
}

#[test]
fn a_camera_relative_client_turns_its_own_character_with_the_camera() {
    // Readings of 2026-12-23 and 24 (two Studio 0.751 play tests each, parity/rui_rotation_type_3 to _10): from the frame's Stepped on the
    // root faces the way from the camera to its Focus, whole at once at every angle, walking or still; AutoRotate off holds it.
    let options = Options { physics: true, mode: "play".into(), run_context: RunContext::Client, local_player: true, ..Options::default() };
    let engine = Engine::new(options).unwrap();
    let lua = crate::luau::Lua::new().expect("VM");
    lua::start(&lua, &engine).unwrap();
    run(&lua, &engine, &format!("{RIG}\nframes(75)\n{}", r#"
        local player = game:GetService("Players").LocalPlayer
        player.Character = model
        local settings = UserSettings():GetService("UserGameSettings")
        local camera = workspace.CurrentCamera
        camera.CameraType = Enum.CameraType.Scriptable
        camera.CameraSubject = h
        local turn, pitch = 0, -20
        local function yaw() return math.deg(math.atan2(-root.CFrame.LookVector.X, -root.CFrame.LookVector.Z)) end
        local function off(by) return math.abs((yaw() - turn + 540) % 360 - 180 - (by or 0)) end
        local at
        game:GetService("RunService").PreSimulation:Connect(function() at = off() end)
        local function to(by, tilt)
            turn, pitch = (turn + by) % 360, tilt or -20
            camera.CFrame = CFrame.new(root.Position) * CFrame.Angles(0, math.rad(turn), 0) * CFrame.Angles(math.rad(pitch), 0, 0) * CFrame.new(0, 0, 12)
            camera.Focus = CFrame.new(root.Position)
            post:Wait()
        end
        to(60)
        assert(at > 59, `turned as MovementRelative: {at}`)
        settings.RotationType = Enum.RotationType.CameraRelative
        to(0)
        frames(30)
        local told = 0
        root:GetPropertyChangedSignal("CFrame"):Connect(function() told += 1 end)
        -- (the motor holds half the turn for the frame's four ticks: 1.7453 rad/s after the first for 60 degrees)
        for by, spin in { [0] = 0, [5.7] = 0, [5.75] = .3548, [30] = 1.851, [60] = 3.702, [170] = 10.49, [-100] = -6.171 } do
            to(by)
            assert(at < .01, `{by}: {at}`)
            assert(math.abs(root.AssemblyAngularVelocity.Y - spin) < .01, `{by}: spin {root.AssemblyAngularVelocity.Y}`)
            frames(30)
            assert(off() < .01, `{by} at rest: {off()}`)
        end
        to(40, 80)
        assert(at < .01, `looking up: {at}`)
        -- the place of Focus counts, not the camera's look: a camera 3 studs aside of 12 turns it 14.04 degrees more
        to(0, 0)
        camera.CFrame *= CFrame.new(3, 0, 0)
        frames(30)
        assert(math.abs(off() - math.deg(math.atan2(3, 12))) < .01, `a camera aside: {off()}`)
        camera.Focus = camera.CFrame * CFrame.new(0, 0, -5)
        frames(30)
        assert(off() < .01, `a Focus straight ahead: {off()}`)
        camera.CFrame = CFrame.new(root.Position + Vector3.new(0, 4, 0)) * CFrame.Angles(0, 1, 0)
        camera.Focus = CFrame.new(root.Position)
        frames(30)
        assert(root.CFrame.LookVector:Dot(Vector3.zAxis) > .9999, `a camera right above it: {root.CFrame.LookVector}`)
        to(0)
        frames(30)
        h:Move(Vector3.new(1, 0, 0))
        frames(30)
        assert(off() < .01 and root.AssemblyLinearVelocity.X > 15, `walking aside: {off()}, {root.AssemblyLinearVelocity}`)
        to(90)
        assert(at < .01, `walking: {at}`)
        h:Move(Vector3.zero)
        frames(20)
        local reached
        h.MoveToFinished:Connect(function(done) reached = done end)
        h:MoveTo(root.Position + Vector3.new(4, 0, 0))
        frames(5)
        to(-70)
        assert(at < .01 and reached == nil, `walking to a point: {at}, {reached}`)
        frames(60)
        assert(reached == true, `the walk after a turn: {reached}`)
        assert(told == 0, `Changed {told} times`)
        frames(20)
        h.AutoRotate = false
        to(45)
        assert(math.abs(at - 45) < .01, `AutoRotate off: {at}`)
        h.AutoRotate = true
        to(0)
        assert(at < .01, `AutoRotate on: {at}`)
        frames(30)
        -- only its own Humanoid as the subject turns it
        for _, subject in { root, model.Head, workspace.Terrain } do
            camera.CameraSubject = subject
            to(40)
            assert(math.abs(at - 40) < .01, `subject {subject}: {at}`)
            camera.CameraSubject = h
            to(0)
            assert(at < .01, `subject its Humanoid after {subject}: {at}`)
            frames(30)
        end
        h.Sit = true
        frames(5)
        to(60)
        assert(h:GetState() == Enum.HumanoidStateType.Seated and math.abs(at - 60) < 1, `{h:GetState()}: {at}`)
        h.Sit = false
        frames(60)
        for _, state in { Enum.HumanoidStateType.Physics, Enum.HumanoidStateType.FallingDown } do
            h:ChangeState(state)
            to(50)
            assert(h:GetState() == state and at < .01, `{state}, {h:GetState()}: {at}`)
            h:ChangeState(Enum.HumanoidStateType.GettingUp)
            frames(60)
        end
        settings.RotationType = Enum.RotationType.MovementRelative
        to(70)
        assert(at > 69, `MovementRelative again: {at}`)
    "#));
}

#[test]
fn walking_batch_dead_heads_still_recover_on_motion_after_detaching() {
    // A death that broke the joints gives the model's head CanCollide back
    // each step, a replacement's too. With BreakJointsOnDeath off it never
    // does, neck or not (dead-head-triggers quiet-*, dead-head-conditions
    // keep-*), nor once the Humanoid is gone.
    let case = r#"
        frames(4)
        local old = model.Head
        if scenario == 1 then old.CanCollide = false end
        h.BreakJointsOnDeath = scenario ~= 2
        h.Health = 0
        frames(4)
        assert(h:GetState() == Enum.HumanoidStateType.Dead)
        local head = old
        if scenario == 2 then
            head.CanCollide = false
            frames(2)
            assert(not head.CanCollide)
            model.Torso.Neck:Destroy()
        elseif scenario == 3 or scenario == 4 then
            head.CanCollide = false
            if scenario == 4 then h:Destroy() end
        elseif scenario == 5 then
            old.Name = "Original"
            head = part(model, "Head", Vector3.new(2,1,1), Vector3.new(10,4,0), false)
        end
        frames(3)
        assert(head.CanCollide == (scenario ~= 2 and scenario ~= 4), tostring(scenario))
    "#;
    for mode in ["0", "1", "check"] {
        let job = crate::env_track::Job::new([("R_ENGINE_MOTION_HOOKS", Some(mode))]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        for scenario in 1..=5 {
            let (engine, lua) = scene(RunContext::Server);
            run(&lua, &engine, &format!("{RIG}\nlocal scenario = {scenario}\n{case}"));
        }
    }
}

/// Studio 0.747 and 0.749, a server and a client: measure-humanoid/dead-head-collision, -triggers, -conditions and -edges,
/// and limb-choice for which of several heads.
#[test]
fn a_corpse_breaks_its_joints_and_gives_its_current_head_its_collision_back() {
    let case = r#"
        local function head(name, at)
            return part(model, name, Vector3.new(2,1,1), Vector3.new(at or 10,4,0), false)
        end
        local old = model.Head
        local fired = 0
        old:GetPropertyChangedSignal("CanCollide"):Connect(function() fired += 1 end)
        local function die() h.Health = 0 frames(3) assert(h:GetState() == Enum.HumanoidStateType.Dead) end
        local function reads(p, want, what) assert(p.CanCollide == want, case .. ": " .. what) end
        if case == "before death" then
            old.CanCollide = false
            die()
            reads(old, true, "broken joints")
            assert(fired == 2, "its Changed: " .. fired)
        elseif case == "joints kept" then
            h.BreakJointsOnDeath = false
            old.CanCollide = false
            die()
            reads(old, false, "at death")
            model.Torso.Neck:Destroy()
            old.Color = Color3.new(1, 0, 0)
            old.CanCollide = true
            old.CanCollide = false
            frames(3)
            reads(old, false, "neck gone and written")
            h.BreakJointsOnDeath = true
            frames(2)
            reads(old, true, "the setting back on")
        elseif case == "no write" then
            die()
            old.Name = "Original"
            local new = head("Head")
            new.Anchored = true
            reads(new, false, "inside the call")
            frames(2)
            reads(new, true, "a still replacement")
        elseif case == "joined" then
            die()
            local weld = Instance.new("WeldConstraint")
            weld.Part0, weld.Part1, weld.Parent = root, old, old
            old.CanCollide = false
            frames(2)
            reads(old, true, "on the root")
        elseif case == "joints made after" then
            die()
            local prop = part(workspace, "Prop", Vector3.one, torso.Position + Vector3.new(0,0,3), true)
            local across, arm = Instance.new("WeldConstraint"), Instance.new("Weld")
            across.Part0, across.Part1, across.Parent = torso, prop, workspace
            arm.Part0, arm.Part1, arm.Parent = model["Left Arm"], root, root
            frames(2)
            assert(across.Parent == nil and arm.Parent == nil, "broken again")
            h.BreakJointsOnDeath = false
            across.Parent = workspace
            frames(2)
            assert(across.Parent == workspace, "kept with the setting off")
            h.BreakJointsOnDeath = true
            frames(2)
            assert(across.Parent == nil, "broken with it on")
        elseif case == "under the Workspace" then
            die()
            local other = model:Clone()
            other.Humanoid:Destroy()
            local a, b = part(workspace, "A", Vector3.one, Vector3.new(30,4,0), true), part(workspace, "HumanoidRootPart", Vector3.one, Vector3.new(32,4,0), true)
            h.Parent = workspace
            local weld = Instance.new("WeldConstraint")
            weld.Part0, weld.Part1, weld.Parent = a, b, a
            frames(3)
            assert(weld.Parent == a, "a joint beside it")
        elseif case == "evaluation off" then
            die()
            h.EvaluateStateMachine = false
            old.CanCollide = false
            frames(2)
            reads(old, false, "off")
            h.EvaluateStateMachine = true
            frames(2)
            reads(old, true, "on")
        elseif case == "two heads" then
            die()
            local new = head("Head")
            old.CanCollide = false
            frames(2)
            reads(new, true, "the newer")
            reads(old, false, "the older")
            new.Name = "Spare"
            frames(2)
            reads(old, true, "the one left")
            new.CanCollide = false
            new.Name = "Head"
            frames(2)
            reads(new, false, "a name taken by a rename")
        elseif case == "nested" then
            die()
            old.Name = "Original"
            local inner = Instance.new("Model")
            inner.Parent = model
            local new = part(inner, "Head", Vector3.new(2,1,1), Vector3.new(10,4,0), false)
            frames(2)
            reads(new, false, "in a model of the model")
        elseif case == "came back dead" then
            die()
            model.Parent = nil
            frames(2)
            model.Parent = workspace
            frames(2)
            old.CanCollide = false
            frames(2)
            assert(h:GetState() == Enum.HumanoidStateType.Dead)
            reads(old, false, "another life")
        elseif case == "came back living" then
            model.Parent = nil
            frames(2)
            model.Parent = workspace
            frames(4)
            die()
            old.CanCollide = false
            frames(2)
            reads(old, true, "died here")
        end
    "#;
    for context in [RunContext::Server, RunContext::Client] {
        for name in ["before death", "joints kept", "no write", "joined", "joints made after", "under the Workspace", "evaluation off", "two heads", "nested", "came back dead", "came back living"] {
            check(context, &format!("local case = '{name}'\n{case}"));
        }
    }
}

/// Studio 0.747 and 0.749, a server and a client: measure-humanoid/limb-entry neck-*.
#[test]
fn a_death_breaks_the_joints_of_a_humanoid_that_had_its_neck() {
    let case = r#"
        local neck = torso.Neck
        local old = model.Head
        local function die() h.Health = 0 frames(3) assert(h:GetState() == Enum.HumanoidStateType.Dead) end
        h.RequiresNeck = case == "needed" or case == "off after"
        frames(2)
        die()
        local broken = case == "needed" or case == "off after"
        assert((neck.Parent == nil) == broken, "joints")
        if case == "off after" then h.RequiresNeck = false elseif case == "on after" then h.RequiresNeck = true end
        frames(1)
        old.CanCollide = false
        local weld = Instance.new("WeldConstraint")
        weld.Part0, weld.Part1, weld.Parent = torso, model["Left Arm"], torso
        frames(3)
        assert(old.CanCollide == (case == "needed"), "head")
        assert((weld.Parent == nil) == (case == "needed"), "a joint made after")
    "#;
    for context in [RunContext::Server, RunContext::Client] {
        for name in ["needed", "not needed", "off after", "on after"] {
            check(context, &format!("local case = '{name}'\n{case}"));
        }
    }
}

/// Studio 0.747 and 0.749, a server and a client: measure-humanoid/limb-choice and limb-entry.
#[test]
fn a_part_that_becomes_a_limb_takes_the_limbs_collision_flag() {
    let case = r#"
        local fired = 0
        local function limb(name, collide, parent)
            local p = Instance.new("Part")
            p.Name, p.CanCollide, p.Anchored, p.Position = name, collide, true, Vector3.new(10,8,0)
            p:GetPropertyChangedSignal("CanCollide"):Connect(function() fired += 1 end)
            p.Parent = parent or model
            return p
        end
        h.RequiresNeck = false
        if case == "added" then
            assert(not limb("Left Arm", true).CanCollide and not limb("Right Leg", true).CanCollide, "arms and legs, in the call")
            assert(limb("LeftHand", true).CanCollide and limb("Hat", true).CanCollide, "no limb of this rig")
            assert(not limb("Head", false).CanCollide and limb("Head", true).CanCollide, "a head keeps its own")
            assert(limb("Torso", false).CanCollide, "a torso")
            local arm = model["Right Arm"]
            arm.CanCollide = true
            arm.Parent = workspace
            arm.Parent = model
            assert(not arm.CanCollide, "back in the model")
            frames(1)
            assert(fired == 0, "unsignalled")
        elseif case == "renamed" then
            local spare = limb("Spare", true)
            spare.Name = "Left Arm"
            assert(spare.CanCollide, "a rename keeps it")
        elseif case == "dead" then
            h.Health = 0
            frames(3)
            assert(limb("Left Arm", false).CanCollide and limb("Torso", false).CanCollide, "every limb's on")
        elseif case == "unevaluated" then
            h.EvaluateStateMachine = false
            assert(limb("Left Arm", true).CanCollide, "added")
            model.Parent = nil
            model.Parent = workspace
            assert(not model["Left Arm"].CanCollide, "brought in")
        else
            local arm, body = model["Left Arm"], torso
            local rig = case == "humanoid in" and h or model
            rig.Parent = nil
            local second = case == "rig in" and limb("Left Arm", true)
            arm.CanCollide, body.CanCollide = true, false
            assert(arm.CanCollide and not body.CanCollide, "outside")
            if case == "elsewhere" then
                local world = Instance.new("WorldModel")
                world.Parent = workspace
                rig.Parent = world
                assert(arm.CanCollide and not body.CanCollide, "in a WorldModel")
                return
            end
            rig.Parent = if rig == h then model else workspace
            assert(not arm.CanCollide and body.CanCollide and not (second and second.CanCollide), "in the call")
        end
    "#;
    for context in [RunContext::Server, RunContext::Client] {
        for name in ["added", "renamed", "dead", "unevaluated", "rig in", "humanoid in", "elsewhere"] {
            check(context, &format!("local case = '{name}'\n{case}"));
        }
    }
}

/// Only a part beside an earlier one of its limb's name is listed, however many rigs come after it, and it is let go when it leaves.
#[test]
fn only_doubled_limbs_are_listed() {
    let (engine, lua) = scene(RunContext::Server);
    let listed = |what: &str, want: &[&str]| {
        let state = engine.state.borrow();
        let mut names: Vec<String> = crate::world::humanoid::doubled_limbs(&state).into_iter()
            .map(|part| { let p = state.dom.at(part); format!("{}.{}", state.dom.at(p.parent.unwrap()).name, p.name) }).collect();
        names.sort();
        assert_eq!(names, want, "{what}");
    };
    run(&lua, &engine, &format!("{RIG}\nmodel.Name = 'First'"));
    listed("one rig", &[]);
    run(&lua, &engine, r#"
        local Rig = workspace.First
        local function Make(parent, name)
            local p = Instance.new("Part")
            p.Name, p.Anchored, p.Position, p.Parent = name, true, Vector3.new(0, 9, 0), parent
        end
        Rig.Humanoid.RequiresNeck = false
        Make(Rig, "Head")
        local copy = Rig:Clone()
        copy.Name = "Copy"
        copy:FindFirstChild("Head"):Destroy()
        copy.Parent = workspace
        for i = 1, 20 do
            local another = copy:Clone()
            another.Name = "Rig" .. i
            another.Parent = workspace
            -- (limb by limb too)
            for _, limb in {"Left Arm", "Torso", "Head"} do
                local p = another[limb]
                p.Parent = nil
                p.Parent = another
            end
        end
    "#);
    listed("a second head, then rigs with none", &["First.Head"]);
    run(&lua, &engine, r#"
        local Rig = workspace.First
        local function Make(parent, name)
            local p = Instance.new("Part")
            p.Name, p.Anchored, p.Position, p.Parent = name, true, Vector3.new(0, 9, 0), parent
        end
        Make(workspace.Rig3, "Left Arm")
        Make(workspace.Rig3, "Left Arm")
        Make(workspace.Rig4, "Hat")
    "#);
    listed("the last of three arms", &["First.Head", "Rig3.Left Arm"]);
    run(&lua, &engine, r#"
        local heads = {}
        for _, p in workspace.First:GetChildren() do if p.Name == "Head" then table.insert(heads, p) end end
        heads[2]:Destroy()
    "#);
    listed("the second head gone", &["Rig3.Left Arm"]);
}

/// Studio 0.747 and 0.749, a server and a client: measure-humanoid/limb-choice second-* and r6-*, r15-*.
#[test]
fn a_torso_or_head_without_a_neck_beside_the_first_kills() {
    let case = r#"
        local function lives(want, what) frames(4) assert((h:GetState() ~= Enum.HumanoidStateType.Dead) == want, case .. ": " .. what) end
        local function second(name) return part(model, name, Vector3.one, Vector3.new(10,8,0), true) end
        second(case):Destroy()
        lives(true, "gone in the same frame")
        local spare = second("Spare")
        spare.Name = case
        lives(true, "by a rename")
        spare:Destroy()
        local inner = Instance.new("Model")
        inner.Name, inner.Parent = case, model
        second("Spare").Parent = inner
        lives(true, "no part of the model")
        inner:Destroy()
        local other = if case == "Torso" then model.Head else torso
        local joined = second("Spare")
        joined.CFrame = model[case].CFrame
        local weld = Instance.new("WeldConstraint")
        weld.Part0, weld.Part1, weld.Parent = other, joined, joined
        joined.Parent = nil
        joined.Name = case
        joined.Parent = model
        lives(true, "with a neck of its own")
        second(case).Anchored = true
        lives(false, "without one")
    "#;
    for context in [RunContext::Server, RunContext::Client] {
        for name in ["Torso", "Head"] {
            check(context, &format!("local case = '{name}'\n{case}"));
        }
    }
}

/// The speeds and depths are the R6 rig's in tools/parity/probes/studio_humanoid_swim.luau (Studio 0.752).
#[test]
fn a_rig_in_terrain_water_swims_floats_and_gets_up() {
    check(RunContext::Server, r#"
        local states, speeds = {}, {}
        h.StateChanged:Connect(function(_, to) table.insert(states, to.Name) end)
        h.Swimming:Connect(function(speed) table.insert(speeds, speed) end)
        workspace.Terrain:FillBlock(CFrame.new(0, 100, 0), Vector3.new(400, 80, 400), Enum.Material.Water)
        local function near(value, wanted, by, what)
            assert(math.abs(value - wanted) <= by, `{what}: {value}, not {wanted}`)
        end
        model:PivotTo(CFrame.new(0, 90, 0))
        frames(60)
        assert(h:GetState() == Enum.HumanoidStateType.Swimming, h:GetState().Name)
        assert(h.FloorMaterial == Enum.Material.Air)
        assert(speeds[1] == 0, tostring(speeds[1]))
        near(root.AssemblyLinearVelocity.Y, 3.01, 0.05, "rises")
        near(root.CFrame.UpVector.Y, 1, 0.01, "upright")
        local rises = root.AssemblyLinearVelocity.Y
        h.Jump = true
        frames(1)
        assert(not h.Jump and h:GetState() == Enum.HumanoidStateType.Swimming)
        near(root.AssemblyLinearVelocity.Y - rises, 1.89, 0.1, "one push up for a Jump")
        frames(1)
        h:Move(Vector3.new(0, 0, -1))
        frames(90)
        near(root.AssemblyLinearVelocity.Z, -13.26, 0.1, "swims forward")
        near(root.CFrame.UpVector.Z, -1, 0.02, "lies along its way")
        near(speeds[#speeds], 13.26, 0.7, "Swimming")
        h:Move(Vector3.new(0, -1, 0))
        frames(90)
        near(root.AssemblyLinearVelocity.Y, -12.46, 0.02, "dives")
        near(root.CFrame.UpVector.Y, -0.898, 0.005, "head down, a slope of a half off")
        near(root.CFrame.UpVector.Z, -0.44, 0.005, "head down, a slope of a half off")
        h:Move(Vector3.zero)
        frames(60)
        model:PivotTo(CFrame.new(0, 90, 0))
        h:Move(Vector3.new(1, 1, 0))
        frames(90)
        near(root.AssemblyLinearVelocity.X, 9.596, 0.02, "swims up and across")
        near(root.AssemblyLinearVelocity.Y, 9.509, 0.02, "swims up and across")
        near(root.CFrame.UpVector.X, 0.866, 0.005, "at 30 degrees")
        near(root.CFrame.LookVector.Y, -0.866, 0.005, "its front down")
        h:Move(Vector3.zero)
        model:PivotTo(CFrame.new(0, 136, 0))
        frames(400)
        near(root.Position.Y, 138.7, 0.05, "floats")
        table.clear(states)
        h.Jump = true
        frames(4)
        assert(states[1] == "Jumping" and states[2] == "Freefall", table.concat(states, " "))
        assert(root.AssemblyLinearVelocity.Y > 30, tostring(root.AssemblyLinearVelocity.Y))
        assert(not model["Left Leg"].CanCollide)
        frames(600)
        near(root.Position.Y, 138.7, 0.05, "floats again")
        assert(model["Left Leg"].CanCollide)
        table.clear(states)
        workspace.Terrain:Clear()
        frames(30)
        assert(table.concat(states, " ") == "GettingUp Running Freefall", table.concat(states, " "))
    "#);
}

/// Every limb of a swimmer collides, so one too heavy to rise stands on its feet, whatever its HipHeight
/// (tools/parity/probes/studio_humanoid_swim.luau).
#[test]
fn a_still_swimmer_rests_on_its_feet() {
    check(RunContext::Server, r#"
        for _, part in model:GetChildren() do
            if part:IsA("BasePart") then part.CustomPhysicalProperties = PhysicalProperties.new(3, 0.3, 0.5) end
        end
        local bottom = Instance.new("Part")
        bottom.Anchored, bottom.Size, bottom.Position = true, Vector3.new(40, 1, 40), Vector3.new(0, 79.5, 0)
        bottom.Parent = workspace
        workspace.Terrain:FillBlock(CFrame.new(0, 100, 0), Vector3.new(80, 40, 80), Enum.Material.Water)
        assert(not model["Left Leg"].CanCollide)
        h.HipHeight = 1.5
        model:PivotTo(CFrame.new(0, 85, 0))
        frames(150)
        assert(h:GetState() == Enum.HumanoidStateType.Swimming, h:GetState().Name)
        for _, name in { "Head", "Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg" } do
            assert(model[name].CanCollide, name)
        end
        assert(math.abs(root.Position.Y - 83) < 0.06, `rests at {root.Position.Y - 80} over the bottom`)
        workspace.Terrain:Clear()
        frames(60)
        assert(h:GetState() == Enum.HumanoidStateType.Running, h:GetState().Name)
        assert(not model["Left Leg"].CanCollide and not model["Right Arm"].CanCollide and model.Torso.CanCollide)
    "#);
}

/// Swimming switched off: the rig falls through the water; on land a Swimming asked for lasts one step.
#[test]
fn a_rig_swims_only_where_it_may_and_there_is_water() {
    check(RunContext::Server, r#"
        local states = {}
        h.StateChanged:Connect(function(_, to) table.insert(states, to.Name) end)
        h:ChangeState(Enum.HumanoidStateType.Swimming)
        frames(10)
        assert(table.concat(states, " ") == "Swimming GettingUp Running", table.concat(states, " "))
        workspace.Terrain:FillBlock(CFrame.new(0, 100, 0), Vector3.new(400, 80, 400), Enum.Material.Water)
        h:SetStateEnabled(Enum.HumanoidStateType.Swimming, false)
        model:PivotTo(CFrame.new(0, 130, 0))
        frames(30)
        assert(h:GetState() == Enum.HumanoidStateType.Freefall, h:GetState().Name)
        assert(root.AssemblyLinearVelocity.Y < -50, tostring(root.AssemblyLinearVelocity))
    "#);
}

#[test]
fn intact_dead_rig_retains_zero_planar_speed_on_level_feet() {
    check(RunContext::Server, r#"
        h.BreakJointsOnDeath = false
        local speeds = {}
        h.Running:Connect(function(speed) table.insert(speeds, speed) end)
        h.Health = 0
        for _ = 1, 2 do
            task.wait()
            local v = root.AssemblyLinearVelocity
            assert(Vector3.new(v.X, 0, v.Z).Magnitude < 0.005, tostring(v))
        end
        h.Jump = true
        h:ChangeState(Enum.HumanoidStateType.Running)
        frames(3)
        assert(#speeds >= 3, tostring(#speeds))
        for _, speed in speeds do assert(speed < 0.005, tostring(speed)) end
    "#);
}

#[test]
fn intact_dead_rig_tips_when_its_centre_of_mass_is_outside_its_support() {
    check(RunContext::Server, r#"
        h.BreakJointsOnDeath = false
        floor.Size = Vector3.new(0.5, 1, 8)
        floor.Position = Vector3.new(0.75, -0.5, 0)
        h.Health = 0
        frames(4)
        assert(math.abs(root.AssemblyAngularVelocity.Z) > 0.1, tostring(root.AssemblyAngularVelocity))
    "#);
}

#[test]
fn humanoid_senses_the_sharp_mesh_surface_after_edits() {
    use rbx_dom_weak::{InstanceBuilder, WeakDom, types as dom};
    let (engine, lua) = scene(RunContext::Server);
    let bytes = base64::decode(crate::meshes_collision::SHEET_HULL).unwrap();
    let sheet = InstanceBuilder::new("MeshPart").with_name("Sheet").with_property("Anchored", true)
        .with_property("PhysicalConfigData", dom::SharedString::new(bytes))
        .with_property("InitialSize", dom::Vector3::new(6.0, 0.001, 3.0));
    let place = WeakDom::new(InstanceBuilder::new("DataModel").with_child(sheet));
    crate::project::convert_instances(&engine, &place, place.root().children(), Some(engine.world().workspace));
    // The authored Hull sheet has a sharp top 750 studs above its centre at this size.
    // In humanoid-mesh-floor the ball's physical support was another 15 studs lower.
    run(&lua, &engine, &format!(r#"{RIG}
        local sheet = workspace.Sheet
        floor:Destroy()
        local function stand(x, thickness, top)
            sheet.Material = Enum.Material.Metal
            sheet.Size = Vector3.new(12, thickness, 8)
            sheet.CFrame = CFrame.new(x, 20, 0) * CFrame.Angles(0, 0.6, 0)
            model:PivotTo(CFrame.new(x, top + 3, 0))
            root.AssemblyLinearVelocity = Vector3.zero
            frames(44)
            assert(h.FloorMaterial == Enum.Material.Metal, tostring(h.FloorMaterial))
            assert(h:GetState() == Enum.HumanoidStateType.Running, h:GetState().Name)
            assert(math.abs(root.Position.Y - top - 3) < 0.001, tostring(root.Position))
        end
        stand(0, 5, 770)
        sheet.CanCollide = false
        frames(4)
        assert(h.FloorMaterial == Enum.Material.Air)
        sheet.CanCollide = true
        stand(32, 2.5, 395)
        sheet.CFrame += Vector3.xAxis * 40
        frames(4)
        assert(h.FloorMaterial == Enum.Material.Air)
    "#));
}

#[test]
fn humanoid_translation_follows_the_turn_rate_on_an_isolated_floor() {
    for (direction, displacement) in [("Vector3.new(1,0,-1).Unit", 0.0613200), ("Vector3.new(0.5,0,1).Unit", 0.0568644)] {
        let (engine, lua) = scene(RunContext::Server);
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().translation.enabled = true;
        // Six-tick birth controls 8 and 163: both motors reached 3.9208984 stud/s.
        // Below 122 degrees the positions used two pairs; above it they used four singles.
        run(&lua, &engine, &format!(r#"{RIG}
            h.WalkSpeed = 4
            frames(75)
            local direction = {direction}
            local start = root.Position
            h:Move(direction)
            repeat post:Wait() until root.AssemblyLinearVelocity:Dot(direction) > 0.1
            local travel = (root.Position - start):Dot(direction)
            assert(math.abs(root.AssemblyLinearVelocity:Dot(direction) - 3.9208984) < 0.00002)
            assert(math.abs(travel - {displacement}) < 0.00002, tostring(travel))
        "#));
    }
}

#[test]
fn a_client_moves_only_its_players_own_character_by_pairs() {
    // The two travels of the test above: 0.06132 studs by pairs, 0.0568644 by single steps. Roblox's frames with a rig that a client's
    // script made took odd numbers of ticks, as single steps do (measure-humanoid/client/traction-inertia, perf-baseline/client/walk-050).
    let own = "local player = game:GetService('Players').LocalPlayer\nplayer.Character = model";
    let left = format!("{own}\nframes(30)\nplayer.Character = nil");
    for (character, displacement) in [("", 0.0568644), (own, 0.0613200), (left.as_str(), 0.0568644)] {
        let options = Options { physics: true, mode: "play".into(), run_context: RunContext::Client, local_player: true, ..Options::default() };
        let engine = Engine::new(options).unwrap();
        let lua = crate::luau::Lua::new().expect("VM");
        lua::start(&lua, &engine).unwrap();
        run(&lua, &engine, &format!(r#"{RIG}
            {character}
            h.WalkSpeed = 4
            frames(75)
            local direction = Vector3.new(1, 0, -1).Unit
            local start = root.Position
            h:Move(direction)
            repeat post:Wait() until root.AssemblyLinearVelocity:Dot(direction) > 0.1
            local travel = (root.Position - start):Dot(direction)
            assert(math.abs(travel - {displacement}) < 0.00002, tostring(travel))
        "#));
    }
}

#[test]
fn humanoid_walk_speed_selects_the_ground_step_before_traction_builds() {
    // Both shallow-turn-onset takes gave the same first horizontal velocity on
    // the slick floor. The distance and yaw identify the different pose groups.
    for (speed, magnitude, first_x, first_yaw_speed) in [
        (16.0, 1.0, 0.0006841372, -3.60482693), (21.0, 1.0, 0.0006841372, -3.60482693),
        (21.0_f32.next_up(), 1.0, 0.0005701144, -3.27864599),
        (22.0, 1.0, 0.0005701144, -3.27864599), (24.0, 1.0, 0.0005701144, -3.27864599),
        (32.0, 0.625, 0.0006841372, -3.60482693), (32.0, 0.75, 0.0005701144, -3.27864599),
    ] {
        let (engine, lua) = scene(RunContext::Server);
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().translation.enabled = true;
        run(&lua, &engine, &format!(r#"{RIG}
            floor.CustomPhysicalProperties = PhysicalProperties.new(0.1, 0, 1, 100, 0)
            h.WalkSpeed = {speed}
            frames(75)
            h:Move(Vector3.new(0.5, 0, -1).Unit * {magnitude})
            repeat post:Wait() until root.AssemblyLinearVelocity.X > 0.01
            assert(math.abs(root.AssemblyLinearVelocity.X - 0.0547309741) < 0.00001)
            assert(math.abs(root.Position.X - {first_x}) < 0.00001, tostring(root.Position.X))
            assert(math.abs(root.AssemblyAngularVelocity.Y - ({first_yaw_speed})) < 0.00002, tostring(root.AssemblyAngularVelocity.Y))
        "#));
    }
}

#[test]
fn humanoid_fractional_move_selects_the_recorded_rate_at_the_speed_boundary() {
    // The two velocity-rounding inputs selected opposite groups in both native
    // takes. Multiplying WalkSpeed by analog strength first reverses both results.
    for (speed, x, z, yaw_speed) in [
        (22, 0.4268856644630432, -0.8537713289260864, -3.27864695),
        (26, -0.5711246728897095, -0.5711246728897095, 6.10641527),
    ] {
        let (engine, lua) = scene(RunContext::Server);
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().translation.enabled = true;
        run(&lua, &engine, &format!(r#"{RIG}
            h.WalkSpeed = {speed}
            frames(75)
            h:Move(Vector3.new({x}, 0, {z}))
            repeat post:Wait() until math.abs(root.AssemblyAngularVelocity.Y) > 0.01
            assert(math.abs(root.AssemblyAngularVelocity.Y - ({yaw_speed})) < 0.00002, tostring(root.AssemblyAngularVelocity.Y))
        "#));
    }
}

#[test]
fn humanoids_walking_apart_on_a_shared_floor_keep_their_own_rates() {
    let (engine, lua) = scene(RunContext::Server);
    engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().translation.enabled = true;
    run(&lua, &engine, &format!(r#"{RIG}
        floor.CustomPhysicalProperties = PhysicalProperties.new(0.1, 0, 1, 100, 0)
        local twin = model:Clone()
        twin:PivotTo(model:GetPivot() + Vector3.new(16, 0, 0))
        twin.Parent = workspace
        local other, otherRoot = twin.Humanoid, twin.HumanoidRootPart
        h.WalkSpeed, other.WalkSpeed = 16, 24
        frames(75)
        local x1, x2 = root.Position.X, otherRoot.Position.X
        local dir = Vector3.new(0.5, 0, -1).Unit
        h:Move(dir)
        other:Move(dir)
        repeat post:Wait() until root.AssemblyLinearVelocity.X > 0.01
        assert(math.abs(root.Position.X - x1 - 0.0006841372) < 0.00001)
        assert(math.abs(otherRoot.Position.X - x2 - 0.0005701144) < 0.00001)
        assert(math.abs(root.AssemblyAngularVelocity.Y + 3.60482693) < 0.00002)
        assert(math.abs(otherRoot.AssemblyAngularVelocity.Y + 3.27864599) < 0.00002)
        model:Destroy()
        frames(4)
        assert(other.RootPart == otherRoot and otherRoot.AssemblyLinearVelocity.X > 0.1)
    "#));
}

#[test]
fn humanoid_height_decreases_use_the_current_ground_rate() {
    // At 24 studs/s, the 0.04-stud downward pulse used four fine advances.
    // At 16 it used two pairs, even though both lost 3.27 studs/s vertically.
    for (speed, drop) in [(16, 0.040875), (21, 0.0340625), (24, 0.0340625)] {
        let (engine, lua) = scene(RunContext::Server);
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().translation.enabled = true;
        run(&lua, &engine, &format!(r#"{RIG}
            h.HipHeight, h.WalkSpeed = 0.04, {speed}
            h:Move(-Vector3.zAxis)
            frames(90)
            local y = root.Position.Y
            assert(math.abs(y - 3.04) < 0.00002)
            h.HipHeight = 0
            repeat post:Wait() until root.AssemblyLinearVelocity.Y < -1
            assert(math.abs(y - root.Position.Y - {drop}) < 0.00002, tostring(y-root.Position.Y))
        "#));
    }
}

#[test]
fn humanoid_above_its_target_pulls_only_when_the_spring_can_stop_its_rise() {
    let (engine, lua) = scene(RunContext::Server);
    engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().translation.enabled = true;
    run(&lua, &engine, &format!(r#"{RIG}
        workspace.Gravity = 0
        frames(75)
        for _, case in {{{{6.9230780601501465, false}}, {{6.923078536987305, false}},
                         {{6.923079013824463, true}}, {{6.923079490661621, false}}}} do
            model:PivotTo(CFrame.new(0, 3.5, 0))
            root.AssemblyLinearVelocity = Vector3.new(0, case[1], 0)
            frames(1)
            local vy = root.AssemblyLinearVelocity.Y
            if case[2] then
                assert(vy < 0, tostring(vy))
            else
                assert(math.abs(vy - case[1]) < 0.00001, tostring(vy))
            end
            model:PivotTo(CFrame.new(0, 3, 0))
            root.AssemblyLinearVelocity = Vector3.zero
            frames(3)
        end
    "#));
}

/// A character 0.06 studs below its height at a gravity of 70, with a mover on another part of the world or a wall beside it as without. The
/// numbers are motion::rising_speed's, calculated for four ticks: from 4.085 studs/s up it coasts, to 0.00407 below and 2.9183 studs/s; from
/// 3.8471 the spring brakes it, to 0.02701 and 1.2983. The recording of tools/parity/probes/loopback/studio_humanoid_rise.luau has both at
/// tick 4 with fewer digits: -0.004/2.92 and -0.027/1.30.
#[test]
fn humanoid_rises_alike_whatever_else_moves_or_stands_beside_it() {
    for edit in [
        "",
        r#"local other = part(workspace, "Other", Vector3.new(2, 2, 2), Vector3.new(0, 200, 60), false)
           local mover = Instance.new("BodyVelocity")
           mover.Velocity, mover.MaxForce, mover.Parent = Vector3.new(0, 0.1, 0), Vector3.one * 1e6, other"#,
        r#"local wall = part(workspace, "Wall", Vector3.new(4, 12, 2), root.Position + Vector3.new(0, 3, -1.52), true)
           wall.Anchored = true"#,
    ] {
        check(RunContext::Server, &format!(r#"
            workspace.Gravity = 70
            {edit}
            frames(20)
            local stand = root.Position.Y
            for _, case in {{ {{ 4.085, 0.00407, 2.9183 }}, {{ 3.8471, 0.02701, 1.2983 }} }} do
                root.CFrame += Vector3.new(0, stand - 0.06 - root.Position.Y, 0)
                root.AssemblyLinearVelocity = Vector3.new(0, case[1], 0)
                frames(1)
                local depth, speed = stand - root.Position.Y, root.AssemblyLinearVelocity.Y
                assert(math.abs(depth - case[2]) < 0.00003 and math.abs(speed - case[3]) < 0.0002, case[1] .. ": " .. depth .. " " .. speed)
                frames(30)
            end
        "#));
    }
}

/// The walkers that step on their own rise as the others do. `check` works a frame out both ways and compares them to the bit, and `checked`
/// counts the comparisons. A frame counts here where the walkers' old rule, the spring alone, would end it at another speed: the ordinary step
/// then has the coasting speed of motion::rising_speed, and the walker was compared with that.
#[test]
fn walking_batch_rises_as_the_ordinary_step_does() {
    use super::motion::{rising_speed, support_speed};
    let h = 1.0 / 240.0;
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!("{RIG}\nshared.rig = {{ h, root, frames }}\nframes(75)"));
    let cf = engine.reflection.name_id("CFrame").unwrap();
    let handle = engine.state.borrow().humanoids.control.clone().unwrap();
    handle.borrow_mut().walkers.check = true;
    for (gravity, depth) in [(10.0f32, 0.3f32), (24.0, 0.3), (40.0, 0.5)] {
        run(&lua, &engine, &format!(r#"
            local h, root, frames = unpack(shared.rig)
            workspace.Gravity = {gravity}
            h:Move(Vector3.xAxis)
            frames(20)
            h:Move(Vector3.zAxis)
            frames(4)
            root.CFrame += Vector3.new(0, 3 - {depth} - root.Position.Y, 0)
        "#));
        let mut compared = 0;
        for frame in 1..=6 {
            let (start, checked) = {
                let state = engine.state.borrow();
                let control = handle.borrow();
                let r = &control.rigs[0];
                let up = state.physics.as_ref().unwrap().bodies.velocity.linear[r.binding.body.unwrap()].y;
                ((3.0 - state.dom.part_frame(r.drive.root, cf).translation.y, up), control.walkers.checked)
            };
            crate::scheduler::step(&lua, &engine, None).unwrap();
            let after = |rule: &dyn Fn(f32, f32) -> f32| (0..4).fold(start, |(d, v), _| { let v = rule(d, v); (d - v * h, v) });
            let (_, now) = after(&|d, v| rising_speed(d, d, v, 3.0, gravity, h));
            let (_, old) = after(&|d, v| support_speed(d, v, h));
            let control = handle.borrow();
            if control.walkers.checked == checked || (now - old).abs() < 0.05 { continue; }
            compared += 1;
            let up = control.rigs[0].support_speed.unwrap();
            assert!((up - now).abs() < 0.001, "gravity {gravity}, frame {frame} from {start:?}: {up}, the rule {now}, the spring alone {old}");
        }
        assert!(compared > 0, "gravity {gravity}: no walker was compared in a frame where it coasts");
    }
}

#[test]
fn humanoid_large_height_rise_uses_the_standing_spring_through_settling() {
    let (engine, lua) = scene(RunContext::Server);
    engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().translation.enabled = true;
    run(&lua, &engine, &format!(r#"{RIG}
        frames(75)
        local begin = root.Position.Y
        h.HipHeight = 4
        repeat post:Wait() until root.AssemblyLinearVelocity.Y > 1
        assert(math.abs(root.Position.Y - begin - 1.3700371) < 0.00005)
        assert(math.abs(root.AssemblyLinearVelocity.Y - 87.3209686) < 0.0003)
        frames(1)
        assert(math.abs(root.Position.Y - begin - 2.5058365) < 0.00006)
        assert(math.abs(root.AssemblyLinearVelocity.Y - 56.280735) < 0.0004)
        frames(45)
        assert(math.abs(root.Position.Y - begin - 4) < 0.00002)
    "#));
}

#[test]
fn humanoid_stop_damps_the_remaining_yaw_on_the_supported_walk_clock() {
    let (engine, lua) = scene(RunContext::Server);
    engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().translation.enabled = true;
    run(&lua, &engine, &format!(r#"{RIG}
        h.WalkSpeed = 24
        frames(75)
        h:Move(Vector3.new(0.5, 0, -1).Unit)
        repeat post:Wait() until root.AssemblyAngularVelocity.Y < -1
        frames(2)
        h:Move(Vector3.zero)
        local last = root.AssemblyAngularVelocity.Y
        for _ = 1, 3 do
            post:Wait()
            local current = root.AssemblyAngularVelocity.Y
            if math.abs(current) < 0.5 * math.abs(last) then
                local expected = last * (math.exp(-0.051295/240) - 100/240)^4
                assert(math.abs(current - expected) < 0.00002, tostring(current))
                return
            end
            last = current
        end
        error("no yaw braking after stop")
    "#));
}

#[test]
fn humanoid_sharp_turns_select_the_rise_cadence_on_the_hip_height_write() {
    // At gravity 24 the two native yaw-height-cadence takes fully unloaded the
    // support on the second moving frame: both sides of the threshold lose 0.4.
    for (degrees, first_y, first_speed) in [(121.75, 35.0685005, 4.36613846), (-122.0, 35.0610237, 4.22870255)] {
        let (engine, lua) = scene(RunContext::Server);
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().translation.enabled = true;
        run(&lua, &engine, &format!(r#"{RIG}
            floor.Position += Vector3.new(0, 32, 0)
            model:PivotTo(model:GetPivot() + Vector3.new(0, 32, 0))
            workspace.Gravity = 24
            frames(75)
            h:Move(-Vector3.zAxis)
            frames(16)
            game:GetService("RunService").PreSimulation:Wait()
            h.HipHeight = 0.20
            h:Move(CFrame.Angles(0, math.rad({degrees}), 0).LookVector)
            repeat post:Wait() until root.AssemblyLinearVelocity.Y > 1
            assert(math.abs(root.Position.Y - {first_y}) < 0.00003, tostring(root.Position))
            assert(math.abs(root.AssemblyLinearVelocity.Y - {first_speed}) < 0.0002, tostring(root.AssemblyLinearVelocity))
            post:Wait()
            assert(math.abs(root.AssemblyLinearVelocity.Y - ({first_speed} - 0.4)) < 0.0002, tostring(root.AssemblyLinearVelocity))
        "#));
    }
}

#[test]
fn humanoid_translation_keeps_ordinary_motion_at_an_impulse_a_wall_or_a_moving_floor() {
    for edit in [
        "root:ApplyImpulse(Vector3.new(3, 0, 7) * root.AssemblyMass)",
        "floor.AssemblyLinearVelocity = Vector3.new(12, 0, 0)",
        "workspace.Gravity = 0 floor.Anchored = false floor.AssemblyLinearVelocity = Vector3.new(4, 0, 0)",
        "local second = h:Clone() second.Parent = model h.HipHeight = 0.25",
        r#"local upper = model:Clone()
           upper:PivotTo(model:GetPivot() + Vector3.new(0, 5, 0))
           upper.Parent = workspace
           h.HipHeight = 0.25"#,
        r#"local wall = part(workspace, "Wall", Vector3.new(2, 8, 8), root.Position + Vector3.new(1.95, 0, 0), true)
           wall.Anchored = true"#,
    ] {
        let mut states = Vec::new();
        for trial in [false, true] {
            let (engine, lua) = scene(RunContext::Server);
            engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().translation.enabled = trial;
            run(&lua, &engine, &format!(r#"{RIG}
                h.AutoRotate = false
                frames(75)
                game:GetService("RunService").PreSimulation:Wait()
                {edit}
                post:Wait()
            "#));
            let state = engine.state.borrow();
            let scene = state.physics.as_ref().unwrap();
            let model = state.dom.find_child(engine.world().workspace, b"Model").unwrap();
            let root = state.dom.find_child(model, b"HumanoidRootPart").unwrap();
            let id = scene.bodies.find(root).unwrap();
            states.push(super::steady::BodyState::read(&scene.bodies, id).bits());
        }
        assert_eq!(states[0], states[1], "{edit}");
    }
}

#[test]
fn humanoid_restores_pitch_and_roll_on_a_floor_and_in_freefall() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!(r#"{RIG}
        h.AutoRotate = false
        frames(75)
        local pre = game:GetService("RunService").PreSimulation
        local function sample(axis, base, degrees, expected, initialSpin)
            pre:Wait()
            local pose = CFrame.new(0,base,0) * CFrame.fromAxisAngle(axis, math.rad(degrees))
            model:PivotTo(pose * root.CFrame:ToObjectSpace(model:GetPivot()))
            root.AssemblyLinearVelocity, root.AssemblyAngularVelocity = Vector3.zero, axis * (initialSpin or 0)
            post:Wait()
            local w = root.AssemblyAngularVelocity:Dot(axis)
            assert(math.abs(w - expected) < 0.02, string.format("spin %.6f, expected %.6f", w, expected))
        end
        sample(Vector3.xAxis, 3, 8, -5.770809)
        sample(Vector3.zAxis, 3, 8, -5.770809)
        floor:Destroy()
        h:ChangeState(Enum.HumanoidStateType.Freefall)
        frames(3)
        sample(Vector3.xAxis, 70, 8, -4.663697)
        sample(Vector3.zAxis, 70, 8, -4.663697)
        sample(Vector3.xAxis, 70, 55, -30.122875)
        root.Size = Vector3.new(2, 2, 2)
        for _, part in model:GetChildren() do
            if part:IsA("BasePart") and part ~= root then part.Massless = true end
        end
        frames(3)
        sample(Vector3.zAxis, 70, 0, 13.28632, 80)
        sample((Vector3.xAxis + Vector3.zAxis).Unit, 70, 0, 13.28632, 80)
    "#));
}

#[test]
fn humanoid_idle_rig_sleeps_on_its_floor() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!("{RIG}\nframes(75)\nh:Move(Vector3.zero)\nframes(2)"));
    let state = engine.state.borrow();
    let controls = state.humanoids.control.as_ref().unwrap().borrow();
    let scene = state.physics.as_ref().unwrap();
    let model = state.dom.find_child(engine.world().workspace, b"Model").unwrap();
    let root = state.dom.find_child(model, b"HumanoidRootPart").unwrap();
    let id = scene.bodies.find(root).unwrap();
    let body = &scene.bodies.meta[id];
    let driver = controls.rigs.iter().find(|rig| rig.drive.root == root).unwrap();
    assert!(scene.sleep.sleeping(id), "quiet={} v={} spin={} support={:?} motor={:?} floor={:?} state={} awake={} reframed={} dirty={}",
        body.rest.quiet, scene.bodies.velocity.linear[id], scene.bodies.velocity.spin[id], body.support, driver.support_speed,
        driver.floor_part, driver.drive.state, scene.bodies.awake.len(), scene.reframed.len(), scene.dirty);
    assert_eq!(scene.awake_parts, 7);
}

#[test]
fn humanoid_reports_supported_sleep_and_preserves_a_passive_sleeping_rig() {
    check(RunContext::Server, r#"
        local pre = game:GetService("RunService").PreSimulation
        local function count(n)
            assert(workspace:GetNumAwakeParts() == n, string.format("expected %d, got %d", n, workspace:GetNumAwakeParts()))
            assert(h.FloorMaterial == Enum.Material.Concrete, h.FloorMaterial.Name)
        end
        count(7)
        pre:Wait()
        h.EvaluateStateMachine = false
        count(7)
        frames(110)
        count(0)
        local collapsed = root.Position.Y
        assert(collapsed < 1.1)
        pre:Wait()
        h.EvaluateStateMachine = true
        count(0)
        frames(90)
        count(0)
        assert(root.Position.Y == collapsed and h:GetState() == Enum.HumanoidStateType.Running)
        pre:Wait()
        h.Parent = nil
        count(0)
        assert(h.RootPart == nil)
        frames(1)
        count(7)
        frames(90)
        count(0)
        h.Parent = model
        frames(90)
        count(0)
        assert(h.RootPart == root)
        root.Anchored = true
        frames(8)
        count(0)
        pre:Wait()
        root.Anchored = false
        count(0)
        frames(1)
        count(7)
        frames(110)
        count(7)
        assert(math.abs(root.Position.Y - 3) < 0.001)
    "#);
}

#[test]
fn humanoids_on_one_assembly_count_each_member_once_after_a_resize() {
    check(RunContext::Server, r#"
        local second = h:Clone()
        second.Name, second.Parent = "Second", model
        local function attach(name, visual)
            local extra = part(model, name, Vector3.one, root.Position, false)
            if visual then extra.CanTouch, extra.CanQuery, extra.Massless = false, false, true end
            local weld = Instance.new("WeldConstraint")
            weld.Part0, weld.Part1, weld.Parent = root, extra, root
            return extra
        end
        local extra = attach("Payload", false)
        frames(85)
        assert(workspace:GetNumAwakeParts() == 8)
        local first, other = attach("VisualA", true), attach("VisualB", true)
        frames(85)
        assert(workspace:GetNumAwakeParts() == 10, "a supported rig lost a welded visual member")
        local pre = game:GetService("RunService").PreSimulation
        pre:Wait()
        root.Anchored = true
        assert(workspace:GetNumAwakeParts() == 0, "anchoring must remove the published contribution immediately")
        post:Wait()
        assert(workspace:GetNumAwakeParts() == 0)
        pre:Wait()
        root.Anchored = false
        assert(workspace:GetNumAwakeParts() == 0)
        post:Wait()
        assert(workspace:GetNumAwakeParts() == 10, "unanchoring must publish all members on the next physics step")
        root.AssemblyLinearVelocity = Vector3.new(4, 0, 0)
        frames(1)
        assert(workspace:GetNumAwakeParts() == 10, "wake counted a visual member twice or omitted it")
        h:Destroy()
        assert(workspace:GetNumAwakeParts() == 10, "the second Humanoid still owns this assembly")
        extra:Destroy()
        first:Destroy()
        frames(85)
        assert(workspace:GetNumAwakeParts() == 8)
        other:Destroy()
        frames(85)
        assert(workspace:GetNumAwakeParts() == 7)
        assert(second.FloorMaterial == Enum.Material.Concrete)
    "#);
}

/// Studio 0.751, a play test's server: two to six R6 rigs welded in a row, none of them walking. A spin of 1 rad/s four ticks later, and
/// the speed 4,000 N of a BodyForce give them: each brakes the spin as it would alone, by 100 of it a second, and their feet hold the force.
/// From five on that overshoots by more than there was: each tick makes the spin of five 1.08 times as fast, of six 1.5 times
/// (loopback/studio_humanoid_turns.luau).
#[test]
fn humanoids_in_one_assembly_each_brake_its_spin_and_hold_a_body_force() {
    for (count, spin) in [(2, 0.0008), (3, 0.0039), (4, 0.1975), (5, 1.3784), (6, 5.0654)] {
        check(RunContext::Server, &format!(r#"
            h.AutoRotate = false
            local last = root
            for i = 2, {count} do
                local other = model:Clone()
                other:PivotTo(root.CFrame + Vector3.new(0, 0, (i - 1) * 5))
                other.Parent = workspace
                local weld = Instance.new("WeldConstraint")
                weld.Part0, weld.Part1, weld.Parent = last, other.HumanoidRootPart, last
                last = other.HumanoidRootPart
            end
            frames(30)
            root.AssemblyAngularVelocity = Vector3.yAxis
            frames(1)
            local spin = root.AssemblyAngularVelocity.Y
            assert(math.abs(spin - {spin}) < 0.0003, "spin " .. spin)
            if {count} > 4 then return end
            frames(30)
            local push = Instance.new("BodyForce")
            push.Force, push.Parent = Vector3.new(4000, 0, 0), root
            frames(30)
            local speed = root.AssemblyLinearVelocity.X
            assert(math.abs(speed) < 0.001, "speed " .. speed)
        "#));
    }
}

/// Studio 0.751, a play test's server and client (loopback/studio_humanoid_spin.luau): each tick leaves 0.583 of the spin of a character
/// that faces nowhere, so four leave 0.1156, and it turns by 0.00583 s of the spin until it is at rest, standing, walking or falling.
#[test]
fn a_character_that_faces_nowhere_brakes_its_spin_over_several_ticks() {
    for context in [RunContext::Server, RunContext::Client] {
        for (turns, spin, first) in [(false, 1.0, ""), (true, 10.0, ""), (false, 1.0, "h:Move(Vector3.xAxis)"), (false, 1.0, "model:PivotTo(CFrame.new(0, 300, 0))"),
            (true, 1.0, "h:Move(Vector3.xAxis) frames(30) h:Move(Vector3.zero) frames(30)")] {
            check(context, &format!(r#"
                h.AutoRotate = {turns}
                {first}
                frames(10)
                local facing = root.CFrame
                game:GetService("RunService").PreSimulation:Wait()
                root.AssemblyAngularVelocity = Vector3.new(0, {spin}, 0)
                frames(1)
                local left = root.AssemblyAngularVelocity.Y / {spin}
                assert(math.abs(left - 0.11562) < 0.0001, "{first} left " .. left)
                frames(15)
                local _, turned = facing:ToObjectSpace(root.CFrame):ToOrientation()
                assert(math.abs(turned / {spin} - 0.00583) < 0.00002, "{first} turned " .. turned / {spin})
                local rest = root.AssemblyAngularVelocity
                assert(rest.Y == 0 and rest.Magnitude < 1e-12, tostring(rest))
            "#));
        }
        // (switched off while it turns to walk another way, it brakes what is left of that turn from there on)
        check(context, r#"
            h:Move(Vector3.xAxis)
            frames(30)
            h:Move(-Vector3.xAxis)
            frames(6)
            local spin = root.AssemblyAngularVelocity.Y
            assert(math.abs(spin) > 1, "it turns: " .. spin)
            h.AutoRotate = false
            frames(1)
            local left = root.AssemblyAngularVelocity.Y / spin
            assert(math.abs(left - 0.11562) < 0.0001, "left " .. left)
            frames(15)
            local rest = root.AssemblyAngularVelocity
            assert(rest.Y == 0 and rest.Magnitude < 1e-12, tostring(rest))
        "#);
    }
}

/// While its spin dies out, a character's limbs stand where their joints put them from its root: carried by each tick's turn they would drift
/// by a float step or two, and the next resize would move them, which in Studio it doesn't (loopback/studio_humanoid_leftover_spin.luau).
#[test]
fn a_character_that_brakes_its_spin_keeps_its_limbs_on_their_joints() {
    for context in [RunContext::Server, RunContext::Client] {
        check(context, r#"
            h.AutoRotate = false
            local function held(case, turns)
                for _ = 1, 4 do
                    frames(1)
                    assert(turns or root.AssemblyAngularVelocity.Y == 0, "no spin about the vertical: " .. root.AssemblyAngularVelocity.Y)
                    for _, joint in model:GetDescendants() do
                        if joint:IsA("Motor6D") then
                            local off = ((joint.Part0.CFrame * joint.C0 * joint.C1:Inverse()).Position - joint.Part1.Position).Magnitude
                            assert(off < 1e-6, joint.Name .. ", " .. case .. ": off by " .. off)
                        end
                    end
                end
            end
            -- (first one that only rights itself, with no spin about the vertical: later there is some of 1e-20 left)
            for _, tilt in {0.1, 0.2, 0.3} do
                model:PivotTo(CFrame.new(103.3, 40.7, -57.1))
                root.AssemblyLinearVelocity, root.AssemblyAngularVelocity = Vector3.zero, Vector3.zero
                frames(2)
                game:GetService("RunService").PreSimulation:Wait()
                root.CFrame *= CFrame.Angles(tilt, 0, 0)
                held("tilted by " .. tilt)
            end
            for _, at in {CFrame.new(103.3, 40.7, -57.1) * CFrame.Angles(0, 0.7, 0), CFrame.new(13.3, 3, -7.1) * CFrame.Angles(0, 2.1, 0)} do
                model:PivotTo(at)
                for _, spin in {1e-3, 1, 10} do
                    game:GetService("RunService").PreSimulation:Wait()
                    root.AssemblyAngularVelocity = Vector3.new(0, spin, 0)
                    held("spin " .. spin .. " at " .. tostring(at.Position), true)
                end
            end
        "#);
    }
}

/// Only a character that brakes its spin has its limbs placed after a step: not one whose Humanoid leaves its body alone, or the car it sits in.
#[test]
fn only_a_character_that_brakes_its_spin_has_its_limbs_placed() {
    for (state, setup, brakes) in [
        ("standing", "", true),
        ("falling", "model:PivotTo(CFrame.new(0, 300, 0))", true),
        ("standing on the platform", "model:PivotTo(CFrame.new(0, 300, 0)) h.PlatformStand = true", false),
        ("a ragdoll", "model:PivotTo(CFrame.new(0, 300, 0)) h:ChangeState(Enum.HumanoidStateType.Physics)", false),
        ("sitting", "local seat = Instance.new('Seat') seat.Parent = workspace seat:Sit(h) frames(5) model:PivotTo(CFrame.new(0, 300, 0))", false),
    ] {
        let (engine, lua) = scene(RunContext::Server);
        crate::world::joints::PLACED.set(0);
        run(&lua, &engine, &format!(r#"{RIG}
            h.AutoRotate = false
            {setup}
            frames(20)
            game:GetService("RunService").PreSimulation:Wait()
            root.AssemblyAngularVelocity = Vector3.new(0, 1, 0)
            frames(1)
            assert(root.AssemblyAngularVelocity.Y > 0.1, "it turns: " .. tostring(root.AssemblyAngularVelocity))
        "#));
        assert_eq!(crate::world::joints::PLACED.with(std::cell::Cell::take) > 0, brakes, "{state}");
    }
}

/// The spin a character brakes ends, so it goes to sleep as one that never had any.
#[test]
fn a_character_that_braked_its_spin_goes_to_sleep() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!("{RIG}\nframes(30)\nroot.AssemblyAngularVelocity = Vector3.new(0, 1, 0)\nframes(75)\nh:Move(Vector3.zero)\nframes(2)"));
    let state = engine.state.borrow();
    let scene = state.physics.as_ref().unwrap();
    let model = state.dom.find_child(engine.world().workspace, b"Model").unwrap();
    let id = scene.bodies.find(state.dom.find_child(model, b"HumanoidRootPart").unwrap()).unwrap();
    assert!(scene.sleep.sleeping(id), "spin {}", scene.bodies.velocity.spin[id]);
}

/// Two characters in one weld each take the brake's part of its spin, however small it is: neither takes all of it, which would turn the
/// weld the other way by as much.
#[test]
fn characters_in_one_weld_never_turn_a_small_spin_round() {
    check(RunContext::Server, r#"
        local other = model:Clone()
        other.Parent = workspace
        other:PivotTo(model:GetPivot() + Vector3.xAxis * 4)
        local weld = Instance.new("WeldConstraint")
        weld.Part0, weld.Part1, weld.Parent = root, other.HumanoidRootPart, root
        for _, humanoid in {h, other.Humanoid} do humanoid.AutoRotate = false end
        frames(60)
        for _, spin in {1e-3, 8e-7, 1e-7} do
            game:GetService("RunService").PreSimulation:Wait()
            root.AssemblyAngularVelocity = Vector3.new(0, spin, 0)
            frames(1)
            local left = root.AssemblyAngularVelocity.Y / spin
            assert(math.abs(left) < 0.2 and left > -0.01, spin .. " left " .. left)
        end
    "#);
}

/// Studio 0.751, a play test's server (loopback/studio_humanoid_turns.luau): R6 rigs welded into an assembly whose root is A's, each walking
/// its own way (A along X, B along Z, C against X or Z, D against the other). The speed they end at tells the order they take turns in: over
/// the tree GetConnectedParts(true) lists, where a weld that closes a ring counts by when it was made and not by when it was joined.
#[test]
fn humanoids_in_one_assembly_take_turns_in_the_order_its_parts_are_listed() {
    for (welds, walks, listed, x, z) in [
        ("AB AC", "xzw", "ACB", 0.0, 16.0),
        ("AB AC, joined last first", "xzw", "ABC", -10.5, 5.5),
        ("AB BC CA", "xzw", "ACB", 0.0, 16.0),
        ("BC CA AB", "xzw", "ABC", -10.5, 5.5),
        ("AB BC CD DA", "xzws", "ADCB", -1.7, 13.9),
        ("BC CD DA AB", "xzws", "ABDC", -16.0, 0.0),
        ("AB AC CD BD", "xzsw", "ACBD", -16.0, 0.0),
    ] {
        check(RunContext::Server, &format!(r#"
            local WALKS = {{ x = Vector3.xAxis, z = Vector3.zAxis, w = -Vector3.xAxis, s = -Vector3.zAxis }}
            local rigs = {{ model }}
            h.AutoRotate, floor.Material = false, Enum.Material.Plastic
            for i = 2, #"{walks}" do
                rigs[i] = model:Clone()
                rigs[i]:PivotTo(root.CFrame + Vector3.new(0, 0, (i - 1) * 5))
                rigs[i].HumanoidRootPart.RootPriority = 0
                rigs[i].Parent = workspace
            end
            for i, rig in rigs do rig.Name = string.char(64 + i) end
            frames(75)
            local welds = {{}}
            for a, b in ("{welds}"):match("^[%u ]+"):gmatch("(%u)(%u)") do
                table.insert(welds, {{ Instance.new("WeldConstraint"), workspace[a].HumanoidRootPart, workspace[b].HumanoidRootPart }})
            end
            for i = 1, #welds do
                local weld = welds[if ("{welds}"):find("last first") then #welds + 1 - i else i]
                weld[1].Part0, weld[1].Part1, weld[1].Parent = weld[2], weld[3], weld[2]
            end
            for i, rig in rigs do rig.Humanoid:Move(WALKS[("{walks}"):sub(i, i)]) end
            frames(60)
            local listed = ""
            for _, p in root:GetConnectedParts(true) do
                if p.Name == "HumanoidRootPart" then listed ..= p.Parent.Name end
            end
            assert(listed == "{listed}", "{welds}: listed " .. listed)
            local v = root.AssemblyLinearVelocity
            assert(math.abs(v.X - {x}) < 0.06 and math.abs(v.Z - {z}) < 0.06, "{welds}: " .. tostring(v))
        "#));
    }
}

/// Studio 0.751, a play test's server (the same probe): two Humanoids in one Model share its root part, that hangs from a rig that stands
/// (or walks along X). They take turns after that rig's, as the Model lists them; one that left it and came back is the last.
#[test]
fn humanoids_that_share_a_hanging_root_part_take_turns_as_their_model_lists_them() {
    for (walks, again, x, z) in [("oxo", false, 0.0, 0.0), ("oox", false, 9.9, 0.0), ("oxz", false, 4.7, 8.4), ("ozx", false, 8.4, 4.7),
        ("xzs", false, 4.6, -2.3), ("xzs", true, 4.6, 2.3)] {
        check(RunContext::Server, &format!(r#"
            local WALKS = {{ x = Vector3.xAxis, z = Vector3.zAxis, s = -Vector3.zAxis, o = Vector3.zero }}
            h.AutoRotate, floor.Material = false, Enum.Material.Plastic
            local other = model:Clone()
            other:PivotTo(root.CFrame + Vector3.new(0, 0, 5))
            other.HumanoidRootPart.RootPriority = 0
            other.Parent = workspace
            local first = other.Humanoid
            local second = first:Clone()
            second.Name, second.Parent = "Second", other
            if {again} then
                first.Parent = nil
                first.Parent = other
            end
            frames(75)
            local weld = Instance.new("WeldConstraint")
            weld.Part0, weld.Part1, weld.Parent = root, other.HumanoidRootPart, root
            for i, humanoid in {{ h, first, second }} do humanoid:Move(WALKS[("{walks}"):sub(i, i)]) end
            frames(60)
            local v = root.AssemblyLinearVelocity
            assert(math.abs(v.X - {x}) < 0.06 and math.abs(v.Z - {z}) < 0.06, "{walks}: " .. tostring(v))
        "#));
    }
}

/// Studio 0.751, a play test's server (loopback/studio_humanoid_roots.luau): A and B welded, the root A's, and a slack rope from B (or its
/// arm) to a part that ranks higher as a root makes that part the AssemblyRootPart: B's turn comes first and A, the last, pulls it along.
/// To a part of a lower rank it changes nothing. Off again, B is the last and holds the pair at 6.11.
#[test]
fn a_slack_rope_that_moves_the_shown_root_moves_the_turns_of_its_humanoids() {
    for (limb, rank, anchored, listed, on) in [("HumanoidRootPart", 10, false, "BA", 9.89), ("HumanoidRootPart", 10, true, "BA", 9.89),
        ("Left Arm", 10, false, "BA", 9.89), ("HumanoidRootPart", -10, false, "AB", 0.0)] {
        check(RunContext::Server, &format!(r#"
            h.AutoRotate, floor.Material, root.RootPriority = false, Enum.Material.Plastic, 5
            local other = model:Clone()
            model.Name, other.Name = "A", "B"
            other:PivotTo(root.CFrame + Vector3.new(0, 0, 5))
            other.HumanoidRootPart.RootPriority = 0
            other.Parent = workspace
            local outside = Instance.new("Part")
            outside.Size, outside.Position = Vector3.new(4, 4, 4), Vector3.new(root.Position.X, 2, root.Position.Z - 20)
            outside.RootPriority, outside.Anchored, outside.Parent = {rank}, {anchored}, workspace
            frames(75)
            local weld = Instance.new("WeldConstraint")
            weld.Part0, weld.Part1, weld.Parent = root, other.HumanoidRootPart, root
            local rope = Instance.new("RopeConstraint")
            rope.Attachment0, rope.Attachment1, rope.Length = Instance.new("Attachment"), Instance.new("Attachment"), 100
            rope.Attachment0.Parent, rope.Attachment1.Parent, rope.Parent = other["{limb}"], outside, outside
            local function reads(want, speed)
                local listed = ""
                for _, p in root.AssemblyRootPart:GetConnectedParts(true) do
                    if p.Name == "HumanoidRootPart" then listed ..= p.Parent.Name end
                end
                local v = root.AssemblyLinearVelocity
                assert(listed == want and math.abs(v.X - speed) < 0.01 and math.abs(v.Z) < 0.01, "listed " .. listed .. ", " .. tostring(v))
            end
            h:Move(Vector3.xAxis)
            frames(30)
            reads("{listed}", {on})
            rope.Enabled = false
            frames(30)
            reads("AB", if {on} > 0 then 6.11 else 0)
        "#));
    }
}

/// The order and the root that Humanoids in one assembly go by are kept while names and sizes of anything but parts are written, and worked
/// out again as the part at the far end of the rope, which is no part of the assembly, ranks higher.
#[test]
fn the_turns_of_humanoids_in_one_assembly_are_worked_out_again_only_for_parts() {
    let (engine, lua) = scene(RunContext::Server);
    let kept = || {
        let state = engine.state.borrow();
        let found = state.joints.components.values().find_map(|found| {
            let memo = found.memo.borrow();
            Some((memo.places.as_ref()?.1.clone(), memo.shown_root?))
        });
        found.expect("the order and the root are kept")
    };
    run(&lua, &engine, &format!("{RIG}\n{}", r#"
        h.AutoRotate, floor.Material, root.RootPriority = false, Enum.Material.Plastic, 5
        local other = model:Clone()
        model.Name, other.Name = "A", "B"
        other:PivotTo(root.CFrame + Vector3.new(0, 0, 5))
        other.HumanoidRootPart.RootPriority = 0
        other.Parent = workspace
        local outside = Instance.new("Part")
        outside.Name, outside.Size, outside.Position = "Outside", Vector3.new(4, 4, 4), Vector3.new(root.Position.X, 2, root.Position.Z - 20)
        outside.RootPriority, outside.Parent = -10, workspace
        frames(75)
        local weld = Instance.new("WeldConstraint")
        weld.Part0, weld.Part1, weld.Parent = root, other.HumanoidRootPart, root
        local rope = Instance.new("RopeConstraint")
        rope.Attachment0, rope.Attachment1, rope.Length = Instance.new("Attachment"), Instance.new("Attachment"), 100
        rope.Attachment0.Parent, rope.Attachment1.Parent, rope.Parent = other.HumanoidRootPart, outside, outside
        h:Move(Vector3.xAxis)
        frames(30)
        assert(root.AssemblyRootPart == root and math.abs(root.AssemblyLinearVelocity.X) < 0.01)
    "#));
    let before = kept();
    run(&lua, &engine, r#"
        local folder, frame = Instance.new("Folder"), Instance.new("Frame")
        folder.Parent, frame.Parent = workspace, folder
        for i = 1, 8 do
            folder.Name, frame.Name, frame.Size, workspace.A.Humanoid.DisplayName = "Folder" .. i, "Frame" .. i, UDim2.fromOffset(i, i), "Walker" .. i
            game:GetService("RunService").PostSimulation:Wait()
        end
    "#);
    let after = kept();
    assert!(Rc::ptr_eq(&before.0, &after.0) && before.1 == after.1, "worked out again: {:?}, {:?}", before.1, after.1);
    run(&lua, &engine, r#"
        workspace.Outside.RootPriority = 10
        for _ = 1, 30 do game:GetService("RunService").PostSimulation:Wait() end
        local root = workspace.A.HumanoidRootPart
        assert(root.AssemblyRootPart == workspace.B.HumanoidRootPart, "the root")
        assert(math.abs(root.AssemblyLinearVelocity.X - 9.89) < 0.01, tostring(root.AssemblyLinearVelocity))
    "#);
    assert_ne!(before.1.1, kept().1.1, "the root");
}

/// The same probe: two that stand hold the velocity of their AssemblyRootPart at 0 while a Torque spins them, not that of the part that
/// would be the root without the rope.
#[test]
fn humanoids_in_one_assembly_steer_the_velocity_of_the_root_it_shows() {
    for (from, still, moving) in [("nil", "root", "last"), ("last", "last", "root"), ("pole", "pole", "root")] {
        check(RunContext::Server, &format!(r#"
            h.AutoRotate, floor.Material, root.RootPriority = false, Enum.Material.Plastic, 5
            local other = model:Clone()
            other:PivotTo(root.CFrame + Vector3.new(0, 0, 5))
            other.HumanoidRootPart.RootPriority = 0
            other.Parent = workspace
            local last, pole, outside = other.HumanoidRootPart, Instance.new("Part"), Instance.new("Part")
            pole.Size, pole.CanCollide, pole.RootPriority = Vector3.one, false, -5
            pole.CustomPhysicalProperties = PhysicalProperties.new(0.01, 0.3, 0.5)
            outside.Size, outside.Position = Vector3.new(4, 4, 4), Vector3.new(root.Position.X, 2, root.Position.Z - 20)
            outside.RootPriority, outside.Parent = 10, workspace
            frames(75)
            pole.Position, pole.Parent = root.Position + Vector3.new(8, 3, 0), workspace
            for _, part in {{ last, pole }} do
                local weld = Instance.new("WeldConstraint")
                weld.Part0, weld.Part1, weld.Parent = root, part, root
            end
            local function at(part)
                local attachment = Instance.new("Attachment")
                attachment.Parent = part
                return attachment
            end
            if {from} then
                local rope = Instance.new("RopeConstraint")
                rope.Attachment0, rope.Attachment1, rope.Length, rope.Parent = at({from}), at(outside), 100, outside
            end
            local torque = Instance.new("Torque")
            torque.Attachment0, torque.RelativeTo, torque.Torque, torque.Parent = at(root), Enum.ActuatorRelativeTo.World, Vector3.new(0, 40000, 0), root
            frames(90)
            assert(root.AssemblyRootPart == {still})
            local function speed(part)
                return (root:GetVelocityAtPosition(part.Position) * Vector3.new(1, 0, 1)).Magnitude
            end
            assert(speed({still}) < 0.15 and speed({moving}) > 5, `{{speed({still})}} at the root, {{speed({moving})}} beside it`)
        "#));
    }
}

#[test]
fn humanoids_keep_ground_traction_when_one_walks_into_the_other() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!(r#"{RIG}
        floor.Position += Vector3.new(0, 32, 0)
        model:PivotTo(model:GetPivot() + Vector3.new(0, 32, 0))
        local target = model:Clone()
        target.Name = "Target"
        target:PivotTo(model:GetPivot() + Vector3.new(7, 0, 0))
        target.Parent = workspace
        frames(35)
        local fell = false
        h.StateChanged:Connect(function(_, state)
            if state == Enum.HumanoidStateType.Freefall then fell = true end
        end)
        h:Move(Vector3.xAxis)
        frames(57)
        local a, b = root.AssemblyLinearVelocity.X, target.HumanoidRootPart.AssemblyLinearVelocity.X
        assert(not fell and h.FloorMaterial == Enum.Material.Concrete, "lost support during side contact")
        -- Both walking/other captures gave 8.00 and 7.99 studs/s at PH92.
        assert(a > 7 and a < 9 and b > 7 and b < 9, string.format("walker %.4f, target %.4f", a, b))
    "#));
}

#[test]
fn humanoid_brakes_against_a_sensed_floor_while_its_suspension_is_unloaded() {
    check(RunContext::Server, r#"
        local pre = game:GetService("RunService").PreSimulation
        pre:Wait()
        root.AssemblyLinearVelocity = Vector3.new(46, 15, 0)
        post:Wait()
        local v = root.AssemblyLinearVelocity
        assert(h.FloorMaterial == Enum.Material.Concrete and h:GetState() == Enum.HumanoidStateType.Running)
        -- external-forces/velocity-idle: four ground-braking ticks and ordinary vertical gravity.
        assert(math.abs(v.X - 29.83614) < 0.001 and math.abs(v.Y - 11.73) < 0.001, tostring(v))
        pre:Wait()
        floor:Destroy()
        post:Wait()
        assert(h.FloorMaterial == Enum.Material.Air and h:GetState() == Enum.HumanoidStateType.Running)
        assert(math.abs(v.X - root.AssemblyLinearVelocity.X - 143/60) < 0.001, tostring(root.AssemblyLinearVelocity))
    "#);
}

#[test]
fn humanoid_oblique_walk_keeps_the_wall_friction_and_contact_turn() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!(r#"{RIG}
        local smoothRig = model:Clone()
        smoothRig:PivotTo(model:GetPivot() + Vector3.new(0, 0, 40))
        smoothRig.Parent = workspace
        local function wall(z)
            local w = part(workspace, "Wall", Vector3.new(1,8,36), Vector3.new(5,4,z), true)
            w.Anchored, w.Material = true, Enum.Material.Concrete
            return w
        end
        wall(0)
        local smooth = wall(40)
        local p = smooth.CurrentPhysicalProperties
        smooth.CustomPhysicalProperties = PhysicalProperties.new(p.Density, 0, p.Elasticity, 100, p.ElasticityWeight)
        frames(35)
        local direction = Vector3.new(1,0,-0.5)
        h:Move(direction)
        smoothRig.Humanoid:Move(direction)
        frames(57)
        local dryZ, smoothZ = root.AssemblyLinearVelocity.Z, smoothRig.HumanoidRootPart.AssemblyLinearVelocity.Z
        -- Four wall-oblique takes: at PH92 rotating dry rigs slid at −2.36 to
        -- −2.66 studs/s. Smooth rigs slid at −7.113. Both faced into the wall.
        assert(dryZ < 0 and dryZ > smoothZ + 3, string.format("dry %.5f, smooth %.5f", dryZ, smoothZ))
        assert(math.abs(smoothZ + 7.113) < 0.1, tostring(smoothZ))
        for _, r in {{root, smoothRig.HumanoidRootPart}} do
            assert(r.CFrame.LookVector.X > 0.98, tostring(r.CFrame.LookVector))
        end
    "#));
}

#[test]
fn humanoid_blends_ramp_normals_along_the_roots_fore_aft_axis() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!(r#"{RIG}
        floor.Size, floor.Position = Vector3.new(32, 1, 24), Vector3.new(-16, -0.5, 0)
        local ramp = part(workspace, "Ramp", Vector3.new(32, 1, 24), Vector3.zero, true)
        local angle = math.rad(30)
        ramp.Anchored, ramp.Material = true, Enum.Material.Metal
        ramp.CFrame = CFrame.Angles(0, 0, angle) * CFrame.new(16, -0.5, 0)
        h.AutoRotate, h.WalkSpeed = false, 3.2
        local sideways = model:Clone()
        sideways:PivotTo(CFrame.new(-2.8, 3, 5))
        sideways.Parent = workspace
        local towardRamp = CFrame.Angles(0, -math.pi / 2, 0)
        local deep = model:Clone()
        local deepRoot = deep.HumanoidRootPart
        deepRoot.Size = Vector3.new(2, 2, 2)
        deep:PivotTo(CFrame.new(-2.8, 3, 0) * towardRamp)
        deep.Parent = workspace
        model:PivotTo(CFrame.new(-2.8, 3, -5) * towardRamp)
        frames(40)
        h:Move(Vector3.xAxis)
        sideways.Humanoid:Move(Vector3.xAxis)
        deep.Humanoid:Move(Vector3.xAxis)
        local previous, checked = root.Position.X, 0
        local previousDeep, checkedDeep = deepRoot.Position.X, false
        for _ = 1, 90 do
            post:Wait()
            if previousDeep > -1.32 and previousDeep < -1.15 then
                local normal = (4 * Vector3.yAxis + ramp.CFrame.UpVector).Unit
                assert(math.abs(deepRoot.AssemblyLinearVelocity.X - 3.2 * normal.Y) < 0.001)
                assert(math.abs(root.AssemblyLinearVelocity.X - 3.2) < 0.001)
                checkedDeep = true
            end
            previousDeep = deepRoot.Position.X
            local k = math.round((previous + 0.6) / 0.4) + 1
            if k >= 1 and k <= 4 and math.abs(previous - (-0.6 + (k - 1) * 0.4)) < 0.06 then
                local normal = ((5 - k) * Vector3.yAxis + k * ramp.CFrame.UpVector).Unit
                local vx = root.AssemblyLinearVelocity.X
                assert(math.abs(vx - 3.2 * normal.Y) < 0.001, string.format("at %.3f, k=%d vx=%.6f", previous, k, vx))
                if k == 1 then
                    assert(math.abs(sideways.HumanoidRootPart.AssemblyLinearVelocity.X - 3.2) < 0.001)
                    assert(root.Position.Y > 3.004 and root.Position.Y < 3.04, tostring(root.Position))
                    assert(math.abs(sideways.HumanoidRootPart.Position.Y - 3) < 0.001)
                    assert(h.FloorMaterial == Enum.Material.Concrete)
                end
                checked = bit32.bor(checked, bit32.lshift(1, k - 1))
            end
            previous = root.Position.X
        end
        assert(checked == 15 and checkedDeep, "missing a partial ramp crossing")
    "#));
}

#[test]
fn humanoid_keeps_the_approach_floor_at_the_foot_of_an_incline() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!(r#"{RIG}
        floor.Size, floor.Position = Vector3.new(30, 1, 30), Vector3.new(-15, -0.5, 8)
        model:PivotTo(CFrame.new(-6, 3, 0))
        local shallow = model:Clone()
        shallow:PivotTo(CFrame.new(-6, 3, 16))
        shallow.Parent = workspace
        local function ramp(degrees, z)
            local p = part(workspace, "Ramp", Vector3.new(54, 1, 10), Vector3.zero, true)
            p.Anchored, p.Material = true, Enum.Material.Metal
            p.CFrame = CFrame.new(0, 0, z) * CFrame.Angles(0, 0, math.rad(degrees)) * CFrame.new(27, -0.5, 0)
        end
        ramp(75, 0)
        ramp(30, 16)
        h.MaxSlopeAngle, shallow.Humanoid.MaxSlopeAngle = 45, 30
        frames(35)
        h:Move(Vector3.xAxis)
        shallow.Humanoid:Move(Vector3.xAxis)
        local reachedRamp = false
        for _ = 1, 100 do
            post:Wait()
            local x, y = root.Position.X, root.Position.Y
            assert(y >= 2.98, string.format("root sank into approach at %.4f, %.4f", x, y))
            if not reachedRamp and x < -0.15 then assert(h.FloorMaterial == Enum.Material.Concrete) end
            if h.FloorMaterial == Enum.Material.Metal then reachedRamp = true end
        end
        assert(reachedRamp and root.Position.X < 2)
        assert(shallow.HumanoidRootPart.Position.X > 12 and shallow.Humanoid.FloorMaterial == Enum.Material.Metal)
    "#));
}

#[test]
fn humanoid_senses_the_catch_floor_without_standing_when_landed_is_disabled() {
    check(RunContext::Server, r#"
        h:SetStateEnabled(Enum.HumanoidStateType.Landed, false)
        floor.Position -= Vector3.new(0, 12, 0)
        local passed = false
        for _ = 1, 55 do
            post:Wait()
            if h:GetState() == Enum.HumanoidStateType.Freefall and h.FloorMaterial == Enum.Material.Concrete
                and root.Position.Y + 12 < 1.9 then passed = true end
        end
        assert(passed, "suspension caught the disabled landing")
    "#);
}

#[test]
fn humanoid_walks_away_from_a_truss_when_its_feet_reach_the_floor() {
    check(RunContext::Server, r#"
        local truss = Instance.new("TrussPart")
        truss.Anchored, truss.Size, truss.Position = true, Vector3.new(2, 20, 2), Vector3.new(0, 10, -5)
        truss.Parent = workspace
        h:Move(-Vector3.zAxis)
        for _ = 1, 120 do
            post:Wait()
            if h:GetState() == Enum.HumanoidStateType.Climbing and h.FloorMaterial == Enum.Material.Air
                and root.Position.Y >= 8 then break end
        end
        assert(h:GetState() == Enum.HumanoidStateType.Climbing and root.Position.Y >= 8)
        h:Move(Vector3.zAxis)
        local walkedOff = false
        for _ = 1, 80 do
            post:Wait()
            if h:GetState() == Enum.HumanoidStateType.Climbing and h.FloorMaterial == Enum.Material.Concrete
                and root.AssemblyLinearVelocity.Z > 6 then walkedOff = true end
            if walkedOff and h:GetState() == Enum.HumanoidStateType.Running and root.Position.Z > 0 then break end
        end
        assert(walkedOff, "no outward drive at the foot of the truss")
        assert(h:GetState() == Enum.HumanoidStateType.Running and root.Position.Z > 0)
        assert(math.abs(root.AssemblyLinearVelocity.Z - 16) < 0.01)
    "#);
}

#[test]
fn humanoid_senses_a_narrow_opening_at_the_measured_floor_relative_heights() {
    // All four climbing-slit-sweep layouts held the root 0.55 stud from the face.
    // Moving a slot by one centimetre or closing it changes the observed entry.
    for (root_y, hip, low, high, climbs) in [
        (2, 0.0, 1.15, 1.16, true), (2, 0.0, 1.16, 1.17, false), (2, 0.0, 3.01, 3.02, true),
        (2, 0.0, 3.01, 3.01, false), (2, 0.0, 3.01, 2.96, false), (2, 0.5, 3.46, 3.47, true),
        (2, 0.0, 3.46, 3.47, false), (3, 0.0, 3.1999985, 3.2000015, false),
    ] {
        let (engine, lua) = scene(RunContext::Server);
        run(&lua, &engine, &format!(r#"{RIG}
            frames(75)
            root.Size = Vector3.new(2, {root_y}, 1)
            h.AutoRotate, h.HipHeight, h.WalkSpeed = false, {hip}, 0
            frames(90)
            local function wall(name, low, high)
                local p = part(workspace, name, Vector3.new(1, high - low, 2), Vector3.new(0, (high + low) / 2, -1.55), true)
                p.Anchored = true
            end
            wall("Lower", 0.5, {low})
            wall("Upper", {high}, 6.1)
            shared.entered = false
            h.StateChanged:Connect(function(_, state) if state == Enum.HumanoidStateType.Climbing then shared.entered = true end end)
            h:Move(-Vector3.zAxis)
            local held = CFrame.new(0, root.Position.Y, 0)
            function shared.hold()
                root.CFrame, root.AssemblyLinearVelocity, root.AssemblyAngularVelocity = held, Vector3.zero, Vector3.zero
            end
        "#));
        // (the recording's root stays exactly there for all 4,202 frames. Standing free it would rise by a fifth of the wall top
        // under its front ray, so it is put back before every tick)
        for _ in 0..24 {
            run(&lua, &engine, "shared.hold()");
            crate::scheduler::step(&lua, &engine, Some(1.0 / 240.0)).unwrap();
        }
        run(&lua, &engine, &format!("assert(shared.entered == {climbs}, `{low} to {high}: {{shared.entered}}`)"));
    }
}

#[test]
fn humanoid_senses_trusses_and_rungs_at_distinct_ranges_along_its_look_vector() {
    check(RunContext::Server, r#"
        local truss = Instance.new("TrussPart")
        truss.Size, truss.Anchored, truss.Position = Vector3.new(2, 14, 2), true, Vector3.new(-6, 7, -1)
        truss.Parent = workspace
        for i = 0, 7 do
            local rung = part(workspace, "Rung", Vector3.new(4, 0.35, 0.6), Vector3.new(6, 0.2 + i * 2, -0.3), true)
            rung.Anchored = true
        end
        h.AutoRotate = false
        local function place(x, distance, yaw, move, climbing)
            local pose = CFrame.new(x, 3, distance) * CFrame.Angles(0, yaw, 0)
            model:PivotTo(pose * root.CFrame:ToObjectSpace(model:GetPivot()))
            root.AssemblyLinearVelocity, root.AssemblyAngularVelocity = Vector3.zero, Vector3.zero
            h:ChangeState(Enum.HumanoidStateType.Running)
            h:Move(move)
            frames(5)
            assert((h:GetState() == Enum.HumanoidStateType.Climbing) == climbing,
                string.format("at %.3f, yaw %.3f, state %s", distance, yaw, h:GetState().Name))
        end
        place(-6, 1.025, 0, Vector3.zero, true)
        place(-6, 1.05, 0, Vector3.zero, false)
        place(6, 0.675, 0, Vector3.zero, true)
        place(6, 0.70, 0, Vector3.zero, false)
        place(6, 0.675, math.pi, -Vector3.zAxis, false)
    "#);
}

#[test]
fn humanoid_climbing_motor_stalls_when_the_head_meets_a_ledge() {
    check(RunContext::Server, r#"
        local truss = Instance.new("TrussPart")
        truss.Size, truss.Anchored, truss.Position = Vector3.new(2, 20, 2), true, Vector3.new(0, 10, -5)
        truss.Parent = workspace
        local ledge = part(workspace, "Ledge", Vector3.new(8, 1, 8), Vector3.new(0, 8.5, -4), true)
        ledge.Anchored = true
        h:Move(-Vector3.zAxis)
        local free = false
        for _ = 1, 70 do
            post:Wait()
            if h:GetState() == Enum.HumanoidStateType.Climbing and root.AssemblyLinearVelocity.Y > 11 then free = true end
            if root.Position.Y > 5.95 then break end
        end
        assert(free and root.Position.Y > 5.95)
        frames(15)
        assert(h:GetState() == Enum.HumanoidStateType.Climbing)
        assert(math.abs(root.Position.Y - 6) < 0.06 and math.abs(root.AssemblyLinearVelocity.Y) < 2,
            string.format("at ledge: y=%.5f vy=%.5f", root.Position.Y, root.AssemblyLinearVelocity.Y))
        ledge:Destroy()
        frames(12)
        assert(root.AssemblyLinearVelocity.Y > 11 and root.Position.Y > 7.5)
    "#);
}

#[test]
fn humanoid_jumps_back_from_a_truss_on_either_face() {
    check(RunContext::Server, r#"
        local truss = Instance.new("TrussPart")
        truss.Anchored, truss.Size, truss.Position = true, Vector3.new(2, 32, 2), Vector3.new(0, 16, 0)
        truss.Parent = workspace
        local function jump(outward, direction, usePower, setting, gravity)
            workspace.Gravity = gravity
            h.UseJumpPower = usePower
            if usePower then h.JumpPower = setting else h.JumpHeight = setting end
            h:Move(Vector3.zero)
            h.Jump = false
            local start = outward * 2.8 + Vector3.new(0, 3, 0)
            model:PivotTo(CFrame.lookAt(start, start - outward))
            root.AssemblyLinearVelocity, root.AssemblyAngularVelocity = Vector3.zero, Vector3.zero
            frames(8)
            h:Move(-outward)
            frames(33)
            h:Move(-outward * direction)
            frames(7)
            assert(h:GetState() == Enum.HumanoidStateType.Climbing)
            h.Jump = true
            for _ = 1, 4 do
                local v = root.AssemblyLinearVelocity
                local back = -root.CFrame.LookVector
                local axis = (Vector3.yAxis + Vector3.new(back.X, 0, back.Z).Unit).Unit
                local speed = if usePower then setting * 1.06 else math.sqrt(2 * gravity * setting)
                local dt = post:Wait()
                if h:GetState() == Enum.HumanoidStateType.Jumping then
                    local want = v + axis * (speed + gravity / 240 - v:Dot(axis)) - Vector3.yAxis * gravity * dt
                    local actual = root.AssemblyLinearVelocity
                    assert((actual - want).Magnitude < 0.003, tostring(actual) .. " expected " .. tostring(want))
                    return
                end
            end
            error("truss jump did not enter Jumping")
        end
        jump(Vector3.zAxis, 1, true, 50, 196.2)
        jump(Vector3.xAxis, -1, false, 3, 98.1)
    "#);
}

#[test]
fn humanoid_samples_its_drive_before_receiving_a_scripted_impulse() {
    check(RunContext::Server, r#"
        local function walker(z)
            local rig = model:Clone()
            rig:PivotTo(model:GetPivot() + Vector3.new(0, 0, z))
            rig.Parent = workspace
            rig.Humanoid.AutoRotate = false
            rig.Humanoid:Move(Vector3.xAxis)
            return rig.HumanoidRootPart
        end
        local running, sideways = walker(8), walker(16)
        frames(30)
        local function near(actual, expected)
            assert((actual - expected).Magnitude < 0.002, tostring(actual) .. " expected " .. tostring(expected))
        end
        local pre = game:GetService("RunService").PreSimulation
        pre:Wait()
        local forward = Vector3.new(46, 15, 0)
        root:ApplyImpulse(forward * root.AssemblyMass)
        running:ApplyImpulse(forward * running.AssemblyMass)
        sideways:ApplyImpulse(Vector3.new(0, 0, 32) * sideways.AssemblyMass)
        near(root.AssemblyLinearVelocity, Vector3.zero)
        near(running.AssemblyLinearVelocity, 16 * Vector3.xAxis)
        near(sideways.AssemblyLinearVelocity, 16 * Vector3.xAxis)
        post:Wait()
        near(root.AssemblyLinearVelocity, Vector3.new(37.918068, 13.364999, 0))
        near(running.AssemblyLinearVelocity, Vector3.new(53.918068, 13.364999, 0))
        near(sideways.AssemblyLinearVelocity, Vector3.new(16, 0, 23.918068))

        h.WalkSpeed = 5
        h:Move(Vector3.xAxis)
        frames(45)
        pre:Wait()
        root.AssemblyLinearVelocity = Vector3.new(3.9774437, 0, 0)
        root:ApplyImpulse(Vector3.xAxis * (3 * root.AssemblyMass))
        post:Wait()
        -- impulse-transfer/ramp-along: the first two drive observations evolve
        -- without the kick. Its residual after the two remaining ticks is 0.421875.
        near(root.AssemblyLinearVelocity, Vector3.new(4.9797783 + 0.421875, 0, 0))
    "#);
}

/// tools/parity/probes/studio_character_movers.luau has each of these with Studio's numbers.
#[test]
fn humanoid_under_a_mover_falls_stands_on_a_loose_platform_and_ignores_what_only_follows_it() {
    check(RunContext::Server, r#"
        local up = Vector3.yAxis
        local function add(class, to, properties)
            local mover = Instance.new(class)
            mover.Attachment0 = Instance.new("Attachment", to)
            for name, value in properties do mover[name] = value end
            mover.Parent = to
            return mover
        end
        -- walking, followed: bit for bit the walk alone unless the follower pulls back
        local function walk(follow, reaction)
            local rig = model:Clone()
            rig:PivotTo(CFrame.new(0, 3, 30))
            rig.Parent = workspace
            if follow then
                local ball = part(rig, "Ball", Vector3.one * 2, Vector3.new(5, 7, 30), false)
                local goal = Instance.new("Attachment", rig.HumanoidRootPart)
                goal.Position = Vector3.new(5, 4, 0)
                add("AlignPosition", ball, { Attachment1 = goal, MaxForce = 5000, Responsiveness = 50, ReactionForceEnabled = reaction })
            end
            frames(20)
            rig.Humanoid:Move(Vector3.new(0.6, 0, 0.8))
            local out = {}
            for _ = 1, 40 do
                frames(1)
                local p = rig.HumanoidRootPart.Position
                table.insert(out, string.format("%.9g %.9g %.9g", p.X, p.Y, p.Z))
            end
            rig:Destroy()
            return table.concat(out, "\n")
        end
        local alone = walk(false)
        assert(walk(true, false) == alone, "a follower without a reaction changes the walk")
        assert(walk(true, true) ~= alone, "a follower's reaction doesn't reach the walker")

        -- on a platform that isn't anchored: lifted off it all the same
        for _, times in { 0.5, 5, 500 } do
            local plate = part(workspace, "Plate", Vector3.new(12, 1, 12), Vector3.new(30, 0.5, 0), true)
            plate.CustomPhysicalProperties = PhysicalProperties.new(root.AssemblyMass * times / 144, 0.3, 0.5)
            local rig = model:Clone()
            rig:PivotTo(CFrame.new(30, 4, 0))
            rig.Parent = workspace
            frames(60)
            local from = rig.HumanoidRootPart.Position.Y
            local body = Instance.new("BodyVelocity")
            body.MaxForce, body.Velocity, body.Parent = Vector3.one * 1e5, up * 20, rig.HumanoidRootPart
            frames(24)
            local speed, rise = rig.HumanoidRootPart.AssemblyLinearVelocity.Y, rig.HumanoidRootPart.Position.Y - from
            assert(math.abs(speed - 20) < 0.01 and rise > 7, `{times} times its mass: {speed} {rise}`)
            assert(plate.Position.Y < 0.51, `{times} times its mass: the platform rose to {plate.Position.Y}`)
            rig:Destroy()
            plate:Destroy()
        end

        -- on a loose platform that is awake: tick by tick, held a little lower, and a light one isn't pulled up
        for _, times in { 2, 50 } do
            local plate = part(workspace, "Plate", Vector3.new(12, 1, 12), Vector3.new(30, 0.5, 0), true)
            plate.CustomPhysicalProperties = PhysicalProperties.new(root.AssemblyMass * times / 144, 0.3, 0.5)
            local rig = model:Clone()
            rig:PivotTo(CFrame.new(30, 4, 0))
            rig.Parent = workspace
            add("AngularVelocity", plate, { MaxTorque = 1e9, AngularVelocity = up * 0.2 })
            frames(60)
            local from, under = rig.HumanoidRootPart.Position.Y, plate.Position.Y
            add("VectorForce", rig.HumanoidRootPart, { ApplyAtCenterOfMass = true, RelativeTo = Enum.ActuatorRelativeTo.World, Force = up * root.AssemblyMass * workspace.Gravity * 1.3 })
            frames(30)
            local rise, moved = rig.HumanoidRootPart.Position.Y - from, plate.Position.Y - under
            assert(math.abs(rise - 0.085) < 0.005 and math.abs(moved) < 0.01, `{times} times its mass: {rise} {moved}`)
            rig:Destroy()
            plate:Destroy()
        end

        -- with nothing under it: Freefall, however fast it goes up and whatever the gravity
        workspace.Gravity = 100
        root.AssemblyLinearVelocity = up * 300
        add("VectorForce", root, { ApplyAtCenterOfMass = true, RelativeTo = Enum.ActuatorRelativeTo.World, Force = Vector3.xAxis * 100 })
        frames(15)
        assert(h:GetState() == Enum.HumanoidStateType.Freefall, h:GetState().Name)
        assert(math.abs(root.AssemblyLinearVelocity.Y - 275) < 0.5, tostring(root.AssemblyLinearVelocity))
    "#);
}

/// A strong BodyForce carries a standing character off, against no more than its feet's grip, and in the air it counts like any force
/// (tools/parity/probes/studio_character_movers.luau has both after 24 and 56 ticks). What is left of a pair doesn't go to the next push.
#[test]
fn humanoid_holds_against_a_body_force_with_its_grip_alone() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!(r#"{RIG}
        floor.CustomPhysicalProperties = PhysicalProperties.new(0.7, 0.3, 0.5)
        frames(20)
        local height = root.Position.Y
        local pushes = {{ BodyForce = Instance.new("BodyForce"), VectorForce = Instance.new("VectorForce") }}
        pushes.VectorForce.Attachment0, pushes.VectorForce.ApplyAtCenterOfMass = Instance.new("Attachment", root), true
        pushes.VectorForce.RelativeTo = Enum.ActuatorRelativeTo.World
        shared.mass = root.AssemblyMass
        shared.speed = function() return root.AssemblyLinearVelocity.X end
        shared.push = function(kind, newtons)
            pushes[kind].Force = Vector3.new(newtons, 0, 0)
            pushes[kind].Parent = root
        end
        shared.stand = function(up)
            pushes.BodyForce.Parent, pushes.VectorForce.Parent = nil, nil
            root.CFrame, root.AssemblyLinearVelocity = CFrame.new(0, height + up, 0), Vector3.zero
        end
    "#));
    let shared: crate::luau::Table = engine.lua.borrow().shared.as_ref().unwrap().read("shared").unwrap();
    let [speed, push, stand] = ["speed", "push", "stand"].map(|name| shared.read::<crate::luau::Function>(name).unwrap());
    let mass: f64 = shared.read("mass").unwrap();
    // its speed after 24 and 56 ticks of a push, begun a third of a second after it was put there
    let after = |up: f64, kind: &str, newtons: f64| {
        stand.call_void(&[(up).into()]).unwrap();
        for _ in 0..80 { crate::scheduler::step(&lua, &engine, Some(1.0 / 240.0)).unwrap(); }
        push.call_void(&[lua.create_string(kind).unwrap().into(), (newtons).into()]).unwrap();
        [24, 32].map(|ticks| {
            for _ in 0..ticks { crate::scheduler::step(&lua, &engine, Some(1.0 / 240.0)).unwrap(); }
            speed.call_one(&[]).and_then(|v| v.read::<f64>()).unwrap()
        })
    };
    // (the floor's friction is 0.3, as in Studio's rig)
    let grip = 0.3 * mass * 196.2 / 240.0;
    for newtons in [20_000.0, 30_000.0] {
        let [early, late] = after(0.0, "BodyForce", newtons);
        let gained = (late - early) / 32.0;
        let expected = newtons / mass / 240.0 - grip;
        assert!((gained - expected).abs() < 0.001 * expected, "{newtons} N: {gained} a tick, expected {expected}");
    }
    let expected = [24.0, 56.0].map(|ticks| ticks * 3000.0 / mass / 240.0 - (ticks - 1.0) * 143.0 / 240.0);
    for kind in ["BodyForce", "VectorForce"] {
        let air = after(500.0, kind, 3000.0);
        assert!(air.iter().zip(expected).all(|(air, expected)| (air - expected).abs() < 0.001 * expected), "{kind} in the air: {air:?}, expected {expected:?}");
    }
}

/// The second half of a pair is for the very next tick: a character held still in between starts its next push afresh.
#[test]
fn humanoid_forgets_half_a_pair_it_was_kept_from() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!(r#"{RIG}
        frames(20)
        local push = Instance.new("VectorForce")
        push.Attachment0, push.ApplyAtCenterOfMass, push.RelativeTo = Instance.new("Attachment", root), true, Enum.ActuatorRelativeTo.World
        push.Force, push.Parent = Vector3.new(3000, 0, 0), root
        shared.speed = function() return root.AssemblyLinearVelocity.X end
        shared.anchor = function(still) root.Anchored, root.AssemblyLinearVelocity = still, Vector3.zero end
    "#));
    let shared: crate::luau::Table = engine.lua.borrow().shared.as_ref().unwrap().read("shared").unwrap();
    let [speed, anchor] = ["speed", "anchor"].map(|name| shared.read::<crate::luau::Function>(name).unwrap());
    let ticks = |count: usize| for _ in 0..count { crate::scheduler::step(&lua, &engine, Some(1.0 / 240.0)).unwrap(); };
    // (the second push has one tick more: the one its speed is read after)
    let speeds = [80, 80].map(|pushed| {
        ticks(pushed);
        anchor.call_void(&[(true).into()]).unwrap();
        ticks(20);
        anchor.call_void(&[(false).into()]).unwrap();
        ticks(1);
        speed.call_one(&[]).and_then(|v| v.read::<f64>()).unwrap()
    });
    assert!(speeds[0] > 0.5 && (speeds[0] - speeds[1]).abs() < 1e-4, "{speeds:?}");
}

/// A BodyForce that goes, comes or turns round between the two ticks of a pair isn't felt before the next one: the speed goes over to
/// the new one without a kick (Studio 0.751, a play test's client and server: 0.107 studs/s of 0.764 two ticks after it went, 0.015
/// after four).
#[test]
fn humanoid_changes_over_smoothly_when_a_body_force_does() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!(r#"{RIG}
        local hold = Instance.new("VectorForce")
        hold.Attachment0, hold.ApplyAtCenterOfMass, hold.RelativeTo = Instance.new("Attachment", root), true, Enum.ActuatorRelativeTo.World
        hold.Force, hold.Parent = Vector3.new(0, 100, 0), root
        local push = Instance.new("BodyForce")
        push.Force, push.Parent = Vector3.new(0, 0, 0), root
        frames(75)
        shared.speed = function() return root.AssemblyLinearVelocity.X * root.AssemblyMass / 3000 end
        shared.push = function(times) push.Force = Vector3.new(3000 * times, 0, 0) end
    "#));
    let shared: crate::luau::Table = engine.lua.borrow().shared.as_ref().unwrap().read("shared").unwrap();
    let (speed, push): (crate::luau::Function, crate::luau::Function) = (shared.read("speed").unwrap(), shared.read("push").unwrap());
    let mut now = 0.0_f64;
    let mut last = 0.0_f64;
    for settle in [40, 41, 42, 43] {
        for times in [1.0, 0.0, 1.0, -1.0, 0.0] {
            push.call_void(&[(times).into()]).unwrap();
            let from = now;
            for tick in 0..settle {
                crate::scheduler::step(&lua, &engine, Some(1.0 / 240.0)).unwrap();
                let next: f64 = speed.call_one(&[]).unwrap().read().unwrap();
                // never away from where it goes, and close to it after two pairs
                assert!((next - now) * f64::signum(times - from) >= -2e-6, "{from} to {times}, tick {tick}: {now} then {next}");
                if tick == 5 { last = next; }
                now = next;
            }
            assert!((now - last).abs() < 0.03 * (now - from).abs() + 1e-5, "{from} to {times}: {last} after six ticks of {now}");
            assert!((now.abs() > 1e-3) == (times != 0.0) && now * times >= 0.0, "{from} to {times}: {now}");
        }
    }
}

#[test]
fn humanoid_transfers_a_tenth_of_its_planar_impulse_to_a_free_floor() {
    check(RunContext::Server, r#"
        local pre = game:GetService("RunService").PreSimulation
        workspace.Gravity = 0
        floor.Size = Vector3.new(12, 1, 12)
        floor.CustomPhysicalProperties = PhysicalProperties.new(root.AssemblyMass / 144, 0.7, 0, 0.3, 1)
        floor.Anchored = false
        frames(4)
        pre:Wait()
        local riderMass, plateMass = root.AssemblyMass, floor.AssemblyMass
        root:ApplyImpulse(Vector3.xAxis * (10 * riderMass))
        frames(1)
        local function reaction()
            local transmitted = (10 - root.AssemblyLinearVelocity.X) * riderMass * 0.1
            assert(math.abs(floor.AssemblyLinearVelocity.X * plateMass - transmitted) < 0.001)
        end
        reaction()
        assert(math.abs(root.AssemblyLinearVelocity.X - 0.837989) < 0.003, tostring(root.AssemblyLinearVelocity))
        for _ = 1, 4 do
            local v = root.AssemblyLinearVelocity.X
            local centre = floor.AssemblyCenterOfMass
            local normal = floor.CFrame.UpVector
            local top = floor.Position + normal * (floor.Size.Y * 0.5)
            local point = root.Position - Vector3.yAxis * ((root.Position - top):Dot(normal) / normal.Y)
            local target = (floor.AssemblyLinearVelocity + floor.AssemblyAngularVelocity:Cross(point - centre)).X
            for _ = 1, 4 do v += math.clamp(0.625 * (target - v), -4.040966, 4.040966) end
            frames(1)
            reaction()
            assert(math.abs(root.AssemblyLinearVelocity.X - v) < 0.001, tostring(root.AssemblyLinearVelocity))
        end
    "#);
}

#[test]
fn humanoid_floor_sensor_skips_a_touch_only_floor() {
    check(RunContext::Server, r#"
        local connection = floor.Touched:Connect(function() end)
        frames(4)
        assert(h.FloorMaterial == Enum.Material.Concrete)
        local pre = game:GetService("RunService").PreSimulation
        pre:Wait()
        floor.CanCollide = false
        frames(3)
        assert(h.FloorMaterial == Enum.Material.Air, "touch-only floor supplied support")
        floor.CanCollide = true
        frames(24)
        assert(h.FloorMaterial == Enum.Material.Concrete, "collidable floor failed to regain support")
        connection:Disconnect()
    "#);
}

#[test]
fn humanoid_floor_sensor_uses_the_current_collision_group_matrix() {
    check(RunContext::Server, r#"
        local physics = game:GetService("PhysicsService")
        physics:RegisterCollisionGroup("Rider")
        physics:RegisterCollisionGroup("Deck")
        root.CollisionGroup, floor.CollisionGroup = "Rider", "Deck"
        frames(4)
        local pre = game:GetService("RunService").PreSimulation
        pre:Wait()
        physics:CollisionGroupSetCollidable("Rider", "Deck", false)
        post:Wait()
        assert(h.FloorMaterial == Enum.Material.Air)
        pre:Wait()
        physics:CollisionGroupSetCollidable("Rider", "Deck", true)
        post:Wait()
        assert(h.FloorMaterial == Enum.Material.Concrete)
    "#);
}

#[test]
fn humanoid_waking_one_rig_leaves_sleeping_controllers_out_of_the_motor_batch() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!(r#"{RIG}
        model.Name = "Original"
        for i = 1, 8 do
            local copy = model:Clone()
            copy.Name = "Sleeper"
            copy:PivotTo(model:GetPivot() + Vector3.new(0, 0, i * 5))
            copy.Parent = workspace
        end
        frames(85)
        assert(workspace:GetNumAwakeParts() == 63)
    "#));
    let control = engine.state.borrow().humanoids.control.clone().unwrap();
    {
        let controls = control.borrow();
        assert_eq!(controls.rigs.len(), 9);
        assert!(!controls.activity.active());
    }
    run(&lua, &engine, r#"
        local h = workspace.Original.Humanoid
        h.AutoRotate = false
        h:Move(Vector3.xAxis)
        local post = game:GetService("RunService").PostSimulation
        for _ = 1, 8 do post:Wait() end
        assert(workspace.Original.HumanoidRootPart.AssemblyLinearVelocity.X == 16)
        assert(workspace:GetNumAwakeParts() == 63)
    "#);
    let state = engine.state.borrow();
    let original = state.dom.find_child(engine.world().workspace, b"Original").unwrap();
    let h = state.dom.find_child(original, b"Humanoid").unwrap();
    assert_eq!(control.borrow().activity.awake, [h]);
}

#[test]
fn humanoid_steady_walk_verifies_full_body_states_and_falls_back_at_an_edge() {
    let (engine, lua) = scene(RunContext::Server);
    let control = engine.state.borrow().humanoids.control.clone().unwrap();
    control.borrow_mut().steady.verify();
    // At density one the floor row cancels one gravity tick exactly in float32.
    // With other masses its accumulated impulse can leave a nonzero vertical speed.
    run(&lua, &engine, &format!(r#"{RIG}
        for _, limb in model:GetChildren() do
            if limb:IsA("BasePart") then limb.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0, 1, 1) end
        end
        frames(75)
    "#));
    let at_rest = control.borrow().steady.verified_frames;
    run(&lua, &engine, r#"
        local h = workspace.Model.Humanoid
        h.AutoRotate = false
        h:Move(Vector3.xAxis)
        local post = game:GetService("RunService").PostSimulation
        for _ = 1, 50 do post:Wait() end
        assert(workspace.Model.HumanoidRootPart.AssemblyLinearVelocity.X == 16)
    "#);
    {
        let c = control.borrow();
        let state = engine.state.borrow();
        let scene = state.physics.as_ref().unwrap();
        let r = c.rigs.iter().find(|r| r.drive.walk.direction == glam::Vec3::X).unwrap();
        let i = scene.bodies.find(r.drive.root).unwrap();
        let b = &scene.bodies;
        assert!(c.steady.verified_frames > at_rest,
            "no moving frame verified: riders={} awake={} pairs={} frame={} input={} state={} pos={} v={} spin={} support={:?} floorv={} refresh={} reframed={} dirty={} sleep_changed={} at_rest={}",
            c.steady.riders.len(), b.awake.len(), scene.broad.pairs.len(), state.sched.frame, r.input_frame, r.drive.state,
            b.pos[i], b.velocity.linear[i], b.velocity.spin[i], r.support_speed, r.floor_velocity, b.meta[i].refresh,
            scene.reframed.len(), scene.dirty, scene.sleep_changed, at_rest);
    }
    run(&lua, &engine, r#"
        local root, h = workspace.Model.HumanoidRootPart, workspace.Model.Humanoid
        local floor = workspace.Floor
        floor.Size, floor.Position = Vector3.new(10,1,16), Vector3.new(root.Position.X, -0.5, 0)
        local post = game:GetService("RunService").PostSimulation
        for _ = 1, 38 do post:Wait() end
        assert(h:GetState() == Enum.HumanoidStateType.Freefall and root.AssemblyLinearVelocity.Y < -1)
    "#);
}

#[test]
fn humanoid_optional_rows_and_steady_motion_match_the_ordinary_solver() {
    let runs = [scene(RunContext::Server), scene(RunContext::Server)];
    for (i, (engine, lua)) in runs.iter().enumerate() {
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().steady.use_ordinary_solver(i == 0);
        run(lua, engine, &format!(r#"{RIG}
            h.AutoRotate = false
            frames(75)
            local f = 0
            game:GetService("RunService").PreSimulation:Connect(function()
                f += 1
                if f == 1 then h:Move(Vector3.xAxis) end
                if f == 30 then h.AutoRotate = true end
                if f == 44 then h:Move(-Vector3.xAxis) end
                if f == 62 then
                    local moving = part(workspace, "Crossing", Vector3.new(2, 2, 2), root.Position + Vector3.new(0,0,3), true)
                    moving.AssemblyLinearVelocity = Vector3.new(0, 0, -32)
                end
                if f == 82 then h:Move(Vector3.zero) h.Jump = true end
                if f == 128 then floor.Position += Vector3.new(0, 0.1, 0) end
            end)
        "#));
    }
    for frame in 1..=140 {
        for (engine, lua) in &runs { crate::scheduler::step(lua, engine, None).unwrap(); }
        let a = runs[0].0.state.borrow();
        let b = runs[1].0.state.borrow();
        let (a, b) = (a.physics.as_ref().unwrap(), b.physics.as_ref().unwrap());
        assert_eq!(a.bodies.pos.len(), b.bodies.pos.len());
        for i in 0..a.bodies.pos.len() {
            use super::steady::BodyState;
            assert_eq!(BodyState::read(&a.bodies, i).bits(), BodyState::read(&b.bodies, i).bits(), "frame {frame}, body {i}");
            assert_eq!(a.sleep.sleeping(i), b.sleep.sleeping(i), "sleep, frame {frame}, body {i}");
        }
    }
}

/// Steps both runs a frame, then holds each body of the second to the first's to the bit (`at` says when) and to `also`.
fn step_alike(runs: &[(Rc<Engine>, crate::luau::Lua); 2], at: &str, also: impl Fn(&super::super::Physics, &super::super::Physics, usize)) {
    use super::steady::BodyState;
    for (engine, lua) in runs { crate::scheduler::step(lua, engine, None).unwrap(); }
    let states = runs.each_ref().map(|(engine, _)| engine.state.borrow());
    let [left, right] = states.each_ref().map(|state| state.physics.as_deref().unwrap());
    for i in 0..left.bodies.pos.len() {
        assert_eq!(BodyState::read(&left.bodies, i).bits(), BodyState::read(&right.bodies, i).bits(), "{at}, body {i}");
        also(left, right, i);
    }
}

#[test]
fn walking_batch_matches_ordinary_turns_and_returns_to_contacts() {
    let runs = [scene(RunContext::Server), scene(RunContext::Server)];
    for (i, (engine, lua)) in runs.iter().enumerate() {
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
        run(lua, engine, &format!(r#"{RIG}
            floor.Size = Vector3.new(512, 1, 512)
            local rigs = {{model}}
            for i = 1, 5 do
                local copy = model:Clone()
                copy:PivotTo(CFrame.new(i * 0.125, 3.05, i * 6))
                copy.Parent = workspace
                table.insert(rigs, copy)
            end
            for _, rig in rigs do rig.Humanoid:Move(Vector3.xAxis) end
            local f = 0
            game:GetService("RunService").PreSimulation:Connect(function()
                f += 1
                if f == 110 then
                    for _, rig in rigs do rig.Humanoid:Move(Vector3.new(-1, 0, 0.25)) end
                elseif f == 145 then
                    root.Transparency = 0.25
                    model.Head.CustomPhysicalProperties = PhysicalProperties.new(2, 0.3, 0)
                elseif f == 157 then
                    local block = part(workspace, "Block", Vector3.new(1, 4, 3), root.Position - Vector3.xAxis * 3, true)
                    block.Anchored = true
                elseif f == 185 then
                    floor.Position -= Vector3.yAxis * 5
                end
            end)
        "#));
    }
    for frame in 1..=195 {
        step_alike(&runs, &format!("frame {frame}"), |left, right, i| {
            assert_eq!(left.bodies.pos.len(), right.bodies.pos.len());
            assert_eq!(left.bodies.meta[i].support, right.bodies.meta[i].support, "support at {frame}");
            assert_eq!(left.sleep.sleeping(i), right.sleep.sleeping(i));
        });
        let a = runs[0].0.state.borrow();
        let b = runs[1].0.state.borrow();
        let left = a.humanoids.control.as_ref().unwrap().borrow();
        let right = b.humanoids.control.as_ref().unwrap().borrow();
        for (l, r) in left.rigs.iter().zip(&right.rigs) {
            assert_eq!((l.floor, l.floor_part, l.support_speed, l.feedback.ground), (r.floor, r.floor_part, r.support_speed, r.feedback.ground));
        }
        if frame == 105 {
            assert_eq!(left.walkers.frames, 0);
            assert!(right.walkers.frames > 80, "only {} independent frames", right.walkers.frames);
        }
    }
}

#[test]
fn walking_batch_leaves_riders_walking_straight_ahead_to_the_steady_advance() {
    // A lone rig settles, then walks the way it faces, so the ordinary step takes the steady advance after each frame's first tick
    // (every awake rig must be steady for it), which keeps its first tick's floor sample: the rig's recorded floor and feedback
    // must match it, not only the bodies.
    let runs = [0, 1].map(|_| scene(RunContext::Server));
    for (i, (engine, lua)) in runs.iter().enumerate() {
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
        run(lua, engine, &format!(r#"{RIG}
            floor.Size = Vector3.new(1024, 1, 1024)
            local rigs = {{model}}
            local f = 0
            game:GetService("RunService").PreSimulation:Connect(function()
                f += 1
                if f == 35 then for _, rig in rigs do rig.Humanoid:Move(-Vector3.zAxis) end end
                -- the stationary floor starts to spin under the rig: its relative velocity reads the recorded floor offset
                if f == 90 then
                    floor.AssemblyAngularVelocity = Vector3.new(0, 0.3, 0)
                    local v = model.Humanoid:GetRelativeVelocityAtFloor()
                    workspace:SetAttribute("Relative", v.X)
                end
            end)
        "#));
    }
    for frame in 1..=600 {
        step_alike(&runs, &format!("frame {frame}"), |_, _, _| {});
        let states = runs.each_ref().map(|(engine, _)| engine.state.borrow());
        let [a, c] = states.each_ref().map(|s| s.humanoids.control.as_ref().unwrap().borrow());
        for (l, r) in a.rigs.iter().zip(&c.rigs) {
            let seen = |r: &super::Rig| [r.floor_offset.x, r.floor_offset.y, r.floor_offset.z, r.relative.x, r.relative.y, r.relative.z,
                r.feedback.speed, r.feedback.spin, r.support_speed.unwrap_or(0.0)].map(f32::to_bits);
            assert_eq!(seen(l), seen(r), "frame {frame}");
        }
    }
    let relative = runs.each_ref().map(|(engine, _)| {
        let state = engine.state.borrow();
        format!("{:?}", state.dom.at(engine.world().workspace).attribute(b"Relative").expect("the script read the relative velocity"))
    });
    assert_eq!(relative[0], relative[1], "relative velocity at the floor");
}

#[test]
fn walking_batch_takes_whole_frames_of_rigs_that_spawned_turned() {
    // The first rig keeps the world's axes, every other one spawns at its own angle.
    let runs = [0, 1].map(|_| scene(RunContext::Server));
    for (i, (engine, lua)) in runs.iter().enumerate() {
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
        run(lua, engine, &format!(r#"{RIG}
            floor.Size = Vector3.new(1024, 1, 1024)
            local rigs = {{model}}
            for i = 1, 10 do
                local copy = model:Clone()
                copy:PivotTo(CFrame.new((i % 4) * 14 + i * 0.125, 3.05, math.floor(i / 4) * 14) * CFrame.Angles(0, i * 0.61, 0))
                copy.Parent = workspace
                table.insert(rigs, copy)
            end
            for _, rig in rigs do rig.Humanoid:Move(Vector3.xAxis) end
            local f = 0
            game:GetService("RunService").PreSimulation:Connect(function()
                f += 1
                if f == 90 then for _, rig in rigs do rig.Humanoid:Move(Vector3.new(0.3, 0, 1)) end end
            end)
        "#));
    }
    for frame in 1..=160 {
        step_alike(&runs, &format!("frame {frame}"), |_, _, _| {});
        if frame == 160 {
            let frames = runs.each_ref().map(|(engine, _)| engine.state.borrow().humanoids.control.as_ref().unwrap().borrow().walkers.frames);
            assert_eq!(frames[0], 0);
            assert!(frames[1] > 140, "{frames:?} whole frames");
        }
    }
}

#[test]
fn walking_batch_holds_each_walker_beside_a_ball_a_hinge_a_listener_and_a_jumper() {
    // Each of these (and a row of idle rigs) stops the whole-frame step for everyone. Walkers it does not reach keep their own frame path.
    let extras = [
        r#"part(workspace, "Ball", Vector3.one * 2, Vector3.new(0, 1, 60), true).Shape = Enum.PartType.Ball
           workspace.Ball.AssemblyLinearVelocity = Vector3.new(6, 0, 0)"#,
        r#"local post = part(workspace, "Post", Vector3.new(1, 10, 1), Vector3.new(0, 5, 60), false)
           local door = part(workspace, "Door", Vector3.new(4, 8, 0.4), Vector3.new(3, 5, 60), false)
           post.Anchored = true
           local a, b = Instance.new("Attachment", post), Instance.new("Attachment", door)
           a.Position, b.Position = Vector3.new(0.6, 0, 0), Vector3.new(-2.4, 0, 0)
           a.Axis, b.Axis = Vector3.yAxis, Vector3.yAxis
           local hinge = Instance.new("HingeConstraint")
           hinge.Attachment0, hinge.Attachment1, hinge.Parent = a, b, post
           door.AssemblyAngularVelocity = Vector3.new(0, 2, 0)"#,
        r#"local trigger = part(workspace, "Trigger", Vector3.one * 4, Vector3.new(0, 4, 60), false)
           trigger.Anchored, trigger.CanCollide = true, false
           trigger.Touched:Connect(function(hit) print("touch", hit.Name) end)"#,
        r#"game:GetService("RunService").PreSimulation:Connect(function()
               local n = (_G.n or 0) + 1 _G.n = n
               if n % 30 == 0 then rigs[1].Humanoid.Jump = true end
           end)"#,
        r#"for k = 1, 6 do
               local idle = model:Clone()
               idle:PivotTo(CFrame.new(k * 14, 3.05, 40))
               idle.Parent = workspace
               idle.Humanoid:Move(Vector3.zero)
           end"#,
    ];
    for (k, extra) in extras.into_iter().enumerate() {
        let runs = [0, 1].map(|_| scene(RunContext::Server));
        for (i, (engine, lua)) in runs.iter().enumerate() {
            engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
            run(lua, engine, &format!(r#"{RIG}
                floor.Size = Vector3.new(1024, 1, 1024)
                rigs = {{model}}
                for i = 1, 7 do
                    local copy = model:Clone()
                    copy:PivotTo(CFrame.new((i % 4) * 14, 3.05, math.floor(i / 4) * 14))
                    copy.Parent = workspace
                    table.insert(rigs, copy)
                end
                for _, rig in rigs do rig.Humanoid:Move(Vector3.xAxis) end
                {extra}
            "#));
        }
        for frame in 1..=120 {
            step_alike(&runs, &format!("scene {k}, frame {frame}"), |_, _, _| {});
        }
        let ticks = runs.each_ref().map(|(engine, _)| engine.state.borrow().humanoids.control.as_ref().unwrap().borrow().walkers.full_ticks);
        assert_eq!(ticks[0], 0);
        assert!(ticks[1] > 7 * 4 * 90, "scene {k}: only {} walker ticks on the frame path", ticks[1]);
    }
}

#[test]
fn walking_batch_lets_rigs_of_a_group_that_passes_through_itself_walk_close() {
    // 2.5 studs apart: near enough for the sensors, and one rig turns into the others. The second crowd collides with itself.
    for collide in [false, true] {
        let runs = [0, 1].map(|_| scene(RunContext::Server));
        for (i, (engine, lua)) in runs.iter().enumerate() {
            engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
            run(lua, engine, &format!(r#"{RIG}
                floor.Size = Vector3.new(1024, 1, 1024)
                local groups = game:GetService("PhysicsService")
                groups:RegisterCollisionGroup("Crowd")
                groups:CollisionGroupSetCollidable("Crowd", "Crowd", {collide})
                local rigs = {{model}}
                for i = 1, 8 do
                    local copy = model:Clone()
                    copy:PivotTo(CFrame.new((i % 3) * 2.5, 3.05, math.floor(i / 3) * 2.5))
                    copy.Parent = workspace
                    table.insert(rigs, copy)
                end
                for _, rig in rigs do
                    for _, p in rig:GetDescendants() do if p:IsA("BasePart") then p.CollisionGroup = "Crowd" end end
                    rig.Humanoid:Move(Vector3.xAxis)
                end
                local f = 0
                game:GetService("RunService").PreSimulation:Connect(function()
                    f += 1
                    if f == 50 then rigs[1].Humanoid:Move(Vector3.zAxis) end
                end)
            "#));
        }
        for frame in 1..=110 {
            step_alike(&runs, &format!("collide {collide}, frame {frame}"), |_, _, _| {});
        }
        let frames = runs.each_ref().map(|(engine, _)| engine.state.borrow().humanoids.control.as_ref().unwrap().borrow().walkers.frames);
        assert_eq!(frames[0], 0);
        assert!(if collide { frames[1] == 0 } else { frames[1] > 90 }, "collide {collide}: {} whole frames", frames[1]);
    }
}

#[test]
fn walking_batch_keeps_animated_rigs_on_the_frame_path() {
    // Every limb swings each frame (Motor6D.Transform), one rig is moved by script once, and one swing grows wide.
    let runs = [0, 1].map(|_| scene(RunContext::Server));
    for (i, (engine, lua)) in runs.iter().enumerate() {
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
        run(lua, engine, &format!(r#"{RIG}
            floor.Size = Vector3.new(1024, 1, 1024)
            local rigs = {{model}}
            for i = 1, 9 do
                local copy = model:Clone()
                copy:PivotTo(CFrame.new((i % 4) * 14, 3.05, math.floor(i / 4) * 14) * CFrame.Angles(0, i, 0))
                copy.Parent = workspace
                table.insert(rigs, copy)
            end
            local motors = {{}}
            for _, rig in rigs do
                rig.Humanoid:Move(Vector3.xAxis)
                for _, m in rig:GetDescendants() do if m:IsA("Motor6D") and m.Name ~= "RootJoint" then table.insert(motors, m) end end
            end
            local f = 0
            game:GetService("RunService").PreSimulation:Connect(function()
                f += 1
                for k, m in motors do m.Transform = CFrame.Angles(0, 0, (if f > 80 and k == 1 then 1.4 else 0.5) * math.sin(f / 10 + k)) end
                if f == 40 then rigs[3]:PivotTo(rigs[3]:GetPivot() + Vector3.new(0, 0, 3)) end
            end)
        "#));
    }
    for frame in 1..=120 {
        step_alike(&runs, &format!("frame {frame}"), |_, _, _| {});
    }
    let ticks = runs.each_ref().map(|(engine, _)| engine.state.borrow().humanoids.control.as_ref().unwrap().borrow().walkers.full_ticks);
    assert_eq!(ticks[0], 0);
    assert!(ticks[1] > 10 * 4 * 90, "only {} walker ticks on the frame path", ticks[1]);
}

#[test]
fn walking_batch_keeps_walkers_on_the_frame_path_while_others_fall_asleep_and_wake() {
    // Rigs stop long enough to fall asleep and start again, each at its own time, beside rigs that keep walking.
    let runs = [0, 1].map(|_| scene(RunContext::Server));
    for (i, (engine, lua)) in runs.iter().enumerate() {
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
        run(lua, engine, &format!(r#"{RIG}
            floor.Size = Vector3.new(1024, 1, 1024)
            local rigs = {{model}}
            for i = 1, 9 do
                local copy = model:Clone()
                copy:PivotTo(CFrame.new((i % 4) * 14, 3.05, math.floor(i / 4) * 14))
                copy.Parent = workspace
                table.insert(rigs, copy)
            end
            for _, rig in rigs do rig.Humanoid:Move(Vector3.xAxis) end
            local f = 0
            game:GetService("RunService").PreSimulation:Connect(function()
                f += 1
                for k, rig in rigs do
                    if k % 2 == 0 then
                        local at = (f + k * 23) % 400
                        if at == 0 then rig.Humanoid:Move(Vector3.zero) elseif at == 300 then rig.Humanoid:Move(Vector3.xAxis) end
                    end
                end
            end)
        "#));
    }
    let (mut was, mut turns) = (Vec::new(), 0);
    for frame in 1..=700 {
        step_alike(&runs, &format!("frame {frame}"), |left, right, i| assert_eq!(left.sleep.sleeping(i), right.sleep.sleeping(i), "sleep, frame {frame}, body {i}"));
        let state = runs[1].0.state.borrow();
        let walked = state.physics.as_ref().unwrap();
        let now: Vec<bool> = (0..walked.bodies.pos.len()).map(|i| walked.sleep.sleeping(i)).collect();
        turns += now.iter().zip(&was).filter(|(a, b)| a != b).count();
        was = now;
    }
    assert!(turns >= 8, "the stopped rigs fell asleep or woke only {turns} times");
    let ticks = runs.each_ref().map(|(engine, _)| engine.state.borrow().humanoids.control.as_ref().unwrap().borrow().walkers.full_ticks);
    assert_eq!(ticks[0], 0);
    assert!(ticks[1] > 5 * 4 * 500, "only {} walker ticks on the frame path", ticks[1]);
}

#[test]
fn walking_batch_walks_on_floors_turned_about_the_vertical() {
    // Two floors at different turns, and rigs that walk off the first onto the second.
    for turn in [37.0f32, 90.0] {
        let runs = [0, 1].map(|_| scene(RunContext::Server));
        for (i, (engine, lua)) in runs.iter().enumerate() {
            engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
            run(lua, engine, &format!(r#"{RIG}
                floor.Size = Vector3.new(200, 1, 200)
                floor.CFrame = CFrame.new(0, -0.5, 0) * CFrame.Angles(0, math.rad({turn}), 0)
                local second = floor:Clone()
                second.CFrame = CFrame.new(190, -0.5, 0) * CFrame.Angles(0, math.rad({turn} * 0.5), 0)
                second.Parent = workspace
                local rigs = {{model}}
                for i = 1, 7 do
                    local copy = model:Clone()
                    copy:PivotTo(CFrame.new((i % 3) * 8 - 8 + (if i >= 4 then 66 else 0), 3.05, math.floor(i / 3) * 8 - 8))
                    copy.Parent = workspace
                    table.insert(rigs, copy)
                end
                for _, rig in rigs do rig.Humanoid:Move(Vector3.new(1, 0, 0.1)) end
            "#));
        }
        for frame in 1..=240 {
            step_alike(&runs, &format!("turn {turn}, frame {frame}"), |_, _, _| {});
        }
        let ticks = runs.each_ref().map(|(engine, _)| engine.state.borrow().humanoids.control.as_ref().unwrap().borrow().walkers.full_ticks);
        assert_eq!(ticks[0], 0);
        assert!(ticks[1] > 8 * 4 * 100, "turn {turn}: only {} walker ticks on the frame path", ticks[1]);
    }
}

#[test]
fn walking_batch_keeps_walkers_on_the_frame_path_beside_parts_a_script_moves() {
    // A part spinning far away, a door that a script slides through the crowd, and a loose crate it teleports.
    let runs = [0, 1].map(|_| scene(RunContext::Server));
    for (i, (engine, lua)) in runs.iter().enumerate() {
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
        run(lua, engine, &format!(r#"{RIG}
            floor.Size = Vector3.new(1024, 1, 1024)
            local rigs = {{model}}
            for i = 1, 11 do
                local copy = model:Clone()
                copy:PivotTo(CFrame.new((i % 4) * 14, 3.05, math.floor(i / 4) * 14))
                copy.Parent = workspace
                table.insert(rigs, copy)
            end
            for _, rig in rigs do rig.Humanoid:Move(Vector3.xAxis) end
            local fan = part(workspace, "Fan", Vector3.new(8, 1, 1), Vector3.new(0, 20, -80), true)
            local door = part(workspace, "Door", Vector3.new(1, 6, 4), Vector3.new(30, 3, -20), true)
            local crate = part(workspace, "Crate", Vector3.new(2, 2, 2), Vector3.new(-60, 1, -60), true)
            fan.Anchored, door.Anchored = true, true
            local f = 0
            game:GetService("RunService").PreSimulation:Connect(function()
                f += 1
                fan.CFrame = CFrame.new(0, 20, -80) * CFrame.Angles(0, f * 0.1, 0)
                door.CFrame = CFrame.new(30, 3, -20 + f * 0.5)
                if f % 40 == 0 then crate.CFrame = CFrame.new(-60, 1, -60 + f * 0.1) end
            end)
        "#));
    }
    for frame in 1..=150 {
        step_alike(&runs, &format!("frame {frame}"), |_, _, _| {});
    }
    let ticks = runs.each_ref().map(|(engine, _)| engine.state.borrow().humanoids.control.as_ref().unwrap().borrow().walkers.full_ticks);
    assert_eq!(ticks[0], 0);
    assert!(ticks[1] > 9 * 4 * 120, "only {} walker ticks on the frame path", ticks[1]);
}

#[test]
fn walking_batch_lets_walkers_pass_within_each_others_sensor_reach() {
    // Rows 2.8 studs apart side by side: the sensors' reaches overlap, the bodies (2 studs wide once turned) stay clear of
    // them. With and without a rolling ball.
    for ball in [false, true] {
        let runs = [0, 1].map(|_| scene(RunContext::Server));
        for (i, (engine, lua)) in runs.iter().enumerate() {
            engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
            run(lua, engine, &format!(r#"{RIG}
                floor.Size = Vector3.new(1024, 1, 1024)
                local rigs = {{model}}
                for i = 1, 11 do
                    local copy = model:Clone()
                    copy:PivotTo(CFrame.new((i % 3) * 6, 3.05, math.floor(i / 3) * 2.8))
                    copy.Parent = workspace
                    table.insert(rigs, copy)
                end
                for _, rig in rigs do rig.Humanoid:Move(Vector3.xAxis) end
                if {ball} then
                    part(workspace, "Ball", Vector3.one * 2, Vector3.new(0, 1, 80), true).Shape = Enum.PartType.Ball
                    workspace.Ball.AssemblyLinearVelocity = Vector3.new(6, 0, 0)
                end
            "#));
        }
        for frame in 1..=120 {
            step_alike(&runs, &format!("ball {ball}, frame {frame}"), |_, _, _| {});
        }
        let ticks = runs.each_ref().map(|(engine, _)| engine.state.borrow().humanoids.control.as_ref().unwrap().borrow().walkers.full_ticks);
        assert_eq!(ticks[0], 0);
        assert!(ticks[1] > 10 * 4 * 100, "ball {ball}: only {} walker ticks on the frame path", ticks[1]);
    }
}

#[test]
fn walking_batch_crosses_tiled_floors_on_the_frame_path() {
    // 16-stud tiles, one a little lower and one turned about the vertical; walkers cross their seams at an angle.
    let runs = [0, 1].map(|_| scene(RunContext::Server));
    for (i, (engine, lua)) in runs.iter().enumerate() {
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
        run(lua, engine, &format!(r#"{RIG}
            floor.Size = Vector3.new(16, 1, 16)
            for x = -2, 8 do
                for z = -2, 4 do
                    if x ~= 0 or z ~= 0 then
                        local tile = floor:Clone()
                        tile.CFrame = CFrame.new(x * 16, if x == 3 and z == 1 then -0.6 else -0.5, z * 16)
                            * (if x == 5 and z == 0 then CFrame.Angles(0, math.rad(90), 0) else CFrame.identity)
                        tile.Parent = workspace
                    end
                end
            end
            local rigs = {{model}}
            for i = 1, 9 do
                local copy = model:Clone()
                copy:PivotTo(CFrame.new((i % 3) * 7, 3.05, math.floor(i / 3) * 7))
                copy.Parent = workspace
                table.insert(rigs, copy)
            end
            for _, rig in rigs do rig.Humanoid:Move(Vector3.new(1, 0, 0.3)) end
        "#));
    }
    for frame in 1..=240 {
        step_alike(&runs, &format!("frame {frame}"), |_, _, _| {});
        let states = runs.each_ref().map(|(engine, _)| engine.state.borrow());
        let a = states[0].humanoids.control.as_ref().unwrap().borrow();
        let c = states[1].humanoids.control.as_ref().unwrap().borrow();
        for (l, r) in a.rigs.iter().zip(&c.rigs) { assert_eq!((l.floor_part, l.floor), (r.floor_part, r.floor), "frame {frame}"); }
    }
    let ticks = runs.each_ref().map(|(engine, _)| engine.state.borrow().humanoids.control.as_ref().unwrap().borrow().walkers.full_ticks);
    assert_eq!(ticks[0], 0);
    assert!(ticks[1] > 10 * 4 * 150, "only {} walker ticks on the frame path", ticks[1]);
}

#[test]
fn walking_batch_keeps_coarse_movers_separate_and_publishes_before_queries() {
    let runs = [scene(RunContext::Server), scene(RunContext::Server)];
    for (i, (engine, lua)) in runs.iter().enumerate() {
        {
            let state = engine.state.borrow();
            let walkers = &mut state.humanoids.control.as_ref().unwrap().borrow_mut().walkers;
            walkers.enabled = i != 0;
            // (a walker that qualifies on its own takes the whole frame beside this mover, not only its last three ticks)
            walkers.mixed.each = false;
        }
        run(lua, engine, &format!(r#"{RIG}
            local other = part(workspace, "Other", Vector3.one * 2, Vector3.new(0, 100, -90), true)
            local velocity = Instance.new("LinearVelocity")
            velocity.Attachment0 = Instance.new("Attachment", other)
            velocity.MaxForce, velocity.VectorVelocity, velocity.Parent = math.huge, Vector3.zAxis, other
            h:Move(Vector3.xAxis)
            local last, old = root.CFrame, root.CFrame
            game:GetService("RunService").PreSimulation:Connect(function()
                assert(root.CFrame == last)
                old = root.CFrame
            end)
            post:Connect(function()
                last = root.CFrame
                assert(last.X >= old.X)
                local seen = workspace:GetPartBoundsInBox(last, Vector3.one)
                assert(table.find(seen, torso))
            end)
        "#));
    }
    for tick in 1..=90 {
        step_alike(&runs, &format!("frame {tick}"), |_, _, _| {});
        if tick == 90 { assert!(runs[1].0.state.borrow().humanoids.control.as_ref().unwrap().borrow().walkers.frames > 60); }
    }
}

#[test]
fn walking_batch_keeps_independent_rigs_beside_jumps_and_contacts() {
    let runs = [scene(RunContext::Server), scene(RunContext::Server)];
    for (i, (engine, lua)) in runs.iter().enumerate() {
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
        run(lua, engine, &format!(r#"{RIG}
            floor.Size = Vector3.new(512, 1, 512)
            for i = 1, 4 do
                local copy = model:Clone()
                copy:PivotTo(CFrame.new(8, 3.05, i * 6))
                copy.Parent = workspace
                copy.Humanoid:Move(Vector3.xAxis)
            end
            local f = 0
            post:Connect(function()
                f += 1
                if f == 25 then h.Jump = true end
                if f == 85 then
                    part(workspace, "Crate", Vector3.one * 2, Vector3.new(-20, 1, 0), true)
                    part(workspace, "Load", Vector3.one * 2, Vector3.new(-20, 3, 0), true)
                end
            end)
        "#));
    }
    let mut direct = 0;
    for frame in 1..=104 {
        step_alike(&runs, &format!("frame {frame}"), |left, right, i| {
            assert_eq!(left.bodies.meta[i].support, right.bodies.meta[i].support, "support at {frame}");
            assert_eq!(left.sleep.sleeping(i), right.sleep.sleeping(i));
        });
        let b = runs[1].0.state.borrow();
        let controls = b.humanoids.control.as_ref().unwrap().borrow();
        if frame == 84 {
            assert!(controls.walkers.full_ticks >= 4 * 4 * 55, "{} full ticks", controls.walkers.full_ticks);
            direct = controls.walkers.direct_ticks;
        }
        if frame == 104 { assert!(controls.walkers.direct_ticks > direct, "no independent solves beside contacts"); }
    }
}

#[test]
fn walking_batch_keeps_floor_and_contact_results_beside_loose_parts() {
    let runs = [scene(RunContext::Server), scene(RunContext::Server)];
    for (i, (engine, lua)) in runs.iter().enumerate() {
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
        run(lua, engine, &format!(r#"{RIG}
            floor.Size = Vector3.new(512, 1, 512)
            for i = 1, 7 do
                local copy = model:Clone()
                copy:PivotTo(CFrame.new(0, 3.05, i * 9))
                copy.Parent = workspace
                copy.Humanoid:Move(Vector3.xAxis)
            end
            h:Move(Vector3.xAxis)
            part(workspace, "Falling", Vector3.new(2, 2, 2), Vector3.new(6, 19, 0), true)
            part(workspace, "Tread", Vector3.new(7, 0.8, 5), Vector3.new(25, 0.4, 9), true)
            part(workspace, "Crate", Vector3.new(2, 3, 2), Vector3.new(25, 1.5, 18), true)
        "#));
    }
    let mut previous = 0;
    for frame in 1..=144 {
        step_alike(&runs, &format!("frame {frame}"), |left, right, i| {
            assert_eq!(left.bodies.meta[i].support, right.bodies.meta[i].support);
            assert_eq!(left.sleep.sleeping(i), right.sleep.sleeping(i));
        });
        let b = runs[1].0.state.borrow();
        let controls = b.humanoids.control.as_ref().unwrap().borrow();
        if frame == 40 { previous = controls.walkers.slices.count; }
        if frame == 75 { assert!(controls.walkers.slices.count >= previous + 5 * 3 * 30); }
    }
}

#[test]
fn walking_batch_delivers_both_rest_and_wake_before_selecting_riders() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!(r#"{RIG}
        h:Move(Vector3.xAxis)
        part(workspace, "Loose", Vector3.one, Vector3.new(0, 240, 40), true)
    "#));
    for _ in 0..24 { crate::scheduler::step(&lua, &engine, None).unwrap(); }
    let handle = engine.state.borrow().humanoids.control.clone().unwrap();
    let before = handle.borrow().walkers.slices.count;
    {
        let mut state = engine.state.borrow_mut();
        let scene = state.physics.as_mut().unwrap();
        assert_eq!(scene.bodies.awake.len(), 2);
        // Preserve the order that the source sees if both changes arrive before
        // it consumes the list. Neither body has been removed from awake yet.
        for id in scene.bodies.awake.clone() {
            scene.sleep.sleep_assembly(&mut scene.bodies, id);
            assert!(scene.sleep.wake(&mut scene.bodies, id, &mut scene.events));
        }
        scene.sleep_changed = true;
    }
    crate::scheduler::step(&lua, &engine, None).unwrap();
    let controls = handle.borrow();
    assert_eq!(controls.activity.awake.len(), 1);
    assert!(controls.walkers.slices.count > before);
}


#[test]
fn walking_batch_keeps_an_open_lane_when_two_walkers_meet() {
    let runs = [scene(RunContext::Server), scene(RunContext::Server)];
    for (i, (engine, lua)) in runs.iter().enumerate() {
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
        run(lua, engine, &format!(r#"{RIG}
            floor.Size = Vector3.new(512, 1, 512)
            for i = 0, 4 do
                local copy = model:Clone()
                copy:PivotTo(CFrame.new(6, 3.05, i * 6))
                copy.Parent = workspace
                if i == 0 then copy.Humanoid.WalkSpeed = 12 end
                copy.Humanoid:Move(Vector3.xAxis)
            end
            h:Move(Vector3.xAxis)
        "#));
    }
    let mut previous = 0;
    for frame in 1..=144 {
        step_alike(&runs, &format!("frame {frame}"), |left, right, i| assert_eq!(left.bodies.meta[i].support, right.bodies.meta[i].support));
        let b = runs[1].0.state.borrow();
        let controls = b.humanoids.control.as_ref().unwrap().borrow();
        if frame == 85 { previous = controls.walkers.slices.count; }
        if frame == 144 { assert!(controls.walkers.slices.count >= previous + 4 * 3 * 40, "only {} isolated ticks", controls.walkers.slices.count - previous); }
    }
}

#[test]
fn walking_batch_observes_script_writes_before_batching_later_ticks() {
    let runs = [scene(RunContext::Server), scene(RunContext::Server)];
    for (i, (engine, lua)) in runs.iter().enumerate() {
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
        run(lua, engine, &format!(r#"{RIG}
            floor.Size = Vector3.new(512, 1, 512)
            local roots = {{ root }}
            for i = 1, 5 do
                local copy = model:Clone()
                copy:PivotTo(CFrame.new(0, 3.05, i * 6))
                copy.Parent = workspace
                copy.Humanoid:Move(Vector3.xAxis)
                table.insert(roots, copy.PrimaryPart)
            end
            h:Move(Vector3.xAxis)
            local f = 0
            post:Connect(function()
                f += 1
                for index, p in roots do
                    if index % 2 == 0 then p.CFrame += Vector3.new(0.001, 0, 0)
                    else p.Velocity = Vector3.new(16, 0, 0) end
                end
                if f == 64 then roots[2].CFrame = root.CFrame + Vector3.xAxis * 0.75 end
            end)
        "#));
    }
    for frame in 1..=90 {
        step_alike(&runs, &format!("frame {frame}"), |left, right, i| assert_eq!(left.bodies.meta[i].support, right.bodies.meta[i].support));
        if frame == 60 {
            let b = runs[1].0.state.borrow();
            let controls = b.humanoids.control.as_ref().unwrap().borrow();
            assert!(controls.walkers.slices.count > 0);
        }
    }
}

#[test]
fn walking_batch_cannot_hide_a_free_body_behind_two_welded_rigs() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!(r#"{RIG}
        local partner
        for i = 1, 4 do
            local copy = model:Clone()
            copy:PivotTo(CFrame.new(0, 3.05, i * 6))
            copy.Parent = workspace
            copy.Humanoid:Move(Vector3.xAxis)
            if i == 1 then partner = copy.PrimaryPart end
        end
        local weld = Instance.new("WeldConstraint")
        weld.Part0, weld.Part1, weld.Parent = root, partner, root
        part(workspace, "Loose", Vector3.one, Vector3.new(-10, 50, 0), true)
        h:Move(Vector3.xAxis)
    "#));
    for _ in 0..24 { crate::scheduler::step(&lua, &engine, None).unwrap(); }
    let state = engine.state.borrow();
    let controls = state.humanoids.control.as_ref().unwrap().borrow();
    assert_eq!(controls.rigs.len(), state.physics.as_ref().unwrap().bodies.awake.len());
    assert_eq!(controls.walkers.slices.count, 0);
}

#[test]
fn walking_batch_exposes_only_finished_frames_between_ticks() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!(r#"{RIG}
        h:Move(Vector3.xAxis)
        part(workspace, "Crate", Vector3.one * 2, Vector3.new(-20, 1, 0), true)
    "#));
    for _ in 0..10 { crate::scheduler::step(&lua, &engine, None).unwrap(); }
    let cf = engine.reflection.name_id("CFrame").unwrap();
    let (root, before) = {
        let state = engine.state.borrow();
        let mut controls = state.humanoids.control.as_ref().unwrap().borrow_mut();
        let id = controls.rigs[0].drive.root;
        controls.walkers.reads = Some((id, cf, Vec::new()));
        (id, state.dom.part_frame(id, cf))
    };
    crate::scheduler::step(&lua, &engine, None).unwrap();
    let state = engine.state.borrow();
    let controls = state.humanoids.control.as_ref().unwrap().borrow();
    let samples = &controls.walkers.reads.as_ref().unwrap().2;
    assert!(samples.len() > 1);
    assert!(samples.iter().all(|&sample| sample == before));
    assert_ne!(state.dom.part_frame(root, cf), before);
}

#[test]
fn walking_batch_publishes_all_parts_on_every_client_frame() {
    use crate::world::frame;
    let runs = [scene(RunContext::Client), scene(RunContext::Client)];
    for (i, (engine, lua)) in runs.iter().enumerate() {
        engine.state.borrow().humanoids.control.as_ref().unwrap().borrow_mut().walkers.enabled = i != 0;
        run(lua, engine, &format!(r#"{RIG}
            floor.Size = Vector3.new(512, 1, 512)
            model:PivotTo(CFrame.new(0, 3.05, 0))
            for i = 1, 9 do
                local copy = model:Clone()
                copy:PivotTo(CFrame.new(i * 3, 3.05, i * 6))
                copy.Parent = workspace
                if i == 9 then copy.Humanoid.WalkSpeed = 12 end
                copy.Humanoid:Move(if i % 4 == 0 then -Vector3.xAxis else Vector3.xAxis)
            end
            h:Move(Vector3.xAxis)
            local f = 0
            game:GetService("RunService").PreSimulation:Connect(function()
                f += 1
                if f == 180 then
                    model.Head.Transparency = 0.3
                    root.AssemblyLinearVelocity = Vector3.new(7, 2, 0)
                elseif f == 185 then
                    model.Torso.Neck:Destroy()
                elseif f == 189 then
                    floor.Position -= Vector3.yAxis * 6
                end
            end)
        "#));
    }
    for tick in 1..=195 {
        for (engine, lua) in &runs { crate::scheduler::step(lua, engine, None).unwrap(); }
        let a = runs[0].0.state.borrow();
        let b = runs[1].0.state.borrow();
        let scene = b.physics.as_ref().unwrap();
        if tick == 156 { assert!(b.humanoids.control.as_ref().unwrap().borrow().walkers.frames > 120); }
        let name = |s| runs[0].0.reflection.name_id(s).unwrap();
        for &id in &scene.bodies.parts {
            let at = |state: &crate::State| frame::affine_of(state.dom.raw_get(id, name("CFrame"))).to_cols_array().map(f32::to_bits);
            assert_eq!(at(&a), at(&b), "CFrame at {tick}, part {id:?}");
            for key in ["Velocity", "RotVelocity", "AssemblyLinearVelocity", "AssemblyAngularVelocity"] {
                let v = |state: &crate::State| state.dom.raw_get(id, name(key)).and_then(frame::vector_of).map(|v| v.to_array().map(f32::to_bits));
                assert_eq!(v(&a), v(&b), "{key} at {tick}, part {id:?}");
            }
        }
    }
}

#[test]
fn humanoid_support_walking_jump_and_conveyor() {
    check(RunContext::Server, r#"
        assert(h.FloorMaterial == Enum.Material.Concrete and math.abs(root.Position.Y - 3) < 0.001, "standing")
        h.HipHeight = 1
        frames(30)
        assert(math.abs(root.Position.Y - 4) < 0.001, string.format("HipHeight %g gave root Y=%g, vy=%g, state=%s", h.HipHeight, root.Position.Y, root.AssemblyLinearVelocity.Y, h:GetState().Name))
        model["Right Leg"].Size = Vector3.new(1, 3, 1)
        frames(30)
        assert(math.abs(root.Position.Y - 5) < 0.001, "right leg changed clearance to " .. tostring(root.Position.Y))
        h:Move(Vector3.xAxis)
        frames(10)
        assert(math.abs(root.AssemblyLinearVelocity.X - 16) < 0.001, "walking")
        h:Move(Vector3.zero)
        frames(10)
        assert(math.abs(root.AssemblyLinearVelocity.X) < 0.001, "braking")
        floor.AssemblyLinearVelocity = Vector3.new(0, 0, 12)
        frames(12)
        assert(math.abs(root.AssemblyLinearVelocity.Z - 12) < 0.002, "conveyor")
        floor.AssemblyLinearVelocity = Vector3.zero
        frames(18)
        local states, peak, rest = {}, root.Position.Y, root.Position.Y
        h.StateChanged:Connect(function(_, new) table.insert(states, new.Name) end)
        h.Jump = true
        for _ = 1, 54 do frames(1) peak = math.max(peak, root.Position.Y) end
        assert(peak - rest > 7.1 and peak - rest < 7.5, tostring(peak-rest))
        assert(table.concat(states, ",") == "Jumping,Freefall,Landed,Running", table.concat(states, ","))
    "#);
}

#[test]
fn humanoid_ragdoll_and_death_expose_the_physical_collision_mask() {
    let case = r#"
        h.BreakJointsOnDeath = mode ~= "keep"
        h:SetStateEnabled(Enum.HumanoidStateType.GettingUp, false)
        local parts, changed = {}, {}
        for _, p in model:GetChildren() do
            if p:IsA("BasePart") then
                table.insert(parts, p)
                p:GetPropertyChangedSignal("CanCollide"):Connect(function() table.insert(changed, p) end)
            end
        end
        if mode == "request" then h:ChangeState(Enum.HumanoidStateType.Dead)
        elseif mode == "ragdoll" then h:ChangeState(Enum.HumanoidStateType.Ragdoll)
        else h.Health = 0 end
        assert(not root.CanCollide and not model["Left Leg"].CanCollide)
        frames(2)
        local broken = mode == "break" or mode == "request"
        assert(#changed == (if broken then 1 else 0) and changed[1] == (if broken then root else nil))
        for _, p in parts do assert(p.CanCollide == (p ~= root or broken), p.Name) end
        if mode == "keep" then
            local transitions = {}
            h.StateChanged:Connect(function(_, state)
                local material = if state == Enum.HumanoidStateType.Dead then Enum.Material.Air else Enum.Material.Concrete
                assert(h.FloorMaterial == material, state.Name .. " floor " .. h.FloorMaterial.Name)
                for _, p in parts do
                    local collide = p ~= root and (state == Enum.HumanoidStateType.Dead or p == torso or p == model.Head)
                    assert(p.CanCollide == collide, p.Name .. " in " .. state.Name)
                end
                table.insert(transitions, state.Name)
            end)
            h:ChangeState(Enum.HumanoidStateType.Running)
            frames(3)
            assert(table.concat(transitions, ",") == "Running,Dead", table.concat(transitions, ","))
        end
        for _, p in parts do p.CanCollide = false end
        assert(not model.Head.CanCollide)
        frames(2)
        for _, p in parts do assert(p.CanCollide == (broken and p.Name == "Head"), p.Name) end
        h:Destroy()
        for _, p in parts do p.CanCollide = false end
        frames(2)
        for _, p in parts do assert(not p.CanCollide, p.Name) end
    "#;
    for mode in ["break", "keep", "request", "ragdoll"] {
        check(RunContext::Server, &format!("local mode = '{mode}'\n{case}"));
    }
}

#[test]
fn humanoid_ragdoll_recovery_sets_the_named_limbs_before_getting_up() {
    check(RunContext::Server, r#"
        local arm, leg = model["Left Arm"], model["Right Leg"]
        local extra = part(model, "Prop", Vector3.one, Vector3.new(10,4,0), false)
        extra.Anchored = true
        h:SetStateEnabled(Enum.HumanoidStateType.GettingUp, false)
        torso.CanCollide, model.Head.CanCollide, arm.CanCollide = false, false, true
        frames(2)
        assert(not torso.CanCollide and not model.Head.CanCollide and arm.CanCollide)
        local entered, recovered = false, false
        h.StateChanged:Connect(function(_, new)
            if new == Enum.HumanoidStateType.Ragdoll then
                entered = torso.CanCollide and arm.CanCollide and leg.CanCollide and not model.Head.CanCollide
            elseif new == Enum.HumanoidStateType.GettingUp then
                recovered = torso.CanCollide and not arm.CanCollide and not leg.CanCollide and not model.Head.CanCollide
            end
        end)
        h:ChangeState(Enum.HumanoidStateType.Ragdoll)
        frames(2)
        assert(entered and not root.CanCollide and not extra.CanCollide)
        torso.CanCollide, leg.CanCollide = false, false
        h:ChangeState(Enum.HumanoidStateType.GettingUp)
        frames(2)
        assert(recovered and not root.CanCollide and not extra.CanCollide)
    "#);
}

#[test]
fn humanoid_seat_weld_and_release_follow_authority() {
    let case = r#"
        for _, name in {"Seat", "VehicleSeat"} do
            local seat = Instance.new(name)
            seat.Anchored, seat.Disabled = true, true
            seat.Size, seat.CFrame, seat.Parent = Vector3.new(3,1,3), CFrame.new(12,5,0), workspace
            seat:Sit(h)
            if game:GetService("RunService"):IsServer() then
                local weld = seat:FindFirstChild("SeatWeld")
                assert(weld and weld.ClassName == "Weld" and weld.Part0 == seat and weld.Part1 == root, "weld")
                assert(weld.C0.Y == 0.5 and weld.C1.Y == -1.5 and seat.Occupant == h and h.SeatPart == seat, "attachment")
                frames(3)
                assert(h:GetState() == Enum.HumanoidStateType.Seated and math.abs((seat.Position - root.Position).Magnitude - 2) < 0.01, "seated pose")
                h.Jump = true
                frames(1)
                assert(h.SeatPart == nil and seat.Occupant == nil and not seat:FindFirstChild("SeatWeld"), "release")
                frames(65)
            else
                assert(h.SeatPart == nil and seat.Occupant == nil and not seat:FindFirstChild("SeatWeld"), "client-local NPC")
            end
            seat:Destroy()
        end
    "#;
    check(RunContext::Server, case);
    check(RunContext::Client, case);
}

/// A Humanoid sits down on the seat it senses as its floor before anything of it gets there, by what its root and the seat say of CanTouch as
/// the seat becomes that floor (tools/parity/probes/loopback/studio_seat_touch_floor.luau).
#[test]
fn a_humanoid_sits_down_on_a_seat_it_is_about_to_land_on() {
    check(RunContext::Server, r#"
        local x = -56
        local function limbs(value)
            for _, limb in model:GetChildren() do
                if limb:IsA("BasePart") and limb ~= root then limb.CanTouch = value end
            end
        end
        local function lands(what, up, set, wanted, set_later, then_wanted)
            h.Sit = false
            root.CanTouch = true
            limbs(true)
            root.CFrame, root.AssemblyLinearVelocity = CFrame.new(x, 3, 20), Vector3.zero
            frames(20)
            assert(h:GetState() == Enum.HumanoidStateType.Running, `{what}: {h:GetState()} at first`)
            local seat = Instance.new("Seat")
            seat.Anchored, seat.Size, seat.Position = true, Vector3.new(4, 1, 4), Vector3.new(x, 0.5, -20)
            if set then set(seat) end
            seat.Parent = workspace
            root.CFrame, root.AssemblyLinearVelocity = CFrame.new(x, 4 + up, -20), Vector3.zero
            frames(2)
            local says = if h.SeatPart == seat then "at once" else nil
            frames(60)
            says = says or if h.SeatPart == seat then "later" else "no"
            assert(says == wanted, `{what}: {says}, not {wanted}`)
            if set_later then
                set_later(seat)
                frames(30)
                assert((h.SeatPart == seat) == then_wanted, `{what}, then: {h.SeatPart}`)
            end
            h.Sit = false
            seat:Destroy()
            x += 8
        end
        lands("one stud over it", 1, nil, "at once")
        lands("three studs over it", 3, nil, "later")
        lands("the root's CanTouch off", 1, function() root.CanTouch = false end, "later")
        lands("all but the root's CanTouch off", 1, function() limbs(false) end, "at once")
        lands("every part's CanTouch off", 1, function() root.CanTouch = false limbs(false) end, "no")
        lands("CanTouch goes on under it", 1, function(seat) seat.CanTouch = false limbs(false) end, "no", function(seat) seat.CanTouch = true end, false)
        lands("Disabled goes off under it", 1, function(seat) seat.Disabled = true end, "no", function(seat) seat.Disabled = false end, false)
    "#);
}

/// A seat is touched as any other part is: one that lets a loose block through hears nothing of a block flush with it.
#[test]
fn a_seat_is_touched_by_no_part_that_is_only_flush_with_it() {
    check(RunContext::Server, r#"
        workspace.Gravity = 0
        local x = 200
        for _, class in { "Part", "Seat", "VehicleSeat" } do
            for _, case in { { 0, 0 }, { 0.00005, 0 }, { -0.001, 1 } } do
                x += 8
                local gap, wanted = case[1], case[2]
                local other = Instance.new(class)
                other.Anchored, other.CanCollide, other.Size, other.Position = true, false, Vector3.new(1, 1, 20), Vector3.new(x + 1, 20, 0)
                other.Parent = workspace
                local block, began = Instance.new("Part"), 0
                block.Size, block.Position = Vector3.one, Vector3.new(x - gap, 20, 0)
                block.Touched:Connect(function(by) began += if by == other then 1 else 0 end)
                block.Parent = workspace
                block.AssemblyLinearVelocity = Vector3.new(0, 0, 2)
                frames(10)
                assert(began == wanted, `a block {gap} from a {class}: Touched {began} times`)
            end
        end
    "#);
}

/// Who sits down by touch: a Humanoid that begins to touch a seat, from any side and one it goes through too, not one that is on it
/// already, and not on a seat whose CanTouch is off or that it left less than three seconds ago, which binds `Sit()` never
/// (tools/parity/probes/loopback/studio_seat_touch.luau).
#[test]
fn a_humanoid_sits_down_on_a_seat_it_begins_to_touch() {
    check(RunContext::Server, r#"
        local x = 0
        local function seat(props)
            local it = Instance.new("Seat")
            it.Anchored, it.Size, it.Position = true, Vector3.new(4, 1, 4), Vector3.new(x, 0.5, 0)
            for key, value in props or {} do it[key] = value end
            it.Parent = workspace
            return it
        end
        local function place(offset)
            h.Sit = false
            frames(2)
            x += 8
            if x > 56 then x = -56 end
            root.CFrame, root.AssemblyLinearVelocity = CFrame.new(x + (offset or 0), 3, 0), Vector3.zero
            frames(20)
        end
        local function ends(what, it, wanted, wait)
            frames(wait or 10)
            local sits = it.Occupant == h and h.SeatPart == it
            assert(sits == wanted, `{what}: Occupant {it.Occupant}, SeatPart {h.SeatPart}`)
            it:Destroy()
        end
        place() ends("made around it", seat({ CanCollide = false, Position = root.Position }), true)
        place() ends("at its head", seat({ CanCollide = false, Size = Vector3.one, Position = root.Position + Vector3.new(0, 1.5, 0) }), true)
        place(-5)
        do
            local it = seat({ Size = Vector3.new(4, 6, 4), Position = Vector3.new(x, 3, 0) })
            h:Move(Vector3.xAxis)
            ends("walked against its side", it, true, 40)
            h:Move(Vector3.zero)
        end
        place() ends("CanTouch off", seat({ CanCollide = false, CanTouch = false, Position = root.Position }), false)
        place()
        do
            local it = seat({ CanCollide = false, Disabled = true, Position = root.Position })
            frames(10)
            it.Disabled = false
            ends("Disabled goes off", it, false, 30)
        end
        place()
        h:SetStateEnabled(Enum.HumanoidStateType.Seated, false)
        ends("Seated switched off", seat({ CanCollide = false, Position = root.Position }), false)
        h:SetStateEnabled(Enum.HumanoidStateType.Seated, true)
        place()
        do
            -- (nothing else is listened to: the character's own parts are watched from here on)
            local it = seat({ CanCollide = false, CanTouch = false, Position = Vector3.new(0, 60, 0) })
            frames(2)
            it.CanTouch = true
            frames(2)
            it.CFrame = root.CFrame
            ends("CanTouch on after it came", it, true)
        end
        place()
        local it = seat({ CanCollide = false, Position = root.Position })
        frames(10)
        assert(it.Occupant == h, "sat first")
        h.Sit = false
        frames(230)
        assert(it.Occupant == nil, "it stays on the seat it left and sits down again")
        local spot = root.CFrame
        local function again(away)
            -- (off the seat first: a write of the root moves the seat it is welded to as well)
            frames(2)
            root.CFrame = spot + Vector3.new(0, 0, 20)
            frames(away)
            root.CFrame, root.AssemblyLinearVelocity = spot, Vector3.zero
            frames(10)
            return it.Occupant == h
        end
        assert(again(10), "a new touch, long after")
        h.Sit = false
        assert(not again(60), "a new touch a second after")
        it:Sit(h)
        assert(it.Occupant == h, "Sit() a second after")
        h.Sit = false
        assert(again(200), "a new touch three seconds after")
        it:Destroy()
        -- a seat in the floor, level with it: the feet are on both
        place()
        h.Sit = false
        frames(200)
        local slabs = {}
        for _, side in { -8, 8 } do
            local slab = Instance.new("Part")
            slab.Anchored, slab.Size, slab.Position, slab.Parent = true, Vector3.new(12, 2, 12), Vector3.new(side, 19, 0), workspace
            table.insert(slabs, slab)
        end
        root.CFrame, root.AssemblyLinearVelocity = CFrame.new(-8, 23, 0), Vector3.zero
        frames(40)
        local level = seat({ Size = Vector3.new(4, 2, 12), Position = Vector3.new(0, 19, 0) })
        h:Move(Vector3.xAxis)
        frames(60)
        h:Move(Vector3.zero)
        assert(level.Occupant == h, "walked onto a seat level with the floor")
        h.Sit = false
        level:Destroy()
        for _, slab in slabs do slab:Destroy() end
        -- what the seat says as the touch begins counts: the script's turn after the step is too late
        local service = game:GetService("RunService")
        local function turn(what, before, after, wanted)
            frames(200)
            place()
            local it = seat({ CanCollide = false, Disabled = before, Position = Vector3.new(0, 60, 0) })
            frames(2)
            it.CFrame = root.CFrame
            local touched, seen = false, false
            local link = service.PostSimulation:Connect(function()
                if touched then return end
                touched = true
                seen = it.Occupant == h
                it.Disabled = after
            end)
            frames(20)
            link:Disconnect()
            assert(touched and seen == (not before) and (it.Occupant == h) == wanted, `{what}: {seen}, {it.Occupant}`)
            it:Destroy()
        end
        turn("Disabled goes off after the touch", true, false, false)
        turn("Disabled goes on after the touch", false, true, false)
    "#);
}

/// `Disabled` throws the rider off at once, all but its SeatPart, and nobody sits down by touch on a seat somebody left less than three
/// seconds ago. `Sit()` seats the next one right away, with a weld and an Occupant the first one's leaving doesn't touch
/// (tools/parity/probes/loopback/studio_seat_next_rider.luau).
#[test]
fn a_seat_that_threw_its_rider_off_has_one_rider_at_a_time() {
    check(RunContext::Server, r#"
        local service = game:GetService("RunService")
        local other = model:Clone()
        local h2, root2 = other.Humanoid, other.HumanoidRootPart
        other.Parent = workspace
        local it
        local function reads()
            local welds = 0
            for _, child in it:GetChildren() do if child:IsA("Weld") then welds += 1 end end
            local function of(who) return `{if who.SeatPart == it then "SeatPart" else "none"} {who.Sit}` end
            local rider = if it.Occupant == h then "first" elseif it.Occupant == h2 then "second" elseif it.Occupant then "?" else "nobody"
            return `{rider}, welds {welds}, first {of(h)}, second {of(h2)}`
        end
        local function comes() root2.CFrame, root2.AssemblyLinearVelocity = it.CFrame, Vector3.zero end
        -- the first one sits; `act` runs in `phase`, and what is there is read at once, after that frame's step, after the next two and later
        local x = -56
        local function case(what, phase, act, wanted)
            x += 8
            root.CFrame, root2.CFrame = CFrame.new(x, 3, 0), CFrame.new(x, 3, 30)
            it = Instance.new("Seat")
            it.Anchored, it.CanCollide, it.Size, it.CFrame, it.Parent = true, false, Vector3.one, root.CFrame, workspace
            frames(20)
            assert(reads() == "first, welds 1, first SeatPart true, second none false", `{what}, before: {reads()}`)
            local seen = {}
            local started = false
            local acting = service[phase]:Connect(function()
                if started then return end
                started = true
                act()
                table.insert(seen, reads())
            end)
            local reading = service.PostSimulation:Connect(function() if started and #seen < 4 then table.insert(seen, reads()) end end)
            frames(40)
            acting:Disconnect() reading:Disconnect()
            table.insert(seen, reads())
            assert(#seen == 5, `{what}: {#seen} readings`)
            for at, line in seen do
                local want = wanted[math.min(at, #wanted)]
                assert(line == want, `{what} in {phase}, reading {at}: {line}, not {want}`)
            end
            it:Destroy()
            h.Sit, h2.Sit = false, false
            frames(2)
        end
        local function toggle() it.Disabled = true it.Disabled = false end
        local thrown, nobody = "nobody, welds 0, first SeatPart false, second none false", "nobody, welds 0, first none false, second none false"
        local both, second = "second, welds 1, first SeatPart false, second SeatPart true", "second, welds 1, first none false, second SeatPart true"
        for _, phase in { "PreSimulation", "Heartbeat" } do
            -- (in Heartbeat that frame's step is over: the next reading is after the next one)
            local inside = phase == "PreSimulation"
            local empty, taken = if inside then { thrown, thrown, nobody } else { thrown, nobody }, if inside then { both, both, second } else { both, second }
            case("Disabled on and off", phase, toggle, empty)
            case("Disabled on and off, the second comes", phase, function() toggle() comes() end, empty)
            case("the second comes, Disabled on and off", phase, function() comes() toggle() end, empty)
            case("Disabled on and off, Sit(second)", phase, function() toggle() it:Sit(h2) end, taken)
            case("Disabled on, Sit(second)", phase, function() it.Disabled = true it:Sit(h2) end, taken)
            case("Disabled on and off, Sit(first)", phase, function() toggle() it:Sit(h) end, empty)
        end
        -- the pause is the seat's: it holds for one who never sat there
        local function later(what, leave, wait, wanted)
            root.CFrame, root2.CFrame = CFrame.new(0, 3, 0), CFrame.new(0, 3, 30)
            it = Instance.new("Seat")
            it.Anchored, it.CanCollide, it.Size, it.CFrame, it.Parent = true, false, Vector3.one, root.CFrame, workspace
            frames(20)
            assert(it.Occupant == h, what)
            leave()
            frames(2)
            root.CFrame = CFrame.new(0, 3, -30)
            frames(wait)
            comes()
            frames(20)
            assert((it.Occupant == h2) == wanted, `{what}, {wait} frames later: {reads()}`)
            it:Destroy()
            h2.Sit = false
            frames(2)
        end
        later("Disabled on and off", toggle, 160, false)
        later("Disabled on and off", toggle, 190, true)
        later("Sit off", function() h.Sit = false end, 160, false)
        later("Sit off", function() h.Sit = false end, 190, true)
    "#);
}

/// A seat that leaves the Workspace and comes back takes who touches it, and so does one that goes far off and back or turns CanTouch off
/// and on, also when the callback listened to its Touched for the first time just before, which alone seats nobody
/// (tools/parity/probes/loopback/studio_seat_touch_sides.luau and studio_seat_touch_again.luau).
#[test]
fn a_seat_that_comes_back_is_touched_anew_whoever_listens() {
    check(RunContext::Server, r#"
        local extra = Instance.new("Part")
        extra.Name, extra.Size, extra.Massless, extra.CanCollide = "Extra", Vector3.one, true, false
        local weld = Instance.new("Weld")
        weld.Part0, weld.Part1, weld.C0, weld.Parent = root, extra, CFrame.new(0, 0, -5), extra
        extra.Parent = model
        local function listen(it) it.Touched:Connect(function() end) end
        local function back(it) it.Parent = nil it.Parent = workspace end
        local function up(by) return function(it) local at = it.CFrame it.CFrame = at + Vector3.new(0, by, 0) it.CFrame = at end end
        local far, near = up(500), up(3)
        local function mute(it) it.CanTouch = false it.CanTouch = true end
        -- (14 cases, 8 apart on a floor 128 wide)
        local x = -64
        local function case(what, wanted, ...)
            h.Sit = false
            frames(2)
            x += 8
            root.CFrame, root.AssemblyLinearVelocity = CFrame.new(x, 3, 0), Vector3.zero
            frames(10)
            local it = Instance.new("Seat")
            it.Anchored, it.CanCollide, it.Disabled, it.Size, it.CFrame, it.Parent = true, false, true, Vector3.one * .5, extra.CFrame, workspace
            frames(10)
            it.Disabled = false
            for _, act in { ... } do act(it) end
            frames(10)
            assert((it.Occupant == h) == wanted, `{what}: {it.Occupant}`)
            h.Sit = false
            frames(2)
            it:Destroy()
        end
        case("switched on", false)
        case("a listener", false, listen)
        case("out and back", true, back)
        case("a listener, out and back", true, listen, back)
        case("out and back, a listener", true, back, listen)
        case("near and back", false, near)
        case("a listener, near and back", false, listen, near)
        case("far and back", true, far)
        case("a listener, far and back", true, listen, far)
        case("far and back, a listener", true, far, listen)
        case("CanTouch off and on", true, mute)
        case("a listener, CanTouch off and on", true, listen, mute)
        case("CanTouch off and on, a listener", true, mute, listen)
        extra.Touched:Connect(function() end)
        case("CanTouch off for a while, the part is listened to", true, function(it) it.CanTouch = false frames(10) it.CanTouch = true end)
    "#);
}

/// A server's own Humanoid sits down on a seat it falls through while EvaluateStateMachine is off: Occupant, SeatPart, Sit and the
/// weld are there, and its state follows once it is on again (tools/parity/probes/loopback/studio_seat_touch_sides.luau).
#[test]
fn a_humanoid_whose_state_machine_is_off_sits_down_by_touch() {
    check(RunContext::Server, r#"
        h.EvaluateStateMachine = false
        frames(5)
        local it = Instance.new("Seat")
        it.Anchored, it.CanCollide, it.Size, it.Position, it.Parent = true, false, Vector3.new(4, 1, 4), Vector3.new(0, 14, 0), workspace
        frames(5)
        root.CFrame, root.AssemblyLinearVelocity = CFrame.new(0, 24, 0), Vector3.zero
        frames(90)
        assert(it.Occupant == h and h.SeatPart == it and h.Sit and it:FindFirstChildOfClass("Weld"), `off: {it.Occupant} {h.SeatPart} {h.Sit}`)
        assert(h:GetState() == Enum.HumanoidStateType.FallingDown, h:GetState().Name)
        h.EvaluateStateMachine = true
        frames(10)
        assert(it.Occupant == h and h:GetState() == Enum.HumanoidStateType.Seated, `on: {it.Occupant} {h:GetState().Name}`)
    "#);
}

/// Many parts under one parent begin to touch seats at one step: the parent's children are searched for a Humanoid once at that step, and anew
/// at the next, when a part can have come to another parent and a Humanoid into it or out of it. The touches count in their order.
#[test]
fn a_parent_is_searched_for_a_humanoid_once_a_step() {
    use r_engine::world::physics::humanoid::seat::in_kinds::SEARCHES;
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!("{RIG}\nframes(75)\n{}", r#"
        shared.model, shared.h, shared.root = model, h, root
        local crowd = Instance.new("Folder", workspace)
        shared.crowd, shared.seats, shared.parts, shared.began = crowd, {}, {}, 0
        for index = 1, 12 do
            local seat = Instance.new(if index % 2 == 0 then "Seat" else "VehicleSeat")
            seat.Anchored, seat.CanCollide, seat.Size = true, false, Vector3.new(2, 1, 2)
            seat.Position, seat.Parent = Vector3.new(index * 10, 40, 60), workspace
            seat.Touched:Connect(function() shared.began += 1 end)
            shared.seats[index] = seat
            local loose = Instance.new("Part")
            loose.Name, loose.CanCollide, loose.Size = "Loose", false, Vector3.one
            loose.Position, loose.Parent = Vector3.new(index * 10, 60, 60), crowd
            shared.parts[index] = loose
        end
        -- parts first to last to their seats, or clear of them
        function shared.put(first, last, on)
            for index = first, last do
                local loose = shared.parts[index]
                loose.CFrame = CFrame.new(index * 10, if on then 40 else 60, 60)
                loose.AssemblyLinearVelocity = Vector3.zero
            end
        end
        function shared.sits(index)
            for other, seat in shared.seats do
                assert(seat.Occupant == (if other == index then h else nil), `seat {other}: {seat.Occupant}, not on seat {index}`)
            end
            assert(h.SeatPart == shared.seats[index], `on {h.SeatPart}, not on seat {index}`)
        end
        frames(5)
    "#));
    let step = |code: &str, searched: u32, began: u32, sits: &str| {
        SEARCHES.set(0);
        run(&lua, &engine, &format!("shared.began = 0 {code} game:GetService('RunService').PostSimulation:Wait() shared.sits({sits})"));
        assert_eq!(SEARCHES.get(), searched, "searches after {code}");
        run(&lua, &engine, &format!("assert(shared.began == {began}, `{{shared.began}} touches after {code}`)"));
    };
    step("shared.put(1, 8, true)", 1, 8, "nil");
    step("shared.put(1, 8, false)", 0, 0, "nil");
    step("shared.put(1, 4, true)", 1, 4, "nil");
    // (the very next steps, both with touches: the character without its Humanoid and with it again, and parts that come into it)
    step("shared.h.Parent = nil shared.parts[5].Parent = shared.model shared.put(5, 6, true)", 2, 2, "nil");
    // (the first of its two sits it down, and what that changed isn't known: both parents are searched after it)
    step("shared.h.Parent = shared.model shared.parts[7].Parent = shared.model shared.parts[8].Parent = shared.model shared.put(7, 9, true)", 3, 3, "7");
}

/// The seats whose touches are watched follow what moves: with a folder, into a WorldModel in the Workspace and out of it, and gone
/// ones. A move that brings none is not looked at again.
#[test]
fn only_the_seats_that_move_are_looked_at() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, RIG);
    run(&lua, &engine, r#"
        function shared.frames(n) for _ = 1, n do game:GetService("RunService").PostSimulation:Wait() end end
        shared.Holder = Instance.new("Folder")
        for index = 1, 3 do
            local seat = Instance.new(if index == 2 then "VehicleSeat" else "Seat")
            seat.Anchored, seat.Position, seat.Parent = true, Vector3.new(200 + index * 10, 0, 0), shared.Holder
        end
        shared.World = Instance.new("WorldModel")
        shared.World.Parent = workspace
        shared.Bare = Instance.new("Folder")
        Instance.new("Part").Parent = shared.Bare
        shared.frames(2)
    "#);
    let look = |code: &str, queued: usize, watched: usize| {
        run(&lua, &engine, code);
        let count = |engine: &Engine| {
            let state = engine.state.borrow();
            let events = &state.physics.as_ref().unwrap().events;
            (events.seats_moved.len(), events.seats.len())
        };
        assert_eq!(count(&engine).0, queued, "queued after {code}");
        run(&lua, &engine, "shared.frames(1)");
        assert_eq!(count(&engine), (0, watched), "watched after {code}");
    };
    look("shared.Holder.Parent = workspace", 3, 3);
    look("shared.Bare.Parent = workspace", 0, 3);
    look("shared.Holder.Parent = shared.Bare", 0, 3);
    look("shared.Holder.Parent = shared.World", 3, 0);
    look("shared.Holder.Parent = workspace", 3, 3);
    look("shared.Holder:FindFirstChildOfClass('VehicleSeat').Parent = nil", 1, 2);
    look("shared.Bare.Parent = nil", 0, 2);
    look("shared.Holder:Destroy()", 2, 0);
}

/// A Humanoid sits on the seat's top, whatever the seat's height: R6 by its assembly's root part, R15 by its left hip and thigh
/// (tools/parity/probes/loopback/studio_seat_weld.luau).
#[test]
fn a_humanoid_sits_as_high_as_its_seat_and_its_body_say() {
    check(RunContext::Server, r#"
        local up = CFrame.new(0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -1, 0)
        local function sits(what, height, low, turn)
            local seat = Instance.new("Seat")
            seat.Anchored, seat.Size, seat.CFrame, seat.Parent = true, Vector3.new(3, height, 3), CFrame.new(12, 5, 0), workspace
            seat:Sit(h)
            local weld = seat:FindFirstChild("SeatWeld")
            assert(weld, what .. ": no weld")
            assert(math.abs(weld.C0.Y - height / 2) < 1e-4 and math.abs(weld.C1.Y + low) < 1e-4, `{what}: {weld.C0.Y} {weld.C1.Y}`)
            assert(weld.C0.Rotation == up and weld.C1.Rotation == (turn or up), what .. ": the weld's axes")
            frames(2)
            assert(math.abs(root.Position.Y - seat.Position.Y - height / 2 - low) < 0.01, `{what}: the root at {root.Position.Y}`)
            seat:Destroy()
            frames(2)
        end
        local function limb(name, size, marks, priority)
            local part = Instance.new("Part")
            part.Name, part.Size, part.CanCollide, part.Massless, part.CFrame = name, size, false, not priority, root.CFrame
            part.RootPriority = priority or 0
            for mark, position in marks do
                local attachment = Instance.new("Attachment")
                attachment.Name, attachment.Position, attachment.Parent = mark, position, part
            end
            local weld = Instance.new("Weld")
            weld.Part0, weld.Part1, weld.Parent = root, part, part
            part.Parent = root.Parent
            return part
        end
        h.RigType, h.RequiresNeck, h.AutomaticScalingEnabled = Enum.HumanoidRigType.R6, false, false
        root.RootPriority = 100
        for _, height in { 0.4, 1, 5 } do sits("R6 on " .. height, height, root.Size.Y / 2 + 0.5) end
        local long = limb("Long Leg", Vector3.new(1, 5, 1), {}, 101)
        assert(root.AssemblyRootPart == long)
        sits("R6 with a long leg as its assembly's root", 1, 3)
        long:Destroy()
        h.RigType = Enum.HumanoidRigType.R15
        sits("R15 without its hip and thigh", 2, 0)
        limb("LowerTorso", Vector3.new(2, 0.4, 1), { RootRigAttachment = Vector3.new(0, -0.2, 0), LeftHipRigAttachment = Vector3.new(-0.5, -0.25, 0) })
        limb("LeftUpperLeg", Vector3.new(1, 1.4, 0.8), { LeftHipRigAttachment = Vector3.new(0, 0.5, 0.05) })
        local attachment = Instance.new("Attachment")
        attachment.Name, attachment.Position, attachment.Parent = "RootRigAttachment", Vector3.new(0, -0.9, 0), root
        sits("R15", 2, 1.3)
        attachment.Position = Vector3.new(0, math.huge, 0)
        sits("R15 with an attachment at infinity", 2, 0, CFrame.identity)
    "#);
}

/// Which bodies stand with nothing of theirs that collides: tools/parity/probes/studio_humanoid_standing.luau, as Studio recorded it.
#[test]
fn humanoid_stands_by_its_floor_search_and_not_by_what_collides() {
    for context in [RunContext::Client, RunContext::Server] {
        let (engine, lua) = scene(context);
        run(&lua, &engine, r#"
            local V = Vector3.new
            local bodies = {}
            -- a root (and, for an R6, its legs) that don't collide, its centre `from` over a slab
            local function body(rig, rootY, hip, from, stands)
                local at = V(#bodies * 40, 0, 0)
                local slab = Instance.new("Part")
                slab.Anchored, slab.Size, slab.Position, slab.Parent = true, V(36, 2, 36), at - V(0, 1, 0), workspace
                local model = Instance.new("Model")
                local root = Instance.new("Part")
                root.Name, root.Size, root.Position, root.CanCollide, root.Parent = "HumanoidRootPart", V(2, rootY, 1), at + V(0, from, 0), false, model
                for _, side in if rig == "R6" then { "Left", "Right" } else {} do
                    local leg, joint = Instance.new("Part"), Instance.new("Motor6D")
                    leg.Name, leg.Size, leg.Position, leg.CanCollide, leg.Parent = side .. " Leg", V(1, 2, 1), root.Position - V(0, 2, 0), false, model
                    joint.Part0, joint.Part1, joint.C0, joint.Parent = root, leg, CFrame.new(0, -2, 0), root
                end
                local h = Instance.new("Humanoid")
                h.RigType, h.RequiresNeck, h.HipHeight = Enum.HumanoidRigType[rig], false, hip
                h.Parent, model.PrimaryPart, model.Parent = model, root, workspace
                table.insert(bodies, { name = `{rig}, root {rootY}, HipHeight {hip}, from {from}`, h = h, root = root, at = at, stands = stands })
            end
            body("R6", 2, 0, 5, 3)
            body("R15", 2, 2, 5, 3)
            body("R15", 2, 0.1, 5, 1.1)
            -- the floor of a standing body lies more than 0.8 of half its root under the root's centre
            body("R15", 2, -0.01, 0.99, 0.99)
            body("R15", 2, -0.1, 0.9, 0.9)
            body("R15", 2, -0.1, 1.1, 0.9)
            body("R15", 2, -0.19, 0.81, 0.81)
            body("R15", 4, -0.39, 1.61, 1.61)
            body("R15", 1, -0.09, 0.41, 0.41)
            body("R15", 2, -0.21, 0.79)
            body("R15", 4, -0.41, 1.59)
            body("R15", 1, -0.11, 0.39)
            -- A root alone can keep exact contact even while turning. A displacement in either direction loses it.
            body("R15", 2, 0, 1, 1)
            body("R15", 4, 0, 2, 2)
            body("R15", 2, 0, 1.00002)
            body("R15", 2, 0, 0.99998)
            body("R15", 2, 0, 5)
            body("R15", 2, -1, 5)
            local post = game:GetService("RunService").PostSimulation
            for _ = 1, 60 do post:Wait() end
            local function look(b, state)
                local y = b.root.Position.Y - b.at.Y
                if b.stands then
                    assert(math.abs(y - b.stands) < 0.001 and b.h:GetState() == Enum.HumanoidStateType.Running and b.h.FloorMaterial == Enum.Material.Plastic,
                        `{b.name} {state}: {y} {b.h:GetState().Name} {b.h.FloorMaterial.Name}`)
                else
                    assert(y < -10 and b.h.FloorMaterial == Enum.Material.Air, `{b.name} {state}: {y} {b.h.FloorMaterial.Name}`)
                end
            end
            for _, b in bodies do
                look(b, "at rest")
                if b.stands then b.h:Move(V(1, 0, 0)) end
            end
            for _ = 1, 45 do post:Wait() end
            for _, b in bodies do
                if not b.stands then continue end
                look(b, "walking")
                assert(b.root.Position.X - b.at.X > 8, `{b.name} walked {b.root.Position.X - b.at.X}`)
            end
        "#);
    }
}

/// The body of a game that moves a player's own R15 Humanoid over a root with no RootRigAttachment: its scale values give the
/// Humanoid a HipHeight of minus half the root, so nothing holds it up, whatever HipHeight it had. With automatic scaling off it
/// keeps its own (studio_humanoid_standing).
#[test]
fn humanoid_with_scale_values_falls_over_a_root_without_its_attachment() {
    check(RunContext::Server, r#"
        for _, scales in { true, false } do
            local model2 = Instance.new("Model")
            local root2 = part(model2, "HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(if scales then 20 else 40, 5, 0), false)
            local h2 = Instance.new("Humanoid")
            h2.RigType, h2.RequiresNeck, h2.HipHeight, h2.AutomaticScalingEnabled = Enum.HumanoidRigType.R15, false, 2, scales
            local scale = Instance.new("NumberValue")
            scale.Name, scale.Value, scale.Parent = "BodyHeightScale", 1, h2
            h2.Parent, model2.PrimaryPart, model2.Parent = model2, root2, workspace
            frames(60)
            assert(h2.HipHeight == if scales then -1 else 2, tostring(h2.HipHeight))
            assert(if scales then root2.Position.Y < -10 else math.abs(root2.Position.Y - 3) < 0.001, tostring(root2.Position.Y))
        end
    "#);
}

/// A falling limb crosses 32 studs, where float32 spacing changes. Its last applied joint frames still place it
/// during the resize, even when the motor belongs to the parent or the new attachment is waiting for a step.
#[test]
fn humanoid_resize_uses_the_moving_rigs_last_pose() {
    for context in [RunContext::Client, RunContext::Server] {
        let (engine, lua) = scene(context);
        run(&lua, &engine, r#"
            local post = game:GetService("RunService").PostSimulation
            for _, attached in {false, true} do
                local model = Instance.new("Model")
                local function part(name, y)
                    local p = Instance.new("Part")
                    p.Name, p.Size, p.CanCollide = name, Vector3.one, false
                    p.Position, p.Parent = Vector3.new(0, y, 0), model
                    return p
                end
                local root = part("HumanoidRootPart", 33.25)
                root.RootPriority = 127
                local lower = part("LowerTorso", 32)
                local a, b = Instance.new("Attachment"), Instance.new("Attachment")
                a.Name, b.Name = "RootRigAttachment", "RootRigAttachment"
                a.Position, b.Position = Vector3.new(0, -0.85, 0), Vector3.new(0, 0.27, 0)
                a.Parent, b.Parent = root, lower
                local offset = a.CFrame * b.CFrame:Inverse()
                if attached then
                    local joint = Instance.new("AnimationConstraint")
                    joint.Name, joint.IsKinematic = "Root", true
                    joint.Attachment0, joint.Attachment1, joint.Parent = a, b, lower
                else
                    local joint = Instance.new("Motor6D")
                    joint.Name, joint.C0, joint.C1 = "Root", a.CFrame, b.CFrame
                    joint.Part0, joint.Part1, joint.Parent = root, lower, root
                end
                local h = Instance.new("Humanoid")
                h.RigType, h.RequiresNeck, h.EvaluateStateMachine = Enum.HumanoidRigType.R15, false, false
                h.Parent, model.PrimaryPart, model.Parent = model, root, workspace
                local scale = Instance.new("NumberValue")
                scale.Name, scale.Value, scale.Parent = "BodyHeightScale", 1, h
                root.AssemblyLinearVelocity = Vector3.new(0, -20, 0)
                for _ = 1, 8 do post:Wait() if root.Position.Y < 33 then break end end
                local before = root.CFrame
                scale.Value = 1.5
                local expected = (before * offset).Position.Y
                assert(before.Y < 33 and root.CFrame == before)
                assert(lower.Position.Y == expected, string.format("at resize %.9g, expected %.9g", lower.Position.Y, expected))
                scale.Value = 1.25
                assert(lower.Position.Y == expected, "a second resize must leave the pending attachment for the step")
                if attached then
                    post:Wait()
                    assert(math.abs(lower.Position.Y - (root.CFrame * (a.CFrame * b.CFrame:Inverse())).Y) < 1e-5)
                end
                model:Destroy()
            end
        "#);
    }
}

/// A rig with scales is resized inside the write that brings it into the Workspace: offsets written before it are gone, those written
/// after it stay (Studio 0.751: tools/parity/probes/rig_entry_offsets.luau).
#[test]
fn humanoid_joint_offsets_written_after_a_rig_is_placed_stay() {
    for context in [RunContext::Client, RunContext::Server] {
        let (engine, lua) = scene(context);
        run(&lua, &engine, r#"
            local post = game:GetService("RunService").PostSimulation
            local function rig(at)
                local model, h = Instance.new("Model"), Instance.new("Humanoid")
                local function part(name, holder, joint)
                    local p = Instance.new("Part")
                    p.Name, p.Size, p.Position, p.Anchored, p.Parent = name, Vector3.new(2, 2, 1), Vector3.new(at, 50, 0), holder == nil, model
                    if not holder then return p end
                    local a0, a1, m = Instance.new("Attachment"), Instance.new("Attachment"), Instance.new("Motor6D")
                    a0.Name, a0.Position, a0.Parent = joint .. "RigAttachment", Vector3.new(0, 1, 0), holder
                    a1.Name, a1.Position, a1.Parent = joint .. "RigAttachment", Vector3.new(0, -1, 0), p
                    m.Name, m.Part0, m.Part1, m.C0, m.C1, m.Parent = joint, holder, p, a0.CFrame, a1.CFrame, p
                    return p
                end
                local root = part("HumanoidRootPart")
                local lower = part("LowerTorso", root, "Root")
                part("UpperTorso", lower, "Waist")
                local scale = Instance.new("NumberValue")
                scale.Name, scale.Value, scale.Parent = "BodyHeightScale", 1.5, h
                h.RigType, h.RequiresNeck, h.Parent, model.PrimaryPart = Enum.HumanoidRigType.R15, false, model, root
                return model, h, model.UpperTorso.Waist
            end
            local mark = CFrame.new(0, 0, 3)
            -- (out of a WorldModel, which is in the Workspace but a world of its own, before the first step)
            local world, shown = Instance.new("WorldModel"), rig(0)
            world.Parent = workspace
            shown.Parent = world
            assert(shown.HumanoidRootPart.Size.Y == 2, "in a WorldModel")
            shown.Parent = workspace
            assert(shown.HumanoidRootPart.Size.Y == 3, "out of a WorldModel")
            shown = rig(0)
            shown.Parent = Instance.new("WorldModel")
            shown.Parent.Parent = workspace
            post:Wait()
            assert(shown.HumanoidRootPart.Size.Y == 2, "with its WorldModel")
            for at, whole in { true, false } do
                local model, h, waist = rig(at * 20)
                if not whole then h.Parent = nil model.Parent = workspace end
                waist.C0 = mark
                if whole then model.Parent = workspace else h.Parent = model end
                assert(waist.C0.Z == 0, "written before: " .. tostring(waist.C0))
                assert(model.HumanoidRootPart.Size.Y == 3, "resized in the write")
                waist.C0, waist.C1 = mark, mark
                for _ = 1, 4 do post:Wait() end
                assert(waist.C0 == mark and waist.C1 == mark, "written after: " .. tostring(waist.C0))
                local folder = Instance.new("Folder")
                folder.Parent = workspace
                model.Parent = folder
                assert(waist.C0 == mark, "moved within the Workspace")
                model.Parent = nil
                model.Parent = workspace
                assert(waist.C0.Z == 0, "back in the Workspace")
            end
            -- (what main sized a step later: a rig whose root is loose. Nothing sizes it, or a part of it, a second time)
            local loose, _, waist = rig(60)
            loose.HumanoidRootPart.Anchored = false
            loose.Parent = workspace
            assert(loose.UpperTorso.Size.Y == 3, "a loose rig is resized in the write")
            waist.C0, loose.UpperTorso.Size = mark, Vector3.new(2, 7, 1)
            for _ = 1, 4 do post:Wait() end
            assert(waist.C0 == mark and loose.UpperTorso.Size.Y == 7, "resized a second time")
            -- (a scale of 1 alone sets the joints, an IntValue of its name does not)
            for class, z in { NumberValue = 0, IntValue = 3 } do
                local model, h, waist = rig(80)
                h.BodyHeightScale:Destroy()
                local width = Instance.new(class)
                width.Name, width.Value, width.Parent = "BodyWidthScale", 1, h
                waist.C0 = mark
                model.Parent = workspace
                assert(waist.C0.Z == z and model.UpperTorso.Size.Y == 2, class)
            end
        "#);
    }
}

/// Each rig a write brings is resized on its own, one with a Folder by a foot's name as one without a foot.
#[test]
fn humanoid_rigs_that_come_together_are_each_sized() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, r#"
        for _, first in { "Broken", "Whole" } do
            local folder = Instance.new("Folder")
            for _, name in { first, if first == "Whole" then "Broken" else "Whole" } do
                local model, h, root = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("Part")
                for scale, value in { BodyHeightScale = 1.5, BodyWidthScale = 2 } do
                    local x = Instance.new("NumberValue")
                    x.Name, x.Value, x.Parent = scale, value, h
                end
                root.Name, root.Size, root.Anchored, root.Parent = "HumanoidRootPart", Vector3.new(2, 2, 1), true, model
                local foot = Instance.new(if name == "Broken" then "Folder" else "Part")
                foot.Name, foot.Parent = "RightFoot", model
                h.RigType, h.Parent, model.Name, model.Parent = Enum.HumanoidRigType.R15, model, name, folder
            end
            folder.Parent = workspace
            for _, model in folder:GetChildren() do
                assert(model.HumanoidRootPart.Size == Vector3.new(4, 3, 1), `{first} first, {model.Name}: {model.HumanoidRootPart.Size}`)
            end
        end
    "#);
}

/// At a resize of a live rig the root's RootRigAttachment keeps its X and Z, and any other attachment of the root goes back to its saved
/// place times the scales on every axis (Studio 0.751, client and server: rig_root_attachments.luau).
#[test]
fn humanoid_attachments_of_the_root_go_back_but_for_its_rig_attachment() {
    for context in [RunContext::Client, RunContext::Server] {
        let (engine, lua) = scene(context);
        run(&lua, &engine, r#"
            local rig, own = game:GetService("Players"):CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15), Instance.new("Attachment")
            local root, h = rig.HumanoidRootPart, rig.Humanoid
            local pivot = root.RootRigAttachment
            pivot.Position, own.Position, own.Parent = Vector3.new(0.5, 0.25, -0.75), Vector3.new(0.5, 0.25, -0.75), root
            local function look(when, a, b)
                assert((pivot.Position - a).Magnitude < 1e-5, `{when}, RootRigAttachment: {pivot.Position}`)
                assert((own.Position - b).Magnitude < 1e-5, `{when}, another: {own.Position}`)
            end
            rig.Parent = workspace
            look("placed", Vector3.new(0.5, -1, -0.75), Vector3.new(0.5, 0.25, -0.75))
            h.BodyHeightScale.Value = 1.5
            look("height 1.5", Vector3.new(0.5, -1.5, -0.75), Vector3.new(0.5, 0.375, -0.75))
            h.BodyWidthScale.Value = 0.5
            look("width 0.5", Vector3.new(0.5, -1.5, -0.75), Vector3.new(0.25, 0.375, -0.75))
            pivot.Position, own.Position = Vector3.one, Vector3.one
            h.BodyHeightScale.Value = 1
            look("moved, height 1", Vector3.new(1, -1, 1), Vector3.new(0.25, 0.25, -0.75))
        "#);
    }
}

/// The engine's resize of a rig that comes in, and a call of the engine's no script pays for, charge nothing: a handler that runs inside
/// (SignalBehavior Immediate) is charged as anywhere else, and what held the charges off holds them again after it.
#[test]
fn humanoid_handlers_inside_an_uncharged_call_are_charged() {
    let (engine, lua) = scene(RunContext::Server);
    engine.state.borrow_mut().sched.signal_mode = crate::scheduler::in_base::SignalMode::Immediate;
    let muted = engine.state.borrow().sched.muted.clone();
    let seen = muted.clone();
    let shared: crate::luau::Table = engine.lua.borrow().shared.clone().unwrap().read("shared").unwrap();
    shared.put("Muted", lua.create_scalar(c"", move |_, _| Ok(seen.get())).unwrap()).unwrap();
    let held = crate::scheduler::in_base::Muted::raise(&muted);
    run(&lua, &engine, r#"
        local model, h, root, scale = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("Part"), Instance.new("NumberValue")
        root.Name, root.Size, root.Anchored, root.Parent = "HumanoidRootPart", Vector3.new(2, 2, 1), true, model
        scale.Name, scale.Value, scale.Parent = "BodyHeightScale", 1.5, h
        h.RigType, h.Parent = Enum.HumanoidRigType.R15, model
        local inside, after = {}, {}
        root:GetPropertyChangedSignal("Size"):Connect(function() table.insert(inside, shared.Muted()) end)
        assert(shared.Muted() == 1, "held")
        model.Parent = workspace
        table.insert(after, shared.Muted())
        scale.Value = 2
        table.insert(after, shared.Muted())
        assert(#inside == 2 and inside[1] == 0 and inside[2] == 0, `in the handlers: {table.concat(inside, " ")}`)
        assert(after[1] == 1 and after[2] == 1, `after them: {table.concat(after, " ")}`)
    "#);
    drop(held);
    assert_eq!(muted.get(), 0);
}

/// A handler of a resize (SignalBehavior Immediate) that puts a scale in and takes it out again has the body sized inside each of those
/// writes, and all of it ends there: nothing is left for the steps after it.
#[test]
fn humanoid_a_resize_whose_handler_asks_for_more_ends() {
    let (engine, lua) = scene(RunContext::Server);
    engine.state.borrow_mut().sched.signal_mode = crate::scheduler::in_base::SignalMode::Immediate;
    run(&lua, &engine, r#"
        local post = game:GetService("RunService").PostSimulation
        local model, h, root = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("Part")
        root.Name, root.Size, root.Anchored, root.Parent = "HumanoidRootPart", Vector3.new(2, 2, 1), true, model
        local function scale(value, parent)
            local x = Instance.new("NumberValue")
            x.Name, x.Value, x.Parent = "BodyHeightScale", value, parent
            return x
        end
        local width = scale(1, h)
        width.Name = "BodyWidthScale"
        local first = scale(1.5, h)
        h.RigType, h.Parent, model.Parent = Enum.HumanoidRigType.R15, model, workspace
        assert(root.Size.Y == 3, "sized as it came")
        local ran, busy = 0, false
        root:GetPropertyChangedSignal("Size"):Connect(function()
            if busy or ran >= 2000 then return end
            ran, busy = ran + 1, true
            scale(1.5, h):Destroy()
            busy = false
        end)
        first:Destroy()
        local once = ran
        assert(once >= 1 and once <= 3, `{once} resizes in the Destroy`)
        assert(root.Size.Y == 2, `{root.Size}`)
        for _ = 1, 3 do post:Wait() end
        assert(ran == once, `{ran - once} resizes after it`)
    "#);
}

/// Debris destroys a scale value while no script is charged: the handlers of the resize inside it (SignalBehavior Immediate) are charged
/// for what they do all the same.
#[test]
fn humanoid_handlers_of_a_scale_that_debris_takes_are_charged() {
    let (engine, lua) = scene(RunContext::Server);
    engine.state.borrow_mut().sched.signal_mode = crate::scheduler::in_base::SignalMode::Immediate;
    let muted = engine.state.borrow().sched.muted.clone();
    let seen = muted.clone();
    let shared: crate::luau::Table = engine.lua.borrow().shared.clone().unwrap().read("shared").unwrap();
    shared.put("Muted", lua.create_scalar(c"", move |_, _| Ok(seen.get())).unwrap()).unwrap();
    run(&lua, &engine, r#"
        local model, h, root, scale = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("Part"), Instance.new("NumberValue")
        root.Name, root.Size, root.Anchored, root.Parent = "HumanoidRootPart", Vector3.new(2, 2, 1), true, model
        scale.Name, scale.Value, scale.Parent = "BodyHeightScale", 1.5, h
        h.RigType, h.Parent, model.Parent = Enum.HumanoidRigType.R15, model, workspace
        local inside = {}
        root:GetPropertyChangedSignal("Size"):Connect(function() table.insert(inside, shared.Muted()) end)
        game:GetService("Debris"):AddItem(scale, 0)
        task.wait(0.2)
        assert(root.Size.Y == 2, `{root.Size}`)
        assert(#inside == 1 and inside[1] == 0, `in the handler: {table.concat(inside, " ")}`)
    "#);
    assert_eq!(muted.get(), 0);
}

/// Each Humanoid of a model sizes it, in their order: it ends with the later one's scales (Studio 0.751, client and server:
/// rig_two_humanoids.luau).
#[test]
fn humanoid_two_in_a_model_size_it_in_their_order() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, r#"
        for _, heights in { { 1.5, 2 }, { 2, 1.5 } } do
            local model, root = Instance.new("Model"), Instance.new("Part")
            root.Name, root.Size, root.Anchored, root.Parent = "HumanoidRootPart", Vector3.new(2, 2, 1), true, model
            for _, height in heights do
                local h, x = Instance.new("Humanoid"), Instance.new("NumberValue")
                x.Name, x.Value, x.Parent = "BodyHeightScale", height, h
                h.RigType, h.Parent = Enum.HumanoidRigType.R15, model
            end
            model.Parent = workspace
            assert(root.Size.Y == 2 * heights[2], `{heights[1]}, then {heights[2]}: {root.Size}`)
        end
    "#);
}

/// Of many Humanoids in one model the last eight size it, and the last one's scales stay.
#[test]
fn humanoid_many_in_a_model_size_it_eight_times_at_most() {
    let (engine, lua) = scene(RunContext::Server);
    engine.state.borrow_mut().sched.signal_mode = crate::scheduler::in_base::SignalMode::Immediate;
    run(&lua, &engine, r#"
        for _, many in { 8, 40 } do
            local folder, roots, changes = Instance.new("Folder"), {}, {}
            for at = 1, 2 do
                local model, root = Instance.new("Model"), Instance.new("Part")
                root.Name, root.Size, root.Anchored, root.Parent = "HumanoidRootPart", Vector3.new(2, 2, 1), true, model
                for i = 1, many do
                    local h, x = Instance.new("Humanoid"), Instance.new("NumberValue")
                    x.Name, x.Value, x.Parent = "BodyHeightScale", 1 + i / 100, h
                    h.RigType, h.Parent = Enum.HumanoidRigType.R15, model
                end
                changes[at], roots[at], model.Parent = 0, root, folder
                root:GetPropertyChangedSignal("Size"):Connect(function() changes[at] += 1 end)
            end
            folder.Parent = workspace
            for at, root in roots do
                assert(changes[at] == 8, `{many} Humanoids: {changes[at]} sizes`)
                assert(math.abs(root.Size.Y - 2 * (1 + many / 100)) < 1e-5, `{many} Humanoids: {root.Size}`)
            end
        end
    "#);
}

/// A joint whose rig attachment came to a place that is no number has the identity there, as a script's write of such an offset leaves it
/// (Studio 0.751, client and server: rig_two_humanoids.luau).
#[test]
fn humanoid_a_joint_at_an_attachment_that_is_nowhere_has_the_identity() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, r#"
        for _, name in { "BodyHeightScale", "BodyWidthScale" } do
            for _, bad in { 0 / 0, math.huge } do
                local rig = game:GetService("Players"):CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
                local upper, lower = rig.UpperTorso, rig.LowerTorso
                local waist = Instance.new("Motor6D")
                if upper:FindFirstChild("Waist") then upper.Waist:Destroy() end
                waist.Name, waist.Part0, waist.Part1, waist.Parent = "Waist", lower, upper, upper
                rig.Parent = workspace
                local saved = lower.WaistRigAttachment:FindFirstChild("OriginalPosition") or Instance.new("Vector3Value")
                saved.Name, saved.Value, saved.Parent = "OriginalPosition", Vector3.new(0, bad, 0), lower.WaistRigAttachment
                rig.Humanoid[name].Value = 2
                for _, at in { waist.C0, waist.C1 } do
                    for _, x in { at:GetComponents() } do assert(x - x == 0, `{name}, {bad}: {at}`) end
                end
                assert(waist.C0 == CFrame.identity and waist.C1.Y < 0, `{name}, {bad}: {waist.C0}, {waist.C1}`)
                rig:Destroy()
            end
        end
    "#);
}

/// A rig's scales written while it comes in resize nothing (loopback/rig_resize_handlers.luau). A handler of another rig that one of its
/// own handlers brings in is taken to do as much.
#[test]
fn humanoid_a_rig_coming_in_stays_so_while_it_brings_another() {
    let (engine, lua) = scene(RunContext::Server);
    engine.state.borrow_mut().sched.signal_mode = crate::scheduler::in_base::SignalMode::Immediate;
    run(&lua, &engine, r#"
        local function rig()
            local model, h, scale = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("NumberValue")
            scale.Name, scale.Value, scale.Parent = "BodyHeightScale", 1.5, h
            for _, name in { "HumanoidRootPart", "LowerTorso", "UpperTorso" } do
                local part = Instance.new("Part")
                part.Name, part.Size, part.Anchored, part.Parent = name, Vector3.new(2, 2, 1), true, model
            end
            h.RigType, h.Parent = Enum.HumanoidRigType.R15, model
            return model, scale
        end
        local first, height = rig()
        local second = rig()
        local ran = 0
        first.LowerTorso:GetPropertyChangedSignal("Size"):Once(function() second.Parent = workspace end)
        second.LowerTorso:GetPropertyChangedSignal("Size"):Once(function() ran += 1; height.Value = 3 end)
        first.Parent = workspace
        assert(ran == 1 and height.Value == 3, "the second rig's handler ran inside the first one's entry")
        for _, model in { first, second } do
            for _, name in { "HumanoidRootPart", "LowerTorso", "UpperTorso" } do
                assert(model[name].Size == Vector3.new(2, 3, 1), `{name}: {model[name].Size}`)
            end
        end
        height.Value = 2
        assert(first.LowerTorso.Size == Vector3.new(2, 4, 1), "resized again once it is in")
    "#);
}

/// Many rigs that one Parent write brings in are sized one after the other inside it, and a tween of a scale sizes its body as it goes.
#[test]
fn humanoid_many_rigs_and_a_tweened_scale() {
    for context in [RunContext::Client, RunContext::Server] {
        let (engine, lua) = scene(context);
        run(&lua, &engine, r#"
            local folder, torsos, last = Instance.new("Folder"), {}, nil
            for _ = 1, 100 do
                local model, h, scale = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("NumberValue")
                scale.Name, scale.Value, scale.Parent = "BodyHeightScale", 1.5, h
                for _, name in { "HumanoidRootPart", "LowerTorso", "UpperTorso" } do
                    local part = Instance.new("Part")
                    part.Name, part.Size, part.Anchored, part.Parent = name, Vector3.new(2, 2, 1), true, model
                end
                h.RigType, h.Parent, model.Parent = Enum.HumanoidRigType.R15, model, folder
                table.insert(torsos, model.LowerTorso)
                last = scale
            end
            folder.Parent = workspace
            for i, torso in torsos do assert(torso.Size == Vector3.new(2, 3, 1), `{i}: {torso.Size}`) end
            local tween = game:GetService("TweenService"):Create(last, TweenInfo.new(0.2, Enum.EasingStyle.Linear), { Value = 2 })
            tween:Play()
            repeat
                game:GetService("RunService").Heartbeat:Wait()
                local height = torsos[100].Size.Y
                assert(math.abs(height - 2 * last.Value) < 1e-5, `{height} at {last.Value}`)
            until tween.PlaybackState == Enum.PlaybackState.Completed
            assert(torsos[100].Size == Vector3.new(2, 4, 1) and torsos[99].Size == Vector3.new(2, 3, 1), "the tweened rig alone")
        "#);
        // (SignalBehavior Immediate: a Size handler runs inside the tween's own write, and may make, play and cancel tweens there)
        engine.state.borrow_mut().sched.signal_mode = crate::scheduler::in_base::SignalMode::Immediate;
        run(&lua, &engine, r#"
            local service = game:GetService("TweenService")
            local rig = workspace:FindFirstChildOfClass("Folder"):GetChildren()[100]
            local torso, scale, ran = rig.LowerTorso, rig.Humanoid.BodyHeightScale, 0
            torso:GetPropertyChangedSignal("Size"):Connect(function()
                ran += 1
                local tween = service:Create(torso, TweenInfo.new(0.05), { Transparency = ran % 2 })
                tween:Play()
                if ran % 3 == 0 then tween:Cancel() end
            end)
            local tween = service:Create(scale, TweenInfo.new(0.2, Enum.EasingStyle.Linear), { Value = 3 })
            tween:Play()
            tween.Completed:Wait()
            assert(ran > 3 and torso.Size == Vector3.new(2, 6, 1) and torso.Transparency > 0, `{ran} {torso.Size} {torso.Transparency}`)
        "#);
    }
}

/// However many values of one scale's name a Humanoid holds, the first to leave is the only one that resizes its body: the body keeps the
/// size of the ones that were left then (the end of live_body_scale_values.luau, with more of them), also as Debris takes them out.
#[test]
fn humanoid_many_values_of_one_scale_name() {
    for context in [RunContext::Client, RunContext::Server] {
        let (engine, lua) = scene(context);
        run(&lua, &engine, r#"
            for _, case in { { "ClearAllChildren", 20000, 2 }, { "Debris", 900, 3 } } do
                local model, h, head = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("Part")
                head.Name, head.Size, head.Anchored, head.Parent = "Head", Vector3.one, true, model
                for i = 1, case[2] do
                    local x = Instance.new("NumberValue")
                    x.Name, x.Value, x.Parent = "HeadScale", if i == 1 then 2 else 3, h
                end
                h.RigType, h.Parent, model.Parent = Enum.HumanoidRigType.R15, model, workspace
                assert(head.Size == Vector3.one * 2, tostring(head.Size))
                if case[1] == "Debris" then
                    for _, x in h:GetChildren() do game:GetService("Debris"):AddItem(x, 0) end
                    task.wait(0.2)
                else
                    h:ClearAllChildren()
                end
                assert(#h:GetChildren() == 0, `{#h:GetChildren()} left`)
                assert(head.Size == Vector3.one * case[3], `{case[1]}: {head.Size}`)
            end
        "#);
    }
}

/// A description's rig is sized from its originals as it comes into the Workspace, in the step that made it as in a later one: a size a
/// script gave it is gone on every axis, a scale it wrote counts (Studio 0.751, client and server: rig_entry_offsets.luau).
#[test]
fn humanoid_description_rigs_are_sized_as_they_come() {
    for context in [RunContext::Client, RunContext::Server] {
        let (engine, lua) = scene(context);
        run(&lua, &engine, r#"
            for steps = 0, 1 do
                for _, k in { 1, 1.5 } do
                    local rig = game:GetService("Players"):CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
                    rig.HumanoidRootPart.Size = Vector3.new(3, 5, 3)
                    if k ~= 1 then rig.Humanoid.BodyHeightScale.Value = k end
                    for _ = 1, steps do game:GetService("RunService").PostSimulation:Wait() end
                    rig.Parent = workspace
                    assert(math.abs(rig.HumanoidRootPart.Size.Y - 2 * k) < 1e-5, `{steps} steps, height {k}: {rig.HumanoidRootPart.Size}`)
                    assert(math.abs(rig.Humanoid.HipHeight - 2.19242311 * k) < 1e-5, `{steps} steps, height {k}: {rig.Humanoid.HipHeight}`)
                    rig:Destroy()
                end
                for _, set in { "root", "torso", "type", "both" } do
                    local rig = game:GetService("Players"):CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
                    local root, torso, own = rig.HumanoidRootPart, rig.UpperTorso, Instance.new("Attachment")
                    own.Position, own.Parent = Vector3.new(0.5, 1, 0.25), root
                    if set == "root" or set == "both" then root.Size = Vector3.new(3, 3, 3) end
                    if set == "torso" or set == "both" then torso.Size = Vector3.new(3, 3, 3) end
                    if set == "type" or set == "both" then rig.Humanoid.BodyTypeScale.Value = 1 end
                    for _ = 1, steps do game:GetService("RunService").PostSimulation:Wait() end
                    rig.Parent = workspace
                    local wants = if set == "type" or set == "both" then Vector3.new(1.811, 1.927, 1.013) else Vector3.new(1.943, 1.698, 1.004)
                    assert(root.Size == Vector3.new(2, 2, 1), `{steps} steps, {set}: the root {root.Size}`)
                    assert((torso.Size - wants).Magnitude < 1e-3, `{steps} steps, {set}: the torso {torso.Size}`)
                    -- (its attachments stay where its joints meet it, and a script's own on the root where that put it)
                    local waist, whole = torso.WaistRigAttachment, torso.OriginalSize.Value
                    assert((waist.Position - waist.OriginalPosition.Value * torso.Size / whole).Magnitude < 1e-4, `{steps} steps, {set}: the waist {waist.Position}`)
                    assert(own.Position == Vector3.new(0.5, 1, 0.25), `{steps} steps, {set}: an attachment of the root {own.Position}`)
                    rig:Destroy()
                end
            end
        "#);
    }
}

/// A rig put together inside the Workspace is sized once, by what is there as its Humanoid comes in: the root's height and HipHeight
/// with the root alone, nothing without one. The parts that come after it keep their sizes and joints (rig_entry_offsets.luau).
#[test]
fn humanoid_parts_that_come_after_their_humanoid_keep_their_sizes() {
    for context in [RunContext::Client, RunContext::Server] {
        let (engine, lua) = scene(context);
        run(&lua, &engine, r#"
            for _, anchored in { true, false } do
                for _, first in { true, false } do
                    local model, h, scale, pivot = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("NumberValue"), Instance.new("Attachment")
                    local function part(name, size)
                        local p = Instance.new("Part")
                        p.Name, p.Size, p.Position, p.CanCollide = name, size, Vector3.new(0, 300, 0), false
                        return p
                    end
                    local root, lower, joint = part("HumanoidRootPart", Vector3.new(2, 2, 1)), part("LowerTorso", Vector3.new(2, 0.5, 1)), Instance.new("Motor6D")
                    root.Anchored = anchored
                    pivot.Name, pivot.Position, pivot.Parent = "RootRigAttachment", Vector3.new(0, -0.5, 0), root
                    pivot:Clone().Parent = lower
                    joint.Name, joint.Part0, joint.Part1, joint.C0, joint.Parent = "Root", root, lower, CFrame.new(0, 0, 3), lower
                    scale.Name, scale.Value, scale.Parent = "BodyHeightScale", 1.5, h
                    h.RigType, h.RequiresNeck, h.HipHeight, model.Parent = Enum.HumanoidRigType.R15, false, 2, workspace
                    if first then root.Parent = model end
                    h.Parent = model
                    local function look(when)
                        assert(root.Size.Y == (if first then 3 else 2) and h.HipHeight == (if first then -1 else 2), `{when}: root {root.Size.Y}, hip {h.HipHeight}`)
                        assert(lower.Size.Y == 0.5 and joint.C0.Z == 3, `{when}: lower torso {lower.Size.Y}, joint {joint.C0}`)
                    end
                    look("at the Humanoid")
                    root.Parent, lower.Parent = model, model
                    look("whole")
                    for _ = 1, 4 do game:GetService("RunService").PostSimulation:Wait() end
                    look("later")
                    model:Destroy()
                end
            end
        "#);
    }
}

/// Where a body's scales end (Studio 0.751: tools/parity/probes/live_body_scale_ends.luau, whose numbers these are for a Model's R15; an
/// R6, scaling off and a value put back in are taken to do the same).
#[test]
fn humanoid_scales_at_their_ends() {
    for context in [RunContext::Client, RunContext::Server] {
        let (engine, lua) = scene(context);
        run(&lua, &engine, r#"
            local function part(name, size, parent)
                local p = Instance.new("Part")
                p.Name, p.Size, p.Anchored, p.Parent = name, size, true, parent
                return p
            end
            local function person(parent, value)
                local h, v = Instance.new("Humanoid"), Instance.new("NumberValue")
                v.Name, v.Value, v.Parent, h.RigType, h.RequiresNeck, h.Parent = "BodyHeightScale", value, h, Enum.HumanoidRigType.R15, false, parent
                return h, v
            end
            local function near(a, b, what) assert(math.abs(a - b) < 1e-4, `{what}: {a}, not {b}`) end
            -- a Humanoid sizes the parts beside it in a Model alone, a Tool and the Workspace among them
            for class, sized in { Model = true, Tool = true, Folder = false, Accessory = false, Part = false, Configuration = false } do
                local holder = Instance.new(class)
                local root = part("HumanoidRootPart", Vector3.new(2, 1, 1), holder)
                person(holder, 2)
                holder.Parent = workspace
                assert(root.Size.Y == if sized then 2 else 1, `{class}: {root.Size}`)
                assert((root:FindFirstChild("OriginalSize") ~= nil) == sized, class)
                holder:Destroy()
            end
            local beside = part("Beside", Vector3.one, workspace)
            local h = person(workspace, 2)
            assert(beside.Size.Y == 2, "in the Workspace itself")
            h:Destroy()
            beside:Destroy()
            -- the root's pivot: half the root down, or 0.025 studs, and still for less than 0.0032
            local model = Instance.new("Model")
            local root, lower = part("HumanoidRootPart", Vector3.new(2, 2, 1), model), part("LowerTorso", Vector3.new(2, 0.5, 1), model)
            local function attach(name, y, parent)
                local a = Instance.new("Attachment")
                a.Name, a.Position, a.Parent = name, Vector3.new(0, y, 0), parent
                return a
            end
            local pivot = attach("RootRigAttachment", -0.5, root)
            attach("RootRigAttachment", 0.25, lower)
            attach("LeftHipRigAttachment", -0.25, lower)
            attach("RightHipRigAttachment", -0.25, lower)
            local joint = Instance.new("Motor6D")
            joint.Name, joint.Part0, joint.Part1, joint.Parent, model.PrimaryPart = "Root", root, lower, lower, root
            local h, height = person(model, 1)
            model.Parent = workspace
            for _, case in { { 0.01, -0.02 }, { 0.02, -0.015 }, { 0.0251, -0.015 }, { 0.0499, -0.02495 }, { 1, -0.5 }, { 1.0063, -0.5 }, { 1.0064, -0.5032 } } do
                height.Value = case[1]
                near(pivot.Position.Y, case[2], `height {case[1]}`)
                near(joint.C0.Position.Y, case[2], `the joint at height {case[1]}`)
            end
            -- a scale no float32 holds writes no Size, and the joints are the identity
            height.Value = 1
            for _, value in { math.huge, 1e300 } do
                height.Value = value
                assert(root.Size == Vector3.new(2, 2, 1) and lower.Size == Vector3.new(2, 0.5, 1), `{value}: {root.Size}`)
                assert(pivot.Position.Y == math.huge and joint.C0 == CFrame.identity, `{value}: {pivot.Position} {joint.C0}`)
                height.Value = 1
                near(pivot.Position.Y, -0.5, "back")
                near(joint.C0.Position.Y, -0.5, "the joint back")
            end
            -- a lower value than 0.01 is that, with its own Changed after that one's, and stays in a Humanoid that was never in the Workspace
            local told = {}
            height.Changed:Connect(function(value) table.insert(told, value) end)
            height.Value = 0.007
            near(height.Value, 0.01, "a held value")
            near(root.Size.Y, 0.02, "its size")
            model.Parent = nil
            height.Value = 0.006
            near(height.Value, 0.01, "a held value out of the Workspace")
            task.wait()
            near(told[1], 0.01, "the first Changed")
            near(told[2], 0.007, "the second")
            table.clear(told)
            height.Value = 0
            task.wait()
            near(told[1], 0.01, "the first Changed of a whole number")
            assert(told[2] == 0, "the second of it")
            height.Parent = nil
            height.Value = 0.005
            near(height.Value, 0.005, "a value of its own")
            height.Parent = h
            near(height.Value, 0.01, "one that comes back")
            h.RigType = Enum.HumanoidRigType.R6
            height.Value = 0.004
            near(height.Value, 0.004, "an R6's")
            model.Parent = workspace
            near(height.Value, 0.01, "an R6's as it comes in")
            height.Value = 0 / 0
            assert(height.Value ~= height.Value, "NaN stays")
            model:Destroy()
            -- Returning to the Workspace starts ScaleTo over from a held scale. Staying there keeps the original.
            for _, outside in { false, true } do
                local body = Instance.new("Model")
                part("HumanoidRootPart", Vector3.one, body)
                local _, scale = person(body, 0.7)
                body.Parent = workspace
                if outside then body.Parent = nil end
                body:ScaleTo(0.01)
                near(scale.Value, 0.01, "the held scale")
                body.Parent = workspace
                body:ScaleTo(1)
                near(scale.Value, if outside then 1 else 0.7, "the scale at 1")
                body:Destroy()
            end
            -- a body that comes in with an accessory: with no scale value nothing is sized (and a client joins nothing), with one the Handle is too
            for _, value in { false, 2 } do
                local model = Instance.new("Model")
                local head = part("Head", Vector3.one, model)
                part("HumanoidRootPart", Vector3.new(2, 2, 1), model)
                local hat = Instance.new("Accessory")
                local handle = part("Handle", Vector3.one, hat)
                attach("HatAttachment", 0.5, head)
                attach("HatAttachment", -0.5, handle)
                hat.Parent = model
                local h, height = person(model, 1)
                height.Name = "HeadScale"
                if value then height.Value = value else height:Destroy() end
                model.Parent = workspace
                assert((handle:FindFirstChildWhichIsA("RigidConstraint") ~= nil) == (value ~= false or game:GetService("RunService"):IsServer()), "joined")
                assert((handle:FindFirstChild("OriginalSize") ~= nil) == (value ~= false), `{value}: the Handle's original`)
                assert((head:FindFirstChild("OriginalSize") ~= nil) == (value ~= false), `{value}: the head's original`)
                assert(handle.Size == Vector3.one * (value or 1), `{value}: {handle.Size}`)
                -- a scale past every size moves its attachment, and writes no size
                if value then
                    height.Value = math.huge
                    assert(handle.Size == Vector3.one * 2 and handle.HatAttachment.Position.Y == -math.huge, `{handle.Size} {handle.HatAttachment.Position}`)
                end
                model:Destroy()
            end
            -- a socket's friction goes with its limb's mass, whatever it was, beside an AnimationConstraint alone
            local rig = game:GetService("Players"):CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
            local torso = rig.UpperTorso
            local waist = torso.WaistBallSocket
            local usual = waist.MaxFrictionTorque
            waist.MaxFrictionTorque, rig.HumanoidRootPart.Anchored = 100, true
            rig.Parent = workspace
            near(waist.MaxFrictionTorque, usual, "as it comes")
            rig.Humanoid.BodyHeightScale.Value = 2
            assert(math.abs(waist.MaxFrictionTorque - 2 * usual) < 1e-3, `at height 2: {waist.MaxFrictionTorque}`)
            rig.Humanoid.BodyHeightScale.Value = 0.1
            local hand, foot = rig.RightHand, rig.RightFoot
            assert(string.format("%.3f", hand.RightWristBallSocket.MaxFrictionTorque) == "1.673")
            assert(string.format("%.3f", foot.RightAnkleBallSocket.MaxFrictionTorque) == "2.611")
            for _, limb in {hand, foot} do
                local box = limb.Size + Vector3.one * 0.001
                near(limb.Mass, box.X * box.Y * box.Z * 0.7, limb.Name)
            end
            torso.Waist:Destroy()
            waist.MaxFrictionTorque = 100
            local motor = Instance.new("Motor6D")
            motor.Name, motor.Part0, motor.Part1, motor.Parent = "Waist", rig.LowerTorso, torso, torso
            rig.Humanoid.BodyHeightScale.Value = 1
            assert(waist.MaxFrictionTorque == 100, "beside a Motor6D")
        "#);
    }
}

/// Each scale value sizes the body from its originals, with physics on or off, and the accessories with it (Studio 0.751:
/// tools/parity/probes/live_body_scales.luau, whose numbers these are).
#[test]
fn humanoid_scale_values_size_a_live_body() {
    for (physics, context) in [(true, RunContext::Client), (false, RunContext::Client), (false, RunContext::Server)] {
        let engine = Engine::new(Options { physics, mode: "play".into(), run_context: context, local_player: false, ..Options::default() }).unwrap();
        let lua = crate::luau::Lua::new().expect("VM");
        lua::start(&lua, &engine).unwrap();
        run(&lua, &engine, r#"
            local model, h = Instance.new("Model"), Instance.new("Humanoid")
            local function part(name, size, parent)
                local p = Instance.new("Part")
                p.Name, p.Size, p.Anchored, p.Parent = name, size, name ~= "Handle", parent
                return p
            end
            local function attach(name, at, parent)
                local a = Instance.new("Attachment")
                a.Name, a.Position, a.Parent = name, at, parent
                return a
            end
            local function near(a, b, what) assert((a - b).Magnitude < 1e-3, `{what}: {a}, not {b}`) end
            local root, torso, head = part("HumanoidRootPart", Vector3.new(2, 2, 1), model), part("UpperTorso", Vector3.new(2, 1.5, 1), model), part("Head", Vector3.one * 1.25, model)
            local loose, inner = part("Loose", Vector3.one, model), part("Inner", Vector3.one, torso)
            local outer = attach("Outer", Vector3.one, torso)
            local nested, deep = attach("Nested", Vector3.new(0.5, 0.5, 0), outer), attach("Deep", Vector3.one, inner)
            local hat = Instance.new("Accessory")
            local handle = part("Handle", Vector3.one, hat)
            local mine = attach("BodyBackAttachment", Vector3.new(0.25, -0.5, 0.25), handle)
            attach("BodyBackAttachment", Vector3.zero, torso)
            hat.Parent = model
            h.RigType, h.RequiresNeck, h.Parent, model.PrimaryPart = Enum.HumanoidRigType.R15, false, model, root
            local function scale(name, value)
                local v = h:FindFirstChild(name) or Instance.new("NumberValue")
                v.Name, v.Value, v.Parent = name, value, h
                return v
            end
            local height = scale("BodyHeightScale", 1)
            height.Value = 2
            near(torso.Size, Vector3.new(2, 1.5, 1), "never in the Workspace")
            local world, other = Instance.new("WorldModel"), Instance.new("Model")
            local body, person, value = part("UpperTorso", Vector3.new(2, 1.5, 1), other), Instance.new("Humanoid"), Instance.new("NumberValue")
            value.Name, value.Value, value.Parent, person.RigType, person.Parent = "BodyHeightScale", 1, person, Enum.HumanoidRigType.R15, other
            world.Parent, other.Parent = workspace, world
            value.Value = 2
            near(body.Size, Vector3.new(2, 1.5, 1), "in a WorldModel")
            other.Parent = workspace
            near(body.Size, Vector3.new(2, 3, 1), "out of the WorldModel")
            world:Destroy()
            other:Destroy()
            height.Value = 1
            model.Parent = workspace
            height.Value = 1.5
            near(torso.Size, Vector3.new(2, 2.25, 1), "height")
            near(loose.Size, Vector3.new(1, 1.5, 1), "a part of no kind")
            near(inner.Size, Vector3.one, "a part in a limb")
            near(deep.Position, Vector3.new(1, 1.5, 1), "its attachment")
            near(nested.Position, Vector3.new(0.5, 0.75, 0), "an attachment in an attachment")
            near(handle.Size, Vector3.new(1, 1.5, 1), "an accessory")
            near(mine.Position, Vector3.new(0.25, -0.75, 0.25), "an accessory's attachment")
            local width = scale("BodyWidthScale", 2)
            near(torso.Size, Vector3.new(4, 2.25, 1), "width")
            near(handle.Size, Vector3.new(2, 1.5, 1), "an accessory again")
            near(mine.Position, Vector3.new(0.5, -0.75, 0.25), "its attachment again")
            -- (one that keeps no original is taken as scaled by the scales it meets, or as it is beside a BodyProportionScale)
            local late = attach("Late", Vector3.new(1, 1.5, 1), torso)
            height.Value = 1
            near(late.Position, Vector3.new(1, 1.5, 1), "an attachment made at height 1.5, then height 1")
            local proportion = scale("BodyProportionScale", 0)
            local whole = attach("Whole", Vector3.new(0, 0.5, 0), torso)
            height.Value = 1.5
            near(whole.Position, Vector3.new(0, 0.75, 0), "made at height 1")
            local other = attach("Other", Vector3.new(0, 0.5, 0), torso)
            height.Value = 3
            near(other.Position, Vector3.new(0, 1.5, 0), "made at height 1.5, beside a BodyProportionScale")
            proportion:Destroy()
            height.Value = 1.5
            scale("HeadScale", 2)
            near(head.Size, Vector3.one * 2.5, "head")
            scale("BodyTypeScale", 1)
            near(torso.Size, Vector3.new(4.132, 2.945, 1.14), "type")
            near(head.Size, Vector3.one * 2.355, "the head's type")
            h.BodyTypeScale:Destroy()
            torso.Size = Vector3.one * 3
            width.Value = 0
            near(torso.Size, Vector3.new(0.02, 2.25, 1), "the least width")
            width:Destroy()
            near(torso.Size, Vector3.new(2, 2.25, 1), "no width")
            model.Parent = nil
            height.Value = 1
            near(torso.Size, Vector3.new(2, 1.5, 1), "after it was in the Workspace")
            h.AutomaticScalingEnabled = false
            height.Value = 2
            near(torso.Size, Vector3.new(2, 1.5, 1), "scaling off")
            h.AutomaticScalingEnabled = true
            near(torso.Size, Vector3.new(2, 3, 1), "scaling on")
            -- Model:ScaleTo takes the scale values along and leaves the originals (studio_scale_to_members), so its sizes hold as
            -- the body is sized again
            scale("BodyWidthScale", 1)
            scale("BodyDepthScale", 1)
            model.Parent = nil
            model:ScaleTo(2)
            near(torso.Size, Vector3.new(4, 6, 2), "scaled")
            model.Parent = workspace
            near(torso.Size, Vector3.new(4, 6, 2), "scaled and placed")
            near(head.Size, Vector3.one * 5, "its head")
            near(handle.Size, Vector3.new(2, 4, 2), "its accessory")
            model:ScaleTo(1)
            height.Value = 1
            near(torso.Size, Vector3.new(2, 1.5, 1), "scaled back")
        "#);
    }
}

/// A Handle's OriginalSize is made once, beside anything else of that name, and the Handle sized from it at each write of a scale.
#[test]
fn humanoid_a_handle_keeps_one_original_size() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, r#"
        local model, h, root, scale = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("Part"), Instance.new("NumberValue")
        root.Name, root.Size, root.Anchored, root.Parent = "HumanoidRootPart", Vector3.new(2, 2, 1), true, model
        local head = root:Clone()
        head.Name, head.Parent = "Head", model
        h.RigType, h.Parent = Enum.HumanoidRigType.R15, model
        scale.Name, scale.Parent = "HeadScale", h
        scale.Value = 1
        local handles = {}
        for i = 1, 2 do
            local hat, handle, other = Instance.new("Accessory"), Instance.new("Part"), Instance.new("Folder")
            handle.Name, handle.Size, handle.Parent, hat.Parent = "Handle", Vector3.new(i, 1, 1), hat, model
            other.Name, other.Parent = "OriginalSize", handle
            handles[i] = handle
        end
        model.Parent = workspace
        -- (a HeadWeld's Handle goes by the Head's scale: accessory_joints_brought.luau)
        for _, size in { 2, 3, 0.5 } do
            scale.Value = size
            for i, handle in handles do
                assert(handle.Size == Vector3.new(i, 1, 1) * size, `{i} at {size}: {handle.Size}`)
                local kept = 0
                for _, child in handle:GetChildren() do kept += if child.Name == "OriginalSize" then 1 else 0 end
                assert(kept == 2, `{i} at {size}: {kept} of the name`)
            end
        end
    "#);
}

/// A mount that fails leaves the engine as one that ended: the rigs that come later are resized.
#[test]
fn humanoid_rigs_are_resized_after_a_mount_that_failed() {
    let engine = Engine::new(Options { physics: true, mode: "play".into(), ..Options::default() }).unwrap();
    let lua = crate::luau::Lua::new().expect("VM");
    let nowhere = crate::project::Mount::parse("NotAService/Here=.", false).unwrap();
    let spec = crate::mount::ProjectSpec { mounts: vec![nowhere], ..Default::default() };
    assert!(crate::mount::begin_project(&lua, &engine, &spec, std::time::Instant::now()).is_err());
    run(&lua, &engine, r#"
        local model, h, root, scale = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("Part"), Instance.new("NumberValue")
        root.Name, root.Size, root.Anchored, root.Parent = "HumanoidRootPart", Vector3.new(2, 2, 1), true, model
        scale.Name, scale.Value, scale.Parent = "BodyHeightScale", 1.5, h
        h.RigType, h.Parent, model.Parent = Enum.HumanoidRigType.R15, model, workspace
        assert(root.Size.Y == 3, tostring(root.Size))
    "#);
}

/// The rigs of a mounted place are resized before its first script runs, and as an edit session opens it (Studio 0.751).
#[test]
fn humanoid_rigs_of_a_place_are_resized_before_its_scripts() {
    let folder = crate::test_temp::Temp::new("place-rigs");
    std::fs::create_dir_all(folder.join("Workspace")).unwrap();
    std::fs::write(folder.join("Workspace/Rig.model.json"), r#"{"className": "Model", "children": [
        {"name": "HumanoidRootPart", "className": "Part", "properties": {"Size": [2, 2, 1], "Anchored": true}},
        {"name": "Humanoid", "className": "Humanoid", "properties": {"RigType": "R15"}, "children": [{"name": "BodyHeightScale", "className": "NumberValue", "properties": {"Value": 1.5}}]}
    ]}"#).unwrap();
    // (one in a WorldModel is in that one's world)
    std::fs::write(folder.join("Workspace/World.model.json"), r#"{"className": "WorldModel", "children": [{"name": "Rig", "className": "Model", "children": [
        {"name": "HumanoidRootPart", "className": "Part", "properties": {"Size": [2, 2, 1], "Anchored": true}},
        {"name": "Humanoid", "className": "Humanoid", "properties": {"RigType": "R15"}, "children": [{"name": "BodyHeightScale", "className": "NumberValue", "properties": {"Value": 1.5}}]}
    ]}]}"#).unwrap();
    for mode in ["play", "edit"] {
        let engine = Engine::new(Options { mode: mode.into(), ..Options::default() }).unwrap();
        let spec = crate::mount::ProjectSpec { roots: vec![folder.to_string_lossy().replace('\\', "/")], ..Default::default() };
        let emulator = crate::Emulator::start(engine, &spec).unwrap();
        emulator.run("Look", "print(workspace.Rig.HumanoidRootPart.Size, workspace.World.Rig.HumanoidRootPart.Size)").unwrap();
        let output = emulator.output();
        assert!(output.iter().any(|entry| entry.message == "2, 3, 1 2, 2, 1"), "{mode}: {:?}", output.iter().map(|entry| entry.message.clone()).collect::<Vec<_>>());
        // (one that leaves before the first step has been in the Workspace all the same)
        emulator.run("Leave", "local rig = workspace.Rig rig.Parent = game.ReplicatedStorage rig.Humanoid.BodyHeightScale.Value = 2 print('out', rig.HumanoidRootPart.Size)").unwrap();
        let output = emulator.output();
        assert!(output.iter().any(|entry| entry.message == "out 2, 4, 1"), "{mode}: {:?}", output.iter().map(|entry| entry.message.clone()).collect::<Vec<_>>());
    }
}

#[test]
fn humanoid_live_r15_height_uses_the_root_attachment() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, &format!(r#"{RIG}
        h.RequiresNeck, h.RigType, h.HipHeight = false, Enum.HumanoidRigType.R15, 2
        h.AutomaticScalingEnabled = false
        torso.Name = "UpperTorso"
        local shin = model["Right Leg"]
        shin.Name = "RightLowerLeg"
        local pivot = Instance.new("Attachment")
        pivot.Name, pivot.Position, pivot.Parent = "RootRigAttachment", Vector3.new(0,-1.1,0), root
        local ankle = Instance.new("Attachment")
        ankle.Name, ankle.Position, ankle.Parent = "RightAnkleRigAttachment", Vector3.new(0,-0.5,0), shin
        local basis = Instance.new("Vector3Value")
        basis.Name, basis.Value, basis.Parent = "OriginalSize", Vector3.new(1,2.25,1), shin
        local scale = Instance.new("NumberValue")
        scale.Name, scale.Value, scale.Parent = "BodyHeightScale", 1, h
        frames(3)
        assert(root.Size.Y == 2 and h.HipHeight == 2 and not root:FindFirstChild("OriginalSize"), "scaling disabled")
        h.AutomaticScalingEnabled = true
        assert(root.OriginalSize.Value.Y == 2 and model.Head.OriginalSize.Value.Y == 1, "saved part sizes")
        assert(ankle.OriginalPosition.Value.Y == -0.5 and math.abs(pivot.OriginalPosition.Value.Y + 1.1) < 1e-6, "saved attachments")
        for _, k in {{0.75, 1.5, 1, 0.75}} do
            scale.Value = k
            assert(math.abs(root.Size.Y - 2*k) < 1e-6 and math.abs(shin.Size.Y - 2.25*k) < 1e-6, "immediate absolute body dimensions")
            assert(math.abs(ankle.Position.Y + 0.5*k) < 1e-6 and math.abs(pivot.Position.Y + 1.1) < 1e-6, "attachment dimensions")
            assert(math.abs(h.HipHeight + root.Size.Y/2 + pivot.Position.Y) < 1e-6, tostring(h.HipHeight))
        end
        pivot:Destroy()
        scale.Value = 1.5
        assert(h.HipHeight == -1.5 and root.Size.Y == 3, "bare root has zero effective clearance")
    "#));
}

#[test]
fn humanoid_description_height_follows_the_right_leg_on_the_write() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, r#"
        local players = game:GetService("Players")
        local rig = players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
        rig.Parent = workspace
        local h, root = rig.Humanoid, rig.HumanoidRootPart
        for _, k in {0.75, 1.5, 1} do
            h.BodyHeightScale.Value = k
            assert(math.abs(root.Size.Y - 2*k) < 1e-6, "root size")
            assert(math.abs(root.RootRigAttachment.Position.Y + k) < 1e-6, "root pivot")
            assert(math.abs(h.HipHeight - 2.19242311*k) < 1e-5, tostring(h.HipHeight))
        end
        h.BodyHeightScale:Destroy()
        local replacement = Instance.new("NumberValue")
        replacement.Name, replacement.Value = "BodyHeightScale", 0.75
        replacement.Parent = h
        assert(root.Size.Y == 1.5 and math.abs(h.HipHeight - 1.64431739) < 1e-5)
    "#);
}

#[test]
fn humanoid_live_r15_matches_both_leg_lengths_and_child_owned_motor_offsets() {
    let (engine, lua) = scene(RunContext::Server);
    run(&lua, &engine, r#"
        local function check(longSide, owns, movedHip, socketDelta, expectedHeight, pivotY, shifted)
            local both = owns == "Both"
            local m = Instance.new("Model")
            local function segment(name, height, parent, jointName, y0, y1, childOwns)
                local p = Instance.new("Part")
                p.Name, p.Size, p.Parent = name, Vector3.new(1, height, 1), m
                if parent then
                    local a, b = Instance.new("Attachment"), Instance.new("Attachment")
                    a.Name, b.Name = jointName .. "RigAttachment", jointName .. "RigAttachment"
                    a.Position, b.Position = Vector3.yAxis * y0, Vector3.yAxis * y1
                    a.Parent, b.Parent = parent, p
                    local j = Instance.new("Motor6D")
                    j.Name, j.Part0, j.Part1 = jointName, parent, p
                    j.C0, j.C1, j.Parent = a.CFrame, b.CFrame, if childOwns then p else parent
                end
                return p
            end
            local root = segment("HumanoidRootPart", 2)
            local lower = segment("LowerTorso", 0.6, root, "Root", -0.7, 0, true)
            local rootPivot, torsoPivot = root.RootRigAttachment, lower.RootRigAttachment
            if shifted then
                local offset = CFrame.new(0.11, 0.23, -0.17) * CFrame.Angles(0.19, -0.24, 0.31)
                rootPivot.CFrame, torsoPivot.CFrame = rootPivot.CFrame * offset, torsoPivot.CFrame * offset
                lower.Root.C0, lower.Root.C1 = rootPivot.CFrame, torsoPivot.CFrame
            end
            local authored, axis = rootPivot.Position, rootPivot.Axis
            for _, side in {"Left", "Right"} do
                local owned = both or side == owns
                local shinHeight = if side == longSide then 1.25 else 0.85
                local socket = -0.3 + (if movedHip == side then socketDelta else 0)
                local thigh = segment(side.."UpperLeg", 0.85, lower, side.."Hip", socket, 0.425, owned)
                local shin = segment(side.."LowerLeg", shinHeight, thigh, side.."Knee", -0.425, shinHeight/2, owned)
                segment(side.."Foot", 0.3, shin, side.."Ankle", -shinHeight/2, 0.15, owned)
            end
            local h = Instance.new("Humanoid")
            h.RigType, h.RequiresNeck, h.Parent = Enum.HumanoidRigType.R15, false, m
            local short = if longSide == "Left" then "Right" else "Left"
            local thigh, shin, foot = m[short.."UpperLeg"], m[short.."LowerLeg"], m[short.."Foot"]
            local aux = Instance.new("Attachment")
            aux.CFrame = CFrame.new(0.23,-0.11,0.31) * CFrame.Angles(0.2,-0.3,0.4)
            local auxAxis, at = aux.Axis, aux.Position
            aux.Parent = foot
            m.Parent = workspace
            local scale = Instance.new("NumberValue")
            scale.Name, scale.Value, scale.Parent = "BodyHeightScale", 1, h
            local hip = thigh[short.."HipRigAttachment"]
            local bound = both or short == owns
            local knee = (if bound then shin else thigh)[short.."Knee"]
            for _, k in {1, 0.75, 1.5, 1} do
                scale.Value = k
                local f = if both then 1.2*k else k
                local height = expectedHeight or (if both or owns == longSide then 2.4 else 2)
                assert(math.abs(h.HipHeight - height*k) < 1e-5)
                local y = ((pivotY or -0.7) + (if shifted then 0.23 else 0)) * k
                assert((rootPivot.Position - Vector3.new(authored.X, y, authored.Z)).Magnitude < 1e-5)
                assert(rootPivot.OriginalPosition.Value == authored and (rootPivot.Axis - axis).Magnitude < 1e-6)
                assert(lower.Root.C0 == rootPivot.CFrame and lower.Root.C1 == torsoPivot.CFrame)
                assert(math.abs(thigh.Size.Y - 0.85*f) < 1e-5 and thigh.Size == shin.Size)
                assert(math.abs(foot.Size.Y - 0.3*f) < 1e-5 and math.abs(hip.Position.Y - 0.425*f) < 1e-5)
                assert(math.abs(thigh.OriginalSize.Value.Y - 0.85) < 1e-6 and math.abs(hip.OriginalPosition.Value.Y - 0.425) < 1e-6)
                assert(aux.OriginalPosition.Value == at and (aux.Axis-auxAxis).Magnitude < 1e-6)
                assert((aux.Position-Vector3.new(at.X, at.Y*f, at.Z)).Magnitude < 1e-6)
                local jointY = if bound then 0.425*f else 0.425
                assert(math.abs(knee.C0.Y + jointY) < 1e-5 and math.abs(knee.C1.Y - jointY) < 1e-5)
            end
        end
        check("Right", "Both")
        check("Left", "Both")
        check("Right", "Right")
        check("Left", "Left")
        check("Right", "Left")
        check("Right", "Both", "Right", 0.6)
        check("Right", "Both", "Left", -0.3, 2.4, -0.4, true)
        check("Right", "Left", "Right", -0.3, 1.7, -0.4)
        check("Left", "Right", "Right", -0.3, 2, -0.4)
    "#);
}

#[test]
fn humanoid_speed_signals_use_the_current_floor_and_previous_report() {
    check(RunContext::Server, r#"
        local rs = game:GetService("RunService")
        local phase, reports, last = "setup", 0, 0
        rs.Stepped:Connect(function() phase = "Stepped" end)
        rs.Heartbeat:Connect(function() phase = "Heartbeat" end)
        h.Running:Connect(function(speed)
            local relative = root.AssemblyLinearVelocity - floor.AssemblyLinearVelocity
            local flat = Vector3.new(relative.X, 0, relative.Z).Magnitude
            local expected = if flat < 0.5 then 0 else flat
            assert(math.abs(speed - expected) < 0.00001 and phase == "Heartbeat", tostring(speed) .. " " .. phase)
            reports += 1
            last = speed
        end)
        h.AutoRotate = false
        h.WalkSpeed = 0.49
        h:Move(Vector3.xAxis)
        frames(15)
        assert(reports == 0)
        h.WalkSpeed = 0.5
        frames(15)
        assert(reports == 1 and last == 0.5, tostring(reports))
        h.WalkSpeed = 16
        frames(20)
        local cruise = reports
        assert(last > 15.5)
        h.WalkSpeed = 16.125
        frames(10)
        assert(reports == cruise, "small changes during cruise")
        floor.AssemblyLinearVelocity = Vector3.new(0,0,12)
        frames(12)
        h:Move(Vector3.zero)
        frames(25)
        assert(reports > cruise and last == 0)
    "#);
}

#[test]
fn humanoid_lowering_hip_height_pulls_toward_a_retained_floor_at_zero_gravity() {
    check(RunContext::Server, r#"
        h.HipHeight = 2
        frames(65)
        workspace.Gravity = 0
        h.HipHeight = 1
        frames(2)
        assert(root.AssemblyLinearVelocity.Y < -9 and root.Position.Y < 4.9, tostring(root.AssemblyLinearVelocity))
        frames(50)
        assert(math.abs(root.Position.Y - 4) < 0.003 and h.FloorMaterial == Enum.Material.Concrete, tostring(root.Position))
    "#);
}

/// Humanoid.Touched (Roblox's Humanoid reference; tools/parity/probes/studio_physics_humanoid_state_times.luau): a part outside the
/// character that lands on a limb fires it with (that part, the limb), a part of the character itself never does, a part added to
/// the character later is a limb too, and Disconnect stops it. No part gets a TouchInterest. On a server and on a client.
#[test]
fn humanoid_touched_names_the_outside_part_and_the_limb() {
    let case = r#"
        local seen, own = {}, 0
        local connection = h.Touched:Connect(function(other, limb)
            assert(other:IsA("BasePart") and limb:IsDescendantOf(model), "arguments")
            if other:IsDescendantOf(model) then own += 1 end
            table.insert(seen, other.Name .. ">" .. limb.Name)
        end)
        local function since(n) return table.concat(seen, ",", n + 1) end
        frames(2)
        assert(not model:FindFirstChildWhichIsA("TouchTransmitter", true), "a TouchInterest")
        -- (a loose part of the character's own lands on its head)
        local loose = part(model, "Loose", Vector3.one, model.Head.Position + Vector3.new(0, 4, 0), true)
        frames(60)
        assert(own == 0, "the character's own parts: " .. since(0))
        loose:Destroy()
        local before = #seen
        local dropped = part(workspace, "Dropped", Vector3.one, model.Head.Position + Vector3.new(0, 4, 0), true)
        frames(60)
        assert(table.find(seen, "Dropped>Head"), "on the head: " .. since(before))
        dropped:Destroy()
        -- (a part added to the character after the connection)
        local hat = part(model, "Hat", Vector3.new(2, 1, 2), Vector3.new(10, 0.5, 0), true)
        hat.Anchored = true
        before = #seen
        local ball = part(workspace, "Ball", Vector3.one, Vector3.new(10, 4, 0), true)
        frames(60)
        assert(table.find(seen, "Ball>Hat"), "on a part added later: " .. since(before))
        assert(own == 0, "the character's own parts: " .. since(0))
        ball:Destroy()
        connection:Disconnect()
        before = #seen
        part(workspace, "Late", Vector3.one, model.Head.Position + Vector3.new(0, 4, 0), true)
        part(workspace, "LateBall", Vector3.one, Vector3.new(10, 4, 0), true)
        frames(60)
        assert(#seen == before, "after Disconnect: " .. since(before))
        assert(not model:FindFirstChildWhichIsA("TouchTransmitter", true), "a TouchInterest")
    "#;
    for context in [RunContext::Server, RunContext::Client] {
        check(context, case);
    }
}

#[test]
fn a_character_walks_over_the_terrains_hills_and_reads_their_material() {
    for context in [RunContext::Server, RunContext::Client] {
        check(context, r#"
            local V, M = Vector3.new, Enum.Material
            local function height(x, z) return 4 * math.sin(x / 17) + 4 * math.cos(z / 13) - 4 end
            local materials, occupancies = {}, {}
            for x = 1, 32 do
                materials[x], occupancies[x] = {}, {}
                for y = 1, 8 do
                    materials[x][y], occupancies[x][y] = {}, {}
                    for z = 1, 32 do
                        -- the ground over a cell lies 2 studs above what the cell holds
                        local filled = math.clamp((height(x * 4 - 66, z * 4 - 66) + 26) / 4 - y + 1, 0, 1)
                        occupancies[x][y][z], materials[x][y][z] = filled, if filled > 0 then M.Sand else M.Air
                    end
                end
            end
            workspace.Terrain:WriteVoxels(Region3.new(V(-64, -28, -64), V(64, 4, 64)), 4, materials, occupancies)
            floor:Destroy()
            frames(90)
            for _, way in { Vector3.xAxis, Vector3.zAxis, -Vector3.xAxis } do
                h:Move(way)
                local from = root.Position
                for _ = 1, 120 do
                    frames(1)
                    local over = root.Position.Y - height(root.Position.X, root.Position.Z)
                    assert(math.abs(over - 3) < 1, "the root is " .. over .. " over the ground at " .. tostring(root.Position))
                end
                assert(((root.Position - from) * V(1, 0, 1)).Magnitude > 28, "walked " .. tostring(root.Position - from))
                assert(h.FloorMaterial == M.Sand and h:GetState() == Enum.HumanoidStateType.Running, h.FloorMaterial.Name .. " " .. h:GetState().Name)
            end
        "#);
    }
}

#[test]
fn a_character_stays_on_the_ground_when_a_part_is_joined_to_the_terrain() {
    for context in [RunContext::Server, RunContext::Client] {
        check(context, r#"
            local standing = root.Position.Y
            local joined = part(workspace, "Joined", Vector3.one * 2, Vector3.new(40, 60, 0), true)
            local a0, a1 = Instance.new("Attachment"), Instance.new("Attachment")
            a0.Position, a0.Parent, a1.Parent = joined.Position, workspace.Terrain, joined
            local joint = Instance.new("AnimationConstraint")
            joint.IsKinematic, joint.Attachment0, joint.Attachment1, joint.Parent = true, a0, a1, joined
            frames(60)
            assert(math.abs(root.Position.Y - standing) < 0.05, "joined: " .. root.Position.Y)
            assert(h.FloorMaterial == Enum.Material.Concrete, h.FloorMaterial.Name)
            h:Move(Vector3.xAxis)
            frames(30)
            assert(root.Position.X > 2 and math.abs(root.Position.Y - standing) < 0.05, "walking: " .. tostring(root.Position))
            joint:Destroy()
            frames(60)
            assert(math.abs(root.Position.Y - standing) < 0.05, "let go: " .. root.Position.Y)
        "#);
    }
}

/// AutoJumpEnabled's reference page: the local player's character on touch controls jumps over what it walks into, and only then. A
/// block 3.5 studs high is jumped; one no jump clears is not tried.
#[test]
fn a_player_on_touch_controls_jumps_over_what_it_walks_into() {
    let case = r#"
        if mine then game:GetService("Players").LocalPlayer.Character = model end
        h.AutoJumpEnabled = auto
        local block = part(workspace, "Block", Vector3.new(2, height, 12), Vector3.new(8, height / 2, 0), true)
        block.Anchored = true
        local jumped = 0
        h.StateChanged:Connect(function(_, new) if new == Enum.HumanoidStateType.Jumping then jumped += 1 end end)
        h:Move(Vector3.xAxis)
        frames(90)
        local past = root.Position.X - block.Position.X
        assert(jumped == wanted, `jumped {jumped} times, not {wanted}`)
        assert((past > 1) == (wanted > 0), `{past} studs past the block`)
    "#;
    for (device, mine, auto, height, wanted) in [
        ("Phone", true, true, 3.5, 1),
        ("Phone", true, false, 3.5, 0),
        ("Phone", false, true, 3.5, 0),
        ("Phone", true, true, 14.0, 0),
        ("Desktop", true, true, 3.5, 0),
    ] {
        let profile = crate::client_profile::ClientProfile::parse(if device == "Phone" { r#"{"device":{"preferredInput":"Touch"}}"# } else { "{}" }).unwrap();
        let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Client, profile, ..Options::default() }).unwrap();
        let lua = crate::luau::Lua::new().expect("VM");
        lua::start(&lua, &engine).unwrap();
        run(&lua, &engine, &format!("{RIG}\nlocal mine, auto, height, wanted = {mine}, {auto}, {height}, {wanted}\nframes(75)\n{case}"));
    }
}

/// The Humanoid pulls a character back that a BodyForce lifts off its feet, and lets one go that jumped.
#[test]
fn humanoid_jumps_away_under_a_body_force_that_doesnt_lift_it() {
    check(RunContext::Server, r#"
        local push = Instance.new("BodyForce")
        push.Force = Vector3.yAxis * root.AssemblyMass * workspace.Gravity * 1.5
        push.Parent = root
        frames(60)
        local from = root.Position.Y
        assert(from < 3.1, `standing: {from}`)
        h.Jump = true
        local rise = 0
        for _ = 1, 60 do
            frames(1)
            rise = math.max(rise, root.Position.Y - from)
        end
        assert(rise > 5, `rose {rise} studs`)
    "#);
}

/// A launch from rest that rounds to less than its speed is made again, so its second tick has no gravity: two ticks of its fall in the
/// first frame, not three. This rig's mass is 12.6: JumpPower 44 and 60 do it, 50 doesn't. (tools/parity/probes/studio_jump_values.luau)
#[test]
fn humanoid_launch_that_rounds_short_is_made_again() {
    for context in [RunContext::Server, RunContext::Client] {
        check(context, r#"
            local pull = workspace.Gravity / 240
            local function jumps(case, power, expected)
                local from, moving = root.Position.Y, root.AssemblyLinearVelocity.Y
                h.UseJumpPower, h.JumpPower, h.Jump = true, power, true
                frames(1)
                local extra = 6 - ((root.Position.Y - from) * 240 - 4 * root.AssemblyLinearVelocity.Y) / pull
                assert(math.abs(extra - expected) < 0.05, `{case}: {extra} ticks without gravity, from {moving} studs/s`)
                frames(150)
            end
            h:Move(Vector3.xAxis)
            frames(10)
            jumps("walking, 60", 60, 1)
            h:Move(Vector3.zero)
            frames(60)
            jumps("standing, 50", 50, 0)
            jumps("standing, 44", 44, 1)
            local push = Instance.new("BodyForce")
            push.Force, push.Parent = Vector3.yAxis * root.AssemblyMass * workspace.Gravity * 0.8, root
            pull *= 0.2
            frames(30)
            jumps("a mover", 60, 0)
        "#);
    }
}

/// The same jump from rest, then after a landing at two elevations. The small speed left at the higher one
/// changes whether the next launch falls short (Studio 0.751, studio_jump_landed and studio_jump_rest).
#[test]
fn humanoid_launch_after_landing_keeps_the_springs_residual_speed() {
    for context in [RunContext::Server, RunContext::Client] {
        let (engine, lua) = scene(context);
        run(&lua, &engine, &format!(r#"{RIG}
            model.Head.Size = Vector3.one
            h.UseJumpPower, h.JumpPower = true, 50
            local function jump(expected)
                local from = root.Position.Y
                h.Jump = true
                frames(1)
                local extra = 6 - ((root.Position.Y - from) * 240 - 4 * root.AssemblyLinearVelocity.Y) / (workspace.Gravity / 240)
                assert(math.abs(extra - expected) < 0.05, string.format("from %g, %.4f ticks without gravity, expected %d", from, extra, expected))
                frames(150)
            end
            for _, level in {{500, 1000}} do
                floor.Position = Vector3.new(0, level - 0.5, 0)
                root.CFrame = CFrame.new(0, level + 3, 0)
                frames(75)
                jump(1)
                jump(if level == 500 then 1 else 0)
            end
        "#));
    }
}

/// The floor can settle at what looks like exact contact. Whether the jump gets a second tick depends
/// on how far up the rider is and when a script last set its speed (Studio 0.751, studio_jump_rest,
/// api_jump_floor_rest, api_jump_floor_writes, api_jump_floor_ticks, api_jump_floor_return and api_jump_floor_varied).
#[test]
fn humanoid_jumps_after_a_platform_settles_and_after_a_velocity_write() {
    for context in [RunContext::Server, RunContext::Client] {
        for (height, write, expected) in [
            (500, "", 1),
            (600, "", 0),
            (600, "root.AssemblyLinearVelocity = Vector3.zero", 1),
            (600, "torso.Velocity = Vector3.zero", 1),
            (600, "root.AssemblyAngularVelocity = Vector3.zero", 0),
            (600, "torso.AssemblyLinearVelocity = Vector3.zero frames(1)", 0),
            (600, "root.Velocity = Vector3.zero frames(2)", 1),
            (600, "root.Velocity = Vector3.zero frames(4)", 0),
            (600, "root.AssemblyLinearVelocity = Vector3.xAxis frames(4)", 0),
            (600, "platform.Anchored = true", 0),
            (600, "root.AssemblyLinearVelocity = -Vector3.yAxis * 0.05 frames(120)", 0),
            (1080, "root.AssemblyLinearVelocity = -Vector3.yAxis * 0.05 frames(120)", 1),
            (350, "root.AssemblyLinearVelocity = -Vector3.yAxis * 0.01 frames(4)", 0),
            (1560, "h.JumpPower = 41 root.AssemblyLinearVelocity = -Vector3.yAxis * 0.075 frames(89)", 0),
        ] {
            let (engine, lua) = scene(context);
            run(&lua, &engine, &format!(r#"{RIG}
                local level = {height}
                floor.Size, floor.Position = Vector3.new(20, 2, 20), Vector3.new(0, level - 3, 0)
                floor.Material = Enum.Material.Plastic
                local platform = part(workspace, "Platform", Vector3.new(16, 2, 16), Vector3.new(0, level - 1, 0), true)
                model.Head.Size = Vector3.one
                root.CFrame = CFrame.new(0, level + 3, 0)
                h.UseJumpPower, h.JumpPower = true, 50
                frames(120)
                {write}
                local from = root.Position.Y
                h.Jump = true
                frames(1)
                local speed = root.AssemblyLinearVelocity.Y
                local extra = 6 - ((root.Position.Y - from) * 240 - 4 * speed) / (workspace.Gravity / 240)
                assert(math.abs(extra - {expected}) < 0.05, string.format("at %g after '{write}', %.4f extra ticks", level, extra))
                assert(math.abs(speed - (h.JumpPower * 1.06 - (3 - {expected}) * workspace.Gravity / 240)) < 0.00005, speed)
            "#));
        }
    }
}

/// A weld can join or leave in the frame of the jump. The write applies to the current
/// assembly. Its center and a spinning arm can have different vertical speeds
/// (Studio 0.751, api_jump_floor_weld and api_jump_floor_limb).
#[test]
fn humanoid_jump_takes_the_assembly_at_the_velocity_write() {
    for context in [RunContext::Server, RunContext::Client] {
        for (start_attached, action, extra) in [
            (false, "attach() item.AssemblyLinearVelocity = Vector3.zero", 1),
            (false, "attach()", 0),
            (true, "item.Velocity = Vector3.zero", 1),
            (true, "weld:Destroy() item.AssemblyLinearVelocity = Vector3.zero", 0),
            (true, "weld.Enabled = false item.Velocity = Vector3.zero", 0),
            (true, "item.AssemblyLinearVelocity = Vector3.zero weld:Destroy()", 1),
            (false, "spin() model['Right Arm'].Velocity = Vector3.zero unspin()", 1),
            (false, "spin() model['Left Arm'].Velocity = Vector3.zero unspin()", 1),
            (false, "spin() model['Right Arm'].Velocity = Vector3.yAxis * 1.5 unspin()", 0),
        ] {
            let (engine, lua) = scene(context);
            run(&lua, &engine, &format!(r#"{RIG}
                floor.Size, floor.Position = Vector3.new(20, 2, 20), Vector3.new(0, 597, 0)
                floor.Material = Enum.Material.Plastic
                part(workspace, "Platform", Vector3.new(16, 2, 16), Vector3.new(0, 599, 0), true)
                model.Head.Size = Vector3.one
                root.CFrame = CFrame.new(0, 603, 0)
                h.UseJumpPower, h.JumpPower = true, 50
                local item, weld
                local function attach()
                    item = part(model, "Accessory", Vector3.one, root.Position, false)
                    item.Massless, item.CanQuery, item.CanTouch, item.RootPriority = true, false, false, -127
                    weld = Instance.new("WeldConstraint")
                    weld.Part0, weld.Part1, weld.Parent = root, item, item
                end
                local function spin() root.AssemblyAngularVelocity = Vector3.zAxis end
                local function unspin() root.AssemblyAngularVelocity = Vector3.zero end
                if {start_attached} then attach() end
                frames(120)
                {action}
                h.Jump = true
                frames(1)
                local speed = root.AssemblyLinearVelocity.Y
                assert(math.abs(speed - (53 - (3 - {extra}) * workspace.Gravity / 240)) < 0.00005, string.format("after %s, %g", "{action}", speed))
            "#));
        }
    }
}

/// A small vertical velocity authored on a fixed floor still matters when a tick's travel rounds
/// to zero (Studio 0.751, api_jump_floor_return and api_jump_floor_motion).
#[test]
fn humanoid_jump_preserves_vertical_conveyor_motion() {
    for context in [RunContext::Server, RunContext::Client] {
        let (engine, lua) = scene(context);
        run(&lua, &engine, &format!(r#"{RIG}
            floor.Size, floor.Position = Vector3.new(16, 2, 16), Vector3.new(0, 359, 0)
            model.Head.Size = Vector3.one
            root.CFrame = CFrame.new(0, 363, 0)
            h.UseJumpPower, h.JumpPower = true, 50
            frames(90)
            floor.CFrame -= Vector3.yAxis * 0.0035
            frames(60)
            floor.AssemblyLinearVelocity = Vector3.yAxis * 0.0001
            frames(60)
            h.Jump = true
            frames(1)
            local speed = root.AssemblyLinearVelocity.Y
            assert(math.abs(speed - 50.547493) < 0.0002, speed)
        "#));
    }
}

/// A BodyThrust whose Location is not a number pushes nobody, so the Humanoid holds against nothing.
#[test]
fn humanoid_ignores_a_push_the_solver_leaves_out() {
    check(RunContext::Server, r#"
        for _, weights in { 10, -10 } do
            local from = root.Position.Y
            local thrust = Instance.new("BodyThrust")
            thrust.Force, thrust.Location = Vector3.yAxis * root.AssemblyMass * workspace.Gravity * weights, Vector3.new(0 / 0, 0, 0)
            assert(thrust.Location.X ~= thrust.Location.X, "the Location is a number")
            thrust.Parent = root
            for _ = 1, 30 do
                frames(1)
                assert(math.abs(root.Position.Y - from) < 1e-3, `{weights} weights: from {from} to {root.Position.Y}`)
            end
            thrust:Destroy()
        end
    "#);
}

/// The second half of a pair is for the root it was worked out for: a part that becomes the root starts with a pair of its own.
#[test]
fn humanoid_forgets_half_a_pair_of_another_root() {
    let speeds = [80, 81].map(|pushed| {
        let (engine, lua) = scene(RunContext::Server);
        run(&lua, &engine, &format!(r#"{RIG}
            local spare = part(model, "Spare", Vector3.new(2, 2, 1), Vector3.new(0, 3, 20), false)
            spare.Anchored = true
            frames(20)
            for _, to in {{ root, spare }} do
                local push = Instance.new("VectorForce")
                push.Attachment0, push.ApplyAtCenterOfMass, push.RelativeTo = Instance.new("Attachment", to), true, Enum.ActuatorRelativeTo.World
                push.Force, push.Parent = Vector3.new(3000, 0, 0), to
            end
            shared.swap = function()
                root.Name, spare.Name, spare.Anchored = "Old", "HumanoidRootPart", false
                assert(h.RootPart == spare, "the root is " .. tostring(h.RootPart))
            end
            shared.speed = function() return spare.AssemblyLinearVelocity.X end
        "#));
        let shared: crate::luau::Table = engine.lua.borrow().shared.as_ref().unwrap().read("shared").unwrap();
        for _ in 0..pushed { crate::scheduler::step(&lua, &engine, Some(1.0 / 240.0)).unwrap(); }
        shared.read::<crate::luau::Function>("swap").unwrap().call_void(&[]).unwrap();
        crate::scheduler::step(&lua, &engine, Some(1.0 / 240.0)).unwrap();
        shared.read::<crate::luau::Function>("speed").unwrap().call_one(&[]).and_then(|v| v.read::<f64>()).unwrap()
    });
    assert!(speeds[0] > 0.5 && (speeds[0] - speeds[1]).abs() < 1e-4, "{speeds:?}");
}
