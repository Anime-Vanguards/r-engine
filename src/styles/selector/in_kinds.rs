//! What the crate `kinds` has of `styles::selector`, which itself is in `gui`

use super::*;
use std::borrow::Cow;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum Combinator {
    /// `>>`, or none: below the previous segment's element (the first segment: the scope root or below it)
    Descendant,
    /// `>`: a child of the previous segment's element (the first segment: the scope root or a child of it)
    Child,
    /// `::`: the pseudo-instance the previous segment's element has
    Pseudo,
}

/// One element's filters
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct Segment {
    #[doc(hidden)]
    pub combinator: Combinator,
    /// Written with its combinator (a nested rule's first segment then continues its parent's chain instead of merging into it)
    #[doc(hidden)]
    pub explicit: bool,
    #[doc(hidden)]
    pub class: Option<ClassId>,
    #[doc(hidden)]
    pub name: Option<Str>,
    #[doc(hidden)]
    pub tags: Vec<Str>,
    /// [`STATES`] bits: the element's GuiState must be each (two states match nothing)
    #[doc(hidden)]
    pub states: u8,
    #[doc(hidden)]
    pub queries: Vec<Str>,
}

impl Segment {
    #[doc(hidden)]
    pub fn new(combinator: Combinator, explicit: bool) -> Self {
        Segment { combinator, explicit, class: None, name: None, tags: Vec::new(), states: 0, queries: Vec::new() }
    }

    #[doc(hidden)]
    pub fn is_empty(&self) -> bool {
        self.class.is_none() && self.name.is_none() && self.tags.is_empty() && self.states == 0 && self.queries.is_empty()
    }
}

/// A chain of segments, the last the styled element (or its pseudo-instance)
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct Group {
    #[doc(hidden)]
    pub segments: Vec<Segment>,
}

impl Group {
    /// The segment that names the styled instance: the last, or the one before a pseudo-instance
    pub fn target(&self) -> Option<&Segment> {
        self.segments.iter().rev().find(|segment| segment.combinator != Combinator::Pseudo)
    }

    /// Whether the group styles a pseudo-instance (styles/pseudo.rs) rather than the matched instance
    pub fn pseudo(&self) -> bool {
        self.segments.last().is_some_and(|segment| segment.combinator == Combinator::Pseudo)
    }
}

/// A parsed (and, for a nested rule, composed) selector
#[derive(Clone, Debug, Default)]
#[doc(hidden)]
pub struct Selector {
    #[doc(hidden)]
    pub groups: Vec<Group>,
    /// The first error found (SelectorError), None for none
    #[doc(hidden)]
    pub error: Option<Cow<'static, str>>,
    /// No syntax error: the groups apply
    #[doc(hidden)]
    pub valid: bool,
    /// A group's element is only property comparators (`[Name=x]`): invalid as a rule's own selector, valid nested, merging
    /// nothing into its parent's element (`groups` holds it then)
    #[doc(hidden)]
    pub nested_only: bool,
}
