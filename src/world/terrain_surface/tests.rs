#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;
use crate::world::terrain::MATERIALS;

fn index(name: &str) -> u8 {
    MATERIALS.iter().position(|&material| material == name).unwrap() as u8
}

fn top(voxels: &Voxels, cell: IVec3) -> f32 {
    let mut top = f32::NEG_INFINITY;
    faces(voxels, cell.as_i64vec3(), |towards, face| {
        if towards == IVec3::Y {
            top = face.corners().iter().fold(top, |top, corner| top.max(corner.y));
        }
    });
    top
}

/// studio_terrain_surface.luau "flat": over a slab 4 studs high, a top cell of occupancy 0.1 to 1 puts the ground at 6.41 to 10, and one of a 256th at 6.015625
#[test]
fn a_flat_top_lies_at_its_occupancy_above_the_cells_centre() {
    for (byte, height) in [(0, 6.015625), (25, 6.40625), (127, 8.0), (255, 10.0)] {
        let mut voxels = Voxels::default();
        for x in 0..5 {
            for z in 0..5 {
                voxels.set(IVec3::new(x, 0, z), Cell { material: index("Grass"), occupancy: 255 });
                voxels.set(IVec3::new(x, 1, z), Cell { material: index("Grass"), occupancy: byte });
            }
        }
        let cell = IVec3::new(2, 1, 2);
        assert_eq!(centre(cell.as_i64vec3()).y + top(&voxels, cell), height, "{byte}");
    }
}

/// "lone": a full cell reaches 4/3 stud from its centre, a half full one 2/3, a Brick one its own faces, and Water nothing
#[test]
fn a_lone_cell_keeps_its_measured_size() {
    for (material, byte, reach) in [("Grass", 255, 4.0 / 3.0), ("Grass", 127, 2.0 / 3.0), ("Brick", 255, 2.0), ("Brick", 127, 2.0)] {
        let mut voxels = Voxels::default();
        voxels.set(IVec3::ZERO, Cell { material: index(material), occupancy: byte });
        let mut found = 0;
        faces(&voxels, I64Vec3::ZERO, |towards, face| {
            found += 1;
            assert_eq!(face.len, 4);
            let [a, b, c, _] = face.corners;
            assert_eq!((b - a).cross(c - a).normalize(), towards.as_vec3(), "a face looks outwards");
            for corner in face.corners() {
                assert!((corner.abs() - reach).abs().max_element() < 1e-5, "{material} {byte}: {corner}");
            }
        });
        assert_eq!(found, 6);
    }
    let mut voxels = Voxels::default();
    voxels.set(IVec3::ZERO, Cell { material: WATER, occupancy: 255 });
    faces(&voxels, I64Vec3::ZERO, |_, _| panic!("Water has a surface"));
}

/// The mixed cells in studio_terrain_surface.luau. The nearest corner can have less weight than the other
/// two, and the choice of diagonal on an uneven quad changes the distance as well as the material.
#[test]
fn rays_on_mixed_ground_read_the_nearest_corner() {
    let mut voxels = Voxels::default();
    let materials = ["Grass", "Sand", "Mud", "Ground"].map(index);
    let mut seed = 7u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    for x in 100..106 {
        for y in 20..26 {
            for z in 100..106 {
                let material = materials[(next() % 4) as usize];
                let empty = next() % 5 < 2;
                let steps = 2 + next() % 255;
                if !empty {
                    voxels.set(IVec3::new(x, y, z), Cell::of(material, steps as u16));
                }
            }
        }
    }
    for (from, along, distance, material) in [
        (Vec3::new(434.0, 82.0, 409.9), Vec3::NEG_X, "14.21", "Sand"),
        (Vec3::new(434.0, 85.2, 416.3), Vec3::NEG_X, "11.80", "Grass"),
        (Vec3::new(434.0, 88.4, 413.1), Vec3::NEG_X, "10.45", "Ground"),
        (Vec3::new(390.0, 85.2, 416.3), Vec3::X, "18.08", "Grass"),
        (Vec3::new(418.0, 89.9, 434.0), Vec3::NEG_Z, "10.36", "Grass"),
    ] {
        let (time, _, found) = ray(&voxels, from, along * 44.0, true).unwrap();
        assert_eq!(format!("{:.2}", time as f32 * 44.0), distance, "{from}");
        assert_eq!(found, index(material), "{from}");
    }
}

