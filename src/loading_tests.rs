//! `loadstring`, `debug.loadmodule` and the services Roblox keeps to itself, through the script API (lua/loading.rs,
//! services::ROBLOX_ONLY_SERVICES); the lines are what Studio 0.747 printed for tools/parity/probes/loadstring.luau,
//! core_services.luau.

#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::rc::Rc;

use crate::luau::prelude::*;

use super::{Engine, Options, RunContext, lua as engine_lua, test_script};

/// Runs `source` as a script of a fresh engine with `options`, then its clock for a second: the lines it printed.
#[inline(never)]
fn run(options: Options, source: &str) -> Vec<String> {
    let engine = Engine::new(options).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    script(&lua, &engine, source)
}

#[inline(never)]
fn script(lua: &Lua, engine: &Rc<Engine>, source: &str) -> Vec<String> {
    script_with(lua, engine, source, false)
}

/// [`run`] with the VM's globals at `Base` in the script's environment: a script cannot reach them (its environment's metatable
/// is locked, as a client's), and the native sandbox tests chain their sandboxes to them, the VM's safe global base
#[inline(never)]
fn run_with_base(options: Options, source: &str) -> Vec<String> {
    let engine = Engine::new(options).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    script_with(&lua, &engine, source, true)
}

#[inline(never)]
fn script_with(lua: &Lua, engine: &Rc<Engine>, source: &str, base: bool) -> Vec<String> {
    let env = test_script::environment(lua, engine);
    if base {
        let globals = engine.lua.borrow().shared.clone().expect("globals");
        env.raw_put("Base", globals).expect("Base");
    }
    test_script::run_script_in(lua, engine, source, env, 1.0);
    let entries = &engine.state.borrow().output.entries;
    let errors: Vec<String> = entries.iter().filter(|e| e.kind == "error").map(|e| e.message.to_string()).collect();
    assert!(errors.is_empty(), "{errors:?}");
    entries.iter().filter(|e| e.kind == "print").map(|e| e.message.to_string()).collect()
}

#[inline(never)]
fn server(load_string: bool) -> Options {
    Options { mode: "play".into(), run_context: RunContext::Server, local_player: false, load_string, ..Options::default() }
}

#[inline(never)]
fn check(lines: &[String], wanted: &[&str]) {
    assert_eq!(lines.iter().map(String::as_str).collect::<Vec<_>>(), wanted, "{lines:#?}");
}

const MODULES: &str = r##"
    local function Make(Name, Source, Class)
        local Module = Instance.new(Class or "ModuleScript")
        Module.Name = Name
        Module.Source = Source
        Module.Parent = game:GetService("ReplicatedStorage")
        return Module
    end
"##;

#[test]
fn loadstring_is_refused_on_a_client_and_where_the_server_has_it_off() {
    let source = r##"
        print(type(loadstring), pcall(loadstring, "return 1"))
        print(pcall(loadstring))
    "##;
    let refused = ["function false loadstring() is not available", "false loadstring() is not available"];
    check(&run(Options::default(), source), &refused);
    check(&run(Options { mode: "play".into(), load_string: true, ..Options::default() }, source), &refused);
    check(&run(server(false), source), &refused);
    let enabled = run(server(true), source);
    assert!(enabled[0].starts_with("function true function: "), "{enabled:?}");
    assert_eq!(enabled[1], "false missing argument #1 to 'loadstring' (string expected)");
}

#[test]
fn loadstring_compiles_a_chunk_in_the_callers_environment_without_running_it() {
    let lines = run(
        server(true),
        r##"
        local Chunk = loadstring("Ran = (Ran or 0) + 1 return Ran, script, ...")
        print("loaded", type(Chunk), Ran)
        print("called", Chunk("a") == 1, select(2, Chunk()) == script, select(3, Chunk("b")), Ran, rawget(getfenv(1), "Ran"))
        print("env", getfenv(Chunk) == getfenv(1), pcall(loadstring, "return 1") and select(2, pcall(function() return getfenv(loadstring("return 1")) == getfenv(1) end)))
        print("twins", loadstring("return 1") == loadstring("return 1"))
        local Fenced = loadstring("return Marker, type(print), script")
        print("setfenv", setfenv(Fenced, { Marker = "replaced", type = type }) == Fenced, Fenced())
        print("caller", Marker, type(print))
        setfenv(Fenced, setmetatable({ Marker = "layered" }, { __index = getfenv(1) }))
        print("layered", Fenced())
        print("yields", loadstring("task.wait() return 'waited'")())
        "##,
    );
    check(
        &lines,
        &[
            "loaded function nil",
            "called true true b 3 3",
            "env true true",
            "twins false",
            "setfenv true replaced nil nil",
            "caller nil function",
            "layered layered function Test",
            "yields waited",
        ],
    );
}

