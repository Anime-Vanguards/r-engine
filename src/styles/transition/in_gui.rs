//! What the crate `gui` has of `styles::transition`, which itself is in `engine`

use super::*;

/// The timing that moves property `name` of an instance of `class` matched by `rules` (in cascade order): the last that names
/// it, else the last default
pub(crate) fn pick<'a>(names: impl DoubleEndedIterator<Item = &'a Compiled> + Clone, target: impl Fn(NameId) -> Option<NameId>, name: NameId) -> Option<Timing> {
    for rule in names.clone().rev() {
        if let Some((_, timing)) = rule.named.iter().find(|(held, _)| target(*held) == Some(name)) {
            return *timing;
        }
    }
    names.rev().find_map(|rule| rule.default).flatten()
}
