//! The `styles` operations compiled in `r-engine`.

use super::*;
use crate::behaviors::in_engine::Engine;
use std::rc::Rc;

/// Installs the style classes' behaviours and the hooks that keep their lists and note what the pass takes.
#[doc(hidden)]
pub fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let reflection = &engine.reflection;
    let class = |name: &str| reflection.class_id(name);
    let id = |name: &str| reflection.name_id(name);
    let (
        Some(rule),
        Some(sheet),
        Some(derive),
        Some(query),
        Some(folder),
        Some(link),
        Some(gui_object),
        Some(properties),
        Some(transitions),
        Some(conditions),
        Some(priority),
        Some(style_sheet),
        Some(rules_changed),
    ) = (
        class("StyleRule"),
        class("StyleSheet"),
        class("StyleDerive"),
        class("StyleQuery"),
        class("Folder"),
        class("StyleLink"),
        class("GuiObject"),
        id("PropertiesSerialize"),
        id("PropertyTransitionsSerialize"),
        id("ConditionsSerialize"),
        id("Priority"),
        id("StyleSheet"),
        id("StyleRulesChanged"),
    )
    else {
        return;
    };
    let (Some(selector), Some(selector_error), Some(styled_changed), Some(interactable), Some(gui_state), Some(name)) =
        (id("Selector"), id("SelectorError"), id("StyledPropertiesChanged"), id("Interactable"), id("GuiState"), id("Name"))
    else {
        return;
    };
    let (Some(non_interactable), Some(idle)) = (reflection.enum_item("GuiState", "NonInteractable"), reflection.enum_item("GuiState", "Idle")) else { return };
    let (Some(workspace), Some(starter_gui), Some(lighting), Some(players), Some(core_gui)) =
        (class("Workspace"), class("StarterGui"), class("Lighting"), class("Players"), class("CoreGui"))
    else {
        return;
    };
    let Some(plugins) = class("PluginGuiService") else { return };
    let Some(base) = class("StyleBase") else { return };
    let (Some(gui_base), Some(corner), Some(is_active), Some(data_model)) =
        (class("GuiBase2d"), class("UICorner"), id("IsActive"), reflection.k(crate::behaviors::reflection::KClass::DataModel))
    else {
        return;
    };
    use crate::behaviors::reflection::K;
    let corners = [K::TopLeftRadius as NameId, K::TopRightRadius as NameId, K::BottomRightRadius as NameId, K::BottomLeftRadius as NameId];
    let names = Names {
        rule,
        sheet,
        derive,
        query,
        folder,
        link,
        gui_object,
        data_model,
        gui_base,
        corner,
        corner_radius: K::CornerRadius as NameId,
        corners,
        is_active,
        places: [workspace, starter_gui, lighting, players, core_gui, plugins],
        properties,
        transitions,
        conditions,
        priority,
        style_sheet,
        rules_changed,
        selector,
        selector_error,
        styled_changed,
        interactable,
        gui_state,
        name,
        non_interactable,
        idle,
        non_interactable_value: reflection.enum_item_info(non_interactable).value as u8,
        idle_value: reflection.enum_item_info(idle).value as u8,
    };
    {
        let mut state = engine.state.borrow_mut();
        state.styles.names = Some(names);
        state.styles.interactable = interactable;
        state.styles.gui_state = names.gui_state;
        state.styles.styled = Some(Rc::new(cast::Styled::load(reflection)));
        // (the dom counts StyleLinks, StyleQueries, StyleSheets and StyleRules from here on)
        state.dom.count_of_class(link);
        state.dom.count_of_class(query);
        state.dom.count_of_class(sheet);
        state.dom.count_of_class(rule);
    }
    {
        let mut hooks = engine.hooks.borrow_mut();
        hooks.hierarchy_changed.push(Box::new(hierarchy_changed));
        hooks.instance_freed.push(Box::new(|state, id| {
            let dom = &state.dom;
            let styles = &mut state.styles;
            if !styles.entered.is_empty() || !styles.stray.is_empty() {
                styles.entered.remove(&id);
                styles.stray.remove(&id);
            }
            if styles.pass.live || !styles.pass.store.is_empty() || !styles.pass.rules.is_empty() {
                styles.pass.freed(id);
            }
            if styles.queries.live || !styles.queries.counted.is_empty() {
                styles.queries.freed(dom, id, &mut styles.pass.roots);
            }
        }));
        hooks.add_property_hook_for(&[priority], Box::new(lists::priority_changed));
        hooks.add_property_hook_for(&[selector], Box::new(selector_written));
        hooks.add_styles_live_property_hook(
            &[priority, name, selector, properties, style_sheet, interactable, gui_state, conditions],
            Box::new(property_changed_live),
        );
    }
    lists::install(engine, behaviors, &names, base);
    rules::install(engine, behaviors, &names);
    install_gui_state(behaviors, &names);
}
