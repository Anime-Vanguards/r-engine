//! The text the layout measures: what it reads of a text object ([`TextObject`]), what it needs back ([`TextMeasure`]),
//! and who lays the text out ([`TextLayouter`]).
//!
//! The layout asks one question of text: `LayoutText` (a TextLabel's, TextButton's or TextBox's text in a content box,
//! with TextWrapped, TextScaled, a UITextSizeConstraint, LineHeight and the automatic width it measures). r-engine answers it
//! with [`StudioText`], from the open font files' tables (crate::text_measure, the same tables as
//! TextService:GetTextSize): no font file is read at run time. A host that draws text lays it out with its fonts and gives its own
//! [`TextLayouter`] (`gui::set_text_layouter`, in its `Layer`, as it gives TextService's methods); what it laid out rides
//! along in [`TextMeasure::drawn`] for it to draw.

use std::{any::Any, rc::Rc};

use super::num::{f32r, lmax, next_f32};


/// A UITextSizeConstraint child's raw MinTextSize / MaxTextSize.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SizeConstraint {
    pub min_text_size: f64,
    pub max_text_size: f64,
}

/// Enum.TextTruncate as the layout passes it on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Truncate {
    #[default]
    None,
    AtEnd,
    SplitWord,
}

impl Truncate {
    /// Enum.TextTruncate item name ("AtEnd", "SplitWord"; anything else is none).
    pub fn from_name(name: &str) -> Truncate {
        match name {
            "AtEnd" => Truncate::AtEnd,
            "SplitWord" => Truncate::SplitWord,
            _ => Truncate::None,
        }
    }
}

/// Enum.TextDirection: the base direction a text's paragraphs are ordered in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TextDirection {
    /// Each paragraph's first strong directional character decides
    #[default]
    Auto,
    LeftToRight,
    RightToLeft,
}

impl TextDirection {
    /// The Enum.TextDirection item of this value (any other: Auto)
    pub fn from_value(value: f64) -> TextDirection {
        match value {
            1.0 => TextDirection::LeftToRight,
            2.0 => TextDirection::RightToLeft,
            _ => TextDirection::Auto,
        }
    }
}

/// The text properties of a TextLabel / TextButton / TextBox the layout reads.
#[derive(Clone, Copy, Debug)]
pub struct TextObject<'a> {
    /// DisplayText: Text, or PlaceholderText for an empty TextBox.
    pub text: &'a [u8],
    pub rich: bool,
    /// FontFace parts: family URI, weight (100-900), style ("normal" / "italic").
    pub family: &'a str,
    pub weight: f64,
    pub style: &'a str,
    pub wrapped: bool,
    pub scaled: bool,
    /// `TextSize` (14 when unset).
    pub text_size: f64,
    /// `LineHeight` (1 when unset).
    pub line_height: f64,
    pub truncate: Truncate,
    /// `TextDirection`: the order the text is drawn in (its lines and their sizes do not depend on it)
    pub direction: TextDirection,
    pub constraint: Option<SizeConstraint>,
    /// A TextBox laid out as plain text: wrap whitespace that does not fit starts the next line.
    pub box_wrap: bool,
    /// Content of a BillboardGui, or of one sent as a ScreenGui (gui::world): TextScaled text takes the billboard's rule.
    pub billboard: bool,
    /// `OpenTypeFeatures`: what the text is shaped with beside its font's own features
    pub features: super::features::Features,
}

