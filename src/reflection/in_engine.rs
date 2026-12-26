//! What the crate `engine` has of `reflection`, which itself is in `base`

use super::*;

/// Methods of `ClassInfo` that need what only this crate and those above it have
pub(crate) trait ClassInfoInEngine: ::core::marker::Sized {
    /// `props` of one of its instances without what a clone leaves out ([`crate::instance::UNSAVED`]).
    fn saved(&self, props: crate::dom::Props) -> crate::dom::Props;
}

impl ClassInfoInEngine for ClassInfo {
    fn saved(&self, mut props: crate::dom::Props) -> crate::dom::Props {
        if self.unsaved.iter().any(|&name| props.get(name).is_some()) {
            props.own_mut().retain(|(name, _)| !self.unsaved.contains(name));
        }
        props
    }
}
