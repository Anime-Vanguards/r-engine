#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use crate::luau::{ffi, prelude::*};

use super::{COPY_BYTES, COPY_VALUES, Key, Sent, Tally, capture, copy_price, push_sent_on_stack, rebuild_in, too_large};
use crate::{Engine, Options};

/// A copy's tally passes the guard's last value and refuses the next, and refuses a byte past [`COPY_BYTES`] with or
/// without a value; server.luau's walk keeps the same guard
#[test]
fn a_copy_stops_one_past_rees_guard() {
    let mut tally = Tally { values: COPY_VALUES - 1, bytes: 0 };
    assert_eq!(tally.add(0), Ok(()));
    assert_eq!(tally.add(0), Err(too_large(COPY_VALUES, "values")));
    let mut tally = Tally::default();
    assert_eq!(tally.add(COPY_BYTES as usize), Ok(()));
    assert_eq!(tally.add_bytes(1), Err(too_large(COPY_BYTES, "bytes")));
    let mut tally = Tally::default();
    assert_eq!(tally.add(COPY_BYTES as usize + 1), Err(too_large(COPY_BYTES, "bytes")));
    let line = r_engine::lua::stubs::in_kinds::SERVER.lines().find(|line| line.starts_with("local COPY_VALUES = ")).expect("server.luau's guard");
    assert_eq!(line.trim_end(), format!("local COPY_VALUES = {COPY_VALUES}"));
}

/// An array of numbers is copied without its keys and arrives as it was sent, and an array that is not numbers alone from its first
/// slot on (a hole, another value among them) as its entries; either costs a client the same as its entries did, to the bit.
#[test]
fn an_array_of_numbers_arrives_and_costs_as_its_entries() {
    let engine = Engine::new(Options::default()).expect("engine");
    let lua = Lua::new().expect("VM");
    crate::lua::start(&lua, &engine).expect("start");
    // (each case, and whether it is copied as numbers)
    let cases = [
        ("{ 1, 2.5, -0.0, 0/0, math.huge }", true),
        ("table.create(1000, 0.1)", true),
        ("{ 1, 2, nil, 4 }", false),
        ("{ nil, 2, 3 }", false),
        ("{ 1, 2, 'three' }", false),
        ("{ 'one', 2, 3 }", false),
        ("{ true, 2 }", false),
        ("{}", false),
        ("{ a = 1 }", false),
    ];
    for (source, numbers) in cases {
        let value: LuaValue = lua.load("=Test", &format!("return {source}")).and_then(|f| f.call_one(&[])).and_then(|v| v.read()).expect(source);
        let sent = capture(&lua, &engine, &value, 1, &mut Tally::default()).unwrap_or_else(|_| panic!("{source} is refused"));
        assert_eq!(matches!(sent, Sent::Numbers(_)), numbers, "{source}");
        let same: LuaFunction = lua.load("=Test", "return function(A, B) if A == B then return false end for K, V in A do if B[K] ~= V and V == V then return false end end for K, V in B do if A[K] == nil then return false end end return true end").and_then(|f| f.call_one(&[])).and_then(|v| v.read())
            .expect("same");
        for (way, crossed) in [("rebuilt", false), ("in another VM", true)] {
            let back = rebuild_in(&lua, &engine, &sent, crossed).expect(source);
            assert!(same.call_one(&[(&value).into(), back]).and_then(|v| v.read::<bool>()).expect("compared"), "{source} {way}");
        }
        let entries = match &sent {
            Sent::Numbers(numbers) => Sent::Table(numbers.iter().enumerate().map(|(at, &number)| (Key::Index(at as i64 + 1), Sent::Value(LuaValue::Number(number)))).collect()),
            _ => continue,
        };
        let price = |sent: &Sent| {
            let mut tables = 0;
            (copy_price(sent, true, &mut tables).to_bits(), tables)
        };
        assert_eq!(price(&sent), price(&entries), "{source}");
    }
}

