#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;

#[test]
fn a_motor_places_a_chain_across_the_inline_buffer_boundary() {
    let (lua, engine) = crate::world::tests::start_play();
    crate::world::tests::run(&lua, &engine, r#"
            local root = Instance.new("Part")
            root.Anchored, root.CFrame, root.Parent = true, CFrame.new(7, 8, 9), workspace
            local chain = { root }
            local motor = Instance.new("Motor6D")
            for i = 2, 34 do
                local part = Instance.new("Part")
                part.Parent = workspace
                local joint = if i == 2 then motor else Instance.new("Weld")
                joint.Part0, joint.Part1, joint.C0, joint.Parent = chain[i - 1], part, CFrame.new(0, 2, 0), part
                chain[i] = part
            end
            motor.Transform = CFrame.new(3, 0, 0)
            shared.Chain = chain
        "#);
    step_transforms(&engine);
    crate::world::tests::run(&lua, &engine, r#"
            assert(shared.Chain[1].Position == Vector3.new(7, 8, 9))
            for i = 2, 34 do
                assert(shared.Chain[i].Position == Vector3.new(10, 8 + 2 * (i - 1), 9), "part " .. i)
            end
        "#);
}

#[test]
fn welded_mass_adds_the_root_after_its_children_on_each_link_edit() {
    let engine = Engine::new(crate::Options { physics: true, mode: "play".into(), ..Default::default() }).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    crate::lua::start(&vm, &engine).unwrap();
    crate::world::tests::run(&vm, &engine, r#"
            local root = Instance.new("Part")
            root.Size = Vector3.new(64, 64, 32)
            root.CustomPhysicalProperties = PhysicalProperties.new(1, .5, 0)
            root.RootPriority, root.Parent = 100, workspace
            local function child(x)
                local p = Instance.new("Part")
                p.Size = Vector3.new(.125, .125, .32)
                p.CustomPhysicalProperties = root.CustomPhysicalProperties
                p.Position, p.Parent = Vector3.new(x, 0, 0), workspace
                local weld = Instance.new("WeldConstraint")
                weld.Part0, weld.Part1, weld.Parent = root, p, root
                return p, weld
            end
            local first = child(1)
            local second, weld = child(2)
            assert(root.AssemblyMass == 131072.015625, tostring(root.AssemblyMass))
            assert(second.AssemblyMass == root.AssemblyMass)
            weld.Enabled = false
            assert(first.AssemblyMass == 131072, tostring(first.AssemblyMass))
            weld.Enabled = true
            assert(second.AssemblyMass == 131072.015625, tostring(second.AssemblyMass))
        "#);
}

/// A panic in work that raises a joint count (lua/raw.rs guard turns it into an error its script catches) leaves the count as it
/// was: a hook that panics while a Position write rewrites the hub's weld (quiet), while a C0 write's settle places the welded
/// part (placing) and while BulkMoveTo moves the hub (bulk), each write's error caught by its script, and every count is 0 after
/// each; the hub's CFrame write then still carries the welded part.
#[test]
fn a_panic_in_a_counted_write_leaves_no_count_raised() {
    let (lua, engine) = crate::world::tests::start_play();
    crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("step");
    let armed: Rc<Cell<Option<NameId>>> = Rc::new(Cell::new(None));
    {
        let armed = armed.clone();
        engine.hooks.borrow_mut().property_changed.push(Box::new(move |_, _, name| {
            if armed.get() == Some(name) {
                armed.set(None);
                panic!("a hook's panic in a counted write");
            }
        }));
    }
    crate::world::tests::run(
        &lua,
        &engine,
        r#"
            workspace.Gravity = 0
            local Hub = Instance.new("Part")
            Hub.Anchored, Hub.CanCollide, Hub.CFrame, Hub.Parent = true, false, CFrame.new(0, 300, 0), workspace
            local Leaf = Instance.new("Part")
            Leaf.Anchored, Leaf.CanCollide, Leaf.CFrame, Leaf.Parent = false, false, CFrame.new(0, 304, 0), workspace
            local W = Instance.new("Weld")
            W.Part0, W.Part1, W.C0, W.Parent = Hub, Leaf, CFrame.new(0, 4, 0), Leaf
            shared.Hub, shared.Leaf, shared.W = Hub, Leaf, W
            "#,
    );
    let name = |text: &str| engine.reflection.name_id(text).expect("a property");
    let counts = || {
        let state = engine.state.borrow();
        (state.joints.quiet, state.joints.placing, state.joints.bulk)
    };
    for (what, armed_on, write) in [
        ("a Position write rewriting the weld", "C0", "shared.Hub.Position = Vector3.new(1, 300, 0)"),
        ("a C0 write's settle placing the part", "CFrame", "shared.W.C0 = CFrame.new(0, 5, 0)"),
        ("BulkMoveTo", "CFrame", "workspace:BulkMoveTo({ shared.Hub }, { CFrame.new(2, 300, 0) })"),
    ] {
        armed.set(Some(name(armed_on)));
        crate::world::tests::run(&lua, &engine, &format!("assert(not pcall(function() {write} end), 'the panic is an error the script catches')"));
        assert_eq!(armed.get(), None, "{what}: the hook panicked");
        assert_eq!(counts(), (0, 0, 0), "{what}: the counts (quiet, placing, bulk) after the panic");
    }
    crate::world::tests::run(
        &lua,
        &engine,
        "shared.Hub.CFrame = CFrame.new(10, 300, 0) local Gap = (shared.Leaf.Position - shared.Hub.Position).Magnitude assert(math.abs(Gap - 5) < 1e-3, `the welded part is {Gap} studs from the hub`)",
    );
}

/// A part's list walks the joints marked as in a world in the order they were put in, wherever they stand among 20,000 places
/// (blocks of 4,096 places and the words in them), as joints are put in, marked and taken out at random and the holes close,
/// each joint keeping its place.
#[test]
fn a_list_walks_its_joints_in_a_world_in_order() {
    let part = InstanceId { index: 0, generation: 0 };
    let mut list = PartJoints::default();
    let mut indexed: FxHashMap<InstanceId, Indexed> = FxHashMap::default();
    // (the joints in order, and whether each is in a world)
    let mut model: Vec<(InstanceId, bool)> = Vec::new();
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = |bound: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % bound as u64) as usize
    };
    for round in 0..60_000u32 {
        let roll = if round < 20_000 { 0 } else { next(4) };
        if roll <= 1 || model.is_empty() {
            let joint = InstanceId { index: round + 1, generation: 0 };
            let homed = next(3) == 0;
            let place = list.push(joint, homed);
            indexed.insert(joint, Indexed { parts: [Some(part), None], places: [place, 0], taken: 0, named: [0; 2], listed: 0 });
            model.push((joint, homed));
        } else {
            let index = next(model.len());
            let joint = model[index].0;
            let place = indexed[&joint].places[0] as usize;
            assert_eq!(list.slots[place], Some(joint), "round {round}: the joint's place");
            if roll == 2 {
                let homed = next(2) == 0;
                list.mark(place, homed);
                model[index].1 = homed;
            } else {
                list.remove_at(place);
                indexed.remove(&joint);
                model.remove(index);
                if list.slots.len() > 2 * list.live {
                    list.close_holes(part, &mut indexed);
                }
            }
        }
        if round % 997 == 0 || round == 59_999 {
            let walked: Vec<InstanceId> = list.homed().collect();
            let want: Vec<InstanceId> = model.iter().filter(|(_, homed)| *homed).map(|&(joint, _)| joint).collect();
            assert_eq!(walked, want, "round {round}: the joints walked");
            assert_eq!(list.live, model.len(), "round {round}: the joints counted");
        }
    }
}

/// Cached assembly edges invalidate when C0, C1, Attachment0/Attachment1 (even swapped on the same part),
/// attachment CFrames or ResetPropertyToDefault mutate the joint, and deferred broadphase writes refresh on queries.
#[test]
fn cached_edges_and_deferred_broadphase_track_all_mutations() {
    let (lua, engine) = crate::world::tests::start_play();
    crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("step");
    crate::world::tests::run(
        &lua,
        &engine,
        r#"
            workspace.Gravity = 0
            local Root = Instance.new("Part")
            Root.Anchored, Root.CanCollide, Root.CFrame, Root.Parent = true, false, CFrame.new(0, 10, 0), workspace
            local Limb = Instance.new("Part")
            Limb.Anchored, Limb.CanCollide, Limb.CFrame, Limb.Parent = false, false, CFrame.new(0, 12, 0), workspace
            local Motor = Instance.new("Motor6D")
            Motor.Part0, Motor.Part1, Motor.C0, Motor.Parent = Root, Limb, CFrame.new(0, 2, 0), Limb
            Motor.Transform = CFrame.new(1, 0, 0)
            shared.Root, shared.Limb, shared.Motor = Root, Limb, Motor

            local AcRoot = Instance.new("Part")
            AcRoot.Anchored, AcRoot.CanCollide, AcRoot.CFrame, AcRoot.Parent = true, false, CFrame.new(20, 10, 0), workspace
            local AcLimb = Instance.new("Part")
            AcLimb.Anchored, AcLimb.CanCollide, AcLimb.CFrame, AcLimb.Parent = false, false, CFrame.new(20, 12, 0), workspace
            local A0 = Instance.new("Attachment")
            A0.CFrame = CFrame.new(0, 2, 0)
            A0.Parent = AcRoot
            local A0b = Instance.new("Attachment")
            A0b.CFrame = CFrame.new(0, 7, 0)
            A0b.Parent = AcRoot
            local A1 = Instance.new("Attachment")
            A1.Parent = AcLimb
            local Ac = Instance.new("AnimationConstraint")
            Ac.IsKinematic = true
            Ac.Attachment0, Ac.Attachment1, Ac.Parent = A0, A1, AcLimb
            Ac.Transform = CFrame.new(0, 0, 3)
            shared.AcRoot, shared.AcLimb, shared.A0, shared.A0b, shared.Ac = AcRoot, AcLimb, A0, A0b, Ac
            "#,
    );
    crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("step 1");
    crate::world::tests::run(
        &lua,
        &engine,
        r#"
            -- Initial transforms settled
            assert((shared.Limb.Position - Vector3.new(1, 12, 0)).Magnitude < 1e-3, "motor initial: " .. tostring(shared.Limb.Position))
            assert((shared.AcLimb.Position - Vector3.new(20, 12, 3)).Magnitude < 1e-3, "ac initial: " .. tostring(shared.AcLimb.Position))
            -- Mutate C0 on Motor6D and Attachment0.CFrame on AnimationConstraint
            shared.Motor.C0 = CFrame.new(0, 5, 0)
            shared.Motor.Transform = CFrame.new(2, 0, 0)
            shared.A0.CFrame = CFrame.new(0, 4, 0)
            shared.Ac.Transform = CFrame.new(0, 0, 5)
            "#,
    );
    crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("step 2");
    crate::world::tests::run(
        &lua,
        &engine,
        r#"
            assert((shared.Limb.Position - Vector3.new(2, 15, 0)).Magnitude < 1e-3, "motor after C0: " .. tostring(shared.Limb.Position))
            assert((shared.AcLimb.Position - Vector3.new(20, 14, 5)).Magnitude < 1e-3, "ac after A0.CFrame: " .. tostring(shared.AcLimb.Position))
            -- Swap Attachment0 to another attachment on the SAME parent part (component stays intact)
            shared.Ac.Attachment0 = shared.A0b
            shared.Ac.Transform = CFrame.new(0, 0, 1)
            -- ResetPropertyToDefault on Motor6D.C0 (bypasses instance::store -> bumps dom.direct_version)
            shared.Motor:ResetPropertyToDefault("C0")
            shared.Motor.Transform = CFrame.new(4, 0, 0)
            "#,
    );
    crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("step 3");
    crate::world::tests::run(
        &lua,
        &engine,
        r#"
            assert((shared.Limb.Position - Vector3.new(4, 10, 0)).Magnitude < 1e-3, "motor after ResetPropertyToDefault(C0): " .. tostring(shared.Limb.Position))
            assert((shared.AcLimb.Position - Vector3.new(20, 17, 1)).Magnitude < 1e-3, "ac after same-part Attachment0 swap: " .. tostring(shared.AcLimb.Position))
            -- Deferred broadphase writes must still yield exact spatial query hits at the new positions
            local Hits1 = workspace:GetPartBoundsInBox(CFrame.new(4, 10, 0), Vector3.new(2, 2, 2))
            local FoundLimb = false
            for _, p in Hits1 do if p == shared.Limb then FoundLimb = true end end
            assert(FoundLimb, "broadphase finds Limb at post-step position")
            local Hits2 = workspace:GetPartBoundsInBox(CFrame.new(20, 17, 1), Vector3.new(2, 2, 2))
            local FoundAc = false
            for _, p in Hits2 do if p == shared.AcLimb then FoundAc = true end end
            assert(FoundAc, "broadphase finds AcLimb at post-step position")
            "#,
    );
}

/// Studio 0.752, joined_part_digits.luau. Rotation correction moves the root about
/// the centre of mass before a held part's CFrame is written back.
#[test]
fn a_free_weld_settles_about_its_centre_before_a_cframe_write() {
    let (lua, engine) = crate::world::tests::start_play();
    crate::world::tests::run(&lua, &engine, r#"
        workspace.Gravity = 0
        local root, tip = Instance.new("Part"), Instance.new("Part")
        root.Size, tip.Size = Vector3.new(2, 4, 6), Vector3.one
        root.CanCollide, tip.CanCollide = false, false
        root.CFrame, tip.CFrame = CFrame.Angles(0.3, 0.5, 0.7), CFrame.new(2, 1, 0)
        root.Parent, tip.Parent = workspace, workspace
        local joint = Instance.new("Weld")
        joint.Part0, joint.Part1 = root, tip
        joint.C0, joint.Parent = root.CFrame:ToObjectSpace(tip.CFrame), root
        assert(root.Position == Vector3.zero)
        shared.Root, shared.Tip = root, tip
    "#);
    crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    crate::world::tests::run(&lua, &engine, r#"
        assert(shared.Root.Position == Vector3.new(0, 0, 2^-30), tostring(shared.Root.Position))
        shared.Tip.CFrame = shared.Tip.CFrame
        assert(shared.Tip.Position == Vector3.new(2, 1, -1.39698386e-8), tostring(shared.Tip.Position))
    "#);
}

/// Studio 0.751, weld_writes_steps.luau. Products are compared as float32 vectors.
#[test]
fn a_reversed_motor_and_a_chain_of_welds_place_each_part_from_its_parent() {
    let (lua, engine) = crate::world::tests::start_play();
    crate::world::tests::run(&lua, &engine, r#"
        local function Chain(kind, origin)
            local model = Instance.new("Model")
            local at = CFrame.new(origin) * CFrame.Angles(0.3, 0.5, 0.7)
            local parts = {}
            for i = 1, 3 do
                local part = Instance.new("Part")
                part.Size = Vector3.one * (if i == 1 then 4 else 2)
                part.Anchored, part.CanCollide, part.CFrame, part.Parent = i == 1, false, at, model
                parts[i] = part
                at *= CFrame.new(0.7, 2.9, 1.3) * CFrame.Angles(0.2, -0.6, 0.9)
            end
            for i = 1, 2 do
                local joint = Instance.new(kind)
                joint.Part0, joint.Part1 = parts[i], parts[i + 1]
                if joint:IsA("JointInstance") then
                    joint.C0 = CFrame.new(0.37, 1.91, -2.3) * CFrame.Angles(-1.1, 0.2, 0.4)
                    joint.C1 = CFrame.new(-0.6, 0.45, 0.8) * CFrame.Angles(0.9, -0.3, 0.1)
                end
                if kind == "Motor6D" then
                    joint.Part0, joint.Part1 = parts[i + 1], parts[i]
                    joint.Transform = CFrame.new(0.05, -0.11, 0.07) * CFrame.Angles(0.25, 0.1, -0.35)
                end
                joint.Parent = model
            end
            model.Parent = workspace
            return parts
        end
        shared.Motor = Chain("Motor6D", Vector3.new(41.2345657, 100.765404, 156.789993))
        local held = Chain("WeldConstraint", Vector3.new(41.2345657, 100.765404, 196.789993))
        assert(held[3].CFrame.RightVector == Vector3.new(-0.533873737, 0.0322276056, 0.844949722), "second offset")
        local back = Chain("WeldConstraint", Vector3.new(761.234558, 100.765404, 196.789993))
        local start = back[2].Position
        local _ = back[3].CFrame
        back[2].Position = Vector3.new(-7.654321, 93.21, 5.4321)
        back[2].Position = start
        assert(back[3].Position == Vector3.new(758.120117, 102.499214, 201.256912), tostring(back[3].Position))
        local welded = Chain("Weld", Vector3.new(241.234573, 100.765404, 36.7900009))
        welded[2].Position = Vector3.new(-7.654321, 93.21, 5.4321)
        assert(welded[3].Position == Vector3.new(-6.4808569, 91.920517, 3.69814897), "rewritten offset")
    "#);
    step_transforms(&engine);
    crate::world::tests::run(&lua, &engine, r#"
        assert(shared.Motor[2].CFrame.RightVector == Vector3.new(0.986968994, 0.156850442, 0.0359186828), "reverse motor")
    "#);
}

#[test]
fn entering_parts_list_constraints_first_and_parallel_welds_read_the_previous_move() {
    let (lua, engine) = crate::world::tests::start_play();
    crate::world::tests::run(&lua, &engine, r#"
        local model, outside = Instance.new("Model"), Instance.new("Folder")
        local a, b = Instance.new("Part"), Instance.new("Part")
        a.Anchored, a.Parent = true, model
        b.Position, b.Parent = Vector3.new(0, 0, 6), model
        local function join(kind)
            local j = Instance.new(kind)
            j.Part0, j.Part1 = a, b
            if kind == "Weld" then j.C0 = CFrame.new(0, 0, 6) end
            j.Parent = outside
            return j
        end
        local constraint = join("WeldConstraint")
        local first, second = join("Weld"), join("Weld")
        outside.Parent = workspace
        model.Parent = workspace
        assert(a:GetJoints()[1] == constraint)
        model.Parent = nil
        constraint:Destroy()
        model.Parent = workspace
        a.Position = Vector3.new(0, 0, 4)
        assert(second.C0.Z == 2 and first.C0.Z == -2 and b.Position.Z == 6)
    "#);
}

#[test]
fn the_camera_reads_unplaced_parts_between_render_bindings_unless_scriptable() {
    let (lua, engine) = crate::world::tests::start_play();
    crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    crate::world::tests::run(&lua, &engine, r#"
        local run = game:GetService("RunService")
        local a, b, joint
        run:BindToRenderStep("join", Enum.RenderPriority.Camera.Value - 1, function()
            a, b, joint = Instance.new("Part"), Instance.new("Part"), Instance.new("Weld")
            a.Size, b.Size = Vector3.one * 4, Vector3.one * 2
            a.CanCollide, b.CanCollide = false, false
            b.Position = Vector3.new(0, 0, 13)
            a.Parent, b.Parent = workspace, workspace
            joint.Part0, joint.Part1, joint.C0, joint.Parent = a, b, CFrame.new(0, 0, 3), a
        end)
        run:BindToRenderStep("release", Enum.RenderPriority.Camera.Value + 1, function()
            a.CFrame += Vector3.zAxis * 100
            joint.Enabled = false
            shared.Z = b.Position.Z
        end)
    "#);
    crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    crate::world::tests::run(&lua, &engine, "assert(shared.Z == 103) workspace.CurrentCamera.CameraType = Enum.CameraType.Scriptable");
    crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    crate::world::tests::run(&lua, &engine, "assert(shared.Z == 13)");
}

#[test]
fn pivot_to_reports_the_part_where_the_hinge_enters_the_model() {
    let (lua, engine) = crate::world::tests::start_play();
    crate::world::tests::run(&lua, &engine, r#"
        local model = Instance.new("Model")
        local anchor, first, last = Instance.new("Part"), Instance.new("Part"), Instance.new("Part")
        anchor.Anchored, anchor.Parent = true, workspace
        first.Parent, last.Parent = model, model
        first.CanCollide, last.CanCollide = false, false
        local hinge = Instance.new("HingeConstraint")
        hinge.Attachment0 = Instance.new("Attachment", anchor)
        hinge.Attachment1 = Instance.new("Attachment", first)
        hinge.Parent = anchor
        local weld = Instance.new("Weld")
        weld.Part0, weld.Part1, weld.C0, weld.Parent = first, last, CFrame.new(0, 0, 6), model
        model.Parent = workspace
        assert(first.AssemblyRootPart == first)
        shared.Moved = ""
        first:GetPropertyChangedSignal("CFrame"):Connect(function() shared.Moved ..= "first" end)
        last:GetPropertyChangedSignal("CFrame"):Connect(function() shared.Moved ..= "last" end)
        model:PivotTo(model:GetPivot() + Vector3.zAxis * 4)
    "#);
    crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    crate::world::tests::run(&lua, &engine, "assert(shared.Moved == 'first', shared.Moved)");
}
