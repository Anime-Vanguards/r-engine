#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use crate::{Options, world::tests::check_with};

pub(super) fn check(source: &str) {
    let setup = r#"
        workspace.Gravity = 0
        local post = game:GetService("RunService").PostSimulation
        local function step(n) for _ = 1, n do post:Wait() end end
        local function near(actual, wanted, tolerance)
            assert(math.abs(actual - wanted) < tolerance, tostring(actual) .. " versus " .. tostring(wanted))
        end
        local function pair(kind, anchored, bframe)
            local a, b = Instance.new("Part"), Instance.new("Part")
            for _, p in {a, b} do
                p.Size, p.CFrame, p.CanCollide = Vector3.new(2,2,2), CFrame.new(0,40,0), false
                p.CustomPhysicalProperties = PhysicalProperties.new(1,0,0)
                p.Parent = workspace
            end
            a.Anchored = anchored
            local u, v = Instance.new("Attachment", a), Instance.new("Attachment", b)
            v.CFrame = bframe or CFrame.identity
            local joint = Instance.new(kind)
            joint.Attachment0, joint.Attachment1, joint.Parent = u, v, b
            return a, b, joint, u, v
        end
    "#;
    check_with(Options { physics: true, mode: "play".into(), ..Options::default() }, &format!("{setup}\n{source}"), 4.0);
}

