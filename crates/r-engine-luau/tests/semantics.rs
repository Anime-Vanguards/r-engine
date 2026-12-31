// SPDX-License-Identifier: GPL-2.0-or-later
use r_engine_luau::{ffi::*, *};
use std::{cell::Cell, rc::Rc};
fn number(v: &Value) -> f64 {
    v.as_number().unwrap()
}
fn string(v: &Value) -> String {
    v.to_str().unwrap()
}

#[test]
fn stack_and_refs() -> Result<()> {
    let lua = Lua::new()?;
    let t = lua.create_table()?;
    let f = lua.load("=echo", "return ...")?;
    let key = Value::String(lua.create_string(b"a\0\xff")?);
    let r = lua.registry_ref(&key)?;
    let id = r.slot();
    drop(r);
    let r = lua.registry_ref(&key)?;
    assert_eq!(r.slot(), id);
    assert!(lua.raw_equal(&key, &r.get()?)?);
    let before = lua.references().live;
    for i in 0..10_000 {
        t.raw_set(&key, &Value::Number(i as f64))?;
        let values = f.call(&[t.raw_get(&key)?, Value::Nil, key.clone()])?;
        assert_eq!(number(&values[0]), i as f64);
        assert!(matches!(values[1], Value::Nil));
        assert!(lua.raw_equal(&values[2], &key)?);
        assert_eq!(lua.stack_top()?, 0);
    }
    assert_eq!(lua.references().live, before);
    assert!(matches!(f.call(&vec![Value::Nil; 8000]), Err(Error::Stack)));
    assert_eq!(lua.stack_top()?, 0);
    let refs = (0..20_000).map(|_| lua.registry_ref(&key)).collect::<Result<Vec<_>>>()?;
    assert_eq!(lua.references().live, before + 20_000);
    drop(refs);
    assert_eq!(lua.references().live, before);
    let other = Lua::new()?;
    assert!(matches!(other.registry_ref(&key), Err(Error::WrongVm)));
    drop(lua);
    assert!(matches!(t.field("x"), Err(Error::Closed)));
    Ok(())
}
#[test]
fn quota_and_drop() -> Result<()> {
    let l = Lua::with_ref_limit(2)?;
    let t = l.create_table()?;
    let a = l.create_string("a")?;
    assert!(l.create_table().is_err());
    assert_eq!(l.stack_top()?, 0);
    drop((t, a));
    assert_eq!(l.references().live, 0);
    let nil = l.registry_ref(&Value::Nil)?;
    assert!(matches!(nil.get()?, Value::Nil));
    assert_eq!(l.references().live, 0);
    Ok(())
}
#[test]
fn errors_are_values() -> Result<()> {
    let lua = Lua::new()?;
    let g = lua.globals()?;
    g.set_field("bad", Value::Function(lua.create_function(c"bad", |_, _| Err(Error::at_caller("bad field")))?))?;
    g.set_field(
        "plain",
        Value::Function(lua.create_function(c"plain", |_, _| Err(Error::message("plain\0message")))?),
    )?;
    g.set_field("raise", Value::Function(lua.create_function(c"raise", |_, a| Err(Error::Raised(a[0].clone())))?))?;
    let script = lua
        .load("=spec", "local ok,e = pcall(function()\n  bad()\nend)\nlocal _,p=pcall(plain)\nreturn ok,e,type(e),p")?;
    let v = script.call(&[])?;
    assert!(matches!(v[0], Value::Boolean(false)));
    assert_eq!(string(&v[1]), "spec:2: bad field");
    assert_eq!(string(&v[2]), "string");
    assert_eq!(string(&v[3]), "plain\0message");
    lua.eval("local t={} local ok,v=xpcall(function() raise(t) end,function(x) return x end) assert(not ok and v==t) local ok,n=pcall(raise,nil) assert(not ok and n==nil) local _,e=pcall(bad) assert(e=='bad field')")?;
    let f = lua.load("=raiser", "raise(...)")?;
    let values = lua.eval(
        "return {},newproxy(true),nil,false,21,buffer.create(2),function()end,coroutine.running(),vector.create(1,2,3)",
    )?;
    for v in values {
        let Err(Error::Raised(caught)) = f.call(std::slice::from_ref(&v)) else { panic!("lost raised value") };
        assert!(lua.raw_equal(&v, &caught)?);
    }
    assert_eq!(lua.stack_top()?, 0);
    Ok(())
}
#[test]
fn reentrant_and_panic() -> Result<()> {
    let l = Lua::new()?;
    let f = l.create_function(c"reenter", |lua, args| {
        assert_eq!(lua.stack_top()?, 1);
        let got = lua.load("=inner", "return ...")?.call(args)?;
        assert_eq!(lua.stack_top()?, 1);
        Ok(got)
    })?;
    l.globals()?.set_field("reenter", Value::Function(f))?;
    l.globals()?.set_field("oops", Value::Function(l.create_function(c"oops", |_, _| panic!("test panic"))?))?;
    l.eval("local t={} assert(reenter(t)==t) local ok,v=pcall(oops) assert(not ok and v=='Rust callback panicked')")?;
    assert_eq!(l.stack_top()?, 0);
    Ok(())
}
#[test]
fn coroutine_and_handlers() -> Result<()> {
    let l = Lua::new()?;
    let f = l.create_yieldable(c"pause", |lua, args| {
        let me = lua.current_thread()?;
        assert_eq!(me.status()?, LUA_CORUN);
        assert!(me.resume(&[]).is_err());
        Ok(CallbackReturn::Yield(args.iter().cloned().collect()))
    })?;
    l.globals()?.set_field("pause", Value::Function(f))?;
    for source in [
        "local ok,a,b=pcall(pause,17,nil) return ok,a,b",
        "return xpcall(function() return pause(17,nil) end,function(e)return e end)",
    ] {
        let co = l.create_thread(&l.load("=yield", source)?)?;
        let Resume::Yielded(v) = co.resume(&[])? else { panic!() };
        assert_eq!(number(&v[0]), 17.0);
        assert!(matches!(v[1], Value::Nil));
        assert_eq!(co.status()?, LUA_COSUS);
        let Resume::Returned(v) = co.resume(&[Value::Number(12.), Value::Boolean(false)])? else { panic!() };
        assert!(matches!(&v[..], [Value::Boolean(true), Value::Number(12.), Value::Boolean(false)]));
        assert!(co.resume(&[]).is_err());
    }
    let co = l.create_thread(&l.load("=raise", "return pcall(function() coroutine.yield() end)")?)?;
    assert!(matches!(co.resume(&[])?, Resume::Yielded(_)));
    let Resume::Returned(ret) = co.resume_error(Value::Number(44.))? else { panic!() };
    assert!(matches!(&ret[..], [Value::Boolean(false), Value::Number(44.)]));
    let co = l.create_thread(&l.load("=failed", "error(...,0)")?)?;
    assert!(matches!(co.resume(&[Value::Boolean(false)]), Err(Error::Raised(Value::Boolean(false)))));
    assert!(l.eval("pause(1)").is_err());
    assert_eq!(l.stack_top()?, 0);
    Ok(())
}
struct Tracked(Rc<Cell<usize>>, Option<Table>);
impl Drop for Tracked {
    fn drop(&mut self) {
        if let Some(t) = &self.1 {
            self.0.set(if t.raw_len().is_err() { self.0.get() + 1 } else { 9999 });
        } else {
            self.0.set(self.0.get() + 1);
        }
    }
}
#[test]
fn tags_raw_reservation_is_exclusive_before_installation() -> Result<()> {
    let lua = Lua::new()?;
    assert!(lua.reserve_raw_tag(0).is_err());
    assert!(lua.reserve_raw_tag(255).is_err());
    lua.reserve_raw_tag(73)?;
    assert!(lua.reserve_raw_tag(73).is_err());
    assert!(lua.register_userdata::<u8>(73, &lua.create_table()?).is_err());
    assert!(lua.create_userdata(73, 1u8).is_err());
    lua.register_userdata::<u8>(74, &lua.create_table()?)?;
    assert!(lua.reserve_raw_tag(74).is_err());
    Ok(())
}

