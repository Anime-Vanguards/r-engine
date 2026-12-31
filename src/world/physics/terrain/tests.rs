#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInAnim as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;
use crate::{Options, RunContext, lua, world::tests::run};

fn check(case: &str) {
    check_on(&[RunContext::Server, RunContext::Client], case);
}

fn check_on(sides: &[RunContext], case: &str) {
    for &run_context in sides {
        let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context, local_player: false, ..Options::default() }).unwrap();
        let vm = crate::luau::Lua::new().expect("VM");
        lua::start(&vm, &engine).unwrap();
        run(&vm, &engine, &format!(r#"
                local terrain, V, M = workspace.Terrain, Vector3.new, Enum.Material
                local post = game:GetService("RunService").PostSimulation
                local function frames(n) for _ = 1, n do post:Wait() end end
                local function part(name, position, size, velocity)
                    local p = Instance.new("Part")
                    p.Name, p.Size, p.CFrame, p.Parent = name, size or V(2, 2, 2), CFrame.new(position), workspace
                    p.AssemblyLinearVelocity = velocity or Vector3.zero
                    return p
                end
                local function near(value, want, within, what)
                    assert(math.abs(value - want) < within, what .. ": " .. value .. ", not " .. want)
                end
                -- its top cells are full, so the ground is 2 studs above them: at 2
                local function ground(material) terrain:FillBlock(CFrame.new(0, -4, 0), V(160, 8, 160), material or M.Grass) end
                {case}
            "#));
    }
}

