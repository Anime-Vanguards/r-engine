//! world/parts.rs and the legacy motors (world/joints.rs) as a Studio 0.747 playing client answers them
//! (tools/parity/probes/part_joints.luau, part_methods.luau, model_methods.luau, legacy_motors.luau).

#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::rc::Rc;

use crate::luau::Lua;

use crate::{Engine, Options, RunContext, lua as engine_lua};

use super::super::tests::{run, start_play};

/// The helpers each script below starts with: parts in the Workspace (or none), joints, names and an assert that prints both sides.
const HELPERS: &str = r#"
    workspace.Gravity = 0
    local Spot = 0
    local function Part(Name, Anchored, Size, Parent)
        Spot += 1
        local P = Instance.new("Part")
        P.Name, P.Anchored, P.CanCollide, P.CanTouch, P.CanQuery = Name, Anchored or false, false, false, false
        P.Size = Size or Vector3.one
        P.CFrame = CFrame.new(300 + 3 * Spot, 60, 40)
        if Parent ~= "none" then
            P.Parent = Parent or workspace
        end
        return P
    end
    local function Join(Kind, A, B, Name)
        local W = Instance.new(Kind)
        W.Name = Name or (A.Name .. B.Name)
        W.Part0, W.Part1 = A, B
        W.Parent = A
        return W
    end
    local function Names(List)
        local Out = {}
        for _, Each in List do
            table.insert(Out, Each.Name)
        end
        return table.concat(Out, ",")
    end
    local function Is(Got, Want, Case)
        assert(Got == Want, `{Case}: {Got}, the client's {Want}`)
    end
    local function Raises(F, Want, Case)
        local Ok, Error = pcall(F)
        assert(not Ok and string.find(tostring(Error), Want, 1, true), `{Case}: {Ok} {Error}, the client raises {Want}`)
    end
"#;

fn check_play(source: &str) {
    let (lua, engine) = start_play();
    run(&lua, &engine, &format!("{HELPERS}\n{source}"));
}

/// [`check_play`] on a client, then the same on a server
fn check_both(source: &str) {
    check_play(source);
    let (lua, engine) = start_server();
    run(&lua, &engine, &format!("{HELPERS}\n{source}"));
}

/// A joint that links puts its part exactly where it holds it, however near that the part stands already (Studio 0.751:
/// tools/parity/probes/studio_assembly_centres.luau, the places of 70 assemblies' parts).
#[test]
fn a_joint_puts_a_part_exactly_where_it_holds_it() {
    check_play(
        r#"
        local Base, Arm = Part("Base", true), Part("Arm", false)
        Base.CFrame = CFrame.new(10.1, 20.2, 30.3) * CFrame.Angles(0.3, 0.2, 0.1)
        local Weld = Instance.new("Weld")
        Weld.Part0, Weld.Part1, Weld.C0, Weld.Parent = Base, Arm, CFrame.new(0.7, 3.1, -1.3), Base
        local Held = Arm.CFrame
        for _, Off in { Vector3.new(0.00005, 0, 0), Vector3.new(0, -0.00003, 0.00002) } do
            Weld.Parent = nil
            Arm.CFrame = Held + Off
            assert(Arm.Position ~= Held.Position, "the part stands beside its place")
            Weld.Parent = Base
            Is(Arm.Position, Held.Position, "linked")
        end
        "#,
    );
}

