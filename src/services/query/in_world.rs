//! The `services::query` operations compiled in `r-engine-engine`.

use super::*;
use crate::scene::ClassId;
use crate::scene::Reflection;

thread_local! {
    pub static CLASS_LOOKUPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Whether `id` may be one of what `list` matches, by what the instance holds alone (the last step's classes, names and tags; its
/// property, attribute, :not() and :has() tests and the steps above it taken as passing)
#[doc(hidden)]
pub fn may_match(state: &crate::scene::State, reflection: &crate::scene::reflection::Reflection, id: InstanceId, list: &[Selector]) -> bool {
    let instance = state.dom.at(id);
    list.iter().any(|selector| {
        selector.steps.last().is_some_and(|step| {
            let compound = &step.compound;
            compound.classes.iter().all(|class| class.matches(reflection, instance.class))
                && compound.names.iter().all(|name| instance.name.as_bytes() == name.as_bytes())
                && compound.tags.iter().all(|tag| instance.cold().tags.iter().any(|held| held.as_bytes() == tag.as_bytes()))
        })
    })
}

/// Methods of `ClassFilter` that need what only this crate and those above it have
#[doc(hidden)]
pub trait ClassFilterInWorld: ::core::marker::Sized {
    fn lookup(&self, reflection: &Reflection) -> Option<ClassId>;
    fn matches(&self, reflection: &Reflection, class: ClassId) -> bool;
}

impl ClassFilterInWorld for ClassFilter {
    #[cold]
    #[inline(never)]
    fn lookup(&self, reflection: &Reflection) -> Option<ClassId> {
        CLASS_LOOKUPS.with(|n| n.set(n.get() + 1));
        reflection.class_id(&self.name)
    }

    #[inline]
    fn matches(&self, reflection: &Reflection, class: ClassId) -> bool {
        let unique = reflection.unique();
        let &(cached, id) = self.resolved.get_or_init(|| (unique, self.lookup(reflection)));
        let id = if cached == unique { id } else { self.lookup(reflection) };
        id.is_some_and(|ancestor| reflection.class(class).is_a(ancestor))
    }
}
