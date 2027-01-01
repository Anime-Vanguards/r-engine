//! Touches of parts a player owns, in a loopback session with physics (world/physics/events/reports.rs): the owner's client finds
//! them and the server fires them. Each scene runs with the server on the client's thread and on one of its own.

#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use crate::{Emulator, Engine, Options, RunContext, loopback, loopback_tests::{lines, run_pair}, mount::ProjectSpec, record::run, scheduler};

/// What a pair printed whose client steps ahead of its server, the server on the client's thread or on one of its own
#[inline(never)]
fn ahead(name: &str, harness: &str, seconds: u32, threaded: bool) -> Vec<String> {
    let job = crate::env_track::Job::new([("R_ENGINE_LOOPBACK_CLIENT_LATENCY", Some("2")), ("R_ENGINE_LOOPBACK_THREADS", threaded.then_some("1"))]).unwrap();
    let _here = crate::env_track::enter(Some(job));
    let temp = crate::test_temp::Temp::new(name);
    let file = temp.join("data.luau");
    std::fs::write(&file, harness).unwrap();
    let options = Options { mode: "play".into(), run_context: RunContext::Loopback, physics: true, ..Options::default() };
    let spec = ProjectSpec::default();
    let client = if threaded {
        let server = loopback::start_threaded(loopback::ThreadedServer { new_engine: std::sync::Arc::new(Engine::new), setup: Box::new(|_| {}) }, &options, &spec).unwrap();
        let engine = Engine::new(loopback::side_options(&options, loopback::Side::Client)).unwrap();
        loopback::ready_client(&engine);
        let client = Emulator::start(engine, &spec).unwrap();
        loopback::link_threaded(server, &client.lua, &client.engine, loopback::Spec::default()).unwrap();
        client
    } else {
        loopback::start(&Engine::new, &options, &spec, loopback::Spec::default(), &|_, _| {}).unwrap()
    };
    assert_eq!(client.engine.server_threaded(), threaded);
    let calls = run::begin_session(&client.lua, &client.engine, Some(&file), 1.0 / 60.0, 600).unwrap();
    for _ in 0..seconds * 60 {
        scheduler::step(&client.lua, &client.engine, Some(1.0 / 60.0)).unwrap();
    }
    assert_eq!(calls.finish().unwrap(), None);
    let _ = std::fs::remove_file(&file);
    client.engine.state.borrow().output.entries.iter().map(|entry| format!("{} {}: {}", entry.side.unwrap_or("-"), entry.kind, entry.message)).collect()
}

/// What `harness` printed as `r-engine run` plays it, and with the client a frame ahead, where a server on a thread of its own must
/// play as one on the client's
#[inline(never)]
fn everywhere(name: &str, harness: &str, seconds: u32) -> [Vec<String>; 2] {
    let run = lines(&run_pair(name, harness, None, &["--physics", "on", "--seconds", &seconds.to_string()]));
    let (here, threaded) = (ahead(name, harness, seconds, false), ahead(name, harness, seconds, true));
    assert_eq!(here, threaded, "{name}: the server on a thread of its own");
    for lines in [&run, &here] {
        assert!(!lines.iter().any(|line| line.contains(" error: ")), "{name}: {lines:#?}");
    }
    [run, here]
}

#[track_caller]
fn printed(lines: &[String], wanted: &str) {
    assert!(lines.iter().any(|line| line == wanted), "{wanted}: {lines:#?}");
}