/// `LayoutText`'s result as the layout reads it.
#[derive(Clone)]
pub struct TextMeasure {
    /// The TextSize actually used (TextScaled / constraints), unscaled.
    pub text_size: f64,
    /// DPI x UIScale.
    pub pixel_scale: f64,
    /// TextBounds in absolute (UIScale-multiplied) logical px, rounded up to whole logical px ([`text_bounds`]).
    pub absolute_x: f64,
    pub absolute_y: f64,
    /// Local (unscaled) bounds for automatic sizes, from the rounded TextBounds.
    pub bounds_x: f64,
    pub bounds_y: f64,
    /// Local (unscaled) bounds of the text as laid out, before the rounding: what TextFits compares with the box.
    pub fit_x: f64,
    pub fit_y: f64,
    /// Whether the text as laid out fits its box, the half of TextFits the layout gives.
    pub layout_fits: bool,
    /// The laid-out text's width in device px, before any conversion (TextBounds.X x DPI x UIScale).
    pub width: f64,
    /// Whether the text was laid out as rich text.
    pub rich: bool,
    /// The advance in device px of the last run of spaces or tabs on the text's last line (0 without one): a client's
    /// first TextBounds read after a new layout can be the old value when the change is exactly this (layout pass.rs
    /// `holds_text_bounds`).
    pub last_run: f64,
    /// Identifies the laid-out lines: two measures with the same non-zero key show the same text (a host's cached
    /// layout's address); 0 when the layouter keeps none, and then the numbers above are compared.
    pub key: usize,
    /// What the host's layouter laid out, for it to draw (None from [`StudioText`]).
    pub drawn: Option<Rc<dyn Any>>,
}

impl std::fmt::Debug for TextMeasure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextMeasure")
            .field("text_size", &self.text_size)
            .field("pixel_scale", &self.pixel_scale)
            .field("absolute", &(self.absolute_x, self.absolute_y))
            .field("bounds", &(self.bounds_x, self.bounds_y))
            .field("fit", &(self.fit_x, self.fit_y))
            .field("width", &self.width)
            .field("rich", &self.rich)
            .finish()
    }
}

impl TextMeasure {
    /// The host's own laid-out text, when its layouter laid this one out.
    pub fn drawn<T: 'static>(&self) -> Option<&T> {
        self.drawn.as_deref().and_then(|drawn| drawn.downcast_ref::<T>())
    }

    /// Whether `other` shows the same laid-out text at the same size (a record's text drawn as before).
    pub fn same_drawing(&self, other: &TextMeasure) -> bool {
        let lines = if self.key != 0 || other.key != 0 {
            self.key == other.key
        } else {
            self.width == other.width && self.absolute_x == other.absolute_x && self.absolute_y == other.absolute_y && self.rich == other.rich
        };
        lines && self.text_size == other.text_size && self.pixel_scale == other.pixel_scale
    }
}

/// TextBounds (and TextService's sizes) from the laid-out text's logical size: rounded up to a whole logical px.
/// Measured (a Roblox 0.747 client): every TextBounds is the unrounded value rounded up (1.5x: 480/480 labels at UIScale 0.625 .. 1.25, 2640/2640
/// Montserrat / FredokaOne values; 2x and 3x likewise; 1x is already whole), and AutomaticSize takes the rounded value;
/// line breaks, TextScaled's size and TextFits still use the unrounded one.
pub fn text_bounds(exact: f64) -> f64 {
    exact.ceil()
}

/// Local (unscaled) bounds under the UIScale `scale`: float32(bounds / UIScale), except that a whole number of px that would
/// come back below itself (float32(local x UIScale) < bounds) rounds up instead (measured, 54/54 such labels).
pub fn local_bounds(absolute: f64, scale: f64) -> f64 {
    if scale == 1.0 {
        return absolute;
    }
    let mut value = f32r(absolute / scale);
    if absolute == absolute.floor() && f32r(value * scale) < absolute {
        value = next_f32(value);
    }
    value
}

/// Largest candidate in [low, high] that fits (low when none does), for fitting sizes that form a prefix of the range. A
/// range without a finite end (high inf or NaN: a box or UIScale of 0 / NaN divided through) is not searched: low.
pub fn largest_fitting(low: f64, high: f64, mut fits: impl FnMut(f64) -> bool) -> f64 {
    if high <= low || fits(high) {
        return lmax(high, low);
    }
    let (mut good, mut bad) = (low - 1.0, high);
    while bad - good > 1.0 && bad - good < f64::INFINITY {
        let middle = ((good + bad) / 2.0).floor();
        if fits(middle) {
            good = middle;
        } else {
            bad = middle;
        }
    }
    lmax(good, low)
}