/// Studio 0.751: over ground at 10 a block comes to rest at 10.991 and a ball at 10.986, Touched names the Terrain, and Water holds nothing
#[test]
fn parts_rest_on_the_ground_and_not_on_water() {
    check(r#"
            ground()
            terrain:FillBlock(CFrame.new(200, -4, 0), V(40, 8, 40), M.Water)
            local block, ball, sunk = part("Block", V(0.5, 6, 0.5)), part("Ball", V(10.5, 6, 0.5)), part("Sunk", V(200, 6, 0))
            ball.Shape = Enum.PartType.Ball
            local touched = {}
            block.Touched:Connect(function(other) table.insert(touched, other) end)
            frames(180)
            near(block.Position.Y, 3, 0.02, "the block")
            near(ball.Position.Y, 3, 0.02, "the ball")
            assert(sunk.Position.Y < -20, "Water held a part at " .. sunk.Position.Y)
            assert(touched[1] == terrain, "Touched: " .. tostring(touched[1]))
        "#);
}

#[test]
fn digging_the_ground_away_drops_what_slept_on_it_and_filling_it_holds_what_falls() {
    check(r#"
            ground()
            local block = part("Block", V(0.5, 4, 0.5))
            frames(180)
            assert(workspace:GetNumAwakeParts() == 0, "the block is awake")
            terrain:FillBlock(CFrame.new(0, -4, 0), V(24, 24, 24), M.Air)
            frames(20)
            assert(block.Position.Y < 1, "the block hangs at " .. block.Position.Y)
            terrain:FillBlock(CFrame.new(0, -44, 0), V(24, 8, 24), M.Grass)
            frames(180)
            near(block.Position.Y, -37, 0.02, "the block on the ground below")
        "#);
}

/// The same slab slides 26 studs over a Part
#[test]
fn what_slides_over_level_ground_catches_on_no_seam() {
    check(r#"
            ground()
            local slab = part("Slab", V(-60.3, 2.6, 20.7), V(6, 1, 6), V(60, 0, 3))
            local ice = part("Ice", V(-60.3, 3, -20.7), V(2, 2, 2), V(40, 0, 3))
            ice.CustomPhysicalProperties = PhysicalProperties.new(0.7, 0, 0, 100, 1)
            for _ = 1, 120 do
                frames(1)
                assert(ice.Position.Y < 3.01, "the ice hopped to " .. ice.Position.Y)
            end
            near(slab.Position.X, -34.4, 1.5, "the slab stopped")
            assert(ice.AssemblyLinearVelocity.X > 38, "the ice slowed to " .. ice.AssemblyLinearVelocity.X)
        "#);
}

#[test]
fn nothing_fast_sinks_into_the_ground() {
    check(r#"
            ground()
            local fast = {}
            for i = 0, 15 do fast[i + 1] = part("Fast" .. i, V(-30 + 4 * i, 60, 48 + i % 5), V(1, 1, 1), V(0, -100 - 25 * i, 0)) end
            frames(180)
            for _, p in fast do near(p.Position.Y, 2.5, 0.06, p.Name) end
        "#);
}

#[test]
fn the_ground_of_the_terrain_is_no_body_of_its_own() {
    let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    lua::start(&vm, &engine).unwrap();
    run(&vm, &engine, r#"
            workspace.Terrain:FillBlock(CFrame.new(0, -4, 0), Vector3.new(160, 8, 160), Enum.Material.Grass)
            local p = Instance.new("Part")
            p.Size, p.CFrame, p.Parent = Vector3.one * 2, CFrame.new(0, 60, 0), workspace
            local weld = Instance.new("WeldConstraint")
            weld.Part0, weld.Part1, weld.Parent = workspace.Terrain, p, p
            local loose = p:Clone()
            loose:ClearAllChildren()
            loose.CFrame, loose.Parent = CFrame.new(20, 10, 0), workspace
            for _ = 1, 60 do game:GetService("RunService").PostSimulation:Wait() end
            assert((p.Position - Vector3.new(0, 60, 0)).Magnitude < 0.001, "the welded part moved to " .. tostring(p.Position))
            assert(loose.Position.Y > 2.9, "the loose one is at " .. loose.Position.Y)
        "#);
    let terrain = engine.state.borrow_mut().dom.instances_of_class(engine.reflection.class_id("Terrain").unwrap());
    assert!(engine.state.borrow().physics.as_ref().unwrap().bodies.find(terrain[0]).is_none());
}

/// A slot's material is also its cells' shape: Grass lies 2 studs over a full cell, Brick on it
#[test]
fn a_material_slot_changes_the_ground_that_was_built() {
    check(r#"
            ground()
            terrain:FillBlock(CFrame.new(400, -4, 0), V(24, 8, 24), M.Sand)
            local block, other = part("Block", V(0.5, 4, 0.5)), part("Other", V(400.5, 4, 0.5))
            frames(180)
            near(block.Position.Y, 3, 0.02, "on Grass")
            assert(workspace:GetNumAwakeParts() == 0, "awake")
            terrain:SetMaterialSlot(2, M.Brick, "", Color3.new())
            frames(1)
            assert(workspace:GetNumAwakeParts() == 1, "the block on Grass wakes, the one on Sand sleeps on")
            frames(180)
            near(block.Position.Y, 1, 0.02, "on Brick")
            block:PivotTo(CFrame.new(0.5, 6, 0.5))
            terrain:ResetMaterialSlot(2)
            frames(180)
            near(block.Position.Y, 3, 0.02, "on Grass again")
            near(other.Position.Y, 3, 0.02, "on Sand")
        "#);
}

#[test]
fn ground_far_behind_what_moves_is_given_up_and_kept_under_what_sleeps() {
    let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    lua::start(&vm, &engine).unwrap();
    run(&vm, &engine, r#"
            local V, M, terrain = Vector3.new, Enum.Material, workspace.Terrain
            shared.frames = function(n) for _ = 1, n do game:GetService("RunService").PostSimulation:Wait() end end
            terrain:FillBlock(CFrame.new(2000, -4, 0), V(4160, 8, 48), M.Grass)
            for x = 40, 4000, 24 do terrain:FillBall(V(x, 0, x % 32 - 16), 8, M.Rock) end
            local sleeper = Instance.new("Part")
            sleeper.Size, sleeper.Position, sleeper.Parent = V(2, 2, 2), V(0.5, 4, 0.5), workspace
            shared.sleeper, shared.walker = sleeper, sleeper:Clone()
            shared.walker.Position, shared.walker.Parent = V(12, 12, 0), workspace
            shared.frames(180)
            shared.at = sleeper.Position
            shared.walk = function(from, to, step)
                for x = from, to, step do
                    shared.walker.CFrame, shared.walker.AssemblyLinearVelocity = CFrame.new(x, 12, 0), Vector3.zero
                    shared.frames(1)
                    assert(sleeper.Position == shared.at and workspace:GetNumAwakeParts() <= 1, "the sleeper woke")
                end
            end
            shared.walk(20, 3980, 20)
            shared.frames(120)
            assert(shared.walker.Position.Y > 2.9, "the walker at the end: " .. shared.walker.Position.Y)
        "#);
    let ground = || {
        let state = engine.state.borrow();
        let scene = state.physics.as_ref().unwrap();
        assert_eq!(scene.terrain.built.values().map(|built| built.bodies.len()).sum::<usize>(), scene.bodies.meta.iter().filter(|m| m.valid && m.anchored).count());
        (scene.terrain.built.len(), scene.terrain.built.contains_key(&IVec3::new(0, -1, 0)), state.terrain.held().len(), scene.bodies.shapes.len())
    };
    let (built, kept, all, shapes) = ground();
    assert!(all > 240 && built < 40 && kept, "{built} of {all} chunks, the sleeper's {kept}");
    run(&vm, &engine, r#"
            shared.walk(3980, 20, -20)
            shared.frames(120)
            assert(shared.walker.Position.Y > 2.9, "the walker is back at " .. shared.walker.Position.Y)
            workspace.Terrain:FillBlock(CFrame.new(0, -4, 0), Vector3.new(16, 24, 16), Enum.Material.Air)
            shared.frames(20)
            assert(shared.sleeper.Position.Y < 1, "the sleeper hangs")
        "#);
    let back = ground();
    assert!(back.0 < 40 && back.3 < shapes * 2, "{} chunks, {} pieces after {shapes}", back.0, back.3);
}

/// Boxes of 25 chunks a side around a core of 16: one in another, then each shifted from the last so that none holds another.
#[test]
fn bodies_over_the_same_ground_ask_for_each_chunk_once() {
    let mut voxels = Voxels::default();
    for at in 0..4096 { voxels.set(IVec3::new(at / 256, at / 16 % 16, at % 16) * CHUNK, crate::world::terrain::Cell { material: GRASS as u8, occupancy: 255 }); }
    let chunk = CELL * CHUNK as f32;
    let nested = |i: i32| (Vec3::ZERO, Vec3::splat(24.0 - (i % 9) as f32) * chunk);
    let shifted = |i: i32| { let lo = IVec3::new(i % 10, i / 10 % 10, i / 100).as_vec3() * chunk - 9.0 * chunk; (lo, lo + 25.0 * chunk) };
    for boxes in [&nested as &dyn Fn(i32) -> (Vec3, Vec3), &shifted] {
        let mut ranges = Ranges::default();
        for i in 0..1000 { let (lo, hi) = boxes(i); ranges.add(lo + REACH, hi - REACH - 1.0); }
        let mut asked = FxHashMap::default();
        ranges.take(&voxels, |at, units| { assert_eq!(units, u64::MAX); *asked.entry(at).or_insert(0) += 1; });
        assert!(asked.len() == 4096 && asked.values().all(|&times| times == 1), "{} chunks, {} visits", asked.len(), asked.values().sum::<i32>());
        assert!(ranges.boxes.is_empty() && ranges.rows.is_empty() && ranges.seen.is_empty());
    }
}

/// The units that come out are those the boxes hold in chunks with a cell, for boxes smaller than a chunk and larger than all of them
#[test]
fn ranges_name_the_units_that_boxes_hold() {
    let mut voxels = Voxels::default();
    let mut next = 7_u32;
    let mut random = |below: i32| { next = next.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (next >> 12) as i32 % below };
    for _ in 0..40 { voxels.set(IVec3::new(random(6) - 3, random(4) - 2, random(6) - 3) * CHUNK, crate::world::terrain::Cell { material: GRASS as u8, occupancy: 255 }); }
    for round in 0..60 {
        let mut ranges = Ranges::default();
        let mut boxes = Vec::new();
        for _ in 0..=random(12) {
            let at = |random: &mut dyn FnMut(i32) -> i32| IVec3::new(random(30) - 15, random(20) - 10, random(30) - 15);
            let (a, b) = (at(&mut random), at(&mut random));
            boxes.push((a.min(b), a.max(b)));
        }
        if round % 3 == 0 { boxes.push((IVec3::splat(-1_000_000), IVec3::new(random(9), 1_000_000, 1_000_000))); }
        ranges.boxes.clone_from(&boxes);
        let mut found: FxHashMap<IVec3, u64> = FxHashMap::default();
        ranges.take(&voxels, |at, units| *found.entry(at).or_default() |= units);
        let mut wanted: FxHashMap<IVec3, u64> = FxHashMap::default();
        for chunk in voxels.held() { for i in 0..64 {
            let local = IVec3::new(i / 16, i / 4 % 4, i % 4);
            let at = chunk * UNITS + local;
            if boxes.iter().any(|(lo, hi)| at.cmpge(*lo).all() && at.cmple(*hi).all()) { *wanted.entry(chunk).or_default() |= 1 << unit(local); }
        } }
        assert_eq!(found, wanted, "round {round}");
    }
}

/// A 4-stud cube that falls 24 studs a frame from a speed it was just given, over ground of 10 studs: it meets it in that frame
#[test]
fn a_speed_just_written_finds_the_ground() {
    check(r#"
            ground()
            local thrown, pushed = part("Thrown", V(2, 20, 2), V(4, 4, 4), V(0, -1440, 0)), part("Pushed", V(22, 20, 2), V(4, 4, 4))
            pushed:ApplyImpulse(V(0, -1440 * pushed.AssemblyMass, 0))
            local late = part("Late", V(42, 20, 2), V(4, 4, 4))
            late.Anchored = true
            local function bounces(p)
                assert(p.AssemblyLinearVelocity.Y > 0, `{p.Name} goes on at {p.AssemblyLinearVelocity.Y}`)
            end
            frames(1)
            bounces(thrown)
            bounces(pushed)
            frames(100)
            thrown:Destroy()
            pushed:Destroy()
            late.Anchored = false
            late.AssemblyLinearVelocity = V(0, -1440, 0)
            frames(1)
            bounces(late)
        "#);
}

fn pieces(engine: &Engine) -> usize {
    let state = engine.state.borrow();
    let scene = state.physics.as_ref().unwrap();
    scene.terrain.built.values().flat_map(|built| &built.bodies).map(|&(_, id)| scene.bodies.meta[id].shapes.len()).sum()
}

/// Sheets a cell thick have no cells behind them: a wide part over a stack of them builds the top one alone
#[test]
fn ground_deep_under_what_moves_is_not_built() {
    let built = [1, 2, 12].map(|sheets| {
        let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }).unwrap();
        let vm = crate::luau::Lua::new().expect("VM");
        lua::start(&vm, &engine).unwrap();
        run(&vm, &engine, &format!(r#"
                for i = 0, {sheets} - 1 do workspace.Terrain:FillBlock(CFrame.new(0, 18 - 16 * i, 0), Vector3.new(256, 4, 256), Enum.Material.Brick) end
                local wide = Instance.new("Part")
                wide.Size, wide.CFrame, wide.Parent = Vector3.new(512, 1, 512), CFrame.new(0, 20.6, 0), workspace
                for _ = 1, 60 do game:GetService("RunService").PostSimulation:Wait() end
                assert(math.abs(wide.Position.Y - 20.5) < 0.05, wide.Position.Y)
            "#));
        pieces(&engine)
    });
    assert!(built[0] == built[1] && built[1] == built[2] && built[0] <= 16 * 16 * 6, "{built:?} pieces");
}

#[test]
fn a_fill_wakes_what_sleeps_where_it_lands_though_no_ground_was_built() {
    check(r#"
            local under, far = part("Under", V(2, -1, 2), V(12, 2, 12)), part("FarUnder", V(202, -1, 2), V(12, 2, 12))
            under.Anchored, far.Anchored = true, true
            local block, other = part("Block", V(2, 2, 2), V(4, 4, 4)), part("Other", V(202, 2, 2), V(4, 4, 4))
            frames(180)
            assert(workspace:GetNumAwakeParts() == 0, "awake")
            local at = other.Position
            terrain:FillBlock(CFrame.new(10, 2, 2), V(4, 4, 4), M.Brick)
            frames(1)
            assert(workspace:GetNumAwakeParts() == 0, "a cell beside the block wakes it")
            terrain:FillBlock(CFrame.new(2, 2, 2), V(4, 4, 4), M.Brick)
            frames(1)
            assert(workspace:GetNumAwakeParts() == 1, "awake after the fill: " .. workspace:GetNumAwakeParts())
            frames(60)
            assert((block.Position - V(2, 2, 2)).Magnitude > 0.5, "the block stays in the ground")
            assert(other.Position == at, "the other one moved")
        "#);
}

/// The frame a block falls asleep in is the first that an edit finds it so
#[test]
fn an_edit_wakes_what_has_just_fallen_asleep() {
    for (floor, edit, moved) in [
        ("ground()", "terrain:Clear()", "block.Position.Y < at.Y - 1"),
        ("part('Floor', V(2, -1, 2), V(12, 2, 12)).Anchored = true", "terrain:FillBlock(CFrame.new(2, 2, 2), V(4, 4, 4), M.Brick)", "(block.Position - at).Magnitude > 0.3"),
    ] {
        check(&format!(r#"
                {floor}
                local block = part("Block", V(2, 6, 2))
                frames(2)
                assert(workspace:GetNumAwakeParts() == 1, "asleep at once")
                repeat frames(1) until workspace:GetNumAwakeParts() == 0
                local at = block.Position
                {edit}
                frames(40)
                assert({moved}, "the block stays at " .. tostring(block.Position))
            "#));
    }
}

#[test]
fn digging_under_one_part_ends_no_touch_of_another() {
    check(r#"
            local log, blocks = {}, {}
            for i, x in {0, 400} do
                terrain:FillBlock(CFrame.new(x, -4, 0), V(24, 8, 24), M.Grass)
                blocks[i] = part("Block" .. i, V(x, 4, 0))
                blocks[i].TouchEnded:Connect(function(other) table.insert(log, i .. other.Name) end)
            end
            frames(180)
            assert(workspace:GetNumAwakeParts() == 0, "awake")
            table.clear(log)
            local at = blocks[2].Position
            terrain:FillBlock(CFrame.new(0, -4, 0), V(24, 8, 24), M.Air)
            frames(30)
            assert(table.concat(log, " ") == "1Terrain", "ended: " .. table.concat(log, " "))
            assert(blocks[1].Position.Y < 1 and blocks[2].Position == at, "which one fell")
        "#);
}

/// Two blocks sleep on Parts, each with a part that collides with nothing hanging into the ground beside it
#[test]
fn what_only_overlaps_the_ground_sleeps_on_as_its_touches_follow_the_edit() {
    check(r#"
            local log = {}
            for i, x in {0, 400} do
                terrain:FillBlock(CFrame.new(x + 12, -4, 0), V(8, 8, 24), M.Brick)
                part("Under", V(x, 1, 0), V(6, 2, 6)).Anchored = true
                local block, probe = part("Block", V(x, 3, 0)), part("Probe", V(x + 12, -1, 0))
                probe.CanCollide, probe.Massless = false, true
                local weld = Instance.new("WeldConstraint")
                weld.Part0, weld.Part1, weld.Parent = block, probe, block
                probe.Touched:Connect(function(other) table.insert(log, "+" .. i .. other.Name) end)
                probe.TouchEnded:Connect(function(other) table.insert(log, "-" .. i .. other.Name) end)
            end
            frames(180)
            local function since(want, what)
                assert(workspace:GetNumAwakeParts() == 0, what .. ": awake")
                assert(table.concat(log, " ") == want, what .. ": " .. table.concat(log, " "))
                table.clear(log)
            end
            table.sort(log)
            since("+1Terrain +2Terrain", "at first")
            terrain:FillBlock(CFrame.new(12, -4, 0), V(8, 8, 24), M.Air)
            frames(5)
            since("-1Terrain", "dug away")
            terrain:FillBlock(CFrame.new(12, -4, 0), V(8, 8, 24), M.Brick)
            frames(5)
            since("+1Terrain", "filled again")
        "#);
}

#[test]
fn a_new_collision_group_of_the_terrain_drops_what_slept_on_it() {
    check_on(&[RunContext::Server], r#"
            local groups = game:GetService("PhysicsService")
            groups:RegisterCollisionGroup("Ghost")
            groups:CollisionGroupSetCollidable("Ghost", "Default", false)
            ground()
            local block = part("Block", V(0.5, 4, 0.5))
            frames(180)
            assert(workspace:GetNumAwakeParts() == 0, "awake")
            near(block.Position.Y, 3, 0.02, "the block")
            terrain.CollisionGroup = "Ghost"
            frames(30)
            assert(block.Position.Y < 0, "the block hangs at " .. block.Position.Y)
        "#);
}

/// Its root 17 studs over the ground, further than anything of the rig itself is from it, then further than ground is kept from a body
#[test]
fn a_tall_rig_finds_its_floor_and_keeps_it() {
    for hip in [16, 120] {
        check(&format!(r#"
                ground()
                local model, h, root = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("Part")
                root.Name, root.Size, root.CFrame, root.Parent = "HumanoidRootPart", V(2, 2, 1), CFrame.new(0.5, {hip} + 3.1, 0.5), model
                h.RigType, h.HipHeight, h.Parent = Enum.HumanoidRigType.R15, {hip}, model
                model.PrimaryPart, model.Parent = root, workspace
                local function stands(count, what)
                    for _ = 1, count do
                        frames(1)
                        near(root.Position.Y, {hip} + 3, 0.2, what)
                    end
                end
                stands(150, "alone")
                local other = part("Other", V(6, 4, 0.5))
                stands(60, "beside a part")
                other:PivotTo(CFrame.new(3000, 500, 0))
                stands(150, "after it left")
                h:Move(Vector3.xAxis)
                stands(90, "walking")
                assert(root.Position.X > 15, "it walks")
                assert(h.FloorMaterial == M.Grass, tostring(h.FloorMaterial))
            "#));
    }
}

/// At X = -2^33 the first cell is the lowest an i32 counts: what lies past it is empty, and not the grid's other end
#[test]
fn ground_at_the_edge_of_the_grid_is_built() {
    let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    lua::start(&vm, &engine).unwrap();
    run(&vm, &engine, r#"
            local part = Instance.new("Part")
            part.Size, part.CFrame, part.Parent = Vector3.new(8, 2, 8), CFrame.new(-8589934592, 5, 2), workspace
            workspace.Terrain:FillBlock(CFrame.new(-8589934592 + 512, 2, 2), Vector3.new(1024, 4, 4), Enum.Material.Brick)
            game:GetService("RunService").PostSimulation:Wait()
        "#);
    let first = IVec3::new(i32::MIN, 0, 0);
    assert_eq!(engine.state.borrow().terrain.held().len(), 16);
    assert!(engine.state.borrow().physics.as_ref().unwrap().terrain.built[&(first / CHUNK)].units & 1 == 1 && pieces(&engine) > 0);
    let mut voxels = Voxels::default();
    for x in [i32::MIN, i32::MAX] { voxels.set(IVec3::new(x, 0, 0), crate::world::terrain::Cell { material: 5, occupancy: 255 }); }
    for x in [i32::MIN, i32::MAX] {
        let mut sides = Vec::new();
        terrain_surface::faces(&voxels, IVec3::new(x, 0, 0).as_i64vec3(), |towards, _| sides.push(towards));
        assert_eq!(sides.len(), 6, "{x}: {sides:?}");
    }
}

#[test]
fn rectangles_take_every_bit_once() {
    let mut rows = [0_u8; UNIT as usize];
    for (row, bits) in rows.iter_mut().enumerate() { *bits = (0x9e37_79b9_u32.wrapping_mul(row as u32 / 3 + 1) >> 11) as u8 & 15; }
    rows[2] = 15;
    let mut left = rows;
    rectangles(rows, |from, to| for row in from.0..=to.0 { for bit in from.1..=to.1 {
        assert!(left[row as usize] >> bit & 1 == 1, "{row} {bit} twice, or never set");
        left[row as usize] ^= 1 << bit;
    } });
    assert_eq!(left, [0; UNIT as usize]);
    let mut count = 0;
    rectangles([15; UNIT as usize], |_, _| count += 1);
    assert_eq!(count, 1);
}
