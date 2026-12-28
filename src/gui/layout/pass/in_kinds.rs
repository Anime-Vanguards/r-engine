//! What the crate `kinds` has of `gui::layout::pass`, which itself is in `gui`

/// What an automatic flex item counts of the containers below it that lay out their children, along its list's main
/// axis (`Pass::extent_visit`).
#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub enum Below {
    /// Neither those with a UIListLayout nor those with a UIGridLayout.
    Plain,
    /// Those with a UIListLayout without flex too.
    Lists,
    /// Those with a UIGridLayout too (inside a list that counts).
    All,
    /// Only those with a UIGridLayout, by their box and by what they hold.
    EmptyGrids,
    /// Only those with a UIGridLayout, by what they hold.
    Grids,
}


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
    /// The items' sizes along the list as their first measure gives them (`Sized::first`); empty when none has one
    #[doc(hidden)]
    pub firsts: Vec<f64>,
    /// The size across a flexible list that the own Size of each item with a UIAspectRatioConstraint asks for (none: it has no such
    /// constraint, or is automatic); empty when none has one
    #[doc(hidden)]
    pub shapes: Vec<Option<f64>>,
    /// Whether the items have their flexed sizes already
    #[doc(hidden)]
    pub flexed: bool,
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
    #[doc(hidden)]
    pub start_x: Option<f64>,
    /// What it counts across an automatic list where that is more than its constraints leave it; see LayoutChildren.
    #[doc(hidden)]
    pub across: Option<f64>,
    #[doc(hidden)]
    pub first: Option<f64>,
    #[doc(hidden)]
    pub grids: bool,
    /// What its own Size asks for before any constraint, of an object that holds children (`RecordCold::asked`)
    #[doc(hidden)]
    pub asked: Option<(f64, f64)>,
    /// How high its text counts for a frame automatic on Y (pass.rs `text_down`)
    #[doc(hidden)]
    pub text_down: Option<f64>,
}
