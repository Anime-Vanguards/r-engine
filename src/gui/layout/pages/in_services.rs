//! The `gui::layout::pages` operations compiled in `r-engine`.

use super::*;
use crate::behaviors::lua::none;
use crate::behaviors::lua::raise;
use crate::behaviors::services::Behaviors;
use crate::behaviors::services::MethodFn;
use std::rc::Rc;

pub(crate) fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let Some(class) = engine.reflection.class_id("UIPageLayout") else { return };
    let n = |name: &str| engine.reflection.name_id(name);
    // (the first page once laid out: Studio 0.751, recording ui-layout/page-layout/2026-12-17, read before any turn)
    if let Some(name) = n("CurrentPage") {
        behaviors.add_getter(class, name, super::super::install::lazy_parent(name));
    }
    if let Some(name) = n("JumpTo") {
        let jump: MethodFn = Rc::new(|_, engine, id, args| {
            ensure(engine, id);
            match args.instance(1).filter(|page| pages(engine, id).contains(page)) {
                Some(page) => turn_to(engine, id, page, None),
                None => return raise("UIPageLayout:JumpTo expects a page of the layout"),
            }
            Ok(none())
        });
        behaviors.add_method(class, name, jump);
    }
    if let Some(name) = n("JumpToIndex") {
        let jump: MethodFn = Rc::new(|_, engine, id, args| {
            let list = pages(engine, id);
            let index = args.number(1).unwrap_or(0.0);
            if !list.is_empty() && index.is_finite() {
                turn_to(engine, id, list[(index.trunc() as i64).rem_euclid(list.len() as i64) as usize], None);
            }
            Ok(none())
        });
        behaviors.add_method(class, name, jump);
    }
    for (member, by) in [("Next", 1), ("Previous", -1)] {
        let Some(name) = n(member) else { continue };
        let navigate: MethodFn = Rc::new(move |_, engine, id, _| {
            step(engine, id, by);
            Ok(none())
        });
        behaviors.add_method(class, name, navigate);
    }
}
