//! Layout records (runtime/layout/init.luau `Record`) and their comparisons. Every optional field of
//! the Luau record is an `Option` here (`nil` = `None`), and the comparisons follow the Luau `==`
//! on each field (nil == nil, numbers by value).

use std::rc::Rc;

use crate::{InstanceId, gui::text::TextMeasure};


/// 2D affine transform [a, b, c, d, e, f]: x' = a*x + c*y + e, y' = b*x + d*y + f
pub type Transform = [f64; 6];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// `Record.ScrollBars`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollBars {
    pub vertical: bool,
    pub horizontal: bool,
    pub thickness: f64,
    pub border: f64,
    pub scroll_x: f64,
    pub scroll_y: f64,
    pub left: bool,
}

/// A text object's measured text (`LayoutText`'s result); shared by identity like the Luau table.
pub type TextInfo = Rc<TextMeasure>;

/// Cells of a UITableLayout row / column: cell -> rect relative to the row.
pub type Cells = Rc<Vec<(InstanceId, [f64; 4])>>;

/// HeldWidth results per list item (see HeldWidth).
pub type Held = Rc<Vec<(InstanceId, f64)>>;

/// An optional number in a number's 8 bytes (`Option<f64>` takes 16): None is one reserved NaN bit pattern, which no
/// arithmetic produces (a NaN result carries an operand's payload or the default one), and every other value, the
/// other NaNs included, is kept bit for bit. A NaN that does come with the reserved pattern (a script can make any
/// bits: `buffer.readf64`, `string.unpack`) is kept as the default NaN: a number stays a number. Compares like the
/// `Option` it stands for (Luau's `==`: nil == nil, numbers by value).
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct Opt(#[doc(hidden)] pub u64);

impl Opt {
    /// The reserved pattern: a quiet NaN with a payload of its own
    #[doc(hidden)]
    pub const NONE_BITS: u64 = 0x7ff8_5eed_0f0f_0001;
    pub const NONE: Opt = Opt(Self::NONE_BITS);

    #[inline]
    pub fn some(value: f64) -> Opt {
        let bits = value.to_bits();
        Opt(if bits == Self::NONE_BITS { f64::NAN.to_bits() } else { bits })
    }

    #[inline]
    pub fn get(self) -> Option<f64> {
        if self.0 == Self::NONE_BITS { None } else { Some(f64::from_bits(self.0)) }
    }

    #[inline]
    pub fn unwrap_or(self, default: f64) -> f64 {
        if self.0 == Self::NONE_BITS { default } else { f64::from_bits(self.0) }
    }

    #[inline]
    pub fn unwrap_or_else(self, default: impl FnOnce() -> f64) -> f64 {
        if self.0 == Self::NONE_BITS { default() } else { f64::from_bits(self.0) }
    }
}

impl Default for Opt {
    fn default() -> Opt {
        Opt::NONE
    }
}

impl From<Option<f64>> for Opt {
    #[inline]
    fn from(value: Option<f64>) -> Opt {
        match value {
            Some(value) => Opt::some(value),
            None => Opt::NONE,
        }
    }
}

impl PartialEq for Opt {
    #[inline]
    fn eq(&self, other: &Opt) -> bool {
        self.get() == other.get()
    }
}

impl PartialEq<Option<f64>> for Opt {
    #[inline]
    fn eq(&self, other: &Option<f64>) -> bool {
        self.get() == *other
    }
}

impl std::fmt::Debug for Opt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.get().fmt(f)
    }
}

