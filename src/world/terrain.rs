//! Terrain voxels (R_ENGINE_TERRAIN_VOXELS): the Workspace's Terrain as a sparse grid of 4-stud cells, each a material and an
//! occupancy, written by `FillBlock`, `FillBall`, `FillWedge`, `FillRegion`, `WriteVoxels` and an explosion's crater, read by
//! `ReadVoxels` and counted by `CountCells`. Nothing collides with it yet: the cells are data only.
//!
//! Every rule below gives the cells unmodified Studio 0.751 reads back one by one with ReadVoxels, in five scenes of documented
//! terrain calls recorded on a server, two sessions alike each (eng-api-2/studio-terrain-voxels: studio_terrain_voxels_fillblock,
//! _fillball, _crater and _fillwedge; eng-api-2/studio-terrain-edges: studio_terrain_count_cells_edges): in float32
//! arithmetic, all 53,497 cells those dumps hold exactly (the crater's with physics on, which explosions need).
//!
//! - **A cell** holds a material and an occupancy byte `b` (0 to 255). ReadVoxels reads `(b + 1) / 256`; an empty cell is Air
//!   and reads 0.
//! - **A fill's occupancy** at a cell is a float `v` of the cell's centre, stored as `round(v · 255)` (0.25 reads 65/256, 0.5
//!   reads 129/256; a byte of 0 fills nothing); WriteVoxels writes the nearest 256th, 1/256 at least for a value above 0.
//!   WriteVoxelChannels writes `floor(v · 255)` 256ths, a whole cell at 1, and ReadVoxelChannels reads a cell's 256ths over 255,
//!   1 at most (studio_terrain_channels, Studio 0.752, client and server alike).
//!   - FillBlock: in the block's own axes, the least of the three overlaps of the cell's span `[p − 2, p + 2]` with the block's
//!     `[−h, h]`, over 4 (rotated blocks included: yaw45, tilted).
//!   - FillBall: `(r − d) / 4 + 0.5`, d the distance from the ball's centre to the cell's.
//!   - FillWedge: the overlap along the wedge's X, measured from its top edge's corner at `+h` (the cell's X over `[−2 · h.x, 0]`:
//!     rounding ties at its X faces fall as Studio's do on a wedge rolled by π), and up its Y a staircase: the cell filled from its bottom up to the slope's
//!     height at the cell's low Z (`((p.z − 2) · h.y / h.z − (p.y − 2)) / 4`), for a cell whose centre lies within 2 studs of
//!     the wedge's Y and Z extents; past that, nothing. The wedge's full face is at +Z, its slope falls toward −Z.
//!   - FillRegion: whole cells.
//! - **A fill meets what a cell holds:** the same material keeps the larger byte; Water never replaces another material; any
//!   other material replaces the cell when its byte is at least the cell's, else leaves it. Air leaves `min(b, 255 − air)`.
//! - **A crater** (an Explosion with ExplosionType Craters and BlastPressure above 0: world/physics/events.rs) is FillBall(Air)
//!   at the explosion with radius BlastRadius, which leaves Water cells as they were (r 1 to 20, off-grid centres, rock beside
//!   water, a crater half in air).
//! - **Materials:** a material that is no terrain material (Plastic) fills Grass.
//! - **Regions** (ReadVoxels, WriteVoxels, FillRegion): the cells from `floor(min / 4)` to `floor(max / 4)`, the last one
//!   excluded, so an unaligned region is read and written (a Region3 from +1 to +9 reads two cells, its first the cell at 0).
//!
//! - **CountCells** is no count of the non-empty cells but an estimate from how full the terrain is, taken per block of 8³ cells
//!   ([`block_count`]): twice the block's mean occupancy in 256ths, each of three halvings rounded up. A full block counts its 512
//!   cells, one cell alone 2 (studio_terrain_count_blocks, Studio 0.752, client and server alike; it also gives the 282 that
//!   studio_terrain_count_cells_edges, 0.751, counts where 261 cells are not empty).
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use glam::{Affine3A, IVec3, Vec3};
use mlua::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

use super::{camera, cframe_arg, vector_arg};
use crate::{
    Engine,
    reflection::EnumItemId,
    lua::{Args, Flow, convert, none, raise, values},
    services::MethodFn,
    value::Value,
};

/// R_ENGINE_TERRAIN_VOXELS=0: Terrain holds no voxels, as before: its Fill*, ReadVoxels and WriteVoxels are not emulated, CountCells
/// returns 0 and an explosion's crater cuts nothing.
pub fn voxels_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    crate::env_track::cached(crate::env_track::Key::R_ENGINE_TERRAIN_VOXELS, &ON, |value| value != Some("0"))
}

/// A cell's side, in studs
pub(super) const CELL: f32 = 4.0;

/// The terrain materials, by the index a cell stores (0, Air, is an empty cell's)
pub(super) const MATERIALS: [&str; 23] = [
    "Air", "Water", "Grass", "Slate", "Concrete", "Brick", "Sand", "WoodPlanks", "Rock", "Glacier", "Snow", "Sandstone", "Mud",
    "Basalt", "Ground", "CrackedLava", "Asphalt", "Cobblestone", "Ice", "LeafyGrass", "Salt", "Limestone", "Pavement",
];
pub const AIR: u8 = 0;
pub const WATER: u8 = 1;
pub const GRASS: u8 = 2;

/// The most cells ReadVoxels and WriteVoxels take (measured: a region of 162³ cells, just past 2²², raises "Region is too large")
const MOST_READ: i64 = 1 << 22;

/// The most cells a fill walks: past it a fill raises "Region is too large" (not measured: a guard against filling the
/// memory; 2²⁶ cells is a 4096 × 256 × 4096-stud block)
const MOST_FILLED: i64 = 1 << 26;

/// One cell: a material (an index of [`MATERIALS`]) and its occupancy byte (0: empty, and Air)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub material: u8,
    pub occupancy: u8,
}

impl Cell {
    pub const EMPTY: Cell = Cell { material: AIR, occupancy: 0 };

    /// A cell filled to `steps` 256ths with `material`, empty at 0
    pub fn of(material: u8, steps: u16) -> Cell {
        if material == AIR || steps == 0 { Cell::EMPTY } else { Cell { material, occupancy: (steps.min(256) - 1) as u8 } }
    }

    /// Whether nothing is in it (one filled to 1/256 has the byte 0 too)
    fn is_empty(self) -> bool {
        self.material == AIR
    }

    /// How full it is in 256ths, 0 for an empty cell
    fn steps(self) -> u16 {
        if self.is_empty() { 0 } else { u16::from(self.occupancy) + 1 }
    }

    /// The occupancy ReadVoxels returns: `(b + 1) / 256`, 0 for an empty cell
    pub fn read(self) -> f64 {
        f64::from(self.steps()) / 256.0
    }
}

/// Cells along a chunk's side
pub const CHUNK: i32 = 16;
pub const CHUNK_CELLS: usize = (CHUNK * CHUNK * CHUNK) as usize;

/// A chunk's cells, shared with the copies a loopback server sent until one side writes ([`Changes`])
type Cells = Arc<[Cell; CHUNK_CELLS]>;

pub struct Chunk {
    pub cells: Cells,
    /// Its non-empty cells
    pub filled: u32,
    /// [`Voxels::version`] at its last change
    pub version: u64,
}

/// The Terrain's cells, in chunks of 16³ made when a cell in one is first filled
#[derive(Default)]
pub struct Voxels {
    pub chunks: FxHashMap<IVec3, Chunk>,
    /// Non-empty cells in all chunks
    pub filled: u64,
    /// Bumped by every change to a cell or a slot: the recorder takes the voxels again when it moves
    pub version: u64,
    /// The chunks that were emptied, each with the version it was emptied at ([`Voxels::encode_since`]); one filled again leaves
    gone: FxHashMap<IVec3, u64>,
    /// The material slots SetMaterialSlot set and ResetMaterialSlot cleared, by slot index (None: cleared)
    slots: Vec<(u8, Option<Slot>)>,
    /// The cells each TerrainRegion CopyRegion made holds, by the region's instance
    regions: FxHashMap<crate::InstanceId, Copied>,
    /// The blocks of 32³ cells ([`block`]) a cell was filled in since the last Clear, the cells emptied since too: where a server's
    /// Clear empties its clients' ([`Voxels::receive`])
    blocks: FxHashSet<IVec3>,
    /// On a loopback server, what its clients have not heard of ([`Voxels::replicate`])
    pending: Option<Box<Pending>>,
}

/// A loopback server's cells and slots as its clients last heard of them, where they changed since
#[derive(Default)]
struct Pending {
    /// [`Voxels::version`] when the changes were last taken: a chunk at or below it has not changed since
    taken: u64,
    /// Each chunk changed since, with its cells before (None: it had none)
    chunks: FxHashMap<IVec3, Option<Cells>>,
    /// The slot entries before the first slot changed since
    slots: Option<Vec<(u8, Option<Slot>)>>,
    /// The blocks a Clear since emptied
    cleared: FxHashSet<IVec3>,
    /// The frame's log holds the place these go out in
    logged: bool,
}

