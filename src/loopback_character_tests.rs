//! Whose a character is in a loopback pair with physics (world/ownership.rs, services/players.rs): a death the client finds, a dead
//! player's body, and the SpawnerService a client's spawn makes.

#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use crate::loopback_tests::{lines, run_pair};

#[track_caller]
fn assert_lines(name: &str, harness: &str, wanted: &[&str]) {
    let summary = run_pair(name, harness, None, &["--physics", "on", "--seconds", "6"]);
    let lines = lines(&summary);
    assert_eq!(summary["status"], "ok", "{lines:#?}");
    for wanted in wanted {
        assert!(lines.iter().any(|line| line == wanted), "{wanted}: {lines:#?}");
    }
}

/// An NPC the client moves loses its neck there: it dies on the client, the server hears it, sets its Health to 0 and keeps its other
/// joints; and a player's own dead character goes back to the server, its loose parts too (Studio 0.747:
/// tools/parity/probes/loopback/neck_lost_replication.luau and dead_head_replication.luau).
#[test]
fn a_death_on_the_client_reaches_the_server_which_takes_a_players_corpse_back() {
    assert_lines(
        "character-deaths",
        r##"
local Players = game:GetService("Players")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(256, 1, 256), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacter()
        local Npc = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R6)
        Npc.Name = "Npc"
        Npc:PivotTo(CFrame.new(12, 4, 0))
        Npc.Parent = workspace
        task.wait(1)
        Npc.PrimaryPart:SetNetworkOwner(Player)
        task.wait(.5)
        workspace:SetAttribute("Ready", true)
        task.wait(1)
        local Humanoid = Npc:FindFirstChildOfClass("Humanoid")
        print("npc", Humanoid:GetState().Name, Humanoid.Health)
        local Root = Player.Character.HumanoidRootPart
        local Head = Player.Character.Head
        print("alive, its own", Root:GetNetworkOwner() == Player)
        Player.Character:FindFirstChildOfClass("Humanoid").Health = 0
        task.wait(1)
        print("dead, the server's", Root:GetNetworkOwner() == nil, Head:GetNetworkOwner() == nil)
    end,
    Client = function()
        workspace:GetAttributeChangedSignal("Ready"):Wait()
        workspace.Npc.Torso.Neck:Destroy()
    end,
}
"##,
        &["server print: npc Dead 0", "server print: alive, its own true", "server print: dead, the server's true true"],
    );
}

/// A client makes a SpawnerService of its own when its character spawns on a SpawnLocation, and none for a load without one (Studio
/// 0.747: tools/parity/probes/loopback/character_placement.luau).
#[test]
fn a_client_makes_its_spawner_service_when_its_character_spawns_on_a_location() {
    for (location, wanted) in [(false, "client print: spawner nil"), (true, "client print: spawner SpawnerService")] {
        let harness = r##"
local Players = game:GetService("Players")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        if LOCATION then
            local Spawn = Instance.new("SpawnLocation")
            Spawn.Anchored, Spawn.Size, Spawn.Position, Spawn.Parent = true, Vector3.new(12, 1, 12), Vector3.new(0, 0, 0), workspace
            task.wait(.5)
        end
        Player:LoadCharacter()
    end,
    Client = function()
        local Player = Players.LocalPlayer
        if not Player.Character then Player.CharacterAdded:Wait() end
        task.wait(.5)
        print("spawner", tostring(game:FindService("SpawnerService")))
    end,
}
"##
        .replace("LOCATION", if location { "true" } else { "false" });
        assert_lines("character-spawner", &harness, &[wanted]);
    }
}
