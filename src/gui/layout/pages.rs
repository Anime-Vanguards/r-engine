//! UIPageLayout's pages turning, from Roblox's documentation (classes/UIPageLayout), not measured: JumpTo, JumpToIndex, Next
//! and Previous set CurrentPage at once and, with Animated, the view moves to it over TweenTime along EasingStyle and
//! EasingDirection, with Circular the shorter way round the ends; PageEnter and PageLeave fire on the frame a page comes into
//! and leaves its container's rect, Stopped when a turn comes to rest without a new one, and not for a turn without animation.
//!
//! The layout places the pages by [`PageTurn::left`], how many pages the view is still from CurrentPage (pass.rs `page_layout`).

use std::rc::Rc;

use super::{install::pages_shown, mark_changed, pages};
use crate::{
    Engine, InstanceId, instance::fire_event, lua::instance::set_property, scheduler::{IdleHook, Phase}, value::Value,
};

#[doc(hidden)]
pub use r_engine_kinds::gui::layout::pages::in_kinds;
pub(crate) use in_kinds::PageTurn;

fn property(engine: &Engine, id: InstanceId, name: &str) -> Option<Value> {
    let name = engine.reflection.name_id(name)?;
    engine.state.borrow().dom.raw_get(id, name).cloned()
}

/// A boolean property, `default` while it was never written
pub(super) fn flag(engine: &Engine, id: InstanceId, name: &str, default: bool) -> bool {
    match property(engine, id, name) {
        Some(Value::Bool(on)) => on,
        _ => default,
    }
}

fn item(engine: &Engine, id: InstanceId, name: &str, default: &str) -> String {
    match property(engine, id, name) {
        Some(Value::EnumItem(item)) => engine.reflection.enum_item_info(item).name.to_string(),
        _ => default.to_string(),
    }
}

/// Lays out the pages of `layout`, its siblings
#[doc(hidden)]
pub fn ensure(engine: &Engine, layout: InstanceId) {
    let parent = engine.state.borrow().dom.get(layout).and_then(|instance| instance.parent);
    if let Some(parent) = parent {
        super::ensure(engine, parent);
    }
}

fn index_of(list: &[InstanceId], page: Option<InstanceId>) -> usize {
    list.iter().position(|&other| Some(other) == page).unwrap_or(0)
}

/// Turns `layout` to `page`. `step`: the way a Next (1) or Previous (-1) goes, also where the other way round is as short
#[doc(hidden)]
pub fn turn_to(engine: &Engine, layout: InstanceId, page: InstanceId, step: Option<i64>) {
    let Some(current_page) = engine.reflection.name_id("CurrentPage") else { return };
    ensure(engine, layout);
    let list = pages(engine, layout);
    let old = property(engine, layout, "CurrentPage").and_then(|value| value.as_instance()).or(list.first().copied());
    if old == Some(page) {
        return;
    }
    let shown = pages_shown(engine, layout);
    let circular = flag(engine, layout, "Circular", false);
    let time = match property(engine, layout, "TweenTime").and_then(|value| value.as_number()) {
        _ if !flag(engine, layout, "Animated", true) => 0.0,
        Some(time) => time,
        None => 1.0,
    };
    let (style, direction) = (item(engine, layout, "EasingStyle", "Back"), item(engine, layout, "EasingDirection", "Out"));
    set_property(engine, layout, current_page, Value::Instance(page));
    {
        let Ok(mut guard) = engine.layout().try_borrow_mut() else { return };
        let Some(state) = guard.as_mut() else { return };
        let before = state.page_turns.iter().position(|turn| turn.layout == layout).map(|at| state.page_turns.remove(at));
        // (a turn begun during another goes on from where the view is)
        let left = before.as_ref().map_or(0.0, PageTurn::left);
        let mut ahead = index_of(&list, Some(page)) as f64 - index_of(&list, old) as f64 + left;
        let count = list.len() as f64;
        if circular && count > 0.0 {
            ahead -= (ahead / count).round() * count;
            if let Some(step) = step && ahead.abs() * 2.0 == count {
                ahead = ahead.abs() * step as f64;
            }
        }
        let shown = before.map_or(shown, |turn| turn.shown);
        state.page_turns.push(PageTurn { layout, circular, ahead, elapsed: 0.0, time, style, direction, shown });
    }
    mark_changed(engine, layout);
}