/// A client walks its character through an anchored part that does not collide: the server's Touched and TouchEnded fire for each
/// limb as the client's do, one for one, and name the same parts
#[test]
fn a_walking_character_touches_a_part_on_the_server() {
    let runs = everywhere(
        "touch-walk",
        r##"
local Players = game:GetService("Players")
local function Watch(Sensor)
    local Log = {}
    for _, Event in { "Touched", "TouchEnded" } do
        Sensor[Event]:Connect(function(Other) table.insert(Log, `{Event} {Other.Parent.Name} {Other.Name}`) end)
    end
    return Log
end
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Name, Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = "Floor", true, Vector3.new(256, 1, 256), Vector3.new(0, -.5, 0), workspace
        local Sensor = Instance.new("Part")
        Sensor.Name, Sensor.Anchored, Sensor.CanCollide, Sensor.Size, Sensor.Position, Sensor.Parent = "Sensor", true, false, Vector3.new(4, 12, 40), Vector3.new(24, 6, 0), workspace
        local Log = Watch(Sensor)
        local Report = Instance.new("RemoteEvent")
        Report.Name, Report.Parent = "Report", workspace
        Player:LoadCharacter()
        local Theirs = select(2, Report.OnServerEvent:Wait())
        task.wait(.5)
        local Root = Player.Character.HumanoidRootPart
        print("walked past", Root.Position.X > 30, Root:GetNetworkOwner() == Player)
        local Roots, On = {}, {}
        for _, Line in Log do
            local Event, _, Name = table.unpack(Line:split(" "))
            assert((On[Name] == true) == (Event == "TouchEnded"), `out of turn: {Line}`)
            On[Name] = Event == "Touched"
            if Name == "HumanoidRootPart" then table.insert(Roots, Event) end
        end
        print("root", table.concat(Roots, " "))
        print("same", #Log > 0, table.concat(Log, ",") == table.concat(Theirs, ","))
    end,
    Client = function()
        local Me = Players.LocalPlayer
        local Character = Me.Character or Me.CharacterAdded:Wait()
        local Log = Watch(workspace:WaitForChild("Sensor"))
        local Humanoid = Character:WaitForChild("Humanoid")
        task.wait(1)
        Humanoid:MoveTo(Vector3.new(40, 0, 0))
        Humanoid.MoveToFinished:Wait()
        task.wait(.5)
        workspace:WaitForChild("Report"):FireServer(Log)
    end,
}
"##,
        12,
    );
    for lines in &runs {
        printed(lines, "server print: walked past true true");
        printed(lines, "server print: root Touched TouchEnded");
        printed(lines, "server print: same true true");
    }
}

/// A client's Humanoid.Touched fires for its own character as it walks through a part, with every limb that touched it, the
/// HumanoidRootPart too (a Studio 0.751 play test), and never for two parts of the character; the server's fires for the touches the
/// client reports to it (Roblox's Humanoid reference)
#[test]
fn a_walking_characters_humanoid_touched_fires_on_the_client_and_the_server() {
    let runs = everywhere(
        "touch-humanoid",
        r##"
local Players = game:GetService("Players")
local function Watch(Character)
    local Limbs, Own = {}, 0
    Character:WaitForChild("Humanoid").Touched:Connect(function(Other, Limb)
        if Other:IsDescendantOf(Character) then Own += 1 elseif Other.Name == "Sensor" then Limbs[Limb.Name] = true end
    end)
    return Limbs, function() return Own end
end
local function Show(Side, Limbs, Own)
    print(Side, "sensor", next(Limbs) ~= nil, "root", Limbs.HumanoidRootPart == true, "own", Own)
end
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Floor = Instance.new("Part")
        Floor.Name, Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = "Floor", true, Vector3.new(256, 1, 256), Vector3.new(0, -.5, 0), workspace
        local Sensor = Instance.new("Part")
        Sensor.Name, Sensor.Anchored, Sensor.CanCollide, Sensor.Size, Sensor.Position, Sensor.Parent = "Sensor", true, false, Vector3.new(4, 12, 40), Vector3.new(24, 6, 0), workspace
        Sensor.Touched:Connect(function() end)
        local Report = Instance.new("RemoteEvent")
        Report.Name, Report.Parent = "Report", workspace
        Player:LoadCharacter()
        local Limbs, Own = Watch(Player.Character)
        local _, Theirs, TheirOwn = Report.OnServerEvent:Wait()
        task.wait(.5)
        Show("client", Theirs, TheirOwn)
        Show("server", Limbs, Own())
    end,
    Client = function()
        local Me = Players.LocalPlayer
        local Character = Me.Character or Me.CharacterAdded:Wait()
        local Limbs, Own = Watch(Character)
        local Humanoid = Character:WaitForChild("Humanoid")
        task.wait(1)
        Humanoid:MoveTo(Vector3.new(40, 0, 0))
        Humanoid.MoveToFinished:Wait()
        task.wait(.5)
        workspace:WaitForChild("Report"):FireServer(Limbs, Own())
    end,
}
"##,
        12,
    );
    for lines in &runs {
        printed(lines, "server print: client sensor true root true own 0");
        printed(lines, "server print: server sensor true root true own 0");
    }
}

