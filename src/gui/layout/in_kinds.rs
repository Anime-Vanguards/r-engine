//! What the crate `kinds` has of `gui::layout`, which itself is in `engine`

use super::*;
use rustc_hash::FxHashMap;

type SlotChunk<T> = Option<Box<[Option<(u32, T)>]>>;

/// Per-instance storage indexed by arena slot, guarded by the id's generation (slots may be reused
/// by instance GC: a stale entry never answers for a new instance).
///
/// The slots are kept in fixed-size chunks made as they are first written: storage grows by a chunk,
/// never by moving what is there. (One growing vector of records moved tens of megabytes whenever
/// the arena passed a power of two, in every per-instance store at once: a 20-40 ms layout pass in a
/// story whose rebuilt UI keeps its old instances alive.)
pub struct Slots<T> {
    chunks: Vec<SlotChunk<T>>,
}

const SLOT_CHUNK_BITS: usize = 8;
const SLOT_CHUNK: usize = 1 << SLOT_CHUNK_BITS;

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Slots { chunks: Vec::new() }
    }
}

impl<T> Slots<T> {
    #[inline]
    fn slot(&self, index: usize) -> Option<&Option<(u32, T)>> {
        self.chunks.get(index >> SLOT_CHUNK_BITS)?.as_ref().map(|chunk| &chunk[index & (SLOT_CHUNK - 1)])
    }

    #[inline]
    fn slot_mut(&mut self, index: usize) -> Option<&mut Option<(u32, T)>> {
        self.chunks.get_mut(index >> SLOT_CHUNK_BITS)?.as_mut().map(|chunk| &mut chunk[index & (SLOT_CHUNK - 1)])
    }

    #[inline]
    pub fn get(&self, id: InstanceId) -> Option<&T> {
        match self.slot(id.index as usize) {
            Some(Some((generation, value))) if *generation == id.generation => Some(value),
            _ => None,
        }
    }

    #[inline]
    pub fn get_mut(&mut self, id: InstanceId) -> Option<&mut T> {
        match self.slot_mut(id.index as usize) {
            Some(Some((generation, value))) if *generation == id.generation => Some(value),
            _ => None,
        }
    }

    #[inline]
    pub fn set(&mut self, id: InstanceId, value: T) {
        let index = id.index as usize;
        let chunk = index >> SLOT_CHUNK_BITS;
        if self.chunks.len() <= chunk {
            self.chunks.resize_with(chunk + 1, || None);
        }
        let chunk = self.chunks[chunk].get_or_insert_with(|| (0..SLOT_CHUNK).map(|_| None).collect());
        chunk[index & (SLOT_CHUNK - 1)] = Some((id.generation, value));
    }

    #[inline]
    pub fn take(&mut self, id: InstanceId) -> Option<T> {
        let slot = self.slot_mut(id.index as usize)?;
        match slot {
            Some((generation, _)) if *generation == id.generation => slot.take().map(|(_, value)| value),
            _ => None,
        }
    }

    /// The number of stored values (diagnostics and tests)
    pub fn count(&self) -> usize {
        self.chunks.iter().flatten().map(|chunk| chunk.iter().filter(|slot| slot.is_some()).count()).sum()
    }
}

