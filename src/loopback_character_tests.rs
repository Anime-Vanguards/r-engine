//! Whose a character is in a loopback pair with physics (world/ownership.rs, services/players.rs): a death the client finds, a dead
//! player's body, and the SpawnerService a client's spawn makes.

#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use crate::loopback_tests::{has, lines, run_pair};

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

/// A character the server welds to an anchored part in its Camera goes on hearing its player's Move while it stays the player's (Studio
/// 0.751: tools/parity/probes/loopback/anchored_keeps_owner.luau). Another part of its model that the player keeps, anchored on its
/// own, changes nothing for it, whoever has the character.
#[test]
fn a_held_character_hears_its_player_whatever_becomes_of_its_other_parts() {
    assert_lines(
        "held-character-hears",
        r##"
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(256, 1, 256), Vector3.new(0, -.5, 0), workspace
        for _, Whose in { "player", "server" } do
            for _, Beside in { "nothing", "a part" } do
                Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
                task.wait(.4)
                local Character = Player.Character
                local Root, Humanoid = Character.HumanoidRootPart, Character:FindFirstChildOfClass("Humanoid")
                local Extra = Instance.new("Part")
                Extra.Size, Extra.CFrame, Extra.Parent = Vector3.new(1, 1, 1), Root.CFrame + Vector3.new(0, 2, 8), if Beside == "a part" then Character else nil
                if Extra.Parent then Extra:SetNetworkOwner(Player) end
                task.wait(.1)
                Extra.Anchored = true
                if Whose == "server" then Root:SetNetworkOwner(nil) end
                local Box, Anchor, Weld = Instance.new("Camera"), Instance.new("Part"), Instance.new("Weld")
                Anchor.Anchored, Anchor.CanCollide, Anchor.CFrame = true, false, Root.CFrame
                Weld.Part0, Weld.Part1, Weld.Parent, Anchor.Parent, Box.Parent = Anchor, Root, Box, Box, workspace
                task.wait(.3)
                workspace:SetAttribute("Walk", true)
                task.wait(.2)
                local Hears = Humanoid.MoveDirection.X > .9
                workspace:SetAttribute("Walk", false)
                task.wait(.1)
                print(`the {Whose}'s, beside {Beside} {Hears}`)
                Box:Destroy()
            end
        end
    end,
    Client = function()
        RunService.PreAnimation:Connect(function()
            if Players.LocalPlayer.Character then
                Players.LocalPlayer:Move(if workspace:GetAttribute("Walk") then Vector3.xAxis else Vector3.zero, false)
            end
        end)
    end,
}
"##,
        &[
            "server print: the player's, beside nothing true",
            "server print: the player's, beside a part true",
            "server print: the server's, beside nothing true",
            "server print: the server's, beside a part true",
        ],
    );
}

/// A held character hears its own player's `Move` whoever has the body, that player, another one or the server, and it's the owner's client
/// that walks the copy it doesn't see held, no client's where the server has it (Studio 0.751: tools/parity/probes/loopback/anchored_keeps_owner_players.luau).
#[test]
fn a_held_character_hears_its_own_player_whoever_has_the_body() {
    let summary = run_pair(
        "held-character-two-players",
        r##"
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Ask = Instance.new("RemoteFunction")
        Ask.Name, Ask.Parent = "Ask", workspace
        while #Players:GetPlayers() < 2 do task.wait() end
        local First, Second = Players:GetPlayerByUserId(41), Players:GetPlayerByUserId(93)
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(512, 1, 512), Vector3.new(0, -.5, 0), workspace
        First:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        local Character = First.Character
        local Root, Humanoid = Character.HumanoidRootPart, Character:FindFirstChildOfClass("Humanoid")
        for _, Way in { "Anchored", "Folder", "Camera" } do
            for _, Whose in { "first", "second", "server" } do
                local Owner = if Whose == "first" then First elseif Whose == "second" then Second else nil
                Root:SetNetworkOwner(Owner)
                task.wait(.15)
                local Box, Anchor, Weld = Instance.new(if Way == "Camera" then "Camera" else "Folder"), Instance.new("Part"), Instance.new("Weld")
                if Way == "Anchored" then
                    Root.Anchored = true
                else
                    Anchor.Anchored, Anchor.CanCollide, Anchor.CFrame = true, false, Root.CFrame
                    Weld.Part0, Weld.Part1, Weld.Parent, Anchor.Parent, Box.Parent = Anchor, Root, Box, Box, workspace
                end
                task.wait(.15)
                local From, FromFirst, FromSecond = Root.Position.X, Ask:InvokeClient(First), Ask:InvokeClient(Second)
                workspace:SetAttribute("Walk", true)
                task.wait(.25)
                local Heard, Moved = Humanoid.MoveDirection.X > .9, math.abs(Root.Position.X - From) > .5
                local Walked = if Ask:InvokeClient(First) - FromFirst > 1 then "first" elseif Ask:InvokeClient(Second) - FromSecond > 1 then "second" else "none"
                workspace:SetAttribute("Walk", false)
                Root.Anchored = false
                Box:Destroy()
                print(`{Way}, {Whose}: heard {Heard}, moved {Moved}, walked on {Walked}, then {if Root:GetNetworkOwner() == Owner then "the same" else "another"}`)
            end
        end
    end,
    Client = function()
        local Player = Players.LocalPlayer
        workspace:WaitForChild("Ask").OnClientInvoke = function()
            return Players:GetPlayerByUserId(41).Character.HumanoidRootPart.Position.X
        end
        if Player.UserId == 41 then
            RunService.PreAnimation:Connect(function()
                if Player.Character then
                    Player:Move(if workspace:GetAttribute("Walk") then Vector3.xAxis else Vector3.zero, false)
                end
            end)
        end
    end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "8", "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#],
    );
    let lines = lines(&summary);
    for way in ["Anchored", "Folder", "Camera"] {
        for owner in ["first", "second", "server"] {
            let walked = if way == "Camera" && owner != "server" { owner } else { "none" };
            let wanted = format!("server print: {way}, {owner}: heard true, moved false, walked on {walked}, then the same");
            assert!(has(&lines, &wanted), "{wanted}: {lines:?}");
        }
    }
}

/// The player's character, let go by the part it hung on and anchored itself in one frame: its client takes a CFrame of that frame only
/// if it was written between the two. Otherwise the copies stand apart, until the character is loose and the server's comes back to the
/// client's. Where the client never saw it held, and for an NPC, the CFrame arrives (Studio 0.751:
/// tools/parity/probes/loopback/let_go_anchored.luau).
#[test]
fn a_held_character_anchored_as_it_is_let_go_takes_a_cframe_written_between_only() {
    assert_lines(
        "let-go-anchored",
        r##"
local Players = game:GetService("Players")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Ask = Instance.new("RemoteFunction")
        Ask.Name, Ask.Parent = "Ask", workspace
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(512, 1, 512), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        local Character = Player.Character
        Character.Archivable = true
        local Npc = Character:Clone()
        Npc.Name = "Npc"
        Npc:PivotTo(Character:GetPivot() + Vector3.new(12, 0, 0))
        Npc.Parent = workspace
        task.wait(.3)
        for _, Case in {
            { "Folder", "let go, CFrame, anchored" },
            { "Folder", "let go, anchored, CFrame" },
            { "Folder", "anchored, CFrame, let go" },
            { "Folder", "anchored, CFrame" },
            { "Camera", "let go, anchored, CFrame" },
            { "Npc", "let go, anchored, CFrame" },
        } do
            local Root = if Case[1] == "Npc" then Npc.HumanoidRootPart else Character.HumanoidRootPart
            local Box, Anchor, Weld = Instance.new(if Case[1] == "Camera" then "Camera" else "Folder"), Instance.new("Part"), Instance.new("Weld")
            Anchor.Anchored, Anchor.CanCollide, Anchor.CFrame = true, false, Root.CFrame
            Weld.Part0, Weld.Part1, Weld.Parent, Anchor.Parent, Box.Parent = Anchor, Root, Box, Box, workspace
            task.wait(.2)
            local From = Root.Position.Z
            local function Moved()
                return `{math.round(Root.Position.Z - From)} {math.round(Ask:InvokeClient(Player, Root) - From)}`
            end
            for _, Act in Case[2]:split(", ") do
                if Act == "anchored" then Root.Anchored = true elseif Act == "CFrame" then Root.CFrame += Vector3.new(0, 0, 10) else Weld:Destroy() end
            end
            task.wait(.1)
            local After = Moved()
            task.wait(.15)
            local Later = Moved()
            Root.Anchored = false
            -- (its weld takes it back to the other part for the moment)
            if Weld.Parent then Weld:Destroy() end
            task.wait(.25)
            print(`{Case[1]}, {Case[2]}: {After}, later {Later}, loose {Moved()}`)
            Box:Destroy()
        end
    end,
    Client = function()
        workspace:WaitForChild("Ask").OnClientInvoke = function(Root)
            return Root.Position.Z
        end
    end,
}
"##,
        &[
            "server print: Folder, let go, CFrame, anchored: 10 10, later 10 10, loose 10 10",
            "server print: Folder, let go, anchored, CFrame: 10 0, later 10 0, loose 0 0",
            "server print: Folder, anchored, CFrame, let go: 10 0, later 10 0, loose 0 0",
            "server print: Folder, anchored, CFrame: 10 0, later 10 0, loose 0 0",
            "server print: Camera, let go, anchored, CFrame: 10 10, later 10 10, loose 10 10",
            "server print: Npc, let go, anchored, CFrame: 10 10, later 10 10, loose 10 10",
        ],
    );
}

/// A body let go by another part and given a CFrame in one frame goes there alone, on both sides: the player's character where the server
/// takes it in that frame, before the CFrame or after it, and any other body, given to the player then too. What it hung on, which stays
/// in the Workspace, anchored or loose, stays where it is (Studio 0.751: tools/parity/probes/loopback/let_go_teleport.luau).
#[test]
fn a_body_that_another_part_lets_go_of_moves_alone() {
    let summary = run_pair(
        "let-go-moves-alone",
        r##"
local Players = game:GetService("Players")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Ask = Instance.new("RemoteFunction")
        Ask.Name, Ask.Parent = "Ask", workspace
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(512, 1, 512), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        local Character = Player.Character
        Character.Archivable = true
        local Npc = Character:Clone()
        Npc.Name = "Npc"
        Npc:PivotTo(Character:GetPivot() + Vector3.new(12, 0, 0))
        Npc.Parent = workspace
        task.wait(.3)
        for _, Whose in { "character", "Npc" } do
            local Root = if Whose == "Npc" then Npc.HumanoidRootPart else Character.HumanoidRootPart
            for _, Other in { "anchored", "loose" } do
                for _, Order in if Whose == "Npc" then { "given, CFrame", "CFrame, given" } else { "taken, CFrame", "CFrame, taken" } do
                    local Box, Part, Weld = Instance.new("Folder"), Instance.new("Part"), Instance.new("Weld")
                    Part.Anchored, Part.CanCollide, Part.RootPriority, Part.CFrame = Other == "anchored", false, 100, Root.CFrame
                    Weld.Part0, Weld.Part1, Weld.Parent, Part.Parent, Box.Parent = Part, Root, Box, Box, workspace
                    task.wait(.2)
                    local From, PartFrom = Root.Position.Z, Part.Position.Z
                    Weld:Destroy()
                    for _, Act in Order:split(", ") do
                        if Act == "CFrame" then
                            Root.CFrame += Vector3.new(0, 0, 10)
                        else
                            Root:SetNetworkOwner(if Act == "given" then Player else nil)
                        end
                    end
                    task.wait(.2)
                    local Copy, PartCopy = Ask:InvokeClient(Player, Root, Part)
                    print(`{Whose}, let go by a part {Other}, {Order}: {math.round(Root.Position.Z - From)} {math.round(Copy - From)}, the part {math.round(Part.Position.Z - PartFrom)} {math.round(PartCopy - PartFrom)}`)
                    Box:Destroy()
                    Root:SetNetworkOwnershipAuto()
                    task.wait(.1)
                end
            end
        end
    end,
    Client = function()
        workspace:WaitForChild("Ask").OnClientInvoke = function(Root, Part)
            return Root.Position.Z, Part.Position.Z
        end
    end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "6"],
    );
    let lines = lines(&summary);
    for (whose, orders) in [("character", ["taken, CFrame", "CFrame, taken"]), ("Npc", ["given, CFrame", "CFrame, given"])] {
        for other in ["anchored", "loose"] {
            for order in orders {
                let wanted = format!("server print: {whose}, let go by a part {other}, {order}: 10 10, the part 0 0");
                assert!(has(&lines, &wanted), "{wanted}: {lines:#?}");
            }
        }
    }
}

/// The frame a character is let go in counts as one for its CFrame and the server's SetNetworkOwner(nil), whichever callbacks they are in and in
/// either order: taken, it goes there on both sides, also where the server had it before it was held, and it stays on both where the server
/// leaves it to its player. What it hung on stays (Studio 0.751: tools/parity/probes/loopback/let_go_callbacks.luau). Taken a frame after the
/// write, the two copies are still in one place.
#[test]
fn a_character_let_go_in_one_callback_and_moved_in_another_is_in_one_place() {
    let summary = run_pair(
        "let-go-callbacks",
        r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Ask = Instance.new("RemoteFunction")
        Ask.Name, Ask.Parent = "Ask", workspace
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(512, 1, 512), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.6)
        local Root = Player.Character.HumanoidRootPart
        for _, Whose in { "player's", "server's" } do
            for _, Plan in {
                "PreSimulation let go, taken; PostSimulation CFrame",
                "PreSimulation let go, CFrame; PostSimulation taken",
                "PreSimulation let go; PostSimulation taken, CFrame",
                "PreSimulation let go; PostSimulation CFrame, taken",
                "PreSimulation let go; PostSimulation CFrame",
                "PostSimulation let go, taken; Heartbeat CFrame",
                "Heartbeat let go, CFrame; PreAnimation taken",
                "Heartbeat let go, CFrame; Heartbeat taken",
            } do
                if Whose == "server's" then
                    Root:SetNetworkOwner(nil)
                    task.wait(.1)
                end
                local Box, Part, Weld = Instance.new("Folder"), Instance.new("Part"), Instance.new("Weld")
                Part.Anchored, Part.CanCollide, Part.CFrame = true, false, Root.CFrame
                Weld.Part0, Weld.Part1, Weld.Parent, Part.Parent, Box.Parent = Part, Root, Box, Box, workspace
                task.wait(.2)
                local From, PartFrom = Root.Position.Z, Part.Position.Z
                for _, Step in Plan:split("; ") do
                    local Callback, Acts = Step:match("^(%a+) (.+)$")
                    RunService[Callback]:Wait()
                    for _, Act in Acts:split(", ") do
                        if Act == "let go" then
                            Weld:Destroy()
                        elseif Act == "CFrame" then
                            Root.CFrame += Vector3.new(0, 0, 10)
                        else
                            Root:SetNetworkOwner(nil)
                        end
                    end
                end
                task.wait(.2)
                local Copy, PartCopy = Ask:InvokeClient(Player, Root, Part)
                local Moved, CopyMoved = math.round(Root.Position.Z - From), math.round(Copy - From)
                print(`{Whose}, {Plan}: {if Plan:find("; %a+ taken$") and Plan:find("^Heartbeat") then Moved == CopyMoved else `{Moved} {CopyMoved}`}, the part {math.round(Part.Position.Z - PartFrom)} {math.round(PartCopy - PartFrom)}`)
                Box:Destroy()
                Root:SetNetworkOwnershipAuto()
                task.wait(.1)
            end
        end
    end,
    Client = function()
        workspace:WaitForChild("Ask").OnClientInvoke = function(Root, Part)
            return Root.Position.Z, Part.Position.Z
        end
    end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "14"],
    );
    let lines = lines(&summary);
    for whose in ["player's", "server's"] {
        for (plan, wanted) in [
            ("PreSimulation let go, taken; PostSimulation CFrame", "10 10"),
            ("PreSimulation let go, CFrame; PostSimulation taken", "10 10"),
            ("PreSimulation let go; PostSimulation taken, CFrame", "10 10"),
            ("PreSimulation let go; PostSimulation CFrame, taken", "10 10"),
            ("PreSimulation let go; PostSimulation CFrame", "0 0"),
            ("PostSimulation let go, taken; Heartbeat CFrame", "10 10"),
            ("Heartbeat let go, CFrame; PreAnimation taken", "true"),
            ("Heartbeat let go, CFrame; Heartbeat taken", "true"),
        ] {
            let wanted = format!("server print: {whose}, {plan}: {wanted}, the part 0 0");
            assert!(has(&lines, &wanted), "{wanted}: {lines:#?}");
        }
    }
}

