#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use rbx_dom_weak::{InstanceBuilder, WeakDom, types::BinaryString};

use super::*;
use crate::{Options, mount::ProjectSpec};

/// A block `x`, `y`, `z` blocks from the one before, with `runs` and then Air to its end
fn block(x: i32, y: i32, z: i32, runs: &[u8], cells: usize) -> Vec<u8> {
    let from = [x.to_be_bytes(), y.to_be_bytes(), z.to_be_bytes()];
    let mut bytes: Vec<u8> = (0..12).map(|at| from[at % 3][at / 3]).collect();
    bytes.extend(runs);
    let mut left = BLOCK_CELLS - cells;
    while left > 1 {
        let run = left.min(256);
        bytes.extend([128, (run - 1) as u8]);
        left -= run;
    }
    bytes.extend(std::iter::repeat_n(0, left));
    bytes
}

/// 40 cells of full Grass, over the end of a row; one of Rock at 100; Water at 9 for two; Sand at 200 with Water at 50 in it;
/// Grass at 0, a 256th. Then, in a block at -1, 2, 300, one of Snow.
fn saved() -> Vec<u8> {
    let mut bytes = START.to_vec();
    bytes.extend(block(3, 0, -1, &[2 | 128, 39, 8 | 64, 100, 1 | 64 | 128, 9, 1, 6 | 64 | 128, 200, 0, 50, 2 | 64, 0], 45));
    bytes.extend(block(-4, 2, 301, &[10], 1));
    bytes
}

fn cells(saved: &[u8]) -> Option<Vec<(IVec3, u8, u8)>> {
    let mut cells = Vec::new();
    read(saved, MOST, |at, cell| cells.push((at, cell.material, cell.occupancy)))?;
    Some(cells)
}

#[test]
fn blocks_and_runs_are_read() {
    let cells = cells(&saved()).unwrap();
    let at = |x: i32, z: i32| IVec3::new(96 + x, 0, z - 32);
    assert_eq!(cells.len(), 46);
    assert_eq!((cells[0], cells[31], cells[32]), ((at(0, 0), 2, 255), (at(31, 0), 2, 255), (at(0, 1), 2, 255)));
    assert_eq!(cells[40..], [(at(8, 1), 8, 100), (at(9, 1), 1, 9), (at(10, 1), 1, 9), (at(11, 1), 6, 200), (at(12, 1), 2, 0), (IVec3::new(-32, 64, 9600), 10, 255)]);
}

/// Bytes that are no such file, or not all of one, are refused at any length and never read past their end.
#[test]
fn broken_bytes_are_refused() {
    let whole = saved();
    let first = START.len() + block(0, 0, 0, &[0; 13], 45).len();
    for length in 0..whole.len() {
        assert_eq!(cells(&whole[..length]).is_some(), length == START.len() || length == first, "{length}");
    }
    assert!(cells(&[1, 6]).is_none());
    // (a run past its block's end, and blocks out of the world: far, then past an integer's end)
    let mut over = whole[..first].to_vec();
    *over.last_mut().unwrap() = 255;
    assert!(cells(&over).is_none());
    for x in [FARTHEST + 1, i32::MAX, i32::MIN] {
        assert!(cells(&[START.to_vec(), block(x, 0, 0, &[2], 1)].concat()).is_none(), "{x}");
    }
}

/// `count` blocks full of Grass in 268 bytes each, each `step` along x from the one before
fn full(count: usize, step: i32) -> Vec<u8> {
    let mut bytes = START.to_vec();
    for at in 0..count {
        bytes.extend(block(if at == 0 { 0 } else { step }, 0, 0, &[2 | 128, 255].repeat(128), BLOCK_CELLS));
    }
    bytes
}

