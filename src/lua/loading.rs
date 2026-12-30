//! `loadstring` and `debug.loadmodule`: Luau a script compiles while it runs. Measured in Studio 0.747 (a headless play
//! session's client and server, each capture taken twice: tools/parity/probes/loadstring.luau).
//!
//! `loadstring(source, chunkname?)`:
//! - A client has none, and a server only where ServerScriptService.LoadStringEnabled is on: the call raises
//!   `loadstring() is not available`, whatever its arguments. (A server whose LoadStringEnabled is off was not measured:
//!   Roblox's documentation gives it the same answer.)
//! - The chunk's name is the second argument, else the source itself, as Luau reads a chunk name: `=Name` and `@Name`
//!   are `Name`, anything else `[string "<its first line>"]`.
//! - The function runs in the calling script's environment (`getfenv(f)` is `getfenv(1)` of the caller, a global it
//!   assigns is the script's), and `setfenv` replaces that for this function alone.
//! - A source that does not compile answers `nil, message`, the message under the chunk's name.
//! - A number is taken as its text; no argument and other types raise Luau's argument errors.
//! - The text ends at its first NUL byte, as a C string does.
//!
//! `debug.loadmodule(module)`:
//! - It raises `debug.loadmodule is not enabled.` unless the run turns it on, as Jest Lua's guide has a Studio do
//!   with FFlagEnableLoadModule ([`crate::runtime::Options::load_module`]).
//! - Anything but one ModuleScript raises `Attempted to call loadmodule with invalid argument(s).` (a Script, a
//!   LocalScript and a second argument included).
//! - It answers `function, nil, cleanup`: the module's current Source compiled as `require` compiles it (named by the
//!   module's full name when it is loaded, `script` the module) and not run. Each load is a function and an environment
//!   of its own, each call runs the source again, and `require` of the same module neither sees nor changes them.
//! - A source that does not compile answers `nil, message`: two values.
//!
//! - The cleanup function answers nothing, and the function runs after it. What it releases is not measured. Jest Lua calls the
//!   cleanup of every module a test file loaded as it tears the file down, and here that lets go of what the load's code left
//!   waiting (release_loads): its connections are disconnected, and its threads in task.wait, task.delay, task.defer and :Wait()
//!   never resume. Each file loads its own copy of all it requires, so whole games stayed in memory by their Heartbeat handlers:
//!   13 MB a file, 5 GB by the end of one game's tests. `R_ENGINE_LOADMODULE_KEEP=1`: it releases nothing.

use std::rc::Rc;

use mlua::prelude::*;

use super::{Args, Ret, modules, raise, values};
use crate::runtime::{Engine, scheduler, value::Value};


/// Whether this run's scripts have `loadstring`: a server's, with ServerScriptService.LoadStringEnabled on in the place
/// or by [`crate::runtime::Options::load_string`].
fn load_string_enabled(engine: &Engine) -> bool {
    if !engine.options.server() {
        return false;
    }
    if engine.options.load_string {
        return true;
    }
    let Some(service) = crate::runtime::services::find_service(engine, engine.world().game, "ServerScriptService") else { return false };
    let Some(property) = engine.reflection.name_id("LoadStringEnabled") else { return false };
    matches!(engine.state.borrow().dom.raw_get(service, property), Some(Value::Bool(true)))
}

/// An argument Luau's `luaL_checklstring` takes: a string, or a number as its text.
fn text(lua: &Lua, value: &LuaValue) -> Option<Vec<u8>> {
    match value {
        LuaValue::String(text) => Some(text.as_bytes().to_vec()),
        LuaValue::Integer(_) | LuaValue::Number(_) => lua.coerce_string(value.clone()).ok().flatten().map(|text| text.as_bytes().to_vec()),
        _ => None,
    }
}

fn until_nul(mut bytes: Vec<u8>) -> Vec<u8> {
    if let Some(end) = bytes.iter().position(|&byte| byte == 0) {
        bytes.truncate(end);
    }
    bytes
}

pub fn loadstring(lua: &Lua, engine: &Rc<Engine>, args: LuaMultiValue) -> Ret {
    if !load_string_enabled(engine) {
        return raise("loadstring() is not available");
    }
    let count = args.len();
    let args = Args::new(args);
    if count == 0 {
        return raise("missing argument #1 to 'loadstring' (string expected)");
    }
    let Some(source) = text(lua, args.get(0)) else {
        return raise(format!("invalid argument #1 to 'loadstring' (string expected, got {})", args.get(0).type_name()));
    };
    let source = until_nul(source);
    let name = match args.get(1) {
        LuaValue::Nil => source.clone(),
        value => match text(lua, value) {
            Some(name) => until_nul(name),
            None => return raise(format!("invalid argument #2 to 'loadstring' (string expected, got {})", value.type_name())),
        },
    };
    // (the running thread's globals, as a client's chunk runs in them: a module's function on a script's thread loads in the
    // script's environment, a thread setfenv(0) gave a table in that table; measured, a 0.747 server, scripts.rs. The harness's
    // own environment is the harness's alone, as getfenv keeps it (lua/builtins.rs install_environment_guard): game code on the
    // harness's thread, which the harness called, loads in its caller's environment)
    let env = match crate::runtime::scripts::thread_globals(lua) {
        Some(globals) if modules::is_harness_env(lua, &globals) => {
            let caller = super::builtins::calling_environment(lua);
            if caller.as_ref().is_some_and(|env| modules::is_harness_env(lua, env)) {
                globals
            } else {
                match caller {
                    Some(env) => env,
                    None => return raise("'loadstring' cannot reach the harness's environment"),
                }
            }
        }
        globals => match globals.or_else(|| super::builtins::calling_environment(lua)) {
            Some(env) => env,
            None => lua.globals(),
        },
    };
    // (text whatever its first byte is: a chunk of bytecode is not loaded, Luau's lexer refuses it as text)
    let chunk = lua
        .load(source.as_slice())
        .set_mode(mlua::chunk::ChunkMode::Text)
        .set_compiler(modules::compiler())
        .set_name(String::from_utf8_lossy(&name))
        .set_environment(env);
    match modules::load(lua, engine, chunk) {
        Ok(function) => Ok(values([LuaValue::Function(function)])),
        Err(error) => Ok(values([LuaValue::Nil, LuaValue::String(lua.create_string(scheduler::error_message(&error))?)])),
    }
}
