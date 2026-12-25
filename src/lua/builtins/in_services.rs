//! What the crate `services` has of `lua::builtins`, which itself is in `script`

use super::*;
use mlua::prelude::*;
use super::super::cfunction;

/// print or warn (`kind`): each argument written as `tostring` writes it (its `__tostring` called from here), a SharedTable
/// marked first as a client marks one it writes (lua/shared_table.rs `mark_value`, through `mark`), joined by spaces and handed to
/// `output` (prelude.luau's former Stringify and Print, as they did).
pub fn output_function(lua: &Lua, kind: &'static str, output: LuaFunction, mark: LuaFunction) -> LuaResult<LuaFunction> {
    let extras = vec![LuaValue::String(lua.create_string(kind)?), LuaValue::Function(output), LuaValue::Function(mark)];
    cfunction::raw(lua, kind, output_body, None, extras)
}

/// The scripts' require, one global function as a client's is (every script's environment reads it through its metatable,
/// lua/modules.rs environment_in): the module's value, through `begin` and `run` (lua/modules.rs require_begin and require_run,
/// as prelude.luau Require answers them). It finds the requiring script as a client does, at each call: the nearest Luau function
/// up the stack (C functions such as pcall passed over, and the engine's own Luau, which runs in the VM's globals), whose
/// environment's own `script` (read raw, as it is at the call: a `setfenv` or a write of `script` changes it) is the script a
/// path is resolved from, and whose environment's metatable says which VM's records to read (an Actor's VM: lua/vms.rs env_realm).
/// With no Luau function on the stack (`coroutine.create(require)`) a path raises; an Instance is required in the realm of the thread's
/// own script globals. Measured, a
/// 0.747 playing client and a server: tools/parity/probes/script_env.luau. A module that must load has its chunk run on a thread of
/// its own (require_run, as a client does), and one whose chunk yielded, or whose loading another thread began, is waited for (a
/// yield, then the asking again). It is wired to `engine`'s raw API so cached `require(ModuleScript)` hits return directly from C
/// without stack walks, `RequireBegin` calls, or per-call mlua registry handles.
#[doc(hidden)]
pub fn require_function(lua: &Lua, engine: &std::rc::Rc<crate::Engine>, begin: LuaFunction, run: LuaFunction) -> LuaResult<LuaFunction> {
    let api = super::super::raw::api(engine).expect("the raw API, installed before the script environment");
    let api = LuaValue::LightUserData(mlua::LightUserData(std::rc::Rc::as_ptr(&api) as *mut std::ffi::c_void));
    let extras = vec![LuaValue::Function(begin), LuaValue::Function(run), api];
    cfunction::raw(lua, "require", require_body, Some(require_resume), extras)
}

/// coroutine.create or wrap (`name`): the VM's own (`native`), after charging the script for the thread it makes as task.spawn
/// does (cost.rs THREAD, through `charge`) and checking its function here, so an error names the line that called it.
pub fn coroutine_function(lua: &Lua, name: &'static str, native: LuaFunction, charge: LuaFunction, seconds: f64, made: LuaFunction) -> LuaResult<LuaFunction> {
    let extras = vec![LuaValue::Function(native), LuaValue::Function(charge), LuaValue::Number(seconds), LuaValue::Function(made)];
    cfunction::raw(lua, name, coroutine_body, None, extras)
}
