//! What the crate `gui` has of `gui::layout`, which itself is in `engine`

use super::*;
use std::time::Instant;

/// A [`StickyKey`] as the object gives it, its text and family borrowed: what the kept key is compared with.
pub(crate) struct StickyProbe<'s> {
    pub text: &'s [u8],
    pub family: &'s [u8],
    pub weight: u64,
    pub italic: bool,
    pub text_size: Option<u64>,
    pub rich: bool,
    pub line_height: Option<u64>,
    pub features: crate::gui::features::Features,
    pub x_alignment: Option<u32>,
    pub direction: Option<u32>,
    pub scale: u64,
    pub pixel_scale: u64,
    pub constraint: Option<(Option<u64>, Option<u64>)>,
}

impl StickyProbe<'_> {
    /// Whether `key` is this key (`StickyKey`'s `==`, field by field)
    pub fn matches(&self, key: &StickyKey) -> bool {
        *self.text == *key.text
            && *self.family == *key.family
            && self.weight == key.weight
            && self.italic == key.italic
            && self.text_size == key.text_size
            && self.rich == key.rich
            && self.line_height == key.line_height
            && self.features == key.features
            && self.x_alignment == key.x_alignment
            && self.direction == key.direction
            && self.scale == key.scale
            && self.pixel_scale == key.pixel_scale
            && self.constraint == key.constraint
    }

    pub fn into_key(self) -> StickyKey {
        StickyKey {
            text: self.text.into(),
            family: self.family.into(),
            weight: self.weight,
            italic: self.italic,
            text_size: self.text_size,
            rich: self.rich,
            line_height: self.line_height,
            features: self.features,
            x_alignment: self.x_alignment,
            direction: self.direction,
            scale: self.scale,
            pixel_scale: self.pixel_scale,
            constraint: self.constraint,
        }
    }
}

/// Resolved per-instance layout churn record emitted per sequence frame for `r-interface cost`.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutChurnEntry {
    pub id: u64,
    pub name: String,
    pub path: String,
    pub class: String,
    pub sibling_index: u32,
    pub path_count: u32,
    pub pos: [f64; 2],
    pub stored: f64,
    pub ancestor_stored: f64,
    pub moved: f64,
    pub scroll_passes: u64,
    pub scroll_moved: u64,
}

pub(crate) fn elapsed(started: Instant) -> f64 {
    started.elapsed().as_secs_f64()
}

/// `Layout.ProfileTime`: seconds spent in layout passes so far (0 before install); None while a
/// pass holds the layout state.
pub fn profile_time(engine: &crate::Engine) -> Option<f64> {
    let guard = engine.layout().try_borrow().ok()?;
    Some(guard.as_ref().map_or(0.0, |layout| layout.profile_time))
}