/// What a loopback server's client hears of the Terrain: the whole of it at the join ([`Voxels::copy`]), then a frame's changes
/// ([`Voxels::take_changes`]). Cells are shared, not copied: which of a chunk's changed is worked out where they are applied.
#[derive(Clone, Debug, Default)]
pub struct Changes {
    slots: Vec<(u8, Option<Slot>)>,
    /// The blocks a Clear emptied, before the chunks below changed
    cleared: Vec<IVec3>,
    chunks: Vec<ChunkChange>,
}

#[derive(Clone, Debug)]
struct ChunkChange {
    key: IVec3,
    was: Option<Cells>,
    /// Its cells now and how many are filled (None: none is)
    now: Option<(Cells, u32)>,
}

const _: fn() = || {
    fn send<T: Send>() {}
    send::<Changes>();
};

/// A TerrainRegion's cells: "a snapshot of Terrain retrieved from the CopyRegion method"
struct Copied {
    /// Its SizeInCells
    size: IVec3,
    /// Its cells, x-major ([`index`])
    cells: Vec<Cell>,
}

/// The material slots a voxel's material index names: "Slot 0 is Air and slot 1 is Water ... Slots 2 to 22 hold the default
/// terrain materials ... Slots 23 to 63 are free" (custom-terrain-materials guide); a cell's material index here is its slot
const SLOTS: i32 = 64;

/// A material slot as SetMaterialSlot sets it
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    /// The base material, an index of [`MATERIALS`]
    pub base: u8,
    /// The base material's Enum.Material value
    pub base_value: u16,
    /// The MaterialVariant's name, empty for none
    pub variant: String,
    /// The tint
    pub color: [f32; 3],
}

/// The block of 32³ cells a chunk is in
fn block(chunk: IVec3) -> IVec3 {
    chunk >> 1
}

fn split(cell: IVec3) -> (IVec3, usize) {
    let chunk = IVec3::new(cell.x.div_euclid(CHUNK), cell.y.div_euclid(CHUNK), cell.z.div_euclid(CHUNK));
    let at = cell - chunk * CHUNK;
    (chunk, ((at.x * CHUNK + at.y) * CHUNK + at.z) as usize)
}

/// The material of a mean of 2 × 2 × 2 cells, ordered (x, y, z) with z fastest: they are joined in twos along X, then Z, then Y. The
/// fuller of two gives its material, the farther one when they are as full; the upper one gives its when it is more than half as
/// full as the lower. Two of one material add up (Studio 0.752, 110 patterns of up to four materials, some with empty cells, client
/// and server alike: recording parity/studio_terrain_count_materials).
pub fn mean_material(mut eight: [(u32, u8); 8]) -> u8 {
    for (step, weight, nearer) in [(4, 1, &[0, 1, 2, 3][..]), (1, 1, &[0, 2]), (2, 2, &[0])] {
        for &at in nearer {
            let (near, far) = (eight[at], eight[at + step]);
            // (an empty one has no say; a filled one weighs its occupancy as it is stored, 0 to 255)
            let farther = far.0 > 0 && (near.0 == 0 || (far.0 - 1) * weight + u32::from(weight == 1) > near.0 - 1);
            let (keeps, gives) = if farther { (far, near) } else { (near, far) };
            let adds = if gives.0 > 0 && gives.1 == keeps.1 { gives.0 - 1 } else { 0 };
            eight[at] = (keeps.0 + adds, keeps.1);
        }
    }
    eight[0].1
}

/// How full one of a chunk's eight blocks of 8³ cells is, 0 to 256, as CountCells takes it: a cell's occupancy in 256ths, then three
/// times the mean of 2 × 2 × 2 of them, each rounded up. Where all eight are filled with one material, the one at (1, 0, 1) is left
/// out and the one at (1, 1, 0) counts twice (Studio 0.752, recording parity/studio_terrain_count_blocks).
fn block_count(cells: &[Cell; CHUNK_CELLS], block: usize) -> u32 {
    const CHUNK: usize = self::CHUNK as usize;
    let mut side = CHUNK / 2;
    let corner = [block >> 2, block >> 1 & 1, block & 1].map(|half| half * side);
    // (each cell, then each mean, with its material; a mean is written over places read already)
    let mut held = [(0u32, 0u8); CHUNK_CELLS / 8];
    for (at, held) in held.iter_mut().enumerate() {
        let [x, y, z] = [at / (side * side), at / side % side, at % side];
        let cell = cells[((corner[0] + x) * CHUNK + corner[1] + y) * CHUNK + corner[2] + z];
        *held = (u32::from(cell.steps()), cell.material);
    }
    while side > 1 {
        let half = side / 2;
        for at in 0..half * half * half {
            let [x, y, z] = [at / (half * half), at / half % half, at % half].map(|place| place * 2);
            let eight: [(u32, u8); 8] = std::array::from_fn(|of| held[((x + (of >> 2)) * side + y + (of >> 1 & 1)) * side + z + (of & 1)]);
            let mut sum: u32 = eight.iter().map(|one| one.0).sum();
            if eight.iter().all(|one| one.0 > 0 && one.1 == eight[0].1) {
                sum = sum + eight[6].0 - eight[5].0;
            }
            held[at] = (sum.div_ceil(8), mean_material(eight));
        }
        side = half;
    }
    held[0].0
}

impl Voxels {
    pub fn get(&self, cell: IVec3) -> Cell {
        let (chunk, at) = split(cell);
        self.chunks.get(&chunk).map_or(Cell::EMPTY, |chunk| chunk.cells[at])
    }

    pub fn set(&mut self, cell: IVec3, value: Cell) {
        // (a cell made Air is empty, whatever it held: ReplaceMaterial to Air takes it out of CountCells, Studio 0.752)
        let value = if value.is_empty() { Cell::EMPTY } else { value };
        let (key, at) = split(cell);
        let chunk = match self.chunks.get_mut(&key) {
            Some(chunk) if chunk.cells[at] == value => return,
            Some(chunk) => {
                if let Some(pending) = &mut self.pending
                    && chunk.version <= pending.taken
                {
                    pending.chunks.entry(key).or_insert_with(|| Some(chunk.cells.clone()));
                }
                chunk
            }
            None if value == Cell::EMPTY => return,
            None => {
                self.gone.remove(&key);
                self.blocks.insert(block(key));
                if let Some(pending) = &mut self.pending {
                    pending.chunks.entry(key).or_insert(None);
                }
                self.chunks.entry(key).or_insert_with(|| Chunk { cells: Arc::new([Cell::EMPTY; CHUNK_CELLS]), filled: 0, version: 0 })
            }
        };
        let was = !chunk.cells[at].is_empty();
        let is = !value.is_empty();
        self.version += 1;
        chunk.version = self.version;
        Arc::make_mut(&mut chunk.cells)[at] = value;
        if was != is {
            if is {
                chunk.filled += 1;
                self.filled += 1;
            } else {
                chunk.filled -= 1;
                self.filled -= 1;
            }
        }
        if chunk.filled == 0 {
            self.chunks.remove(&key);
            self.gone.insert(key, self.version);
        }
    }

    /// CountCells: twice [`block_count`] of every block of 8³ cells
    pub fn count(&self) -> u64 {
        let blocks = |chunk: &Chunk| (0..8).map(|at| u64::from(block_count(&chunk.cells, at))).sum::<u64>();
        2 * self.chunks.values().map(blocks).sum::<u64>()
    }

    /// Whether no cell is filled
    pub fn is_empty(&self) -> bool {
        self.filled == 0
    }

    /// Bumped by every change to a cell or a slot
    pub fn version(&self) -> u64 {
        self.version
    }

    /// A slot's setting: None when it was never set or was cleared last
    pub fn slot(&self, index: u8) -> Option<&Slot> {
        self.slots.iter().find(|(at, _)| *at == index).and_then(|(_, slot)| slot.as_ref())
    }

    /// Whether a voxel may take the slot: Air's 0, a default material's 2 to 22 unless cleared, a free one once set
    pub fn slot_written(&self, index: u8) -> bool {
        let entry = self.slots.iter().find(|(at, _)| *at == index).map(|(_, slot)| slot.is_some());
        match index {
            0 => true,
            2..=22 => entry != Some(false),
            23..=63 => entry == Some(true),
            _ => false,
        }
    }

    /// Sets a slot (`Some`) or clears it (`None`)
    pub fn set_slot(&mut self, index: u8, slot: Option<Slot>) {
        self.version += 1;
        if let Some(pending) = &mut self.pending {
            pending.slots.get_or_insert_with(|| self.slots.clone());
        }
        match self.slots.iter_mut().find(|(at, _)| *at == index) {
            Some((_, held)) => *held = slot,
            None => {
                self.slots.push((index, slot));
                self.slots.sort_unstable_by_key(|(at, _)| *at);
            }
        }
    }

    /// Clear: "removing all material and occupancy data from every voxel"
    pub fn clear(&mut self) {
        if self.filled > 0 {
            self.version += 1;
        }
        let version = self.version;
        self.gone.extend(self.chunks.drain().map(|(key, _)| (key, version)));
        if let Some(pending) = &mut self.pending {
            pending.cleared.extend(self.blocks.iter());
        }
        self.blocks.clear();
        self.filled = 0;
    }

    /// A loopback server's clients hear of every change from now on ([`Voxels::take_changes`])
    pub fn replicate(&mut self) {
        self.pending = Some(Box::new(Pending { taken: self.version, ..Pending::default() }));
    }

