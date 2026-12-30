#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use mlua::{ffi, prelude::*};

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
    let lua = Lua::new();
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
        let value: LuaValue = lua.load(format!("return {source}")).eval().expect(source);
        let sent = capture(&lua, &engine, &value, 1, &mut Tally::default()).unwrap_or_else(|_| panic!("{source} is refused"));
        assert_eq!(matches!(sent, Sent::Numbers(_)), numbers, "{source}");
        let same: LuaFunction = lua
            .load("return function(A, B) if A == B then return false end for K, V in A do if B[K] ~= V and V == V then return false end end for K, V in B do if A[K] == nil then return false end end return true end")
            .eval()
            .expect("same");
        for (way, crossed) in [("rebuilt", false), ("in another VM", true)] {
            let back = rebuild_in(&lua, &engine, &sent, crossed).expect(source);
            assert!(same.call::<bool>((&value, back)).expect("compared"), "{source} {way}");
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

/// `globals::ReuseBridge` shares ownership of the bridge table's `LuaRegistryKey` via `Rc<BridgeSlot>`,
/// so dropping `raw::Api` while the VM lives cannot free or recycle the registry slot.
#[test]
fn reuse_bridge_survives_dropping_raw_api() {
    let engine = Engine::new(Options::default()).expect("engine");
    let lua = Lua::new();
    crate::lua::start(&lua, &engine).expect("start");
    let f1: LuaFunction = lua.load("return function(x) return x + 1 end").eval().expect("f1");
    let f2: LuaFunction = lua.load("return function(x) return x * 10 end").eval().expect("f2");
    let thread = lua.create_thread(f1).expect("thread");
    assert_eq!(thread.resume::<i64>(2).expect("first run"), 3);
    assert_eq!(thread.status(), LuaThreadStatus::Finished);

    // Drop `raw::Api` while the VM stays alive, then churn registry slots so any unreffed slot would be recycled.
    engine.lua.borrow_mut().raw = None;
    let _decoys: Vec<LuaRegistryKey> = (0..64).map(|n| lua.create_registry_value(n).expect("decoy")).collect();

    assert!(crate::lua::globals::reuse_thread(&lua, &thread, &f2));
    assert_eq!(thread.resume::<i64>(4).expect("reused run"), 40);
}

/// Dropping `raw::Api` while its VM stays open, as the tests here do, takes the Instance destructor with it (raw.rs `impl
/// Drop for Api`): the VM frees its Instances (game, workspace) at its close, and their destructor wrote into the freed Api.
#[test]
fn dropping_raw_api_with_its_vm_open_takes_the_instance_destructor() {
    let engine = Engine::new(Options::default()).expect("engine");
    let lua = Lua::new();
    crate::lua::start(&lua, &engine).expect("start");
    let game = crate::lua::instance_value(&lua, &engine, engine.world().game).expect("game");
    assert!(crate::lua::instance_id(&game).is_some());
    let destructor = || unsafe { ffi::lua_getuserdatadtor(lua.state(), crate::lua::raw::INSTANCE_TAG) };
    assert!(destructor().is_some());
    engine.lua.borrow_mut().raw = None;
    let detached = destructor().is_none();
    if !detached {
        // (closing the VM would free its Instances into the freed Api: the test fails rather than corrupting the heap)
        std::mem::forget((game, lua));
        panic!("the Instance destructor outlived its Api");
    }
    drop(game);
    lua.gc_collect().expect("collect");
    drop(lua);
}

/// When `raw::push_bridged` returns `false`, `push_sent_on_stack` surfaces `StackError` rather than
/// leaving a table construction one slot short.
#[test]
fn push_sent_on_stack_surfaces_push_bridged_failure() {
    let engine = Engine::new(Options::default()).expect("engine");
    let lua = Lua::new();
    crate::lua::start(&lua, &engine).expect("start");
    let f: LuaFunction = lua.load("return function() end").eval().expect("f");
    let sent = Sent::Table(vec![(Key::Index(1), Sent::Value(LuaValue::Function(f)))]);

    // Removing `raw::Api` makes `raw::push_bridged` return `false`.
    engine.lua.borrow_mut().raw = None;
    let state = lua.state();
    let top = unsafe { ffi::lua_gettop(state) };
    let result = unsafe { push_sent_on_stack(state, &lua, &engine, &sent, false) };
    unsafe { ffi::lua_settop(state, top) };
    assert!(matches!(result, Err(LuaError::StackError)), "expected StackError, got {result:?}");
    assert_eq!(unsafe { ffi::lua_gettop(state) }, top);
}
