//! `Instance:QueryDescendants` for the instances of `@lune/roblox`: the engine's own selector grammar (services/query.rs), matched
//! against lune-roblox's instances as the engine's matcher is against its own.

use lune_roblox::instance::Instance;
use mlua::prelude::*;

use crate::services::query::{Compound, Selector, Step, parse_list};

/// What `root:QueryDescendants(text)` answers: each selector of the list in turn, its matches in tree order, an instance two
/// selectors match listed twice. A malformed selector and a property of a type that cannot be compared raise the engine's text.
pub(super) fn descendants(lua: &Lua, root: &Instance, text: &str) -> LuaResult<Vec<Instance>> {
    let selectors = parse_list(text.as_bytes()).map_err(LuaError::RuntimeError)?;
    let mut found = Vec::new();
    if selectors.is_empty() {
        return Ok(found);
    }
    let under = in_tree_order(root);
    for selector in &selectors {
        for &instance in &under {
            if climb(lua, instance, &selector.steps, Some(*root))? {
                found.push(instance);
            }
        }
    }
    Ok(found)
}

/// The descendants of `root`, a child's own before the next child (Lune's GetDescendants goes level by level)
fn in_tree_order(root: &Instance) -> Vec<Instance> {
    let mut stack = root.get_children();
    stack.reverse();
    let mut found = Vec::new();
    while let Some(instance) = stack.pop() {
        found.push(instance);
        stack.extend(instance.get_children().into_iter().rev());
    }
    found
}

fn matches_any(lua: &Lua, instance: Instance, list: &[Selector], scope: Option<Instance>) -> LuaResult<bool> {
    for selector in list {
        if climb(lua, instance, &selector.steps, scope)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether `instance` is what the last of `steps` asks for, and its ancestors within `scope` what the ones before it do
fn climb(lua: &Lua, instance: Instance, steps: &[Step], scope: Option<Instance>) -> LuaResult<bool> {
    let Some((step, above)) = steps.split_last() else { return Ok(false) };
    if !compound_matches(lua, instance, &step.compound)? {
        return Ok(false);
    }
    let mut parent = instance.get_parent();
    if above.is_empty() {
        let Some(scope) = scope else { return Ok(true) };
        if step.child_only {
            return Ok(parent == Some(scope));
        }
        while let Some(at) = parent {
            if at == scope {
                return Ok(true);
            }
            parent = at.get_parent();
        }
        return Ok(false);
    }
    while let Some(at) = parent.filter(|at| Some(*at) != scope) {
        if climb(lua, at, above, scope)? {
            return Ok(true);
        }
        if step.child_only {
            break;
        }
        parent = at.get_parent();
    }
    Ok(false)
}

fn compound_matches(lua: &Lua, instance: Instance, compound: &Compound) -> LuaResult<bool> {
    if !compound.classes.iter().all(|class| instance.is_a(&class.name))
        || !compound.names.iter().all(|name| instance.get_name() == *name)
        || !compound.tags.iter().all(|tag| instance.has_tag(tag))
    {
        return Ok(false);
    }
    for (name, attribute, expected) in &compound.properties {
        let value = instance.into_cached_lua(lua)?;
        let LuaValue::UserData(userdata) = &value else { return Ok(false) };
        let actual = if *attribute {
            userdata.call_method::<LuaValue>("GetAttribute", name.as_str())?
        } else {
            match userdata.get::<LuaValue>(name.as_str()) {
                Ok(value) => value,
                Err(_) => return Ok(false),
            }
        };
        if !value_matches(lua, &actual, expected.as_deref(), (!*attribute).then_some(name.as_str()))? {
            return Ok(false);
        }
    }
    for list in &compound.not {
        if matches_any(lua, instance, list, None)? {
            return Ok(false);
        }
    }
    for list in &compound.has {
        let mut has = false;
        for inner in in_tree_order(&instance) {
            if matches_any(lua, inner, list, Some(instance))? {
                has = true;
                break;
            }
        }
        if !has {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The engine's comparison (services/query.rs `value_matches`), the runner's own `typeof` naming the types. `property` names the
/// property being compared; an attribute has none.
fn value_matches(lua: &Lua, actual: &LuaValue, expected: Option<&str>, property: Option<&str>) -> LuaResult<bool> {
    let Some(expected) = expected else {
        return Ok(!matches!(actual, LuaValue::Nil | LuaValue::Boolean(false)));
    };
    let number = || lua.coerce_number(LuaValue::String(lua.create_string(expected)?));
    let kind = match actual {
        LuaValue::Number(n) => return Ok(number()? == Some(*n)),
        LuaValue::Integer(n) => return Ok(number()? == Some(*n as f64)),
        LuaValue::Boolean(b) => return Ok(b.to_string() == expected),
        LuaValue::String(s) => return Ok(s.as_bytes() == expected.as_bytes()),
        LuaValue::Nil if property.is_some() => return Ok(false),
        other => lua.globals().get::<LuaFunction>("typeof")?.call::<String>(other)?,
    };
    if let Some(property) = property
        && kind != "EnumItem"
    {
        return Err(LuaError::RuntimeError(format!("Property {property} of type {kind} is not supported for comparison")));
    }
    let text = lua.globals().get::<LuaFunction>("tostring")?.call::<String>(actual)?;
    Ok(text == expected || (kind == "EnumItem" && text.rsplit('.').next() == Some(expected)))
}
