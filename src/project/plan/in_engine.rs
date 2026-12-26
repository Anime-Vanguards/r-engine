//! What the crate `engine` has of `project::plan`, which itself is in `engine`

use super::*;

/// Methods of `Texts` that need what only this crate and those above it have
pub(crate) trait TextsInEngine: ::core::marker::Sized {
    fn get(&mut self, plan: &ModelPlan, span: Span) -> Str;
}

impl TextsInEngine for Texts {
    fn get(&mut self, plan: &ModelPlan, span: Span) -> Str {
        // (an empty string starts where the next one does)
        let key = (span.start as u64) << 32 | span.len as u64;
        self.made.entry(key).or_insert_with(|| Str::new(plan.bytes(span))).clone()
    }
}
