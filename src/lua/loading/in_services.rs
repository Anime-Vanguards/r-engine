//! What the crate `services` has of `lua::loading`, which itself is in `script`

use super::*;
use crate::dom::flags;
use mlua::prelude::*;
use std::rc::Rc;

pub fn loadmodule(lua: &Lua, engine: &Rc<Engine>, args: LuaMultiValue) -> Ret {
    if !engine.options.load_module {
        return raise("debug.loadmodule is not enabled.");
    }
    let count = args.len();
    let args = Args::new(args);
    let module = args.instance(0).filter(|&module| {
        count == 1 && Some(engine.state.borrow().dom.at(module).class) == engine.class_id("ModuleScript")
    });
    let Some(module) = module else {
        return raise("Attempted to call loadmodule with invalid argument(s).");
    };
    let (studio_only, json, path) = {
        let state = engine.state.borrow();
        let instance = state.dom.at(module);
        (instance.has(flags::STUDIO_ONLY), instance.has(flags::JSON_MODULE), instance.source_path().cloned())
    };
    if let Some(path) = &path {
        modules::note_required(engine, path);
    }
    // A JSON module (Rojo `.json`, which Studio holds as a ModuleScript returning the table): each call returns a fresh
    // Luau table built from the cached compact binary JSON, as running that module's source would build the table again
    if let (true, Some(path)) = (json, &path) {
        match modules::load_json_loadmodule(lua, engine, module, path, super::super::vms::running_vm_for(engine, lua))? {
            Ok((function, cleanup)) => {
                return Ok(values([LuaValue::Function(function), LuaValue::Nil, LuaValue::Function(cleanup)]));
            }
            Err(message) => {
                return Ok(values([LuaValue::Nil, LuaValue::String(lua.create_string(message)?)]));
            }
        }
    }
    let source = match modules::source_rc_opts(engine, module, !engine.options.native) {
        Some(source) => source,
        // (a module the project has no source for: an empty function would pass for its code)
        None if studio_only => {
            let name = engine.state.borrow().dom.full_name(&engine.reflection, module);
            let message = format!("Module {name} exists only in Studio (its source is not in the project)");
            return Ok(values([LuaValue::Nil, LuaValue::String(lua.create_string(message)?)]));
        }
        None => modules::SourceText::Local(Rc::from(&[][..])),
    };
    match modules::compile_for_loadmodule(lua, engine, module, &source, super::super::vms::running_vm_for(engine, lua)) {
        Ok(function) => {
            let cleanup = modules::noop_cleanup(lua, engine)?;
            Ok(values([LuaValue::Function(function), LuaValue::Nil, LuaValue::Function(cleanup)]))
        }
        Err(error) => Ok(values([LuaValue::Nil, LuaValue::String(lua.create_string(scheduler::error_message(&error))?)])),
    }
}
