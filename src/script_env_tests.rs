//! A script's environment, the one global `require` and the chunk names scripts of the same source share, through the script API
//! (lua/modules.rs environment_in, compile_in_with and resolve_path; lua/builtins.rs require_function). The lines are what a 0.747
//! playing client printed for the same scripts (tools/parity/probes/script_env.luau and
//! chunk_sharing.luau; its server printed the same).

#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::rc::Rc;

use crate::luau::prelude::*;

use super::{Engine, Options, lua as engine_lua, test_script::run_script};

/// What a test script left: the lines it printed and the errors logged
struct Ran {
    prints: Vec<String>,
    errors: Vec<String>,
}

/// Runs `source` as a script of a fresh engine with `options`, then its clock until it ends.
#[inline(never)]
fn run(options: Options, source: &str) -> Ran {
    let engine = Engine::new(options).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::modules::interpret_modules(&engine);
    engine_lua::start(&lua, &engine).expect("start");
    script(&lua, &engine, source)
}

#[inline(never)]
fn script(lua: &Lua, engine: &Rc<Engine>, source: &str) -> Ran {
    // (a play run's game script, which a test's Luau is, may not write or read Source: __setSource and __readSource do)
    engine_lua::instance::install_test_source_access(lua, engine);
    run_script(lua, engine, source, 1.0);
    let entries = &engine.state.borrow().output.entries;
    let of = |kind: &str| entries.iter().filter(|e| e.kind == kind).map(|e| e.message.to_string()).collect();
    Ran { prints: of("print"), errors: of("error") }
}

#[inline(never)]
fn check(lines: &[String], wanted: &[&str]) {
    assert_eq!(lines.iter().map(String::as_str).collect::<Vec<_>>(), wanted, "{lines:#?}");
}

fn play() -> Options {
    Options { mode: "play".into(), ..Options::default() }
}

const HELPERS: &str = r##"
    local ReplicatedStorage = game:GetService("ReplicatedStorage")
    local Folder = Instance.new("Folder")
    Folder.Name = "ParityEnv"
    Folder.Parent = ReplicatedStorage
    local function Clean(Text)
        return (string.gsub(tostring(Text), "0x%x+", "ADDR"))
    end
    local function Make(Name, Source, Parent, Class)
        local Script = Instance.new(Class or "ModuleScript")
        Script.Name = Name
        __setSource(Script, Source)
        Script.Parent = Parent or Folder
        return Script
    end
    local function Try(Function, ...)
        local Results = table.pack(pcall(Function, ...))
        for Index = 2, Results.n do
            Results[Index] = Clean(Results[Index])
        end
        return (if Results[1] then "ok " else "error ") .. table.concat(Results, " ", 2, Results.n)
    end
"##;