/// A part that changes hands inside a sensor, one whose CanTouch is off, one a server handler destroys, a part only one side has and
/// a pair the server simulates an end of: each touch is told once on the server
#[test]
fn each_touch_of_a_players_part_is_told_once_on_the_server() {
    let runs = everywhere(
        "touch-cases",
        r##"
local Players = game:GetService("Players")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        workspace.Gravity = 0
        local Push = Instance.new("RemoteEvent")
        Push.Name, Push.Parent = "Push", workspace
        local Row = 0
        -- (a sensor and a part beside it, rows apart, whose events go to one log)
        local function Scene(Owner, Free)
            Row += 1
            local Log = {}
            local function Part(Name, X, Size)
                local Made = Instance.new("Part")
                Made.Name, Made.CanCollide, Made.Size, Made.Position = `{Name}{Row}`, false, Size, Vector3.new(X, 2000, Row * 400)
                return Made
            end
            local Sensor, Mover = Part("Sensor", 0, Vector3.new(8, 8, 8)), Part("Mover", -12, Vector3.new(2, 2, 2))
            Sensor.Anchored = not Free
            Sensor.Parent, Mover.Parent = workspace, workspace
            for _, Each in { Sensor, Mover } do
                for _, Event in { "Touched", "TouchEnded" } do
                    Each[Event]:Connect(function(Other) table.insert(Log, `{Each.Name:sub(1, 1)}{if Event == "Touched" then "+" else "-"}{Other.Name:sub(1, 1)}`) end)
                end
            end
            if Free then Sensor:SetNetworkOwner(nil) end
            Mover:SetNetworkOwner(Owner)
            task.wait(.3)
            return Sensor, Mover, Log
        end
        local function Go(Mover, Speed, Seconds)
            if Mover:GetNetworkOwner() then Push:FireClient(Player, Mover, Speed) else Mover.AssemblyLinearVelocity = Vector3.new(Speed, 0, 0) end
            task.wait(Seconds)
        end
        local function Show(Title, Log)
            print(Title, table.concat(Log, " "))
            table.clear(Log)
        end

        local _, Mover, Log = Scene(Player)
        Go(Mover, 40, 1)
        Show("crossed", Log)

        _, Mover, Log = Scene(Player)
        Go(Mover, 24, .5) Go(Mover, 1, .3)
        Show("in", Log)
        Mover:SetNetworkOwner(nil)
        task.wait(.5)
        Show("taken back inside", Log)
        Mover:SetNetworkOwner(Player)
        task.wait(.5)
        Show("given again inside", Log)
        Go(Mover, 40, .6)
        Show("out", Log)

        _, Mover, Log = Scene(nil)
        Go(Mover, 24, .5) Go(Mover, 1, .1)
        Show("the server's in", Log)
        Mover:SetNetworkOwner(Player)
        task.wait(.5)
        Show("given inside", Log)
        Mover:SetNetworkOwner(nil)
        Go(Mover, 40, .6)
        Show("the server's out", Log)

        -- (left while the part changes hands)
        _, Mover, Log = Scene(Player)
        Go(Mover, 24, .5) Go(Mover, 1, .3)
        Mover:SetNetworkOwner(nil)
        Mover.CFrame += Vector3.new(60, 0, 0)
        task.wait(.5)
        Show("moved away as it was taken", Log)

        local Sensor
        Sensor, Mover, Log = Scene(Player)
        Sensor.CanTouch = false
        task.wait(.2)
        Go(Mover, 40, 1)
        Show("CanTouch off", Log)

        Sensor, Mover, Log = Scene(Player)
        Go(Mover, 24, .5) Go(Mover, 1, .3)
        Sensor.CanTouch = false
        task.wait(.2)
        Sensor.CanTouch = true
        task.wait(.2)
        Show("CanTouch off and on inside", Log)

        Sensor, Mover, Log = Scene(Player)
        local Hits = 0
        Sensor.Touched:Connect(function() Hits += 1 Sensor:Destroy() end)
        Go(Mover, 24, .5)
        print("destroyed by its handler", Hits, Sensor.Parent, Log[1], Log[2], #Log <= 3)
        Log = {}
        Go(Mover, 40, .5)
        print("and nothing after", #Log)

        Sensor, Mover, Log = Scene(Player)
        Push:FireClient(Player, Sensor, "destroy")
        task.wait(.2)
        Go(Mover, 40, 1)
        Show("the sensor gone on the client", Log)

        _, Mover, Log = Scene(Player)
        Push:FireClient(Player, Mover, "local sensor")
        task.wait(.2)
        Go(Mover, 40, 1)
        Show("a sensor of the client's own too", Log)

        _, Mover, Log = Scene(Player, true)
        Go(Mover, 40, 1)
        Show("against a part of the server's", Log)

        -- (the first listener comes while they touch)
        Sensor, Mover, Log = Scene(Player)
        Go(Mover, 24, .5) Go(Mover, 1, .3)
        local Late = Instance.new("Part")
        Late.Name, Late.Anchored, Late.CanCollide, Late.Size, Late.Position, Late.Parent = "Late", true, false, Vector3.new(8, 8, 8), Mover.Position, workspace
        task.wait(.2)
        local Once = 0
        Late.Touched:Once(function() Once += 1 end)
        task.wait(.5)
        print("heard late", Once)
        print("done")
    end,
    Client = function()
        local Push = workspace:WaitForChild("Push")
        local Own = 0
        Push.OnClientEvent:Connect(function(Part, What)
            if What == "destroy" then
                Part:Destroy()
            elseif What == "local sensor" then
                local Sensor = Instance.new("Part")
                Sensor.Anchored, Sensor.CanCollide, Sensor.Size, Sensor.Position, Sensor.Parent = true, false, Vector3.new(4, 4, 4), Part.Position + Vector3.new(24, 0, 0), workspace
                Sensor.Touched:Connect(function() Own += 1 print("the client's own sensor", Own) end)
            else
                Part.AssemblyLinearVelocity = Vector3.new(What, 0, 0)
            end
        end)
    end,
}
"##,
        20,
    );
    let each = |wanted: &str| runs.iter().for_each(|lines| printed(lines, wanted));
    for wanted in [
        "crossed S+M M+S S-M M-S",
        "in S+M M+S",
        "taken back inside ",
        "given again inside ",
        "out S-M M-S",
        "the server's in S+M M+S",
        "given inside ",
        "the server's out S-M M-S",
        "moved away as it was taken S+M M+S S-M M-S",
        "CanTouch off ",
        "CanTouch off and on inside S+M M+S S+M",
        "destroyed by its handler 1 nil S+M M+S true",
        "and nothing after 0",
        "the sensor gone on the client ",
        "a sensor of the client's own too S+M M+S S-M M-S",
        "against a part of the server's S+M M+S S-M M-S",
        "heard late 1",
        "done",
    ] {
        each(&format!("server print: {wanted}"));
    }
    for lines in &runs {
        assert_eq!(lines.iter().filter(|line| line.starts_with("client print: the client's own sensor")).count(), 1, "{lines:#?}");
    }
}

/// A part the server holds still by a weld to a part its client doesn't have lies in another part of the same player's, given to them
/// before or after: the touch goes on for the server, and ends once, when the parts are out of each other, held or loose again. One
/// that began meanwhile ends once too (Studio 0.751: tools/parity/probes/loopback/held_touches.luau).
#[test]
fn a_touch_goes_on_while_the_server_holds_one_of_a_players_parts() {
    let runs = everywhere(
        "held-touches",
        r##"
local Players = game:GetService("Players")
local Heartbeat = game:GetService("RunService").Heartbeat
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        workspace.Gravity = 0
        local Push = Instance.new("RemoteEvent")
        Push.Name, Push.Parent = "Push", workspace
        local Row = 0
        local function Go(Mover, Speed)
            Push:FireClient(Player, Mover, Speed)
            task.wait(.5)
        end
        for _, First in { true, false } do
            for _, In in { "loose", "held" } do
                for _, Out in { "held", "loose" } do
                    Row += 1
                    local Log = {}
                    local Mover, Other = Instance.new("Part"), Instance.new("Part")
                    Mover.Size, Mover.Position, Mover.CanCollide, Mover.Parent = Vector3.new(2, 2, 2), Vector3.new(-6, 2000, Row * 400), false, workspace
                    Other.Size, Other.Position, Other.CanCollide, Other.Parent = Vector3.new(4, 4, 4), Vector3.new(0, 2000, Row * 400), false, workspace
                    Other.Touched:Connect(function() table.insert(Log, "+") end)
                    Other.TouchEnded:Connect(function() table.insert(Log, "-") end)
                    for _, Part in if First then { Other, Mover } else { Mover, Other } do
                        Part:SetNetworkOwner(Player)
                        task.wait(.1)
                    end
                    if In == "loose" then Go(Mover, 20) end
                    table.insert(Log, "held")
                    local Box, Anchor, Weld = Instance.new("Camera"), Instance.new("Part"), Instance.new("Weld")
                    Anchor.Anchored, Anchor.CanCollide, Anchor.CanTouch, Anchor.CFrame = true, false, false, Mover.CFrame
                    Weld.Part0, Weld.Part1, Weld.Parent, Anchor.Parent, Box.Parent = Anchor, Mover, Box, Box, workspace
                    task.wait(.3)
                    if In == "held" then Go(Mover, 20) end
                    if Out == "held" then Go(Mover, 20) end
                    table.insert(Log, "loose")
                    -- (no character is near, so its owner is set again)
                    Box:Destroy()
                    Mover:SetNetworkOwner(Player)
                    task.wait(.3)
                    if Out == "loose" then Go(Mover, 20) end
                    print(if First then "given last," else "given first,", "in", In, "out", Out .. ":", table.concat(Log, " "))
                end
            end
        end
        print("done")
    end,
    Client = function()
        workspace:WaitForChild("Push").OnClientEvent:Connect(function(Part, Speed)
            Part.AssemblyLinearVelocity = Vector3.new(Speed, 0, 0)
            local Time = 0
            while Time < .3 do Time += Heartbeat:Wait() end
            Part.AssemblyLinearVelocity = Vector3.zero
        end)
    end,
}
"##,
        20,
    );
    for given in ["given last,", "given first,"] {
        for (way, wanted) in [
            ("in loose out held:", "+ held - loose"),
            ("in loose out loose:", "+ held loose -"),
            ("in held out held:", "held + - loose"),
            ("in held out loose:", "held + loose -"),
        ] {
            runs.iter().for_each(|lines| printed(lines, &format!("server print: {given} {way} {wanted}")));
        }
    }
    runs.iter().for_each(|lines| printed(lines, "server print: done"));
}