/// A far part that was held and is let go stays its player's in every callback of that frame, whatever a script does to the owner of another part
/// meanwhile, and is the server's in the next frame (Studio 0.751: tools/parity/probes/loopback/released_owner.luau). A call about the part
/// itself counts at once.
#[test]
fn a_released_part_stays_its_players_through_calls_about_another_part() {
    let summary = run_pair(
        "released-owner",
        r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(1024, 1, 1024), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        for _, Way in { "Anchored", "Weld" } do
            for _, Call in { "none", "nil", "player", "auto", "itself nil" } do
                local Part, Other, Post, Weld = Instance.new("Part"), Instance.new("Part"), Instance.new("Part"), Instance.new("Weld")
                Part.Position, Part.Parent, Other.Position, Other.Parent = Vector3.new(400, .5, 0), workspace, Vector3.new(8, .5, 0), workspace
                Part:SetNetworkOwner(Player)
                Other:SetNetworkOwner(nil)
                task.wait(.2)
                if Way == "Weld" then
                    Post.Anchored, Post.CanCollide, Post.CFrame, Post.Parent = true, false, Part.CFrame, workspace
                    Weld.Part0, Weld.Part1, Weld.Parent = Post, Part, Post
                else
                    Part.Anchored = true
                end
                task.wait(.2)
                local Seen = {}
                for Index, Callback in { "PreSimulation", "PostSimulation", "Heartbeat", "PreSimulation" } do
                    RunService[Callback]:Wait()
                    if Index == 1 then
                        Weld:Destroy()
                        Part.Anchored = false
                    end
                    if Index < 3 then
                        if Call == "auto" then
                            Other:SetNetworkOwnershipAuto()
                        elseif Call == "itself nil" then
                            Part:SetNetworkOwner(nil)
                        elseif Call ~= "none" then
                            Other:SetNetworkOwner(if Call == "player" then Player else nil)
                        end
                    end
                    table.insert(Seen, if Part:GetNetworkOwner() == Player then "player" else "server")
                end
                print(`{Way}, {Call}: {table.concat(Seen, " ")}`)
                Part:Destroy()
                Other:Destroy()
                Post:Destroy()
            end
        end
    end,
    Client = function() end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "7"],
    );
    let lines = lines(&summary);
    for way in ["Anchored", "Weld"] {
        for (call, seen) in [
            ("none", "player player player server"),
            ("nil", "player player player server"),
            ("player", "player player player server"),
            ("auto", "player player player server"),
            ("itself nil", "server server server server"),
        ] {
            let wanted = format!("server print: {way}, {call}: {seen}");
            assert!(has(&lines, &wanted), "{wanted}: {lines:#?}");
        }
    }
}

/// How long a part held for less than a frame stays its player's goes by when it is let go, not by whether a script changed the owner of
/// another part in between: until the end of that frame, or, let go in Heartbeat, of the next one. So does one a script gave to the player and
/// one they have by themselves, whose character goes away as it is held (Studio 0.751:
/// tools/parity/probes/loopback/held_between_owner.luau).
#[test]
fn a_part_held_for_less_than_a_frame_stays_its_players_whatever_a_script_calls() {
    let summary = run_pair(
        "held-between-owner",
        r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local FRAME = { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" }
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(1024, 1, 1024), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        local Root = Player.Character.HumanoidRootPart
        local Home = Root.CFrame
        for _, Whose in { "given", "automatic" } do
            for _, Way in { "Anchored", "Weld" } do
                for _, Pair in { { 2, 3 }, { 3, 3 }, { 3, 4 }, { 4, 4 } } do
                    for _, Call in { "none", "held", "let go" } do
                        local Part, Other, Post, Weld = Instance.new("Part"), Instance.new("Part"), Instance.new("Part"), Instance.new("Weld")
                        Part.Position, Part.Parent = Vector3.new(if Whose == "given" then -400 else 12, .5, 0), workspace
                        Other.Position, Other.Parent = Vector3.new(-8, .5, 0), workspace
                        if Whose == "given" then
                            Part:SetNetworkOwner(Player)
                        end
                        Post.Anchored, Post.CanCollide, Post.CFrame, Post.Parent = true, false, Part.CFrame, workspace
                        Weld.Part0, Weld.Part1 = Post, Part
                        task.wait(.2)
                        -- (one near the player is theirs once their character is known to be back)
                        for _ = 1, 120 do
                            if Part:GetNetworkOwner() == Player then break end
                            task.wait()
                        end
                        local Seen = { if Part:GetNetworkOwner() == Player then "player" else "server" }
                        for Step = Pair[1], 10 do
                            RunService[FRAME[(Step - 1) % 4 + 1]]:Wait()
                            if Step == Pair[1] then
                                if Way == "Weld" then Weld.Parent = Post else Part.Anchored = true end
                                if Whose == "automatic" then Root.CFrame = Home + Vector3.new(400, 0, 0) end
                                if Call == "held" then Other:SetNetworkOwner(nil) end
                            end
                            if Step == Pair[2] then
                                if Way == "Weld" then Weld:Destroy() else Part.Anchored = false end
                                if Call == "let go" then Other:SetNetworkOwner(nil) end
                            end
                            if Step == 4 or Step == 6 or Step == 8 or Step == 10 then
                                table.insert(Seen, if Part:GetNetworkOwner() == Player then "player" else "server")
                            end
                        end
                        print(`{Whose}, {Way} from {FRAME[Pair[1]]} to {FRAME[Pair[2]]}, {Call}: {table.concat(Seen, " ")}`)
                        Root.CFrame = Home
                        Part:Destroy()
                        Other:Destroy()
                        Post:Destroy()
                    end
                end
            end
        end
    end,
    Client = function() end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "16"],
    );
    let lines = lines(&summary);
    for whose in ["given", "automatic"] {
        for way in ["Anchored", "Weld"] {
            for (from, to, seen) in [
                ("PreSimulation", "PostSimulation", "player player server server server"),
                ("PostSimulation", "PostSimulation", "player player server server server"),
                ("PostSimulation", "Heartbeat", "player player player player server"),
                ("Heartbeat", "Heartbeat", "player player player player server"),
            ] {
                for call in ["none", "held", "let go"] {
                    let wanted = format!("server print: {whose}, {way} from {from} to {to}, {call}: {seen}");
                    assert!(has(&lines, &wanted), "{wanted}: {lines:#?}");
                }
            }
        }
    }
}

/// Which body's CFrame a client leaves out as the server lets go of it, or takes and keeps where it had it as the server anchors it then, goes
/// by the character the server gave the player, not by what the client's scripts write to `LocalPlayer.Character`: an NPC there stays an
/// NPC, and the character is one with nil there. A character that comes later is the player's too, whatever a script wrote before it (Studio
/// 0.751: tools/parity/probes/loopback/let_go_local_character.luau; the later character by the same rule).
#[test]
fn a_clients_own_write_of_its_character_changes_nothing_about_what_is_let_go() {
    assert_lines(
        "let-go-local-character",
        r##"
local Players = game:GetService("Players")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Ask = Instance.new("RemoteFunction")
        Ask.Name, Ask.Parent = "Ask", workspace
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(512, 1, 512), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        Player.Character.Archivable = true
        local Npc = Player.Character:Clone()
        Npc.Name = "Npc"
        Npc:PivotTo(Player.Character:GetPivot() + Vector3.new(12, 0, 0))
        Npc.Parent = workspace
        task.wait(.3)
        for _, Round in { "first", "second" } do
            for _, Body in { "character", "NPC" } do
                for _, Written in { "Npc", "nil" } do
                    local Root = (if Body == "NPC" then Npc else Player.Character).HumanoidRootPart
                    local Anchor, Weld = Instance.new("Part"), Instance.new("Weld")
                    Anchor.Anchored, Anchor.CanCollide, Anchor.CFrame = true, false, Root.CFrame
                    Weld.Part0, Weld.Part1, Weld.Parent, Anchor.Parent = Anchor, Root, Anchor, workspace
                    if Round == "first" then Ask:InvokeClient(Player, Root, Written) end
                    task.wait(.2)
                    local Saw = Ask:InvokeClient(Player, Root, "say")
                    local From = Root.Position.Z
                    local function Moved()
                        return `{math.round(Root.Position.Z - From) + 0} {math.round(Ask:InvokeClient(Player, Root) - From) + 0}`
                    end
                    Weld:Destroy()
                    Root.Anchored = true
                    Root.CFrame += Vector3.new(0, 0, 10)
                    task.wait(.1)
                    local Held = Moved()
                    Root.Anchored = false
                    task.wait(.25)
                    print(`{Round}, {Body}, {Saw}: {Held}, loose {Moved()}`)
                    Anchor:Destroy()
                end
            end
            if Round == "first" then
                -- (nil is still written there as the next character comes)
                Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
                task.wait(.4)
            end
        end
    end,
    Client = function()
        local Player = Players.LocalPlayer
        workspace:WaitForChild("Ask").OnClientInvoke = function(Root, Written)
            if Written == "say" then
                return if Player.Character then Player.Character.Name == "Npc" and "Npc" or "own" else "nil"
            elseif Written then
                Player.Character = if Written == "Npc" then workspace:WaitForChild("Npc") else nil
            end
            return Root.Position.Z
        end
    end,
}
"##,
        &[
            "server print: first, character, Npc: 10 0, loose 0 0",
            "server print: first, character, nil: 10 0, loose 0 0",
            "server print: first, NPC, Npc: 10 10, loose 10 10",
            "server print: first, NPC, nil: 10 10, loose 10 10",
            "server print: second, character, own: 10 0, loose 0 0",
            "server print: second, NPC, own: 10 10, loose 10 10",
        ],
    );
}

/// A player the server gave no character has none here: an NPC its client's script writes to `LocalPlayer.Character` stays one, before the
/// first character and after the server took it away, and takes a CFrame of the frame it is let go and anchored in, like any NPC
/// (tools/parity/probes/loopback/let_go_local_character.luau has that for a player with a character).
#[test]
fn a_clients_own_write_of_its_character_counts_for_none_where_the_server_gave_none() {
    assert_lines(
        "let-go-no-character",
        r##"
local Players = game:GetService("Players")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Ask = Instance.new("RemoteFunction")
        Ask.Name, Ask.Parent = "Ask", workspace
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(512, 1, 512), Vector3.new(0, -.5, 0), workspace
        local function Try(When)
            for _, Written in { false, true } do
                local Npc = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
                Npc:PivotTo(CFrame.new(12, 3, 0))
                Npc.Parent = workspace
                local Root = Npc.HumanoidRootPart
                Root:SetNetworkOwner(Player)
                task.wait(.3)
                local Anchor, Weld = Instance.new("Part"), Instance.new("Weld")
                Anchor.Anchored, Anchor.CanCollide, Anchor.CFrame = true, false, Root.CFrame
                Weld.Part0, Weld.Part1, Weld.Parent, Anchor.Parent = Anchor, Root, Anchor, workspace
                if Written then Ask:InvokeClient(Player, Root, true) end
                task.wait(.2)
                local From = Root.Position.Z
                Weld:Destroy()
                Root.Anchored = true
                Root.CFrame += Vector3.new(0, 0, 10)
                task.wait(.1)
                local Here, There, Is = Root.Position.Z, Ask:InvokeClient(Player, Root)
                print(`{When}, {if Written then "written" else "not written"}: {Player.Character}, client {Is}, {math.round(Here - From)} {math.round(There - From)}`)
                Npc:Destroy()
                Anchor:Destroy()
            end
        end
        Try("before the first")
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        Player.Character = nil
        task.wait(.1)
        Try("taken away")
    end,
    Client = function()
        local Player = Players.LocalPlayer
        workspace:WaitForChild("Ask").OnClientInvoke = function(Root, Write)
            if Write then Player.Character = Root.Parent end
            return Root.Position.Z, if Player.Character == Root.Parent then "the NPC" else tostring(Player.Character)
        end
    end,
}
"##,
        &[
            "server print: before the first, not written: nil, client nil, 10 10",
            "server print: before the first, written: nil, client the NPC, 10 10",
            "server print: taken away, not written: nil, client nil, 10 10",
            "server print: taken away, written: nil, client the NPC, 10 10",
        ],
    );
}

