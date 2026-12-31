//! The `lua::modules` operations compiled in `r-engine-engine`.

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;

/// The environment a script of the main VM runs in ([`environment_in`]).
pub fn environment(lua: &Lua, engine: &Rc<Engine>, script: InstanceId) -> LuaResult<LuaTable> {
    environment_in(lua, engine, script, Vm::Game)
}

/// [`environment`] for a script of the VM `vm`, as a client makes one (measured, a 0.747 playing client and a server:
/// tools/parity/probes/script_env.luau): a table of its own holding `_G`, `script` and `shared` (`next` visits them in that order),
/// under a metatable the VM's environments share, whose `__index` is the globals (one `require` there for every script, which finds
/// the calling script: lua/builtins.rs require_function) and whose `__metatable` locks it: getmetatable answers "The metatable is
/// locked" and setmetatable raises "cannot change a protected metatable". An Actor's VM and the Studio VM have a `_G` and a `shared`
/// of their own (a value one sets, the game's scripts do not see, nor it theirs); the Studio VM's environments read its own `math`
/// and `Random` first (lua/vms.rs studio_globals).
pub fn environment_in(lua: &Lua, engine: &Rc<Engine>, script: InstanceId, vm: Vm) -> LuaResult<LuaTable> {
    environment_with(lua, engine, script, vm, false)
}

/// [`environment_in`], for the harness's own copy of a module of its tree when `private` ([`private_realm`]): the same table, under
/// a metatable of its own that reads the same and is locked the same (no script can tell it apart, nor make one), by which the
/// scripts' require knows the harness's own code (lua/vms.rs meta_realm, lua/builtins.rs push_caller)
#[doc(hidden)]
pub fn environment_with(lua: &Lua, engine: &Rc<Engine>, script: InstanceId, vm: Vm, private: bool) -> LuaResult<LuaTable> {
    // An interpreted script's environment is safe, as Roblox makes every script's: builtins take the VM's
    // fast calls and ipairs / pairs loops run inline (getfenv / setfenv end it, as there). Native code would
    // inline them with its own arithmetic (vector.magnitude in doubles), which Studio's interpreted scripts
    // do not, so a VM that compiles modules natively keeps the environment unsafe unless `--native` asks for
    // Roblox's native execution.
    let safe = engine.options.native || engine.modules.borrow().interpreted || cfg!(not(all(feature = "jit", not(target_arch = "wasm32"))));
    let (globals, meta, shared) = {
        let shared_globals = engine.lua.borrow().shared.clone().expect("shared globals");
        match vm {
            Vm::Game if private => {
                // (made once a VM, kept in its registry: LuaRefs stays as it was)
                let meta = match lua.named()?.raw_read::<Option<LuaTable>>(PRIVATE_ENV_META)? {
                    Some(meta) => meta,
                    None => {
                        let meta = environment_metatable(lua, &shared_globals)?;
                        // (the one metatable the harness's own code is known by: lua/vms.rs meta_realm)
                        super::super::vms::register_realm(lua, &meta, (Vm::Game, true))?;
                        lua.named()?.raw_put(PRIVATE_ENV_META, &meta)?;
                        // (and under the private marker, which getfenv's and setfenv's check reads with no string key: a script's
                        // call of either is charged nothing more than the VM's own, lua/builtins.rs install_environment_guard)
                        // SAFETY: the marker and the metatable are pushed as the arguments and stored in the registry
                        unsafe {
                            lua.with_protected_state(2, |state| {
                                lua.push_value(&LuaValue::from(&meta))?;
                                crate::luau::ffi::lua_pushlightuserdata(state, private_marker());
                                crate::luau::ffi::lua_insert(state, -2);
                                crate::luau::ffi::lua_rawset(state, crate::luau::ffi::LUA_REGISTRYINDEX);
                                Ok::<_, LuaError>(())
                            })??;
                        }
                        meta
                    }
                };
                (shared_globals.raw_lookup("_G")?, meta, shared_globals.raw_lookup("shared")?)
            }
            Vm::Game => {
                let meta = engine.lua.borrow().env_meta.clone();
                let meta = match meta {
                    Some(meta) => meta,
                    None => {
                        let meta = environment_metatable(lua, &shared_globals)?;
                        engine.game_env_meta.set(meta.identity());
                        engine.lua.borrow_mut().env_meta = Some(meta.clone());
                        meta
                    }
                };
                (shared_globals.raw_lookup("_G")?, meta, shared_globals.raw_lookup("shared")?)
            }
            vm => {
                let found = engine.lua.borrow().vm_envs.get(&vm).cloned();
                let (globals, shared, meta) = match found {
                    Some(found) => found,
                    None => {
                        let read = if vm == Vm::Studio { super::super::vms::studio_globals(lua, engine, &shared_globals)? } else { shared_globals.clone() };
                        let made = (lua.create_table()?, lua.create_table()?, environment_metatable(lua, &read)?);
                        // (the one metatable whose VM a require, a thread's VM and an Actor's checks believe: lua/vms.rs meta_realm)
                        super::super::vms::register_realm(lua, &made.2, (vm, false))?;
                        engine.lua.borrow_mut().vm_envs.insert(vm, made.clone());
                        engine.split_vms.set(true);
                        match vm {
                            Vm::Studio => engine.has_studio_vm.set(true),
                            Vm::Actor(_) => engine.has_actor_vm.set(true),
                            Vm::Game => {}
                        }
                        made
                    }
                };
                (LuaValue::Table(globals), meta, LuaValue::Table(shared))
            }
        }
    };
    let script_val = instance_value(lua, engine, script)?;
    // SAFETY: the four values are pushed as the arguments; the new table takes three of them as its fields and the fourth as its
    // metatable, and is left as the one result
    unsafe {
        lua.with_protected_state(6, |state| {
            lua.push_value(&globals)?;
            lua.push_value(&script_val)?;
            lua.push_value(&shared)?;
            lua.push_value(&LuaValue::from(&meta))?;
            use crate::luau::ffi;
            ffi::lua_rawcheckstack(state, 2);
            // (stack: -4 _G, -3 script, -2 shared, -1 metatable)
            ffi::lua_createtable(state, 0, 3);
            ffi::lua_pushvalue(state, -5);
            ffi::lua_rawsetfield(state, -2, c"_G".as_ptr());
            ffi::lua_pushvalue(state, -4);
            ffi::lua_rawsetfield(state, -2, c"script".as_ptr());
            ffi::lua_pushvalue(state, -3);
            ffi::lua_rawsetfield(state, -2, c"shared".as_ptr());
            ffi::lua_pushvalue(state, -2);
            ffi::lua_setmetatable(state, -2);
            if safe {
                ffi::lua_setsafeenv(state, -1, 1);
            }
            lua.stack_value(-1)?.read()
        })?
    }
}