/// X/Y/W/H are in the unrotated frame of the nearest rotated ancestor (what the exporter's matrix
/// composition expects). `outer` is the accumulated ancestor rotation applied to this node's box and
/// `transform` the one applied to its descendants (None when there is no rotation).
///
/// A record is kept in two parts. This one holds what every placed object has and every walk reads (its box, its
/// content box, the terms its children resolve their sizes against, its placement terms): 224 bytes, where the
/// whole record was 880. [`RecordCold`] holds what only some objects have (a rotation's transforms, a scroll
/// window, the terms of a measure or of a layout's item), allocated when one of its fields is first set; a record
/// without it reads every such field as None (`Deref`). Its fields are written through [`Record::cold_mut`] and
/// [`Record::set_cold`], which does not allocate to store a None.
#[derive(Clone, Debug, Default)]
pub struct Record {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub rotation: f64,
    pub scale: f64,
    pub content: Rect,
    pub generation: u64,
    pub version: u64,
    pub text: Option<TextInfo>,
    pub own_rotation: Opt,
    pub parent_width: Opt,
    pub parent_height: Opt,
    pub local_w: Opt,
    pub local_h: Opt,
    pub local_outer_w: Opt,
    pub local_outer_h: Opt,
    pub local_space_w: Opt,
    pub local_space_h: Opt,
    pub text_box: Opt,
    /// `Place`: the six placement terms, each a float32 value (PlaceChild rounds every one to float32); read and
    /// written through `place` / `set_place` (crate-visible, like `cold` and `placed`, for `..Record::default()`)
    #[doc(hidden)]
    pub place: [f32; 6],
    #[doc(hidden)]
    pub cold: Option<Box<RecordCold>>,
    /// The records of this object's laid-out subtree, itself included (a count; not an input or output of the layout)
    pub count: u32,
    pub visible: bool,
    #[doc(hidden)]
    pub placed: bool,
}

/// The fields of a [`Record`] that only some objects have.
#[derive(Clone, Debug, Default)]
pub struct RecordCold {
    pub canvas: Option<Rect>,
    pub window: Option<Rect>,
    pub outer: Option<Transform>,
    /// Where `outer` takes the box's centre, as Studio keeps it in float32 (pass.rs `turned_centre`); None without `outer`
    pub centre: Option<[f64; 2]>,
    pub transform: Option<Transform>,
    pub scroll_bars: Option<ScrollBars>,
    pub sizing_w: Option<f64>,
    pub sizing_h: Option<f64>,
    pub available: Option<f64>,
    pub available_h: Option<f64>,
    /// `Measuring = { X, Y }`
    pub measuring: Option<(bool, bool)>,
    pub held_w: Option<Held>,
    pub item_w: Option<f64>,
    pub item_h: Option<f64>,
    pub size_w: Option<f64>,
    pub size_h: Option<f64>,
    pub gap_w: Option<f64>,
    pub gap_h: Option<f64>,
    pub scroll_max: Option<[f64; 2]>,
    pub measure_w: Option<f64>,
    pub measure_h: Option<f64>,
    pub cells: Option<Cells>,
    pub canvas_place: Option<[f64; 6]>,
    /// A ScrollingFrame's canvas basis inputs (`canvas_basis`) on X and on Y: its local frame size, local canvas (NaN on an
    /// automatic canvas axis) and the canvas's padding at its start and end (pass.rs `apply_scroll`: a scroll places the
    /// children from the new offset less the padding, and lays them out again where it moves the basis)
    pub canvas_basis: Option<[[f64; 4]; 2]>,
    /// `AlignStart = { X, Y }`
    pub align_start: Option<(bool, bool)>,
    pub local_sizing_w: Option<f64>,
    pub local_sizing_h: Option<f64>,
    /// The axis of the list a flex item is in, in the item's second measure: along it, what is below the item's scaled boxes has those
    /// boxes for its room (pass.rs `layout_children`)
    pub boxed: Option<u8>,
    /// The main axis of the flex item whose first measure this container is in: the scaled Padding of an automatic list in it counts
    /// against the whole room there (pass.rs `extent_visit`)
    pub gap_room: Option<u8>,
    /// What this object's own Size asks for before its constraints or its parent's layout change it, in its local units: what its
    /// childless automatic children count their Size against (pass.rs `layout_children`)
    pub asked: Option<(f64, f64)>,
    /// What a scaled box in an automatic object makes of the room it was first measured in, twice over (local units; None on an axis
    /// that has no such room): the least its automatic text counts its Size against (pass.rs `layout_children`)
    pub leaf: Option<(Option<f64>, Option<f64>)>,
    /// What the automatic items of the object's own list size against where that isn't its content box: the grid cell or the Size its
    /// own parent's layout took it from, less its padding (local units).
    pub whole: Option<(Option<f64>, Option<f64>)>,
    /// How high the text of a label counts for a frame automatic on Y (pass.rs `text_down`)
    pub text_down: Option<f64>,
}