#[test]
fn tags_gc_and_close() -> Result<()> {
    let l = Lua::new()?;
    let count = Rc::new(Cell::new(0));
    let mt = l.create_table()?;
    l.register_userdata::<Tracked>(73, &mt)?;
    assert!(l.register_userdata::<f64>(73, &mt).is_err());
    assert!(l.register_userdata::<u8>(0, &mt).is_err());
    assert!(l.register_userdata::<u8>(128, &mt).is_err());
    assert!(l.create_userdata(73, 5u32).is_err());
    let base = l.references().live;
    let v = l.create_userdata(73, Tracked(count.clone(), Some(l.create_table()?)))?;
    assert_eq!(v.tag()?, 73);
    assert!(v.with::<f64, _>(|_| ()).is_err());
    v.with::<Tracked, _>(|_| l.gc_collect())??;
    assert_eq!(count.get(), 0);
    drop(v);
    l.gc_collect()?;
    assert_eq!(count.get(), 1);
    assert_eq!(l.references().live, base);
    let keep = l.create_userdata(73, Tracked(count.clone(), None))?;
    let captured = Tracked(count.clone(), None);
    let func = l.create_function(c"hold", move |_, _| {
        let _ = &captured;
        Ok(MultiValue::new())
    })?;
    drop(l);
    assert_eq!(count.get(), 3);
    drop((keep, func));
    assert_eq!(count.get(), 3);
    Ok(())
}
#[test]
fn tagged_metamethods_and_atoms() -> Result<()> {
    let l = Lua::new()?;
    l.set_user_atom(|s| if s == b"Plus" { 42 } else { -1 })?;
    let mt = l.create_table()?;
    mt.set_field("__type", Value::String(l.create_string("Point")?))?;
    mt.set_field(
        "__index",
        Value::Function(l.create_function(c"__index", |_, args| {
            if string(&args[1]) != "X" {
                return Err(Error::at_caller("bad member"));
            }
            Ok(MultiValue::from([Value::Number(args[0].as_userdata()?.with::<Cell<f64>, _>(Cell::get)?)]))
        })?),
    )?;
    mt.set_field(
        "__newindex",
        Value::Function(l.create_function(c"__newindex", |_, args| {
            args[0].as_userdata()?.with::<Cell<f64>, _>(|v| v.set(number(&args[2])))?;
            Ok(MultiValue::new())
        })?),
    )?;
    mt.set_field(
        "__namecall",
        Value::Function(l.create_function(c"__namecall", |lua, args| {
            assert_eq!(lua.namecall_atom()?, Some(("Plus".into(), 42)));
            Ok(MultiValue::from([Value::Number(
                args[0].as_userdata()?.with::<Cell<f64>, _>(Cell::get)? + number(&args[1]),
            )]))
        })?),
    )?;
    l.register_userdata::<Cell<f64>>(3, &mt)?;
    l.globals()?.set_field("p", Value::UserData(l.create_userdata(3, Cell::new(4.0))?))?;
    l.eval("assert(typeof(p)=='Point') assert(p.X==4) p.X=5 assert(p:Plus(2)==7) local ok,e=pcall(function() return p.Y end) assert(not ok and e=='chunk:1: bad member',e)")?;
    Ok(())
}
unsafe extern "C-unwind" fn raw(l: *mut lua_State) -> i32 {
    unsafe {
        lua_pushnumber(l, lua_tonumber(l, 1) + lua_tonumber(l, lua_upvalueindex(1)));
    }
    1
}
#[test]
fn raw_callback_and_tables() -> Result<()> {
    let l = Lua::new()?;
    let f = unsafe { l.create_c_function(c"add", raw, &[Value::Number(13.)], None) }?;
    assert_eq!(number(&f.call(&[Value::Number(4.)])?[0]), 17.);
    let t = l.eval(
        "return setmetatable({},{__index=function(t,k) error(k,0) end,__newindex=function() error(false,0) end})",
    )?;
    let t = t[0].as_table()?;
    let k = Value::Number(3.);
    let caught = t.get(&k);
    assert!(
        matches!(caught, Err(Error::Raised(Value::Number(3.)))),
        "got {caught:?}, text {}",
        caught.as_ref().err().map(|e| e.to_string()).unwrap_or_default()
    );
    assert!(matches!(t.set(&k, &k), Err(Error::Raised(Value::Boolean(false)))));
    for key in [Value::Table(l.create_table()?), Value::String(l.create_string("3")?), Value::Boolean(false)] {
        let Err(Error::Raised(got)) = t.get(&key) else { panic!("missing metamethod error") };
        assert!(l.raw_equal(&key, &got)?);
    }
    t.raw_set(&k, &k)?;
    assert_eq!(number(&t.get(&k)?), 3.);
    assert!(t.raw_set(&Value::Nil, &k).is_err());
    t.set_readonly(true)?;
    assert!(t.raw_set(&k, &k).is_err());
    assert_eq!(l.stack_top()?, 0);
    Ok(())
}
#[test]
fn compilation_sandbox_and_buffer() -> Result<()> {
    let l = Lua::new()?;
    let Err(e) = l.load("=broken", "local =") else { panic!() };
    assert!(e.to_string().starts_with("broken:1: "), "{e}");
    let env = l.create_table()?;
    env.set_field("key", Value::Number(5.))?;
    let code = Compiler::default().compile(b"return key")?;
    assert_eq!(number(&l.load_bytecode("=env", &code, Some(&env))?.call(&[])?[0]), 5.);
    l.sandbox()?;
    l.eval("owned=5 assert(owned==5) assert(not pcall(function() math.sin=nil end))")?;
    let b = l.create_buffer([4, 5, 6])?;
    l.load("=b", "buffer.writeu8(...,1,7)")?.call(&[Value::Buffer(b.clone())])?;
    assert_eq!(b.to_bytes()?, [4, 7, 6]);
    Ok(())
}
#[test]
fn json() -> Result<()> {
    let l = Lua::new()?;
    let json = serde_json::json!({"a":[1,2.25,true,"💼",null,[],{}],"b":null});
    assert_eq!(l.to_json(&l.from_json(&json)?)?, json);
    let plain = l.from_json_plain(&json)?;
    assert!(matches!(plain.as_table()?.field("b")?, Value::Nil));
    assert!(plain.as_table()?.field("a")?.as_table()?.metatable()?.is_none());
    for src in ["local t={} t.x=t return t", "return { [2]=1 }", "return {1,x=2}", "return 0/0", "return function()end"]
    {
        assert!(l.to_json(&l.eval(src)?[0]).is_err());
    }
    assert_eq!(l.stack_top()?, 0);
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn interrupt() -> Result<()> {
    let l = Lua::new()?;
    let cancel = Cancel::default();
    let watch = l.watch_vm(cancel.clone(), "job timed out")?;
    let worker = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(5));
        cancel.fire();
    });
    let result = l.eval("while true do end");
    worker.join().unwrap();
    assert_eq!(result.unwrap_err().to_string(), "job timed out");
    assert_eq!(l.eval("return 1").unwrap_err().to_string(), "job timed out");
    drop(watch);
    assert_eq!(number(&l.eval("return 1")?[0]), 1.);
    Ok(())
}
#[test]
fn counter_switches() -> Result<()> {
    let l = Lua::new()?;
    l.work_counting(true)?;
    l.cold_tracking(true)?;
    let f = l.load("=work", "local a={} for i=1,20 do a[i]=i end return a")?;
    l.cold_frame()?;
    l.cold_step()?;
    f.call(&[])?;
    let c = l.work_counters()?;
    assert!(c.ops.iter().sum::<u64>() > 0 && c.objects > 0);
    assert!(c.coldprotos > 0);
    l.work_counting(false)?;
    f.call(&[])?;
    assert_eq!(l.work_counters()?.ops, c.ops);
    Ok(())
}
#[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
#[test]
fn native() -> Result<()> {
    let l = Lua::new()?;
    if unsafe { luau_codegen_supported() } == 0 {
        return Ok(());
    }
    let f = l.load("=jit", "local x=... local a=1 for i=1,x do a+=x end return a")?;
    assert!(f.compile_native()?);
    assert_eq!(number(&f.call(&[Value::Number(5.)])?[0]), 26.);
    Ok(())
}

