#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use crate::{Engine, Options, RunContext, lua, world::tests::run};

#[test]
fn skateboard_falls_along_its_own_down_axis() {
    let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Server,
        ..Options::default() }).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    lua::start(&vm, &engine).unwrap();
    super::super::set_test_clock(&engine, Some(0), None);
    run(&vm, &engine, r#"
            local function make(class, name, x, cf)
                local p = Instance.new(class)
                p.Name, p.Size, p.CFrame, p.Parent = name, Vector3.new(2, 1, 4), CFrame.new(x, 300, 0) * cf, workspace
            end
            make("Part", "Plain", 0, CFrame.identity)
            make("SkateboardPlatform", "Upright", 30, CFrame.identity)
            make("SkateboardPlatform", "UpsideDown", 60, CFrame.Angles(0, 0, math.pi))
            make("SkateboardPlatform", "OnSide", 90, CFrame.Angles(0, 0, math.pi / 2))
        "#);
    for _ in 0..3 { crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap(); }
    run(&vm, &engine, r#"
            local g = workspace.Plain.AssemblyLinearVelocity.Y
            assert(g < 0)
            local function near(v, want) assert((v - want).Magnitude < 1e-3 * math.abs(g), tostring(v) .. " vs " .. tostring(want)) end
            near(workspace.Upright.AssemblyLinearVelocity, Vector3.new(0, 1.5 * g, 0))
            near(workspace.UpsideDown.AssemblyLinearVelocity, Vector3.new(0, -0.5 * g, 0))
            near(workspace.OnSide.AssemblyLinearVelocity, Vector3.new(-g, 0.5 * g, 0))
            assert(workspace.OnSide.AssemblyAngularVelocity.Magnitude == 0)
        "#);
}

#[test]
fn steer_turns_a_board_through_its_controller() {
    // measure-movers/skateboard-steer-air (Studio 0.749 and 0.747, every take): no torque on the frame Steer
    // is written, then -0.78125 rad/s (25000 * -0.0175 over the 2x1x4 board's inertia 9.33, one 60 Hz step), then
    // the controller overshoots to +33.09.
    let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: RunContext::Server,
        ..Options::default() }).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    lua::start(&vm, &engine).unwrap();
    super::super::set_test_clock(&engine, Some(0), None);
    run(&vm, &engine, r#"
            workspace.Gravity = 0
            local p = Instance.new("SkateboardPlatform")
            p.Name, p.Size, p.CFrame, p.Parent = "Board", Vector3.new(2, 1, 4), CFrame.new(0, 300, 0), workspace
            _G.spins = {}
        "#);
    for _ in 0..2 { crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap(); }
    run(&vm, &engine, "workspace.Board.Steer = 1");
    for _ in 0..3 {
        crate::scheduler::step(&vm, &engine, Some(1.0 / 60.0)).unwrap();
        run(&vm, &engine, "table.insert(_G.spins, workspace.Board.AssemblyAngularVelocity)");
    }
    run(&vm, &engine, r#"
            local s = _G.spins
            assert(s[1].Magnitude == 0, tostring(s[1]))
            assert((s[2] - Vector3.new(0, -0.78125, 0)).Magnitude < 1e-4, tostring(s[2]))
            assert((s[3] - Vector3.new(0, 33.0922, 0)).Magnitude < 1e-3, tostring(s[3]))
        "#);
}