/// Whose a far part is that a script gives to the player, holds and lets go of within one frame doesn't depend on a call about another part,
/// before the hold, meanwhile, after or not at all: the player's to the frame's end, and through the next one if it was let go in Heartbeat;
/// then the server's (the rule of tools/parity/probes/loopback/held_between_owner.luau and given_held_owner.luau). One that is given, left
/// to automatic ownership, before the hold or after it, is the player's as long, and when one is held twice, the second time counts.
#[test]
fn a_part_given_held_and_let_go_in_one_frame_is_whose_it_is_without_any_other_call() {
    let summary = run_pair(
        "given-let-go-owner",
        r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(1024, 1, 1024), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        local function Owner(Part)
            return if Part:GetNetworkOwner() == Player then "player" else "server"
        end
        local FRAME = { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" }
        local Bad = 0
        for _, When in { { 1, 1, 1 }, { 2, 2, 2 }, { 3, 3, 3 }, { 4, 4, 4 }, { 1, 2, 3 }, { 1, 3, 4 }, { 2, 4, 4 }, { 1, 1, 2, 4 } } do
            for _, Way in { "Anchored", "Weld" } do
                for _, Call in { "none", "before", "while held", "after", "none, automatic", "none, automatic after" } do
                    local Part, Post, Weld, Other = Instance.new("Part"), Instance.new("Part"), Instance.new("Weld"), Instance.new("Part")
                    Part.Position, Part.Parent, Other.Position, Other.Parent = Vector3.new(400, .5, 0), workspace, Vector3.new(-400, .5, 0), workspace
                    Post.Anchored, Post.CanCollide, Post.CFrame, Post.Parent = true, false, Part.CFrame, workspace
                    Weld.Part0, Weld.Part1 = Post, Part
                    -- (the server has stepped it for long)
                    for _ = 1, 12 do RunService.Heartbeat:Wait() end
                    local Seen = {}
                    for Step = 1, 12 do
                        RunService[FRAME[(Step - 1) % 4 + 1]]:Wait()
                        if Step == When[1] then
                            Part:SetNetworkOwner(Player)
                            if Call == "none, automatic" then Part:SetNetworkOwnershipAuto() end
                        end
                        if Step == When[2] then
                            if Call == "before" then Other:SetNetworkOwner(nil) end
                            if Way == "Anchored" then Part.Anchored = true else Weld.Parent = Post end
                            if Call == "while held" then Other:SetNetworkOwner(nil) end
                        end
                        if Step == When[3] then
                            if Way == "Anchored" then Part.Anchored = false else Weld.Parent = nil end
                            if Call == "after" then Other:SetNetworkOwner(nil) end
                            if Call == "none, automatic after" then Part:SetNetworkOwnershipAuto() end
                        end
                        -- (held once more, after the simulation found it loose)
                        if Step == When[4] then
                            if Way == "Anchored" then Part.Anchored = true else Weld.Parent = Post end
                            if Way == "Anchored" then Part.Anchored = false else Weld.Parent = nil end
                        end
                        if Step >= When[3] then table.insert(Seen, Owner(Part)) end
                    end
                    local Last = if (When[4] or When[3]) == 4 then 8 else 4
                    local Wanted = string.rep("player ", Last + 1 - When[3]) .. string.rep("server ", 12 - Last)
                    local Got = table.concat(Seen, " ") .. " "
                    if Got ~= Wanted then
                        Bad += 1
                        print(`{Way}, {table.concat(When, " ")}, {Call}: {Got}`)
                    end
                    Part:Destroy()
                    Post:Destroy()
                    Other:Destroy()
                end
            end
        end
        print(`{Bad} wrong`)
    end,
    Client = function() end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "40"],
    );
    let lines = lines(&summary);
    assert!(lines.iter().any(|line| line == "server print: 0 wrong"), "{lines:#?}");
}

/// A part near the player that was held and let go, and is given to them and left to automatic ownership a frame later, stays theirs: it is
/// no new part, which would be the server's for some frames.
#[test]
fn a_part_let_go_near_its_player_and_left_to_automatic_ownership_a_frame_later_stays_theirs() {
    assert_lines(
        "let-go-given-automatic",
        r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(512, 1, 512), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        Player.Character.HumanoidRootPart.CFrame = CFrame.new(0, 3, 0)
        task.wait(.5)
        for _, Way in { "Anchored", "Weld" } do
            for _, Free in { "PostSimulation", "Heartbeat" } do
                for _, Again in { "PreAnimation", "PreSimulation" } do
                    local Part, Post, Weld = Instance.new("Part"), Instance.new("Part"), Instance.new("Weld")
                    Part.Position, Part.Parent = Vector3.new(8, .5, 0), workspace
                    Post.Anchored, Post.CanCollide, Post.CFrame, Post.Parent = true, false, Part.CFrame, workspace
                    Weld.Part0, Weld.Part1 = Post, Part
                    task.wait(.25)
                    assert(Part:GetNetworkOwner() == Player, "the part beside the player is not theirs")
                    local Theirs, Not = 0, 0
                    RunService.PreSimulation:Wait()
                    if Way == "Anchored" then Part.Anchored = true else Weld.Parent = Post end
                    RunService[Free]:Wait()
                    if Way == "Anchored" then Part.Anchored = false else Weld.Parent = nil end
                    RunService[Again]:Wait()
                    Part:SetNetworkOwner(Player)
                    Part:SetNetworkOwnershipAuto()
                    for _ = 1, 15 do
                        for _, Event in { "PostSimulation", "Heartbeat", "PreAnimation" } do
                            RunService[Event]:Wait()
                            if Part:GetNetworkOwner() == Player then Theirs += 1 else Not += 1 end
                        end
                    end
                    print(`{Way}, {Free}, {Again}: theirs {Theirs}, not {Not}`)
                    Part:Destroy()
                    Post:Destroy()
                end
            end
        end
    end,
    Client = function() end,
}
"##,
        &[
            "server print: Anchored, PostSimulation, PreAnimation: theirs 45, not 0",
            "server print: Anchored, PostSimulation, PreSimulation: theirs 45, not 0",
            "server print: Anchored, Heartbeat, PreAnimation: theirs 45, not 0",
            "server print: Anchored, Heartbeat, PreSimulation: theirs 45, not 0",
            "server print: Weld, PostSimulation, PreAnimation: theirs 45, not 0",
            "server print: Weld, PostSimulation, PreSimulation: theirs 45, not 0",
            "server print: Weld, Heartbeat, PreAnimation: theirs 45, not 0",
            "server print: Weld, Heartbeat, PreSimulation: theirs 45, not 0",
        ],
    );
}

/// A body of the player's that the server moves twice in a frame and holds in that frame's Heartbeat is where the second move put it, on both
/// sides, held and once it is loose, with or without a call about another part in between.
#[test]
fn a_body_moved_twice_and_held_in_one_frame_is_where_it_was_moved_last() {
    assert_lines(
        "moved-twice-held",
        r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Ask = Instance.new("RemoteFunction")
        Ask.Name, Ask.Parent = "Ask", workspace
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor, Part, Other = Instance.new("Part"), Instance.new("Part"), Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(512, 1, 512), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        Part.Position, Part.Parent, Other.Position, Other.Parent = Vector3.new(14, .5, 0), workspace, Vector3.new(-14, .5, 0), workspace
        Part:SetNetworkOwner(Player)
        task.wait(.3)
        for _, Body in { "character", "part" } do
            for _, Call in { "no call", "a call" } do
                local Root = if Body == "part" then Part else Player.Character.HumanoidRootPart
                if Body == "part" then Part:SetNetworkOwner(Player) end
                task.wait(.3)
                local From = Root.Position.Z
                local function Moved()
                    return `{math.round(Root.Position.Z - From)} {math.round(Ask:InvokeClient(Player, Root) - From)}`
                end
                RunService.PreAnimation:Wait()
                Root.CFrame += Vector3.new(0, 0, 10)
                RunService.PostSimulation:Wait()
                Root.CFrame += Vector3.new(0, 0, 10)
                RunService.Heartbeat:Wait()
                Root.Anchored = true
                if Call == "a call" then Other:SetNetworkOwner(nil) end
                task.wait(.2)
                local Held = Moved()
                Root.Anchored = false
                task.wait(.3)
                print(`{Body}, {Call}: held {Held}, loose {Moved()}`)
            end
        end
    end,
    Client = function()
        workspace:WaitForChild("Ask").OnClientInvoke = function(Root)
            return Root.Position.Z
        end
    end,
}
"##,
        &[
            "server print: character, no call: held 20 20, loose 20 20",
            "server print: character, a call: held 20 20, loose 20 20",
            "server print: part, no call: held 20 20, loose 20 20",
            "server print: part, a call: held 20 20, loose 20 20",
        ],
    );
}

/// A far part that is given to the player and held in one callback is theirs through the whole next frame it is let go in, and the server's in
/// the one after, whatever a script does to the owner of another part (Studio 0.751: tools/parity/probes/loopback/given_held_owner.luau).
#[test]
fn a_part_given_and_held_at_once_stays_its_players_through_the_frame_it_is_let_go_in() {
    let summary = run_pair(
        "given-held-owner",
        r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(1024, 1, 1024), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        local function Owner(Part)
            return if Part:GetNetworkOwner() == Player then "player" else "server"
        end
        for _, Way in { "Anchored", "Weld" } do
            for _, Given in { "PreSimulation", "Heartbeat" } do
                for _, Call in { "none", "nil" } do
                    local Part, Other, Post, Weld = Instance.new("Part"), Instance.new("Part"), Instance.new("Part"), Instance.new("Weld")
                    Part.Position, Part.Parent, Other.Position, Other.Parent = Vector3.new(400, .5, 0), workspace, Vector3.new(8, .5, 0), workspace
                    Post.Anchored, Post.CanCollide, Post.CFrame, Post.Parent = true, false, Part.CFrame, workspace
                    task.wait(.2)
                    local Before = Owner(Part)
                    RunService[Given]:Wait()
                    Part:SetNetworkOwner(Player)
                    if Way == "Weld" then
                        Weld.Part0, Weld.Part1, Weld.Parent = Post, Part, Post
                    else
                        Part.Anchored = true
                    end
                    if Given ~= "Heartbeat" then
                        RunService.Heartbeat:Wait()
                    end
                    local Seen = {}
                    for Index, Callback in { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat", "PreAnimation", "Heartbeat" } do
                        RunService[Callback]:Wait()
                        if Index == 1 then
                            Weld:Destroy()
                            Part.Anchored = false
                            if Call == "nil" then
                                Other:SetNetworkOwner(nil)
                            end
                        end
                        table.insert(Seen, Owner(Part))
                    end
                    print(`{Way}, given in {Given}, {Call}: {Before}; {table.concat(Seen, " ")}`)
                    Part:Destroy()
                    Other:Destroy()
                    Post:Destroy()
                end
            end
        end
    end,
    Client = function() end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "5"],
    );
    let lines = lines(&summary);
    for way in ["Anchored", "Weld"] {
        for given in ["PreSimulation", "Heartbeat"] {
            for call in ["none", "nil"] {
                let wanted = format!("server print: {way}, given in {given}, {call}: server; player player player player server server");
                assert!(has(&lines, &wanted), "{wanted}: {lines:#?}");
            }
        }
    }
}

/// Without rigid physics a part keeps the owner a script set through being anchored, by itself or by a weld: no automatic ownership is there to
/// decide about it again.
#[test]
fn a_set_owner_stays_with_physics_off() {
    let summary = run_pair(
        "set-owner-physics-off",
        r##"
return {
    Server = function()
        local Players = game:GetService("Players")
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        for _, Way in { "Anchored", "Weld" } do
            for _, Whose in { "player", "server" } do
                for _, Wait in { false, true } do
                    local Part, Post, Weld = Instance.new("Part"), Instance.new("Part"), Instance.new("Weld")
                    Part.Position, Part.Parent = Vector3.new(0, 20, 0), workspace
                    Post.Anchored, Post.CFrame, Post.Parent = true, Part.CFrame, workspace
                    Part:SetNetworkOwner(if Whose == "player" then Player else nil)
                    if Way == "Weld" then
                        Weld.Part0, Weld.Part1, Weld.Parent = Post, Part, Post
                    else
                        Part.Anchored = true
                    end
                    if Wait then
                        task.wait(.1)
                    end
                    Weld:Destroy()
                    Part.Anchored = false
                    local Owner = Part:GetNetworkOwner()
                    print(`{Way}, {Whose}, {Wait}: {if Owner == Player then "player" elseif Owner == nil then "server" else "other"} {Part:GetNetworkOwnershipAuto()}`)
                end
            end
        end
    end,
    Client = function() end,
}
"##,
        None,
        &["--physics", "off", "--seconds", "2"],
    );
    let lines = lines(&summary);
    for way in ["Anchored", "Weld"] {
        for whose in ["player", "server"] {
            for wait in [false, true] {
                let wanted = format!("server print: {way}, {whose}, {wait}: {whose} false");
                assert!(has(&lines, &wanted), "{wanted}: {lines:#?}");
            }
        }
    }
}