#[test]
fn forward_yield_and_rethrow() -> Result<()> {
    let l = Lua::new()?;
    let body = l.load("=body", "local a=coroutine.yield(...) if a then error(a,0) end return 1,nil,3")?;
    let wrapper = l.wrap_yieldable(c"service", &body)?;
    let f = l.load("=client", "return pcall(...)")?;
    for fail in [false, true] {
        let co = l.create_thread(&f)?;
        let Resume::Yielded(y) = co.resume(&[Value::Function(wrapper.clone()), Value::Number(7.)])? else { panic!() };
        assert_eq!(number(&y[0]), 7.);
        let Resume::Returned(v) = co.resume(&[Value::Boolean(fail)])? else { panic!() };
        if fail {
            assert!(matches!(&v[..], [Value::Boolean(false), Value::Boolean(true)]));
        } else {
            assert!(matches!(&v[..], [Value::Boolean(true), Value::Number(1.), Value::Nil, Value::Number(3.)]));
        }
    }
    Ok(())
}
#[test]
fn app_lifetime_memory_and_alignment() -> Result<()> {
    #[repr(align(16))]
    struct Matrix([f32; 16]);
    let l = Lua::new()?;
    let weak = l.weak();
    l.set_app_data(13usize)?;
    *l.app_data_mut::<usize>().unwrap() += 1;
    assert_eq!(l.remove_app_data::<usize>()?, Some(14));
    l.register_userdata::<Matrix>(22, &l.create_table()?)?;
    let m = l.create_userdata(22, Matrix([5.; 16]))?;
    assert_eq!(m.with::<Matrix, _>(|x| x.0[15])?, 5.);
    let f = l.load("=large", "return buffer.create(2000000)")?;
    l.set_memory_limit(l.used_memory() + 64 * 1024);
    assert!(f.call(&[]).is_err());
    l.set_memory_limit(0);
    assert_eq!(l.stack_top()?, 0);
    assert_eq!(number(&l.eval("return 2")?[0]), 2.);
    drop(l);
    assert!(weak.try_upgrade().is_none());
    Ok(())
}
#[test]
fn scoped_watch_composes_with_host_interrupts() -> Result<()> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static SAMPLES: AtomicUsize = AtomicUsize::new(0);
    static TIMEOUTS: AtomicUsize = AtomicUsize::new(0);
    unsafe extern "C-unwind" fn sample(_: *mut lua_State, gc: i32) {
        if gc < 0 {
            SAMPLES.fetch_add(1, Ordering::Relaxed);
        }
    }
    unsafe extern "C-unwind" fn timeout(_: *mut lua_State, gc: i32) {
        if gc < 0 {
            TIMEOUTS.fetch_add(1, Ordering::Relaxed);
        }
    }
    let lua = Lua::new()?;
    unsafe { lua.set_watch_poll(timeout) };
    let cancel = Cancel::default();
    let watch = lua.watch_vm(cancel.clone(), "cancelled")?;
    lua.eval("return 1")?;
    assert!(TIMEOUTS.load(Ordering::Relaxed) > 0);
    unsafe { lua.set_native_interrupt(sample) };
    lua.eval("return 2")?;
    let samples = SAMPLES.load(Ordering::Relaxed);
    assert!(samples > 0);
    cancel.fire();
    assert_eq!(lua.eval("return 3").unwrap_err().to_string(), "cancelled");
    drop(watch);
    lua.eval("return 4")?;
    assert!(SAMPLES.load(Ordering::Relaxed) > samples);
    Ok(())
}