    /// Whether this is the first change since the last were taken, which the frame's log takes its place for. Asked once a change.
    fn first_change(&mut self) -> bool {
        self.pending.as_mut().is_some_and(|pending| (!pending.chunks.is_empty() || pending.slots.is_some() || !pending.cleared.is_empty()) && !std::mem::replace(&mut pending.logged, true))
    }

    /// Everything there is, as a joining client takes it: the chunks' cells shared, so a large terrain costs its chunks and not its
    /// cells. None for a Terrain with no cell and no slot set.
    pub fn copy(&self) -> Option<Box<Changes>> {
        if self.chunks.is_empty() && self.slots.is_empty() {
            return None;
        }
        let chunks = self.chunks.iter().map(|(&key, chunk)| ChunkChange { key, was: None, now: Some((chunk.cells.clone(), chunk.filled)) }).collect();
        Some(Box::new(Changes { slots: self.slots.clone(), cleared: Vec::new(), chunks }))
    }

    /// What changed since the changes were last taken (or [`Voxels::replicate`]), each chunk as it was and as it is now; None when
    /// nothing did, or what did is back as it was with no cell
    pub fn take_changes(&mut self) -> Option<Box<Changes>> {
        let pending = self.pending.as_mut()?;
        let Pending { chunks, slots, cleared, .. } = std::mem::replace(&mut **pending, Pending { taken: self.version, ..Pending::default() });
        let chunks: Vec<ChunkChange> = chunks
            .into_iter()
            // (a block cleared since starts from nothing)
            .map(|(key, was)| ChunkChange { key, was: was.filter(|_| !cleared.contains(&block(key))), now: self.chunks.get(&key).map(|chunk| (chunk.cells.clone(), chunk.filled)) })
            .filter(|change| change.was.is_some() || change.now.is_some())
            .collect();
        let slots: Vec<_> = slots.map_or_else(Vec::new, |was| self.slots.iter().filter(|entry| !was.contains(entry)).cloned().collect());
        (!chunks.is_empty() || !slots.is_empty() || !cleared.is_empty()).then(|| Box::new(Changes { slots, cleared: cleared.into_iter().collect(), chunks }))
    }

    /// A server's changes on its client: the cells that changed there, one by one, so a cell the client wrote itself stays until the
    /// server changes that cell. Measured, a 0.751 Studio play test's server and client, three sessions
    /// (tools/parity/probes/loopback/studio_terrain_replicates.luau): a client's own cells 1 to 64 cells from one the server fills
    /// all stay, and cells it erased stay erased. A server's Clear empties the client's own cells too, in every 32³ block the server
    /// has filled a cell in, one it emptied since included, and nowhere else; Air filled over nothing is no such cell (three sessions
    /// alike, studio_terrain_emptied_replicates.luau: which cells go along the axes, and the 2168 the client counts then). Own: a Clear forgets the blocks, so a second one
    /// right after it empties nothing. A chunk the client holds as the server did takes the server's whole.
    pub fn receive(&mut self, changes: &Changes) {
        for (index, slot) in &changes.slots {
            self.set_slot(*index, slot.clone());
        }
        for corner in &changes.cleared {
            for at in 0..8 {
                let key = *corner * 2 + IVec3::new(at >> 2, at >> 1 & 1, at & 1);
                if let Some(chunk) = self.chunks.remove(&key) {
                    self.version += 1;
                    self.filled -= u64::from(chunk.filled);
                    self.gone.insert(key, self.version);
                }
            }
        }
        self.chunks.reserve(changes.chunks.len());
        for ChunkChange { key, was, now } in &changes.chunks {
            let same = match (self.chunks.get(key), was) {
                (None, None) => true,
                (Some(held), Some(was)) => Arc::ptr_eq(&held.cells, was),
                _ => false,
            };
            if same && self.pending.is_none() {
                self.version += 1;
                let held = match now {
                    Some((cells, filled)) => {
                        self.gone.remove(key);
                        self.filled += u64::from(*filled);
                        self.chunks.insert(*key, Chunk { cells: cells.clone(), filled: *filled, version: self.version })
                    }
                    None => {
                        self.gone.insert(*key, self.version);
                        self.chunks.remove(key)
                    }
                };
                self.filled -= held.map_or(0, |held| u64::from(held.filled));
                continue;
            }
            let corner = *key * CHUNK;
            for at in 0..CHUNK_CELLS {
                let before = was.as_ref().map_or(Cell::EMPTY, |cells| cells[at]);
                let after = now.as_ref().map_or(Cell::EMPTY, |(cells, _)| cells[at]);
                if before != after {
                    let at = at as i32;
                    self.set(corner + IVec3::new(at / (CHUNK * CHUNK), at / CHUNK % CHUNK, at % CHUNK), after);
                }
            }
        }
    }

    /// ReplaceMaterial: every non-empty cell from `lo` to `hi` holding `from` takes `to`, its occupancy kept
    pub fn replace(&mut self, lo: IVec3, hi: IVec3, from: u8, to: u8) {
        let (first, last) = (split(lo).0, split(hi).0);
        let mut held: Vec<IVec3> = self.chunks.keys().copied().filter(|key| key.cmpge(first).all() && key.cmple(last).all()).collect();
        held.sort_unstable_by_key(|key| (key.x, key.y, key.z));
        for key in held {
            let from_cell = (key * CHUNK).max(lo);
            let to_cell = (key * CHUNK + IVec3::splat(CHUNK - 1)).min(hi);
            for x in from_cell.x..=to_cell.x {
                for y in from_cell.y..=to_cell.y {
                    for z in from_cell.z..=to_cell.z {
                        let at = IVec3::new(x, y, z);
                        let cell = self.get(at);
                        if !cell.is_empty() && cell.material == from {
                            self.set(at, Cell { material: to, ..cell });
                        }
                    }
                }
            }
        }
    }

    /// The cells in r-object's `RVoxels` format (r-object scene/terrain.rs `Voxels::encode`), which r-object draws: `RTV1`, a u8
    /// count of slot entries (each the u8 slot, the u16 base Enum.Material value, the tint's three bytes, a u8 1 when cleared,
    /// and the variant's name as a u8 length and its bytes), then each chunk of 16³ cells (sorted) as three i32 chunk
    /// coordinates and runs of a u16 length, the u8 slot (a cell's material index here is its slot: Air 0, Water 1, then the
    /// default materials), the u8 solid occupancy and the u8 liquid occupancy, all little-endian
    pub fn encode(&self) -> Vec<u8> {
        self.encode_chunks(self.chunks.keys().copied().collect())
    }

    /// What changed after [`Voxels::version`] was `version`, in [`Voxels::encode`]'s format: every slot entry, and the chunks with a
    /// cell changed since, each whole (one emptied since is there with no filled cell). From version 0, all of it.
    pub fn encode_since(&self, version: u64) -> Vec<u8> {
        let changed = self.chunks.iter().filter(|(_, chunk)| chunk.version > version).map(|(&key, _)| key);
        let gone = self.gone.iter().filter(|&(_, &at)| version > 0 && at > version).map(|(&key, _)| key);
        self.encode_chunks(changed.chain(gone).collect())
    }

