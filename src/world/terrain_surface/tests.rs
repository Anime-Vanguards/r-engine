#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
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

/// "water", "from" and the filters: a full Water cell's surface lies at its top, the ground's 2 studs over its own
#[test]
fn rays_meet_the_ground_and_its_water_from_outside() {
    let engine = crate::Engine::new(crate::Options { mode: "play".into(), run_context: crate::RunContext::Server, local_player: false, ..Default::default() }).unwrap();
    let vm = mlua::Lua::new();
    crate::lua::start(&vm, &engine).unwrap();
    crate::world::tests::run(&vm, &engine, r#"
            local V, M, terrain = Vector3.new, Enum.Material, workspace.Terrain
            terrain:FillBlock(CFrame.new(0, -4, 0), V(64, 8, 64), M.Sand)
            terrain:FillBlock(CFrame.new(-16, 4, 0), V(32, 8, 64), M.Water)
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