/// Compiles a ModuleScript for `debug.loadmodule`. Under `--native` it compiles with mutable sandbox globals, marks
/// the chunk for safe-sandbox `setfenv` preservation and keeps the loaded `Proto` (and its native machine code) per
/// `(script, source, full_name)`, so a repeated load clones the closure into a fresh environment instead of loading
/// and compiling it again. Without `--native` every load is a module's chunk loaded afresh in its own environment
/// ([`compile_in`]), as before: a shared template resolves its imports once, against an environment without the
/// script's `script` and `require`, so each of their reads became a run-time lookup the work clock charges
/// ([`crate::dispatch::cost::LUAU_SLOW_IMPORT`]: 20,000 `script` reads cost a loaded module 214 us against a required one's 56).
///
/// `vm` is the calling code's (lua/vms.rs): the function's environment is that VM's. Only the game VM's loads share a template (a
/// template's imports are the shared globals', and the Studio VM reads its own `math` and `Random`).
pub fn compile_for_loadmodule(lua: &Lua, engine: &Rc<Engine>, script: InstanceId, text: &SourceText, vm: Vm) -> LuaResult<LuaFunction> {
    let source: &[u8] = text;
    if !engine.options.native || vm != Vm::Game {
        return compile_in_with(lua, engine, script, ChunkText::Bytes(source), None, None, vm, false, false);
    }
    let env = environment_in(lua, engine, script, Vm::Game)?;
    let name = engine.state.borrow().dom.full_name(&engine.reflection, script);
    if crate::dispatch::profiler::active() {
        let path = engine.state.borrow().dom.at(script).source_path().map(|path| path.to_string());
        crate::dispatch::profiler::source_loaded(&name, path.as_deref(), &std::rc::Rc::from(source));
    }
    let source = deterministic_source(&name, source);
    let in_file = keeps_loads() || engine.state.borrow().dom.at(script).source_path().is_some();
    let cached_template = {
        let modules = engine.modules.borrow();
        if in_file {
            let kept = modules.loadmodule_templates.get(&script);
            kept.filter(|(text, known, _)| text.as_ref() == &*source && known == &name).map(|(_, _, template)| template.clone())
        } else {
            let named = modules.loadmodule_texts.get(&*source);
            named.and_then(|named| named.iter().find(|(known, _)| known == &name)).map(|(_, template)| template.clone())
        }
    };
    if let Some(template) = cached_template {
        return clone_with_env(lua, &template, &env);
    }
    // (the text the template is known by: the instance's own where it is what compiles, not a copy)
    let known_by: Rc<[u8]> = match (&source, text) {
        (std::borrow::Cow::Borrowed(_), SourceText::Local(text)) => text.clone(),
        _ => Rc::from(&*source),
    };

    let disk_key = store::key_for(store::KIND_LOADMODULE_BYTECODE, &source);
    let from_kept = matches!(&source, std::borrow::Cow::Borrowed(_))
        .then(|| kept_loadmodule_bytecode(engine, script, &disk_key))
        .flatten();
    let bytecode = if let Some(bc) = from_kept {
        Some(bc)
    } else {
        let disk = store::for_engine(engine);
        if let Some(bc) = disk.as_deref().and_then(|s| s.get(&disk_key)) {
            crate::dispatch::profiler::caches::hit(crate::dispatch::profiler::caches::Cache::Bytecode);
            if matches!(&source, std::borrow::Cow::Borrowed(_)) {
                store_loadmodule_bytecode(engine, script, disk_key, bc.clone());
            }
            Some(bc)
        } else if is_batch_frozen() && matches!(&source, std::borrow::Cow::Borrowed(_)) {
            let key = engine
                .state
                .borrow()
                .dom
                .at(script)
                .source_path()
                .map(|p| p.to_string());
            if let Some(path_key) = key {
                let flight = LOADMODULE_FLIGHT.get_or_init(SingleFlight::new);
                flight
                    .run(&path_key, || {
                        if let Some(existing) = kept_loadmodule_bytecode(engine, script, &disk_key) {
                            return Ok(existing);
                        }
                        let bc = loadmodule_compiler().compile(&*source).map_err(|e| e.to_string())?;
                        crate::dispatch::profiler::caches::miss(crate::dispatch::profiler::caches::Cache::Bytecode);
                        let arc: std::sync::Arc<[u8]> = std::sync::Arc::from(bc.into_bytes().into_boxed_slice());
                        if let Some(s) = disk.as_deref() {
                            s.put(disk_key, arc.clone());
                        }
                        let stored = StoredBytes::owned(arc);
                        store_loadmodule_bytecode(engine, script, disk_key, stored.clone());
                        Ok(stored)
                    })
                    .ok()
            } else {
                let compiled = loadmodule_compiler().compile(&*source).ok();
                if compiled.is_some() {
                    crate::dispatch::profiler::caches::miss(crate::dispatch::profiler::caches::Cache::Bytecode);
                }
                compiled.map(|bc| StoredBytes::from_vec(bc.into_bytes()))
            }
        } else {
            engine.modules.borrow_mut().text_compiles += 1;
            match loadmodule_compiler().compile(&*source) {
                Ok(bc) => {
                    crate::dispatch::profiler::caches::miss(crate::dispatch::profiler::caches::Cache::Bytecode);
                    let arc: std::sync::Arc<[u8]> = std::sync::Arc::from(bc.into_bytes().into_boxed_slice());
                    if let Some(s) = disk.as_deref() {
                        s.put(disk_key, arc.clone());
                    }
                    let stored = StoredBytes::owned(arc);
                    if matches!(&source, std::borrow::Cow::Borrowed(_)) {
                        store_loadmodule_bytecode(engine, script, disk_key, stored.clone());
                    }
                    Some(stored)
                }
                Err(_) => None,
            }
        }
    };

    // The template is loaded against the shared globals (no `script`/`require` keys: the loadmodule compiler keeps
    // those and the other sandbox-overridden globals mutable, so they are never imports) so `luau_load` resolves the
    // library imports without baking per-script globals or keeping any caller's environment in the template cache.
    let template_env = engine.lua.borrow().shared.clone().expect("shared globals");
    let tiered = engine.modules.borrow().tiered_jit;
    let skip_jit = !tiered && !should_jit_chunk(&source);
    let load_template = |bytes: Option<&[u8]>| {
        let chunk = || {
            let name = format!("={name}");
            match bytes {
                // SAFETY: the module store contains our own compiled templates.
                Some(bytes) => unsafe { lua.load_trusted(&name, bytes, Some(&template_env)) },
                None => lua.load_source(&name, &source, &loadmodule_compiler(), Some(&template_env)),
            }
        };
        if skip_jit {
            #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
            let was_interpreted = engine.modules.borrow().interpret_all;
            #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
            lua.set_eager_jit(false);
            let loaded = crate::dispatch::timing::time("modules: compile + load", chunk);
            #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
            if !was_interpreted {
                lua.set_eager_jit(true);
            }
            loaded
        } else {
            load(lua, engine, chunk)
        }
    };
    let template = match &bytecode {
        Some(bytecode) => match load_template(Some(bytecode)) {
            Ok(template) => template,
            Err(_) => {
                // (bytecode kept from an earlier compile that does not load: see compile_in)
                forget_unloadable(engine, script);
                load_template(None)?
            }
        },
        None => load_template(None)?,
    };
    crate::dispatch::cost::set_safe_sandbox(lua, &template)?;
    let mut modules = engine.modules.borrow_mut();
    if in_file {
        modules.loadmodule_templates.insert(script, (known_by, name, template.clone()));
    } else {
        modules.loadmodule_texts.entry(known_by).or_default().push((name, template.clone()));
    }
    drop(modules);
    clone_with_env(lua, &template, &env)
}