/// One cell two million studs out, inside a box of 30 trillion chunks
#[test]
fn a_sweep_looks_at_the_chunks_that_hold_cells_alone() {
    let mut voxels = Voxels::default();
    voxels.set(IVec3::new(500_000, 0, 0), Cell { material: index("Grass"), occupancy: 255 });
    let looked = |reach: f32, voxels: &Voxels| {
        LOOKED.with(|looked| looked.set(0));
        assert!(sweep(voxels, Vec3::splat(-reach), Vec3::splat(reach), Vec3::NEG_Y, false, |_, _| None).is_none());
        LOOKED.with(std::cell::Cell::get)
    };
    assert_eq!(looked(1e6, &voxels), 0, "out of reach");
    let found = looked(3e6, &voxels);
    // (its chunk halved down to its cells, once for the ground and once for Water)
    assert!((1..=2 * (2 * 4096 - 1)).contains(&found), "{found} boxes for one cell");
    for at in 1..=9 {
        voxels.set(IVec3::new(500_000 - at * 50_000, 0, 0), Cell { material: index("Grass"), occupancy: 255 });
    }
    let ten = looked(3e6, &voxels);
    assert!(ten <= found * 10, "{ten} boxes for ten cells, {found} for one");
    let engine = crate::Engine::new(crate::Options { mode: "play".into(), run_context: crate::RunContext::Server, local_player: false, ..Default::default() }).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    crate::lua::start(&vm, &engine).unwrap();
    crate::world::tests::run(&vm, &engine, r#"
            workspace.Terrain:FillBlock(CFrame.new(2000002, 2, 2), Vector3.one * 4, Enum.Material.Grass)
            game:GetService("RunService").PostSimulation:Wait()
            local grow = RaycastParams.new()
            grow.SizeGradient = 1000000
            assert(workspace:Spherecast(Vector3.zero, 1, -Vector3.yAxis, grow) == nil)
        "#);
}

/// A ray of a trillion studs, past and through cells, finds what one of 200 does
#[test]
fn a_ray_however_long_ends() {
    let mut voxels = Voxels::default();
    for at in 0..4096 {
        voxels.set(IVec3::new(at / 64, -1, at % 64), Cell { material: index("Grass"), occupancy: 255 });
    }
    for along in [Vec3::new(0.4, -1.0, 0.3), Vec3::new(-0.2, -1.0, 0.1), Vec3::NEG_Y, Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0)] {
        for from in [Vec3::new(120.3, 40.0, 90.7), Vec3::new(9.0, 9.0, 9.0)] {
            let short = ray(&voxels, from, along * 200.0, false);
            let long = ray(&voxels, from, along * 1e12, false);
            assert_eq!(short.is_some(), long.is_some(), "{from} {along}");
            assert_eq!(short.is_some(), along.y < 0.0, "{from} {along}");
            if let (Some(short), Some(long)) = (short, long) {
                assert!((short.0 * 200.0 - long.0 * 1e12).abs() < 1e-3 && short.1.abs_diff_eq(long.1, 1e-9) && short.2 == long.2);
            }
        }
    }
    assert!(ray(&voxels, Vec3::ZERO, Vec3::splat(f32::MAX / 4.0), false).is_none());
}

/// The first and the last cell of the grid: rays that pass them go on beyond it, and what looks there finds nothing more
#[test]
fn the_ends_of_the_grid_are_passed() {
    for (end, along) in [(i32::MIN, -1e10), (i32::MAX, 1e10)] {
        let cell = IVec3::new(end, 0, 0);
        let mut voxels = Voxels::default();
        voxels.set(cell, Cell { material: index("Grass"), occupancy: 255 });
        let along = Vec3::new(along, 0.0, 0.0);
        // (a lone cell reaches 4/3 stud from its centre)
        for (height, hit) in [(2.0, true), (3.9, false)] {
            assert_eq!(ray(&voxels, Vec3::new(0.0, height, 2.0), along, false).is_some(), hit, "{end} {height}");
        }
        let met = std::cell::Cell::new(0);
        sweep(&voxels, Vec3::ONE, Vec3::splat(3.0), along, false, |_, _| {
            met.set(met.get() + 1);
            None
        });
        assert!(met.get() > 0, "{end}");
        assert!(voxels.any_within(cell - IVec3::Y, cell + IVec3::Y), "{end}");
        assert!(!voxels.any_within(cell + IVec3::Y, cell + IVec3::Y * 2), "{end}");
    }
}