#[test]
fn pre_cancel_and_restore_interrupt() -> Result<()> {
    let l = Lua::new()?;
    l.set_interrupt(|| Some("outer"))?;
    let c = Cancel::default();
    c.fire();
    let w = l.watch_vm(c, "inner")?;
    assert_eq!(l.eval("return 1").unwrap_err().to_string(), "inner");
    drop(w);
    assert_eq!(l.eval("return 1").unwrap_err().to_string(), "outer");
    l.clear_interrupt()?;
    assert_eq!(number(&l.eval("return 1")?[0]), 1.);
    Ok(())
}
#[test]
fn cloned_root_survives_reuse_and_handles_are_vm_local() -> Result<()> {
    let l = Lua::new()?;
    let t = l.create_table()?;
    let name = Value::String(l.create_string("hello")?);
    t.raw_push(&name)?;
    let v = Value::Table(t.clone());
    let root = l.registry_ref(&v)?;
    let other = root.clone();
    let id = other.slot();
    drop((root, t, v));
    let interim = l.registry_ref(&name)?;
    assert_ne!(interim.slot(), id);
    assert_eq!(other.get()?.as_table()?.raw_len()?, 1);
    drop(other);
    let next = l.registry_ref(&name)?;
    assert_eq!(next.slot(), id);
    drop((next, interim, name));
    assert_eq!(l.references().live, 0);
    Ok(())
}
#[test]
fn exact_stack_limit_and_long_errors() -> Result<()> {
    let l = Lua::new()?;
    let f = l.load("=limit", "return select('#', ...)")?;
    assert_eq!(number(&f.call(&vec![Value::Nil; 7999])?[0]), 7999.);
    assert!(matches!(f.call(&vec![Value::Nil; 8000]), Err(Error::Stack)));
    let deep = l.create_function(c"overflow", |_, _| Ok(vec![Value::Nil; 8001].into()))?;
    assert!(deep.call(&[]).is_err());
    let msg = "literal\nstack traceback:\nkeep me".repeat(1024);
    let text = msg.clone();
    let e = l.create_function(c"error", move |_, _| Err(Error::message(text.clone())))?;
    assert_eq!(e.call(&[]).unwrap_err().to_string(), msg);
    assert_eq!(l.stack_top()?, 0);
    Ok(())
}
#[test]
fn engine_options_and_environment() -> Result<()> {
    let l = Lua::new()?;
    let profile = Compiler {
        optimization: 2,
        vector_library: Some(c"Vector3".to_owned()),
        vector_ctor: Some(c"new".to_owned()),
        vector_type: Some(c"Vector3".to_owned()),
        flush_floats: true,
        mutable_globals: vec![c"@fields:game".to_owned()],
        ..Compiler::default()
    };
    let bytes = profile.compile(b"return answer,2^-1074")?;
    let f = l.load_bytecode("=compiler", &bytes, None)?;
    let e = l.create_table()?;
    e.set_field("answer", Value::Number(12.))?;
    f.set_environment(&e)?;
    assert_eq!(f.environment()?.pointer()?, e.pointer()?);
    let got = f.call(&[])?;
    // Luau/FloatMode.h uses SSE FTZ on x64 only. Other targets retain
    // gradual underflow even when the host requests a flushing scope.
    let expected = if cfg!(target_arch = "x86_64") { 0.0 } else { f64::from_bits(1) };
    assert_eq!(number(&got[0]), 12.);
    assert_eq!(number(&got[1]).to_bits(), expected.to_bits());
    Ok(())
}
#[test]
fn text_loads_use_the_vm_compiler_unless_overridden() -> Result<()> {
    let lua = Lua::new()?;
    lua.sandbox()?;
    let env = lua.globals()?;
    let game = lua.create_table()?;
    game.set_field("answer", Value::Number(1.))?;
    env.set_field("game", Value::Table(game.clone()))?;
    lua.set_compiler(Compiler { mutable_globals: vec![c"@fields:game".to_owned()], ..Compiler::default() });
    let source = "return game.answer";
    let direct = lua.load("=direct", source)?;
    let explicit = lua.load_source("=explicit", source.as_bytes(), &Compiler::default(), Some(&env))?;
    let scoped = lua.load_in("=scoped", source, &env)?;
    game.set_field("answer", Value::Number(2.))?;
    assert_eq!(number(&direct.call_one(&[])?), 2.);
    assert_eq!(number(&explicit.call_one(&[])?), 1.);
    assert_eq!(number(&scoped.call_one(&[])?), 2.);
    Ok(())
}
#[test]
fn single_result_coercion_and_checked_stack() -> Result<()> {
    let l = Lua::new()?;
    let f = l.create_function_one(c"num", |lua, args| {
        let Some(n) = lua.coerce_number(&args[0])? else { return Ok(Value::Nil) };
        Ok(Value::String(lua.coerce_string(&Value::Number(n + 1.))?.unwrap()))
    })?;
    let v = Value::String(l.create_string("0x10")?);
    assert_eq!(f.call(std::slice::from_ref(&v))?[0].to_str()?, "17");
    assert!(matches!(&f.call(&[Value::Nil])?[..], [Value::Nil]));
    assert!(l.coerce_string(&Value::Boolean(false))?.is_none());
    unsafe {
        l.with_state(1, |_| -> Result<()> {
            l.push_value(&v)?;
            assert!(l.raw_equal(&v, &l.stack_value(-1)?)?);
            assert!(l.stack_value(2).is_err());
            assert!(l.stack_value(i32::MIN).is_err());
            Ok(())
        })??;
    }
    assert_eq!(l.stack_top()?, 0);
    let b = l.create_buffer([0, 1, 2, 3])?;
    b.write_bytes(1, &[9, 8])?;
    let mut out = [0; 2];
    b.read_bytes(1, &mut out)?;
    assert_eq!(out, [9, 8]);
    assert!(b.write_bytes(usize::MAX, &[3]).is_err());
    assert!(b.read_bytes(3, &mut out).is_err());
    assert_eq!(b.to_bytes()?, [0, 9, 8, 3]);
    Ok(())
}