/// What the server writes to a body after it gave it to its player again, in the same frame, is what both sides end up with, whether it takes the
/// body from the player in between or not: the place that went with the grant doesn't come back over it, and shows on no Heartbeat.
#[test]
fn a_write_after_a_grant_wins_over_the_place_that_went_with_it() {
    let harness = r##"
local Players, Heartbeat = game:GetService("Players"), game:GetService("RunService").Heartbeat
local CASES = {
	{ "given again, taken, CFrame", { "CFrame", "given", "taken", "CFrame" } },
	{ "given again, taken, the other part's CFrame", { "CFrame", "given", "taken", "other CFrame" } },
	{ "given again, taken, velocity", { "CFrame", "given", "taken", "velocity" } },
	{ "given again, taken", { "CFrame", "given", "taken" } },
	{ "given again, CFrame", { "CFrame", "given", "CFrame" } },
}
return {
	Server = function()
		workspace.Gravity = 0
		local Ask = Instance.new("RemoteFunction")
		Ask.Name, Ask.Parent = "Ask", workspace
		local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
		task.wait(0.2)
		for Index, Case in CASES do
			local Box, Part, Other, Weld = Instance.new("Folder"), Instance.new("Part"), Instance.new("Part"), Instance.new("Weld")
			Part.CFrame, Part.CanCollide, Part.RootPriority = CFrame.new(0, 50 * Index, 0), false, 1
			Other.CanCollide, Weld.Part0, Weld.Part1, Weld.C0 = false, Part, Other, CFrame.new(5, 0, 0)
			Weld.Parent, Part.Parent, Other.Parent, Box.Parent = Box, Box, Box, workspace
			Part:SetNetworkOwner(Player)
			task.wait(0.3)
			Ask:InvokeClient(Player, Part)
			Heartbeat:Wait()
			local Z = 0
			for _, Act in Case[2] do
				if Act == "given" or Act == "taken" then
					Part:SetNetworkOwner(if Act == "given" then Player else nil)
				elseif Act == "velocity" then
					Part.AssemblyLinearVelocity = Vector3.new(4, 0, 0)
				else
					Z += 10
					local Moved = if Act == "CFrame" then Part else Other
					Moved.CFrame += Vector3.new(0, 0, Z - Part.Position.Z)
				end
			end
			task.wait(0.3)
			local Seen, Velocity = Ask:InvokeClient(Player, Part)
			print(`{Case[1]}: {math.round(Part.Position.Z)}, {math.round(Part.AssemblyLinearVelocity.X)}, the client's {Seen}, {Velocity}`)
			Box:Destroy()
		end
	end,
	Client = function()
		local Seen = {}
		local Watched
		Heartbeat:Connect(function()
			if Watched and Watched.Parent then
				local Z = math.round(Watched.Position.Z)
				if Seen[#Seen] ~= Z then
					table.insert(Seen, Z)
				end
			end
		end)
		workspace:WaitForChild("Ask").OnClientInvoke = function(Part)
			if Part ~= Watched then
				Watched = Part
				table.clear(Seen)
			end
			return table.concat(Seen, " then "), math.round(Part.AssemblyLinearVelocity.X)
		end
	end,
}
"##;
    let roster = r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#;
    for extra in [&[][..], &["--client-profile", roster]] {
        let summary = run_pair("write-after-grant", harness, None, &[&["--physics", "on", "--seconds", "6"], extra].concat());
        let lines = lines(&summary);
        for wanted in [
            "given again, taken, CFrame: 20, 0, the client's 0 then 20, 0",
            "given again, taken, the other part's CFrame: 20, 0, the client's 0 then 20, 0",
            "given again, taken, velocity: 10, 4, the client's 0 then 10, 4",
            "given again, taken: 10, 0, the client's 0 then 10, 0",
            "given again, CFrame: 20, 0, the client's 0 then 20, 0",
        ] {
            assert!(has(&lines, &format!("server print: {wanted}")), "{extra:?}: {wanted}: {lines:#?}");
        }
    }
}

/// So do the velocities, each write as its own property has it, in the order they came: `Velocity` and `RotVelocity` keep the root's other one,
/// `AssemblyLinearVelocity` and `AssemblyAngularVelocity` the centre's, and the two differ on a body that spins about a centre beside its root.
/// Both sides have the same at the first Heartbeat that shows them, also where the player has the body back after the writes.
#[test]
fn a_velocity_written_after_a_grant_keeps_what_its_property_keeps() {
    let harness = r##"
local Players, Heartbeat = game:GetService("Players"), game:GetService("RunService").Heartbeat
local SPIN, SIDE = Vector3.new(0, 0, 2), Vector3.new(4, 0, 0)
local CASES = {
	{ "RotVelocity", { "RotVelocity" } },
	{ "AssemblyAngularVelocity", { "AssemblyAngularVelocity" } },
	{ "RotVelocity, Velocity", { "RotVelocity", "Velocity" } },
	{ "Velocity, RotVelocity", { "Velocity", "RotVelocity" } },
	{ "AssemblyAngularVelocity, Velocity", { "AssemblyAngularVelocity", "Velocity" } },
	{ "Velocity, AssemblyAngularVelocity", { "Velocity", "AssemblyAngularVelocity" } },
	{ "RotVelocity, AssemblyLinearVelocity", { "RotVelocity", "AssemblyLinearVelocity" } },
}
local function Motion(Part)
	local function Text(Value)
		return `{math.round(Value.X)} {math.round(Value.Y)}`
	end
	return `root {Text(Part.Velocity)}, centre {Text(Part.AssemblyLinearVelocity)}, spin {math.round(Part.AssemblyAngularVelocity.Z)}`
end
return {
	Server = function()
		workspace.Gravity = 0
		local Ask = Instance.new("RemoteFunction")
		Ask.Name, Ask.Parent = "Ask", workspace
		local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
		task.wait(0.2)
		for _, Last in { "taken", "given back" } do
			for Index, Case in CASES do
				local Box, Part, Other, Weld = Instance.new("Folder"), Instance.new("Part"), Instance.new("Part"), Instance.new("Weld")
				Part.CFrame, Part.CanCollide, Part.RootPriority = CFrame.new(0, 50 * Index, 0), false, 1
				Other.CanCollide, Weld.Part0, Weld.Part1, Weld.C0 = false, Part, Other, CFrame.new(5, 0, 0)
				Weld.Parent, Part.Parent, Other.Parent, Box.Parent = Box, Box, Box, workspace
				Part:SetNetworkOwner(Player)
				task.wait(0.3)
				Ask:InvokeClient(Player, Part)
				Heartbeat:Wait()
				Part.CFrame += Vector3.new(0, 0, 10)
				Part:SetNetworkOwner(Player)
				Part:SetNetworkOwner(nil)
				for _, Name in Case[2] do
					(Part :: any)[Name] = if Name == "RotVelocity" or Name == "AssemblyAngularVelocity" then SPIN else SIDE
				end
				if Last == "given back" then
					Part:SetNetworkOwner(Player)
				end
				Heartbeat:Wait()
				local Here = Motion(Part)
				task.wait(0.2)
				print(`{Last}, {Case[1]}: {Here}; the client's {Ask:InvokeClient(Player, Part)}`)
				Box:Destroy()
			end
		end
	end,
	Client = function()
		local Watched, Seen
		Heartbeat:Connect(function()
			if Watched and Watched.Parent and not Seen and Watched.Position.Z > 5 then
				Seen = Motion(Watched)
			end
		end)
		workspace:WaitForChild("Ask").OnClientInvoke = function(Part)
			if Part ~= Watched then
				Watched, Seen = Part, nil
			end
			return Seen or "nothing"
		end
	end,
}
"##;
    let roster = r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#;
    for extra in [&[][..], &["--client-profile", roster]] {
        let summary = run_pair("velocity-after-grant", harness, None, &[&["--physics", "on", "--seconds", "12"], extra].concat());
        let lines = lines(&summary);
        for last in ["taken", "given back"] {
            for (written, motion) in [
                ("RotVelocity", "root 0 0, centre 0 5, spin 2"),
                ("AssemblyAngularVelocity", "root 0 -5, centre 0 0, spin 2"),
                ("RotVelocity, Velocity", "root 4 0, centre 4 5, spin 2"),
                ("Velocity, RotVelocity", "root 4 0, centre 4 5, spin 2"),
                ("AssemblyAngularVelocity, Velocity", "root 4 0, centre 4 5, spin 2"),
                ("Velocity, AssemblyAngularVelocity", "root 4 -5, centre 4 0, spin 2"),
                ("RotVelocity, AssemblyLinearVelocity", "root 4 -5, centre 4 0, spin 2"),
            ] {
                let wanted = format!("server print: {last}, {written}: {motion}; the client's {motion}");
                assert!(has(&lines, &wanted), "{extra:?}: {wanted}: {lines:#?}");
            }
        }
    }
}

/// A loose part near a player's character stays that player's while it hangs on an anchored part, or is anchored, for a physics step or two:
/// whichever events of a frame that starts and ends at, no event of the frames until it has long been loose again finds it with the server.
#[test]
fn a_part_near_its_player_stays_theirs_through_a_brief_weld() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local EVENTS = { "PreAnimation", "Stepped", "PreSimulation", "PostSimulation", "Heartbeat" }
return {
	Server = function()
		Players.CharacterAutoLoads = false
		local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
		local Floor, Post, Part = Instance.new("Part"), Instance.new("Part"), Instance.new("Part")
		Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(512, 1, 512), Vector3.new(0, -0.5, 0), workspace
		Post.Anchored, Post.CanCollide, Post.Size, Post.Position, Post.Parent = true, false, Vector3.one, Vector3.new(8, 6, 0), workspace
		Part.Size, Part.Position, Part.Parent = Vector3.new(2, 2, 2), Vector3.new(8, 1, 0), workspace
		Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
		local Until = os.clock() + 4
		repeat
			task.wait(0.1)
		until Part:GetNetworkOwner() == Player or os.clock() > Until
		task.wait(1)
		print(`near: {Part:GetNetworkOwner() == Player}`)
		local Checks, Lost = 0, {}
		local Label
		for _, Name in EVENTS do
			(RunService :: any)[Name]:Connect(function()
				if Label then
					local Reads, Owner = pcall(Part.GetNetworkOwner, Part)
					if Reads then
						Checks += 1
						if Owner ~= Player and not table.find(Lost, Label) then
							table.insert(Lost, Label)
						end
					end
				end
			end)
		end
		for _, How in { "weld", "Anchored" } do
			for _, From in EVENTS do
				for _, To in EVENTS do
					for _, Frames in { 0, 1 } do
						(RunService :: any)[From]:Wait()
						Label = `{How} from {From} to {To}, {Frames} more`
						local Weld
						if How == "weld" then
							Weld = Instance.new("WeldConstraint")
							Weld.Part0, Weld.Part1, Weld.Parent = Post, Part, Part
						else
							Part.Anchored = true
						end
						for _ = 0, Frames do
							(RunService :: any)[To]:Wait()
						end
						if Weld then
							Weld:Destroy()
						else
							Part.Anchored = false
						end
						for _ = 1, 6 do
							RunService.Heartbeat:Wait()
						end
						Label = nil
					end
				end
			end
		end
		print(`lost: {if #Lost == 0 then "never" else table.concat(Lost, "; ")}`)
		print(`looked often: {Checks > 2000}`)
	end,
	Client = function() end,
}
"##;
    let roster = r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#;
    for extra in [&[][..], &["--client-profile", roster]] {
        let summary = run_pair("brief-weld", harness, None, &[&["--physics", "on", "--seconds", "24"], extra].concat());
        let lines = lines(&summary);
        for wanted in ["near: true", "lost: never", "looked often: true"] {
            assert!(has(&lines, &format!("server print: {wanted}")), "{extra:?}: {wanted}: {lines:#?}");
        }
    }
}

/// A part whose owner a script set loses it as it is anchored, however short, also where no update of ownership sees it held: let go in the
/// same event or after one physics step, by a joint that is made, switched on or given its part, or by its own Anchored. Automatic
/// ownership then has a far part given to the player go to the server, and one beside the player that the server kept go to them (Studio
/// 0.751: tools/parity/probes/loopback/held_briefly_owner.luau).
#[test]
fn a_set_owner_goes_as_its_part_is_anchored_for_a_moment() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
	Server = function()
		Players.CharacterAutoLoads = false
		local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
		local Floor, Post = Instance.new("Part"), Instance.new("Part")
		Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(1200, 1, 1200), Vector3.new(0, -0.5, 0), workspace
		Post.Anchored, Post.CanCollide, Post.Size, Post.Position, Post.Parent = true, false, Vector3.one, Vector3.new(0, 20, 0), workspace
		Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
		task.wait(1)
		local function Weld(Part, Enabled, Part1, Parent)
			local Made = Instance.new("WeldConstraint")
			Made.Enabled, Made.Part0, Made.Part1, Made.Parent = Enabled, Post, Part1, Parent
			return Made
		end
		-- each: what is there before, what holds the part, and what lets it go
		local WAYS = {
			made = { function() end, function(Part) return Weld(Part, true, Part, Part) end, function(_, Made) Made:Destroy() end },
			["switched on"] = { function(Part) return Weld(Part, false, Part, Part) end, function(_, Made) Made.Enabled = true return Made end, function(_, Made) Made.Enabled = false end },
			["given its part"] = { function(Part) return Weld(Part, true, nil, Part) end, function(Part, Made) Made.Part1 = Part return Made end, function(_, Made) Made.Part1 = nil end },
			Anchored = { function() end, function(Part) Part.Anchored = true end, function(Part) Part.Anchored = false end },
		}
		local Index = 0
		for _, Name in { "made", "switched on", "given its part", "Anchored" } do
			for _, Steps in { 0, 1 } do
				for _, Near in { true, false } do
					Index += 1
					local Part = Instance.new("Part")
					Part.Size, Part.Position, Part.Parent = Vector3.new(2, 2, 2), Vector3.new(if Near then 10 else 400, 1, Index * 3 - 24), workspace
					task.spawn(function()
						local Before = WAYS[Name][1](Part)
						task.wait(0.5)
						Part:SetNetworkOwner(if Near then nil else Player)
						task.wait(0.5)
						local Set = Part:GetNetworkOwnershipAuto()
						RunService.PreSimulation:Wait()
						local Made = WAYS[Name][2](Part, Before)
						if Steps == 1 then
							RunService.PostSimulation:Wait()
						end
						WAYS[Name][3](Part, Made)
						local Automatic = Part:GetNetworkOwnershipAuto()
						task.wait(2)
						local Owner = Part:GetNetworkOwner()
						print(`{Name}, {Steps} steps, {if Near then "near" else "far"}: {Set}, {Automatic}, {if Owner == Player then "the player's" else "the server's"} ({Part:GetNetworkOwnershipAuto()})`)
					end)
				end
			end
		end
		task.wait(5)
	end,
	Client = function() end,
}
"##;
    let lines = lines(&run_pair("set-owner-brief-hold", harness, None, &["--physics", "on", "--seconds", "10"]));
    for name in ["made", "switched on", "given its part", "Anchored"] {
        for steps in [0, 1] {
            for (place, owner) in [("near", "the player's"), ("far", "the server's")] {
                let wanted = format!("server print: {name}, {steps} steps, {place}: false, true, {owner} (true)");
                assert!(has(&lines, &wanted), "{wanted}: {lines:#?}");
            }
        }
    }
}

/// A player's part that goes into a `WorldModel` in the Workspace, where nothing steps it, is the server's there, loose, anchored or let go
/// again; back in the Workspace the player beside it gets it as they do any new part.
#[test]
fn a_part_is_no_players_while_it_is_in_a_world_model() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
	Server = function()
		Players.CharacterAutoLoads = false
		local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
		local Floor, World = Instance.new("Part"), Instance.new("WorldModel")
		Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(512, 1, 512), Vector3.new(0, -0.5, 0), workspace
		World.Parent = workspace
		Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
		task.wait(1)
		local function Owner(Part)
			return if Part:GetNetworkOwner() == Player then "player" else "server"
		end
		for Index, Name in { "loose", "anchored before", "anchored there" } do
			local Part = Instance.new("Part")
			Part.Size, Part.Position, Part.Parent = Vector3.new(2, 2, 2), Vector3.new(8, 1, Index * 4 - 8), workspace
			task.spawn(function()
				task.wait(1)
				local Owners = { Owner(Part) }
				Part.Anchored = Name == "anchored before"
				task.wait(0.2)
				Part.Parent = World
				task.wait(0.2)
				Part.Anchored = Name == "anchored there"
				task.wait(0.2)
				Part.Anchored = false
				RunService.Heartbeat:Wait()
				RunService.Heartbeat:Wait()
				table.insert(Owners, Owner(Part))
				task.wait(0.5)
				table.insert(Owners, Owner(Part))
				Part.Parent = workspace
				task.wait(0.5)
				table.insert(Owners, Owner(Part))
				print(`{Name}: {table.concat(Owners, ", ")}`)
			end)
		end
		task.wait(4)
	end,
	Client = function() end,
}
"##;
    let lines = lines(&run_pair("owner-in-world-model", harness, None, &["--physics", "on", "--seconds", "8"]));
    for name in ["loose", "anchored before", "anchored there"] {
        let wanted = format!("server print: {name}: player, server, server, player");
        assert!(has(&lines, &wanted), "{wanted}: {lines:#?}");
    }
}