/// A module whose source does not compile logs the compiler's message once, under its own name, with no stack and no
/// ScriptContext.Error, and fails this require and every later one, after its Source is fixed too.
#[test]
fn a_module_that_does_not_compile_logs_its_message_and_fails_every_require() {
    let source = format!(
        "{HELPERS}{}",
        r##"
        local Errors = {}
        game:GetService("ScriptContext").Error:Connect(function(Message)
            table.insert(Errors, Message)
        end)
        local Bad = Make("BadSyntax", "local x = 1\nlocal = 2 -- env-bad")
        print("syntax " .. Try(require, Bad))
        print("syntax again " .. Try(require, Bad))
        __setSource(Bad, "return 'fixed' -- env-fixed")
        print("syntax fixed " .. Try(require, Bad))
        print("syntax twin " .. Try(require, Make("BadTwin", "local x = 1\nlocal = 2 -- env-bad")))
        task.wait()
        print("script errors " .. #Errors)
        "##
    );
    let ran = run(play(), &source);
    check(
        &ran.prints,
        &[
            "syntax error Requested module experienced an error while loading",
            "syntax again error Requested module experienced an error while loading",
            "syntax fixed error Requested module experienced an error while loading",
            "syntax twin error Requested module experienced an error while loading",
            "script errors 0",
        ],
    );
    check(
        &ran.errors,
        &[
            "ReplicatedStorage.ParityEnv.BadSyntax:2: Expected identifier when parsing variable name, got '='",
            "ReplicatedStorage.ParityEnv.BadTwin:2: Expected identifier when parsing variable name, got '='",
        ],
    );
}

/// A text read from a file, the same text in a second file and the same text a module holds in memory are one text to the
/// VM, whichever way each one's hash was taken (with the file's read, from the module store's key of it; kept with the
/// process's read of the file; from the text itself): each later module carries the first chunk's name, and a file of the
/// same length that differs in one byte its own. The same in a second engine, which finds the files' texts kept.
#[test]
fn a_files_text_and_the_same_text_in_memory_are_one_text() {
    let folder = crate::test_temp::Temp::new("chunk-text");
    let text = "shared.ParityKeep[script] = debug.info(1, 'f') return debug.info(1, 's') -- file-share a";
    std::fs::write(folder.join("First.luau"), text).unwrap();
    std::fs::write(folder.join("Second.luau"), text).unwrap();
    std::fs::write(folder.join("Other.luau"), text.replace("file-share a", "file-share b")).unwrap();
    let source = format!(
        "{HELPERS}{}",
        r##"
        shared.ParityKeep = {}
        local Mounted = ReplicatedStorage.Mounted
        local Text = "shared.ParityKeep[script] = debug.info(1, 'f') return debug.info(1, 's') -- file-share a"
        print("first " .. require(Mounted.First) .. " | second " .. require(Mounted.Second) .. " | memory " .. require(Make("InMemory", Text)) .. " | other " .. require(Mounted.Other))
        "##
    );
    for kept in [false, true] {
        if kept {
            engine_lua::modules::reuse_compiled_modules();
        }
        let engine = Engine::new(play()).expect("engine");
        let lua = Lua::new().expect("VM");
        engine_lua::modules::interpret_modules(&engine);
        engine_lua::start(&lua, &engine).expect("start");
        super::project::mount_at(&engine, &super::project::Mount::parse(&format!("ReplicatedStorage/Mounted={}", folder.to_string_lossy()), false).unwrap()).unwrap();
        let ran = script(&lua, &engine, &source);
        check(
            &ran.prints,
            &["first ReplicatedStorage.Mounted.First | second ReplicatedStorage.Mounted.First | memory ReplicatedStorage.Mounted.First | other ReplicatedStorage.Mounted.Other"],
        );
        check(&ran.errors, &[]);
    }
}

/// A project's `.config.luau` file mounts as the ModuleScript named `.config`: its aliases resolve and it is not required.
#[test]
fn a_mounted_config_file_defines_require_aliases() {
    let folder = crate::test_temp::Temp::new("alias-config");
    std::fs::create_dir_all(folder.join("lib")).unwrap();
    std::fs::write(folder.join(".config.luau"), "return { luau = { aliases = { Lib = './lib' } } }").unwrap();
    std::fs::write(folder.join("lib").join("Value.luau"), "return 'from lib'").unwrap();
    std::fs::write(folder.join("User.luau"), "return require('@lib/Value')").unwrap();
    let source = format!(
        "{HELPERS}{}",
        r##"
        local Mounted = ReplicatedStorage.Mounted
        print("user " .. require(Mounted.User))
        print("config " .. Try(require, Mounted:FindFirstChild(".config")))
        "##
    );
    let engine = Engine::new(play()).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::modules::interpret_modules(&engine);
    engine_lua::start(&lua, &engine).expect("start");
    super::project::mount_at(&engine, &super::project::Mount::parse(&format!("ReplicatedStorage/Mounted={}", folder.to_string_lossy()), false).unwrap()).unwrap();
    let ran = script(&lua, &engine, &source);
    check(
        &ran.prints,
        &[
            "user from lib",
            "config error cannot require 'ReplicatedStorage.Mounted..config': .config modules are configuration scripts and cannot be required directly",
        ],
    );
    check(&ran.errors, &[]);
}

/// debug.loadmodule's chunks are named by their module at each load: they take no earlier chunk's name and give none.
#[test]
fn loadmodule_chunks_neither_take_nor_give_a_shared_name() {
    let source = format!(
        "{HELPERS}{}",
        r##"
        local Source = "return debug.info(1, 's') -- share-load-a"
        local Loaded = debug.loadmodule(Make("LoadedFirst", Source))
        print("loaded first " .. Loaded() .. " | require " .. require(Make("RequiredAfter", Source)) .. " | load again " .. debug.loadmodule(Make("LoadedAgain", Source))())
        local Other = "return debug.info(1, 's') -- share-load-b"
        print("required first " .. require(Make("RequiredFirst", Other)) .. " | load " .. debug.loadmodule(Make("LoadedAfter", Other))() .. " | require again " .. require(Make("RequiredAgain", Other)))
        "##
    );
    check(
        &run(Options { load_module: true, ..Options::default() }, &source).prints,
        &[
            "loaded first ReplicatedStorage.ParityEnv.LoadedFirst | require ReplicatedStorage.ParityEnv.RequiredAfter | load again ReplicatedStorage.ParityEnv.LoadedAgain",
            "required first ReplicatedStorage.ParityEnv.RequiredFirst | load ReplicatedStorage.ParityEnv.LoadedAfter | require again ReplicatedStorage.ParityEnv.RequiredFirst",
        ],
    );
}

/// An Actor's scripts have a `_G` and a `shared` of their own (the main VM's values are not theirs), an environment of the same
/// shape and their VM's one require.
#[test]
fn an_actors_scripts_have_their_own_globals() {
    let source = format!(
        "{HELPERS}{}",
        r##"
        shared.ParityMark = "main-shared"
        _G.ParityMark = "main-G"
        local Actor = Instance.new("Actor")
        local Inside = Make("ActorScript", table.concat({
            "script:SetAttribute('Shared', tostring(shared.ParityMark)) script:SetAttribute('G', tostring(_G.ParityMark))",
            "local E = getfenv(1) local K = {} for k in next, E do K[#K + 1] = tostring(k) end",
            "script:SetAttribute('Keys', table.concat(K, ',')) script:SetAttribute('Meta', type(getmetatable(E)) .. ' ' .. tostring(getmetatable(E)))",
            "script:SetAttribute('ReqOne', tostring(rawequal(require(script.M).req, require)))",
        }, "\n"), Actor, "LocalScript")
        Make("M", "return { req = require } -- env-actor-m", Inside)
        Actor.Parent = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        task.wait()
        local function Seen(Name)
            return tostring(Inside:GetAttribute(Name))
        end
        print("actor shared " .. Seen("Shared") .. " _G " .. Seen("G") .. " keys " .. Seen("Keys") .. " metatable " .. Seen("Meta") .. " require one " .. Seen("ReqOne"))
        print("actor after shared " .. tostring(shared.ParityMark) .. " _G " .. tostring(_G.ParityMark))
        "##
    );
    check(
        &run(play(), &source).prints,
        &[
            "actor shared nil _G nil keys _G,script,shared metatable string The metatable is locked require one true",
            "actor after shared main-shared _G main-G",
        ],
    );
}
