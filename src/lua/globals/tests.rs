#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use crate::{Emulator, Engine, Options, RunContext, mount::ProjectSpec};

#[test]
fn engine_boot_locks_string_metatable_and_runs_client_server_and_native() {
    let probe = r#"
            assert(getmetatable("") == "The metatable is locked", "string metatable must be locked")
            local ok = pcall(function() setmetatable("", {}) end)
            assert(not ok, "setmetatable on string must fail")
            local v = Vector3.new(3, 4, 12)
            assert(v.Magnitude == 13 and typeof(v) == "Vector3")
            local function hot(n) return n * 3 + 1 end
            local sum = 0
            for i = 1, 25 do sum += hot(i) end
            assert(sum == 1000)
            print("ok", game:GetService("RunService"):IsServer())
        "#;
    for (server, native) in [(false, false), (true, false), (false, true)] {
        let options = Options {
            mode: "play".into(),
            run_context: if server { RunContext::Server } else { RunContext::Client },
            local_player: !server,
            native,
            ..Options::default()
        };
        let emulator = Emulator::start(Engine::new(options).unwrap(), &ProjectSpec::default()).unwrap();
        emulator.run("BootCheck", probe).unwrap();
        emulator.run_until(0.05).unwrap();
        let output = emulator.output();
        let errors: Vec<_> = output.iter().filter(|line| line.kind == "error").map(|line| &line.message).collect();
        assert!(errors.is_empty(), "errors for server={server} native={native}: {errors:?}");
        let expected = if server { "ok true" } else { "ok false" };
        assert!(
            output.iter().any(|line| line.message == expected),
            "missing `{expected}` for server={server} native={native}: {output:?}"
        );
    }
}

/// The instructions counted so far: the engine's Luau and the scripts'
#[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
fn read_counts(lua: &crate::luau::Lua) -> (u64, u64) {
    let mut out = (0u64, 0u64);
    unsafe {
        lua.with_state(16, |state| {
            let c = &*crate::cost::lua_workcounters(state);
            out = (crate::cost::host_instructions(c), c.ops.iter().sum::<u64>());
        })
        .unwrap();
    }
    out
}

#[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
#[test]
fn engine_luau_tiers_up_natively_in_default_and_native_modes_without_jitting_interpreted_user_modules() {
    if unsafe { crate::luau::ffi::luau_codegen_supported() } == 0 {
        return;
    }
    let workload = r#"
            local a = Vector3.new(1, 2, 3)
            local b = Vector3.new(4, 5, 6)
            local acc = 0
            local function step(i)
                local c = Color3.fromRGB(i % 255, 100, 200)
                local u = UDim2.new(0.5, i, 0.25, -i)
                local eq = a:FuzzyEq(b, 0.01)
                local ang = a:Angle(b)
                return ang + c.R + u.X.Offset + (if eq then 1 else 0)
            end
            for i = 1, 2000 do
                acc += step(i)
            end
            print("done", math.floor(acc))
        "#;
    let run_case = |native: bool, interpret_modules: bool, interpret_all: bool, via_module: bool| -> (u64, u64) {
        let options = Options {
            mode: "play".into(),
            run_context: RunContext::Client,
            native,
            ..Options::default()
        };
        let engine = Engine::new(options).unwrap();
        if interpret_all {
            crate::lua::modules::interpret_all_from_start(&engine);
        } else if interpret_modules {
            crate::lua::modules::interpret_modules(&engine);
        }
        let emulator = Emulator::start(engine, &ProjectSpec::default()).unwrap();
        // Enable VM instruction counters even in --native mode so interpreted engine Luau is
        // observable (otherwise --native turns work counting off and host_instructions is always 0).
        crate::cost::set_work_counting(&emulator.lua, true);
        let before = read_counts(&emulator.lua);
        if via_module {
            let script = {
                let mut state = emulator.engine.state.borrow_mut();
                let class = emulator.engine.reflection.class_id("ModuleScript").unwrap();
                let id = crate::instance::create_named(&mut state, &emulator.engine.reflection, class, "LongMod");
                state.dom.at_mut(id).set_source(Some(std::rc::Rc::from(workload.as_bytes())));
                id
            };
            let func = crate::lua::modules::compile_in(&emulator.lua, &emulator.engine, script, workload.as_bytes(), crate::lua::vms::Vm::Game).unwrap();
            crate::lua::globals::call(&emulator.lua, &emulator.engine, func, crate::luau::MultiValue::new()).unwrap();
        } else {
            emulator.run("LongEngineCheck", workload).unwrap();
        }
        emulator.run_until(0.05).unwrap();
        let errors: Vec<_> = emulator.output().into_iter().filter(|l| l.kind == "error").collect();
        assert!(errors.is_empty(), "errors for native={native} interp_mod={interpret_modules} interp_all={interpret_all}: {errors:?}");
        let after = read_counts(&emulator.lua);
        (after.0.saturating_sub(before.0), after.1.saturating_sub(before.1))
    };

    // 1) Default mode with interpret_modules (r-engine run / r-engine record): hot engine Luau compiles
    //    after 16 calls (bounded host instructions), while a module loaded through modules::compile
    //    stays interpreted for the work clock.
    let (default_host, default_mod_user) = run_case(false, true, false, true);
    assert!(
        default_host < 20_000,
        "default mode must tier-compile hot engine Luau (got {default_host} host instructions)"
    );
    assert!(
        default_mod_user > 20_000,
        "default mode with interpret_modules must keep module script interpreted (got {default_mod_user} user instructions)"
    );

    // 2) Default mode direct chunk load (Emulator::run without interpret_all): lua.set_eager_jit(true)
    //    was restored after boot so direct chunks compile natively (fails if restore is removed).
    let (direct_host, direct_user) = run_case(false, false, false, false);
    assert!(
        direct_host < 20_000,
        "default mode direct run must tier-compile hot engine Luau (got {direct_host} host instructions)"
    );
    assert_eq!(
        direct_user, 0,
        "default mode direct chunk must compile natively when JIT is restored after boot (got {direct_user} interpreted user instructions)"
    );

    // 3) --native mode: hot engine Luau compiles after 16 calls (bounded host instructions).
    let (native_host, _native_user) = run_case(true, false, false, true);
    assert!(
        native_host < 20_000,
        "--native mode must tier-compile hot engine Luau (got {native_host} host instructions)"
    );

    // 4) interpret_all_from_start (r-interface / loopback client): engine Luau stays interpreted.
    let (all_host, _all_user) = run_case(false, false, true, true);
    assert!(
        all_host > 100_000,
        "interpret_all_from_start must keep engine Luau interpreted (got {all_host} host instructions)"
    );
}