/// A character that stays where its client had it, anchored as another part let go of it, can be removed or replaced while the server holds
/// it, its root alone too, also in the frame it is let go: the client frees the old one and steps on, and its next character takes the
/// server's CFrame.
#[test]
fn a_held_character_can_go_while_it_stays_where_its_client_had_it() {
    let summary = run_pair(
        "held-character-goes",
        r##"
local Players = game:GetService("Players")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Ask = Instance.new("RemoteFunction")
        Ask.Name, Ask.Parent = "Ask", workspace
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(512, 1, 512), Vector3.new(0, -.5, 0), workspace
        local function Load()
            Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
            task.wait(.4)
            return Player.Character.HumanoidRootPart
        end
        local GOES = {
            respawned = function() end,
            removed = function() Player.Character:Destroy() end,
            ["without its root"] = function(Root) Root:Destroy() end,
            ["out of the world"] = function() Player.Character.Parent = nil end,
        }
        for _, Way in { "respawned", "removed", "without its root", "out of the world" } do
            for _, When in { "later", "at once" } do
                local Root = Load()
                local Box, Anchor, Weld = Instance.new("Folder"), Instance.new("Part"), Instance.new("Weld")
                Anchor.Anchored, Anchor.CanCollide, Anchor.CFrame = true, false, Root.CFrame
                Weld.Part0, Weld.Part1, Weld.Parent, Anchor.Parent, Box.Parent = Anchor, Root, Box, Box, workspace
                task.wait(.2)
                Weld:Destroy()
                Root.Anchored = true
                Root.CFrame += Vector3.new(0, 0, 10)
                if When == "later" then
                    task.wait(.1)
                    local Apart = math.round(Root.Position.Z - Ask:InvokeClient(Player))
                    assert(Apart == 10, "the client keeps the character where it was: " .. Apart)
                end
                GOES[Way](Root)
                if Way == "respawned" then
                    Root = Load()
                else
                    task.wait(.3)
                    Root = Load()
                end
                Root.CFrame += Vector3.new(0, 0, 10)
                task.wait(.15)
                print(`{Way} {When}: the next one is {math.round(Root.Position.Z - Ask:InvokeClient(Player))} apart`)
                Box:Destroy()
            end
        end
        task.wait(.7)
    end,
    Client = function()
        workspace:WaitForChild("Ask").OnClientInvoke = function()
            return Players.LocalPlayer.Character.HumanoidRootPart.Position.Z
        end
        -- (garbage, so that Luau lets go of the root it read and the engine frees the character: raw.rs collect)
        game:GetService("RunService").Heartbeat:Connect(function()
            for _ = 1, 64 do table.create(4096, 0) end
        end)
    end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "16"],
    );
    let lines = lines(&summary);
    for way in ["respawned", "removed", "without its root", "out of the world"] {
        for when in ["later", "at once"] {
            let wanted = format!("server print: {way} {when}: the next one is 0 apart");
            assert!(has(&lines, &wanted), "{wanted}: {lines:?}");
        }
    }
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

/// A part beside the player that was the server's for long, given to them and held before they had it, is theirs from then on, when it is let
/// go in the same frame too: nothing takes it back to the server for some frames, whether another part is given in between or not.
#[test]
fn a_part_beside_its_player_given_held_and_let_go_in_one_frame_stays_theirs() {
    let summary = run_pair(
        "given-let-go-near",
        r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(512, 1, 512), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        Player.Character.HumanoidRootPart.CFrame = CFrame.new(0, 3, 0)
        task.wait(.5)
        local FRAME = { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" }
        local Bad = 0
        for _, When in { { 1, 1 }, { 2, 2 }, { 2, 3 }, { 2, 4 }, { 4, 4 } } do
            for _, Way in { "Anchored", "Weld" } do
                for _, Call in { "none", "while held", "after" } do
                    local Part, Post, Weld, Other = Instance.new("Part"), Instance.new("Part"), Instance.new("Weld"), Instance.new("Part")
                    Part.Position, Part.Parent, Other.Position, Other.Parent = Vector3.new(9, .5, 0), workspace, Vector3.new(-9, .5, 0), workspace
                    Post.Anchored, Post.CanCollide, Post.CFrame, Post.Parent = true, false, Part.CFrame, workspace
                    Weld.Part0, Weld.Part1 = Post, Part
                    Part:SetNetworkOwner(nil)
                    for _ = 1, 12 do RunService.Heartbeat:Wait() end
                    local Theirs, Not = 0, 0
                    for Step = 1, 60 do
                        RunService[FRAME[(Step - 1) % 4 + 1]]:Wait()
                        if Step == When[1] then
                            Part:SetNetworkOwner(Player)
                            if Way == "Anchored" then Part.Anchored = true else Weld.Parent = Post end
                            if Call == "while held" then Other:SetNetworkOwner(nil) end
                        end
                        if Step == When[2] then
                            if Way == "Anchored" then Part.Anchored = false else Weld.Parent = nil end
                            if Call == "after" then Other:SetNetworkOwner(nil) end
                        end
                        if Step >= When[2] then
                            if Part:GetNetworkOwner() == Player then Theirs += 1 else Not += 1 end
                        end
                    end
                    if Not > 0 then
                        Bad += 1
                        print(`{Way}, {table.concat(When, " ")}, {Call}: theirs {Theirs}, not {Not}`)
                    end
                    Part:Destroy()
                    Post:Destroy()
                    Other:Destroy()
                end
            end
        end
        print(`{Bad} wrong`)
    end,
    Client = function() end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "20"],
    );
    let lines = lines(&summary);
    assert!(lines.iter().any(|line| line == "server print: 0 wrong"), "{lines:#?}");
}

/// A part far from the player that a script gave to them and that is welded to a bigger loose one of the server's is the server's from then on,
/// and stays it once it is alone again in that callback, whether it was held before or not and whether another part is given meanwhile or not
/// (Studio 0.751: tools/parity/probes/loopback/given_let_go_owner.luau).
#[test]
fn a_given_part_welded_to_a_bigger_one_of_the_servers_goes_to_the_server() {
    let summary = run_pair(
        "given-welded-owner",
        r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(1024, 1, 1024), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        local FRAME = { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" }
        local Bad = 0
        for _, When in { 2, 4 } do
            for _, Given in { "long before", "just then", "never held" } do
                for _, Call in { "none", "while welded" } do
                    local Part, Big, Weld, Other = Instance.new("Part"), Instance.new("Part"), Instance.new("WeldConstraint"), Instance.new("Part")
                    Big.Size = Vector3.new(12, 1, 12)
                    Part.Position, Big.Position, Other.Position = Vector3.new(400, .5, 0), Vector3.new(400, .5, 10), Vector3.new(-400, .5, 0)
                    Part.Parent, Big.Parent, Other.Parent = workspace, workspace, workspace
                    Weld.Part0, Weld.Part1 = Big, Part
                    if Given ~= "just then" then Part:SetNetworkOwner(Player) end
                    for _ = 1, 12 do RunService.Heartbeat:Wait() end
                    local Seen = { if Part:GetNetworkOwner() == Player then "player" else "server" }
                    for Step = 1, 12 do
                        RunService[FRAME[(Step - 1) % 4 + 1]]:Wait()
                        if Step == When then
                            if Given == "just then" then Part:SetNetworkOwner(Player) end
                            if Given ~= "never held" then Part.Anchored = true end
                            Weld.Parent = Big
                            Part.Anchored = false
                            if Call == "while welded" then Other:SetNetworkOwner(nil) end
                            Weld.Parent = nil
                        end
                        if Step >= When then table.insert(Seen, if Part:GetNetworkOwner() == Player then "player" else "server") end
                    end
                    local Wanted = (if Given == "just then" then "server " else "player ") .. string.rep("server ", 13 - When)
                    local Got = table.concat(Seen, " ") .. " "
                    if Got ~= Wanted then
                        Bad += 1
                        print(`{FRAME[When]}, given {Given}, {Call}: {Got}`)
                    end
                    Part:Destroy()
                    Big:Destroy()
                    Other:Destroy()
                end
            end
        end
        print(`{Bad} wrong`)
    end,
    Client = function() end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "10"],
    );
    let lines = lines(&summary);
    assert!(lines.iter().any(|line| line == "server print: 0 wrong"), "{lines:#?}");
}

/// A sliding part of the player's that the server moves, holds and lets go of at once is where the server put it, on both sides, however late
/// messages arrive: a pose the client sent before it heard of the move doesn't put it back, for some frames or for good. The same for one that
/// is automatic as it is moved and is given to that player again at once.
#[test]
fn a_part_moved_and_held_or_given_again_at_once_is_not_put_back_by_a_late_pose() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Ask = Instance.new("RemoteFunction")
        Ask.Name, Ask.Parent = "Ask", workspace
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor, Other = Instance.new("Part"), Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(1024, 1, 1024), Vector3.new(0, -.5, 0), workspace
        Other.Position, Other.Parent = Vector3.new(-400, .5, 0), workspace
        for _, Call in { "no call", "a call", "given again" } do
            local Part = Instance.new("Part")
            Part.Position, Part.Parent = Vector3.new(400, .5, 0), workspace
            Part:SetNetworkOwner(nil)
            Part.AssemblyLinearVelocity = Vector3.new(20, 0, 0)
            task.wait(.2)
            Part:SetNetworkOwner(Player)
            task.wait(.4)
            RunService.Heartbeat:Wait()
            if Call == "given again" then Part:SetNetworkOwnershipAuto() end
            Part.CFrame += Vector3.new(0, 0, 10)
            if Call == "given again" then
                Part:SetNetworkOwner(Player)
            else
                Part.Anchored = true
                if Call == "a call" then Other:SetNetworkOwner(nil) end
                Part.Anchored = false
            end
            local Least = math.huge
            for _ = 1, 60 do
                RunService.Heartbeat:Wait()
                Least = math.min(Least, Part.Position.Z)
            end
            print(`{Call}: {math.round(Least)} {math.round(Part.Position.Z)} {math.round(Ask:InvokeClient(Player, Part))}`)
            Part:Destroy()
        end
    end,
    Client = function()
        workspace:WaitForChild("Ask").OnClientInvoke = function(Part)
            return Part.Position.Z
        end
    end,
}
"##;
    for latency in ["2", "4", "8"] {
        let summary = run_pair(&format!("moved-held-late-pose-{latency}"), harness, None, &["--physics", "on", "--latency", latency, "--seconds", "8"]);
        let lines = lines(&summary);
        for wanted in ["server print: no call: 10 10 10", "server print: a call: 10 10 10", "server print: given again: 10 10 10"] {
            assert!(lines.iter().any(|line| line == wanted), "--latency {latency}: {lines:#?}");
        }
    }
}

/// A body the server holds first and moves then, a walking character by its own CFrame and a sliding part with the anchored one it is welded to,
/// is where the server put it from the frame it is let go in, however late messages arrive: no pose from before the hold puts it back.
#[test]
fn a_body_held_and_then_moved_is_not_put_back_by_a_late_pose() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor, Post, Weld = Instance.new("Part"), Instance.new("Part"), Instance.new("Weld")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(1024, 1, 1024), Vector3.new(0, -.5, 0), workspace
        Post.Anchored, Post.CanCollide, Post.Parent = true, false, workspace
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        local Root = Player.Character.HumanoidRootPart
        local Bad = 0
        for _, Whose in { "character", "part" } do
            for _, Between in { 0, 1, 2, 4 } do
                for _, Wait in { 1, 2, 4 } do
                    local Part = Root
                    if Whose == "part" then
                        Part = Instance.new("Part")
                        Part.Position, Part.Parent = Vector3.new(400, .5, 0), workspace
                        Part:SetNetworkOwner(nil)
                        Part.AssemblyLinearVelocity = Vector3.new(20, 0, 0)
                        task.wait(.2)
                        Part:SetNetworkOwner(Player)
                    end
                    task.wait(.4)
                    RunService.Heartbeat:Wait()
                    local From = Part.Position.Z
                    if Whose == "part" then
                        Post.CFrame = Part.CFrame
                        Weld.Part0, Weld.Part1, Weld.Parent = Post, Part, Post
                    else
                        Part.Anchored = true
                    end
                    for _ = 1, Between do RunService.Heartbeat:Wait() end
                    local Moved = if Whose == "part" then Post else Part
                    Moved.CFrame += Vector3.new(0, 0, 10)
                    for _ = 1, Wait do RunService.Heartbeat:Wait() end
                    Weld.Parent = nil
                    Part.Anchored = false
                    local Least = math.huge
                    for _ = 1, 24 do
                        RunService.Heartbeat:Wait()
                        Least = math.min(Least, Part.Position.Z - From)
                    end
                    if Least < 9.5 then
                        Bad += 1
                        print(`{Whose}, moved {Between} frames on, let go {Wait} later: {Least}`)
                    end
                    if Whose == "part" then Part:Destroy() end
                end
            end
        end
        print(`{Bad} wrong`)
    end,
    Client = function()
        RunService.PreAnimation:Connect(function() Players.LocalPlayer:Move(Vector3.xAxis) end)
    end,
}
"##;
    for latency in ["1", "2", "4"] {
        let summary = run_pair(&format!("held-moved-late-pose-{latency}"), harness, None, &["--physics", "on", "--latency", latency, "--seconds", "40"]);
        let lines = lines(&summary);
        assert!(lines.iter().any(|line| line == "server print: 0 wrong"), "--latency {latency}: {lines:#?}");
    }
}

