//! What the crate `kinds` has of `services::query`, which itself is in `services`

use crate::ClassId;
use std::sync::OnceLock;

#[derive(Debug)]
#[doc(hidden)]
pub struct ClassFilter {
    #[doc(hidden)]
    pub name: String,
    /// First resolved `(reflection.unique(), class_id)`, misses included; other reflections fall back to `class_id`.
    #[doc(hidden)]
    pub resolved: OnceLock<(u64, Option<ClassId>)>,
}

#[derive(Debug, Default)]
#[doc(hidden)]
pub struct Compound {
    /// Every class filter must hold (a space between filters does not start a new step: "Part Part" is one)
    #[doc(hidden)]
    pub classes: Vec<ClassFilter>,
    #[doc(hidden)]
    pub names: Vec<String>,
    #[doc(hidden)]
    pub tags: Vec<String>,
    #[doc(hidden)]
    pub properties: Vec<(String, bool, Option<String>)>,
    #[doc(hidden)]
    pub not: Vec<Vec<Selector>>,
    #[doc(hidden)]
    pub has: Vec<Vec<Selector>>,
}

#[derive(Debug)]
#[doc(hidden)]
pub struct Step {
    #[doc(hidden)]
    pub child_only: bool,
    #[doc(hidden)]
    pub compound: Compound,
}

#[derive(Debug)]
#[doc(hidden)]
pub struct Selector {
    #[doc(hidden)]
    pub steps: Vec<Step>,
    /// The most steps a match of it is in at once: it goes from the last step to the first, and from a step into the lists nested
    /// there. For one with no nested list, its steps.
    #[doc(hidden)]
    pub reach: usize,
}