impl RecordCold {
    const EMPTY: RecordCold = RecordCold {
        canvas: None,
        window: None,
        outer: None,
        centre: None,
        transform: None,
        scroll_bars: None,
        sizing_w: None,
        sizing_h: None,
        available: None,
        available_h: None,
        measuring: None,
        held_w: None,
        item_w: None,
        item_h: None,
        size_w: None,
        size_h: None,
        gap_w: None,
        gap_h: None,
        scroll_max: None,
        measure_w: None,
        measure_h: None,
        cells: None,
        canvas_place: None,
        canvas_basis: None,
        align_start: None,
        local_sizing_w: None,
        local_sizing_h: None,
        boxed: None,
        gap_room: None,
        asked: None,
        leaf: None,
        whole: None,
        text_down: None,
    };

    /// same_inputs' cold fields
    fn same_inputs(&self, b: &RecordCold) -> bool {
        let a = self;
        a.same_shape(b) && a.outer == b.outer && a.centre == b.centre && a.transform == b.transform
    }

    /// same_shape's cold fields
    fn same_shape(&self, b: &RecordCold) -> bool {
        let a = self;
        a.sizing_w == b.sizing_w
            && a.sizing_h == b.sizing_h
            && a.available == b.available
            && a.available_h == b.available_h
            && a.item_w == b.item_w
            && a.item_h == b.item_h
            && a.size_w == b.size_w
            && a.size_h == b.size_h
            && a.gap_w == b.gap_w
            && a.gap_h == b.gap_h
            && a.measure_w == b.measure_w
            && a.measure_h == b.measure_h
            && a.local_sizing_w == b.local_sizing_w
            && a.local_sizing_h == b.local_sizing_h
            && a.boxed == b.boxed
            && a.asked == b.asked
            && a.leaf == b.leaf
            && a.whole == b.whole
            && a.text_down == b.text_down
            && same_cells(&a.cells, &b.cells)
    }
}

/// What a record without a cold part reads: every field None. (Shared by every thread: it holds no `Rc`, and nothing
/// writes it.)
struct EmptyCold(RecordCold);
unsafe impl Sync for EmptyCold {}
static EMPTY_COLD: EmptyCold = EmptyCold(RecordCold::EMPTY);

impl std::ops::Deref for Record {
    type Target = RecordCold;

    #[inline]
    fn deref(&self) -> &RecordCold {
        match &self.cold {
            Some(cold) => cold,
            None => &EMPTY_COLD.0,
        }
    }
}

fn same_cells(a: &Option<Cells>, b: &Option<Cells>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            if Rc::ptr_eq(a, b) {
                return true;
            }
            for (cell, rect) in a.iter() {
                match b.iter().find(|(other, _)| other == cell) {
                    Some((_, other)) if other == rect => {}
                    _ => return false,
                }
            }
            b.iter().all(|(cell, _)| a.iter().any(|(other, _)| other == cell))
        }
        _ => false,
    }
}

impl Record {
    /// A record of a rectangle alone, visible and unscaled (what a host places beside an object, as a selection image)
    pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Record {
        Record { x, y, w, h, scale: 1.0, visible: true, ..Record::default() }
    }

    /// The cold part, made when the record has none
    #[inline]
    pub fn cold_mut(&mut self) -> &mut RecordCold {
        self.cold.get_or_insert_with(Default::default)
    }

    /// Sets one cold field. A None stored in a record without a cold part changes nothing (the field reads None).
    #[inline]
    pub fn set_cold<T>(&mut self, value: Option<T>, field: impl FnOnce(&mut RecordCold) -> &mut Option<T>) {
        if value.is_none() && self.cold.is_none() {
            return;
        }
        *field(self.cold_mut()) = value;
    }