/// [`Slots`] of large values that only some instances have (a layout record is 224 bytes and half
/// of a UI's instances are decorations and layouts without one; one text label in a hundred
/// instances keeps a sticky text; an export entry exists for visited GUI nodes): a slot holds a
/// pointer, so an instance without the value costs 16 bytes in the store, not the value's size.
/// (Inline, a story that kept the UIs it rebuilt paid ~1.4 KB of empty slots per instance.)
pub struct BoxSlots<T>(#[doc(hidden)] pub Slots<Box<T>>);

impl<T> Default for BoxSlots<T> {
    fn default() -> Self {
        BoxSlots(Slots::default())
    }
}

impl<T> BoxSlots<T> {
    #[inline]
    pub fn get(&self, id: InstanceId) -> Option<&T> {
        self.0.get(id).map(|value| &**value)
    }

    #[inline]
    pub fn get_mut(&mut self, id: InstanceId) -> Option<&mut T> {
        self.0.get_mut(id).map(|value| &mut **value)
    }

    #[inline]
    pub fn set(&mut self, id: InstanceId, value: T) {
        // (the slot's allocation is reused when it has one)
        match self.0.get_mut(id) {
            Some(held) => **held = value,
            None => self.0.set(id, Box::new(value)),
        }
    }

    #[inline]
    pub fn take(&mut self, id: InstanceId) -> Option<T> {
        self.0.take(id).map(|value| *value)
    }

    pub fn count(&self) -> usize {
        self.0.count()
    }
}

/// A ComputeSize result (width, height, text box, base size, child measure size, held size).
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct Sized {
    #[doc(hidden)]
    pub w: f64,
    #[doc(hidden)]
    pub h: f64,
    #[doc(hidden)]
    pub text_box: Option<f64>,
    #[doc(hidden)]
    pub base_w: f64,
    #[doc(hidden)]
    pub base_h: f64,
    #[doc(hidden)]
    pub measure_w: Option<f64>,
    #[doc(hidden)]
    pub measure_h: Option<f64>,
    /// What an automatic parent measures this object at on an automatic axis whose UISizeConstraint MaxSize
    /// cut it: its content clamped by the constraint plus its padding offsets (None when that is not wider).
    #[doc(hidden)]
    pub held_w: Option<f64>,
    #[doc(hidden)]
    pub held_h: Option<f64>,
    /// A text object's TextBounds as this measure laid its text out (absolute px).
    #[doc(hidden)]
    pub bounds: Option<(f64, f64)>,
    /// The room an automatic object gives its children to grow into on its automatic axes, when that isn't its box
    /// (local units, inside its padding); see ComputeSize.
    #[doc(hidden)]
    pub grow: Option<(Option<f64>, Option<f64>)>,
    /// What the plain children of an automatic object with a UIAspectRatioConstraint size their scale Size against on
    /// its automatic axes, instead of its box less its padding (local units); see ComputeSize.
    #[doc(hidden)]
    pub basis: Option<(Option<f64>, Option<f64>)>,
    /// Where the children of an automatic XY object with a UIAspectRatioConstraint start below its top when its box is
    /// shorter than its top and bottom padding: the box less the bottom padding (local units); see ComputeSize.
    #[doc(hidden)]
    pub start_y: Option<f64>,
    /// The same along X.
    #[doc(hidden)]
    pub start_x: Option<f64>,
    /// What an object with a UIAspectRatioConstraint counts across an automatic list: what it holds in its ratio, plus its padding
    /// offsets; see ComputeSize.
    #[doc(hidden)]
    pub kept: Option<(f64, f64)>,
    /// A plain automatic flex item's size on its list's main axis as its first measure gives it, before its children
    /// extended it: what the list shrinks, and what the children of a shrunk item lay out in; see ComputeSize.
    #[doc(hidden)]
    pub first: Option<f64>,
    /// Whether that measure counted a grid; see ComputeSize.
    #[doc(hidden)]
    pub grids: bool,
    /// The size an automatic parent measures an automatic object at: what it asks for before its children, once placed
    /// in it, extend it (infinite where nothing does); see ComputeSize.
    #[doc(hidden)]
    pub stable: (f64, f64),
    /// `stable` without the scale part of its Size: what a frame further out counts of it; see ComputeSize.
    #[doc(hidden)]
    pub counted: (f64, f64),
}

/// ComputeSize's inputs (the memo key; compared with Luau `==`).
#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub struct SizeArgs {
    /// Main axis on which an automatic flex item is being measured from its contents.
    #[doc(hidden)]
    pub intrinsic: Option<(u8, f64)>,
    /// The main axis of the flex list an automatic object is in, and the size the list gave it there, to measure it
    /// again in.
    #[doc(hidden)]
    pub given: Option<(u8, f64)>,
    #[doc(hidden)]
    pub parent_w: f64,
    #[doc(hidden)]
    pub parent_h: f64,
    #[doc(hidden)]
    pub scale: f64,
    #[doc(hidden)]
    pub available: Option<f64>,
    #[doc(hidden)]
    pub measure_parent_w: Option<f64>,
    #[doc(hidden)]
    pub measure_parent_h: Option<f64>,
    #[doc(hidden)]
    pub available_h: Option<f64>,
    /// The space a scaled Size is resolved in to find the room of what the object holds, where that isn't `parent_w` and
    /// `parent_h`: the parent's own room; see LayoutChildren.
    #[doc(hidden)]
    pub room_w: Option<f64>,
    #[doc(hidden)]
    pub room_h: Option<f64>,
    /// The axis on which an automatic list's scaled Padding counts against its whole room first (`RecordCold::gap_room`).
    #[doc(hidden)]
    pub gap_room: Option<u8>,
    /// The axes on which an automatic list holds it: an offset below 0 counts there; see BaseSize.
    #[doc(hidden)]
    pub listed: (bool, bool),
    #[doc(hidden)]
    pub full_w: Option<f64>,
    #[doc(hidden)]
    pub full_h: Option<f64>,
}

