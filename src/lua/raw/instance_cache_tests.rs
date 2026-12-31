#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;
use crate::{Emulator, Options, lua::globals::CallOutcome, mount::ProjectSpec, profiler};

const FILL: &str = "local function fill(n, p)\n\tlocal t = table.create(n)\n\
        \tfor i = 1, n do t[i] = Instance.new('Folder', p) end\n\treturn t\nend\n";

fn emulator() -> Emulator {
    let options = Options { mode: "play".into(), physics: false, local_player: false, ..Options::default() };
    Emulator::start(Engine::new(options).expect("engine"), &ProjectSpec::default()).expect("start")
}

fn run_luau(emulator: &Emulator, source: &str) -> crate::luau::MultiValue {
    let call = emulator.run("CacheTest", source).expect("run");
    match call.outcome().expect("outcome") {
        CallOutcome::Finished(values) => values,
        CallOutcome::Failed(message, trace) => panic!("test script failed: {message}\n{}", trace.unwrap_or_default()),
        CallOutcome::Pending => panic!("test script yielded"),
    }
}

fn gc_collect_all(lua: &Lua, engine: &Engine) -> usize {
    lua.gc_collect().expect("gc pass 1");
    lua.gc_collect().expect("gc pass 2");
    collect(lua, engine).expect("engine collect")
}

fn assert_no_rehash_cliff(lua: &Lua, max_events: u64, max_keys: u64, body: impl FnOnce()) {
    let _lock = crate::luau_profile::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let main = unsafe { ffi::lua_mainthread(lua.state()) };
    unsafe {
        assert!(profiler::vm::start(main, false, None, None), "vm profile start");
        profiler::memory::start(main, u64::MAX, false, None);
    }
    let result = catch_unwind(AssertUnwindSafe(body));
    let rehashes = unsafe { profiler::memory::stop(main) }.expect("allocations").rehashes;
    unsafe { profiler::vm::free(main) };
    if let Err(payload) = result {
        std::panic::resume_unwind(payload);
    }
    assert_eq!(rehashes.script_events, 0, "unexpected script rehashes: {rehashes:?}");
    assert!(rehashes.events <= max_events, "expected <= {max_events} engine rehashes, got {rehashes:?}");
    assert!(rehashes.keys <= max_keys, "expected <= {max_keys} keys moved, got {rehashes:?}");
}

fn cliff_geometry(boot: usize) -> (usize, usize, usize) {
    let p = (boot * 8).next_power_of_two().max(4096);
    let n_keep = p / 2 + 64;
    (n_keep, p - boot - n_keep - 16, p / 4)
}

#[test]
fn instance_cache_does_not_rehash_per_slot_across_weak_hole() {
    let emulator = emulator();
    let (n_keep, n_drop, n_tail) = cliff_geometry(emulator.engine.state.borrow().dom.slot_count() + 1);
    let functions = run_luau(&emulator, &format!(
        "{FILL}local keep, drop_lo, bridge = fill({n_keep}), fill({n_drop}), nil\n\
             return function() drop_lo = nil end,\n\
             function() bridge = fill(64) bridge[32] = nil end,\n\
             function() assert(#fill({n_tail}) == {n_tail} and #keep == {n_keep} and bridge[1] ~= nil) end"
    ));
    let [clear_lo, make_hole, make_tail] = [0, 1, 2].map(|i| functions[i].read::<LuaFunction>().unwrap());
    clear_lo.call_void(&[]).expect("clear_lo");
    emulator.lua.gc_collect().expect("gc drop_lo");
    make_hole.call_void(&[]).expect("make_hole");
    emulator.lua.gc_collect().expect("gc bridge hole");
    assert_no_rehash_cliff(&emulator.lua, 8, 64, || make_tail.call_void(&[]).expect("tail"));
}

#[test]
fn anchor_table_does_not_rehash_per_slot_across_detached_hole() {
    let emulator = emulator();
    let (n_keep, n_drop, n_tail) = cliff_geometry(emulator.engine.state.borrow().dom.slot_count() + 2);
    // Strong Luau references keep the weak cache dense while detaching leaves holes only in the anchors.
    let make_tail: LuaFunction = run_luau(&emulator, &format!(
        "{FILL}local root = Instance.new('Folder', workspace)\n\
             local keep, drop_lo = fill({n_keep}, root), fill({n_drop}, root)\n\
             for i = 1, {n_drop} do drop_lo[i].Parent = nil end\n\
             local bridge = fill(64, root)\n\
             bridge[32].Parent = nil\n\
             return function() assert(#fill({n_tail}, root) == {n_tail} and #keep == {n_keep} and #drop_lo == {n_drop} and bridge[32] ~= nil) end"
    ))[0].read().expect("unpack");
    assert_no_rehash_cliff(&emulator.lua, 16, 128, || make_tail.call_void(&[]).expect("tail"));
}

