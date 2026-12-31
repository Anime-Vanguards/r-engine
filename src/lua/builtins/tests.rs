use super::*;
use crate::{Emulator, Engine, Options, mount::ProjectSpec};

/// Unregistered C wrapper over `require_body` so `luaS_newlstr` reports into `LUA_WORK_STRBYTES`.
unsafe extern "C-unwind" fn probe_require(state: *mut ffi::lua_State) -> c_int {
    // SAFETY: invoked by Luau with the same upvalues as `require_function_for`.
    unsafe { require_body(state) }
}

#[test]
fn cached_long_string_require_reuses_interned_string_via_bridge() {
    let emulator = Emulator::start(Engine::new(Options { mode: "play".into(), ..Options::default() }).unwrap(), &ProjectSpec::default()).unwrap();
    let (lua, engine) = (&*emulator.lua, &emulator.engine);
    crate::scheduler::step(lua, engine, Some(1.0 / 60.0)).unwrap();
    let workspace = engine.world().workspace;
    let env = crate::lua::modules::environment_in(lua, engine, workspace, crate::lua::vms::Vm::Game).unwrap();
    let api = crate::lua::raw::api(engine).expect("raw api");
    let api_val = LuaValue::LightUserData(std::rc::Rc::as_ptr(&api) as *mut std::ffi::c_void);
    let fail = lua.create_action(c"", |_, _| Err(LuaError::message("fell back to require_ask"))).unwrap();
    let upvalues = LuaMultiValue::from(vec![LuaValue::Nil, LuaValue::Nil, LuaValue::Function(fail), LuaValue::Nil, api_val]);
    // SAFETY: all five upvalues match `require_function_for` and are consumed by `lua_pushcclosurek`.
    let probe: LuaFunction = unsafe { lua.create_c_function(c"require_probe", probe_require, &upvalues, None) }.unwrap();
    let real: LuaFunction = lua.load_in("=Test", "return require", &env).and_then(|f| f.call_one(&[])).and_then(|v| v.read()).unwrap();
    let loop_req: LuaFunction = lua.load_in("=test", "return function(req, m, n) local out for _ = 1, n do out = req(m) end return out end", &env).and_then(|f| f.call_one(&[])).and_then(|v| v.read()).unwrap();
    let strbytes = || -> u64 {
        let mut total = 0;
        // SAFETY: reads the VM's global work counters without changing the stack.
        unsafe { lua.with_state(1, |s| total = (*crate::cost::lua_workcounters(s)).hostops[crate::cost::STRBYTES_SLOT]).unwrap() };
        total
    };
    for (name, len, per_call) in [("BelowCutoff", BRIDGED_STRING_MIN - 1, (BRIDGED_STRING_MIN - 1) as u64), ("AtCutoff", BRIDGED_STRING_MIN, 0)] {
        let src = format!(r#"return "a\x00\xff\xfe\x80" .. string.rep("x", {})"#, len - 5);
        let mut expected = b"a\x00\xff\xfe\x80".to_vec();
        expected.resize(len, b'x');
        let mut state = engine.state.borrow_mut();
        let id = crate::instance::create_named(&mut state, &engine.reflection, engine.reflection.class_id("ModuleScript").unwrap(), name);
        state.dom.at_mut(id).set_source(Some(std::rc::Rc::from(src.as_bytes())));
        crate::instance::set_parent(&mut state, &engine.reflection, &engine.hooks.borrow(), id, Some(workspace)).unwrap();
        drop(state);
        let module = crate::lua::instance_value(lua, engine, id).unwrap();
        let thread = lua.create_thread(&loop_req).unwrap();
        crate::scripts::set_thread(lua, &thread, Some(&env), 0);
        let crate::luau::Resume::Returned(values) = thread.resume(&[real.clone().into(), module.clone(), 1usize.into()]).unwrap() else { panic!("no result") };
            let first: LuaString = values[0].read().unwrap();
        assert_eq!(&*first.bytes().unwrap(), expected.as_slice(), "{name} first bytes");
        for (kind, req, expected_strbytes) in [("real", real.clone(), 0), ("probe", probe.clone(), per_call * 16)] {
            let before = strbytes();
            let crate::luau::Resume::Returned(values) = lua.create_thread(&loop_req).unwrap().resume(&[req.into(), module.clone(), 16usize.into()]).unwrap() else { panic!("no result") };
            let got: LuaString = values[0].read().unwrap();
            assert_eq!(strbytes() - before, expected_strbytes, "{name} {kind} STRBYTES");
            assert_eq!(got, first, "{name} {kind} equality");
        }
    }
}
