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

use super::terrain::{CHUNK, Cell, voxels_on};
use crate::{
    Engine,
    value::Value,
};

/// The bytes a file of this format starts with
pub const START: [u8; 2] = [1, 5];

/// Cells along a block's side
pub const BLOCK: i32 = 32;
pub const BLOCK_CELLS: usize = (BLOCK * BLOCK * BLOCK) as usize;

/// How far out a block may be, in blocks: Roblox loads no file with one past it (rbx-dom's description; not measured)
pub const FARTHEST: i32 = 1 << 18;

/// The most chunks of cells a file may fill, one filled again counted again (own: 256 MiB of cells, eight levels of them under a
/// 4096-stud square; a few bytes can stand for a whole block)
pub const MOST: usize = 1 << 15;

/// Gives the run's Terrain the cells its place saved, once everything a project mounts is there. Bytes that are not whole, or of
/// another format, or that hold more than [`MOST`] chunks, give no cell and a warning.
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
    // (set as a script sets them, so that a later Clear sends the clients the blocks it emptied)
    if read(saved.as_bytes(), MOST, |cell, value| state.terrain.set(cell, value)).is_none() {
        drop(state);
        engine.warn("Workspace.Terrain: r-engine cannot read the voxels its file saved (SmoothGrid); not loaded".to_owned());
    }
}

/// Hands `each` every filled cell `saved` holds; None, before it hands any, when it is not such a file, ends too early or fills more
/// than `most` chunks
pub fn read(saved: &[u8], most: usize, mut each: impl FnMut(IVec3, Cell)) -> Option<()> {
    if chunks(saved)? > most {
        return None;
    }
    runs(saved, |_, block, from, to, cell| {
        for index in from as i32..to as i32 {
            each(block * BLOCK + within(index), cell);
        }
    })
}

/// How many chunks the blocks of `saved` fill cells of, from its runs alone
pub fn chunks(saved: &[u8]) -> Option<usize> {
    let (mut count, mut last, mut filled) = (0, 0, 0_u8);
    runs(saved, |nth, _, from, to, _| {
        if nth != last {
            count += filled.count_ones() as usize;
            (last, filled) = (nth, 0);
        }
        // (a chunk's cells lie in rows of 16)
        for row in from as i32 / CHUNK..=(to as i32 - 1) / CHUNK {
            let half = within(row * CHUNK) / CHUNK;
            filled |= 1 << (half.x * 4 + half.y * 2 + half.z);
        }
    })?;
    Some(count + filled.count_ones() as usize)
}

/// Where a block's cell of an index is in it
fn within(index: i32) -> IVec3 {
    IVec3::new(index % BLOCK, index / (BLOCK * BLOCK), index / BLOCK % BLOCK)
}

/// Hands `each` every run of filled cells: which of the file's blocks it is in (one given again is another), where that block is, the
/// run's first cell's index and the one after its last, and the cell. None when `saved` is not such a file, or ends too early
pub fn runs(saved: &[u8], mut each: impl FnMut(usize, IVec3, usize, usize, Cell)) -> Option<()> {
    let mut rest = saved.strip_prefix(&START)?;
    let mut block = IVec3::ZERO;
    let mut nth = 0;
    while !rest.is_empty() {
        let (place, after) = rest.split_first_chunk::<12>()?;
        rest = after;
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
                each(nth, block, at, end, Cell { material, occupancy });
            }
            at = end;
        }
        nth += 1;
    }
    Some(())
}