#[test]
fn stack_growth_under_budget() -> Result<()> {
    let l = Lua::new()?;
    let f = l.load("=echo", "return ...")?;
    let co = l.create_thread(&f)?;
    let args = vec![Value::Nil; 4096];
    l.set_memory_limit(l.used_memory());
    assert!(matches!(f.call(&args), Err(Error::Stack)));
    assert_eq!(l.stack_top()?, 0);
    l.set_memory_limit(0);
    unsafe { l.with_state(args.len() + 1, |_| ())? };
    l.set_memory_limit(l.used_memory());
    assert!(matches!(co.resume(&args), Err(Error::Stack)));
    l.set_memory_limit(0);
    assert!(matches!(co.resume(&[Value::Number(9.)])?, Resume::Returned(v) if number(&v[0]) == 9.));
    assert_eq!(l.stack_top()?, 0);
    Ok(())
}

#[test]
fn reset_grown_coroutine_under_budget() -> Result<()> {
    let l = Lua::new()?;
    let fail = l.create_function_one(c"fail", |lua, _| {
        lua.set_memory_limit(lua.used_memory());
        Err(Error::Raised(Value::Number(17.)))
    })?;
    l.globals()?.set_field("fail", Value::Function(fail))?;
    let co = l.create_thread(&l.load("=fail", "fail()")?)?;
    let err = co.resume(&vec![Value::Nil; 1024]).unwrap_err();
    l.set_memory_limit(0);
    assert!(matches!(err, Error::Raised(Value::Number(17.))));
    assert_eq!(co.status()?, LUA_COFIN);
    assert_eq!(l.stack_top()?, 0);
    assert_eq!(number(&l.eval("return 42")?[0]), 42.);
    Ok(())
}

