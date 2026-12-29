//! Terrain voxels: the Workspace's Terrain as a sparse grid of 4-stud cells, each a material and an
//! occupancy, written by `FillBlock`, `FillBall`, `FillWedge`, `FillRegion`, `WriteVoxels` and an explosion's crater, read by
//! `ReadVoxels` and counted by `CountCells`. What moves stands on its surface
//! (world/physics/terrain.rs) and rays, the mouse's too, and cast shapes meet it (world/terrain_surface.rs); of the overlap queries only
//! IsRegion3Empty sees its cells, as in Studio (world/region.rs).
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
//!   - FillCylinder (studio_terrain_voxels_fillcylinder): its axis is the frame's Y, and it stands in the middle of its world bounds
//!     taken out to whole cells, not at its own centre. A cell counts whole or not at all along the axis, by whether its centre
//!     lies between the flat ends (on them too), and holds `floor((r − d) / 4 · 255)`, d its centre's distance from the axis. A
//!     cylinder flatter than a cell can so fill nothing.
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
use std::sync::Arc;

use glam::{Affine3A, I64Vec3, IVec3, Vec3};
use rustc_hash::{FxHashMap, FxHashSet};



/// A cell's side, in studs
#[doc(hidden)]
pub const CELL: f32 = 4.0;
#[doc(hidden)]
pub const AIR: u8 = 0;
#[doc(hidden)]
pub const WATER: u8 = 1;

/// The most chunks the Terrain holds: a write that could make more raises "Region is too large" (not measured: a guard against
/// filling the memory, as [`MOST_FILLED`]; 2¹⁸ chunks are 2 GiB, or ground 32,768 studs square)
#[doc(hidden)]
pub const MOST_CHUNKS: i64 = 1 << 18;

/// One cell: a material (an index of [`MATERIALS`]) and its occupancy byte, the 256ths it is filled to less one (0 is a cell
/// filled to 1/256, or an empty one if the material is Air)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub material: u8,
    pub occupancy: u8,
}

impl Cell {
    #[doc(hidden)]
    pub const EMPTY: Cell = Cell { material: AIR, occupancy: 0 };

    /// A cell filled to `steps` 256ths with `material`, empty at 0
    #[doc(hidden)]
    pub fn of(material: u8, steps: u16) -> Cell {
        if material == AIR || steps == 0 { Cell::EMPTY } else { Cell { material, occupancy: (steps.min(256) - 1) as u8 } }
    }

    /// Whether nothing is in it (one filled to 1/256 has the byte 0 too)
    #[doc(hidden)]
    pub fn is_empty(self) -> bool {
        self.material == AIR
    }

    /// How full it is in 256ths, 0 for an empty cell
    #[doc(hidden)]
    pub fn steps(self) -> u16 {
        if self.is_empty() { 0 } else { u16::from(self.occupancy) + 1 }
    }

    /// The occupancy ReadVoxels returns: `(b + 1) / 256`, 0 for an empty cell
    pub fn read(self) -> f64 {
        f64::from(self.steps()) / 256.0
    }
}

/// Cells along a chunk's side
#[doc(hidden)]
pub const CHUNK: i32 = 16;
#[doc(hidden)]
pub const CHUNK_CELLS: usize = (CHUNK * CHUNK * CHUNK) as usize;

/// A chunk's cells, shared with the copies a loopback server sent until one side writes ([`Changes`])
#[doc(hidden)]
pub type Cells = Arc<[Cell; CHUNK_CELLS]>;

#[doc(hidden)]
#[derive(Clone)]
pub struct Chunk {
    #[doc(hidden)]
    pub cells: Cells,
    /// Its non-empty cells
    #[doc(hidden)]
    pub filled: u32,
    /// [`Voxels::version`] at its last change
    #[doc(hidden)]
    pub version: u64,
    /// [`Voxels::version`] when a slot last gave cells it holds another base material
    #[doc(hidden)]
    pub rebased: u64,
}