/// TextCarries entry: the local box a text child's text stays laid out in, a kept AutomaticSize Y
/// height, or a kept automatic width.
#[derive(Clone, Copy, Debug, Default)]
#[doc(hidden)]
pub struct CarryEntry {
    #[doc(hidden)]
    pub height: Option<f64>,
    #[doc(hidden)]
    pub width: Option<f64>,
}

/// TextCarries of one object: its carried children in the order the measure met them. A child is found through
/// `index` once there are more than [`CarryList::SCAN`] of them: a list of 10,000 carried labels searched child by
/// child, on insert and again on every lookup, was 100 million comparisons a measure.
#[derive(Default)]
#[doc(hidden)]
pub struct CarryList {
    entries: Vec<(InstanceId, CarryEntry)>,
    /// child -> its place in `entries` (empty while `entries` is short enough to scan)
    index: FxHashMap<InstanceId, u32>,
}

impl CarryList {
    /// The longest list searched entry by entry
    const SCAN: usize = 8;

    #[inline]
    fn place(&self, child: InstanceId) -> Option<usize> {
        if crate::testing::on() && SCAN_CARRIES.with(|scan| scan.get()) {
            return self.scan(child);
        }
        if self.entries.len() <= Self::SCAN {
            self.scan(child)
        } else {
            if crate::testing::on() {
                CARRY_COMPARISONS.with(|count| count.set(count.get() + 1));
            }
            self.index.get(&child).map(|&place| place as usize)
        }
    }

    /// `child`'s place by a search entry by entry
    #[inline]
    fn scan(&self, child: InstanceId) -> Option<usize> {
        let found = self.entries.iter().position(|(other, _)| *other == child);
        if crate::testing::on() {
            CARRY_COMPARISONS.with(|count| count.set(count.get() + found.map_or(self.entries.len(), |place| place + 1) as u64));
        }
        found
    }

    /// Sets `child`'s entry: a child set again keeps its place and takes the new entry.
    pub fn set(&mut self, child: InstanceId, entry: CarryEntry) {
        if crate::testing::on() {
            CARRY_CALLS.with(|calls| calls.set((calls.get().0 + 1, calls.get().1)));
        }
        match self.place(child) {
            Some(place) => self.entries[place].1 = entry,
            None => {
                self.entries.push((child, entry));
                let count = self.entries.len();
                if count == Self::SCAN + 1 {
                    self.index = self.entries.iter().enumerate().map(|(place, (id, _))| (*id, place as u32)).collect();
                } else if count > Self::SCAN + 1 {
                    self.index.insert(child, count as u32 - 1);
                }
            }
        }
    }