/// The chunk of a script's source in its own environment, named by its full name, for a script of the VM `vm`.
pub fn compile_in(lua: &Lua, engine: &Rc<Engine>, script: InstanceId, source: &[u8], vm: Vm) -> LuaResult<LuaFunction> {
    compile_in_with(lua, engine, script, ChunkText::Bytes(source), None, None, vm, false, true)
}

/// A script's chunk (`share`: a script's or a module's, not `debug.loadmodule`'s), named by the script's full name as Roblox names
/// it, unless the VM compiled the same source text before: then it carries that first chunk's name (its errors, tracebacks and
/// `debug.info(f, "s")` read it). So a module or a script (LocalScript, Script) whose source equals an earlier one's is named as the
/// earlier one was when it compiled, however many other texts compile between, and still after a whole collection that nothing held
/// the first chunk through (a Studio 0.751 play test's client and server: tools/parity/probes/chunk_sharing.luau). An uncaught
/// error's logged stack names the script itself ([`super::own_names`]). A source that does not compile names no chunk;
/// `loadstring`'s and `debug.loadmodule`'s chunks are their own, and an Actor's VM keeps its own.
#[allow(clippy::too_many_arguments)]
fn compile_in_with(
    lua: &Lua,
    engine: &Rc<Engine>,
    script: InstanceId,
    raw_source: ChunkText,
    precompiled: Option<StoredBytes>,
    hash: Option<u64>,
    vm: Vm,
    private: bool,
    share: bool,
) -> LuaResult<LuaFunction> {
    let key = share.then(|| match &raw_source {
        ChunkText::Bytes(source) => chunk_key(engine, script, vm, source, hash),
        // (a file's text is matched by its length and the hash its read took, or its digest's: nothing is read)
        ChunkText::File(file) => (vm, file.len(), hash.unwrap_or_else(|| digest_hash(file.digest()))),
    });
    let first = key.as_ref().and_then(|key| engine.modules.borrow().chunk_names.get(key).cloned());
    let (name, source_path) = {
        let state = engine.state.borrow();
        (state.dom.full_name(&engine.reflection, script), state.dom.at(script).source_path().cloned())
    };
    let chunk_name = format!("={}", first.as_deref().unwrap_or(&name));
    let compiled = compile_named(lua, engine, script, raw_source, precompiled, vm, private, &name, source_path, &chunk_name);
    if let (Some(key), Ok(_)) = (key, &compiled) {
        let mut modules = engine.modules.borrow_mut();
        let name: Rc<str> = Rc::from(&*name);
        match first {
            None => drop(modules.chunk_names.insert(key, name)),
            Some(first) if first != name => drop(modules.shared_chunks.insert(script, (name, first))),
            Some(_) => {}
        }
    }
    compiled
}

