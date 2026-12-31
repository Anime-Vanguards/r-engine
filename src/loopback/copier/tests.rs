#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use crate::luau::prelude::*;

use super::{Key, Wire, capture_iter, capture_table, rebuild_table};
use crate::{Emulator, Engine, Options, lua::bindable::{self, Refused, Tally}, mount::ProjectSpec};

fn harness() -> (Emulator, LuaTable) {
    let emu = Emulator::start(Engine::new(Options::default()).expect("engine"), &ProjectSpec::default()).expect("start");
    let env = crate::lua::modules::environment(&emu.lua, &emu.engine, emu.engine.world().game).expect("env");
    (emu, env)
}

/// Whether a dictionary holds an entry that doesn't arrive (an array keeps its holes, which count)
fn has_table_nil(wire: &Wire) -> bool {
    matches!(wire, Wire::Table(entries) if entries.iter().any(|(key, item)| matches!((key, item), (Key::Name(_), Wire::Nil)) || has_table_nil(item)))
}

fn assert_matches_typed(emu: &Emulator, table: &LuaTable, label: &str) -> Wire {
    let (mut fast_t, mut typed_t) = (Tally { values: 10, bytes: 25 }, Tally { values: 10, bytes: 25 });
    let fast = capture_table(&emu.lua, &emu.engine, table, 2, &mut fast_t).unwrap_or_else(|e| panic!("{label}: fast failed: {e:?}"));
    let typed = super::super::wire::capture(&emu.lua, &emu.engine, &LuaValue::Table(table.clone()), &mut Vec::new(), 2, &mut typed_t)
        .unwrap_or_else(|e| panic!("{label}: typed failed: {e:?}"));
    assert!(!has_table_nil(&fast), "{label}: stray Wire::Nil in {fast:?}");
    assert_eq!(format!("{fast:?}"), format!("{typed:?}"), "{label}: wire mismatch");
    assert_eq!(super::super::wire::encoded_size(std::slice::from_ref(&fast)), super::super::wire::encoded_size(std::slice::from_ref(&typed)), "{label}: size mismatch");
    assert_eq!((fast_t.values, fast_t.bytes), (typed_t.values, typed_t.bytes), "{label}: tally mismatch");
    fast
}

fn assert_refused_matches_typed(emu: &Emulator, table: &LuaTable, start: (u64, u64), label: &str) {
    let (mut fast_t, mut typed_t) = (Tally { values: start.0, bytes: start.1 }, Tally { values: start.0, bytes: start.1 });
    let fast = capture_table(&emu.lua, &emu.engine, table, 2, &mut fast_t);
    let typed = super::super::wire::capture(&emu.lua, &emu.engine, &LuaValue::Table(table.clone()), &mut Vec::new(), 2, &mut typed_t);
    match (fast, typed) {
        (Err(Refused::Message(a)), Err(Refused::Message(b))) => assert_eq!(a, b, "{label}: message mismatch"),
        (Err(Refused::Raised(a)), Err(Refused::Raised(b))) => assert_eq!(a, b, "{label}: raised mismatch"),
        (fast, typed) => panic!("{label}: refusal mismatch: fast={fast:?}, typed={typed:?}"),
    }
    assert_eq!((fast_t.values, fast_t.bytes), (typed_t.values, typed_t.bytes), "{label}: tally mismatch");
}