    #[inline]
    pub fn get(&self, child: InstanceId) -> Option<CarryEntry> {
        if crate::testing::on() {
            CARRY_CALLS.with(|calls| calls.set((calls.get().0, calls.get().1 + 1)));
        }
        self.place(child).map(|place| self.entries[place].1)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[doc(hidden)]
    pub fn entries(&self) -> &[(InstanceId, CarryEntry)] {
        &self.entries
    }
}

thread_local! {
    /// Tests: every carry list of this thread is searched entry by entry, as before the index (the reference a
    /// layout with the index is compared with)
    pub static SCAN_CARRIES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Tests: the carry entries this thread's layouts set and looked up
    pub static CARRY_CALLS: std::cell::Cell<(u64, u64)> = const { std::cell::Cell::new((0, 0)) };
    /// Tests: the work this thread's carry lookups did, in entries compared by a search plus one for each index probe
    /// (what the carry list's cost is measured in: a count does not move with the machine's load, a time does)
    pub static CARRY_COMPARISONS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[doc(hidden)]
pub type Carry = std::rc::Rc<CarryList>;

#[doc(hidden)]
pub struct MemoEntry {
    #[doc(hidden)]
    pub args: SizeArgs,
    #[doc(hidden)]
    pub result: Sized,
    #[doc(hidden)]
    pub carry: Option<Carry>,
}

#[doc(hidden)]
pub struct Memo {
    #[doc(hidden)]
    pub stamp: u64,
    #[doc(hidden)]
    pub generation: u64,
    #[doc(hidden)]
    pub entries: Vec<MemoEntry>,
}

/// StickyText's key (TextMeasureKey): the text properties and measuring context a kept automatic
/// width depends on. Numbers compare by bits (Luau compares their `tostring`).
#[derive(Clone, Debug, PartialEq)]
#[doc(hidden)]
pub struct StickyKey {
    #[doc(hidden)]
    pub text: Box<[u8]>,
    #[doc(hidden)]
    pub family: Box<[u8]>,
    #[doc(hidden)]
    pub weight: u64,
    #[doc(hidden)]
    pub italic: bool,
    #[doc(hidden)]
    pub text_size: Option<u64>,
    #[doc(hidden)]
    pub rich: bool,
    #[doc(hidden)]
    pub line_height: Option<u64>,
    #[doc(hidden)]
    pub features: crate::gui::features::Features,
    #[doc(hidden)]
    pub x_alignment: Option<u32>,
    #[doc(hidden)]
    pub direction: Option<u32>,
    #[doc(hidden)]
    pub scale: u64,
    #[doc(hidden)]
    pub pixel_scale: u64,
    #[doc(hidden)]
    pub constraint: Option<(Option<u64>, Option<u64>)>,
}

#[doc(hidden)]
pub struct Sticky {
    #[doc(hidden)]
    pub key: StickyKey,
    #[doc(hidden)]
    pub info: TextInfo,
    #[doc(hidden)]
    pub text_box: Option<f64>,
}

/// A label's text as it was laid out for its last text input (pass.rs `Pass::fresh_text`).
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct FreshText {
    /// The inputs' hash: the text, its font, size, spacing, alignments and scale
    #[doc(hidden)]
    pub inputs: u64,
    /// The content box it stands in now (local px)
    #[doc(hidden)]
    pub room: (f64, f64),
    /// TextBounds (absolute px)
    #[doc(hidden)]
    pub bounds: (f64, f64),
    /// The bounds TextFits compares with the box (local px, `TextMeasure::fit_x`)
    #[doc(hidden)]
    pub fit: (f64, f64),
    /// Whether the box has changed since, or the TextBox took or lost the focus
    #[doc(hidden)]
    pub resized: bool,
}

/// Reused per-call vectors of LayoutChildren (no allocation per laid-out container).
#[derive(Default)]
#[doc(hidden)]
pub struct Scratch {
    #[doc(hidden)]
    pub resolved: Vec<Vec<pass::Resolved>>,
    #[doc(hidden)]
    pub pairs: Vec<Vec<Option<(f64, f64)>>>,
    #[doc(hidden)]
    pub boxes: Vec<Vec<Option<f64>>>,
    #[doc(hidden)]
    pub indices: Vec<Vec<usize>>,
}

/// `Layout.Stats` (R_INTERFACE_LAYOUT_STATS=1 prints them after every UpdateAll that ran a pass).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub time: f64,
    pub passes: u64,
    pub computed: u64,
    pub memo: u64,
    pub measures: u64,
    pub stored: u64,
    pub skipped: u64,
    pub moved: u64,
    pub texts: u64,
    /// Number of scroll passes applied (`process_pending_scrolls` entries that moved at least one record)
    pub scroll_passes: u64,
    /// Records a scroll moved (`Pass::moved` while pending scrolls are applied)
    pub scroll_moved: u64,
}

impl Stats {
    pub fn delta_since(&self, before: &Stats) -> Stats {
        Stats {
            time: (self.time - before.time).max(0.0),
            passes: self.passes.saturating_sub(before.passes),
            computed: self.computed.saturating_sub(before.computed),
            memo: self.memo.saturating_sub(before.memo),
            measures: self.measures.saturating_sub(before.measures),
            stored: self.stored.saturating_sub(before.stored),
            skipped: self.skipped.saturating_sub(before.skipped),
            moved: self.moved.saturating_sub(before.moved),
            texts: self.texts.saturating_sub(before.texts),
            scroll_passes: self.scroll_passes.saturating_sub(before.scroll_passes),
            scroll_moved: self.scroll_moved.saturating_sub(before.scroll_moved),
        }
    }
}

/// How many reads of one object's layout properties lay a changed GUI out in a frame: all its properties and all scripts' reads
/// together, wherever they run, those that find nothing changed included, and each write of a ScrollingFrame's CanvasPosition (its
/// reads count for nothing). A later read gets the value as last laid out (install.rs `ensure_read`); only a changed text is still
/// measured, in the box it was last laid out in (pass.rs `measure_in_last_box`). The count starts again at the frame's layout
/// ([`Layout::restart_reads`]). Measured in Studio 0.751 play tests, client and server alike:
/// tools/parity/probes/gui_layout_read_limit.luau, gui_layout_read_text.luau, gui_layout_feedback.luau.
pub const READS_A_FRAME: u32 = 100;