/// A few bytes a block are refused past the limit before one cell is handed on, for blocks side by side and for one block
/// over and over.
#[test]
fn a_file_that_fills_too_much_is_refused_before_it_is_expanded() {
    for step in [1, 0] {
        let mut handed = 0;
        assert!(read(&full(3, step), 24, |_, _| handed += 1).is_some());
        assert_eq!(handed, 3 * BLOCK_CELLS, "{step}");
        assert!(read(&full(3, step), 23, |_, _| panic!("a cell")).is_none(), "{step}");
        assert_eq!(chunks(&full(MOST / 8, step)), Some(MOST), "{step}");
        assert!(read(&full(MOST / 8 + 1, step), MOST, |_, _| panic!("a cell")).is_none(), "{step}");
    }
    // (a cell in each of two chunks of a block, and blocks of Air, which fill nothing)
    assert_eq!(chunks(&[START.to_vec(), block(0, 0, 0, &[128, 14, 2 | 128, 1], 17)].concat()), Some(2));
    assert_eq!(chunks(&[START.to_vec(), block(0, 0, 0, &[], 0).repeat(9)].concat()), Some(0));
    // (a block given again whose runs go on after where the first one's ended)
    let again = [START.to_vec(), block(0, 0, 0, &[2], 1), block(0, 0, 0, &[0, 2], 2)].concat();
    assert!(read(&again, 1, |_, _| panic!("a cell")).is_none());
    assert_eq!((chunks(&again), read(&again, 2, |_, _| ())), (Some(2), Some(())));
}

/// The cells a binary and an XML place saved are the Terrain's when scripts start; broken ones are none, and warned of.
#[test]
fn a_places_cells_are_the_terrains() {
    let dir = std::env::temp_dir().join(format!("r-engine-terrain-saved-{}", std::process::id()));
    std::fs::create_dir_all(dir.join(".cache")).unwrap();
    for (file, bytes, wanted) in [("place.rbxl", saved(), "45 Rock 101"), ("place.rbxlx", saved(), "45 Rock 101"), ("broken.rbxl", saved()[..20].to_vec(), "0 Air 0"), ("large.rbxl", full(MOST / 8 + 1, 1), "0 Air 0")] {
        let mut tree = WeakDom::new(InstanceBuilder::new("DataModel"));
        let workspace = tree.insert(tree.root_ref(), InstanceBuilder::new("Workspace").with_name("Workspace"));
        tree.insert(workspace, InstanceBuilder::new("Terrain").with_name("Terrain").with_property("SmoothGrid", BinaryString::from(bytes)));
        let mut written = Vec::new();
        if file.ends_with('x') {
            rbx_xml::to_writer_default(&mut written, &tree, tree.root().children()).unwrap();
        } else {
            rbx_binary::to_writer(&mut written, &tree, tree.root().children()).unwrap();
        }
        let place = dir.join(file);
        std::fs::write(&place, written).unwrap();
        let engine = Engine::new(Options { repo: dir.clone(), ..Options::default() }).unwrap();
        let spec = ProjectSpec { snapshots: vec![place.to_string_lossy().replace('\\', "/")], ..ProjectSpec::default() };
        let emulator = crate::Emulator::start(engine, &spec).unwrap();
        let call = emulator
            .run(
                "Saved",
                r##"
                    local From = Vector3.new(96, 0, -32) * 4
                    local Of, At = workspace.Terrain:ReadVoxels(Region3.new(From, From + Vector3.new(32, 1, 32) * 4), 4)
                    local Count = 0
                    for X = 1, 32 do
                        for Z = 1, 32 do
                            Count += if At[X][1][Z] > 0 then 1 else 0
                        end
                    end
                    print(Count, Of[9][1][2].Name, At[9][1][2] * 256)
                    "##,
            )
            .unwrap();
        assert!(call.is_finished().unwrap(), "{file}");
        let output: Vec<String> = emulator.output().into_iter().map(|line| line.message.to_string()).collect();
        assert_eq!(output.last().map(String::as_str), Some(wanted), "{file}");
        assert_eq!(output.iter().filter(|line| line.contains("SmoothGrid")).count(), usize::from(wanted == "0 Air 0"), "{file}: {output:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
