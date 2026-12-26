#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;

#[test]
fn writing_an_unchanged_character_preserves_the_join_load() {
    let options = crate::Options { mode: "play".into(), run_context: crate::RunContext::Server, local_player: false, ..Default::default() };
    let engine = Engine::new(options).unwrap();
    let emulator = crate::Emulator::start(engine.clone(), &crate::mount::ProjectSpec::default()).unwrap();
    join(&emulator.lua, &engine, engine.profile(), true).unwrap();
    join(&emulator.lua, &engine, Rc::default(), false).unwrap();
    let call = emulator.run("Join", r#"
            local Players = game:GetService("Players")
            local Auto, Custom = table.unpack(Players:GetPlayers())
            Auto.CanLoadCharacterAppearance = false
            Custom.CanLoadCharacterAppearance = false
            local Added = 0
            Auto.CharacterAdded:Connect(function() Added += 1 end)
            Auto.Character = Auto.Character
            local Model = Instance.new("Model", workspace)
            Custom.Character = Model
            task.wait(0.3)
            assert(Added == 1 and Auto.Character ~= nil, "expected one automatic spawn")
            assert(Players:GetPlayerFromCharacter(Auto.Character) == Auto)
            assert(Custom.Character ~= nil and Custom.Character ~= Model, "the automatic spawn takes the place of a script's character")
            assert(Model.Parent == nil, "the script's character is taken out")
        "#).unwrap();
    call.finish(&emulator.lua, &engine).unwrap();
}