/// [`compile_in_with`]'s chunk of the script `name` (its own full name), named `chunk_name`
#[allow(clippy::too_many_arguments)]
#[doc(hidden)]
pub fn compile_named(
    lua: &Lua,
    engine: &Rc<Engine>,
    script: InstanceId,
    raw_source: ChunkText,
    mut precompiled: Option<StoredBytes>,
    vm: Vm,
    private: bool,
    name: &str,
    source_path: Option<Rc<str>>,
    chunk_name: &str,
) -> LuaResult<LuaFunction> {
    let env = environment_with(lua, engine, script, vm, private)?;
    let is_vide_values = name.ends_with(".vide.values");
    // A file's module whose bytecode is at hand loads from it, its text unread: nothing below needs the text unless a
    // profile lists it, the module is patched (`.vide.values`) or the bytecode does not load (then it is forgotten and
    // the text is read and compiled, as for any bytecode kept from earlier). A profile lists the text the bytecode was
    // compiled from or none: a file written since then no longer holds it, and the module loads unlisted.
    if let (ChunkText::File(file), Some(bytecode), false) = (&raw_source, &precompiled, is_vide_values)
        && (!crate::dispatch::profiler::active() || file.bytes().is_none())
    {
        if let Ok(function) = load_bytecode(lua, engine, bytecode, chunk_name, &env) {
            return Ok(function);
        }
        forget_unloadable(engine, script);
        precompiled = None;
    }
    let Some(raw_source) = raw_source.bytes() else {
        return Err(LuaError::message(format!("{name}: its source file cannot be read, or was written after it was required")));
    };
    let raw_source: &[u8] = &raw_source;
    // (a profile's annotated listing reads the chunk's source: profiler.rs)
    if crate::dispatch::profiler::active() {
        crate::dispatch::profiler::source_loaded(name, source_path.as_deref(), &std::rc::Rc::from(raw_source));
    }
    if is_vide_values
        && let Some(ref path) = source_path
        && let Some(bc) = PATCHED_BYTECODE
            .get()
            .and_then(|map| map.read().ok())
            .and_then(|map| map.get(&**path).and_then(|(cached_raw, bc)| (&**cached_raw == raw_source).then(|| bc.clone())))
    {
        let chunk = || unsafe { lua.load_trusted(chunk_name, &bc, Some(&env)) };
        if let Ok(function) = load(lua, engine, chunk) {
            return Ok(function);
        }
        forget_unloadable(engine, script);
    }
    let source = if is_vide_values { deterministic_source(&name, raw_source) } else { std::borrow::Cow::Borrowed(raw_source) };
    let patched = matches!(&source, std::borrow::Cow::Owned(_));
    let bytecode = if !patched && precompiled.is_some() {
        precompiled
    } else {
        let cached = engine
            .modules
            .borrow()
            .bytecode
            .get(&script)
            .and_then(|(cached_src, cached_bc)| (cached_src.as_ref() == &*source).then(|| cached_bc.clone()));
        match cached {
            Some(bc) => Some(bc),
            None => {
                let from_kept = (!patched).then(|| kept_bytecode(engine, script, &source)).flatten();
                if let Some(bc) = from_kept {
                    engine.modules.borrow_mut().bytecode.insert(script, (Rc::from(&*source), bc.clone()));
                    Some(bc)
                } else {
                    let disk = store::for_engine(engine);
                    let disk_key = store::key_for(store::KIND_STD_BYTECODE, &*source);
                    let made = if let Some(bc) = disk.as_deref().and_then(|s| s.get(&disk_key)) {
                        crate::dispatch::profiler::caches::hit(crate::dispatch::profiler::caches::Cache::Bytecode);
                        Some(bc)
                    } else {
                        engine.modules.borrow_mut().text_compiles += 1;
                        match compiler().compile(&*source) {
                            Ok(bc) => {
                                crate::dispatch::profiler::caches::miss(crate::dispatch::profiler::caches::Cache::Bytecode);
                                let arc: std::sync::Arc<[u8]> = std::sync::Arc::from(bc.into_bytes().into_boxed_slice());
                                if let Some(s) = disk.as_deref() {
                                    s.put(disk_key, arc.clone());
                                }
                                Some(StoredBytes::owned(arc))
                            }
                            Err(_) => None,
                        }
                    };
                    if let Some(bc) = &made {
                        if patched && keeping_between_runs()
                            && let Some(ref path) = source_path
                        {
                            let cache = PATCHED_BYTECODE.get_or_init(|| crate::dispatch::alloc::long_lived(Default::default));
                            if let Ok(mut map) = cache.write() {
                                let raw_arc: std::sync::Arc<[u8]> = crate::dispatch::alloc::long_lived(|| std::sync::Arc::from(raw_source));
                                crate::dispatch::alloc::long_lived(|| map.insert(path.to_string(), (raw_arc, bc.clone())));
                            }
                        }
                        engine.modules.borrow_mut().bytecode.insert(script, (Rc::from(&*source), bc.clone()));
                    }
                    made
                }
            }
        }
    };
    // A script's chunk is its full name as Roblox names it: error positions, tracebacks and debug.info(f, "s") read
    // `ReplicatedStorage.Module:3:`, not Luau's `[string "ReplicatedStorage.Module"]:3:` for an unmarked name
    // (measured in a playing client, Studio 0.744: tools/parity/probes/chunknames.luau). The source is always text, as
    // Roblox compiles it: compile it explicitly even when it begins with NUL or a byte in the bytecode version range.
    let text = || lua.load_source(chunk_name, &source, &compiler(), Some(&env));
    match &bytecode {
        Some(bytecode) => {
            load_bytecode(lua, engine, bytecode, chunk_name, &env).or_else(|_| {
                // Bytecode compiled earlier (kept by this process, or read from the module store) that does not load is
                // not the script's error: compile the source again, so a script fails only for its own reasons
                forget_unloadable(engine, script);
                engine.modules.borrow_mut().text_compiles += 1;
                load(lua, engine, text)
            })
        }
        None => load(lua, engine, text),
    }
}

