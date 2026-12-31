//! The `lua::modules::aliases` operations compiled in `r-engine-engine`.

use super::*;
use crate::dispatch::reflection::KClass;
use crate::luau::prelude::*;
use std::rc::Rc;
use super::super::materialize;

/// The config of directory `dir`: its first child named `.config`, when that is a ModuleScript
fn config_of(engine: &Engine, dir: InstanceId) -> Option<InstanceId> {
    materialize(engine, dir);
    let module_script = engine.reflection.k(KClass::ModuleScript);
    let state = engine.state.borrow();
    state.dom.find_child(dir, CONFIG_NAME).filter(|&config| Some(state.dom.at(config).class) == module_script)
}

/// Looks `name` (lower case) up from the directory `from` upwards
pub(crate) fn find(lua: &Lua, engine: &Rc<Engine>, from: Option<InstanceId>, name: &str) -> Lookup {
    let mut any_config = false;
    let mut dir = from;
    while let Some(current) = dir {
        if let Some(config) = config_of(engine, current) {
            any_config = true;
            if let Some(value) = table_of(lua, engine, config).and_then(|table| table.names.get(name).cloned()) {
                return Lookup::Found { value, config };
            }
        }
        dir = parent_of(engine, current);
    }
    Lookup::Missing { any_config }
}

/// What an alias's value names, from `config` (the module that holds it) and as `current` was asked for (measured):
/// - `./` and `../` paths start at the config's parent, as a script's do, and separate at `/` alone (a `\` is part of a name);
/// - `@game/...` is absolute (`@Game` is not: a nested alias is matched as written, so only lower case names a config's alias);
/// - another `@name` is looked up in the configs above the one that holds the value (never in it or beside it), and its own value
///   is read from that config; one that is `current` itself raises `detected alias cycle (@x -> @x)`; `@rbx`, `@roblox` and `@std`
///   are reserved; with no config above the error is `@<name> is not a valid alias`, else `could not resolve alias "<name>"`;
/// - anything else (`.`, `..`, a bare name, a leading `/` or `\`, `x:y`, an empty value) raises `could not jump to alias "<value>"`.
pub(crate) fn resolve_value(
    lua: &Lua,
    engine: &Rc<Engine>,
    value: &str,
    config: InstanceId,
    current: &str,
    fail: &dyn Fn(String) -> String,
) -> Result<Option<InstanceId>, String> {
    let dir = parent_of(engine, config);
    if value.starts_with("./") || value.starts_with("../") {
        return super::super::walk(engine, dir, value, fail);
    }
    let Some(alias) = value.strip_prefix('@') else { return Err(fail(format!("could not jump to alias \"{value}\""))) };
    let (name, rest) = match alias.find('/') {
        Some(at) => alias.split_at(at),
        None => (alias, ""),
    };
    match name {
        "game" => super::super::walk(engine, Some(engine.world().game), rest, fail),
        "rbx" | "roblox" | "std" => Err(fail(format!("@{name} is not a valid alias (ambiguous)"))),
        _ if name == current => Err(fail(format!("detected alias cycle (@{current} -> @{current})"))),
        _ => match find(lua, engine, dir.and_then(|dir| parent_of(engine, dir)), name) {
            Lookup::Found { value, config } => {
                let start = resolve_value(lua, engine, &value, config, name, fail)?;
                super::super::walk(engine, start, rest, fail)
            }
            Lookup::Missing { any_config } => Err(fail(missing(name, any_config))),
        },
    }
}