#[test]
fn callback_addresses_and_results() -> Result<()> {
    let l = Lua::new()?;
    let mut pointers = Vec::new();
    for kind in [CallbackKind::Library, CallbackKind::Served] {
        let f = l.create_function_with_trampoline(c"echo", kind, |_, args| Ok(args.iter().cloned().collect()))?;
        let ptr = unsafe {
            l.with_state(1, |state| {
                l.push_value(&Value::Function(f.clone()))?;
                Ok::<_, Error>(lua_tocfunction(state, -1).unwrap())
            })??
        };
        assert!(std::ptr::fn_addr_eq(ptr, kind.trampoline()));
        pointers.push(ptr);
        for n in 0..=7 {
            let args = (0..n).map(|i| Value::Number(i as f64)).collect::<Vec<_>>();
            let out = f.call(&args)?;
            assert_eq!(out.len(), n);
            assert_eq!(out.is_empty(), n == 0);
            for (i, v) in out.clone().into_iter().enumerate() {
                assert_eq!(number(&v), i as f64);
            }
        }
    }
    assert!(std::ptr::fn_addr_eq(pointers[0], Lua::callback_trampoline()));
    assert!(!std::ptr::fn_addr_eq(pointers[0], pointers[1]));
    assert!(pointers.iter().all(|&entry| !std::ptr::fn_addr_eq(entry, Lua::host_trampoline())));
    Ok(())
}

#[test]
fn inline_spill_and_root_lifetime() -> Result<()> {
    let l = Lua::new()?;
    let mut values = MultiValue::default();
    for _ in 0..6 {
        values.push(Value::Table(l.create_table()?));
    }
    assert_eq!(l.references().live, 6);
    let mut iter = values.into_iter();
    drop(iter.next());
    assert_eq!(l.references().live, 5);
    drop(iter);
    assert_eq!(l.references().live, 0);
    let mut values = MultiValue::from([Value::Nil]);
    assert!(matches!(values.clone().into_iter().next(), Some(Value::Nil)));
    values.push(Value::Number(1.));
    assert_eq!(number(&values[1]), 1.);
    assert_eq!(MultiValue::from(vec![Value::Nil; 5]).len(), 5);
    Ok(())
}