/// Returns `(function, cleanup)` for `debug.loadmodule` on a JSON module, reusing one loaded
/// template closure per `(module, path, full_name, payload)` and cloning it into a fresh per-load
/// environment via `lua_clonefunction` + `lua_setfenv` instead of reloading bytecode and closures
/// on every call.
pub(crate) fn load_json_loadmodule(
    lua: &Lua,
    engine: &Rc<Engine>,
    module: InstanceId,
    path: &Rc<str>,
    vm: Vm,
) -> LuaResult<Result<(LuaFunction, LuaFunction), String>> {
    let name = engine.state.borrow().dom.full_name(&engine.reflection, module);
    let bjson = match parse_bjson(engine, path) {
        Ok(value) => value,
        Err(message) if message == JSON_RUNS_SOURCE => {
            let source = match json_source_instead(engine, module, path) {
                Ok(source) => source,
                Err(message) => return Ok(Err(invalid_json_module(&name, &message))),
            };
            return Ok(match compile_for_loadmodule(lua, engine, module, &SourceText::Local(source), vm) {
                Ok(function) => Ok((function, noop_cleanup(lua, engine)?)),
                Err(error) => Err(crate::dispatch::scheduler::error_message(&error)),
            });
        }
        Err(message) => return Ok(Err(invalid_json_module(&name, &message))),
    };
    let bjson_ptr = bjson.ptr_id();
    let cached_template = engine
        .modules
        .borrow()
        .json_loadmodule_templates
        .get(&module)
        .and_then(|(cached_path, cached_name, cached_ptr, template)| {
            (cached_path == path && cached_name == &name && *cached_ptr == bjson_ptr).then(|| template.clone())
        });
    let env = environment_in(lua, engine, module, vm)?;
    let function = match cached_template {
        Some(template) => clone_with_env(lua, &template, &env)?,
        None => {
            let payload = bjson.clone();
            let decode = lua.create_function_one(c"decode", move |lua, _| store::bjson_to_lua(lua, &payload).map_err(LuaError::message))?;
            let template_env = engine.lua.borrow().shared.clone().expect("shared globals");
            let template = wrap_json_loadmodule(lua, engine, &name, decode, template_env)?;
            engine
                .modules
                .borrow_mut()
                .json_loadmodule_templates
                .insert(module, (path.clone(), name, bjson_ptr, template.clone()));
            clone_with_env(lua, &template, &env)?
        }
    };
    let cleanup = noop_cleanup(lua, engine)?;
    Ok(Ok((function, cleanup)))
}

