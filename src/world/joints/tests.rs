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
    let vm = mlua::Lua::new();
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
/// each; the hub's CFrame write then still carries the welded part. Each count was raised and lowered by hand around the work, so
/// the panic left it raised (quiet: every later CFrame and joint write ignored, Parent writes linking nothing).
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