#[test]
fn raw_updates_preserve_barriers_and_readonly() -> Result<()> {
    let l = Lua::new()?;
    let t = l.create_table()?;
    for k in [Value::Number(1.), Value::Number(-2.5), Value::String(l.create_string("key")?)] {
        t.raw_set(&k, &Value::Number(1.))?;
        t.raw_set(&k, &Value::Number(2.))?;
        assert_eq!(number(&t.raw_get(&k)?), 2.);
        t.set_readonly(true)?;
        assert!(t.raw_set(&k, &Value::Number(3.)).is_err());
        t.set_readonly(false)?;
        t.raw_set(&k, &Value::Table(l.create_table()?))?;
        l.gc_collect()?;
        t.raw_get(&k)?.as_table()?;
        t.raw_set(&k, &Value::Nil)?;
        assert!(matches!(t.raw_get(&k)?, Value::Nil));
    }
    assert!(t.raw_set(&Value::Number(f64::NAN), &Value::Nil).is_err());
    Ok(())
}

#[test]
fn json_decode_uses_constant_vm_stack_space() -> Result<()> {
    let l = Lua::new()?;
    let mut json = serde_json::json!(42);
    for _ in 0..32 {
        json = serde_json::json!({"next": json});
    }
    let table = l.from_json(&json)?;
    let fill = LUAI_MAXCSTACK - 3;
    let decoded = unsafe {
        l.with_state(fill as usize, |state| {
            lua_settop(state, fill);
            l.to_json(&table)
        })??
    };
    assert_eq!(decoded, json);
    assert_eq!(l.stack_top()?, 0);
    Ok(())
}

#[test]
fn callback_stack_growth_fails_cleanly() -> Result<()> {
    let l = Lua::new()?;
    let f = l.create_function(c"large", |lua, _| {
        lua.set_memory_limit(lua.used_memory());
        Ok(vec![Value::Nil; 4096].into())
    })?;
    let result = f.call(&[]);
    l.set_memory_limit(0);
    assert!(result.is_err());
    assert_eq!(l.stack_top()?, 0);
    assert_eq!(number(&l.eval("return 3")?[0]), 3.);
    Ok(())
}

#[test]
fn errors_are_values_and_compile_diagnostics_are_not_bytecode() -> Result<()> {
    assert!(Compiler::default().compile("return return").is_err());
    let lua = Lua::new()?;
    let error = lua.load("=broken", "return return").unwrap_err();
    assert!(matches!(error, Error::Raised(Value::String(ref s)) if s.to_string_lossy().contains("broken:1:")));
    Ok(())
}

#[test]
fn raw_updates_preserve_coroutine_identity_and_root_limits() -> Result<()> {
    let lua = Lua::with_ref_limit(4)?;
    let table = lua.create_table_with_capacity(2, 0)?;
    let callback = lua.load("=handler", "return 42")?;
    let thread = lua.create_thread(&callback)?;
    let address = thread.state();
    table.raw_put(1, &thread)?;
    table.raw_put(2, &callback)?;
    let other = Lua::new()?;
    assert!(matches!(table.raw_put(1, other.current_thread()?), Err(Error::WrongVm)));
    assert!(matches!(thread.reuse(&other, &callback), Err(Error::WrongVm)));
    let kept: Thread = table.raw_read(1)?;
    assert_eq!(kept.state(), address);
    assert_eq!(lua.references().live, 4);
    assert!(table.raw_lookup(2).is_err());
    assert_eq!(table.raw_lookup(3)?, Value::Nil);
    drop(kept);
    drop(thread);
    lua.gc_collect()?;
    let kept: Thread = table.raw_read(1)?;
    assert_eq!(kept.state(), address);
    table.raw_put(1, Value::Nil)?;
    assert_eq!(table.raw_lookup(1)?, Value::Nil);
    table.raw_put(1, &kept)?;
    let entry: Function = table.raw_read(2)?;
    assert_eq!(entry.identity(), callback.identity());
    assert!(matches!(kept.resume(&[])?, Resume::Returned(v) if number(&v[0]) == 42.));
    assert!(kept.reuse(&lua, &entry)?);
    assert!(matches!(kept.resume(&[])?, Resume::Returned(v) if number(&v[0]) == 42.));
    assert_eq!(lua.stack_top()?, 0);
    Ok(())
}

#[test]
fn interrupt_forwards_gc_even_when_cancelled() -> Result<()> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static GC: AtomicUsize = AtomicUsize::new(0);
    unsafe extern "C-unwind" fn sample(_: *mut lua_State, gc: i32) {
        if gc >= 0 {
            GC.fetch_add(1, Ordering::Relaxed);
        }
    }
    let lua = Lua::new()?;
    unsafe { lua.set_native_interrupt(sample) };
    let cancel = Cancel::default();
    let _watch = lua.watch_vm(cancel.clone(), "cancelled")?;
    cancel.fire();
    // Only incremental steps emit the start/end notifications.
    unsafe { lua.with_protected_state(1, |l| lua_gc(l, LUA_GCSTEP, 1))? };
    assert!(GC.load(Ordering::Relaxed) >= 2);
    assert_eq!(lua.eval("return 1").unwrap_err().to_string(), "cancelled");
    Ok(())
}