#[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
#[test]
fn late_engine_chunks_arm_for_tiered_jit_without_eager_codegen_and_restore_post_boot_mode() {
    if unsafe { crate::luau::ffi::luau_codegen_supported() } == 0 {
        return;
    }
    static LATE_PROBE: &str = "return function(n) local s = 0 for i = 1, n do s += i end return s end";
    let options = Options { mode: "play".into(), run_context: RunContext::Client, ..Options::default() };
    let engine = Engine::new(options).unwrap();
    let emulator = Emulator::start(engine, &ProjectSpec::default()).unwrap();
    crate::cost::set_work_counting(&emulator.lua, true);
    let read_host = || read_counts(&emulator.lua).0;
    let chunk = crate::lua::modules::load_tiny_engine_luau(&emulator.lua, &emulator.engine, LATE_PROBE, "=r-engine.lateprobe", None).unwrap();
    let func: crate::luau::Function = crate::cost::engine_luau(&emulator.lua, chunk).unwrap().call_one(&[]).unwrap().read().unwrap();
    // First call must run interpreted (not eagerly JIT-compiled), counting host instructions
    let b1 = read_host();
    assert_eq!(func.call_one(&[(100).into()]).and_then(|v| v.read::<i64>()).unwrap(), 5050);
    let first_call = read_host().saturating_sub(b1);
    assert!(first_call > 50, "late engine chunk must start interpreted before tiering (got {first_call} host instructions)");
    // Warm up past the 16-call tier threshold; hot calls must run natively (0 host instructions)
    for _ in 0..20 {
        assert_eq!(func.call_one(&[(10).into()]).and_then(|v| v.read::<i64>()).unwrap(), 55);
    }
    let b2 = read_host();
    assert_eq!(func.call_one(&[(500).into()]).and_then(|v| v.read::<i64>()).unwrap(), 125250);
    let hot_call = read_host().saturating_sub(b2);
    assert_eq!(hot_call, 0, "hot late engine chunk must tier-compile natively (got {hot_call} host instructions)");
    // Post-boot JIT mode must be restored so direct user chunks still compile eagerly
    let direct: crate::luau::Function = emulator.lua.load("=Test", "local s = 0 for i = 1, 500 do s += i end return s").unwrap();
    let read_user = || read_counts(&emulator.lua).1;
    let u0 = read_user();
    assert_eq!(direct.call_one(&[]).and_then(|v| v.read::<i64>()).unwrap(), 125250);
    assert_eq!(read_user().saturating_sub(u0), 0, "direct chunk after late engine load must still compile eagerly");
}

#[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
fn is_native(_: &crate::luau::Lua, function: &crate::luau::Function) -> bool {
    function.is_native().unwrap()
}

