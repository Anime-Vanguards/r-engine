//! Patched Luau VM behaviour (patches/luau/, applied to luau0-src via [patch.crates-io]).
//!
//! The Luau sources live in tests/luau/ and run through r-engine-luau directly, so they exercise the same VM
//! build the engine links.

#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use r_engine::luau::{self, Compiler, Function, Lua, Result, Table, Value, ffi};

const TABLE_FIND: &str = include_str!("../luau/table_find.luau");
const NATIVE_BUILTINS: &str = include_str!("../luau/native_builtins.luau");

fn codegen_supported() -> bool {
    #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
    unsafe { ffi::luau_codegen_supported() != 0 }
    #[cfg(not(all(feature = "jit", not(target_arch = "wasm32"))))]
    { false }
}

/// A fresh interpreter, then a fresh VM with native code when both the build and CPU support it.
fn vms() -> impl Iterator<Item = (bool, Lua)> {
    std::iter::once(false).chain(codegen_supported().then_some(true)).map(|jit| {
        let lua = Lua::new().unwrap();
        #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
        lua.set_eager_jit(jit);
        (jit, lua)
    })
}

#[test]
fn pattern_errors_keep_search_work_once() -> Result<()> {
    use r_engine::cost;
    for (jit, lua) in vms() {
        lua.sandbox()?;
        cost::set_work_counting(&lua, true);
        let read = lua.create_scalar(c"steps", |lua, _| {
            Ok(unsafe { (*cost::lua_workcounters(lua.state())).hostops[cost::MATCHSTEPS_SLOT] } as f64)
        })?;
        let probe: Function = lua.load("=pattern_errors", r#"
            local steps = ...
            return function(case)
                if case == 1 then
                    assert(not pcall(string.match, "1", "%d["))
                    assert(not pcall(string.find, "1", "%d["))
                    local nextMatch = string.gmatch("1", "%d[")
                    assert(not pcall(nextMatch))
                    assert(not pcall(string.gsub, "1", "%d[", ""))
                elseif case == 2 then
                    assert(not pcall(string.gsub, "12", "%d", function(d)
                        if d == "2" then error("stop") end
                        return d
                    end))
                elseif case == 3 then
                    assert(not pcall(string.gsub, "1", "%d", "%2"))
                elseif case == 4 then
                    local text, n = string.gsub("12", "%d", "x", 2)
                    assert(text == "xx" and n == 2)
                elseif case == 5 then
                    assert(string.gsub("12", "%d[", "", 0) == "12")
                elseif case == 6 then
                    assert(not pcall(string.match, "1", "(%d"))
                elseif case == 7 then
                    local start = steps()
                    local text, n = string.gsub("12", "%d", function(d)
                        assert(steps() - start == tonumber(d))
                        return d
                    end, 2)
                    assert(text == "12" and n == 2)
                elseif case == 8 then
                    local text, n = string.gsub(string.rep("1", 4096), "%d", "x", 4096)
                    assert(text == string.rep("x", 4096) and n == 4096)
                elseif case == 9 then
                    assert(not pcall(string.gsub, "aab", "b", "%2"))
                else
                    assert(string.gsub("aab", "b", "c", 1) == "aac")
                end
            end
        "#)?.call_one(&[Value::Function(read)])?.read()?;
        #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
        assert_eq!(probe.is_native()?, jit);
        let counts = || unsafe {
            let c = &*cost::lua_workcounters(lua.state());
            (c.hostops[cost::MATCHSTEPS_SLOT], c.hostops[cost::MATCHCLASSES_SLOT], c.hostops[cost::STRSCANNED_SLOT])
        };
        for (case, expected) in [
            (1i32, (4, 4, 0)), (2, (2, 2, 0)), (3, (1, 1, 0)), (4, (2, 2, 0)),
            (5, (0, 0, 0)), (6, (2, 1, 0)), (7, (2, 2, 0)), (8, (4096, 4096, 0)),
        ] {
            let before = counts();
            probe.call_void(&[case.into()])?;
            let after = counts();
            assert_eq!((after.0 - before.0, after.1 - before.1, after.2 - before.2), expected, "jit {jit}, case {case}");
        }
        // With optimized literal search the span ends at b. Otherwise each of
        // the three positions costs one match entry and one literal comparison.
        for case in [9i32, 10] {
            let before = counts();
            probe.call_void(&[case.into()])?;
            let after = counts();
            let delta = (after.0 - before.0, after.1 - before.1, after.2 - before.2);
            assert!(matches!(delta, (0, 0, 3) | (6, 0, 0)), "jit {jit}, case {case}: {delta:?}");
        }
    }
    Ok(())
}

/// Printed signs from strings and tween_args (Studio 0.751). Check the bits independently of
/// formatting, with literals, runtime operands and signed payloads from string.unpack.
#[test]
fn scalar_nan_signs_and_formats() -> Result<()> {
    let source = r#"
        local function check(z, inf, n)
            local bad = z / z
            local expected = string.pack("<II", 0, 0xfff80000)
            for _, v in {0/0, bad, 0/z, z/0, inf/inf, inf-inf, inf+(-inf), inf*z, z//z, z%z, math.sqrt(n), math.sqrt(-1), n^0.5, math.pow(n,0.75)} do
                assert(string.pack("<d", v) == expected, "generated sign")
            end
            assert(string.pack("<d", -(0/0)) == string.pack("<II", 0, 0x7ff80000))
            assert(string.format("%.9g|%+.1E|% 012G|%-12.2f", bad, -bad, bad, bad) == "-nan(ind)|+NAN|   -NAN(IND)|-nan(ind)   ", "format")
            assert(string.format("%d %x %x", bad, inf, 2^63+2048) == "-9223372036854775808 8000000000000000 8000000000000800")
            for _, hi in {0x7ff80000, 0xfff80000} do
                for _, lo in {0, 37} do
                    local raw = string.pack("<II", lo, hi)
                    local v = string.unpack("<d", raw)
                    for _, r in {v, v / z, v * inf, v - z, v + z, math.sqrt(v)} do
                        assert(string.pack("<d", r) == raw, "propagated NaN")
                    end
                    local want = if hi == 0x7ff80000 then "nan" elseif lo == 0 then "-nan(ind)" else "-nan"
                    assert(string.format("%g", v) == want)
                end
            end
        end
        check(tonumber("0"), math.huge, tonumber("-1"))
    "#;
    for (_, lua) in vms() {
        for optimization in 0..=2 {
            let code = Compiler { optimization, ..Compiler::default() }.compile(source)?;
            lua.load_bytecode("=scalar", &code, None)?.call_void(&[])?;
        }
    }
    Ok(())
}

#[test]
fn sparse_table_move_counts_destination_writes() -> Result<()> {
    use r_engine::cost;
    for (jit, lua) in vms() {
        lua.sandbox()?;
        cost::set_work_counting(&lua, true);
        let probe: Function = lua.load("=sparse_move", r#"
            return function(case)
                if case == 1 then
                    local dst = {}
                    assert(table.move({}, 1, 1000000000, 2, dst) == dst and next(dst) == nil)
                elseif case == 2 then
                    local src, dst = {[4] = "a", [8] = "b"}, {[105] = 1, [400] = 2}
                    table.move(src, 1, 100, 101, dst)
                    assert(dst[104] == "a" and dst[108] == "b" and dst[105] == nil and dst[400] == 2)
                elseif case == 3 then
                    local t = {[101] = "a", [102] = "b"}
                    table.move(t, 101, 200, 102)
                    assert(t[101] == "a" and t[102] == "a" and t[103] == "b")
                elseif case == 4 then
                    local t = {}
                    table.move(t, 1, 64, 1)
                    assert(next(t) == nil)
                elseif case == 5 then
                    assert(not pcall(table.move, {}, 1, 100, 2, table.freeze({})))
                else
                    table.move({}, 1, 3, 10, {})
                end
            end
        "#)?.call_one(&[])?.read()?;
        #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
        assert_eq!(probe.is_native()?, jit);
        let moved = || unsafe { (*cost::lua_workcounters(lua.state())).hostops[cost::MOVED_SLOT] };
        for (case, expected) in [(1i32, 0), (2, 3), (3, 3), (4, 64), (5, 0), (6, 3)] {
            let before = moved();
            probe.call_void(&[case.into()])?;
            assert_eq!(moved() - before, expected, "jit {jit}, case {case}");
        }
    }
    Ok(())
}

#[test]
fn rejected_table_operations_charge_only_completed_items() -> Result<()> {
    use r_engine::cost;
    let lua = Lua::new()?;
    lua.sandbox()?;
    cost::set_work_counting(&lua, true);
    let probe: Function = lua.load("=table_counts", r#"
        local frozen = table.freeze({1, 2, 3})
        return function(case)
            if case == 1 then
                local ok, err = pcall(table.create, 67108865)
                assert(not ok and string.find(err, "table overflow", 1, true))
            elseif case == 2 then
                assert(not pcall(table.insert, frozen, 1, 0))
                assert(not pcall(table.remove, frozen, 1))
                local ok, err = pcall(table.move, {}, 1, 67108865, 1)
                assert(not ok and string.find(err, "table overflow", 1, true))
            elseif case == 3 then
                assert(not pcall(table.concat, {}, "", 1, 1000000))
                assert(not pcall(table.concat, {"x", "y", false}, "", 2, 99))
            else
                local t = table.create(3, "a")
                table.insert(t, 2, "b")
                table.remove(t, 1)
                table.move(t, 2, 3, 1)
                assert(table.concat(t, "-", 1, 2) == "a-a")
                assert(table.concat(t, "", 3, 2) == "")
                table.concat(t)
                table.create(4)
            end
        end
    "#)?.call_one(&[])?.read()?;
    let counts = || unsafe {
        let c = &*cost::lua_workcounters(lua.state());
        (c.createitems, c.hostops[cost::MOVED_SLOT], c.concatitems)
    };
    for (case, expected) in [(1i32, (0, 0, 0)), (2, (0, 0, 0)), (3, (0, 0, 1)), (4, (7, 7, 5))] {
        let before = counts();
        probe.call_void(&[case.into()])?;
        let after = counts();
        assert_eq!((after.0 - before.0, after.1 - before.1, after.2 - before.2), expected, "case {case}");
    }
    Ok(())
}

#[test]
fn table_find_keeps_comparisons_when_equality_raises() -> Result<()> {
    use r_engine::cost;
    for (jit, lua) in vms() {
        lua.sandbox()?;
        cost::set_work_counting(&lua, true);
        let read = lua.create_scalar(c"scanned", |lua, _| {
            Ok(unsafe { (*cost::lua_workcounters(lua.state())).hostops[cost::SCANNED_SLOT] } as f64)
        })?;
        let probe: Function = lua.load("=find_error", r#"
            local scanned = ...
            local calls, start = 0, scanned()
            local mt = {__eq = function()
                calls += 1
                assert(scanned() - start == calls)
                if calls == 2 then error("comparison failed") end
                return false
            end}
            local function item() return setmetatable({}, mt) end
            local items, needle = {item(), item(), item()}, item()
            return function()
                local ok, err = pcall(table.find, items, needle)
                assert(not ok and calls == 2 and string.find(err, "comparison failed", 1, true))
            end
        "#)?.call_one(&[Value::Function(read)])?.read()?;
        #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
        assert_eq!(probe.is_native()?, jit);
        let scanned = || unsafe { (*cost::lua_workcounters(lua.state())).hostops[cost::SCANNED_SLOT] };
        let before = scanned();
        probe.call_void(&[])?;
        assert_eq!(scanned() - before, 2, "jit {jit}");
    }
    Ok(())
}

#[test]
fn table_find_counts_only_compared_elements() -> Result<()> {
    use r_engine::cost;
    let lua = Lua::new()?;
    lua.sandbox()?;
    cost::set_work_counting(&lua, true);
    let probe: Function = lua.load("=find", r#"
        local t = table.create(4096)
        t[1], t[3] = 7, 9
        local sparse = {[1001] = 7, [1002] = 8}
        local full = {1, 2, 3, 4, 5, 6, 7, 8}
        local mt = {__eq = function(a, b) return a.id == b.id end}
        local items = {setmetatable({id = 1}, mt), nil, setmetatable({id = 2}, mt)}
        local needle = setmetatable({id = 2}, mt)
        return function(case)
            if case == 0 then
                for i = 1, 128 do t["key" .. i] = true end
            elseif case == 1 then return table.find(t, 9) or 0
            elseif case == 2 then return table.find(t, 9, 2) or 0
            elseif case == 3 then return table.find(t, 9, 3) or 0
            elseif case == 4 then return table.find(t, nil) or 0
            elseif case == 5 then table.clear(t)
            elseif case == 6 then return table.find(sparse, 9, 1001) or 0
            elseif case == 7 then return table.find(sparse, 8, 1001) or 0
            elseif case == 8 then return table.find(full, 8) or 0
            elseif case == 9 then return table.find(items, needle) or 0
            elseif case == 10 then return table.find(items, needle, 3) or 0
            end
        end
    "#)?.call_one(&[])?.read()?;
    let scanned = || unsafe { (*cost::lua_workcounters(lua.state())).hostops[cost::SCANNED_SLOT] };
    let check = |case: i32, index: i32, comparisons: u64| -> Result<()> {
        let before = scanned();
        let actual = probe.call_one(&[case.into()])?.read::<i32>()?;
        assert_eq!((actual, scanned() - before), (index, comparisons), "case {case}");
        Ok(())
    };
    for with_hash in [false, true] {
        if with_hash {
            probe.call_void(&[0.into()])?;
        }
        check(1, 0, 1)?;
        check(2, 0, 0)?;
        check(3, 3, 1)?;
        check(4, 0, 0)?;
    }
    probe.call_void(&[5.into()])?;
    check(1, 0, 0)?;
    check(6, 0, 2)?;
    check(7, 1002, 2)?;
    check(8, 8, 8)?;
    check(9, 0, 1)?;
    check(10, 3, 1)
}

/// table.find fast path: holes, start index bounds, identity, __eq, and a frozen 191232-case hash
/// recorded on the unpatched VM. Runs once interpreted and once with JIT (native codegen) enabled
/// when the CPU supports it.
#[test]
fn table_find_fast_path() -> Result<()> {
    for (_, lua) in vms() {
        lua.load("table_find", TABLE_FIND)?.call_void(&[])?;
    }
    Ok(())
}

#[test]
fn numeric_tostring_counts_indirect_library_calls() -> Result<()> {
    use r_engine::cost;
    let lua = Lua::new()?;
    lua.sandbox()?;
    let probe: Function = lua.load("=tostring_work", r#"
        local functions = {tostring}
        local obj = setmetatable({}, {__tostring = function() return "8" end})
        return function(n)
            assert(functions[1](n) == "8")
            assert(functions[1]("8") == "8")
            assert(functions[1](obj) == "8")
            assert(tostring(n) == "8")
            assert(not pcall(functions[1]))
        end
    "#)?.call_one(&[])?.read()?;
    cost::set_work_counting(&lua, true);
    let count = || unsafe { (*cost::lua_workcounters(lua.state())).numtostr };
    let before = count();
    probe.call_void(&[8i32.into()])?;
    assert_eq!(count() - before, 2);
    Ok(())
}

/// The buffer library has readvectorf32x2/x3 and writevectorf32x2/x3 and no x4 ones, as Roblox's reference lists them and a Studio
/// 0.751 play test has them (tools/parity/expected/server/docs_buffer_vector.txt); the integer type and
/// library are gone, and the binding's default libraries open none; the binding reads every value type by 0.747's tags
/// (patches/the binding.patch: 0.747 moved each tag after LUA_TNUMBER down by one). Interpreted, and in native code when the
/// CPU supports it.
#[test]
fn release_747_library_and_type_tags_follow_the_client() -> Result<()> {
    for (_, lua) in vms() {
        let report: String = lua
            .load("release_747", r#"
                local Names = {}
                for _, Name in { "readvectorf32x2", "readvectorf32x3", "readvectorf32x4", "writevectorf32x2", "writevectorf32x3", "writevectorf32x4" } do
                    table.insert(Names, Name .. "=" .. type(buffer[Name]))
                end
                local Held = buffer.create(12)
                buffer.writevectorf32x3(Held, 0, vector.create(1, 2.5, -3))
                local Called = tostring(buffer.readvectorf32x3(Held, 0) == vector.create(1, 2.5, -3))
                return table.concat(Names, " ") .. " | " .. Called .. " | integer=" .. tostring(integer)
            "#)?.call_one(&[])?.read()?;
        assert_eq!(report, "readvectorf32x2=function readvectorf32x3=function readvectorf32x4=nil writevectorf32x2=function writevectorf32x3=function writevectorf32x4=nil | true | integer=nil");
        let values: luau::MultiValue = lua.load("=values", "return nil, true, 1.5, vector.create(1, 2, 3), 'text', {}, print, coroutine.create(print), buffer.create(2)")?.call(&[])?;
        let kinds: Vec<&str> = values.iter().map(|value| value.type_name()).collect();
        assert_eq!(kinds, ["nil", "boolean", "number", "vector", "string", "table", "function", "thread", "buffer"]);
    }
    Ok(())
}

/// An allocation past a limit raises `memory allocation error: block too big`, as a 0.749 client does, where the 0.749 tag names what
/// was too big and the limit (patches/luau/35-client-allocation-error.patch; the client's own capture:
/// tools/parity/expected/luau_749.txt). `while local` does not parse: upstream keeps it behind a flag that is off. Interpreted, and
/// in native code when the CPU supports it.
#[test]
fn release_749_errors_follow_the_client_and_while_local_does_not_parse() -> Result<()> {
    for (_, lua) in vms() {
        let report: String = lua
            .load("release_749", r#"
                local Ok, Message = pcall(buffer.create, 2 ^ 30 + 1)
                return tostring(Ok) .. " " .. Message
            "#)?.call_one(&[])?.read()?;
        assert_eq!(report, "false memory allocation error: block too big");
        assert!(lua.load("=syntax", "while local Item = nil do end").is_err());
    }
    Ok(())
}

/// A wrapped coroutine that finishes with a finalizer waiting raises.
#[test]
fn release_750_wrapped_coroutine_refuses_finalizers() -> Result<()> {
    for (_, lua) in vms() {
        lua.load("release_750", r#"
            local run = coroutine.wrap(function()
                coroutine.finally(coroutine.running(), function() end)
            end)
            local ok, err = pcall(run)
            assert(not ok and string.find(err, "cannot run finalizers from a wrapped coroutine", 1, true))
        "#)?.call_void(&[])?;
    }
    Ok(())
}

/// A C function's values stop at Luau's own 8,000 stack slots, its arguments among them, as in a Roblox client
/// (patches/luau/39-host-stack-limit.patch; the client's edges: tools/parity/expected/cstack_limit.txt): table.unpack, its
/// builtin fast path, string.byte and coroutine.resume raise their errors one value past the edge. Interpreted, and in
/// native code when the CPU supports it.
#[test]
fn c_functions_stop_at_luaus_8000_stack_slots() -> Result<()> {
    for (jit, lua) in vms() {
        let report: String = lua
            .load("cstack", r##"
                local Big = table.create(9000, 0)
                local Text = string.rep("a", 9000)
                local function Edge(Function)
                    local Parts = {}
                    for _, Count in { 7997, 7998, 7999, 8000 } do
                        local Ok, Result = pcall(Function, Count)
                        table.insert(Parts, if Ok then tostring(Result) else (string.gsub(Result, "^[^:]*:%d+: ", "")))
                    end
                    return table.concat(Parts, ",")
                end
                return table.concat({
                    Edge(function(Count) return select("#", table.unpack(table.create(Count, 0))) end),
                    Edge(function(Count) return select("#", table.unpack(Big, 1, Count)) end),
                    Edge(function(Count) return select("#", string.byte(Text, 1, Count)) end),
                    Edge(function(Count)
                        local Ok, Result = coroutine.resume(coroutine.create(function(...) return select("#", ...) end), 0, 0, table.unpack(table.create(Count - 2, 0)))
                        return if Ok then Result else error(Result, 0)
                    end),
                }, "\n")
            "##)?.call_one(&[])?.read()?;
        assert_eq!(
            report,
            "7997,7998,7999,too many results to unpack\n\
             7997,too many results to unpack,too many results to unpack,too many results to unpack\n\
             7997,stack overflow (string slice too long),stack overflow (string slice too long),stack overflow (string slice too long)\n\
             7997,7998,7999,too many arguments to resume",
            "jit {jit}"
        );
    }
    Ok(())
}

/// The host keeps its own stack limit (patches/luau/39-host-stack-limit.patch), above the 8,000 slots a C function may
/// use: Rust may keep many registry roots, and a Rust function may return more than a library
/// function can. The Rust pseudo-indices are the C ones (the binding takes both limits from the build): the registry and the
/// globals read through them.
#[test]
fn the_host_keeps_its_own_stack_limit_past_luaus() -> Result<()> {
    assert_eq!(ffi::LUAI_MAXCSTACK, 8000);
    assert_eq!(ffi::LUAI_MAXHOSTCSTACK, 1_000_000);
    assert_eq!(ffi::LUA_REGISTRYINDEX, -ffi::LUAI_MAXHOSTCSTACK - 2000);
    let lua = Lua::new().unwrap();
    let held = (0..20_000).map(|index| lua.sequence([index])).collect::<Result<Vec<Table>>>()?;
    assert_eq!(held[19_999].read::<i64>(1)?, 19_999);
    let many = lua.create_host_function(c"many", |_, args| Ok(std::iter::repeat_n(Value::Number(0.0), Value::argument(args, 0)?).collect()))?;
    lua.globals()?.put("many", many)?;
    assert_eq!(lua.load("=many", "return select('#', many(20000))")?.call_one(&[])?.read::<i64>()?, 20_000);
    let (globals, registered): (Table, i64) = unsafe {
        lua.with_protected_state(3, |state| {
            ffi::lua_pushinteger(state, 42);
            ffi::lua_setfield(state, ffi::LUA_REGISTRYINDEX, c"stack_limit_probe".as_ptr());
            ffi::lua_pushvalue(state, ffi::LUA_GLOBALSINDEX);
            ffi::lua_getfield(state, ffi::LUA_REGISTRYINDEX, c"stack_limit_probe".as_ptr());
            Ok::<_, luau::Error>((lua.stack_value(-2)?.read()?, lua.stack_value(-1)?.read()?))
        })??
    };
    assert_eq!(globals, lua.globals()?);
    assert_eq!(registered, 42);
    Ok(())
}

/// Lune's `Luau.load` with `environment` and `injectGlobals = false`: a fresh environment table
/// carrying the custom environment's metatable and raw fields. JIT is off because the environment
/// changed (as in Lune).
fn fresh_environment(lua: &Lua, custom: &Table) -> Result<Table> {
    let environment = lua.create_table()?;
    environment.set_metatable(custom.metatable()?.as_ref())?;
    for (key, value) in custom.pairs()? {
        environment.raw_set(&key, &value)?;
    }
    Ok(environment)
}

/// Global names reachable from `table` and its `__index` chain.
#[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
fn collect_names(table: &Table, names: &mut std::collections::BTreeSet<String>, depth: usize) -> Result<()> {
    if depth > 16 {
        return Err(luau::Error::message("environment chain too deep"));
    }
    for pair in table.pairs()? {
        if let (Value::String(key), _) = pair {
            names.insert(key.to_str()?.to_string());
        }
    }
    if let Some(meta) = table.metatable()? {
        match meta.raw_lookup("__index")? {
            Value::Nil => (),
            Value::Table(parent) => collect_names(&parent, names, depth + 1)?,
            _ => return Err(luau::Error::message("native environment requires table __index")),
        }
    }
    Ok(())
}

/// Installs the host globals native_builtins.luau used from Lune: Luau.compile / Luau.load /
/// Luau.loadNative and Serde.encode('json').
fn install_host(lua: &Lua) -> Result<()> {
    let luau = lua.create_table()?;
    let emitted = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let compiled = emitted.clone();
    luau.put(
        "compile",
        lua.create_scalar(c"compile", move |lua, args| {
            let source = Value::argument::<luau::LuaString>(args, 0)?;
            let options = Value::argument::<Table>(args, 1)?;
            let bytes = Compiler { optimization: options.read("optimizationLevel")?, ..Compiler::default() }.compile(source.to_bytes()?)?;
            let result = lua.create_string(bytes.as_bytes())?;
            compiled.borrow_mut().push(bytes);
            Ok(result)
        })?,
    )?;
    luau.put(
        "load",
        lua.create_scalar(c"load", move |lua, args| {
            let bytecode = Value::argument::<luau::LuaString>(args, 0)?.to_bytes()?;
            let options = Value::argument::<Table>(args, 1)?;
            let custom: Table = options.read("environment")?;
            assert!(!options.read::<bool>("injectGlobals")?, "harness supports injectGlobals=false only");
            let environment = fresh_environment(lua, &custom)?;
            #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
            lua.set_eager_jit(false);
            let emitted = emitted.borrow();
            let bytes = emitted.iter().find(|code| code.as_bytes() == bytecode).expect("compiler output");
            lua.load_bytecode(&options.read::<String>("debugName")?, bytes, Some(&environment))
        })?,
    )?;
    #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
    if codegen_supported() {
        luau.put(
            "loadNative",
            lua.create_scalar(c"loadNative", |lua, args| -> Result<Function> {
                let source = Value::argument::<luau::LuaString>(args, 0)?;
                let options = Value::argument::<Table>(args, 1)?;
                let custom: Table = options.read("environment")?;
                let environment = fresh_environment(lua, &custom)?;
                let mut names = std::collections::BTreeSet::new();
                collect_names(&environment, &mut names, 0)?;
                collect_names(&lua.globals()?, &mut names, 0)?;
                let bytes = Compiler {
                    optimization: 2,
                    mutable_globals: names.into_iter().map(|name| std::ffi::CString::new(name).unwrap()).collect(),
                    ..Compiler::default()
                }.compile(source.to_bytes()?)?;
                let previous = lua.globals()?;
                let replace = |env: &Table| unsafe {
                    lua.with_state(1, |state| {
                        lua.push_value(&env.into())?;
                        ffi::lua_replace(state, ffi::LUA_GLOBALSINDEX);
                        Ok::<_, luau::Error>(())
                    })?
                };
                let name = options.read::<String>("debugName")?;
                replace(&environment)?;
                unsafe { ffi::lua_setsafeenv(lua.state(), ffi::LUA_GLOBALSINDEX, 1); }
                lua.set_eager_jit(true);
                let loaded = lua.load_bytecode(&name, &bytes, Some(&environment));
                replace(&previous)?;
                lua.set_eager_jit(false);
                loaded
            })?,
        )?;
    }
    lua.globals()?.put("Luau", luau)?;

    let serde = lua.create_table()?;
    serde.put(
        "encode",
        lua.create_scalar(c"encode", |lua, args| {
            let format = Value::argument::<String>(args, 0)?;
            let value = Value::argument::<Value>(args, 1)?;
            assert_eq!(format, "json", "harness supports json only");
            let json: serde_json::Value = lua.to_json(&value)?;
            serde_json::to_string(&json).map_err(|error| luau::Error::message(error.to_string()))
        })?,
    )?;
    lua.globals()?.put("Serde", serde)?;
    Ok(())
}

/// Guarded builtin fast paths (math.floor, string.byte, table.insert) under replaced globals,
/// getfenv/setfenv, captured aliases, argument-order mutation, arity/coercion, exact errors and
/// allocation stress. Every check asserts its expected value in the O0 interpreter; when native
/// codegen is supported, the same checks run on O2 native code (safeenv, JIT) and the full JSON log
/// of values and error messages must match the interpreter's byte for byte. Without codegen support
/// (Luau.loadNative is nil) only the interpreted run and its assertions execute.
#[test]
fn native_builtins_guarded_fast_paths() -> Result<()> {
    let lua = Lua::new().unwrap();
    install_host(&lua)?;
    if !codegen_supported() {
        eprintln!("luau_vm: native codegen unsupported on this build/CPU; interpreter-only comparison");
    }
    lua.load("native_builtins", NATIVE_BUILTINS)?.call_void(&[])
}

/// The interpreter runs a Luau iterator of a generic for as one of its frames (LUA_CALLINFO_FORGLOOP), so the iterator can
/// yield its coroutine as on Roblox; the stock VM raised "attempt to yield across metamethod/C-call boundary". Native code
/// keeps the stock C call. `const Name = value` parses as a local, as Roblox's Luau does.
#[test]
fn an_interpreted_iterator_yields_and_const_declares_a_local() -> Result<()> {
    let lua = Lua::new().unwrap();
    #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
    lua.set_eager_jit(false);
    let result: String = lua
        .load("iterator_yield", r#"
            const Limit = 3
            local function Count(State, Index)
                coroutine.yield("pause")
                if Index < State then
                    return Index + 1, Index * 2
                end
                return nil
            end
            local Thread = coroutine.wrap(function()
                local Seen = {}
                for Index, Double in Count, Limit, 0 do
                    table.insert(Seen, `{Index}/{Double}`)
                end
                return table.concat(Seen, " ")
            end)
            local Pauses = 0
            local Value = Thread()
            while Value == "pause" do
                Pauses += 1
                Value = Thread()
            end
            local const = 2
            return `{Value} {Pauses} {const}`
            "#)?.call_one(&[])?.read()?;
    assert_eq!(result, "1/0 2/2 3/4 4 2");
    Ok(())
}

/// `math.isnan`, `math.isinf` and `math.isfinite`, Luau's number classifiers (0.701; upstream's own since the 0.746 bump): the
/// results, the strings `luaL_checknumber` takes, the errors, one result, and a constant argument folded by the compiler, with the
/// same answers interpreted, natively compiled and through a plain C call (a table's field, never a fast call).
#[test]
fn math_number_classifiers_answer_as_luau_does() -> Result<()> {
    for (jit, lua) in vms() {
        let result: String = lua
            .load("classifiers", r##"
                local K = { Zero = 0, One = 1, Huge = math.huge }
                local Field = { isnan = math.isnan, isinf = math.isinf, isfinite = math.isfinite }
                local Out = {}
                for _, Value in { K.Zero, -K.Zero, K.One, 1e308 * K.One, 5e-324 * K.One, K.Huge, -K.Huge, K.Zero / K.Zero, -(K.Zero / K.Zero), 1e308 * 10 * K.One } do
                    local Fast = `{math.isnan(Value)} {math.isinf(Value)} {math.isfinite(Value)}`
                    assert(Fast == `{Field.isnan(Value)} {Field.isinf(Value)} {Field.isfinite(Value)}`, "a C call answers as the fast call")
                    table.insert(Out, Fast)
                end
                for _, Text in { "1", " 1 ", "0x10", "1e400", "inf", "nan" } do
                    table.insert(Out, `{math.isnan(Text)} {math.isinf(Text)} {math.isfinite(Text)}`)
                end
                assert(math.isnan(0 / 0) and not math.isnan(0) and math.isinf(math.huge) and not math.isinf(-4) and math.isfinite(42) and not math.isfinite(-math.huge))
                assert(select("#", math.isnan(1)) == 1 and select("#", math.isfinite(1, 2, 3)) == 1)
                local function Error(Function, ...)
                    local Ok, Message = pcall(Function, ...)
                    assert(not Ok)
                    return Message
                end
                table.insert(Out, Error(math.isnan, nil))
                table.insert(Out, Error(math.isinf))
                table.insert(Out, Error(math.isfinite, "abc"))
                table.insert(Out, Error(math.isnan, {}))
                return table.concat(Out, "|")
                "##)?.call_one(&[])?.read()?;
        assert_eq!(
            result,
            "false false true|false false true|false false true|false false true|false false true|false true false|false true false|\
             true false false|true false false|false true false|\
             false false true|false false true|false false true|false true false|false true false|true false false|\
             invalid argument #1 to 'isnan' (number expected, got nil)|missing argument #1 to 'isinf' (number expected)|\
             invalid argument #1 to 'isfinite' (number expected, got string)|invalid argument #1 to 'isnan' (number expected, got table)",
            "jit {jit}"
        );
    }
    Ok(())
}

unsafe extern "C-unwind" {
    fn lua_setfloatmode(state: *mut ffi::lua_State, mode: std::ffi::c_int) -> std::ffi::c_int;
}

/// The smallest subnormal double times one, in the host's own arithmetic (never folded): 0 if the host ran in a flushing mode.
fn host_product() -> f64 {
    std::hint::black_box(5e-324_f64) * std::hint::black_box(1.0_f64)
}

/// lua_setfloatmode (patches/luau/19-float-mode.patch): in the flushing mode the interpreter makes a subnormal result zero and still
/// reads a subnormal operand as itself (x86 flush-to-zero without denormals-are-zero), a Rust function the script calls computes in
/// it too, and the host's own arithmetic finds its mode back once the interpreter returns, also when an error unwinds out of it (the
/// VM is built without unwind semantics on MSVC: where the error lands puts it back). The keep mode keeps subnormals; a compile asked
/// to (the mutable global "@floatmode:flush") folds constants in the flushing mode. Elsewhere than x86-64 nothing flushes.
/// Interpreted, and in native code when the CPU supports it (products by 3: native code drops a multiplication by 1).
#[test]
fn the_float_mode_flushes_subnormal_results_inside_the_interpreter_only() -> Result<()> {
    const PROBE: &str = r#"
        local B = buffer.create(8)
        buffer.writeu32(B, 0, 1)
        buffer.writeu32(B, 4, 0)
        local Sub = buffer.readf64(B, 0) -- the smallest subnormal, read at run time
        local F = buffer.create(4)
        buffer.writef32(F, 0, Sub + 1e-39) -- a float32 that is subnormal
        local Caught = select(2, pcall(function() error({ Sub * 3 }) end))[1] -- (a number would gain the error's position)
        return Sub * 3, buffer.readu32(F, 0), vector.create(Sub + 1e-39, 0, 0).X, Sub > 0, Sub * 2 ^ 60, HostProduct(Sub), Caught, Sub * 3
    "#;
    let flushes = cfg!(target_arch = "x86_64");
    let subnormal_f32 = (1e-39_f32) as f64;
    for (jit, lua) in vms() {
        let state = lua.current_thread()?.state();
        lua.globals()?.put("HostProduct", lua.create_scalar(c"HostProduct", |_, args| Ok(std::hint::black_box(Value::argument::<f64>(args, 0)?) * std::hint::black_box(3.0)))?)?;
        type Probe = (f64, u32, f64, bool, f64, f64, f64, f64);
        let probe = || -> Result<Probe> {
            let values = lua.load("=probe", PROBE)?.call(&[])?;
            assert_eq!(values.len(), 8);
            Ok((values[0].read()?, values[1].read()?, values[2].read()?, values[3].read()?, values[4].read()?, values[5].read()?, values[6].read()?, values[7].read()?))
        };
        // the default leaves the thread's mode as it is: kept
        let kept: Probe = probe()?;
        let three = 3.0 * 5e-324;
        assert_eq!(kept, (three, 0x000AE398, subnormal_f32, true, 5e-324 * 2f64.powi(60), three, three, three), "jit {jit}");

        assert_eq!(unsafe { lua_setfloatmode(state, 1) } != 0, flushes);
        let flushed: Probe = probe()?;
        if flushes {
            // (a caught error inside the interpreter keeps the mode for what runs after it)
            assert_eq!(flushed, (0.0, 0, 0.0, true, 5e-324 * 2f64.powi(60), 0.0, 0.0, 0.0), "jit {jit}");
        } else {
            assert_eq!(flushed, kept);
        }
        assert_eq!(host_product(), 5e-324, "the mode stays inside the interpreter (jit {jit})");
        // an error that unwinds out of the interpreter, from a nested entry too (a Rust function's call back into Luau)
        lua.globals()?.put("Reenter", lua.create_action(c"Reenter", |lua, _| lua.load("=error", "local B = buffer.create(8) buffer.writeu32(B, 0, 1) error(buffer.readf64(B, 0) * 3)")?.call_void(&[]))?)?;
        assert!(lua.load("=error", "Reenter()")?.call_void(&[]).is_err());
        assert_eq!(host_product(), 5e-324, "the mode stays inside the interpreter after an error (jit {jit})");
        lua.globals()?.put("Fail", lua.create_action(c"Fail", |_, _| -> Result<()> { Err(luau::Error::message("a Rust function's error")) })?)?;
        assert!(lua.load("=error", "Fail()")?.call_void(&[]).is_err());
        assert_eq!(host_product(), 5e-324, "after a Rust function's error (jit {jit})");
        let resumed: Result<()> = lua.load("=error", "coroutine.wrap(function() error('in a coroutine') end)()")?.call_void(&[]);
        assert!(resumed.is_err());
        assert_eq!(host_product(), 5e-324, "after an error in a coroutine (jit {jit})");

        unsafe { lua_setfloatmode(state, 2) };
        let kept_again: Probe = probe()?;
        assert_eq!(kept_again, kept, "the keep mode (jit {jit})");

        // constants fold in the flushing mode when the compile asks, whatever mode they then run in
        let values = lua.load_bytecode("=fold", &Compiler { optimization: 2, flush_floats: true, ..Compiler::default() }.compile("return 2 ^ -1074, 5e-324 * 1, vector.create(1e-45, 0, 0).X")?, None)?.call(&[])?;
        let folded = (values[0].read::<f64>()?, values[1].read::<f64>()?, values[2].read::<f64>()?);
        assert_eq!(folded, if flushes { (0.0, 0.0, 0.0) } else { (5e-324, 5e-324, (1e-45_f32) as f64) }, "jit {jit}");
        let values = lua.load_bytecode("=fold", &Compiler { optimization: 2, flush_floats: false, ..Compiler::default() }.compile("return 2 ^ -1074, 5e-324 * 1")?, None)?.call(&[])?;
        let unfolded = (values[0].read::<f64>()?, values[1].read::<f64>()?);
        assert_eq!(unfolded, (5e-324, 5e-324), "jit {jit}");
        assert_eq!(host_product(), 5e-324, "the mode stays inside the compile (jit {jit})");
    }
    Ok(())
}

#[test]
fn host_handle_and_reference_limits_keep_their_public_types() {
    use r_engine::lua::{light_keys, refs, types::LInstanceHandle};
    let LInstanceHandle(target) = LInstanceHandle(None);
    assert!(target.is_none());
    let _: fn() = light_keys::keys_registered;
    let limits: [i32; 3] = [refs::WORK_LIMIT, refs::WAIT_LIMIT, refs::SLOTS];
    assert_eq!(limits, [900_000, 950_000, 1_000_000]);
    let engine = r_engine::Engine::new(Default::default()).unwrap();
    assert!(!refs::at_capacity(&engine));
    let lua = Lua::new().unwrap();
    engine.lua.borrow_mut().admission = Some(refs::Admission::new(&lua));
    assert!(!refs::at_capacity(&engine));
    lua.limit_references(1024, "test");
    assert!(refs::at_capacity(&engine));
    drop(lua);
    assert!(!refs::at_capacity(&engine));
    engine.teardown();
}

#[test]
fn char_counts_stop_at_the_first_invalid_argument() -> Result<()> {
    use r_engine::cost;
    let lua = Lua::new()?;
    lua.sandbox()?;
    cost::set_work_counting(&lua, true);
    let probe: Function = lua.load("=char_counts", r#"
        return function(value)
            local function fails(f, message, ...)
                local ok, err = pcall(f, ...)
                assert(not ok and string.find(err, message, 1, true))
            end
            fails(string.char, "invalid value", 65, 256, 66)
            fails(string.char, "number expected", false, 65)
            fails(utf8.char, "value out of range", 65, 0x20ac, 0x110000, 66)
            fails(utf8.char, "number expected", false)
            assert(string.char("65", 66) == "AB")
            assert(utf8.char("65") == "A")
            string.char(value)
            utf8.char(68, 69)
        end
    "#)?.call_one(&[])?.read()?;
    let counts = || unsafe {
        let c = &*cost::lua_workcounters(lua.state());
        (c.hostops[cost::STRCHARS_SLOT], c.hostops[cost::UTF8CHARS_SLOT])
    };
    let before = counts();
    probe.call_void(&[67.into()])?;
    let after = counts();
    assert_eq!((after.0 - before.0, after.1 - before.1), (4, 5));
    Ok(())
}