#[test]
fn loadstring_names_its_chunk_and_answers_a_syntax_error_as_a_message() {
    let lines = run(
        server(true),
        r##"
        local function Fail(...) return select(2, pcall(loadstring(...))) end
        print(Fail("error('boom')"))
        print(Fail("error('boom')", "Name"))
        print(Fail("error('boom')", "=Name"))
        print(Fail("error('boom')", "@Name"))
        print(Fail("local A = 1\nerror('boom')"))
        print(debug.info(loadstring("return 1", "=Name"), "s"), debug.info(loadstring(""), "s"), debug.info(loadstring("\0\1\2"), "s"))
        print(loadstring("local = 1"))
        print(loadstring("local = 1", "=Name"))
        print(select("#", loadstring("local = 1")), select("#", loadstring("return 1")))
        print(loadstring(12))
        print(pcall(loadstring, nil))
        print(pcall(loadstring, {}))
        print(pcall(loadstring, "return 1", {}))
        "##,
    );
    check(
        &lines,
        &[
            "[string \"error('boom')\"]:1: boom",
            "[string \"Name\"]:1: boom",
            "Name:1: boom",
            "Name:1: boom",
            "[string \"local A = 1...\"]:2: boom",
            "Name [string \"\"] [string \"\"]",
            "nil [string \"local = 1\"]:1: Expected identifier when parsing variable name, got '='",
            "nil Name:1: Expected identifier when parsing variable name, got '='",
            "2 1",
            "nil [string \"12\"]:1: Expected identifier when parsing expression, got '12'",
            "false invalid argument #1 to 'loadstring' (string expected, got nil)",
            "false invalid argument #1 to 'loadstring' (string expected, got table)",
            "false invalid argument #2 to 'loadstring' (string expected, got table)",
        ],
    );
}

#[test]
fn loadmodule_is_not_enabled_unless_the_run_turns_it_on() {
    let lines = run(
        Options::default(),
        r##"
        print(type(debug.loadmodule), pcall(debug.loadmodule, Instance.new("ModuleScript")))
        print(pcall(debug.loadmodule))
        "##,
    );
    check(&lines, &["function false debug.loadmodule is not enabled.", "false debug.loadmodule is not enabled."]);
}

#[test]
fn loadmodule_compiles_a_modules_source_without_running_it() {
    let source = format!(
        "{MODULES}{}",
        r##"
        local Counter = Make("Counter", "_G.Loads = (_G.Loads or 0) + 1 return { Count = _G.Loads, Script = script, Arguments = select('#', ...) }")
        local Load, Problem, Cleanup = debug.loadmodule(Counter)
        print("loaded", type(Load), Problem, type(Cleanup), select("#", debug.loadmodule(Counter)), _G.Loads)
        print("info", debug.info(Load, "s"), debug.info(Load, "l"))
        local First, Second = Load(), Load("a", "b")
        print("calls", First.Count, Second.Count, First ~= Second, First.Script == Counter, Second.Arguments)
        print("require", require(Counter).Count, require(Counter).Count, Load().Count)
        print("cleanup", select("#", Cleanup()), Load().Count)
        Counter.Source = "return 'second'"
        Counter.Name = "Renamed"
        local Again = debug.loadmodule(Counter)
        print("source", Again(), debug.info(Again, "s"), debug.info(Load, "s"))
        local Loose = Instance.new("ModuleScript")
        print("fresh", debug.info(debug.loadmodule(Loose), "s"), select("#", debug.loadmodule(Loose)()))
        print("fails", pcall(debug.loadmodule(Make("Fail", "local A = 1\nerror('boom')"))))
        print("yields", debug.loadmodule(Make("Yields", "task.wait() return 'waited'"))())
        "##
    );
    let lines = run(Options { load_module: true, ..Options::default() }, &source);
    check(
        &lines,
        &[
            "loaded function nil function 3 nil",
            "info ReplicatedStorage.Counter 1",
            "calls 1 2 true true 2",
            "require 3 3 4",
            "cleanup 0 5",
            "source second ReplicatedStorage.Renamed ReplicatedStorage.Counter",
            "fresh ModuleScript 0",
            "fails false ReplicatedStorage.Fail:2: boom",
            "yields waited",
        ],
    );
}