    fn encode_chunks(&self, mut keys: Vec<IVec3>) -> Vec<u8> {
        let mut out = b"RTV1".to_vec();
        out.push(self.slots.len() as u8);
        for (index, slot) in &self.slots {
            out.push(*index);
            let (base, color, variant) = match slot {
                Some(slot) => (slot.base_value, slot.color.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8), slot.variant.as_bytes()),
                None => (0, [0; 3], &b""[..]),
            };
            out.extend_from_slice(&base.to_le_bytes());
            out.extend_from_slice(&color);
            out.push(u8::from(slot.is_none()));
            let name = &variant[..variant.len().min(255)];
            out.push(name.len() as u8);
            out.extend_from_slice(name);
        }
        keys.sort_unstable_by_key(|key| (key.x, key.y, key.z));
        out.extend_from_slice(&(keys.len() as u32).to_le_bytes());
        for key in keys {
            for coordinate in [key.x, key.y, key.z] {
                out.extend_from_slice(&coordinate.to_le_bytes());
            }
            let Some(Chunk { cells, .. }) = self.chunks.get(&key) else {
                out.extend_from_slice(&(CHUNK_CELLS as u16).to_le_bytes());
                out.extend_from_slice(&[AIR, 0, 0]);
                continue;
            };
            let mut at = 0;
            while at < CHUNK_CELLS {
                let cell = cells[at];
                let run = cells[at..].iter().take_while(|&&other| other == cell).count();
                out.extend_from_slice(&(run as u16).to_le_bytes());
                out.extend_from_slice(&[cell.material, cell.occupancy, 0]);
                at += run;
            }
        }
        out
    }

    /// Fills every cell from `lo` to `hi` (both included) with `fill` at the occupancy `occupancy` gives the cell's centre.
    /// Air and a crater only empty cells, so they walk the chunks that hold some within the range, and no other cell.
    fn fill(&mut self, lo: IVec3, hi: IVec3, fill: Fill, occupancy: impl Fn(Vec3) -> f32) {
        if matches!(fill, Fill::Air | Fill::Crater) {
            let (first, last) = (split(lo).0, split(hi).0);
            let mut held: Vec<IVec3> =
                self.chunks.keys().copied().filter(|key| key.cmpge(first).all() && key.cmple(last).all()).collect();
            held.sort_unstable_by_key(|key| (key.x, key.y, key.z));
            for key in held {
                let from = (key * CHUNK).max(lo);
                let to = (key * CHUNK + IVec3::splat(CHUNK - 1)).min(hi);
                self.fill_cells_of(from, to, fill, &occupancy);
            }
            return;
        }
        self.fill_cells_of(lo, hi, fill, &occupancy);
    }

    fn fill_cells_of(&mut self, lo: IVec3, hi: IVec3, fill: Fill, occupancy: &impl Fn(Vec3) -> f32) {
        for x in lo.x..=hi.x {
            for y in lo.y..=hi.y {
                for z in lo.z..=hi.z {
                    let cell = IVec3::new(x, y, z);
                    let byte = fill_byte(occupancy(centre(cell)));
                    if byte == 0 {
                        continue;
                    }
                    let old = self.get(cell);
                    let new = merge(old, fill, byte);
                    if new != old {
                        self.set(cell, new);
                    }
                }
            }
        }
    }

    pub fn fill_block(&mut self, frame: &Affine3A, size: Vec3, material: u8) {
        let (lo, hi) = oriented_cells(frame, size * 0.5);
        let axes = axes(frame);
        let position = Vec3::from(frame.translation);
        self.fill(lo, hi, Fill::of(material), |c| block_occupancy(local(c, position, &axes), size));
    }

    pub fn fill_ball(&mut self, centre: Vec3, radius: f32, material: u8) {
        self.ball(centre, radius, Fill::of(material));
    }

    fn ball(&mut self, centre: Vec3, radius: f32, fill: Fill) {
        let (lo, hi) = cells_between(centre - Vec3::splat(radius), centre + Vec3::splat(radius));
        self.fill(lo, hi, fill, |c| ball_occupancy(c, centre, radius));
    }

    pub fn fill_wedge(&mut self, frame: &Affine3A, size: Vec3, material: u8) {
        let (lo, hi) = oriented_cells(frame, size * 0.5);
        let axes = axes(frame);
        let position = Vec3::from(frame.translation);
        // Studio measures the wedge's X from its top edge's corner, which breaks rounding ties at its X faces its own way
        // (studio_terrain_voxels_fillwedge upside-down)
        let corner = frame.transform_point3(size * 0.5);
        self.fill(lo, hi, Fill::of(material), |c| wedge_occupancy(local(c, position, &axes), local(c, corner, &axes)[0], size));
    }

    /// FillCylinder: `height` along the frame's Y axis (the reference names no axis: own), its round side falling off as a ball's
    /// surface does and its flat ends as a block's faces do (own)
    pub fn fill_cylinder(&mut self, frame: &Affine3A, height: f32, radius: f32, material: u8) {
        let (lo, hi) = oriented_cells(frame, Vec3::new(radius, height * 0.5, radius));
        let axes = axes(frame);
        let position = Vec3::from(frame.translation);
        self.fill(lo, hi, Fill::of(material), |c| cylinder_occupancy(local(c, position, &axes), height, radius));
    }

    /// An explosion's crater: FillBall(Air) that leaves Water
    pub fn crater(&mut self, centre: Vec3, radius: f32) {
        self.ball(centre, radius, Fill::Crater);
    }

    /// FillRegion: whole cells
    pub fn fill_cells(&mut self, lo: IVec3, count: IVec3, material: u8) {
        if count.cmple(IVec3::ZERO).any() {
            return;
        }
        self.fill(lo, lo + count - IVec3::ONE, Fill::of(material), |_| 1.0);
    }
}

/// What a fill writes: a material, Air (which cuts), or a crater (Air that leaves Water)
#[derive(Clone, Copy)]
pub enum Fill {
    Material(u8),
    Air,
    Crater,
}

impl Fill {
    fn of(material: u8) -> Fill {
        if material == AIR { Fill::Air } else { Fill::Material(material) }
    }
}

/// A fill of `byte` meeting the cell `old` (the module's notes)
pub fn merge(old: Cell, fill: Fill, byte: u8) -> Cell {
    match fill {
        Fill::Crater if old.material == WATER => old,
        Fill::Air | Fill::Crater if byte == 255 => Cell::EMPTY,
        Fill::Air | Fill::Crater => Cell { material: old.material, occupancy: old.occupancy.min(255 - byte) },
        Fill::Material(material) => {
            if old.is_empty() {
                Cell { material, occupancy: byte }
            } else if old.material == material {
                Cell { material, occupancy: old.occupancy.max(byte) }
            } else if material == WATER || byte < old.occupancy {
                old
            } else {
                Cell { material, occupancy: byte }
            }
        }
    }
}

/// A fill's occupancy as a cell stores it: `round(v · 255)`, 0 to 255
pub fn fill_byte(value: f32) -> u8 {
    if value.is_nan() || value <= 0.0 {
        0
    } else if value >= 1.0 {
        255
    } else {
        (value * 255.0 + 0.5).floor() as u8
    }
}

/// WriteVoxels' occupancy in 256ths: the nearest, and 1 at least for a value above 0
pub fn written_steps(value: f32) -> u16 {
    if value.is_nan() || value <= 0.0 { 0 } else { (value.min(1.0) * 256.0).round().max(1.0) as u16 }
}

fn centre(cell: IVec3) -> Vec3 {
    cell.as_vec3() * CELL + Vec3::splat(CELL / 2.0)
}

/// The frame's axes (its right, up and back vectors)
fn axes(frame: &Affine3A) -> [Vec3; 3] {
    [Vec3::from(frame.matrix3.x_axis), Vec3::from(frame.matrix3.y_axis), Vec3::from(frame.matrix3.z_axis)]
}

/// A point in the frame's own axes, as Studio's float32 arithmetic gives it: each axis's dot product with the offset from the
/// frame's position, summed from x to z (another order breaks the rounding ties of studio_terrain_voxels_fillwedge's rolled wedge
/// otherwise)
fn local(point: Vec3, position: Vec3, axes: &[Vec3; 3]) -> [f32; 3] {
    let d = point - position;
    axes.map(|a| a.x * d.x + a.y * d.y + a.z * d.z)
}

/// The share of a cell's span `[p − 2, p + 2]` inside `[−h, h]`
fn overlap(p: f32, half: f32) -> f32 {
    overlap_between(p, -half, half)
}

/// The share of a cell's span `[p − 2, p + 2]` inside `[low, high]`
fn overlap_between(p: f32, low: f32, high: f32) -> f32 {
    let inside = (p + 2.0).min(high) - (p - 2.0).max(low);
    if inside <= 0.0 {
        0.0
    } else if inside >= CELL {
        1.0
    } else {
        inside / CELL
    }
}

fn block_occupancy(p: [f32; 3], size: Vec3) -> f32 {
    let half = size * 0.5;
    overlap(p[0], half.x).min(overlap(p[1], half.y)).min(overlap(p[2], half.z))
}

fn ball_occupancy(cell: Vec3, centre: Vec3, radius: f32) -> f32 {
    let d = cell - centre;
    let distance = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
    (radius - distance) / CELL + 0.5
}

fn cylinder_occupancy(p: [f32; 3], height: f32, radius: f32) -> f32 {
    let side = (radius - p[0].hypot(p[2])) / CELL + 0.5;
    side.min(overlap(p[1], height * 0.5))
}

/// `p` the cell's centre in the wedge's axes, `x` its X from the corner at `+size / 2`
fn wedge_occupancy(p: [f32; 3], x: f32, size: Vec3) -> f32 {
    let half = size * 0.5;
    // (a NaN coordinate is outside)
    let near = p[1].abs() < half.y + 2.0 && p[2].abs() < half.z + 2.0;
    if !near {
        return 0.0;
    }
    let top = (p[2] - 2.0) * half.y / half.z;
    let slope = (top - (p[1] - 2.0)) / CELL;
    overlap_between(x, -size.x, 0.0).min(slope.clamp(0.0, 1.0))
}

/// The cells a box of half-size `half` in `frame` reaches: its world bounds, out to whole cells
fn oriented_cells(frame: &Affine3A, half: Vec3) -> (IVec3, IVec3) {
    let m = frame.matrix3;
    let reach = Vec3::from(m.x_axis).abs() * half.x + Vec3::from(m.y_axis).abs() * half.y + Vec3::from(m.z_axis).abs() * half.z;
    let position = Vec3::from(frame.translation);
    cells_between(position - reach, position + reach)
}

/// The cells a world box from `low` to `high` meets (indices saturate at i32's ends)
fn cells_between(low: Vec3, high: Vec3) -> (IVec3, IVec3) {
    let past = (high / CELL).ceil().as_ivec3();
    ((low / CELL).floor().as_ivec3(), IVec3::new(past.x.saturating_sub(1), past.y.saturating_sub(1), past.z.saturating_sub(1)))
}

