//! StarterGui:SetCore (core_settings.rs) in short: tools/parity/probes/set_core.luau and set_core_args.luau have it whole.

#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::rc::Rc;

use mlua::prelude::*;

use crate::{
    Engine, Options,
    lua::{self as engine_lua, globals::CallOutcome},
    scheduler,
};

/// Runs `source` as a client's script: its output lines and what it used that is not emulated
#[inline(never)]
fn run(source: &str) -> (Vec<String>, Vec<String>) {
    let engine: Rc<Engine> = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Test")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
    env.set("Context", crate::record::run::players_context(&lua, &engine)).expect("Context");
    let function = lua.load(source).set_name("=Test").set_environment(env).into_function().expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("test script failed: {message}");
    }
    scheduler::run_until(&lua, &engine, 0.5).unwrap();
    if let Err(message) = call.finish(&lua, &engine) {
        panic!("test script failed: {message}");
    }
    let state = engine.state.borrow();
    let lines = state.output.entries.iter().filter(|e| e.kind != "missing").map(|e| format!("{}: {}", e.kind, e.message)).collect();
    (lines, state.output.unemulated().into_iter().map(|used| used.member).collect())
}

#[test]
fn set_core_takes_the_core_scripts_names_and_draws_nothing() {
    let (lines, missing) = run(
        r#"
        local StarterGui = game:GetService("StarterGui")
        local Errors = 0
        game:GetService("ScriptContext").Error:Connect(function() Errors += 1 end)
        local Cyclic = {}
        Cyclic.Self = Cyclic
        local Event = Instance.new("BindableEvent")
        StarterGui:SetCore("SendNotification", { Title = "a", Text = "b", Callback = Instance.new("BindableFunction") })
        StarterGui:SetCore("SendNotification", 5)
        StarterGui:SetCore("ChatMakeSystemMessage", { Text = "a" })
        StarterGui:SetCore("AddAvatarContextMenuOption", { "a", Event })
        StarterGui:SetCore("AvatarContextMenuTheme", { Font = Enum.Font.Arial })
        StarterGui:SetCore("VRLaserPointerMode", 1)
        StarterGui:SetCore("TopbarEnabled", 5)
        StarterGui:SetCore("ResetButtonCallback", 5)
        StarterGui:SetCore("PromptBlockPlayer", game:GetService("Players").LocalPlayer)
        StarterGui:SetCore("PromptBlockPlayer", "x")
        StarterGui:SetCore("AddAvatarContextMenuOption", { "a" })
        StarterGui:SetCore("RemoveAvatarContextMenuOption", Enum.Material.Plastic)
        StarterGui:SetCore("AvatarContextMenuTheme", { Nope = 1 })
        StarterGui:SetCore("AvatarContextMenuTheme", { TextScale = "1" })
        StarterGui:SetCore("CoreGuiChatConnections", {})
        print(pcall(StarterGui.SetCore, StarterGui, "Nope", Cyclic))
        print(pcall(StarterGui.SetCore, StarterGui, nil, Cyclic))
        print(pcall(StarterGui.SetCore, StarterGui, "Nope", 1))
        task.wait()
        print(Errors)
        "#,
    );
    let refused = |text: &str| format!("error: SetCore: Unexpected error while invoking callback: {text}");
    assert_eq!(
        lines,
        [
            refused("SetCore TopbarEnabled argument must be a boolean"),
            "warn: ResetButtonCallback must be set to a BindableEvent or a boolean".into(),
            refused("PromptBlockPlayer: A user can not block themselves!"),
            refused("Invalid argument to PromptBlockPlayer"),
            refused("AddAvatarContextMenuOption second table entry must be a BindableEvent"),
            refused("RemoveAvatarContextMenuOption given EnumItem is not valid"),
            refused("AvatarContextMenuTheme got invalid key: Nope"),
            refused("AvatarContextMenuTheme wrong type for key TextScale: string. Expected type number"),
            refused("Table 'ChatWindow' must be provided!"),
            "print: false tables cannot be cyclic".into(),
            "print: false tables cannot be cyclic".into(),
            "print: false SetCore: Nope has not been registered by the CoreScripts".into(),
            "print: 0".into(),
        ]
    );
    assert!(missing.is_empty(), "{missing:?}");
}

