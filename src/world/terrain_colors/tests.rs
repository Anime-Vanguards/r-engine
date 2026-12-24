#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use rbx_dom_weak::{InstanceBuilder, WeakDom};

use super::*;
use crate::{Options, mount::ProjectSpec};

/// tools/parity/probes/terrain_material_colors.luau holds every material's answer; these are the rules.
#[test]
fn a_terrain_material_has_a_color_and_every_other_raises() {
    let (lua, engine) = super::super::tests::start();
    super::super::tests::run(
        &lua,
        &engine,
        r##"
            local Terrain = workspace.Terrain
            local Colored = {}
            for _, Material in Enum.Material:GetEnumItems() do
                local Ok, Result = pcall(Terrain.GetMaterialColor, Terrain, Material)
                if Ok then
                    assert(typeof(Result) == "Color3")
                    table.insert(Colored, Material.Name)
                else
                    assert(Result == "Invalid terrain material" or Result == "Unsupported terrain material", Result)
                end
            end
            assert(#Colored == 21, table.concat(Colored, " "))
            local Grass, Mud = Enum.Material.Grass, Enum.Material.Mud
            assert(Terrain:GetMaterialColor(Grass) == Color3.fromRGB(106, 127, 63))
            Terrain:SetMaterialColor(Grass, Color3.fromRGB(10, 20, 30))
            assert(Terrain:GetMaterialColor(Grass) == Color3.fromRGB(10, 20, 30))
            assert(Terrain:GetMaterialColor(Mud) == Color3.fromRGB(58, 46, 36))
            for Name, Expected in { Plastic = "Invalid", Air = "Unsupported", Water = "Unsupported" } do
                local Ok, Message = pcall(Terrain.SetMaterialColor, Terrain, Enum.Material[Name], Color3.new())
                assert(not Ok and Message == `{Expected} terrain material`, Message)
            end
            local function Kept(Color)
                Terrain:SetMaterialColor(Grass, Color)
                local Read = Terrain:GetMaterialColor(Grass)
                return `{math.round(Read.R * 255)} {math.round(Read.G * 255)} {math.round(Read.B * 255)}`
            end
            assert(Kept(Color3.new(0.5, 0.1234, 0.999)) == "128 31 255")
            assert(Kept(Color3.new(10.5 / 255, 11.5 / 255, 12.49 / 255)) == "10 11 12")
            assert(Kept(Color3.new(2, -1, 1.001)) == "255 0 255")
            assert(Kept(Color3.new(math.huge, -math.huge, 0 / 0)) == "0 0 0")
            assert(Kept(Color3.new(1e10, -0.001, 1 / 256)) == "0 255 1")
            -- an item's name and value; text for a colour
            Terrain:SetMaterialColor("Grass", "0.25, 0.5; 2")
            assert(Terrain:GetMaterialColor(1280) == Color3.fromRGB(64, 128, 255))
            Terrain:SetMaterialColor(Grass, "#0a141e")
            assert(Terrain:GetMaterialColor(Grass) == Color3.fromRGB(10, 20, 30))
            local Ok, Message = pcall(Terrain.GetMaterialColor, Terrain, 256)
            assert(not Ok and Message == "Invalid terrain material", Message)
            "##,
    );
}

fn own_colors() -> MaterialColors {
    let mut colors = MaterialColors::new();
    colors.set_color(TerrainMaterials::Grass, Color3uint8::new(10, 20, 30));
    colors.set_color(TerrainMaterials::Pavement, Color3uint8::new(1, 2, 3));
    colors
}

/// A binary and an XML place's MaterialColors are the colours scripts read, with the rest at Roblox's defaults.
#[test]
fn a_places_colors_are_the_terrains() {
    let mut tree = WeakDom::new(InstanceBuilder::new("DataModel"));
    let workspace = tree.insert(tree.root_ref(), InstanceBuilder::new("Workspace").with_name("Workspace"));
    tree.insert(workspace, InstanceBuilder::new("Terrain").with_name("Terrain").with_property("MaterialColors", own_colors()));
    let dir = crate::test_temp::Temp::new("terrain-colors");
    std::fs::create_dir_all(dir.join(".cache")).unwrap();
    let (mut binary, mut xml) = (Vec::new(), Vec::new());
    rbx_binary::to_writer(&mut binary, &tree, tree.root().children()).unwrap();
    rbx_xml::to_writer_default(&mut xml, &tree, tree.root().children()).unwrap();
    for (file, bytes) in [("place.rbxl", binary), ("place.rbxlx", xml)] {
        let place = dir.join(file);
        std::fs::write(&place, bytes).unwrap();
        let engine = Engine::new(Options { repo: dir.clone(), ..Options::default() }).unwrap();
        let spec = ProjectSpec { snapshots: vec![place.to_string_lossy().replace('\\', "/")], ..ProjectSpec::default() };
        let emulator = crate::Emulator::start(engine, &spec).unwrap();
        let call = emulator
            .run(
                "Colors",
                r##"
                    local Out = {}
                    for _, Name in { "Grass", "Pavement", "Mud" } do
                        local Color = workspace.Terrain:GetMaterialColor((Enum.Material :: any)[Name])
                        table.insert(Out, `{Name} {math.round(Color.R * 255)} {math.round(Color.G * 255)} {math.round(Color.B * 255)}`)
                    end
                    print(table.concat(Out, ", "))
                    "##,
            )
            .unwrap();
        assert!(call.is_finished().unwrap(), "{file}");
        let output: Vec<String> = emulator.output().into_iter().map(|line| line.message.to_string()).collect();
        assert_eq!(output, ["Grass 10 20 30, Pavement 1 2 3, Mud 58 46 36"], "{file}");
    }
}

/// What a file held is written back out as it was.
#[test]
fn the_colors_are_written_back_out() {
    let engine = Engine::new(Options::default()).unwrap();
    let serialized = crate::record::encode::serialized_properties("Terrain");
    let (_, kind) = serialized.iter().find(|(name, _)| *name == "MaterialColors").expect("rbx-dom's descriptor");
    let held = crate::value::from_dom(&engine.reflection, &own_colors().into()).unwrap();
    let written = crate::record::encode::to_variant(&engine, &held, kind, &|_| None).unwrap();
    let rbx_dom_weak::types::Variant::MaterialColors(written) = written else { panic!("{written:?}") };
    assert_eq!(written.encode(), own_colors().encode());
}