/// A region's first cell and its cell counts (the module's notes), None past `most` cells (a flat region counts each axis
/// as at least one, since its planes are still made)
fn region_cells(min: Vec3, max: Vec3, most: i64) -> Option<(IVec3, IVec3)> {
    let lo = (min / CELL).floor().as_ivec3();
    let hi = (max / CELL).floor().as_ivec3();
    let count = [span(lo.x, hi.x), span(lo.y, hi.y), span(lo.z, hi.z)];
    if count[0].max(1).saturating_mul(count[1].max(1)).saturating_mul(count[2].max(1)) > most {
        return None;
    }
    let count = count.map(|c| c.min(i64::from(i32::MAX)) as i32);
    Some((lo, IVec3::new(count[0], count[1], count[2])))
}

/// Cells from `lo` to `hi`, `hi` excluded, none when `hi` is not past `lo` (cell indices saturate at i32's ends)
fn span(lo: i32, hi: i32) -> i64 {
    (i64::from(hi) - i64::from(lo)).max(0)
}

fn cell_total(count: IVec3) -> i64 {
    i64::from(count.x) * i64::from(count.y) * i64::from(count.z)
}

/// The Terrain materials' enum items, both ways
struct Materials {
    items: Vec<EnumItemId>,
    index: FxHashMap<EnumItemId, u8>,
}

impl Materials {
    fn of(engine: &Engine) -> Option<Materials> {
        let mut items = Vec::with_capacity(MATERIALS.len());
        let mut index = FxHashMap::default();
        for (at, name) in MATERIALS.iter().enumerate() {
            let item = engine.reflection.enum_item("Material", name)?;
            items.push(item);
            index.insert(item, at as u8);
        }
        Some(Materials { items, index })
    }

    /// A material's cell index: a material that is no terrain material fills Grass (measured: Plastic)
    fn cell(&self, item: EnumItemId) -> u8 {
        self.index.get(&item).copied().unwrap_or(GRASS)
    }
}

fn store(engine: &Engine) -> std::cell::RefMut<'_, Voxels> {
    std::cell::RefMut::map(engine.state.borrow_mut(), |state| &mut state.terrain)
}

/// A script's or the engine's change of the cells or slots. On a loopback server the first since the frame's last flush logs its
/// place among the frame's changes, which the flush sends all of them in (loopback/replicate.rs).
fn edit<T>(engine: &Engine, write: impl FnOnce(&mut Voxels) -> T) -> T {
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let done = write(&mut state.terrain);
    if let Some(log) = state.loopback_log.as_mut()
        && state.terrain.first_change()
    {
        log.push(crate::loopback::replicate::Change::Terrain);
    }
    done
}

/// The filled cells of the column at (x, z) between two heights, from the lowest up: where each begins, where what fills it ends (its
/// occupancy's share of the cell) and its material's name, a slot's base material for a slot of the place's own (world/navigation.rs)
pub(super) fn column(engine: &Engine, x: f32, z: f32, low: f32, high: f32) -> Vec<(f32, f32, &'static str)> {
    let voxels = store(engine);
    if voxels.is_empty() {
        return Vec::new();
    }
    let at = |value: f32| (value / CELL).floor() as i32;
    (at(low)..=at(high))
        .filter_map(|y| {
            let cell = voxels.get(IVec3::new(at(x), y, at(z)));
            if cell.is_empty() {
                return None;
            }
            let base = voxels.slot(cell.material).map_or(cell.material, |slot| slot.base);
            let bottom = y as f32 * CELL;
            Some((bottom, bottom + cell.read() as f32 * CELL, MATERIALS.get(base as usize).copied().unwrap_or("Grass")))
        })
        .collect()
}

/// The voxels' version ([`Voxels::version`])
pub(super) fn version(engine: &Engine) -> u64 {
    store(engine).version()
}

/// An explosion's crater in the Terrain's cells (world/mod.rs excavate_explosion_crater)
pub fn crater(engine: &Engine, centre: Vec3, radius: f32) {
    if !voxels_on() || !centre.is_finite() || !radius.is_finite() {
        return;
    }
    edit(engine, |voxels| voxels.crater(centre, radius));
}

/// A typed argument the way reflection casts it: nil "Argument N missing or nil", else "Unable to cast <value> to <type>"
fn typed<T>(engine: &Engine, args: &Args, at: usize, kind: &str, read: impl Fn(&LuaValue) -> Option<T>) -> Result<T, Flow> {
    let value = args.get(at);
    if value.is_nil() {
        return raise(format!("Argument {at} missing or nil"));
    }
    match read(value) {
        Some(found) => Ok(found),
        None => raise(format!("Unable to cast {} to {kind}", camera::cast_name(engine, value))),
    }
}

fn region_of(value: &LuaValue) -> Option<(Vec3, Vec3)> {
    let LuaValue::UserData(ud) = value else { return None };
    let region = ud.borrow::<lune_roblox::datatypes::types::Region3>().ok()?;
    let region = rbx_dom_weak::types::Region3::from(*region);
    Some((Vec3::new(region.min.x, region.min.y, region.min.z), Vec3::new(region.max.x, region.max.y, region.max.z)))
}

/// ReadVoxels' and WriteVoxels' region and resolution, read from the first to the last: a region that is no Region3 and a
/// resolution that is no number are missing ("Argument 2 missing or nil" for "4", measured), a resolution but 4 raises
/// "Resolution has to be 4" (2, 8, 0 and 4.5 measured)
fn voxel_region(args: &Args) -> Result<(IVec3, IVec3), Flow> {
    let Some((min, max)) = region_of(args.get(1)) else { return raise("Argument 1 missing or nil") };
    let resolution = match args.get(2) {
        LuaValue::Number(number) => *number,
        LuaValue::Integer(number) => *number as f64,
        _ => return raise("Argument 2 missing or nil"),
    };
    if resolution != 4.0 {
        return raise("Resolution has to be 4");
    }
    match region_cells(min, max, MOST_READ) {
        Some(cells) => Ok(cells),
        None => raise("Region is too large"),
    }
}

/// The extents of a fill: none past 0 raises "Extents cannot be empty" (measured: a zero or negative size, radius 0 or −4)
fn extents(size: Vec3) -> Result<(), Flow> {
    if !(size.cmpgt(Vec3::ZERO).all()) {
        return raise("Extents cannot be empty");
    }
    Ok(())
}

/// The cells from `lo` to `hi`, both included, no more than [`MOST_FILLED`]
fn fill_guard(lo: IVec3, hi: IVec3) -> Result<(), Flow> {
    let count = [span(lo.x, hi.x) + 1, span(lo.y, hi.y) + 1, span(lo.z, hi.z) + 1];
    if count[0].saturating_mul(count[1]).saturating_mul(count[2]) > MOST_FILLED {
        return raise("Region is too large");
    }
    Ok(())
}

/// An array argument of WriteVoxels at one level: a table of `length` entries, else "Bad argument <name> to 'WriteVoxels'
/// (<shape> expected)" (measured: a 2×2×2 materials table for a 3×2×2 region, "(3x2x2 array expected)"; an occupancy row one
/// short, "Bad argument occupancy[2][2] to 'WriteVoxels' (2-element array expected)")
fn array_of(value: &LuaValue, length: i32, name: &str, shape: &str, method: &str) -> Result<LuaTable, Flow> {
    match value {
        LuaValue::Table(table) if table.raw_len() == length as usize => Ok(table.clone()),
        _ => raise(format!("Bad argument {name} to '{method}' ({shape} expected)")),
    }
}

/// Each `[x][y][z]` entry of a WriteVoxels (or WriteVoxelChannels: `method`) array, its shape checked level by level
fn entries(value: &LuaValue, name: &str, method: &str, count: IVec3, mut each: impl FnMut(IVec3, LuaValue) -> Result<(), Flow>) -> Result<(), Flow> {
    let top = array_of(value, count.x, name, &format!("{}x{}x{} array", count.x, count.y, count.z), method)?;
    for x in 1..=count.x {
        let plane = array_of(&top.raw_get(x)?, count.y, &format!("{name}[{x}]"), &format!("{}x{} array", count.y, count.z), method)?;
        for y in 1..=count.y {
            let line = array_of(&plane.raw_get(y)?, count.z, &format!("{name}[{x}][{y}]"), &format!("{}-element array", count.z), method)?;
            for z in 1..=count.z {
                each(IVec3::new(x - 1, y - 1, z - 1), line.raw_get(z)?)?;
            }
        }
    }
    Ok(())
}

fn index(at: IVec3, count: IVec3) -> usize {
    ((at.x * count.y + at.y) * count.z + at.z) as usize
}

fn read_voxels(lua: &Lua, engine: &Engine, materials: &Materials, args: &Args) -> Result<LuaMultiValue, Flow> {
    let (lo, count) = voxel_region(args)?;
    let items = materials.items.iter().map(|&item| crate::lua::enum_item_value(lua, engine, item)).collect::<LuaResult<Vec<_>>>()?;
    let size = LuaValue::Vector(mlua::Vector::new(count.x as f32, count.y as f32, count.z as f32));
    let material_table = lua.create_table()?;
    let occupancy_table = lua.create_table()?;
    let voxels = &engine.state.borrow().terrain;
    for x in 0..count.x {
        let material_plane = lua.create_table()?;
        let occupancy_plane = lua.create_table()?;
        for y in 0..count.y {
            let material_line = lua.create_table()?;
            let occupancy_line = lua.create_table()?;
            for z in 0..count.z {
                let cell = voxels.get(lo + IVec3::new(x, y, z));
                // "The SolidMaterial channel and ReadVoxels report every custom material as Grass" (custom-terrain-materials guide)
                material_line.raw_set(z + 1, items.get(usize::from(cell.material)).unwrap_or(&items[usize::from(GRASS)]).clone())?;
                occupancy_line.raw_set(z + 1, cell.read())?;
            }
            material_plane.raw_set(y + 1, material_line)?;
            occupancy_plane.raw_set(y + 1, occupancy_line)?;
        }
        material_table.raw_set(x + 1, material_plane)?;
        occupancy_table.raw_set(x + 1, occupancy_plane)?;
    }
    material_table.raw_set("Size", size.clone())?;
    occupancy_table.raw_set("Size", size)?;
    Ok(values([LuaValue::Table(material_table), LuaValue::Table(occupancy_table)]))
}