/// The Terrain's cells, in chunks of 16³ made when a cell in one is first filled
#[derive(Default)]
pub struct Voxels {
    #[doc(hidden)]
    pub chunks: FxHashMap<IVec3, Chunk>,
    /// Non-empty cells in all chunks
    #[doc(hidden)]
    pub filled: u64,
    /// Bumped by every change to a cell or a slot: the recorder takes the voxels again when it moves, and an identical FillBlock is
    /// skipped while it hasn't
    #[doc(hidden)]
    pub version: u64,
    /// Version after the last FillBlock, and the exact block and material it applied
    last_block: Option<(u64, Affine3A, Vec3, u8)>,
    /// The chunks that were emptied, each with the version it was emptied at ([`Voxels::encode_since`]); one filled again leaves
    gone: FxHashMap<IVec3, u64>,
    /// The material slots SetMaterialSlot set and ResetMaterialSlot cleared, by slot index (None: cleared)
    slots: Vec<(u8, Option<Slot>)>,
    /// The cells each TerrainRegion CopyRegion made holds, by the region's instance
    #[doc(hidden)]
    pub regions: FxHashMap<crate::InstanceId, Arc<Copied>>,
    /// The blocks of 32³ cells ([`block`]) a cell was filled in since the last Clear, the cells emptied since too: where a server's
    /// Clear empties its clients' ([`Voxels::receive`])
    blocks: FxHashSet<IVec3>,
    /// On a loopback server, what its clients have not heard of ([`Voxels::replicate`])
    pending: Option<Box<Pending>>,
    /// The surface visible to casts until the simulation steps after a script edit.
    before_step: Option<Box<Voxels>>,
}

/// A loopback server's cells and slots as its clients last heard of them, where they changed since
#[derive(Default)]
#[doc(hidden)]
pub struct Pending {
    /// [`Voxels::version`] when the changes were last taken: a chunk at or below it has not changed since
    taken: u64,
    /// Each chunk changed since, with its cells before (None: it had none)
    #[doc(hidden)]
    pub chunks: FxHashMap<IVec3, Option<Cells>>,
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
    #[doc(hidden)]
    pub chunks: Vec<ChunkChange>,
}

#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct ChunkChange {
    key: IVec3,
    was: Option<Cells>,
    /// Its cells now and how many are filled (None: none is)
    now: Option<(Cells, u32)>,
}

/// A TerrainRegion's cells: "a snapshot of Terrain retrieved from the CopyRegion method"
#[doc(hidden)]
pub struct Copied {
    /// Its SizeInCells
    #[doc(hidden)]
    pub size: IVec3,
    /// Only the box from start to end (relative, end excluded) can hold anything. Outside it the snapshot is Air.
    #[doc(hidden)]
    pub start: IVec3,
    #[doc(hidden)]
    pub end: IVec3,
    /// The box's cells, x-major ([`index`])
    #[doc(hidden)]
    pub cells: Vec<Cell>,
}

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

#[doc(hidden)]
pub fn split(cell: IVec3) -> (IVec3, usize) {
    let chunk = IVec3::new(cell.x.div_euclid(CHUNK), cell.y.div_euclid(CHUNK), cell.z.div_euclid(CHUNK));
    let at = cell - chunk * CHUNK;
    (chunk, ((at.x * CHUNK + at.y) * CHUNK + at.z) as usize)
}