/// A loose assembly has one owner: what a script sets while two parts are welded together stays with both once they are apart, and two for
/// which a script set different owners, or for one of them none, are automatic from then on, beside the player and far away, whatever else
/// comes into the Workspace meanwhile (Studio 0.751: tools/parity/probes/loopback/linked_owner.luau).
#[test]
fn parts_welded_together_have_one_owner_and_keep_it_once_they_are_apart() {
    let summary = run_pair(
        "linked-one-owner",
        r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(1024, 1, 1024), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        local function Read(Part)
            return `{if Part:GetNetworkOwner() == Player then "player" else "server"}{if Part:GetNetworkOwnershipAuto() then " automatic" else ""}`
        end
        local Bad = 0
        local function Case(X, Whose, Bigger, Set, Wait, Many, Wanted)
            local Part, Big, Weld, Model = Instance.new("Part"), Instance.new("Part"), Instance.new("WeldConstraint"), Instance.new("Model")
            Part.Size, Big.Size, Part.Position, Big.Position = Vector3.one * 2, Vector3.one * 4, Vector3.new(X, 1, 0), Vector3.new(X + 4, 2, 0)
            Part.Parent, Big.Parent, Weld.Part0, Weld.Part1 = workspace, workspace, Part, Big
            Part:SetNetworkOwner(Whose)
            Big:SetNetworkOwner(Bigger)
            local Last
            for Index = 1, 30 do
                local Next, Link = Instance.new("Part"), Instance.new("WeldConstraint")
                Next.Position, Next.Parent = Vector3.new(-300, .5, Index * 4), Model
                Link.Part0, Link.Part1, Link.Parent, Last = Last, Next, Next, Next
            end
            for _ = 1, 12 do RunService.Heartbeat:Wait() end
            Weld.Parent = Part
            for _ = 1, Wait do RunService.Heartbeat:Wait() end
            if Set == "server" then Big:SetNetworkOwner(nil) elseif Set == "automatic" then Big:SetNetworkOwnershipAuto() end
            for _ = 1, Wait do RunService.Heartbeat:Wait() end
            if Many then Model.Parent = workspace end
            Weld.Parent = nil
            for _ = 1, 15 do RunService.Heartbeat:Wait() end
            local Got = `{Read(Part)}, {Read(Big)}`
            if Got ~= `{Wanted}, {Wanted}` then
                Bad += 1
                print(`{X}, {Whose} and {Bigger}, {Set} set, {Wait}, {Many}: {Got}, not {Wanted}`)
            end
            Part:Destroy()
            Big:Destroy()
            Model:Destroy()
        end
        for _, X in { 400, 9 } do
            local Automatic = if X == 9 then "player automatic" else "server automatic"
            for _, Many in { false, true } do
                for _, Wait in { 0, 3 } do
                    Case(X, Player, Player, "nothing", Wait, Many, "player")
                    Case(X, Player, nil, "nothing", Wait, Many, Automatic)
                    Case(X, nil, Player, "nothing", Wait, Many, Automatic)
                    Case(X, Player, Player, "server", Wait, Many, "server")
                    Case(X, Player, Player, "automatic", Wait, Many, Automatic)
                end
            end
        end
        print(`{Bad} wrong`)
    end,
    Client = function() end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "26"],
    );
    let lines = lines(&summary);
    assert!(lines.iter().any(|line| line == "server print: 0 wrong"), "{lines:#?}");
}

/// A body held and let go of in one callback was never held for its player's client: both go on, in every frame too, and a teleport written in
/// between counts like any other. One held by its Anchored and then by a weld the client doesn't get is loose for the client from then on, which
/// moves it, and it isn't put back when the weld goes.
#[test]
fn a_body_goes_on_when_its_client_saw_no_hold_that_ended() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor, Camera, Post, Report = Instance.new("Part"), Instance.new("Camera"), Instance.new("Part"), Instance.new("RemoteEvent")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(2048, 1, 1024), Vector3.new(0, -.5, 0), workspace
        Post.Anchored, Post.CanCollide, Post.Parent, Camera.Parent = true, false, Camera, workspace
        Report.Name, Report.Parent = "Report", workspace
        local There = {}
        Report.OnServerEvent:Connect(function(_, Name, At, Back) There[Name] = { At = At, Back = Back } end)
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.6)
        local Bad = 0
        for _, Case in { "character every", "character once", "character moved", "part every", "part once", "part moved", "part swapped" } do
            local Whose, How = unpack(string.split(Case, " "))
            local Part = Player.Character.HumanoidRootPart
            if Whose == "part" then
                Part = Instance.new("Part")
                Part.Name, Part.CustomPhysicalProperties = "Body", PhysicalProperties.new(1, 0, 0, 100, 1)
                Part.Position, Part.Parent = Player.Character.HumanoidRootPart.Position * Vector3.new(1, 0, 1) + Vector3.new(0, .5, 8), workspace
                Part:SetNetworkOwner(nil)
                Part.AssemblyLinearVelocity = Vector3.new(20, 0, 0)
                task.wait(.1)
                Part:SetNetworkOwner(Player)
            end
            task.wait(.4)
            RunService.Heartbeat:Wait()
            local From, Last, Back, Before = Part.Position, Part.Position.X, 0, There[Whose].Back
            local Weld
            for Frame = 1, 80 do
                if How == "swapped" then
                    if Frame == 1 then
                        Part.Anchored = true
                    elseif Frame == 6 then
                        Weld = Instance.new("Weld")
                        Post.CFrame = Part.CFrame
                        Weld.Part0, Weld.Part1, Weld.Parent = Post, Part, Post
                        Part.Anchored = false
                        workspace:SetAttribute("Push", true)
                    elseif Frame == 50 then
                        Weld:Destroy()
                    end
                elseif Frame == 1 or How == "every" and Frame <= 60 then
                    Part.Anchored = true
                    if How == "moved" then Part.CFrame += Vector3.new(0, 0, 10) end
                    Part.Anchored = false
                end
                RunService.Heartbeat:Wait()
                if Part.Position.X < Last - .05 then Back += 1 end
                Last = Part.Position.X
            end
            local Here, Client = Part.Position, There[Whose]
            local Sideways = if How == "moved" then 10 else 0
            -- (put where the server has it, a little behind, once)
            if How == "moved" or How == "swapped" then Before += 1 end
            if Here.X - From.X < 12 or math.abs(Here.X - Client.At.X) > 5 or math.abs(Here.Z - From.Z - Sideways) > .5 or math.abs(Client.At.Z - Here.Z) > .5 or Back > 0 or Client.Back > Before then
                Bad += 1
                print(`{Case}: from {From} to {Here}, client {Client.At}, back {Back} and {Client.Back - Before}`)
            end
            workspace:SetAttribute("Push", nil)
            if Whose == "part" then Part:Destroy() end
            task.wait(.2)
        end
        print(`{Bad} wrong`)
    end,
    Client = function()
        local Player, Report = Players.LocalPlayer, workspace:WaitForChild("Report")
        local Last, Back = {}, { character = 0, part = 0 }
        RunService.PreAnimation:Connect(function()
            Player:Move(Vector3.xAxis)
            local Body = workspace:FindFirstChild("Body")
            if Body and workspace:GetAttribute("Push") then Body.AssemblyLinearVelocity = Vector3.new(20, 0, 0) end
        end)
        RunService.Heartbeat:Connect(function()
            for Name, Body in { character = Player.Character and Player.Character:FindFirstChild("HumanoidRootPart") or false, part = workspace:FindFirstChild("Body") or false } do
                if Body then
                    if Last[Name] and Last[Name].Body == Body and Body.Position.X < Last[Name].X - .05 then Back[Name] += 1 end
                    Last[Name] = { Body = Body, X = Body.Position.X }
                    Report:FireServer(Name, Body.Position, Back[Name])
                end
            end
        end)
    end,
}
"##;
    for latency in ["1", "4"] {
        let summary = run_pair(&format!("saw-no-hold-{latency}"), harness, None, &["--physics", "on", "--latency", latency, "--seconds", "20"]);
        let lines = lines(&summary);
        assert!(lines.iter().any(|line| line == "server print: 0 wrong"), "--latency {latency}: {lines:#?}");
    }
}

/// What a hold did to whose a part is goes with it, also where no other body has an owner: a part given to a player again, once the server took
/// it for a CFrame written under the hold or it was out of the Workspace, is where that player moves it. One that came off another part while
/// it was anchored doesn't take that part's later owner as it is let go.
#[test]
fn a_part_let_go_of_has_nothing_left_of_its_hold() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(2048, 1, 1024), Vector3.new(0, -.5, 0), workspace
        local function Frames(Count) for _ = 1, Count do RunService.Heartbeat:Wait() end end
        local function Make(Name, Size, Position)
            local Part = Instance.new("Part")
            Part.Name, Part.Size, Part.Position, Part.Parent = Name, Size, Position, workspace
            Part.CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0, 100, 1)
            return Part
        end
        local Bad = 0
        for _, How in { "written", "out" } do
            local Part = Make("Body", Vector3.one * 2, Vector3.yAxis)
            Frames(5)
            Part:SetNetworkOwner(Player)
            Frames(16)
            Part.Anchored = true
            Frames(4)
            if How == "written" then
                Part.CFrame += Vector3.new(0, 5, 0)
                Frames(4)
                Part.Anchored = false
            else
                Part.Parent = game:GetService("ServerStorage")
                Frames(4)
                Part.Anchored = false
                Part.Parent = workspace
            end
            Part:SetNetworkOwner(Player)
            Frames(16)
            workspace:SetAttribute("Push", true)
            Frames(60)
            if Part:GetNetworkOwner() ~= Player or Part.Position.X < 10 then
                Bad += 1
                print(`{How}: {Part:GetNetworkOwner()}, at {Part.Position}`)
            end
            workspace:SetAttribute("Push", nil)
            Part:Destroy()
            Frames(10)
        end
        local Small, Big, Link = Make("Small", Vector3.one * 2, Vector3.yAxis), Make("Big", Vector3.one * 4, Vector3.new(3, 2, 0)), Instance.new("WeldConstraint")
        Small:SetNetworkOwner(nil)
        Big:SetNetworkOwner(Player)
        Frames(12)
        Link.Part0, Link.Part1, Link.Parent = Small, Big, Big
        Frames(3)
        Small.Anchored = true
        Frames(3)
        Link:Destroy()
        Frames(3)
        Big:SetNetworkOwner(Player)
        Frames(12)
        Small.Anchored = false
        for Frame = 0, 4 do
            if Small:GetNetworkOwner() then
                Bad += 1
                print(`linked before: {Small:GetNetworkOwner()} {Frame} frames after it was let go`)
            end
            Frames(1)
        end
        print(`{Bad} wrong`)
    end,
    Client = function()
        RunService.PreAnimation:Connect(function()
            local Body = workspace:FindFirstChild("Body")
            if Body and workspace:GetAttribute("Push") then Body.AssemblyLinearVelocity = Vector3.new(20, 0, 0) end
        end)
    end,
}
"##;
    for latency in ["1", "4"] {
        let summary = run_pair(&format!("nothing-left-of-hold-{latency}"), harness, None, &["--physics", "on", "--latency", latency, "--seconds", "8"]);
        let lines = lines(&summary);
        assert!(lines.iter().any(|line| line == "server print: 0 wrong"), "--latency {latency}: {lines:#?}");
    }
}

/// However long messages take, a hold that moves nothing doesn't stop the client that moves the body, not even one every other frame, and a
/// character that was moved while its client saw it held stays there, let go of or held by something the client doesn't get.
#[test]
fn a_hold_a_client_sees_stops_its_body_no_longer_than_it_lasts() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor, Camera, Post = Instance.new("Part"), Instance.new("Camera"), Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(2048, 1, 1024), Vector3.new(0, -.5, 0), workspace
        Post.Anchored, Post.CanCollide, Post.Parent, Camera.Parent = true, false, Camera, workspace
        local function Frames(Count) for _ = 1, Count do RunService.Heartbeat:Wait() end end
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(1)
        local Root = Player.Character.HumanoidRootPart
        local Bad = 0
        for _, Hidden in { false, true, false, true } do
            local Z = Root.Position.Z
            Frames(1)
            Root.Anchored = true
            Root.CFrame += Vector3.new(0, 0, 10)
            Frames(1)
            local Weld
            if Hidden then
                Weld = Instance.new("Weld")
                Post.CFrame = Root.CFrame
                Weld.Part0, Weld.Part1, Weld.Parent = Post, Root, Post
            end
            Root.Anchored = false
            Frames(1)
            if Weld then Weld:Destroy() end
            for Frame = 1, 24 do
                Frames(1)
                if Root.Position.Z < Z + 9 then
                    Bad += 1
                    print(`moved by 10, then {if Hidden then "held out of sight" else "let go"}: at {Root.Position.Z - Z} after {Frame} frames`)
                    break
                end
            end
        end
        for _, Whose in { "character", "part" } do
            local Part = Root
            if Whose == "part" then
                Part = Instance.new("Part")
                Part.Name, Part.CustomPhysicalProperties = "Body", PhysicalProperties.new(1, 0, 0, 100, 1)
                Part.Position, Part.Parent = Root.Position * Vector3.new(1, 0, 1) + Vector3.new(0, .5, 9), workspace
                Part:SetNetworkOwner(Player)
                Frames(16)
            end
            workspace:SetAttribute("Push", true)
            Frames(16)
            local X = Part.Position.X
            for _ = 1, 40 do
                Part.Anchored = true
                Frames(1)
                Part.Anchored = false
                Frames(1)
            end
            local During = Part.Position.X - X
            Frames(20)
            if During < 7 or Part.Position.X - X < During + 3 then
                Bad += 1
                print(`{Whose}: moved {During} while it was held every other frame, {Part.Position.X - X} after 20 frames more`)
            end
            workspace:SetAttribute("Push", nil)
        end
        print(`{Bad} wrong`)
    end,
    Client = function()
        local Player = Players.LocalPlayer
        RunService.PreAnimation:Connect(function()
            local Push, Body = workspace:GetAttribute("Push"), workspace:FindFirstChild("Body")
            if Player.Character then Player:Move(if Push then Vector3.xAxis else Vector3.zero) end
            if Body and Push then Body.AssemblyLinearVelocity = Vector3.new(20, 0, 0) end
        end)
    end,
}
"##;
    for latency in ["1", "4", "6"] {
        let summary = run_pair(&format!("hold-no-longer-{latency}"), harness, None, &["--physics", "on", "--latency", latency, "--seconds", "12"]);
        let lines = lines(&summary);
        assert!(lines.iter().any(|line| line == "server print: 0 wrong"), "--latency {latency}: {lines:#?}");
    }
}

/// While the root part of a player's character is anchored itself its Humanoid goes only into Seated and PlatformStanding on the server, as those
/// are switched on there, and never jumps; what the player's client does with it shows once it is loose (Studio 0.751:
/// tools/parity/probes/loopback/studio_anchored_character_state.luau).
#[test]
fn an_anchored_characters_state_stays_the_servers_own() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local function Act(Humanoid, What)
    local Name, Switch = string.match(What, "^(%a+)( ?%a*)$")
    if Name == "Physics" or Name == "GettingUp" then Humanoid:ChangeState(Enum.HumanoidStateType[Name]) else Humanoid[Name] = Switch ~= " off" end