#[test]
fn a_loaded_modules_environment_is_its_own_and_setfenv_replaces_it() {
    let source = format!(
        "{MODULES}{}",
        r##"
        local Reader = Make("Reader", "return { getfenv(1), script, _G, shared, game }")
        local Load = debug.loadmodule(Reader)
        local Env, Script, Globals, Shared, Game = table.unpack(Load())
        print("env", Env == getfenv(Load), Env ~= getfenv(1), Script == Reader, rawget(Env, "script") == Reader, Globals == _G, Shared == shared, Game == game)
        local Twin = debug.loadmodule(Reader)
        print("twin", Twin ~= Load, getfenv(Twin) ~= Env, require(Reader)[1] ~= Env)
        print("requires", Env.require(Make("Dependency", "return 'dependency ' .. script.Name")))
        local Fenced = debug.loadmodule(Make("Fenced", "return Marker, type(print), script"))
        local Default = getfenv(Fenced)
        print("setfenv", setfenv(Fenced, { Marker = "replaced", type = type }) == Fenced, Fenced())
        local Layered = setmetatable({ Marker = "layered", script = "mocked", print = false }, { __index = Default })
        setfenv(Fenced, Layered)
        print("layered", getfenv(Fenced) == Layered, Fenced())
        print("other", debug.loadmodule(Make("Fenced", "return Marker, type(print), script.Name"))())
        "##
    );
    let lines = run(Options { load_module: true, ..Options::default() }, &source);
    check(
        &lines,
        &[
            "env true true true true true true true",
            "twin true true true",
            "requires dependency Dependency",
            "setfenv true replaced nil nil",
            "layered true layered boolean mocked",
            "other nil function Fenced",
        ],
    );
}

#[test]
fn loadmodule_answers_a_syntax_error_as_a_message_and_refuses_what_is_no_module() {
    let source = format!(
        "{MODULES}{}",
        r##"
        print(debug.loadmodule(Make("Syntax", "local = 1")))
        print(select("#", debug.loadmodule(Make("Lines", "local A = 1\nlocal B = (\nreturn"))), (select(2, debug.loadmodule(Make("Lines", "local A = 1\nlocal B = (\nreturn")))))
        for _, Case in { { Make("AScript", "return 1", "Script") }, { Make("ALocal", "return 1", "LocalScript") }, { game }, {}, { "return 1" }, { 12 }, { Make("Extra", "return 1"), "more" } } do
            print(pcall(debug.loadmodule, table.unpack(Case)))
        end
        "##
    );
    let lines = run(Options { load_module: true, ..Options::default() }, &source);
    let refused = "false Attempted to call loadmodule with invalid argument(s).";
    check(
        &lines,
        &[
            "nil ReplicatedStorage.Syntax:1: Expected identifier when parsing variable name, got '='",
            "2 ReplicatedStorage.Lines:3: Expected identifier when parsing expression, got 'return'",
            refused,
            refused,
            refused,
            refused,
            refused,
            refused,
            refused,
        ],
    );
}

#[test]
fn services_roblox_keeps_to_itself_answer_nil() {
    let lines = run(
        Options::default(),
        r##"
        for _, Name in { "CoreScriptSyncService", "CorePackages", "RobloxReplicatedStorage", "PluginGuiService", "RobloxPluginGuiService", "AppStorageService", "CSGDictionaryService" } do
            assert(game:GetService(Name) == nil and game:FindService(Name) == nil, Name)
        end
        print(pcall(function() local Service = game:GetService("CoreScriptSyncService") local _ = Service.Name return Service end))
        print(game:GetService("CoreGui"), game:GetService("ScriptContext").Name, game:FindService("ServerStorage"))
        print(pcall(game.FindService, game, "NotAService"))
        "##,
    );
    check(
        &lines,
        &[
            "false Test:5: attempt to index nil with 'Name'",
            "CoreGui Script Context nil",
            "false 'NotAService' is not a valid Service name",
        ],
    );
}