/// r-engine public issue 101: a Rotate holds its two parts as a free hinge about its frames' Z axis (Studio 0.747
/// and 0.749, tools/physics/scenarios/legacy-joints/rotate-hand-hung.luau): a part hung under an anchored one stays, keeps a
/// spin about the axis and loses one across it, also when it enters the Workspace after its Rotate; a disabled Rotate holds nothing
#[test]
fn a_rotate_holds_its_parts_as_a_hinge_about_its_z_axis() {
    check(r#"
        workspace.Gravity = 196.2
        local down = CFrame.Angles(math.pi / 2, 0, 0)
        local function hung(x, enabled, late)
            local top, hang = Instance.new("Part"), Instance.new("Part")
            top.Size, top.CFrame, top.Anchored = Vector3.new(4, 1, 4), CFrame.new(x, 40, 0), true
            hang.Size, hang.CFrame = Vector3.new(2, 1, 2), CFrame.new(x, 39, 0)
            top.Parent = workspace
            if not late then hang.Parent = workspace end
            local r = Instance.new("Rotate")
            r.Part0, r.Part1 = top, hang
            r.C0, r.C1 = CFrame.new(0, -0.5, 0) * down, CFrame.new(0, 0.5, 0) * down
            r.Enabled = enabled
            r.Parent = top
            if late then hang.Parent = workspace end
            return hang
        end
        local held, loose, later = hung(0, true), hung(10, false), hung(20, true, true)
        step(5)
        held.AssemblyAngularVelocity = Vector3.new(2, 5, 0)
        step(30)
        near(held.Position.Y, 39, 0.01)
        assert(held.AssemblyAngularVelocity.Y > 3, tostring(held.AssemblyAngularVelocity))
        near(held.AssemblyAngularVelocity.X, 0, 0.1)
        assert(loose.Position.Y < 30, tostring(loose.Position.Y))
        near(later.Position.Y, 39, 0.01)
    "#);
}

#[test]
fn articulated_constraints_ignore_recycled_slots() {
    use crate::{RunContext, scheduler, world::tests::{run, scene}};
    // The same chain enters one joint at a time or in one hierarchy edit. Its spatial order
    // differs from creation order, and a bulk edit still visits hinges before sockets.
    let take = |count: usize, bulk: bool, kind: &str| {
        let (engine, vm) = scene(RunContext::Server);
        run(&vm, &engine, r#"
            game:GetService("Players").CharacterAutoLoads = false
            local chain = Instance.new("Folder", workspace)
            chain.Name = "Chain"
            for i = 1, 6 do
                local p = Instance.new("Part")
                p.Name, p.Anchored, p.CanCollide = tostring(i), i == 1, false
                p.Size, p.Position = Vector3.new(2, 1, 1), Vector3.new(2*i, 40, 0)
                Instance.new("Attachment", p).Position = Vector3.xAxis
                local left = Instance.new("Attachment", p)
                left.Name, left.Position = "Left", -Vector3.xAxis
                p.Parent = chain
            end
        "#);
        run(&vm, &engine, &format!(r#"
            local spare = {{}}
            for i = 1, {count} do spare[i] = Instance.new("Folder") end
            for _, f in spare do f:Destroy() end
        "#));
        vm.gc_collect().unwrap();
        vm.gc_collect().unwrap();
        let freed = crate::lua::raw::collect(&vm, &engine).unwrap();
        assert!(freed >= count);
        run(&vm, &engine, &format!(r#"
            local chain = workspace.Chain
            local holder = Instance.new("Folder")
            if not {bulk} then holder.Parent = workspace end
            for _, i in {{3, 1, 5, 2, 4}} do
                local class = "{kind}"
                if class == "mixed" then class = if i % 2 == 0 then "HingeConstraint" else "BallSocketConstraint" end
                local j = Instance.new(class)
                j.Name = "Joint" .. i
                if j:IsA("LinearVelocity") then
                    j.Attachment0 = chain["6"].Attachment
                    j.VectorVelocity = Vector3.new(i, 2*i, -i)
                    j.MaxForce = 10000
                else
                    j.Attachment0 = chain[tostring(i)].Attachment
                    j.Attachment1 = chain[tostring(i+1)].Left
                end
                j.Parent = holder
            end
            holder.Parent = workspace
            chain["6"].AssemblyLinearVelocity = Vector3.new(1, 3, 7)
        "#));
        let tip = {
            let state = engine.state.borrow();
            let chain = state.dom.find_child(engine.world().workspace, b"Chain").unwrap();
            state.dom.find_child(chain, b"6").unwrap()
        };
        let mut order = Vec::new();
        let mut path = Vec::new();
        for _ in 0..60 {
            scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
            if path.is_empty() {
                let state = engine.state.borrow();
                let connections = &state.physics.as_ref().unwrap().sources.connections;
                if count > 0 { assert!(connections.iter().any(|c| c.owner.generation > 0)); }
                order.extend(connections.iter().map(|c| state.dom.at(c.owner).name.to_string()));
            }
            path.push(crate::world::world_cframe(&engine.state.borrow(), &engine, tip).translation.to_array());
        }
        (order, path)
    };
    for bulk in [false, true] {
        for kind in ["BallSocketConstraint", "mixed", "LinearVelocity"] {
            let (expected, reference) = take(0, bulk, kind);
            let names = if bulk && kind == "mixed" { [2, 4, 3, 1, 5] } else { [3, 1, 5, 2, 4] };
            assert_eq!(expected, names.map(|i| format!("Joint{i}")));
            assert_ne!(reference.first(), reference.last());
            for count in [0, 3, 6, 12, 12] {
                let (order, path) = take(count, bulk, kind);
                assert_eq!(order, expected, "{kind} bulk={bulk} folders={count}");
                for (frame, (actual, wanted)) in path.iter().zip(&reference).enumerate() {
                    assert_eq!(actual, wanted, "{kind} bulk={bulk} folders={count} frame={frame}");
                }
            }
        }
    }
}

#[test]
fn articulated_pivots_update_the_contact_pair_before_the_next_step() {
    use crate::{RunContext, scheduler, world::tests::{run, scene}};
    let (engine, vm) = scene(RunContext::Server);
    let edit = |source| run(&vm, &engine, source);
    edit(r#"
        game:GetService("Players").CharacterAutoLoads = false
        workspace.Gravity = 0
        for i, name in {"Base", "Body", "Marker"} do
            local p = Instance.new("Part")
            p.Name, p.Anchored, p.Position, p.Parent = name, i == 1, Vector3.new(0, 40 + i, 0), workspace
            Instance.new("Attachment", p)
        end
        for _, name in {"HingeConstraint", "BallSocketConstraint", "PrismaticConstraint", "CylindricalConstraint"} do
            local j = Instance.new(name)
            local a, b = workspace.Base.Attachment, workspace.Body.Attachment
            if name == "HingeConstraint" then a, b = b, a end
            j.Attachment0, j.Attachment1, j.Parent = a, b, workspace
        end
    "#);
    let pair = |name: &[u8]| {
        let state = engine.state.borrow();
        let find = |name| state.dom.find_child(engine.world().workspace, name).unwrap();
        let (a, b) = (find(b"Base"), find(name));
        let pivots = &state.physics.as_ref().unwrap().broad.pivots;
        assert_eq!(pivots.contains(a, b), pivots.contains(b, a));
        pivots.contains(a, b)
    };
    assert!(pair(b"Body"));
    assert!(!pair(b"Marker"));
    scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
    edit("workspace.HingeConstraint.Enabled = false");
    assert!(pair(b"Body"));
    edit("workspace.BallSocketConstraint.Attachment1 = workspace.Marker.Attachment");
    assert!(!pair(b"Body"));
    assert!(pair(b"Marker"));
    edit("workspace.Marker.Attachment.Parent = workspace.Body");
    assert!(pair(b"Body"));
    assert!(!pair(b"Marker"));
    edit("workspace.BallSocketConstraint.Attachment1:Destroy()");
    assert!(!pair(b"Body"));
    edit(r#"
        local j = Instance.new("UniversalConstraint")
        j.Attachment0, j.Attachment1, j.Parent = workspace.Body.Attachment, workspace.Base.Attachment, workspace
    "#);
    assert!(pair(b"Body"));
    edit("workspace.UniversalConstraint:Destroy()");
    assert!(!pair(b"Body"));
}

#[test]
fn pivot_pairs_stay_in_the_broad_phase_as_held_pairs() {
    use crate::{RunContext, scheduler, world::tests::{run, scene}};
    let (engine, vm) = scene(RunContext::Server);
    run(&vm, &engine, r#"
        game:GetService("Players").CharacterAutoLoads = false
        for i, name in {"First", "Second"} do
            local p = Instance.new("Part")
            p.Name, p.Size, p.Position, p.Parent = name, Vector3.new(2, 1, 1), Vector3.new(1.5 * i, 40, 0), workspace
            Instance.new("Attachment", p)
        end
        local j = Instance.new("HingeConstraint")
        j.Attachment0, j.Attachment1, j.Parent = workspace.First.Attachment, workspace.Second.Attachment, workspace
    "#);
    scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
    let state = engine.state.borrow();
    let scene = state.physics.as_ref().unwrap();
    let find = |name: &[u8]| state.dom.find_child(engine.world().workspace, name).unwrap();
    let joined = [find(b"First"), find(b"Second")];
    let lists = |pairs: &[super::super::broad::Pair]| pairs.iter()
        .any(|p| joined.contains(&scene.bodies.shapes[p.0].part) && joined.contains(&scene.bodies.shapes[p.1].part));
    // The overlap still sets rates (held), but the pair gets no contact rows (pairs).
    assert!(lists(&scene.broad.held));
    assert!(!lists(&scene.broad.pairs));
}

#[test]
fn articulated_motors_share_momentum_and_respect_force_and_acceleration_caps() {
    check(r#"
        local h0, h1, h = pair("HingeConstraint", false)
        h.ActuatorType, h.AngularVelocity, h.MotorMaxTorque = Enum.ActuatorType.Motor, 4, 16
        local _, slide, s, rail = pair("PrismaticConstraint", true)
        s.ActuatorType, s.Velocity, s.MotorMaxForce = Enum.ActuatorType.Motor, 8, 16
        local _, spin, c = pair("CylindricalConstraint", true)
        c.AngularActuatorType, c.AngularVelocity = Enum.ActuatorType.Motor, 4
        c.MotorMaxTorque, c.MotorMaxAngularAcceleration = 10000, 1.5
        assert(not h.Active and not s.Active and not c.Active)
        step(15)
        assert(h.Active and s.Active and c.Active)
        near(slide.AssemblyLinearVelocity.X, 0.5, 0.04)
        near(spin.AssemblyAngularVelocity.X, 0.375, 0.04)
        near(h0.AssemblyAngularVelocity.X + h1.AssemblyAngularVelocity.X, 0, 0.0001)
        step(50)
        near(h1.AssemblyAngularVelocity.X, 2, 0.002)
        near(h0.AssemblyAngularVelocity.X, -2, 0.002)
        near(s.CurrentPosition, slide.Position.X, 0.0001)
        rail.Position = Vector3.yAxis
        step(3)
        near(slide.Position.Y, 41, 0.001)
        near(slide.AssemblyLinearVelocity.Y, 0, 0.0001)
        s.Enabled = false
        assert(not s.Active)
        slide.AssemblyLinearVelocity = Vector3.yAxis * 6
        step(4)
        assert(slide.Position.Y > 41.25)
        s.Enabled = true
        assert(not s.Active)
        step(4)
        assert(s.Active)
        near(slide.Position.Y, 41, 0.001)
        local ok, err = pcall(function() h:GetDebugAppliedTorque(0) end)
        assert(not ok and string.find(err, "Querying applied forces", 1, true))
    "#);
}

#[test]
fn articulated_hidden_hinges_follow_their_own_fixed_support() {
    check(r#"
        local anchor, body, first = pair("HingeConstraint", true)
        local spare, other, second = pair("HingeConstraint", true)
        for _, p in {anchor, spare} do p.CanTouch, p.CanQuery = false, false end
        spare.CFrame += Vector3.zAxis * 6
        other.CFrame += Vector3.zAxis * 6
        step(65)
        assert(first.Active and second.Active)
        anchor.AssemblyLinearVelocity = Vector3.xAxis
        spare.AssemblyLinearVelocity = Vector3.zAxis * -2
        step(4)
        near((body.AssemblyLinearVelocity - Vector3.xAxis).Magnitude, 0, 0.0001)
        near((other.AssemblyLinearVelocity + Vector3.zAxis * 2).Magnitude, 0, 0.0001)
        first.Attachment0 = second.Attachment0
        step(8)
        near((body.AssemblyLinearVelocity + Vector3.zAxis * 2).Magnitude, 0, 0.0001)
        first:Destroy()
        spare.AssemblyLinearVelocity = Vector3.zero
        spare.CFrame += Vector3.yAxis * 0.25
        step(6)
        assert(second.Active)
        near((other.Position - spare.Position).Magnitude, 0, 0.001)
        second.Attachment0 = nil
        assert(not second.Active)
    "#);
}

#[test]
fn articulated_new_hidden_hinge_wakes_its_sleeping_carrier() {
    check(r#"
        local anchor, carrier, joint, fixed, mobile = pair("HingeConstraint", true)
        joint.Enabled = false
        joint.Parent = workspace
        anchor.CanTouch, anchor.CanQuery = false, false
        local mark = Instance.new("Part")
        mark.Size, mark.Massless = Vector3.one, true
        mark.CanCollide, mark.CanTouch, mark.CanQuery = false, false, false
        mark.CFrame, mark.Parent = carrier.CFrame + Vector3.xAxis, workspace
        carrier.RootPriority = 127
        local weld = Instance.new("WeldConstraint")
        weld.Part0, weld.Part1, weld.Parent = carrier, mark, carrier
        fixed.Position, mobile.Parent = Vector3.new(1, 0.25, 0), mark
        step(70)
        near((fixed.WorldPosition - mobile.WorldPosition).Magnitude, 0.25, 0.0001)
        joint.Enabled = true
        step(8)
        assert(joint.Active)
        near((fixed.WorldPosition - mobile.WorldPosition).Magnitude, 0, 0.001)
        near(carrier.Position.Y, 40.25, 0.001)
    "#);
}

#[test]
fn articulated_hidden_welded_joint_uses_the_carriers_pose_after_sleep() {
    check(r#"
        local anchor, moving, joint, first, second = pair("HingeConstraint", true)
        local function marker(root)
            local p = Instance.new("Part")
            p.Size, p.Massless = Vector3.one, true
            p.CanCollide, p.CanTouch, p.CanQuery = false, false, false
            p.CFrame, p.Parent = root.CFrame + Vector3.xAxis, workspace
            root.RootPriority = 127
            local w = Instance.new("WeldConstraint")
            w.Part0, w.Part1, w.Parent = root, p, root
            return p
        end
        anchor.CanTouch, anchor.CanQuery = false, false
        local fixedMark, movingMark = marker(anchor), marker(moving)
        first.Parent, second.Parent = fixedMark, movingMark
        step(65)
        assert(joint.Active)
        anchor.CFrame += Vector3.yAxis * 0.25
        step(8)
        near((first.WorldPosition - second.WorldPosition).Magnitude, 0, 0.001)
        near(moving.Position.Y, anchor.Position.Y, 0.001)
        anchor.AssemblyLinearVelocity = Vector3.zAxis
        step(4)
        near(moving.AssemblyLinearVelocity.Z, 1, 0.0001)
    "#);
}

#[test]
fn articulated_locked_rows_retain_the_measured_gravity_residual() {
    check(r#"
        local _, roller = pair("HingeConstraint", true)
        local _, pusher = pair("PrismaticConstraint", true)
        workspace.Gravity = 196.2
        step(5)
        near(roller.AssemblyLinearVelocity.Y, -0.00003266, 0.000002)
        near(pusher.AssemblyLinearVelocity.Y, -0.00003266, 0.000002)
    "#);
}

#[test]
fn articulated_nested_attachment_edits_move_the_joint_pivot() {
    check(r#"
        local support, block, joint, endpoint = pair("PrismaticConstraint", true)
        local bone = Instance.new("Bone", support)
        local other = Instance.new("Bone", support)
        endpoint.Parent = bone
        step(3)
        assert(joint.Active)
        bone.CFrame = CFrame.new(0, 0.5, 0)
        step(3)
        near(block.Position.Y, 40.5, 0.001)
        bone.Transform = CFrame.new(0, 0.75, 0)
        step(3)
        near(block.Position.Y, 41.25, 0.001)
        other.Transform = CFrame.new(0, 4, 0)
        step(2)
        near(block.Position.Y, 41.25, 0.001)
        near(block.AssemblyLinearVelocity.Y, 0, 0.001)
    "#);
}

/// Two parts a joint holds by attachments that hang from other attachments, as a character's shoulders: at rest they stay at rest when
/// something comes into the Workspace elsewhere or leaves it, wherever the two have moved to since, and a change of what an attachment
/// hangs from still wakes them.
#[test]
fn articulated_nested_attachments_let_a_joint_rest_while_others_come_and_go() {
    check(r#"
        local a, b, joint, u, v = pair("BallSocketConstraint", false)
        local function hang(attachment, frame)
            local holder = Instance.new("Attachment", attachment.Parent)
            holder.CFrame, attachment.Parent = frame, holder
            return holder
        end
        local upper = hang(u, CFrame.new(0.3, 0.7, -0.4) * CFrame.Angles(0.5, 1.1, -0.2))
        local lower = hang(u, CFrame.new(-0.2, 0.1, 0.5) * CFrame.Angles(1.3, 0.2, 0.7))
        local other = hang(v, CFrame.new(0.6, -0.5, 0.2) * CFrame.Angles(-0.9, 0.4, 2.1))
        u.CFrame = CFrame.new(-0.1, 0.2, 0.6) * CFrame.Angles(-0.4, 0.3, 0.9)
        v.CFrame = CFrame.new(0.4, 0.3, -0.2) * CFrame.Angles(0.8, -1.2, 0.1)
        local apart = upper.CFrame * lower.CFrame * u.CFrame * (other.CFrame * v.CFrame):Inverse()
        local function place(x)
            a.CFrame = CFrame.new(37.1 * x, 55.3, -912.7) * CFrame.Angles(0.7 * x, -0.3, 1.9)
            b.CFrame = a.CFrame * apart
            step(34)
            assert(workspace:GetNumAwakeParts() == 0, "at rest")
        end
        step(3)
        assert(joint.Active)
        for x = 1, 3, 2 do
            place(x)
            local folder = Instance.new("Model")
            Instance.new("Folder", folder)
            folder.Parent = workspace
            step(2)
            assert(workspace:GetNumAwakeParts() == 0, "one came")
            place(x + 1)
            folder:Destroy()
            step(2)
            assert(workspace:GetNumAwakeParts() == 0, "one left")
        end
        for _, change in { function() upper.CFrame += Vector3.new(0, 1, 0) end, function() lower.Parent = a end } do
            local before = a.CFrame:ToObjectSpace(b.CFrame).Position
            change()
            step(1)
            assert(workspace:GetNumAwakeParts() == 2, "awake again")
            step(28)
            near((u.WorldPosition - v.WorldPosition).Magnitude, 0, 0.01)
            assert((a.CFrame:ToObjectSpace(b.CFrame).Position - before).Magnitude > 0.3, "it moved")
        end
    "#);
}

#[test]
fn articulated_active_follows_native_attachment_and_anchor_transitions() {
    check(r#"
        local _, block, joint, _, endpoint = pair("HingeConstraint", true)
        assert(not joint.Active)
        step(2)
        assert(joint.Active)
        joint.Enabled = false
        assert(not joint.Active)
        joint.Enabled = true
        assert(not joint.Active)
        step(2)
        assert(joint.Active)
        joint.Attachment1 = nil
        assert(not joint.Active)
        joint.Attachment1 = endpoint
        assert(not joint.Active)
        step(2)
        assert(joint.Active)
        block.Anchored = true
        assert(not joint.Active)
        block.Anchored = false
        assert(not joint.Active)
        step(2)
        assert(joint.Active)
    "#);
}

#[test]
fn articulated_sockets_and_universal_joints_preserve_the_allowed_rotations() {
    check(r#"
        local _, blocked = pair("UniversalConstraint", true, CFrame.Angles(math.pi/2, 0, 0))
        local _, free = pair("UniversalConstraint", true, CFrame.Angles(math.pi/2, 0, 0))
        local _, parallel = pair("UniversalConstraint", true)
        local _, twist, socket = pair("BallSocketConstraint", true)
        local _, drag, brake = pair("BallSocketConstraint", true)
        blocked.AssemblyAngularVelocity = 4 * Vector3.xAxis
        free.AssemblyAngularVelocity = 4 * Vector3.yAxis
        parallel.AssemblyAngularVelocity = Vector3.new(1, 2, 3)
        twist.AssemblyAngularVelocity = 4 * Vector3.xAxis
        drag.AssemblyAngularVelocity = 4 * Vector3.xAxis
        socket.TwistLimitsEnabled, socket.TwistLowerAngle, socket.TwistUpperAngle = true, -15, 25
        brake.MaxFrictionTorque = 8
        step(2)
        assert(parallel.CFrame.UpVector.X > 0.06)
        step(13)
        near(blocked.AssemblyAngularVelocity.Magnitude, 0, 0.001)
        assert(free.AssemblyAngularVelocity.Y > 3.9)
        assert(twist.AssemblyAngularVelocity.X > 3.9)
        near(twist.AssemblyAngularVelocity.X - drag.AssemblyAngularVelocity.X, 0.375, 0.03)
        socket.LimitsEnabled = true
        step(30)
        near(twist.AssemblyAngularVelocity.Magnitude, 0, 0.001)
        local x = twist.CFrame:ToOrientation()
        near(math.deg(x), 26, 1.1)
    "#);
}

#[test]
fn articulated_parallel_universal_direction_survives_primary_and_slot_changes() {
    check(r#"
        local x, y, z = Vector3.xAxis, Vector3.yAxis, Vector3.zAxis
        local arms = {}
        for _, axes in {{x, y}, {-x, -y}, {y, -z}, {z, y},
                {Vector3.new(1,2,3).Unit, Vector3.new(0,3,-2).Unit}} do
            local direction, expected = axes[1], axes[2]
            local basis = if math.abs(direction.X) < 0.8 then x else y
            local primary = (basis - direction * direction:Dot(basis)).Unit
            local function frame(turn)
                local p = CFrame.fromAxisAngle(direction, turn):VectorToWorldSpace(primary)
                return CFrame.fromMatrix(Vector3.zero, p, direction, p:Cross(direction))
            end
            for _, reversed in {false, true} do
                local a, b, joint, u, v = pair("UniversalConstraint", not reversed)
                u.CFrame, v.CFrame = frame(1.12), frame(-0.75)
                if reversed then joint.Attachment0, joint.Attachment1, a, b = v, u, b, a end
                table.insert(arms, {a, b, expected})
            end
        end
        step(1)
        for _, arm in arms do
            local a, b, expected = arm[1], arm[2], arm[3]
            local axis, angle = (b.CFrame.Rotation * a.CFrame.Rotation:Inverse()):ToAxisAngle()
            assert(angle > 0.05 and axis:Dot(expected) > 0.99999)
            near(a.AssemblyAngularVelocity.Magnitude + b.AssemblyAngularVelocity.Magnitude, 0, 0.00001)
        end
    "#);
}

#[test]
fn articulated_universal_selects_a_world_reference_for_nearly_parallel_axes() {
    check(r#"
        local x, y, z = Vector3.xAxis, Vector3.yAxis, Vector3.zAxis
        local arms = {}
        local function add(n, offset, sign, reference)
            local a, b, _, u, v = pair("UniversalConstraint", true)
            local primary = (x - n*n:Dot(x)).Unit
            primary = CFrame.fromAxisAngle(n, 1.12):VectorToWorldSpace(primary)
            u.CFrame = CFrame.fromMatrix(Vector3.zero, primary, n)
            v.CFrame = CFrame.fromAxisAngle(primary, offset) * CFrame.fromMatrix(Vector3.zero, primary, sign*n)
            local expected = if reference == "Z" then z:Cross(n)
                elseif reference == "X" then n:Cross(x)
                else u.WorldSecondaryAxis:Cross(v.WorldSecondaryAxis)
            table.insert(arms, {b, sign*expected.Unit})
        end
        for _, sign in {1, -1} do
            local transverse = math.sqrt(1 - 0.58^2)
            add(x*0.58 + Vector3.new(0,1,1).Unit*transverse, 0, sign, "Z")
            add(x*0.58 + Vector3.new(0,1,3).Unit*transverse, 0, sign, "X")
            add(Vector3.new(1,1,0).Unit, 0, sign, "Z")
            add(Vector3.new(1,0,-1).Unit, 0, sign, "Z")
            local n = Vector3.new(1,2,3).Unit
            for _, turn in {-1, 1} do
                add(n, turn*0.00009, sign, "X")
                add(n, turn*0.00011, sign, "separation")
            end
        end
        step(1)
        for _, arm in arms do
            local axis, angle = arm[1].CFrame.Rotation:ToAxisAngle()
            assert(angle > 0.05 and axis:Dot(arm[2]) > 0.99999)
            near(arm[1].AssemblyAngularVelocity.Magnitude, 0, 0.00001)
        end
    "#);
}

#[test]
fn articulated_socket_twist_rebounds_about_the_moving_attachment_axis() {
    check(r#"
        local orientation = CFrame.Angles(0, 0, math.rad(35)) * CFrame.Angles(math.rad(-16), 0, 0)
        local _, rotor, joint, _, moving = pair("BallSocketConstraint", true, orientation)
        joint.LimitsEnabled, joint.UpperAngle = true, 75
        joint.TwistLimitsEnabled, joint.TwistLowerAngle, joint.TwistUpperAngle = true, -15, 25
        joint.Restitution = 0.5
        local axis = moving.WorldAxis
        rotor.AssemblyAngularVelocity = -4 * axis
        step(2)
        local spin = rotor.AssemblyAngularVelocity
        near(spin:Dot(axis), 2, 0.03)
        near(spin:Cross(axis).Magnitude, 0, 0.03)
    "#);
}

#[test]
fn articulated_servos_and_inclined_cylinders_use_the_attachment_frame() {
    check(r#"
        local _, b, c = pair("CylindricalConstraint", true)
        c.InclinationAngle, c.AngularActuatorType, c.AngularVelocity, c.MotorMaxTorque = 30, Enum.ActuatorType.Motor, 4, 10000
        c.ActuatorType, c.Velocity, c.MotorMaxForce = Enum.ActuatorType.Motor, 2, 10000
        local _, slider, s = pair("PrismaticConstraint", true)
        s.ActuatorType, s.TargetPosition, s.Speed, s.ServoMaxForce, s.LinearResponsiveness = Enum.ActuatorType.Servo, 3, 0.5, 10000, 45
        local _, _, h = pair("HingeConstraint", true)
        h.ActuatorType, h.TargetAngle, h.AngularSpeed, h.ServoMaxTorque = Enum.ActuatorType.Servo, 30, 5, 10000
        step(45)
        near(b.AssemblyAngularVelocity.X, math.sqrt(12), 0.005)
        near(b.AssemblyAngularVelocity.Y, 2, 0.005)
        near(b.AssemblyLinearVelocity.X, 2, 0.001)
        near(c.CurrentPosition, b.Position.X, 0.0001)
        near(h.CurrentAngle, 30, 0.03)
        near(slider.AssemblyLinearVelocity.X, 0.5, 0.001)
        near(s.CurrentPosition, 0.375, 0.02)
        c.Enabled = false
        assert(not c.Active)
        local base = c.Attachment0.WorldCFrame * CFrame.Angles(0, 0, math.rad(30))
        local y = c.Attachment1.WorldSecondaryAxis
        near(c.CurrentAngle, math.deg(math.atan2(y:Dot(base.ZVector), y:Dot(base.YVector))), 0.0001)
        c.Parent = nil
        near(c.CurrentAngle, 0, 0.0001)
        near(c.CurrentPosition, 0, 0.0001)
        c.Parent = b
        c.Attachment1 = nil
        near(c.CurrentAngle, 0, 0.0001)
    "#);
}

#[test]
fn articulated_prismatic_recovers_one_angle_in_either_attachment_order() {
    check(r#"
        local arms = {}
        for _, axis in {Vector3.zAxis, Vector3.new(2,-3,4).Unit, Vector3.one.Unit} do
            for _, swap in {false, true} do
                local a, b, joint, first, second = pair("PrismaticConstraint", true)
                b.CFrame = a.CFrame * CFrame.fromAxisAngle(axis, math.rad(120))
                if swap then joint.Attachment0, joint.Attachment1 = second, first end
                table.insert(arms, {a, b, axis})
            end
        end
        step(1)
        local firstTurn
        for _, arm in arms do
            local a, b, axis = table.unpack(arm)
            local direction, remaining = a.CFrame:ToObjectSpace(b.CFrame):ToAxisAngle()
            local turn = 120 - math.deg(remaining)
            near(direction:Dot(axis), 1, 0.00001)
            assert(turn > 11.8 and turn < 21)
            near(turn, firstTurn or turn, 0.0001)
            near(b.AssemblyAngularVelocity.Magnitude, 0, 0.00001)
            firstTurn = turn
        end
    "#);
}

#[test]
fn articulated_prismatic_motor_keeps_the_signed_rail_while_the_other_attachment_turns() {
    check(r#"
        local _, block, joint, first, second = pair("PrismaticConstraint", true)
        first.CFrame = CFrame.Angles(0, 0, math.rad(25))
        second.CFrame = first.CFrame * CFrame.Angles(0, math.pi, 0)
        joint.ActuatorType, joint.Velocity, joint.MotorMaxForce = Enum.ActuatorType.Motor, -2, 100000
        step(2)
        near(block.AssemblyLinearVelocity:Dot(first.WorldAxis), -2, 0.001)
        assert(first.WorldAxis:Dot(second.WorldAxis) < -0.5)
        joint.Velocity = 2
        step(30)
        near(block.AssemblyLinearVelocity:Dot(first.WorldAxis), 2, 0.001)
        assert(first.WorldAxis:Dot(second.WorldAxis) > 0.999)
    "#);
}

#[test]
fn articulated_stops_rebound_on_both_sides_of_a_rotated_axis() {
    check(r#"
        local checks = {}
        for _, sign in {-1, 1} do
            local _, rotor, hinge, a, b = pair("HingeConstraint", true)
            local _, carriage, slider, c, d = pair("PrismaticConstraint", true)
            a.CFrame = CFrame.Angles(0, 0, math.rad(30))
            b.CFrame, c.CFrame, d.CFrame = a.CFrame, a.CFrame, a.CFrame
            hinge.LimitsEnabled, hinge.LowerAngle, hinge.UpperAngle, hinge.Restitution = true, -15, 15, 0.5
            slider.LimitsEnabled, slider.LowerLimit, slider.UpperLimit, slider.Restitution = true, -0.15, 0.15, 0.5
            rotor.AssemblyAngularVelocity = a.WorldAxis * (4 * sign)
            carriage.AssemblyLinearVelocity = a.WorldAxis * (2 * sign)
            table.insert(checks, {rotor, carriage, a, sign})
        end
        step(8)
        for _, t in checks do
            near(t[1].AssemblyAngularVelocity:Dot(t[3].WorldAxis), -2 * t[4], 0.04)
            near(t[2].AssemblyLinearVelocity:Dot(t[3].WorldAxis), -t[4], 0.001)
        end
    "#);
}

#[test]
fn articulated_centred_pivots_recover_without_leaving_speed() {
    check(r#"
        local _, hinge = pair("HingeConstraint", true)
        local _, socket = pair("BallSocketConstraint", true)
        local left, right = pair("UniversalConstraint", false)
        for _, body in {hinge, socket, right} do body.CFrame += Vector3.xAxis end
        step(1)
        for _, body in {hinge, socket} do
            near(body.Position.X, 1 - 0.999899149, 0.0000003)
            near(body.AssemblyLinearVelocity.Magnitude, 0, 0.0000001)
        end
        near(left.Position.X, 0.499949574, 0.0000003)
        near(right.Position.X, 1 - 0.499949574, 0.0000003)
        near(math.abs(left.Orientation.Z), 5.99400579, 0.00002)
        near(left.AssemblyAngularVelocity.Magnitude, 0, 0.0000001)
    "#);
}

#[test]
fn articulated_slider_stops_keep_the_measured_pose_tolerance() {
    check(r#"
        local cases = {}
        for _, sign in {-1, 1} do
            for _, overrun in {0.03333, 0.10} do
                local _, body, joint = pair("PrismaticConstraint", true)
                joint.LimitsEnabled, joint.LowerLimit, joint.UpperLimit = true, -1, 1
                table.insert(cases, {body, joint, sign, overrun})
            end
        end
        step(6)
        for _, t in cases do t[1].CFrame += Vector3.xAxis * (t[3] * (1 + t[4])) end
        step(15)
        for _, t in cases do
            near(t[2].CurrentPosition, t[3] * (1 + math.min(t[4], 0.05)), 0.00002)
            near(t[1].AssemblyLinearVelocity.X, 0, 0.00001)
        end
    "#);
}

/// A script's Destroy of a model whose constraints and attachments tie it to the world: the moves of the model's descendants reuse
/// the constraint pass its root's detach made (articulated.rs destroyed_inside) and the world goes on to the bit as with a pass at
/// every move (`R_ENGINE_DESTROY_CONSTRAINT_PASS=0`): every remaining part's position and each remaining constraint's Active over
/// the frames after. A constraint outside the model, with an attachment hung in a Folder under its part, stays in
/// the solve; the model's own and the one with an end in it leave it.
#[test]
fn a_destroy_reuses_its_roots_constraint_pass_for_the_moves_inside() {
    use crate::{RunContext, world::tests::{run, scene}};
    let take = |reuse: &str| {
        let job = crate::env_track::Job::new([("R_ENGINE_DESTROY_CONSTRAINT_PASS", Some(reuse))]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let (engine, vm) = scene(RunContext::Server);
        run(&vm, &engine, r#"
            local function part(name, position, anchored, parent)
                local p = Instance.new("Part")
                p.Name, p.Size, p.Position, p.Anchored = name, Vector3.one, position, anchored
                p.Parent = parent
                return p
            end
            local hook = part("Hook", Vector3.new(0, 20, 0), true, workspace)
            local swing = part("Swing", Vector3.new(4, 16, 0), false, workspace)
            local holder = Instance.new("Folder", swing)
            local hung = Instance.new("Attachment", holder)
            hung.CFrame = CFrame.new(0, 0.5, 0)
            local rope = Instance.new("RopeConstraint")
            rope.Attachment0, rope.Attachment1, rope.Length, rope.Parent = Instance.new("Attachment", hook), hung, 6, workspace
            local model = Instance.new("Model")
            model.Name = "Doomed"
            local inner = Instance.new("Folder", model)
            for i = 1, 4 do
                local p = part("Link" .. i, Vector3.new(-4 - i * 2, 18, 0), false, inner)
                local hinge = Instance.new("HingeConstraint")
                hinge.Attachment0 = Instance.new("Attachment", if i == 1 then hook else inner:FindFirstChild("Link" .. (i - 1)))
                hinge.Attachment1 = Instance.new("Attachment", p)
                hinge.Parent = Instance.new("Folder", p)
            end
            local tie = Instance.new("SpringConstraint")
            tie.Attachment0, tie.Attachment1, tie.Parent = Instance.new("Attachment", swing), Instance.new("Attachment", inner.Link4), workspace
            model.Parent = workspace
        "#);
        let mut seen = Vec::new();
        let before = super::articulated::PASSES.with(std::cell::Cell::get);
        for frame in 0..90 {
            if frame == 30 {
                run(&vm, &engine, "workspace.Doomed:Destroy()");
            }
            crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
            let state = engine.state.borrow();
            let mut parts: Vec<_> = state.dom.descendants(engine.world().workspace).into_iter()
                .filter(|&id| engine.reflection.is_a(state.dom.at(id).class, "BasePart") && &*engine.reflection.class(state.dom.at(id).class).name == "Part")
                .map(|id| format!("{} {:?}", state.dom.at(id).name, crate::world::world_cframe(&state, &engine, id).translation.to_array().map(f32::to_bits)))
                .collect();
            parts.sort();
            drop(state);
            run(&vm, &engine, r#"
                local a = {}
                for _, c in workspace:GetDescendants() do
                    if c:IsA("Constraint") then table.insert(a, `{c.ClassName}={c.Active}`) end
                end
                table.sort(a)
                shared.Active = table.concat(a, ",")
            "#);
            let shared: crate::luau::Table = engine.lua.borrow().shared.as_ref().unwrap().read("shared").unwrap();
            let active: String = shared.read("Active").unwrap();
            assert!(active.contains("RopeConstraint=true"), "{frame}: {active}");
            seen.push(format!("{frame} {parts:?} {active}"));
        }
        (seen, super::articulated::PASSES.with(std::cell::Cell::get) - before)
    };
    let (reused, fewer) = take("1");
    let (each, passes) = take("0");
    assert_eq!(reused, each, "the world after the destroy");
    assert!(fewer < passes, "{fewer} passes with the reuse, {passes} without");
    assert!(each[89].contains("Swing") && !each[89].contains("Link"), "{}", each[89]);
}

/// Welded models put into the Workspace while other parts fall: each assembly's offset is worked out once for the move, not once
/// for each of its parts (gravity.rs assemblies_changed, `R_ENGINE_REGROUP_ONCE`), and the world goes on to the bit as before:
/// every part's position over the frames after, with physics on and off. The walks taken drop.
#[test]
fn a_moved_assembly_is_regrouped_once_for_all_its_parts() {
    use crate::{Engine, RunContext, world::tests::run};
    let take = |physics: bool, once: &str| {
        let job = crate::env_track::Job::new([("R_ENGINE_REGROUP_ONCE", Some(once))]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let engine = Engine::new(Options { physics, mode: "play".into(),
            run_context: RunContext::Server, local_player: false, ..Options::default() }).unwrap();
        let vm = crate::luau::Lua::new().expect("VM");
        crate::lua::start(&vm, &engine).unwrap();
        run(&vm, &engine, r#"
            for i = 1, 3 do
                local p = Instance.new("Part")
                p.Name, p.Size, p.Position = "Falling" .. i, Vector3.one, Vector3.new(i * 3, 30, 0)
                p.Parent = workspace
            end
            local stock = Instance.new("Folder")
            stock.Name = "Stock"
            for m = 1, 3 do
                local model = Instance.new("Model")
                model.Name = "Unit" .. m
                local first
                for i = 1, 4 do
                    local p = Instance.new(if i == 4 then "MeshPart" else "Part")
                    p.Name, p.Size, p.Position = "Piece" .. i, Vector3.one, Vector3.new(m * 10, 20 + i, 0)
                    p.Parent = model
                    if first then
                        local weld = Instance.new("WeldConstraint")
                        weld.Part0, weld.Part1, weld.Parent = first, p, p
                    else
                        first = p
                    end
                end
                model.PrimaryPart = first
                model.Parent = stock
            end
            stock.Parent = game:GetService("ReplicatedStorage")
        "#);
        let mut seen = Vec::new();
        let before = crate::world::joints::steps();
        for frame in 0..60 {
            if frame % 10 == 5 && frame < 40 {
                run(&vm, &engine, &format!("local s = game:GetService('ReplicatedStorage').Stock local m = s:FindFirstChild('Unit{}') if m then m.Parent = workspace end", frame / 10 + 1));
            }
            crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
            let state = engine.state.borrow();
            let mut parts: Vec<_> = state.dom.descendants(engine.world().workspace).into_iter()
                .filter(|&id| engine.reflection.is_a(state.dom.at(id).class, "BasePart") && state.dom.at(id).name.as_bytes() != b"Terrain")
                .map(|id| format!("{} {:?}", state.dom.at(id).name, crate::world::world_cframe(&state, &engine, id).translation.to_array().map(f32::to_bits)))
                .collect();
            parts.sort();
            seen.push(format!("{frame} {parts:?}"));
        }
        (seen, crate::world::joints::steps() - before)
    };
    let mut fewer_somewhere = false;
    for physics in [true, false] {
        let (once, steps_once) = take(physics, "1");
        let (each, steps_each) = take(physics, "0");
        assert_eq!(once, each, "physics {physics}: the world after the moves");
        assert!(steps_once <= steps_each, "physics {physics}: {steps_once} steps once, {steps_each} each");
        fewer_somewhere |= steps_once < steps_each;
        assert!(each[59].contains("Piece4"), "{}", each[59]);
    }
    assert!(fewer_somewhere, "the moves were regrouped once somewhere");
}
