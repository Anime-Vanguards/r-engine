//! The `styles::lists` operations compiled in `r-engine`.

use super::*;
use crate::behaviors::lua::Args;
use crate::behaviors::lua::instance::in_services::set_parent;
use crate::behaviors::lua::instance::in_sound::set_property;
use crate::behaviors::lua::none;
use crate::behaviors::lua::values;
use crate::behaviors::services::Behaviors;
use crate::behaviors::services::method;
use crate::luau::prelude::*;
use std::rc::Rc;

pub(crate) fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors, names: &Names, base: ClassId) {
    let reflection = engine.reflection.clone();
    let names = *names;
    // (each method's arguments are checked first as a client checks them: lua/arguments.rs, the measured texts of
    // tools/parity/expected/argument_checks_members.txt)
    let mut add = |class: ClassId, name: &str, function: crate::behaviors::services::MethodFn| {
        if let Some(name) = reflection.name_id(name) {
            behaviors.add_method(class, name, function);
            behaviors.check_arguments(class, name);
        }
    };

    add(base, "GetStyleRules", method(|lua, engine, id, _| {
        let rules = rules_of(&engine.state.borrow(), id);
        Ok(values([instances(lua, engine, rules)?]))
    }));

    add(base, "InsertStyleRule", method(move |lua, engine, id, args: &Args| {
        let Ok(rule) = of_class(engine, args.get(1), names.rule) else { return raise("InsertStyleRule(): Expected StyleRule, got nil") };
        let given = match args.get(2) {
            LuaValue::Nil => None,
            value => Some(int_arg(lua, value)? as f64),
        };
        let changed = {
            let state = engine.state.borrow();
            state.dom.at(rule).parent != Some(id) || given.is_some_and(|given| super::priority(&state, &names, rule) != given)
        };
        one_change(engine, &names, id, changed, || {
            if let Some(given) = given {
                set_property(engine, rule, names.priority, Value::Number(given));
            }
            set_parent(engine, rule, Some(id))
        })?;
        Ok(none())
    }));

    add(base, "SetStyleRules", method(move |_, engine, id, args: &Args| {
        let given = entries(engine, args.get(1), names.rule, "StyleRule")?;
        // (the list is emptied: each rule in it is out of it, whether it stays a child or goes)
        let (old, moved_in) = {
            let mut state = engine.state.borrow_mut();
            let old = rules_of(&state, id);
            for &rule in &old {
                state.styles.stray.insert(rule);
            }
            let moved_in = given.iter().enumerate().any(|(index, &rule)| state.dom.at(rule).parent != Some(id) || super::priority(&state, &names, rule) != index as f64);
            (old, moved_in)
        };
        let going: Vec<InstanceId> = old.iter().copied().filter(|rule| !given.contains(rule)).collect();
        if !going.is_empty() {
            engine.output("warn", "Unparenting existing styles in SetStyles().", None);
        }
        one_change(engine, &names, id, moved_in || !going.is_empty(), || {
            for rule in going {
                set_parent(engine, rule, None)?;
            }
            for (index, &rule) in given.iter().enumerate() {
                set_property(engine, rule, names.priority, Value::Number(index as f64));
                set_parent(engine, rule, Some(id))?;
            }
            Ok(())
        })?;
        Ok(none())
    }));

    add(names.sheet, "GetDerives", method(move |lua, engine, id, _| {
        let sheets: Vec<InstanceId> = {
            let state = engine.state.borrow();
            derives_of(&state, id).into_iter().filter_map(|derive| state.dom.raw_get(derive, names.style_sheet).and_then(Value::as_instance)).filter(|&sheet| state.dom.get(sheet).is_some()).collect()
        };
        Ok(values([instances(lua, engine, sheets)?]))
    }));

    add(names.sheet, "SetDerives", method(move |lua, engine, id, args: &Args| {
        let given = entries(engine, args.get(1), names.sheet, "StyleSheet")?;
        let old = derives_of(&engine.state.borrow(), id);
        for derive in old {
            crate::behaviors::lua::instance::destroy(lua, engine, derive)?;
        }
        for (index, &sheet) in given.iter().enumerate() {
            let derive = {
                let mut state = engine.state.borrow_mut();
                let derive = core::create(&mut state, &engine.reflection, names.derive);
                core::raw_set_silent(&mut state, &engine.reflection, derive, names.priority, Value::Number(index as f64));
                core::raw_set_silent(&mut state, &engine.reflection, derive, names.style_sheet, Value::Instance(sheet));
                derive
            };
            set_parent(engine, derive, Some(id))?;
        }
        Ok(none())
    }));
}