#[test]
fn stack_protection_unwinds_locals_and_restores_prefix() -> Result<()> {
    let lua = Lua::new()?;
    let drops = Rc::new(Cell::new(0));
    unsafe {
        lua.with_state(1, |l| {
            lua_pushinteger(l, 42);
            let error = lua.with_protected_state(1, |state| {
                let _guard = Tracked(drops.clone(), None);
                lua_pushinteger(state, 17);
                lua_error(state);
            }).unwrap_err();
            assert!(matches!(error, Error::Raised(Value::Number(17.))));
            assert_eq!(drops.get(), 1);
            assert_eq!(lua_gettop(l), 1);
            assert_eq!(lua_tointeger(l, -1), 42);
        })?;
    }
    lua.set_memory_limit(lua.used_memory());
    let result = unsafe { lua.with_protected_state(1, |l| lua_createtable(l, 4096, 0)) };
    lua.set_memory_limit(0);
    assert!(matches!(result, Err(Error::Allocation)));
    assert_eq!(lua.stack_top()?, 0);
    assert_eq!(number(&lua.eval("return 42")?[0]), 42.);
    Ok(())
}

#[test]
fn coroutine_finalizer_runner_discards_results() -> Result<()> {
    let lua = Lua::new()?;
    let entry = lua.load("=return", r#"
        coroutine.finally(coroutine.running(), function()
            runner = coroutine.running()
            return 17, 18
        end)
        return 42, true
    "#)?;
    let Resume::Returned(values) = lua.create_thread(&entry)?.resume(&[])? else { panic!() };
    assert!(matches!(&values[..], [Value::Number(42.), Value::Boolean(true)]));
    assert_eq!(string(&lua.eval("return coroutine.status(runner)")?[0]), "dead");
    Ok(())
}

#[test]
fn coroutine_finalizer_runner_finishes_and_drains_nested_callbacks() -> Result<()> {
    let lua = Lua::new()?;
    let entry = lua.load("=nested", r#"
        events = {}
        coroutine.finally(coroutine.running(), function()
            runner = coroutine.running()
            for i = 1, 2 do
                coroutine.finally(runner, function(status, a, b)
                    table.insert(events, i .. status .. a .. tostring(b))
                end)
            end
            return 17, 18
        end)
        if ... then error(23, 0) end
        return 42, true
    "#)?;
    for fail in [false, true] {
        let result = lua.create_thread(&entry)?.resume(&[Value::Boolean(fail)]);
        if fail {
            assert!(matches!(result, Err(Error::Raised(Value::Number(23.)))));
        } else {
            assert!(matches!(result?, Resume::Returned(_)));
        }
        let values = lua.eval("return coroutine.status(runner), table.concat(events, ',')")?;
        assert_eq!(string(&values[0]), "dead");
        let event = if fail { "error23nil" } else { "finished42true" };
        assert_eq!(string(&values[1]), format!("2{event},1{event}"));
        assert_eq!(lua.stack_top()?, 0);
    }
    Ok(())
}

#[test]
fn coroutine_finalizer_runner_bounds_self_registration() -> Result<()> {
    let lua = Lua::new()?;
    let entry = lua.load("=nested", r#"
        local function again()
            coroutine.finally(coroutine.running(), again)
        end
        again()
        return 42
    "#)?;
    let err = lua.create_thread(&entry)?.resume(&[]).unwrap_err();
    assert!(err.to_string().contains("too many nested finalizers"));
    assert_eq!(lua.stack_top()?, 0);
    assert_eq!(number(&lua.eval("return 42")?[0]), 42.);
    Ok(())
}

#[test]
fn coroutine_finally_on_direct_resume() -> Result<()> {
    let lua = Lua::new()?;
    let entry = lua.load("=finally", r#"
        local thread = coroutine.running()
        events = {}
        for i = 1, 2 do
            coroutine.finally(thread, function(status, a, b)
                table.insert(events, i .. status .. a .. tostring(b))
            end)
        end
        coroutine.yield()
        if ... then error(17, 0) end
        return 42, true
    "#)?;
    for fail in [false, true] {
        let co = lua.create_thread(&entry)?;
        assert!(matches!(co.resume(&[Value::Boolean(fail)])?, Resume::Yielded(_)));
        assert_eq!(number(&lua.eval("return #events")?[0]), 0.);
        let result = co.resume(&[]);
        if fail {
            assert!(matches!(result, Err(Error::Raised(Value::Number(17.)))));
        } else {
            let Resume::Returned(values) = result? else { panic!() };
            assert!(matches!(&values[..], [Value::Number(42.), Value::Boolean(true)]));
        }
        let event = if fail { "error17nil" } else { "finished42true" };
        assert_eq!(string(&lua.eval("return table.concat(events, ',')")?[0]), format!("2{event},1{event}"));
        assert!(co.resume(&[]).is_err());
        assert_eq!(lua.stack_top()?, 0);
    }
    Ok(())
}