/// WriteVoxels: each cell set to its entry, Air or an occupancy that stores 0 leaving it empty; the arrays are checked whole
/// before any cell is written
fn write_voxels(engine: &Engine, materials: &Materials, args: &Args) -> Result<LuaMultiValue, Flow> {
    let (lo, count) = voxel_region(args)?;
    let total = cell_total(count) as usize;
    let mut cells = vec![Cell::EMPTY; total];
    entries(args.get(3), "materials", "WriteVoxels", count, |at, value| {
        let item = match &value {
            LuaValue::UserData(ud) => ud.borrow::<crate::lua::types::LEnumItem>().ok().map(|item| item.0),
            _ => None,
        };
        match item {
            Some(item) if engine.reflection.enum_item_type_name(item) == "Material" => {
                cells[index(at, count)].material = materials.cell(item);
                Ok(())
            }
            // (not measured: an entry that is no Material)
            _ => raise("Bad argument materials to 'WriteVoxels' (Material expected)"),
        }
    })?;
    entries(args.get(4), "occupancy", "WriteVoxels", count, |at, value| {
        let number = match value {
            LuaValue::Number(number) => number,
            LuaValue::Integer(number) => number as f64,
            // (not measured: an entry that is no number)
            _ => return raise("Bad argument occupancy to 'WriteVoxels' (number expected)"),
        };
        let cell = &mut cells[index(at, count)];
        *cell = Cell::of(cell.material, written_steps(number as f32));
        Ok(())
    })?;
    edit(engine, |voxels| {
        for x in 0..count.x {
            for y in 0..count.y {
                for z in 0..count.z {
                    let at = IVec3::new(x, y, z);
                    let cell = cells[index(at, count)];
                    voxels.set(lo + at, cell);
                }
            }
        }
    });
    Ok(none())
}

/// ReadVoxelChannels' and WriteVoxelChannels' region: "The `region` must be aligned to the voxel grid, `resolution` must be
/// `4`, and the region cannot exceed 4,194,304 voxels" (the messages are ReplaceMaterial's)
fn aligned_region(lua: &Lua, engine: &Engine, args: &Args) -> Result<(IVec3, IVec3), Flow> {
    let (min, max) = typed(engine, args, 1, "Region3", region_of)?;
    let resolution = camera::float_argument(lua, engine, args, 2)?;
    if resolution != 4.0 {
        return raise("Resolution has to be 4");
    }
    if (min / CELL).fract().abs().max_element() > 1e-4 || (max / CELL).fract().abs().max_element() > 1e-4 {
        return raise("Region has to be aligned to the grid");
    }
    let lo = (min / CELL).round().as_ivec3();
    let count = ((max / CELL).round().as_ivec3() - lo).max(IVec3::ZERO);
    if cell_total(count) > MOST_READ {
        return raise("Region is too large");
    }
    Ok((lo, count))
}

/// The voxel channels: "`SolidMaterial` or `SolidMaterialIndex`, `SolidOccupancy`, and/or `LiquidOccupancy`"
#[derive(Clone, Copy, PartialEq, Eq)]
enum Channel {
    SolidMaterial,
    SolidMaterialIndex,
    SolidOccupancy,
    LiquidOccupancy,
}

const CHANNELS: [(&str, Channel); 4] = [
    ("SolidMaterial", Channel::SolidMaterial),
    ("SolidMaterialIndex", Channel::SolidMaterialIndex),
    ("SolidOccupancy", Channel::SolidOccupancy),
    ("LiquidOccupancy", Channel::LiquidOccupancy),
];

/// A cell as its channels: its slot, and its solid and its liquid occupancy in 256ths. A cell here holds one material, so water
/// (the Water material) is liquid with no solid, and a cell with both keeps its solid (own: the liquid under solid terrain is
/// not kept)
fn split_cell(cell: Cell) -> (u8, u16, u16) {
    match cell.material {
        WATER => (AIR, 0, cell.steps()),
        material => (material, cell.steps(), 0),
    }
}

fn join_cell(slot: u8, solid: u16, liquid: u16) -> Cell {
    if slot != AIR && slot != WATER && solid > 0 { Cell::of(slot, solid) } else { Cell::of(WATER, liquid) }
}

/// An occupancy in 256ths as ReadVoxelChannels reads it: over 255, and 1 at most (ReadVoxels reads 256ths)
pub fn channel_occupancy(steps: u16) -> f64 {
    f64::from(steps.min(255)) / 255.0
}

/// WriteVoxelChannels' occupancy in 256ths: `floor(v · 255)`, and the whole cell at 1
pub fn channel_steps(value: f32) -> u16 {
    if value.is_nan() || value <= 0.0 {
        0
    } else if value >= 1.0 {
        256
    } else {
        (value * 255.0).floor() as u16
    }
}

/// Terrain:ReadVoxelChannels(region, resolution, channelIds): "returns a dictionary keyed by channel ID", each a 3D array;
/// SolidMaterial reads water as Air ("a voxel that contains water will have a value of LiquidOccupancy") and custom materials
/// as Grass
fn read_voxel_channels(lua: &Lua, engine: &Engine, materials: &Materials, args: &Args) -> Result<LuaMultiValue, Flow> {
    let (lo, count) = aligned_region(lua, engine, args)?;
    let LuaValue::Table(ids) = args.get(3) else { return raise("Argument 3 missing or nil") };
    let mut wanted = Vec::new();
    for at in 1..=ids.raw_len() {
        let id: LuaValue = ids.raw_get(at)?;
        let name = match &id {
            LuaValue::String(text) => text.to_string_lossy().to_string(),
            _ => String::new(),
        };
        match CHANNELS.iter().find(|(known, _)| *known == name) {
            Some(&(known, channel)) => wanted.push((known, channel)),
            None => return raise(format!("Unknown voxel channel {name}")),
        }
    }
    let items = materials.items.iter().map(|&item| crate::lua::enum_item_value(lua, engine, item)).collect::<LuaResult<Vec<_>>>()?;
    let result = lua.create_table()?;
    let voxels = &engine.state.borrow().terrain;
    for (name, channel) in wanted {
        let top = lua.create_table()?;
        for x in 0..count.x {
            let plane = lua.create_table()?;
            for y in 0..count.y {
                let line = lua.create_table()?;
                for z in 0..count.z {
                    let (slot, solid, liquid) = split_cell(voxels.get(lo + IVec3::new(x, y, z)));
                    let value = match channel {
                        Channel::SolidMaterial => items.get(usize::from(slot)).unwrap_or(&items[usize::from(GRASS)]).clone(),
                        Channel::SolidMaterialIndex => LuaValue::Number(f64::from(slot)),
                        Channel::SolidOccupancy => LuaValue::Number(channel_occupancy(solid)),
                        Channel::LiquidOccupancy => LuaValue::Number(channel_occupancy(liquid)),
                    };
                    line.raw_set(z + 1, value)?;
                }
                plane.raw_set(y + 1, line)?;
            }
            top.raw_set(x + 1, plane)?;
        }
        result.raw_set(name, top)?;
    }
    // ("The dictionary also contains a `Size` key with a value representing the 3D array size of each channel data")
    let size = Value::Vector3(rbx_dom_weak::types::Vector3::new(count.x as f32, count.y as f32, count.z as f32));
    result.raw_set("Size", crate::lua::convert::to_lua(lua, engine, &size)?)?;
    Ok(values([LuaValue::Table(result)]))
}