/// The material of a mean of 2 × 2 × 2 cells, ordered (x, y, z) with z fastest: they are joined in twos along X, then Z, then Y. The
/// fuller of two gives its material, the farther one when they are as full; the upper one gives its when it is more than half as
/// full as the lower. Two of one material add up (Studio 0.752, 110 patterns of up to four materials, some with empty cells, client
/// and server alike: recording parity/studio_terrain_count_materials).
#[doc(hidden)]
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
    /// Play-mode casts see a change on the next step (studio_terrain_surface.luau, "flat at once").
    /// Share the cell arrays until written. No regions, change logs or other bookkeeping are needed for casts.
    #[doc(hidden)]
    pub fn begin_edit(&mut self) {
        if self.before_step.is_none() {
            self.before_step = Some(Box::new(Self {
                chunks: self.chunks.clone(),
                filled: self.filled,
                slots: self.slots.clone(),
                ..Self::default()
            }));
        }
    }

    #[doc(hidden)]
    pub fn surface(&self) -> &Self {
        self.before_step.as_deref().unwrap_or(self)
    }

    #[doc(hidden)]
    pub fn step_surface(&mut self) {
        self.before_step = None;
    }

    pub fn get(&self, cell: IVec3) -> Cell {
        let (chunk, at) = split(cell);
        self.chunks.get(&chunk).map_or(Cell::EMPTY, |chunk| chunk.cells[at])
    }

    /// The cell at a place that may lie outside the grid, where all is empty
    #[doc(hidden)]
    pub fn at(&self, cell: I64Vec3) -> Cell {
        let near = cell.as_ivec3();
        if near.as_i64vec3() == cell { self.get(near) } else { Cell::EMPTY }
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
                self.chunks.entry(key).or_insert_with(|| Chunk { cells: Arc::new([Cell::EMPTY; CHUNK_CELLS]), filled: 0, version: 0, rebased: 0 })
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

    /// How many studs of the column at `at`, from `half` under it to `half` over it, are under water: a cell holds it from its bottom
    /// up, as high as it is full (world/physics/humanoid/swim.rs)
    pub fn water_between(&self, at: Vec3, half: f32) -> f32 {
        let (low, high) = (at.y - half, at.y + half);
        if self.is_empty() || !at.is_finite() || !half.is_finite() {
            return 0.0;
        }
        let index = |value: f32| (value / CELL).floor() as i32;
        let (x, z) = (index(at.x), index(at.z));
        let depth = |y: i32| {
            let cell = self.get(IVec3::new(x, y, z));
            let bottom = y as f32 * CELL;
            let top = if cell.material == WATER { bottom + cell.read() as f32 * CELL } else { bottom };
            (top.min(high) - bottom.max(low)).max(0.0)
        };
        (index(low)..=index(high)).map(depth).sum()
    }

    /// Whether a chunk has a cell
    #[doc(hidden)]
    pub fn holds(&self, chunk: IVec3) -> bool {
        self.chunks.contains_key(&chunk)
    }

    /// A number that moves when a cell of the 27 chunks around `chunk` does, or the base material of one: what the surface of its cells follows from. None when
    /// the chunk has no cell, so no surface
    #[doc(hidden)]
    pub fn surroundings(&self, chunk: IVec3) -> Option<u64> {
        self.chunks.get(&chunk)?;
        let version = |at: IVec3| self.chunks.get(&at).map(|chunk| chunk.version.max(chunk.rebased)).or_else(|| self.gone.get(&at).copied()).unwrap_or(0);
        (0..27).map(|i| version(chunk + IVec3::new(i / 9, i / 3 % 3, i % 3) - 1)).max()
    }

    /// The chunks with a cell from `lo` up to and including `hi`, however large that box is: none when it is inside out along an axis
    #[doc(hidden)]
    pub fn chunks_within(&self, lo: IVec3, hi: IVec3, mut visit: impl FnMut(IVec3)) {
        if lo.cmpgt(hi).any() {
            return;
        }
        let size = hi.as_dvec3() - lo.as_dvec3() + 1.0;
        if size.element_product() > self.chunks.len() as f64 {
            self.chunks.keys().filter(|at| at.cmpge(lo).all() && at.cmple(hi).all()).for_each(|&at| visit(at));
            return;
        }
        for x in lo.x..=hi.x {
            for y in lo.y..=hi.y {
                for z in lo.z..=hi.z {
                    let at = IVec3::new(x, y, z);
                    if self.chunks.contains_key(&at) {
                        visit(at);
                    }
                }
            }
        }
    }

    /// Whether a cell from `lo` up to and including `hi` is filled, with Water too
    #[doc(hidden)]
    pub fn any_within(&self, lo: IVec3, hi: IVec3) -> bool {
        if lo.cmpgt(hi).any() {
            return false;
        }
        let mut found = false;
        self.chunks_within(split(lo).0, split(hi).0, |chunk| {
            let (from, to) = ((chunk * CHUNK).max(lo), (chunk * CHUNK + IVec3::splat(CHUNK - 1)).min(hi));
            found = found || (from.x..=to.x).any(|x| (from.y..=to.y).any(|y| (from.z..=to.z).any(|z| !self.get(IVec3::new(x, y, z)).is_empty())));
        });
        found
    }

    /// The chunks with a cell, in no order
    #[doc(hidden)]
    pub fn held(&self) -> impl ExactSizeIterator<Item = IVec3> + '_ {
        self.chunks.keys().copied()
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
        let was = self.base(index);
        match self.slots.iter_mut().find(|(at, _)| *at == index) {
            Some((_, held)) => *held = slot,
            None => {
                self.slots.push((index, slot));
                self.slots.sort_unstable_by_key(|(at, _)| *at);
            }
        }
        if self.base(index) != was {
            for chunk in self.chunks.values_mut().filter(|chunk| chunk.cells.iter().any(|cell| cell.material == index)) {
                chunk.rebased = self.version;
            }
        }
    }

    /// The base material of a slot, its own index where nothing set it
    fn base(&self, index: u8) -> u8 {
        self.slot(index).map_or(index, |slot| slot.base)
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
    #[doc(hidden)]
    pub fn first_change(&mut self) -> bool {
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
                        self.chunks.insert(*key, Chunk { cells: cells.clone(), filled: *filled, version: self.version, rebased: 0 })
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
        // Each merge is idempotent: another identical fill can neither add more material nor cut deeper.
        // Any intervening cell change (including a client's receive) advances the version.
        if self.last_block == Some((self.version, *frame, size, material)) {
            return;
        }
        let (lo, hi) = oriented_cells(frame, size * 0.5);
        let axes = axes(frame);
        let position = Vec3::from(frame.translation);
        self.fill(lo, hi, Fill::of(material), |c| block_occupancy(local(c, position, &axes), size));
        self.last_block = Some((self.version, *frame, size, material));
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

    /// FillCylinder: `height` along the frame's Y axis. It fills as if it stood in the middle of the whole cells its bounds reach.
    pub fn fill_cylinder(&mut self, frame: &Affine3A, height: f32, radius: f32, material: u8) {
        let (lo, hi) = oriented_cells(frame, Vec3::new(radius, height * 0.5, radius));
        let axes = axes(frame);
        let middle = (lo.as_vec3() + hi.as_vec3() + Vec3::ONE) * (CELL / 2.0);
        self.fill(lo, hi, Fill::of(material), |c| cylinder_occupancy(local(c, middle, &axes), height, radius));
    }

    /// An explosion's crater: FillBall(Air) that leaves Water
    pub fn crater(&mut self, centre: Vec3, radius: f32) {
        self.ball(centre, radius, Fill::Crater);
    }

    /// FillRegion: whole cells
    #[doc(hidden)]
    pub fn fill_cells(&mut self, lo: IVec3, count: IVec3, material: u8) {
        if count.cmple(IVec3::ZERO).any() {
            return;
        }
        self.fill(lo, lo + count - IVec3::ONE, Fill::of(material), |_| 1.0);
    }
}

/// What a fill writes: a material, Air (which cuts), or a crater (Air that leaves Water)
#[derive(Clone, Copy)]
#[doc(hidden)]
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
#[doc(hidden)]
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
#[doc(hidden)]
pub fn fill_byte(value: f32) -> u8 {
    if value.is_nan() || value <= 0.0 {
        0
    } else if value >= 1.0 {
        255
    } else {
        (value * 255.0 + 0.5).floor() as u8
    }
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
    // (a NaN coordinate is outside)
    let between_ends = p[1].abs() <= height * 0.5;
    if !between_ends {
        return 0.0;
    }
    let share = (radius - p[0].hypot(p[2])) / CELL;
    (share * 255.0).floor() / 255.0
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
#[doc(hidden)]
pub fn oriented_cells(frame: &Affine3A, half: Vec3) -> (IVec3, IVec3) {
    let m = frame.matrix3;
    let reach = Vec3::from(m.x_axis).abs() * half.x + Vec3::from(m.y_axis).abs() * half.y + Vec3::from(m.z_axis).abs() * half.z;
    let position = Vec3::from(frame.translation);
    cells_between(position - reach, position + reach)
}

/// The cells a world box from `low` to `high` meets (indices saturate at i32's ends)
#[doc(hidden)]
pub fn cells_between(low: Vec3, high: Vec3) -> (IVec3, IVec3) {
    let past = (high / CELL).ceil().as_ivec3();
    ((low / CELL).floor().as_ivec3(), IVec3::new(past.x.saturating_sub(1), past.y.saturating_sub(1), past.z.saturating_sub(1)))
}