/// The text rich-text markup shows: the tags left out and the five escapes read (`&lt;` `&gt;` `&quot;` `&apos;`
/// `&amp;`). Markup that is not a tag (a `<` without its `>`) stays as it is.
#[doc(hidden)]
pub fn rich_content(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['<', '&']) {
        shown.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with('<') {
            match rest.find('>') {
                Some(end) => rest = &rest[end + 1..],
                None => {
                    shown.push_str(rest);
                    rest = "";
                }
            }
            continue;
        }
        let escape = [("&lt;", '<'), ("&gt;", '>'), ("&quot;", '"'), ("&apos;", '\''), ("&amp;", '&')].into_iter().find(|(name, _)| rest.starts_with(name));
        match escape {
            Some((name, character)) => {
                shown.push(character);
                rest = &rest[name.len()..];
            }
            None => {
                shown.push('&');
                rest = &rest[1..];
            }
        }
    }
    shown.push_str(rest);
    shown
}

/// A BillboardGui's TextScaled text in a box of `box_w` x `box_h` device px: its size at TextSize 100 (`at` a wrap width) and the
/// factor it is scaled by. It is laid out once at TextSize 100 and scaled by 0.99 of the largest factor at which it fits, wrapped at
/// the box's width over that factor, at most 1. TextBounds are that layout scaled, fractional at device scale 1. The fit and the factor
/// are float32 (126 sizes of ui-world/billboard-text-sizes-1x, to the bit). Measured in
/// Roblox 0.747 and 0.751 (r-interface recordings ui-world/billboard-text-aligned and -1x, 120 labels each: 267 x 100 at TextSize
/// 100 reads 71.3691 x 26.73 in a box 27 px high, 89.1 x 33.3708 in one 90 px wide, and 48 x 18, 60 x 23 at device scale 1.5).
#[doc(hidden)]
pub fn billboard_scaled(box_w: f64, box_h: f64, at: impl Fn(f64) -> (f64, f64)) -> Option<(f64, f64, f64)> {
    let fits = |(w, h): (f64, f64), k: f64| w * k <= box_w * (1.0 + 1e-12) && h * k <= box_h * (1.0 + 1e-12);
    let mut fitting = at(f64::INFINITY);
    if fitting.1.is_nan() || fitting.1 <= 0.0 {
        return None;
    }
    // (the larger the factor, the narrower the lines: the ones that fit run from 0 to the largest, no taller than one line's)
    let (mut low, mut high) = (0.0, box_h / fitting.1);
    let mut over = at(box_w / high);
    if fits(over, high) {
        fitting = over;
    } else {
        // (a layout goes by its wrap width in whole px: one between the two ends' is measured, theirs are known, so about 12 of these
        // 48 steps lay text out)
        let whole = |k: f64| crate::text_measure::wrap_width(box_w / k, 1.0);
        let (mut widest, mut narrowest) = (whole(low), whole(high));
        for _ in 0..48 {
            let middle = (low + high) / 2.0;
            let width = whole(middle);
            let size = if width == widest {
                fitting
            } else if width == narrowest {
                over
            } else {
                at(box_w / middle)
            };
            if fits(size, middle) { (low, widest, fitting) = (middle, width, size) } else { (high, narrowest, over) = (middle, width, size) }
        }
    }
    let fit = (box_h / fitting.1).min(if fitting.0 > 0.0 { box_w / fitting.0 } else { f64::INFINITY });
    Some((fitting.0, fitting.1, f32r(f32r(0.99) * f32r(fit)).min(1.0)))
}