/// ChatActive reads a copy of its value once the deferred queue reaches it
#[test]
fn chat_active_reads_its_value_from_the_next_place_in_the_queue() {
    let (lines, _) = run(
        r#"
        local StarterGui = game:GetService("StarterGui")
        local function Show(Label)
            local Value = StarterGui:GetCore("ChatActive")
            print(Label, if type(Value) == "table" then "table " .. tostring(Value[1]) else tostring(Value))
        end
        local Given = { 1 }
        task.defer(Show, "deferred before")
        StarterGui:SetCore("ChatActive", Given)
        Show("at once")
        task.defer(Show, "deferred after")
        task.wait()
        Given[1] = 2
        StarterGui:GetCore("ChatActive")[1] = 3
        Show("later")
        StarterGui:SetCore("ChatActive", false)
        StarterGui:SetCore("ChatActive", nil)
        task.wait()
        Show("nil")
        "#,
    );
    assert_eq!(lines, ["print: at once true", "print: deferred before true", "print: deferred after table 1", "print: later table 1", "print: nil nil"]);
}

/// The chat window's settings as a 0.751 play test's client reads them: before a SetCore, right after it and once it took
#[test]
fn the_chat_windows_settings_read_as_a_client_reads_them() {
    let (lines, missing) = run(
        r#"
        local StarterGui = game:GetService("StarterGui")
        local function Show(Label)
            print(Label, StarterGui:GetCore("ChatBarDisabled"), StarterGui:GetCore("ChatWindowPosition"), #StarterGui:GetCore("GetBlockedUserIds"))
        end
        Show("start")
        print("size", StarterGui:GetCore("ChatWindowSize"))
        StarterGui:SetCore("ChatBarDisabled", true)
        StarterGui:SetCore("ChatWindowPosition", UDim2.new(0, 10, 0, 20))
        Show("at once")
        task.wait()
        Show("later")
        StarterGui:SetCore("ChatBarDisabled", "x")
        task.wait()
        Show("another type")
        "#,
    );
    assert_eq!(
        lines,
        [
            "print: start false {0, 0}, {0, 0} 0",
            "print: size {0.400000006, 0}, {0.340000004, 0}",
            "print: at once false {0, 0}, {0, 0} 0",
            "print: later true {0, 10}, {0, 20} 0",
            "print: another type true {0, 10}, {0, 20} 0",
        ]
    );
    assert!(missing.is_empty(), "{missing:?}");
}

/// topbar_inset (Studio 0.751, parity/topbar_inset/2026-12-18-210718-b68e90). Each watch starts 41 frames
/// after the last. All settles during PlayerList, before Health. Chat settles three frames into the second watch.
#[test]
fn topbar_last_pixel_after_enabling_all_or_chat() {
    let mut options = Options { mode: "play".into(), ..Options::default() };
    options.profile.device.topbar_inset = Some(58.0);
    let engine = Engine::new(options).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    let step = || scheduler::step(&lua, &engine, Some(1.0 / 240.0)).expect("step");
    let x = || engine.state.borrow().topbar.start;
    step();
    for all in [true, false] {
        super::note_chat(&engine, false, all);
        for _ in 0..41 {
            step();
        }
        assert_eq!(x(), 120.0);
        super::note_chat(&engine, true, all);
        let mut settled = None;
        for frame in 1..=122 {
            step();
            if frame == 41 {
                assert_eq!(x(), 163.0);
                if !all {
                    // All off, Chat on in one frame must not restart the move.
                    super::note_chat(&engine, false, true);
                    super::note_chat(&engine, true, false);
                }
            }
            if x() == 164.0 {
                settled.get_or_insert(frame);
            } else {
                assert!(settled.is_none());
            }
        }
        if all {
            assert!(matches!(settled, Some(71..=81)), "{settled:?}");
        } else {
            assert_eq!(settled, Some(85));
        }
    }
}

/// A prompt for another player is Roblox's dialog, which r-engine has none of: it reports itself
#[test]
fn a_prompt_of_another_player_reports_itself() {
    let (lines, missing) = run(r#"
        local Other = Context.Join({ identity = { userId = 5 } })
        game:GetService("StarterGui"):SetCore("PromptBlockPlayer", Other)
    "#);
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(missing, ["StarterGui.SetCore PromptBlockPlayer of another player"]);
}