/// Turns `layout` a page on (1) or back (-1), past an end only when Circular: whether it turned
#[doc(hidden)]
pub fn step(engine: &Engine, layout: InstanceId, step: i64) -> bool {
    let list = pages(engine, layout);
    let current = property(engine, layout, "CurrentPage").and_then(|value| value.as_instance());
    let wanted = index_of(&list, current) as i64 + step;
    let count = list.len() as i64;
    let target = if (0..count).contains(&wanted) {
        wanted
    } else if count > 0 && flag(engine, layout, "Circular", false) {
        wanted.rem_euclid(count)
    } else {
        return false;
    };
    turn_to(engine, layout, list[target as usize], Some(step));
    true
}

/// The turns step with the frame's tweens; their events fire once the frame is laid out
#[doc(hidden)]
pub fn install_hooks(engine: &Rc<Engine>) {
    let idle = || IdleHook {
        idle: Rc::new(|engine| engine.layout().try_borrow().is_ok_and(|guard| guard.as_ref().is_none_or(|layout| layout.page_turns.is_empty()))),
        skipped: None,
    };
    let mut state = engine.state.borrow_mut();
    state.sched.add_idle_hook(
        Phase::TweenStep,
        Rc::new(|_, engine, delta| {
            let mut moved = Vec::new();
            if let Ok(mut guard) = engine.layout().try_borrow_mut() && let Some(layout) = guard.as_mut() {
                for turn in layout.page_turns.iter_mut().filter(|turn| turn.moving()) {
                    turn.elapsed += delta;
                    moved.push(turn.layout);
                }
            }
            for layout in moved {
                mark_changed(engine, layout);
            }
            Ok(())
        }),
        idle(),
    );
    state.sched.add_idle_hook(
        Phase::Render,
        Rc::new(|_, engine, _| {
            tell(engine);
            Ok(())
        }),
        idle(),
    );
}

/// PageEnter and PageLeave of the pages that came into and left the view, and Stopped of the turns that came to rest
fn tell(engine: &Engine) {
    let turning: Vec<InstanceId> = {
        let Ok(guard) = engine.layout().try_borrow() else { return };
        guard.as_ref().map(|layout| layout.page_turns.iter().map(|turn| turn.layout).collect()).unwrap_or_default()
    };
    let n = |name: &str| engine.reflection.name_id(name).unwrap_or(crate::NameId::MAX);
    for id in turning {
        let now = pages_shown(engine, id);
        let (before, rest, animated) = {
            let Ok(mut guard) = engine.layout().try_borrow_mut() else { return };
            let Some(turns) = guard.as_mut().map(|layout| &mut layout.page_turns) else { return };
            let Some(at) = turns.iter().position(|turn| turn.layout == id) else { continue };
            let turn = &mut turns[at];
            let before = std::mem::replace(&mut turn.shown, now.clone());
            let (rest, animated) = (!turn.moving(), turn.time > 0.0);
            if rest {
                turns.remove(at);
            }
            (before, rest, animated)
        };
        let current = property(engine, id, "CurrentPage").unwrap_or(Value::Nil);
        let mut state = engine.state.borrow_mut();
        for &page in now.iter().filter(|page| !before.contains(page)) {
            fire_event(&mut state, id, n("PageEnter"), vec![Value::Instance(page)]);
        }
        for &page in before.iter().filter(|page| !now.contains(page)) {
            fire_event(&mut state, id, n("PageLeave"), vec![Value::Instance(page)]);
        }
        if rest && animated {
            fire_event(&mut state, id, n("Stopped"), vec![current]);
        }
    }
}
