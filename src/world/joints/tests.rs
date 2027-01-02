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

/// A joint places the parts of a loose assembly from the one AssemblyRootPart names: what a constraint holds to another assembly stays
/// where it is, however large the part that gets welded to it (Studio 0.751, a play test's server and client:
/// tools/parity/probes/loopback/studio_weld_to_held.luau, of which this holds a part; a Part1 pointed at the held part is the rule's
/// alone).
#[test]
fn a_part_that_a_constraint_holds_stays_when_another_is_welded_to_it() {
    let (lua, engine) = crate::world::tests::start_play();
    crate::world::tests::run(&lua, &engine, r#"
        workspace.Gravity = 0
        local V = Vector3.new
        local At = 0
        local function Block(Size, X, Anchored)
            local Made = Instance.new("Part")
            Made.Size, Made.Position, Made.Anchored = V(Size, Size, Size), V(X, 50, At), Anchored == true
            Made.CanCollide, Made.Parent = false, workspace
            return Made
        end
        local function Hold(Kind, A, B)
            local Made = Instance.new(Kind)
            Made.Attachment0, Made.Attachment1 = Instance.new("Attachment", A), Instance.new("Attachment", B)
            Made.Parent = A
            return Made
        end
        local function Join(Kind, A, B, C0)
            local Made = Instance.new(Kind)
            Made.Part0, Made.Part1, Made.C0 = A, B, C0 or CFrame.new(0, 7, 0)
            Made.Parent = A
            return Made
        end
        -- (a small part, one that gets welded to it, and what holds the small one)
        local function Three(Kind, Size, Anchored)
            At += 40
            local Pin, Held, New = Block(Size or 1, 0, Anchored ~= false), Block(2, 0), Block(4, 10)
            local Made = Kind and Hold(Kind, Pin, Held)
            return Held, New, Made
        end
        local function Is(Part, X, Y, Label)
            assert(Part.Position:FuzzyEq(V(X, Y, At), 1e-4), `{Label}: at {Part.Position}`)
        end
        for _, Kind in { "HingeConstraint", "BallSocketConstraint", "RopeConstraint", "PrismaticConstraint" } do
            local Held, New = Three(Kind)
            local Weld = Join("Weld", Held, New)
            Is(Held, 0, 50, Kind .. " holds") Is(New, 0, 57, Kind .. ", the new part")
            assert(New.AssemblyRootPart == Held, Kind)
            Weld.C0 = CFrame.new(0, 9, 0)
            Is(Held, 0, 50, Kind .. ", C0") Is(New, 0, 59, Kind .. ", the new part, C0")
            Weld.Enabled = false
            New.Position = V(5, 50, At)
            Weld.Enabled = true
            Is(Held, 0, 50, Kind .. ", on again") Is(New, 0, 59, Kind .. ", the new part, on again")
        end
        for _, Kind in { false, "AlignPosition", "AlignOrientation", "LineForce", "VectorForce", "Torque" } do
            local Held, New = Three(Kind)
            Join("Weld", Held, New)
            Is(Held, 10, 43, `{Kind} doesn't hold`) Is(New, 10, 50, `{Kind}, the new part`)
            assert(Held.AssemblyRootPart == New, `{Kind}`)
        end
        -- to a loose part: held when that one outranks them both
        local Held, New = Three("BallSocketConstraint", 6, false)
        Join("Weld", Held, New)
        Is(Held, 0, 50, "held to a larger one") Is(New, 0, 57, "the new part")
        Held, New = Three("BallSocketConstraint", 3, false)
        Join("Weld", Held, New)
        Is(Held, 10, 43, "held to a smaller one") Is(New, 10, 50, "the new part")
        -- two welds with nothing read in between, and a model whose welds come with it
        Held, New = Three("HingeConstraint")
        local Next = Block(5, 20)
        Join("Weld", Held, New) Join("Weld", New, Next)
        Is(Held, 0, 50, "two welds") Is(New, 0, 57, "the first") Is(Next, 0, 64, "the second")
        Held, New = Three("HingeConstraint")
        local Model = Instance.new("Model")
        Next = Block(5, 20)
        Next.Parent, New.Parent = Model, Model
        Join("Weld", Held, New).Parent = Model
        Join("Weld", New, Next).Parent = Model
        Model.Parent = workspace
        Is(Held, 0, 50, "a model enters") Is(New, 0, 57, "its first part") Is(Next, 0, 64, "its second")
        -- a weld re-pointed to it, from the side of a pair whose root was just worked out
        Held, New = Three("HingeConstraint")
        Next = Block(3, 20)
        local Turned = Join("Weld", New, nil)
        Join("Weld", New, Next)
        Turned.Part1 = Held
        Is(Held, 0, 50, "re-pointed") Is(New, 0, 43, "the part it hangs from") Is(Next, 0, 50, "and that one's")
        -- turned, it keeps its place to the bit
        Held, New = Three("BallSocketConstraint")
        Held.CFrame *= CFrame.Angles(0.3, 1.1, -0.7)
        local Was = Held.CFrame
        local Weld = Join("Weld", Held, New, CFrame.new(0.3, 5, 1) * CFrame.Angles(0.2, 0.9, 0.1))
        assert(Held.CFrame == Was, "turned")
        Weld.C0 = CFrame.new(0.1, 5, 2) * CFrame.Angles(0.4, 0.9, 0.1)
        assert(Held.CFrame == Was, "turned, C0")
        -- the step's Transforms
        Held, New = Three("BallSocketConstraint")
        shared.Held, shared.New = Held, New
        shared.Motor = Join("Motor6D", Held, New)
        shared.Motor.Transform = CFrame.new(0, 2, 0)
        shared.At = At
    "#);
    step_transforms(&engine);
    crate::world::tests::run(&lua, &engine, r#"
        assert(shared.Held.Position == Vector3.new(0, 50, shared.At), `the step: {shared.Held.Position}`)
        assert(shared.New.Position == Vector3.new(0, 59, shared.At), `the step, the new part: {shared.New.Position}`)
    "#);
    check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
}

/// A server's engine, where a part that a joint moved is unread until something reads it, with `Block`, `Hold` and `Join` in `shared`.
fn held_server() -> (crate::luau::Lua, Rc<Engine>) {
    held_scene(crate::Options { mode: "play".into(), run_context: crate::RunContext::Server, local_player: false, ..Default::default() })
}

fn held_scene(options: crate::Options) -> (crate::luau::Lua, Rc<Engine>) {
    let engine = Engine::new(options).unwrap();
    let lua = crate::luau::Lua::new().expect("VM");
    crate::lua::start(&lua, &engine).unwrap();
    crate::world::tests::run(&lua, &engine, r#"
        workspace.Gravity = 0
        local V = Vector3.new
        local At = 0
        function shared.Block(Size, X, Anchored)
            local Made = Instance.new("Part")
            Made.Size, Made.Position, Made.Anchored = V(Size, Size, Size), V(X, 50, At), Anchored == true
            Made.CanCollide, Made.Parent = false, workspace
            return Made
        end
        function shared.Hold(Kind, A, B)
            local Made = Instance.new(Kind)
            Made.Attachment0, Made.Attachment1 = Instance.new("Attachment", A), Instance.new("Attachment", B)
            Made.Parent = A
            return Made
        end
        function shared.Join(Kind, A, B, C0)
            local Made = Instance.new(Kind)
            Made.Part0, Made.Part1, Made.C0 = A, B, C0 or CFrame.new(0, 7, 0)
            Made.Parent = A
            return Made
        end
        -- (a small part, a larger one, and what holds the small one to an anchored one)
        function shared.Three()
            At += 40
            local Pin, Held, New = shared.Block(1, 0, true), shared.Block(2, 0), shared.Block(4, 10)
            return Held, New, shared.Hold("HingeConstraint", Pin, Held)
        end
        function shared.Is(Part, X, Y, Label)
            assert(Part.Position:FuzzyEq(V(X, Y, At), 1e-3), `{Label}: at {Part.Position}`)
        end
    "#);
    (lua, engine)
}

/// A CFrame write of the larger part takes the held one along for good: a C0 write after it places the larger one again from there.
#[test]
fn a_held_part_stays_where_a_cframe_write_of_its_assembly_took_it() {
    let (lua, engine) = held_server();
    crate::world::tests::run(&lua, &engine, r#"
        local Held, New = shared.Three()
        local Weld = shared.Join("Weld", Held, New)
        shared.Is(Held, 0, 50, "held") shared.Is(New, 0, 57, "the new part")
        New.CFrame += Vector3.new(10, 0, 0)
        Weld.C0 = CFrame.new(0, 9, 0)
        shared.Is(Held, 10, 50, "taken along") shared.Is(New, 10, 59, "the new part, moved")
        -- (and with several parts between them, none read)
        local Held, New = shared.Three()
        local Middle = shared.Block(1, 5)
        shared.Join("Weld", Held, Middle)
        local Weld = shared.Join("Weld", Middle, New)
        New.CFrame += Vector3.new(10, 0, 0)
        Weld.C0 = CFrame.new(0, 9, 0)
        shared.Is(New, 10, 66, "the far part") shared.Is(Middle, 10, 57, "the middle one") shared.Is(Held, 10, 50, "taken along, in a chain")
    "#);
    check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
}

/// A joint that linked a part to an anchored one no longer holds it once it is re-pointed: a RigidConstraint and a kinematic
/// AnimationConstraint, which make one assembly of their parts and no mechanism of two. (A client that has drawn the parts places them
/// at once, for good.)
#[test]
fn a_rigid_attachment_that_is_repointed_holds_nothing_where_it_was() {
    let (lua, engine) = held_scene(crate::Options { mode: "play".into(), ..Default::default() });
    crate::world::tests::run(&lua, &engine, r#"
        shared.Repoint = {}
        for _, Kind in { "RigidConstraint", "AnimationConstraint" } do
            local _, New, Hinge = shared.Three()
            Hinge:Destroy()
            local Pin, Small = shared.Block(1, 0, true), shared.Block(2, 0)
            local Made = Instance.new(Kind)
            if Kind == "AnimationConstraint" then Made.IsKinematic = true end
            Made.Attachment0, Made.Attachment1 = Instance.new("Attachment", Small), Instance.new("Attachment", Pin)
            Made.Parent = Small
            assert(Small.AssemblyRootPart == Pin, Kind)
            table.insert(shared.Repoint, function()
                Made.Attachment1 = Instance.new("Attachment", New)
                assert(New.Position.X == 10, `{Kind}, the larger part: at {New.Position}`)
                assert(Small.Position:FuzzyEq(New.Position, 1e-3), `{Kind}, the smaller one: at {Small.Position}`)
                assert(Small.AssemblyRootPart == New, Kind)
            end)
        end
    "#);
    for _ in 0..3 {
        crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    }
    crate::world::tests::run(&lua, &engine, "for _, Repoint in shared.Repoint do Repoint() end");
    check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
}

/// A legacy Motor turns the part on either side of it the same way, so parts placed from a held one aren't where their root puts them.
/// Once nothing holds it, a part that joins finds the whole assembly placed from its root, and not itself alone.
#[test]
fn a_part_that_joins_an_assembly_no_longer_held_stands_where_its_joint_has_it() {
    let (lua, engine) = held_server();
    crate::world::tests::run(&lua, &engine, r#"
        local Held, New, Hinge = shared.Three()
        local Motor = shared.Join("Motor", Held, New)
        Motor.CurrentAngle = 0.5
        local _, _ = Held.CFrame, New.CFrame
        shared.Is(Held, 0, 50, "held")
        Hinge.Enabled = false
        local Leaf = shared.Block(1, 5)
        local C0 = CFrame.new(3, 0, 0)
        shared.Join("Weld", Held, Leaf, C0)
        local Want = Held.CFrame * C0
        assert(Leaf.CFrame:FuzzyEq(Want, 1e-3), `the leaf is at {Leaf.CFrame} where its part has it at {Want}`)
    "#);
    check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
}

/// Reading a part reads those between it and the one that is held, which is where its joints hang it from, and no other.
#[test]
fn a_read_in_a_held_chain_goes_up_to_the_held_part() {
    let (lua, engine) = held_server();
    crate::world::tests::run(&lua, &engine, r#"
        local function Chain()
            local Held, New = shared.Three()
            local Middle = shared.Block(1, 5)
            return Held, Middle, New, shared.Join("Weld", Held, Middle), shared.Join("Weld", Middle, New)
        end
        local Held, Middle, New, First, Second = Chain()
        shared.Is(New, 0, 64, "the end")
        Second.Enabled = false
        First.Enabled = false
        shared.Is(Middle, 0, 57, "the middle part, read with the end") shared.Is(New, 0, 64, "the end, alone") shared.Is(Held, 0, 50, "held")
        Held, Middle, New, First, Second = Chain()
        shared.Is(Middle, 0, 57, "the middle part")
        Second.Enabled = false
        First.Enabled = false
        shared.Is(New, 10, 50, "the end, which nothing read") shared.Is(Middle, 0, 57, "the middle part, alone")
        -- (a write of a rank that leaves the root and what is held as they were changes nothing of that)
        for _, Rank in { function(Part) Part.Massless = true end, function(Part) Part.Name = "Other" end, function(Part) Part.RootPriority = 1 Part.RootPriority = 0 end } do
            Held, Middle, New, First, Second = Chain()
            New.RootPriority = 2
            Rank(Middle)
            shared.Is(Middle, 0, 57, "the middle part, ranked again")
            Second.Enabled = false
            First.Enabled = false
            shared.Is(New, 10, 50, "the end, which nothing read")
        end
    "#);
    check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
}

/// [`check_index`] looks at a held assembly from the part that is held, to the bit, also far away and once nothing holds it any more; and
/// a part half a thousandth of a stud off is an error.
#[test]
fn the_index_check_goes_from_the_part_that_was_held() {
    let (lua, engine) = held_server();
    let check = || check_index(&mut engine.state.borrow_mut(), &engine.reflection);
    for (x, offset) in [(0.1, "1, 0, 0"), (0.3, "10000.3, 5000.7, -2000.1")] {
        crate::world::tests::run(&lua, &engine, &format!(r#"
            local Held, New, Hinge = shared.Three()
            New.Name = "New"
            Held.CFrame = CFrame.new({x}, 50, 0) * CFrame.Angles(0.3, 1.1, -0.7)
            shared.Join("Weld", Held, New, CFrame.new({offset}) * CFrame.Angles(0.2, 0.9, 0.1))
            local _, _ = Held.CFrame, New.CFrame
            shared.Hinge, shared.New = Hinge, New
        "#));
        {
            let state = engine.state.borrow();
            let new = state.dom.find_child(engine.world().workspace, b"New").unwrap();
            let found = &state.joints.components[&new];
            assert!(found.settled.get() && found.about.get().is_some_and(|about| about != new), "settled from the part that is held");
        }
        check().expect("held");
        crate::world::tests::run(&lua, &engine, "shared.Hinge.Enabled = false");
        check().expect("no longer held");
        crate::world::tests::run(&lua, &engine, "shared.New.Name = 'Done'");
    }
    crate::world::tests::run(&lua, &engine, r#"
        local Held, New = shared.Three()
        New.Name = "Off"
        shared.Join("Weld", Held, New)
        local _, _ = Held.CFrame, New.CFrame
    "#);
    check().expect("a third one");
    {
        let part = engine.state.borrow().dom.find_child(engine.world().workspace, b"Off").unwrap();
        let cframe = engine.reflection.name_id("CFrame").unwrap();
        let mut state = engine.state.borrow_mut();
        let mut at = crate::world::frame::affine_of(state.dom.raw_get(part, cframe));
        at.translation.x += 5e-4;
        // (as the joints place a part: its component still counts as settled)
        state.joints.placing += 1;
        crate::instance::raw_set_unsignalled(&mut state, &engine.reflection, &engine.hooks.borrow(), part, cframe, crate::world::frame::cframe_value(&at));
        state.joints.placing -= 1;
    }
    assert!(check().is_err_and(|error| error.contains("not where its joints put it")));
}

/// A part whose place is not a number has it all the same: it isn't placed a second time, from the root.
#[test]
fn a_held_chain_with_a_place_that_is_not_a_number_is_placed_once() {
    let (lua, engine) = held_server();
    crate::world::tests::run(&lua, &engine, r#"
        local Held, New = shared.Three()
        local Middle = shared.Block(1, 5)
        local Rigid = Instance.new("RigidConstraint")
        local Nowhere = Instance.new("Attachment", Held)
        Nowhere.CFrame = CFrame.new(0 / 0, 0, 0)
        Rigid.Attachment0, Rigid.Attachment1, Rigid.Parent = Nowhere, Instance.new("Attachment", Middle), Held
        assert(Middle.Position.X ~= Middle.Position.X, "the middle part's place is not a number")
        local Motor = Instance.new("Motor")
        Motor.Part0, Motor.Part1, Motor.CurrentAngle, Motor.Parent = Middle, New, 0.5, Middle
        shared.Is(Held, 0, 50, "held")
        assert(Middle.CFrame.RightVector:FuzzyEq(Vector3.xAxis, 1e-3), `the middle part is turned: {Middle.CFrame.RightVector}`)
        assert(New.CFrame.RightVector:FuzzyEq(Vector3.new(math.cos(0.5), math.sin(0.5), 0), 1e-3), `the end: {New.CFrame.RightVector}`)
    "#);
}

/// A posed chain of hinged assemblies finds its mechanism in one walk of the chain when a constraint elsewhere comes and goes, not in
/// one for each assembly, and keeps what it found when a part without joints does.
#[test]
fn a_long_held_chain_is_walked_once_for_a_change_elsewhere() {
    let (lua, engine) = held_scene(crate::Options { mode: "play".into(), run_context: crate::RunContext::Server, local_player: false, ..Default::default() });
    crate::world::tests::run(&lua, &engine, r#"
        shared.Motors = {}
        local Last = shared.Block(1, 0)
        Last.Anchored = true
        for Index = 1, 200 do
            local Held, Large, Motor = shared.Block(1, Index * 8), shared.Block(3, Index * 8), Instance.new("Motor6D")
            shared.Hold("HingeConstraint", Last, Held)
            Motor.C0, Motor.Part0, Motor.Part1, Motor.Parent = CFrame.new(0, 3, 0), Held, Large, Held
            shared.Motors[Index], Last = Motor, Large
        end
        shared.A, shared.B = shared.Block(1, -50), shared.Block(1, -60)
    "#);
    let pose = |change: &str| {
        let mut taken: u64 = 0;
        for turn in 1..=3 {
            crate::world::tests::run(&lua, &engine, change);
            let before = steps();
            crate::world::tests::run(&lua, &engine, &format!("for _, Motor in shared.Motors do Motor.Transform = CFrame.Angles(0, {turn} / 10, 0) end"));
            crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
            taken = taken.max(steps() - before);
        }
        taken
    };
    let still = pose("");
    let part = pose("shared.Block(1, -90):Destroy()");
    let hold = pose("shared.Hold('RopeConstraint', shared.A, shared.B):Destroy()");
    assert!(part <= still + 50, "a part made and destroyed: {part} steps, {still} without");
    // (a walk of the chain looks at each assembly, at its two hinges from there and back, and at each as it goes on: some 7 steps; a walk for
    // each assembly takes 200 times that)
    assert!(hold <= still + 200 * 8, "200 posed assemblies: {still} steps, {hold} with a rope made and destroyed");
    assert!(still <= 200 * 6, "200 posed assemblies: {still} steps");
    check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
}

/// What the kept components know of the constraints at their parts, of their mechanism and of the part they were placed from is what a
/// fresh walk finds, after every two to five of some 10,000 changes picked at random (the check makes what was dropped anew): welds and
/// motors made, re-pointed, switched and written, hinges, a RigidConstraint, an AnimationConstraint and an AlignPosition switched, parts
/// moved, anchored, resized and taken out of the world, alone or with their model, and any of them destroyed or cloned.
#[test]
fn held_assemblies_hold_together_through_changes_picked_at_random() {
    for (server, seed) in [(true, 1), (true, 7), (false, 3), (true, 4), (true, 5), (false, 6)] {
        let (lua, engine) = changes_at_random(server, seed, true);
        for change in 0..500 {
            crate::world::tests::run(&lua, &engine, &format!("for _ = 1, {} do shared.Change() end", 2 + change % 4));
            if change % 50 == 49 {
                crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
            }
            check_index(&mut engine.state.borrow_mut(), &engine.reflection).unwrap_or_else(|error| panic!("seed {seed}, change {change}: {error}"));
        }
    }
}

/// Until something reads where the parts are, each assembly stands by what holds it now, whichever change came last: after every one of
/// those changes (but reads and `CFrame` writes) no joint has moved the part that its assembly is placed from away from where it stood.
/// What is kept of the mechanisms is then what a fresh walk finds, also after a few changes of other seeds that found something missing.
#[test]
fn whatever_changed_last_an_unread_assembly_stands_by_the_part_it_is_held_at() {
    let mut held = 0;
    for (seed, moves, changes) in (1..=12).map(|seed| (seed, false, 400)).chain([(110, false, 1), (111, false, 34), (146, false, 20), (474, false, 16), (2, true, 60), (285, true, 80)]) {
        let (lua, engine) = changes_at_random(true, seed, moves);
        for change in 0..changes {
            crate::world::tests::run(&lua, &engine, "shared.Change()");
            if !moves {
                let moved = held_where_joints_moved_it(&engine);
                assert!(moved.is_none(), "seed {seed}, change {change} ({}): {moved:?}", last_change(&lua, &engine));
                held += usize::from(unread_and_held(&engine));
            }
            if moves || change % 3 == 0 {
                let checked = check_index(&mut engine.state.borrow_mut(), &engine.reflection);
                checked.unwrap_or_else(|error| panic!("seed {seed}, change {change} ({}): {error}", last_change(&lua, &engine)));
            }
            if change % 20 == 19 {
                crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
            }
        }
    }
    assert!(held > 150, "an unread assembly that is held away from its root, after {held} of 4,800 changes");
}

/// Whether a constraint holds a loose assembly with an unread part at another part than its own root
fn unread_and_held(engine: &Engine) -> bool {
    let state = &mut *engine.state.borrow_mut();
    let unread: Vec<InstanceId> = state.joints.unread.parts().collect();
    unread.into_iter().any(|part| {
        let root = root_part(state, &engine.reflection, part).unwrap_or(part);
        mechanism::placing_root(state, &engine.reflection, root) != root
    })
}

/// A part that its assembly is placed from and that a joint moved since something read its place
fn held_where_joints_moved_it(engine: &Engine) -> Option<InstanceId> {
    let state = &mut *engine.state.borrow_mut();
    let unread: Vec<InstanceId> = state.joints.unread.parts().collect();
    unread.into_iter().find(|&part| {
        let root = root_part(state, &engine.reflection, part).unwrap_or(part);
        mechanism::placing_root(state, &engine.reflection, root) == part
    })
}

/// Which of them `shared.Change` made last
fn last_change(lua: &crate::luau::Lua, engine: &Rc<Engine>) -> String {
    crate::world::tests::run(lua, engine, "print(shared.What)");
    engine.state.borrow().output.entries.iter().last().expect("printed").message.to_string()
}

/// Some parts, joints and constraints, and `shared.Change`, which changes one of them; `moves`: also where a part is, and it reads it.
fn changes_at_random(server: bool, seed: u32, moves: bool) -> (crate::luau::Lua, Rc<Engine>) {
    let (lua, engine) = held_scene(crate::Options {
        mode: "play".into(),
        run_context: if server { crate::RunContext::Server } else { crate::RunContext::Client },
        local_player: !server,
        ..Default::default()
    });
    crate::world::tests::run(&lua, &engine, &format!(r#"
        local Random = Random.new({seed})
        local Rings = {seed} > 3
        local function Pick(List) return List[Random:NextInteger(1, #List)] end
        local Parts, Joints, Holds = {{}}, {{}}, {{}}
        for Index = 1, 12 do
            Parts[Index] = shared.Block(Random:NextInteger(1, 6), Index * 10, Index == 1 or Rings and {moves} and Index % 4 == 0)
            Parts[Index].RootPriority = if Rings then Random:NextInteger(0, 3) else 0
        end
        -- (without reads: few joints and few anchored parts, for many loose assemblies that something holds)
        for Index = 1, if {moves} then 14 else 7 do
            local Made = Instance.new(if Index % 5 == 0 then "Motor" elseif Index % 7 == 0 then "Motor6D" elseif Index % 4 == 0 then "WeldConstraint" else "Weld")
            Made.Enabled = Index % 3 ~= 0
            Made.Part0, Made.Part1, Made.Parent = Pick(Parts), Pick(Parts), workspace
            Joints[Index] = Made
        end
        -- (welds that close a ring, which several anchored parts share out)
        if Rings and {moves} then
            for Index = 1, 11 do
                Joints[Index].Part0, Joints[Index].Part1, Joints[Index].Enabled = Parts[Index], Parts[Index + 1], true
            end
        end
        for Index, Kind in {{ "HingeConstraint", "BallSocketConstraint", "RopeConstraint", "AlignPosition", "RigidConstraint", "HingeConstraint", "AnimationConstraint" }} do
            Holds[Index] = shared.Hold(Kind, Pick(Parts), Pick(Parts))
            Holds[Index].Parent = workspace
        end
        local Model = Instance.new("Model")
        Model.Parent = workspace
        -- (a clone takes the place of the one it is of, which is destroyed or stays in the world)
        local function Cloned(List)
            local Index = Random:NextInteger(1, #List)
            local Was = List[Index]
            local Made = Was:Clone()
            List[Index] = Made
            Made.Parent = if Was.Parent and Was.Parent:IsDescendantOf(workspace) then Was.Parent else workspace
            if Random:NextInteger(1, 4) > 1 then Was:Destroy() end
        end
        -- (a part that is anchored, if there is one: what a joint to one holds and lets go of)
        local function Fixed()
            for _ = 1, 20 do
                local Part = Pick(Parts)
                if Part.Anchored then return Part end
            end
            return Pick(Parts)
        end
        local Changes = {{
            function() local Joint = Pick(Joints) Joint.Part1, Joint.Enabled = Fixed(), true end,
            function() local Joint = Pick(Joints) Joint.Enabled = false Joint.Part0 = Fixed() Joint.Enabled = true end,
            function() Fixed().Parent = nil end,
            function()
                local List, Index = Joints, Random:NextInteger(1, #Joints)
                local Was = List[Index]
                local Made = Instance.new(Was.ClassName)
                Was:Destroy()
                Made.Part0, Made.Part1, Made.Parent = Pick(Parts), Pick(Parts), workspace
                List[Index] = Made
            end,
            function()
                local Index = Random:NextInteger(1, #Holds)
                local Kind = Holds[Index].ClassName
                Holds[Index]:Destroy()
                Holds[Index] = shared.Hold(Kind, Pick(Parts), Pick(Parts))
                Holds[Index].Parent = workspace
            end,
            function()
                local Index = Random:NextInteger(1, #Parts)
                Parts[Index]:Destroy()
                Parts[Index] = shared.Block(Random:NextInteger(1, 6), Index * 10)
            end,
            function() Cloned(Joints) end,
            function() Cloned(Holds) end,
            function() Cloned(Parts) end,
            function() Pick(Parts).Parent = Model end,
            function() Pick(Parts).Parent = Model end,
            function() Model.Parent = if Model.Parent then nil else workspace end,
            function() Model.Parent = workspace end,
            function() Holds[7].IsKinematic = not Holds[7].IsKinematic end,
            function() local Joint = Pick(Joints) Joint.Enabled = not Joint.Enabled end,
            function() local Joint = Pick(Joints) Joint.Enabled = not Joint.Enabled end,
            function() Pick(Joints).Part1 = Pick(Parts) end,
            function() Pick(Joints).Part0 = Pick(Parts) end,
            function() local Joint = Pick(Joints) if Joint:IsA("JointInstance") then Joint.C0 = CFrame.new(Random:NextInteger(-5, 5), 3, 0) * CFrame.Angles(0.1, 0.7, 0) end end,
            function() local Joint = Pick(Joints) if Joint:IsA("Motor") then Joint.CurrentAngle = Random:NextNumber() end end,
            function() local Hold = Pick(Holds) Hold.Enabled = not Hold.Enabled end,
            function()
                -- (one that went with its part has its Parent locked)
                local Hold = Pick(Holds)
                if Hold.Attachment0 and Hold.Attachment0.Parent then Hold.Attachment0.Parent = Pick(Parts) else Hold.Attachment0 = Instance.new("Attachment", Pick(Parts)) end
            end,
            function() Pick(Holds).Attachment1 = Instance.new("Attachment", Pick(Parts)) end,
            function() local Hold = Pick(Holds) Hold.Parent = if Hold.Parent then nil else workspace end,
            function() local Part = Pick(Parts) Part.RootPriority = Random:NextInteger(0, 3) end,
            function() local Part = if {moves} then Pick(Parts) else Fixed() Part.Anchored = not Part.Anchored end,
            function() local Part = Pick(Parts) Part.Anchored = false end,
            function() Pick(Parts).Size = Vector3.one * Random:NextInteger(1, 6) end,
            function() local Part = Pick(Parts) Part.Parent = if Part.Parent then nil else workspace end,
            function() local _ = Pick(Parts).AssemblyRootPart end,
            function() for _, Part in Parts do local _ = Part.AssemblyRootPart end end,
            -- (a constraint between two parts of one assembly)
            function()
                local Joint, Index = Pick(Joints), Random:NextInteger(1, #Holds)
                if Joint.Part0 and Joint.Part1 then
                    local Kind = Holds[Index].ClassName
                    Holds[Index]:Destroy()
                    Holds[Index] = shared.Hold(Kind, Joint.Part0, Joint.Part1)
                    Holds[Index].Parent = workspace
                end
            end,
            -- (a held part out and back at once)
            function() local Part = Pick(Parts) local Was = Part.Parent Part.Parent = nil Part.Parent = Was end,
        }}
        if {moves} then
            table.insert(Changes, function() Pick(Parts).CFrame += Vector3.new(Random:NextInteger(-9, 9), 0, 1) end)
            table.insert(Changes, function() local _ = Pick(Parts).Position end)
        end
        -- (what comes after one that leaves no part unread waits for the next read of a mechanism)
        if {moves} and {seed} % 3 == 1 then
            for _ = 1, 3 do table.insert(Changes, function() for _, Part in Parts do local _ = Part.Position end end) end
            table.insert(Changes, function()
                local Index = Random:NextInteger(1, #Holds)
                local Kind = Holds[Index].ClassName
                Holds[Index]:Destroy()
                Holds[Index] = shared.Hold(Kind, Fixed(), Pick(Parts))
                Holds[Index].Parent = workspace
            end)
            -- (models that come and go with several joints to what stays: a weld and a constraint to the same part, and a pair of their own)
            local Visitors = {{}}
            for Index = 1, 3 do
                local Visitor = Instance.new("Model")
                local Own = {{}}
                for Place = 1, 3 do
                    Own[Place] = shared.Block(Random:NextInteger(1, 6), 200 + Index * 40 + Place * 10)
                    Own[Place].Parent = Visitor
                end
                local Made = {{ Instance.new("Weld"), Instance.new("Weld"), shared.Hold("HingeConstraint", Own[1], Own[2]) }}
                local First = Random:NextInteger(1, 3)
                Made[1].Part0, Made[1].Part1, Made[1].Parent = Own[First % 3 + 1], Own[(First + 1) % 3 + 1], if Index == 1 then Visitor else workspace
                Made[2].Part1, Made[2].Parent, Made[3].Parent = Own[First], workspace, workspace
                Made[3].Attachment0.Parent = Own[First]
                Visitors[Index] = {{ Visitor, Made[2], Made[3] }}
            end
            for _ = 1, 8 do
                table.insert(Changes, function()
                    local Visitor, Weld, Hinge = table.unpack(Pick(Visitors))
                    if Visitor.Parent then
                        Visitor.Parent = nil
                        Weld.Part0 = Pick(Parts)
                        Hinge.Attachment1 = Instance.new("Attachment", if Random:NextInteger(1, 4) > 1 then Weld.Part0 else Pick(Parts))
                    else
                        Visitor.Parent = workspace
                    end
                end)
            end
        end
        function shared.Change()
            local Change = Pick(Changes)
            Change()
            shared.What = `line {{debug.info(Change, "l")}}`
        end
    "#));
    (lua, engine)
}

/// Of several anchored parts welded to each other each roots an assembly of its own. A weld that goes while another way is left can hang
/// a part from another one of them, and what that part holds is then held from there.
#[test]
fn a_part_that_hangs_from_another_anchored_one_holds_from_there() {
    let (lua, engine) = held_server();
    crate::world::tests::run(&lua, &engine, r#"
        local Block, Join, Hold = shared.Block, shared.Join, shared.Hold
        local A, B, C = Block(1, 0, true), Block(1, 20, true), Block(1, 40, true)
        A.RootPriority, B.RootPriority, C.RootPriority = 30, 10, 20
        local T, H, R = Block(1, 60), Block(2, 80), Block(4, 100)
        Join("Weld", A, B)
        local First = Join("Weld", A, T)
        Join("Motor6D", B, T)
        Hold("HingeConstraint", T, H) Hold("HingeConstraint", C, R)
        shared.Weld = Join("Weld", H, R)
        assert(H.AssemblyRootPart == H, `held from A: {H.AssemblyRootPart.Size}`)
        First.Enabled = false
        assert(T.AssemblyRootPart == B)
        shared.H, shared.R, shared.Was = H, R, H.CFrame
        assert(H.AssemblyRootPart == R, `held from C: {H.AssemblyRootPart.Size}`)
    "#);
    check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
    crate::world::tests::run(&lua, &engine, r#"
        local Was = shared.R.CFrame
        shared.Weld.C0 = CFrame.new(0, 9, 0)
        assert(shared.R.CFrame == Was and shared.H.CFrame ~= shared.Was, "the C0 write moves the part that isn't held")
    "#);
    check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
}

/// On a server the part that stays is the one that is held when something first reads where the parts are, however the constraint came or
/// went after the weld: by its Parent, Enabled or an attachment, its own or one further along the chain, with the part it leads to, by that
/// one's Anchored or by a weld of that one to an anchored part.
#[test]
fn a_constraint_that_comes_or_goes_after_the_weld_decides_which_part_stays() {
    let (lua, engine) = held_server();
    crate::world::tests::run(&lua, &engine, r#"
        local Nothing = function() end
        -- (the part at the end of the chain hangs from an anchored one)
        local function Pinned(P, On)
            P.Anchored = false
            local Base = shared.Block(3, -60, true)
            local Weld = shared.Join("Weld", Base, P, CFrame.identity)
            Weld.Enabled = On
            shared.Base, shared.Weld = Base, Weld
        end
        local function Model(P)
            Pinned(P, true)
            local Made = Instance.new("Model")
            shared.Base.Parent, P.Parent, Made.Parent = Made, Made, workspace
            return Made
        end
        local Ways = {
            { "its part's weld to an anchored one enabled", true, function(_, P) Pinned(P, false) end, function() shared.Weld.Enabled = true end },
            { "its part's weld to an anchored one re-pointed", true, function(_, P) Pinned(P, true) shared.Weld.Part0 = nil end, function() shared.Weld.Part0 = shared.Base end },
            { "its part's weld to an anchored one made", true, function(_, P) Pinned(P, true) shared.Weld.Parent = nil end, function() shared.Weld.Parent = workspace end },
            { "what its part is welded to anchored", true, function(_, P) Pinned(P, true) shared.Base.Anchored = false shared.Base.Size = Vector3.one end, function() shared.Base.Anchored = true end },
            { "its part and an anchored one come in", true, function(_, P) shared.Model = Model(P) shared.Model.Parent = nil end, function() shared.Model.Parent = workspace end },
            { "its part's weld to an anchored one disabled", false, function(_, P) Pinned(P, true) end, function() shared.Weld.Enabled = false end },
            { "its part's weld to an anchored one destroyed", false, function(_, P) Pinned(P, true) end, function() shared.Weld:Destroy() end },
            { "its part's weld to an anchored one points to nothing", false, function(_, P) Pinned(P, true) end, function() shared.Weld.Part0 = nil end },
            { "the anchored one destroyed", false, function(_, P) Pinned(P, true) end, function() shared.Base:Destroy() end },
            { "the anchored one taken out", false, function(_, P) Pinned(P, true) end, function() shared.Base.Parent = nil end },
            { "its part and the anchored one taken out", false, function(_, P) shared.Model = Model(P) end, function() shared.Model.Parent = nil end },
            { "Parent set", true, function(Made) Made.Parent = nil end, function(Made, P) Made.Parent = P end },
            { "Attachment1 set", true, function(Made) shared.End = Made.Attachment1 Made.Attachment1 = nil end, function(Made) Made.Attachment1 = shared.End end },
            { "the attachment moved", true, function(Made) shared.End = Made.Attachment1.Parent Made.Attachment1.Parent = Made.Parent end, function(Made) Made.Attachment1.Parent = shared.End end },
            { "Enabled set", true, function(Made) Made.Enabled = false end, function(Made) Made.Enabled = true end },
            { "anchored", true, function(_, P) P.Anchored = false end, function(_, P) P.Anchored = true end },
            { "destroyed", false, Nothing, function(Made) Made:Destroy() end },
            { "Attachment1 nil", false, Nothing, function(Made) Made.Attachment1 = nil end },
            { "the attachment destroyed", false, Nothing, function(Made) Made.Attachment1:Destroy() end },
            { "disabled", false, Nothing, function(Made) Made.Enabled = false end },
            { "the other part destroyed", false, Nothing, function(_, P) P:Destroy() end },
            { "let go", false, Nothing, function(_, P) P.Anchored = false end },
        }
        for _, Links in { 0, 1, 3 } do
            for _, Way in Ways do
                local Held, New, Hinge = shared.Three()
                Hinge:Destroy()
                local Pin = shared.Block(1, 0, true)
                -- (the chain's others, smaller than the two: one of them is welded to another, for the walk to cross)
                local Last, First = Pin, nil
                for Index = 1, Links do
                    local Link = shared.Block(1, -5 * Index)
                    local Made = shared.Hold("RopeConstraint", Last, Link)
                    First, Last = First or Made, Link
                    if Index == 2 then
                        Last = shared.Block(1, -5 * Index, false)
                        shared.Join("Weld", Link, Last, CFrame.identity)
                    end
                end
                local Made = shared.Hold("RopeConstraint", Last, Held)
                First = First or Made
                local Name = `{Way[1]}, {Links} between`
                Way[3](First, Pin)
                shared.Join("Weld", Held, New)
                Way[4](First, Pin)
                if Way[2] then
                    shared.Is(Held, 0, 50, Name) shared.Is(New, 0, 57, `{Name}, the new part`)
                    assert(New.AssemblyRootPart == Held, Name)
                else
                    shared.Is(Held, 10, 43, Name) shared.Is(New, 10, 50, `{Name}, the new part`)
                    assert(Held.AssemblyRootPart == New, Name)
                end
            end
        end
        -- once it is read, it stays
        local Held, New, Hinge = shared.Three()
        shared.Join("Weld", Held, New)
        local _ = New.Position
        Hinge.Enabled = false
        shared.Is(Held, 0, 50, "read") shared.Is(New, 0, 57, "read, the new part")
    "#);
    check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
}

/// A legacy Motor with an angle turns the part on either side of it the same way. Moving a held assembly, by either of its parts or by a
/// PivotTo, turns neither; a hinge that goes leaves the joints to place the held part from the other one, which turns it by both angles.
/// (The numbers are Studio's: loopback/studio_weld_to_held.luau "a Motor with an angle".)
#[test]
fn a_held_part_beside_a_motor_with_an_angle_is_moved_without_a_turn() {
    for motor in ["Motor", "Motor6D"] {
        let (lua, engine) = held_server();
        crate::world::tests::run(&lua, &engine, &format!(r#"
            local V = Vector3.new
            local Held, New, Hinge = shared.Three()
            local Motor = shared.Join("{motor}", Held, New)
            Motor.CurrentAngle = 0.5
            local function Moves(Name, By, Write)
                local A, B = Held.CFrame, New.CFrame
                Write()
                assert(Held.CFrame:FuzzyEq(A + By, 1e-4), `{{Name}}: the held part from {{A}} to {{Held.CFrame}}`)
                assert(New.CFrame:FuzzyEq(B + By, 1e-4), `{{Name}}: the other from {{B}} to {{New.CFrame}}`)
            end
            local By = V(10, 0, 0)
            Moves("New", By, function() New.CFrame += By end)
            Moves("Held", By, function() Held.CFrame += By end)
            Moves("PivotTo", By, function() New:PivotTo(New:GetPivot() + By) end)
            local Model = Instance.new("Model")
            Model.Parent = workspace
            Held.Parent, New.Parent = Model, Model
            Moves("the model", By, function() Model:PivotTo(Model:GetPivot() + By) end)
            Moves("a rank", V(), function() New.Name = "New" end)
            local A = Held.CFrame
            Motor.C0 = CFrame.new(0, 9, 0)
            assert(Held.CFrame == A, "C0")
            Motor.C0 = CFrame.new(0, 7, 0)
            shared.Held, shared.New, shared.Hinge, shared.Motor = Held, New, Hinge, Motor
        "#));
        check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index, moved");
        crate::world::tests::run(&lua, &engine, r#"
            local Held, New = shared.Held, shared.New
            local A, B = Held.CFrame, New.CFrame
            shared.Hinge.Enabled = false
            local Off = Held.Position - A.Position
            assert(New.CFrame == B, "off")
            assert(Off:FuzzyEq(Vector3.new(7 * math.sin(1), 7 - 7 * math.cos(1), 0), 1e-3), `off: {Off}`)
            local _, Turned = A.Rotation:ToObjectSpace(Held.CFrame.Rotation):ToAxisAngle()
            assert(math.abs(Turned - 1) < 1e-3, `off, turned {Turned}`)
        "#);
        check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index, no longer held");
        assert!(engine.state.borrow().joints.is_angled(), "{motor}: it turns its parts");
        for change in ["Enabled = false", "Enabled = true", "CurrentAngle = 0", "CurrentAngle = 1", "Parent = nil"] {
            crate::world::tests::run(&lua, &engine, &format!("shared.Motor.{change} local _ = shared.New.CFrame"));
            let turns = matches!(change, "Enabled = true" | "CurrentAngle = 1");
            assert_eq!(engine.state.borrow().joints.is_angled(), turns, "{motor}: {change}");
        }
    }
}

/// Reading where the parts of a long welded chain are, one by one, takes the same for each, in any order: held at one end, with its root at
/// the other, a part is read with those between it and the end that stays.
#[test]
fn a_held_chain_is_read_in_steps_that_grow_with_its_length() {
    for order in ["Index", "Count + 1 - Index", "Mixed[Index]"] {
        let read = |count: usize| {
            let (lua, engine) = held_server();
            crate::world::tests::run(&lua, &engine, &format!(r#"
                local Count, Mixed, Random = {count}, {{}}, Random.new(1)
                local Parts = {{ shared.Block(1, 0) }}
                shared.Hold("HingeConstraint", shared.Block(1, 0, true), Parts[1])
                for Index = 2, Count do
                    Parts[Index] = shared.Block(if Index == Count then 3 else 1, 0)
                    shared.Weld = shared.Join("Weld", Parts[Index - 1], Parts[Index])
                    shared.First = shared.First or shared.Weld
                end
                for Index = 1, Count do table.insert(Mixed, Random:NextInteger(1, Index), Index) end
                assert(Parts[1].AssemblyRootPart == Parts[1])
                shared.First.C0 = CFrame.new(0, 8, 0)
                function shared.Read()
                    for Index = 1, Count do
                        local Read = {order}
                        assert(math.abs(Parts[Read].Position.Y - (if Read == 1 then 50 else 44 + 7 * Read)) < 0.1, Read)
                    end
                end
            "#));
            assert_eq!(engine.state.borrow().joints.unread.len(), count - 1, "all but the one that is held are unread");
            let before = steps();
            crate::world::tests::run(&lua, &engine, "shared.Read()");
            steps() - before
        };
        let taken = [250, 500, 1000].map(read);
        eprintln!("steps to read a held chain of 250, 500 and 1,000 by {order}: {taken:?}");
        assert!(taken[1] <= taken[0] * 21 / 10 && taken[2] <= taken[1] * 21 / 10, "by {order}: {taken:?} steps");
    }
}

/// One change at each of many parts on hinges to one platform, one after another and each read after it, takes the same for each however many
/// there are, with as many others of every kind beside them: rigs on holders of their own, mechanisms of two loose parts, and welded parts
/// that nothing read since a joint moved them.
#[test]
fn a_change_at_each_of_many_held_parts_takes_the_same_however_many_there_are() {
    let mut grown = Vec::new();
    for (case, ready, change) in [
        ("a weld made", "", "Join(I)"),
        ("a weld made and destroyed", "", "Join(I):Destroy()"),
        ("a weld switched off and on", "Join(I)", "Welds[I].Enabled = false Read(I) Welds[I].Enabled = true"),
        ("a weld re-pointed", "Join(I)", "Welds[I].Part1 = Spare[I]"),
        ("a C0 written", "Join(I)", "Welds[I].C0 = CFrame.new(0, 9, 0)"),
        ("a CFrame written", "Join(I)", "Large[I].CFrame += Vector3.xAxis"),
        ("a hinge switched off and on", "Join(I)", "Holds[I].Enabled = false Read(I) Holds[I].Enabled = true"),
        ("a hinge destroyed", "Join(I)", "Holds[I]:Destroy()"),
        ("a hinge's Attachment1 set", "Join(I)", "Holds[I].Attachment1 = Instance.new('Attachment', Spare[I])"),
        ("a rope to another part made and destroyed", "Join(I)", "Hold('RopeConstraint', Large[I], Spare[I]):Destroy()"),
        ("the larger part anchored and let go", "Join(I)", "Large[I].Anchored = true Read(I) Large[I].Anchored = false"),
        ("a part's own holder let go and anchored", "OtherJoin(I)", "Pins[I].Anchored = false Read(I) Pins[I].Anchored = true"),
        ("a part's RootPriority", "Join(I)", "Small[I].RootPriority = 5"),
        ("a part taken out and back", "Join(I)", "Large[I].Parent = nil Read(I) Large[I].Parent = workspace"),
        ("a held part destroyed", "Join(I)", "Small[I]:Destroy()"),
        ("a weld to the next one made and destroyed", "Join(I)", "Weld(Large[I], Small[I % Count + 1]):Destroy()"),
        ("a weld to an anchored part made and destroyed", "Join(I)", "Weld(Pins[I], Small[I]):Destroy()"),
        ("a weld between its held part and an anchored one switched off and on", "Join(I) Welds[I] = Weld(Pins[I], Small[I])", "Welds[I].Enabled = false Read(I) Welds[I].Enabled = true"),
        ("a weld to an anchored part made", "Join(I)", "Weld(Pins[I], Small[I])"),
        ("a weld to an anchored part destroyed", "Join(I) Welds[I] = Weld(Pins[I], Small[I])", "Welds[I]:Destroy()"),
        ("a held part taken out and back", "Join(I)", "Small[I].Parent = nil Read(I) Small[I].Parent = workspace"),
        ("a rig that enters as a model", "Join(I) Pack(I)", "Packs[I].Parent = workspace"),
        ("a rig of three that enters as a model", "Join(I) Weld(Large[I], Spare[I]) Pack(I)", "Packs[I].Parent = workspace"),
        ("a rig that leaves as a model and enters again", "Join(I) Pack(I) Packs[I].Parent = workspace", "Packs[I].Parent = nil Packs[I].Parent = workspace"),
        ("a part welded to the platform, with ropes between its own parts", "Join(I) Inside(I)", "Weld(Platform, Spare[I]) Root() Spare[I]:Destroy() Root()"),
        ("the same, with nothing hung from it", "Inside(I) Holds[I]:Destroy()", "Weld(Platform, Spare[I]) Root() Spare[I]:Destroy() Root()"),
    ] { for loose in [false, true] {
        let taken = [100, 1000].map(|count| {
            let (lua, engine) = held_server();
            crate::world::tests::run(&lua, &engine, &format!(r#"
                local Block, Hold, Count = shared.Block, shared.Hold, {count}
                local Platform = Block(20, 0, not {loose})
                local Small, Large, Spare, Pins, Holds, Welds, Others, Packs = {{}}, {{}}, {{}}, {{}}, {{}}, {{}}, {{}}, {{}}
                local function Weld(A, B) return shared.Join("Weld", A, B) end
                local function Join(I) Welds[I] = Weld(Small[I], Large[I]) return Welds[I] end
                local function OtherJoin(I) Small[I], Large[I] = Others[I], Spare[I] end
                local function Inside(I) local Inner = Block(2, 0) Weld(Platform, Inner) Hold("RopeConstraint", Platform, Inner) end
                local function Root() assert(Platform.AssemblyRootPart == Platform) end
                local function Pack(I)
                    Packs[I] = Instance.new("Model")
                    for _, Made in {{ Small[I], Large[I], Spare[I], Holds[I] }} do Made.Parent = Packs[I] end
                end
                local function Read(I) local _ = Small[I].Position, Large[I].Position, Large[I].AssemblyRootPart end
                for I = 1, Count do
                    Small[I], Large[I], Spare[I], Pins[I] = Block(1, 0), Block(3, 0), Block(2, 0), Block(1, 0, true)
                    Holds[I] = Hold("HingeConstraint", Platform, Small[I])
                    {ready}
                end
                for I = 1, Count do
                    local A, B, C = Block(1, 0), Block(3, 0), Block(2, 0)
                    Hold("HingeConstraint", Block(1, 0, true), A) Weld(A, B)
                    Hold("RopeConstraint", Block(1, 0), C) Weld(C, Block(4, 0))
                end
                for I = 1, Count do if Small[I]:IsDescendantOf(workspace) then Read(I) end end
                shared.Unread = {{}}
                for I = 1, Count do shared.Unread[I] = Weld(Block(2, 0), Block(1, 0)) end
                function shared.Changes()
                    for I = 1, Count do {change} if Small[I].Parent then Read(I) end end
                end
            "#).replace("OtherJoin(I)\n", "Others[I] = Block(1, 0) Hold('HingeConstraint', Pins[I], Others[I]) Weld(Others[I], Spare[I]) OtherJoin(I)\n"));
            assert!(engine.state.borrow().joints.unread.len() >= count, "{case}: {} parts are unread", engine.state.borrow().joints.unread.len());
            let before = steps();
            crate::world::tests::run(&lua, &engine, "shared.Changes()");
            let taken = steps() - before;
            // (a walk for each part, which takes long for many)
            if count == 100 {
                check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
            }
            taken
        });
        eprintln!("steps for 100 and 1,000, {case}, the platform loose {loose}: {taken:?}, {} each", taken[1] / 1000);
        // (the roots kept of a mechanism are sorted out once for as many that left it)
        if taken[1] > taken[0] * 14 {
            grown.push((case, loose, taken));
        }
    } }
    assert!(grown.is_empty(), "more for each, the more there are: {grown:?}");
}

/// An anchored part that enters welded to two loose assemblies, a large one and one that holds another by a rope: the other is held from the
/// anchored one then.
#[test]
fn what_hangs_from_an_assembly_is_held_from_an_anchored_part_that_enters_between_it_and_another() {
    let (lua, engine) = held_server();
    crate::world::tests::run(&lua, &engine, r#"
        local Block, Hold, Join = shared.Block, shared.Hold, shared.Join
        local Small, Other, Held, Large = Block(1, 0), Block(1, 5), Block(2, 30), Block(9, 60)
        Join("Weld", Small, Other)
        Hold("RopeConstraint", Small, Held)
        Join("Weld", Held, Large)
        local Hub = Block(1, 90)
        for Index = 1, 4 do Join("Weld", Hub, Block(1, 90 + Index)) end
        assert(Held.AssemblyRootPart == Large and Small.AssemblyRootPart == Small)
        local Model, Pin = Instance.new("Model"), Block(1, 120, true)
        Pin.Parent = Model
        for _, Part in { Small, Hub } do Join("Weld", Pin, Part).Parent = Pin end
        Model.Parent = workspace
        assert(Small.AssemblyRootPart == Pin and Hub.AssemblyRootPart == Pin)
        assert(Large.AssemblyRootPart == Held, "held from the anchored part")
    "#);
    check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
}

/// An anchored part that was welded to an assembly and holds another one by a rope now is no longer where the first one's mechanism starts.
#[test]
fn an_anchored_part_that_goes_on_to_another_assembly_leaves_the_first_ones_mechanism() {
    let (lua, engine) = held_server();
    crate::world::tests::run(&lua, &engine, r#"
        local Block, Hold, Join = shared.Block, shared.Hold, shared.Join
        local Platform, Held, Large, Pin, Other = Block(20, 0), Block(1, 30), Block(3, 60), Block(1, 90, true), Block(1, 120)
        Hold("HingeConstraint", Platform, Held)
        Join("Weld", Held, Large)
        assert(Large.AssemblyRootPart == Held)
        local Weld = Join("Weld", Pin, Large)
        assert(Large.AssemblyRootPart == Pin and Platform.AssemblyRootPart == Platform)
        Weld:Destroy()
        Hold("RopeConstraint", Pin, Other)
        assert(Large.AssemblyRootPart == Held and Platform.AssemblyRootPart == Platform and Other.AssemblyRootPart == Other)
    "#);
    check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
}

/// An anchored part that held a platform through a weld to one of its rigs may hold others once the weld is gone, before anything reads a
/// mechanism: the platform is its own root again all the same.
#[test]
fn an_anchored_part_that_holds_others_once_its_weld_is_gone_holds_the_first_no_more() {
    let (lua, engine) = held_server();
    for (ropes, moves_on, weld) in [(0, false, "goes"), (1, false, "goes"), (2, false, "goes"), (0, true, "goes"), (1, true, "goes"), (2, true, "goes"), (0, false, "moves on"), (1, false, "moves on")] {
        crate::world::tests::run(&lua, &engine, &format!(r#"
            local Block, Hold, Join, MovesOn = shared.Block, shared.Hold, shared.Join, {moves_on}
            local Platform, Arm, Held, Large, Pin = Block(20, 0), Block(1, 15), Block(1, 30), Block(3, 60), Block(1, 90, true)
            local Others = {{ Block(1, 110), Block(1, 120), Block(1, 130) }}
            Join("Weld", Platform, Arm)
            Hold("HingeConstraint", Arm, Held)
            Join("Weld", Held, Large)
            local Rope = Hold("RopeConstraint", Others[3], Block(0.5, 140))
            local Target = Instance.new("Attachment", Pin)
            local Weld = Join("Weld", Pin, Large)
            -- (with no part left unread, what changes waits until something reads a mechanism)
            for _, Part in workspace:GetDescendants() do
                if Part:IsA("BasePart") then local _, _ = Part.Position, Part.AssemblyRootPart end
            end
            assert(Platform.AssemblyRootPart == Arm)
            if MovesOn then Others[3].RootPriority = 1 end
            -- (to another part that a rope holds, in one write)
            if "{weld}" == "goes" then Weld:Destroy() else Weld.Part1 = Others[3] end
            if MovesOn then Rope.Attachment1 = Target end
            for Index = 1, {ropes} do Hold("RopeConstraint", Pin, Others[Index]) end
            assert(Platform.AssemblyRootPart == Platform and Large.AssemblyRootPart == Held, `{ropes} ropes, one moves on {moves_on}, the weld {weld}: {{Platform.AssemblyRootPart.Size}}`)
        "#));
        check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
    }
}

/// A model enters with a part that a weld and a hinge both join to a larger assembly, and with a welded pair that settles before that weld
/// joins: the weld joins once, and lets the part go again.
#[test]
fn a_model_that_enters_with_a_weld_and_a_hinge_to_one_part_is_joined_once() {
    let (lua, engine) = held_server();
    for anchored in [true, false] {
        for first in [true, false] {
            crate::world::tests::run(&lua, &engine, &format!(r#"
                local Block, Hold, Join = shared.Block, shared.Hold, shared.Join
                local Hub, Arm = Block(3, 0, {anchored}), Block(2, 20)
                Join("Weld", Hub, Arm)
                for Index = 1, 4 do Join("Weld", Hub, Block(1, 30 + Index * 5)) end
                local Model = Instance.new("Model")
                local function Own(Size, X) local Made = Block(Size, X) Made.Parent = Model return Made end
                local Entering = if {first} then Own(4, 80) else nil
                Join("Weld", Own(1, 60), Own(2, 70)).Parent = workspace
                Entering = Entering or Own(4, 80)
                local Weld = Join("Weld", Arm, Entering)
                Hold("HingeConstraint", Entering, Arm).Parent = workspace
                for _, Part in workspace:GetDescendants() do
                    if Part:IsA("BasePart") then local _, _ = Part.Position, Part.AssemblyRootPart end
                end
                Model.Parent = workspace
                shared.Mass = function(Label)
                    local Mass = 0
                    for _, Part in Hub:GetConnectedParts(true) do Mass += Part.Mass end
                    assert({anchored} or math.abs(Hub.AssemblyMass - Mass) < 0.01, `{{Label}}: {{Hub.AssemblyMass}} where the parts have {{Mass}}`)
                end
                shared.Mass("joined")
                shared.Off = function()
                    Weld.Enabled = false
                    assert(Entering.AssemblyRootPart == Entering and #Entering:GetConnectedParts(true) == 1, "still joined")
                    shared.Mass("let go")
                end
            "#));
            check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index, joined");
            crate::world::tests::run(&lua, &engine, "shared.Off()");
            check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index, let go");
        }
    }
}

/// A weld that joins two anchored sides, or parts them, can hang a loose part from the other one. What a constraint holds to that part is found
/// held as if the weld had come or gone before the joint that left it unread.
#[test]
fn a_weld_between_two_anchored_sides_leaves_what_hangs_from_them_held_as_if_it_came_first() {
    let (lua, engine) = held_server();
    crate::world::tests::run(&lua, &engine, r#"
        local Block, Hold, Join = shared.Block, shared.Hold, shared.Join
        local function Found(Goes, Changes, Last)
            local Pin, Other, Arm, Held, Large = Block(2, 0, true), Block(9, 0, true), Block(1, 0), Block(1, 30), Block(3, 60)
            Join("Weld", Pin, Arm)
            Hold("RopeConstraint", Arm, Held)
            Hold("RopeConstraint", Other, Large)
            local Bridge = Join("Weld", Other, Arm)
            Bridge.Enabled = Goes
            local _ = Arm.Position, Held.Position, Large.Position
            if Changes and not Last then Bridge.Enabled = not Goes end
            local _ = Arm.Position
            Join("Weld", Held, Large)
            if Changes and Last then Bridge.Enabled = not Goes end
            return `{Held.Position.X}, {Large.Position.X}, {Large.AssemblyRootPart == Held}`
        end
        for _, Goes in { false, true } do
            local Without, First, Last = Found(Goes, false, false), Found(Goes, true, false), Found(Goes, true, true)
            assert(Without ~= First, `the weld goes {Goes}: {First} with and without`)
            assert(Last == First, `the weld goes {Goes}: {Last}, not {First}`)
        end
    "#);
    check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
}

/// What joins a mechanism of many assemblies or leaves it, but for its best part, is found held where the constraints hold it without a
/// walk of the others: held parts welded to one loose part, one by one, and, around a loose hub, a rig made and destroyed, a part's hinge
/// and weld switched and two rigs welded and apart again.
#[test]
fn what_joins_or_leaves_a_mechanism_takes_the_same_however_many_it_holds() {
    for (change, turns, joined) in [
        ("local Made = Block(1, 0) Hold(Pin, Made) Join(Hub, Made, 3) shared.Is(Made, Parts[1])", 1, true),
        ("Welds[Turn + 1].Enabled = false shared.Is(Parts[Turn + 1], Parts[Turn + 1]) Welds[Turn + 1].Enabled = true shared.Is(Hub, Parts[1])", 20, true),
        ("local A, B = Block(1, 0), Block(3, 0) Hold(Hub, A) Join(A, B, 3) shared.Is(B, A) A:Destroy() shared.Is(B, B) B:Destroy()", 20, false),
        ("local Weld = Join(Large[Turn], Parts[Turn + 50], 3) shared.Is(Large[Turn], Parts[Turn]) Weld:Destroy() shared.Is(Large[Turn + 50], Parts[Turn + 50])", 20, false),
        ("Holds[Turn].Enabled = false shared.Is(Parts[Turn], Large[Turn]) Holds[Turn].Enabled = true shared.Is(Large[Turn], Parts[Turn])", 20, false),
    ] {
        let taken = [250, 500, 1000].map(|count| {
            let (lua, engine) = held_server();
            crate::world::tests::run(&lua, &engine, &format!(r#"
                local Block, Hub, Pin, Parts, Large, Holds, Welds = shared.Block, shared.Block(9, 0), shared.Block(1, 0, true), {{}}, {{}}, {{}}, {{}}
                local function Hold(A, B) return shared.Hold("HingeConstraint", A, B) end
                local function Join(A, B, Y)
                    local Made = Instance.new("Weld")
                    Made.C0, Made.Part0, Made.Part1, Made.Parent = CFrame.new(0, Y, 0), A, B, A
                    return Made
                end
                function shared.Is(Part, Root) assert(Part.AssemblyRootPart == Root, `{{Part.AssemblyRootPart.Size.X}}, not {{Root.Size.X}}`) end
                for Index = 1, {count} do
                    Parts[Index] = Block(1, 0)
                    Holds[Index] = Hold(if {joined} then Pin else Hub, Parts[Index])
                    Large[Index] = if {joined} then Hub else Block(3, 0)
                    Welds[Index] = Join(Large[Index], Parts[Index], 3)
                end
                shared.Is(Large[1], Parts[1])
                function shared.Change() for Turn = 1, {turns} do {change} end end
            "#));
            crate::world::tests::run(&lua, &engine, "shared.Change()");
            let before = steps();
            crate::world::tests::run(&lua, &engine, "shared.Change()");
            let taken = steps() - before;
            check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
            taken
        });
        eprintln!("steps among 250, 500 and 1,000, {change}: {taken:?}");
        assert!(taken[2] <= taken[0] + taken[0] / 4, "{change}: {taken:?} steps");
    }
}

/// A platform with twenty hinges, a rig on each, has a property written over and over that decides which part is its mechanism's best: what is
/// read of it takes the same however many other rigs hang on hinges, in one chain or each from a part of its own.
#[test]
fn a_write_at_a_part_with_many_hinges_leaves_other_mechanisms_known() {
    for unrelated in ["a chain", "each its own"] {
        for write in ["Size = Vector3.one * (8 + Turn % 2)", "RootPriority = Turn % 2", "Massless = Turn % 2 == 0", "Anchored = Turn % 2 == 0"] {
            let taken = [100, 1000].map(|count| {
                let (lua, engine) = held_server();
                crate::world::tests::run(&lua, &engine, &format!(r#"
                    local Platform, All, Others = shared.Block(8, 0), {{}}, {{}}
                    local function Rig(From)
                        local Held, Large = shared.Block(1, 0), shared.Block(3, 0)
                        shared.Hold("HingeConstraint", From, Held)
                        shared.Join("Weld", Held, Large)
                        return Large
                    end
                    for Index = 1, 20 do All[Index] = Rig(Platform) end
                    local Last = shared.Block(1, 0, true)
                    for Index = 1, {count} do
                        local Large = Rig(Last)
                        Last = if "{unrelated}" == "a chain" then Large else shared.Block(1, 0, true)
                        Others[Index] = Large
                    end
                    function shared.Change(Turns)
                        for Turn = 1, Turns do
                            Platform.{write}
                            for _, Large in All do local _ = Large.AssemblyRootPart end
                            for _, Large in Others do assert(Large.AssemblyRootPart ~= Large) end
                        end
                    end
                    for _, Large in Others do assert(Large.AssemblyRootPart ~= Large) end
                    shared.Change(4)
                "#));
                let before = steps();
                crate::world::tests::run(&lua, &engine, "shared.Change(40)");
                let taken = steps() - before;
                check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
                taken
            });
            eprintln!("steps of 40 writes among 100 and 1,000, {unrelated}, {write}: {taken:?}");
            assert!(taken[1] <= taken[0] + taken[0] / 10, "{unrelated}, {write}: {taken:?} steps");
        }
    }
}

/// Ropes from one part to each of many rigs that hang from hinges too are switched off one by one, and on again, with nothing read in between:
/// each takes the same however many there are.
#[test]
fn constraints_of_one_part_change_in_steps_that_grow_with_their_number() {
    let taken = [500, 1000, 2000].map(|count: usize| {
        let (lua, engine) = held_server();
        crate::world::tests::run(&lua, &engine, &format!(r#"
            local Pin, Hub = shared.Block(1, 0, true), shared.Block(9, 0)
            shared.Ropes, shared.Parts = {{}}, {{}}
            for Index = 1, {count} do
                local Part = shared.Block(1, 0)
                shared.Hold("HingeConstraint", Pin, Part)
                shared.Ropes[Index], shared.Parts[Index] = shared.Hold("RopeConstraint", Hub, Part), Part
            end
            assert(shared.Parts[1].AssemblyRootPart == shared.Parts[1])
        "#));
        let before = steps();
        crate::world::tests::run(&lua, &engine, "for _, On in { false, true } do for _, Rope in shared.Ropes do Rope.Enabled = On end end assert(shared.Parts[1].AssemblyRootPart == shared.Parts[1])");
        let taken = steps() - before;
        check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
        taken
    });
    eprintln!("steps to switch 500, 1,000 and 2,000 ropes of a hub: {taken:?}");
    assert!(taken[1] <= taken[0] * 21 / 10 && taken[2] <= taken[1] * 21 / 10, "500, 1,000 and 2,000 ropes: {taken:?} steps");
}

/// A chain of hinged assemblies made from its anchored end outward takes the same for each, however long it is by then; each is held at
/// its near part. So does one that nothing anchored holds, whose newest part is its best ranked one each time, and one made from there
/// to its anchored end.
#[test]
fn a_held_chain_is_made_in_steps_that_grow_with_its_length() {
    for joint in ["Weld", "Motor6D"] {
        for hinge_first in [true, false] {
            let made = |count: usize| {
                let (lua, engine) = held_server();
                crate::world::tests::run(&lua, &engine, "shared.Last = shared.Block(1, 0, true)");
                let before = steps();
                crate::world::tests::run(&lua, &engine, &format!(r#"
                    local Last = shared.Last
                    for Index = 1, {count} do
                        local Held, Large = shared.Block(1, Index * 8), shared.Block(3, Index * 8 + 2)
                        if {hinge_first} then shared.Hold("HingeConstraint", Last, Held) end
                        shared.Join("{joint}", Held, Large)
                        if not {hinge_first} then shared.Hold("HingeConstraint", Last, Held) end
                        Last = Large
                        if Index % 50 == 0 then
                            assert(Large.AssemblyRootPart == Held)
                            shared.Is(Held, Index * 8, 50, Index) shared.Is(Large, Index * 8, 57, Index)
                        end
                    end
                "#));
                let taken = steps() - before;
                check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
                taken
            };
            let taken = [250, 500, 1000].map(made);
            eprintln!("steps to make a held chain of 250, 500 and 1,000 ({joint}, its hinge first: {hinge_first}): {taken:?}");
            assert!(taken[1] <= taken[0] * 21 / 10 && taken[2] <= taken[1] * 21 / 10, "250, 500 and 1,000 assemblies: {taken:?} steps");
            for inward in [false, true] {
                let made = |count: usize| {
                    let (lua, engine) = held_server();
                    let before = steps();
                    crate::world::tests::run(&lua, &engine, &format!(r#"
                        local All, Last = {{}}, shared.Block(1, 0)
                        for Index = 1, {count} do
                            local Held, Large = shared.Block(1, Index * 8), shared.Block(3, Index * 8 + 2)
                            local From, To = if {inward} then Large else Last, if {inward} then Last else Held
                            if {hinge_first} then shared.Hold("HingeConstraint", From, To) end
                            shared.Join("{joint}", Held, Large)
                            if not {hinge_first} then shared.Hold("HingeConstraint", From, To) end
                            Last = if {inward} then Held else Large
                            All[Index] = {{ Held, Large }}
                            if Index % 50 == 0 then
                                assert(Large.AssemblyRootPart == Large, `{{Index}}: the best ranked part`)
                            end
                        end
                        if {inward} then shared.Hold("HingeConstraint", shared.Block(1, 0, true), Last) end
                        for Index, Pair in All do
                            local Held, Large = table.unpack(Pair)
                            assert(Large.AssemblyRootPart == (if {inward} then Held else Large), `{{Index}}: the part it is held at`)
                            assert((Large.Position - Held.Position):FuzzyEq(Vector3.new(0, 7, 0), 1e-3), `{{Index}}: {{Held.Position}}, {{Large.Position}}`)
                        end
                    "#));
                    let taken = steps() - before;
                    check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
                    taken
                };
                let taken = [250, 500, 1000].map(made);
                eprintln!("steps to make a loose chain of 250, 500 and 1,000 ({joint}, its hinge first: {hinge_first}, inward: {inward}): {taken:?}");
                assert!(taken[1] <= taken[0] * 21 / 10 && taken[2] <= taken[1] * 21 / 10, "250, 500 and 1,000 loose assemblies, inward: {inward}: {taken:?} steps");
            }
        }
    }
}

/// An assembly that no constraint holds, beside one that a hinge does: with its smaller part anchored, what was known of its root is gone.
#[test]
fn an_assembly_forgets_its_root_when_another_part_is_anchored() {
    let (lua, engine) = held_server();
    crate::world::tests::run(&lua, &engine, r#"
        shared.Three()
        shared.A, shared.B = shared.Block(4, 50), shared.Block(2, 60)
        shared.Join("Weld", shared.A, shared.B)
    "#);
    for (anchored, root) in [("false", "A"), ("true", "B"), ("false", "A")] {
        crate::world::tests::run(&lua, &engine, &format!("shared.B.Anchored = {anchored} assert(shared.A.AssemblyRootPart == shared.{root})"));
        check_index(&mut engine.state.borrow_mut(), &engine.reflection).unwrap_or_else(|error| panic!("anchored {anchored}: {error}"));
    }
}

/// What is made, looked at and destroyed beside a hinge that stays leaves nothing behind in what is kept of mechanisms.
#[test]
fn what_dies_beside_a_hinge_leaves_nothing_kept() {
    for (what, make) in [
        ("two welded parts", "local A, B = Block(1, 50), Block(2, 60) Join('Weld', A, B) Look(A) A:Destroy() B:Destroy()"),
        ("two parts that a hinge and a weld join", "local A, B = Block(1, 50), Block(2, 60) Join('Weld', A, B) Hold('HingeConstraint', A, B) Look(A) A:Destroy() B:Destroy()"),
        ("a Motor at an angle", "local A, B = Block(1, 50), Block(2, 60) Join('Motor', A, B).CurrentAngle = 0.5 Look(A) B:Destroy() A:Destroy()"),
        ("a part welded to the held one", "local A = Block(1, 50) Join('Weld', shared.Held, A) Look(A) A:Destroy()"),
        ("a larger part welded to the held one", "local A = Block(9, 50) Join('Weld', shared.Held, A) A:Destroy()"),
        ("a loose rig on a hinge", "local A, B = Block(1, 50), Block(2, 60) Join('Weld', A, B) local C = Block(1, 70) Hold('HingeConstraint', B, C) Look(C) A:Destroy() C:Destroy() B:Destroy()"),
        ("a rig on a loose platform", "local A, B = Block(1, 50), Block(2, 60) Hold('HingeConstraint', shared.Platform, A) Join('Weld', A, B) Look(A) A:Destroy() B:Destroy()"),
        ("a rope made and destroyed, with nothing read", "local A = Block(1, 50) Hold('RopeConstraint', shared.Held, A):Destroy() A:Destroy()"),
        ("a rope switched off and on, with nothing read", "shared.Rope.Enabled = false shared.Rope.Enabled = true"),
        ("a rig on a loose platform, with nothing read", "local A, B = Block(1, 50), Block(2, 60) Hold('HingeConstraint', shared.Platform, A) Join('Weld', A, B) A:Destroy() B:Destroy()"),
    ] {
        let (lua, engine) = held_server();
        crate::world::tests::run(&lua, &engine, &format!(r#"
            local Block, Join, Hold = shared.Block, shared.Join, shared.Hold
            local function Look(Part) local _, _ = Part.AssemblyRootPart, Part.Position end
            shared.Held, shared.Platform = shared.Three(), Block(20, 90)
            Hold('HingeConstraint', shared.Platform, Block(1, 80))
            shared.Rope = Hold('RopeConstraint', Block(1, 110), Block(2, 120))
            Look(shared.Held) Look(shared.Platform)
            function shared.Round() {make} end
        "#));
        let kept = |rounds: usize| {
            crate::world::tests::run(&lua, &engine, &format!("for _ = 1, {rounds} do shared.Round() end"));
            // (before anything read a mechanism again)
            let leaves = engine.state.borrow().joints.leaves.len();
            assert!(leaves < 20, "{what}: {leaves} assemblies to look at after {rounds} rounds");
            crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
            lua.gc_collect().unwrap();
            crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
            let state = engine.state.borrow();
            let joints = &state.joints;
            [
                ("bests", joints.bests.len()),
                ("best_places", joints.best_places.len()),
                ("roots", joints.bests.iter().map(|kept| kept.roots.len()).sum()),
                ("leaves", joints.leaves.len()),
                ("marks", joints.way_marks.len()),
                ("lone", joints.lone.len()),
                ("angled", joints.angled.borrow().len()),
                ("reheld", joints.reheld.len()),
                ("holding", joints.holding.len()),
                ("pair_constraints", joints.pair_constraints.len()),
                ("components", joints.components.len()),
            ]
        };
        let (few, many) = (kept(10), kept(10_000));
        // (the roots of a mechanism's assemblies, and up to three times as many that left it before they are sorted out)
        assert!(many.iter().all(|&(what, count)| count < if what == "roots" { 100 } else { 10 }), "{what}: {many:?} after 10,000 rounds, {few:?} after 10");
    }
}

/// A hub's leaves, each with an AlignPosition to an anchored part, come off one by one, and each costs as much however many there are.
#[test]
fn leaves_with_constraints_that_hold_nothing_come_off_in_steps_that_grow_with_their_number() {
    let taken = [500, 1000, 2000].map(|leaves: usize| {
        let (lua, engine) = held_server();
        crate::world::tests::run(&lua, &engine, &format!(r#"
            local Pin, Hub = shared.Block(1, 0, true), shared.Block(9, 0)
            shared.Hold("HingeConstraint", Pin, Hub)
            shared.Welds = {{}}
            for Index = 1, {leaves} do
                local Leaf = shared.Block(1, Index)
                shared.Hold("AlignPosition", Pin, Leaf)
                shared.Welds[Index] = shared.Join("Weld", Hub, Leaf)
            end
            assert(Hub.AssemblyRootPart == Hub)
        "#));
        let before = steps();
        crate::world::tests::run(&lua, &engine, "for _, Weld in shared.Welds do Weld.Enabled = false end");
        let taken = steps() - before;
        check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
        taken
    });
    eprintln!("steps to take 500, 1,000 and 2,000 leaves off a hub: {taken:?}");
    assert!(taken[1] <= taken[0] * 21 / 10 && taken[2] <= taken[1] * 21 / 10, "500, 1,000 and 2,000 leaves: {taken:?} steps");
}

/// What a constraint that holds nothing together does, and what is done to parts that none holds, leaves every mechanism known.
#[test]
fn a_constraint_that_holds_nothing_leaves_what_is_known_of_mechanisms() {
    let (lua, engine) = held_server();
    crate::world::tests::run(&lua, &engine, r#"
        local Pin, Hub = shared.Block(1, 0, true), shared.Block(2, 0)
        shared.Pin = Pin
        shared.Hold("HingeConstraint", Pin, Hub)
        shared.Join("Weld", Hub, shared.Block(4, 10))
        shared.Root = Hub.AssemblyRootPart
        assert(shared.Root == Hub)
        shared.Other = shared.Block(1, 90)
        shared.Join("Weld", shared.Other, shared.Block(1, 95))
    "#);
    let changes = || engine.state.borrow().joints.outdated;
    let before = changes();
    crate::world::tests::run(&lua, &engine, r#"
        local Made = shared.Hold("AlignPosition", shared.Pin, shared.Other)
        Made.Enabled = false
        Made.Enabled = true
        shared.Other.Name = "Renamed"
        shared.Other.Size = Vector3.one * 2
        Made:Destroy()
    "#);
    assert_eq!(changes(), before, "what is in no mechanism changes none");
    crate::world::tests::run(&lua, &engine, "shared.Root.Size = Vector3.one * 3");
    assert_ne!(changes(), before, "what is in one does");
    check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
}

/// A model of a hub and its leaves that enters the world with a constraint elsewhere takes a few steps for each leaf, as without one, and
/// a hub that a constraint holds does too.
#[test]
fn a_star_that_enters_at_once_takes_steps_that_grow_with_its_leaves() {
    let enter = |leaves: usize, hold: &str| {
        let (lua, engine) = held_server();
        crate::world::tests::run(&lua, &engine, &format!(r#"
            local Pin = shared.Block(1, 0, true)
            shared.Hold("HingeConstraint", Pin, shared.Block(1, 5)).Enabled = "{hold}" ~= "none"
            local Hub, Model = shared.Block(2, 0), Instance.new("Model")
            Hub.Parent = Model
            for Index = 1, {leaves} do
                local Leaf = shared.Block(1, Index)
                Leaf.Parent = Model
                shared.Join("Weld", Hub, Leaf).Parent = Leaf
            end
            shared.Hold("HingeConstraint", Pin, Hub).Enabled = "{hold}" == "own"
            shared.Model = Model
        "#));
        let before = steps();
        crate::world::tests::run(&lua, &engine, "shared.Model.Parent = workspace");
        let taken = steps() - before;
        check_index(&mut engine.state.borrow_mut(), &engine.reflection).expect("the joint index");
        taken
    };
    for leaves in [500, 2000] {
        let none = enter(leaves, "none");
        for hold in ["elsewhere", "own"] {
            let taken = enter(leaves, hold);
            assert!(taken <= none + 4 * leaves as u64 + 100, "{leaves} leaves enter with a hinge ({hold}): {taken} steps, {none} with none");
        }
    }
}