/// Terrain:WriteVoxelChannels(region, resolution, channels): the channels given are written, the others kept. "Specifying both
/// `SolidMaterial` and `SolidMaterialIndex` in the same call throws an error"; a SolidMaterialIndex "must be an integer and
/// reference a slot that is currently set. Writing an out-of-range or unset slot index throws an error" (Air's slot 0 and the
/// default materials' 2 to 22 count as set unless cleared: own); SolidMaterial Water "is not supported anymore" and writes Air
/// (own). The arrays are checked whole before any cell is written; the messages are ours.
fn write_voxel_channels(lua: &Lua, engine: &Engine, materials: &Materials, args: &Args) -> Result<LuaMultiValue, Flow> {
    const METHOD: &str = "WriteVoxelChannels";
    let (lo, count) = aligned_region(lua, engine, args)?;
    let LuaValue::Table(channels) = args.get(3).clone() else { return raise("Argument 3 missing or nil") };
    let given: Vec<LuaValue> = CHANNELS.iter().map(|(name, _)| channels.raw_get::<LuaValue>(*name)).collect::<LuaResult<_>>()?;
    let [material, slot_index, solid, liquid] = [0, 1, 2, 3].map(|at| given[at].clone());
    if !material.is_nil() && !slot_index.is_nil() {
        return raise("SolidMaterial and SolidMaterialIndex cannot be written together");
    }
    let mut cells = vec![(AIR, 0u16, 0u16); cell_total(count) as usize];
    {
        let voxels = &engine.state.borrow().terrain;
        for x in 0..count.x {
            for y in 0..count.y {
                for z in 0..count.z {
                    let at = IVec3::new(x, y, z);
                    cells[index(at, count)] = split_cell(voxels.get(lo + at));
                }
            }
        }
    }
    let number = |value: &LuaValue, name: &str| -> Result<f64, Flow> {
        match value {
            LuaValue::Number(number) => Ok(*number),
            LuaValue::Integer(number) => Ok(*number as f64),
            _ => raise(format!("Bad argument {name} to '{METHOD}' (number expected)")),
        }
    };
    if !material.is_nil() {
        entries(&material, "SolidMaterial", METHOD, count, |at, value| {
            let item = match &value {
                LuaValue::UserData(ud) => ud.borrow::<crate::lua::types::LEnumItem>().ok().map(|item| item.0),
                _ => None,
            };
            match item.and_then(|item| materials.index.get(&item)) {
                Some(&slot) => {
                    cells[index(at, count)].0 = if slot == WATER { AIR } else { slot };
                    Ok(())
                }
                None => raise(format!("Bad argument SolidMaterial to '{METHOD}' (terrain Material expected)")),
            }
        })?;
    }
    if !slot_index.is_nil() {
        let voxels = engine.state.borrow();
        entries(&slot_index, "SolidMaterialIndex", METHOD, count, |at, value| {
            let wanted = number(&value, "SolidMaterialIndex")?;
            if wanted.fract() != 0.0 || !(0.0..f64::from(SLOTS)).contains(&wanted) || !voxels.terrain.slot_written(wanted as u8) {
                return raise(format!("Material slot {wanted} is not set"));
            }
            cells[index(at, count)].0 = wanted as u8;
            Ok(())
        })?;
    }
    if !solid.is_nil() {
        entries(&solid, "SolidOccupancy", METHOD, count, |at, value| {
            cells[index(at, count)].1 = channel_steps(number(&value, "SolidOccupancy")? as f32);
            Ok(())
        })?;
    }
    if !liquid.is_nil() {
        entries(&liquid, "LiquidOccupancy", METHOD, count, |at, value| {
            cells[index(at, count)].2 = channel_steps(number(&value, "LiquidOccupancy")? as f32);
            Ok(())
        })?;
    }
    edit(engine, |voxels| {
        for x in 0..count.x {
            for y in 0..count.y {
                for z in 0..count.z {
                    let at = IVec3::new(x, y, z);
                    let (slot, solid, liquid) = cells[index(at, count)];
                    voxels.set(lo + at, join_cell(slot, solid, liquid));
                }
            }
        }
    });
    Ok(none())
}

/// Terrain:CopyRegion(region): "Stores a chunk of terrain into a TerrainRegion object so it can be loaded back later", the
/// region "in cell coordinates". Its max corner's cells are copied too (own: the docs don't say whether the max is included); a
/// region past [`MOST_READ`] cells raises "Region is too large" (ReadVoxels' limit and message, ours here)
fn copy_region(lua: &Lua, engine: &Engine, args: &Args) -> Result<LuaMultiValue, Flow> {
    let region = match args.get(1) {
        LuaValue::UserData(ud) => ud.borrow::<lune_roblox::datatypes::types::Region3int16>().ok().map(|region| rbx_dom_weak::types::Region3int16::from(*region)),
        _ => None,
    };
    let Some(region) = region else { return raise("Argument 1 missing or nil") };
    let lo = IVec3::new(i32::from(region.min.x), i32::from(region.min.y), i32::from(region.min.z));
    let hi = IVec3::new(i32::from(region.max.x), i32::from(region.max.y), i32::from(region.max.z));
    let size = (hi - lo + IVec3::ONE).max(IVec3::ZERO);
    if cell_total(size) > MOST_READ {
        return raise("Region is too large");
    }
    let Some(class) = engine.reflection.class_id("TerrainRegion") else { return Ok(values([LuaValue::Nil])) };
    let mut cells = vec![Cell::EMPTY; cell_total(size) as usize];
    {
        let voxels = &engine.state.borrow().terrain;
        for x in 0..size.x {
            for y in 0..size.y {
                for z in 0..size.z {
                    let at = IVec3::new(x, y, z);
                    cells[index(at, size)] = voxels.get(lo + at);
                }
            }
        }
    }
    let id = {
        let mut state = engine.state.borrow_mut();
        let id = crate::instance::create_named(&mut state, &engine.reflection, class, "TerrainRegion");
        if let Some(name) = engine.reflection.name_id("SizeInCells") {
            let vector = rbx_dom_weak::types::Vector3::new(size.x as f32, size.y as f32, size.z as f32);
            crate::instance::raw_set_silent(&mut state, &engine.reflection, id, name, Value::Vector3(vector));
        }
        state.terrain.regions.insert(id, Copied { size, cells });
        id
    };
    Ok(values([crate::lua::instance_value(lua, engine, id)?]))
}

/// Terrain:PasteRegion(region, corner, pasteEmptyCells): "Applies a chunk of terrain", its lower corner at the cell `corner`,
/// empty cells written only with pasteEmptyCells ("Whether to overwrite existing terrain with empty (air) cells from the
/// region"). A TerrainRegion CopyRegion did not make pastes nothing.
fn paste_region(engine: &Engine, args: &Args) -> Result<LuaMultiValue, Flow> {
    let Some(region) = crate::lua::instance_id(args.get(1)) else { return raise("Argument 1 missing or nil") };
    let corner = match args.get(2) {
        LuaValue::UserData(ud) => ud.borrow::<lune_roblox::datatypes::types::Vector3int16>().ok().map(|corner| corner.0),
        _ => None,
    };
    let Some(corner) = corner else { return raise("Argument 2 missing or nil") };
    let paste_empty = args.get(3).as_boolean().unwrap_or(false);
    edit(engine, |voxels| {
        let Some(Copied { size, cells }) = voxels.regions.get(&region).map(|copied| Copied { size: copied.size, cells: copied.cells.clone() }) else { return };
        for x in 0..size.x {
            for y in 0..size.y {
                for z in 0..size.z {
                    let at = IVec3::new(x, y, z);
                    let cell = cells[index(at, size)];
                    if !cell.is_empty() || paste_empty {
                        voxels.set(corner + at, cell);
                    }
                }
            }
        }
    });
    Ok(none())
}

/// SetMaterialSlot's and ResetMaterialSlot's slot index: "throws an error if `slotIndex` is `0` or `1` ... or is outside the
/// valid range of `2` to `63`", in a Studio 0.751 play test's words (client and server: studio_terrain_camera_edges): "Air and
/// water slots cannot be set" (or "reset", `verb`) for 0 and 1, "slotIndex is out of range" outside 0 to 63
fn writable_slot(lua: &Lua, engine: &Engine, args: &Args, verb: &str) -> Result<u8, Flow> {
    let index = super::camera_moves::int_argument(lua, engine, args, 1)?;
    if !(0..SLOTS).contains(&index) {
        return raise("slotIndex is out of range");
    }
    if index < 2 {
        return raise(format!("Air and water slots cannot be {verb}"));
    }
    Ok(index as u8)
}

/// Terrain:SetMaterialSlot(slotIndex, baseMaterial, materialVariant, color): errors when the slot is 0, 1 or outside 2 to 63,
/// when the base material "is not a terrain material, or is Air or Water", and when a named MaterialVariant does not exist
/// "for baseMaterial in MaterialService", in a Studio 0.751 play test's words (client and server: studio_terrain_camera_edges)
fn set_material_slot(lua: &Lua, engine: &Engine, materials: &Materials, terrain: crate::InstanceId, args: &Args) -> Result<LuaMultiValue, Flow> {
    let index = writable_slot(lua, engine, args, "set")?;
    let item = crate::services::tween::enum_arg(lua, engine, args, 2, "Material")?;
    let base = match materials.index.get(&item) {
        Some(&base) if base != AIR && base != WATER => base,
        Some(_) => return raise("Custom air and water slots cannot be set"),
        None => return raise("baseMaterial is not a terrain material"),
    };
    let variant = match args.get(3) {
        LuaValue::String(text) => text.to_string_lossy().to_string(),
        _ => return raise("Argument 3 missing or nil"),
    };
    let Value::Color3(color) = convert::from_lua(args.get(4)) else { return raise("Argument 4 missing or nil") };
    if !variant.is_empty() && !variant_exists(engine, terrain, item, &variant) {
        return raise(format!("MaterialVariant '{variant}' not found for the specified base material"));
    }
    let base_value = engine.reflection.enum_item_info(item).value as u16;
    edit(engine, |voxels| voxels.set_slot(index, Some(Slot { base, base_value, variant, color: [color.r, color.g, color.b] })));
    Ok(none())
}