/// "water", "from" and the filters: a full Water cell's surface lies at its top, the ground's 2 studs over its own
#[test]
fn rays_meet_the_ground_and_its_water_from_outside() {
    let engine = crate::Engine::new(crate::Options { mode: "play".into(), run_context: crate::RunContext::Server, local_player: false, ..Default::default() }).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    crate::lua::start(&vm, &engine).unwrap();
    crate::world::tests::run(&vm, &engine, r#"
            local V, M, terrain = Vector3.new, Enum.Material, workspace.Terrain
            terrain:FillBlock(CFrame.new(0, -4, 0), V(64, 8, 64), M.Sand)
            terrain:FillBlock(CFrame.new(-16, 4, 0), V(32, 8, 64), M.Water)
            game:GetService("RunService").PostSimulation:Wait()
            local dry, without = RaycastParams.new(), RaycastParams.new()
            dry.IgnoreWater, without.FilterDescendantsInstances = true, { terrain }
            local function met(result, y, material)
                assert(result and result.Instance == terrain and result.Material == material, tostring(result))
                assert(math.abs(result.Position.Y - y) < 1e-4 and math.abs(result.Distance - math.abs(50 - y)) < 1e-4, tostring(result))
                assert(result.Normal == Vector3.yAxis, tostring(result.Normal))
            end
            local wet, down = V(-15.7, 50, 0.3), V(0, -100, 0)
            met(workspace:Raycast(wet, down), 8, M.Water)
            met(workspace:Raycast(wet, down, dry), 2, M.Sand)
            met(workspace:Raycast(V(15.7, 50, 0.3), down), 2, M.Sand)
            assert(workspace:Raycast(wet, down, without) == nil, "filtered out")
            assert(workspace:Raycast(V(15.7, 50, 0.3), V(0, -47, 0)) == nil, "too short")
            assert(workspace:Raycast(V(15.7, 0, 0.3), V(0, 50, 0)) == nil, "out of the ground")
            assert(workspace:Raycast(V(1e30, 50, 0), V(0, -100, 0)) == nil, "past every cell")
            -- on the ground to the bit at either end, short of it and past it: on Sand its top lies on the side of a cube, on Brick in the middle
            terrain:FillBlock(CFrame.new(100, -4, 0), V(64, 8, 64), M.Brick)
            game:GetService("RunService").PostSimulation:Wait()
            for x, top in { [15.7] = 2, [100.3] = 0 } do
                for past, hit in { [-0.01] = false, [-1 / 1024] = false, [0] = true, [1 / 1024] = true, [0.01] = true } do
                    local ends = workspace:Raycast(V(x, top + 10, 0.3), V(0, -10 - past, 0))
                    assert((ends ~= nil) == hit and (not hit or math.abs(ends.Distance - 10) < 1e-4), `ends {past} past {top}: {ends}`)
                    local starts = workspace:Raycast(V(x, top - past, 0.3), V(0, -1, 0))
                    assert((starts ~= nil) == (past <= 0) and (not starts or math.abs(starts.Distance + past) < 1e-4), `starts {past} past {top}: {starts}`)
                end
                local side = workspace:Raycast(V(x, top - 20, 0.3), V(0, 20 - 8 - 2 * top, 0))
                assert(side and side.Normal == -Vector3.yAxis and math.abs(side.Distance - (12 - 2 * top)) < 1e-4, `up to {top}: {side}`)
            end
            local part, at, normal, material = workspace:FindPartOnRay(Ray.new(wet, down), nil, false, true)
            assert(part == terrain and math.abs(at.Y - 2) < 1e-4 and normal == Vector3.yAxis and material == M.Sand)
            for ignore, y in { ["true"] = 2, ["false"] = 8, [1] = 2, [0] = 8, [-0.5] = 2 } do
                local ray, seen = Ray.new(wet, down), {}
                seen[1], seen[2], seen[3] = select(2, workspace:FindPartOnRay(ray, nil, false, ignore)),
                    select(2, workspace:FindPartOnRayWithIgnoreList(ray, {}, false, ignore)), select(2, workspace:FindPartOnRayWithWhitelist(ray, { terrain }, ignore))
                for i = 1, 3 do assert(math.abs(seen[i].Y - y) < 1e-4, `ignoring water {ignore}: {seen[i]}`) end
            end
            local lid = Instance.new("Part")
            lid.Anchored, lid.Position, lid.Parent = true, V(15.7, 5, 0.3), workspace
            assert(workspace:Raycast(V(15.7, 50, 0.3), down).Instance == lid, "the part above")
            lid.Position = V(15.7, 2 - lid.Size.Y / 2, 0.3)
            met(workspace:Raycast(V(15.7, 50, 0.3), down), 2, M.Sand)
            lid.Position = V(15.7, -5, 0.3)
            met(workspace:Raycast(V(15.7, 50, 0.3), down), 2, M.Sand)
        "#);
}

/// A cast in the same frame as the write still sees the preceding surface (studio_terrain_surface,
/// "flat at once"). Edits between steps change the readable cells without replacing that surface.
#[test]
fn casts_use_the_last_simulated_terrain() {
    let (vm, engine) = crate::world::tests::start_play();
    crate::world::tests::run(&vm, &engine, r#"
        local terrain, pre = workspace.Terrain, game:GetService("RunService").PreSimulation
        local v, m = Vector3.new, Enum.Material
        local from, down = v(0, 20, 0), v(0, -40, 0)
        terrain:FillBlock(CFrame.new(0, 2, 0), v(32, 4, 32), m.Grass)
        assert(terrain:CountCells() > 0 and not workspace:Raycast(from, down))
        pre:Wait()
        assert(workspace:Raycast(from, down).Material == m.Grass)
        task.wait()
        terrain:Clear()
        terrain:FillBlock(CFrame.new(0, 2, 0), v(32, 4, 32), m.Sand)
        assert(workspace:Spherecast(from, 1, down).Material == m.Grass)
        task.wait()
        assert(workspace:Spherecast(from, 1, down).Material == m.Sand)
        terrain:Clear()
        assert(terrain:CountCells() == 0 and workspace:Raycast(from, down).Material == m.Sand)
        task.wait()
        assert(not workspace:Raycast(from, down))
    "#);
}

/// studio_terrain_casts.luau: over a slab with the ground at 6 and its end at x 64, where a sphere, a box and a wedge stop
#[test]
fn cast_shapes_stop_on_the_ground() {
    let engine = crate::Engine::new(crate::Options { mode: "play".into(), run_context: crate::RunContext::Server, local_player: false, ..Default::default() }).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    crate::lua::start(&vm, &engine).unwrap();
    crate::world::tests::run(&vm, &engine, r#"
            local V, M, terrain = Vector3.new, Enum.Material, workspace.Terrain
            terrain:FillBlock(CFrame.new(32, 2, 32), V(64, 4, 64), M.Grass)
            game:GetService("RunService").PostSimulation:Wait()
            local down = V(0, -80, 0)
            local function met(result, distance, normal, at)
                assert(result and result.Instance == terrain and result.Material == M.Grass, tostring(result))
                assert(math.abs(result.Distance - distance) < 1e-3, `{result.Distance}, not {distance}`)
                assert((result.Normal - normal).Magnitude < 1e-3, `{result.Normal}, not {normal}`)
                assert(not at or (result.Position - at).Magnitude < 1e-2, `{result.Position}, not {at}`)
            end
            local over, up, slope = V(33.3, 40, 31.7), Vector3.yAxis, V(0.44721, 0.89443, 0)
            met(workspace:Spherecast(over, 1.5, down), 32.5, up, V(33.3, 6, 31.7))
            met(workspace:Spherecast(V(62.3, 40, 31.7), 1.5, down), 33.47295, slope, V(61.62918, 5.18541, 31.7))
            met(workspace:Spherecast(V(65.3, 40, 31.7), 1.5, down), 35.25167, V(0.86666, 0.49889, 0), V(64, 4, 31.7))
            assert(workspace:Spherecast(V(66.3, 40, 31.7), 1.5, down) == nil, "beside the slab")
            met(workspace:Spherecast(V(33.3, 7, 31.7), 1.5, V(0, -40, 0)), 0.25167, V(0.86660, 0.49900, 0), V(32, 6, 31.7))
            -- The sphere starts across the plane and first touches the corner of another triangle.
            local corner = workspace:Spherecast(V(33.3, 7, 31.7), 4, V(0, -40, 0))
            assert((corner.Normal - V(0.32499543, 0.19691524, 0.92498773)).Magnitude < 2e-6, tostring(corner.Normal))
            -- At the side of the slab the sphere meets an edge, although it starts nearest a different corner.
            local edge = workspace:Spherecast(V(67.3, 40, 31.7), 4, down)
            assert(string.format("%.2f", edge.Normal.X) == "0.83", tostring(edge.Normal))
            local size, turn = V(2, 1, 3), CFrame.Angles(math.rad(20), math.rad(35), math.rad(50))
            met(workspace:Blockcast(CFrame.new(over), size, down), 33.5, up, V(33.53333, 6, 30.97143))
            met(workspace:Blockcast(turn + over, size, down), 32.50693, up, V(33.94757, 6, 32.62271))
            met(workspace:Blockcast(turn + V(65.3, 40, 31.7), size, down), 35.51146, V(0.58595, 0.81035, 0), V(64, 4, 30.54220))
            assert(workspace:Blockcast(CFrame.new(65.3, 40, 31.7), size, down) == nil, "beside the slab")
            assert(workspace:Blockcast(CFrame.new(33.3, 3, 31.7), size, V(0, 40, 0)) == nil, "out of the ground")
            local wedge, margin, grow, without = Instance.new("WedgePart"), RaycastParams.new(), RaycastParams.new(), RaycastParams.new()
            wedge.Size, margin.Margin, grow.SizeGradient, without.FilterDescendantsInstances = V(2, 2, 3), 0.5, 1, { terrain }
            met(workspace:Shapecast(wedge, down, nil, CFrame.new(V(62.3, 40, 31.7))), 33.65, slope)
            met(workspace:Raycast(over, down, margin), 33.5, up, V(33.3, 6, 31.7))
            met(workspace:Spherecast(over, 1.5, down, grow), 31.90184, up, V(33.3, 6, 31.7))
            met(workspace:Blockcast(CFrame.new(over), V(6, 6, 6), down, grow), 29.87952, up)
            met(workspace:Spherecast(V(33.3, 8, 31.7), 1.5, V(1, 0, 0), grow), 0.33333, up, V(33.63333, 6, 31.7))
            met(workspace:Blockcast(CFrame.new(33.3, 6.9, 31.7), size, V(1, 0, 0), grow), 0.8, up)
            assert(workspace:Spherecast(V(33.3, 8, 31.7), 1.5, V(1, 4, 0), grow) == nil, "off the ground faster than it grows")
            met(workspace:Blockcast(turn + V(63.3, 40, 31.7), size, down), 34.46086, slope, V(62.22897, 4.88551, 30.30698))
            assert(workspace:Spherecast(over, 1.5, down, without) == nil, "filtered out")
            local lid = Instance.new("Part")
            lid.Anchored, lid.Size, lid.Position, lid.Parent = true, V(8, 2, 8), V(33, 5.5, 32), workspace
            assert(workspace:Spherecast(over, 1.5, down).Instance == lid, "the part above")
            -- A part just above the grass wins the cast. With the same separation below, the grass wins.
            lid.Position = V(33, 5.00002, 32)
            local function on_lid(hit, floor_distance)
                assert(hit and hit.Instance == lid and hit.Material == M.Plastic and hit.Distance < floor_distance, tostring(hit))
            end
            on_lid(workspace:Blockcast(CFrame.new(over), size, down), 33.5)
            on_lid(workspace:Blockcast(turn + over, size, down), 32.506931)
            on_lid(workspace:Spherecast(over, 1.5, down), 32.5)
            on_lid(workspace:Shapecast(wedge, down, nil, CFrame.new(over)), 33)
            lid.Position = V(33, 4.99998, 32)
            met(workspace:Blockcast(CFrame.new(over), size, down), 33.5, up)
            met(workspace:Blockcast(turn + over, size, down), 32.50693, up)
            met(workspace:Spherecast(over, 1.5, down), 32.5, up)
            met(workspace:Shapecast(wedge, down, nil, CFrame.new(over)), 33, up)
            lid.Position = V(33, 5, 32)
            met(workspace:Spherecast(over, 1.5, down), 32.5, up)
            met(workspace:Blockcast(turn + over, size, down), 32.50693, up, V(33.94757, 6, 32.62271))
            met(workspace:Raycast(over, down), 34, up)
            terrain:FillBlock(CFrame.new(32, 8, 32), V(64, 8, 64), M.Water)
            game:GetService("RunService").PostSimulation:Wait()
            assert(workspace:Spherecast(over, 1.5, down).Material == M.Water)
            -- (a negative side, over a Brick top at 4 with a part's top at 3 under it)
            terrain:FillBlock(CFrame.new(132, 2, 32), V(64, 4, 64), M.Brick)
            game:GetService("RunService").PostSimulation:Wait()
            lid.Position = V(132, 2, 32)
            local result = workspace:Blockcast(CFrame.new(132, 10, 32), V(2, -4, 2), V(0, -10, 0))
            assert(result.Instance == terrain and math.abs(result.Distance - 4) < 1e-5, `{result.Instance} at {result.Distance}`)
        "#);
}
