//! What the crate `engine` has of `project::plan`, which itself is in `engine`

use super::*;

/// The strings an instantiation made of a plan's text, by span, and the values it made of the plan's
/// distinct values, by index (each made once).
#[derive(Default)]
pub struct Texts {
    #[doc(hidden)]
    pub made: FxHashMap<u64, Str>,
    #[doc(hidden)]
    pub values: Vec<Option<Value>>,
}

/// A reference to a node's instance: nil for a node an import never makes (a loose bundle's root).
#[doc(hidden)]
pub fn made_or_nil(id: InstanceId) -> Value {
    if id == UNMADE { Value::Nil } else { Value::Instance(id) }
}

impl Texts {
    pub(super) fn get(&mut self, plan: &ModelPlan, span: Span) -> Str {
        // (an empty string starts where the next one does)
        let key = (span.start as u64) << 32 | span.len as u64;
        self.made.entry(key).or_insert_with(|| Str::new(plan.bytes(span))).clone()
    }
}