/// Resolves a require-by-string path from the requiring script (`caller`: the calling Luau function's environment's `script`,
/// None when that is no Instance), as a client does (measured, a 0.747 playing client and a server:
/// tools/parity/probes/script_env.luau). `./` starts at the script's parent and `../` there too, its own `..` then going up once
/// more; `@self` starts at the script and `@game` at the DataModel (an alias is named in any case). `@rbx` with a library raises
/// `Unsupported rbx library '<name>'` (no `error requiring`), and `@rbx`, `@roblox` and `@std` alone raise `@<alias> is not a valid
/// alias (ambiguous)`: those names are reserved (measured, 0.747 and 0.749: tools/parity/probes/require_aliases.luau). Any other
/// alias is one a `.config` defines (module_aliases.rs): it starts where the config's value says, else it raises `could not resolve
/// alias "<name>"` when a `.config` is above the script, and `@<name> is not a valid alias` when none is (the name in ASCII lower
/// case either way). Each further component is a child by its exact name (no file extension dropped), `..` a parent, and `.` or an
/// empty component nothing; a backslash separates as `/` does. A `..` that finds no parent raises naming the component before it,
/// or the requiring context when there is none. Without a script there is no requiring context: a path with a prefix raises
/// `could not reset to requiring context`, `@game` and `@self` too (Studio 0.751, a play test's client and server: script_env.luau's
/// `setfenv empty` lines; 0.747 resolved `@game` from there). What the path ends at must be a ModuleScript (require_begin).
fn resolve_path(lua: &Lua, engine: &Rc<Engine>, path: &[u8], caller: Option<InstanceId>) -> Result<Option<InstanceId>, String> {
    let text = String::from_utf8_lossy(path).into_owned();
    let fail = |reason: String| format!("error requiring \"{text}\": {reason}");
    let parent_of = |id: Option<InstanceId>| id.and_then(|id| engine.state.borrow().dom.at(id).parent);
    let path = text.replace('\\', "/");
    let first = path.split('/').next().unwrap_or("");
    if caller.is_none() && (first.starts_with('@') || ((first == "." || first == "..") && path.contains('/'))) {
        return Err(fail(NO_CONTEXT.into()));
    }
    // (where the path starts, and its components from there: a `./` or `../` path's own first component included)
    let (current, components) = if first == "." || first == ".." {
        if !path.contains('/') {
            return Err(fail(PREFIX.into()));
        }
        let Some(start) = parent_of(caller) else { return Err(fail(NO_CONTEXT_PARENT.into())) };
        (Some(start), path.as_str())
    } else if let Some(alias) = first.strip_prefix('@') {
        let lower = alias.to_ascii_lowercase();
        let start = match lower.as_str() {
            "self" => caller,
            "game" => Some(engine.world().game),
            "rbx" if path.len() > first.len() => {
                return Err(format!("Unsupported rbx library '{}'", path[first.len() + 1..].split('/').next().unwrap_or("")));
            }
            "rbx" | "roblox" | "std" => return Err(fail(format!("@{lower} is not a valid alias (ambiguous)"))),
            _ => match aliases::find(lua, engine, parent_of(caller), &lower) {
                aliases::Lookup::Found { value, config } => aliases::resolve_value(lua, engine, &value, config, &lower, &fail)?,
                aliases::Lookup::Missing { any_config } => return Err(fail(aliases::missing(&lower, any_config))),
            },
        };
        (start, &path[first.len()..])
    } else {
        return Err(fail(PREFIX.into()));
    };
    walk(engine, current, components, &fail)
}

/// Follows the `/`-separated `components` from `current`: `..` is a parent, `.` and an empty component nothing, any other a child
/// by its exact name. A `..` past the root names the component before it, or the requiring context when none comes before.
pub(crate) fn walk(engine: &Rc<Engine>, mut current: Option<InstanceId>, components: &str, fail: &dyn Fn(String) -> String) -> Result<Option<InstanceId>, String> {
    let parent_of = |id: Option<InstanceId>| id.and_then(|id| engine.state.borrow().dom.at(id).parent);
    let mut previous: Option<&str> = None;
    for component in components.split('/') {
        if component == "." || component.is_empty() {
            continue;
        }
        if component == ".." {
            current = Some(parent_of(current).ok_or_else(|| match previous {
                Some(previous) => fail(format!("could not get parent of component \"{previous}\"")),
                None => fail(NO_CONTEXT_PARENT.into()),
            })?);
        } else {
            let found = current.and_then(|node| {
                materialize(engine, node);
                engine.state.borrow().dom.find_child(node, component.as_bytes())
            });
            current = Some(found.ok_or_else(|| fail(format!("could not resolve child component \"{component}\"")))?);
        }
        previous = Some(component);
    }
    Ok(current)
}

/// RequireBegin(Target, Caller): see prelude.luau Require.
pub fn require_begin(lua: &Lua, engine: &Rc<Engine>, (target, caller, vm): (LuaValue, LuaValue, Vm)) -> LuaResult<LuaMultiValue> {
    require_begin_in(lua, engine, target, caller, (vm, false))
}