/// Colliding numeric/string dicts with side objects, post-resolve non-sendable userdata, and fast-path
/// tables each match `wire::capture` independently without placeholder drift, stray `Wire::Nil` entries,
/// or metamethod side effects.
#[test]
fn colliding_dicts_and_unsupported_values_match_typed_copier() {
    let (emu, env) = harness();
    let (cases, proxy_hits): (LuaTable, LuaFunction) = emu.lua.load_in("=Test", r#"
            local hits = 0
            local proxy = newproxy(true)
            local mt = getmetatable(proxy)
            mt.__index = function() hits += 1 end
            mt.__tostring = function() hits += 1 return "p" end
            local users, folder = {}, Instance.new("Folder")
            for i = 1, 16 do users[1000000 + i] = CFrame.new(i, i * 2, i * 3) end
            return {
                { "float collision datatypes", { [1.2] = Color3.new(1, 0, 0), [1.8] = Color3.new(0, 1, 0) } },
                { "int and string collision", { [2] = Color3.new(0, 0, 1), ["2"] = CFrame.new(1, 2, 3) } },
                { "overflow and min i64 collision", { [math.huge] = Color3.new(1, 0, 0), [-2 ^ 63] = CFrame.new(4, 5, 6), ["-9223372036854775808"] = UDim2.new(0, 1, 0, 2) } },
                { "nested datatype collision a", { { [1.2] = { Color3.new(1, 0, 0) }, [1.8] = 42 }, CFrame.new(3, 4, 5) } },
                { "nested datatype collision b", { { [1.8] = { Color3.new(0, 1, 0) }, [1.2] = 99 }, CFrame.new(3, 4, 5) } },
                -- (the loop meets the two keys as they are written here, 1.2 of three before 1.5: the last value doesn't arrive, and no
                -- entry does: tools/parity/probes/loopback/remote_table_edges.luau)
                { "collision string vs sharedtable a", { { [1.2] = "keepA", [1.8] = SharedTable.new({ x = 1 }) }, CFrame.new(3, 4, 5) } },
                { "collision string vs sharedtable b", { { [1.8] = "keepB", [1.2] = SharedTable.new({ x = 2 }) }, CFrame.new(3, 4, 5) } },
                { "collision color3 vs raycastparams a", { { [1.2] = Color3.new(1, 0, 0), [1.8] = RaycastParams.new() }, CFrame.new(3, 4, 5) } },
                { "collision color3 vs raycastparams b", { { [1.8] = Color3.new(0, 1, 0), [1.2] = RaycastParams.new() }, CFrame.new(3, 4, 5) } },
                { "collision non-sendable userdata", { [1.2] = SharedTable.new(), [1.8] = OverlapParams.new() } },
                { "collision string enum and newproxy", { { [1.2] = "keepF", [1.5] = Enum.Material, [1.8] = proxy }, CFrame.new(3, 4, 5) } },
                { "collision string vs nested sharedtable a", { { [1.2] = "old", [1.8] = { SharedTable.new() } }, CFrame.new(3, 4, 5) } },
                { "collision string vs nested sharedtable b", { { [1.8] = "old", [1.2] = { SharedTable.new() } }, CFrame.new(3, 4, 5) } },
                { "array with non-sendable userdata", { Color3.new(1, 0, 0), SharedTable.new(), RaycastParams.new(), Enum.Material.Wood } },
                { "fast numeric map users", { users, Enum.Material.Wood } },
                { "fast single numeric cframe", { { [42] = CFrame.new(7, 8, 9) }, Enum.Material.Wood } },
                { "fast colliding strings", { { [1.2] = "a", [1.8] = "b" }, CFrame.new(3, 4, 5) } },
                { "fast collision color3 vs print a", { { [1.2] = Color3.new(1, 0, 0), [1.8] = print }, CFrame.new(3, 4, 5) } },
                { "fast collision color3 vs print b", { { [1.8] = Color3.new(0, 1, 0), [1.2] = print }, CFrame.new(3, 4, 5) } },
                { "fast string dict datatype and instance", { { a = Color3.new(1, 0, 0), b = folder }, Enum.Material.Wood } },
                { "fast array with print hole", { { [1] = Color3.new(1, 0, 0), [2] = print, [3] = Enum.Material.Wood }, CFrame.new(3, 4, 5) } },
                { "wrapped bare enumitem", { Enum.Material.Wood } },
                { "wrapped bare cframe", { CFrame.new(3, 4, 5) } },
                { "single brickcolor array", { BrickColor.new("Really red") } },
            }, function() return hits end
        "#, &env).and_then(|f| f.call(&[])).and_then(|v| Ok((v[0].read()?, v[1].read()?))).expect("cases");
    let rebuilt_cases = emu.lua.create_table().expect("rebuilt");
    for (index, entry) in cases.sequence::<LuaTable>().enumerate() {
        let entry = entry.expect("entry");
        let label: String = entry.raw_read(1).expect("label");
        let table: LuaTable = entry.raw_read(2).expect("case table");
        let wire = assert_matches_typed(&emu, &table, &label);
        let rebuilt = rebuild_table(&emu.lua, &emu.engine, &wire, &|id| Some(id))
            .unwrap_or_else(|e| panic!("{label}: rebuild failed: {e:?}"));
        rebuilt_cases.raw_put(index + 1, rebuilt).expect("set rebuilt");
    }
    assert_eq!(rebuilt_cases.raw_len().unwrap(), 24);
    assert_eq!(proxy_hits.call_one(&[]).and_then(|v| v.read::<i64>()).expect("hits"), 0, "newproxy metamethods must not run");
    let check: LuaFunction = emu.lua.load_in("=Test", r#"return function(v)
            assert(typeof(v[1]["1"]) == "Color3", "case 1")
            assert(v[2]["2"] == Color3.new(0, 0, 1) or v[2]["2"] == CFrame.new(1, 2, 3), "case 2")
            assert(v[3]["-9223372036854775808"] ~= nil, "case 3")
            assert(v[4][2] == CFrame.new(3, 4, 5) and v[5][2] == CFrame.new(3, 4, 5), "cases 4-5")
            assert(v[6][1]["1"] == nil and v[6][2] == CFrame.new(3, 4, 5) and v[7][1]["1"] == nil and v[7][2] == CFrame.new(3, 4, 5), "cases 6-7")
            assert(v[8][1]["1"] == nil and v[8][2] == CFrame.new(3, 4, 5) and v[9][1]["1"] == nil and v[9][2] == CFrame.new(3, 4, 5), "cases 8-9")
            assert(next(v[10]) == nil and v[11][1]["1"] == nil and v[11][2] == CFrame.new(3, 4, 5), "cases 10-11")
            assert(v[12][2] == CFrame.new(3, 4, 5) and v[13][2] == CFrame.new(3, 4, 5), "cases 12-13")
            assert(v[14][1] == Color3.new(1, 0, 0) and v[14][2] == nil and v[14][3] == nil and v[14][4] == Enum.Material.Wood, "case 14")
            assert(v[15][1]["1000016"] == CFrame.new(16, 32, 48) and v[15][2] == Enum.Material.Wood, "case 15")
            assert(v[16][1]["42"] == CFrame.new(7, 8, 9) and v[16][2] == Enum.Material.Wood, "case 16")
            assert((v[17][1]["1"] == "a" or v[17][1]["1"] == "b") and v[17][2] == CFrame.new(3, 4, 5), "case 17")
            assert(v[18][1]["1"] == nil and v[18][2] == CFrame.new(3, 4, 5) and v[19][1]["1"] == nil and v[19][2] == CFrame.new(3, 4, 5), "cases 18-19")
            assert(v[20][1].a == Color3.new(1, 0, 0) and typeof(v[20][1].b) == "Instance" and v[20][2] == Enum.Material.Wood, "case 20")
            assert(v[21][1][1] == Color3.new(1, 0, 0) and v[21][1][2] == nil and v[21][1][3] == Enum.Material.Wood and v[21][2] == CFrame.new(3, 4, 5), "case 21")
            assert(v[22][1] == Enum.Material.Wood and v[23][1] == CFrame.new(3, 4, 5) and v[24][1] == BrickColor.new("Really red"), "cases 22-24")
        end"#, &env).and_then(|f| f.call_one(&[])).and_then(|v| v.read()).expect("check");
    check.call_void(&[(rebuilt_cases).into()]).expect("rebuilt");

    // (a dictionary's entry that doesn't arrive costs nothing, an array's hole a byte)
    for (label, source, size) in [
        ("dict nil ud", r#"return { [string.rep("x", 995)] = SharedTable.new({ a = 1 }) }"#, 2),
        ("array nil ud", r#"return table.create(1000, SharedTable.new({ b = 2 }))"#, 1003),
    ] {
        let t: LuaTable = emu.lua.load_in("=Test", source, &env).and_then(|f| f.call_one(&[])).and_then(|v| v.read()).expect(label);
        let w = assert_matches_typed(&emu, &t, label);
        assert_eq!(super::super::wire::encoded_size(std::slice::from_ref(&w)), size, "{label}");
    }

    let args: Vec<LuaValue> = emu.lua.load_in("=Test", r#"return { { [1.2] = Color3.new(1, 0, 0), [1.8] = Color3.new(0, 1, 0) }, Enum.Material.Wood }, CFrame.new(9, 8, 7), { s = SharedTable.new(), keep = BrickColor.new("Really red") }"#, &env).and_then(|f| f.call(&[])).expect("args").into_iter().collect();
    let fast_all = capture_iter(&emu.lua, &emu.engine, args.iter(), 4).expect("capture_iter");
    let mut typed_t = Tally::default();
    let typed_all: Vec<Wire> = args.iter().map(|v| {
        typed_t.add(super::super::wire::bytes_of(v)).expect("tally");
        super::super::wire::capture(&emu.lua, &emu.engine, v, &mut Vec::new(), 4, &mut typed_t).expect("typed")
    }).collect();
    assert_eq!(format!("{fast_all:?}"), format!("{typed_all:?}"));
    assert_eq!(super::super::wire::encoded_size(&fast_all), super::super::wire::encoded_size(&typed_all));
}

/// Fallback paths preserve exact tally limits, refusal precedence, and single execution of key `__tostring`.
#[test]
fn fallback_preserves_tally_limits_errors_and_single_tostring() {
    let (emu, env) = harness();
    for (label, source) in [
        ("cycle a", r#"local c = {} c.self = c return { [1.2] = c, [1.8] = Color3.new(0, 1, 0) }"#),
        ("cycle b", r#"local c = {} c.self = c return { [1.8] = c, [1.2] = Color3.new(0, 1, 0) }"#),
        ("deep", r#"local t = {} local cur = t for _ = 1, 305 do cur[1] = {} cur = cur[1] end return { [1.2] = t, [1.8] = Color3.new(0, 1, 0) }"#),
        ("shadowed bool", r#"return { [1.2] = { [true] = 1 }, [1.8] = Color3.new(0, 1, 0) }"#),
        ("bool key", r#"return { { [1.2] = Color3.new(1, 0, 0), [1.8] = Color3.new(0, 1, 0) }, { [true] = 1 } }"#),
        ("tostring err", r#"local e = { code = 7 } local k = setmetatable({}, { __tostring = function() error(e) end }) return { { SharedTable.new() }, { [k] = 1 } }"#),
    ] {
        let t: LuaTable = emu.lua.load_in("=Test", source, &env).and_then(|f| f.call_one(&[])).and_then(|v| v.read()).expect(label);
        assert_refused_matches_typed(&emu, &t, (10, 25), label);
    }

    for (label, source) in [
        ("tally collide", r#"return { [1.2] = "abcd", [1.8] = Color3.new(0, 1, 0) }"#),
        ("tally nil ud", r#"return { a = "abcd", b = SharedTable.new() }"#),
    ] {
        let t: LuaTable = emu.lua.load_in("=Test", source, &env).and_then(|f| f.call_one(&[])).and_then(|v| v.read()).expect(label);
        for (ok_start, err_start) in [((bindable::COPY_VALUES - 2, 25), (bindable::COPY_VALUES - 1, 25)), ((10, bindable::COPY_BYTES - 6), (10, bindable::COPY_BYTES - 5))] {
            let (mut fast_t, mut typed_t) = (Tally { values: ok_start.0, bytes: ok_start.1 }, Tally { values: ok_start.0, bytes: ok_start.1 });
            let fast = capture_table(&emu.lua, &emu.engine, &t, 2, &mut fast_t).expect("exact limit");
            let typed = super::super::wire::capture(&emu.lua, &emu.engine, &LuaValue::Table(t.clone()), &mut Vec::new(), 2, &mut typed_t).expect("typed limit");
            assert_eq!(format!("{fast:?}"), format!("{typed:?}"), "{label}");
            assert_eq!((fast_t.values, fast_t.bytes), (typed_t.values, typed_t.bytes), "{label}");
            assert_refused_matches_typed(&emu, &t, err_start, label);
        }
    }

    for (label, source) in [
        ("after nil ud", r#"local n = 0 local k = setmetatable({}, { __tostring = function() n += 1 return "k" end }) return { { SharedTable.new() }, { [k] = 1 } }, function() return n end"#),
        ("after collide", r#"local n = 0 local k = setmetatable({}, { __tostring = function() n += 1 return "k" end }) return { { [1.2] = Color3.new(1, 0, 0), [1.8] = Color3.new(0, 1, 0) }, { [k] = 1 } }, function() return n end"#),
    ] {
        let (t, calls): (LuaTable, LuaFunction) = emu.lua.load_in("=Test", source, &env).and_then(|f| f.call(&[])).and_then(|v| Ok((v[0].read()?, v[1].read()?))).expect(label);
        let (mut fast_t, mut typed_t) = (Tally::default(), Tally::default());
        let fast = capture_table(&emu.lua, &emu.engine, &t, 2, &mut fast_t).expect(label);
        assert_eq!(calls.call_one(&[]).and_then(|v| v.read::<i64>()).expect("calls"), 1, "{label}: __tostring ran more than once");
        let typed = super::super::wire::capture(&emu.lua, &emu.engine, &LuaValue::Table(t.clone()), &mut Vec::new(), 2, &mut typed_t).expect(label);
        assert_eq!(calls.call_one(&[]).and_then(|v| v.read::<i64>()).expect("calls"), 2);
        assert_eq!(format!("{fast:?}"), format!("{typed:?}"), "{label}");
        assert_eq!((fast_t.values, fast_t.bytes), (typed_t.values, typed_t.bytes), "{label}");
    }
}
