//! What the crate `kinds` has of `gui::layout::pages`, which itself is in `gui`

use super::*;
use crate::services::tween;

/// A UIPageLayout whose page changed, until it is at rest and its events are out
#[doc(hidden)]
pub struct PageTurn {
    #[doc(hidden)]
    pub layout: InstanceId,
    #[doc(hidden)]
    pub circular: bool,
    /// How many pages CurrentPage was ahead of the view when the turn began (negative: behind)
    #[doc(hidden)]
    pub ahead: f64,
    #[doc(hidden)]
    pub elapsed: f64,
    /// The length of the turn in seconds; 0 without animation
    #[doc(hidden)]
    pub time: f64,
    #[doc(hidden)]
    pub style: String,
    #[doc(hidden)]
    pub direction: String,
    /// The pages that were in view when last looked
    #[doc(hidden)]
    pub shown: Vec<InstanceId>,
}

impl PageTurn {
    pub fn moving(&self) -> bool {
        self.elapsed < self.time
    }

    /// How many pages CurrentPage is ahead of the view
    pub fn left(&self) -> f64 {
        if self.moving() { self.ahead * (1.0 - tween::ease(self.elapsed / self.time, &self.style, &self.direction)) } else { 0.0 }
    }
}
