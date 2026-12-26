//! What the crate `kinds` has of `gui::layout::pass`, which itself is in `gui`



/// A UIListLayout line: its items `start..end` (positions in the flow), sizes along both axes.
#[doc(hidden)]
pub struct Line {
    #[doc(hidden)]
    pub start: usize,
    #[doc(hidden)]
    pub end: usize,
    #[doc(hidden)]
    pub main: f64,
    #[doc(hidden)]
    pub cross: f64,
    #[doc(hidden)]
    pub sum: f64,
    #[doc(hidden)]
    pub used: f64,
}

/// ListLayout's reused vectors.
#[derive(Default)]
#[doc(hidden)]
pub struct ListScratch {
    #[doc(hidden)]
    pub lines: Vec<Line>,
    #[doc(hidden)]
    pub mains: Vec<f64>,
    #[doc(hidden)]
    pub grow: Vec<f64>,
    #[doc(hidden)]
    pub shrink: Vec<f64>,
    #[doc(hidden)]
    pub crosses: Vec<f64>,
    #[doc(hidden)]
    pub limits: Vec<(f64, f64)>,
}

/// Reused vectors of the list branch of LayoutChildren (taken while in use: lists do not nest
/// within one LayoutChildren call's list step).
#[derive(Default)]
#[doc(hidden)]
pub struct ListVectors {
    #[doc(hidden)]
    pub list: ListScratch,
    #[doc(hidden)]
    pub sizes: Vec<[f64; 2]>,
    #[doc(hidden)]
    pub offsets: Vec<(f64, f64)>,
}

/// A child's resolved size in its parent's LayoutChildren.
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Resolved {
    #[doc(hidden)]
    pub w: f64,
    #[doc(hidden)]
    pub h: f64,
    #[doc(hidden)]
    pub base_w: f64,
    #[doc(hidden)]
    pub base_h: f64,
    #[doc(hidden)]
    pub own_scale: f64,
    #[doc(hidden)]
    pub is_automatic: bool,
    #[doc(hidden)]
    pub visible: bool,
    #[doc(hidden)]
    pub measure: Option<(f64, f64)>,
    #[doc(hidden)]
    pub grow: Option<(Option<f64>, Option<f64>)>,
    #[doc(hidden)]
    pub basis: Option<(Option<f64>, Option<f64>)>,
    #[doc(hidden)]
    pub start_y: Option<f64>,
}