/// An AnimationConstraint reads each end's part and frame from its attachment, through a Bone, kinematic or not; nil and the
/// identity with no attachment (Studio 0.751, tools/parity/probes/studio_attachment_reads.luau: "A B 2 -1", "A B 3 -1", "A nil 3 0",
/// "A B 3 3").
#[test]
fn an_animation_constraint_reads_its_ends_from_its_attachments() {
    check_play(r#"
        local A, B = Part("A", true), Part("B", true)
        local U, V = Instance.new("Attachment"), Instance.new("Attachment")
        U.Position, U.Parent = Vector3.xAxis * 2, A
        V.Position, V.Parent = Vector3.xAxis * -1, B
        local Drive = Instance.new("AnimationConstraint")
        Drive.Attachment0, Drive.Attachment1, Drive.Parent = U, V, workspace
        local function Read()
            return string.format("%s %s %.6g %.6g", tostring(Drive.Part0), tostring(Drive.Part1), Drive.C0.X, Drive.C1.X)
        end
        Is(Read(), "A B 2 -1", "made")
        U.Position = Vector3.xAxis * 3
        Is(Read(), "A B 3 -1", "edited")
        Drive.Attachment1 = nil
        Is(Read(), "A nil 3 0", "one end")
        local Bone = Instance.new("Bone", B)
        Bone.Position = Vector3.xAxis * 4
        V.Parent = Bone
        Drive.Attachment1 = V
        Is(Read(), "A B 3 3", "nested")
        Drive.IsKinematic = true
        Is(Read(), "A B 3 3", "kinematic")
    "#);
}

/// A playing client keeps a part's constraints and Rotate joints in its one list with its joints, in the order they became active
/// (the one-attachment ones in a front section), the solver on or off (part_joint_lists.luau, part_tree_kinds.luau).
#[test]
fn mixed_joint_lists_keep_activation_order_with_physics_off() {
    mixed_joint_lists(false);
}

#[test]
fn enabled_physics_keeps_mixed_joint_lists_in_activation_order() {
    mixed_joint_lists(true);
}

/// An edit session lists a constraint that needs one attachment by the rule a playing one does (studio_joint_membership.luau).
#[test]
fn an_edit_session_lists_a_constraint_that_needs_one_attachment() {
    let engine = Engine::new(Options { mode: "edit".into(), ..Options::default() }).unwrap();
    assert!(engine.options.edit_mode());
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).unwrap();
    run(&lua, &engine, r#"
        local function part(name)
            local p = Instance.new("Part")
            p.Name, p.Anchored, p.Parent = name, true, workspace
            return p
        end
        local hub, other = part("hub"), part("other")
        local h, o = Instance.new("Attachment", hub), Instance.new("Attachment", other)
        local function listed(p)
            local t = {}
            for i, joint in p:GetJoints() do t[i] = joint.ClassName end
            return table.concat(t, ",")
        end
        for _, class in { "AlignPosition", "AlignOrientation" } do
            local align = Instance.new(class)
            align.Attachment0, align.Parent = h, hub
            assert(listed(hub) == "", listed(hub))
            align.Mode = if class == "AlignPosition" then Enum.PositionAlignmentMode.OneAttachment else Enum.OrientationAlignmentMode.OneAttachment
            assert(listed(hub) == class, listed(hub))
            align.Mode = if class == "AlignPosition" then Enum.PositionAlignmentMode.TwoAttachment else Enum.OrientationAlignmentMode.TwoAttachment
            align.Attachment1 = o
            assert(listed(hub) == class and listed(other) == class, listed(other))
            align:Destroy()
        end
        -- a spin relative to an Attachment1 it has not got is at the part it has, a velocity nowhere
        for class, where in { AngularVelocity = "AngularVelocity", LinearVelocity = "" } do
            local moved = Instance.new(class)
            moved.RelativeTo, moved.Attachment0, moved.Parent = Enum.ActuatorRelativeTo.Attachment1, h, hub
            assert(listed(hub) == where, class .. ": " .. listed(hub))
            moved.Attachment1 = o
            assert(listed(hub) == class and listed(other) == class, listed(other))
            moved:Destroy()
        end
        -- a force between two attachments is at both parts
        local force = Instance.new("VectorForce")
        force.Attachment0, force.Parent = h, hub
        assert(listed(hub) == "VectorForce" and listed(other) == "", listed(other))
        force.Attachment1 = o
        assert(listed(hub) == "VectorForce" and listed(other) == "VectorForce", listed(other))
    "#);
}

fn mixed_joint_lists(physics: bool) {
    let engine = Engine::new(Options { physics, mode: "play".into(), ..Options::default() }).unwrap();
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).unwrap();
    run(&lua, &engine, r#"
        local function part(name)
            local p = Instance.new("Part")
            p.Name, p.Anchored, p.CanCollide, p.Parent = name, true, false, workspace
            return p
        end
        local hub, a, b = part("hub"), part("a"), part("b")
        local h, e = Instance.new("Attachment", hub), Instance.new("Attachment", a)
        local function joint(kind, name, first, second, parent)
            local c = Instance.new(kind)
            c.Name, c.Attachment0, c.Attachment1, c.Parent = name, first, second, parent or hub
            return c
        end
        local function names(objects)
            local t = {}
            for i, o in objects do t[i] = o.Name end
            return table.concat(t, ",")
        end
        local hinge = joint("HingeConstraint", "hinge", h, e)
        local rope = joint("RopeConstraint", "rope", h, e)
        local weld = Instance.new("Weld")
        weld.Name, weld.Part0, weld.Part1, weld.Parent = "weld", hub, b, hub
        local rod = joint("RodConstraint", "rod", h, e)
        assert(names(hub:GetJoints()) == "hinge,rope,weld,rod")
        hinge.Enabled = false
        assert(names(hub:GetJoints()) == "rod,rope,weld")
        rope.Attachment0 = nil
        rope.Attachment0 = h
        hinge.Enabled = true
        assert(names(hub:GetJoints()) == "rod,weld,rope,hinge")
        assert(names(h:GetConstraints()) == "hinge,rod,rope")
        assert(names(hub:GetConnectedParts()) == "hub,b")
        assert(names(hub:GetConnectedParts(true)) == "hub,b")
        local force = joint("VectorForce", "force", h, nil)
        local torque = joint("Torque", "torque", h, nil)
        assert(names(hub:GetJoints()) == "force,torque,rope,hinge,rod,weld")
        force:Destroy()
        assert(names(hub:GetJoints()) == "torque,weld,rope,hinge,rod")
        torque.Enabled = false
        assert(names(hub:GetJoints()) == "rod,weld,rope,hinge")
        local world = Instance.new("WorldModel", workspace)
        a.Parent = world
        assert(names(hub:GetJoints()) == "weld")
        assert(names(hub:GetConnectedParts()) == "hub,b")

        local returning, other = part("returning"), part("other")
        local first, second = Instance.new("Attachment", returning), Instance.new("Attachment", other)
        joint("RopeConstraint", "Rope", first, second, workspace)
        joint("HingeConstraint", "Hinge", first, second, returning)
        local w, r = Instance.new("Weld"), Instance.new("Rotate")
        w.Name, w.Part0, w.Part1, w.Parent = "Weld", returning, other, workspace
        r.Name, r.Part0, r.Part1, r.Parent = "Rotate", returning, other, returning
        local nested = Instance.new("Attachment", other)
        joint("BallSocketConstraint", "Nested", first, nested, workspace)
        nested.Parent = Instance.new("Bone", other)
        returning.Parent = nil
        returning.Parent = workspace
        assert(names(returning:GetJoints()) == "Rope,Weld,Nested,Hinge,Rotate", names(returning:GetJoints()))
        r.Parent = workspace
        returning.Parent = nil
        returning.Parent = workspace
        assert(names(returning:GetJoints()) == "Rope,Weld,Rotate,Nested,Hinge", names(returning:GetJoints()))
    "#);
    crate::world::joints::check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
}

/// A part's list holds its one-ended constraints at its front and its two-ended joints past them (joints.rs check_index), whatever
/// changes them: 30 parts, 40 constraints of every listed sort (VectorForce and Torque with one attachment or two, LinearVelocity and
/// AngularVelocity world- or Attachment1-relative, AlignPosition and AlignOrientation in either mode, hinges, ropes, Rotate joints)
/// and 20 welds, enabled and disabled, re-pointed, their attachments moved between parts and out, their parts moved out of the world
/// and back, 2,000 times at random, with physics off as with it on.
#[test]
fn one_ended_constraints_keep_the_front_of_a_parts_list() {
    for physics in [false, true] {
        let engine = Engine::new(Options { physics, mode: "play".into(), ..Options::default() }).unwrap();
        let lua = Lua::new().expect("VM");
        engine_lua::start(&lua, &engine).unwrap();
        run(
            &lua,
            &engine,
            r#"
            workspace.Gravity = 0
            local Storage = game:GetService("ReplicatedStorage")
            local Dice = Random.new(23)
            local function Pick(List)
                return List[Dice:NextInteger(1, #List)]
            end
            local Parts, Attachments, Joints = {}, {}, {}
            for I = 1, 30 do
                local P = Instance.new("Part")
                P.Anchored, P.CanCollide, P.CanTouch, P.CanQuery = true, false, false, false
                P.CFrame = CFrame.new(400 + 3 * I, 60, 40)
                P.Parent = workspace
                table.insert(Parts, P)
                for _ = 1, 2 do
                    table.insert(Attachments, Instance.new("Attachment", P))
                end
            end
            local Kinds = { "VectorForce", "Torque", "LinearVelocity", "AngularVelocity", "AlignPosition", "AlignOrientation", "HingeConstraint", "RopeConstraint" }
            for I = 1, 40 do
                local C = Instance.new(Kinds[(I - 1) % #Kinds + 1])
                C.Attachment0 = Pick(Attachments)
                if Dice:NextInteger(1, 2) == 1 then
                    C.Attachment1 = Pick(Attachments)
                end
                C.Parent = workspace
                table.insert(Joints, C)
            end
            for I = 1, 20 do
                local J = Instance.new(if I % 2 == 0 then "Weld" else "Rotate")
                J.Part0, J.Part1 = Pick(Parts), Pick(Parts)
                J.Parent = workspace
                table.insert(Joints, J)
            end
            function shared.Round()
                for _ = 1, 100 do
                    local Roll = Dice:NextInteger(1, 8)
                    local J = Pick(Joints)
                    if Roll == 1 then
                        J.Enabled = not J.Enabled
                    elseif Roll == 2 and J:IsA("Constraint") then
                        if Dice:NextInteger(1, 2) == 1 then
                            J.Attachment0 = Pick(Attachments)
                        else
                            J.Attachment1 = if Dice:NextInteger(1, 3) == 1 then nil else Pick(Attachments)
                        end
                    elseif Roll == 2 then
                        J.Part1 = Pick(Parts)
                    elseif Roll == 3 and (J:IsA("LinearVelocity") or J:IsA("AngularVelocity")) then
                        J.RelativeTo = if Dice:NextInteger(1, 2) == 1 then Enum.ActuatorRelativeTo.World else Enum.ActuatorRelativeTo.Attachment1
                    elseif Roll == 3 and J:IsA("AlignPosition") then
                        J.Mode = if Dice:NextInteger(1, 2) == 1 then Enum.PositionAlignmentMode.OneAttachment else Enum.PositionAlignmentMode.TwoAttachment
                    elseif Roll == 3 and J:IsA("AlignOrientation") then
                        J.Mode = if Dice:NextInteger(1, 2) == 1 then Enum.OrientationAlignmentMode.OneAttachment else Enum.OrientationAlignmentMode.TwoAttachment
                    elseif Roll == 4 then
                        local A = Pick(Attachments)
                        A.Parent = if Dice:NextInteger(1, 5) == 1 then nil else Pick(Parts)
                    elseif Roll == 5 then
                        local P = Pick(Parts)
                        P.Parent = if P.Parent == workspace then Storage else workspace
                    elseif Roll == 6 then
                        J.Parent = if J.Parent == workspace then Storage else workspace
                    end
                end
            end
            "#,
        );
        for round in 1..=20 {
            run(&lua, &engine, "shared.Round()");
            if let Err(message) = crate::world::joints::check_index(&mut engine.state.borrow_mut(), &engine.reflection) {
                panic!("physics {physics}, round {round}: {message}");
            }
        }
        drop(lua);
        engine.teardown();
    }
}

/// A one-ended constraint (an AlignOrientation in OneAttachment mode, a world-relative LinearVelocity) stays in its Attachment0
/// part's list when the part its Attachment1 is in comes into the Workspace: that attachment is no end of it (joints.rs listed_now)
#[test]
fn a_one_ended_constraint_stays_listed_when_its_attachment1_part_enters() {
    for physics in [false, true] {
        let engine = Engine::new(Options { physics, mode: "play".into(), ..Options::default() }).unwrap();
        let lua = Lua::new().expect("VM");
        engine_lua::start(&lua, &engine).unwrap();
        run(&lua, &engine, r#"
            local Storage = game:GetService("ReplicatedStorage")
            for _, Kind in { "AlignOrientation", "LinearVelocity" } do
                local A, B = Instance.new("Part"), Instance.new("Part")
                A.Anchored, B.Anchored, A.Parent, B.Parent = true, true, workspace, Storage
                local C = Instance.new(Kind) :: any
                if Kind == "AlignOrientation" then
                    C.Mode = Enum.OrientationAlignmentMode.OneAttachment
                else
                    C.RelativeTo = Enum.ActuatorRelativeTo.World
                end
                C.Attachment0, C.Attachment1, C.Parent = Instance.new("Attachment", A), Instance.new("Attachment", B), workspace
                assert(#A:GetJoints() == 1, `{Kind}: {#A:GetJoints()} joints before`)
                B.Parent = workspace
                assert(#A:GetJoints() == 1 and #B:GetJoints() == 0, `{Kind}: {#A:GetJoints()} and {#B:GetJoints()} joints after`)
            end
        "#);
        crate::world::joints::check_index(&mut engine.state.borrow_mut(), &engine.reflection).unwrap_or_else(|message| panic!("physics {physics}: {message}"));
        drop(lua);
        engine.teardown();
    }
}

fn start_server() -> (Lua, Rc<Engine>) {
    let engine = Engine::new(Options { mode: "play".into(), run_context: RunContext::Server, ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    (lua, engine)
}

/// A WeldConstraint switched on again takes its part back to where it held it when that is nearly where the part stands: less than
/// 1e-5 studs on each axis and 1e-4 radians (Studio 0.751: tools/parity/probes/weld_constraint_rejoin.luau).
#[test]
fn a_weld_constraint_joined_again_keeps_a_near_offset() {
    check_play(
        r#"
        local Base, Arm = Part("Base", true), Part("Arm", false)
        Base.CFrame, Arm.CFrame = CFrame.identity, CFrame.new(0.5, 0, 0)
        local Weld = Join("WeldConstraint", Base, Arm)
        for _, Case in {
            { CFrame.new(0, 9e-6, 9e-6), true }, { CFrame.new(0, 1.1e-5, 0), false }, { CFrame.Angles(9.8e-5, 0, 0), true },
            { CFrame.Angles(5e-5, 5e-5, 5e-5), true }, { CFrame.Angles(6e-5, 6e-5, 6e-5), false }, { CFrame.Angles(0, 0, 1.1e-4), false },
        } do
            for _, Again in { "Enabled", "Part1" } do
                Weld.Enabled = false
                Arm.CFrame = CFrame.new(3, 0, 0)
                Weld.Enabled = true
                Weld.Enabled = false
                Arm.CFrame = CFrame.new(0.5, 0, 0)
                Weld.Enabled = true
                local Was = Arm.CFrame
                if Again == "Enabled" then Weld.Enabled = false else Weld.Part1 = nil end
                Arm.CFrame = Was * Case[1]
                local Put = Arm.CFrame
                assert(Put ~= Was, "the part was moved")
                if Again == "Enabled" then Weld.Enabled = true else Weld.Part1 = Arm end
                Is(Arm.CFrame == Was, Case[2], `{Again} {Case[1]} goes back`)
                Is(Arm.CFrame == Put, not Case[2], `{Again} {Case[1]} stays`)
            end
        end
        "#,
    );
}

/// A part that a joint moves stands where it did until something reads its place: when the joint goes first it stands there again, and
/// when it becomes the root first the others are placed from there (Roblox 0.751: tools/parity/probes/weld_places_late.luau,
/// weld_places_late_after.luau).
#[test]
fn a_part_a_joint_moved_goes_back_until_its_place_is_read() {
    check_play(
        r#"
        local function Pair()
            local A, B = Part("A", false), Part("B", false)
            A.Size, B.Size = Vector3.one * 4, Vector3.one * 2
            A.Position, B.Position = Vector3.new(0, 50, 0), Vector3.new(0, 50, 13)
            local Mark = Instance.new("Attachment")
            Mark.Parent = B
            local Weld = Instance.new("Weld")
            Weld.Part0, Weld.Part1, Weld.C0, Weld.Parent = A, B, CFrame.new(0, 0, 3), A
            return A, B, Weld, Mark
        end
        local Ends = {
            { "switched off", function(_, _, Weld) Weld.Enabled = false end, 0, 13 },
            { "destroyed", function(_, _, Weld) Weld:Destroy() end, 0, 13 },
            { "without its Part1", function(_, _, Weld) Weld.Part1 = nil end, 0, 13 },
            { "with A destroyed", function(A) A:Destroy() end, 0, 13 },
            { "with B taken out", function(_, B) B.Parent = nil end, 0, 13 },
            { "with B anchored", function(_, B) B.Anchored = true end, 10, 13 },
            { "with B first", function(_, B) B.RootPriority = 5 end, 10, 13 },
            { "with A anchored", function(A) A.Anchored = true end, 0, 3 },
        }
        local Reads = {
            { "nothing", function() end, false },
            { "A's place", function(A) return A.CFrame end, false },
            { "B's size", function(_, B) return B.Size end, false },
            { "B's place in its attachment's own frame", function(_, _, Mark) return Mark.CFrame end, false },
            { "a thread", function() task.spawn(function() end) end, false },
            { "B's CFrame", function(_, B) return B.CFrame end, true },
            { "B's Position", function(_, B) return B.Position end, true },
            { "B's pivot", function(_, B) return B:GetPivot() end, true },
            { "B's attachment's place", function(_, _, Mark) return Mark.WorldPosition end, true },
            { "a clone", function(_, B) return B:Clone() end, true },
            { "a ray elsewhere", function() return workspace:Raycast(Vector3.yAxis * 900, Vector3.yAxis) end, true },
            { "a wait", function() task.wait() end, true },
        }
        for _, End in Ends do
            for _, Read in Reads do
                local A, B, Weld, Mark = Pair()
                Read[2](A, B, Mark)
                End[2](A, B, Weld)
                local Name = `{End[1]}, {Read[1]} read`
                Is(A.Position.Z, if Read[3] then 0 else End[3], `A, {Name}`)
                Is(B.Position.Z, if Read[3] then 3 else End[4], `B, {Name}`)
                A:Destroy()
                B:Destroy()
            end
        end
        -- an assembly that has just been joined leaves its parts as unread, when its root's write moves it, as the joint did
        local A, B, Weld = Pair()
        local _ = B.CFrame
        A.CFrame += Vector3.new(0, 0, 100)
        Weld.Enabled = false
        Is(A.Position.Z, 100, "the root moved")
        Is(B.Position.Z, 3, "the other part did not")
        "#,
    );
}

/// A script moves a welded assembly and takes the weld out in the same frame: the parts stay where the move took them, read or not, on a
/// client and on a server. (Roblox 0.751, a client and a server alike, for a free A held for some frames; the ways not recorded, an
/// anchored A's most of all, are as r-engine had them before a joint's parts could stay unread.)
#[test]
fn a_moved_assemblys_parts_stay_when_their_weld_goes() {
    check_both(
        r#"
        local Far = Vector3.new(0, 0, 100)
        local function Pair(Anchored)
            local Whole = Instance.new("Model")
            local A, B = Part("A", Anchored), Part("B", false)
            A.Size, B.Size = Vector3.one * 4, Vector3.one * 2
            A.Position, B.Position = Vector3.new(0, 50, 0), Vector3.new(0, 50, 13)
            A.Parent, B.Parent = Whole, Whole
            Whole.PrimaryPart, Whole.Parent = A, workspace
            local Weld = Instance.new("Weld")
            Weld.Part0, Weld.Part1, Weld.C0, Weld.Parent = A, B, CFrame.new(0, 0, 3), A
            return { A = A, B = B, Whole = Whole, Weld = Weld }
        end
        local function Ray() workspace:Raycast(Vector3.yAxis * 900, Vector3.yAxis) end
        local Ways = {
            { "A's CFrame", function(Set) Set.A.CFrame += Far end },
            { "B's CFrame", function(Set) Set.B.CFrame += Far end },
            { "A's PivotTo", function(Set) Set.A:PivotTo(Set.A.CFrame + Far) end },
            { "the model's PivotTo", function(Set) Set.Whole:PivotTo(Set.Whole:GetPivot() + Far) end },
            { "BulkMoveTo", function(Set) workspace:BulkMoveTo({ Set.A }, { Set.A.CFrame + Far }) end },
        }
        local Ends = {
            { "switched off", function(Set) Set.Weld.Enabled = false end },
            { "taken out", function(Set) Set.Weld.Parent = nil end },
            { "destroyed", function(Set) Set.Weld:Destroy() end },
            { "B anchored", function(Set) Set.B.Anchored = true end },
            { "B first", function(Set) Set.B.RootPriority = 5 end },
        }
        for _, Anchored in { false, true } do
            for _, Held in { "some frames", "since a ray" } do
                local Sets = {}
                for Index in Ways do
                    Sets[Index] = {}
                    for Last in Ends do Sets[Index][Last] = Pair(Anchored) end
                end
                if Held == "some frames" then
                    task.wait()
                    task.wait()
                else
                    Ray()
                end
                for Index, Way in Ways do
                    for Last, End in Ends do
                        local Set = Sets[Index][Last]
                        Way[2](Set)
                        End[2](Set)
                        local Name = `{Way[1]}, {End[1]}, held {Held}, A anchored {Anchored}`
                        Is(Set.A.Position.Z, 100, `A, {Name}`)
                        Is(Set.B.Position.Z, 103, `B, {Name}`)
                    end
                end
            end
        end
        -- what is written before the move, and leaves the assembly as it is
        for _, Case in {
            { "B's Color", function(Set) Set.B.Color = Color3.new(1, 0, 0) end, 103 },
            { "B's Material", function(Set) Set.B.Material = Enum.Material.Ice end, 103 },
            { "C0", function(Set) Set.Weld.C0 = CFrame.new(0, 0, 5) end, 105 },
            { "B's Position", function(Set) Set.B.Position += Vector3.zAxis * 2 end, 105 },
        } do
            local Set = Pair()
            Ray()
            Case[2](Set)
            Set.A.CFrame += Far
            Set.Weld.Enabled = false
            Is(Set.B.Position.Z, Case[3], `B, {Case[1]} written before the move`)
        end
        "#,
    );
}

/// What takes an assembly apart, so that a part goes back once its joint does, and what mends it (Roblox 0.751, a client and a server
/// alike: tools/parity/probes/weld_places_settled.luau, weld_places_changed.luau).
#[test]
fn a_changed_assemblys_parts_go_back_until_all_are_read() {
    check_both(
        r#"
        local function Another(Set)
            local D, Weld = Part("D", false), Instance.new("Weld")
            D.Size, D.Position = Vector3.one, Vector3.new(0, 50, 60)
            Weld.Part0, Weld.Part1, Weld.C0, Weld.Parent = Set.A, D, CFrame.new(0, 5, 0), Set.A
            return Weld
        end
        local function Ray() workspace:Raycast(Vector3.yAxis * 900, Vector3.yAxis) end
        for _, Case in {
            { "nothing", function() end, 103 },
            { "the joint off and on", function(Set) Set.Weld.Enabled = false Set.Weld.Enabled = true end, 3 },
            { "another part joined", function(Set) Another(Set) end, 3 },
            { "another part joined and freed", function(Set) Another(Set):Destroy() end, 3 },
            { "another part joined, B read", function(Set) Another(Set) return Set.B.CFrame end, 3 },
            { "another part joined, a ray", function(Set) Another(Set) Ray() end, 103 },
            { "A anchored", function(Set) Set.A.Anchored = true end, 3 },
            { "A's Size", function(Set) Set.A.Size = Vector3.one * 5 end, 3 },
            { "B's Massless", function(Set) Set.B.Massless = true end, 3 },
            { "B's Massless as it is", function(Set) Set.B.Massless = false end, 103 },
            { "A's RootPriority", function(Set) Set.A.RootPriority = 5 end, 3 },
        } do
            local A, B = Part("A", false), Part("B", false)
            A.Size, B.Size = Vector3.one * 4, Vector3.one * 2
            A.Position, B.Position = Vector3.new(0, 50, 0), Vector3.new(0, 50, 13)
            local Weld = Instance.new("Weld")
            Weld.Part0, Weld.Part1, Weld.C0, Weld.Parent = A, B, CFrame.new(0, 0, 3), A
            Ray()
            local Set = { A = A, B = B, Weld = Weld }
            Case[2](Set)
            A.CFrame += Vector3.new(0, 0, 100)
            Weld.Enabled = false
            Is(A.Position.Z, 100, `A, {Case[1]}`)
            Is(B.Position.Z, Case[3], `B, {Case[1]}`)
        end
        "#,
    );
}

/// Reading one part of a new assembly places it and the parts between it and the root, and no other; Model:PivotTo reads its PrimaryPart
/// after the move, and with no PrimaryPart and no pivot of its own each of its parts before it (Roblox 0.751, a client and a server
/// alike: tools/parity/probes/weld_places_chain.luau, weld_places_pivots.luau).
#[test]
fn a_read_part_is_placed_with_those_it_hangs_from() {
    check_both(
        r#"
        local function Tree(Above, Parent)
            local Parts, Joints = {}, {}
            for Index = 1, #Above do
                local Made = Instance.new("Part")
                Made.Size, Made.Position, Made.Parent = Vector3.one * (if Index == 1 then 4 else 2), Vector3.new(0, 50, Index * 20), Parent
                Instance.new("Attachment").Parent = Made
                Parts[Index] = Made
            end
            for Index = 2, #Above do
                local Weld = Instance.new("Weld")
                Weld.Part0, Weld.Part1, Weld.C0, Weld.Parent = Parts[Above[Index]], Parts[Index], CFrame.new(0, 0, 3), Parts[1]
                Joints[Index - 1] = Weld
            end
            return Parts, Joints
        end
        for _, Case in {
            { "a chain", { 0, 1, 2, 3, 4 }, { "----", "2---", "23--", "234-", "2345" } },
            { "two arms", { 0, 1, 2, 1, 4 }, { "----", "2---", "23--", "--4-", "--45" } },
        } do
            for _, Read in {
                { "CFrame", function(Part) return Part.CFrame end },
                { "WorldPosition", function(Part) return Part.Attachment.WorldPosition end },
                { "Clone", function(Part) return Part:Clone() end },
            } do
                for Which = 1, 5 do
                    local Parts, Joints = Tree(Case[2], workspace)
                    Read[2](Parts[Which])
                    for Index = 4, 1, -1 do Joints[Index].Enabled = false end
                    local Placed = ""
                    for Index = 2, 5 do Placed ..= if Parts[Index].Position.Z == Index * 20 then "-" else tostring(Index) end
                    Is(Placed, Case[3][Which], `{Case[1]}, {Read[1]} of part {Which}`)
                end
            end
        end
        -- (the PrimaryPart; where A and B are then. With none, the box about A at 20 and B at 23 goes from 21.5 to 130, A with it)
        for _, Case in { { 1, 120, 40 }, { 2, 137, 140 }, { false, 128.5, 23 } } do
            local Whole = Instance.new("Model")
            Whole.Parent = workspace
            local Parts, Joints
            do
                local A, B = Instance.new("Part"), Instance.new("Part")
                A.Size, B.Size = Vector3.one * 4, Vector3.one * 4
                A.Position, B.Position = Vector3.new(0, 50, 20), Vector3.new(0, 50, 40)
                A.Parent, B.Parent = Whole, Whole
                A.RootPriority = 1
                Parts = { A, B }
            end
            Whole.PrimaryPart = if Case[1] then Parts[Case[1]] else nil
            local Target = Whole:GetPivot() + Vector3.new(0, 0, 100)
            local Weld = Instance.new("Weld")
            Weld.Part0, Weld.Part1, Weld.C0, Weld.Parent = Parts[1], Parts[2], CFrame.new(0, 0, 3), Parts[1]
            Whole:PivotTo(Target)
            Weld.Enabled = false
            Is(Parts[1].Position.Z, Case[2], `A after PivotTo, PrimaryPart {Case[1]}`)
            Is(Parts[2].Position.Z, Case[3], `B after PivotTo, PrimaryPart {Case[1]}`)
        end
        "#,
    );
}

/// A WeldConstraint holds its parts as they stand when it first links them in the world, wherever it got them and whatever moved them
/// since; from then on it keeps that offset, out of the world and in a clone too (Roblox 0.751, a client and a server alike:
/// tools/parity/probes/weld_constraint_enters.luau, weld_cycle_enters.luau).
#[test]
fn a_weldconstraint_takes_its_offset_as_it_enters() {
    check_both(
        r#"
        local Storage = game:GetService("ReplicatedStorage")
        local Far = Vector3.zAxis * 5
        local function Made(Home)
            local M = Instance.new("Model")
            M.Parent = Home
            local A, B, Joint = Part("A", false, Vector3.one * 4, "none"), Part("B", false, Vector3.one * 2, "none"), Instance.new("WeldConstraint")
            A.Position, B.Position = Vector3.new(0, 100, 0), Vector3.new(0, 100, 3)
            A.Parent, B.Parent = M, M
            Joint.Part0, Joint.Part1, Joint.Parent = A, B, A
            return M, A, B, Joint
        end
        local function Check(Name, A, B, Want)
            Is(B.Position.Z - A.Position.Z, Want, `{Name}, as it enters`)
            A.CFrame += Vector3.xAxis * 10
            Is(B.Position.Z - A.Position.Z, Want, `{Name}, with A moved`)
            Is(B.Position.X, A.Position.X, `{Name}, along with A`)
        end
        for _, Home in { "nowhere", "in storage" } do
            local M, A, B = Made(if Home == "nowhere" then nil else Storage)
            B.Position += Far
            M.Parent = workspace
            Check(`a model made {Home}, B moved`, A, B, 8)
            M, A, B = Made(if Home == "nowhere" then nil else Storage)
            M:PivotTo(M:GetPivot() + Far)
            M.Parent = workspace
            Check(`a model made {Home}, moved whole`, A, B, 3)
            M, A, B = Made(if Home == "nowhere" then nil else Storage)
            local Copy = M:Clone()
            Copy.B.Position += Far
            Copy.Parent = workspace
            Check(`a clone of a model made {Home}, its B moved`, Copy.A, Copy.B, 8)
        end
        -- one that has held its parts
        for _, Case in {
            { "the constraint out", function(M, A, B, Joint) Joint.Parent = nil B.Position += Far Joint.Parent = A end },
            { "the model out", function(M, A, B) M.Parent = nil B.Position += Far M.Parent = workspace end },
            { "B out", function(M, A, B) B.Parent = nil B.Position += Far B.Parent = M end },
        } do
            local M, A, B, Joint = Made(workspace)
            Case[2](M, A, B, Joint)
            Check(`held, {Case[1]}, B moved, in`, A, B, 3)
        end
        local M = Made(workspace)
        local Copy = M:Clone()
        Copy.B.Position += Far
        Copy.Parent = workspace
        Check("a clone of one that held its parts, its B moved", Copy.A, Copy.B, 3)
        -- off as it gets its parts
        local A, B, Joint = Part("A", false, Vector3.one * 4), Part("B", false, Vector3.one * 2), Instance.new("WeldConstraint")
        A.Position, B.Position = Vector3.new(0, 100, 0), Vector3.new(0, 100, 3)
        Joint.Enabled = false
        Joint.Part0, Joint.Part1, Joint.Parent = A, B, A
        B.Position += Far
        Joint.Enabled = true
        Check("off, B moved, on", A, B, 8)
        "#,
    );
}

/// A write while a joint holds an unread part: B's own CFrame write moves the root along and leaves B where the joint held it, a
/// BulkMoveTo of B leaves both, the model's PivotTo keeps B where it stood before the joint, and MoveTo, TranslateBy and a ScaleTo read
/// every part; a ScaleTo to the same scale reads none, a model's pivot without a PrimaryPart every one (Roblox 0.751, a server:
/// tools/parity/probes/weld_places_late_moves.luau).
#[test]
fn writes_to_a_part_a_joint_holds_leave_it_unread() {
    check_play(
        r#"
        local function Pair(NoPrimary)
            local Whole = Instance.new("Model")
            local A, B = Part("A", false), Part("B", false)
            A.Size, B.Size = Vector3.one * 4, Vector3.one * 2
            A.Position, B.Position = Vector3.new(0, 50, 0), Vector3.new(0, 50, 13)
            A.Parent, B.Parent = Whole, Whole
            Whole.PrimaryPart = if NoPrimary then nil else A
            Whole.Parent = workspace
            local Weld = Instance.new("Weld")
            Weld.Part0, Weld.Part1, Weld.C0, Weld.Parent = A, B, CFrame.new(0, 0, 3), A
            return A, B, Whole, Weld
        end
        local To = CFrame.new(0, 50, 200)
        -- (what is done; A and B once the joint is off after it; A and B once B is anchored after it)
        for _, Case in {
            { "B's CFrame", function(_, B) B.CFrame = To end, 197, 3, 0, 3 },
            { "B in bulk", function(_, B) workspace:BulkMoveTo({ B }, { To }) end, 0, 3, 0, 3 },
            { "B's PivotTo", function(_, B) B:PivotTo(To) end, 197, 3, 0, 3 },
            { "both in bulk", function(A, B) workspace:BulkMoveTo({ A, B }, { To, CFrame.new(0, 50, 230) }) end, 200, 203, 200, 203 },
            { "both in bulk, B first", function(A, B) workspace:BulkMoveTo({ B, A }, { CFrame.new(0, 50, 230), To }) end, 200, 3, 0, 3 },
            { "the model's PivotTo", function(_, _, Whole) Whole:PivotTo(To) end, 200, 13, 10, 13 },
            { "MoveTo", function(_, _, Whole) Whole:MoveTo(To.Position) end, 200, 203, 200, 203 },
            { "TranslateBy", function(_, _, Whole) Whole:TranslateBy(Vector3.new(0, 0, 200)) end, 200, 203, 200, 203 },
            { "ScaleTo", function(_, _, Whole) Whole:ScaleTo(2) end, 0, 6, 0, 6 },
            { "ScaleTo the same", function(_, _, Whole) Whole:ScaleTo(1) end, 0, 13, 10, 13 },
        } do
            local A, B, Whole, Weld = Pair()
            Case[2](A, B, Whole)
            Weld.Enabled = false
            Is(A.Position.Z, Case[3], `A, {Case[1]}, switched off`)
            Is(B.Position.Z, Case[4], `B, {Case[1]}, switched off`)
            Whole:Destroy()
            A, B, Whole = Pair()
            Case[2](A, B, Whole)
            B.Anchored = true
            Is(A.Position.Z, Case[5], `A, {Case[1]}, B anchored`)
            Is(B.Position.Z, Case[6], `B, {Case[1]}, B anchored`)
            Whole:Destroy()
        end
        for _, Read in {
            { "GetPivot", function(Whole) return Whole:GetPivot() end, 0, 3 },
            { "WorldPivot", function(Whole) return Whole.WorldPivot end, 0, 3 },
            { "GetScale", function(Whole) return Whole:GetScale() end, 10, 13 },
        } do
            local A, B, Whole = Pair(true)
            Read[2](Whole)
            B.Anchored = true
            Is(A.Position.Z, Read[3], `A, {Read[1]}`)
            Is(B.Position.Z, Read[4], `B, {Read[1]}`)
            Whole:Destroy()
        end
        "#,
    );
}

/// A server's resumption point places what joints moved when it opens, and nothing does between the threads, rounds and timers inside it.
/// A client's places nothing, but the simulation step does, and a part it has drawn is placed at once.
#[test]
fn joined_parts_are_placed_between_resumption_points() {
    check_both(
        r#"
        local RunService = game:GetService("RunService")
        local function Later(Label, Between, OnServer, OnClient)
            local WantA = if RunService:IsServer() then OnServer else OnClient
            local WantB = WantA + 3
            local A, B = Part("A", false), Part("B", false)
            A.Size, B.Size = Vector3.one * 4, Vector3.one * 2
            A.Position, B.Position = Vector3.new(0, 50, 0), Vector3.new(0, 50, 13)
            Between(function()
                local Weld = Instance.new("Weld")
                Weld.Part0, Weld.Part1, Weld.C0, Weld.Parent = A, B, CFrame.new(0, 0, 3), A
            end, function()
                B.Anchored = true
            end)
            for _ = 1, 4 do
                task.wait()
            end
            Is(A.Position.Z, WantA, `A, {Label}`)
            Is(B.Position.Z, WantB, `B, {Label}`)
            A:Destroy()
            B:Destroy()
        end
        Later("before a defer, in it", function(Join, Anchor) Join() task.defer(Anchor) end, 0, 10)
        Later("two defers on", function(Join, Anchor) task.defer(function() Join() task.defer(function() task.defer(Anchor) end) end) end, 10, 10)
        Later("a handler of Heartbeat and what it defers", function(Join, Anchor) RunService.Heartbeat:Once(function() Join() task.defer(Anchor) end) end, 10, 10)
        Later("two timers", function(Join, Anchor) task.delay(0, Join) task.delay(0, Anchor) end, 10, 0)
        Later("PostSimulation and a timer", function(Join, Anchor)
            RunService.PreSimulation:Once(function()
                task.delay(0, Anchor)
                RunService.PostSimulation:Once(Join)
            end)
        end, 10, 0)
        Later("a timer and what it defers", function(Join, Anchor) task.delay(0, function() Join() task.defer(Anchor) end) end, 0, 0)
        Later("PostSimulation and Heartbeat", function(Join, Anchor)
            RunService.PostSimulation:Once(function() Join() RunService.Heartbeat:Once(Anchor) end)
        end, 0, 0)
        "#,
    );
}

/// A client places a part at once when a joint moves it and the client has drawn it, under another parent since or not; a write to another
/// Material places a part on both sides (Studio 0.751: tools/parity/probes/weld_places_drawn.luau).
#[test]
fn a_client_places_the_parts_it_has_drawn() {
    check_both(
        r#"
        local Server = game:GetService("RunService"):IsServer()
        local function Case(Label, Made, Waits, Between, OnServer, OnClient)
            local A, B = Part("A", false, nil, "none"), Part("B", false, nil, "none")
            A.Size, B.Size = Vector3.one * 4, Vector3.one * 2
            A.Position, B.Position = Vector3.new(0, 50, 0), Vector3.new(0, 50, 13)
            if Made then
                A.Parent, B.Parent = workspace, workspace
            end
            for _ = 1, Waits do
                task.wait()
            end
            if not Made then
                A.Parent, B.Parent = workspace, workspace
            end
            local Written = Between(A, B)
            local Weld = Instance.new("Weld")
            Weld.Part0, Weld.Part1, Weld.C0, Weld.Parent = A, B, CFrame.new(0, 0, 3), A
            if Written then
                B.Material = Written
            end
            B.Anchored = true
            local Want = if Server then OnServer else OnClient
            Is(A.Position.Z, Want, `A, {Label}`)
            Is(B.Position.Z, Want + 3, `B, {Label}`)
            A:Destroy()
            B:Destroy()
        end
        local function Nothing() end
        Case("new, before the place's first joint", true, 0, Nothing, 10, 10)
        Case("new", true, 0, Nothing, 10, 10)
        Case("drawn", true, 3, Nothing, 10, 0)
        Case("made before, parented now", false, 3, Nothing, 10, 10)
        Case("taken out and put back", true, 3, function(A, B)
            A.Parent, B.Parent = nil, nil
            A.Parent, B.Parent = workspace, workspace
        end, 10, 0)
        Case("moved to a new folder", true, 3, function(A, B)
            local Folder = Instance.new("Folder")
            Folder.Parent = workspace
            A.Parent, B.Parent = Folder, Folder
        end, 10, 0)
        Case("new, another Material written", true, 0, function() return Enum.Material.Ice end, 0, 0)
        Case("new, its Material written", true, 0, function(_, B) return B.Material end, 10, 10)
        "#,
    );
}

/// A client that shows its frames places a part it has drawn whatever moves it: a joint, a C0 write, its root's move in an assembly that
/// has changed. One that shows none (client_profile.rs `Device::draws`) leaves it where it stood until something reads its place, as a
/// server does (Roblox 0.751: tools/parity/probes/weld_places_changed_drawn.luau and weld_places_changed.luau).
#[test]
fn a_drawn_part_is_placed_whatever_moves_it() {
    for draws in [true, false] {
        let profile = crate::client_profile::ClientProfile::parse(&format!(r#"{{"device":{{"draws":{draws}}}}}"#)).expect("a profile");
        let engine = Engine::new(Options { mode: "play".into(), profile, ..Options::default() }).expect("engine");
        let lua = Lua::new().expect("VM");
        engine_lua::start(&lua, &engine).expect("start");
        run(&lua, &engine, &format!("{HELPERS}\nlocal Draws = {draws}\n{}", r#"
        local Far = Vector3.new(0, 0, 100)
        local function Another(Set)
            local D, Weld = Part("D", false), Instance.new("Weld")
            D.Size, D.Position = Vector3.one, Vector3.new(0, 50, 60)
            Weld.Part0, Weld.Part1, Weld.C0, Weld.Parent = Set.A, D, CFrame.new(0, 5, 0), Set.A
        end
        local function Move(Set) Set.A.CFrame += Far end
        local function Hold(Set)
            local Weld = Instance.new("Weld")
            Weld.Part0, Weld.Part1, Weld.C0, Weld.Parent = Set.A, Set.B, CFrame.new(0, 0, 3), Set.A
            Set.Weld = Weld
        end
        local function C0(Set) Set.Weld.C0 = CFrame.new(0, 0, 5) end
        -- (held for some frames or joined now; what is done; B then, drawn and not)
        for _, Case in {
            { "moved", true, { Move }, 103, 103 },
            { "another joined, moved", true, { Another, Move }, 103, 3 },
            { "another joined, moved twice", true, { Another, Move, Move }, 203, 3 },
            { "another joined, C0", true, { Another, C0 }, 5, 3 },
            { "another joined, C0, moved", true, { Another, C0, Move }, 105, 3 },
            { "joined", false, { Hold }, 3, 13 },
            { "joined, moved", false, { Hold, Move }, 103, 13 },
            { "joined, C0", false, { Hold, C0 }, 5, 13 },
            { "joined, C0, moved", false, { Hold, C0, Move }, 105, 13 },
        } do
            local Set = { A = Part("A", false), B = Part("B", false) }
            Set.A.Size, Set.B.Size = Vector3.one * 4, Vector3.one * 2
            Set.A.Position, Set.B.Position = Vector3.new(0, 50, 0), Vector3.new(0, 50, 13)
            if Case[2] then Hold(Set) end
            for _ = 1, 4 do task.wait() end
            for _, Do in Case[3] do Do(Set) end
            Set.Weld.Enabled = false
            Is(Set.B.Position.Z, if Draws then Case[4] else Case[5], `B, {Case[1]}, drawn {Draws}`)
            Set.A:Destroy()
            Set.B:Destroy()
        end
        "#));
    }
}

/// A motor's C0 write in a built assembly moves its part once something reads that part, comes to a grid cell the assembly was filed in,
/// or moves the assembly: whatever the client draws, and on a server (Roblox 0.751: tools/parity/probes/weld_places_motors.luau and
/// weld_places_motors_drawn.luau).
#[test]
fn a_motors_offset_waits_for_a_read() {
    for (draws, server) in [(true, false), (false, false), (false, true)] {
        let profile = crate::client_profile::ClientProfile::parse(&format!(r#"{{"device":{{"draws":{draws}}}}}"#)).expect("a profile");
        let run_context = if server { crate::RunContext::Server } else { crate::RunContext::Client };
        let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context, local_player: !server, profile, ..Options::default() }).expect("engine");
        let lua = Lua::new().expect("VM");
        engine_lua::start(&lua, &engine).expect("start");
        run(&lua, &engine, &format!("{HELPERS}\nlocal Draws, Side = {draws}, 'server {server}, drawn {draws}'\n{}", r#"
        local function Seen(Name, Anchored)
            local Made = Part(Name, Anchored)
            Made.CanCollide, Made.CanQuery = true, true
            return Made
        end
        local function Ray(Z)
            local Hit = workspace:Raycast(Vector3.new(0, 60, Z), Vector3.yAxis * -20)
            return if Hit then Hit.Instance.Name else "nothing"
        end
        local function Fall(Z)
            local Ball = Seen("Ball", false)
            Ball.Position, Ball.AssemblyLinearVelocity = Vector3.new(0, 56, Z), Vector3.yAxis * -20
            for _ = 1, 45 do task.wait() end
            local Y = Ball.Position.Y
            Ball:Destroy()
            return if Y < 47 then "falls past" else "meets it"
        end
        local function Write(Set) Set.J.C0 += Vector3.zAxis * 7 end
        local function Off(Set) Set.J.Enabled = false end
        local function Join(Set)
            local D, Weld = Seen("D", false), Instance.new("Weld")
            D.Position = Vector3.new(0, 50, -4)
            Weld.Part0, Weld.Part1, Weld.C0, Weld.Parent = Set.A, D, CFrame.new(0, 0, -4), Set.A
            Set.D = D
        end
        for _, Kind in { "Motor", "Motor6D" } do
            for Name, Case in {
                ["written"] = { function() end, 3 },
                ["A read"] = { function(Set) return Set.A.Position end, 3 },
                ["B read"] = { function(Set) return Set.B.Position end, 10 },
                ["ten frames"] = { function() for _ = 1, 10 do task.wait() end end, 3 },
                ["a ray at the new place"] = { function() Is(Ray(10), "nothing", "the new place") end, 3 },
                ["a ray in the old cell"] = { function() Is(Ray(7.5), "nothing", "beside the old place") end, 10 },
                ["a ray at both"] = { function() Is(Ray(3), "nothing", "the old place") Is(Ray(10), "B", "the new place, read") end, 10 },
                ["B read, a ray at both"] = { function(Set)
                    local _ = Set.B.Position
                    Is(Ray(10), "B", "the new place, B read")
                    Is(Ray(3), "nothing", "the old place, B read")
                end, 10 },
                ["boxes at both"] = { function()
                    Is(#workspace:GetPartBoundsInBox(CFrame.new(0, 50, 10), Vector3.one), 0, "a box at the new place")
                    Is(#workspace:GetPartBoundsInBox(CFrame.new(0, 50, 3.5), Vector3.one * 0.5), 0, "a box at the old place")
                    Is(#workspace:GetPartBoundsInBox(CFrame.new(0, 50, 10), Vector3.one), 1, "a box at the new place, read")
                end, 10 },
                ["a ball over the new place"] = { function() Is(Fall(10), "falls past", "a ball over the new place") end, 3 },
                ["a ball over the old place"] = { function() Is(Fall(3), "falls past", "a ball over the old place") end, 10 },
                ["B read, a ball over the new place"] = { function(Set)
                    local _ = Set.B.Position
                    Is(Fall(10), "meets it", "a ball over the new place, B read")
                end, 10 },
                ["A moved"] = { function(Set)
                    Set.A.CFrame += Vector3.zAxis * 100
                    Is(Ray(110), "B", "the place it was carried to")
                end, 110 },
                ["D joined"] = { function() end, 3, Join },
                ["D joined, a query elsewhere"] = { function() Ray(400) end, 10, Join },
                ["D joined after, a query elsewhere"] = { function(Set) Join(Set) Ray(400) end, 10 },
                ["D joined, ten frames"] = { function() for _ = 1, 10 do task.wait() end end, 10, Join },
                ["D joined, A moved"] = { function(Set) Set.A.CFrame += Vector3.zAxis * 100 end, if Draws then 110 else 3, Join },
                ["the assembly gone"] = { function(Set)
                    Set.B:Destroy()
                    local Next = Seen("Next", true)
                    Next.Size, Next.Position = Vector3.one * 2, Vector3.new(0, 50, 10)
                    Is(Ray(10), "Next", "a part made after it")
                    Next:Destroy()
                end },
            } do
                local Set = { A = Seen("A", true), B = Seen("B", false), J = Instance.new(Kind) }
                Set.A.Size, Set.B.Size = Vector3.one * 4, Vector3.one * 2
                Set.A.Position, Set.B.Position = Vector3.new(0, 50, 0), Vector3.new(0, 50, 3)
                Set.J.Part0, Set.J.Part1, Set.J.C0, Set.J.Parent = Set.A, Set.B, CFrame.new(0, 0, 3), Set.A
                for _ = 1, 4 do task.wait() end
                if Case[3] then Case[3](Set) end
                Write(Set)
                Case[1](Set)
                if Case[2] then
                    Off(Set)
                    Is(Set.B.Position.Z, Case[2], `B, {Kind}, {Name}, {Side}`)
                end
                Set.A:Destroy()
                Set.B:Destroy()
                if Set.D then Set.D:Destroy() end
            end
        end
        "#));
    }
}

/// A Motor holds the DesiredAngle it has over a write near it, a Motor6D one nearer still; a write that is taken fires CurrentAngle's
/// events too, SetDesiredAngle those alone; a clone starts at 0 (Studio 0.751: tools/parity/probes/motor_goal_writes.luau,
/// motor_goal_signals.luau).
#[test]
fn a_motor_takes_a_new_goal_and_says_so() {
    check_play(
        r#"
        for _, Case in { { "Motor", 0, 0.0361, 0.0362 }, { "Motor", 1, 1.0723, 1.0724 }, { "Motor", 1, 0.9326, 0.9325 }, { "Motor6D", 0, 0.0009, 0.0011 }, { "Motor6D", 1, 1.0009, 1.0011 } } do
            local Class, From, Near, Far = table.unpack(Case)
            local Motor = Instance.new(Class)
            Motor.DesiredAngle = From
            Motor.DesiredAngle = Near
            Is(Motor.DesiredAngle, From, `{Class} from {From} holds over {Near}`)
            Motor.DesiredAngle = Far
            Is(math.abs(Motor.DesiredAngle - Far) < 1e-6, true, `{Class} from {From} takes {Far}`)
        end
        for _, Class in { "Motor", "Motor6D" } do
            local Motor = Instance.new(Class)
            local Fired = {}
            Motor.Changed:Connect(function(Name) table.insert(Fired, Name) end)
            local function Said(Want, Label)
                task.wait()
                Is(table.concat(Fired, " "), Want, `{Class} {Label}`)
                table.clear(Fired)
            end
            Motor.DesiredAngle = 0.5
            Said("DesiredAngle CurrentAngle", "a new goal")
            Motor.DesiredAngle = 0.5
            Said("", "the same goal")
            Motor:SetDesiredAngle(1.5)
            Is(Motor.DesiredAngle, 1.5, "SetDesiredAngle")
            Said("CurrentAngle", "SetDesiredAngle")
            Motor.CurrentAngle = 0.25
            Said("CurrentAngle", "an angle of its own")
            Motor.DesiredAngle = math.huge
            Is(Motor.DesiredAngle, math.huge, "an infinite goal")
            local Copy = Motor:Clone()
            Is(Copy.CurrentAngle, 0, "a clone's angle")
            Is(Copy.DesiredAngle, math.huge, "a clone's goal")
            Is(Motor.CurrentAngle, 0.25, "the original's angle")
        end
        "#,
    );
}

/// An active constraint makes one mechanism of the assemblies it holds together: the best ranked part of them all is its root, and
/// every other free assembly shows the part the mechanism's tree enters it at. Each line is a Studio 0.751 play client's and its
/// server's answer (tools/parity/probes/part_walk_constraints.luau, studio_joint_membership.luau).
#[test]
fn a_constraint_roots_an_assembly_at_the_part_it_enters() {
    check_play(
        r#"
        local function Hold(Kind, A, B)
            local Made = Instance.new(Kind)
            local A0, A1 = Instance.new("Attachment"), Instance.new("Attachment")
            A0.Parent, A1.Parent = A, B
            Made.Attachment0, Made.Attachment1 = A0, A1
            Made.Parent = A
            return Made
        end
        -- (parts in the order they are made: "*" anchored, "+" bigger)
        local function Make(Parts)
            local By = {}
            for Text in string.gmatch(Parts, "%S+") do
                local Name = string.sub(Text, 1, 1)
                By[Name] = Part(Name, string.find(Text, "*", 1, true) ~= nil, if string.find(Text, "+", 1, true) then Vector3.new(3, 3, 3) else nil)
            end
            return By
        end
        local P = Make("A B C")
        local Hinge = Hold("HingeConstraint", P.A, P.C)
        Join("WeldConstraint", P.A, P.B)
        Is(P.B.AssemblyRootPart.Name, "A", "the hinge's part, not the later made one")
        Is(P.B:GetRootPart().Name, "A", "GetRootPart")
        Is(P.C.AssemblyRootPart.Name, "C", "the part outside")
        Is(Names(P.B:GetConnectedParts(true)), "A,B", "the walk starts there")
        Hinge.Enabled = false
        Is(P.A.AssemblyRootPart.Name, "B", "switched off")
        Is(Names(P.A:GetConnectedParts(true)), "B,A", "the walk, switched off")
        Hinge.Enabled = true
        Is(P.B.AssemblyRootPart.Name, "A", "and on again")
        P = Make("A+ B C")
        Hold("HingeConstraint", P.B, P.C)
        Join("WeldConstraint", P.A, P.B)
        Is(P.B.AssemblyRootPart.Name, "A", "the assembly with the mechanism's best part keeps it")
        P = Make("A B C*")
        Hold("RopeConstraint", P.A, P.C)
        Join("WeldConstraint", P.A, P.B)
        Is(P.B.AssemblyRootPart.Name, "A", "held to an anchored part")
        P = Make("A B C D")
        Join("WeldConstraint", P.A, P.B)
        Join("WeldConstraint", P.B, P.C)
        Hold("BallSocketConstraint", P.B, P.D)
        Is(P.A.AssemblyRootPart.Name, "B", "held by its middle")
        Is(Names(P.A:GetConnectedParts(true)), "B,C,A", "the middle's walk")
        P = Make("A B C D")
        Join("WeldConstraint", P.A, P.B)
        Join("WeldConstraint", P.C, P.D)
        Hold("HingeConstraint", P.B, P.C)
        Is(P.C.AssemblyRootPart.Name, "D", "the mechanism's root")
        Is(P.A.AssemblyRootPart.Name, "B", "entered from the other pair")
        -- through a second constraint: the tree goes on past the assembly it entered
        P = Make("A B C D E F")
        Join("WeldConstraint", P.A, P.B)
        Join("WeldConstraint", P.C, P.D)
        Hold("HingeConstraint", P.A, P.C)
        Hold("RodConstraint", P.D, P.E)
        Is(P.C.AssemblyRootPart.Name, "D", "entered by the rod")
        Is(P.B.AssemblyRootPart.Name, "A", "entered by the hinge past it")
        Is(P.F.AssemblyRootPart.Name, "F", "held by nothing")
        "#,
    );
}

/// A joint that left a part's list still names the part it led to, and an assembly's tree is grown from such joints too: one that is
/// freed by then ends there (r-engine's own rule: reading the tree must not look the part up).
#[test]
fn a_tree_grows_past_joints_to_parts_that_are_freed() {
    let (lua, engine) = start_play();
    run(
        &lua,
        &engine,
        &format!(
            "{HELPERS}\n{}",
            r#"
        local function Rope(A, B)
            local Made, A0, A1 = Instance.new("RopeConstraint"), Instance.new("Attachment"), Instance.new("Attachment")
            A0.Parent, A1.Parent = A, B
            Made.Attachment0, Made.Attachment1, Made.Length = A0, A1, 1000
            Made.Parent = A
            return Made
        end
        local A, D, C = Part("A"), Part("D"), Part("C")
        local AD = Join("WeldConstraint", A, D)
        local W = Join("Weld", A, D)
        Rope(A, C)
        for _ = 1, 2 do
            local Roped, Welded = Part("Roped"), Part("Welded", false, Vector3.one * 5)
            local Way, Held = Rope(A, Roped), Join("Weld", D, Welded)
            Way:Destroy()
            Held:Destroy()
            Roped:Destroy()
            Welded:Destroy()
        end
        _G.Read = function()
            return `{Names(A:GetConnectedParts(true))} {A.AssemblyRootPart} {AD.Active} {W.Active}`
        end
        _G.Before = _G.Read()
        "#
        ),
    );
    lua.gc_collect().unwrap();
    lua.gc_collect().unwrap();
    engine_lua::raw::collect(&lua, &engine).unwrap();
    run(&lua, &engine, r#"local Now = _G.Read() assert(Now == _G.Before, `{Now} once the parts are freed, {_G.Before} before`)"#);
}

/// The order a physics step keeps of an assembly's parts ([`super::walk_places`]) is worked out again as a part is freed whose weld left
/// the assembly before: X, its root until then, ranks last from there on, which moves B and C. It is GetConnectedParts(true)'s before
/// and after, and one that no joint ever named is freed without a new walk.
#[test]
fn the_kept_order_of_an_assembly_follows_the_freeing_of_a_part_that_left_it() {
    let (lua, engine) = start_play();
    run(&lua, &engine, &format!("{HELPERS}\n{}", r#"
        local X, A, B, C = Part("X"), Part("A"), Part("B"), Part("C")
        X.RootPriority, A.RootPriority = 10, 5
        local AX = Join("Weld", A, X)
        Join("Weld", A, B)
        Join("Weld", A, C)
        AX:Destroy()
        X.Parent = nil
        _G.X, _G.Lone = X, Part("Lone", false, nil, "none")
    "#));
    let free = |name: &str| {
        run(&lua, &engine, &format!("_G.{name} = nil"));
        lua.gc_collect().unwrap();
        lua.gc_collect().unwrap();
        assert!(engine_lua::raw::collect(&lua, &engine).unwrap() > 0, "{name} is not freed");
    };
    let look = || {
        let mut state = engine.state.borrow_mut();
        let root = state.dom.find_child(engine.world().workspace, b"A").unwrap();
        let walked = super::connected(&mut state, &engine.reflection, root, true);
        let places = super::walk_places(&state, &engine.reflection, root);
        let mut kept: Vec<_> = places.keys().copied().collect();
        kept.sort_by_key(|part| places[part]);
        assert_eq!(kept, walked);
        (places, walked)
    };
    let (before, listed) = look();
    free("Lone");
    assert!(Rc::ptr_eq(&before, &look().0), "worked out again for a part of no joint");
    free("X");
    assert_ne!(listed, look().1, "X's freeing changes nothing here");
}

/// GetRootPart is AssemblyRootPart; GetConnectedParts() the part and each of its joints' parts (one for each joint), GetConnectedParts(true)
/// a free assembly's tree from its root (joints touching the better ranked part first, then the newer; each part before its children,
/// the newest joint's child first) and a component holding an anchored part a stack walk from the part; outside every world the part
/// alone and an empty list. Each line is a 0.747 client's (and its server's) answer.
#[test]
fn connected_parts_list_and_walk_as_a_client_does() {
    check_play(
        r#"
        local Out = Part("Out", false, nil, "none")
        Is(Out:GetRootPart(), nil, "out root")
        Is(Names(Out:GetConnectedParts()), "Out", "out")
        Is(Names(Out:GetConnectedParts(true)), "", "out recursive")
        local A, B, C, D = Part("A"), Part("B"), Part("C"), Part("D")
        Join("Weld", A, B) Join("Weld", B, C) Join("Weld", C, D)
        Is(A:GetRootPart().Name, "D", "chain root")
        Is(Names(B:GetConnectedParts()), "B,A,C", "chain B")
        Is(Names(A:GetConnectedParts(true)), "D,C,B,A", "chain from A")
        Is(Names(A:GetConnectedParts(1)), "D,C,B,A", "a number is a flag")
        Raises(function() A:GetConnectedParts("x") end, "Unable to cast string to bool", "a string")
        Raises(function() A:GetConnectedParts({}) end, "Unable to cast Array to bool", "a table")
        Join("WeldConstraint", A, B, "AB2")
        Is(Names(A:GetConnectedParts()), "A,B,B", "two joints to one part")
        -- free graphs, H the biggest: rings drop their oldest joint not touching the root, squares the older of the two far ones
        local function Graph(Parts, Edges)
            local By = {}
            for Name in string.gmatch(Parts, "%S+") do
                By[Name] = Part(Name, false, if Name == "H" then Vector3.new(3, 3, 3) else nil)
            end
            for Pair in string.gmatch(Edges, "%S+") do
                Join("Weld", By[string.sub(Pair, 1, 1)], By[string.sub(Pair, 2, 2)])
            end
            return By
        end
        Is(Names(Graph("H A B C D E", "HA AB HC CD DE BE").H:GetConnectedParts(true)), "H,C,D,E,B,A", "ring")
        Is(Names(Graph("H A X B", "HA HB AX BX").H:GetConnectedParts(true)), "H,B,X,A", "square")
        Is(Names(Graph("H A X B", "HA HB BX AX").H:GetConnectedParts(true)), "H,B,A,X", "square, the far welds the other way")
        Is(Names(Graph("H A B C D", "HA HB BC BD DA").H:GetConnectedParts(true)), "H,B,C,A,D", "chord")
        Is(Names(Graph("H A B C D E F", "HA HB AC AD BE EF").A:GetConnectedParts(true)), "H,B,E,F,A,D,C", "tree")
        -- an anchored component: a stack walk from the part
        local X = Part("X", true)
        local XA, XB, XC, XD = Part("XA"), Part("XB"), Part("XC"), Part("XD")
        Join("Weld", X, XA) Join("Weld", X, XB) Join("Weld", XA, XC) Join("Weld", XB, XD)
        Is(Names(X:GetConnectedParts(true)), "X,XA,XB,XD,XC", "anchored tree from its root")
        Is(Names(XC:GetConnectedParts(true)), "XC,XA,X,XB,XD", "anchored tree from a leaf")
        "#,
    );
}

/// GetJoints is the part's one list of active joints: a joint goes to its end when it becomes active and leaves by the last one
/// taking its place; disabled ones, ones outside the world or with Part1 nil, and WeldConstraints in JointsService are left out.
#[test]
fn get_joints_keeps_a_clients_list() {
    check_play(
        r#"
        local A, B, C, D = Part("A"), Part("B"), Part("C"), Part("D")
        local J1 = Join("Weld", A, B, "J1")
        local J2 = Join("WeldConstraint", A, D, "J2")
        local J3 = Join("Motor6D", C, A, "J3")
        local J4 = Join("Weld", A, C, "J4")
        Is(Names(A:GetJoints()), "J1,J2,J3,J4", "made")
        J1.Enabled = false
        Is(Names(A:GetJoints()), "J4,J2,J3", "the first disabled")
        Is(Names(A:GetConnectedParts()), "A,C,D,C", "its parts")
        J1.Enabled = true
        Is(Names(A:GetJoints()), "J4,J2,J3,J1", "enabled again")
        J2.Parent = game:GetService("JointsService")
        Is(Names(A:GetJoints()), "J4,J1,J3", "a WeldConstraint in JointsService")
        J4.Parent = game:GetService("JointsService")
        Is(Names(A:GetJoints()), "J4,J1,J3", "a Weld in JointsService keeps its place")
        local Rs = Instance.new("Weld")
        Rs.Part0, Rs.Part1, Rs.Parent = A, B, game:GetService("ReplicatedStorage")
        Is(Names(A:GetJoints()), "J4,J1,J3", "a weld out of the world")
        "#,
    );
}

/// JointInstance.Active and WeldConstraint.Active: an edge of the assembly's tree (the Weld kinds first, then WeldConstraint, Motor and
/// Motor6D, then the joints touching the better ranked part, then the one made last).
#[test]
fn active_marks_the_joints_of_an_assemblys_tree() {
    check_play(
        r#"
        local H, A, B, C = Part("H", false, Vector3.new(3, 3, 3)), Part("A"), Part("B"), Part("C")
        local HA, AB, BC, CH = Join("Weld", H, A), Join("Weld", A, B), Join("Weld", B, C), Join("Weld", C, H)
        Is(`{HA.Active} {AB.Active} {BC.Active} {CH.Active}`, "true false true true", "ring")
        HA.Enabled = false
        Is(`{HA.Active} {AB.Active} {BC.Active} {CH.Active}`, "false true true true", "ring cut")
        local P, Q = Part("P"), Part("Q")
        local W, WC, M6, Snap = Join("Weld", P, Q, "W"), Join("WeldConstraint", P, Q, "WC"), Join("Motor6D", Q, P, "M6"), Join("Snap", P, Q, "Snap")
        Is(`{W.Active} {WC.Active} {M6.Active} {Snap.Active}`, "false false false true", "parallel")
        Snap.Enabled = false
        W.Parent = nil
        Is(`{WC.Active} {M6.Active}`, "true false", "a WeldConstraint before a Motor6D")
        local X, U, Y = Part("X", true), Part("U"), Part("Y", true)
        local XU, UY = Join("Weld", X, U), Join("Weld", U, Y)
        Is(`{XU.Active} {UY.Active}`, "false true", "between two anchored parts")
        local Both = Join("Weld", X, Y)
        Is(Both.Active, false, "two anchored parts")
        local Loose = Instance.new("Weld")
        Is(Loose.Active, false, "a loose weld")
        "#,
    );
}

/// Of a square of welds the tree leaves out the one made first of the two that miss the root, whichever was given its parts,
/// parented or switched on last, in the Workspace or before its model comes in; a part's children keep the order they came to it in as
/// the tree grew and was turned round (Studio 0.751: tools/parity/probes/part_walk_ages.luau, three of its random graphs last).
#[test]
fn a_cycle_keeps_the_joint_made_last() {
    check_play(
        r#"
        local function Square(Placed, Making, Naming, Parenting, After)
            local Model, By, Welds = Instance.new("Model"), {}, {}
            for _, Letter in { "H", "A", "X", "B" } do
                By[Letter] = Part(Letter, false, if Letter == "H" then Vector3.new(3, 3, 3) else nil, Model)
            end
            if Placed then
                Model.Parent = workspace
            end
            for _, Pair in { "HA", "HB", Making[1], Making[2] } do
                Welds[Pair] = Instance.new("Weld")
            end
            for _, Pair in { "HA", "HB", Naming[1], Naming[2] } do
                Welds[Pair].Part0, Welds[Pair].Part1 = By[string.sub(Pair, 1, 1)], By[string.sub(Pair, 2, 2)]
            end
            for _, Pair in { "HA", "HB", Parenting[1], Parenting[2] } do
                Welds[Pair].Parent = By[string.sub(Pair, 1, 1)]
            end
            Model.Parent = workspace
            if After then
                After(Welds.AX, By)
            end
            return `{Names(By.H:GetConnectedParts(true))} {Welds.AX.Active} {Welds.BX.Active}`
        end
        local First, Second = { "AX", "BX" }, { "BX", "AX" }
        for _, Placed in { true, false } do
            for _, Naming in { First, Second } do
                for _, Parenting in { First, Second } do
                    Is(Square(Placed, First, Naming, Parenting), "H,B,X,A false true", "AX made first")
                    Is(Square(Placed, Second, Naming, Parenting), "H,B,A,X true false", "BX made first")
                end
            end
            Is(Square(Placed, First, First, First, function(Weld)
                Weld.Enabled = false
                Weld.Enabled = true
            end), "H,B,X,A false true", "off and on")
            Is(Square(Placed, First, First, First, function(Weld, By)
                Weld.Part0, Weld.Part1 = By.X, By.A
            end), "H,B,X,A false true", "turned round")
        end
        local function Graph(Letters, Pairs, Copied)
            local Model, By = Instance.new("Model"), {}
            for Letter in string.gmatch(Letters, ".") do
                By[Letter] = Part(Letter, false, if Letter == "H" then Vector3.new(3, 3, 3) else nil, Model)
            end
            for Pair in string.gmatch(Pairs, "%S+") do
                local Weld = Instance.new("Weld")
                Weld.Name = Pair
                Weld.Part0, Weld.Part1 = By[string.sub(Pair, 1, 1)], By[string.sub(Pair, 2, 2)]
                Weld.Parent = Weld.Part0
            end
            if Copied then
                Model = Model:Clone()
            end
            Model.Parent = workspace
            local Out = Names(Model.H:GetConnectedParts(true))
            for Pair in string.gmatch(Pairs, "%S+") do
                Out ..= if Model:FindFirstChild(Pair, true).Active then "" else " " .. Pair
            end
            return Out
        end
        Is(Graph("ECABDH", "DE CH EC DA BC AE"), "H,C,E,A,D,B DE", "graph 19")
        Is(Graph("CABDEFH", "CE HD CA FD AD BC BH"), "H,D,A,F,B,C,E CA", "graph 24")
        Is(Graph("CABDEFH", "CE HD CA FD AD BC BH", true), "H,B,C,E,D,F,A CA", "graph 24 cloned")
        Is(Graph("EAFCDHB", "DE EA FC DB FA FH"), "H,F,A,E,D,B,C", "graph 44")
        "#,
    );
}

/// An assembly's tree is kept as its joints come and go: a joint that leaves gives its place to one left out or lets go of the side it
/// held, one back in comes last, a part's last child takes the place of one that leaves it, and a constraint to a better part makes
/// that part's side the root's (Studio 0.751: three graphs of tools/parity/probes/part_walk_edits.luau and the lists of
/// rigid_constraints.luau).
#[test]
fn an_assemblys_tree_is_kept_as_its_joints_come_and_go() {
    check_play(
        r#"
        local function Graph(Letters, Pairs)
            local By, Welds, Edges = {}, {}, string.split(Pairs, " ")
            for Letter in string.gmatch(Letters, ".") do
                By[Letter] = Part(Letter, false, if Letter == "H" then Vector3.one * 3 else nil)
            end
            for _, Pair in Edges do
                Welds[Pair] = Join("Weld", By[string.sub(Pair, 1, 1)], By[string.sub(Pair, 2, 2)], Pair)
            end
            local function Walk()
                local Out = Names(By.H.AssemblyRootPart:GetConnectedParts(true))
                for _, Pair in Edges do
                    Out ..= if Welds[Pair].Active or not Welds[Pair].Enabled then "" else " " .. Pair
                end
                return Out
            end
            return By, Welds, Walk
        end
        local function Edited(Welds, Walk, Edits)
            for _, Edit in Edits do
                Welds[Edit[1]].Enabled = false
                Is(Walk(), Edit[2], `{Edit[1]} off`)
                Welds[Edit[1]].Enabled = true
                Is(Walk(), Edit[3], `{Edit[1]} on`)
            end
        end
        local _, Welds, Walk = Graph("EBCHDA", "CB DH BE HB CA EH")
        Is(Walk(), "H,E,B,C,A,D BE", "pair 2")
        Edited(Welds, Walk, {
            { "CB", "H,E,B,D BE", "H,E,B,C,A,D BE" },
            { "HB", "H,E,B,C,A,D", "H,B,C,A,E,D BE" },
            { "DH", "H,E,B,C,A BE", "H,D,E,B,C,A BE" },
            { "HB", "H,E,B,C,A,D", "H,B,C,A,E,D BE" },
            { "BE", "H,B,C,A,E,D", "H,B,C,A,E,D BE" },
        })
        local By
        By, Welds, Walk = Graph("CADHB", "AC CH CD HB")
        Is(Walk(), "H,B,C,D,A", "rod 1")
        local Big, Rod = Part("Z", false, Vector3.one * 5), Instance.new("RodConstraint")
        Rod.Attachment0, Rod.Attachment1 = Instance.new("Attachment"), Instance.new("Attachment")
        Rod.Attachment0.Parent, Rod.Attachment1.Parent = By.B, Big
        Rod.Parent = Big
        Is(Walk(), "B,H,C,D,A", "a rod to a bigger part")
        Edited(Welds, Walk, { { "AC", "B,H,C,D", "B,H,C,A,D" }, { "CD", "B,H,C,A", "B,H,C,D,A" } })
        Rod.Enabled = false
        Is(Walk(), "H,B,C,D,A", "the rod off")
        By, Welds, Walk = Graph("CADBH", "AC DH BD AD")
        Is(Walk(), "H,D,A,C,B", "rod 4")
        Edited(Welds, Walk, { { "BD", "H,D,A,C", "H,D,B,A,C" }, { "AD", "H,D,B", "H,D,A,C,B" }, { "DH", "H", "H,D,B,A,C" } })

        local P = Part("P", false)
        local Q, J = {}, {}
        for At = 1, 5 do
            Q[At] = Part("Q" .. At, false)
        end
        local function Link(Kind, Other, Name)
            local X = Instance.new(Kind)
            X.Name = Name
            if Kind == "Weld" then
                X.Part0, X.Part1 = P, Other
            else
                X.Attachment0, X.Attachment1 = Instance.new("Attachment"), Instance.new("Attachment")
                X.Attachment0.Parent, X.Attachment1.Parent = P, Other
                if Kind == "AnimationConstraint" then
                    X.IsKinematic = true
                end
            end
            X.Parent = Other
            table.insert(J, X)
            return X
        end
        local function Lists(Want, Case)
            local Out = `{Names(P:GetConnectedParts(true))} {P.AssemblyRootPart.Name}`
            for _, X in J do
                Out ..= if X.Active then "" else " " .. X.Name
            end
            Is(Out, Want, Case)
        end
        local W, A, R = Link("Weld", Q[1], "W1"), Link("AnimationConstraint", Q[2], "AC2"), Link("RigidConstraint", Q[3], "RC3")
        Link("Weld", Q[4], "W4")
        Lists("Q4,P,Q3,Q2,Q1 Q4", "lists made")
        A.IsKinematic = false
        Lists("Q4,P,Q3,Q1 Q4 AC2", "lists ac dynamic")
        A.IsKinematic = true
        Lists("Q4,P,Q2,Q3,Q1 Q4", "lists ac kinematic")
        A.Enabled = false
        Lists("Q4,P,Q3,Q1 Q4 AC2", "lists ac off")
        A.Enabled = true
        Lists("Q4,P,Q2,Q3,Q1 Q4", "lists ac on")
        local At = R.Attachment1
        R.Attachment1 = nil
        Lists("Q4,P,Q2,Q1 Q4 RC3", "lists rc no attachment1")
        R.Attachment1 = At
        Lists("Q4,P,Q3,Q2,Q1 Q4", "lists rc attachment1 back")
        local D = Link("AnimationConstraint", Q[5], "ACd5")
        D.IsKinematic = false
        W.Enabled = false
        W.Enabled = true
        Lists("P,Q1,Q3,Q2,Q4 P ACd5", "lists dynamic made")
        D.IsKinematic = true
        Lists("Q5,P,Q4,Q3,Q2,Q1 Q5", "lists dynamic kinematic")
        "#,
    );
}

/// The Model methods: GetModelCFrame and GetModelSize are the bounding box (about the pivot itself), a primary-less model's unset
/// pivot is oriented as the part covering the most ground, MoveTo and move keep the rotation and store the pivot measured, and a
/// second PivotTo to the same target changes nothing.
#[test]
fn model_methods_answer_as_a_client_does() {
    check_play(
        r#"
        local Turn1, Turn2 = CFrame.fromEulerAnglesXYZ(0.3, 0.5, 0.7), CFrame.fromEulerAnglesXYZ(-0.2, 1.1, 0.4)
        local function Model(Primary)
            local M = Instance.new("Model")
            local A = Part("A", true, Vector3.new(2, 4, 6), M)
            A.CFrame = CFrame.new(700, 60, 40) * Turn1
            local B = Part("B", true, Vector3.new(1, 1, 1), M)
            B.CFrame = CFrame.new(705, 62, 41)
            if Primary then
                M.PrimaryPart = A
            end
            M.Parent = workspace
            return M, A, B
        end
        local M, A, B = Model(true)
        Is(M:GetModelCFrame(), (M:GetBoundingBox()), "GetModelCFrame")
        Is(M:GetModelSize(), M:GetExtentsSize(), "GetModelSize")
        M:move(Vector3.new(710, 70, 50))
        Is(A.CFrame, CFrame.new(710, 70, 50) * Turn1.Rotation, "move keeps the rotation")
        Is(B.Position, Vector3.new(715, 72, 51), "the other part translated")
        local N, NA = Model(false)
        Is(N:GetPivot().Rotation, NA.CFrame.Rotation, "the unset pivot turned as the part covering the most ground")
        local Old = N:GetPivot().Position
        N:MoveTo(Old + Vector3.new(10, 0, 0))
        assert(N:GetPivot().Position:FuzzyEq(Old + Vector3.new(20, 0, 0), 1e-3), `an unset pivot moves twice: {N:GetPivot().Position}`)
        local Q = Instance.new("Model")
        local Wide = Part("Wide", true, Vector3.new(3, 3, 3), Q)
        Wide.CFrame = CFrame.new(800, 50, 40) * Turn1
        local Big = Part("Big", true, Vector3.new(4, 4, 4), Q)
        Big.CFrame = CFrame.new(810, 50, 40) * Turn2
        Q.Parent = workspace
        Is(Q:GetPivot().Rotation, Big.CFrame.Rotation, "the bigger footprint")
        -- PivotTo: each part at Target * Pivot:ToObjectSpace(it), and again to the same target nothing moves
        local P, PA, PB = Model(true)
        local Pivot = P:GetPivot()
        local Target = CFrame.new(10.1, 20.2, 30.3) * CFrame.Angles(1, 2, 3)
        local WantA, WantB = Target * Pivot:ToObjectSpace(PA.CFrame), Target * Pivot:ToObjectSpace(PB.CFrame)
        P:PivotTo(Target)
        Is(PA.CFrame, WantA, "the primary part")
        Is(PB.CFrame, WantB, "the other part")
        P:PivotTo(Target)
        Is(PA.CFrame, WantA, "the primary part again")
        Is(PB.CFrame, WantB, "the other part again")
        -- an obstacle: MoveTo stands the model on it
        local Floor = Part("Floor", true, Vector3.new(20, 2, 20))
        Floor.CFrame, Floor.CanCollide = CFrame.new(900, 60, 40), true
        local O = Instance.new("Model")
        local OA = Part("OA", true, Vector3.new(2, 2, 2), O)
        OA.CFrame, OA.CanCollide = CFrame.new(1000, 60, 40), true
        O.Parent = workspace
        O:MoveTo(Vector3.new(900, 60, 40))
        Is(OA.Position.Y, 62.000003814697266, "on the floor")
        O:Destroy()
        -- (the places tools/parity/probes/model_move_lifts.luau records against a floor whose top is at -1)
        Floor.CFrame = CFrame.new(0, -2, 0)
        local function Moves(Case, To, Want, Turn, Change)
            local Each = Instance.new("Model")
            local Made = Part("Made", true, Vector3.new(2, 2, 2), Each)
            Made.CFrame, Made.CanCollide = CFrame.new(0, 200, 0) * (Turn or CFrame.identity), true
            if Change then Change(Made) end
            Each.PrimaryPart, Each.Parent = Made, workspace
            Each:MoveTo(To)
            assert(math.abs(Made.Position.Y - Want) < 1e-6, `{Case}: {Made.Position.Y}, the client's {Want}`)
            Each:Destroy()
        end
        Moves("into the floor", Vector3.new(0, -2, 0), 6.84335828e-06)
        Moves("0.001 into its side", Vector3.new(10.999, -2, 0), -1)
        Moves("0.01 into its side", Vector3.new(10.99, -2, 0), 6.84335828e-06)
        Moves("beside it", Vector3.new(11, -2, 0), -2)
        Moves("turned", Vector3.new(0, -2, 0), 0.357039452, CFrame.Angles(0, 0, 0.5))
        Moves("a ball beside its edge", Vector3.new(10.8, -1.2, 0), -0.399993896, nil, function(Made) Made.Shape = Enum.PartType.Ball end)
        for _, Name in { "SetIdentityOrientation", "ResetOrientationToIdentity" } do
            local Before = PA.CFrame
            P[Name](P)
            Is(PA.CFrame, Before, Name)
        end
        Is(#P:GetPersistentPlayers(), 0, "no persistent players")
        Raises(function() P:AddPersistentPlayer(game:GetService("Players").LocalPlayer) end, "PersistentPerPlayer API can only be called from the Server.", "a client")
        Raises(function() P:AddPersistentPlayer() end, "PersistentPerPlayer player not specified.", "no player")
        "#,
    );
}

/// The part methods that read the world: IsGrounded, GetRenderCFrame, CanCollideWith, GetClosestPointOnSurface, GetVelocityAtPosition,
/// the torque conversions, Resize, BreakJoints, MakeJoints, GetNoCollisionConstraints, the attachment methods and, on a client, the
/// network ownership refusals.
#[test]
fn part_methods_answer_as_a_client_does() {
    check_play(
        r#"
        local Anchor, Welded, Free = Part("Anchor", true), Part("Welded"), Part("Free")
        Join("Weld", Anchor, Welded)
        Is(`{Anchor:IsGrounded()} {Welded:IsGrounded()} {Free:IsGrounded()} {Part("Out", false, nil, "none"):IsGrounded()}`, "true true false false", "IsGrounded")
        Is(Free:GetRenderCFrame(), Free.CFrame, "GetRenderCFrame")
        Free.CanCollide, Anchor.CanCollide, Welded.CanCollide = true, true, true
        Is(`{Free:CanCollideWith(Anchor)} {Welded:CanCollideWith(Anchor)} {Free:CanCollideWith(Free)}`, "true false false", "CanCollideWith")
        local Apart = Instance.new("NoCollisionConstraint")
        Apart.Part0, Apart.Part1, Apart.Parent = Free, Anchor, Free
        Is(Free:CanCollideWith(Anchor), false, "a NoCollisionConstraint")
        Is(Names(Free:GetNoCollisionConstraints()), "NoCollisionConstraint", "GetNoCollisionConstraints")
        Raises(function() Free:CanCollideWith(Instance.new("Folder")) end, "CanCollideWith expects a BasePart argument.", "a Folder")
        Raises(function() Free:CanCollideWith(Part("Away", false, nil, "none")) end, "CanCollideWith expects both parts to be descendants of the same WorldRoot.", "another world")
        Raises(function() Free:GetNetworkOwner() end, "Network Ownership API can only be called from the Server.", "a client's ownership call")
        local Ok, Why = Free:CanSetNetworkOwnership()
        Is(`{Ok} {Why}`, "false Network Ownership API can only be called from the Server.", "CanSetNetworkOwnership")
        -- the closest point: inside answers the point, outside the box's nearest point
        local Box = Part("Box", true, Vector3.new(2, 4, 6))
        Box.CFrame = CFrame.new(400, 60, 40)
        Is(Box:GetClosestPointOnSurface(Vector3.new(400.3, 60.2, 40.1)), Vector3.new(400.3, 60.2, 40.1), "inside")
        Is(Box:GetClosestPointOnSurface(Vector3.new(410, 70, 40)), Vector3.new(401, 62, 40), "outside")
        -- (every class that inherits Part has its Shape, as a raycast meets it)
        for _, Class in { "Part", "SpawnLocation", "Seat", "SkateboardPlatform" } do
            local Round = Instance.new(Class)
            Round.Anchored, Round.Shape, Round.Size, Round.CFrame = true, Enum.PartType.Ball, Vector3.new(4, 4, 4), CFrame.new(440, 60, 40)
            Round.Parent = workspace
            local From = Vector3.new(449, 72, 40)
            local Closest = Round:GetClosestPointOnSurface(From)
            assert((Closest - Vector3.new(441.2, 61.6, 40)).Magnitude < 1e-4, `a round {Class}: {Closest}`)
            local Hit = workspace:Raycast(From, Round.Position - From)
            assert(Hit.Instance == Round and (Hit.Position - Closest).Magnitude < 1e-3, `a ray at a round {Class}`)
            Round:Destroy()
        end
        -- velocities and torques
        Free.AssemblyLinearVelocity = Vector3.new(-1, 0, 2)
        Is(Free:GetVelocityAtPosition(Vector3.new(1, 2, 3)), Vector3.new(-1, 0, 2), "a velocity without spin")
        local Block = Part("Block", false, Vector3.new(2, 4, 6))
        local Torque = Block:AngularAccelerationToTorque(Vector3.new(1, 2, 3))
        assert(Torque:FuzzyEq(Vector3.new(145.6, 224, 168), 1e-3), `the torque {Torque}`)
        -- (a wedge's, turned: part_world.luau, Studio 0.751, to the bit)
        local Wedge = Instance.new("WedgePart")
        Wedge.Size, Wedge.CFrame = Vector3.new(2, 4, 6), CFrame.new(340, 60, 40) * CFrame.fromEulerAnglesXYZ(0.3, 0.5, 0.7)
        Wedge.Parent = workspace
        local Spin = Vector3.new(0.5, -1, 2)
        for Case, Pair in {
            { Wedge:AngularAccelerationToTorque(Vector3.new(1, 2, 3)), Vector3.new(30.7628136, 90.3408508, 40.577919) },
            { Wedge:AngularAccelerationToTorque(Vector3.new(1, 2, 3), Spin), Vector3.new(96.5496674, 92.20047, 25.0610142) },
            { Wedge:TorqueToAngularAcceleration(Vector3.new(10, 20, 30)), Vector3.new(0.471707165, 0.477545172, 2.02935839) },
            { Wedge:TorqueToAngularAcceleration(Vector3.new(10, 20, 30), Spin), Vector3.new(-0.927767515, 0.505194068, 2.4630568) },
        } do
            assert(Pair[1] == Pair[2], `a wedge's torque {Case}: {Pair[1]}, the client's {Pair[2]}`)
        end
        Wedge:Destroy()
        Is(Anchor:AngularAccelerationToTorque(Vector3.one).X, math.huge, "an anchored assembly")
        Is(Anchor:TorqueToAngularAcceleration(Vector3.one), Vector3.zero, "an anchored assembly's acceleration")
        -- Resize: the face moves out, the opposite one stays; blocked by a part that can collide
        local Grown = Part("Grown", true, Vector3.new(4, 1, 4))
        Grown.CFrame = CFrame.new(600, 60, 40)
        Is(Grown:Resize(Enum.NormalId.Top, 2), true, "Resize")
        Is(`{Grown.Size} {Grown.Position}`, `{Vector3.new(4, 3, 4)} {Vector3.new(600, 61, 40)}`, "its size and place")
        local Lid = Part("Lid", true, Vector3.new(4, 1, 4))
        Lid.CFrame, Lid.CanCollide, Grown.CanCollide = CFrame.new(600, 63.5, 40), true, true
        Is(Grown:Resize(Enum.NormalId.Top, 3), false, "blocked")
        Is(Grown.Size, Vector3.new(4, 3, 4), "unchanged")
        -- r-engine's rule, pending a new Studio recording (world/parts.rs RESIZE_OVERLAP): up to 0.01 stud into a part that can collide is allowed, the whole box counts
        Lid.CFrame = CFrame.new(600, 63.995, 40)
        Is(Grown:Resize(Enum.NormalId.Top, 1), true, "0.005 into the lid")
        Is(Grown:Resize(Enum.NormalId.Right, 1), true, "sideways, still 0.005 into the lid")
        Lid.CFrame = CFrame.new(600, 64.985, 40)
        Is(Grown:Resize(Enum.NormalId.Top, 1), false, "0.015 into the lid")
        -- BreakJoints: the part's rigid joints, MakeJoints nothing
        local H, L1, L2 = Part("H"), Part("L1"), Part("L2")
        local W1 = Join("Weld", H, L1)
        local WC = Join("WeldConstraint", H, L2)
        local Off = Join("Weld", H, L2, "Off")
        Off.Enabled = false
        H:BreakJoints()
        Is(`{W1.Parent} {WC.Parent} {Off.Parent}`, "nil nil H", "BreakJoints")
        -- (out of the tree, not destroyed: the joint goes back and joins again)
        Is(`{W1.Part0} {W1.Part1}`, "H L1", "a broken joint's parts")
        W1.Parent = H
        Is(W1.Active, true, "a joint put back")
        H:BreakJoints()
        H:MakeJoints()
        Is(#H:GetJoints(), 0, "MakeJoints")
        -- Motor:SetDesiredAngle writes DesiredAngle, a float argument
        local Motor = Instance.new("Motor")
        Motor:SetDesiredAngle("2")
        Is(Motor.DesiredAngle, 2, "SetDesiredAngle")
        Raises(function() Motor:SetDesiredAngle({}) end, "Unable to cast Array to float", "a table")
        Raises(function() Motor:SetDesiredAngle() end, "Argument 1 missing or nil", "nothing")
        -- attachments
        local Att, Other = Instance.new("Attachment"), Instance.new("Attachment")
        Att.Parent, Other.Parent = H, L1
        Is(Att:GetAxis(), Vector3.new(1, 0, 0), "GetAxis")
        Att:SetAxis(Vector3.new(0, 1, 0))
        Is(`{Att.Axis} {Att:GetSecondaryAxis()}`, `{Vector3.new(0, 1, 0)} {Vector3.new(-1, 0, 0)}`, "SetAxis")
        Raises(function() Att:SetAxis("x") end, "Unable to cast string to Vector3", "SetAxis a string")
        local Rope = Instance.new("RopeConstraint")
        Rope.Attachment0, Rope.Attachment1, Rope.Parent = Other, Att, workspace
        local Hinge = Instance.new("HingeConstraint")
        Hinge.Attachment0, Hinge.Enabled, Hinge.Parent = Att, false, workspace
        local Loose = Instance.new("BallSocketConstraint")
        Loose.Attachment0 = Att
        Is(Names(Att:GetConstraints()), "RopeConstraint,HingeConstraint", "GetConstraints: disabled ones too, none out of the DataModel")
        "#,
    );
}

/// A server's network ownership: nil (the server) and automatic until set; anchored assemblies refused.
#[test]
fn a_server_keeps_network_owners() {
    let (lua, engine) = start_server();
    run(
        &lua,
        &engine,
        &format!(
            "{HELPERS}\n{}",
            r#"
            local Free, Fixed = Part("Free"), Part("Fixed", true)
            Is(`{Free:GetNetworkOwner()} {Free:GetNetworkOwnershipAuto()} {Free:CanSetNetworkOwnership()}`, "nil true true", "unset")
            Free:SetNetworkOwner(nil)
            Is(Free:GetNetworkOwnershipAuto(), false, "set to the server")
            Free:SetNetworkOwnershipAuto()
            Is(Free:GetNetworkOwnershipAuto(), true, "automatic again")
            Raises(function() Fixed:GetNetworkOwner() end, "Network Ownership API cannot be called on Anchored parts or parts welded to Anchored parts.", "anchored")
            Raises(function() Free:SetNetworkOwner("x") end, "Unable to cast value to Object", "a string")
            local Ok, Why = Part("Out", false, nil, "none"):CanSetNetworkOwnership()
            Is(`{Ok} {Why}`, "false Can only call Network Ownership API on a part that is descendent of Workspace", "outside the Workspace")
            Is(#Instance.new("Model"):GetPersistentPlayers(), 0, "a server's persistent players")
            "#
        ),
    );
}

/// A server's BreakJoints takes a WeldConstraint out of the tree, still switched on, beside the part's other joints, as a client's
/// does (Studio 0.751: tools/parity/probes/rigid_constraints.luau); Model:BreakJoints alike.
#[test]
fn a_server_takes_a_broken_weld_constraint_out() {
    let (lua, engine) = start_server();
    run(
        &lua,
        &engine,
        &format!(
            "{HELPERS}\n{}",
            r#"
            local H, L1, L2 = Part("H"), Part("L1"), Part("L2")
            local W1 = Join("Weld", H, L1)
            local WC = Join("WeldConstraint", H, L2)
            WC.Parent = L2
            H:BreakJoints()
            Is(`{W1.Parent} {WC.Parent} {WC.Enabled} {WC.Active} {#H:GetJoints()} {WC.Part0} {WC.Part1}`, "nil nil true false 0 H L2", "a part's")
            local M = Instance.new("Model")
            M.Parent = workspace
            local A, B = Part("A"), Part("B")
            A.Parent, B.Parent = M, M
            local Other = Join("WeldConstraint", B, A)
            M:BreakJoints()
            Is(`{Other.Parent} {Other.Enabled} {#A:GetJoints()}`, "nil true 0", "a Model's")
            "#
        ),
    );
}

/// Two parts already in the queue can link to each other and to the same new part.
#[test]
fn connected_parts_keeps_walk_order_across_cross_edges_and_parallel_joints() {
    check_play(r#"
        local H, A, B, C = Part("H", true), Part("A"), Part("B"), Part("C")
        Join("Weld", H, A)
        Join("Weld", H, B)
        Join("Weld", A, C)
        Join("Weld", B, C)
        Join("Weld", A, B)
        Join("WeldConstraint", H, A, "HA2")
        Is(Names(H:GetConnectedParts(true)), "H,A,B,C", "diamond from hub")
        Is(Names(A:GetConnectedParts(true)), "A,H,C,B", "diamond from A")

        local R = {}
        for I = 1, 6 do R[I] = Part("R" .. I, I == 1) end
        local Cut = Join("Weld", R[1], R[2])
        for I = 2, 5 do Join("Weld", R[I], R[I + 1]) end
        local Close = Join("Weld", R[6], R[1])
        local Dup1 = Join("WeldConstraint", R[1], R[2], "D1")
        local Dup2 = Join("Motor6D", R[1], R[2], "D2")
        Is(#R[1]:GetConnectedParts(), 5, "non-recursive keeps parallel duplicates")
        Is(Names(R[1]:GetConnectedParts(true)), "R1,R2,R6,R5,R4,R3", "anchored ring")
        R[1].Anchored, R[1].Size = false, Vector3.new(3, 3, 3)
        Is(Names(R[1]:GetConnectedParts(true)), "R1,R6,R5,R4,R3,R2", "free ring")
        Cut.Enabled, Dup1.Enabled, Dup2.Enabled = false, false, false
        Close.Parent = nil
        Is(Names(R[1]:GetConnectedParts(true)), "R1", "disconnected")
        Cut.Enabled, Dup1.Enabled, Dup2.Enabled = true, true, true
        Close.Parent = R[6]
        Is(Names(R[1]:GetConnectedParts(true)), "R1,R6,R5,R4,R3,R2", "restored free ring")
    "#);
}
