//! The `styles::query` operations compiled in `r-engine-engine`.

use super::*;
use crate::gui_state::reflection::K;
use crate::gui_state::reflection::NameId;
use crate::gui_state::reflection::Reflection;

/// Whether `id` is in the DataModel `game`
fn in_data_model(state: &State, mut at: Option<InstanceId>, game: InstanceId) -> bool {
    while let Some(here) = at {
        if here == game {
            return true;
        }
        at = state.dom.get(here).and_then(|instance| instance.parent);
    }
    false
}

/// Whether a query whose parent is `parent` may be active: the parent a GuiBase2d in the DataModel
fn inside(state: &State, reflection: &Reflection, names: &Names, parent: Option<InstanceId>, game: InstanceId) -> bool {
    parent.is_some_and(|parent| state.dom.get(parent).is_some_and(|instance| reflection.class(instance.class).is_a(names.gui_base)) && in_data_model(state, Some(parent), game))
}

/// The size a query compares for `parent`: the AbsoluteSize a GUI layer stored, else on a client the class's (a ScreenGui's is the
/// screen's, 800 x 600) and on a server 0 x 0 (a server lays its GUI out only when a script reads a size: expected/server/
/// style_queries.txt "Small max 200 in Gui" is active)
fn size_of(state: &State, parent: InstanceId, server: bool) -> rbx_dom_weak::types::Vector2 {
    let name = K::AbsoluteSize as NameId;
    let value = if server { state.dom.at(parent).stored(name) } else { state.dom.raw_get(parent, name) };
    match value {
        Some(Value::Vector2(size)) => *size,
        _ => rbx_dom_weak::types::Vector2::new(0.0, 0.0),
    }
}

/// Whether a query's conditions hold for its parent `parent`
fn holds(state: &State, reflection: &Reflection, device: &Device, query: InstanceId, parent: InstanceId, server: bool) -> bool {
    let size = size_of(state, parent, server);
    // (an item of another enum, or another type, is ignored)
    let same = |held: &Value, enum_name: &str, now: Option<EnumItemId>| match held {
        Value::EnumItem(item) if Some(reflection.enum_item_info(*item).enum_type) == reflection.enum_id(enum_name) => Some(*item) == now,
        _ => true,
    };
    for (name, held) in super::super::conditions(state, reflection, query) {
        let super::super::Held::Value(value) = held else { continue };
        let ok = match name.as_bytes() {
            b"MinSize" => match value {
                Value::Vector2(min) => size.x >= min.x && size.y >= min.y,
                _ => true,
            },
            b"MaxSize" => match value {
                Value::Vector2(max) => size.x < max.x && size.y < max.y,
                _ => true,
            },
            b"AspectRatioRange" => match value {
                Value::NumberRange(range) => {
                    let ratio = size.x / size.y;
                    !(ratio < range.min || ratio >= range.max)
                }
                _ => true,
            },
            b"PreferredInput" => same(&value, "PreferredInput", device.input),
            b"PreferredTextSize" => same(&value, "PreferredTextSize", device.text_size),
            b"ViewportDisplaySize" => same(&value, "DisplaySize", device.display),
            b"ReducedMotionEnabled" => match value {
                Value::Bool(on) => on == device.reduced_motion,
                _ => true,
            },
            _ => true,
        };
        if !ok {
            return false;
        }
    }
    true
}

/// The query part of a pass: checks the queries a change touched; returns the parents whose `@Name` matches changed (they restyle
/// at the next pass) and the queries whose IsActive changed, with the new value
pub(crate) fn check(state: &mut State, reflection: &Reflection, names: &Names, game: InstanceId, server: bool, queries: &mut Queries) -> (Vec<InstanceId>, Vec<(InstanceId, bool)>) {
    let mut ids: Vec<InstanceId> = Vec::new();
    if queries.full {
        ids = state.dom.instances_of_class(names.query);
        queries.rebuild_index(&state.dom, &ids);
    }
    ids.extend(queries.dirty.drain());
    queries.full = false;
    ids.sort_unstable_by_key(|id| (id.index, id.generation));
    ids.dedup();
    let mut restyle: Vec<InstanceId> = Vec::new();
    let mut set: Vec<(InstanceId, bool)> = Vec::new();
    let device = queries.device.unwrap_or_default();
    for id in ids {
        let mut placed = false;
        let now = state.dom.get(id).filter(|instance| instance.class == names.query).map(|instance| {
            let parent = instance.parent;
            placed = inside(state, reflection, names, parent, game);
            let active = placed && parent.is_some_and(|parent| holds(state, reflection, &device, id, parent, server));
            Held { parent, name: instance.name.clone(), active }
        });
        if let Some(now) = &now
            && placed
            && now.active != (state.dom.raw_get(id, names.is_active).and_then(Value::as_bool) == Some(true))
        {
            set.push((id, now.active));
        }
        // the `@Name` matches of the old parent and the new one, where they changed
        let old = queries.held.get(&id).filter(|held| held.active).map(|held| (held.parent, held.name.clone()));
        let new = now.as_ref().filter(|held| held.active).map(|held| (held.parent, held.name.clone()));
        if old != new {
            if let Some((Some(parent), name)) = &old {
                queries.unlist(*parent, name);
                restyle.push(*parent);
            }
            if let Some((Some(parent), name)) = &new {
                queries.active.entry(*parent).or_default().push(name.clone());
                restyle.push(*parent);
            }
        }
        match now {
            Some(now) => {
                queries.held.insert(id, now);
            }
            None => {
                queries.held.remove(&id);
            }
        }
    }
    (restyle, set)
}
