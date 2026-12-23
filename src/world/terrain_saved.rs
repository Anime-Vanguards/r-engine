//! The Terrain's cells as a place file saves them: its hidden `SmoothGrid`, bytes that Roblox does not document. The format is
//! from the description that rbx-dom's pull request 444 proposes (docs/smooth-grid.md by checkraisefold, at
//! checkraisefold/rbx-dom@45cc9de5, MIT), and holds for files of our own: scenes that Studio 0.751's edit mode wrote with WriteVoxels
//! and WriteVoxelChannels and saved, compared cell by cell with what Studio reads back. A play test's server reads the cells of such
//! a file as given here (tools/parity/probes/studio_terrain_saved.luau).
//!
//! - **The file** starts with the bytes 1 and 5, and is blocks of 32³ cells from there to its end.
//! - **A block** starts with where it is, in blocks: how far its x, y and z are from the block before it (the first's from 0), three
//!   big-endian 32-bit integers with their bytes interleaved (each one's first byte, then each one's second, ...). Its cells follow in
//!   runs of like ones, x fastest, then z, then y.
//! - **A run** is a byte whose low 6 bits are the material's slot (0 Air, 1 Water, then the others as [`super::terrain::MATERIALS`]
//!   has them, 23 and up a custom one). With bit 6 the occupancy byte follows, else the cells are full. With bit 7 a byte follows with
//!   how many more cells are like it; a 0 there says that the one cell holds water too, whose occupancy byte follows.
//! - **An occupancy byte** is the one a [`Cell`] keeps.
//!
//! Not kept: the water in a cell that holds ground too, and cells of a 256th, which a [`Cell`] cannot hold. Not read: what
//! SetMaterialSlot set (the Terrain's `Materials`), so a cell of a custom slot has the slot and no material for it.
use glam::IVec3;

use super::terrain::{Cell, Voxels, voxels_on};
use crate::{
    Engine,
    value::Value,
};

/// The bytes a file of this format starts with
const START: [u8; 2] = [1, 5];

/// Cells along a block's side
const BLOCK: i32 = 32;
const BLOCK_CELLS: usize = (BLOCK * BLOCK * BLOCK) as usize;

/// How far out a block may be, in blocks: Roblox loads no file with one past it (rbx-dom's description; not measured)
const FARTHEST: i32 = 1 << 18;

/// Gives the run's Terrain the cells its place saved, once everything a project mounts is there. Bytes that are not whole, or of
/// another format, give no cell and a warning.
pub(crate) fn load(engine: &Engine) {
    if !voxels_on() {
        return;
    }
    let reflection = &engine.reflection;
    let (Some(class), Some(property)) = (reflection.class_id("Terrain"), reflection.name_id("SmoothGrid")) else { return };
    let mut state = engine.state.borrow_mut();
    let Some(terrain) = state.dom.children_of(engine.world().workspace).iter().copied().find(|&child| state.dom.at(child).class == class) else { return };
    let Some(Value::String(saved)) = state.dom.raw_get(terrain, property).cloned() else { return };
    // (the cells are the Terrain's from here on: what the file held is not kept beside them)
    crate::instance::raw_set_silent(&mut state, reflection, terrain, property, Value::Nil);
    if saved.as_bytes().is_empty() {
        return;
    }
    let mut voxels = Voxels::default();
    if read(saved.as_bytes(), |cell, value| voxels.set(cell, value)).is_none() {
        drop(state);
        engine.warn("Workspace.Terrain: r-engine cannot read the voxels its file saved (SmoothGrid); not loaded".to_owned());
    } else if let Some(cells) = voxels.copy() {
        state.terrain.receive(&cells);
    }
}

/// Hands `each` every filled cell `saved` holds; None when it is not such a file, or ends too early
fn read(saved: &[u8], mut each: impl FnMut(IVec3, Cell)) -> Option<()> {
    let mut rest = saved.strip_prefix(&START)?;
    let mut block = IVec3::ZERO;
    while !rest.is_empty() {
        let (place, runs) = rest.split_first_chunk::<12>()?;
        rest = runs;
        let axis = |at: usize| i32::from_be_bytes([place[at], place[at + 3], place[at + 6], place[at + 9]]);
        block = block.wrapping_add(IVec3::new(axis(0), axis(1), axis(2)));
        if block.min_element() < -FARTHEST || block.max_element() > FARTHEST {
            return None;
        }
        let mut next = || {
            let (&byte, after) = rest.split_first()?;
            rest = after;
            Some(byte)
        };
        let mut at = 0;
        while at < BLOCK_CELLS {
            let head = next()?;
            let material = head & 63;
            let occupancy = if head & 64 != 0 { next()? } else { 255 };
            let more = if head & 128 != 0 { next()? } else { 0 };
            if head & 128 != 0 && more == 0 {
                next()?;
            }
            let end = at + usize::from(more) + 1;
            if end > BLOCK_CELLS {
                return None;
            }
            if material != 0 && occupancy != 0 {
                for index in at as i32..end as i32 {
                    let within = IVec3::new(index % BLOCK, index / (BLOCK * BLOCK), index / BLOCK % BLOCK);
                    each(block * BLOCK + within, Cell { material, occupancy });
                }
            }
            at = end;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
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

    /// 40 cells of full Grass, over the end of a row; one of Rock at 100; Water at 9 for two; Sand at 200 with Water at 50 in it.
    /// Then, in a block at -1, 2, 300, one of Snow.
    fn saved() -> Vec<u8> {
        let mut bytes = START.to_vec();
        bytes.extend(block(3, 0, -1, &[2 | 128, 39, 8 | 64, 100, 1 | 64 | 128, 9, 1, 6 | 64 | 128, 200, 0, 50], 44));
        bytes.extend(block(-4, 2, 301, &[10], 1));
        bytes
    }

    fn cells(saved: &[u8]) -> Option<Vec<(IVec3, u8, u8)>> {
        let mut cells = Vec::new();
        read(saved, |at, cell| cells.push((at, cell.material, cell.occupancy)))?;
        Some(cells)
    }

    #[test]
    fn blocks_and_runs_are_read() {
        let cells = cells(&saved()).unwrap();
        let at = |x: i32, z: i32| IVec3::new(96 + x, 0, z - 32);
        assert_eq!(cells.len(), 45);
        assert_eq!((cells[0], cells[31], cells[32]), ((at(0, 0), 2, 255), (at(31, 0), 2, 255), (at(0, 1), 2, 255)));
        assert_eq!(cells[40..], [(at(8, 1), 8, 100), (at(9, 1), 1, 9), (at(10, 1), 1, 9), (at(11, 1), 6, 200), (IVec3::new(-32, 64, 9600), 10, 255)]);
    }

    /// Bytes that are no such file, or not all of one, are refused at any length and never read past their end.
    #[test]
    fn broken_bytes_are_refused() {
        let whole = saved();
        let first = START.len() + block(0, 0, 0, &[0; 11], 44).len();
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

    /// The cells a binary and an XML place saved are the Terrain's when scripts start; broken ones are none, and warned of.
    #[test]
    fn a_places_cells_are_the_terrains() {
        let dir = std::env::temp_dir().join(format!("r-engine-terrain-saved-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".cache")).unwrap();
        for (file, bytes, wanted) in [("place.rbxl", saved(), "44 Rock 101"), ("place.rbxlx", saved(), "44 Rock 101"), ("broken.rbxl", saved()[..20].to_vec(), "0 Air 0")] {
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
            assert_eq!(output.iter().any(|line| line.contains("SmoothGrid")), file == "broken.rbxl", "{file}: {output:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