end
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(200, 1, 200), Vector3.new(0, -.5, 0), workspace
        local function Frames(Count) for _ = 1, Count do RunService.Heartbeat:Wait() end end
        for _, Case in { "server: PlatformStand, PlatformStand off", "server: PlatformStand, Sit", "server: Sit, Sit off", "server: Jump", "server: Jump, PlatformStand", "client: PlatformStand", "client: Physics" } do
            Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
            local Character = Player.Character
            local Humanoid, Root = Character:WaitForChild("Humanoid"), Character:WaitForChild("HumanoidRootPart")
            Frames(20)
            Character:PivotTo(CFrame.new(0, 3, 0))
            Frames(40)
            Root.Anchored = true
            Frames(20)
            local Heard = {}
            Humanoid.StateChanged:Connect(function(_, New) table.insert(Heard, New.Name) end)
            local Side, Acts = unpack(string.split(Case, ": "))
            for _, What in string.split(Acts, ", ") do
                if Side == "server" then Act(Humanoid, What) else workspace:SetAttribute("Act", What) end
                Frames(20)
                workspace:SetAttribute("Act", nil)
            end
            local Switches = `{Humanoid.PlatformStand} {Humanoid.Jump}`
            table.insert(Heard, "loose:")
            Root.Anchored = false
            Frames(30)
            print(`{Case}: {table.concat(Heard, " ")} {Humanoid:GetState().Name}, {Switches}`)
        end
    end,
    Client = function()
        workspace:GetAttributeChangedSignal("Act"):Connect(function()
            local What = workspace:GetAttribute("Act")
            if What then Act(Players.LocalPlayer.Character.Humanoid, What) end
        end)
    end,
}
"##;
    for latency in ["1", "4"] {
        let summary = run_pair(&format!("anchored-state-{latency}"), harness, None, &["--physics", "on", "--latency", latency, "--seconds", "20"]);
        let lines = lines(&summary);
        for expected in [
            "server: PlatformStand, PlatformStand off: PlatformStanding loose: Running Running, false false",
            "server: PlatformStand, Sit: PlatformStanding Seated loose: Seated, false false",
            "server: Sit, Sit off: Seated loose: Running Running, false false",
            "server: Jump: loose: Running, false false",
            "server: Jump, PlatformStand: PlatformStanding loose: PlatformStanding, true false",
            "client: PlatformStand: loose: PlatformStanding PlatformStanding, false false",
            "client: Physics: loose: Physics Physics, false false",
        ] {
            assert!(lines.iter().any(|line| line.strip_prefix("server print: ") == Some(expected)), "--latency {latency}: {expected}: {lines:#?}");
        }
    }
}

/// A player's character and an NPC they have, each anchored by its root part, die on the server at once as their neck or head goes, whichever
/// side destroys it, and by their client's `ChangeState(Dead)`, but not by the server's (Studio 0.751:
/// tools/parity/probes/loopback/studio_anchored_character_state.luau).
#[test]
fn an_anchored_character_dies_while_it_is_held() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local function Act(Humanoid, What)
    if What == "neck" then
        for _, Joint in Humanoid.Parent.Head:GetJoints() do Joint:Destroy() end
    elseif What == "head" then
        Humanoid.Parent.Head:Destroy()
    else
        Humanoid:ChangeState(Enum.HumanoidStateType.Dead)
    end
end
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(200, 1, 200), Vector3.new(0, -.5, 0), workspace
        local function Frames(Count) for _ = 1, Count do RunService.Heartbeat:Wait() end end
        for _, Case in { "player: server neck", "player: server head", "player: server state", "player: client neck", "player: client state", "Npc: server neck", "Npc: server head" } do
            local Whose, Side, What = string.match(Case, "^(%a+): (%a+) (%a+)$")
            Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
            local Model = Player.Character
            Frames(20)
            Model:PivotTo(CFrame.new(0, 3, 0))
            if Whose == "Npc" then
                Model = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
                Model.Name = "Npc"
                Model:PivotTo(CFrame.new(6, 3, 0))
                Model.Parent = workspace
                Frames(60)
            end
            Frames(40)
            local Humanoid, Root, Died = Model.Humanoid, Model.HumanoidRootPart, 0
            Humanoid.Died:Connect(function() Died += 1 end)
            local Owner = Root:GetNetworkOwner() == Player
            Root.Anchored = true
            Frames(20)
            if Side == "server" then Act(Humanoid, What) else workspace:SetAttribute("Act", What) end
            Frames(20)
            workspace:SetAttribute("Act", nil)
            local Held = `{Humanoid:GetState().Name} {Humanoid.Health} {Died}`
            Root.Anchored = false
            Frames(30)
            print(`{Case}: {Owner}, {Held}, loose {Humanoid:GetState().Name} {Humanoid.Health} {Died}`)
            if Whose == "Npc" then Model:Destroy() end
        end
    end,
    Client = function()
        workspace:GetAttributeChangedSignal("Act"):Connect(function()
            local What = workspace:GetAttribute("Act")
            if What then Act(Players.LocalPlayer.Character.Humanoid, What) end
        end)
    end,
}
"##;
    for latency in ["1", "4"] {
        let summary = run_pair(&format!("anchored-death-{latency}"), harness, None, &["--physics", "on", "--latency", latency, "--seconds", "20"]);
        let lines = lines(&summary);
        for case in ["player: server neck", "player: server head", "player: client neck", "player: client state", "Npc: server neck", "Npc: server head"] {
            let expected = format!("server print: {case}: true, Dead 0 1, loose Dead 0 1");
            assert!(lines.contains(&expected), "--latency {latency}: {expected}: {lines:#?}");
        }
        let expected = "server print: player: server state: true, Running 100 0, loose Running 100 0";
        assert!(lines.iter().any(|line| line == expected), "--latency {latency}: {expected}: {lines:#?}");
    }
}

/// A character that sits on a Seat while its root part is anchored itself stays there, whichever side sets its Jump (Studio 0.751, the server's:
/// tools/parity/probes/loopback/studio_anchored_character_state.luau).
#[test]
fn an_anchored_character_jumps_off_no_seat() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor, Chair = Instance.new("Part"), Instance.new("Seat")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(200, 1, 200), Vector3.new(0, -.5, 0), workspace
        Chair.Anchored, Chair.Position, Chair.Parent = true, Vector3.new(0, .5, 30), workspace
        local function Frames(Count) for _ = 1, Count do RunService.Heartbeat:Wait() end end
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        local Humanoid = Player.Character.Humanoid
        Frames(40)
        Humanoid.RootPart.Anchored = true
        Frames(10)
        Chair:Sit(Humanoid)
        Frames(20)
        for _, Side in { "server", "client" } do
            if Side == "server" then Humanoid.Jump = true else workspace:SetAttribute("Jump", true) end
            Frames(20)
            print(`{Side}: {Humanoid:GetState().Name} {Humanoid.Jump} {Humanoid.SeatPart}`)
        end
    end,
    Client = function()
        workspace:GetAttributeChangedSignal("Jump"):Connect(function() Players.LocalPlayer.Character.Humanoid.Jump = true end)
        for _ = 1, 150 do RunService.Heartbeat:Wait() end
        local Humanoid = Players.LocalPlayer.Character.Humanoid
        print(`{Humanoid:GetState().Name} {Humanoid.Jump} {Humanoid.SeatPart}`)
    end,
}
"##;
    let wanted = ["server print: server: Seated false Seat", "server print: client: Seated false Seat", "client print: Seated false Seat"];
    assert_lines("anchored-seat-jump", harness, &wanted);
}

/// A character that walks and is anchored for a frame with PlatformStand or Sit keeps that state on the server from then on, however long the
/// poses take that its client sent before it heard of it (Studio 0.751, PlatformStand:
/// tools/parity/probes/loopback/studio_anchored_character_state.luau).
#[test]
fn a_state_set_in_a_short_hold_outlives_the_poses_on_their_way() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(2000, 1, 200), Vector3.new(0, -.5, 0), workspace
        local function Frames(Count) for _ = 1, Count do RunService.Heartbeat:Wait() end end
        for _, Switch in { "PlatformStand", "Sit" } do
            Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
            Player.Character:PivotTo(CFrame.new(0, 3, 0))
            Frames(60)
            local Humanoid, Heard = Player.Character.Humanoid, {}
            local Root = Humanoid.RootPart
            local Walks = Root.Position.X > 2
            Humanoid.StateChanged:Connect(function(_, New) table.insert(Heard, New.Name) end)
            RunService.PreAnimation:Wait()
            Root.Anchored = true
            Humanoid[Switch] = true
            RunService.PreAnimation:Wait()
            Root.Anchored = false
            Frames(40)
            print(`{Switch}: {Walks} {table.concat(Heard, " ")}, {Humanoid:GetState().Name}`)
        end
    end,
    Client = function()
        RunService.PreSimulation:Connect(function() Players.LocalPlayer:Move(Vector3.xAxis) end)
    end,
}
"##;
    for latency in ["1", "4", "6"] {
        let summary = run_pair(&format!("short-hold-state-{latency}"), harness, None, &["--physics", "on", "--latency", latency, "--seconds", "8"]);
        let lines = lines(&summary);
        for expected in ["server print: PlatformStand: true PlatformStanding, PlatformStanding", "server print: Sit: true Seated, Seated"] {
            assert!(lines.iter().any(|line| line == expected), "--latency {latency}: {expected}: {lines:#?}");
        }
    }
}

/// A server's part that a joint puts elsewhere and lets go of goes to a player from there, and on to another: in that callback, a later one or
/// before the next frame's simulation, whether a script had set the server as its owner and whether some other body has an owner.
#[test]
fn a_part_a_joint_moved_goes_to_a_player_from_there() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        repeat RunService.Heartbeat:Wait() until #Players:GetPlayers() == 2
        local First, Second = unpack(Players:GetPlayers())
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(200, 1, 200), Vector3.new(0, -.5, 0), workspace
        local function Frames(Count) for _ = 1, Count do RunService.Heartbeat:Wait() end end
        local Bad = 0
        for _, Case in { "none owned", "server's", "other owned" } do
            if Case == "other owned" then
                local Other = Instance.new("Part")
                Other.Position, Other.Parent = Vector3.new(90, .6, 0), workspace
                Other:SetNetworkOwner(First)
            end
            for _, Slots in { "PreAnimation PreAnimation", "PreAnimation PreSimulation", "PreAnimation PostSimulation", "PreSimulation PostSimulation", "PreSimulation Heartbeat", "Heartbeat Heartbeat", "Heartbeat PreAnimation" } do
                for _, Both in { false, true } do
                    local Part, Post, Weld = Instance.new("Part"), Instance.new("Part"), Instance.new("Weld")
                    Part.Position, Part.Parent = Vector3.new(8, .5, 0), workspace
                    if Case == "server's" then Part:SetNetworkOwner(nil) end
                    Frames(10)
                    local From, To = unpack(string.split(Slots, " "))
                    RunService[From]:Wait()
                    Post.Anchored, Post.CanCollide, Post.Position, Post.Parent = true, false, Vector3.new(8, .5, 10), workspace
                    Weld.Part0, Weld.Part1, Weld.Parent = Post, Part, Post
                    local Put = Part.Position.Z
                    if To == "PreAnimation" then Weld:Destroy() end
                    if From ~= To then RunService[To]:Wait() end
                    Weld:Destroy()
                    Part:SetNetworkOwner(First)
                    if Both then Part:SetNetworkOwner(Second) end
                    Frames(20)
                    if Put < 9 or math.abs(Part.Position.Z - Put) > .5 then
                        Bad += 1
                        print(`{Case}, {Slots}, both {Both}: put at {Put}, at {Part.Position.Z} 20 frames later`)
                    end
                    Part:Destroy()
                    Post:Destroy()
                end
            end
        end
        print(`{Bad} wrong`)
    end,
    Client = function() end,
}
"##;
    let players = r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#;
    for latency in ["1", "4"] {
        let summary = run_pair(&format!("joint-moved-given-{latency}"), harness, None, &["--physics", "on", "--latency", latency, "--seconds", "30", "--client-profile", players]);
        let lines = lines(&summary);
        assert!(lines.iter().any(|line| line == "server print: 0 wrong"), "--latency {latency}: {lines:#?}");
    }
}

/// A part that was moved while its client saw it held goes on from there on its client once that no longer sees the hold, in whatever
/// callback a script put it out of its sight and whether the script then does something to another part or not: the server has it where the
/// client moved it as the hold ends.
#[test]
fn a_hold_put_out_of_a_clients_sight_lets_its_body_go_on_in_every_callback() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor, Camera, Folder, Tick = Instance.new("Part"), Instance.new("Camera"), Instance.new("Folder"), Instance.new("RemoteEvent")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(2048, 1, 2048), Vector3.new(0, -.5, 0), workspace
        Camera.Parent, Folder.Parent = workspace, workspace
        Tick.Name, Tick.Parent = "Tick", workspace
        Tick.OnServerEvent:Connect(function() end)
        local function Frames(Count) for _ = 1, Count do RunService.Heartbeat:Wait() end end
        local function Make(Name, Position, Anchored)
            local Part = Instance.new("Part")
            Part.Name, Part.Size, Part.Position, Part.Anchored, Part.CanCollide = Name, Vector3.one * 2, Position, Anchored, not Anchored
            Part.CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0, 100, 1)
            Part.Parent = if Anchored then Folder else workspace
            return Part
        end
        local Bad = 0
        for _, Case in { "PreAnimation", "PreAnimation and a call", "remote", "task.wait", "PreSimulation", "PostSimulation", "Heartbeat" } do
            local Slot, Call = unpack(string.split(Case, " and "))
            local Body, Other = Make("Body", Vector3.yAxis, false), Make("Other", Vector3.new(-30, 1, 0), false)
            Body:SetNetworkOwner(Player)
            Frames(16)
            workspace:SetAttribute("Push", true)
            Frames(8)
            local Post, Weld = Make("Post", Body.Position, true), Instance.new("Weld")
            Weld.Part0, Weld.Part1, Weld.Parent = Post, Body, Post
            Frames(8)
            Post.CFrame += Vector3.new(0, 0, 10)
            Frames(8)
            local From = Body.Position
            if Slot == "task.wait" then task.wait() elseif Slot == "remote" then Tick.OnServerEvent:Wait() else RunService[Slot]:Wait() end
            Post.Parent = Camera
            if Call then
                Other:SetNetworkOwner(Player)
                Other:SetNetworkOwner(nil)
            end
            Frames(40)
            Weld:Destroy()
            Frames(16)
            -- (its client pushes it by a third of a stud a frame, all along)
            if From.Z < 9 or math.abs(Body.Position.Z - From.Z) > .5 or Body.Position.X < From.X + 12 then
                Bad += 1
                print(`{Case}: held at {From}, at {Body.Position} 16 frames after the hold`)
            end
            workspace:SetAttribute("Push", nil)
            Body:Destroy()
            Post:Destroy()
            Other:Destroy()
            Frames(8)
        end
        print(`{Bad} wrong`)
    end,
    Client = function()
        local Tick = workspace:WaitForChild("Tick")
        RunService.PreAnimation:Connect(function()
            Tick:FireServer()
            local Body = workspace:FindFirstChild("Body")
            if Body and workspace:GetAttribute("Push") then Body.AssemblyLinearVelocity = Vector3.new(20, 0, 0) end
        end)
    end,
}
"##;
    for latency in ["1", "4", "6"] {
        let summary = run_pair(&format!("hold-out-of-sight-{latency}"), harness, None, &["--physics", "on", "--latency", latency, "--seconds", "14"]);
        let lines = lines(&summary);
        assert!(lines.iter().any(|line| line == "server print: 0 wrong"), "--latency {latency}: {lines:#?}");
    }
}

