//! What the crate `gui` has of `styles::resolve`, which itself is in `gui`

use super::*;

/// Methods of `PassScratch` that need what only this crate and those above it have
pub(crate) trait PassScratchInGui: ::core::marker::Sized {
    /// The pseudo classes an element of `class` takes, looked up once per class
    fn takes(&mut self, reflection: &Reflection, class: ClassId) -> u16;
}

impl PassScratchInGui for PassScratch {
    #[inline]
    fn takes(&mut self, reflection: &Reflection, class: ClassId) -> u16 {
        let at = class as usize;
        if let Some(&bits) = self.takes.get(at)
            && bits != u16::MAX
        {
            return bits;
        }
        if self.takes.len() <= at {
            self.takes.resize(reflection.classes.len().max(at + 1), u16::MAX);
        }
        let bits = super::super::pseudo::takes(reflection, class);
        self.takes[at] = bits;
        bits
    }
}