#[test]
fn getfenv_of_the_thread_and_of_an_engine_function_is_the_calling_scripts_environment() {
    let lines = run(
        Options::default(),
        r##"
        local Env = getfenv(1)
        print("script", getfenv(0) == Env, getfenv() == Env, getfenv(print) == Env, getfenv(0).script == script, type(getfenv(0).warn))
        local function Inner() return getfenv(1), getfenv(2), getfenv(0) end
        local Own = setmetatable({}, { __index = Env })
        setfenv(Inner, Own)
        local One, Two, Zero = Inner()
        print("levels", One == Own, Two == Env, Zero == Own, getfenv(Inner) == Own)
        task.spawn(function() print("spawned", getfenv(0) == Env) end)
        local Event = Instance.new("BindableEvent")
        Event.Event:Connect(function() print("handler", getfenv(0) == Env) end)
        Event:Fire()
        print("pcall", select(2, pcall(getfenv, 0)) == Env, coroutine.wrap(function() return getfenv(0) == Env end)())
        print("invalid", select(2, pcall(getfenv, 50)), select(2, pcall(getfenv, "x")))
        "##,
    );
    check(
        &lines,
        &[
            "script true true true true function",
            "levels true true true true",
            "spawned true",
            "pcall true true",
            "invalid invalid argument #1 to 'getfenv' (invalid level) invalid argument #1 to 'getfenv' (number expected, got string)",
            "handler true",
        ],
    );
}

