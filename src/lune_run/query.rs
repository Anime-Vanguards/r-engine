//! `Instance:QueryDescendants` for the instances of `@lune/roblox`: the engine's own selector grammar (services/query.rs), matched
//! against lune-roblox's instances as the engine's matcher is against its own.

use lune_roblox::instance::Instance;
use crate::luau::prelude::*;

use crate::services::query::{Compound, Selector, Step, parse_list, value_matches};

/// What `root:QueryDescendants(text)` answers: each selector of the list in turn, its matches in tree order, an instance two
/// selectors match listed twice. A malformed selector and a property of a type that cannot be compared raise the engine's text.
pub(super) fn descendants(lua: &Lua, root: &Instance, text: &str) -> LuaResult<Vec<Instance>> {
    let selectors = parse_list(text.as_bytes()).map_err(LuaError::message)?;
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
            userdata.field("GetAttribute")?.as_function()?.call_one(&[value.clone(), lua.create_string(name)?.into()])?
        } else {
            match userdata.field(name.as_str()) {
                Ok(value) => value,
                Err(_) => return Ok(false),
            }
        };
        if !value_matches(&actual, name, *attribute, expected.as_deref(), || lua.globals()?.read::<LuaFunction>("typeof")?.call_one(std::slice::from_ref(&actual))?.to_str())? {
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