#[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
#[test]
fn tiered_jit_call_threshold_follows_each_native_job() {
    if unsafe { crate::luau::ffi::luau_codegen_supported() } == 0 {
        return;
    }
    for (value, threshold) in [(Some(" 32 "), 32), (None, 16), (Some("1"), 1), (Some("0"), 16), (Some("bad"), 16)] {
        let job = crate::env_track::Job::new([("R_ENGINE_WORK_JIT_THRESHOLD", value)]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let engine = Engine::new(Options { native: true, ..Options::default() }).unwrap();
        let emulator = Emulator::start(engine, &ProjectSpec::default()).unwrap();
        let lua = &emulator.lua;
        let step = lua.load("=Test", "return function(n) return n * 2 + 1 end").unwrap().call_one(&[]).unwrap().read::<crate::luau::Function>().unwrap();
        assert!(!is_native(lua, &step));
        for n in 1..=threshold + 1 {
            assert_eq!(step.call_one(&[(n).into()]).and_then(|v| v.read::<i32>()).unwrap(), n * 2 + 1);
            assert_eq!(is_native(lua, &step), n >= threshold, "override {value:?}, call {n}");
        }
    }
}

#[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
#[test]
fn tiered_jit_call_threshold_keeps_work_counting_and_respects_disabled_jit() {
    use crate::lua::modules;
    if unsafe { crate::luau::ffi::luau_codegen_supported() } == 0 {
        return;
    }
    for disabled in [false, true] {
        let job = crate::env_track::Job::new([
            ("R_ENGINE_WORK_JIT_THRESHOLD", Some("2")),
            ("R_ENGINE_DISABLE_WORK_JIT", disabled.then_some("1")),
        ]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let engine = Engine::new(Options::default()).unwrap();
        modules::interpret_modules(&engine);
        let emulator = Emulator::start(engine, &ProjectSpec::default()).unwrap();
        let lua = &emulator.lua;
        let chunk = modules::load(lua, &emulator.engine, || lua.load("=Test", "return function(n) return n * 2 + 1 end")).unwrap();
        let step = chunk.call_one(&[]).and_then(|v| v.read::<crate::luau::Function>()).unwrap();
        crate::cost::set_work_counting(lua, true);
        for n in 1..=3 {
            let before = read_counts(lua).1;
            assert_eq!(step.call_one(&[(n).into()]).and_then(|v| v.read::<i32>()).unwrap(), n * 2 + 1);
            assert!(read_counts(lua).1 > before);
            assert_eq!(is_native(lua, &step), !disabled && !cfg!(target_arch = "aarch64") && n >= 2);
        }
    }
}

#[cfg(all(feature = "jit", target_arch = "x86_64"))]
#[test]
fn work_clocked_arithmetic_counts_a_mistyped_local_once() {
    use crate::{cost, lua::modules, luau::Function};
    if unsafe { crate::luau::ffi::luau_codegen_supported() } == 0 {
        return;
    }
    // A table read leaves the tag unknown until the arithmetic guard. Parameter guards run before any opcode.
    let source = r#"--!native
        return {7, vector.create(7, 0, 0)},
            function(t) local v: Vector3 = t[1] return -v end,
            function(t) local v: Vector3 = t[1] return v + v end,
            function(t) local v: Vector3 = t[1] return v * 3 end,
            function(t) local v: Vector3 = t[1] return 3 * v end,
            function(t) local n: number = t[2] return (-n).X end,
            function(t) local n: number = t[2] return (n * 3).X end
    "#;
    let run = |jit: bool, native: bool| {
        let job = crate::env_track::Job::new([
            ("R_ENGINE_WORK_JIT_THRESHOLD", Some("2")),
            ("R_ENGINE_DISABLE_WORK_JIT", (!jit).then_some("1")),
        ]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let engine = Engine::new(Options::default()).unwrap();
        modules::interpret_modules(&engine);
        let emulator = Emulator::start(engine, &ProjectSpec::default()).unwrap();
        let lua = &emulator.lua;
        cost::set_work_native(lua, native);
        let chunk = modules::load(lua, &emulator.engine, || lua.load("=Arithmetic", source)).unwrap();
        let values = chunk.call(&[]).unwrap();
        cost::set_work_counting(lua, true);
        let snapshot = || unsafe { *cost::lua_workcounters(lua.state()) };
        let mut results = Vec::new();
        for (i, expected) in [-7, 14, 21, 21, -7, 21].into_iter().enumerate() {
            let f = values[i + 1].read::<Function>().unwrap();
            let call = || f.call_one(&[values[0].clone()]).unwrap().read::<i32>().unwrap();
            for _ in 0..4 {
                assert_eq!(call(), expected);
            }
            assert_eq!(is_native(lua, &f), jit);
            let before = snapshot();
            assert_eq!(call(), expected);
            let after = snapshot();
            let delta = |a: &[u64], b: &[u64]| a.iter().zip(b).map(|(x, y)| x - y).collect::<Vec<_>>();
            let ops = delta(&after.ops, &before.ops);
            let nativeops = delta(&after.nativeops, &before.nativeops);
            let charged = if native { &nativeops } else { &ops };
            // ADD, MUL, MULK and MINUS. Each test body executes just one of these.
            assert_eq!(charged[33] + charged[35] + charged[41] + charged[51], 1, "case {i}, jit={jit}, native={native}");
            results.push((ops, nativeops, delta(&after.hostops, &before.hostops), after.ccalls - before.ccalls));
        }
        results
    };
    for native in [false, true] {
        assert_eq!(run(false, native), run(true, native));
    }
}

#[cfg(all(feature = "jit", target_arch = "x86_64"))]
fn check_clocked_library(source: &str, expected: i32, check: impl Fn(&crate::cost::VmCounters, &crate::cost::VmCounters)) {
    check_clocked_chunk(source, expected, false, check)
}

#[cfg(all(feature = "jit", target_arch = "x86_64"))]
fn check_clocked_chunk(source: &str, expected: i32, enable_native: bool, check: impl Fn(&crate::cost::VmCounters, &crate::cost::VmCounters)) {
    use crate::{cost, lua::modules, luau::{Function, Value}};
    if unsafe { crate::luau::ffi::luau_codegen_supported() } == 0 {
        return;
    }
    let run = |jit: bool| {
        let job = crate::env_track::Job::new([
            ("R_ENGINE_WORK_JIT_THRESHOLD", Some("2")),
            ("R_ENGINE_DISABLE_WORK_JIT", (!jit).then_some("1")),
        ]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let engine = Engine::new(Options::default()).unwrap();
        modules::interpret_modules(&engine);
        let emulator = Emulator::start(engine, &ProjectSpec::default()).unwrap();
        let lua = &emulator.lua;
        // A direct load needs the safe environment for FASTCALL, just like a sandboxed module.
        unsafe { crate::luau::ffi::lua_setsafeenv(lua.state(), crate::luau::ffi::LUA_GLOBALSINDEX, 1) };
        let outer = lua.load("=Outer", "local less = ... table.sort({2, 1}, less)").unwrap();
        let outer = cost::engine_luau(lua, outer).unwrap();
        if enable_native {
            cost::set_work_native(lua, true);
        }
        let chunk = modules::load(lua, &emulator.engine, || lua.load("=Library", source)).unwrap();
        let f = chunk.call_one(&[]).unwrap().read::<Function>().unwrap();
        cost::set_work_counting(lua, true);
        let args = [7.into(), Value::Function(outer)];
        let call = || f.call_one(&args).unwrap().read::<i32>().unwrap();
        for _ in 0..4 {
            assert_eq!(call(), expected);
        }
        assert_eq!(is_native(lua, &f), jit);
        let snapshot = || unsafe { *cost::lua_workcounters(lua.state()) };
        let before = snapshot();
        assert_eq!(call(), expected);
        let after = snapshot();
        let delta = |a: &[u64], b: &[u64]| a.iter().zip(b).map(|(x, y)| x - y).collect::<Vec<_>>();
        let counts = (delta(&after.ops, &before.ops), delta(&after.nativeops, &before.nativeops),
            delta(&after.hostops, &before.hostops), after.ccalls - before.ccalls);
        (before, after, counts)
    };
    let (before, after, interpreted) = run(false);
    let (compiled_before, compiled_after, compiled) = run(true);
    check(&before, &after);
    check(&compiled_before, &compiled_after);
    assert_eq!(interpreted, compiled);
}

#[cfg(all(feature = "jit", target_arch = "x86_64"))]
#[test]
fn work_clocked_call_and_field_shapes() {
    use crate::cost::{FIELD_HITS_SLOT, SHAPES_BANK, SHAPES_SLOT};
    for directive in ["", "--!native"] {
        let source = r#"
            local keys = {"k","s","c","K","S","C","[","{"}
            local a, b = {}, {}
            for i = 1, 8 do a[keys[i]] = 1 b[keys[9-i]] = 1 end
            local list = {a, a, b, b, {}}
            local meta = setmetatable({k=1}, {})
            local functions = {
                function() end,
                function(x) return x, 2, 3 end,
                function(...) return ... end,
            }
            return function(n)
                local sum = meta.k
                for i = 1, #list do sum += list[i].k or 0 end -- keep one read site under loop unrolling
                functions[1]()
                functions[2](n)
                local x = functions[2](n)
                local y, z = functions[3](n, 2)
                return sum + x + y + z
            end
        "#;
        check_clocked_chunk(&format!("{directive}{source}"), 21, true, |before, after| {
            let native = after.nativeops[87] != before.nativeops[87];
            assert_eq!(native, !directive.is_empty());
            let (base, other) = if native { (SHAPES_SLOT + SHAPES_BANK, SHAPES_SLOT) } else { (SHAPES_SLOT, SHAPES_SLOT + SHAPES_BANK) };
            let delta = |i: usize| after.hostops[i] - before.hostops[i];
            let mut expected = [0u64; SHAPES_BANK];
            expected[1..4].copy_from_slice(&[1, 2, 1]); // 0, 1, 2 arguments
            expected[9..12].copy_from_slice(&[2, 1, 1]); // 0, 1, 2 requested
            for (row, produced) in [(0, 1), (1, 0), (1, 3), (2, 3), (3, 2)] {
                expected[13 + 5 * row + produced] += 1;
            }
            expected[38] = 1; // return ...
            expected[39..].copy_from_slice(&[2, 2, 1]); // warm site ends on b, metatable excluded
            for (i, count) in expected.into_iter().enumerate() {
                assert_eq!(delta(base + i), count, "{directive} slot {i}");
                assert_eq!(delta(other + i), 0);
            }
            assert_eq!(delta(FIELD_HITS_SLOT), if native { 0 } else { 4 });
        });
    }
}

#[cfg(all(feature = "jit", target_arch = "x86_64"))]
#[test]
fn work_clocked_unary_bit32_keeps_four_library_calls() {
    check_clocked_library(r#"--!native
        return function(n)
            return bit32.band(n) + bit32.bor(n) + bit32.bxor(n) + (if bit32.btest(n) then 1 else 0)
        end
    "#, 22, |before, after| assert_eq!(after.ccalls - before.ccalls, 4));
}

#[cfg(all(feature = "jit", target_arch = "x86_64"))]
#[test]
fn work_clocked_exempt_sort_keeps_the_script_comparators_own_sort() {
    check_clocked_library(r#"--!native
        return function(n, outer)
            local items = {n, 1}
            outer(function(a, b)
                table.sort(items, function(x, y) return x < y end)
                return a < b
            end)
            return items[1]
        end
    "#, 1, |before, after| {
        assert_eq!((after.sortcompares - before.sortcompares, after.sortcalls - before.sortcalls), (1, 1));
    });
}

#[cfg(all(feature = "jit", target_arch = "x86_64"))]
#[test]
fn work_clocked_utf8_counts_complete_sequences_up_to_an_error() {
    check_clocked_library(r#"--!native
        local euro, bad = "\u{20ac}", "a\255tail"
        return function()
            local count, pos = utf8.len(bad)
            local ok = pcall(utf8.codepoint, bad, 1, -1)
            if count or ok or pos ~= 2 then return 0 end
            return utf8.len(euro, 1, 1) + utf8.codepoint(euro, 1, 1)
        end
    "#, 8365, |before, after| {
        let slot = crate::cost::UTF8BYTES_SLOT;
        assert_eq!(after.hostops[slot] - before.hostops[slot], 2 * (1 + 3));
    });
}

#[cfg(all(feature = "jit", target_arch = "x86_64"))]
#[test]
fn work_clocked_literal_search_skips_an_impossibly_short_tail() {
    check_clocked_library(r#"--!native
        return function()
            if string.find("abc", "abc", 2, true) or string.find("xy", "abc") then return 0 end
            local s = string.gsub("abcZ", "abc", "!")
            return if s == "!Z" then string.find("abcd", "bc") else 0
        end
    "#, 2, |before, after| {
        let delta = |slot: usize| after.hostops[slot] - before.hostops[slot];
        // Without literal gsub optimization, the pattern matcher bills steps instead.
        let gsub = if delta(crate::cost::MATCHSTEPS_SLOT) == 0 { 3 } else { 0 };
        assert_eq!(delta(crate::cost::STRSCANNED_SLOT), 3 + gsub);
    });
}

// For e = 2^-27 in double precision and 2^-13 in single, (1+e)*(1-e) rounds to 1.
// Fusing the addition of -1 would give -e² instead of zero. Arguments keep both lerps out of constant folding.
#[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
#[test]
fn exact_native_lerps_round_the_product_as_the_interpreter_does() {
    for jit in [false, true] {
        if jit && unsafe { crate::luau::ffi::luau_codegen_supported() } == 0 {
            continue;
        }
        let lua = crate::luau::Lua::new().expect("VM");
        lua.sandbox().unwrap();
        crate::cost::set_work_counting(&lua, true);
        lua.set_eager_jit(jit);
        // The compiler marks a top-level chunk without loops cold. Check the function it returns.
        let lerp = lua.load("=Test", r#"
                return function(a, b, t, va, vb, vt)
                    local n = math.lerp(a, b, t)
                    local v = vector.lerp(va, vb, vt)
                    return n, v.X
                end
            "#).and_then(|f| f.call_one(&[])).and_then(|v| v.read::<crate::luau::Function>()).unwrap();
        let e = 2.0_f64.powi(-27);
        let ve = 2.0_f32.powi(-13);
        let va = [-1.0, 0.0, 0.0];
        let vb = [ve, 0.0, 0.0];
        let (n, v) = lerp.call(&[(-1.0).into(), (e).into(), (1.0 - e).into(), (va).into(), (vb).into(), (1.0 - ve).into()]).and_then(|v| Ok((v[0].read::<f64>()?, v[1].read::<f64>()?))).unwrap();
        assert_eq!(is_native(&lua, &lerp), jit);
        assert_eq!(n.to_bits(), 0, "math.lerp, jit {jit}");
        assert_eq!(v.to_bits(), 0, "vector.lerp, jit {jit}");
    }
}

    /// What the VM reaches and calls for a script's instructions and library calls (patches/luau/46-cold-library-tables.patch,
    /// 47-vm-calls.patch), frame after frame: metamethods, `:` calls, loops over an object, a closure and a list, and the library's fast
    /// versions. (Compiled code counts the same: part 5 of the test below.)
    #[test]
    fn what_the_vm_reaches_for_a_script_is_counted_once_a_frame_and_its_calls_each() {
        let frames = {
        let lua = crate::luau::Lua::new().expect("VM");
        lua.sandbox().unwrap();
        crate::cost::set_work_counting(&lua, true);
        crate::cost::cold_tracking(&lua, true);
        #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
        lua.set_eager_jit(false);
        let frame = lua.load("=Test", r##"
                local Meta = {
                    __len = function() return 7 end, __add = function() return 8 end, __eq = function() return true end,
                    __lt = function() return true end, __concat = function() return "9" end, __call = function() return 9 end,
                    __index = function() return 10 end, __newindex = function() end,
                    __iter = function() local I = 0 return function() I += 1 return if I < 4 then I else nil end end,
                }
                local Value, Same = setmetatable({}, Meta), setmetatable({}, Meta)
                local Object = setmetatable({}, { __index = { Get = function(self) return 1 end } })
                local List, Other, Kept = { 3, 1, 2 }, { 5, 6 }, {}
                return function(N)
                    local Sum = #Value + (Value + 1) + Value() + Value.Missing + #(Value .. "x") + Object:Get() + #List
                    Value.New = N
                    if Value == Same and Value < Same then Sum += 1 end
                    for I in Value do Sum += I end
                    for _, V in List do Sum += V end
                    for _, V in ipairs(Other) do Sum += V end
                    for _, V in pairs(Kept) do Sum += V end
                    table.insert(List, N)
                    Sum += table.remove(List) + rawget(Other, 1) + rawlen(Other) + select("#", table.unpack(Other))
                    rawset(Kept, 1, N)
                    table.clear(Kept)
                    Sum += #table.clone(Other) + (if next(Other) then 1 else 0) + (if getmetatable(Object) then 1 else 0)
                    return Sum
                end
                "##).and_then(|f| f.call_one(&[])).and_then(|v| v.read::<crate::luau::Function>())
            .unwrap();
        let mut frames = Vec::new();
        for number in 0..4 {
            crate::cost::cold_frame(&lua);
            for _ in 0..2 {
                frame.call_one(&[(number).into()]).and_then(|v| v.read::<f64>()).unwrap();
            }
            // SAFETY: the counters live as long as the VM
            unsafe {
                lua.with_state(16, |state| {
                    let c = &*crate::cost::lua_workcounters(state);
                    frames.push((c.coldtables, c.hostops[crate::cost::VM_CALLS_SLOT]));
                })
                .unwrap();
            }
        }
        frames
        };
        for pair in frames.windows(2) {
        // (a frame's cold tables: the three objects, their two metatables, the methods, the two lists and the kept one)
        assert_eq!(pair[1].0 - pair[0].0, 9, "each table once a frame");
        // (each of a frame's two runs: __len, __add, __index, __concat, __newindex, __eq, __lt, __iter and its iterator's 4 steps)
        assert_eq!(pair[1].1 - pair[0].1, 2 * 12, "the calls the VM made");
        }
    }

#[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
#[test]
fn work_clocked_buffer_reads_ignore_extra_arguments() {
    use crate::{cost, lua::modules, luau::Function};
    if unsafe { crate::luau::ffi::luau_codegen_supported() } == 0 {
        return;
    }
    let vectors = std::env::var("R_ENGINE_LUAU_FLAGS").unwrap_or_default().split(',').any(|flag| flag == "FFlagLuauBufferVectorFastcalls=true");
    let source = r#"
        local b = buffer.create(16)
        buffer.writeu8(b, 0, 37)
        buffer.writef32(b, 4, 12.5)
        local function hot(b, extra, offset)
            local x = buffer.readu8(b, offset, extra)
            local y = buffer.readf32(b, 4, extra)
            local z = VECTOR_X
            return x, y, z, buffer.readu8(b, 0)
        end
        local function loop(b, extra)
            local sum = 0
            for i = 1, 200 do sum += buffer.readu8(b, 0, extra) end
            return sum
        end
        local function write(b, value) buffer.writeu8(b, 1, value) end
        return b, hot, loop, write
    "#.replace("VECTOR_X", if vectors { "buffer.readvectorf32x3(b, 4, extra).X" } else { "y" });
    let run = |jit: bool| {
        let job = crate::env_track::Job::new([
            ("R_ENGINE_WORK_JIT_THRESHOLD", Some("16")),
            ("R_ENGINE_DISABLE_WORK_JIT", (!jit).then_some("1")),
        ]).unwrap();
        let _here = crate::env_track::enter(Some(job));
        let engine = Engine::new(Options::default()).unwrap();
        modules::interpret_modules(&engine);
        let emulator = Emulator::start(engine, &ProjectSpec::default()).unwrap();
        let lua = &emulator.lua;
        // This direct load bypasses the safe module sandbox. Both tiers must be able to take FASTCALL.
        unsafe { crate::luau::ffi::lua_setsafeenv(lua.state(), crate::luau::ffi::LUA_GLOBALSINDEX, 1) };
        let chunk = modules::load(lua, &emulator.engine, || lua.load("=Read", &source)).unwrap();
        let values = chunk.call(&[]).unwrap();
        let b = &values[0];
        let [hot, looping, write] = [1usize, 2, 3].map(|i| values[i].read::<Function>().unwrap());
        cost::set_work_counting(lua, true);
        cost::cold_tracking(lua, true);
        cost::cold_frame(lua);
        let snapshot = || unsafe { *cost::lua_workcounters(lua.state()) };
        let measure = |f: &Function, body: &dyn Fn()| {
            assert!(!is_native(lua, f));
            let before = snapshot();
            body();
            let after = snapshot();
            assert_eq!(is_native(lua, f), jit && !cfg!(target_arch = "aarch64"));
            let delta = |a: &[u64], b: &[u64]| a.iter().zip(b).map(|(x, y)| x - y).collect::<Vec<_>>();
            let ops = delta(&after.ops, &before.ops);
            let native = delta(&after.nativeops, &before.nativeops);
            let host = delta(&after.hostops, &before.hostops);
            let fast3 = ops[60] + native[60]; // LOP_FASTCALL3
            let bits = (cost::luau(&after) - cost::luau(&before)).to_bits();
            (fast3, ops, native, host, after.ccalls - before.ccalls, after.coldcode - before.coldcode, bits)
        };
        let calls = measure(&hot, &|| {
            for i in 0..32 {
                let extra = if i % 2 == 0 { false.into() } else { 0.into() };
                let result = hot.call(&[b.clone(), extra, 0.into()]).unwrap();
                assert_eq!([0usize, 1, 2, 3].map(|i| result[i].read::<f64>().unwrap()), [37.0, 12.5, 12.5, 37.0]);
            }
        });
        let osr = measure(&looping, &|| {
            assert_eq!(looping.call_one(&[b.clone(), false.into()]).unwrap().read::<i32>().unwrap(), 7400);
        });
        assert_eq!((calls.0, osr.0), (if vectors { 96 } else { 64 }, 200));
        assert_eq!((calls.4, osr.4), (0, 0), "reads should never fall back");
        for _ in 0..32 {
            write.call_void(&[b.clone(), 42.into()]).unwrap();
        }
        assert_eq!(is_native(lua, &write), jit && !cfg!(target_arch = "aarch64"));
        assert!(write.call_void(&[b.clone(), false.into()]).is_err());
        assert!(hot.call(&[b.clone(), false.into(), 16.into()]).is_err());
        (calls, osr)
    };
    assert_eq!(run(false), run(true));
}

#[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
#[test]
fn work_clocked_tiered_jit_and_osr_match_interpreter_counters_and_fp_bits() {
    if unsafe { crate::luau::ffi::luau_codegen_supported() } == 0 {
        return;
    }
    // Synthetic workload covering:
    // - hot function calls (> 16 calls, triggering call-entry work-clocked compilation)
    // - a single-call long loop (> 64 iterations, triggering loop-backedge OSR)
    // - table reads/writes (cold tables, GETTABLEKS/SETTABLEKS), closures/protos, C calls,
    //   pcall (LOP_FASTPCALL), userdata arithmetic/equality (CFrame), Vector3 .Magnitude/.Unit/:Dot/:Lerp
    // - IEEE-754 a * b + c (zero-FMA3: (1 + 2^-27)^2 - 1 rounds differently under FMA3)
    // - field reads and writes on userdata-typed parameters (the lobby's CameraInput: a work-clocked compile left a
    //   tag load unused there, which Luau's IR checks reject)
    let workload = r#"
            local eps = 2 ^ -27
            local a_fp = 1 + eps
            local b_fp = 1 + eps
            local c_fp = -1 - 2 * eps

            local function hot_step(i, tbl, cf_a, cf_b)
                local v1 = Vector3.new(i * 0.25, 1.5, -0.5)
                local v2 = Vector3.new(0.5, i * 0.125, 2.0)
                local m = v1.Magnitude
                local u = v1.Unit
                local d = u:Dot(v2)
                local lv = v1:Lerp(v2, 0.375)
                local cf_c = cf_a * cf_b
                local same = (cf_a == cf_b)
                tbl.sum = tbl.sum + d + m + lv.X + cf_c.Position.X + (if same then 1 else 0)
                local fma_probe = a_fp * b_fp + c_fp
                local ok, res = pcall(function(x)
                    return math.abs(x) + #tostring(i)
                end, fma_probe)
                local key = if i % 2 == 0 then -7 else 65537
                local value = tbl[key]
                assert(value == (if i % 2 == 0 then 1 else nil))
                local empty = {}
                assert(empty[key] == nil)
                return (if ok then res else 0) + fma_probe + (value or 0)
            end

            -- 1) Hot calls past the 16-call tier threshold
            local state = { sum = 0, label = "ok", [-7] = 1 }
            local cf1 = CFrame.new(1, 2, 3)
            local cf2 = CFrame.new(4, 5, 6)
            local acc = 0
            for i = 1, 24 do
                acc += hot_step(i, state, cf1, cf2)
            end

            -- 2) Single-call long loop past the 64-iteration loop-backedge OSR threshold
            local osr_acc = 0
            local osr_tbl = { x = 1.25, y = 2.5, [65537] = 1 }
            local osr_empty = {1, 2}
            for i = 1, 200 do
                local t = (i % 7) * 0.125
                local p = a_fp * b_fp + c_fp
                osr_tbl.x = osr_tbl.x + p + t
                local v = Vector3.new(t, 1.0, 2.0)
                local mag = v.Magnitude
                local ok, val = pcall(function(k)
                    return k * 0.5
                end, mag)
                local key = if i % 2 == 0 then -7 else 65537
                local value = osr_tbl[key]
                assert(value == (if i % 2 == 0 then nil else 1))
                assert(osr_empty[key] == nil)
                osr_acc += (if ok then val else 0) + osr_tbl.x + p + (value or 0)
            end

            -- 3) Hot functions with userdata-typed parameters: the loader makes their field read and write speculative
            -- userdata ops, which the first interpreted call patches back to table ops before the functions compile. (They
            -- and part 4's function are called through `calls`: called directly, the compiler would inline them.)
            local calls = {}
            local function typed_read(v: Vector2): number
                return v.Y * 2 + v.X
            end
            local function typed_write(p: Instance, i: number)
                p.Name = "n" .. i
                -- A work-clocked NAMECALL must leave CALL to charge its own instruction, even on a typed receiver.
                assert(p:IsA("Folder"))
            end
            calls.typed_read, calls.typed_write = typed_read, typed_write
            local folder = Instance.new("Folder")
            local typed_acc = 0
            for i = 1, 24 do
                typed_acc += calls.typed_read(Vector2.new(i, -i))
                calls.typed_write(folder, i)
            end
            -- The typed fast path falls back for a plain table. Its fields count even when the slot guess changes.
            for i = 1, 32 do
                local pair: any = if i % 2 == 0 then {X = i, Y = -i} else {Z = 1, Y = -i, X = i}
                typed_acc += calls.typed_read(pair)
            end

            -- 4) A float32 subnormal through float32 -> number -> float32: a client script's first run keeps it (the float
            -- mode, lua/float_mode.rs first_run), so the round trip writes it back, 1 and a vector with X not 0 a call
            -- (buffer.writef32 of a readf32, and vector.create of readf32s: the reference readvectorf32x3 the
            -- buffer_vector_f32 parity probe runs where the engine has none); every tier must agree on it
            local special = buffer.create(8)
            buffer.writeu32(special, 0, 0x00000001)
            local function float_round_trip(b: buffer): number
                buffer.writef32(b, 4, buffer.readf32(b, 0))
                local v = vector.create(buffer.readf32(b, 0), 0, 0)
                return buffer.readu32(b, 4) + (if v.X == 0 then 0 else 2)
            end
            calls.float_round_trip = float_round_trip
            local float_acc = 0
            for _ = 1, 24 do
                float_acc += calls.float_round_trip(special)
            end

            -- 5) What the VM reaches and calls for a script's instructions and library calls (patches/luau/46-cold-library-tables.patch,
            -- 47-vm-calls.patch): metamethods, `:` calls, loops over an object, a closure and lists, the library's fast versions
            local meta = {
                __len = function() return 7 end, __add = function() return 8 end, __eq = function() return true end,
                __lt = function() return true end, __concat = function() return "9" end, __call = function() return 9 end,
                __index = function() return 10 end, __newindex = function() end,
                __iter = function()
                    local step = 0
                    return function()
                        step += 1
                        return if step < 4 then step else nil
                    end
                end,
            }
            local value, same_value = setmetatable({}, meta), setmetatable({}, meta)
            local object = setmetatable({}, { __index = { Get = function(self) return 1 end } })
            local list, other, kept = { 3, 1, 2 }, { 5, 6 }, {}
            function calls.reached(n)
                local sum = #value + (value + 1) + value() + value.missing + #(value .. "x") + object:Get() + #list
                value.new = n
                if value == same_value and value < same_value then sum += 1 end
                for step in value do sum += step end
                for _, v in list do sum += v end
                for _, v in ipairs(other) do sum += v end
                for _, v in pairs(kept) do sum += v end
                table.insert(list, n)
                sum += table.remove(list) + rawget(other, 1) + rawlen(other) + #{ table.unpack(other) }
                rawset(kept, 1, n)
                table.clear(kept)
                sum += #table.clone(other) + (if next(other) then 1 else 0) + (if getmetatable(object) then 1 else 0)
                return sum
            end
            for i = 1, 40 do
                acc += calls.reached(i)
            end

            return acc + osr_acc + state.sum + typed_acc + #folder.Name, hot_step, typed_read, typed_write, float_round_trip,
                float_acc
        "#;

    #[derive(Debug, PartialEq, Eq)]
    struct Snapshot {
        result_bits: u64,
        round_trip_bits: u64,
        luau_cost_bits: u64,
        ops: Vec<u64>,
        nativeops: Vec<u64>,
        lib_hostops: Vec<u64>,
        integer_hits: u64,
        integer_misses: u64,
        integer_empty: u64,
        ccalls: u64,
        tmcalls: u64,
        hostcalls: u64,
        hostnanos: i64,
        slowimports: u64,
        vectormagnitudes: u64,
        vectorunits: u64,
        vectormethods: u64,
        coldtables: u64,
        coldclosures: u64,
        coldprotos: u64,
        coldcode: u64,
    }

    // How the VM runs its modules: interpreted alone, interpret_modules (the work-clocked JIT), or interpret_all with
    // modules::jit_scripts (the JIT for script functions in a VM that interprets everything else)
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Vm {
        Interpreter,
        Modules,
        AllButScripts,
    }
    let run_mode = |vm: Vm| -> (Snapshot, [bool; 5]) {
        let options = Options {
            mode: "play".into(),
            run_context: RunContext::Client,
            native: false,
            ..Options::default()
        };
        let engine = Engine::new(options).unwrap();
        match vm {
            Vm::Interpreter => crate::lua::modules::interpret_all_from_start(&engine),
            Vm::Modules => crate::lua::modules::interpret_modules(&engine),
            Vm::AllButScripts => {
                crate::lua::modules::interpret_all_from_start(&engine);
                crate::lua::modules::jit_scripts(&engine);
            }
        }
        let emulator = Emulator::start(engine, &ProjectSpec::default()).unwrap();
        let script = {
            let mut state = emulator.engine.state.borrow_mut();
            let class = emulator.engine.reflection.class_id("ModuleScript").unwrap();
            let id = crate::instance::create_named(&mut state, &emulator.engine.reflection, class, "WorkClockParityMod");
            state.dom.at_mut(id).set_source(Some(std::rc::Rc::from(workload.as_bytes())));
            id
        };
        let func = crate::lua::modules::compile_in(&emulator.lua, &emulator.engine, script, workload.as_bytes(), crate::lua::vms::Vm::Game).unwrap();
        crate::cost::set_work_counting(&emulator.lua, true);
        crate::scheduler::start_cold_tracking(&emulator.lua, &emulator.engine);
        let before = unsafe {
            let mut snap = None;
            emulator
                .lua
                .with_state(16, |state| {
                    let c = &*crate::cost::lua_workcounters(state);
                    snap = Some((
                        c.ops.to_vec(),
                        c.nativeops.to_vec(),
                        c.hostops[crate::cost::FIRST_SPECIAL_SLOT..].to_vec(),
                        c.ccalls,
                        c.tmcalls,
                        c.hostcalls,
                        c.hostnanos,
                        c.slowimports,
                        c.vectormagnitudes,
                        c.vectorunits,
                        c.vectormethods,
                        c.coldtables,
                        c.coldclosures,
                        c.coldprotos,
                        c.coldcode,
                        crate::cost::luau(c),
                        c.hostops[crate::cost::INTEGER_HITS_SLOT],
                        c.hostops[crate::cost::INTEGER_MISSES_SLOT],
                        c.hostops[crate::cost::INTEGER_EMPTY_SLOT],
                    ));
                })
                .unwrap();
            snap.unwrap()
        };
        let chunk = func.clone();
        let call = crate::lua::globals::call(&emulator.lua, &emulator.engine, func, crate::luau::MultiValue::new()).unwrap();
        let (res, functions, round_trips): (f64, [crate::luau::Function; 4], f64) = match call.outcome().unwrap() {
            crate::lua::globals::CallOutcome::Finished(vals) => {
                let mut vals = vals.into_iter();
                let number = |v: Option<crate::luau::Value>| match v {
                    Some(crate::luau::Value::Number(n)) => Some(n),
                    _ => None,
                };
                let res = number(vals.next()).expect("workload must return a number");
                let functions = ["hot_step", "typed_read", "typed_write", "float_round_trip"].map(|name| {
                    let function = vals.next().and_then(|v| v.as_function().ok().cloned());
                    function.unwrap_or_else(|| panic!("workload must return {name}"))
                });
                let round_trips = number(vals.next()).expect("workload must return float_acc");
                (res, functions, round_trips)
            }
            other => panic!("expected Finished outcome for {vm:?}, got {}", match other {
                crate::lua::globals::CallOutcome::Pending => "Pending".to_string(),
                crate::lua::globals::CallOutcome::Failed(msg, _) => format!("Failed({msg})"),
                crate::lua::globals::CallOutcome::Finished(_) => unreachable!(),
            }),
        };
        let errors: Vec<_> = emulator.output().into_iter().filter(|l| l.kind == "error").collect();
        assert!(errors.is_empty(), "errors for {vm:?}: {errors:?}");
        unsafe {
            let mut out = None;
            emulator
                .lua
                .with_state(16, |state| {
                    let c = &*crate::cost::lua_workcounters(state);
                    out = Some(Snapshot {
                        result_bits: res.to_bits(),
                        round_trip_bits: round_trips.to_bits(),
                        luau_cost_bits: (crate::cost::luau(c) - before.15).to_bits(),
                        ops: c.ops.iter().zip(&before.0).map(|(a, b)| a - b).collect(),
                        nativeops: c.nativeops.iter().zip(&before.1).map(|(a, b)| a - b).collect(),
                        lib_hostops: c.hostops[crate::cost::FIRST_SPECIAL_SLOT..].iter().zip(&before.2).map(|(a, b)| a - b).collect(),
                        integer_hits: c.hostops[crate::cost::INTEGER_HITS_SLOT] - before.16,
                        integer_misses: c.hostops[crate::cost::INTEGER_MISSES_SLOT] - before.17,
                        integer_empty: c.hostops[crate::cost::INTEGER_EMPTY_SLOT] - before.18,
                        ccalls: c.ccalls - before.3,
                        tmcalls: c.tmcalls - before.4,
                        hostcalls: c.hostcalls - before.5,
                        hostnanos: c.hostnanos - before.6,
                        slowimports: c.slowimports - before.7,
                        vectormagnitudes: c.vectormagnitudes - before.8,
                        vectorunits: c.vectorunits - before.9,
                        vectormethods: c.vectormethods - before.10,
                        coldtables: c.coldtables - before.11,
                        coldclosures: c.coldclosures - before.12,
                        coldprotos: c.coldprotos - before.13,
                        coldcode: c.coldcode - before.14,
                    });
                })
                .unwrap();
            let [hot_step, typed_read, typed_write, float_round_trip] = &functions;
            let native = [hot_step, &chunk, typed_read, typed_write, float_round_trip].map(|f| is_native(&emulator.lua, f));
            (out.unwrap(), native)
        }
    };

    let (interp, interp_native) = run_mode(Vm::Interpreter);
    assert!(interp.ops.iter().sum::<u64>() > 3_000, "expected substantial script instruction count");
    assert!(interp.coldcode > 20, "expected cold code tracking to be active");
    assert_eq!(interp.integer_hits, 12 + 100, "alternating hits in both the hot calls and the OSR loop");
    assert_eq!(interp.integer_misses, 12 + 100, "the other dynamic lookups miss in both execution paths");
    assert_eq!(interp.integer_empty, 24 + 200, "every iteration reads a plain table with no hash allocation");
    let fields = interp.lib_hostops[crate::cost::FIELD_HITS_SLOT - crate::cost::FIRST_SPECIAL_SLOT];
    assert!(fields >= 200 + 32 * 2, "loop and typed field reads: {fields}");
    let vm_calls = interp.lib_hostops[crate::cost::VM_CALLS_SLOT - crate::cost::FIRST_SPECIAL_SLOT];
    assert_eq!(vm_calls, 40 * 12, "part 5's metamethod and iterator calls, and none of the datatypes' member reads above it");
    assert_eq!(interp_native, [false; 5], "an interpreting VM compiles nothing");
    assert_eq!(interp.round_trip_bits, 72f64.to_bits(), "a client's first run keeps the float32 subnormal in the round trip: 24 calls of 1 + 2");
    for vm in [Vm::Modules, Vm::AllButScripts] {
        let (jit, native) = run_mode(vm);
        // hot_step and the typed functions past their 16 calls, the chunk's 200-turn loop past 64 backedges (OSR)
        // compileSingleProto leaves work-clocked code in the interpreter on A64 (patch 37).
        assert_eq!(native, [!cfg!(target_arch = "aarch64"); 5], "{vm:?}: execution mode of the hot functions and the looping chunk");
        assert_eq!(jit.result_bits, interp.result_bits, "{vm:?}: FP result bits must match (zero FMA3 divergence)");
        assert_eq!(jit, interp, "{vm:?}: work-clocked tiered JIT + OSR must match pure interpreter on every work and cold counter");
    }
}