    /// `Place`
    #[inline]
    pub fn place(&self) -> Option<[f64; 6]> {
        self.placed.then(|| self.place.map(f64::from))
    }

    /// Sets `Place`: six float32 values (kept as such)
    #[inline]
    pub fn set_place(&mut self, place: Option<[f64; 6]>) {
        match place {
            Some(place) => {
                debug_assert!(place.iter().all(|v| v.is_nan() || f64::from(*v as f32) == *v), "placement terms are float32 values: {place:?}");
                self.place = place.map(|v| v as f32);
                self.placed = true;
            }
            None => {
                self.place = [0.0; 6];
                self.placed = false;
            }
        }
    }

    /// Copies `from`'s `Place`
    #[inline]
    pub fn copy_place(&mut self, from: &Record) {
        self.place = from.place;
        self.placed = from.placed;
    }

    /// Whether neither record has a cold part (every cold field of both is None, so they compare equal)
    #[inline]
    fn both_plain(&self, b: &Record) -> bool {
        self.cold.is_none() && b.cold.is_none()
    }

    /// Whether two records place a subtree identically (every input its layout reads from the record).
    pub fn same_inputs(&self, b: &Record) -> bool {
        let a = self;
        a.x == b.x
            && a.y == b.y
            && a.w == b.w
            && a.h == b.h
            && a.rotation == b.rotation
            && a.scale == b.scale
            && a.visible == b.visible
            && a.own_rotation == b.own_rotation
            && a.parent_width == b.parent_width
            && a.parent_height == b.parent_height
            && a.local_w == b.local_w
            && a.local_h == b.local_h
            && a.local_outer_w == b.local_outer_w
            && a.local_outer_h == b.local_outer_h
            && a.local_space_w == b.local_space_w
            && a.local_space_h == b.local_space_h
            && a.text_box == b.text_box
            && a.content == b.content
            && (a.both_plain(b) || RecordCold::same_inputs(a, b))
    }

    /// Whether a re-laid-out record shows the same thing as the previous one (exported content).
    pub fn same_output(&self, b: &Record) -> bool {
        let a = self;
        match (&a.text, &b.text) {
            (None, None) => {}
            (Some(ta), Some(tb)) if Rc::ptr_eq(ta, tb) => {}
            (Some(ta), Some(tb)) => {
                if !ta.same_drawing(tb) {
                    return false;
                }
            }
            _ => return false,
        }
        a.same_inputs(b) && (a.both_plain(b) || (a.canvas == b.canvas && a.window == b.window && a.scroll_bars == b.scroll_bars))
    }

    /// Whether two records give the same hit-testing geometry (every field `input/hit.rs` reads from a record).
    pub fn same_hit_geometry(&self, b: &Record) -> bool {
        let a = self;
        a.x == b.x
            && a.y == b.y
            && a.w == b.w
            && a.h == b.h
            && a.rotation == b.rotation
            && a.own_rotation == b.own_rotation
            && a.visible == b.visible
            && a.scale == b.scale
            && (a.both_plain(b) || (a.outer == b.outer && a.centre == b.centre && a.window == b.window))
    }

    /// Whether two records differ at most in where they are (position, rotation transforms,
    /// rotation, visibility): the subtree keeps every size and placement term and can be moved.
    pub fn same_shape(&self, b: &Record) -> bool {
        let a = self;
        a.w == b.w
            && a.h == b.h
            && a.scale == b.scale
            && a.own_rotation == b.own_rotation
            && a.parent_width == b.parent_width
            && a.parent_height == b.parent_height
            && a.local_w == b.local_w
            && a.local_h == b.local_h
            && a.local_outer_w == b.local_outer_w
            && a.local_outer_h == b.local_outer_h
            && a.local_space_w == b.local_space_w
            && a.local_space_h == b.local_space_h
            && a.text_box == b.text_box
            && a.content.w == b.content.w
            && a.content.h == b.content.h
            && (a.both_plain(b) || RecordCold::same_shape(a, b))
    }
}