/// Recycled threads own their handles independently of the raw Instance API.
#[test]
fn thread_reuse_survives_detaching_raw_api() {
    let engine = Engine::new(Options::default()).expect("engine");
    let lua = Lua::new().expect("VM");
    crate::lua::start(&lua, &engine).expect("start");
    let f1: LuaFunction = lua.load("=Test", "return function(x) return x + 1 end").and_then(|f| f.call_one(&[])).and_then(|v| v.read()).expect("f1");
    let f2: LuaFunction = lua.load("=Test", "return function(x) return x * 10 end").and_then(|f| f.call_one(&[])).and_then(|v| v.read()).expect("f2");
    let thread = lua.create_thread(&f1).expect("thread");
    let crate::luau::Resume::Returned(values) = thread.resume(&[2.into()]).expect("first run") else { panic!("expected return") };
    assert_eq!(values[0].read::<i64>().unwrap(), 3);
    assert!(matches!(thread.status(), Ok(crate::luau::ffi::LUA_COFIN)));

    // Detach the engine's lookup while the VM stays alive, then churn registry slots so any unreffed slot would be recycled.
    engine.lua.borrow_mut().raw = None;
    let _decoys: Vec<LuaRegistryKey> = (0..64).map(|n| lua.registry_ref(&LuaValue::Number(n as f64)).expect("decoy")).collect();

    assert!(crate::lua::globals::reuse_thread(&lua, &thread, &f2));
    let crate::luau::Resume::Returned(values) = thread.resume(&[4.into()]).expect("reused run") else { panic!("expected return") };
    assert_eq!(values[0].read::<i64>().unwrap(), 40);
}

/// Removing the engine's lookup must leave both the destructor and the API alive through VM close.
#[test]
fn the_vm_owns_the_instance_destructor_and_its_api() {
    let engine = Engine::new(Options::default()).expect("engine");
    let lua = Lua::new().expect("VM");
    crate::lua::start(&lua, &engine).expect("start");
    let game = crate::lua::instance_value(&lua, &engine, engine.world().game).expect("game");
    let api = engine.lua.borrow_mut().raw.take().unwrap();
    assert!(api.upgrade().is_some());
    assert!(unsafe { ffi::lua_getuserdatadtor(lua.state(), crate::lua::raw::INSTANCE_TAG) }.is_some());
    drop(game);
    lua.gc_collect().expect("collect");
    drop(lua);
    assert!(api.upgrade().is_none());
}

/// A foreign handle fails without leaking a half-built table out of the stack frame.
#[test]
fn push_sent_on_stack_rejects_foreign_root() {
    let engine = Engine::new(Options::default()).expect("engine");
    let lua = Lua::new().expect("VM");
    let foreign = Lua::new().expect("VM");
    crate::lua::start(&lua, &engine).expect("start");
    let f = foreign.load("=foreign", "return 1").expect("f");
    let sent = Sent::Table(vec![(Key::Index(1), Sent::Value(LuaValue::Function(f)))]);
    let state = lua.state();
    let top = unsafe { ffi::lua_gettop(state) };
    let result = unsafe { lua.with_protected_state(5, |state| push_sent_on_stack(state, &lua, &engine, &sent, false)).unwrap() };
    assert!(matches!(result, Err(LuaError::WrongVm)), "expected WrongVm, got {result:?}");
    assert_eq!(unsafe { ffi::lua_gettop(state) }, top);
}

/// Reusing a slot must not accumulate one write record per generation.
#[test]
fn callback_writes_are_bounded_by_slots() {
    use super::in_script::{CallbackThreads, callback_written, ensure_callback_threads};

    let engine = Engine::new(Options::default()).expect("engine");
    let lua = Lua::new().expect("VM");
    crate::lua::start(&lua, &engine).expect("start");
    ensure_callback_threads(&lua).unwrap();
    // With no old function, recording a write only needs the slot and generation.
    let mut id = engine.world().game;
    let other = engine.world().workspace;
    let before = lua.app_data_ref::<CallbackThreads>().unwrap().writes.get();
    callback_written(&lua, &engine, other, &LuaValue::Nil).unwrap();
    for generation in 1..=128 {
        id.generation = generation;
        callback_written(&lua, &engine, id, &LuaValue::Nil).unwrap();
    }
    let threads = lua.app_data_ref::<CallbackThreads>().unwrap();
    assert_eq!(threads.written_slots(), 2);
    assert_eq!(threads.writes.get(), before + 129);
}