/// A touch of two of a player's parts goes on for the server while it holds the one that moved in still, by a weld to a part no client has,
/// and gives the other one to a second player, in either order or at once, whichever the first player got last: it ends once, when that
/// second player moves its part away (Studio 0.751: tools/parity/probes/loopback/held_touches_players.luau).
#[test]
fn a_touch_goes_on_as_one_part_is_held_and_the_other_goes_to_another_player() {
    let summary = run_pair(
        "held-touches-two-players",
        r##"
local Players = game:GetService("Players")
local Heartbeat = game:GetService("RunService").Heartbeat
return {
    Server = function()
        Players.CharacterAutoLoads = false
        while #Players:GetPlayers() < 2 do task.wait() end
        local One, Two = Players:GetPlayerByUserId(41), Players:GetPlayerByUserId(93)
        workspace.Gravity = 0
        local Push = Instance.new("RemoteEvent")
        Push.Name, Push.Parent = "Push", workspace
        local Threads, Row = {}, 0
        for _, Last in { "mover", "sensor" } do
            for _, Does in { "held, given", "given, held", "given held" } do
                Row += 1
                local At = Vector3.new(Row * 40, 2000, 0)
                table.insert(Threads, task.spawn(function()
                    local Log = {}
                    local Mover, Sensor = Instance.new("Part"), Instance.new("Part")
                    Mover.Size, Mover.Position, Mover.CanCollide, Mover.Parent = Vector3.new(2, 2, 2), At - Vector3.new(6, 0, 0), false, workspace
                    Sensor.Size, Sensor.Position, Sensor.CanCollide, Sensor.Parent = Vector3.new(4, 4, 4), At, false, workspace
                    Sensor.Touched:Connect(function() table.insert(Log, "+") end)
                    Sensor.TouchEnded:Connect(function() table.insert(Log, "-") end)
                    for _, Part in if Last == "mover" then { Sensor, Mover } else { Mover, Sensor } do
                        Part:SetNetworkOwner(One)
                        task.wait(.2)
                    end
                    Push:FireClient(One, Mover, Vector3.new(20, 0, 0))
                    task.wait(.6)
                    for _, Step in Does:split(", ") do
                        table.insert(Log, Step)
                        if Step:find("held") then
                            local Box, Anchor, Weld = Instance.new("Camera"), Instance.new("Part"), Instance.new("Weld")
                            Anchor.Anchored, Anchor.CanCollide, Anchor.CanTouch, Anchor.CFrame = true, false, false, Mover.CFrame
                            Weld.Part0, Weld.Part1, Weld.Parent, Anchor.Parent, Box.Parent = Anchor, Mover, Box, Box, workspace
                        end
                        if Step:find("given") then Sensor:SetNetworkOwner(Two) end
                        task.wait(.6)
                    end
                    table.insert(Log, "out")
                    Push:FireClient(Two, Sensor, Vector3.new(0, 40, 0))
                    task.wait(.6)
                    print(`{Last} given last: {table.concat(Log, " ")}`)
                end))
            end
        end
    end,
    Client = function()
        workspace:WaitForChild("Push").OnClientEvent:Connect(function(Part, Velocity)
            Part.AssemblyLinearVelocity = Velocity
            local Time = 0
            while Time < .3 do Time += Heartbeat:Wait() end
            Part.AssemblyLinearVelocity = Vector3.zero
        end)
    end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "6", "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#],
    );
    let lines = lines(&summary);
    for last in ["mover", "sensor"] {
        for does in ["held given", "given held"] {
            printed(&lines, &format!("server print: {last} given last: + {does} out -"));
        }
        assert_eq!(lines.iter().filter(|line| line.contains(&format!("{last} given last: + ")) && line.ends_with(" out -")).count(), 3, "{lines:#?}");
    }
}

/// Two players' parts that meet: one client alone sees it where the other's part rests, both do where both parts move, and the server
/// tells it once either way
#[test]
fn two_players_parts_that_meet_are_told_once() {
    let summary = run_pair(
        "touch-two-players",
        r##"
local Players = game:GetService("Players")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        while #Players:GetPlayers() < 2 do task.wait() end
        workspace.Gravity = 0
        local Push = Instance.new("RemoteEvent")
        Push.Name, Push.Parent = "Push", workspace
        local function Meet(Title, ...)
            local Log, Parts = {}, {}
            for At, Player in Players:GetPlayers() do
                local Part = Instance.new("Part")
                Part.Name, Part.CanCollide, Part.Size, Part.Position, Part.Parent = `P{At}`, false, Vector3.new(4, 4, 4), Vector3.new(At * 24, 2000, 0), workspace
                for _, Event in { "Touched", "TouchEnded" } do
                    Part[Event]:Connect(function(Other) table.insert(Log, `{Part.Name}{if Event == "Touched" then "+" else "-"}{Other.Name}`) end)
                end
                Part:SetNetworkOwner(Player)
                Parts[At] = Part
            end
            task.wait(1.5)
            for At, Player in Players:GetPlayers() do
                local Speed = select(At, ...)
                if Speed ~= 0 then Push:FireClient(Player, Parts[At], Speed) end
            end
            task.wait(2)
            print(Title, Parts[1].Position.X > Parts[2].Position.X, table.concat(Log, " "))
            for _, Part in Parts do Part:Destroy() end
        end
        Meet("the first's moves", 30, 0)
        Meet("the second's moves", 0, -30)
        Meet("both move", 30, -30)
    end,
    Client = function()
        workspace:WaitForChild("Push").OnClientEvent:Connect(function(Part, Speed) Part.AssemblyLinearVelocity = Vector3.new(Speed, 0, 0) end)
    end,
}
"##,
        None,
        &["--physics", "on", "--seconds", "13", "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#],
    );
    let lines = lines(&summary);
    for wanted in ["the first's moves", "the second's moves", "both move"] {
        let line = lines.iter().find_map(|line| line.strip_prefix(&format!("server print: {wanted} "))).unwrap_or_else(|| panic!("{wanted}: {lines:#?}"));
        let mut words: Vec<&str> = line.split(' ').collect();
        words.sort_unstable();
        assert_eq!(words, ["P1+P2", "P1-P2", "P2+P1", "P2-P1", "true"], "{wanted}: {lines:#?}");
    }
}