/// A MaterialVariant named `name` whose BaseMaterial is `base`, anywhere under MaterialService
fn variant_exists(engine: &Engine, terrain: crate::InstanceId, base: EnumItemId, name: &str) -> bool {
    let reflection = &engine.reflection;
    let (Some(service), Some(variant_class), Some(base_material)) = (reflection.class_id("MaterialService"), reflection.class_id("MaterialVariant"), reflection.name_id("BaseMaterial")) else { return false };
    let state = engine.state.borrow();
    let dom = &state.dom;
    let mut game = terrain;
    while let Some(parent) = dom.at(game).parent {
        game = parent;
    }
    let Some(service) = dom.at(game).children.iter().copied().find(|&child| dom.at(child).class == service) else { return false };
    dom.descendants_where(service, |object| object.class == variant_class)
        .into_iter()
        .any(|id| dom.at(id).name.as_bytes() == name.as_bytes() && dom.raw_get(id, base_material).and_then(Value::as_enum) == Some(base))
}

pub fn install(engine: &Rc<Engine>) {
    if !voxels_on() {
        return;
    }
    let (Some(terrain), Some(materials)) = (engine.reflection.class_id("Terrain"), Materials::of(engine)) else { return };
    let materials = Rc::new(materials);
    let material = {
        let materials = materials.clone();
        move |lua: &Lua, engine: &Engine, args: &Args, at: usize| -> Result<u8, Flow> {
            Ok(materials.cell(crate::services::tween::enum_arg(lua, engine, args, at, "Material")?))
        }
    };
    let cframe = |engine: &Engine, args: &Args, at| typed(engine, args, at, "CoordinateFrame", cframe_arg);
    let vector = |engine: &Engine, args: &Args, at| typed(engine, args, at, "Vector3", vector_arg);
    let members: Vec<(&str, MethodFn)> = vec![
        ("CountCells", Rc::new(|_, engine, _, _| Ok(values([LuaValue::Number(engine.state.borrow().terrain.count() as f64)])))),
        ("Clear", Rc::new(|_, engine, _, _| {
            edit(engine, Voxels::clear);
            Ok(none())
        })),
        ("SetMaterialSlot", {
            let materials = materials.clone();
            Rc::new(move |lua, engine, id, args| set_material_slot(lua, engine, &materials, id, args))
        }),
        // GetMaterialSlot: a slot set answers its material, variant and colour; one never set of 0 to 22 its default, the material
        // of that place in MATERIALS with no variant and the terrain's colour for it (Air's and Water's black); any other slot, and
        // one cleared since, answers no value at all (the page: nil). Studio 0.751, a play test's client and its server, two
        // sessions each: tools/parity/probes/studio_terrain_slots.luau, recording parity/studio_terrain_slots/2026-12-18-211529-5e9c5a
        ("GetMaterialSlot", {
            let materials = materials.clone();
            Rc::new(move |lua, engine, terrain, args| {
                let index = super::camera_moves::int_argument(lua, engine, args, 1)?;
                if !(0..SLOTS).contains(&index) {
                    return raise("slotIndex is out of range");
                }
                let index = index as u8;
                let (slot, default) = {
                    let state = engine.state.borrow();
                    (state.terrain.slot(index).cloned(), index < 2 || (usize::from(index) < MATERIALS.len() && state.terrain.slot_written(index)))
                };
                let (base, variant, [r, g, b]) = match slot {
                    Some(slot) => (slot.base, slot.variant, slot.color),
                    None if default => {
                        let color = crate::world::terrain_colors::material_color(engine, terrain, MATERIALS[usize::from(index)]).unwrap_or(rbx_dom_weak::types::Color3::new(0.0, 0.0, 0.0));
                        (index, String::new(), [color.r, color.g, color.b])
                    }
                    None => return Ok(none()),
                };
                Ok(values([
                    crate::lua::enum_item_value(lua, engine, materials.items[usize::from(base)])?,
                    LuaValue::String(lua.create_string(&variant)?),
                    convert::to_lua(lua, engine, &Value::Color3(rbx_dom_weak::types::Color3::new(r, g, b)))?,
                ]))
            })
        }),
        ("CopyRegion", Rc::new(|lua, engine, _, args| copy_region(lua, engine, args))),
        ("PasteRegion", Rc::new(|_, engine, _, args| paste_region(engine, args))),
        ("ReadVoxelChannels", {
            let materials = materials.clone();
            Rc::new(move |lua, engine, _, args| read_voxel_channels(lua, engine, &materials, args))
        }),
        ("WriteVoxelChannels", {
            let materials = materials.clone();
            Rc::new(move |lua, engine, _, args| write_voxel_channels(lua, engine, &materials, args))
        }),
        ("ResetMaterialSlot", Rc::new(|lua, engine, _, args| {
            let index = writable_slot(lua, engine, args, "reset")?;
            edit(engine, |voxels| voxels.set_slot(index, None));
            Ok(none())
        })),
        ("ReplaceMaterial", {
            let material = material.clone();
            Rc::new(move |lua, engine, _, args| {
                let to = material(lua, engine, args, 4)?;
                let from = material(lua, engine, args, 3)?;
                let resolution = camera::float_argument(lua, engine, args, 2)?;
                let (min, max) = typed(engine, args, 1, "Region3", region_of)?;
                if resolution != 4.0 {
                    return raise("Resolution has to be 4");
                }
                // "the components of the region's minimum and maximum points must be divisible by 4"
                if (min / CELL).fract().abs().max_element() > 1e-4 || (max / CELL).fract().abs().max_element() > 1e-4 {
                    return raise("Region has to be aligned to the grid");
                }
                let (lo, hi) = ((min / CELL).round().as_ivec3(), (max / CELL).round().as_ivec3() - IVec3::ONE);
                if hi.cmplt(lo).any() {
                    return Ok(none());
                }
                if cell_total(hi - lo + IVec3::ONE) > MOST_FILLED {
                    return raise("Region is too large");
                }
                edit(engine, |voxels| voxels.replace(lo, hi, from, to));
                Ok(none())
            })
        }),
        ("FillBlock", {
            let material = material.clone();
            Rc::new(move |lua, engine, _, args| {
                let material = material(lua, engine, args, 3)?;
                let size = vector(engine, args, 2)?;
                let frame = cframe(engine, args, 1)?;
                extents(size)?;
                let (lo, hi) = oriented_cells(&frame, size * 0.5);
                fill_guard(lo, hi)?;
                edit(engine, |voxels| voxels.fill_block(&frame, size, material));
                Ok(none())
            })
        }),
        ("FillBall", {
            let material = material.clone();
            Rc::new(move |lua, engine, _, args| {
                let material = material(lua, engine, args, 3)?;
                let radius = camera::float_argument(lua, engine, args, 2)?;
                let centre = vector(engine, args, 1)?;
                extents(Vec3::splat(radius))?;
                let (lo, hi) = cells_between(centre - Vec3::splat(radius), centre + Vec3::splat(radius));
                fill_guard(lo, hi)?;
                edit(engine, |voxels| voxels.fill_ball(centre, radius, material));
                Ok(none())
            })
        }),
        ("FillCylinder", {
            let material = material.clone();
            Rc::new(move |lua, engine, _, args| {
                let material = material(lua, engine, args, 4)?;
                let radius = camera::float_argument(lua, engine, args, 3)?;
                let height = camera::float_argument(lua, engine, args, 2)?;
                let frame = cframe(engine, args, 1)?;
                let half = Vec3::new(radius, height * 0.5, radius);
                extents(half)?;
                let (lo, hi) = oriented_cells(&frame, half);
                fill_guard(lo, hi)?;
                edit(engine, |voxels| voxels.fill_cylinder(&frame, height, radius, material));
                Ok(none())
            })
        }),
        ("FillWedge", {
            let material = material.clone();
            Rc::new(move |lua, engine, _, args| {
                let material = material(lua, engine, args, 3)?;
                let size = vector(engine, args, 2)?;
                let frame = cframe(engine, args, 1)?;
                extents(size)?;
                let (lo, hi) = oriented_cells(&frame, size * 0.5);
                fill_guard(lo, hi)?;
                edit(engine, |voxels| voxels.fill_wedge(&frame, size, material));
                Ok(none())
            })
        }),
        ("FillRegion", {
            let material = material.clone();
            Rc::new(move |lua, engine, _, args| {
                let material = material(lua, engine, args, 3)?;
                let resolution = camera::float_argument(lua, engine, args, 2)?;
                let (min, max) = typed(engine, args, 1, "Region3", region_of)?;
                // (not measured for FillRegion: ReadVoxels' and WriteVoxels' rule)
                if resolution != 4.0 {
                    return raise("Resolution has to be 4");
                }
                let Some((lo, count)) = region_cells(min, max, MOST_FILLED) else { return raise("Region is too large") };
                edit(engine, |voxels| voxels.fill_cells(lo, count, material));
                Ok(none())
            })
        }),
        ("ReadVoxels", {
            let materials = materials.clone();
            Rc::new(move |lua, engine, _, args| read_voxels(lua, engine, &materials, args))
        }),
        ("WriteVoxels", {
            let materials = materials.clone();
            Rc::new(move |_, engine, _, args| write_voxels(engine, &materials, args))
        }),
    ];
    let mut behaviors = engine.behaviors.borrow_mut();
    for (member, function) in members {
        if let Some(name) = engine.reflection.name_id(member) {
            behaviors.add_method(terrain, name, function);
        }
    }
}