/// The same for one that is held, put elsewhere and let go of within a frame, in whichever of its callbacks: its player goes on from there.
#[test]
fn a_hold_within_a_frame_that_moves_its_body_leaves_it_there() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor, Folder = Instance.new("Part"), Instance.new("Folder")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(2048, 1, 2048), Vector3.new(0, -.5, 0), workspace
        Folder.Parent = workspace
        local function Frames(Count) for _ = 1, Count do RunService.Heartbeat:Wait() end end
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        Frames(10)
        Player.Character:PivotTo(CFrame.new(0, 3, 0))
        local Aside = Vector3.new(0, 0, 10)
        local Bad = 0
        for _, Start in { "automatic", "given", "the server's" } do
            for _, How in { "welded aside", "carried", "carried twice" } do
                for _, When in { "PreAnimation PreAnimation", "PreAnimation PreSimulation", "PreAnimation PostSimulation", "PreAnimation Heartbeat", "PreSimulation PreSimulation", "PreSimulation PostSimulation" } do
                    local Body = Instance.new("Part")
                    Body.Name, Body.Size, Body.Position, Body.Parent = "Body", Vector3.one * 2, Vector3.new(-8, 1, 0), workspace
                    Body.CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0, 100, 1)
                    Frames(4)
                    if Start ~= "automatic" then Body:SetNetworkOwner(if Start == "given" then Player else nil) end
                    Frames(70)
                    workspace:SetAttribute("Push", true)
                    Frames(8)
                    local Theirs = Body:GetNetworkOwner() == Player or Start == "the server's"
                    local Post, Weld = Instance.new("Part"), Instance.new("Weld")
                    Post.Anchored, Post.CanCollide, Post.Parent = true, false, Folder
                    local On, Off = unpack(string.split(When, " "))
                    local function Join()
                        Post.CFrame = if How == "welded aside" then Body.CFrame + Aside else Body.CFrame
                        Weld.Part0, Weld.Part1, Weld.Parent = Post, Body, Post
                    end
                    -- (what carries it is there a while before, or comes with it)
                    if How == "carried" then
                        Join()
                        Frames(8)
                    end
                    RunService[On]:Wait()
                    if How ~= "carried" then Join() end
                    if How ~= "welded aside" then Post.CFrame += Aside end
                    if Off ~= On then RunService[Off]:Wait() end
                    local From, Least = Body.Position, math.huge
                    Weld:Destroy()
                    for _ = 1, 24 do
                        Frames(1)
                        Least = math.min(Least, Body.Position.Z)
                    end
                    if not Theirs or From.Z < 9.5 or Least < 9.5 then
                        Bad += 1
                        print(`{Start}, {How}, {When}: the player's {Theirs}, held at {From}, then as far back as {Least}`)
                    end
                    workspace:SetAttribute("Push", nil)
                    Body:Destroy()
                    Folder:ClearAllChildren()
                    Frames(8)
                end
            end
        end
        print(`{Bad} wrong`)
    end,
    Client = function()
        RunService.PreAnimation:Connect(function()
            local Body = workspace:FindFirstChild("Body")
            if Body and workspace:GetAttribute("Push") then Body.AssemblyLinearVelocity = Vector3.new(6, 0, 0) end
        end)
    end,
}
"##;
    for latency in ["1", "4"] {
        let summary = run_pair(&format!("short-hold-moves-body-{latency}"), harness, None, &["--physics", "on", "--latency", latency, "--seconds", "120"]);
        let lines = lines(&summary);
        assert!(lines.iter().any(|line| line == "server print: 0 wrong"), "--latency {latency}: {lines:#?}");
    }
}

/// A part that a script moves in the frame in which it goes from the server to a player stays where that put it, whichever comes first and
/// whether a script gives it to them or automatic ownership does: its new owner doesn't go on from where their client has it.
#[test]
fn a_part_moved_in_the_frame_it_goes_to_a_player_stays_there() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(2048, 1, 2048), Vector3.new(0, -.5, 0), workspace
        local function Frames(Count) for _ = 1, Count do RunService.Heartbeat:Wait() end end
        local ACTS = {
            move = function(Body) Body.CFrame += Vector3.new(0, 0, 10) end,
            anchor = function(Body) Body.Anchored = true end,
            loosen = function(Body) Body.Anchored = false end,
            automatic = function(Body) Body:SetNetworkOwnershipAuto() end,
            give = function(Body) Body:SetNetworkOwner(Player) end,
        }
        local Bad = 0
        -- (whether any player has a body or not)
        for Index, Case in { "move, give", "give, move", "move, give", "give, move" } do
            if Index == 3 then
                Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
                Frames(40)
            end
            local Far = Instance.new("Part")
            Far.Position, Far.Parent = Vector3.new(400, .5, 0), workspace
            Frames(20)
            local Server = Far:GetNetworkOwner() == nil
            for _, Act in string.split(Case, ", ") do ACTS[Act](Far) end
            Frames(20)
            if not Server or Far:GetNetworkOwner() ~= Player or Far.Position.Z < 9.5 then
                Bad += 1
                print(`400 studs away, {Index}, {Case}: the server's before {Server}, the player's {Far:GetNetworkOwner() == Player}, back at {Far.Position.Z}`)
            end
            Far:Destroy()
            Frames(4)
        end
        for _, Slots in { "PreAnimation Heartbeat", "PreAnimation PostSimulation", "PostSimulation Heartbeat", "PostSimulation PostSimulation", "Heartbeat Heartbeat" } do
            local First, Rest = unpack(string.split(Slots, " "))
            for _, Case in { "move, anchor, loosen", "anchor, move, loosen", "anchor, loosen, move", "automatic, move", "move, automatic", "give, move", "move, give" } do
                local Body = Instance.new("Part")
                Body.Position, Body.Parent = Vector3.new(8, .5, 0), workspace
                Body:SetNetworkOwner(nil)
                Frames(20)
                Body.AssemblyLinearVelocity = Vector3.new(3, 0, 0)
                Frames(1)
                RunService[First]:Wait()
                for Index, Act in string.split(Case, ", ") do
                    if Index == 2 and Rest ~= First then RunService[Rest]:Wait() end
                    ACTS[Act](Body)
                end
                local Least = Body.Position.Z
                for _ = 1, 20 do
                    Frames(1)
                    Least = math.min(Least, Body.Position.Z)
                end
                if Body:GetNetworkOwner() ~= Player or Least < 9.5 then
                    Bad += 1
                    print(`{Slots}, {Case}: the player's {Body:GetNetworkOwner() == Player}, as far back as {Least}`)
                end
                Body:Destroy()
                Frames(4)
            end
        end
        print(`{Bad} wrong`)
    end,
    Client = function() end,
}
"##;
    for latency in ["1", "4"] {
        let summary = run_pair(&format!("moved-as-given-{latency}"), harness, None, &["--physics", "on", "--latency", latency, "--seconds", "34"]);
        let lines = lines(&summary);
        assert!(lines.iter().any(|line| line == "server print: 0 wrong"), "--latency {latency}: {lines:#?}");
    }
}

/// A part that its hold itself puts elsewhere, or that was put elsewhere while its client didn't see it held, stays there however short the
/// client sees the hold and however long messages take: no pose from before puts it back.
#[test]
fn a_hold_that_moves_its_body_leaves_it_there() {
    let harness = r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor, Camera, Folder = Instance.new("Part"), Instance.new("Camera"), Instance.new("Folder")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(2048, 1, 2048), Vector3.new(0, -.5, 0), workspace
        Camera.Parent, Folder.Parent = workspace, workspace
        local function Frames(Count) for _ = 1, Count do RunService.Heartbeat:Wait() end end
        local function Hold(Class, At, Parent, Body)
            local Post, Joint = Instance.new("Part"), Instance.new(Class)
            Post.CFrame, Post.Anchored, Post.CanCollide, Post.Parent = At, true, false, Parent
            Joint.Part0, Joint.Part1, Joint.Parent = Post, Body, Post
            return Joint
        end
        local Aside = Vector3.new(0, 0, 10)
        local Bad = 0
        for _, How in { "Weld", "Motor6D", "switched on", "hidden, moved, shown", "hidden, moved, another shown", "hidden, moved, anchored" } do
            for _, Length in { 1, 3, 12 } do
                local Body, Joint = Instance.new("Part"), nil
                Body.Name, Body.Size, Body.Position, Body.Parent = "Body", Vector3.one * 2, Vector3.yAxis, workspace
                Body.CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0, 100, 1)
                Body:SetNetworkOwner(Player)
                Frames(16)
                workspace:SetAttribute("Push", true)
                Frames(8)
                if How == "Weld" or How == "Motor6D" then
                    Joint = Hold(How, Body.CFrame + Aside, Folder, Body)
                elseif How == "switched on" then
                    Joint = Hold("Weld", Body.CFrame + Aside, Folder, nil)
                    Joint.Enabled, Joint.Part1 = false, Body
                    Frames(3)
                    Joint.Enabled = true
                else
                    Joint = Hold("Weld", Body.CFrame, Camera, Body)
                    Frames(8)
                    Joint.Part0.CFrame += Aside
                    Frames(4)
                    if How == "hidden, moved, shown" then
                        Joint.Part0.Parent = Folder
                    elseif How == "hidden, moved, anchored" then
                        Body.Anchored = true
                    else
                        local Hidden = Joint
                        Joint = Hold("Weld", Hidden.Part0.CFrame, Folder, Body)
                        Hidden:Destroy()
                    end
                end
                Frames(Length)
                local From, Least = Body.Position, math.huge
                Joint:Destroy()
                Body.Anchored = false
                for _ = 1, 24 do
                    Frames(1)
                    Least = math.min(Least, Body.Position.Z)
                end
                if From.Z < 9.5 or Least < 9.5 then
                    Bad += 1
                    print(`{How} for {Length} frames: held at {From}, then as far back as {Least}`)
                end
                workspace:SetAttribute("Push", nil)
                Body:Destroy()
                Folder:ClearAllChildren()
                Camera:ClearAllChildren()
                Frames(8)
            end
        end
        print(`{Bad} wrong`)
    end,
    Client = function()
        RunService.PreAnimation:Connect(function()
            local Body = workspace:FindFirstChild("Body")
            if Body and workspace:GetAttribute("Push") then Body.AssemblyLinearVelocity = Vector3.new(20, 0, 0) end
        end)
    end,
}
"##;
    for latency in ["1", "4", "6"] {
        let summary = run_pair(&format!("hold-moves-body-{latency}"), harness, None, &["--physics", "on", "--latency", latency, "--seconds", "24"]);
        let lines = lines(&summary);
        assert!(lines.iter().any(|line| line == "server print: 0 wrong"), "--latency {latency}: {lines:#?}");
    }
}

/// A character the server took stays the server's when a smaller part that a script gave to its player is welded to it, and once that is gone.
/// Not measured in Studio.
#[test]
fn a_given_part_welded_to_a_character_the_server_took_changes_no_owner() {
    let summary = run_pair(
        "given-welded-character",
        r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(1024, 1, 1024), Vector3.new(0, -.5, 0), workspace
        Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
        task.wait(.4)
        local Root, Part, Weld = Player.Character.HumanoidRootPart, Instance.new("Part"), Instance.new("WeldConstraint")
        Part.Size, Part.CFrame, Part.Parent = Vector3.one / 2, Root.CFrame * CFrame.new(0, 0, -2), workspace
        Root:SetNetworkOwner(nil)
        Part:SetNetworkOwner(Player)
        for _ = 1, 5 do RunService.Heartbeat:Wait() end
        local Seen = {}
        local function Look() table.insert(Seen, `{Root:GetNetworkOwner()} {Root:GetNetworkOwnershipAuto()}`) end
        Weld.Part0, Weld.Part1, Weld.Parent = Root, Part, Root
        Look()
        for _ = 1, 5 do RunService.Heartbeat:Wait() end
        Look()
        Weld:Destroy()
        Look()
        for _ = 1, 5 do RunService.Heartbeat:Wait() end
        Look()
        print(table.concat(Seen, ", "))
    end,
    Client = function() end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "4"],
    );
    let lines = lines(&summary);
    assert!(lines.iter().any(|line| line == "server print: nil false, nil false, nil false, nil false"), "{lines:#?}");
}

/// A part a script gave to the player and that is anchored while a hinge joins it to a loose one keeps that owner for as long as the hinge
/// does: once it is switched off, given another attachment or gone, the part is automatic, whether a script sets another part's owner then or
/// not (Studio 0.751: linked_owner.luau; the other attachment isn't measured).
#[test]
fn a_held_part_loses_its_set_owner_with_its_hinge_with_and_without_a_call() {
    let summary = run_pair(
        "held-hinge-owner",
        r##"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        for _, How in { "nothing", "Enabled", "Attachment1", "Attachment0", "Parent", "Attachment", "Destroy" } do
            for _, Call in { false, true } do
                local Part, Beside, Other = Instance.new("Part"), Instance.new("Part"), Instance.new("Part")
                local A, B, C, Hinge = Instance.new("Attachment"), Instance.new("Attachment"), Instance.new("Attachment"), Instance.new("HingeConstraint")
                Part.Position, Beside.Position, Other.Position = Vector3.new(400, 50, 0), Vector3.new(405, 50, 0), Vector3.new(400, 50, 40)
                local Third, D = Instance.new("Part"), Instance.new("Attachment")
                Third.Position, D.Parent, Third.Parent = Vector3.new(400, 50, 5), Third, workspace
                A.Position, B.Position = Vector3.new(2.5, 0, 0), Vector3.new(-2.5, 0, 0)
                A.Parent, B.Parent, C.Parent = Part, Beside, Part
                Part.Parent, Beside.Parent, Other.Parent = workspace, workspace, workspace
                Hinge.Attachment0, Hinge.Attachment1, Hinge.Parent = A, B, Part
                Part:SetNetworkOwner(Player)
                for _ = 1, 5 do RunService.Heartbeat:Wait() end
                Part.Anchored = true
                for _ = 1, 5 do RunService.Heartbeat:Wait() end
                if How == "Enabled" then Hinge.Enabled = false elseif How == "Attachment1" then Hinge.Attachment1 = C elseif How == "Destroy" then Hinge:Destroy() end
                if How == "Attachment0" then Hinge.Attachment0 = D elseif How == "Parent" then A.Parent = Third elseif How == "Attachment" then A:Destroy() end
                if Call then Other:SetNetworkOwner(Player) end
                RunService.PreAnimation:Wait()
                Part.Anchored = false
                print(`{How} {Call}: {Part:GetNetworkOwnershipAuto()}`)
                Part:Destroy()
                Third:Destroy()
                Beside:Destroy()
                Other:Destroy()
            end
        end
    end,
    Client = function() end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "4"],
    );
    let lines = lines(&summary);
    for how in ["nothing", "Enabled", "Attachment1", "Attachment0", "Parent", "Attachment", "Destroy"] {
        for call in ["false", "true"] {
            let wanted = format!("server print: {how} {call}: {}", how != "nothing");
            assert!(lines.contains(&wanted), "not {wanted}: {lines:#?}");
        }
    }
}