#[test]
fn loadmodule_gives_a_json_module_a_function_that_decodes_it() {
    let folder = crate::test_temp::Temp::new("loadmodule-json");
    std::fs::write(folder.join("Data.json"), r##"{"Name": "Sample", "Values": [1, 2, 3]}"##).unwrap();
    let engine = Engine::new(Options { load_module: true, ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    super::project::mount_at(&engine, &super::project::Mount::parse(&format!("ReplicatedStorage/Mounted={}", folder.to_string_lossy()), false).unwrap()).unwrap();
    let lines = script(
        &lua,
        &engine,
        r##"
        local Module = game:GetService("ReplicatedStorage"):FindFirstChild("Data", true)
        local Load, Problem, Cleanup = debug.loadmodule(Module)
        local First, Second = Load(), Load()
        print(type(Load), Problem, type(Cleanup), First.Name, #First.Values, First ~= Second, debug.info(Load, "s") == Module:GetFullName())
        print(setfenv(Load, setmetatable({}, { __index = getfenv(Load) })) == Load, Load().Values[3], require(Module).Name)
        "##,
    );
    check(&lines, &["function nil function Sample 3 true true", "true 3 Sample"]);
}

#[test]
fn an_edit_run_context_is_both_sides() {
    let source = r##"local RunService = game:GetService("RunService") print(RunService:IsClient(), RunService:IsServer(), RunService:IsRunning(), game:GetService("Players").LocalPlayer, #game:GetService("Players"):GetPlayers())"##;
    // (the command line's edit run context has no local player, as Studio's edit DataModel has none)
    check(&run(Options { run_context: RunContext::Edit, local_player: false, ..Options::default() }, source), &["true true false nil 0"]);
    check(&run(Options::default(), source), &["true false false Player 1"]);
}

#[test]
fn native_loadmodule_preserves_sandbox_overrides_and_falls_back_for_other_globals() {
    let source = format!(
        "{MODULES}{}",
        r##"
        local Worker = Make("Worker", [[
            local Total = 0
            for I = 1, 20 do
                Total += math.abs(-I)
            end
            return {
                Total = Total,
                ScriptName = script.Name,
                Clock = os.clock(),
                Rand = math.random(),
                PrintType = type(print),
                TypeOfNum = type(Total),
            }
        ]])
        local Fn = debug.loadmodule(Worker)
        local Default = getfenv(Fn)
        local Sandbox = table.freeze(setmetatable({
            script = { Name = "MockedScript" },
            os = setmetatable({ clock = function() return 42.5 end }, { __index = Base.os }),
        }, table.freeze({ __index = Base })))
        local Mocked = setmetatable({
            print = function() end,
            math = setmetatable({ random = function() return 0.75 end }, { __index = Sandbox.math }),
        }, table.freeze({ __index = Sandbox }))
        setfenv(Fn, Mocked)
        local Out = Fn()
        print("sandbox", Out.Total, Out.ScriptName, Out.Clock, Out.Rand, Out.PrintType, Out.TypeOfNum)

        -- Inserting a non-whitelisted key into the writable sandbox clears safeenv immediately.
        Mocked.type = function() return "mutated" end
        local OutMutated = Fn()
        print("mutated", OutMutated.TypeOfNum)

        -- Shadowing a non-whitelisted builtin (type) before setfenv clears safeenv too.
        local Shadow = setmetatable({
            type = function() return "shadowed" end,
        }, table.freeze({ __index = Sandbox }))
        setfenv(Fn, Shadow)
        local OutShadow = Fn()
        print("shadow", OutShadow.Total, OutShadow.TypeOfNum)

        -- Replacing the metatable of a safe sandbox clears safeenv.
        local Rebound = setmetatable({}, table.freeze({ __index = Sandbox }))
        setfenv(Fn, Rebound)
        setmetatable(Rebound, { __index = setmetatable({ type = function() return "rebound" end }, { __index = Sandbox }) })
        print("rebound", Fn().TypeOfNum)

        -- An unfrozen metatable is rejected so later __index swaps are observed.
        local MutableMt = { __index = Sandbox }
        local Swapped = setmetatable({}, MutableMt)
        setfenv(Fn, Swapped)
        MutableMt.__index = setmetatable({ type = function() return "swapped" end }, { __index = Sandbox })
        print("swapped", Fn().TypeOfNum)

        -- Modules that declare globals still run cleanly in the writable sandbox.
        local GlobalWriter = debug.loadmodule(Make("GlobalWriter", "function helper(x) return x + 1 end return helper(4)"))
        local WriterEnv = setmetatable({}, table.freeze({ __index = Sandbox }))
        setfenv(GlobalWriter, WriterEnv)
        print("globalwriter", GlobalWriter(), type(WriterEnv.helper))

        -- Repeated loadmodule on the same source reuses bytecode and returns independent environments.
        local Again = debug.loadmodule(Worker)
        print("reuse", Again ~= Fn, getfenv(Again) ~= Default, Again().ScriptName)
        "##
    );
    let lines = run_with_base(Options { load_module: true, native: true, ..Options::default() }, &source);
    check(
        &lines,
        &[
            "sandbox 210 MockedScript 42.5 0.75 function number",
            "mutated mutated",
            "shadow 210 shadowed",
            "rebound rebound",
            "swapped swapped",
            "globalwriter 5 function",
            "reuse true true Worker",
        ],
    );
}

#[test]
fn native_mode_disables_work_counting_and_reuses_json_cache() {
    let folder = crate::test_temp::Temp::new("native-json");
    std::fs::write(folder.join("Data.json"), r##"{"List": [10, 20, 30]}"##).unwrap();
    let engine = Engine::new(Options { load_module: true, native: true, ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    super::project::mount_at(&engine, &super::project::Mount::parse(&format!("ReplicatedStorage/Mounted={}", folder.to_string_lossy()), false).unwrap()).unwrap();
    let lines = script(
        &lua,
        &engine,
        r##"
        local Module = game:GetService("ReplicatedStorage"):FindFirstChild("Data", true)
        local A = debug.loadmodule(Module)()
        A.List[1] = 999
        local B = debug.loadmodule(Module)()
        print("fresh", A.List[1], B.List[1], #B.List)
        "##,
    );
    check(&lines, &["fresh 999 10 3"]);
}

#[test]
fn native_loadmodule_template_cache_isolates_envs_and_invalidates_on_change() {
    let source = format!(
        "{MODULES}{}",
        r##"
        -- Pure straight-line data module (skips JIT codegen) still clones cleanly and isolates tables/envs.
        local Data = Make("PureData", "return { Value = Marker or 10, Script = script.Name, Items = { 1, 2 } }")
        local First = debug.loadmodule(Data)
        local Second = debug.loadmodule(Data)
        setfenv(First, setmetatable({ Marker = 111 }, { __index = getfenv(First) }))
        setfenv(Second, setmetatable({ Marker = 222 }, { __index = getfenv(Second) }))
        local A = First()
        local B = Second()
        A.Items[1] = 99
        print("data", First ~= Second, A.Value, B.Value, A.Items[1], B.Items[1], A.Script, debug.info(First, "s"))

        -- Editing Source or Name invalidates the cached template immediately.
        Data.Source = "return { Value = 333 }"
        Data.Name = "PureDataV2"
        local Third = debug.loadmodule(Data)
        print("invalidated", Third().Value, debug.info(Third, "s"), debug.info(First, "s"))
        "##
    );
    let lines = run(Options { load_module: true, native: true, ..Options::default() }, &source);
    check(
        &lines,
        &[
            "data true 111 222 99 1 PureData ReplicatedStorage.PureData",
            "invalidated 333 ReplicatedStorage.PureDataV2 ReplicatedStorage.PureData",
        ],
    );
}

/// A load's cleanup disconnects what its code connected and leaves its waiting threads (task.wait, task.delay, task.defer, a
/// signal's Wait) for good, also under the environments Jest Lua lays over a load's; the script's own, a required copy's and another
/// load's go on (lua/loading.rs). The module is nowhere kept afterwards.
#[test]
fn a_loads_cleanup_lets_go_of_what_its_code_left_waiting() {
    for native in [false, true] {
        let source = format!(
            "{MODULES}{}",
            r##"
            local RunService = game:GetService("RunService")
            local Event = Instance.new("BindableEvent")
            local Counts = {}
            _G.Event, _G.Count = Event, function(Name) Counts[Name] = (Counts[Name] or 0) + 1 end
            local Worker = Make("Worker", [[
                return function(Name)
                    local RunService = game:GetService("RunService")
                    local Big = { Name }
                    RunService.Heartbeat:Connect(function() _G.Count(Big[1] .. " heartbeat") end)
                    _G.Event.Event:Once(function() _G.Count(Big[1] .. " once") end)
                    task.spawn(function() while true do task.wait() _G.Count(Big[1] .. " loop") end end)
                    task.spawn(function() _G.Event.Event:Wait() _G.Count(Big[1] .. " wait") end)
                    task.delay(0.1, function() _G.Count(Big[1] .. " delay") end)
                    task.defer(function() _G.Count(Big[1] .. " defer") end)
                    return Big
                end
            ]])
            local function Report(Label)
                local Lines = {}
                for Name in Counts do table.insert(Lines, Name) end
                table.sort(Lines)
                print(Label, table.concat(Lines, ", "))
                table.clear(Counts)
            end
            local Load, _, Cleanup = debug.loadmodule(Worker)
            local Default = getfenv(Load)
            local Sandbox = setmetatable({ script = Default.script }, { __index = Default })
            setfenv(Load, setmetatable({}, { __index = Sandbox }))
            local Kept = setmetatable({ Load()("load") }, { __mode = "v" })
            local Other, _, Unused = debug.loadmodule(Worker)
            Other()("other")
            require(Worker)("required")
            RunService.Heartbeat:Connect(function() _G.Count("script") end)
            Load, Default, Sandbox = nil, nil, nil
            print("cleanup", select("#", Cleanup()))
            task.wait(0.2)
            Event:Fire()
            task.wait(0.05)
            Report("after")
            Cleanup()
            Cleanup = nil
            Unused()
            task.wait()
            table.clear(Counts)
            task.wait(0.1)
            Report("both")
            for _ = 1, 40 do
                local Garbage = {}
                for Index = 1, 20000 do Garbage[Index] = { Index } end
                task.wait()
            end
            print("kept", Kept[1])
            "##
        );
        let lines = run(Options { load_module: true, native, ..Options::default() }, &source);
        let rest = |name: &str| ["defer", "delay", "heartbeat", "loop", "once", "wait"].map(|what| format!("{name} {what}")).join(", ");
        check(
            &lines,
            &[
                "cleanup 0",
                &format!("after {}, {}, script", rest("other"), rest("required")),
                "both required heartbeat, required loop, script",
                "kept nil",
            ],
        );
    }
}

/// Scripts no file holds share one template by text and name: Jest Lua loads a new empty ModuleScript before every module. Each
/// load is still its own function in its own environment, and another text or name is another chunk.
#[test]
fn loads_of_modules_a_script_made_keep_one_template_a_text() {
    let engine = Engine::new(Options { load_module: true, native: true, ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    let lines = script(
        &lua,
        &engine,
        r##"
        for _ = 1, 500 do assert(pcall(debug.loadmodule, Instance.new("ModuleScript"))) end
        local function New(Name, Source)
            local Module = Instance.new("ModuleScript")
            Module.Name = Name
            Module.Source = Source
            return Module, debug.loadmodule(Module)
        end
        local Text = "local Calls = 0 return function() Calls += 1 return Calls, script, debug.info(1, 's') end"
        local First, FirstLoad = New("One", Text)
        local Second, SecondLoad = New("One", Text)
        local Third, ThirdLoad = New("Three", Text)
        local One, Two, Three = FirstLoad(), SecondLoad(), ThirdLoad()
        One()
        print(One() == 2, Two() == 1, select(2, One()) == First, select(2, Two()) == Second, select(2, Three()) == Third)
        print(select(3, One()), select(3, Two()), select(3, Three()), rawequal(getfenv(FirstLoad), getfenv(SecondLoad)))
        First.Source = "return 5"
        print(debug.loadmodule(First)(), debug.loadmodule(Second)()() )
        "##,
    );
    check(&lines, &["true true true true true", "One One Three false", "5 1 One One"]);
    let modules = engine.modules.borrow();
    assert_eq!(modules.loadmodule_texts.len(), 3, "the empty text, the shared one and the changed one");
    assert_eq!(modules.loadmodule_texts.values().map(Vec::len).sum::<usize>(), 4);
    assert!(modules.loadmodule_templates.is_empty());
}

/// Without `--native` each `debug.loadmodule` is the module's chunk loaded in its own environment, as `require` loads
/// one: its `script` resolves at load (a shared template's run-time lookups were charged 7.9 ns a read), and its
/// environment is a script's: its own table, under the locked metatable (modules.rs environment_in).
#[test]
fn loadmodule_without_native_loads_each_chunk_in_its_own_environment() {
    let engine = Engine::new(Options { load_module: true, ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    // as `r-engine run` and `r-engine record` load modules: interpreted, in safe environments whose imports resolve at load
    engine_lua::modules::interpret_modules(&engine);
    engine_lua::start(&lua, &engine).expect("start");
    let source = format!(
        "{MODULES}{}",
        r##"
        -- (os.clock charges a script's work from its first frame)
        task.wait()
        local Counter = Make("Counter", "return function(Count) local N = 0 for _ = 1, Count do if script then N += 1 end end return N end")
        local function Cost(Run)
            local Start = os.clock()
            Run(1000)
            return os.clock() - Start
        end
        local Required = Cost(require(Counter))
        local Loaded = Cost(debug.loadmodule(Counter)())
        local Again = Cost(debug.loadmodule(Counter)())
        print("script reads cost as required", Required > 0, math.abs(Loaded - Required) < 1e-7, math.abs(Again - Required) < 1e-7)

        local Reader = Make("Reader", "return function() return getfenv(1) end")
        local First = debug.loadmodule(Reader)()()
        local Second = debug.loadmodule(Reader)()()
        print("environments", rawequal(First, Second), getmetatable(First), pcall(setmetatable, First, {}))
        "##
    );
    let lines = script(&lua, &engine, &source);
    check(&lines, &["script reads cost as required true true true", "environments false The metatable is locked false cannot change a protected metatable"]);
}

/// What follows a wait in a test script runs and is checked: the helper steps frames until the script ends.
#[test]
#[should_panic(expected = "checked after the wait")]
fn a_test_script_is_checked_after_it_waits() {
    run(Options::default(), "task.wait(2) assert(false, 'checked after the wait')");
}

/// Requiring a file-backed ModuleScript pins the first text read on the instance so overwriting the file mid-run never
/// changes its Source (an allowed read: lua/modules.rs read_source), a later `Clone()` require, or an Actor VM's require: they give
/// the text and run the code the first require loaded, whether its bytecode was compiled then or came from the module store
/// (lua/modules.rs `Text`), and whether the file is overwritten before the first Source read or after it.
#[test]
fn require_pins_first_read_source_for_source_property_clones_and_actors() {
    let folder = crate::test_temp::Temp::new("pin-source");
    let config_file = folder.join("Config.luau");
    let first_text = "return \"first-read\"";
    let second_text = "return \"second-read-modified-on-disk\"";
    std::fs::write(&config_file, first_text).unwrap();

    // (play mode: an edit DataModel starts no script)
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    // (a play run's game script, which a test's Luau is, may not write or read Source: __setSource and __readSource do)
    engine_lua::instance::install_test_source_access(&lua, &engine);
    super::project::mount_at(&engine, &super::project::Mount::parse(&format!("ReplicatedStorage/Mounted={}", folder.to_string_lossy()), false).unwrap()).unwrap();

    let overwrite_path = config_file.clone();
    let overwrite_fn = lua.create_action(c"", move |_, input| {
        let text = crate::luau::Value::argument::<Option<String>>(input, 0)?;
        std::fs::write(&overwrite_path, text.as_deref().unwrap_or(second_text)).map_err(|error| LuaError::message(error.to_string()))?;
            Ok(())
    })
        .unwrap();
    engine.lua.borrow().shared.as_ref().unwrap().raw_put("__overwriteConfig", overwrite_fn).unwrap();

    let lines = script(
        &lua,
        &engine,
        r##"
        local RS = game:GetService("ReplicatedStorage")
        local Config = RS:FindFirstChild("Config", true)
        local Initial = require(Config)
        __overwriteConfig()
        local Cloned = Config:Clone()
        Cloned.Parent = RS
        local FromClone = require(Cloned)
        local SourceProp = __readSource(Config)
        __overwriteConfig("return \"third\"")
        local SourceAgain = __readSource(Config)
        local Late = Config:Clone()
        Late.Parent = RS
        local FromLate = require(Late)
        local Actor = Instance.new("Actor")
        local Worker = Instance.new("LocalScript")
        __setSource(Worker, [[
            local Config = game:GetService("ReplicatedStorage"):FindFirstChild("Config", true)
            print("actor", require(Config))
        ]])
        Worker.Parent = Actor
        -- (a LocalScript runs in the player's PlayerScripts, as a client runs it: scripts.rs)
        Actor.Parent = game:GetService("Players").LocalPlayer:FindFirstChildOfClass("PlayerScripts")
        print("main", Initial, FromClone, FromLate, SourceProp)
        print("again", SourceAgain == SourceProp)
        "##,
    );
    check(
        &lines,
        // (the Actor's worker starts at its turn in the deferred queue, after the main script's line: scripts.rs)
        &[
            "main first-read first-read first-read return \"first-read\"",
            "again true",
            "actor first-read",
        ],
    );
}

/// A chunk that a game function loads on the harness's thread (the harness called it directly, at identity 2) takes the game
/// function's environment, whatever table that is, the scripts' shared builtins table included (the engine's own Luau runs in it
/// too), and never the harness's: the loader finds the code that called by the mark the engine gave its own Luau as it loaded it
/// (lua/builtins.rs calling_environment), not by its environment. The chunk is inert (`return 1`); its environment is read before
/// it runs.
#[test]
fn a_chunk_a_game_function_loads_on_the_harnesss_thread_takes_the_game_functions_environment() {
    let engine = Engine::new(server(true)).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    let script = engine.world().workspace;
    let harness = engine_lua::modules::environment_with(&lua, &engine, script, engine_lua::vms::Vm::Game, true).expect("the harness's environment");
    let builtins = engine.lua.borrow().shared.clone().expect("the builtins table");
    let game = engine_lua::modules::environment_in(&lua, &engine, script, engine_lua::vms::Vm::Game).expect("a game environment");
    for (name, env) in [("a game script's environment", game), ("the builtins table", builtins)] {
        let callback = lua.load_in("=GameCallback", "return loadstring('return 1', 'inert')", &env).unwrap();
        let caller = lua.load_in("=Harness", "local Callback = ... return Callback()", &harness).unwrap();
        let thread = lua.create_thread(&caller).unwrap();
        crate::scripts::set_thread(&lua, &thread, Some(&harness), 0);
        let crate::luau::Resume::Returned(values) = thread.resume(&[callback.into()]).expect("the chunk") else { panic!("no chunk") };
    let chunk: LuaFunction = values[0].read().expect("chunk");
        let got = chunk.environment().expect("its environment");
        assert!(got == env, "{name}: the chunk takes the game function's environment");
        assert!(got != harness, "{name}: never the harness's");
    }
}
