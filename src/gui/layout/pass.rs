//! One layout pass: sizing (AutomaticSize and its measure passes, constraints), placement (float32 emulation), layouts
//! (UIListLayout with flex, UIGridLayout, UIPageLayout, UITableLayout), ScrollingFrames, `store` with its incremental rules,
//! roots and scrolling. Every expression keeps its evaluation order and float32 steps: results are compared to the bit
//! with Studio.

use std::hash::{Hash, Hasher};
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet, FxHasher};

use super::{
    Carry, CarryEntry, CarryList, FreshText, Layout, Memo, MemoEntry, SizeArgs, Sized, Sticky, StickyProbe,
    ids::{E, F, Ids},
    record::{Cells, Opt, Rect, Record, ScrollBars, TextInfo, Transform, absolute_position, rotation_about},
};
use crate::{
    ClassId, Hooks, InstanceId, K, NameId, Reflection, State,
    gui::{
        cache_counts::{self, Cache},
        features::Features,
        num::{clamp, f32r, lmax, lmin},
        styled::{self, Part, PartRef},
        text::{SizeConstraint, TextDirection, TextLayouter, TextMeasure, TextObject, Truncate},
    },
    instance as core,
    styles,
    value::{Str, Value},
};

#[doc(hidden)]
pub use r_engine_kinds::gui::layout::pass::in_kinds;
pub(crate) use in_kinds::{Below, Line, ListScratch, Resolved};
use crate::gui::features::in_gui::FeaturesInGui as _;

const INF: f64 = f64::INFINITY;
const MEMO_LIMIT: usize = 8;
const SOURCE_SANS: &[u8] = b"rbxasset://fonts/families/SourceSansPro.json";

/// An offset scaled by UIScale where the engine stores the result in a UDim (int32 offset): the
/// float32 product truncated towards zero.
fn scaled_offset(offset: f64, scale: f64) -> f64 {
    let product = f32r(offset * f32r(scale));
    if product >= 0.0 { product.floor() } else { product.ceil() }
}

/// Measured (layout-probe-autoavail): the space an object may grow into along an axis blends the
/// space on both sides of its position by its AnchorPoint: (1 - a) x (available - p) + a x p.
fn growth_space(available: f64, near: f64, anchor: f64) -> f64 {
    let a = clamp(anchor, 0.0, 1.0);
    if a >= 1.0 {
        return near;
    }
    if available == INF {
        return INF;
    }
    if a <= 0.0 {
        return available - near;
    }
    (1.0 - a) * (available - near) + a * near
}

/// A record's content size in unscaled local units (what its children size and position against).
fn local_content(record: &Record) -> (f64, f64) {
    let scale = record.scale;
    let width = record.local_sizing_w.or(record.sizing_w.map(|v| v / scale)).or(record.local_w.get()).unwrap_or(record.content.w / scale);
    let height = record.local_sizing_h.or(record.sizing_h.map(|v| v / scale)).or(record.local_h.get()).unwrap_or(record.content.h / scale);
    (width, height)
}

/// What a list lays its items out in (`list_layout`).
fn list_content(record: &Record) -> (f64, f64) {
    if record.align_start.is_none() {
        return local_content(record);
    }
    (record.local_w.unwrap_or(record.content.w / record.scale), record.local_h.unwrap_or(record.content.h / record.scale))
}

/// What a scroll did to a laid-out ScrollingFrame's canvas (`Pass::apply_scroll`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scrolled {
    /// Nothing moved.
    No,
    /// The canvas moved: its children only move with it.
    Moved,
    /// The canvas moved and its basis changed: its children are laid out again.
    Basis,
}

/// What Locate reads from the parent record.
#[derive(Clone, Copy)]
struct ParentPlace {
    transform: Option<Transform>,
    rotation: f64,
    visible: bool,
    /// The parent's centre before any turn, and where its own ancestors' turns put it
    centre: [f64; 2],
    turned: [f64; 2],
}

impl ParentPlace {
    fn of(record: &Record) -> ParentPlace {
        let centre = [f32r(record.x + f32r(record.w * 0.5)), f32r(record.y + f32r(record.h * 0.5))];
        ParentPlace {
            transform: record.transform,
            rotation: record.rotation,
            visible: record.visible,
            centre,
            turned: record.centre.unwrap_or(centre),
        }
    }
}

/// Where a turned parent puts the `centre` of an object in it: the parent's turned centre and the object's offset from the
/// parent's centre turned by the parent's whole rotation, each step in float32, the angle's radians too. Every turned object
/// in three Studio 0.751 recordings (ui-draw/rotation-nested, ui-layout/rotation-values, ui-layout/absolute: 75 of 75
/// AbsolutePositions; the matrix in double gave 74, and double radians miss two beyond 360 degrees).
fn turned_centre(parent: &ParentPlace, centre: [f64; 2]) -> [f64; 2] {
    let radians = f32r(f32r(parent.rotation) * f32r(std::f64::consts::PI / 180.0));
    let (cos, sin) = (f32r(radians.cos()), f32r(radians.sin()));
    let [dx, dy] = [f32r(centre[0] - parent.centre[0]), f32r(centre[1] - parent.centre[1])];
    [
        f32r(parent.turned[0] + f32r(f32r(cos * dx) - f32r(sin * dy))),
        f32r(parent.turned[1] + f32r(f32r(sin * dx) + f32r(cos * dy))),
    ]
}

/// Moves a placed record's content origin to `start` local units below its top (an aspect holder whose box is shorter
/// than its padding, ComputeSize's `start_y`).
fn start_at(record: &mut Record, start: f64) {
    if let Some(mut place) = record.place() {
        place[5] = f32r(start * record.scale);
        record.set_place(Some(place));
        record.content.y = f32r(record.y + place[5]);
    }
}

/// [`start_at`] along X (`start_x`).
fn start_across(record: &mut Record, start: f64) {
    if let Some(mut place) = record.place() {
        place[4] = f32r(start * record.scale);
        record.set_place(Some(place));
        record.content.x = f32r(record.x + place[4]);
    }
}

/// Positions a record inside its parent from its placement terms, its content origin and its
/// rotation transforms (Locate). Measured (layout-probe-f32): the engine works in float32 and stores
/// the centre; AbsolutePosition reads back through it.
fn locate(record: &mut Record, origin_x: f64, origin_y: f64, parent: ParentPlace, visible: bool) {
    let place = record.place().expect("placed record");
    let half_w = f32r(record.w * 0.5);
    let half_h = f32r(record.h * 0.5);
    let x = f32r(f32r(f32r(f32r(origin_x + place[0]) - place[1]) + half_w) - half_w);
    let y = f32r(f32r(f32r(f32r(origin_y + place[2]) - place[3]) + half_h) - half_h);
    record.x = x;
    record.y = y;
    record.content.x = f32r(x + place[4]);
    record.content.y = f32r(y + place[5]);
    let own_rotation = record.own_rotation.unwrap_or(0.0);
    let outer = parent.transform;
    let centre = outer.map(|_| turned_centre(&parent, [f32r(x + half_w), f32r(y + half_h)]));
    let mut inner = outer;
    if own_rotation != 0.0 {
        let (center_x, center_y) = (x + record.w / 2.0, y + record.h / 2.0);
        // (under a turned parent: by its whole rotation in one turn, about its centre as float32 keeps it)
        inner = Some(match centre {
            Some([to_x, to_y]) => {
                let turned = rotation_about(parent.rotation + own_rotation, center_x, center_y);
                [turned[0], turned[1], turned[2], turned[3], turned[4] + (to_x - center_x), turned[5] + (to_y - center_y)]
            }
            None => rotation_about(own_rotation, center_x, center_y),
        });
    }
    record.set_cold(outer, |cold| &mut cold.outer);
    record.set_cold(centre, |cold| &mut cold.centre);
    record.set_cold(inner, |cold| &mut cold.transform);
    record.rotation = parent.rotation + own_rotation;
    record.visible = parent.visible && visible;
}

/// Positions a ScrollingFrame's window and canvas from its record position and canvas terms;
/// returns the canvas content origin its children are placed from (LocateCanvas). Measured (fixtures/layout-canvas-basis,
/// -basis2, -window.luau, layout-f32-lists2.luau; a 0.747 client at 1x, 1.5x and 2x, UIScale 0.6 to 1.45): the canvas
/// starts at f32(x - m) for the frame's x and the distance its scroll moves it, m (`canvas_offset`), and a child is placed
/// from there in float32; in double a frame scrolled by a fractional logical offset put some children an ulp off. Its children
/// are placed from the content origin, the local offset less the canvas's padding taken through the scale (`content_offset`).
fn locate_canvas(record: &mut Record) -> (f64, f64) {
    let place = record.canvas_place.expect("canvas place");
    let (x, y) = (record.x, record.y);
    let cold = record.cold_mut();
    let window = cold.window.get_or_insert_with(Rect::default);
    window.x = x + place[0];
    window.y = y;
    let canvas = cold.canvas.get_or_insert_with(Rect::default);
    canvas.x = f32r(f32r(x + place[1]) - place[2]);
    canvas.y = f32r(y - place[3]);
    (f32r(f32r(x + place[1]) - place[4]), f32r(y - place[5]))
}

/// How far before the frame's corner a ScrollingFrame's canvas children are placed from on an axis: its scroll offset `offset`
/// in local units less the canvas's padding there, `pad` (local units), back through the scale, f32(f32(o' - pad) x s).
/// Measured (fixtures/layout-canvas-padding.luau, a 0.747 client at 1x, 1.5x and 2x: UIPadding offsets, scales and both
/// under UIScale 0.6 to 1.45, five scrolls): 1,245 of 1,260 child positions (the padding taken through the scale apart,
/// as before, 1,160; one frame's 15 children are an ulp off, r-interface.md CANVAS-PADDING-ORIGIN). Without padding it is
/// `canvas_offset`.
fn content_offset(offset: f64, pad: f64, scale: f64) -> f64 {
    if pad == 0.0 {
        return canvas_offset(offset, scale);
    }
    f32r(f32r(local_units(offset, scale) - pad) * scale)
}

/// A ScrollingFrame's scroll offset on an axis: its float32 CanvasPosition rounded to whole device px (half up), in
/// float32 logical px (a clamp to 444.99998 reads 445 and scrolls 668 device px at 1.5x, as 445 does:
/// fixtures/layout-canvas-unparented.luau cell_scaled_over; 20 device px at 1.5x is 13.333333, as `locate_canvas` needs).
fn scroll_offset(scroll: f64, dpi: f64) -> f64 {
    f32r((f32r(scroll) * dpi + 0.5).floor() / dpi)
}

/// How far a ScrollingFrame's canvas is moved by its scroll offset `offset` (`scroll_offset`) in a frame of scale `scale`: the
/// client keeps the offset in local units, f32(o x f32(1 / scale)) (as `canvas_basis` does), and places the canvas back
/// through the scale, f32(that x scale). Measured (fixtures/layout-canvas-window.luau; a 0.747 client at 1x, 1.5x and 2x,
/// UIScale 0.885 and 1.3): 22 px under UIScale 1.3 moves it 21.999998, which put two children of a frame at y = 15 an ulp
/// off; over every canvas fixture, 3,868 of 3,868 child positions.
fn canvas_offset(offset: f64, scale: f64) -> f64 {
    let inverse = f32r(1.0 / scale);
    // (a UIScale of 0 has no local units: the offset as it is, as before)
    if !inverse.is_finite() {
        return f32r(offset);
    }
    f32r(f32r(offset * inverse) * scale)
}

/// The size a ScrollingFrame's children size against on an axis, in float32 local units: a 0.747 client keeps the canvas
/// as its two edges' insets from the frame's (the far one W - (C - o)), so the basis is f32(f32(W + o) - f32(W - f32(C - o)))
/// for the frame's size W, its scroll offset o in whole device px and the canvas C, each in the frame's local units: W its
/// own (unscaled) size, o and C multiplied by f32(1 / scale). Measured (fixtures/layout-canvas-basis and -basis2.luau,
/// layout-f32-lists2.luau, 1x and 1.5x, a (1, 0, 1, 0) child reading it): an ulp off the canvas in about a fifth of the
/// frames, whatever the frame's position; without a UIScale the old basis (the canvas) fitted 216 of 256 cells, this one
/// all 256; with fixtures/layout-canvas-window.luau (UIScale 0.6 to 1.45, 1x, 1.5x and 2x) all 3,868 child sizes measured
/// (W / s, o / s and C / s fitted 156 of the 192 UIScale'd (1, 0, 1, 0) children of -basis2). `canvas` is in local units
/// already (`local_units`, or an inset axis's window cut from the frame's local size). A canvas's UIPadding (`start`, `end`,
/// local units, its scale against the canvas there) moves the insets: f32(f32(W + f32(o - start)) - f32(W - f32(f32(C - o) -
/// end))). Measured (fixtures/layout-canvas-padding.luau, a 0.747 client at 1x, 1.5x and 2x): 1,260 of 1,260 child sizes
/// (the canvas padded first, as before, 938).
fn canvas_basis(frame: f64, offset: f64, canvas: f64, start: f64, end: f64, scale: f64) -> f64 {
    let (frame, offset, canvas) = (f32r(frame), local_units(offset, scale), f32r(canvas));
    f32r(f32r(frame + f32r(offset - start)) - f32r(frame - f32r(f32r(canvas - offset) - end)))
}

/// `value` logical px in a frame's local units under a UIScale `scale`, f32(value x f32(1 / scale)) (`canvas_basis`).
fn local_units(value: f64, scale: f64) -> f64 {
    let inverse = f32r(1.0 / scale);
    // (a UIScale of 0 has no local units: divided, as before)
    f32r(if inverse.is_finite() { value * inverse } else { value / scale })
}

/// Whether a text object's first TextBounds read after this new layout of its text still gets the value it reported before.
/// Measured in a 0.747 client (fixtures/text-probe-first-read.luau, data/studio/text-first-read.json: every pair of 18 texts
/// in four faces, unwrapped / wrapped / rich labels, TextButtons and TextBoxes, UIScale 0.885 and 1.3, tabs, newlines and
/// TextSize / FontFace / Size writes, at device scales 1, 1.5 and 2): the read is stale when the float32 change of the
/// unrounded TextBounds.X (logical px) is exactly the advance in device px of the last run of spaces or tabs on the new
/// text's last line, so at 1x "Hello" -> "Hello " and "a  " -> "a ", at other scales a rare coincidence (two runs on one
/// line and wrapped 30 px labels: the parity backlog's probe/r-interface-R100-LAYOUT-2 tb_runs, 1x and 1.5x). The next read,
/// or the frame's layout, gives the new value. Never for rich text, nor (`Pass::text_bounds_may_hold`) a TextBox, TextScaled
/// text or an AutomaticSize label the write resizes. A label never laid out compares with 0 (it reports (0, 0) until then).
#[doc(hidden)]
pub fn holds_text_bounds(old: Option<&TextMeasure>, info: &TextMeasure, dpi: f64) -> bool {
    if info.rich || old.is_some_and(|old| old.width == info.width) {
        return false;
    }
    let inverse = f32r(1.0 / dpi);
    let exact = |info: &TextMeasure| f32r(info.width * inverse);
    let before = old.map_or(0.0, exact);
    // (float32 and exact: at UIScale 0.885 and 1.5x a change of 4.0000005 is not a 4 px space where one of 4.0 is)
    let change = f32r(exact(info) - before).abs();
    // Plain space/tab advances are whole device px (round_pen), so a non-positive or fractional change cannot match.
    if change.is_nan() || change <= 0.0 || change.fract() != 0.0 {
        return false;
    }
    // (only the last line's last run counts, `TextMeasure::last_run`: in a narrow wrapped label "aa bb" -> "aa bb " is stale,
    // "aa" -> "aa \nbb" not, and a run a wrap ends a line with is not the last line's (the parity backlog's
    // probe/r-interface-R100-LAYOUT-2 tb_runs: a 30 px wrapped label's "a  b" -> " a b", "a  b  " -> "a  b" read fresh; of two runs
    // on one line the last counts, "ab " -> "a b\t" is stale by the tab's 20 px)
    info.last_run > 0.0 && change == info.last_run
}

/// `size` with its share `weight / total` of `free`, in float32 as Studio adds it: f32(size + f32(free x f32(weight / total))).
/// Studio 0.751, recordings ui-layout/flex-advanced, ui-layout/visible-in-layouts and ui-layout/table-layout of 2026-12-17: a
/// third of 62 on a 50 px item is 70.6666718, 1 / 2.5 of 218 on a 60 px one 147.200012, 280 / 330 of -82 on a 70 px one 0.424240112.
fn with_share(size: f64, free: f64, weight: f64, total: f64) -> f64 {
    f32r(size + f32r(free * f32r(weight / total)))
}

/// Distributes `free` over `sizes`: growth by ratio, shrinkage weighted by ratio x size with items
/// frozen at zero (measured: CSS-like flex-shrink). `limits`: each item's (min, max), or empty when none has any. An item
/// its limit stops keeps the limit, and the others share what it leaves (Studio 0.751, recording
/// ui-layout/flex-advanced/2026-12-17: 198 px over three growing items of 50, 50 and 80 px, the first with a MaxSize of 90, make
/// 90, 129 and 159; a MinSize holds a shrinking one the same way).
fn distribute(sizes: &mut [f64], grow: &[f64], shrink: &[f64], limits: &[(f64, f64)], free: f64) {
    if free > 0.0 {
        let mut total = 0.0;
        for value in grow {
            total += value;
        }
        if total <= 0.0 {
            return;
        }
        if limits.is_empty() {
            for index in 0..sizes.len() {
                if grow[index] > 0.0 {
                    sizes[index] = with_share(sizes[index], free, grow[index], total);
                }
            }
            return;
        }
        let base: Vec<f64> = sizes.to_vec();
        let mut frozen = vec![false; sizes.len()];
        loop {
            let (mut total, mut remaining) = (0.0, free);
            for index in 0..sizes.len() {
                if frozen[index] {
                    remaining -= sizes[index] - base[index];
                } else {
                    total += grow[index];
                }
            }
            if total <= 0.0 {
                return;
            }
            let mut stopped = false;
            for index in 0..sizes.len() {
                if !frozen[index] && grow[index] > 0.0 {
                    let target = with_share(base[index], remaining, grow[index], total);
                    let most = lmax(limits[index].1, base[index]);
                    frozen[index] = target > most;
                    stopped |= frozen[index];
                    sizes[index] = lmin(target, most);
                }
            }
            if !stopped {
                return;
            }
        }
    }
    if free >= 0.0 {
        return;
    }
    let base: Vec<f64> = sizes.to_vec();
    let mut frozen = vec![false; sizes.len()];
    loop {
        let mut weight = 0.0;
        let mut remaining = free;
        for index in 0..sizes.len() {
            if frozen[index] {
                remaining += base[index] - sizes[index];
            } else if shrink[index] > 0.0 {
                weight += shrink[index] * base[index];
            }
        }
        if weight <= 0.0 {
            return;
        }
        let mut violated = false;
        for index in 0..sizes.len() {
            if !frozen[index] && shrink[index] > 0.0 {
                let mut target = with_share(base[index], remaining, shrink[index] * base[index], weight);
                let least = limits.get(index).map_or(0.0, |limit| lmin(lmax(limit.0, 0.0), base[index]));
                if target < least {
                    target = least;
                    frozen[index] = true;
                    violated = true;
                }
                sizes[index] = target;
            }
        }
        if !violated {
            return;
        }
        for index in 0..sizes.len() {
            if !frozen[index] {
                sizes[index] = base[index];
            }
        }
    }
}

/// Start offset and gap for Space* distributions (None: not a Space* mode).
fn space_distribution(mode: u8, available: f64, sum: f64, count: f64, gap: f64) -> (Option<f64>, f64) {
    let free = available - sum;
    if mode == E::SPACE_BETWEEN {
        if count > 1.0 {
            return (Some(0.0), lmax(gap, free / (count - 1.0)));
        }
        return (Some(0.0), gap);
    } else if mode == E::SPACE_AROUND || mode == E::SPACE_EVENLY {
        let distributed = if mode == E::SPACE_AROUND { free / lmax(count, 1.0) } else { free / (count + 1.0) };
        let between = lmax(gap, distributed);
        return (Some((available - sum - (count - 1.0) * between) / 2.0), between);
    }
    (None, gap)
}

fn aligned_start(alignment: u8, available: f64, used: f64) -> f64 {
    if alignment == E::CENTER {
        (available - used) / 2.0
    } else if alignment == E::BOTTOM || alignment == E::RIGHT {
        available - used
    } else {
        0.0
    }
}

/// `aligned_start` in float32 local units, as a client aligns list and grid content (fixtures/layout-f32-lists2.luau,
/// layout-f32-grids.luau): centred f32(f32(available - used) x 0.5), at the far end f32(available - used).
fn aligned_start_f32(alignment: u8, available: f64, used: f64) -> f64 {
    if alignment == E::CENTER {
        f32r(f32r(available - used) * 0.5)
    } else if alignment == E::BOTTOM || alignment == E::RIGHT {
        f32r(available - used)
    } else {
        0.0
    }
}

/// A UIGridLayout's cells in its container's local units (`Pass::grid_layout`).
pub(crate) struct GridPlan {
    /// each flow item's centre from the container's content origin
    centres: Vec<(f64, f64)>,
    /// each flow item's size: the stride less the padding, or what its constraints make of it
    sizes: Vec<(f64, f64)>,
    /// AbsoluteContentSize before the container's scale
    extent: (f64, f64),
    /// CellPadding, resolved
    pad: (f64, f64),
    /// AbsoluteCellSize (a client reports it in local units, without UIScale)
    cell: (f64, f64),
    /// AbsoluteCellCount
    count: (f64, f64),
}

/// The cells one grid item takes: `slots` along its line from `slot`, over `lines` lines from `line`
#[derive(Clone, Copy)]
struct GridBlock {
    line: f64,
    slot: f64,
    lines: f64,
    slots: f64,
}

/// The cells each item of a grid takes when a constraint makes one larger than its `cell`: as many as it covers with the padding
/// between them, at the first place from the item before it on where the line has that many free; the next items go around it.
/// Studio 0.751, recording ui-layout/size-constraint/2026-12-17, GridSpan (50 x 40 cells 5 px apart, five to a line): an item with a
/// MinSize of (105, 40) takes the second and third cells, so the fifth item starts the second line; with a MinSize of (50, 85) it
/// takes the second and third lines, the items after it stay on the second, and the content is three lines high. Where a block
/// wider than its line goes (a line of its own) is our choice.
fn grid_blocks(sizes: &[(f64, f64)], cell: (f64, f64), pad: (f64, f64), stride: (f64, f64), horizontal: bool, per_line: f64) -> Vec<GridBlock> {
    let span = |size: f64, cell: f64, pad: f64, stride: f64| if size > cell && stride > 0.0 { clamp(((size + pad) / stride - 1e-5).ceil(), 1.0, MOST_CELLS) } else { 1.0 };
    let per_line = per_line as usize;
    let mut taken: FxHashSet<(usize, usize)> = FxHashSet::default();
    let (mut line, mut slot) = (0, 0);
    let mut blocks = Vec::with_capacity(sizes.len());
    for size in sizes {
        let (wide, high) = (span(size.0, cell.0, pad.0, stride.0), span(size.1, cell.1, pad.1, stride.1));
        let (slots, lines) = if horizontal { (wide, high) } else { (high, wide) };
        let (along, down) = ((slots as usize).min(per_line), lines as usize);
        while slot + along > per_line || (slot..slot + along).any(|at| (line..line + down).any(|row| taken.contains(&(row, at)))) {
            slot += 1;
            if slot + along > per_line {
                (line, slot) = (line + 1, 0);
            }
        }
        for row in line..line + down {
            taken.extend((slot..slot + along).map(|at| (row, at)));
        }
        blocks.push(GridBlock { line: line as f64, slot: slot as f64, lines, slots });
        slot += along;
    }
    blocks
}

/// The most cells `grid_blocks` gives one item on an axis (an unlimited MinSize must not fill memory)
const MOST_CELLS: f64 = 1024.0;

#[inline]
fn number_key(value: f64) -> u64 {
    if value.is_nan() { f64::NAN.to_bits() } else { value.to_bits() }
}

/// A text object's property as a client lays it out: the styled value where a style gives one (styled.rs; the own value
/// while `seen` is false)
#[inline]
fn read(state: &State, seen: bool, id: InstanceId, name: NameId) -> Option<&Value> {
    styled::seen_get(state, seen, Part::Instance(id), name)
}

/// Whether a text object shows its PlaceholderText: an empty TextBox.
fn shows_placeholder(state: &State, ids: &Ids, reflection: &Reflection, seen: bool, id: InstanceId) -> bool {
    let empty = match read(state, seen, id, ids.n.Text) {
        Some(Value::String(s)) => s.as_bytes().is_empty(),
        _ => true,
    };
    empty && reflection.class(state.dom.at(id).class).is_a(ids.c.TextBox)
}

/// RichText as the text is laid out. Measured (fixtures/text-probe-placeholder.luau, Roblox 0.747 client): a
/// placeholder is plain text under RichText too, its tags shown and measured ("<b>Search</b> for <i>items</i>" is 257 px
/// wide at TextSize 24, where the rich text would be 134). The TextBox that has the focus shows its tags (documented,
/// TextBox.RichText).
fn lays_out_rich(state: &State, ids: &Ids, reflection: &Reflection, seen: bool, id: InstanceId) -> bool {
    matches!(read(state, seen, id, ids.n.RichText), Some(Value::Bool(true)))
        && state.focused_text_box != Some(id)
        && !shows_placeholder(state, ids, reflection, seen, id)
}

/// DisplayText: Text, or PlaceholderText for an empty TextBox.
fn display_text<'s>(state: &'s State, ids: &Ids, reflection: &Reflection, seen: bool, id: InstanceId) -> &'s [u8] {
    let text = match read(state, seen, id, ids.n.Text) {
        Some(Value::String(s)) => s.as_bytes(),
        _ => b"",
    };
    if text.is_empty() && reflection.class(state.dom.at(id).class).is_a(ids.c.TextBox) {
        return match read(state, seen, id, ids.n.PlaceholderText) {
            Some(Value::String(s)) => s.as_bytes(),
            _ => b"",
        };
    }
    text
}

/// FontOf (FontInternal.Parts): family, weight value, italic.
fn font_of<'s>(state: &'s State, ids: &Ids, reflection: &Reflection, seen: bool, id: InstanceId) -> (&'s [u8], f64, bool) {
    match read(state, seen, id, ids.n.FontFace) {
        Some(Value::Font(font)) => {
            let weight = reflection.enum_item_info(font.weight).value;
            let italic = ids.code(Some(&Value::EnumItem(font.style))) == E::ITALIC;
            (font.family.as_bytes(), weight, italic)
        }
        _ => (SOURCE_SANS, 400.0, false),
    }
}

/// The text properties LayoutText reads (`constraint` resolved once by the caller from `first_part_of`).
fn text_object<'s>(
    state: &'s State,
    ids: &Ids,
    reflection: &Reflection,
    seen: bool,
    id: InstanceId,
    constraint: Option<SizeConstraint>,
) -> TextObject<'s> {
    let n = &ids.n;
    let get = |name: NameId| read(state, seen, id, name);
    let number = |name: NameId| get(name).and_then(Value::as_number);
    let is_true = |name: NameId| matches!(get(name), Some(Value::Bool(true)));
    let (family, weight, italic) = font_of(state, ids, reflection, seen, id);
    let truncate = match ids.code(get(n.TextTruncate)) {
        E::AT_END => Truncate::AtEnd,
        E::SPLIT_WORD => Truncate::SplitWord,
        _ => Truncate::None,
    };
    let rich = lays_out_rich(state, ids, reflection, seen, id);
    let direction = match get(n.TextDirection) {
        Some(Value::EnumItem(item)) => TextDirection::from_value(reflection.enum_item_info(*item).value),
        _ => TextDirection::Auto,
    };
    TextObject {
        text: display_text(state, ids, reflection, seen, id),
        rich,
        family: std::str::from_utf8(family).unwrap_or(""),
        weight,
        style: if italic { "italic" } else { "normal" },
        wrapped: is_true(n.TextWrapped),
        scaled: is_true(n.TextScaled),
        text_size: number(n.TextSize).unwrap_or(14.0),
        line_height: number(n.LineHeight).unwrap_or(1.0),
        truncate,
        direction,
        constraint,
        // Measured (fixtures/text-probe-boxwrap.luau, 0.747 client): a TextBox wraps its plain text (its placeholder too)
        // keeping only the whitespace that fits on a line; rich text wraps as in a label
        box_wrap: !rich && reflection.class(state.dom.at(id).class).is_a(ids.c.TextBox),
        billboard: false,
        features: features_of(state, ids, seen, id),
    }
}

/// OpenTypeFeatures as the text is shaped with it
fn features_of(state: &State, ids: &Ids, seen: bool, id: InstanceId) -> Features {
    match read(state, seen, id, ids.n.OpenTypeFeatures) {
        Some(Value::String(text)) if !text.as_bytes().is_empty() => Features::of(&String::from_utf8_lossy(text.as_bytes())),
        _ => Features::default(),
    }
}

type Collect<'c> = &'c mut dyn FnMut(&mut Pass, InstanceId, &Record);

#[doc(hidden)]
pub struct Pass<'a> {
    #[doc(hidden)]
    pub l: &'a mut Layout,
    #[doc(hidden)]
    pub state: &'a mut State,
    #[doc(hidden)]
    pub hooks: &'a Hooks,
    #[doc(hidden)]
    pub reflection: &'a Reflection,
    #[doc(hidden)]
    pub text: &'a dyn TextLayouter,
    /// The engine, for the text layouter alone (the pass holds its state)
    #[doc(hidden)]
    pub engine: &'a crate::Engine,
    /// The tree being laid out is held by nothing (`unheld`)
    #[doc(hidden)]
    pub loose: bool,
}

impl<'a> Pass<'a> {
    /// Gives the TextBounds [`holds_text_bounds`] held back to their objects: `id`'s alone (its read just took the old value),
    /// or every one (the frame's layout lays them out). Silently: Studio fires no TextBounds signal for such a change, then or
    /// later (Studio 0.751, a client at 1.5x: tools/parity/probes/gui_layout_feedback.luau, a label whose UIScale steps 2.3 ->
    /// 2.4 -> 2.5 widen its text by a space's advance, hears no TextBounds change there and reads the new value after it).
    pub fn release_held_bounds(&mut self, id: Option<InstanceId>) {
        if self.l.held_bounds.is_empty() {
            return;
        }
        if let Some(id) = id {
            if let Some((x, y)) = self.l.held_bounds.remove(&id) {
                self.set_held_bounds(id, x, y);
            }
            return;
        }
        let held: Vec<(InstanceId, (f64, f64))> = self.l.held_bounds.drain().collect();
        for (id, (x, y)) in held {
            self.set_held_bounds(id, x, y);
        }
    }

    fn set_held_bounds(&mut self, id: InstanceId, x: f64, y: f64) {
        if self.state.dom.get(id).is_some() {
            let value = Value::Vector2(rbx_dom_weak::types::Vector2::new(x as f32, y as f32));
            core::raw_set_silent(self.state, self.reflection, id, self.l.ids.n.TextBounds, value);
        }
    }

    /// TextBounds and TextFits for a read past the frame's limit (install.rs `text_bounds`, `text_fits`): the object's text as it is
    /// now, in the box and at the scale it was last laid out with; the frame's layout does the rest. So a changed Text or TextSize
    /// reads fresh however often, with its signals, where a changed Size or UIScale does not (Studio 0.751, client and server:
    /// tools/parity/probes/gui_layout_read_text.luau). Nothing for an object no layout has placed yet.
    pub fn measure_in_last_box(&mut self, id: InstanceId) {
        let root = self.find_root(id);
        if self.unheld(root) || self.l.stored_stamps.get(id) == self.l.stamps.get(id) {
            return;
        }
        let Some((width, height, scale, text_box)) = self
            .l
            .records
            .get(id)
            .filter(|record| record.text.is_some())
            .map(|record| (record.content.w / record.scale, record.content.h / record.scale, record.scale, record.text_box.get()))
        else {
            return;
        };
        let info = self.layout_text(id, text_box.unwrap_or(width), height, scale, false);
        self.l.clear_pending_text(id);
        self.l.held_bounds.remove(&id);
        let n = self.l.ids.n;
        let fresh = self.fresh_text(id, &info, (width, height), scale);
        let (x, y) = fresh.map_or((info.absolute_x, info.absolute_y), |fresh| fresh.bounds);
        self.set_vector(id, n.TextBounds, x, y);
        let fits = self.text_fits(id, &info, fresh, width, height);
        self.set_bool(id, n.TextFits, fits);
    }

    /// The text of a label, button or TextBox that neither wraps, scales, truncates nor sizes itself, as it was laid out for its last text
    /// input. A new Size alone lays nothing out again: TextBounds stay what they were, and TextFits compares them with the new box
    /// (`text_fits`). "a  b   c    d" at 32 px, 101 wide in a 200 x 100 label, reads 101 still in one of 100 x 30 where a label made
    /// at that size reads 80 (its last run of spaces, which alone overflows, left out). The text, TextSize, LineHeight or an
    /// alignment written since lays it out in the box it has; the same text again, Position, Visible and TextColor3 do not
    /// (Studio 0.751, recording ui-text/text-resize-unwrapped; a TextBox alike, in 27 boxes: parity/rui_box_fits). A TextBox under
    /// RichText is laid out again when it takes or loses the focus, which shows or hides its tags; the text of one without stays as it was,
    /// but TextFits counts its height from then on, as after a new Size (automation/client/rui_focus_fits, `Layout::focus_changed`). A font or
    /// OpenTypeFeatures written lays the text out in the box it has (automation/client/rui_features_fits). Not measured: MaxVisibleGraphemes
    /// written.
    fn fresh_text(&mut self, id: InstanceId, info: &TextMeasure, room: (f64, f64), scale: f64) -> Option<FreshText> {
        let n = self.l.ids.n;
        let class = self.class(id);
        let automatic = self.code(id, n.AutomaticSize);
        let truncate = self.code(id, n.TextTruncate);
        let c = self.l.ids.c;
        if (class != c.TextLabel && class != c.TextButton && class != c.TextBox)
            || self.is_true(id, n.TextWrapped)
            || self.is_true(id, n.TextScaled)
            || (automatic != E::NONE && automatic != E::EMPTY)
            || (truncate != E::NONE && truncate != E::EMPTY)
        {
            self.l.fresh_texts.remove(&id);
            return None;
        }
        let inputs = {
            let localized = self.localized_text(id);
            let key = self.text_measure_key(id, scale, localized.as_ref());
            let mut hasher = FxHasher::default();
            (key.text, key.family, key.weight, key.italic, key.text_size, key.rich).hash(&mut hasher);
            (key.line_height, key.features, key.x_alignment, key.direction, key.scale, key.pixel_scale, key.constraint).hash(&mut hasher);
            self.code(id, n.TextYAlignment).hash(&mut hasher);
            hasher.finish()
        };
        let fresh = match self.l.fresh_texts.get(&id) {
            Some(kept) if kept.inputs == inputs => FreshText { room, resized: kept.resized || kept.room != room, ..*kept },
            _ => FreshText { inputs, room, bounds: (info.absolute_x, info.absolute_y), fit: (info.fit_x, info.fit_y), resized: false },
        };
        self.l.fresh_texts.insert(id, fresh);
        Some(fresh)
    }

    /// Whether a text object's text as laid out fits its content box (local px)
    fn text_fits(&self, id: InstanceId, info: &TextMeasure, fresh: Option<FreshText>, box_w: f64, box_h: f64) -> bool {
        let n = self.l.ids.n;
        let slack_w = lmax(1e-6, box_w * 4.0 * f64::from(f32::EPSILON));
        let slack_h = lmax(1e-6, box_h * 4.0 * f64::from(f32::EPSILON));
        // (the text as laid out, not TextBounds rounded up to whole logical px: measure.rs text_bounds; a single line of text
        // that neither wraps nor scales fits on its width alone, and more lines than one need the box's height: Studio 0.751,
        // recordings ui-text/size-sweep/2026-12-16-115244-62e0e2 and ui-text/fonts-sizes/2026-12-16-115242-084721, a 40 px
        // line in a box 30 high fits and a line wider than its box does not;
        // ui-layout/automatic-size/2026-12-16-115239-60530f, "Two\nlines" in 18 px, 36 high in a box 20 high, does not fit.
        // What counts the height there is the label's AutomaticSize, not its lines: recordings of 2026-12-17,
        // ui-text/text-alignment-pixels, three lines in a box 20 high without one fit, and ui-text/text-autosize, an 18 px line
        // in a box AutomaticSize.X leaves 14 high does not.
        // It counts for rich text too, unless it is empty, and for any text whose box alone has changed: recording
        // ui-text/text-resize-unwrapped, a 32 px "x" in a 100 x 30 label fits, a rich one does not, nor the plain one resized to it.)
        if let Some(fresh) = fresh.filter(|fresh| fresh.resized) {
            return fresh.fit.0 <= box_w + slack_w && fresh.fit.1 <= box_h + slack_h;
        }
        let automatic = self.code(id, n.AutomaticSize);
        let seen = self.l.styled.get();
        let height_counts = self.is_true(id, n.TextWrapped)
            || self.is_true(id, n.TextScaled)
            || (automatic != E::NONE && automatic != E::EMPTY)
            || (lays_out_rich(self.state, &self.l.ids, self.reflection, seen, id) && !display_text(self.state, &self.l.ids, self.reflection, seen, id).is_empty());
        info.layout_fits && info.fit_x <= box_w + slack_w && (!height_counts || info.fit_y <= box_h + slack_h)
    }

    /// Whether a text object can hold its new TextBounds back (holds_text_bounds): not a TextBox, not TextScaled text, and not
    /// an AutomaticSize label this layout resized (measured: those read the new value at once).
    fn text_bounds_may_hold(&self, id: InstanceId, old: Option<&Record>, record: &Record) -> bool {
        if self.is_a(id, self.l.ids.c.TextBox) {
            return false;
        }
        let n = self.l.ids.n;
        if self.is_true(id, n.TextScaled) {
            return false;
        }
        let resized = old.is_some_and(|old| old.w != record.w || old.h != record.h);
        if !resized {
            return true;
        }
        let automatic = self.code(id, n.AutomaticSize);
        automatic == E::NONE || automatic == E::EMPTY
    }

    // Property access

    /// A property as a client lays it out: the styled value where a style gives one, and a pseudo-instance's for a
    /// [`PartRef`] that is one (styled.rs; while no style changed anything, the own value behind one test)
    #[inline]
    fn get<'s>(&'s self, part: impl Into<PartRef<'s>>, name: NameId) -> Option<&'s Value> {
        styled::seen_ref_get(self.state, self.l.styled.get(), part.into(), name)
    }

    /// A property the layout computes and stores (AbsoluteSize, AbsoluteContentSize, TextBounds): never styled
    #[inline]
    fn raw(&self, id: InstanceId, name: NameId) -> Option<&Value> {
        self.state.dom.raw_get(id, name)
    }

    #[inline]
    fn num<'s>(&'s self, id: impl Into<PartRef<'s>>, name: NameId) -> Option<f64> {
        self.get(id, name).and_then(Value::as_number)
    }

    /// `RawGet(...) == true`
    #[inline]
    fn is_true<'s>(&'s self, id: impl Into<PartRef<'s>>, name: NameId) -> bool {
        matches!(self.get(id, name), Some(Value::Bool(true)))
    }

    /// `RawGet(...) ~= false`
    #[inline]
    fn not_false<'s>(&'s self, id: impl Into<PartRef<'s>>, name: NameId) -> bool {
        !matches!(self.get(id, name), Some(Value::Bool(false)))
    }

    #[inline]
    fn visible(&self, id: InstanceId) -> bool {
        self.not_false(id, self.l.ids.n.Visible)
    }

    #[inline]
    fn code<'s>(&'s self, id: impl Into<PartRef<'s>>, name: NameId) -> u8 {
        self.l.ids.code(self.get(id, name))
    }

    /// UDim2Terms: { X.Scale, X.Offset, Y.Scale, Y.Offset }
    #[inline]
    fn udim2<'s>(&'s self, id: impl Into<PartRef<'s>>, name: NameId) -> [f64; 4] {
        match self.get(id, name) {
            Some(Value::UDim2(u)) => [u.x.scale as f64, u.x.offset as f64, u.y.scale as f64, u.y.offset as f64],
            _ => [0.0; 4],
        }
    }

    #[inline]
    fn udim<'s>(&'s self, id: impl Into<PartRef<'s>>, name: NameId) -> (f64, f64) {
        match self.get(id, name) {
            Some(Value::UDim(u)) => (u.scale as f64, u.offset as f64),
            _ => (0.0, 0.0),
        }
    }

    #[inline]
    fn vec2<'s>(&'s self, id: impl Into<PartRef<'s>>, name: NameId) -> Option<(f64, f64)> {
        match self.get(id, name) {
            Some(Value::Vector2(v)) => Some((v.x as f64, v.y as f64)),
            _ => None,
        }
    }

    #[inline]
    fn class(&self, id: InstanceId) -> ClassId {
        self.state.dom.at(id).class
    }

    #[inline]
    fn is_a(&self, id: InstanceId, class: ClassId) -> bool {
        self.reflection.class(self.class(id)).is_a(class)
    }

    #[inline]
    fn parent(&self, id: InstanceId) -> Option<InstanceId> {
        self.state.dom.at(id).parent
    }

    fn is_text_object(&self, id: InstanceId) -> bool {
        let class = self.reflection.class(self.class(id));
        let c = self.l.ids.c;
        class.is_a(c.TextLabel) || class.is_a(c.TextButton) || class.is_a(c.TextBox)
    }

    /// The first child that is a `class`, else the pseudo-instance of such a class a style gives `id` (after the real
    /// children; a real child of its class wins: styled.rs), resolved directly to a [`PartRef`].
    fn first_part_of<'s>(&'s self, id: InstanceId, class: ClassId) -> Option<PartRef<'s>> {
        let bit = self.l.ids.child_bit(class);
        debug_assert_ne!(bit, 0, "a class without a child bit");
        let real = self.l.real_child_flags(self.state, id);
        if real & bit != 0 && let Some(child) = self.state.dom.at(id).children.iter().copied().find(|&child| self.is_a(child, class)) {
            return Some(PartRef::Instance(child));
        }
        if !self.l.styled.get() {
            return None;
        }
        let pseudo = self.l.pseudo_flags(self.state, id);
        if pseudo & bit == 0 {
            return None;
        }
        styles::pseudo(self.state, id)
            .iter()
            .find(|p| self.reflection.class(p.class).is_a(class) && real & self.l.ids.exact_pseudo_bit(p.class) == 0)
            .map(PartRef::Pseudo)
    }

    /// Owned [`Part`] form of [`Self::first_part_of`] (used when held across `&mut self`).
    fn first_child_of(&self, id: InstanceId, class: ClassId) -> Option<Part> {
        self.first_part_of(id, class).map(|part| part.into_part(id))
    }

    /// LayoutObject: the first UIGridStyleLayout child (or pseudo-instance).
    fn layout_object(&self, id: InstanceId) -> Option<Part> {
        self.first_child_of(id, self.l.ids.c.UIGridStyleLayout)
    }

    /// Whether a UIGridLayout lays out what `id` holds.
    fn is_grid(&self, id: InstanceId) -> bool {
        self.layout_object(id).is_some_and(|layout| layout.class(self.state) == self.l.ids.c.UIGridLayout)
    }

    /// OwnScale: the first UIScale child's Scale (or the pseudo-instance's when no real UIScale exists). Of two in one object only
    /// the first counts, as with every other modifier: 1 and 1.5 make 1, 1.5 and 1 make 1.5, and the first one parented again
    /// goes last (Studio 0.751, recording automation/client/rui_layout_twice/2026-12-28-095549-bd28d9).
    fn own_scale(&self, id: InstanceId) -> f64 {
        let real = self.l.real_child_flags(self.state, id);
        if real & F::UI_SCALE != 0 {
            let ui_scale = self.l.ids.c.UIScale;
            let first = self.state.dom.at(id).children.iter().find(|&&child| self.class(child) == ui_scale);
            return first.map_or(1.0, |&child| f32r(self.num(child, self.l.ids.n.Scale).unwrap_or(1.0)));
        }
        if !self.l.styled.get() || self.l.pseudo_flags(self.state, id) & F::UI_SCALE == 0 {
            return 1.0;
        }
        let ui_scale = self.l.ids.c.UIScale;
        let n_scale = self.l.ids.n.Scale;
        match styles::pseudo(self.state, id).iter().find(|p| p.class == ui_scale) {
            Some(pseudo) => f32r(self.num(PartRef::Pseudo(pseudo), n_scale).unwrap_or(1.0)),
            None => 1.0,
        }
    }

    /// GuiChildren: GuiObject children, looking through Folders (real children only: pseudos are never GuiObjects or Folders).
    fn gui_children_into(&self, id: InstanceId, out: &mut Vec<InstanceId>) {
        if self.l.real_child_flags(self.state, id) & (F::GUI_OBJECT | F::FOLDER) == 0 {
            return;
        }
        let gui_object = self.l.ids.c.GuiObject;
        let folder = self.l.ids.c.Folder;
        for &child in &self.state.dom.at(id).children {
            let class = self.class(child);
            if self.reflection.class(class).is_a(gui_object) {
                out.push(child);
            } else if class == folder {
                self.gui_children_into(child, out);
            }
        }
    }

    fn gui_children(&mut self, id: InstanceId) -> Vec<InstanceId> {
        let mut list = self.l.take_vec();
        self.gui_children_into(id, &mut list);
        list
    }

    /// Whether a UIListLayout or UIGridLayout in the Folder `id` lays out what it holds.
    fn lists_folder(&self, id: InstanceId) -> bool {
        let c = self.l.ids.c;
        self.class(id) == c.Folder && self.layout_object(id).is_some_and(|layout| [c.UIListLayout, c.UIGridLayout].contains(&layout.class(self.state)))
    }

    /// GuiChildren without what the Folders that lay out their own hold, and those Folders.
    fn split_children(&mut self, id: InstanceId) -> (Vec<InstanceId>, Vec<InstanceId>) {
        let mut folders = Vec::new();
        if self.l.real_child_flags(self.state, id) & F::FOLDER == 0 {
            return (self.gui_children(id), folders);
        }
        let mut items = self.l.take_vec();
        self.split_children_into(id, &mut items, &mut folders);
        (items, folders)
    }

    fn split_children_into(&self, id: InstanceId, items: &mut Vec<InstanceId>, folders: &mut Vec<InstanceId>) {
        let c = self.l.ids.c;
        for &child in &self.state.dom.at(id).children {
            let class = self.class(child);
            if self.reflection.class(class).is_a(c.GuiObject) {
                items.push(child);
            } else if self.lists_folder(child) {
                folders.push(child);
            } else if class == c.Folder {
                self.split_children_into(child, items, folders);
            }
        }
    }

    /// The box a list or grid in a Folder has where `record`'s object is being measured: what one in the object itself has.
    fn folder_record(&self, record: &Record, canvas: bool) -> Record {
        let mut inner = record.clone();
        let Some((x, y)) = record.measuring.filter(|_| record.align_start.is_none()) else { return inner };
        let (room_w, room_h) = (record.available, record.available_h);
        if let (true, Some(w), Some(h)) = (canvas, room_w, room_h) {
            inner.content = Rect { x: record.content.x, y: record.content.y, w, h };
            let cold = inner.cold_mut();
            (cold.sizing_w, cold.sizing_h, cold.local_sizing_w, cold.local_sizing_h) = (None, None, None, None);
            (cold.item_w, cold.item_h) = (room_w.filter(|_| x), room_h.filter(|_| y));
            return inner;
        }
        let cold = inner.cold_mut();
        if x && cold.sizing_w.is_some() {
            cold.gap_w = cold.gap_w.or(cold.size_w);
            cold.item_w = cold.item_w.or(room_w.filter(|room| *room < INF));
        }
        if y && cold.sizing_h.is_some() {
            cold.gap_h = cold.gap_h.or(cold.size_h);
            cold.item_h = cold.item_h.or(room_h.filter(|room| *room < INF));
        }
        inner
    }

    /// `#GuiChildren(Proxy) > 0`
    fn has_gui_children(&self, id: InstanceId) -> bool {
        let flags = self.l.real_child_flags(self.state, id);
        if flags & F::GUI_OBJECT != 0 {
            return true;
        }
        if flags & F::FOLDER == 0 {
            return false;
        }
        let folder = self.l.ids.c.Folder;
        self.state.dom.at(id).children.iter().any(|&child| self.class(child) == folder && self.has_gui_children(child))
    }

    // Computed property writes: only when the value differs, and through the change notification
    // only when something listens (the instance's Changed or the property's signal exists).

    fn write(&mut self, id: InstanceId, name: NameId, value: Value) {
        let listened = self
            .state
            .dom
            .at(id)
            .cold()
            .signals
            .as_deref()
            .is_some_and(|signals| signals.event(K::Changed as NameId).is_some() || signals.property(name).is_some());
        if listened {
            // gui_starter_signals: laying out an undrawn template for a geometry read
            // doesn't publish the label's text metrics. A text read does.
            let n = self.l.ids.n;
            if name == n.TextBounds || name == n.TextFits {
                let root = self.find_root(id);
                if (self.l.server || !self.not_false(root, n.Enabled)) && self.in_starter_gui(root) {
                    self.l.pending_text.insert((id, name), value);
                    return;
                }
            }
            core::raw_set(self.state, self.reflection, self.hooks, id, name, value);
        } else {
            core::raw_set_silent(self.state, self.reflection, id, name, value);
        }
    }

    /// AbsolutePosition as scripts read it: Roblox measures it from below the top-bar inset, so a ScreenGui's content
    /// reads `inset` higher than where it is drawn (an IgnoreGuiInset ScreenGui at (0, -inset), one below the inset at
    /// (0, 0); measured in a playing client, Studio 0.744, with a 58 px inset: r-engine tools/parity/probes/ui_signals.luau).
    /// Layout records, drawing and hit tests stay in screen pixels; other layers' content is in its own canvas.
    /// Its signal tells of the place on the screen, not of what is read (`drawn`: that place before): a frame moved from a frame
    /// without a parent to a ScreenGui, drawn at the same spot, reads 58 less and fires nothing, one moved out of a ScreenGui
    /// below the inset fires once and reads the same (Studio 0.751, automation/client/rui_layout_parented2/2026-12-28-140447-3539e0).
    fn set_absolute_position(&mut self, id: InstanceId, x: f64, y: f64, drawn: Option<(f64, f64)>) {
        let stays = drawn.map(|(old_x, old_y)| old_x as f32 == x as f32 && old_y as f32 == y as f32);
        let (mut x, mut y) = (x, y);
        // (the core UI safe area's corner: below the top bar, and right of and below a cutout)
        let (left, top) = (self.l.safe_insets[0], self.l.safe_insets[1] + self.l.top_inset);
        // (a ScreenGui held by nothing is on no screen: no inset, `unheld`)
        if (left != 0.0 || top != 0.0) && !self.loose {
            let (layer, screen) = (self.l.ids.c.LayerCollector, self.l.ids.c.ScreenGui);
            let mut current = Some(id);
            while let Some(node) = current {
                let class = self.class(node);
                if self.reflection.class(class).is_a(layer) {
                    if class == screen {
                        x -= left;
                        y -= top;
                    }
                    break;
                }
                current = self.parent(node);
            }
        }
        let n_position = self.l.ids.n.AbsolutePosition;
        let value = Value::Vector2(rbx_dom_weak::types::Vector2::new(x as f32, y as f32));
        if stays == Some(true) {
            // (the place it has already isn't written again: every write counts, `Instance::props_written`)
            if !matches!(self.raw(id, n_position), Some(Value::Vector2(held)) if held.x == x as f32 && held.y == y as f32) {
                core::raw_set_silent(self.state, self.reflection, id, n_position, value);
            }
        } else if !self.set_vector(id, n_position, x, y) && stays == Some(false) {
            core::notify_changed(self.state, self.reflection, self.hooks, id, n_position, Some(value));
        }
    }

    /// Stores a computed vector; whether it changed
    fn set_vector(&mut self, id: InstanceId, name: NameId, x: f64, y: f64) -> bool {
        if let Some(Value::Vector2(old)) = self.raw(id, name) && old.x as f64 == x && old.y as f64 == y {
            return false;
        }
        self.write(id, name, Value::Vector2(rbx_dom_weak::types::Vector2::new(x as f32, y as f32)));
        true
    }

    /// Stores an object's AbsoluteSize, which the StyleQueries below it compare at the next style pass (r-engine
    /// styles::size_changed: skipped unless `id` has a real StyleQuery child)
    fn set_absolute_size(&mut self, id: InstanceId, width: f64, height: f64) {
        if self.set_vector(id, self.l.ids.n.AbsoluteSize, width, height)
            && self.l.real_child_flags(self.state, id) & F::STYLE_QUERY != 0
        {
            styles::size_changed(self.state, id);
        }
    }

    fn set_number(&mut self, id: InstanceId, name: NameId, value: f64) {
        if let Some(Value::Number(old)) = self.raw(id, name) && *old == value {
            return;
        }
        self.write(id, name, Value::Number(value));
    }

    fn set_bool(&mut self, id: InstanceId, name: NameId, value: bool) {
        if let Some(Value::Bool(old)) = self.raw(id, name) && *old == value {
            return;
        }
        self.write(id, name, Value::Bool(value));
    }

    // Text

    /// The text automatic localization shows for a text object's Text (None: the Text itself)
    fn localized_text(&mut self, id: InstanceId) -> Option<Str> {
        let automatic = self.l.automatic?;
        if !automatic.possible(self.state) {
            self.l.localized.remove(&id);
            return None;
        }
        let text = match read(self.state, self.l.styled.get(), id, self.l.ids.n.Text) {
            Some(Value::String(text)) => text.clone(),
            _ => return None,
        };
        let shown = automatic.localized(self.engine, self.state, id, &text);
        match &shown {
            Some(shown) => _ = self.l.localized.insert(id, shown.clone()),
            None => _ = self.l.localized.remove(&id),
        }
        shown
    }

    /// LayoutText: lays out a text object's text for a content box of (width, height) local px.
    fn layout_text(&mut self, id: InstanceId, width: f64, height: f64, scale: f64, auto_width: bool) -> TextInfo {
        let localized = self.localized_text(id);
        let dpi = self.l.pixel_scale;
        let n = self.l.ids.n;
        let constraint = self.first_part_of(id, self.l.ids.c.UITextSizeConstraint).map(|part| SizeConstraint {
            min_text_size: self.num(part, n.MinTextSize).unwrap_or(1.0),
            max_text_size: self.num(part, n.MaxTextSize).unwrap_or(100.0),
        });
        let mut object = text_object(self.state, &self.l.ids, self.reflection, self.l.styled.get(), id, constraint);
        if let Some(text) = &localized {
            object.text = text.as_bytes();
        }
        // (a cloud family's face is read from its font file before it measures: text_measure::cloud)
        crate::text_measure::prepare_cloud_numeric(self.engine, object.family, object.weight, object.style);
        // (a server's label first laid out while its face was loading measures as SourceSans until its text changes)
        if crate::text_measure::laid_out_loading(self.engine, id, object.family, object.weight, object.style, object.text) {
            (object.family, object.weight, object.style) = ("rbxasset://fonts/families/SourceSansPro.json", 400.0, "normal");
        }
        // (only TextScaled text has a billboard rule of its own: the root is looked up for it alone)
        object.billboard = object.scaled && self.in_billboard(id);
        // A StarterGui template has no rendered load transition (gui_starter_signals).
        if !self.l.server && !self.l.edit_mode && !self.loose && !self.l.host_text && !self.in_starter_gui(id)
            && let Some(face) = crate::text_measure::in_gui::client_face(self.engine, id, object.family, object.weight, object.style)
        {
            return Rc::new(crate::gui::text::in_engine::ResolvedText(face).layout_text(self.engine, &object, width, height, scale, dpi, auto_width));
        }
        Rc::new(self.text.layout_text(self.engine, &object, width, height, scale, dpi, auto_width))
    }

    /// Whether `id` is content of a BillboardGui, or of one sent as a ScreenGui (gui/world.rs).
    fn in_billboard(&self, id: InstanceId) -> bool {
        let root = self.l.find_root(self.state, self.reflection, id);
        self.class(root) == self.l.ids.c.BillboardGui || crate::gui::world::WorldGui::of(self.state, root) == Some(crate::gui::world::WorldGui::Billboard)
    }

    /// TextMeasureKey, its text and family borrowed from the object: compared with a kept key as it is
    /// ([`StickyProbe::matches`]) and copied only to keep a new one ([`StickyProbe::into_key`])
    fn text_measure_key<'k>(&'k self, id: InstanceId, scale: f64, localized: Option<&'k Str>) -> StickyProbe<'k> {
        let n = self.l.ids.n;
        let seen = self.l.styled.get();
        let (family, weight, italic) = font_of(self.state, &self.l.ids, self.reflection, seen, id);
        let constraint = self.first_part_of(id, self.l.ids.c.UITextSizeConstraint).map(|constraint| {
            (self.num(constraint, n.MinTextSize).map(number_key), self.num(constraint, n.MaxTextSize).map(number_key))
        });
        StickyProbe {
            text: localized.map_or_else(|| display_text(self.state, &self.l.ids, self.reflection, seen, id), |text| text.as_bytes()),
            family,
            weight: number_key(weight),
            italic,
            text_size: self.num(id, n.TextSize).map(number_key),
            rich: lays_out_rich(self.state, &self.l.ids, self.reflection, seen, id),
            line_height: self.num(id, n.LineHeight).map(number_key),
            features: features_of(self.state, &self.l.ids, seen, id),
            x_alignment: match self.get(id, n.TextXAlignment) {
                Some(Value::EnumItem(item)) => Some(*item),
                _ => None,
            },
            direction: match self.get(id, n.TextDirection) {
                Some(Value::EnumItem(item)) => Some(*item),
                _ => None,
            },
            scale: number_key(scale),
            pixel_scale: number_key(self.l.pixel_scale),
            constraint,
        }
    }

    // Sizing

    /// A Frame's FrameStyle padding as (pixels, side) ([`super::ids`] FRAME_PADDINGS); None for Custom and other classes
    fn style_padding(&self, id: InstanceId) -> Option<(f64, f64)> {
        if self.class(id) != self.l.ids.c.Frame {
            return None;
        }
        let Some(Value::EnumItem(style)) = self.get(id, self.l.ids.n.Style) else { return None };
        self.l.ids.frame_paddings.iter().find(|(styled, _)| styled == style).map(|&(_, padding)| padding)
    }

    /// Measured: BorderMode Inset insets the content by BorderSizePixel, Middle by half of it. A FrameStyle's padding adds to it
    /// (ui-layout/frame-style-padding: RobloxSquare with an Inset border of 6 insets its child 14 px, ChatBlue 17.333).
    fn border_inset(&self, id: InstanceId) -> f64 {
        if !self.is_a(id, self.l.ids.c.GuiObject) {
            return 0.0;
        }
        let n = self.l.ids.n;
        let mode = self.code(id, n.BorderMode);
        if mode == E::EMPTY || mode == E::OUTLINE {
            return 0.0;
        }
        let border = self.num(id, n.BorderSizePixel).unwrap_or(0.0);
        if border <= 0.0 {
            return 0.0;
        }
        if mode == E::INSET { border } else { border / 2.0 }
    }

    fn padding(&self, id: InstanceId, width: f64, height: f64) -> (f64, f64, f64, f64) {
        let border = self.border_inset(id);
        let (near, right, bottom) = if let Some((pixels, side)) = self.style_padding(id) {
            let inset = f32r(pixels * f32r(f32r(width.min(height)) / side).min(1.0));
            // Studio 0.751, ui-layout/frame-style-long: recover the far padding from the inner rectangle.
            // Its last bit can differ from the near padding even on a square.
            let far = |span: f64| {
                let inner = f32r(span - 2.0 * inset);
                f32r(span - f32r(inset + inner))
            };
            (border + inset, border + far(width), border + far(height))
        } else {
            (border, border, border)
        };
        let Some(pad) = self.first_part_of(id, self.l.ids.c.UIPadding) else {
            return (near, right, near, bottom);
        };
        let n = self.l.ids.n;
        let side = |name: NameId, basis: f64, inset: f64| {
            let (scale, offset) = self.udim(pad, name);
            f32r(f32r(f32r(scale * basis) + offset) + inset)
        };
        (side(n.PaddingLeft, width, near), side(n.PaddingRight, width, right), side(n.PaddingTop, height, near), side(n.PaddingBottom, height, bottom))
    }

    /// [`Self::padding`]'s offsets alone, for an automatic size: a FrameStyle's full padding (the size it would be a share of
    /// is what is being worked out)
    fn padding_offsets(&self, id: InstanceId) -> (f64, f64, f64, f64) {
        let inset = self.border_inset(id) + self.style_padding(id).map_or(0.0, |(pixels, _)| pixels);
        let Some(pad) = self.first_part_of(id, self.l.ids.c.UIPadding) else {
            return (inset, inset, inset, inset);
        };
        let n = self.l.ids.n;
        (
            self.udim(pad, n.PaddingLeft).1 + inset,
            self.udim(pad, n.PaddingRight).1 + inset,
            self.udim(pad, n.PaddingTop).1 + inset,
            self.udim(pad, n.PaddingBottom).1 + inset,
        )
    }

    /// The UISizeConstraint children's (min, max) vectors. Measured (fixtures/layout-autosize-constraint.luau,
    /// Studio 0.747): a constraint whose MinSize exceeds its MaxSize on either axis constrains neither axis
    /// (MinSize (40, 25) with MaxSize (30, 100) leaves a 10 x 10 frame 10 x 10), whichever was set first.
    /// Of two, only the first child counts (Studio 0.751, recordings of 2026-12-17: ui-layout/size-constraint, a 140 x 120 frame
    /// with a MaxSize of (100, 100) and then one of (60, 110) is 100 x 100; ui-layout/table-layout, Header's cells).
    fn size_constraints(&self, id: InstanceId, mut visit: impl FnMut((f64, f64), (f64, f64))) {
        let real = self.l.real_child_flags(self.state, id);
        let class = self.l.ids.c.UISizeConstraint;
        let n = self.l.ids.n;
        if real & F::UI_SIZE_CONSTRAINT != 0 {
            for &child in &self.state.dom.at(id).children {
                if self.is_a(child, class) {
                    let min = self.vec2(child, n.MinSize).unwrap_or((0.0, 0.0));
                    let max = self.vec2(child, n.MaxSize).unwrap_or((INF, INF));
                    if min.0 <= max.0 && min.1 <= max.1 {
                        visit(min, max);
                    }
                    return;
                }
            }
            return;
        }
        if !self.l.styled.get() || self.l.pseudo_flags(self.state, id) & F::UI_SIZE_CONSTRAINT == 0 {
            return;
        }
        if let Some(pseudo) = styles::pseudo(self.state, id).iter().find(|p| p.class == class) {
            let part = PartRef::Pseudo(pseudo);
            let min = self.vec2(part, n.MinSize).unwrap_or((0.0, 0.0));
            let max = self.vec2(part, n.MaxSize).unwrap_or((INF, INF));
            if min.0 <= max.0 && min.1 <= max.1 {
                visit(min, max);
            }
        }
    }

    fn has_size_constraint(&self, id: InstanceId) -> bool {
        let mut any = false;
        self.size_constraints(id, |_, _| any = true);
        any
    }

    /// The tightest UISizeConstraint bounds on the width (min, max).
    fn size_limits(&self, id: InstanceId) -> (f64, f64) {
        let (mut low, mut high) = (0.0, INF);
        self.size_constraints(id, |min, max| {
            low = lmax(low, min.0);
            high = lmin(high, max.0);
        });
        (low, high)
    }

    fn apply_size_constraint(&self, id: InstanceId, mut width: f64, mut height: f64) -> (f64, f64) {
        self.size_constraints(id, |min, max| {
            width = clamp(width, min.0, max.0);
            height = clamp(height, min.1, max.1);
        });
        (width, height)
    }

    /// A UIGridLayout item's size in its cell (`cell`, local units; `parent_w` x `parent_h` the grid's frame's): the cell's, cut by
    /// the item's UISizeConstraint and then its UIAspectRatioConstraint where they leave it no larger than the cell on either
    /// axis; placed by its centre, it is centred in the cell. Measured in Roblox 0.747, a playing client and a server
    /// (tools/parity/probes/gui_grid_constraints.luau): a ratio-1 ImageButton in a 100 x 80 cell is 80 x 80 at (10, 0), a ratio-2
    /// frame 100 x 50 at (0, 15), one with MaxSize 50 x 50 50 x 50 at (25, 15), whatever the item's Size, Position and
    /// AnchorPoint. One a constraint makes larger than its cell (a MinSize, a ScaleWithParentSize ratio) takes a block of cells
    /// (`grid_blocks`): the second size, what it takes. A MinSize above the cell on either axis is its size on both: with (0, 30) an
    /// item of a 60 x 20 cell is 0 x 30, with (110, 0) one of a 100 x 80 cell 110 x 0. A ratio starts from the cell clamped on each
    /// axis, and its block from that MinSize (Studio 0.751, recording automation/client/rui_layout_cells/2026-12-28-113125-0dbbc4).
    fn grid_item_size(&self, id: InstanceId, cell: (f64, f64), parent_w: f64, parent_h: f64) -> ((f64, f64), (f64, f64)) {
        let aspect = self.aspect_ratio(id).is_some();
        if !aspect && !self.has_size_constraint(id) {
            return (cell, cell);
        }
        let mut block = cell;
        self.size_constraints(id, |min, max| {
            block = if min.0 > block.0 || min.1 > block.1 { min } else { (lmin(block.0, max.0), lmin(block.1, max.1)) };
        });
        if !aspect {
            return (block, block);
        }
        let (width, height) = self.apply_size_constraint(id, cell.0, cell.1);
        (self.apply_aspect_ratio(id, width, height, parent_w, parent_h), self.apply_aspect_ratio(id, block.0, block.1, parent_w, parent_h))
    }

    /// The AspectRatio of the object's UIAspectRatioConstraint, if it has one that applies.
    fn aspect_ratio(&self, id: InstanceId) -> Option<f64> {
        let constraint = self.first_part_of(id, self.l.ids.c.UIAspectRatioConstraint)?;
        self.num(constraint, self.l.ids.n.AspectRatio).filter(|ratio| *ratio > 0.0)
    }

    /// Whether the object's UIAspectRatioConstraint is of AspectType ScaleWithParentSize.
    fn aspect_scales_with_parent(&self, id: InstanceId) -> bool {
        self.first_part_of(id, self.l.ids.c.UIAspectRatioConstraint)
            .is_some_and(|constraint| self.code(constraint, self.l.ids.n.AspectType) == E::SCALE_WITH_PARENT_SIZE)
    }

    /// Whether the object's box is the one its ratio makes of its parent's.
    fn follows_parent(&self, id: InstanceId) -> bool {
        self.aspect_scales_with_parent(id) && self.aspect_ratio(id).is_some()
    }

    /// The sizes of the children that follow the automatic object `id` (ScaleWithParentSize).
    /// Measured (Studio 0.751, recording automation/client/rui_layout_grows/2026-12-28-125113-1f9623): they follow the box it has before it
    /// grows, `least`: in a frame of no size one is 0 x 0 whatever its Size and whatever it holds, and in a 90 x 60 one 90 x 60 at
    /// ratio 1.5, and neither makes the frame larger. In a list that box is at least as long as its items with these in it, and as thick as
    /// the thickest, where one of these counts as it would be in the frame's room (or what it holds does, in its ratio): beside a
    /// 110 x 75 box a 120 x 80 one in a frame of no size is 110 x 73.3 and the frame 220 x 80, and alone it is 0 x 0 and the frame 0 x 80.
    /// An automatic one in a frame without a list has the box it was measured with: around 130 px in a (0, 60) frame automatic on X, 130 x 0.
    #[allow(clippy::too_many_arguments)]
    fn shape_by_parent(
        &mut self,
        id: InstanceId,
        record: &Record,
        layout: Option<Part>,
        items: &[InstanceId],
        resolved: &mut [Resolved],
        following: &[(usize, Option<(u8, SizeArgs)>)],
        least: (f64, f64),
        basis: (f64, f64),
        automatic: (bool, bool),
        measure: bool,
    ) {
        let mut space = least;
        let mut horizontal = true;
        // (how thick what they hold makes them, by their place in `items`)
        let mut held: Vec<(usize, f64)> = Vec::new();
        if let Some(list) = layout {
            let list_ref = styled::resolve(self.state, list);
            horizontal = self.code(list_ref, self.l.ids.n.FillDirection) == E::HORIZONTAL;
            let (part, offset) = self.udim(list_ref, self.l.ids.n.Padding);
            let gap = part * if horizontal { least.0 } else { least.1 } + offset;
            if measure && if horizontal { automatic.1 } else { automatic.0 } {
                for &(at, _) in following {
                    if self.parent(items[at]) == Some(id) && self.has_gui_children(items[at]) {
                        let (w, h) = self.shape_held(id, record, items[at], &resolved[at]);
                        held.push((at, if horizontal { h } else { w }));
                    }
                }
            }
            let (mut long, mut thick, mut count): (f64, f64, f64) = (0.0, 0.0, 0.0);
            for (at, &item) in items.iter().enumerate() {
                let entry = &resolved[at];
                if !entry.visible || self.parent(item) != Some(id) {
                    continue;
                }
                let follows = following.iter().any(|(index, _)| *index == at);
                let (w, h) = if follows {
                    let sized = self.compute_size_non_auto(item, least.0, least.1);
                    (sized.w, sized.h)
                } else {
                    (entry.w, entry.h)
                };
                long += if horizontal { w } else { h } * entry.own_scale;
                let own = held.iter().find(|(index, _)| *index == at).map_or(if horizontal { entry.h } else { entry.w }, |(_, held)| *held);
                thick = lmax(thick, own * entry.own_scale);
                count += 1.0;
            }
            long += lmax(count - 1.0, 0.0) * gap;
            // (once the frame has its size that is how thick it is)
            let across = |least: f64, basis: f64, automatic: bool| if !automatic || !measure { basis } else { lmax(least, thick) };
            space = if horizontal {
                (if automatic.0 { lmax(least.0, long) } else { basis.0 }, across(least.1, basis.1, automatic.1))
            } else {
                (across(least.0, basis.0, automatic.0), if automatic.1 { lmax(least.1, long) } else { basis.1 })
            };
        }
        for &(at, args) in following {
            let child = items[at];
            let shape = self.compute_size_non_auto(child, space.0, space.1);
            if layout.is_some() && measure && self.parent(child) == Some(id) {
                let entry = &mut resolved[at];
                let own = if horizontal { entry.h } else { entry.w };
                let thick = held.iter().find(|(index, _)| *index == at).map_or(own, |(_, held)| *held);
                let thick = if if horizontal { automatic.1 } else { automatic.0 } { thick } else if horizontal { shape.h } else { shape.w };
                (entry.w, entry.h) = if horizontal { (shape.w, thick) } else { (thick, shape.h) };
                (entry.base_w, entry.base_h, entry.across) = (entry.w, entry.h, None);
                continue;
            }
            let (w, h, base_w, base_h) = match args {
                Some((axes, args)) => {
                    let sized = self.resolve_size_auto(child, axes, SizeArgs { parent_w: space.0, parent_h: space.1, ..args });
                    (sized.w, sized.h, sized.base_w, sized.base_h)
                }
                None => (shape.w, shape.h, shape.base_w, shape.base_h),
            };
            let entry = &mut resolved[at];
            (entry.w, entry.h, entry.base_w, entry.base_h) = (w, h, base_w, base_h);
        }
    }

    /// How large what `child` holds makes it where it follows `id`, a list's frame being measured (`shape_of_contents`): 130 x 110 px in
    /// one of ratio 1.5 count 86.67 high, and 110 with DominantAxis Height, whatever its Size. Its contents are measured in the box it
    /// would have in the frame's room: a (0.5, 0.5) box in a 120 x 80 one counts 60 x 40, in a (1, 1) one with 400 x 300 px of room
    /// 200 x 133.3 (recording automation/client/rui_layout_grows/2026-12-28-125113-1f9623, *Listed*Held* and *Listed*Auto*).
    fn shape_held(&mut self, id: InstanceId, record: &Record, child: InstanceId, entry: &Resolved) -> (f64, f64) {
        let scale = record.scale;
        let room = (record.available.unwrap_or(record.content.w) / scale, record.available_h.unwrap_or(record.content.h) / scale);
        let layout = self.layout_object(child);
        let size = self.udim2(child, self.l.ids.n.Size);
        if !entry.is_automatic && layout.is_some_and(|list| list.class(self.state) == self.l.ids.c.UIListLayout && self.list_has_flex(child, list)) {
            let (left, right, top, bottom) = self.padding_offsets(child);
            return self.shape_of_contents(child, (lmax(size[1], left + right), lmax(size[3], top + bottom)), room);
        }
        let space = |room: f64, content: f64| if room < INF { room } else { content / scale };
        let sized = self.compute_size_non_auto(child, space(room.0, record.content.w), space(room.1, record.content.h));
        // (and no smaller than the pixels of its own Size: 60 x 40 for the 120 x 80 one in a frame 90 px wide too, Y0ListedHeldShare)
        let (width, height) = (lmax(sized.w, size[1]), lmax(sized.h, size[3]));
        let mut probe = self.place_child_resolved(child, record, width, height, Some((0.0, 0.0)), (0.0, 0.0),
            Some((width, height)), entry.own_scale, entry.is_automatic, entry.visible);
        let plain = layout.is_none();
        let content = probe.content;
        let cold = probe.cold_mut();
        (cold.measuring, cold.align_start) = (Some((true, true)), Some((true, true)));
        if plain {
            (cold.size_w, cold.item_w, cold.sizing_w, cold.local_sizing_w) = (Some(content.w), Some(content.w), Some(0.0), Some(0.0));
            (cold.size_h, cold.item_h, cold.sizing_h, cold.local_sizing_h) = (Some(content.h), Some(content.h), Some(0.0), Some(0.0));
        }
        let leaves = plain.then(|| probe.clone());
        let origin = (probe.x, probe.y, probe.scale);
        let (w, h) = self.extent_visit(id, child, &probe, leaves.as_ref(), true, true, origin, (plain, plain), None);
        let (left, _, top, _) = self.padding_offsets(child);
        let past = |near: f64, content: f64, pad: f64| lmax((near - content) / probe.scale + pad, 0.0);
        let held = (w + past(probe.x, probe.content.x, left), h + past(probe.y, probe.content.y, top));
        self.shape_of_contents(child, held, room)
    }

    /// What `held` px of contents make of a box that follows its parent: as long as they are along the DominantAxis, the other side by the
    /// ratio, and no larger than `room`.
    fn shape_of_contents(&self, id: InstanceId, held: (f64, f64), room: (f64, f64)) -> (f64, f64) {
        let ratio = self.aspect_ratio(id).unwrap_or(1.0);
        let tall = self.first_part_of(id, self.l.ids.c.UIAspectRatioConstraint).is_some_and(|constraint| self.code(constraint, self.l.ids.n.DominantAxis) == E::HEIGHT);
        let width = lmin(lmin(if tall { held.1 * ratio } else { held.0 }, room.0), room.1 * ratio);
        (width, width / ratio)
    }

    fn apply_aspect_ratio(&self, id: InstanceId, mut width: f64, mut height: f64, parent_w: f64, parent_h: f64) -> (f64, f64) {
        let Some(constraint) = self.first_part_of(id, self.l.ids.c.UIAspectRatioConstraint) else {
            return (width, height);
        };
        let n = self.l.ids.n;
        let ratio = match self.num(constraint, n.AspectRatio) {
            Some(ratio) if ratio > 0.0 => ratio,
            _ => return (width, height),
        };
        let aspect_type = self.code(constraint, n.AspectType);
        let dominant = self.code(constraint, n.DominantAxis);
        if aspect_type == E::SCALE_WITH_PARENT_SIZE {
            // Measured: the dominant axis keeps the element's own size and the other follows the
            // ratio; when that exceeds the parent it becomes the largest box of the ratio inside it.
            if dominant == E::HEIGHT {
                width = height * ratio;
            } else {
                height = width / ratio;
            }
            if width > parent_w + 1e-9 || height > parent_h + 1e-9 {
                width = lmin(parent_w, parent_h * ratio);
                height = width / ratio;
            }
            return (width, height);
        }
        // (FitWithinMaxSize shrinks the dominant axis by the float32 factor that brings the other axis into the box: Studio
        // 0.751, recording ui-layout/padding-constraints/2026-12-16-115241-8e2f28, an 88 x 60.0000038 box at ratio 0.5 is
        // f32(88 x f32(60.0000038 / 176)) = 30.0000038 wide, not 60.0000038 x 0.5)
        // A side below 0 counts by its length, and both take the sign of the side that is kept: 200 x -20 at ratio 2.87 is
        // -57.4 x -20, 8.4 x -20 at 0.5 is 8.4 x 16.8, and with a side of 0 both are 0 (Studio 0.751, recording
        // automation/client/rui_layout_fuzz1/2026-12-28-112455-bd902e).
        let (long_w, long_h) = (width.abs(), height.abs());
        let signed = |size: f64, kept: f64| if kept < 0.0 { -size } else { size };
        if dominant == E::HEIGHT {
            let from_height = f32r(long_h * ratio);
            if from_height <= long_w {
                return (signed(from_height, height), height);
            }
            return (width, signed(f32r(long_h * f32r(long_w / from_height)), width));
        }
        let from_width = f32r(long_w / ratio);
        if from_width <= long_h {
            return (width, signed(from_width, width));
        }
        (signed(f32r(long_w * f32r(long_h / from_width)), height), height)
    }

    /// Base size from Size / SizeConstraint against the parent's content size (all unscaled).
    fn base_size(&self, id: InstanceId, parent_w: f64, parent_h: f64) -> (f64, f64) {
        self.base_of(id, self.udim2(id, self.l.ids.n.Size), parent_w, parent_h)
    }

    #[inline]
    fn base_of(&self, id: InstanceId, size: [f64; 4], parent_w: f64, parent_h: f64) -> (f64, f64) {
        let constraint = self.code(id, self.l.ids.n.SizeConstraint);
        let (mut relative_w, mut relative_h) = (parent_w, parent_h);
        if constraint == E::RELATIVE_XX {
            relative_h = parent_w;
        } else if constraint == E::RELATIVE_YY {
            relative_w = parent_h;
        }
        (f32r(f32r(size[0] * relative_w) + size[1]), f32r(f32r(size[2] * relative_h) + size[3]))
    }

    /// BaseSize of an automatic object: on an automatic axis an offset below 0 counts for nothing. A (1, -500) box in 200 px is 200
    /// wide (Studio 0.751, recording automation/client/rui_layout_odd2/2026-12-28-104245-9c7683).
    /// `listed`: not in an automatic list, which counts it: a (1, -20) label is 270 px of a 290 px room (Studio 0.747,
    /// layout-autotext-matrix list_X_s1m; a (0.5, -20) frame 130 of 300, recording
    /// automation/client/rui_layout_fuzz2/2026-12-28-112455-5498e8).
    fn automatic_base(&self, id: InstanceId, listed: (bool, bool), parent_w: f64, parent_h: f64) -> (f64, f64) {
        let (_, auto_x, auto_y) = self.automatic_axes(id);
        let (auto_x, auto_y) = (auto_x && !listed.0, auto_y && !listed.1);
        let size = self.udim2(id, self.l.ids.n.Size);
        self.base_of(id, [size[0], if auto_x { lmax(size[1], 0.0) } else { size[1] }, size[2], if auto_y { lmax(size[3], 0.0) } else { size[3] }], parent_w, parent_h)
    }

    #[inline]
    fn automatic_axes(&self, id: InstanceId) -> (u8, bool, bool) {
        let automatic = self.code(id, self.l.ids.n.AutomaticSize);
        (automatic, automatic == E::X || automatic == E::XY, automatic == E::Y || automatic == E::XY)
    }

    // AutomaticSize measures

    /// Descendants count (DescendantExtent): returns the far edges in local px from `record`'s
    /// content origin of what `id` holds.
    /// `leaf_axes`: the axes (automatic ones) on which a container's childless descendants size against its Size.
    /// `lists`: see [`Self::extent_visit`].
    fn descendant_extent(&mut self, id: InstanceId, record: &Record, zero_x: bool, zero_y: bool, leaf_axes: (bool, bool), lists: Option<(u8, Below)>) -> (f64, f64) {
        let origin = (record.content.x, record.content.y, record.scale);
        let (max_x, max_y) = self.extent_visit(id, id, record, None, zero_x, zero_y, origin, leaf_axes, lists);
        (if zero_x { max_x } else { 0.0 }, if zero_y { max_y } else { 0.0 })
    }

    /// DescendantExtent's Visit: the far edges of what `parent` holds (its own far padding included
    /// below the top). Below the top, `leaves` is the record the parent's childless children size
    /// against; the children that hold children size against `parent_record`. `lists`: below an automatic flex item, the
    /// list's main axis and which of the scaled containers that lay out their children count there.
    #[allow(clippy::too_many_arguments)]
    fn extent_visit(
        &mut self,
        top_id: InstanceId,
        parent: InstanceId,
        parent_record: &Record,
        leaves: Option<&Record>,
        axis_x: bool,
        axis_y: bool,
        origin: (f64, f64, f64),
        leaf_axes: (bool, bool),
        lists: Option<(u8, Below)>,
    ) -> (f64, f64) {
        let (origin_x, origin_y, scale) = origin;
        let top = parent == top_id;
        let start_x = if top { 0.0 } else { (parent_record.content.x - origin_x) / scale };
        let start_y = if top { 0.0 } else { (parent_record.content.y - origin_y) / scale };
        let (mut edge_x, mut edge_y) = (start_x, start_y);
        let mut holds = false;
        {
            // (`only`: Some(true) visits the childless children, Some(false) the others, None all)
            let mut visit = |pass: &mut Pass, child: InstanceId, child_record: &Record, only: Option<bool>| {
                if !pass.visible(child) {
                    return;
                }
                let nested = pass.has_gui_children(child);
                // (the height of a label's text in the box's whole share of the room: fitted into 144 px it is 138 high, though the label ends
                // up 68.6, rui_layout_odd3, DeepShare YXscaled2)
                if let Some(text_h) = child_record.text_down && only != Some(true) && !top && axis_y && parent_record.align_start.is_some_and(|(_, y)| y)
                    && !matches!(lists, Some((_, Below::EmptyGrids | Below::Grids))) && pass.layout_object(parent).is_none()
                {
                    edge_y = lmax(edge_y, start_y + pass.text_foot(child, text_h) * (parent_record.scale / scale));
                }
                if only.is_some_and(|leaf| leaf == nested) {
                    return;
                }
                // (the items of a list in a Folder counted with it, as those of the object's own list do)
                if top && pass.parent(child).is_some_and(|holder| holder != parent && pass.lists_folder(holder)) {
                    return;
                }
                holds = true;
                let scrolling = pass.class(child) == pass.l.ids.c.ScrollingFrame;
                let (_, auto_x, auto_y) = pass.automatic_axes(child);
                // (one that follows the frame, ScaleWithParentSize, counts by its box alone: `shape_by_parent`)
                if top && lists.is_none() && pass.layout_object(parent).is_none() && pass.follows_parent(child) {
                    return;
                }
                let child_x = axis_x && !scrolling && !auto_x;
                let child_y = axis_y && !scrolling && !auto_y;
                let child_size = pass.udim2(child, pass.l.ids.n.Size);
                let below = lists.map(|(_, below)| below);
                // (`own`: a grid automatic along the list, which is one of the item's own children when `top`: ComputeSize gives it its
                // room there. Below a plain holder it has a cell to a line in no room, 60 px of 400: layout_grid2 autoHeld)
                let own = lists.is_some_and(|(axis, _)| if axis == E::X { auto_x } else { auto_y }) && !scrolling;
                let grid = lists.is_some_and(|(axis, below)| below != Below::All && ((own && !top) || if axis == E::X { child_x } else { child_y })) && pass.is_grid(child);
                let only_grids = matches!(below, Some(Below::EmptyGrids | Below::Grids));
                if grid && own && !only_grids {
                    pass.l.grids_below = true;
                    return;
                }
                // Measured (Studio 0.751, layout_rooms4 wrap*, fill*, grow*): a box whose list has flex, Wraps too, counts by its Size's offset
                // or its padding, whatever it holds: a (1, 0) by (0, 40) one is 0 x 40 to the frame. One that is automatic on
                // the other axis counts its items as they are before the flex (fillTall 120, not 200; wrapTall 180).
                let flex_list = nested && !scrolling && pass.layout_object(child).is_some_and(|list| list.class(pass.state) == pass.l.ids.c.UIListLayout && pass.list_has_flex(child, list));
                if flex_list && !auto_x && !auto_y {
                    if !only_grids {
                        let (left, right, top, bottom) = pass.padding_offsets(child);
                        let units = child_record.scale / scale;
                        let (w, h) = (if child_size[0] != 0.0 { lmax(child_size[1], left + right) } else { child_size[1] }, if child_size[2] != 0.0 { lmax(child_size[3], top + bottom) } else { child_size[3] });
                        let (w, h) = pass.apply_size_constraint(child, w, h);
                        edge_x = lmax(edge_x, (child_record.x - origin_x) / scale + w * units);
                        edge_y = lmax(edge_y, (child_record.y - origin_y) / scale + h * units);
                    }
                    return;
                }
                // Measured (Studio 0.751, recording automation/client/rui_layout_odd7/2026-12-28-114907-caf73b, Held): along a list an item counts by its box
                // alone, whatever it holds, and so does what is in a grid's cell: 45 + 5 + 30 px around a 90 x 70 box count 80 x 70 in a
                // row, and three 20 px cells 70 x 12.
                let flow = if top { None } else { pass.layout_object(parent) };
                let (own_x, own_y) = match flow {
                    Some(flow) if flow.class(pass.state) == pass.l.ids.c.UIListLayout => {
                        let horizontal = pass.code(styled::resolve(pass.state, flow), pass.l.ids.n.FillDirection) == E::HORIZONTAL;
                        (horizontal, !horizontal)
                    }
                    Some(flow) if flow.class(pass.state) == pass.l.ids.c.UIGridLayout => (true, true),
                    _ => (false, false),
                };
                if only_grids {
                    // (a grid inside a list counts with that list)
                    if !grid && pass.layout_object(child).is_some() {
                        return;
                    }
                    if grid && (own || below == Some(Below::EmptyGrids)) {
                        edge_x = lmax(edge_x, (child_record.x + child_record.w - origin_x) / scale);
                        edge_y = lmax(edge_y, (child_record.y + child_record.h - origin_y) / scale);
                    }
                } else if !top {
                    // A scale-sized container counts by what it holds (visited below), not by its box
                    if own_x || !(nested && child_x && child_size[0] != 0.0) {
                        edge_x = lmax(edge_x, (child_record.x + child_record.w - origin_x) / scale);
                    }
                    if own_y || !(nested && child_y && child_size[2] != 0.0) {
                        edge_y = lmax(edge_y, (child_record.y + child_record.h - origin_y) / scale);
                    }
                }
                // (the text of a label with a scaled width counts there too: in a (0.5, 0) box with 100 px of room a (1, 0) one of
                // 50 px counts the 92 px its text takes in 100, layout_rooms boxTallHalf)
                // (not in a frame that has no width of its own in that box: layout_rooms_more tallAutoInside)
                let in_scaled = parent_record.align_start.is_some_and(|(x, _)| x);
                // (an unwrapped one that isn't automatic counts its box alone there: layout_odd3 Deep* XNoneplain*)
                let n = pass.l.ids.n;
                let boxed_text = || pass.code(child, n.AutomaticSize) != E::Y && !pass.is_true(child, n.TextWrapped) && !pass.is_true(child, n.TextScaled);
                if in_scaled && !only_grids && child_x && child_size[0] != 0.0 && pass.is_text_object(child) && pass.layout_object(parent).is_none() && !boxed_text() {
                    let units = parent_record.scale;
                    let room = parent_record.available.unwrap_or(parent_record.content.w) / units;
                    let space_h = parent_record.available_h.unwrap_or(parent_record.content.h) / units;
                    let (far, ..) = pass.scaled_text(child, room, parent_record.content.h / units, space_h, units, true);
                    edge_x = lmax(edge_x, start_x + far * (units / scale));
                }
                // (and one of a fixed width under a UIScale, at any depth: layout_folders sizedDeep*)
                if !top && !only_grids && child_x && child_size[0] == 0.0 && pass.is_text_object(child) && pass.text_past_box(child, parent_record.scale) {
                    let units = parent_record.scale;
                    let listed = pass.layout_object(parent).map(|list| pass.code(styled::resolve(pass.state, list), pass.l.ids.n.FillDirection) == E::HORIZONTAL);
                    if listed != Some(true) {
                        let space_h = parent_record.available_h.unwrap_or(parent_record.content.h) / units;
                        let (far, _, wide) = pass.scaled_text(child, parent_record.content.w / units, parent_record.content.h / units, space_h, units, listed.is_none());
                        edge_x = lmax(edge_x, start_x + if listed.is_none() { far } else { wide } * (units / scale));
                    }
                }
                // (a container with a scaled width that is automatic on Y counts as high as the room makes it, not as high as the
                // frame's own Size does: layout_rooms boxTallWide, gridTall, 36 of 288 px and 25 of 70; see LayoutChildren)
                if top && nested && axis_x && axis_y && !scrolling && matches!(below, None | Some(Below::Plain)) {
                    if auto_y && !auto_x && child_size[0] != 0.0 {
                        edge_y = lmax(edge_y, (child_record.y + child_record.h - origin_y) / scale);
                    }
                    if auto_x && !auto_y && child_size[2] != 0.0 {
                        edge_x = lmax(edge_x, (child_record.x + child_record.w - origin_x) / scale);
                    }
                }
                if !child_x && !child_y {
                    return;
                }
                if !nested && pass.first_child_of(child, pass.l.ids.c.UIPadding).is_none() {
                    return;
                }
                let mut inner = child_record.clone();
                if (parent_record.measuring.is_some() && parent_record.align_start.is_some()) || flex_list {
                    inner.cold_mut().measuring = Some((child_x, child_y));
                }
                if let Some((axis, Below::Plain)) = lists {
                    inner.cold_mut().gap_room = Some(axis);
                }
                if child_x {
                    inner.cold_mut().size_w = Some(inner.content.w);
                    inner.cold_mut().item_w = Some(inner.content.w);
                    inner.cold_mut().sizing_w = Some(0.0);
                    inner.cold_mut().local_sizing_w = Some(0.0);
                }
                if child_y {
                    inner.cold_mut().size_h = Some(inner.content.h);
                    inner.cold_mut().item_h = Some(inner.content.h);
                    inner.cold_mut().sizing_h = Some(0.0);
                    inner.cold_mut().local_sizing_h = Some(0.0);
                }
                // Measured (a slider prompt's amount buttons): a list in a container of offset size keeps its
                // alignment; only scale-sized containers measure their list from the padding.
                inner.cold_mut().align_start = Some((child_x && child_size[0] != 0.0, child_y && child_size[2] != 0.0));
                // Measured (fixtures/layout-autonested-scalepos.luau, a 0.747 client): inside a plain container the
                // children that hold children size against its measured content box, but its childless children
                // size against its own Size resolved against that box, as an automatic frame's children do in its
                // first pass, and the edges count its padding's offsets only. A (0.5, 0.5) frame measured 95 x 77.5
                // holding a (1, 1) frame counts 38.75 high, not 77.5; (0.8, 0.8) frames three deep holding a (1, 1)
                // frame count 0.8^4 of the space; a 60 x 60 frame with 10 px of padding holding a (1, 1) frame counts
                // 10 + 60 + 10.
                // (measured on automatic axes only; a UIAspectRatioConstraint's measure of the other axis keeps the
                // container's content box for every child)
                let plain = pass.layout_object(child).is_none();
                let (leaf_x, leaf_y) = (child_x && leaf_axes.0, child_y && leaf_axes.1);
                if let (true, Some(pad)) = (plain, pass.first_part_of(child, pass.l.ids.c.UIPadding)) {
                    // (a near padding with a scale part starts the edges at its offset part)
                    let n = pass.l.ids.n;
                    let (offset_left, _, offset_top, _) = pass.padding_offsets(child);
                    if leaf_x && pass.udim(pad, n.PaddingLeft).0 != 0.0 {
                        inner.content.x = f32r(child_record.x + offset_left * inner.scale);
                    }
                    if leaf_y && pass.udim(pad, n.PaddingTop).0 != 0.0 {
                        inner.content.y = f32r(child_record.y + offset_top * inner.scale);
                    }
                }
                // (a container whose list has flex never counts there: 0, not the 16 px of its icon)
                let left_out = lists.and_then(|(axis, below)| {
                    let part = if axis == E::X { child_size[0] } else { child_size[2] };
                    let list = pass.layout_object(child).filter(|l| part != 0.0 && l.class(pass.state) == pass.l.ids.c.UIListLayout)?;
                    (below == Below::Plain || pass.list_has_flex(child, list)).then_some(axis)
                });
                if grid && !only_grids {
                    pass.l.grids_below = true;
                    return;
                }
                // (what a grid holds counts as anywhere, and so does a grid in a list that counts)
                let lists = match lists {
                    Some(_) if grid => None,
                    Some((axis, Below::Lists)) if !plain => Some((axis, Below::All)),
                    lists => lists,
                };
                let child_scale = inner.scale;
                let leaf_record = (plain && (leaf_x || leaf_y)).then(|| {
                    let resolve = |scale_part: f64, offset: f64, content: f64| lmax(f32r(f32r(scale_part * (content / child_scale)) + offset), 0.0) * child_scale;
                    let mut leaf = inner.clone();
                    if leaf_x {
                        let width = resolve(child_size[0], child_size[1], inner.content.w);
                        leaf.cold_mut().size_w = Some(width);
                        leaf.cold_mut().item_w = Some(width);
                    }
                    if leaf_y {
                        let height = resolve(child_size[2], child_size[3], inner.content.h);
                        leaf.cold_mut().size_h = Some(height);
                        leaf.cold_mut().item_h = Some(height);
                    }
                    let (own_w, own_h) = inner.asked.unwrap_or((child_record.w / child_scale, child_record.h / child_scale));
                    let own = |leaf: Option<f64>, on: bool, own: f64| leaf.filter(|_| on).map_or(own, |v| v / child_scale);
                    leaf.cold_mut().asked = Some((own(leaf.size_w, leaf_x, own_w), own(leaf.size_h, leaf_y, own_h)));
                    leaf
                });
                let (held_x, held_y) = pass.extent_visit(top_id, child, &inner, leaf_record.as_ref(), child_x, child_y, origin, leaf_axes, lists);
                // Measured (Studio 0.751, recording automation/client/rui_layout_odd6/2026-12-28-114529-db71cd): a box that holds something larger counts as
                // one of that size, which its own AnchorPoint places: a 40 px box at its frame's right edge by an AnchorPoint of 1 counts
                // nothing, whatever it holds, and one in the middle half of the 90 px it holds, 45, not 20 px less. Across a list it counts
                // from the list's near edge, wherever the list aligns it: 90 beside a 70 px one in a centred column, not 105.
                let (mut held_x, mut held_y) = (held_x, held_y);
                if !only_grids && nested {
                    // (its padding counts whole where its box is smaller: 24 px between 5 + 4 px count 33 in one of no height, rui_layout_odd7;
                    // one that holds nothing counts by its box, whatever its padding: fixtures/layout-autosize-constraint.luau, fn_pad_s10)
                    let (left, _, top_pad, _) = pass.padding_offsets(child);
                    let units = inner.scale / scale;
                    held_x += lmax((child_record.x - inner.content.x) / scale + left * units, 0.0);
                    held_y += lmax((child_record.y - inner.content.y) / scale + top_pad * units, 0.0);
                    let (near_x, near_y) = ((child_record.x - origin_x) / scale, (child_record.y - origin_y) / scale);
                    if own_x != own_y {
                        held_x -= near_x - start_x;
                        held_y -= near_y - start_y;
                    } else if !own_x {
                        let anchor = pass.vec2(child, pass.l.ids.n.AnchorPoint).unwrap_or((0.0, 0.0));
                        held_x -= anchor.0 * (held_x - near_x - child_record.w / scale);
                        held_y -= anchor.1 * (held_y - near_y - child_record.h / scale);
                    }
                }
                if child_x && !own_x && left_out != Some(E::X) {
                    edge_x = lmax(edge_x, held_x);
                }
                if child_y && !own_y && left_out != Some(E::Y) {
                    edge_y = lmax(edge_y, held_y);
                }
            };
            match leaves {
                Some(leaf_record) if !top => {
                    self.layout_children(parent, parent_record, true, Some(&mut |pass: &mut Pass, child: InstanceId, record: &Record| visit(pass, child, record, Some(false))));
                    self.layout_children(parent, leaf_record, true, Some(&mut |pass: &mut Pass, child: InstanceId, record: &Record| visit(pass, child, record, Some(true))));
                }
                _ => {
                    self.layout_children(parent, parent_record, true, Some(&mut |pass: &mut Pass, child: InstanceId, record: &Record| visit(pass, child, record, None)));
                }
            }
        }
        if top {
            return (edge_x, edge_y);
        }
        let ratio = parent_record.scale / scale;
        // Measured (fixtures/layout-autosize-constraint.luau): what a UISizeConstraint'd descendant holds counts
        // clamped by its constraint inside its padding (a 30 px capped frame holding 40 px inside 6 + 6 px of
        // padding counts 42; one with MinSize 22 holding 4 px counts 34); one that holds nothing counts by its box.
        if holds && self.has_size_constraint(parent) {
            let (held_x, held_y) = self.apply_size_constraint(parent, (edge_x - start_x) / ratio, (edge_y - start_y) / ratio);
            edge_x = start_x + held_x * ratio;
            edge_y = start_y + held_y * ratio;
        }
        // Measured (Studio 0.751, recording automation/client/rui_layout_around/2026-12-28-102425-ee292d): one with a UIAspectRatioConstraint counts
        // it in that ratio: a 200 x 180 box in one of ratio 1 counts 180 x 180, a 200 x 20 one 20 x 20.
        if holds && self.aspect_ratio(parent).is_some() && !self.aspect_scales_with_parent(parent) {
            let (held_x, held_y) = self.apply_aspect_ratio(parent, (edge_x - start_x) / ratio, (edge_y - start_y) / ratio, INF, INF);
            edge_x = start_x + held_x * ratio;
            edge_y = start_y + held_y * ratio;
        }
        let (_, pad_right, _, pad_bottom) = self.padding_offsets(parent);
        (edge_x + pad_right * ratio, edge_y + pad_bottom * ratio)
    }

    /// Whether the text of a label with a width of its own, automatic on Y, can count wider than its box in a frame automatic on X of
    /// `scale`: under a UIScale above 1, its own or one around it (see [`Self::scaled_text`]). Studio 0.751, layout_folders sized*:
    /// one that isn't automatic (sizedBox*) counts its box.
    fn text_past_box(&self, id: InstanceId, scale: f64) -> bool {
        self.code(id, self.l.ids.n.AutomaticSize) == E::Y && self.udim2(id, self.l.ids.n.Size)[0] == 0.0 && self.own_scale(id) * scale > 1.0
    }

    /// How far the text of a label with a scaled width reaches in a frame automatic on X with `room_w` px of room, how high it
    /// is there, and how wide it counts (local units of the frame; `space_h`: the height it can grow into; `placed`: by its
    /// Position, not by a list).
    #[allow(clippy::too_many_arguments)]
    fn scaled_text(&mut self, id: InstanceId, room_w: f64, parent_h: f64, space_h: f64, scale: f64, placed: bool) -> (f64, f64, f64) {
        let n = self.l.ids.n;
        let size = self.udim2(id, n.Size);
        let position = self.udim2(id, n.Position);
        let auto_y = self.code(id, n.AutomaticSize) == E::Y;
        let wrapped = self.is_true(id, n.TextWrapped);
        let own_scale = self.own_scale(id);
        let (pad_left, pad_right, pad_top, pad_bottom) = self.padding_offsets(id);
        let (pads_x, pads_y) = (pad_left + pad_right, pad_top + pad_bottom);
        let base_h = size[2] * parent_h + if auto_y { lmax(size[3], 0.0) } else { size[3] };
        // (its UISizeConstraint keeps the box it wraps and fits in, its padding is no room for it: Studio 0.751, recordings
        // automation/client/rui_layout_odd2/2026-12-28-104245-9c7683, Size XYYleast*, and rui_layout_odd3, Pads)
        let (box_w, _) = self.apply_size_constraint(id, lmax(size[0] * room_w + size[1], 0.0), base_h);
        let (_, most_h) = self.apply_size_constraint(id, box_w, INF);
        let anchor = self.vec2(id, n.AnchorPoint).unwrap_or((0.0, 0.0));
        // (its Size counts in its own units, before its UIScale: a (1, 0) one of scale 1.5 in 100 px wraps in 150 px, layout_rooms_scaled
        // wordsScaled*)
        let box_h = if auto_y {
            let space = growth_space(space_h, if placed { position[2] * if space_h < INF { space_h } else { parent_h } + position[3] } else { 0.0 }, if placed { anchor.1 } else { 0.0 });
            let least = if self.is_true(id, n.TextScaled) { 0.0 } else { base_h };
            lmax(lmin(lmax(space / own_scale, least), most_h) - pads_y, 0.0)
        } else {
            lmax(base_h - pads_y, 0.0)
        };
        let wrap_w = lmax(if wrapped && !auto_y { size[1] } else { box_w } - pads_x, 0.0);
        let info = self.layout_text(id, wrap_w, box_h, scale * own_scale, false);
        // Measured (Studio 0.751, layout_rooms_scaled, layout_folders sized*): the text counts by its px on the screen, as if they were the
        // frame's own units: 271 px of text in a frame of UIScale 1.5 make it 271 wide there, so 406.5 px. An unwrapped one's end at its box:
        // 80 units of scale 1.5 count 120 px x 1.5. Its AnchorPoint takes its share of that width.
        // (one with a scaled width counts its box in the frame's units: layout_limits labelScaledLoose*)
        let units = if size[0] == 0.0 { own_scale * scale } else { 1.0 };
        let text_w = (if wrapped { info.absolute_x } else { lmin(info.absolute_x, lmax(box_w - pads_x, 0.0) * units) } + pads_x * units) * own_scale;
        let share = 1.0 - clamp(anchor.0, 0.0, 1.0);
        (position[1] + share * text_w, self.apply_size_constraint(id, box_w, lmax(base_h, info.bounds_y + pads_y)).1, text_w)
    }

    /// How high the text of a label automatic on X alone with a scaled height counts in a frame automatic on Y (the frame's units; None for
    /// any other object): its box is its Size's share of what that makes of the frame. By its px on the screen, as widths do in
    /// `scaled_text`. (Studio 0.751, recordings automation/client/rui_layout_odd2/2026-12-28-104245-9c7683, Words Y*X*, and rui_layout_odd3, Pads YX*:
    /// four lines of 14 px in a (0.5, 0.6) label with 3 + 5 px of padding make a frame 40 px high 64, and the label 38.4)
    fn text_down(&self, id: InstanceId, sized: &Sized) -> Option<f64> {
        let n = self.l.ids.n;
        if self.code(id, n.AutomaticSize) != E::X || self.udim2(id, n.Size)[2] == 0.0 || !self.is_text_object(id) {
            return None;
        }
        let (_, _, pad_top, pad_bottom) = self.padding_offsets(id);
        sized.bounds.map(|(_, bounds_y)| (bounds_y + pad_top + pad_bottom) * self.own_scale(id))
    }

    /// Where that text ends below its parent's content origin, whose height isn't known yet.
    fn text_foot(&self, id: InstanceId, text_h: f64) -> f64 {
        let n = self.l.ids.n;
        let anchor = clamp(self.vec2(id, n.AnchorPoint).unwrap_or((0.0, 0.0)).1, 0.0, 1.0);
        self.udim2(id, n.Position)[3] + (1.0 - anchor) * text_h
    }

    /// Fast path of [`Self::compute_size`] for objects already known to have AutomaticSize None/Empty.
    fn compute_size_non_auto(&mut self, id: InstanceId, parent_w: f64, parent_h: f64) -> Sized {
        if let Some(slot) = self.l.text_carries.get_mut(id) {
            *slot = None;
        }
        let (mut width, mut height) = self.base_size(id, parent_w, parent_h);
        (width, height) = self.apply_size_constraint(id, width, height);
        (width, height) = self.apply_aspect_ratio(id, width, height, parent_w, parent_h);
        Sized {
            w: width,
            h: height,
            text_box: None,
            base_w: width,
            base_h: height,
            measure_w: None,
            measure_h: None,
            held_w: None,
            held_h: None,
            bounds: None,
            grow: None,
            basis: None,
            start_y: None,
            start_x: None,
            kept: None,
            first: None,
            grids: false,
            stable: (INF, INF),
            counted: (INF, INF),
        }
    }

    /// Resolves an automatic GuiObject's final unscaled size (constraints + automatic size) (ComputeSize).
    fn compute_size(&mut self, id: InstanceId, args: SizeArgs) -> Sized {
        let SizeArgs { intrinsic, given, parent_w, parent_h, scale, available, measure_parent_w, measure_parent_h, available_h, room_w, room_h, gap_room, listed, full_w, full_h } = args;
        let (_, auto_x, auto_y) = self.automatic_axes(id);
        if let Some(slot) = self.l.text_carries.get_mut(id) {
            *slot = None;
        }

        let (mut width, mut height) = self.automatic_base(id, listed, parent_w, parent_h);
        let own_size = (width, height);
        // Measured (layout-probe-autopad, -autopad2): text objects resolve the scale Size of their
        // automatic axes against the parent's whole size, not its content box. So does every childless object, and that size is what the
        // parent's own Size asks for, whatever its constraints or its layout make of it: in a 120 x 80 frame that a ratio of 1 makes
        // 80 x 80, with or without padding, a (1, 1) one is 120 x 80 (Studio 0.751, recordings
        // automation/client/rui_layout_asked/2026-12-28-101100-96edeb and rui_layout_around/2026-12-28-102425-ee292d).
        if let Some(full_width) = full_w && !self.has_gui_children(id) {
            let full_height = full_h.unwrap_or(parent_h);
            let (full, plain) = (self.automatic_base(id, listed, full_width, full_height), self.automatic_base(id, (true, true), full_width, full_height));
            // (an offset below 0 counts for nothing against the content box only: of a frame whose content box is 100 px and whose Size asks
            // for 120, a (1, -10) object is 110 wide and a (1, -30) one 100, recording automation/client/rui_layout_fuzz2/2026-12-28-112455-5498e8)
            if auto_x {
                width = if full_width > parent_w { lmax(width, plain.0) } else { full.0 };
            }
            if auto_y {
                height = if full_height > parent_h { lmax(height, plain.1) } else { full.1 };
            }
        }
        (width, height) = self.apply_size_constraint(id, width, height);
        // (a flex item in the size its list gave it)
        match given {
            Some((E::X, given)) => width = if auto_x { lmax(width, given) } else { given },
            Some((_, given)) => height = if auto_y { lmax(height, given) } else { given },
            None => {}
        }
        // An automatic object's UIAspectRatioConstraint first fits its base Size, as on any object (see the stable
        // size below).
        let aspect_holder = self.aspect_ratio(id).is_some();
        let (fit_w, fit_h) = if aspect_holder { self.apply_aspect_ratio(id, width, height, parent_w, parent_h) } else { (width, height) };
        let (base_w, base_h);
        let (mut child_measure_w, mut child_measure_h) = (None, None);
        let (held_w, held_h);

        let mut text_box = None;
        let mut measured_bounds = None;
        let mut grow = None;
        let mut basis = None;
        let (mut start_x, mut start_y) = (None, None);
        let mut kept = None;
        let mut first = None;
        let mut grids = false;
        let (mut stable, mut counted) = ((INF, INF), (INF, INF));
        {
            // Measured: when an ancestor's UIAspectRatioConstraint shrank its automatic size,
            // automatic content is still measured against the ancestor's unconstrained size.
            let (mut measure_width, mut measure_height) = (width, height);
            if let Some(measure_parent_w) = measure_parent_w {
                let (measured_w, measured_h) = self.automatic_base(id, listed, measure_parent_w, measure_parent_h.unwrap_or(parent_h));
                (measure_width, measure_height) = self.apply_size_constraint(id, measured_w, measured_h);
            }

            // Measured: UIPadding scale components do not count towards the automatic size.
            let (pad_left, pad_right, pad_top, pad_bottom) = self.padding_offsets(id);
            // (what it holds is measured in what its Size makes of its parent's room, on the axis that isn't automatic: see
            // LayoutChildren)
            let sized_in_room = (room_w.is_some() || room_h.is_some()).then(|| {
                let (w, h) = self.automatic_base(id, listed, room_w.unwrap_or(parent_w), room_h.unwrap_or(parent_h));
                self.apply_size_constraint(id, w, h)
            });
            let given_on = |axis: u8| given.is_some_and(|(main, _)| main == axis);
            // Measured (Studio 0.751, layout_folders pad*, tradePart*): what it holds has the room less the whole padding, whose scale
            // counts against what the object's Size makes of its parent's room: text in a 100 px wide label with a 0.2 PaddingLeft wraps
            // in 80 px, and in an automatic one of that Size with 200 px of room in 180. The object itself grows by the offsets alone.
            let (full_left, full_right, full_top, full_bottom) = {
                let (w, h) = sized_in_room.unwrap_or((width, height));
                self.padding(id, if given_on(E::X) { width } else { w }, if given_on(E::Y) { height } else { h })
            };
            let (full_w_pads, full_h_pads) = (full_left + full_right, full_top + full_bottom);
            let inner_width = lmax(measure_width - full_w_pads, 0.0);
            let inner_height = lmax(measure_height - full_h_pads, 0.0);
            let room_x = sized_in_room.filter(|_| !auto_x && room_w.is_some() && !given_on(E::X)).map(|(w, _)| lmax(w - full_w_pads, 0.0));
            let room_y = sized_in_room.filter(|_| !auto_y && room_h.is_some() && !given_on(E::Y)).map(|(_, h)| lmax(h - full_h_pads, 0.0));
            let (mut cap_w, mut cap_h) = (INF, INF);
            self.size_constraints(id, |_, max| {
                cap_w = lmin(cap_w, max.0);
                cap_h = lmin(cap_h, max.1);
            });
            // Measured (Studio 0.751, layout_outer thinWords*, layout_folders trade*): that room is its holder's, whatever its own Size, and
            // less than nothing where the padding takes more than there is: in a holder with no height, a 0.1 gap in a (1, 0.9) list with
            // 25 + 25 px of padding is 0.1 x 0.9 x -50 = -4.5 px, and a (1, 0.5) item beside a 60 px one counts -25.
            // (a grid's is at least its own Size: layout_grid2 columnAuto*, layout_own gridItemBase*)
            let grid = self.is_grid(id);
            let own_room = |axis: u8, inner: f64| if grid && !given_on(axis) { inner } else { -INF };
            let mut inner_available = if auto_x {
                match available {
                    Some(available) => lmax(lmin(available, cap_w) - full_w_pads, own_room(E::X, inner_width)),
                    None => INF,
                }
            } else {
                room_x.unwrap_or(inner_width)
            };
            let mut inner_available_h = if auto_y {
                match available_h {
                    Some(available_h) => lmax(lmin(available_h, cap_h) - full_h_pads, own_room(E::Y, inner_height)),
                    None => INF,
                }
            } else {
                room_y.unwrap_or(inner_height)
            };
            // Measured (fixtures/layout-autosize-aspect2.luau gap01_*, layout-autosize-prompt.luau popups; a 0.747
            // client): an object automatic on one axis with a UIAspectRatioConstraint lets its children grow on that
            // axis only into the box its constraint makes of its base Size with the room it has (capped by its
            // MaxSize) on that axis, less its padding: a 240 x 60 frame of ratio 3 with 170 px of room below offers
            // 80 (a 0.8 scale panel's list gaps measure against 0.8 x (80 - 16)), 56 with 56 px of room, 50 under a
            // MaxSize of 50; of ratio 3 by height in a 296 px parent 296 / 3. A prompt holder of 500 x 158 at ratio
            // 3 offers 166.67, so its panel's 0.1 gaps measure against 0.8862 x (166.67 - 30).
            if aspect_holder && auto_x != auto_y {
                let (mut max_w, mut max_h) = (INF, INF);
                self.size_constraints(id, |_, max| {
                    max_w = lmin(max_w, max.0);
                    max_h = lmin(max_h, max.1);
                });
                if auto_y {
                    let room = lmax(lmin(available_h.unwrap_or(INF), max_h), 0.0);
                    let (_, grow_h) = self.apply_aspect_ratio(id, width, room, parent_w, parent_h);
                    inner_available_h = lmax(grow_h - pad_top - pad_bottom, 0.0);
                    grow = Some((None, Some(inner_available_h)));
                } else {
                    let room = lmax(lmin(available.unwrap_or(INF), max_w), 0.0);
                    let (grow_w, _) = self.apply_aspect_ratio(id, room, height, parent_w, parent_h);
                    inner_available = lmax(grow_w - pad_left - pad_right, 0.0);
                    grow = Some((Some(inner_available), None));
                }
            } else if aspect_holder && auto_x && !self.is_text_object(id) && !self.aspect_scales_with_parent(id) {
                // Measured (Studio 0.751, recording automation/client/rui_layout_odd7/2026-12-28-114907-caf73b, Room): one automatic on both axes has the
                // box its ratio makes of the whole room, capped by its MaxSize, less its padding: in 400 x 300 px one of ratio 1 with
                // 10 + 6 and 8 + 4 px of padding offers 284 x 288, and wrapped text in half of one of ratio 0.5 has 75 px.
                let (mut most_w, mut most_h) = (available.unwrap_or(INF), available_h.unwrap_or(INF));
                self.size_constraints(id, |_, max| {
                    most_w = lmin(most_w, max.0);
                    most_h = lmin(most_h, max.1);
                });
                let ratio = self.aspect_ratio(id).unwrap_or(1.0);
                let room_w = lmin(lmax(most_w, 0.0), lmax(most_h, 0.0) * ratio);
                if room_w < INF {
                    (inner_available, inner_available_h) = (lmax(room_w - pad_left - pad_right, 0.0), lmax(room_w / ratio - pad_top - pad_bottom, 0.0));
                    grow = Some((Some(inner_available), Some(inner_available_h)));
                }
            }
            let (mut content_width, mut content_height) = (0.0, 0.0);

            if self.is_text_object(id) {
                // Measured: text with AutomaticSize X is laid out in the width available in the
                // parent, then the object takes the text's width.
                let mut text_available = inner_available;
                if auto_x && let Some(available) = available {
                    text_available = lmax(available / self.own_scale(id) - full_w_pads, inner_width);
                }
                let mut text_available_h = inner_available_h;
                // (TextScaled fits the text to that room alone, and to what the label's Size makes of it where the label isn't automatic on
                // Y: a (0, 0.6) label in a frame automatic on Y with 300 px of room is as wide as its text in 180 px, whatever the frame's
                // height; a UIScale of 1.5 leaves the text two thirds of that. Studio 0.751, recordings
                // automation/client/rui_layout_odd/2026-12-28-103713-94bb81 and rui_layout_odd2)
                let fits = self.is_true(id, self.l.ids.n.TextScaled);
                if auto_y && let Some(available_h) = available_h {
                    text_available_h = lmax(available_h / self.own_scale(id) - full_h_pads, if fits { 0.0 } else { inner_height });
                }
                let text_height_room = if fits {
                    let (_, asked_h) = sized_in_room.filter(|_| room_h.is_some() && !given_on(E::Y)).unwrap_or((measure_width, measure_height));
                    lmax(asked_h / self.own_scale(id) - full_h_pads, 0.0)
                } else {
                    room_y.unwrap_or(inner_height)
                };
                // Measured (Studio invalidation probes): an unwrapped, untruncated, unscaled label keeps
                // the width it was measured at until one of its text properties changes.
                let n = self.l.ids.n;
                // (the key is copied out of the object only when the kept one is not it: a new measure follows)
                let mut sticky_key = None;
                let mut kept = None;
                if auto_x && !self.is_true(id, n.TextWrapped) && !self.is_true(id, n.TextScaled) && self.code(id, n.TextTruncate) == E::NONE {
                    let localized = self.localized_text(id);
                    let probe = self.text_measure_key(id, scale, localized.as_ref());
                    match self.l.sticky.get(id) {
                        Some(sticky) if probe.matches(&sticky.key) => kept = Some((sticky.info.clone(), sticky.text_box)),
                        _ => sticky_key = Some(probe.into_key()),
                    }
                }
                let text_info = match kept {
                    Some((info, kept_box)) => {
                        text_box = kept_box;
                        info
                    }
                    None => {
                        let height_basis = if auto_y { text_available_h } else { text_height_room };
                        // Measured (fixtures/layout-autotext-matrix.luau narrow_w40_nowrap, layout-autoavail-chain.luau;
                        // a 0.747 client): unwrapped AutomaticSize X text drops its last space run only where that
                        // fits the room it has, not its box: "Hi there" (53.33 px) in a (0.5, 30) label 50 px wide
                        // with 40 px of room keeps 53.33 (TextBounds too), laid out in a box that wide.
                        let room = match available {
                            Some(available) if auto_x && sticky_key.is_some() => lmax(available / self.own_scale(id) - full_w_pads, 0.0),
                            _ => INF,
                        };
                        let measure_at = if auto_x { lmin(text_available, room) } else { inner_width };
                        let mut info = self.layout_text(id, measure_at, height_basis, scale, false);
                        text_box = if auto_x { Some(if room < text_available { lmax(text_available, info.bounds_x) } else { text_available }) } else { None };
                        // Measured (layout-probe-autotrunc 36/36): an automatic width capped by a
                        // UISizeConstraint lays the text out again at the cap and takes that text's width.
                        if auto_x {
                            let (_, max_width) = self.size_limits(id);
                            let cap = max_width - pad_left - pad_right;
                            if info.bounds_x > cap + 1e-9 && cap >= 0.0 {
                                info = self.layout_text(id, cap, height_basis, scale, false);
                                text_box = Some(cap);
                            }
                        }
                        if let Some(key) = sticky_key {
                            self.l.sticky.set(id, Sticky { key, info: info.clone(), text_box });
                        }
                        info
                    }
                };
                content_width = lmax(content_width, text_info.bounds_x);
                let mut text_height = text_info.bounds_y;
                // Measured (Studio 0.751, layout_rooms boxTallHalf, boxTallMore): a label automatic on Y alone is as high as its text
                // in the width its room gives it, and draws it in its own: 46 px wide with 100 px of room it is 54 high,
                // not 126, and 260 px wide with 220 px it is 36, not 18.
                if let (true, Some(room)) = (auto_y, room_x) {
                    text_height = self.layout_text(id, room, text_available_h, scale, false).bounds_y;
                }
                // (wrapped text an automatic height's MaxSize cuts makes the label as high as the lines it holds, as TextBounds counts
                // them, not as high as the MaxSize: Studio 0.751, recording ui-text/text-autosize/2026-12-17, 18 px lines under a
                // MaxSize of 50 make 36, and 42 with 6 px of padding; unwrapped ones make 50)
                if auto_y && self.is_true(id, n.TextWrapped) {
                    let mut max_height = INF;
                    self.size_constraints(id, |_, max| max_height = max.1);
                    let cap = max_height - pad_top - pad_bottom;
                    if cap >= 0.0 && text_height > cap + 1e-9 {
                        let width = if auto_x { text_info.bounds_x } else { room_x.unwrap_or(inner_width) };
                        text_height = lmin(self.layout_text(id, width, cap, scale, false).absolute_y / scale, text_height);
                    }
                }
                content_height = lmax(content_height, text_height);
                measured_bounds = Some((text_info.absolute_x, text_info.absolute_y));
                // Measured (fixtures/layout-autotext-matrix.luau narrow_*, a 0.747 client): wrapped AutomaticSize XY
                // text with less room than its box measures its height with the text laid out in that room, while
                // its width, TextBounds and drawn text keep the box: a (0.5, 30) label "Hi there" in a 0 px wide
                // AutomaticSize Y frame is 30 wide and 100 tall (one glyph per line, capped by the 100 px it may
                // grow into) with TextBounds 28 x 60; in a 20 px frame 40 x 80.
                if auto_x && auto_y && self.is_true(id, n.TextWrapped) && let Some(available) = available {
                    let room = lmax(available / self.own_scale(id) - full_w_pads, 0.0);
                    if room < text_available {
                        let height_basis = text_available_h;
                        let narrow = self.layout_text(id, room, height_basis, scale, false);
                        content_height = lmax(content_height, narrow.bounds_y);
                    }
                }
            }

            // Measured: children size and position against a stable size.
            let measuring = (auto_x, auto_y);
            let probe = |content_w: f64, content_h: f64, measure_w: Option<f64>, measure_h: Option<f64>| {
                let mut probe = Record {
                    w: width * scale,
                    h: height * scale,
                    scale,
                    content: Rect { x: pad_left * scale, y: pad_top * scale, w: content_w * scale, h: content_h * scale },
                    visible: true,
                    ..Record::default()
                };
                let cold = probe.cold_mut();
                cold.available = if auto_x || room_x.is_some() { Some(inner_available * scale) } else { None };
                cold.available_h = if auto_y || room_y.is_some() { Some(inner_available_h * scale) } else { None };
                cold.measuring = Some(measuring);
                cold.measure_w = measure_w.map(|v| v * scale);
                cold.measure_h = measure_h.map(|v| v * scale);
                cold.asked = Some(own_size);
                probe
            };
            let flow = self.layout_object(id);
            let flow_class = flow.map(|flow| flow.class(self.state));
            let c_list = self.l.ids.c.UIListLayout;
            let c_grid = self.l.ids.c.UIGridLayout;
            // Measured (round 3): text children with a scale width extend an AutomaticSize X
            // container by their text rather than by their box.
            let mut text_extent: f64 = 0.0;
            let mut carry = CarryList::default();
            if auto_x && flow.is_none() && inner_available < INF {
                let children = self.gui_children(id);
                for &child in &children {
                    if self.visible(child) && self.is_text_object(child) {
                        let n = self.l.ids.n;
                        let child_size = self.udim2(child, n.Size);
                        let (_, child_auto_x, _) = self.automatic_axes(child);
                        let child_automatic = self.code(child, n.AutomaticSize);
                        if child_size[0] != 0.0 && !child_auto_x {
                            let space_h = if auto_y { inner_available_h } else { inner_height };
                            let (far, height, _) = self.scaled_text(child, inner_available, inner_height, space_h, scale, true);
                            text_extent = lmax(text_extent, far);
                            if child_automatic == E::Y {
                                carry.set(child, CarryEntry { height: Some(height), width: None });
                            }
                        } else if self.text_past_box(child, scale) {
                            let space_h = if auto_y { inner_available_h } else { inner_height };
                            text_extent = lmax(text_extent, self.scaled_text(child, inner_available, inner_height, space_h, scale, true).0);
                        }
                    }
                }
                self.l.give_vec(children);
            } else if (auto_x && inner_available < INF || auto_y && inner_available_h < INF) && flow_class == Some(c_list) {
                // Measured (round 3, list rows): text items with a scale width keep what the measure
                // against the available width gave them.
                let children = self.gui_children(id);
                let flexes = flow.is_some_and(|list| self.list_has_flex(id, list));
                let down = auto_x && !flexes && flow.is_some_and(|list| self.code(styled::resolve(self.state, list), self.l.ids.n.FillDirection) != E::HORIZONTAL);
                let (wide, high) = (auto_x && inner_available < INF, auto_y && inner_available_h < INF && !flexes);
                let room_w = if wide { inner_available } else { inner_width };
                for &child in &children {
                    if self.visible(child) && self.is_text_object(child) {
                        if down && self.text_past_box(child, scale) {
                            let space_h = if auto_y { inner_available_h } else { inner_height };
                            text_extent = lmax(text_extent, self.scaled_text(child, inner_available, inner_height, space_h, scale, false).2);
                        }
                        let n = self.l.ids.n;
                        let child_size = self.udim2(child, n.Size);
                        let child_automatic = self.code(child, n.AutomaticSize);
                        // Measured (Studio 0.751, recording automation/client/rui_layout_odd3/2026-12-28-104629-267f5f, List): the height too, whatever the
                        // text and either way the list runs: a (0.5, 0.6) label in a list with 300 px of room stays 180 high.
                        let keeps_h = high && child_size[2] != 0.0 && matches!(child_automatic, E::Y | E::XY);
                        let least_h = if high && child_size[2] != 0.0 { inner_available_h } else { inner_height };
                        if (wide && child_size[0] != 0.0 || keeps_h) && child_automatic != E::NONE && child_automatic != E::EMPTY {
                            let child_scale = self.own_scale(child);
                            if wide && child_size[0] != 0.0 && child_automatic == E::Y && (!keeps_h || self.is_true(child, n.TextWrapped)) {
                                if self.is_true(child, n.TextWrapped) {
                                    let box_w = lmax(child_size[0] * inner_available + child_size[1], 0.0);
                                    let base_h = child_size[2] * least_h + child_size[3];
                                    let space_h = if auto_y { inner_available_h } else { inner_height };
                                    let info = self.layout_text(child, box_w, lmax(space_h / child_scale, base_h), scale * child_scale, false);
                                    carry.set(child, CarryEntry {
                                        height: Some(lmax(base_h, info.bounds_y)),
                                        width: None,
                                    });
                                }
                            } else {
                                let item = self.compute_size(child, SizeArgs {
                                    intrinsic: None,
                                    given: None,
                                    parent_w: lmax(room_w, 0.0),
                                    parent_h: least_h,
                                    scale: scale * child_scale,
                                    available: Some(room_w),
                                    measure_parent_w: None,
                                    measure_parent_h: None,
                                    available_h: Some(if auto_y { inner_available_h } else { inner_height }),
                                    room_w: None,
                                    room_h: None,
                                    gap_room: None,
                                    listed: (auto_x, auto_y),
                                    full_w: Some(lmax(room_w, 0.0)),
                                    full_h: Some(least_h),
                                });
                                let keeps_w = wide && child_size[0] != 0.0 && child_automatic != E::Y;
                                carry.set(child, CarryEntry { height: keeps_h.then_some(item.h), width: keeps_w.then_some(item.w) });
                            }
                        }
                    }
                }
                self.l.give_vec(children);
            }
            let carry: Option<Carry> = if carry.is_empty() { None } else { Some(Rc::new(carry)) };
            self.l.text_carries.set(id, carry);
            let flow_items = flow_class == Some(c_list) || flow_class == Some(c_grid);
            let mut empty = probe(if auto_x { 0.0 } else { inner_width }, if auto_y { 0.0 } else { inner_height }, None, None);
            // Measured (fixtures/layout-autosize-constraint3.luau, layout-autolist-scalepad.luau; a 0.747 client): the
            // first pass measures against the object's own Size, its scale part resolved against the space the
            // object can grow into (capped by its MaxSize) less its padding (the padding's scale resolved against
            // the base size). A plain container's children size against it but still position against the empty
            // content box: a scale 1 child of a Size (0, 20) frame with 6 + 6 px of padding is 20 wide and the frame
            // 32; a 0.5 child of a Size (0, 50) frame capped at 30 asks for 25 and ends 12.5 wide; a Size (0.1, 0)
            // frame with 136 px to grow into gives 12.4. A list's scale Padding resolves against it: a Size
            // (1, 0, 0.2, 0) list with 0.1 + 4 and 6 px of padding in 150 px measures its gaps against
            // 0.2 x (150 - 7 - 6) = 27.4 (the frame 62.74).
            let list = flow_class == Some(c_list);
            let (first_w, first_h) = {
                let size = self.udim2(id, self.l.ids.n.Size);
                let (mut max_w, mut max_h) = (INF, INF);
                self.size_constraints(id, |_, max| {
                    max_w = lmin(max_w, max.0);
                    max_h = lmin(max_h, max.1);
                });
                let basis = |scale_part: f64, offset: f64, grow: Option<f64>, cap: f64, pads: f64| -> Option<f64> {
                    let grow = grow.filter(|v| *v < INF)?;
                    let basis = f32r(f32r(scale_part * (lmin(grow, cap) - pads)) + offset);
                    Some(if list { basis } else { lmax(basis, 0.0) })
                };
                (
                    if auto_x { basis(size[0], size[1], available, max_w, full_w_pads) } else { None },
                    if auto_y { basis(size[2], size[3], available_h, max_h, full_h_pads) } else { None },
                )
            };
            // (measured again in the size its list gave it, an item is no wider for its own Size: one of 500 px shrunk to 360 holds a
            // (1, 20) box of 380 there and so asks for its 500, not for 520, layout_shrink basedWide)
            let first_w = if given_on(E::X) { first_w.map(|v| lmin(v, inner_available)) } else { first_w };
            let first_h = if given_on(E::Y) { first_h.map(|v| lmin(v, inner_available_h)) } else { first_h };
            // (in the first measure of a flex item the gaps of a list below a scaled box in it count against the whole room, whatever the
            // list's own Size: three 10 px items with a 0.1 gap are 60 high in 150 px, layout_rooms4 flexBaseNone)
            let first_w = if gap_room == Some(E::X) && auto_x && inner_available < INF { Some(inner_available) } else { first_w };
            let first_h = if gap_room == Some(E::Y) && auto_y && inner_available_h < INF { Some(inner_available_h) } else { first_h };
            // (with a UIAspectRatioConstraint too: a (1, 1) frame in a 60 x 60 frame of ratio 0.5 automatic on X counts
            // 60 wide, fixtures/layout-autosize-aspect4.luau x_full_b20x100)
            if flow.is_none() {
                let size = self.udim2(id, self.l.ids.n.Size);
                // (with nothing to grow into, only the offset)
                if auto_x {
                    empty.cold_mut().size_w = Some(first_w.unwrap_or(lmax(size[1], 0.0)) * scale);
                }
                if auto_y {
                    empty.cold_mut().size_h = Some(first_h.unwrap_or(lmax(size[3], 0.0)) * scale);
                }
            } else if list {
                empty.set_cold(first_w.map(|v| v * scale), |cold| &mut cold.gap_w);
                empty.set_cold(first_h.map(|v| v * scale), |cold| &mut cold.gap_h);
            }
            if auto_x {
                (empty.cold_mut().sizing_w, empty.cold_mut().local_sizing_w) = (Some(0.0), Some(0.0));
            }
            if auto_y {
                (empty.cold_mut().sizing_h, empty.cold_mut().local_sizing_h) = (Some(0.0), Some(0.0));
            }
            if flow_items {
                if auto_x && inner_available < INF {
                    empty.cold_mut().item_w = Some(inner_available * scale);
                }
                if auto_y && inner_available_h < INF {
                    empty.cold_mut().item_h = Some(inner_available_h * scale);
                }
            }
            // Measured (layout-probe-autoaspect3, -autoaspect4, an options prompt): with a
            // UIAspectRatioConstraint the stable size is measured from the content on the other axis.
            let has_aspect = self.first_child_of(id, self.l.ids.c.UIAspectRatioConstraint).is_some() && self.has_gui_children(id);
            // Measured (fixtures/layout-autosize-aspect7.luau, -aspect8, -aspect9; a 0.747 client): a holder with a
            // UIListLayout or UIGridLayout of its own takes the FitWithinMaxSize rule below too, its content being the
            // layout's content measured in the base Size: a 240 x 60 frame of ratio 3 with two 100 x 30 items 5 px apart
            // is 180 x 65 (not 195 x 65), with eight 50 x 40 cells (four to a row at 240) 215 x 85.
            let flow_aspect = has_aspect && (flow_class == Some(c_list) || flow_class == Some(c_grid)) && !self.aspect_scales_with_parent(id);
            let aspect = (flow.is_none() && has_aspect) || flow_aspect;
            let (aspect_x, aspect_y) = (aspect && !auto_x, aspect && !auto_y);
            let (mut natural_x, mut natural_y): (f64, f64) = (0.0, 0.0);
            // (at the base Size itself, not less the padding: a (1, 0.5) frame in a 240 x 60 frame of ratio 3 with 20 + 20 px
            // of side padding counts 240 wide, so beside a 70 px box the frame is 3 x 70 = 210 wide; aspect9 y_l20r20_*)
            if aspect_x && !flow_aspect {
                empty.cold_mut().size_w = Some(if given_on(E::X) { width } else { own_size.0 } * scale);
                empty.cold_mut().sizing_w = Some(0.0);
            }
            if aspect_y && !flow_aspect {
                empty.cold_mut().size_h = Some(if given_on(E::Y) { height } else { own_size.1 } * scale);
                empty.cold_mut().sizing_h = Some(0.0);
            }
            let first_content = empty.content;
            let (mut offset_x, mut offset_y) = if aspect && !flow_aspect {
                let mut collect = |pass: &mut Pass, child: InstanceId, child_record: &Record| {
                    if !pass.visible(child) {
                        return;
                    }
                    let child_size = pass.udim2(child, pass.l.ids.n.Size);
                    let nested = pass.has_gui_children(child);
                    if aspect_x && !(nested && child_size[0] != 0.0) {
                        natural_x = lmax(natural_x, (child_record.x + child_record.w - first_content.x) / scale);
                    }
                    if aspect_y && !(nested && child_size[2] != 0.0) {
                        natural_y = lmax(natural_y, (child_record.y + child_record.h - first_content.y) / scale);
                    }
                };
                self.layout_children_with_basis(id, &empty, true, Some(&mut collect), intrinsic)
            } else {
                self.layout_children_with_basis(id, &empty, true, None, intrinsic)
            };
            if text_extent > 0.0 {
                offset_x = lmax(offset_x, text_extent);
            }
            if flow_aspect {
                natural_x = offset_x;
                natural_y = offset_y;
            }
            if flow.is_none() {
                // Descendants below the children (plain containers): sized against the available size.
                let deep_w = if !auto_x { inner_width } else if inner_available < INF { lmax(inner_available, 0.0) } else { 0.0 };
                let deep_h = if !auto_y { inner_height } else if inner_available_h < INF { lmax(inner_available_h, 0.0) } else { 0.0 };
                let mut deep = probe(deep_w, deep_h, None, None);
                if auto_x || aspect_x {
                    deep.cold_mut().size_w = Some(deep.content.w);
                    deep.cold_mut().item_w = Some(deep.content.w);
                    deep.cold_mut().sizing_w = Some(0.0);
                }
                if auto_y || aspect_y {
                    deep.cold_mut().size_h = Some(deep.content.h);
                    deep.cold_mut().item_h = Some(deep.content.h);
                    deep.cold_mut().sizing_h = Some(0.0);
                }
                // (the leaf rule also on the axis a UIAspectRatioConstraint measures: a 0.8 item holding a (1, 0) frame
                // in a 240 px frame counts 0.8 x 0.8 x 240, fixtures/layout-autosize-aspect5.luau)
                let axes = (auto_x || aspect_x, auto_y || aspect_y);
                let outer = std::mem::take(&mut self.l.grids_below);
                let (deep_x, deep_y) = self.descendant_extent(id, &deep, axes.0, axes.1, axes, intrinsic.map(|(axis, _)| (axis, Below::Plain)));
                grids = std::mem::replace(&mut self.l.grids_below, outer);
                if aspect_x {
                    natural_x = lmax(natural_x, deep_x);
                }
                if aspect_y {
                    natural_y = lmax(natural_y, deep_y);
                }
                if auto_x {
                    offset_x = lmax(offset_x, deep_x);
                }
                if auto_y {
                    offset_y = lmax(offset_y, deep_y);
                }
                // Measured (Studio 0.751, layout_grid, layout_grid2): an automatic flex item first counts the grids it holds
                // in no room, where each has a cell to a line, and then in the size that gave: of 60 px cells 5 px
                // apart a full-width grid is 60 of 400 px, a (1, 70) one 125 (its box is 70 wide with one cell to a line,
                // then 140 with two), and beside a 140 px box the item stays 140. Across the list it takes the lines of
                // the second.
                if let (true, Some((axis, _))) = (grids, intrinsic) {
                    deep.cold_mut().boxed = Some(axis);
                    // (in the size its list gave it an item counts them in that size at once: layout_after shrinksEight)
                    for below in [Below::EmptyGrids, Below::Grids].into_iter().skip(given.is_some() as usize) {
                        let empty = below == Below::EmptyGrids;
                        let (asked_x, asked_y) = self.apply_size_constraint(id, lmax(content_width, offset_x), lmax(content_height, offset_y));
                        let room = if axis == E::X { lmax(inner_width, asked_x) } else { lmax(inner_height, asked_y) };
                        let main = if empty { 0.0 } else { room * scale };
                        if axis == E::X {
                            deep.content.w = main;
                            (deep.cold_mut().size_w, deep.cold_mut().item_w) = (Some(main), Some(main));
                        } else {
                            deep.content.h = main;
                            (deep.cold_mut().size_h, deep.cold_mut().item_h) = (Some(main), Some(main));
                        }
                        let (grid_x, grid_y) = self.descendant_extent(id, &deep, axes.0, axes.1, axes, Some((axis, below)));
                        if auto_x && (axis == E::X || !empty) {
                            offset_x = lmax(offset_x, grid_x);
                        }
                        if auto_y && (axis == E::Y || !empty) {
                            offset_y = lmax(offset_y, grid_y);
                        }
                    }
                }
            }
            // Measured (fixtures/layout-autosize-constraint.luau, Studio 0.747): on an automatic axis the
            // UISizeConstraint bounds the content inside the padding offsets, so MinSize 22 with 6 + 6 px of
            // padding makes a label holding 8 px of text 34 wide, not 22. The object is then constrained as any
            // object is (MaxSize caps it), its children still lay out in the content box its content asked for,
            // and an automatic parent measures it at that asked size (`held`).
            let (asked_x, asked_y) = self.apply_size_constraint(id, lmax(content_width, offset_x), lmax(content_height, offset_y));
            let asked_w = asked_x + pad_left + pad_right;
            let asked_h = asked_y + pad_top + pad_bottom;
            let (grow_w, grow_h) = if aspect_holder { (fit_w, fit_h) } else { (width, height) };
            let mut stable_w = if auto_x { lmax(grow_w, asked_w) } else { width };
            let mut stable_h = if auto_y { lmax(grow_h, asked_h) } else { height };
            let ratio = self.aspect_ratio(id).unwrap_or(1.0);
            let fit_within = aspect && !self.aspect_scales_with_parent(id);
            // (ScaleWithParentSize keeps its dominant axis: on the other axis the stable size is what the content
            // holds, at least the fitted base and at most the base, as below)
            if aspect_x && !fit_within {
                stable_w = lmin(width, lmax(fit_w, lmax(content_width, natural_x) + ratio * (pad_top + pad_bottom)));
            }
            if aspect_y && !fit_within {
                stable_h = lmin(height, lmax(fit_h, lmax(content_height, natural_y) + (pad_left + pad_right) / ratio));
            }
            let (asked_box_w, asked_box_h) = (stable_w, stable_h);
            (stable_w, stable_h) = self.apply_size_constraint(id, stable_w, stable_h);
            if !auto_x && !aspect_x {
                stable_w = width;
            }
            if !auto_y && !aspect_y {
                stable_h = height;
            }
            // (the box the children lay out in: what MaxSize cut stays on automatic axes)
            let mut box_w = if auto_x { asked_box_w } else { stable_w };
            let mut box_h = if auto_y { asked_box_h } else { stable_h };

            // Measured (Studio 0.751, recordings automation/client/rui_layout_odd4, Fit, and rui_layout_odd5, Kept; 723 of 723 boxes, and the
            // fixtures layout-autosize-aspect*.luau): a UIAspectRatioConstraint (FitWithinMaxSize, either DominantAxis) on an automatic object
            // that holds something fits three times. What the object holds, measured with its scales against the object's own Size, is
            // fitted to the ratio; to that the padding offsets of the automatic axes are added; the larger of this and the object's own
            // Size, on each axis, is fitted again. (A MaxSize that this box passes cuts it, and the ratio applies once more.) Its children
            // lay out in that box: a 200 x 60 frame of ratio 1 holding a (0.5, 0) + (0, 100) box is measured 100 x 100 and gives it 50 x 100.
            // On an axis that isn't automatic the object is no larger than its own Size, and there the ratio's box within both is its size,
            // which its children then push further on the automatic axis: that frame is 60 x 60 when automatic on X alone, and 100 x 100 when
            // automatic on Y or on both.
            // Along an automatic axis a scaled child has what the padding leaves of the box, at least what the contents were fitted to: a
            // (1, 1) frame beside a 60 x 80 box in a 200 x 60 one of ratio 2 with 10 + 10 px of padding all around.
            let (constrained_w, constrained_h) = if fit_within {
                let held_x = if auto_x { lmax(content_width, offset_x) } else { lmax(content_width, natural_x) };
                let held_y = if auto_y { lmax(content_height, offset_y) } else { lmax(content_height, natural_y) };
                let (kept_w, kept_h) = self.apply_aspect_ratio(id, held_x, held_y, parent_w, parent_h);
                let (pad_x, pad_y) = (pad_left + pad_right, pad_top + pad_bottom);
                {
                    // (a MaxSize cuts what it holds inside the padding there: 40 x 40 at ratio 2 in 30 x 30 px with 6 + 6 and 5 + 4 px counts
                    // 42 x 24, rui_layout_odd7, Cut ratioCap*)
                    let (w, h) = self.apply_size_constraint(id, kept_w, kept_h);
                    let (w, h) = if w != kept_w || h != kept_h { self.apply_aspect_ratio(id, w, h, parent_w, parent_h) } else { (w, h) };
                    kept = Some((w + pad_x, h + pad_y));
                }
                let (grown_w, grown_h) = (lmax(width, if auto_x { kept_w + pad_x } else { kept_w }), lmax(height, if auto_y { kept_h + pad_y } else { kept_h }));
                let (whole_w, whole_h) = self.apply_aspect_ratio(id, grown_w, grown_h, parent_w, parent_h);
                let (capped_w, capped_h) = self.apply_size_constraint(id, whole_w, whole_h);
                let (whole_w, whole_h) = if capped_w != whole_w || capped_h != whole_h {
                    self.apply_aspect_ratio(id, capped_w, capped_h, parent_w, parent_h)
                } else {
                    (whole_w, whole_h)
                };
                let (fitted_w, fitted_h) = match (auto_x, auto_y) {
                    (true, true) => (whole_w, whole_h),
                    (true, false) => self.apply_aspect_ratio(id, whole_w, lmin(height, whole_h), parent_w, parent_h),
                    _ => self.apply_aspect_ratio(id, lmin(width, whole_w), whole_h, parent_w, parent_h),
                };
                box_w = if auto_x { whole_w } else { fitted_w };
                box_h = if auto_y { whole_h } else { fitted_h };
                if flow.is_none() {
                    let basis_w = lmax(box_w - pad_x, lmin(kept_w, box_w));
                    let basis_h = lmax(box_h - pad_y, lmin(kept_h, box_h));
                    // Measured (fixtures/layout-autosize-aspect11.luau, Studio 0.747): a box shorter than its top and bottom padding starts its
                    // children where a plain frame's start, at its height less the bottom padding, and, automatic on both axes, gives a
                    // scaled one twice what it lacks besides: 60 x 30 with 20 + 20 px gives 30 + 2 x 10 = 50. So across: one of no width with
                    // 6 + 6 px starts them 6 px to its left (recording automation/client/rui_layout_odd7/2026-12-28-114907-caf73b, Cut ratioPadX).
                    if auto_y && pad_y > fitted_h {
                        start_y = Some(fitted_h - pad_bottom);
                    }
                    if auto_x && pad_x > fitted_w {
                        start_x = Some(fitted_w - pad_right);
                    }
                    let lack = if auto_x && auto_y { 2.0 * lmax(pad_y - box_h, 0.0) } else { 0.0 };
                    basis = Some((auto_x.then_some(basis_w), auto_y.then_some(basis_h + lack)));
                }
                (fitted_w, fitted_h)
            } else {
                self.apply_aspect_ratio(id, stable_w, stable_h, parent_w, parent_h)
            };
            if constrained_w != stable_w || constrained_h != stable_h {
                // Measured (fixtures/layout-autosize-aspect2.luau text_*): on the axis that is not automatic, content
                // measures against the base Size: a wrapped (1, -20) label in a 240 x 60 frame of ratio 3 keeps the
                // two lines it has at 220 px while the frame is 180 wide.
                child_measure_w = Some(lmax(if aspect_x { width } else { stable_w } - pad_left - pad_right, 0.0));
                child_measure_h = Some(lmax(if aspect_y { height } else { stable_h } - pad_top - pad_bottom, 0.0));
                if !fit_within {
                    (box_w, box_h) = (constrained_w, constrained_h);
                }
            }
            stable_w = constrained_w;
            stable_h = constrained_h;

            // (in its box less the whole padding too: 125 px less a 0.2 PaddingLeft hold one 60 px cell to a line, layout_folders padGridBoth)
            let (second_w, second_h) = if aspect_holder {
                (box_w - pad_left - pad_right, box_h - pad_top - pad_bottom)
            } else {
                let (capped_w, capped_h) = self.apply_size_constraint(id, box_w, box_h);
                let (left, right, top, bottom) = self.padding(id, capped_w, capped_h);
                (box_w - left - right, box_h - top - bottom)
            };
            let mut second = probe(lmax(second_w, 0.0), lmax(second_h, 0.0), child_measure_w, child_measure_h);
            second.w = box_w * scale;
            second.h = box_h * scale;
            if let Some((basis_w, basis_h)) = basis {
                second.set_cold(basis_w.map(|v| v * scale), |cold| &mut cold.size_w);
                second.set_cold(basis_h.map(|v| v * scale), |cold| &mut cold.size_h);
            }
            // Measured (fixtures/layout-autosize-aspect11.luau; a 0.747 client): the children of an automatic XY holder
            // whose ratio box is shorter than its top and bottom padding start where a plain frame's would, at the box
            // less the bottom padding (layout-probe-negcontent: [H - bottom, top]): 60 x 30 with 30 + 10 px starts them
            // 20 down, with 10 + 30 px at the top
            if let Some(start) = start_y {
                second.content.y = start * scale;
            }
            if let Some(start) = start_x {
                second.content.x = start * scale;
            }
            // Measured (fixtures/layout-autolist-scalepad.luau): the second pass resolves a scale list Padding against
            // the box less the whole padding, its scale resolved against the constrained box (a 0.1 scale top pad
            // and a 0.1 gap make 50 px of items 54.5 tall; with MaxSize 40 and 0.1 + 4 and 6 px of padding the gaps
            // measure against 50 - 8 - 6 = 36), and where the items end up extends the frame past its stable size.
            if list {
                let (capped_w, capped_h) = self.apply_size_constraint(id, box_w, box_h);
                let (left, right, top, bottom) = self.padding(id, capped_w, capped_h);
                second.set_cold(if auto_x { Some(lmax(box_w - left - right, 0.0) * scale) } else { None }, |cold| &mut cold.gap_w);
                second.set_cold(if auto_y { Some(lmax(box_h - top - bottom, 0.0) * scale) } else { None }, |cold| &mut cold.gap_h);
            }
            // The second pass through a plain automatic flex item gives nested lists its
            // stable box as their scale basis (Studio 0.751, auto_nested).
            let second_basis = if flow.is_none() {
                intrinsic.map(|(axis, _)| (axis, if axis == E::X { second.content.w } else { second.content.h }))
            } else {
                intrinsic
            };
            // Measured (Studio 0.751, pin_flex, pin_more, pin_place): a plain automatic flex item is measured twice on the
            // list's main axis: in the room it has, without the containers that list their children, then with them in
            // the box that gave. Positions count at 0 and where its children end up extends it no further. In 400 px a
            // (1, 0) box around a full-width label measures 400, a (1, 20) one 440 and then 480, one that lists a
            // full-width label and a 16 px icon 16, and 166 in a 150 px item.
            let flexed = if flow.is_none() { intrinsic.map(|(axis, _)| axis) } else { None };
            let (mut extent_x, mut extent_y);
            // (the size its children then size against: 480 there, so that the box is 500)
            let mut held_box = None;
            let (mut across_w, mut across_h) = (None, None);
            if let Some(axis) = flexed {
                let content = second.content;
                let cold = second.cold_mut();
                let room = if axis == E::X {
                    cold.size_w.get_or_insert(content.w);
                    (cold.sizing_w, cold.local_sizing_w) = (Some(0.0), Some(0.0));
                    inner_available
                } else {
                    cold.size_h.get_or_insert(content.h);
                    (cold.sizing_h, cold.local_sizing_h) = (Some(0.0), Some(0.0));
                    inner_available_h
                };
                first = Some(if axis == E::X { box_w } else { box_h });
                let mut edge: f64 = 0.0;
                let mut collect = |pass: &mut Pass, child: InstanceId, child_record: &Record| {
                    if !pass.visible(child) {
                        return;
                    }
                    let (_, child_auto_x, child_auto_y) = pass.automatic_axes(child);
                    // (an automatic grid counts in the first measure alone: a (1, 70) one is 70 there and 140 in the end)
                    if !(if axis == E::X { child_auto_x } else { child_auto_y }) || pass.is_grid(child) {
                        return;
                    }
                    let far = (if axis == E::X { child_record.x + child_record.w - content.x } else { child_record.y + child_record.h - content.y }) / scale;
                    // (a plain one's scaled Size fills no more than the room: 400, not 430, 30 px in)
                    let size = pass.udim2(child, pass.l.ids.n.Size);
                    let fills = size[if axis == E::X { 0 } else { 2 }] != 0.0 && pass.layout_object(child).is_none();
                    edge = lmax(edge, if fills { lmin(far, room) } else { far });
                };
                second.cold_mut().boxed = Some(axis);
                (extent_x, extent_y) = self.layout_children_with_basis(id, &second, true, Some(&mut collect), second_basis);
                let mut deep = probe(content.w / scale, content.h / scale, None, None);
                let cold = deep.cold_mut();
                cold.boxed = Some(axis);
                if axis == E::X {
                    (cold.size_w, cold.item_w, cold.sizing_w) = (Some(content.w), Some(content.w), Some(0.0));
                } else {
                    (cold.size_h, cold.item_h, cold.sizing_h) = (Some(content.h), Some(content.h), Some(0.0));
                }
                if axis == E::X && auto_y {
                    (cold.size_h, cold.item_h, cold.sizing_h) = (Some(content.h), Some(content.h), Some(0.0));
                } else if axis != E::X && auto_x {
                    (cold.size_w, cold.item_w, cold.sizing_w) = (Some(content.w), Some(content.w), Some(0.0));
                }
                let (on_x, on_y) = (axis == E::X, axis != E::X);
                let (deep_x, deep_y) = self.descendant_extent(id, &deep, auto_x, auto_y, (auto_x, auto_y), Some((axis, Below::Lists)));
                // (across the list it counts what they hold in that box: a label halfway in a (1, 1) box is 126 px high in the 46 px
                // left of 92, layout_rooms_scaled flexTextPlace)
                if on_x && auto_y {
                    let held = lmax(box_h, deep_y + pad_top + pad_bottom);
                    extent_y = lmax(extent_y, held);
                    across_h = Some(held);
                } else if on_y && auto_x {
                    let held = lmax(box_w, deep_x + pad_left + pad_right);
                    extent_x = lmax(extent_x, held);
                    across_w = Some(held);
                }
                if on_x {
                    let held = lmax(box_w, deep_x + pad_left + pad_right);
                    extent_x = lmax(edge, held);
                    held_box = Some((axis, held));
                } else {
                    let held = lmax(box_h, deep_y + pad_top + pad_bottom);
                    extent_y = lmax(edge, held);
                    held_box = Some((axis, held));
                }
            } else {
                (extent_x, extent_y) = self.layout_children_with_basis(id, &second, true, None, second_basis);
            }
            // Measured (layout-probe-autocenter; fixtures/layout-autosize-constraint.luau): where children end
            // up extends the frame without its padding, past a MaxSize too (a 40 px child of a frame capped at
            // 30 makes it 40).
            if intrinsic.is_none() && !aspect_holder {
                stable = (stable_w, stable_h);
                // Measured (Studio 0.751, layout_rooms4 base*, layout_rooms3 gapHalf): below a scaled box the scale part of an
                // automatic object's Size counts as nothing for the automatic frame around it: a (1, 0.8) list of 54 px in a box of
                // 150 is 54, not 120, and a (0.8, 20) one around 10 px is 20.
                let size = self.udim2(id, self.l.ids.n.Size);
                let (least_w, least_h) = self.apply_size_constraint(id, lmax(lmax(size[1], 0.0), asked_w), lmax(lmax(size[3], 0.0), asked_h));
                // (one that holds nothing counts whole: a (1, 1) one in a 120 x 80 box with 5 + 9 px of padding makes the frame around the box
                // 134 wide, recording automation/client/rui_layout_around/2026-12-28-102425-ee292d, pad*)
                let holds = self.has_gui_children(id);
                counted = (if auto_x && holds { least_w } else { stable_w }, if auto_y && holds { least_h } else { stable_h });
            }
            width = if auto_x { lmax(stable_w, extent_x) } else { stable_w };
            height = if auto_y { lmax(stable_h, extent_y) } else { stable_h };
            // An automatic container's children lay out in the room it was measured in, not in the box that gave: at every
            // depth a list's scaled Padding counts against the same space (Studio 0.751, layout_gap: a 0.18 gap in an
            // automatic holder four frames down is 240.59 px as in the first; auto_room: a frame its content pushed past
            // its room gives a nested list no more room for it).
            if (flow.is_none() || list) && !aspect_holder && intrinsic.is_none() {
                let x = ((auto_x || room_x.is_some()) && inner_available < INF).then_some(inner_available);
                let y = ((auto_y || room_y.is_some()) && inner_available_h < INF).then_some(inner_available_h);
                if x.is_some() || y.is_some() {
                    grow = Some((x, y));
                }
            }
            // (a flex item that lists plain rows gives them its final size: Studio 0.751, layout_after, a (1, 20) row in
            // one that lists along its own list's axis is 460 in 440, as in one that lists across it)
            if list && let Some((axis, _)) = intrinsic {
                held_box = Some((axis, if axis == E::X { width } else { height }));
            }
            base_w = if let Some((E::X, held)) = held_box { held } else { across_w.unwrap_or(box_w) };
            base_h = if let Some((E::Y, held)) = held_box { held } else { across_h.unwrap_or(box_h) };
            let limited = self.has_size_constraint(id);
            held_w = match kept {
                Some((kept_w, _)) => auto_x.then_some(kept_w),
                None => (auto_x && (limited || asked_w > width)).then_some(asked_w),
            };
            held_h = match kept {
                Some((_, kept_h)) => auto_y.then_some(kept_h),
                None => (auto_y && (limited || asked_h > height)).then_some(asked_h),
            };
        }

        Sized { w: width, h: height, text_box, base_w, base_h, measure_w: child_measure_w, measure_h: child_measure_h, held_w, held_h, bounds: measured_bounds, grow, basis, start_y, start_x, kept, first, grids, stable, counted }
    }

    /// ComputeSize, memoized for AutomaticSize objects: a result stays valid while the object's
    /// subtree stamp and the inputs are the same.
    fn memoized_size(&mut self, id: InstanceId, args: SizeArgs) -> Sized {
        let stamp = self.l.stamps.get(id).copied().unwrap_or(0);
        let generation = self.l.generation;
        let valid = self.l.size_memo.get(id).is_some_and(|memo| memo.stamp == stamp && memo.generation == generation);
        if valid {
            let memo = self.l.size_memo.get(id).unwrap();
            if let Some(entry) = memo.entries.iter().find(|entry| entry.args == args) {
                let (result, carry) = (entry.result, entry.carry.clone());
                self.l.stats.memo += 1;
                cache_counts::hit(Cache::Sizes);
                self.l.text_carries.set(id, carry);
                return result;
            }
        } else {
            self.l.size_memo.set(id, Memo { stamp, generation, entries: Vec::new() });
        }
        self.l.stats.computed += 1;
        cache_counts::miss(Cache::Sizes);
        let result = self.compute_size(id, args);
        let carry = self.l.text_carries.get(id).cloned().flatten();
        if let Some(memo) = self.l.size_memo.get_mut(id) {
            if memo.entries.len() >= MEMO_LIMIT {
                memo.entries.remove(0);
                cache_counts::evicted(Cache::Sizes, 1);
            }
            memo.entries.push(MemoEntry { args, result, carry });
        }
        result
    }

    fn resolve_size(&mut self, id: InstanceId, args: SizeArgs) -> Sized {
        let automatic = self.code(id, self.l.ids.n.AutomaticSize);
        if automatic == E::EMPTY || automatic == E::NONE {
            return self.compute_size_non_auto(id, args.parent_w, args.parent_h);
        }
        self.resolve_size_auto(id, automatic, args)
    }

    fn resolve_size_auto(&mut self, id: InstanceId, automatic: u8, args: SizeArgs) -> Sized {
        let mut result = self.memoized_size(id, args);
        if let Some(capture) = self.l.carry_capture {
            let (bounds_x, bounds_y) = result.bounds.unwrap_or((f64::NAN, f64::NAN));
            self.l.carry_maps[capture].insert(id, [result.w, result.h, result.base_w, result.base_h, bounds_x, bounds_y]);
        } else if let Some(apply) = self.l.carry_apply && let Some(kept) = self.l.carry_maps[apply].get(&id).copied() {
            if automatic == E::X || automatic == E::XY {
                result.w = kept[0];
                result.base_w = kept[2];
                result.held_w = None;
            }
            if automatic == E::Y || automatic == E::XY {
                result.h = kept[1];
                result.base_h = kept[3];
                result.held_h = None;
            }
        }
        result
    }

    // Placement

    /// Places a child: absolute rect from its unscaled size and the parent content rect. `offset`
    /// (children placed by a layout) is in unscaled local units from the content origin.
    /// `offset`: a layout's placement from the parent's content origin in its local units, instead of Position;
    /// `anchor`: the point of the child it places ((0.5, 0.5): its centre, as a UIGridLayout places its items; a root's kept one).
    #[allow(clippy::too_many_arguments)]
    fn place_child(&mut self, id: InstanceId, parent: &Record, unscaled_w: f64, unscaled_h: f64, offset: Option<(f64, f64)>, anchor: (f64, f64), base: Option<(f64, f64)>) -> Record {
        let own_scale = self.own_scale(id);
        let (_, auto_x, auto_y) = self.automatic_axes(id);
        let visible = self.visible(id);
        self.place_child_resolved(id, parent, unscaled_w, unscaled_h, offset, anchor, base, own_scale, auto_x || auto_y, visible)
    }

    #[allow(clippy::too_many_arguments)]
    fn place_child_resolved(
        &mut self,
        id: InstanceId,
        parent: &Record,
        unscaled_w: f64,
        unscaled_h: f64,
        offset: Option<(f64, f64)>,
        anchor: (f64, f64),
        base: Option<(f64, f64)>,
        own_scale: f64,
        is_automatic: bool,
        visible: bool,
    ) -> Record {
        let n = self.l.ids.n;
        let scale = f32r(parent.scale * own_scale);
        let (width, height) = (f32r(unscaled_w * scale), f32r(unscaled_h * scale));
        // Measured (fixtures/layout-autosize-constraint.luau, layout-autolist-scalepad.luau): an automatic object
        // its children pushed past its box resolves its padding's scale against that box, constrained: 0.1 of a
        // frame capped at 30 is 3 px while it reads 40 wide; a 0.1 top padding of a list frame whose 50 px of
        // items and 4.5 px gap make it 54.5 tall is 5.
        let (pad_basis_w, pad_basis_h) = if is_automatic {
            let (box_w, box_h) = base.unwrap_or((unscaled_w, unscaled_h));
            self.apply_size_constraint(id, box_w, box_h)
        } else {
            (unscaled_w, unscaled_h)
        };
        // (a scaled padding is a share of how long the side is, also below 0: 0.1 of -1.9 px is 0.19, Studio 0.751, recording
        // automation/client/rui_layout_fuzz1/2026-12-28-112455-bd902e)
        let (pad_left, pad_right, pad_top, pad_bottom) = self.padding(id, pad_basis_w.abs(), pad_basis_h.abs());

        // Measured (layout-probe-negcontent): padding wider than the object leaves the content box
        // between the two padded edges, [W - right, left], |W - left - right| wide.
        // (of a size below 0 the box that reaches back is padded: one of -30 with 4 + 6 px of padding holds 20 from -26, Studio 0.751,
        // recording automation/client/rui_layout_odd2/2026-12-28-104245-9c7683)
        let raw_w = f32r(f32r(unscaled_w.abs() - pad_left) - pad_right);
        let raw_h = f32r(f32r(unscaled_h.abs() - pad_top) - pad_bottom);
        let (content_w, content_h) = (raw_w.abs(), raw_h.abs());
        let from = |size: f64, start: f64| if size < 0.0 { f32r(size + start) } else { start };
        let start_x = from(unscaled_w, if raw_w < 0.0 { f32r(unscaled_w.abs() - pad_right) } else { pad_left });
        let start_y = from(unscaled_h, if raw_h < 0.0 { f32r(unscaled_h.abs() - pad_bottom) } else { pad_top });

        let place = match offset {
            Some((offset_x, offset_y)) => [
                f32r(offset_x * parent.scale),
                if anchor.0 != 0.0 { f32r(f32r(anchor.0 * unscaled_w) * scale) } else { 0.0 },
                f32r(offset_y * parent.scale),
                if anchor.1 != 0.0 { f32r(f32r(anchor.1 * unscaled_h) * scale) } else { 0.0 },
                f32r(start_x * scale),
                f32r(start_y * scale),
            ],
            None => {
                let position = self.udim2(id, n.Position);
                let anchor = self.vec2(id, n.AnchorPoint).unwrap_or((0.0, 0.0));
                let (sizing_w, sizing_h) = local_content(parent);
                let local_x = f32r(f32r(position[0] * sizing_w) + position[1]);
                let local_y = f32r(f32r(position[2] * sizing_h) + position[3]);
                // Measured: AnchorPoint components are clamped to [0, 1].
                [
                    f32r(local_x * parent.scale),
                    f32r(f32r(clamp(anchor.0, 0.0, 1.0) * unscaled_w) * scale),
                    f32r(local_y * parent.scale),
                    f32r(f32r(clamp(anchor.1, 0.0, 1.0) * unscaled_h) * scale),
                    f32r(start_x * scale),
                    f32r(start_y * scale),
                ]
            }
        };

        // Measured: children of an AutomaticSize object size and position against its base size.
        let (mut sizing_w, mut sizing_h, mut local_sizing_w, mut local_sizing_h) = (None, None, None, None);
        let (base_w, base_h) = base.unwrap_or((unscaled_w, unscaled_h));
        if base.is_some() && (base_w != unscaled_w || base_h != unscaled_h) {
            let lw = f32r(f32r(base_w - pad_left) - pad_right).abs();
            let lh = f32r(f32r(base_h - pad_top) - pad_bottom).abs();
            local_sizing_w = Some(lw);
            local_sizing_h = Some(lh);
            sizing_w = Some(f32r(lw * scale));
            sizing_h = Some(f32r(lh * scale));
        }

        // Measured: children placed by a UIListLayout/UIGridLayout ignore their own Rotation.
        let own_rotation = if offset.is_some() { 0.0 } else { self.num(id, n.Rotation).unwrap_or(0.0) };

        let mut record = Record {
            w: width,
            h: height,
            scale,
            content: Rect { x: 0.0, y: 0.0, w: f32r(content_w * scale), h: f32r(content_h * scale) },
            visible: false,
            generation: self.l.generation,
            own_rotation: Opt::some(own_rotation),
            parent_width: Opt::some(parent.sizing_w.unwrap_or(parent.content.w)),
            parent_height: Opt::some(parent.sizing_h.unwrap_or(parent.content.h)),
            local_w: Opt::some(content_w),
            local_h: Opt::some(content_h),
            local_outer_w: Opt::some(if local_sizing_w.is_some() { base_w } else { unscaled_w }),
            local_outer_h: Opt::some(if local_sizing_h.is_some() { base_h } else { unscaled_h }),
            // (the space children can grow into does not flip: a content box narrower than its padding
            // offers none, layout-probe-autoedge)
            local_space_w: Opt::some(lmax(raw_w, 0.0)),
            local_space_h: Opt::some(lmax(raw_h, 0.0)),
            ..Record::default()
        };
        record.set_place(Some(place));
        // (only an automatic object whose children pushed it past its base size has these)
        if local_sizing_w.is_some() {
            let cold = record.cold_mut();
            cold.sizing_w = sizing_w;
            cold.sizing_h = sizing_h;
            cold.local_sizing_w = local_sizing_w;
            cold.local_sizing_h = local_sizing_h;
        }
        locate(&mut record, parent.content.x, parent.content.y, ParentPlace::of(parent), visible);
        record
    }

    // Layouts

    /// SortItems: SortOrder Name / LayoutOrder (ties keep the original order).
    fn sort_items(&self, layout: Part, items: &mut Vec<InstanceId>) {
        let mut positions: Vec<usize> = (0..items.len()).collect();
        self.sort_positions(layout, items, &mut positions);
        let sorted: Vec<InstanceId> = positions.iter().map(|&position| items[position]).collect();
        *items = sorted;
    }

    /// Sorts `positions` (indices into `items`, ascending on entry) like SortItems sorts the items
    /// they point at (ties keep the ascending position order, so the order is total and an unstable,
    /// allocation-free sort gives the same result).
    fn sort_positions(&self, layout: Part, items: &[InstanceId], positions: &mut [usize]) {
        if positions.len() <= 1 {
            return;
        }
        let layout_ref = styled::resolve(self.state, layout);
        let order = self.code(layout_ref, self.l.ids.n.SortOrder);
        if order == E::NAME {
            positions.sort_unstable_by(|a, b| {
                let name_a = self.state.dom.at(items[*a]).name.as_bytes();
                let name_b = self.state.dom.at(items[*b]).name.as_bytes();
                name_a.cmp(name_b).then(a.cmp(b))
            });
        } else if order == E::LAYOUT_ORDER {
            let n = self.l.ids.n.LayoutOrder;
            let mut prev = f64::NEG_INFINITY;
            let mut sorted = true;
            for &pos in positions.iter() {
                let cur = self.num(items[pos], n).unwrap_or(0.0);
                if prev > cur || cur.is_nan() {
                    sorted = false;
                    break;
                }
                prev = cur;
            }
            if sorted {
                return;
            }
            let orders: Vec<f64> = items.iter().map(|&item| self.num(item, n).unwrap_or(0.0)).collect();
            positions.sort_unstable_by(|a, b| {
                let order_a = orders[*a];
                let order_b = orders[*b];
                if order_a != order_b {
                    if order_a < order_b {
                        return std::cmp::Ordering::Less;
                    }
                    if order_b < order_a {
                        return std::cmp::Ordering::Greater;
                    }
                }
                a.cmp(b)
            });
        }
    }

    fn list_uses_flex(&self, layout: Part) -> bool {
        let n = self.l.ids.n;
        let list = styled::resolve(self.state, layout);
        self.is_true(list, n.Wraps)
            || self.code(list, n.HorizontalFlex) != E::NONE
            || self.code(list, n.VerticalFlex) != E::NONE
            || self.code(list, n.ItemLineAlignment) != E::AUTOMATIC
    }

    /// Whether a UIListLayout distributes its space, by its own properties or by a UIFlexItem in `holder`'s items, whatever its
    /// FlexMode and though the item is hidden (Studio 0.751, recording automation/client/rui_layout_flexed/2026-12-28-100120-634e5a).
    fn list_has_flex(&self, holder: InstanceId, list: Part) -> bool {
        self.list_uses_flex(list)
            || self.state.dom.at(holder).children.iter().any(|&item| self.first_part_of(item, self.l.ids.c.UIFlexItem).is_some() && self.is_a(item, self.l.ids.c.GuiObject))
    }

    fn fills_across(&self, id: InstanceId, x: bool) -> bool {
        let Some(list) = self.layout_object(id).filter(|l| l.class(self.state) == self.l.ids.c.UIListLayout) else { return false };
        let list = styled::resolve(self.state, list);
        let n = self.l.ids.n;
        (self.code(list, n.FillDirection) == E::HORIZONTAL) != x
            && self.code(list, if x { n.HorizontalFlex } else { n.VerticalFlex }) == E::FILL
    }

    /// Only automatic descendants can pass a change of room back to a growing item.
    fn measures_cross_fill(&self, id: InstanceId, x: bool) -> bool {
        self.fills_across(id, x) || self.state.dom.at(id).children.iter().any(|&child| {
            let (_, auto_x, auto_y) = self.automatic_axes(child);
            (if x { auto_x } else { auto_y }) && self.visible(child) && self.measures_cross_fill(child, x)
        })
    }

    /// The least and most a UISizeConstraint lets an item of a list be along it, and across it.
    fn flex_bounds(&self, item: InstanceId, horizontal: bool) -> ((f64, f64), (f64, f64)) {
        let mut bounds = ((0.0, INF), (0.0, INF));
        self.size_constraints(item, |min, max| {
            let (x, y) = ((min.0, max.0), (min.1, max.1));
            bounds = if horizontal { (x, y) } else { (y, x) };
        });
        bounds
    }

    /// How far along a list the largest box of an item's ratio goes in the list's content box, and whether the item follows the
    /// container along the list (ScaleWithParentSize with that DominantAxis).
    fn flex_whole(&self, item: InstanceId, horizontal: bool, ratio: f64, content: (f64, f64)) -> (f64, bool) {
        let whole = if horizontal { lmin(content.0, f32r(content.1 * ratio)) } else { lmin(content.1, f32r(content.0 / ratio)) };
        let along = self.aspect_scales_with_parent(item)
            && self.first_part_of(item, self.l.ids.c.UIAspectRatioConstraint)
                .is_some_and(|constraint| (self.code(constraint, self.l.ids.n.DominantAxis) == E::HEIGHT) != horizontal);
        (whole, along)
    }

    /// The least and most an item of a flexible list can be along it where it has `cross` px across it: what its UISizeConstraint
    /// says and its UIAspectRatioConstraint makes of `cross`.
    fn flex_limits(&self, item: InstanceId, horizontal: bool, cross: f64, content: (f64, f64)) -> (f64, f64) {
        let ((least, most), _) = self.flex_bounds(item, horizontal);
        let Some(ratio) = self.aspect_ratio(item) else { return (least, most) };
        let shaped = f32r(if horizontal { cross * ratio } else { cross / ratio });
        let (whole, along) = self.flex_whole(item, horizontal, ratio, content);
        if along {
            (least, lmax(least, lmin(most, whole)))
        } else if self.aspect_scales_with_parent(item) {
            let size = lmax(least, lmin(most, lmin(shaped, whole)));
            (size, size)
        } else {
            (least, lmax(least, lmin(most, shaped)))
        }
    }

    /// How large an item with a UIAspectRatioConstraint is across a flexible list that made it `main` px along it.
    fn flex_across(&self, item: InstanceId, horizontal: bool, main: f64) -> f64 {
        let ratio = self.aspect_ratio(item).unwrap_or(1.0);
        lmin(f32r(if horizontal { main / ratio } else { main * ratio }), self.flex_bounds(item, horizontal).1.1)
    }

    /// How long a line of a flexible list is where it is as thick as the thickest of its items, and how thick that is: the items with a
    /// ratio (`shapes`) take the shape it makes of that thickness, in a list with `content` px of room.
    #[allow(clippy::too_many_arguments)]
    fn shaped_line(&self, items: &[InstanceId], sizes: &[[f64; 2]], shapes: &[Option<f64>], stretches: &dyn Fn(InstanceId) -> bool, horizontal: bool, content: (f64, f64)) -> (f64, f64) {
        let (main, cross) = if horizontal { (0, 1) } else { (1, 0) };
        let thick = sizes.iter().fold(0.0, |most, size| lmax(most, size[cross]));
        let content = if horizontal { (content.0, lmin(content.1, thick)) } else { (lmin(content.0, thick), content.1) };
        let mut long = 0.0;
        for ((&item, size), shape) in items.iter().zip(sizes).zip(shapes) {
            long += match *shape {
                None => size[main],
                Some(own) => {
                    let stretched = stretches(item);
                    let (least, most) = self.flex_limits(item, horizontal, if stretched { thick } else { lmin(own, thick) }, content);
                    let whole = if horizontal { content.0 } else { content.1 };
                    clamp(if stretched { whole } else { size[main] }, least, most)
                }
            };
        }
        (long, thick)
    }

    /// The cross-axis contribution of a list item whose Size scales with its automatic parent.
    fn list_item_extent(&mut self, parent: InstanceId, record: &Record, child: InstanceId, entry: &Resolved, x: bool) -> f64 {
        // A non-automatic flex container contributes its offsets alone (nested-list-basis:
        // 0 for a full-width row, 20 with side padding, even with FlexMode.None on the item).
        if !entry.is_automatic && let Some(list) = self.layout_object(child)
            && list.class(self.state) == self.l.ids.c.UIListLayout
            && self.list_has_flex(child, list)
        {
            let (left, right, top, bottom) = self.padding_offsets(child);
            let size = self.udim2(child, self.l.ids.n.Size);
            return if x { lmax(size[1], left + right) } else { lmax(size[3], top + bottom) };
        }
        let mut probe = self.place_child_resolved(child, record, entry.w, entry.h, Some((0.0, 0.0)), (0.0, 0.0),
            Some((entry.base_w, entry.base_h)), entry.own_scale, entry.is_automatic, entry.visible);
        // (a near padding with a scale part starts the edges at its offset part, as in `extent_visit`: layout_folders padHeldListed*)
        if let Some(pad) = self.first_part_of(child, self.l.ids.c.UIPadding).filter(|_| self.layout_object(child).is_none()) {
            let n = self.l.ids.n;
            let (left, _, top, _) = self.padding_offsets(child);
            if x && self.udim(pad, n.PaddingLeft).0 != 0.0 {
                probe.content.x = f32r(probe.x + left * probe.scale);
            }
            if !x && self.udim(pad, n.PaddingTop).0 != 0.0 {
                probe.content.y = f32r(probe.y + top * probe.scale);
            }
        }
        probe.cold_mut().measuring = Some((x, !x));
        probe.cold_mut().align_start = Some((x, !x));
        // A plain row's free children count as an automatic frame's do: their scaled sizes against the room the row
        // has, their scaled positions against 0. In 600 px, beside a 100 px bar, a row with a 54 px box at its right
        // edge leaves the list 100 wide, and one with a full-width box makes it 600 (Studio 0.751, pin_edges).
        let size = self.udim2(child, self.l.ids.n.Size);
        let plain = self.layout_object(child).is_none();
        let mut leaves = None;
        if plain {
            let content = probe.content;
            let cold = probe.cold_mut();
            if x {
                (cold.size_w, cold.item_w) = (Some(content.w), Some(content.w));
                (cold.sizing_w, cold.local_sizing_w) = (Some(0.0), Some(0.0));
            } else {
                (cold.size_h, cold.item_h) = (Some(content.h), Some(content.h));
                (cold.sizing_h, cold.local_sizing_h) = (Some(0.0), Some(0.0));
            }
            // The childless ones size against the row's own Size resolved in its box, as below an automatic frame: a
            // (0.5, 0) row holding a full-width box counts 150 of 600 (pin_more, pin_tie).
            let mut leaf = probe.clone();
            let cold = leaf.cold_mut();
            let resolve = |part: f64, offset: f64, content: f64| Some(lmax(f32r(f32r(part * (content / probe.scale)) + offset), 0.0) * probe.scale);
            if x {
                cold.size_w = resolve(size[0], size[1], content.w);
                cold.item_w = cold.size_w;
            } else {
                cold.size_h = resolve(size[2], size[3], content.h);
                cold.item_h = cold.size_h;
            }
            leaves = Some(leaf);
        }
        let origin = (probe.x, probe.y, probe.scale);
        let (w, h) = self.extent_visit(parent, child, &probe, leaves.as_ref(), x, !x, origin, (plain && x, plain && !x), None);
        // (its padding counts whole where the box is smaller: 24 px between 5 + 4 px count 33 in one of no height, layout_odd7 Cut)
        let (left, _, top, _) = self.padding_offsets(child);
        let (w, h) = (w + lmax((probe.x - probe.content.x) / probe.scale + left, 0.0), h + lmax((probe.y - probe.content.y) / probe.scale + top, 0.0));
        // (with nothing past its own offset a plain row counts that: a (1, 130) row around a box at its right edge)
        let offset = if plain { size[if x { 1 } else { 3 }] } else { 0.0 };
        lmax(if x { w } else { h }, offset)
    }

    /// Flex grow / shrink ratios of a list item (UIFlexItem, or the layout's main-axis Fill).
    fn flex_ratios(&self, item: InstanceId, main_flex: u8) -> (f64, f64) {
        let flex = self.first_part_of(item, self.l.ids.c.UIFlexItem);
        let n = self.l.ids.n;
        let mode = match flex {
            Some(flex) => self.code(flex, n.FlexMode),
            None => {
                if main_flex == E::FILL {
                    E::FILL
                } else {
                    E::NONE
                }
            }
        };
        match mode {
            E::GROW => (1.0, 0.0),
            E::SHRINK => (0.0, 1.0),
            E::FILL => (1.0, 1.0),
            E::CUSTOM if flex.is_some() => {
                let flex = flex.unwrap();
                (lmax(self.num(flex, n.GrowRatio).unwrap_or(0.0), 0.0), lmax(self.num(flex, n.ShrinkRatio).unwrap_or(0.0), 0.0))
            }
            _ => (0.0, 0.0),
        }
    }

    /// UIListLayout: lines (Wraps), main-axis flex per line, cross-axis line distribution, item
    /// alignment inside lines, in the parent's local units: `sizes` are the items' sizes there (their own UIScale
    /// included; updated in place for flexed / stretched items). Returns offsets from the parent's content origin and
    /// the content size, both local.
    /// Measured (fixtures/layout-f32-lists.luau, layout-f32-lists2.luau; a 0.747 client, UIScale 1 / 0.885 / 1.3: 840
    /// of 840 item positions, 96 of 96 AbsoluteContentSizes bit for bit): a client walks the items in float32, the
    /// next item at f32(f32(cursor + size) + gap) from 0 with the gap f32(f32(Padding.Scale x main) + Offset), the
    /// content is where the last item ends, the block starts at f32(f32(main - content) x 0.5) when centred and
    /// f32(main - content) at the far end, an item at f32(start + cursor), and on the cross axis an item of a single
    /// line is aligned in the container in one step, f32(f32(cross - size) x 0.5).
    #[allow(clippy::too_many_arguments)]
    fn list_layout(&mut self, id: InstanceId, layout: Part, parent: &Record, basis_axis: Option<u8>, items: &[InstanceId], sizes: &mut [[f64; 2]], offsets: &mut Vec<(f64, f64)>, scratch: &mut ListScratch, mut remeasure: impl FnMut(&mut Self, usize, f64) -> Option<f64>) -> (f64, f64) {
        let already = scratch.flexed;
        let n = self.l.ids.n;
        let layout_ref = styled::resolve(self.state, layout);
        let horizontal = self.code(layout_ref, n.FillDirection) == E::HORIZONTAL;
        let horizontal_alignment = self.code(layout_ref, n.HorizontalAlignment);
        let vertical_alignment = self.code(layout_ref, n.VerticalAlignment);
        let (padding_scale, padding_offset) = self.udim(layout_ref, n.Padding);
        let wraps = self.is_true(layout_ref, n.Wraps);
        let horizontal_flex = self.code(layout_ref, n.HorizontalFlex);
        let vertical_flex = self.code(layout_ref, n.VerticalFlex);
        let layout_line_alignment = self.code(layout_ref, n.ItemLineAlignment);

        let scale = parent.scale;
        // Measured (layout-probe-autolistgap): an AutomaticSize container lays its list out in its
        // stable size (gap, alignment), like its other children, not in the grown size.
        let (content_w, content_h) = list_content(parent);
        let mut main_size = if horizontal { content_w } else { content_h };
        let mut cross_size = if horizontal { content_h } else { content_w };
        let gap_basis = (if horizontal { parent.gap_w } else { parent.gap_h }).map_or(main_size, |v| v / scale);
        let gap = f32r(f32r(padding_scale * gap_basis) + padding_offset);
        // Between wrapped lines the padding's scale is a share of the side they are stacked along: with 0.05 + 4 px in a 24 x 191 list
        // columns are 5.2 px apart (Studio 0.751, recording automation/client/rui_layout_fuzz1/2026-12-28-112455-bd902e).
        let lines_basis = (if horizontal { parent.gap_h } else { parent.gap_w }).map_or(cross_size, |v| v / scale);
        let lines_gap = f32r(f32r(padding_scale * lines_basis) + padding_offset);
        let main_flex = if horizontal { horizontal_flex } else { vertical_flex };
        let cross_flex = if horizontal { vertical_flex } else { horizontal_flex };
        let main_alignment = if horizontal { horizontal_alignment } else { vertical_alignment };
        let cross_alignment = if horizontal { vertical_alignment } else { horizontal_alignment };
        let main_index = if horizontal { 0 } else { 1 };
        let cross_index = if horizontal { 1 } else { 0 };
        let (mut main_measured, mut cross_measured) = match parent.measuring {
            Some((x, y)) => {
                if horizontal {
                    (x, y)
                } else {
                    (y, x)
                }
            }
            None => (false, false),
        };

        // Measured (Studio 0.751, layout_folders padWraps*): along an automatic axis of its container a list wraps in the room the
        // container has (four 60 px items in 200 px make it 180 wide), and then in the box that gave.
        let first = main_measured && parent.align_start.is_none() && (if horizontal { parent.sizing_w } else { parent.sizing_h }) == Some(0.0);
        let mut wrap_at = if first { (if horizontal { parent.available } else { parent.available_h }).map_or(INF, |v| v / scale) } else { main_size };
        let ListScratch { lines, mains, grow, shrink, crosses, limits, firsts, shapes, .. } = scratch;

        // Items without an explicit ItemLineAlignment follow the cross-axis alignment, and stretch where the cross direction's flex is Fill.
        // Documented (ItemLineAlignment.Automatic): "If HorizontalFlex or VerticalFlex is enabled for the UIListLayout cross-direction,
        // Stretch will be used for that direction"; SpaceBetween and SpaceEvenly there leave the items their size (Studio 0.751,
        // recording automation/client/rui_layout_flexed/2026-12-28-100120-634e5a).
        let across = if cross_alignment == E::CENTER {
            E::CENTER
        } else if cross_alignment == E::BOTTOM || cross_alignment == E::RIGHT {
            E::END
        } else {
            E::START
        };
        let default_line_alignment = if layout_line_alignment != E::AUTOMATIC && layout_line_alignment != E::EMPTY {
            layout_line_alignment
        } else if cross_flex == E::FILL {
            E::STRETCH
        } else {
            across
        };
        let line_alignment = |pass: &Self, item: InstanceId| {
            let own = pass.first_part_of(item, pass.l.ids.c.UIFlexItem).map_or(E::AUTOMATIC, |flex| pass.code(flex, n.ItemLineAlignment));
            if own == E::AUTOMATIC || own == E::EMPTY { default_line_alignment } else { own }
        };

        // Measured (Studio 0.751, recordings automation/client/rui_layout_flexed/2026-12-28-100120-634e5a and
        // rui_layout_flexed2/2026-12-28-101101-14e8db): a UIAspectRatioConstraint and a UISizeConstraint hold what the list makes of an item.
        // One of ratio 1 stretched in a 200 px high row starts from the whole row and is 200 x 200, and a 40 x 70 one that grows alone
        // stops at 70 x 70. One held short of the line follows the list's own alignment across it.
        let room = |available: Option<f64>, size: f64, measured: bool| if measured { available.map_or(INF, |v| v / scale) } else { size };
        let (measuring_x, measuring_y) = parent.measuring.filter(|_| parent.align_start.is_none()).unwrap_or((false, false));
        let mut content = (room(parent.available, content_w, measuring_x), room(parent.available_h, content_h, measuring_y));
        // Measured (Studio 0.751, recording automation/client/rui_layout_flexed2/2026-12-28-101101-14e8db, ratio*Auto*): where the container is
        // automatic, the list first goes in its room with lines as thick as their items are, and then, that being the container's size, in
        // that: a 50 x 70 item of ratio 1.5 beside a 60 x 40 one in a frame 120 px high counts 60 + 4 + 60, so it stretches to 124 of the 180 px
        // its ratio makes of 120. The frame ends as large as that, 188, and what it holds stays where it was: centred in 124.
        let mut counted = None;
        let (_, auto_x, auto_y) = self.automatic_axes(id);
        if !shapes.is_empty() && !already && parent.align_start.is_none() && (auto_x || auto_y) {
            let stretches = |item: InstanceId| line_alignment(self, item) == E::STRETCH;
            for (index, size) in sizes.iter_mut().enumerate() {
                if size[main_index] <= 0.0 && let Some(own) = shapes[index].filter(|&own| own > 0.0) {
                    size[main_index] = self.flex_limits(items[index], horizontal, own, content).1;
                    size[cross_index] = self.flex_across(items[index], horizontal, size[main_index]);
                }
            }
            let space = |available: Option<f64>, size: f64, automatic: bool| if automatic { available.map_or(INF, |v| v / scale) } else { size };
            let space = (space(parent.available, content_w, auto_x), space(parent.available_h, content_h, auto_y));
            let (room_main, room_cross) = if horizontal { space } else { (space.1, space.0) };
            let (mut long, mut thick): (f64, f64) = (0.0, 0.0);
            let mut start = 0;
            while start < items.len() {
                let line = |end: usize| {
                    let (main, cross) = self.shaped_line(&items[start..end], &sizes[start..end], &shapes[start..end], &stretches, horizontal, space);
                    (main + (end - start) as f64 * gap - gap, cross)
                };
                let mut end = start + 1;
                let mut size = line(end);
                while end < items.len() {
                    let more = line(end + 1);
                    if wraps && more.0 > room_main + 1e-3 {
                        break;
                    }
                    size = more;
                    end += 1;
                }
                long = lmax(long, size.0);
                thick += size.1 + if start > 0 { lines_gap } else { 0.0 };
                start = end;
            }
            let own = parent.asked.unwrap_or((0.0, 0.0));
            let (left, right, top, bottom) = self.padding_offsets(id);
            let own = (own.0 - left - right, own.1 - top - bottom);
            let (own_main, own_cross) = if horizontal { own } else { (own.1, own.0) };
            let (auto_main, auto_cross) = if horizontal { (auto_x, auto_y) } else { (auto_y, auto_x) };
            if auto_main {
                if items.iter().any(|&item| self.flex_ratios(item, main_flex).1 > 0.0) {
                    long = lmin(long, room_main);
                }
                main_size = lmax(long, own_main);
                (main_measured, wrap_at) = (false, main_size);
            }
            if auto_cross {
                if cross_flex == E::FILL {
                    thick = lmin(thick, room_cross);
                }
                cross_size = lmax(thick, own_cross);
                cross_measured = false;
            }
            content = if horizontal { (main_size, cross_size) } else { (cross_size, main_size) };
            counted = parent.measuring.map(|_| (if auto_main { main_size } else { 0.0 }, if auto_cross { cross_size } else { 0.0 }));
        }
        if !already {
            for (index, _) in shapes.iter().enumerate().filter(|(_, shape)| shape.is_some()) {
                let item = items[index];
                let (whole, along) = self.flex_whole(item, horizontal, self.aspect_ratio(item).unwrap_or(1.0), content);
                if along && whole < INF && line_alignment(self, item) == E::STRETCH {
                    sizes[index][main_index] = lmin(whole, self.flex_bounds(item, horizontal).0.1);
                    sizes[index][cross_index] = self.flex_across(item, horizontal, sizes[index][main_index]);
                } else if sizes[index][main_index] <= 0.0 && let Some(own) = shapes[index].filter(|&own| own > 0.0) {
                    // Measured (Studio 0.751, recording automation/client/rui_layout_fuzz1/2026-12-28-112455-bd902e): one with no size along
                    // the list takes it from its size across: 57.4 px wide at ratio 2.87 it is 20 high.
                    sizes[index][main_index] = self.flex_limits(item, horizontal, own, content).1;
                    sizes[index][cross_index] = self.flex_across(item, horizontal, sizes[index][main_index]);
                }
            }
        }

        // Studio 0.751, stretch_basis and stretch_limits: a stretched item cannot size the line from
        // its contents while the outer list is finding its flex basis. Its Size and limits still count.
        // With a definite room, it can instead request its natural size up to that room.
        if cross_measured && cross_flex == E::FILL && parent.align_start.is_none() {
            let basis = basis_axis == Some(if horizontal { E::Y } else { E::X });
            let room = if horizontal { content.1 } else { content.0 };
            for (&item, size) in items.iter().zip(sizes.iter_mut()) {
                if line_alignment(self, item) != E::STRETCH {
                    continue;
                }
                let (least, most) = self.flex_bounds(item, horizontal).1;
                let requested = if basis {
                    let (w, h) = self.base_size(item, content.0, content.1);
                    if horizontal { h } else { w }
                } else {
                    lmin(size[cross_index], room)
                };
                size[cross_index] = clamp(requested, least, most);
            }
        }

        // Lines (wrapping uses the unflexed sizes)
        lines.clear();
        lines.push(Line { start: 0, end: 0, main: 0.0, cross: 0.0, sum: 0.0, used: 0.0 });
        for (index, size) in sizes.iter().enumerate().take(items.len()) {
            let item_main = size[main_index];
            let line = lines.last_mut().unwrap();
            let count = line.end - line.start;
            let mut needed = if count > 0 { line.main + gap + item_main } else { item_main };
            // (a line that stretches its items is as long as their ratios make them in its thickness: in 100 px down, a 33.3 and a 60 px high one
            // with 4 px between them are a column each, as 33.3 + 4 + 66.7 is more. layout_flexed2 ratioTwoWrapV*)
            if wraps && count > 0 && !shapes.is_empty() && !already {
                let stretches = |item: InstanceId| line_alignment(self, item) == E::STRETCH;
                let (long, _) = self.shaped_line(&items[line.start..=index], &sizes[line.start..=index], &shapes[line.start..=index], &stretches, horizontal, content);
                needed = lmax(needed, long + count as f64 * gap);
            }
            if wraps && count > 0 && needed > wrap_at + 1e-3 {
                lines.push(Line { start: index, end: index, main: 0.0, cross: 0.0, sum: 0.0, used: 0.0 });
                needed = item_main;
            }
            let line = lines.last_mut().unwrap();
            line.end = index + 1;
            line.main = needed;
            line.cross = lmax(line.cross, size[cross_index]);
        }

        // Cross-axis line distribution. Measured: a line is as thick as its thickest item (also
        // without Wraps); cross Fill grows lines equally and shrinks them weighted by thickness.
        let fills = cross_flex == E::FILL && !cross_measured;
        if fills {
            crosses.clear();
            crosses.extend(lines.iter().map(|line| line.cross));
            grow.clear();
            grow.resize(lines.len(), 1.0);
            let sum: f64 = crosses.iter().sum();
            distribute(crosses, grow, grow, &[], cross_size - sum - (lines.len() as f64 - 1.0) * lines_gap);
            for (line, cross) in lines.iter_mut().zip(crosses.iter()) {
                line.cross = *cross;
            }
        }

        // Main-axis flex per line
        for line in lines.iter_mut() {
            limits.clear();
            if !shapes.is_empty() && !already {
                let mut main = (line.end - line.start) as f64 * gap - gap;
                for index in line.start..line.end {
                    let stretches = line_alignment(self, items[index]) == E::STRETCH;
                    let cross = shapes[index].filter(|_| !stretches).map_or(line.cross, |own| lmin(own, line.cross));
                    let limit = self.flex_limits(items[index], horizontal, cross, content);
                    if shapes[index].is_some() {
                        let whole = if horizontal { content.0 } else { content.1 };
                        let from = if stretches && whole < INF { whole } else { sizes[index][main_index] };
                        sizes[index][main_index] = clamp(from, limit.0, limit.1);
                    }
                    limits.push(limit);
                    main += sizes[index][main_index];
                }
                line.main = main;
            }
            mains.clear();
            grow.clear();
            shrink.clear();
            for index in line.start..line.end {
                mains.push(sizes[index][main_index]);
                let (g, s) = self.flex_ratios(items[index], main_flex);
                grow.push(g);
                shrink.push(s);
            }
            // An automatic list can shrink into the available room while measuring, but does
            // not grow to fill it. Growth uses the final box (Studio 0.751, auto_basis).
            let room = if horizontal { parent.available } else { parent.available_h };
            // In a nested item's descendant pass the resolved content box already gives that room.
            let target = if main_measured && parent.align_start.is_none() { room.map_or(INF, |v| v / scale) } else { main_size };
            let shrinks = line.main > target && shrink.iter().any(|&s| s > 0.0);
            if !already && (!main_measured || shrinks) {
                let mut spare = target - line.main;
                // Measured (Studio 0.751, layout_shrink): an automatic item shrinks from the size its first measure gave: one
                // holding a (1, 20) box around a full-width label in 400 px is 440 and then 480, and beside a 150 px
                // item that shrinks too it takes 440 / 590 of the 190 px too many, not 480 / 630 of 230.
                // (where those fit, the sizes their contents extended them to shrink: 580, then 620, in 600 px is 600, auto_room)
                if shrinks && !firsts.is_empty() {
                    let firsts = &firsts[line.start..line.end];
                    let shrinking = |at: &usize| shrink[*at] > 0.0;
                    let over = spare + (0..mains.len()).filter(shrinking).map(|at| mains[at] - firsts[at]).sum::<f64>();
                    if over < 0.0 {
                        (0..mains.len()).filter(shrinking).for_each(|at| mains[at] = firsts[at]);
                        spare = over;
                    }
                }
                // (the items' own UISizeConstraints, whatever their UIScale: none, an empty list)
                let flexed = |index: usize| grow[index] > 0.0 || shrink[index] > 0.0;
                if limits.is_empty() && (0..mains.len()).any(|at| flexed(at) && self.has_size_constraint(items[line.start + at])) {
                    limits.extend(items[line.start..line.end].iter().map(|&item| self.flex_bounds(item, horizontal).0));
                }
                distribute(mains, grow, shrink, limits, spare);
                // Studio 0.751, share_bases: where two items grow, a stretched descendant can
                // claim its natural size up to the first share. Share what remains once more,
                // on the same line. In 140 px, 13 and 100 become 26.5 and 113.5, then 33.25 and 106.75.
                if spare > 0.0 && !firsts.is_empty() && grow.iter().filter(|&&g| g > 0.0).nth(1).is_some() {
                    let mut claimed = 0.0;
                    for (at, &given) in mains.iter().enumerate() {
                        let index = line.start + at;
                        let base = &mut sizes[index][main_index];
                        if given > *base && let Some(want) = remeasure(self, index, given) {
                            let extra = clamp(want, *base, given) - *base;
                            claimed += extra;
                            *base += extra;
                        }
                    }
                    if claimed > 0.0 {
                        for (at, main) in mains.iter_mut().enumerate() {
                            *main = sizes[line.start + at][main_index];
                        }
                        distribute(mains, grow, shrink, limits, lmax(spare - claimed, 0.0));
                    }
                }
            }
            let mut sum = 0.0;
            // (the content is where the last item ends, walked in float32)
            let mut used = 0.0;
            for (offset, index) in (line.start..line.end).enumerate() {
                sizes[index][main_index] = mains[offset];
                sum += mains[offset];
                if offset > 0 {
                    used = f32r(used + gap);
                }
                used = f32r(used + mains[offset]);
            }
            line.sum = sum;
            line.used = used;
            if !shapes.is_empty() {
                for index in line.start..line.end {
                    if shapes[index].is_some() {
                        sizes[index][cross_index] = self.flex_across(items[index], horizontal, sizes[index][main_index]);
                    }
                }
                if !fills {
                    line.cross = sizes[line.start..line.end].iter().fold(0.0, |most, size| lmax(most, size[cross_index]));
                }
            }
        }

        let line_count = lines.len() as f64;
        let mut cross_sum = 0.0;
        for line in lines.iter() {
            cross_sum += line.cross;
        }
        let (mut cross_start, line_gap) = space_distribution(cross_flex, cross_size, cross_sum, line_count, lines_gap);
        if fills {
            cross_start = Some(0.0);
        } else if cross_start.is_none() {
            cross_start = Some(aligned_start(cross_alignment, cross_size, cross_sum + (line_count - 1.0) * lines_gap));
        }
        // Measured (Studio 0.751, layout_outer listPast*, gridPast*): what an automatic frame counts of a list or grid that reaches past its
        // box starts no further out than the box: a 260 px item centred in a 160 px box counts 260, not 210.
        let counts = parent.align_start.is_some();
        let from_edge = |start: f64| if counts { lmax(start, 0.0) } else { start };
        cross_start = cross_start.map(from_edge);
        // Measuring the descendants of an AutomaticSize frame (DescendantExtent): the block alignment
        // counts as 0 on the measured axes, like scale positions.
        let (main_zero, cross_zero) = match parent.align_start {
            Some((x, y)) => {
                if horizontal {
                    (x, y)
                } else {
                    (y, x)
                }
            }
            None => (false, false),
        };
        if cross_zero {
            cross_start = Some(0.0);
        }

        // (one line aligned by the layout's own cross alignment: the item is aligned in the container in one step)
        let one_step = lines.len() == 1
            && cross_flex != E::FILL
            && !cross_zero
            && space_distribution(cross_flex, cross_size, cross_sum, line_count, lines_gap).0.is_none()
            && (layout_line_alignment == E::AUTOMATIC || layout_line_alignment == E::EMPTY);

        offsets.clear();
        offsets.resize(items.len(), (0.0, 0.0));
        let mut content_main: f64 = 0.0;
        let mut cross_cursor = cross_start.unwrap();
        for line in lines.iter() {
            let count = (line.end - line.start) as f64;
            let (start, between) = space_distribution(main_flex, main_size, line.sum, count, gap);
            // (the space between items in float32 too: Studio 0.751, recording ui-layout/flex/2026-12-16-115239-42c11f,
            // Wrap330's second line at f32(125 / 3) steps, 441.666687 and 538.333374)
            let mut between = f32r(between);
            let mut start = from_edge(start.map_or_else(|| aligned_start_f32(main_alignment, main_size, line.used), f32r));
            // (nor does one that fills start before its box: layout_flexed2 ratioGrowBothV*)
            if main_flex == E::FILL {
                start = lmax(start, 0.0);
            }
            if main_zero {
                start = 0.0;
                // (what an automatic frame counts of its items isn't spread either)
                if main_measured {
                    between = gap;
                }
            }

            let mut cursor = 0.0;
            for index in line.start..line.end {
                let item = items[index];
                let mut alignment = line_alignment(self, item);

                let mut cross = 0.0;
                if alignment == E::STRETCH {
                    if !shapes.get(index).is_some_and(Option::is_some) {
                        let (_, (least, most)) = self.flex_bounds(item, horizontal);
                        sizes[index][cross_index] = clamp(line.cross, least, most);
                    }
                    if sizes[index][cross_index] != line.cross {
                        alignment = across;
                    }
                }
                let item_cross = sizes[index][cross_index];
                // (what a scaled box in an automatic frame holds counts from the list's near edge, wherever the list aligns it: 40 px at the end
                // of a column beside a (0.95, 0) box that holds 60 px count 40, rui_layout_odd6, Past main*Share*)
                if cross_zero && counts {
                    alignment = E::START;
                }
                if alignment == E::CENTER {
                    cross = f32r(f32r(line.cross - item_cross) * 0.5);
                } else if alignment == E::END {
                    cross = f32r(line.cross - item_cross);
                }
                let cross_at = if one_step && alignment == default_line_alignment && alignment != E::STRETCH {
                    match alignment {
                        E::CENTER => from_edge(f32r(f32r(cross_size - item_cross) * 0.5)),
                        E::END => from_edge(f32r(cross_size - item_cross)),
                        _ => 0.0,
                    }
                } else {
                    f32r(cross_cursor + cross)
                };
                let main_at = f32r(start + cursor);

                offsets[index] = if horizontal { (main_at, cross_at) } else { (cross_at, main_at) };
                cursor = f32r(f32r(cursor + sizes[index][main_index]) + between);
            }

            content_main = lmax(content_main, line.used);
            cross_cursor += line.cross + line_gap;
        }

        let mut content_cross = cross_sum + (line_count - 1.0) * lines_gap;
        if let Some((long, thick)) = counted {
            (content_main, content_cross) = (lmax(content_main, long), lmax(content_cross, thick));
        }
        if horizontal {
            (content_main, content_cross)
        } else {
            (content_cross, content_main)
        }
    }

    /// UIGridLayout, in float32 local units as a 0.747 client lays it out (fixtures/layout-f32-grids.luau: 1,008 of
    /// 1,008 item positions, 504 of 504 sizes and 72 of 72 AbsoluteContentSizes bit for bit under UIScale 1, 0.885 and
    /// 1.3): cell = f32(f32(CellSize.Scale x W) + Offset) and pad = f32(f32(CellPadding.Scale x W) + Offset) against
    /// the container's local size; the stride is f32(cell + pad) and each item is f32(stride - pad) (a 14.33309 cell
    /// with a 3.45337 pad makes 14.33309 - 1 ulp items); the content is f32(f32(n x stride) - pad); cell i starts at
    /// f32(start + f32(i x stride)), and the item is placed at the cell's centre f32(start_i + f32(size x 0.5)) with
    /// an AnchorPoint of 0.5 (which also scales a UIScale'd item about the cell centre). AbsoluteCellSize is the cell
    /// in local units: a client reports 16.837 under UIScale 0.885 as under 1.
    fn grid_layout(&self, layout: Part, parent: &Record, items: &[InstanceId], basis: (f64, f64)) -> GridPlan {
        let n = self.l.ids.n;
        let layout_ref = styled::resolve(self.state, layout);
        let scale = parent.scale;
        let cell_size = self.udim2(layout_ref, n.CellSize);
        let cell_padding = self.udim2(layout_ref, n.CellPadding);
        // (an automatic container lays its grid out in its stable size, as its list: fixtures/layout-autosize-aspect7.luau
        // grid_scale_n6, a 226 x 80.33 frame's (0.3, 0.5) cells against its 226 x 75.33 box: 67.8 x 37.67)
        let (content_w, content_h) = if parent.align_start.is_some() {
            (parent.local_w.unwrap_or(parent.content.w / scale), parent.local_h.unwrap_or(parent.content.h / scale))
        } else {
            local_content(parent)
        };

        let (item_w, item_h) = (parent.item_w.map_or(content_w, |v| v / scale), parent.item_h.map_or(content_h, |v| v / scale));
        let mut cell_w = f32r(f32r(cell_size[0] * item_w) + cell_size[1]);
        let mut cell_h = f32r(f32r(cell_size[2] * item_h) + cell_size[3]);
        if let Some(aspect) = layout.instance().and_then(|layout| self.first_part_of(layout, self.l.ids.c.UIAspectRatioConstraint)) {
            let ratio = self.num(aspect, n.AspectRatio).unwrap_or(1.0);
            if cell_w / lmax(cell_h, 1e-9) > ratio {
                cell_w = f32r(cell_h * ratio);
            } else {
                cell_h = f32r(cell_w / ratio);
            }
        }
        // (a cell is at least a pixel each way: Studio 0.751, recording ui-layout/grid-startcorner-maxcells/2026-12-17, a CellSize
        // of 0, 0 without padding reads AbsoluteCellSize 1, 1 and places its five items a pixel apart)
        (cell_w, cell_h) = (lmax(cell_w, 1.0), lmax(cell_h, 1.0));
        let pad_x = f32r(f32r(cell_padding[0] * content_w) + cell_padding[1]);
        let pad_y = f32r(f32r(cell_padding[2] * content_h) + cell_padding[3]);
        let (stride_x, stride_y) = (f32r(cell_w + pad_x), f32r(cell_h + pad_y));
        let size = (f32r(stride_x - pad_x), f32r(stride_y - pad_y));

        let horizontal = self.code(layout_ref, n.FillDirection) != E::VERTICAL;
        let max_cells = self.num(layout_ref, n.FillDirectionMaxCells).unwrap_or(0.0);
        // (relative tolerance: float32 inputs make three 0.3-wide cells + 0.05 gaps overshoot 1)
        let mut per_line = if horizontal {
            lmax(1.0, ((item_w + pad_x) / lmax(cell_w + pad_x, 1e-9) + 1e-5).floor())
        } else {
            lmax(1.0, ((item_h + pad_y) / lmax(cell_h + pad_y, 1e-9) + 1e-5).floor())
        };
        if max_cells > 0.0 {
            per_line = lmin(per_line, max_cells);
        }

        let count = items.len() as f64;
        let (sizes, taken): (Vec<_>, Vec<_>) = items.iter().map(|&item| self.grid_item_size(item, size, basis.0, basis.1)).unzip();
        let blocks = taken.iter().any(|item| item.0 > size.0 || item.1 > size.1).then(|| grid_blocks(&taken, size, (pad_x, pad_y), (stride_x, stride_y), horizontal, per_line));
        let (used, lines) = match &blocks {
            Some(blocks) => (blocks.iter().fold(1.0, |used, block| lmax(used, block.slot + block.slots)), blocks.iter().fold(1.0, |lines, block| lmax(lines, block.line + block.lines))),
            None => (lmin(per_line, lmax(count, 1.0)), lmax(1.0, (count / per_line).ceil())),
        };
        let (columns, rows) = if horizontal { (used, lines) } else { (lines, used) };
        let grid_w = f32r(f32r(columns * stride_x) - pad_x);
        let grid_h = f32r(f32r(rows * stride_y) - pad_y);

        let horizontal_alignment = self.code(layout_ref, n.HorizontalAlignment);
        let vertical_alignment = self.code(layout_ref, n.VerticalAlignment);
        let mut start_x = aligned_start_f32(horizontal_alignment, content_w, grid_w);
        let mut start_y = aligned_start_f32(vertical_alignment, content_h, grid_h);
        // (what reaches past the box counts from its near edge: see `list_layout`)
        if let Some((x, y)) = parent.align_start {
            start_x = if x { 0.0 } else { lmax(start_x, 0.0) };
            start_y = if y { 0.0 } else { lmax(start_y, 0.0) };
        }

        let corner = self.code(layout_ref, n.StartCorner);
        let flip_x = corner == E::TOP_RIGHT || corner == E::BOTTOM_RIGHT;
        let flip_y = corner == E::BOTTOM_LEFT || corner == E::BOTTOM_RIGHT;

        let (half_x, half_y) = (f32r(size.0 * 0.5), f32r(size.1 * 0.5));
        let mut centres = Vec::with_capacity(items.len());
        for index in 0..items.len() {
            let position = index as f64;
            let block = match &blocks {
                Some(blocks) => blocks[index],
                None => GridBlock { line: (position / per_line).floor(), slot: position - (position / per_line).floor() * per_line, lines: 1.0, slots: 1.0 },
            };
            let (mut column, wide) = if horizontal { (block.slot, block.slots) } else { (block.line, block.lines) };
            let (mut row, high) = if horizontal { (block.line, block.lines) } else { (block.slot, block.slots) };
            if flip_x {
                column = columns - wide - column;
            }
            if flip_y {
                row = rows - high - row;
            }
            let left = f32r(start_x + f32r(column * stride_x));
            let top = f32r(start_y + f32r(row * stride_y));
            let half_x = if wide == 1.0 { half_x } else { f32r(f32r(f32r(wide * stride_x) - pad_x) * 0.5) };
            let half_y = if high == 1.0 { half_y } else { f32r(f32r(f32r(high * stride_y) - pad_y) * 0.5) };
            centres.push((f32r(left + half_x), f32r(top + half_y)));
        }
        let count = if count > 0.0 { (columns, rows) } else { (0.0, 0.0) };
        GridPlan { centres, sizes, extent: (grid_w, grid_h), cell: (cell_w, cell_h), pad: (pad_x, pad_y), count }
    }

    /// What a script reads of a UIGridLayout. One with no cell to fill has no content (Studio 0.751,
    /// tools/parity/probes/grid_layout_outside_gui.luau, "empty").
    fn answer_grid(&mut self, layout: InstanceId, plan: &GridPlan, scale: f64) {
        let n = self.l.ids.n;
        let extent = if plan.count.0 > 0.0 { plan.extent } else { (lmax(-plan.pad.0, 0.0), lmax(-plan.pad.1, 0.0)) };
        self.set_vector(layout, n.AbsoluteContentSize, f32r(extent.0 * scale), f32r(extent.1 * scale));
        self.set_vector(layout, n.AbsoluteCellSize, plan.cell.0, plan.cell.1);
        self.set_vector(layout, n.AbsoluteCellCount, plan.count.0, plan.count.1);
    }

    /// Answers for `layout` when it is a UIGridLayout that no GUI holds; false for any other layout, which its GUI lays out.
    /// Under a Model, a Folder, a part or nothing, a grid still counts the visible GuiObjects beside it, in a holder of 0 x 0: a
    /// line takes one cell, and a cell's scaled size is nothing, so a pixel. (Studio 0.751,
    /// tools/parity/probes/grid_layout_outside_gui.luau)
    #[doc(hidden)]
    pub fn grid_outside_guis(&mut self, layout: InstanceId) -> bool {
        let c = self.l.ids.c;
        if self.state.dom.get(layout).is_none() || self.class(layout) != c.UIGridLayout {
            return false;
        }
        let holder = self.parent(layout);
        let mut above = holder;
        while let Some(node) = above {
            let class = self.class(node);
            if self.reflection.class(class).is_a(c.GuiBase2d) {
                return false;
            }
            above = if class == c.Folder { self.parent(node) } else { None };
        }
        let mut items = self.l.take_vec();
        if let Some(holder) = holder {
            let beside = self.state.dom.at(holder).children.iter().copied();
            items.extend(beside.filter(|&child| self.reflection.class(self.class(child)).is_a(c.GuiObject) && self.visible(child)));
        }
        let mut order: Vec<usize> = (0..items.len()).collect();
        self.sort_positions(layout.into(), &items, &mut order);
        let flow: Vec<InstanceId> = order.iter().map(|&at| items[at]).collect();
        let plan = self.grid_layout(layout.into(), &Record { scale: 1.0, ..Record::default() }, &flow, (0.0, 0.0));
        self.answer_grid(layout, &plan, 1.0);
        self.l.give_vec(items);
        true
    }

    /// UIPageLayout (layout-probe-page): pages side by side along FillDirection, the current page at
    /// the origin; each page aligned inside its container-sized slot.
    fn page_layout(&self, layout: Part, parent: &Record, items: &[InstanceId], sizes: &[(f64, f64)]) -> (Vec<(f64, f64)>, f64, f64) {
        let n = self.l.ids.n;
        let layout_ref = styled::resolve(self.state, layout);
        let horizontal = self.code(layout_ref, n.FillDirection) != E::VERTICAL;
        let horizontal_alignment = self.code(layout_ref, n.HorizontalAlignment);
        let vertical_alignment = self.code(layout_ref, n.VerticalAlignment);
        let (padding_scale, padding_offset) = self.udim(layout_ref, n.Padding);
        let (content_w, content_h) = (parent.content.w, parent.content.h);
        let main_size = if horizontal { content_w } else { content_h };
        let gap = padding_scale * main_size + padding_offset * parent.scale;
        let stride = main_size + gap;

        let mut current = 1.0;
        let current_page = self.current_page(layout);
        for (index, item) in items.iter().enumerate() {
            if Some(*item) == current_page {
                current = (index + 1) as f64;
            }
        }
        // (a turn under way shows the pages between; a Circular one goes round the end, its pages in a ring about the view)
        let turn = layout.instance().and_then(|layout| self.l.page_turns.iter().find(|turn| turn.layout == layout && turn.moving()));
        let ring = turn.filter(|turn| turn.circular).map(|_| items.len() as f64);
        current -= turn.map_or(0.0, |turn| turn.left());
        // (at rest too: a Circular layout's page further from the view than half the content lies on the other side. Studio 0.751,
        // recording ui-layout/page-layout/2026-12-17, four pages: on the first page the fourth is one before it, on the fourth the
        // first is one after it and the second two before, half the content away; 6 px apart, on the third page, the first is two
        // after it, its 252 px more than half of the 498)
        let count = items.len() as f64;
        let total = count * main_size + lmax(count - 1.0, 0.0) * gap;
        let at_rest = turn.is_none() && self.is_true(layout_ref, n.Circular);

        let mut offsets = Vec::with_capacity(items.len());
        for (index, size) in sizes.iter().enumerate() {
            let mut from_view = (index + 1) as f64 - current;
            if let Some(count) = ring {
                from_view -= (from_view / count).round() * count;
            } else if at_rest && (from_view * stride).abs() > total / 2.0 {
                from_view -= count * from_view.signum();
            }
            let slot_x = if horizontal { from_view * stride } else { 0.0 };
            let slot_y = if horizontal { 0.0 } else { from_view * stride };
            offsets.push((
                slot_x + aligned_start(horizontal_alignment, content_w, size.0),
                slot_y + aligned_start(vertical_alignment, content_h, size.1),
            ));
        }

        if horizontal {
            (offsets, total, content_h)
        } else {
            (offsets, content_w, total)
        }
    }

    /// UITableLayout (layout-probe-page): children are rows (RowMajor) or columns (ColumnMajor)
    /// whose children are the cells. Returns offsets, sizes, block size and each
    /// row / column's cell rects.
    #[allow(clippy::type_complexity)]
    fn table_layout(&mut self, layout: Part, parent: &Record, items: &[InstanceId], content_w_local: f64, content_h_local: f64) -> (Vec<(f64, f64)>, Vec<(f64, f64)>, f64, f64, Vec<Cells>) {
        let n = self.l.ids.n;
        let scale = parent.scale;
        let (content_w, content_h) = (parent.content.w, parent.content.h);
        let (column_major, padding, fill_cols, fill_rows, horizontal_alignment, vertical_alignment) = {
            let layout_ref = styled::resolve(self.state, layout);
            (
                // (a FillDirection of Horizontal lays the groups out as columns too: Studio 0.751, recording
                // ui-layout/table-layout/2026-12-17, DirFlipped is ColumnMajor's table, its MajorAxis still RowMajor)
                self.code(layout_ref, n.MajorAxis) == E::COLUMN_MAJOR || self.code(layout_ref, n.FillDirection) == E::HORIZONTAL,
                self.udim2(layout_ref, n.Padding),
                self.is_true(layout_ref, n.FillEmptySpaceColumns),
                self.is_true(layout_ref, n.FillEmptySpaceRows),
                self.code(layout_ref, n.HorizontalAlignment),
                self.code(layout_ref, n.VerticalAlignment),
            )
        };
        let pad_x = padding[0] * content_w + padding[1] * scale;
        let pad_y = padding[2] * content_h + padding[3] * scale;

        let mut groups: Vec<Vec<InstanceId>> = Vec::with_capacity(items.len());
        for &item in items {
            let children = self.gui_children(item);
            let mut cells: Vec<InstanceId> = children.iter().copied().filter(|&cell| self.visible(cell)).collect();
            self.l.give_vec(children);
            self.sort_items(layout, &mut cells);
            groups.push(cells);
        }

        // Widths per column and heights per row (scaled px)
        let mut widths: Vec<Option<f64>> = Vec::new();
        let mut heights: Vec<Option<f64>> = Vec::new();
        for (group_index, cells) in groups.iter().enumerate() {
            for (cell_index, &cell) in cells.iter().enumerate() {
                let cell_scale = scale * self.own_scale(cell);
                let sized = self.resolve_size(cell, SizeArgs {
                    intrinsic: None,
                    given: None,
                    parent_w: content_w_local,
                    parent_h: content_h_local,
                    scale: cell_scale,
                    available: None,
                    measure_parent_w: None,
                    measure_parent_h: None,
                    available_h: None,
                    room_w: None,
                    room_h: None,
                    gap_room: None,
                    listed: (false, false),
                    full_w: None,
                    full_h: None,
                });
                let (column, row) = if column_major { (group_index, cell_index) } else { (cell_index, group_index) };
                if widths.len() <= column {
                    widths.resize(column + 1, None);
                }
                if heights.len() <= row {
                    heights.resize(row + 1, None);
                }
                widths[column] = Some(lmax(widths[column].unwrap_or(0.0), sized.w * scale));
                heights[row] = Some(lmax(heights[row].unwrap_or(0.0), sized.h * scale));
            }
        }
        let (mut columns, mut rows) = (widths.len(), heights.len());
        if column_major {
            columns = columns.max(groups.len());
        } else {
            rows = rows.max(groups.len());
        }
        let mut widths: Vec<f64> = (0..columns).map(|index| widths.get(index).copied().flatten().unwrap_or(0.0)).collect();
        let mut heights: Vec<f64> = (0..rows).map(|index| heights.get(index).copied().flatten().unwrap_or(0.0)).collect();

        // Whether the values were stretched to fill `available`
        let fill = |values: &mut [f64], available: f64, pad: f64| {
            let count = values.len() as f64;
            let mut sum = 0.0;
            for value in values.iter() {
                sum += value;
            }
            let target = available - lmax(count - 1.0, 0.0) * pad;
            if sum > 0.0 && target > 0.0 {
                for value in values.iter_mut() {
                    *value = with_share(*value, target - sum, *value, sum);
                }
                return true;
            }
            false
        };
        let filled_cols = fill_cols && fill(&mut widths, content_w, pad_x);
        let filled_rows = fill_rows && fill(&mut heights, content_h, pad_y);

        let mut column_x = Vec::with_capacity(columns);
        let mut cursor = 0.0;
        for width in &widths {
            column_x.push(cursor);
            cursor += width + pad_x;
        }
        // A filled axis is as long as the space it fills, not the sum of its rounded shares: three columns of 66.6666718 in
        // 200 read 200, not 200.000015 (Studio 0.751, recording ui-layout/table-layout/2026-12-17, ColumnMajor and DirFlipped;
        // every filled table there, with offset, scale and negative Padding, reads its container's size)
        let block_w = if filled_cols { content_w } else { lmax(cursor - pad_x, 0.0) };
        let mut row_y = Vec::with_capacity(rows);
        cursor = 0.0;
        for height in &heights {
            row_y.push(cursor);
            cursor += height + pad_y;
        }
        let block_h = if filled_rows { content_h } else { lmax(cursor - pad_y, 0.0) };
        let start_x = aligned_start(horizontal_alignment, content_w, block_w);
        let start_y = aligned_start(vertical_alignment, content_h, block_h);

        let mut offsets = Vec::with_capacity(items.len());
        let mut sizes = Vec::with_capacity(items.len());
        let mut cell_rects = Vec::with_capacity(items.len());
        for (group_index, cells) in groups.iter().enumerate() {
            if column_major {
                offsets.push((start_x + column_x[group_index], start_y));
                sizes.push((widths[group_index], block_h));
            } else {
                offsets.push((start_x, start_y + row_y[group_index]));
                sizes.push((block_w, heights[group_index]));
            }
            let mut rects: Vec<(InstanceId, [f64; 4])> = Vec::with_capacity(cells.len());
            for (cell_index, &cell) in cells.iter().enumerate() {
                let (column, row) = if column_major { (group_index, cell_index) } else { (cell_index, group_index) };
                let rect = if column_major {
                    [0.0, row_y[row], widths[column], heights[row]]
                } else {
                    [column_x[column], 0.0, widths[column], heights[row]]
                };
                rects.push((cell, rect));
            }
            cell_rects.push(Rc::new(rects));
        }
        (offsets, sizes, block_w, block_h, cell_rects)
    }

    /// Lays out the children of `id` whose own record is `record`. In measure mode nothing is
    /// stored; returns the unscaled extent of the visible content (for AutomaticSize).
    pub(crate) fn layout_children(&mut self, id: InstanceId, record: &Record, measure: bool, collect: Option<Collect>) -> (f64, f64) {
        self.layout_children_with_basis(id, record, measure, collect, None)
    }

    fn layout_children_with_basis(&mut self, id: InstanceId, record: &Record, measure: bool, mut collect: Option<Collect>, intrinsic: Option<(u8, f64)>) -> (f64, f64) {
        if measure {
            self.l.stats.measures += 1;
        }
        if self.l.part_flags(self.state, id) & (F::GUI_OBJECT | F::FOLDER | F::UI_LAYOUT) == 0 {
            return (0.0, 0.0);
        }
        // Measured (Studio 0.751, layout_folders folder*, scroll_insets6): a UIListLayout or UIGridLayout in a Folder lays out the
        // GuiObjects that Folder holds in the content box of the object the Folder is in, whatever that object's own layout does
        // with the others. A UIPadding or UIScale in the Folder does nothing.
        let (items, folders) = self.split_children(id);
        let layout = self.layout_object(id);
        if items.is_empty() && layout.is_none() && folders.is_empty() {
            self.l.give_vec(items);
            return (0.0, 0.0);
        }
        let scale = record.scale;
        let (content_w, content_h) = local_content(record);
        // Basis of the children's scale sizes: list / grid items may use the available size while
        // measuring (ItemW/H); plain children of an AutomaticCanvasSize ScrollingFrame use SizeW/H.
        let (basis_w, basis_h) = if layout.is_some() {
            (record.item_w.map_or(content_w, |v| v / scale), record.item_h.map_or(content_h, |v| v / scale))
        } else {
            (record.size_w.map_or(content_w, |v| v / scale), record.size_h.map_or(content_h, |v| v / scale))
        };
        // (in local units: the content box's own local size where the record has one)
        let available_w = match record.available {
            Some(available) => available / scale,
            None => record.local_space_w.unwrap_or(record.content.w / scale),
        };
        let available_height = match record.available_h {
            Some(available) => available / scale,
            None => record.local_space_h.unwrap_or(record.content.h / scale),
        };
        // The parent's whole size (automatic axes of childless objects, see ComputeSize): its own Size, or its content box where that
        // is larger; for a list's or a grid's items the box, and none for canvases.
        let (mut full_w, mut full_h) = (None, None);
        let mut class = self.class(id);
        let mut owner = id;
        if class == self.l.ids.c.Folder && let Some(holder) = self.l.gui_holder(self.state, self.reflection, Some(id)) {
            class = self.class(holder);
            owner = holder;
        }
        if class != self.l.ids.c.ScrollingFrame && self.reflection.class(class).is_a(self.l.ids.c.GuiObject) {
            full_w = Some(record.local_outer_w.unwrap_or(record.w / scale));
            full_h = Some(record.local_outer_h.unwrap_or(record.h / scale));
            // Measured (Studio 0.751, recordings automation/client/rui_layout_asked/2026-12-28-101100-96edeb, *Listed, and
            // rui_screens_all): in a list the content box: a (1, 0) label is 1152 px of a 1200 px frame with 24 + 24 px of padding.
            // Where a grid's cell or a list's stretch made the frame's box that is what counts, not what its constraints left of it: in a
            // 105 x 80 cell with 5 + 9 px of padding a (1, 1) one is 91 wide, though a ratio makes the frame 80 x 80.
            if layout.is_some() {
                let whole = record.whole.unwrap_or_default();
                full_w = Some(record.item_w.map(|w| w / scale).or(whole.0).unwrap_or(content_w));
                full_h = Some(record.item_h.map(|h| h / scale).or(whole.1).unwrap_or(content_h));
                // (in a box with a share of an automatic frame's room it keeps what the first measure gave it there: a (0.5, 0.6) label
                // in a list in a (1, 0.8) box with 300 px of room is 144 high, though the box ends up 139.2. rui_layout_odd4, Below *down)
                if let Some((leaf_w, leaf_h)) = record.leaf {
                    full_w = full_w.map(|w| if let (Some(_), Some(room)) = (leaf_w, record.available) { lmax(w, room / scale) } else { w });
                    full_h = full_h.map(|h| if let (Some(_), Some(room)) = (leaf_h, record.available_h) { lmax(h, room / scale) } else { h });
                }
            }
        }
        // Measured (Studio 0.751, recordings automation/client/rui_layout_automatic/2026-12-28-100120-2e614a, cellScale* and ratioScale*,
        // rui_layout_asked/2026-12-28-101100-96edeb and rui_layout_fuzz2/2026-12-28-112455-5498e8): what the object's Size makes of its own
        // content box, or that box where it is larger. In a (0.5, 0.5) frame that a grid's cell makes 100 wide a (1, 0) one is 100, in a 120 px
        // frame in a 105 px cell 120, and in a (1.2, 45) one of 97.5 px a (0.25, 7) one is 0.25 x 162 + 7 = 47.5.
        if layout.is_none() && self.reflection.class(class).is_a(self.l.ids.c.GuiObject) {
            let (own_w, own_h) = record.asked.unwrap_or((record.local_outer_w.unwrap_or(record.w / scale), record.local_outer_h.unwrap_or(record.h / scale)));
            // (in the measure of what a box holds `extent_visit` has done that already)
            let done = (record.align_start.is_some() && record.size_w.is_some(), record.align_start.is_some() && record.size_h.is_some());
            // (an automatic axis of that object counts its Size's offset alone: with 5 + 9 px of padding a (1, 1) one in a 120 x 80 frame that is
            // automatic on both axes is 120 x 80, rui_layout_around ownPad*, and in a (1, 30) one of 426 px a (1, 45) one 471, rui_layout_fuzz2)
            let (_, grown_x, grown_y) = self.automatic_axes(owner);
            let (made_w, made_h) = self.base_size(owner, basis_w, basis_h);
            let offsets = self.udim2(owner, self.l.ids.n.Size);
            let (made_w, made_h) = (if grown_x { offsets[1] } else { made_w }, if grown_y { offsets[3] } else { made_h });
            let (leaf_w, leaf_h) = record.leaf.unwrap_or_default();
            let made = |asked: f64, made: f64, leaf: Option<f64>, done: bool| if done { asked } else { lmax(made, leaf.unwrap_or(0.0)) };
            let (own_w, own_h) = (made(own_w, made_w, leaf_w, done.0), made(own_h, made_h, leaf_h, done.1));
            (full_w, full_h) = (Some(lmax(own_w, basis_w)), Some(lmax(own_h, basis_h)));
        }
        // Measured (Studio 0.751, layout_rooms, layout_rooms_more, layout_rooms_scaled): below a scaled box, automatic objects
        // and text have what the box's Size makes of the room the automatic frame around it was measured in, at every
        // depth, not the box: in a frame that ends 92 px wide in a 200 px room, a (0.5, 0) box of 46 px still wraps its text in
        // 100. What a layout with flex lists has its box, and what a flex item holds has it along the list (flexText: across it a label
        // halfway in a (1, 1) box is 126 px high in an item 54 px high so far, flexTextPlace).
        let room = |available: Option<f64>, basis: f64, space: f64, sized: Option<f64>| {
            let room = match available {
                Some(available) => available / scale,
                // (the childless children of a container being measured size against its own Size, resolved again: `extent_visit`)
                None if record.align_start.is_some() && sized.is_some() => space,
                None => return None,
            };
            (room < INF && (room - basis).abs() > 1e-3).then_some(room)
        };
        let (mut room_w, mut room_h) = (room(record.available, basis_w, available_w, record.size_w), room(record.available_h, basis_h, available_height, record.size_h));
        if (room_w.is_some() || room_h.is_some())
            && (record.measure_w.is_some() || layout.is_some_and(|l| l.class(self.state) != self.l.ids.c.UIListLayout || self.list_has_flex(id, l)))
        {
            (room_w, room_h) = (None, None);
        }
        match record.boxed {
            Some(E::X) => room_w = None,
            Some(_) => room_h = None,
            None => {}
        }
        // (the first measure of a frame automatic on both axes)
        // (`canvas`: that of an automatic canvas, along these axes)
        let canvas = record.measuring.filter(|_| measure && class == self.l.ids.c.ScrollingFrame && record.align_start.is_none());
        let empty = measure && layout.is_none() && record.align_start.is_none() && record.measuring == Some((true, true))
            && (canvas.is_some() || (record.sizing_w == Some(0.0) && record.sizing_h == Some(0.0)));
        let (mut extent_x, mut extent_y): (f64, f64) = (0.0, 0.0);

        let count = items.len();
        let mut resolved = self.l.scratch.resolved.pop().unwrap_or_default();
        resolved.clear();
        let mut text_boxes = self.l.scratch.boxes.pop().unwrap_or_default();
        text_boxes.clear();
        let text_carry = self.l.text_carries.get(id).cloned().flatten();
        let n_position = self.l.ids.n.Position;
        let n_anchor = self.l.ids.n.AnchorPoint;
        let n_auto = self.l.ids.n.AutomaticSize;
        let mut flex_axis = None;
        // (the axes on which it is an automatic list: see BaseSize)
        let (_, auto_x, auto_y) = self.automatic_axes(id);
        let in_list = layout.is_some_and(|list| list.class(self.state) == self.l.ids.c.UIListLayout);
        let listed = (in_list && auto_x, in_list && auto_y);
        // (the automatic items of a flex list: their place in `items`, and what they were measured with)
        let mut flexed: Vec<(usize, u8, SizeArgs)> = Vec::new();
        // Only the first measure gives list items the available space. In the second they resolve
        // their scales again against the size the first measure found.
        let (measure_width, measure_height) = match layout {
            // (a list with flex counts an item by its own size, whatever it holds: a 60 x 20 item around a 90 x 90 box makes a wrapping row
            // 20 high, not 90, and a (0.5, 0.5) one half of the room. Recording automation/client/rui_layout_odd4, Past)
            Some(list) if measure && record.align_start.is_none() && record.measuring.is_some() && list.class(self.state) == self.l.ids.c.UIListLayout
                && !self.list_has_flex(id, list) =>
            {
                let horizontal = self.code(styled::resolve(self.state, list), self.l.ids.n.FillDirection) == E::HORIZONTAL;
                (!horizontal && record.item_w.is_some(), horizontal && record.item_h.is_some())
            }
            _ => (false, false),
        };
        // (whether the list counts the lines of the grids it holds, and its direction: see below)
        let grid_lines = layout.and_then(|list| {
            if !measure || record.align_start.is_some() || list.class(self.state) != self.l.ids.c.UIListLayout {
                return None;
            }
            let (measuring_x, measuring_y) = record.measuring?;
            let horizontal = self.code(styled::resolve(self.state, list), self.l.ids.n.FillDirection) == E::HORIZONTAL;
            let along = intrinsic.is_some_and(|(axis, _)| horizontal == (axis == E::X));
            let first = if horizontal { record.item_h.is_some() } else { record.item_w.is_some() };
            let across = if horizontal { measuring_y } else { measuring_x };
            (across && first != along && !self.list_has_flex(id, list)).then_some(horizontal)
        });
        // (the children whose UIAspectRatioConstraint follows the automatic object, and what an automatic one was measured with)
        let follows = record.align_start.is_none() && (auto_x || auto_y) && canvas.is_none()
            && match layout {
                Some(list) => in_list && intrinsic.is_none() && !self.list_has_flex(id, list),
                None => intrinsic.is_none() && (!measure || record.measuring.is_some()),
            };
        let mut following: Vec<(usize, Option<(u8, SizeArgs)>)> = Vec::new();
        for &child in &items {
            // Width a child may grow to (AutomaticSize X): the parent's available content width minus
            // the child's X position; children placed by a layout get the whole width.
            let child_scale = self.own_scale(child);
            let automatic = self.code(child, n_auto);
            let is_automatic = automatic != E::EMPTY && automatic != E::NONE;
            // (once a frame without a list has its size only an automatic one keeps to the box from before)
            if follows && (layout.is_some() || measure || is_automatic) && self.follows_parent(child) {
                following.push((resolved.len(), None));
            }
            let visible = self.visible(child);
            let holds = self.has_gui_children(child);
            // (what a Folder beside a list's items holds sizes against the box, not the list's room: a (1, 20) button in a Folder leaves an
            // automatic row 74 px high, recording rui_screens_all)
            let (basis_w, basis_h) = if layout.is_some() && self.parent(child) != Some(id) { (content_w, content_h) } else { (basis_w, basis_h) };
            let asked;
            let sized = if is_automatic {
                let position = self.udim2(child, n_position);
                let anchor = self.vec2(child, n_anchor).unwrap_or((0.0, 0.0));
                // Measured (Studio 0.751, layout_words, layout_own): in an automatic parent a scaled Position leaves the child the
                // rest of the room, not of the box: wrapped text halfway in a 200 px room has 100 px at every measure,
                // and ends 92 wide and 46 px in, its frame 138. A list's items too, though the list places them.
                let placed_in = |room: f64, content: f64| if room < INF { room } else { content };
                let available = growth_space(available_w, position[0] * placed_in(available_w, content_w) + position[1], anchor.0);
                let available_h = growth_space(available_height, position[2] * placed_in(available_height, content_h) + position[3], anchor.1);
                // Studio 0.751, auto_basis and flex_changes: wrapping, spacing and line alignment
                // also switch the whole list to intrinsic automatic bases on its main axis.
                let axis = *flex_axis.get_or_insert_with(|| {
                    let Some(list) = layout.filter(|l| l.class(self.state) == self.l.ids.c.UIListLayout) else { return E::NONE };
                    if self.list_has_flex(id, list) {
                        let horizontal = self.code(styled::resolve(self.state, list), self.l.ids.n.FillDirection) == E::HORIZONTAL;
                        if horizontal { E::X } else { E::Y }
                    } else {
                        E::NONE
                    }
                });
                let intrinsic_x = axis == E::X && matches!(automatic, E::X | E::XY);
                let intrinsic_y = axis == E::Y && matches!(automatic, E::Y | E::XY);
                let inherited = intrinsic.filter(|(axis, _)| automatic == *axis || automatic == E::XY);
                // (an automatic grid that is a flex item, or in one, has the room its own Size gives it, so a cell to a line
                // where that is none, and in an item that lists across its own list's axis the item's whole room: Studio
                // 0.751, layout_own gridItem, layout_grid2 autoNone, 60 px of 400, and columnAuto, 400)
                let item = intrinsic_x || intrinsic_y;
                let main = if item { Some((axis, 0.0)) } else { inherited };
                let grid = main.is_some() && self.is_grid(child);
                let across = grid && !item && layout.is_some_and(|list| {
                    let horizontal = self.code(styled::resolve(self.state, list), self.l.ids.n.FillDirection) == E::HORIZONTAL;
                    horizontal != (intrinsic.unwrap().0 == E::X)
                });
                let list_basis = inherited.filter(|_| layout.is_some() && !across);
                let nested_list = layout.is_none() && inherited.is_none()
                    && (basis_w > available_w || basis_h > available_height)
                    && self.layout_object(child).is_some_and(|l| l.class(self.state) == self.l.ids.c.UIListLayout);
                // (at least what the parent's own Size leaves: a (1, 0.5) one in an 80 px high frame without room is 40, layout_outer lowGap*)
                let (own_w, own_h) = match record.asked.filter(|_| nested_list) {
                    Some((w, h)) => {
                        let (left, right, top, bottom) = self.padding(id, w, h);
                        (w - left - right, h - top - bottom)
                    }
                    None => (0.0, 0.0),
                };
                // (in the canvas of a ScrollingFrame that grew along the axis, half of what it grew to: gui_grown_scroll, 100 of 200 px in a
                // 100 px room)
                let (cut_w, cut_h) = if nested_list && !measure && class == self.l.ids.c.ScrollingFrame {
                    let (_, grown_x, grown_y) = self.automatic_axes(owner);
                    (!grown_x, !grown_y)
                } else {
                    (nested_list, nested_list)
                };
                let basis_w = if cut_w && matches!(automatic, E::X | E::XY) { lmin(basis_w, lmax(available_w, own_w)) } else { basis_w };
                let basis_h = if cut_h && matches!(automatic, E::Y | E::XY) { lmin(basis_h, lmax(available_height, own_h)) } else { basis_h };
                let (mut available, mut available_h) = (available, available_h);
                if let (true, false, Some((axis, basis))) = (grid, across, main) {
                    let room = |own: f64| if layout.is_some() { basis / scale } else { own };
                    if axis == E::X {
                        available = room(basis_w);
                    } else {
                        available_h = room(basis_h);
                    }
                }
                // Across an intervening list the child has the list's current basis for its room
                // (stretch_room, deepColumn). Along it the child contributes to the same basis.
                let mut child_basis = if item { Some((axis, 0.0)) } else if layout.is_none() || in_list { inherited } else { None };
                if !item && in_list && let Some((main, room)) = list_basis
                    && (self.code(styled::resolve(self.state, layout.unwrap()), self.l.ids.n.FillDirection) == E::HORIZONTAL) != (main == E::X)
                    && self.fills_across(child, main == E::X)
                {
                    child_basis = None;
                    if main == E::X { available = room / scale; } else { available_h = room / scale; }
                }
                let args = SizeArgs {
                    given: None,
                    intrinsic: child_basis,
                    parent_w: if intrinsic_x { 0.0 } else if let Some((E::X, w)) = list_basis { w / scale } else { basis_w },
                    parent_h: if intrinsic_y { 0.0 } else if let Some((E::Y, h)) = list_basis { h / scale } else { basis_h },
                    scale: scale * child_scale,
                    available: Some(available),
                    measure_parent_w: record.measure_w.map(|v| v / scale),
                    measure_parent_h: record.measure_h.map(|v| v / scale),
                    available_h: Some(available_h),
                    room_w,
                    room_h,
                    gap_room: record.gap_room,
                    listed,
                    full_w: if intrinsic_x { Some(0.0) } else { full_w },
                    full_h: if intrinsic_y { Some(0.0) } else { full_h },
                };
                asked = holds.then(|| self.automatic_base(child, listed, args.parent_w, args.parent_h));
                if axis != E::NONE {
                    flexed.push((resolved.len(), automatic, args));
                }
                if let Some(last) = following.last_mut().filter(|last| last.0 == resolved.len()) {
                    last.1 = Some((automatic, args));
                }
                self.resolve_size_auto(child, automatic, args)
            } else {
                let (own_w, own_h) = if canvas.is_some() && layout.is_none() && self.has_gui_children(child) {
                    // (one that holds children counts by them there: see `layout_scrolling`)
                    (record.item_w.map_or(basis_w, |v| v / scale), record.item_h.map_or(basis_h, |v| v / scale))
                } else {
                    (basis_w, basis_h)
                };
                let mut sized = self.compute_size_non_auto(child, own_w, own_h);
                asked = holds.then(|| self.base_size(child, room_w.unwrap_or(own_w), room_h.unwrap_or(own_h)));
                if (room_w.is_some() || room_h.is_some()) && holds {
                    let (space_w, space_h) = (room_w.unwrap_or(basis_w), room_h.unwrap_or(basis_h));
                    let (w, h) = self.base_size(child, space_w, space_h);
                    let (w, h) = self.apply_size_constraint(child, w, h);
                    let (mut w, mut h) = self.apply_aspect_ratio(child, w, h, space_w, space_h);
                    if self.class(child) == self.l.ids.c.ScrollingFrame {
                        // (a canvas is as large there as its CanvasSize makes it of that room; its padding and bars: see
                        // `layout_scrolling`)
                        let canvas = self.udim2(child, self.l.ids.n.CanvasSize);
                        let grows = self.code(child, self.l.ids.n.AutomaticCanvasSize);
                        if !matches!(grows, E::X | E::XY) {
                            w = lmax(w, canvas[0] * space_w + canvas[1]);
                        }
                        if !matches!(grows, E::Y | E::XY) {
                            h = lmax(h, canvas[2] * space_h + canvas[3]);
                        }
                    } else {
                        let (left, right, top, bottom) = self.padding(child, w, h);
                        w = lmax(w - left - right, 0.0);
                        h = lmax(h - top - bottom, 0.0);
                    }
                    // (one that follows its parent does so on both axes: a (0.5, 0.5) box in a (1, 1) one of ratio 1.5 is 45 x 30 in a frame 60 px
                    // high that is automatic on X and has no width, recording automation/client/rui_layout_grows/2026-12-28-125113-1f9623,
                    // X0FullHeldShare)
                    let both = self.follows_parent(child);
                    sized.grow = Some(((both || room_w.is_some()).then_some(w), (both || room_h.is_some()).then_some(h)));
                }
                sized
            };
            let (mut width, mut height, text_box, mut base_w, mut base_h) = (sized.w, sized.h, sized.text_box, sized.base_w, sized.base_h);
            // A non-flex list first counts the scaled window, then the automatic canvas
            // content can extend it (Studio 0.751, auto_flow: 700 in 600 gives 740, not 780).
            if measure && intrinsic.is_none() && flex_axis == Some(E::NONE) && self.class(child) == self.l.ids.c.ScrollingFrame
                && let Some(list) = layout.filter(|l| l.class(self.state) == self.l.ids.c.UIListLayout)
            {
                let horizontal = self.code(styled::resolve(self.state, list), self.l.ids.n.FillDirection) == E::HORIZONTAL;
                let size = self.udim2(child, self.l.ids.n.Size);
                if horizontal && record.item_w.is_some() && matches!(automatic, E::X | E::XY) && size[0] != 0.0 {
                    width = self.automatic_base(child, listed, basis_w, basis_h).0;
                }
                if !horizontal && record.item_h.is_some() && matches!(automatic, E::Y | E::XY) && size[2] != 0.0 {
                    height = self.automatic_base(child, listed, basis_w, basis_h).1;
                }
            }
            if let Some(kept) = text_carry.as_ref().and_then(|carry| carry.get(child)) {
                // Measured (fixtures/layout-autotext-matrix.luau, a 0.747 client): a carried label keeps the measure's
                // height but draws (and reports TextBounds for) its text laid out in its own box: "Which units would
                // you like to unequip" measured 129.33 px wide is drawn wrapped in its 65 px label (TextBounds 57 x 20).
                if let Some(kept_height) = kept.height {
                    height = kept_height;
                    base_h = kept_height;
                }
                if let Some(kept_width) = kept.width {
                    width = kept_width;
                    base_w = kept_width;
                }
            }
            let mut entry = Resolved {
                w: width,
                h: height,
                base_w,
                base_h,
                own_scale: child_scale,
                is_automatic,
                visible,
                measure: sized.measure_w.map(|w| (w, sized.measure_h.unwrap_or(0.0))),
                grow: sized.grow,
                basis: sized.basis,
                start_y: sized.start_y,
                start_x: sized.start_x,
                across: None,
                first: sized.first,
                grids: sized.grids,
                asked,
                text_down: if measure && record.measuring.is_some_and(|(_, y)| y) { self.text_down(child, &sized) } else { None },
            };
            // Measured (Studio 0.751, layout_words paddedHalf, boxed): an automatic parent measures an automatic child at the
            // size it asks for, before the child's children end up past it: inside 10 + 20 px of padding a frame 73
            // wide that text halfway in extends to 109.5 leaves its parent 109.5, not 139.5.
            // (in a list its scaled Size counts along the list alone: a (1, 0) row of 114 px in a vertical one of 200 px makes it 114,
            // Studio 0.751, layout_outer whole*, layout_folders full*; text keeps it, fullText*. What a MaxSize of 90 cut counts 90
            // there though it ends up 114, fullCap*)
            if measure && is_automatic {
                let in_list = layout.is_some_and(|list| list.class(self.state) == self.l.ids.c.UIListLayout);
                let along = layout.filter(|_| in_list && !self.is_text_object(child)).map(|list| self.code(styled::resolve(self.state, list), self.l.ids.n.FillDirection) == E::HORIZONTAL);
                let asked = (
                    if layout.is_none() || along == Some(false) { sized.counted.0 } else { sized.stable.0 },
                    if layout.is_none() || along == Some(true) { sized.counted.1 } else { sized.stable.1 },
                );
                if record.sizing_w == Some(0.0) || canvas.is_some_and(|axes| axes.0) {
                    entry.w = lmin(entry.w, asked.0);
                }
                if record.sizing_h == Some(0.0) || canvas.is_some_and(|axes| axes.1) {
                    entry.h = lmin(entry.h, asked.1);
                }
            }
            // Measured (fixtures/layout-autosize-constraint.luau): an automatic parent measures a child its
            // MaxSize cut at the size the child's content asked for (a 30 px capped frame holding 24 px inside
            // 6 + 6 px of padding makes its AutomaticSize X parent 36 wide).
            if let (true, Some((measuring_x, measuring_y))) = (measure, record.measuring) {
                // (across a list without flex; along it an item counts as its constraints leave it: one of 40 px that a MaxSize of 30 cuts,
                // with 6 + 6 px of padding, counts 42 across and 30 along, and one of ratio 2 and no height 40 across and nothing along,
                // Studio 0.751, recording automation/client/rui_layout_odd7/2026-12-28-114907-caf73b, Cut)
                match layout.filter(|list| list.class(self.state) == self.l.ids.c.UIListLayout && !self.list_has_flex(id, *list)) {
                    Some(list) => {
                        let horizontal = self.code(styled::resolve(self.state, list), self.l.ids.n.FillDirection) == E::HORIZONTAL;
                        let (measuring, held, kept) = if horizontal { (measuring_y, sized.held_h, sized.kept.map(|kept| kept.1)) } else { (measuring_x, sized.held_w, sized.kept.map(|kept| kept.0)) };
                        entry.across = held.or(kept).filter(|_| measuring);
                    }
                    None => {
                        if let (true, Some(held)) = (measuring_x, sized.held_w) {
                            entry.w = lmax(entry.w, held);
                        }
                        if let (true, Some(held)) = (measuring_y, sized.held_h) {
                            entry.h = lmax(entry.h, held);
                        }
                    }
                }
            }
            // Measured (Studio 0.751, layout_items gridRow*, layout_after rowHalf, rowSeventyEight): a list without flex counts
            // the lines of a grid it holds across its own axis, past the grid's box: with 10 px high boxes, eight 60 px
            // cells in 100 px make a row 115 high and in 200 px 40. They are the lines of the first measure, and those of
            // the second in an automatic flex item that lists along its own list's axis.
            if let Some(horizontal) = grid_lines && visible && self.is_grid(child) && !matches!(automatic, E::XY) && automatic != if horizontal { E::Y } else { E::X } {
                let lines = self.list_item_extent(id, record, child, &entry, !horizontal);
                if horizontal {
                    entry.h = lmax(entry.h, lines);
                    entry.base_h = entry.h;
                } else {
                    entry.w = lmax(entry.w, lines);
                    entry.base_w = entry.w;
                }
            }
            // Measured (Studio 0.751, layout_grid2 columnSeventy): the second measure of an automatic flex item that lists across
            // its list's axis is no wider for a grid's box: around a (1, 70) grid in 400 px it is 470, the grid 540.
            if measure && !is_automatic && let (Some(list), Some((axis, _))) = (layout, intrinsic)
                && list.class(self.state) == self.l.ids.c.UIListLayout && self.is_grid(child)
                && (self.code(styled::resolve(self.state, list), self.l.ids.n.FillDirection) == E::HORIZONTAL) != (axis == E::X)
            {
                if axis == E::X && record.item_w.is_none() {
                    entry.w = lmin(entry.w, content_w);
                } else if axis == E::Y && record.item_h.is_none() {
                    entry.h = lmin(entry.h, content_h);
                }
            }
            // Studio 0.751, nested-list-sizes: a scale-sized container contributes the extent of
            // its contents on the automatic cross axis. Flex runs inside its resolved box: 16 + 250
            // in 250 contributes 250 with Shrink and 266 without it.
            if (measure_width || measure_height) && visible && self.has_gui_children(child) && self.class(child) != self.l.ids.c.ScrollingFrame {
                let size = self.udim2(child, self.l.ids.n.Size);
                let across = (measure_width && automatic != E::X && automatic != E::XY, measure_height && automatic != E::Y && automatic != E::XY);
                let (x, y) = (across.0 && size[0] != 0.0, across.1 && size[2] != 0.0);
                // Measured (Studio 0.751, layout_outer listListedPast*, layout_folders sizedDeepDown*): one of a fixed size counts that or
                // what it holds, along the list its size alone: 260 x 90 in a 160 x 50 box makes a vertical list 260 x 50.
                // (a grid's lines count above)
                let grid = self.is_grid(child);
                if across.0 && !x && !grid {
                    let extent = self.list_item_extent(id, record, child, &entry, true);
                    if is_automatic {
                        entry.across = Some(lmax(entry.across.unwrap_or(0.0), extent));
                    } else {
                        entry.w = lmax(entry.w, extent);
                    }
                } else if across.1 && !y && !grid {
                    let extent = self.list_item_extent(id, record, child, &entry, false);
                    if is_automatic {
                        entry.across = Some(lmax(entry.across.unwrap_or(0.0), extent));
                    } else {
                        entry.h = lmax(entry.h, extent);
                    }
                }
                // (in an automatic flex item a plain row counts by its box too: a (1, 0) box around a 70 px label
                // is 400 of 400 px, pin_tie; and one with a grid, layout_grid)
                let boxed = |axis: u8| intrinsic.is_some_and(|(main, _)| main == axis) && (self.layout_object(child).is_none() || self.is_grid(child));
                // (and an automatic item of a list with flex: a (1, 0) one in 200 px makes the frame 200, layout_rooms4 flexWideHalf)
                let item = match flex_axis {
                    Some(E::X) => automatic == E::X || automatic == E::XY,
                    Some(E::Y) => automatic == E::Y || automatic == E::XY,
                    _ => false,
                };
                let (own_w, own_h) = (if item || boxed(E::X) { entry.w } else { 0.0 }, if item || boxed(E::Y) { entry.h } else { 0.0 });
                if x {
                    entry.w = lmax(self.list_item_extent(id, record, child, &entry, true), own_w);
                    entry.base_w = entry.w;
                } else if y {
                    entry.h = lmax(self.list_item_extent(id, record, child, &entry, false), own_h);
                    entry.base_h = entry.h;
                }
            }
            resolved.push(entry);
            text_boxes.push(text_box);
        }

        if !following.is_empty() {
            let own = record.asked.unwrap_or((0.0, 0.0));
            let (left, right, top, bottom) = self.padding(id, own.0, own.1);
            let least = (if auto_x { lmax(own.0 - left - right, 0.0) } else { basis_w }, if auto_y { lmax(own.1 - top - bottom, 0.0) } else { basis_h });
            self.shape_by_parent(id, record, layout, &items, &mut resolved, &following, least, (basis_w, basis_h), (auto_x, auto_y), measure);
        }

        let mut offsets = self.l.scratch.pairs.pop().unwrap_or_default();
        offsets.clear();
        offsets.resize(count, None);
        // (`offsets`: from the content origin in local units; `forced`: the child's own unscaled size; `centred`: placed by
        // its centre with an AnchorPoint of 0.5, as a grid places its items)
        let mut forced = self.l.scratch.pairs.pop().unwrap_or_default();
        forced.clear();
        forced.resize(count, None);
        // (`cell`: a grid's cell; `stretches`: the axis across a flexible list)
        let (mut cell, mut stretches) = (None, None);
        let mut centred: Option<Vec<bool>> = None;
        let mut cell_rects: Option<Vec<Option<Cells>>> = None;
        // (the items measured again in the size their flex list gave them, by their place in `items`, and the size their
        // contents lay out in on its main axis)
        let mut inside: Vec<(usize, f64)> = Vec::new();
        // (the automatic items of a grid, by their place in `items`, and the cells their contents lay out in)
        let mut in_cells: Vec<(usize, (f64, f64))> = Vec::new();
        if layout.is_none() && let Some(cells) = &record.cells {
            // Cells of a UITableLayout row/column get the rects the table assigned them.
            for (index, &child) in items.iter().enumerate() {
                if let Some((_, cell)) = cells.iter().find(|(c, _)| *c == child) {
                    let child_scale = scale * resolved[index].own_scale;
                    offsets[index] = Some((cell[0] / scale, cell[1] / scale));
                    // (documented: a cell its UISizeConstraint keeps from filling the row or column aligns to the top left)
                    forced[index] = Some(self.apply_size_constraint(child, cell[2] / child_scale, cell[3] / child_scale));
                }
            }
        }
        if let Some(layout) = layout {
            // Flow: visible direct children, sorted
            let mut flow_index = self.l.scratch.indices.pop().unwrap_or_default();
            flow_index.clear();
            for (index, &child) in items.iter().enumerate() {
                if resolved[index].visible && self.parent(child) == Some(id) {
                    flow_index.push(index);
                }
            }
            self.sort_positions(layout, &items, &mut flow_index);
            // positions in `items` of the sorted flow
            let flow_positions = flow_index;
            let mut flow = self.l.take_vec();
            flow.extend(flow_positions.iter().map(|&index| items[index]));
            let layout_class = layout.class(self.state);
            let c = self.l.ids.c;
            let n = self.l.ids.n;
            if layout_class == c.UIGridLayout {
                let plan = self.grid_layout(layout, record, &flow, (basis_w, basis_h));
                // Measured: a UIScale'd grid item is its cell scaled about the cell centre (the centre placement).
                let mut by_centre = vec![false; count];
                for (flow_at, &position) in flow_positions.iter().enumerate() {
                    offsets[position] = Some(plan.centres[flow_at]);
                    forced[position] = Some(plan.sizes[flow_at]);
                    by_centre[position] = true;
                    // Measured (Studio 0.751, recording automation/client/rui_layout_odd3, Grows *Grid*): what an automatic item holds makes it
                    // larger than its cell, about the cell's centre; the others and the grid keep theirs. In a 90 x 70 cell one
                    // automatic on X around a (1, 15) box is 105 wide.
                    let (entry, child) = (resolved[position], items[position]);
                    if entry.is_automatic && entry.asked.is_some() && !self.is_text_object(child) {
                        let (w, h) = plan.sizes[flow_at];
                        let inner = self.place_child_resolved(child, record, w, h, Some(plan.centres[flow_at]), (0.5, 0.5), Some((w, h)), entry.own_scale, true, true);
                        let (held_x, held_y) = self.layout_children(child, &inner, true, None);
                        let (_, auto_x, auto_y) = self.automatic_axes(child);
                        forced[position] = Some((if auto_x { lmax(w, held_x) } else { w }, if auto_y { lmax(h, held_y) } else { h }));
                        in_cells.push((position, (w, h)));
                    }
                }
                in_cells.sort_unstable_by_key(|item| item.0);
                // Measured: invisible children get the cell size at the content origin (with their limits, rui_layout_cells Hid).
                for (index, &child) in items.iter().enumerate() {
                    if forced[index].is_none() && self.parent(child) == Some(id) {
                        forced[index] = Some(self.grid_item_size(child, plan.cell, basis_w, basis_h).0);
                        offsets[index] = Some((0.0, 0.0));
                    }
                }
                centred = Some(by_centre);
                cell = Some(plan.cell);
                // (a pseudo-instance keeps no computed property)
                if let (false, Some(layout)) = (measure, layout.instance()) {
                    self.answer_grid(layout, &plan, scale);
                }
                // (without items it counts nothing for an automatic frame, though its AbsoluteContentSize is a cell: Studio 0.751,
                // recording rui_screens_all, an automatic frame with 6 + 6 px of padding around an empty grid of 46 px cells is 12
                // high; a CellPadding below 0 is still taken off the no cells: one of -6 makes it 6 higher)
                (extent_x, extent_y) = if flow.is_empty() { (lmax(-plan.pad.0, 0.0), lmax(-plan.pad.1, 0.0)) } else { plan.extent };
            } else if layout_class == c.UIPageLayout {
                let mut page_sizes = Vec::with_capacity(flow.len());
                for &position in &flow_positions {
                    let child_scale = scale * resolved[position].own_scale;
                    page_sizes.push((resolved[position].w * child_scale, resolved[position].h * child_scale));
                }
                let (page_offsets, content_width, content_height) = self.page_layout(layout, record, &flow, &page_sizes);
                for (flow_at, &position) in flow_positions.iter().enumerate() {
                    offsets[position] = Some((page_offsets[flow_at].0 / scale, page_offsets[flow_at].1 / scale));
                }
                if let (false, Some(layout)) = (measure, layout.instance()) {
                    self.set_vector(layout, n.AbsoluteContentSize, content_width, content_height);
                    let current_page = n.CurrentPage;
                    if self.raw(layout, current_page).is_none() && !flow.is_empty() {
                        // (Layout.Writing: the invalidation hook ignores this write)
                        core::raw_set(self.state, self.reflection, self.hooks, layout, current_page, Value::Instance(flow[0]));
                    }
                }
                extent_x = content_width / scale;
                extent_y = content_height / scale;
            } else if layout_class == c.UITableLayout {
                let (table_offsets, table_sizes, table_w, table_h, table_cells) = self.table_layout(layout, record, &flow, content_w, content_h);
                let mut rects: Vec<Option<Cells>> = vec![None; count];
                for (flow_at, &position) in flow_positions.iter().enumerate() {
                    let child_scale = scale * resolved[position].own_scale;
                    offsets[position] = Some((table_offsets[flow_at].0 / scale, table_offsets[flow_at].1 / scale));
                    forced[position] = Some((table_sizes[flow_at].0 / child_scale, table_sizes[flow_at].1 / child_scale));
                    rects[position] = Some(table_cells[flow_at].clone());
                }
                // (an invisible row or column is as large as the table's container: Studio 0.751, recording
                // ui-layout/visible-in-layouts/2026-12-17, Table.R2 240 x 120)
                for (index, &child) in items.iter().enumerate() {
                    if forced[index].is_none() && self.parent(child) == Some(id) {
                        let own = resolved[index].own_scale;
                        forced[index] = Some((content_w / own, content_h / own));
                        offsets[index] = Some((0.0, 0.0));
                    }
                }
                cell_rects = Some(rects);
                if let (false, Some(layout)) = (measure, layout.instance()) {
                    self.set_vector(layout, n.AbsoluteContentSize, table_w, table_h);
                }
                extent_x = table_w / scale;
                extent_y = table_h / scale;
            } else {
                // Measured quirk (layout-probe-flexscale 72/72): in a flex list a UIScale'd item keeps
                // its unscaled cross-axis size, and along the list its UISizeConstraint limits the scaled one (layout_flexed2 limitScaled*).
                let flex_list = self.list_has_flex(id, layout);
                let horizontal_fill = self.code(styled::resolve(self.state, layout), n.FillDirection) == E::HORIZONTAL;
                stretches = flex_list.then_some(if horizontal_fill { E::Y } else { E::X });
                // Measured (Studio 0.751, recording automation/client/rui_layout_odd, Other): an item whose size along the list is a share of its
                // size across it (SizeConstraint) is measured there against the list's size across itself, at least the largest item's: a
                // (0.8, 0.8) one beside a 30 px high box counts 24 px in a row 25 px high, and is 20 there.
                let (relative, along) = if horizontal_fill { (E::RELATIVE_YY, record.measuring.is_some_and(|axes| axes.0)) } else { (E::RELATIVE_XX, record.measuring.is_some_and(|axes| axes.1)) };
                if measure && along && !flex_list && record.align_start.is_none()
                    && flow_positions.iter().any(|&position| !resolved[position].is_automatic && self.code(items[position], n.SizeConstraint) == relative)
                {
                    let across = |w: f64, h: f64| if horizontal_fill { h } else { w };
                    let own = match record.asked.filter(|_| record.measuring.is_some_and(|(x, y)| if horizontal_fill { y } else { x })) {
                        Some((w, h)) => across(w, h),
                        None => across(content_w, content_h),
                    };
                    let most = flow_positions.iter().fold(own, |most, &position| lmax(most, across(resolved[position].w, resolved[position].h) * resolved[position].own_scale));
                    for &position in &flow_positions {
                        let item = items[position];
                        if resolved[position].is_automatic || self.code(item, n.SizeConstraint) != relative {
                            continue;
                        }
                        let (w, h) = self.base_size(item, most, most);
                        let entry = &resolved[position];
                        let (w, h) = if horizontal_fill { (w, entry.h) } else { (entry.w, h) };
                        let (w, h) = self.apply_size_constraint(item, w, h);
                        let entry = &mut resolved[position];
                        (entry.w, entry.h) = (w, h);
                    }
                }
                // Measured (Studio 0.751, recording automation/client/rui_layout_flexed2/2026-12-28-101101-14e8db, ratioAuto*, ratioText*,
                // limitAuto*): a flexible list has an automatic item in the size its ratio or its limits give it, as one that isn't automatic,
                // and what it holds past that doesn't push it: around a 65 x 30 box one of ratio 1.5 is 45 x 30, and 180 x 120 stretched to 120.
                if flex_list {
                    for &position in &flow_positions {
                        let (item, entry) = (items[position], resolved[position]);
                        if !entry.is_automatic {
                            continue;
                        }
                        let ratio = self.aspect_ratio(item).is_some() && !self.aspect_scales_with_parent(item);
                        if ratio {
                            let fit = |(w, h): (f64, f64)| self.apply_aspect_ratio(item, w, h, basis_w, basis_h);
                            let own = fit((entry.base_w, entry.base_h));
                            let limited = self.apply_size_constraint(item, own.0, own.1);
                            let (w, h) = if limited == own { own } else { fit(limited) };
                            let entry = &mut resolved[position];
                            (entry.w, entry.h, entry.base_w, entry.base_h) = (w, h, w, h);
                            (entry.start_x, entry.start_y) = (None, None);
                        } else if self.has_size_constraint(item) {
                            let (w, h) = self.apply_size_constraint(item, entry.w, entry.h);
                            let entry = &mut resolved[position];
                            (entry.w, entry.h) = (w, h);
                        }
                    }
                }
                // Measured (Studio 0.751, recording automation/client/rui_layout_odd3, Grows): an automatic item takes the room its constraint
                // and its ratio leave it, though what it holds makes it larger: one of 185 x 99 and ratio 2.1575 that a 120 px box makes 120
                // high counts 85.75 there, and one with a MaxSize of 45 counts 45.
                let counted: Vec<(f64, f64)> = flow_positions.iter().map(|&position| {
                    let entry = &resolved[position];
                    // (one that follows the frame has its shape already: `shape_by_parent`)
                    if flex_list || !entry.is_automatic || (measure && following.iter().any(|(at, _)| *at == position)) {
                        return (entry.w, entry.h);
                    }
                    let (w, h) = self.apply_size_constraint(items[position], entry.w, entry.h);
                    let (w, h) = self.apply_aspect_ratio(items[position], w, h, basis_w, basis_h);
                    match entry.across {
                        Some(across) if horizontal_fill => (w, lmax(h, across)),
                        Some(across) => (lmax(w, across), h),
                        None => (w, h),
                    }
                }).collect();
                // (the items' sizes in this frame's local units, their own UIScale included)
                let mut local_sizes = std::mem::take(&mut self.l.list_scratch.sizes);
                local_sizes.clear();
                for (&position, &(counted_w, counted_h)) in flow_positions.iter().zip(&counted) {
                    let child_scale = resolved[position].own_scale;
                    let own = |value: f64| if child_scale == 1.0 { value } else { f32r(value * child_scale) };
                    let mut width = own(counted_w);
                    let mut height = own(counted_h);
                    if flex_list && child_scale != 1.0 {
                        let ((least, most), _) = self.flex_bounds(items[position], horizontal_fill);
                        let limited = |main: f64| if resolved[position].is_automatic { main } else { clamp(main, least, most) };
                        if horizontal_fill {
                            (width, height) = (limited(width), resolved[position].h);
                        } else {
                            (width, height) = (resolved[position].w, limited(height));
                        }
                    }
                    // (a flexible list has no items shorter than 0 along it: a (0, -20) one is 0 there, layout_fuzz1; across it -12.8 px
                    // stay)
                    if flex_list {
                        (width, height) = if horizontal_fill { (lmax(width, 0.0), height) } else { (width, lmax(height, 0.0)) };
                    }
                    local_sizes.push([width, height]);
                }
                let mut list_scratch = std::mem::take(&mut self.l.list_scratch.list);
                list_scratch.firsts.clear();
                list_scratch.shapes.clear();
                let shaped = |position: usize| self.aspect_ratio(items[position]).is_some_and(|_| !resolved[position].is_automatic || !self.aspect_scales_with_parent(items[position]));
                if flex_list && flow_positions.iter().any(|&position| shaped(position)) {
                    list_scratch.shapes.extend(flow_positions.iter().map(|&position| {
                        shaped(position).then(|| {
                            let entry = &resolved[position];
                            let (width, height) = if entry.is_automatic { (entry.w, entry.h) } else { self.base_size(items[position], basis_w, basis_h) };
                            if horizontal_fill { height } else { width }
                        })
                    }));
                }
                if !flexed.is_empty() {
                    let main = if horizontal_fill { 0 } else { 1 };
                    list_scratch.firsts.extend(flow_positions.iter().zip(&local_sizes).map(|(&position, size)| {
                        let entry = &resolved[position];
                        entry.first.map_or(size[main], |first| lmin(if entry.own_scale == 1.0 { first } else { f32r(first * entry.own_scale) }, size[main]))
                    }));
                }
                let mut list_offsets = std::mem::take(&mut self.l.list_scratch.offsets);
                let basis_axis = intrinsic.map(|(axis, _)| axis);
                let remeasure = |pass: &mut Self, index: usize, share: f64| {
                    let position = flow_positions[index];
                    let at = flexed.binary_search_by_key(&position, |item| item.0).ok()?;
                    let (_, automatic, mut args) = flexed[at];
                    let item = items[position];
                    if args.intrinsic.is_none() || !pass.measures_cross_fill(item, horizontal_fill) {
                        return None;
                    }
                    let entry = &mut resolved[position];
                    let room = share / entry.own_scale;
                    args.intrinsic = None;
                    if horizontal_fill { args.available = Some(room); } else { args.available_h = Some(room); }
                    let measured = pass.resolve_size_auto(item, automatic, args);
                    entry.grow = measured.grow;
                    Some((if horizontal_fill { measured.w } else { measured.h }) * entry.own_scale)
                };
                let (mut content_width, mut content_height) = self.list_layout(id, layout, record, basis_axis, &flow, &mut local_sizes, &mut list_offsets, &mut list_scratch, remeasure);
                // Measured (Studio 0.751, layout_shrink, layout_after, layout_items): an automatic item its list shrank or grew is
                // measured once more in the size it got. Across the list it takes the size it asks for there: text wrapped
                // in 130 px is 36 high, though 18 in the row's 300, and a 100 px wide label grown to 260 is 18 high, not
                // 54. What a plain item holds lays out in what that measure asks for along the list: in one 360 px wide a
                // (1, 20) box around a full-width label counts against the label's 400, so it is 420. The cells of a grid
                // in one that grew can push it past what it got: 385 of 360.
                let main = if horizontal_fill { 0 } else { 1 };
                let mut moved = false;
                if !flexed.is_empty() {
                    for (flow_at, &position) in flow_positions.iter().enumerate() {
                        let Ok(at) = flexed.binary_search_by_key(&position, |item| item.0) else { continue };
                        let (_, automatic, args) = flexed[at];
                        let entry = resolved[position];
                        if self.aspect_ratio(items[position]).is_some_and(|_| !self.aspect_scales_with_parent(items[position])) {
                            continue;
                        }
                        let given = local_sizes[flow_at][main] / entry.own_scale;
                        let measured = if horizontal_fill { entry.w } else { entry.h };
                        let shrank = given < measured - 1e-9;
                        let across = automatic == E::XY || automatic == if horizontal_fill { E::Y } else { E::X };
                        if !shrank && !(given > measured + 1e-9 && (across || entry.grids)) {
                            continue;
                        }
                        // (a container's room is in its own units here, a text object's in its parent's: see ComputeSize)
                        let room = Some(if self.is_text_object(items[position]) { given * entry.own_scale } else { given });
                        let (available, available_h) = if horizontal_fill { (room, args.available_h) } else { (args.available, room) };
                        let axis = if horizontal_fill { E::X } else { E::Y };
                        let again = self.resolve_size_auto(items[position], automatic, SizeArgs { given: Some((axis, given)), available, available_h, ..args });
                        let asked = if shrank && self.fills_across(items[position], horizontal_fill) {
                            let size = self.udim2(items[position], n.Size);
                            lmax(given, size[if horizontal_fill { 1 } else { 3 }])
                        } else if shrank || entry.grids { lmax(again.first.unwrap_or(given), given) } else { given };
                        inside.push((position, asked));
                        if !shrank && asked > given {
                            local_sizes[flow_at][main] = asked * entry.own_scale;
                            moved = true;
                        }
                        let (again_w, again_h) = self.apply_size_constraint(items[position], again.w, again.h);
                        let entry = &mut resolved[position];
                        if horizontal_fill {
                            moved |= entry.h != again_h;
                            (entry.h, entry.base_h) = (again_h, again.base_h);
                        } else {
                            moved |= entry.w != again_w;
                            (entry.w, entry.base_w) = (again_w, again.base_w);
                        }
                    }
                    inside.sort_unstable_by_key(|item| item.0);
                }
                if moved {
                    for (size, &position) in local_sizes.iter_mut().zip(&flow_positions) {
                        let entry = &resolved[position];
                        let cross = if horizontal_fill { entry.h } else { entry.w };
                        size[1 - main] = if flex_list || entry.own_scale == 1.0 { cross } else { f32r(cross * entry.own_scale) };
                    }
                    list_scratch.flexed = true;
                    (content_width, content_height) = self.list_layout(id, layout, record, basis_axis, &flow, &mut local_sizes, &mut list_offsets, &mut list_scratch, |_, _, _| None);
                    list_scratch.flexed = false;
                }
                self.l.list_scratch.list = list_scratch;
                for (flow_at, &position) in flow_positions.iter().enumerate() {
                    offsets[position] = Some(list_offsets[flow_at]);
                }
                // Measured: invisible children keep their size and sit at the content origin; in a
                // flex list they are 0 x 0 there (layout-probe-invisible2).
                for (index, &child) in items.iter().enumerate() {
                    if offsets[index].is_none() && self.parent(child) == Some(id) {
                        offsets[index] = Some((0.0, 0.0));
                        // (one with a UIFlexItem of its own too, in a list without flex: Studio 0.751, recording
                        // ui-layout/visible-in-layouts/2026-12-17, FlexGrowHidden.C1)
                        if flex_list || self.first_part_of(child, c.UIFlexItem).is_some() {
                            forced[index] = Some((0.0, 0.0));
                        }
                    }
                }
                for (flow_at, &position) in flow_positions.iter().enumerate() {
                    let child_scale = resolved[position].own_scale;
                    let size = local_sizes[flow_at];
                    if !flex_list && resolved[position].is_automatic {
                        continue;
                    }
                    let own = |value: f64| if child_scale == 1.0 { value } else { f32r(value * child_scale) };
                    if (size[0] - own(resolved[position].w)).abs() > 1e-9 || (size[1] - own(resolved[position].h)).abs() > 1e-9 {
                        forced[position] = Some((size[0] / child_scale, size[1] / child_scale));
                    }
                }
                self.l.list_scratch.sizes = local_sizes;
                self.l.list_scratch.offsets = list_offsets;
                if let (false, Some(layout)) = (measure, layout.instance()) {
                    self.set_vector(layout, n.AbsoluteContentSize, f32r(content_width * scale), f32r(content_height * scale));
                }
                extent_x = content_width;
                extent_y = content_height;
            }
            self.l.give_vec(flow);
            self.l.scratch.indices.push(flow_positions);
        }

        let has_layout = layout.is_some();
        for (index, &child) in items.iter().enumerate() {
            let entry = resolved[index];
            let (mut width, mut height) = (entry.w, entry.h);
            let forced_size = forced[index];
            if let Some(size) = forced_size {
                (width, height) = size;
            }
            let offset = offsets[index];
            let (mut base_w, mut base_h) = (entry.base_w, entry.base_h);
            if forced_size.is_some() {
                base_w = width;
                base_h = height;
            }
            if let Ok(at) = in_cells.binary_search_by_key(&index, |item| item.0) {
                (base_w, base_h) = in_cells[at].1;
            }
            let inside = inside.binary_search_by_key(&index, |item| item.0).ok().map(|at| inside[at].1);
            if let Some(inside) = inside {
                if flex_axis == Some(E::X) {
                    base_w = inside;
                } else {
                    base_h = inside;
                }
            }
            let by_centre = centred.as_ref().is_some_and(|centred| centred[index]);
            let mut child_record = self.place_child_resolved(
                child,
                record,
                width,
                height,
                offset,
                if by_centre { (0.5, 0.5) } else { (0.0, 0.0) },
                Some((base_w, base_h)),
                entry.own_scale,
                entry.is_automatic,
                entry.visible,
            );
            // Measured (Studio 0.751, recording automation/client/rui_layout_odd, Hidden wrap*): a hidden automatic item that such a list makes
            // 0 x 0 still lays out what it holds in the size it asks for, from where its padding leaves nothing: one that asks for 77 px with
            // 8 + 9 px of padding from -9 to 85.
            if forced_size == Some((0.0, 0.0)) && !entry.visible && entry.is_automatic && has_layout {
                let (_, auto_x, auto_y) = self.automatic_axes(child);
                let unit = child_record.scale;
                if auto_x {
                    child_record.content.w = f32r(child_record.content.w + entry.w * unit);
                    child_record.local_w = Opt::some(child_record.local_w.unwrap_or(0.0) + entry.w);
                }
                if auto_y {
                    child_record.content.h = f32r(child_record.content.h + entry.h * unit);
                    child_record.local_h = Opt::some(child_record.local_h.unwrap_or(0.0) + entry.h);
                }
            }
            if let Some((measure_w, measure_h)) = entry.measure {
                child_record.cold_mut().measure_w = Some(measure_w * child_record.scale);
                child_record.cold_mut().measure_h = Some(measure_h * child_record.scale);
            }
            // (what is automatic in such an item has the room the item got, not the one its contents asked for)
            if let Some(inside) = inside {
                if flex_axis == Some(E::X) && inside > width {
                    child_record.cold_mut().available = Some(child_record.content.w);
                    child_record.cold_mut().boxed = Some(E::X);
                } else if flex_axis == Some(E::Y) && inside > height {
                    child_record.cold_mut().available_h = Some(child_record.content.h);
                    child_record.cold_mut().boxed = Some(E::Y);
                }
            }
            // A flex item whose contents extended it still offers its stable size, up to
            // the space it actually got (auto_room: a 580 base extended to 620, then cut to 600).
            if flex_axis == Some(E::X) && entry.base_w < width && width <= entry.w {
                child_record.cold_mut().available = Some(entry.base_w * child_record.scale);
                child_record.cold_mut().boxed = Some(E::X);
            }
            if flex_axis == Some(E::Y) && entry.base_h < height && height <= entry.h {
                child_record.cold_mut().available_h = Some(entry.base_h * child_record.scale);
                child_record.cold_mut().boxed = Some(E::Y);
            }
            // (an aspect holder's children grow into the room its constraint leaves, after the measure too; an object that isn't
            // automatic has its room only in the Size it asked for)
            if let Some((grow_w, grow_h)) = entry.grow.filter(|_| entry.is_automatic || forced_size.is_none()) {
                if let Some(grow_w) = grow_w {
                    child_record.cold_mut().available = Some(grow_w * child_record.scale);
                }
                if let Some(grow_h) = grow_h {
                    child_record.cold_mut().available_h = Some(grow_h * child_record.scale);
                }
                if !entry.is_automatic && entry.asked.is_some() && self.class(child) != self.l.ids.c.ScrollingFrame {
                    let size = self.udim2(child, self.l.ids.n.Size);
                    let leaf = |part: f64, offset: f64, room: Option<f64>| room.filter(|room| part != 0.0 && *room < INF).map(|room| lmax(part * room + offset, 0.0));
                    let leaf = (leaf(size[0], size[1], grow_w), leaf(size[2], size[3], grow_h));
                    if leaf != (None, None) {
                        // Measured (Studio 0.751, recordings automation/client/rui_layout_odd2/2026-12-28-104245-9c7683, Size *deeper*,
                        // rui_layout_odd3, Deep*, and rui_layout_odd4, Below): what is automatic and holds nothing in a scaled box keeps what the
                        // first measure gave it there: in a (1, 0.8) box of 96.16 px, in a frame with 300 px of room, a (0.5, 0.6)
                        // label is 0.6 x 0.8 x 0.8 x 300 = 115.2 high.
                        child_record.cold_mut().leaf = Some(leaf);
                    }
                }
            }
            // (and its plain children size against the basis its constraint gives them)
            if let Some((basis_w, basis_h)) = entry.basis {
                child_record.set_cold(basis_w.map(|v| v * child_record.scale), |cold| &mut cold.size_w);
                child_record.set_cold(basis_h.map(|v| v * child_record.scale), |cold| &mut cold.size_h);
            }
            // (and its children start where its box puts them when the box is shorter than its padding, their Position's
            // scale resolving against the height basis too: a (0, 0.5) frame there is 10 + 0.5 x 50 down)
            if let Some(start) = entry.start_y {
                start_at(&mut child_record, start);
                if let Some((_, Some(basis_h))) = entry.basis {
                    child_record.cold_mut().local_sizing_h = Some(basis_h);
                    child_record.cold_mut().sizing_h = Some(f32r(basis_h * child_record.scale));
                }
            }
            if let Some(start) = entry.start_x {
                start_across(&mut child_record, start);
                if let Some((Some(basis_w), _)) = entry.basis {
                    child_record.cold_mut().local_sizing_w = Some(basis_w);
                    child_record.cold_mut().sizing_w = Some(f32r(basis_w * child_record.scale));
                }
            }
            if let Some(rects) = &cell_rects {
                child_record.set_cold(rects[index].clone(), |cold| &mut cold.cells);
            }
            // Measured (Studio 0.751, recordings automation/client/rui_layout_automatic/2026-12-28-100120-2e614a and
            // rui_layout_asked/2026-12-28-101100-96edeb): what is automatic in a grid's item, at any depth, has the whole cell for its room, less
            // the padding's offsets, though a constraint makes the item smaller: in a 105 x 80 cell that a ratio of 1 leaves 80 x 80 a (1, 1)
            // frame around a (1, 0.5) one is 105 wide. In an item its list shrank across itself it has what the item's Size asks for.
            // (and what a childless one is a share of is the cell too, not the item's own Size: rui_screens_all)
            if let Some(asked) = entry.asked {
                let unit = child_record.scale;
                let (asked_w, asked_h) = match cell.filter(|_| !entry.is_automatic && forced_size.is_some()) {
                    Some((w, h)) => (w / entry.own_scale, h / entry.own_scale),
                    None => asked,
                };
                if !entry.is_automatic && forced_size.is_some() {
                    let (left, right, top, bottom) = self.padding_offsets(child);
                    let (room_w, room_h) = match (cell, stretches) {
                        (Some((w, h)), _) => (Some(w / entry.own_scale), Some(h / entry.own_scale)),
                        (_, Some(E::X)) if asked_w > width => (Some(asked_w), None),
                        (_, Some(E::Y)) if asked_h > height => (None, Some(asked_h)),
                        _ => (None, None),
                    };
                    let mut whole = (None, None);
                    if let Some(room) = room_w.map(|w| lmax(w - left - right, 0.0) * unit).filter(|w| (w - child_record.content.w).abs() > 1e-3) {
                        child_record.cold_mut().available = Some(room);
                        whole.0 = Some(room / unit);
                    }
                    if let Some(room) = room_h.map(|h| lmax(h - top - bottom, 0.0) * unit).filter(|h| (h - child_record.content.h).abs() > 1e-3) {
                        child_record.cold_mut().available_h = Some(room);
                        whole.1 = Some(room / unit);
                    }
                    if whole != (None, None) {
                        child_record.cold_mut().whole = Some(whole);
                    }
                }
                let differs = |own: f64, size: f64, content: f64| lmax(own, content) != lmax(size, content);
                if entry.is_automatic || differs(asked_w, width, child_record.content.w / unit) || differs(asked_h, height, child_record.content.h / unit) {
                    child_record.cold_mut().asked = Some((asked_w, asked_h));
                }
            }

            // (beside a list too what a Folder holds counts where it ends up: 240 px of items and a box in a Folder 112 px below the frame's
            // edge make an automatic frame 352 high, recording rui_screens_all)
            if (!has_layout || self.parent(child) != Some(id)) && entry.visible {
                let right = (child_record.x + child_record.w - record.content.x) / scale;
                let bottom = (child_record.y + child_record.h - record.content.y) / scale;
                // (a grid counts on its own in a flex item: ComputeSize, `Below::EmptyGrids`)
                let grid = |axis: u8| intrinsic.is_some_and(|(main, _)| main == axis) && {
                    let (_, auto_x, auto_y) = self.automatic_axes(child);
                    !(if axis == E::X { auto_x } else { auto_y }) && self.is_grid(child)
                };
                // (`empty`: a container with a scaled width that is automatic on Y is as high as the room makes it, not as the
                // frame's own Size does, `extent_visit`)
                let across = |axis: u8| empty && entry.is_automatic && {
                    let (size, automatic) = (self.udim2(child, self.l.ids.n.Size), self.code(child, n_auto));
                    (if axis == E::X { automatic == E::X && size[2] != 0.0 } else { automatic == E::Y && size[0] != 0.0 })
                        && !self.is_text_object(child) && self.has_gui_children(child) && self.class(child) != self.l.ids.c.ScrollingFrame
                };
                // Measured (Studio 0.751, recordings automation/client/rui_layout_odd2/2026-12-28-104245-9c7683, Edge, and rui_layout_odd, Grown): a box with a
                // scaled size that holds something, hidden or not, counts in the first measure of an automatic frame by what it holds alone,
                // and by its own box once the frame has its size: a (1, 20) one in a frame of 180 px ends 200 wide with a box in it, and the
                // frame too, and 220 with nothing.
                let first = |axis: u8| measure && record.align_start.is_none() && canvas.is_none() && {
                    let (measured, sizing) = if axis == E::X { (0, record.sizing_w) } else { (1, record.sizing_h) };
                    record.measuring.is_some_and(|axes| [axes.0, axes.1][measured]) && sizing == Some(0.0)
                };
                // (not along the list of an automatic flex item, which counts both: a (1, 25) one around a (1, 0) label makes it 50, recording
                // automation/client/pin_tie/2026-12-27-102002-118d2b, heldOffsetPlain)
                let holding = |axis: u8| first(axis) && intrinsic.is_none_or(|(main, _)| main != axis) && {
                    let (_, auto_x, auto_y) = self.automatic_axes(child);
                    let size = self.udim2(child, self.l.ids.n.Size);
                    (if axis == E::X { !auto_x && size[0] != 0.0 } else { !auto_y && size[2] != 0.0 }) && self.has_gui_children(child)
                };
                if !grid(E::X) && !across(E::X) && !holding(E::X) {
                    extent_x = lmax(extent_x, right);
                }
                if !grid(E::Y) && !across(E::Y) && !holding(E::Y) {
                    extent_y = lmax(extent_y, bottom);
                }
                if let Some(text_h) = entry.text_down {
                    if first(E::Y) {
                        extent_y = lmax(extent_y, self.text_foot(child, text_h));
                    }
                    child_record.cold_mut().text_down = Some(text_h);
                }
            }

            if !measure {
                self.store(child, child_record, if forced_size.is_some() { None } else { text_boxes[index] });
            } else if let Some(collect) = collect.as_mut() {
                collect(self, child, &child_record);
            }
        }
        self.l.give_vec(items);
        self.l.scratch.resolved.push(resolved);
        self.l.scratch.boxes.push(text_boxes);
        self.l.scratch.pairs.push(offsets);
        self.l.scratch.pairs.push(forced);
        for folder in folders {
            let inner = if measure { Some(self.folder_record(record, canvas.is_some())) } else { None };
            let collect: Option<Collect> = match collect.as_mut() {
                Some(collect) => Some(&mut **collect),
                None => None,
            };
            let (x, y) = self.layout_children_with_basis(folder, inner.as_ref().unwrap_or(record), measure, collect, intrinsic);
            extent_x = lmax(extent_x, x);
            extent_y = lmax(extent_y, y);
        }
        (extent_x, extent_y)
    }

    // Records (incremental layout)

    /// Adds a laid-out child's record count to the object being laid out (`Record::count`)
    fn add_count(&mut self, count: u32) {
        if let Some(top) = self.l.count_stack.last_mut() {
            *top = top.saturating_add(count);
        }
    }

    /// Gives `record` a new version (and reports it changed) unless it shows the same as `old`;
    /// then the old record stays (stable identity) with the fields the comparison skips.
    fn version(&mut self, id: InstanceId, mut record: Record, old: Option<Record>) {
        if let Some(mut old) = old {
            if old.same_output(&record) {
                old.generation = record.generation;
                old.copy_place(&record);
                old.set_cold(record.canvas_place, |cold| &mut cold.canvas_place);
                old.set_cold(record.canvas_basis, |cold| &mut cold.canvas_basis);
                old.count = record.count;
                self.l.records.set(id, old);
                return;
            }
            if !old.same_hit_geometry(&record) {
                self.l.geometry_version += 1;
            }
        } else {
            self.l.geometry_version += 1;
        }
        self.l.record_version += 1;
        record.version = self.l.record_version;
        self.l.changed.insert(id);
        self.l.records.set(id, record);
    }

    fn bump(&mut self, id: InstanceId) {
        self.l.record_version += 1;
        self.l.geometry_version += 1;
        let version = self.l.record_version;
        if let Some(record) = self.l.records.get_mut(id) {
            record.version = version;
        }
        self.l.changed.insert(id);
    }

    /// Finishes a record that moved in place: computed properties, a new version, and the
    /// descendants moved along. `from_scroll` distinguishes scroll shifts from `store` same-shape moves.
    fn moved(&mut self, id: InstanceId, from_scroll: bool) {
        let Some(record) = self.l.records.get(id) else { return };
        if from_scroll {
            self.l.stats.scroll_moved += 1;
        }
        let (absolute_x, absolute_y) = absolute_position(record);
        let rotation = record.rotation;
        let n = self.l.ids.n;
        let n_rotation = n.AbsoluteRotation;
        self.set_absolute_position(id, absolute_x, absolute_y, None);
        self.set_number(id, n_rotation, rotation);
        self.bump(id);
        self.shift_children(id, from_scroll);
    }

    /// Re-places the children of a moved record in place from their stored placement terms.
    fn shift_children(&mut self, id: InstanceId, from_scroll: bool) {
        let Some(record) = self.l.records.get_mut(id) else { return };
        let (origin_x, origin_y) = if record.canvas_place.is_some() { locate_canvas(record) } else { (record.content.x, record.content.y) };
        let parent = ParentPlace::of(record);
        if self.state.dom.at(id).children.is_empty() {
            return;
        }
        let children = self.gui_children(id);
        for &child in &children {
            let visible = self.visible(child);
            let Some(child_record) = self.l.records.get_mut(child) else { continue };
            if child_record.place().is_some() {
                locate(child_record, origin_x, origin_y, parent, visible);
                if !from_scroll {
                    self.l.stats.moved += 1;
                }
                self.moved(child, from_scroll);
            }
        }
        self.l.give_vec(children);
    }

    /// Applies a ScrollingFrame's current CanvasPosition to its laid-out record (clamped to the
    /// limits of its last layout); returns whether the canvas moved, and whether its children must be laid out again.
    fn apply_scroll(&mut self, id: InstanceId) -> Scrolled {
        self.l.unmark_scrolled(id);
        let n = self.l.ids.n;
        let n_canvas_position = n.CanvasPosition;
        let limits = self.l.records.get(id).and_then(|r| r.scroll_max).unwrap_or([0.0, 0.0]);
        let position = self.vec2(id, n_canvas_position).unwrap_or((0.0, 0.0));
        // (a touch overscroll keeps its position past the range, input/touch.rs)
        let (scroll_x, scroll_y) = if self.l.overscroll.contains(&id) {
            position
        } else {
            (clamp(position.0, 0.0, limits[0]), clamp(position.1, 0.0, limits[1]))
        };
        if scroll_x != position.0 || scroll_y != position.1 {
            self.set_vector(id, n_canvas_position, scroll_x, scroll_y);
        }
        // (from the float32 CanvasPosition, as `layout_scrolling`)
        let dpi = self.l.pixel_scale;
        let (offset_x, offset_y) = (scroll_offset(scroll_x, dpi), scroll_offset(scroll_y, dpi));
        let Some(record) = self.l.records.get_mut(id) else { return Scrolled::No };
        let place = record.canvas_place.unwrap();
        let (moved_x, moved_y) = (canvas_offset(offset_x, record.scale), canvas_offset(offset_y, record.scale));
        if place[2] == moved_x && place[3] == moved_y {
            return Scrolled::No;
        }
        // Measured (fixtures/layout-canvas-rescroll.luau; a 0.747 client at 1x, 1.5x and 2x): a scroll written after the
        // layout gives every canvas child the rect it has when the scroll was there from the start, so a new offset that moves
        // the canvas basis (an ulp, in about a fifth of fractional offsets) re-sizes and re-places them; else they only move.
        let (old_x, old_y) = record.scroll_bars.as_ref().map_or((0.0, 0.0), |bars| (bars.scroll_x, bars.scroll_y));
        let scale = record.scale;
        let inputs = record.canvas_basis.unwrap_or([[f64::NAN, f64::NAN, 0.0, 0.0]; 2]);
        let moves = |[frame, canvas, start, end]: [f64; 4], old: f64, new: f64| {
            !canvas.is_nan() && old != new && canvas_basis(frame, old, canvas, start, end, scale) != canvas_basis(frame, new, canvas, start, end, scale)
        };
        let moves_basis = moves(inputs[0], old_x, offset_x) || moves(inputs[1], old_y, offset_y);
        let (content_x, content_y) = (content_offset(offset_x, inputs[0][2], scale), content_offset(offset_y, inputs[1][2], scale));
        record.cold_mut().canvas_place = Some([place[0], place[1], moved_x, moved_y, content_x, content_y]);
        if let Some(bars) = record.cold_mut().scroll_bars.as_mut() {
            bars.scroll_x = offset_x;
            bars.scroll_y = offset_y;
        }
        if moves_basis { Scrolled::Basis } else { Scrolled::Moved }
    }

    /// Lays a scrolled ScrollingFrame's canvas out again in place, its own record unchanged (a scroll that moved its canvas
    /// basis: `apply_scroll`), and counts what it laid out as the scroll's moved records whichever way the children change.
    fn relay_canvas(&mut self, id: InstanceId) {
        let Some(record) = self.l.records.get(id).cloned() else { return };
        let before = self.l.stats;
        let text_box = record.text_box.get();
        // (not stored at its stamp: `store` lays it and its children out instead of keeping them)
        self.l.stored_stamps.take(id);
        self.store(id, record, text_box);
        // (its scroll bars moved: a new version, as a shifted frame gets)
        self.bump(id);
        let after = self.l.stats;
        // (the frame itself is not moved by its scroll)
        let laid = (after.stored - before.stored) + (after.moved - before.moved) + (after.skipped - before.skipped);
        self.l.stats = before;
        self.l.stats.scroll_moved += laid.saturating_sub(1);
    }

    /// Applies the pending scrolls of the ScrollingFrames whose layout is otherwise current.
    pub(crate) fn process_scrolls(&mut self) {
        if self.l.scrolled.is_empty() {
            return;
        }
        // Profile: counted, and its time is layout time (Layout.ProfileTime), like a pass's
        crate::profile::count("scrollLayoutPasses", 1);
        let started = std::time::Instant::now();
        self.process_pending_scrolls();
        self.l.profile_time += super::elapsed(started);
    }

    fn process_pending_scrolls(&mut self) {
        let pending: Vec<InstanceId> = self.l.scrolled.clone();
        for id in pending {
            let before = self.l.stats.scroll_moved;
            let current = match self.l.records.get(id) {
                Some(record) => {
                    record.canvas_place.is_some()
                        && record.scroll_max.is_some()
                        && record.generation == self.l.generation
                        && self.l.stored_stamps.get(id).copied() == Some(self.l.stamps.get(id).copied().unwrap_or(0))
                }
                None => false,
            };
            if !current {
                self.l.unmark_scrolled(id);
                continue;
            }
            let scrolled = self.apply_scroll(id);
            if scrolled != Scrolled::No {
                if scrolled == Scrolled::Basis {
                    self.relay_canvas(id);
                } else {
                    self.bump(id);
                    self.shift_children(id, true);
                }
                let delta = self.l.stats.scroll_moved - before;
                if delta > 0 {
                    self.l.stats.scroll_passes += 1;
                }
            }
        }
    }

    /// Stores a record, writes computed properties, handles text / scrolling specifics, recurses.
    /// When nothing in the subtree changed since it was stored, an identical record is skipped and a
    /// moved one (SameShape) just moves the subtree. `text_box`: for AutomaticSize X text, the local
    /// width its text was measured in.
    pub(crate) fn store(&mut self, id: InstanceId, mut record: Record, text_box: Option<f64>) {
        record.text_box = (text_box).into();
        let stamp = self.l.stamps.get(id).copied().unwrap_or(0);
        let clean = match self.l.records.get(id) {
            Some(old) => self.l.stored_stamps.get(id).copied() == Some(stamp) && old.generation == self.l.generation,
            None => false,
        };
        if clean {
            let old = self.l.records.get(id).unwrap();
            if old.same_inputs(&record) {
                self.l.stats.skipped += 1;
                let count = old.count.max(1);
                self.add_count(count);
                cache_counts::hit(Cache::Records);
                return;
            }
            if old.same_shape(&record) {
                // Only moved: keep the record (and everything computed for it), take the new place.
                self.l.stats.moved += 1;
                self.add_count(old.count.max(1));
                cache_counts::hit(Cache::Records);
                self.l.stored_stamps.take(id);
                let kept = self.l.records.get_mut(id).unwrap();
                kept.x = record.x;
                kept.y = record.y;
                kept.content.x = record.content.x;
                kept.content.y = record.content.y;
                kept.set_cold(record.outer, |cold| &mut cold.outer);
                kept.set_cold(record.centre, |cold| &mut cold.centre);
                kept.set_cold(record.transform, |cold| &mut cold.transform);
                kept.rotation = record.rotation;
                kept.visible = record.visible;
                kept.copy_place(&record);
                self.moved(id, false);
                self.l.stored_stamps.set(id, stamp);
                return;
            }
        }

        self.l.stats.stored += 1;
        cache_counts::miss(Cache::Records);
        self.l.stored_stamps.take(id);
        let old = self.l.records.take(id);
        let n = self.l.ids.n;
        let (n_rotation, n_bounds, n_fits, n_auto) = (n.AbsoluteRotation, n.TextBounds, n.TextFits, n.AutomaticSize);
        let (absolute_x, absolute_y) = absolute_position(&record);
        self.set_absolute_position(id, absolute_x, absolute_y, old.as_ref().map(absolute_position));
        // Measured (the parity backlog's probe/r-interface-R100-LAYOUT-2 coregui_layout, a 0.747 client, a label made and its Text
        // written, in CoreGui and in the PlayerGui): an AutomaticSize text object's TextBounds changes before its
        // AbsoluteSize, its text laid out first; a fixed one's after
        let text_object = self.is_text_object(id);
        let text_first = text_object && {
            let automatic = self.code(id, n_auto);
            automatic != E::NONE && automatic != E::EMPTY
        };
        if !text_first {
            self.set_absolute_size(id, record.w, record.h);
        }
        self.set_number(id, n_rotation, record.rotation);

        if text_object {
            self.l.clear_pending_text(id);
            let mut info = None;
            if clean {
                // Same text inputs as last time: keep its layout.
                let old = old.as_ref().unwrap();
                if let Some(previous) = &old.text && old.content.w == record.content.w && old.content.h == record.content.h && old.scale == record.scale && old.text_box == text_box {
                    info = Some(previous.clone());
                }
            }
            let reused = info.is_some();
            let info = match info {
                Some(info) => info,
                None => {
                    self.l.stats.texts += 1;
                    if text_first {
                        self.l.measure_auto_text(id, self.parent(id));
                    }
                    // Measured (fixtures/layout-autotext-matrix.luau, a 0.747 client): a drawn label lays its text out in
                    // its content box, |W - padding| wide also where that is negative (a (1, -20) AutomaticSize Y label in
                    // a 0 px wide frame wraps at 20: TextBounds 15 x 80, where Studio's undrawn probe read the measure's
                    // one glyph per line).
                    let (text_w, text_h) = (record.content.w / record.scale, record.content.h / record.scale);
                    self.layout_text(id, text_box.unwrap_or(text_w), text_h, record.scale, false)
                }
            };
            // Measured (a clipped column of AutomaticSize cards, a 0.747 client): an AutomaticSize label wholly outside
            // its clip is not laid out for drawing and keeps the TextBounds of the AutomaticCanvasSize measure
            // (129.33 x 100, laid out 143 px wide in the padded canvas) where one any part of which shows reports
            // its 154 px box's (151.33 x 80), its centre in the window or not.
            let room = (record.content.w / record.scale, record.content.h / record.scale);
            let fresh = self.fresh_text(id, &info, room, record.scale);
            let mut bounds = fresh.map_or((info.absolute_x, info.absolute_y), |fresh| fresh.bounds);
            // (a tree held by nothing reports no TextBounds, as a client measures no text there: `unheld`; its text is laid out
            // as anywhere, so what that kept serves the tree once parented)
            if self.loose {
                bounds = (0.0, 0.0);
            }
            if let Some(apply) = self.l.carry_apply {
                let automatic = self.code(id, n_auto);
                if automatic != E::NONE && automatic != E::EMPTY && let Some(kept) = self.l.carry_maps[apply].get(&id) && !kept[4].is_nan() && (kept[4], kept[5]) != bounds && self.outside_clip(id, &record) {
                    bounds = (kept[4], kept[5]);
                }
            }
            // (a first read may not see a new layout's TextBounds yet: holds_text_bounds; the stored value stays for it)
            if (reused && !self.l.held_bounds.is_empty() && self.l.held_bounds.contains_key(&id)) || (!reused && !self.loose && holds_text_bounds(old.as_ref().and_then(|old| old.text.as_deref()), &info, self.l.pixel_scale) && self.text_bounds_may_hold(id, old.as_ref(), &record)) {
                self.l.held_bounds.insert(id, bounds);
            } else {
                if !self.l.held_bounds.is_empty() {
                    self.l.held_bounds.remove(&id);
                }
                self.set_vector(id, n_bounds, bounds.0, bounds.1);
            }
            let fits = !self.loose && self.text_fits(id, &info, fresh, room.0, room.1);
            self.set_bool(id, n_fits, fits);
            record.text = Some(info);
        }
        if text_first {
            self.set_absolute_size(id, record.w, record.h);
        }

        if self.class(id) == self.l.ids.c.ScrollingFrame {
            self.l.count_stack.push(0);
            self.layout_scrolling(id, &mut record);
            record.count = 1 + self.l.count_stack.pop().unwrap_or(0);
        } else if self.l.part_flags(self.state, id) & (F::GUI_OBJECT | F::FOLDER | F::UI_LAYOUT) != 0 {
            self.l.count_stack.push(0);
            self.l.open.push((id, [record.x, record.y, record.w, record.h], None, record.rotation));
            self.layout_children(id, &record, false, None);
            self.l.open.pop();
            record.count = 1 + self.l.count_stack.pop().unwrap_or(0);
        } else {
            record.count = 1;
        }
        self.add_count(record.count);

        self.version(id, record, old);
        // Recorded last with the stamp it was laid out for.
        self.l.stored_stamps.set(id, stamp);
    }

    /// ScrollingFrame: canvas size (incl. AutomaticCanvasSize), scroll bar insets, canvas position.
    fn layout_scrolling(&mut self, id: InstanceId, record: &mut Record) {
        self.l.unmark_scrolled(id);
        let n = self.l.ids.n;
        let scale = record.scale;
        let thickness_local = self.num(id, n.ScrollBarThickness).unwrap_or(12.0);
        let thickness = thickness_local * scale;
        // Measured (layout-probe-scrollborder): a visible bar takes its thickness plus
        // BorderSizePixel off the window.
        let border_local = lmax(self.num(id, n.BorderSizePixel).unwrap_or(0.0), 0.0);
        let border = border_local * scale;
        let gutter = thickness + border;
        let gutter_local = thickness_local + border_local;
        let canvas_size = self.udim2(id, n.CanvasSize);
        let direction = self.code(id, n.ScrollingDirection);
        let auto_canvas = self.code(id, n.AutomaticCanvasSize);
        let vertical_inset = self.code(id, n.VerticalScrollBarInset);
        let horizontal_inset = self.code(id, n.HorizontalScrollBarInset);
        let inset_x = vertical_inset != E::NONE && vertical_inset != E::EMPTY;
        let inset_y = horizontal_inset != E::NONE && horizontal_inset != E::EMPTY;
        // (documented: ScrollBarInset.Always insets the canvas "regardless of whether that scroll bar is showing". ScrollingEnabled
        // false changes nothing here: its "no scroll bars will be rendered" is about drawing, and the bars keep their room in the
        // layout. Studio 0.751, recording ui-layout/scrolling-disabled/2026-12-18-010304-c7fc35: a disabled 140 x 120 frame with
        // a 300 x 400 canvas and 12 px bars has a window of 128 x 108 under every ScrollBarInset, disabled before or after its
        // first frames, as an enabled one; a host leaves the bars undrawn.)
        let always_x = vertical_inset == E::ALWAYS;
        let always_y = horizontal_inset == E::ALWAYS;
        let left_bar = self.code(id, n.VerticalScrollBarPosition) == E::LEFT;
        let auto_x = auto_canvas == E::X || auto_canvas == E::XY;
        let auto_y = auto_canvas == E::Y || auto_canvas == E::XY;
        let n_canvas_position = n.CanvasPosition;
        let n_canvas = n.AbsoluteCanvasSize;
        let n_window = n.AbsoluteWindowSize;

        // Measured: CanvasSize scale is relative to the ScrollingFrame's parent content size;
        // offsets scale with UIScale and are truncated to whole px.
        let (frame_w, frame_h) = (record.w, record.h);
        let parent_w = record.parent_width.unwrap_or(frame_w);
        let parent_h = record.parent_height.unwrap_or(frame_h);
        // (in float32: fixtures/layout-f32-lists2.luau, a 0.747 client's AbsoluteCanvasSize under UIScale 0.885 and 1.3 is
        // f32(f32(1.7 x 849.6) + 9), 1453.31995)
        let raw_w = f32r(f32r(canvas_size[0] * parent_w) + scaled_offset(canvas_size[1], scale));
        let raw_h = f32r(f32r(canvas_size[2] * parent_h) + scaled_offset(canvas_size[3], scale));

        let has_flow = self.layout_object(id).is_some();

        let (mut content_w, mut content_h) = (raw_w, raw_h);
        let mut carried: Option<usize> = None;
        let (_, sizes_x, sizes_y) = self.automatic_axes(id);
        let (mut canvas_room_w, mut canvas_room_h) = (frame_w, frame_h);
        if auto_x || auto_y {
            // Measured (Studio 0.751, recordings scroll_insets*): an automatic canvas is measured once, before its bars are known.
            // Along an automatic axis `Always` takes the bar's thickness (not its border) off the room and adds it to the canvas. So
            // does `ScrollBar` where both axes are automatic; where the other isn't, it takes it off when the CanvasSize there is
            // larger than the frame, and adds it when that CanvasSize has a positive offset, 1 px or 200, whether or not the bar
            // shows in the end.
            let bar = |always: bool, inset: bool, other_auto: bool, larger: bool, offset: f64| {
                let taken = always || (inset && (other_auto || larger));
                let added = always || (inset && (other_auto || offset >= 1.0));
                (if taken { thickness } else { 0.0 }, if added { thickness } else { 0.0 })
            };
            // (the other axis has the frame less its bar for room, shown or not, however large its CanvasSize is)
            let (cut_w, added_w) = if auto_x {
                bar(always_x, inset_x, auto_y, raw_h > frame_h + 1e-6, canvas_size[3])
            } else {
                (if inset_x { gutter } else { 0.0 }, 0.0)
            };
            let (cut_h, added_h) = if auto_y {
                bar(always_y, inset_y, auto_x, raw_w > frame_w + 1e-6, canvas_size[1])
            } else {
                (if inset_y { gutter } else { 0.0 }, 0.0)
            };
            let (measure_w, measure_h) = (frame_w - cut_w, frame_h - cut_h);
            let (canvas_base_w, canvas_base_h) = (lmax(raw_w, measure_w), lmax(raw_h, measure_h));
            let (frame_left, frame_right, frame_top, frame_bottom) = self.padding(id, frame_w / scale, frame_h / scale);
            let (canvas_left, canvas_right, canvas_top, canvas_bottom) = self.padding(id, canvas_base_w / scale, canvas_base_h / scale);
            let (offset_left, offset_right, offset_top, offset_bottom) = self.padding_offsets(id);
            let mut probe = record.clone();
            probe.set_cold(None, |cold| &mut cold.sizing_w);
            probe.set_cold(None, |cold| &mut cold.sizing_h);
            probe.set_cold(None, |cold| &mut cold.available);
            probe.set_cold(None, |cold| &mut cold.available_h);
            probe.set_cold(None, |cold| &mut cold.measure_w);
            probe.set_cold(None, |cold| &mut cold.measure_h);
            probe.local_w = Opt::NONE;
            probe.local_h = Opt::NONE;
            probe.set_cold(None, |cold| &mut cold.local_sizing_w);
            probe.set_cold(None, |cold| &mut cold.local_sizing_h);
            probe.local_outer_w = Opt::NONE;
            probe.local_outer_h = Opt::NONE;
            probe.local_space_w = Opt::NONE;
            probe.local_space_h = Opt::NONE;
            // (what an automatic frame counts of its children, it counts here: containers by what they hold, a list's items across it
            // without their scaled sizes)
            probe.cold_mut().measuring = Some((auto_x, auto_y));
            let (pads_w, pads_h) = (
                if auto_x { frame_left + frame_right } else { canvas_left + canvas_right },
                if auto_y { frame_top + frame_bottom } else { canvas_top + canvas_bottom },
            );
            let (room_w, room_h) = (lmax(measure_w - pads_w * scale, 0.0), lmax(measure_h - pads_h * scale, 0.0));
            // Measured (round 9, layout-probe-autocanvas4/5/6, a leaderboard window): the
            // list Padding's scale resolves against the frame's own Size UDim applied to that
            // measure box, Size.Scale * box + Size.Offset (float32, local units), not against
            // the frame: a 0.912-scale frame 214.72 px high measures its 0.03 gaps against
            // 195.83 (canvas 323.499, the rows are still placed 6.44 apart). With an offset
            // Size this is the frame, as the earlier probes had it.
            let size = self.udim2(id, n.Size);
            let basis = |scale_part: f64, offset: f64, measured: f64| f32r(f32r(scale_part * f32r(measured / scale)) + offset) * scale;
            probe.set_cold(if auto_x { Some(basis(size[0], size[1], room_w)) } else { None }, |cold| &mut cold.gap_w);
            probe.set_cold(if auto_y { Some(basis(size[2], size[3], room_h)) } else { None }, |cold| &mut cold.gap_h);
            let (box_w, box_h);
            if has_flow {
                (box_w, box_h) = (room_w, room_h);
                probe.set_cold(if auto_x { Some(box_w) } else { None }, |cold| &mut cold.item_w);
                probe.set_cold(if auto_y { Some(box_h) } else { None }, |cold| &mut cold.item_h);
            } else {
                box_w = lmax(canvas_base_w - pads_w * scale, 0.0);
                box_h = lmax(canvas_base_h - pads_h * scale, 0.0);
                // Plain children size against the frame on both axes, whatever the canvas and its bars. Along an automatic axis their
                // scaled Position counts against the CanvasSize itself, 0 without one, and so does the box of one that holds children.
                let cold = probe.cold_mut();
                (cold.size_w, cold.size_h) = (Some(frame_w), Some(frame_h));
                (cold.item_w, cold.item_h) = (Some(if auto_x { raw_w } else { frame_w }), Some(if auto_y { raw_h } else { frame_h }));
                if auto_x {
                    (cold.sizing_w, cold.local_sizing_w) = (Some(raw_w), Some(raw_w / scale));
                }
                if auto_y {
                    (cold.sizing_h, cold.local_sizing_h) = (Some(raw_h), Some(raw_h / scale));
                }
            }
            // Measured (Studio 0.751, layout_canvas, layout_canvas_room): an automatic canvas has the frame less its padding for room,
            // whatever its content or CanvasSize: wrapped text automatic on Y in a 60 px window is three 18 px lines high, not
            // eight, at any place and depth (rich or unwrapped text has all of its lines), and in a 100 px wide one with a
            // 180 px CanvasSize it wraps in 100. The gaps of a list in an automatic frame there count against that room.
            // (in an automatic frame it is the room of the ScrollingFrame, a (0.5, 0) one 100 of 200 px though it ends up 60 wide:
            // layout_rooms_scaled canvasAuto; one with an automatic size has the room that was measured in, its padding off)
            let room = |available: Option<f64>, automatic: bool, measured: f64, cut: f64, pads: f64| match available.filter(|room| *room < INF) {
                Some(room) if automatic => room,
                Some(room) => lmax(room - cut - pads * scale, 0.0),
                None => lmax(measured - pads * scale, 0.0),
            };
            canvas_room_w = room(record.available, sizes_x, measure_w, cut_w, pads_w);
            canvas_room_h = room(record.available_h, sizes_y, measure_h, cut_h, pads_h);
            probe.cold_mut().available = Some(canvas_room_w);
            probe.cold_mut().available_h = Some(canvas_room_h);
            // Measured (Studio 0.751, recording automation/client/rui_layout_odd/2026-12-28-103713-94bb81, Grown ScrollingFrame*): in an automatic
            // frame the scaled children of the canvas count against that room as well, not against the size the ScrollingFrame ends up with: a
            // 0.9 high box in a (1, 1) one with 150 px of room makes the canvas 135 high, though the ScrollingFrame ends up 100 high.
            if auto_x && record.available.is_some_and(|room| room < INF) {
                probe.set_cold(Some(canvas_room_w), |cold| if has_flow { &mut cold.item_w } else { &mut cold.size_w });
            }
            if auto_y && record.available_h.is_some_and(|room| room < INF) {
                probe.set_cold(Some(canvas_room_h), |cold| if has_flow { &mut cold.item_h } else { &mut cold.size_h });
            }
            probe.content = Rect { x: 0.0, y: 0.0, w: box_w, h: box_h };
            // (kept per frame across passes: a memoized object's descendants are not measured again)
            let captured = match self.l.carry_stores.get(id) {
                Some(&index) => index,
                None => {
                    self.l.carry_maps.push(FxHashMap::default());
                    let index = self.l.carry_maps.len() - 1;
                    self.l.carry_stores.set(id, index);
                    index
                }
            };
            let outer_capture = self.l.carry_capture;
            self.l.carry_capture = Some(captured);
            let (mut extent_x, mut extent_y) = self.layout_children(id, &probe, true, None);
            self.l.carry_capture = None;
            if !has_flow {
                // (what the boxes in the canvas hold counts as in an automatic frame, in the room of the canvas)
                if auto_x {
                    probe.content.w = lmax(canvas_room_w, 0.0);
                }
                if auto_y {
                    probe.content.h = lmax(canvas_room_h, 0.0);
                }
                let content = probe.content;
                let cold = probe.cold_mut();
                if auto_x {
                    (cold.size_w, cold.item_w) = (Some(content.w), Some(content.w));
                }
                if auto_y {
                    (cold.size_h, cold.item_h) = (Some(content.h), Some(content.h));
                }
                let (deep_x, deep_y) = self.descendant_extent(id, &probe, auto_x, auto_y, (auto_x, auto_y), None);
                extent_x = lmax(extent_x, deep_x);
                extent_y = lmax(extent_y, deep_y);
            }
            self.l.carry_capture = outer_capture;
            carried = Some(captured);
            // Measured (Studio 0.747, layout-probe-autocanvas5 and constraint probes):
            // UISizeConstraint and UIAspectRatioConstraint on the ScrollingFrame constrain the
            // measured extent before UIPadding offsets and any inset scrollbar thickness are
            // added (ScaleWithParentSize clamps against the frame's own local box).
            let (extent_x, extent_y) = self.apply_size_constraint(id, extent_x, extent_y);
            let (extent_x, extent_y) = self.apply_aspect_ratio(id, extent_x, extent_y, frame_w / scale, frame_h / scale);
            if auto_x {
                content_w = lmax(raw_w, (extent_x + offset_left + offset_right) * scale + added_w);
            }
            if auto_y {
                content_h = lmax(raw_h, (extent_y + offset_top + offset_bottom) * scale + added_h);
            }
        }

        // Measured: bars are decided on the unclamped canvas (canvas > frame); a visible bar makes
        // the other axis need its bar when canvas >= frame - thickness (non-strict).
        let mut need_vertical = content_h > frame_h + 1e-6;
        let mut need_horizontal = content_w > frame_w + 1e-6;
        for _ in 0..2 {
            need_vertical = need_vertical || (need_horizontal && content_h >= frame_h - gutter - 1e-6);
            need_horizontal = need_horizontal || (need_vertical && content_w >= frame_w - gutter - 1e-6);
        }
        let show_vertical = need_vertical && direction != E::X;
        let show_horizontal = need_horizontal && direction != E::Y;
        let window_w = frame_w - if show_vertical { gutter } else { 0.0 };
        let window_h = frame_h - if show_horizontal { gutter } else { 0.0 };
        // Measured: the canvas is at least the frame, or the window on an inset axis (less the bar under Always, shown or not).
        let (inset_w, inset_h) = (if always_x { frame_w - gutter } else { window_w }, if always_y { frame_h - gutter } else { window_h });
        let canvas_w = lmax(content_w, if inset_x { inset_w } else { frame_w });
        let canvas_h = lmax(content_h, if inset_y { inset_h } else { frame_h });

        // Measured: an axis scrolls when its bar is needed; with a single ScrollingDirection the other
        // axis scrolls only when the canvas exceeds the frame itself.
        let scrollable_x = if direction == E::Y { content_w > frame_w + 1e-6 } else { need_horizontal };
        let scrollable_y = if direction == E::X { content_h > frame_h + 1e-6 } else { need_vertical };
        let max_x = if scrollable_x { lmax(canvas_w - window_w, 0.0) } else { 0.0 };
        let max_y = if scrollable_y { lmax(canvas_h - window_h, 0.0) } else { 0.0 };
        record.cold_mut().scroll_max = Some([max_x, max_y]);
        let position = self.vec2(id, n_canvas_position).unwrap_or((0.0, 0.0));
        // (a touch overscroll keeps its position past the range, input/touch.rs)
        let (scroll_x, scroll_y) = if self.l.overscroll.contains(&id) {
            position
        } else {
            (clamp(position.0, 0.0, max_x), clamp(position.1, 0.0, max_y))
        };
        if scroll_x != position.0 || scroll_y != position.1 {
            // (Layout.Writing: the invalidation hook ignores this write)
            self.set_vector(id, n_canvas_position, scroll_x, scroll_y);
        }

        // (the frame's own size in its local units, unless an automatic size grew it past the base it keeps there: what its
        // canvas children size against, canvas_basis)
        let grown = record.local_sizing_w.is_some();
        let local_frame_w = if grown { None } else { record.local_outer_w.get() }.unwrap_or(frame_w / scale);
        let local_frame_h = if grown { None } else { record.local_outer_h.get() }.unwrap_or(frame_h / scale);
        // Measured (the parity backlog's probe/r-interface-R100-LAYOUT-2 window sweep: 1,120 frames under UIScale 0.5 to 2 at fine steps
        // and random places, bars 1 to 24 px with borders, each plain, scrolled to its end and inset on either axis, a 0.747
        // client at 1x and 1.5x: 8,960 of 8,960 values; and fixtures/layout-canvas-basis, -basis2, -window.luau,
        // layout-f32-lists2.luau: 404 of 404): AbsoluteWindowSize reads back through the frame's far corner twice and never
        // follows the scroll: the frame's width as its far corner gives it back, Wr = f32(f32(x + W) - x), less the bar g =
        // f32(gutter x s) where it shows, then that window through its far corner again: f32(f32(x + f32(Wr - g)) - x).
        // Without a bar it is Wr; a window the bars leave negative reads as its size (layout-canvas-unparented.luau U_*:
        // 3 - 7 - 1 as 5; the clamp above keeps the sign, 11 + 5 = 16).
        let window_read = |x: f64, frame: f64, window: f64| {
            let read_frame = f32r(f32r(x + frame) - x);
            let bar = if window == frame { 0.0 } else { f32r(gutter_local * scale) };
            f32r(f32r(x + f32r(read_frame - bar)) - x).abs()
        };
        let (window_read_x, window_read_y) = (window_read(record.x, frame_w, window_w), window_read(record.y, frame_h, window_h));
        // Measured (fixtures/layout-f32-lists2.luau, layout-f32-lists.luau; a 0.747 client, 51 of 51 values): AbsoluteCanvasSize
        // reads back through the canvas's far corner from the frame's AbsolutePosition, f32(f32(x + canvas) - x) (1643 at
        // x = 543.20007 reads 1643.00012); on an inset axis whose canvas is the window it reads as the window (the window
        // sweep's inset frames: 2,240 of 2,240 equal).
        let canvas_read = |x: f64, canvas: f64, inset: bool, window: f64, window_read: f64| {
            if inset && canvas == window { window_read } else { f32r(f32r(x + canvas) - x) }
        };
        // (AbsoluteCanvasSize is written, and fires its Changed, before AbsoluteWindowSize, as a client fires them: measured in
        // a 0.747 rendered client, tools/parity/probes/ui_signals.luau's mount)
        self.set_vector(
            id,
            n_canvas,
            canvas_read(record.x, canvas_w, inset_x, window_w, window_read_x),
            canvas_read(record.y, canvas_h, inset_y, window_h, window_read_y),
        );
        self.set_vector(id, n_window, window_read_x, window_read_y);

        // Measured: the canvas offset is rounded to whole physical pixels (half up), from the float32 CanvasPosition (a
        // clamp to 444.99998 reads 445 and scrolls 668 device px at 1.5x, as 445 does: fixtures/layout-canvas-unparented.luau
        // cell_scaled_over). A left bar shifts the canvas only when the vertical axis is inset; the content clip always
        // excludes bars.
        let dpi = self.l.pixel_scale;
        let (offset_x, offset_y) = (scroll_offset(scroll_x, dpi), scroll_offset(scroll_y, dpi));
        let left_width = if left_bar && (show_vertical || always_x) { gutter } else { 0.0 };
        let canvas_shift = if inset_x { left_width } else { 0.0 };

        // Measured (layout-probe-autocanvas*): UIPadding scale resolves against the canvas, in local units (fixtures/
        // layout-canvas-padding.luau: f32(C x f32(1 / s)) fits 1,260 of 1,260 child sizes, C / s 1,258).
        let (pad_left, pad_right, pad_top, pad_bottom) = self.padding(id, local_units(canvas_w, scale), local_units(canvas_h, scale));
        let (content_x, content_y) = (content_offset(offset_x, pad_left, scale), content_offset(offset_y, pad_top, scale));
        record.cold_mut().canvas_place = Some([left_width, canvas_shift, canvas_offset(offset_x, scale), canvas_offset(offset_y, scale), content_x, content_y]);
        record.cold_mut().window = Some(Rect { x: 0.0, y: 0.0, w: window_w, h: window_h });
        record.cold_mut().canvas = Some(Rect { x: 0.0, y: 0.0, w: canvas_w, h: canvas_h });
        record.cold_mut().scroll_bars = Some(ScrollBars {
            vertical: show_vertical,
            horizontal: show_horizontal,
            thickness,
            border,
            scroll_x: offset_x,
            scroll_y: offset_y,
            left: left_bar,
        });
        let (origin_x, origin_y) = locate_canvas(record);

        let mut canvas_record = record.clone();
        canvas_record.set_cold(None, |cold| &mut cold.sizing_w);
        canvas_record.set_cold(None, |cold| &mut cold.sizing_h);
        // (below a scaled box, or one itself, in an automatic frame: the room of its canvas, less the bar where the canvas is the
        // window; Studio 0.751, layout_rooms_scaled canvas*)
        let canvas_room = |available: Option<f64>, canvas: f64, window: f64, frame: f64, pads: f64| {
            available.filter(|room| *room < INF).map(|room| lmax(room - if canvas == window { frame - window } else { 0.0 } - pads * scale, 0.0))
        };
        // Measured (Studio 0.751, tools/parity/probes/gui_grown_scroll.luau): one with an automatic size gives what its canvas holds the
        // larger of the CanvasSize and the room it was measured in itself, for a list's gaps, alike on X and on Y.
        let grown_room = |available: Option<f64>, canvas: f64, pads: f64| available.filter(|room| *room < INF).map(|room| lmax(room, canvas - pads * scale));
        let (room_x, room_y) = (
            if sizes_x { grown_room(record.available, raw_w, pad_left + pad_right) } else { canvas_room(record.available, canvas_w, inset_w, frame_w, pad_left + pad_right) },
            if sizes_y { grown_room(record.available_h, raw_h, pad_top + pad_bottom) } else { canvas_room(record.available_h, canvas_h, inset_h, frame_h, pad_top + pad_bottom) },
        );
        canvas_record.set_cold(room_x, |cold| &mut cold.available);
        canvas_record.set_cold(room_y, |cold| &mut cold.available_h);
        canvas_record.set_cold(None, |cold| &mut cold.measure_w);
        canvas_record.set_cold(None, |cold| &mut cold.measure_h);
        canvas_record.local_w = Opt::NONE;
        canvas_record.local_h = Opt::NONE;
        canvas_record.set_cold(None, |cold| &mut cold.local_sizing_w);
        canvas_record.set_cold(None, |cold| &mut cold.local_sizing_h);
        canvas_record.local_outer_w = Opt::NONE;
        canvas_record.local_outer_h = Opt::NONE;
        canvas_record.local_space_w = Opt::NONE;
        canvas_record.local_space_h = Opt::NONE;
        // Measured (round 9, layout-probe-autocanvas7): the final placement on an automatic axis uses
        // the frame even when that axis is inset (list gaps, item scale sizes, anchored children). So does an axis the frame itself
        // is automatic on, whatever its CanvasSize (gui_grown_scroll: half of a frame 200 px high with a 400 px canvas is 100).
        let (basis_w, basis_h) = (if sizes_x { frame_w } else { canvas_w }, if sizes_y { frame_h } else { canvas_h });
        canvas_record.content = Rect {
            x: origin_x,
            y: origin_y,
            w: if auto_x { frame_w } else { lmax(basis_w - (pad_left + pad_right) * scale, 0.0) },
            h: if auto_y { frame_h } else { lmax(basis_h - (pad_top + pad_bottom) * scale, 0.0) },
        };
        // (children of a canvas size against it in float32 local units, as the frame's size and scroll make it: canvas_basis)
        // Measured (the window sweep's inset frames, a 0.747 client at 1x and 1.5x: every (1, 0, 1, 0) child, 2,240 of 2,240): an
        // inset axis whose canvas is the window takes it in local units, the frame's local size less the gutter, f32(L - gutter)
        // (with a padding, not measured: the padding moves its insets as anywhere).
        let local_canvas = |inset: bool, canvas: f64, window: f64, frame: f64, local_frame: f64| {
            if inset && canvas == window && window != frame { f32r(local_frame - gutter_local) } else { local_units(canvas, scale) }
        };
        let canvas_local_w = if sizes_x { local_frame_w } else { local_canvas(inset_x, canvas_w, inset_w, frame_w, local_frame_w) };
        let canvas_local_h = if sizes_y { local_frame_h } else { local_canvas(inset_y, canvas_h, inset_h, frame_h, local_frame_h) };
        if !auto_x {
            canvas_record.local_w = Opt::some(canvas_basis(local_frame_w, offset_x, canvas_local_w, pad_left, pad_right, scale));
        }
        if !auto_y {
            canvas_record.local_h = Opt::some(canvas_basis(local_frame_h, offset_y, canvas_local_h, pad_top, pad_bottom, scale));
        }
        // (kept for a scroll made after this layout, which places the children from the new offset and lays them out again where it
        // moves the basis: apply_scroll)
        let basis_input = |auto: bool, frame: f64, canvas: f64, start: f64, end: f64| if auto { [frame, f64::NAN, start, end] } else { [frame, canvas, start, end] };
        record.cold_mut().canvas_basis = Some([
            basis_input(auto_x, local_frame_w, canvas_local_w, pad_left, pad_right),
            basis_input(auto_y, local_frame_h, canvas_local_h, pad_top, pad_bottom),
        ]);
        if auto_x || auto_y {
            let cold = canvas_record.cold_mut();
            if !has_flow {
                (cold.size_w, cold.size_h) = (Some(frame_w), Some(frame_h));
            }
            (cold.available, cold.available_h) = (Some(canvas_room_w), Some(canvas_room_h));
        }
        // Measured (round 3, a clipped list of AutomaticSize cards): the automatic sizes the canvas measure gave its
        // descendants stay for the final placement.
        let (outer_apply, outer_capture) = (self.l.carry_apply, self.l.carry_capture);
        self.l.carry_apply = carried;
        self.l.carry_capture = None;
        self.l.open.push((id, [record.x, record.y, record.w, record.h], record.window, record.rotation));
        self.layout_children(id, &canvas_record, false, None);
        self.l.open.pop();
        self.l.carry_apply = outer_apply;
        self.l.carry_capture = outer_capture;
    }

    /// Whether `id`'s box lies wholly outside the clip its ancestors give it (ClipsDescendants frames, scroll
    /// windows, CanvasGroups; export.rs `outside`), unturned and in no scrolled ScrollingFrame: the client does not
    /// lay such a label out for drawing.
    fn outside_clip(&self, id: InstanceId, record: &Record) -> bool {
        let n = self.l.ids.n;
        let c = self.l.ids.c;
        if record.rotation != 0.0 {
            return false;
        }
        let mut chain: Vec<InstanceId> = Vec::new();
        let mut at = self.parent(id);
        while let Some(ancestor) = at {
            if !self.is_a(ancestor, c.GuiObject) {
                break;
            }
            chain.push(ancestor);
            at = self.parent(ancestor);
        }
        let mut clip: Option<[f64; 4]> = None;
        for &ancestor in chain.iter().rev() {
            // (an ancestor whose children are being laid out has its record out of `records`)
            let open = self.l.open.iter().rev().find(|(open, ..)| *open == ancestor).map(|&(_, rect, window, rotation)| (rect, window, rotation));
            let Some((rect, window, rotation)) = open.or_else(|| self.l.records.get(ancestor).map(|r| ([r.x, r.y, r.w, r.h], r.window, r.rotation))) else {
                return false;
            };
            if rotation != 0.0 {
                return false;
            }
            if self.class(ancestor) == c.ScrollingFrame && let Some((x, y)) = self.vec2(ancestor, n.CanvasPosition) && (x != 0.0 || y != 0.0) {
                return false;
            }
            if self.is_true(ancestor, n.ClipsDescendants) || self.is_a(ancestor, c.CanvasGroup) {
                // (unturned: AbsolutePosition is the record's corner; a located scroll window is absolute)
                let rect = match window {
                    Some(window) => [window.x, window.y, window.w, window.h],
                    None => rect,
                };
                let (mut x1, mut y1, mut x2, mut y2) = (rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]);
                if let Some(outer) = clip {
                    x1 = x1.max(outer[0]);
                    y1 = y1.max(outer[1]);
                    x2 = x2.min(outer[0] + outer[2]);
                    y2 = y2.min(outer[1] + outer[3]);
                }
                clip = Some([f32r(x1), f32r(y1), f32r((x2 - x1).max(0.0)), f32r((y2 - y1).max(0.0))]);
            }
        }
        let Some(clip) = clip else { return false };
        if clip[2] <= 0.0 || clip[3] <= 0.0 {
            return true;
        }
        record.x + record.w <= clip[0] || record.x >= clip[0] + clip[2] || record.y + record.h <= clip[1] || record.y >= clip[1] + clip[3]
    }

    // Roots

    fn container(&self, id: InstanceId) -> Option<InstanceId> {
        let c = self.l.ids.c;
        let mut current = self.parent(id);
        while let Some(node) = current {
            let class = self.class(node);
            if class == c.PlayerGui || class == c.CoreGui || class == c.PluginGuiService || class == c.StarterGui || class == c.PluginGui || class == c.DockWidgetPluginGui {
                return Some(node);
            }
            current = self.parent(node);
        }
        None
    }

    pub(crate) fn is_displayed(&self, root: InstanceId) -> bool {
        match self.container(root) {
            None => false,
            Some(holder) => {
                if self.class(holder) == self.l.ids.c.StarterGui {
                    self.l.edit_mode
                } else {
                    true
                }
            }
        }
    }

    /// A BillboardGui root's AbsoluteSize as a client reads it at this device scale: round(scale x (studs x pixels per stud +
    /// offset)) / scale (r-object's gui-billboard-basics probes in a 0.747 client). Pixels per stud are those of its anchor's depth
    /// before the camera this frame (hit/world.rs Distances): Studio 0.751.630 reads a (4, 0, 2, 0) billboard 20.4 studs before
    /// a camera of FieldOfView 70 in a 1080 px high view at 151.333 x 75.333, (4, 10, 2, 20) at 161.333 x 95.333, and at 27.9
    /// studs 110.667 x 55.333 (ui-world/surface-billboard-values 2026-12-18-030431-eee538). One sized in studs with no such
    /// depth yet (before its first frame, behind the camera): None (it keeps 800 x 600).
    fn billboard_pixels(&self, root: InstanceId, class: ClassId) -> Option<[f64; 2]> {
        if class != self.l.ids.c.BillboardGui {
            return None;
        }
        // (a server's BillboardGui is 0 x 0, whatever its Size: measured in Roblox 0.747, one 200 x 50 in pixels on a part in
        // the Workspace, its 30 x 30 frame at (0.5, 3, 0, 4) 30 x 30 at (3, 4))
        if self.l.server {
            return Some([0.0, 0.0]);
        }
        let [x_scale, x_offset, y_scale, y_offset] = self.udim2(root, self.l.ids.n.Size);
        let per_stud = if x_scale != 0.0 || y_scale != 0.0 { self.l.billboard_scales.get(&root).copied()? } else { 0.0 };
        let dpi = self.l.pixel_scale.max(1e-6);
        Some([(x_scale, x_offset), (y_scale, y_offset)].map(|(studs, offset)| (((studs * per_stud + offset) * dpi).round() / dpi).max(0.0)))
    }

    /// The size of a SurfaceGui whose SizingMode is PixelsPerStud: the face it is on, in studs, times its PixelsPerStud
    /// (create.roblox.com/docs/reference/engine/enums/SurfaceGuiSizingMode: "Renders with a variable size based on
    /// SurfaceGui.PixelsPerStud and the SurfaceGui's size in studs"). The face is that of its Adornee, else of the part that holds
    /// it. None for one with a fixed size or on no part: its CanvasSize.
    fn face_pixels(&mut self, root: InstanceId) -> Option<(f64, f64)> {
        let (n, c) = (self.l.ids.n, self.l.ids.c);
        let sized = self.get(root, n.SizingMode).and_then(|mode| mode.as_enum()).is_some_and(|mode| Some(mode) == self.l.ids.pixels_per_stud);
        let part = if sized {
            let adornee = match self.get(root, n.Adornee) {
                Some(Value::Instance(id)) => Some(*id),
                _ => self.parent(root),
            };
            adornee.filter(|&id| self.state.dom.get(id).is_some_and(|held| self.reflection.class(held.class).is_a(c.BasePart)))
        } else {
            None
        };
        self.l.note_face(root, part);
        let Some(Value::Vector3(size)) = self.get(part?, n.Size) else { return None };
        let [x, y, z] = [size.x, size.y, size.z].map(f64::from);
        let face = self.get(root, n.Face).and_then(|face| face.as_enum());
        let [left, right, top, bottom] = self.l.ids.turned_faces;
        let (width, height) = if face.is_some() && (face == left || face == right) {
            (z, y)
        } else if face.is_some() && (face == top || face == bottom) {
            // (Z across, X down: a 4 x 2 x 6 part's Top and Bottom at 50 px a stud are 300 x 200, Studio 0.751.630,
            // ui-world/surface-billboard-values 2026-12-18-030431-eee538)
            (z, x)
        } else {
            (x, y)
        };
        let density = self.num(root, n.PixelsPerStud).unwrap_or(50.0);
        Some((width * density, height * density))
    }

    pub(crate) fn layout_root(&mut self, root: InstanceId) {
        let stamp = self.l.stamps.get(root).copied().unwrap_or(0);
        let class = self.class(root);
        let info = self.reflection.class(class);
        let c = self.l.ids.c;
        let n = self.l.ids.n;

        if info.is_a(c.ScreenGui) || info.is_a(c.LayerCollector) {
            let (x, y, width, height);
            // (a ScreenGui that is not displayed, in ReplicatedStorage or inside a frame there, reads the screen's size too:
            // measured in a 0.747 client, notes/layout.md "ScreenGuis inside GuiObjects")
            if class == c.ScreenGui && self.loose {
                // (held by nothing: 800 x 600, as a LayerCollector without a screen (`unheld`); one taken out of the DataModel
                // keeps the screen's rect its last layout there gave it, `Layout::kept_screen`)
                [x, y, width, height] = self.l.kept_screen(root).unwrap_or([0.0, 0.0, 800.0, 600.0]);
            } else if class == c.ScreenGui {
                let insets = self.get(root, n.ScreenInsets).map(|value| value.as_enum());
                let below_topbar = insets.is_none_or(|item| item == self.l.ids.core_ui_safe_insets);
                // (TopbarSafeInsets with Roblox's top bar shown: the band right of its buttons, the inset's height; measured
                // in a 0.747 client, r-object P9b and notes/interaction.md "Roblox's own GUI")
                let band = self.l.topbar_start.filter(|_| insets.is_some_and(|item| item.is_some() && item == self.l.ids.topbar_safe_insets));
                let inset = if below_topbar { self.l.top_inset } else { 0.0 };
                // (every area but None's is in the device safe area: Enum.ScreenInsets' docs)
                let whole = insets.is_some_and(|item| item.is_some() && item == self.l.ids.no_screen_insets);
                let [left, top, across, down] = if whole { [0.0, 0.0, self.l.viewport_width, self.l.viewport_height] } else { self.l.safe_area() };
                if let Some(start) = band {
                    x = left + start;
                    y = top;
                    width = (across - start).max(0.0);
                    height = self.l.top_inset;
                } else {
                    x = left;
                    y = top + inset;
                    width = across;
                    height = down - inset;
                }
            } else if class == c.DockWidgetPluginGui || class == c.PluginGui {
                // `--plugin` dock widgets (story.rs install_plugin): docked over the whole viewport
                x = 0.0;
                y = 0.0;
                width = self.l.viewport_width;
                height = self.l.viewport_height;
            } else if class == c.SurfaceGui {
                let canvas = self.face_pixels(root).or_else(|| self.vec2(root, n.CanvasSize)).unwrap_or((800.0, 600.0));
                x = 0.0;
                y = 0.0;
                width = canvas.0;
                height = canvas.1;
            } else if let Some([offset_width, offset_height]) = self.billboard_pixels(root, class) {
                x = 0.0;
                y = 0.0;
                width = offset_width;
                height = offset_height;
            } else {
                x = 0.0;
                y = 0.0;
                width = 800.0;
                height = 600.0;
            }
            // Measured (a 0.747 client through the sim, screen-uiscale probe: a UIScale 1.5 in a ScreenGui at 1600 x 1000): a
            // ScreenGui's UIScale scales its content about the ScreenGui's corner, which lays it out in a screen of its size
            // over the scale in float32: a 200 x 100 frame at (20, 30) reads 300 x 150 at (30, 45), a (0.25, 10) one centred
            // 415.00003 x 265 at 592.5, a wrapped AutomaticSize Y label's TextBounds 280 x 169.56 where unscaled it is
            // 189 x 113.04; the ScreenGui keeps the screen's AbsoluteSize, and a new Scale fires the label's TextBounds
            // Changed.
            let scale = if class == c.ScreenGui { self.own_scale(root) } else { 1.0 };
            let mut record = Record {
                x,
                y,
                w: width,
                h: height,
                rotation: 0.0,
                scale,
                content: Rect { x, y, w: width, h: height },
                visible: self.not_false(root, n.Enabled),
                generation: self.l.generation,
                ..Record::default()
            };
            if scale != 1.0 {
                // (a UIScale of 0 has no local units: its content collapses at the screen's own)
                let local = |value: f64| if scale > 0.0 && scale.is_finite() { local_units(value, scale) } else { value };
                record.local_w = Opt::some(local(width));
                record.local_h = Opt::some(local(height));
                record.local_space_w = Opt::some(local(width));
                record.local_space_h = Opt::some(local(height));
            }
            let old = self.l.records.take(root);
            // (a ScreenGui's first layout fires its AbsoluteSize's Changed, also on an 800 x 600 screen, the size it reads
            // before: measured in Roblox 0.747, a server and a headless playing client, tools/parity/probes/gui_server.luau)
            if old.is_none() && class == c.ScreenGui {
                core::raw_set_silent(self.state, self.reflection, root, n.AbsoluteSize, Value::Vector2(rbx_dom_weak::types::Vector2::new(0.0, 0.0)));
            }
            self.set_absolute_position(root, x, y, None);
            self.set_absolute_size(root, width, height);
            self.l.count_stack.push(0);
            self.layout_children(root, &record, false, None);
            record.count = 1 + self.l.count_stack.pop().unwrap_or(0);
            self.version(root, record, old);
            self.l.root_stamps.set(root, stamp);
            self.l.root_generations.set(root, self.l.generation);
            return;
        }

        if info.is_a(c.GuiObject) {
            let own = self.own_scale(root);
            let sized = self.resolve_size(root, SizeArgs {
                intrinsic: None,
                given: None,
                parent_w: 0.0,
                parent_h: 0.0,
                scale: own,
                available: None,
                measure_parent_w: None,
                measure_parent_h: None,
                available_h: None,
                room_w: None,
                room_h: None,
                gap_room: None,
                listed: (false, false),
                full_w: None,
                full_h: None,
            });
            let parent = Record { scale: 1.0, visible: true, generation: self.l.generation, ..Record::default() };
            // A GuiObject root sits at (0, 0) whatever its Position and AnchorPoint, held by nothing (`unheld`) as in the DataModel
            // with no LayerCollector above it. Measured in Roblox 0.747, a playing client and a server (tools/parity/probes/
            // gui_roots.luau): a 5 x 1 frame at (1, 2) in a Folder of the Workspace, in the Workspace, a Model, a part,
            // ReplicatedStorage or StarterGui reads 5 x 1 at (0, 0), one anchored at 0.5 too, and its descendants are laid out from
            // there. One that was laid out in a GUI sits where its last placement there put it (`Layout::kept_placement`).
            let (at, anchor) = self.l.kept_placement(root);
            let mut record = self.place_child(root, &parent, sized.w, sized.h, at, anchor, Some((sized.base_w, sized.base_h)));
            if let Some(start) = sized.start_y {
                start_at(&mut record, start);
                if let Some((_, Some(basis_h))) = sized.basis {
                    record.cold_mut().local_sizing_h = Some(basis_h);
                    record.cold_mut().sizing_h = Some(f32r(basis_h * record.scale));
                }
            }
            if let Some(start) = sized.start_x {
                start_across(&mut record, start);
                if let Some((Some(basis_w), _)) = sized.basis {
                    record.cold_mut().local_sizing_w = Some(basis_w);
                    record.cold_mut().sizing_w = Some(f32r(basis_w * record.scale));
                }
            }
            // Measured (fixtures/layout-canvas-unparented.luau U_*, a 0.747 client): a ScrollingFrame with no GUI above it
            // (unparented, or in a Folder of ReplicatedStorage) takes its CanvasSize's scale against its own size, not
            // against the empty parent its Size's scale reads (100 x 80 with a (2, 3) canvas is 200 x 240).
            record.parent_width = Opt::NONE;
            record.parent_height = Opt::NONE;
            self.store(root, record, sized.text_box);
        }
        self.l.root_stamps.set(root, stamp);
        self.l.root_generations.set(root, self.l.generation);
    }

    /// [`Layout::unheld`]
    pub(crate) fn unheld(&self, root: InstanceId) -> bool {
        self.l.unheld(self.state, self.reflection, root)
    }

    pub(crate) fn is_laid_out(&self, root: InstanceId) -> bool {
        self.l.root_generations.get(root).copied() == Some(self.l.generation)
            && self.l.root_stamps.get(root).copied() == Some(self.l.stamps.get(root).copied().unwrap_or(0))
    }

    pub(crate) fn run(&mut self, root: InstanceId) {
        crate::profile::count("layoutPasses", 1);
        let _scope = crate::microprofile::scope("Layout pass");
        let started = std::time::Instant::now();
        self.loose = self.unheld(root);
        self.l.count_stack.clear();
        self.layout_root(root);
        let elapsed = super::elapsed(started);
        self.l.stats.time += elapsed;
        self.l.profile_time += elapsed;
        self.l.stats.passes += 1;
    }

    /// StarterGui templates participate in frame layout without becoming displayed or hittable.
    /// gui_starter_signals: a disabled template updates only on read.
    pub(crate) fn frame_roots(&mut self, game: InstanceId, nested: &[InstanceId]) -> Vec<InstanceId> {
        let c = self.l.ids.c;
        let enabled = self.l.ids.n.Enabled;
        let mut roots = if self.l.server {
            let mut roots = self.l.server_roots(self.state);
            roots.retain(|&root| self.not_false(root, enabled) || !self.in_starter_gui(root));
            roots
        } else {
            // Measured (Studio 0.751, recording automation/client/rui_layout_parented2/2026-12-28-140447-3539e0): a player's disabled
            // ScreenGui is laid out by a read as well, not by the frame. A frame put in one hears nothing of its new place, and one
            // that was in one without being read sits at (0, 0) in a Folder, not at the place it never had.
            let mut roots = self.displayed_roots(game, nested);
            roots.retain(|&root| self.class(root) != c.ScreenGui || self.not_false(root, enabled));
            roots
        };
        let Some(index) = &self.state.layout_signals else { return roots };
        let start = roots.len();
        for &id in &index.objects {
            let Some(signals) = self.state.dom.get(id).and_then(|object| object.cold().signals.as_deref()) else { continue };
            let live = |signal| self.state.signals.has_handlers(signal);
            if !signals.event(K::Changed as NameId).is_some_and(live)
                && !index.properties.iter().any(|&name| signals.property(name).is_some_and(live))
            {
                continue;
            }
            let root = self.find_root(id);
            if self.class(root) == c.ScreenGui && self.in_starter_gui(root) && self.not_false(root, enabled) && !roots[..start].contains(&root) {
                roots.push(root);
            }
        }
        if roots.len() > start + 1 {
            roots[start..].sort_unstable_by_key(|&id| self.state.dom.at(id).serial);
            roots.dedup();
        }
        roots
    }

    fn in_starter_gui(&self, root: InstanceId) -> bool {
        self.container(root).is_some_and(|holder| self.class(holder) == self.l.ids.c.StarterGui)
    }

    /// DisplayedRoots: LayerCollectors under CoreGui / PluginGuiService / StarterGui (edit mode) / the players'
    /// PlayerGuis, and the displayed ones of `nested` (layers.rs `nested_screen_guis`: ScreenGuis inside GuiObjects, each a
    /// root of its own), by DisplayOrder then creation.
    pub(crate) fn displayed_roots(&self, game: InstanceId, nested: &[InstanceId]) -> Vec<InstanceId> {
        let c = self.l.ids.c;
        let mut result = Vec::new();
        fn collect(pass: &Pass, holder: InstanceId, out: &mut Vec<InstanceId>) {
            for &child in &pass.state.dom.at(holder).children {
                if pass.is_a(child, pass.l.ids.c.LayerCollector) {
                    out.push(child);
                } else if pass.class(child) == pass.l.ids.c.Folder {
                    collect(pass, child, out);
                }
            }
        }
        for &child in &self.state.dom.at(game).children {
            let class = self.class(child);
            if class == c.CoreGui || class == c.PluginGuiService || (class == c.StarterGui && self.l.edit_mode) {
                collect(self, child, &mut result);
            } else if class == c.Players {
                for &player in &self.state.dom.at(child).children {
                    for &holder in &self.state.dom.at(player).children {
                        if self.class(holder) == c.PlayerGui {
                            collect(self, holder, &mut result);
                        }
                    }
                }
            }
        }
        for &id in nested {
            if self.state.dom.get(id).is_some() && !result.contains(&id) && self.is_displayed(id) {
                result.push(id);
            }
        }
        let order = self.l.ids.n.DisplayOrder;
        result.sort_by(|a, b| {
            let order_a = self.num(*a, order).unwrap_or(0.0);
            let order_b = self.num(*b, order).unwrap_or(0.0);
            if order_a != order_b {
                if order_a < order_b {
                    return std::cmp::Ordering::Less;
                }
                if order_b < order_a {
                    return std::cmp::Ordering::Greater;
                }
            }
            self.state.dom.at(*a).serial.cmp(&self.state.dom.at(*b).serial)
        });
        result
    }

    /// `Layout.Pages`: pages of a UIPageLayout in order.
    pub(crate) fn pages(&mut self, layout: InstanceId) -> Vec<InstanceId> {
        let Some(parent) = self.parent(layout) else { return Vec::new() };
        self.page_list(parent, Part::Instance(layout))
    }

    /// The pages `layout` (a UIPageLayout of `parent`, real or pseudo) lays out, in order
    fn page_list(&mut self, parent: InstanceId, layout: Part) -> Vec<InstanceId> {
        let children = self.gui_children(parent);
        let mut pages: Vec<InstanceId> = children.iter().copied().filter(|&child| self.visible(child) && self.parent(child) == Some(parent)).collect();
        self.l.give_vec(children);
        self.sort_items(layout, &mut pages);
        pages
    }

    /// A UIPageLayout's current page: its CurrentPage, a pseudo-instance's the page the wheel turned it to (none: the first)
    fn current_page(&self, layout: Part) -> Option<InstanceId> {
        match layout {
            Part::Instance(id) => self.get(id, self.l.ids.n.CurrentPage).and_then(Value::as_instance),
            Part::Pseudo(of, _) => self.l.pseudo_pages.get(&of).copied(),
        }
    }

    /// The page the wheel turns `owner`'s UIPageLayout (its layout object, real or pseudo) to, `step` pages on (1 the next, -1
    /// the one before; past either end only when Circular): None when it has none, Some(None) when the page stays
    /// (ScrollWheelInputEnabled false, an end)
    pub(crate) fn wheel_page(&mut self, owner: InstanceId, step: i64) -> Option<Option<(Part, InstanceId)>> {
        let layout = self.layout_object(owner).filter(|layout| layout.class(self.state) == self.l.ids.c.UIPageLayout)?;
        let n = self.l.ids.n;
        let (wheel_off, circular) = {
            let layout_ref = styled::resolve(self.state, layout);
            (matches!(self.get(layout_ref, n.ScrollWheelInputEnabled), Some(Value::Bool(false))), matches!(self.get(layout_ref, n.Circular), Some(Value::Bool(true))))
        };
        if wheel_off {
            return Some(None);
        }
        let list = self.page_list(owner, layout);
        let current = self.current_page(layout);
        let index = list.iter().position(|&page| Some(page) == current).unwrap_or(0) as i64;
        let wanted = index + step;
        let target = if wanted >= 0 && (wanted as usize) < list.len() {
            list[wanted as usize]
        } else if circular && !list.is_empty() {
            if step > 0 { list[0] } else { list[list.len() - 1] }
        } else {
            return Some(None);
        };
        // (the page shown: CurrentPage, else the first)
        Some((list.get(index as usize) != Some(&target)).then_some((layout, target)))
    }

    /// `owner`'s own UIPageLayout, when it is the layout object
    pub(crate) fn page_layout_of(&mut self, owner: InstanceId) -> Option<InstanceId> {
        self.layout_object(owner).filter(|layout| layout.class(self.state) == self.l.ids.c.UIPageLayout)?.instance()
    }

    /// The pages of `layout` whose rects meet their container's, as they were last laid out
    pub(crate) fn pages_shown(&mut self, layout: InstanceId) -> Vec<InstanceId> {
        let Some(parent) = self.parent(layout) else { return Vec::new() };
        let Some(view) = self.l.records.get(parent).map(|r| [r.x, r.y, r.x + r.w, r.y + r.h]) else { return Vec::new() };
        const SLACK: f64 = 0.01;
        let mut pages = self.pages(layout);
        pages.retain(|&page| {
            self.l.records.get(page).is_some_and(|r| {
                r.x + r.w > view[0] + SLACK && r.y + r.h > view[1] + SLACK && r.x < view[2] - SLACK && r.y < view[3] - SLACK
            })
        });
        pages
    }

    /// ClampCanvasPosition's clamp (after the frame was laid out).
    pub(crate) fn clamp_canvas(&self, id: InstanceId, x: f64, y: f64) -> Option<(f64, f64)> {
        let limits = self.l.records.get(id)?.scroll_max?;
        Some((clamp(x, 0.0, limits[0]), clamp(y, 0.0, limits[1])))
    }

    pub(crate) fn find_root(&self, id: InstanceId) -> InstanceId {
        self.l.find_root(self.state, self.reflection, id)
    }
}