/// [`require_begin`] in a realm ([`realm_of`]: the VM, and whether the requirer is the harness's own code), as the prelude's Require
/// and the scripts' require ask it (lua/globals.rs)
#[doc(hidden)]
pub fn require_begin_in(lua: &Lua, engine: &Rc<Engine>, target: LuaValue, caller: LuaValue, (vm, private_requirer): (Vm, bool)) -> LuaResult<LuaMultiValue> {
    let caller_id = match &caller {
        LuaValue::UserData(ud) => instance_of_ud(ud),
        _ => None,
    };
    let module = match &target {
        LuaValue::String(path) => {
            // (the requiring script is the calling Luau function's environment's `script`: lua/builtins.rs require_function; none
            // when no Luau function called, false)
            if matches!(caller, LuaValue::Boolean(false)) {
                return error_result(lua, NO_LUAU_CALLER.into(), 0);
            }
            match resolve_path(lua, engine, &path.bytes().expect("live string"), caller_id) {
                Ok(Some(module)) => module,
                Ok(None) => return error_result(lua, format!("Unable to require module from given path '{}'", path.to_string_lossy()), 0),
                Err(message) => return error_result(lua, message, 0),
            }
        }
        LuaValue::Number(_) => {
            let text = lua.coerce_string(&target)?.map(|s| s.to_string_lossy()).unwrap_or_default();
            // (a playing client's text, measured, Studio 0.744: tools/parity/probes/errors.luau; a server downloads the asset, which
            // fails here as it does in a Studio 0.751 play test for an id that names no module)
            if !engine.options.server() {
                return error_result(lua, format!("require(assetId) cannot be called from a client.  assetId = {text}"), 0);
            }
            return error_result(lua, format!("Downloading asset failed for asset id {text}.  Is the asset id correct and is the asset type \"Model\"?"), 0);
        }
        LuaValue::UserData(ud) if instance_of_ud(ud).is_some() => instance_of_ud(ud).unwrap(),
        _ => return error_result(lua, "Attempted to call require with invalid argument(s).".into(), 0),
    };
    let module_script = engine.reflection.k(crate::dispatch::reflection::KClass::ModuleScript);
    if Some(engine.state.borrow().dom.at(module).class) != module_script {
        if let LuaValue::String(path) = &target {
            return error_result(lua, format!("Unable to require module from given path '{}'", path.to_string_lossy()), 0);
        }
        return error_result(lua, "Attempted to call require with invalid argument(s).".into(), 0);
    }
    // (a ModuleScript named `.config` is never required, whatever it was before it was named so: measured, 0.747 and 0.749)
    if aliases::is_config_name(engine, module) {
        let shown = match &target {
            LuaValue::String(path) => path.to_string_lossy().to_string(),
            _ => engine.state.borrow().dom.full_name(&engine.reflection, module),
        };
        return error_result(lua, format!("cannot require '{shown}': .config modules are configuration scripts and cannot be required directly"), 0);
    }
    let key = private_realm(engine, vm, private_requirer, module);

    {
        let refs = engine.modules.borrow();
        if let Some(record) = refs.records.get(&key) {
            match record.status {
                Status::Done => {
                    crate::dispatch::profiler::caches::hit(crate::dispatch::profiler::caches::Cache::Requires);
                    // (a module required again: cost.rs REQUIRE_KEPT)
                    engine.state.borrow().sched.charge(crate::dispatch::cost::REQUIRE_KEPT);
                    return Ok(LuaMultiValue::from_iter([LuaValue::Number(0.0), record.result.clone().unwrap_or(LuaValue::Nil)]));
                }
                Status::Error => {
                    return error_result(lua, record.failure.into(), 0);
                }
                Status::Loading => {}
            }
        }
    }
    {
        let mut refs = engine.modules.borrow_mut();
        let loading_now = refs.loading_now.contains(&key);
        if let Some(record) = refs.records.get_mut(&key)
            && record.status == Status::Loading
        {
            let current = lua.current_thread()?;
            // (recursive: the module's chunk is running in the chain of loads this require is part of, the chunk itself or a
            // thread it runs without a yield between, however deep (a cycle of modules raises in its last module). A thread
            // the chunk's thread resumes after it yielded, or any other thread, waits; so a cycle with a yield in it waits
            // for ever, as on a client: measured, a 0.747 client and server, tools/parity/probes/engine_threads.luau)
            if loading_now || record.owner.as_ref().map(thread_key) == Some(thread_key(&current)) {
                return error_result(lua, RECURSIVE.into(), 0);
            }
            // (a thread that cannot yield does not wait for it: lua/mod.rs NOT_YIELDABLE; measured in a 0.747
            // playing client and server, tools/parity/probes/yield_refused_require.luau)
            if !super::super::yieldable(&current) {
                return error_result(lua, super::super::NOT_YIELDABLE.into(), 0);
            }
            record.waiting.push(current);
            return Ok(LuaMultiValue::from_iter([LuaValue::Number(2.0)]));
        }
    }
    crate::dispatch::profiler::caches::miss(crate::dispatch::profiler::caches::Cache::Requires);
    // JSON modules (Rojo `.json`) evaluate to the decoded value
    let (json, path, studio_only, harness) = {
        let state = engine.state.borrow();
        let instance = state.dom.at(module);
        (instance.has(flags::JSON_MODULE), instance.source_path().cloned(), instance.has(flags::STUDIO_ONLY), state.dom.harness_owned(module))
    };
    if let Some(path) = &path {
        engine.modules.borrow_mut().files.insert(path.to_string());
    }
    // (a JSON module that runs the source Rojo writes for it takes that source here, and loads below as a script would)
    let runs_source = json && path.as_ref().is_some_and(|path| matches!(parse_bjson(engine, path), Err(message) if message == JSON_RUNS_SOURCE));
    if let (true, false, Some(path)) = (json, runs_source, &path) {
        let decoded = decode_json(lua, engine, path);
        let mut refs = engine.modules.borrow_mut();
        return match decoded {
            Ok(value) => {
                refs.records.insert(key, Record { status: Status::Done, result: Some(value.clone()), ..Record::loading() });
                Ok(LuaMultiValue::from_iter([LuaValue::Number(0.0), value]))
            }
            Err(message) => {
                refs.records.insert(key, Record { status: Status::Error, ..Record::loading() });
                drop(refs);
                let name = engine.state.borrow().dom.full_name(&engine.reflection, module);
                error_result(lua, invalid_json_module(&name, &message), 0)
            }
        };
    }
    if let (true, Some(path)) = (runs_source, &path) {
        if let Err(message) = json_source_instead(engine, module, path) {
            let name = engine.state.borrow().dom.full_name(&engine.reflection, module);
            engine.modules.borrow_mut().records.insert(key, Record { status: Status::Error, ..Record::loading() });
            return error_result(lua, invalid_json_module(&name, &message), 0);
        }
    }

    // File-backed modules with no in-memory override borrow the shared `Arc<[u8]>` source and
    // precompiled bytecode directly without copying the source bytes into a per-instance `Rc<[u8]>`,
    // while storing the `Arc<[u8]>` on the instance so `.Source`, `Clone()`, and Actor VMs all keep
    // seeing the first-read text for the rest of the session.
    // (the text's hash, by which the VM matches it with the texts it compiled, comes with the file's read and stays with the
    // pinned text: an Actor's VM, requiring the module again, hashes nothing)
    // (a file whose bytecode the module store has is pinned by its name and digest, its text not read: `.Source` and the
    // like read it then, once, and a second VM loads the same bytecode by the digest)
    enum Source {
        Local(Rc<[u8]>),
        Shared(std::sync::Arc<[u8]>),
        File(std::sync::Arc<crate::dispatch::files::FileText>),
    }
    let (in_memory_source, pinned, pinned_file, pinned_hash) = {
        let state = engine.state.borrow();
        let instance = state.dom.at(module);
        let script = instance.cold().script.as_deref();
        (instance.source().cloned(), script.and_then(|script| script.pinned_source.clone()), instance.pinned_file().cloned(), instance.pinned_hash())
    };
    let own_source = || match engine.state.borrow().dom.raw_get(module, K::Source as NameId) {
        Some(Value::String(source)) => Some((Source::Local(Rc::from(source.as_bytes())), None, None)),
        _ => None,
    };
    let loaded = match (&in_memory_source, &pinned, &pinned_file, &path) {
        (Some(source), ..) => Some((Source::Local(source.clone()), None, None)),
        (None, Some(pinned), ..) => Some((Source::Shared(pinned.clone()), None, pinned_hash)),
        (None, None, Some(file), _) => Some((Source::File(file.clone()), file_bytecode(engine, file), pinned_hash)),
        (None, None, None, Some(path)) => {
            note_read(engine, path);
            match crate::dispatch::timing::time("modules: read sources", || read_file_hashed(engine, path, true, false)) {
                Ok(FileRead { text, bytecode, hash, .. }) => {
                    let mut state = engine.state.borrow_mut();
                    let instance = state.dom.at_mut(module);
                    let source = match text {
                        Text::Held(bytes) => {
                            instance.set_pinned_source(Some(bytes.clone()));
                            Source::Shared(bytes)
                        }
                        Text::File(file) => {
                            instance.set_pinned_file(Some(file.clone()));
                            Source::File(file)
                        }
                    };
                    instance.set_pinned_hash(hash);
                    drop(state);
                    if let (Source::File(file), Some(bytecode)) = (&source, &bytecode) {
                        engine.modules.borrow_mut().pinned_bytecode.insert(*file.digest(), bytecode.clone());
                    }
                    Some((source, bytecode, hash))
                }
                Err(_) => own_source(),
            }
        }
        (None, None, None, None) => own_source(),
    };
    let Some((source, precompiled, hash)) = loaded else {
        let name = engine.state.borrow().dom.full_name(&engine.reflection, module);
        let message = if studio_only {
            format!("Module {name} exists only in Studio (its source is not in the project)")
        } else {
            format!("Module {name} has no source")
        };
        return error_result(lua, message, 0);
    };
    let (source_len, chunk_text) = match &source {
        Source::Local(bytes) => (bytes.len(), ChunkText::Bytes(bytes)),
        Source::Shared(bytes) => (bytes.len(), ChunkText::Bytes(bytes)),
        Source::File(file) => (file.len(), ChunkText::File(file)),
    };

    engine.modules.borrow_mut().records.insert(key, Record::loading());
    // (a module's first require loads its chunk: cost.rs required, by its source's bytes)
    let loading = crate::dispatch::cost::required(source_len, engine.options.server());
    match compile_in_with(lua, engine, module, chunk_text, precompiled, hash, vm, key.2, true) {
        Ok(chunk) => {
            // Studio prepares a new source once, before entering the chunk. A second instance
            // still loads it. File-backed modules must never read a file for the work clock.
            let mut work = loading;
            if engine.options.studio
                && !engine.options.edit_mode()
                && matches!(engine.options.run_context, crate::dispatch::RunContext::Client | crate::dispatch::RunContext::Server)
                && vm == Vm::Game
                && !harness && !json && !studio_only && path.is_none()
                && let Source::Local(bytes) = source
                && engine.modules.borrow_mut().prepared_modules.insert(bytes.clone())
            {
                work += crate::dispatch::cost::prepare_module(&bytes);
            }
            engine.state.borrow().sched.charge(work);
            Ok(LuaMultiValue::from_iter([LuaValue::Number(3.0), LuaValue::Function(chunk), instance_value(lua, engine, module)?]))
        }
        Err(error) => {
            // A source that does not compile fails the module as an error in its chunk does: the compiler's message (named by the
            // module itself) is logged once as an error, with no stack and no ScriptContext.Error, and this require and every later
            // one raise LOAD_FAILED, a fixed Source too (measured, a 0.747 playing client: tools/parity/probes/script_env.luau)
            let message = super::super::super::scheduler::error_message(&error);
            engine.output_error_with_script(message, None, None, false);
            finish(lua, engine, key, Err(LOAD_FAILED));
            error_result(lua, LOAD_FAILED.into(), 0)
        }
    }
}