#[test]
fn instance_cache_preserves_identity_collection_reuse_and_anchors() {
    const COUNT: usize = 2560; // spans 3 pages (0..1023, 1024..2047, 2048..3071)
    let emulator = emulator();
    let (lua, engine) = (&*emulator.lua, &emulator.engine);
    let live = || engine.state.borrow().dom.live_count();
    gc_collect_all(lua, engine);
    let base_live = live();
    let check_identity = |table: &LuaTable, label: &str| {
        let mut bumped = 0usize;
        for i in 1..=(COUNT as i64) {
            let ud: LuaAnyUserData = table.raw_read(i).expect("userdata");
            let id = instance_of_ud(&ud).expect("instance id");
            bumped += usize::from(id.generation > 0);
            match instance_value(lua, engine, id).expect("instance_value") {
                LuaValue::UserData(via_rust) => assert_eq!(via_rust.identity(), ud.identity(), "{label}: identity at {i}"),
                other => panic!("{label}: expected UserData at {i}, got {other:?}"),
            }
        }
        bumped
    };

    let make_batch = format!("{FILL}return fill({COUNT})");
    let batch: LuaTable = run_luau(&emulator, &make_batch)[0].read().expect("unpack");
    check_identity(&batch, "initial");
    let stale_id = instance_of_ud(&batch.raw_read::<LuaAnyUserData>(1025).expect("page 2 ud")).expect("stale id");
    drop(batch);
    assert!(gc_collect_all(lua, engine) >= COUNT, "all unparented instances collected across pages");
    assert_eq!(live(), base_live);
    assert!(instance_value(lua, engine, stale_id).is_err(), "freed instance id must error");

    let reused: LuaTable = run_luau(&emulator, &make_batch)[0].read().expect("unpack");
    assert!(check_identity(&reused, "reused") >= 2000, "expected widespread slot reuse with bumped generations");
    drop(reused);
    gc_collect_all(lua, engine);
    assert_eq!(live(), base_live);

    let verify_and_destroy: LuaFunction = run_luau(&emulator, &format!(
        "local root = Instance.new('Folder', workspace)\n\
             for i = 1, {COUNT} do Instance.new('Folder', root) end\n\
             return function()\n\
                 local a, b = root:GetChildren(), root:GetChildren()\n\
                 assert(#a == {COUNT} and rawequal(a[1], b[1]) and rawequal(a[1025], b[1025]) and rawequal(a[{COUNT}], b[{COUNT}]))\n\
                 root:Destroy()\n\
             end"
    ))[0].read().expect("unpack");
    lua.gc_collect().expect("gc while anchored");
    let (live_while_anchored, anchored_count, _) = stats(engine);
    assert!(anchored_count >= COUNT && live_while_anchored >= COUNT, "anchored={anchored_count}, live={live_while_anchored}");
    collect(lua, engine).expect("collect clears anchor pages");
    assert_eq!(stats(engine).1, 0, "collect must clear all anchor pages");
    lua.gc_collect().expect("gc after anchor clear");
    let (live_after_clear, _, _) = stats(engine);
    assert!(live_after_clear + 2000 <= live_while_anchored, "before={live_while_anchored}, after={live_after_clear}");
    verify_and_destroy.call_void(&[]).expect("rematerialize and destroy");
    drop(verify_and_destroy);
    // The direct Lua call leaves Destroy's deferred disconnects holding the instances until the scheduler drains them.
    crate::scheduler::flush_deferred(lua, engine).expect("finish Destroy");
    gc_collect_all(lua, engine);
    assert_eq!(live(), base_live, "destroyed anchored subtree must free completely");
}

#[test]
fn instance_tag_cannot_replace_typed_userdata() {
    let lua = Lua::new().unwrap();
    let engine = Engine::new(Options::default()).unwrap();
    lua.register_userdata::<String>(INSTANCE_TAG as u8, &lua.create_table().unwrap()).unwrap();
    let err = install(&lua, &engine).unwrap_err();
    assert!(err.to_string().contains("userdata tag already registered"));
    assert!(api(&engine).is_none());
    assert!(set_metatable(&lua, lua.create_table().unwrap()).is_err());
    let ud = lua.create_userdata(INSTANCE_TAG as u8, String::from("still typed")).unwrap();
    assert_eq!(ud.with::<String, _>(Clone::clone).unwrap(), "still typed");
    assert_eq!(instance_of_ud(&ud), None);
}

#[test]
fn instance_tag_cannot_be_registered_after_install() {
    let em = emulator();
    let err = em.lua.register_userdata::<String>(INSTANCE_TAG as u8, &em.lua.create_table().unwrap()).unwrap_err();
    assert!(err.to_string().contains("userdata tag already registered"));
    assert!(em.lua.create_userdata(INSTANCE_TAG as u8, String::new()).is_err());
    run_luau(&em, "assert(Instance.new('Folder').Name == 'Folder')");
}

#[test]
fn retained_lua_keeps_instance_closures_and_userdata_alive_until_close() {
    for retain in [false, true] {
        let em = emulator();
        let weak = em.lua.weak();
        let engine = std::rc::Rc::downgrade(&em.engine);
        let api = std::rc::Rc::downgrade(&api(&em.engine).unwrap());
        let probe = run_luau(&em, "local f = Instance.new('Folder') local new = Instance.new return function() local c = new('Folder', f) return f.Name, c:IsA('Folder'), c.Parent == f end");
        let probe = probe[0].read::<LuaFunction>().unwrap();
        let held = retain.then(|| weak.try_upgrade().unwrap());
        drop(em);
        if let Some(lua) = held {
            assert!(api.upgrade().is_some());
            lua.gc_collect().unwrap();
            let values = probe.call(&[]).unwrap();
            assert_eq!(values[0].to_str().unwrap(), "Folder");
            assert!(matches!(&values[1..], [LuaValue::Boolean(true), LuaValue::Boolean(true)]));
        }
        assert!(weak.try_upgrade().is_none());
        assert!(api.upgrade().is_none());
        assert!(engine.upgrade().is_none());
        assert!(matches!(probe.call(&[]), Err(crate::luau::Error::Closed)));
    }
}
