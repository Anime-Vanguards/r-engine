//! Who owns a body, when that changes and where the body ends up, over random orders of what a script can do about it (world/ownership.rs):
//! schedules of holds, releases, grants, writes and moves over the callbacks of neighbouring frames, each made from a seed
//! (loopback_ownership_tests/schedules.luau, which says what they hold and what they leave out).

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::launch::Host;
use crate::loopback_tests::{lines, run_pair};
use crate::record::run;

const SCHEDULES: &str = include_str!("loopback_ownership_tests/schedules.luau");
/// Schedules one session runs, one after the other
const BATCH: usize = 10;

/// The sessions each schedule runs in, all of which have to agree: on its own, with the owners read in every callback, and with that and
/// what the schedule does to other parts
#[derive(Clone, Copy, PartialEq)]
enum With { Nothing, Reads, Calls }
const RUNS: [With; 3] = [With::Nothing, With::Reads, With::Calls];

/// What a session of `seeds` prints without the events of `skip`
fn session(seeds: &[u32], with: With, skip: &[String], clients: usize, latency: &str) -> Vec<String> {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let list = seeds.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
    let left_out = skip.iter().map(|name| format!("{name} = true")).collect::<Vec<_>>().join(", ");
    let harness = format!("local SEEDS, NOISE, READS, SKIP, CLIENTS = {{ {list} }}, {}, {}, {{ {left_out} }}, {clients}\n{SCHEDULES}", with == With::Calls, with != With::Nothing);
    // (one without a character takes longer: the next has it back)
    let seconds = (3 + 2 * seeds.len() + seeds.iter().filter(|&&seed| seed % 8 == 6).count()).to_string();
    let mut extra = vec!["--physics", "on", "--latency", latency, "--seconds", &seconds];
    if clients == 2 {
        extra.extend(["--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#]);
    }
    let summary = run_pair(&format!("ownership-schedules-{}", COUNT.fetch_add(1, Ordering::Relaxed)), &harness, None, &extra);
    let lines = lines(&summary);
    assert!(lines.iter().any(|line| line == "server print: all done"), "{seeds:?} without {skip:?}: {:#?}", lines.iter().filter(|line| !line.contains("print: trace")).collect::<Vec<_>>());
    lines.into_iter().filter_map(|line| line.split_once("print: ").map(|(_, message)| message.to_string())).collect()
}

/// Whose the bodies of schedule `seed` are and where they are, by the side, the body and the frame
fn traces(lines: &[String], seed: u32) -> BTreeMap<(&str, &str), &str> {
    let ours = format!("trace {seed} ");
    let sides = lines.iter().filter_map(|line| line.strip_prefix(&ours)?.split_once(": "));
    sides.flat_map(|(side, seen)| seen.split(';').filter_map(move |entry| entry.split_once('=').map(|(what, value)| ((side, what), value)))).collect()
}

/// What is wrong with schedule `seed` in the sessions of [`RUNS`], each by its kind: a body whose owner or place `differs` once the owners
/// are read or something is done to other parts, one that goes against a recorded `rule`, one that the server has `back` where it was before
/// a script moved it, one that stands `still` though its player pushes it, one that is `apart` on the two sides in the end
fn faults(runs: &[Vec<String>; 3], seed: u32) -> Vec<(&'static str, String)> {
    let mut found = Vec::new();
    for (pair, more) in runs.windows(2).zip(["the owners read", "the rest"]) {
        let with = traces(&pair[1], seed);
        if let Some(((side, what), alone)) = traces(&pair[0], seed).into_iter().find(|(key, alone)| with.get(key) != Some(alone)) {
            found.push(("differs", format!("{side}, {what}: {alone} alone, {} with {more}", with.get(&(side, what)).unwrap_or(&"nothing"))));
        }
    }
    for kind in ["rule", "back", "still", "apart"] {
        let ours = format!("{kind} {seed}: ");
        for line in runs.iter().flatten().filter_map(|line| line.strip_prefix(&ours)) {
            found.push((kind, line.to_string()));
        }
    }
    found
}

/// The last of `seeds`: its schedule without `skip`, and what is wrong with it
fn check(seeds: &[u32], skip: &[String], clients: usize, latency: &str) -> (String, Vec<(&'static str, String)>) {
    let seed = *seeds.last().expect("a schedule");
    let runs = RUNS.map(|with| session(seeds, with, skip, clients, latency));
    let plan = runs[2].iter().find_map(|line| line.strip_prefix(&format!("plan {seed}: "))).expect("the schedule").to_string();
    (plan, faults(&runs, seed))
}

/// The schedule cut down to the events it still goes wrong with in the same way, alone in its session if it does there, else after `before`
fn shrink(before: &[u32], seed: u32, kinds: &[&str], clients: usize, latency: &str) -> String {
    let wrong = |found: &[(&str, String)]| found.iter().any(|(kind, _)| kinds.contains(kind));
    let mut seeds = vec![seed];
    let (mut plan, mut found) = check(&seeds, &[], clients, latency);
    if !wrong(&found) {
        seeds = before.iter().copied().chain([seed]).collect();
        (plan, found) = check(&seeds, &[], clients, latency);
    }
    let mut names: Vec<String> = plan.split(" | ").skip(1).filter_map(|event| event.split(' ').next()).map(str::to_string).collect();
    names.push("reads".to_string());
    let mut skip: Vec<String> = Vec::new();
    loop {
        let left = names.len();
        names.retain(|name| {
            let without: Vec<String> = skip.iter().cloned().chain([name.clone()]).collect();
            let (shorter, still) = check(&seeds, &without, clients, latency);
            if wrong(&still) {
                (plan, found, skip) = (shorter, still, without);
                return false;
            }
            true
        });
        if names.len() == left { break; }
    }
    let reads = if names.iter().any(|name| name == "reads") { ", the owners read in every callback" } else { "" };
    let after = if seeds.len() > 1 { format!(", after the schedules {before:?}") } else { String::new() };
    format!("schedule {seed}, {clients} client(s), --latency {latency}{after}{reads}: {plan}\n{}", found.iter().map(|(kind, text)| format!("    {kind}: {text}\n")).collect::<String>())
}

/// Runs the schedules in sessions side by side and says which go wrong, the first few cut down to their fewest events. Another range is
/// tried with `R_ENGINE_TEST_SCHEDULES=<first seed>:<how many>`.
#[track_caller]
fn hold(seeds: Vec<u32>, clients: usize, latency: &str) {
    let range = std::env::var("R_ENGINE_TEST_SCHEDULES").ok();
    let range = range.as_deref().and_then(|range| range.split_once(':')).map(|(first, count)| (first.parse::<u32>().unwrap(), count.parse::<u32>().unwrap()));
    let seeds = range.map_or(seeds, |(first, count)| (first..first + count).collect());
    let batches: Vec<&[u32]> = seeds.chunks(BATCH).collect();
    let (next, bad) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    let workers = std::thread::available_parallelism().map_or(1, usize::from).min(4).min(batches.len());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(&batch) = batches.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let runs = RUNS.map(|with| session(batch, with, &[], clients, latency));
                    for (index, &seed) in batch.iter().enumerate() {
                        let kinds: Vec<&str> = faults(&runs, seed).into_iter().map(|(kind, _)| kind).collect();
                        if !kinds.is_empty() { bad.lock().unwrap().push((seed, &batch[..index], kinds)); }
                    }
                }
            });
        }
    });
    let mut bad = bad.into_inner().unwrap();
    bad.sort();
    let text: String = bad.iter().take(3).map(|(seed, before, kinds)| shrink(before, *seed, kinds, clients, latency)).collect();
    assert!(bad.is_empty(), "{} of {} schedules go wrong: {:?}\n{text}", bad.len(), seeds.len(), bad.iter().map(|(seed, ..)| seed).collect::<Vec<_>>());
}

/// Neither what is done to another part nor reading the owners changes whose a body is, in any callback, or where it is on either side, but
/// for the place of a character or NPC that the server moves while its client has another `LocalPlayer.Character`, and of a body moved while a
/// part the client doesn't get holds it. The sides have each other body in one place in the end, and the server never has a body back where
/// it was before a script moved it, but for a character moved in the frame it is let go of, anchored or given, or by its
/// Position while it is held, nor does a part stand still that its player pushes. (Nor is a set owner read in every callback otherwise than
/// alone, but for SetNetworkOwnershipAuto on another part, which decides about that one alone.) In a third of the schedules a part is only held, let go, given and left to automatic ownership: it is whose
/// the recordings say while it is loose, but from when one near the player that was the server's is let go or left to automatic ownership
/// until ten frames after they have it, which isn't recorded by the frame.
#[test]
fn calls_about_other_parts_change_no_owner_in_random_orders() {
    // (some that once went wrong, then a range)
    hold([186, 210, 211, 262, 272, 277, 424, 444, 451, 530, 541, 624, 10691, 20232, 50374, 2_000_284].into_iter().chain(1..=65).chain(2_000_001..=2_000_019).chain(3_000_001..=3_000_030).chain([3_000_159, 3_000_494]).collect(), 1, "1");
}

/// The same with messages that take three or five frames more each way
#[test]
fn calls_about_other_parts_change_no_owner_in_random_orders_with_latency() {
    hold([122, 274, 422, 541, 895, 1573, 1973, 2_000_084, 2_000_170, 2_000_186].into_iter().chain(300_001..=300_023).chain(2_000_021..=2_000_027).chain(3_000_031..=3_000_045).collect(), 1, "4");
    hold([422, 1243, 700_906, 2_000_204].into_iter().chain(300_101..=300_128).chain(2_000_031..=2_000_038).chain(3_000_046..=3_000_060).collect(), 1, "6");
}

/// `count` schedules of joints that move a player's part and go again, by hash of `seed`: whether a rope holds what it is joined to first
/// ("roped") and who has the part, then joints to that, to an anchored part and to a larger loose one ("+H", "+P", "+B", and "-H", "-P", "-B" as they
/// go), reads of its place, owners set and left to itself, over the callbacks of one frame or several, and last a joint's `C0` ("~H") or its anchoring.
/// `unread`: over a Heartbeat and the next PreSimulation in turns with few reads, as one schedule at PreAnimation has the parts of all read
fn joint_schedules(seed: u64, count: usize, unread: bool) -> Vec<String> {
    let mut state = seed;
    let mut pick = |from: &[&'static str]| {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        from[((mixed ^ (mixed >> 27)) >> 20) as usize % from.len()]
    };
    let points = ["PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat"];
    (0..count).map(|_| {
        let mut events = vec![pick(&["roped", "roped", "loose"]), pick(&["one", "one", "one", "one", "nobody"]), if unread { "Heartbeat" } else { pick(&points) }];
        let (mut at, whats) = (0, if unread { ["joint", "joint", "joint", "joint", "read", "point", "point", "nobody", "one", "two", "auto", "larger"] } else { ["joint", "joint", "joint", "read", "read", "point", "nobody", "one", "one", "two", "auto", "larger"] });
        let mut joined = Vec::new();
        for _ in 0..pick(&["3", "4", "5", "6", "7", "8", "9", "10"]).parse().expect("a number") {
            match pick(&whats) {
                // (main has one that a script read below it elsewhere on the clients once it is gone)
                "larger" => events.extend(["+B", pick(&["one", "two", "nobody", "-B +B"]), "-B"]),
                "joint" => {
                    let (made, gone) = pick(&["+H -H", "+P -P"]).split_once(' ').expect("two");
                    if let Some(at) = joined.iter().position(|&other| other == gone) { events.push(joined.remove(at)) } else { events.push(made); joined.push(gone) }
                }
                "point" if unread => {
                    at += 1;
                    events.push(["Heartbeat", "PreSimulation"][at % 2]);
                }
                "point" => events.push(pick(&points)),
                other => events.push(other),
            }
        }
        if pick(&["gone", "gone", "gone", "stays"]) == "gone" { events.append(&mut joined); }
        // (what comes last stays: main has one whose joint goes with the `C0` just written elsewhere on the clients too)
        match pick(&["nothing", "nothing", "larger", "turned", "anchored"]) {
            // (and main has one that got another owner in the same callback where that one's client had it)
            "larger" if !events.iter().any(|event| ["two", "nobody", "auto"].contains(event)) => events.push("+B"),
            "turned" if joined.contains(&"-H") => events.push("~H"),
            "anchored" => events.push("anchored"),
            _ => {}
        }
        events.join(" ")
    }).collect()
}

/// A player's moving part that joints take elsewhere, whatever comes in between, is in the end where a script read it, on the server and with
/// both players, and nothing stays noted of it. (Left out is what main has elsewhere too, without a constraint: a part read below a larger loose
/// one, or where a `C0` just written put it, whose joint then goes.)
#[test]
fn a_part_that_joints_take_elsewhere_ends_where_it_was_read_in_random_orders() {
    for (latency, seed) in [("1", 1), ("6", 1), ("1", 2), ("6", 2), ("1", 3), ("6", 3), ("1", 4), ("6", 4)] {
        let schedules = joint_schedules(seed, 200, seed > 2);
        let harness = format!("local SCHEDULES = {{ {} }}\n{}", schedules.iter().map(|events| format!("{events:?}")).collect::<Vec<_>>().join(", "), r#"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local function At(Part) return string.format("%.1f %.1f", Part.Position.X - Part:GetAttribute("Index") * 30, Part.Position.Y) end
return {
    Server = function()
        Players.CharacterAutoLoads, workspace.Gravity = false, 0
        while #Players:GetPlayers() < 2 do Players.PlayerAdded:Wait() end
        local One, Two, All = Players:GetPlayerByUserId(41), Players:GetPlayerByUserId(93), {}
        for Index, Events in SCHEDULES do
            local function Part(Name, Size, X, Y, Anchored)
                local Made = Instance.new("Part")
                Made.Name, Made.Size, Made.Position, Made.Anchored, Made.CanCollide, Made.CanTouch = Name, Size, Vector3.new(Index * 30 + X, Y, 0), Anchored, false, false
                Made:SetAttribute("Index", Index)
                Made.Parent = workspace
                return Made
            end
            local It = { Pin = Part("Pin", Vector3.one, 0, 140, true), H = Part("Held", Vector3.new(3, 1, 3), 0, 100, false), P = Part("Post", Vector3.one, 0, 40, true), B = Part("Larger", Vector3.one * 9, 0, 70, false) }
            It.Large, It.Events = Part("Large", Vector3.new(4, 5, 2), 10, 100, false), string.split(Events, " ")
            if It.Events[1] == "roped" then
                local Rope = Instance.new("RopeConstraint")
                Rope.Attachment0, Rope.Attachment1, Rope.Length, Rope.Parent = Instance.new("Attachment", It.Pin), Instance.new("Attachment", It.H), 1000, It.Pin
            end
            All[Index] = It
        end
        for _ = 1, 10 do RunService.Heartbeat:Wait() end
        for _, It in All do
            It.Large:SetNetworkOwner(if It.Events[2] == "one" then One else nil)
            It.H:SetNetworkOwner(One)
            It.B:SetNetworkOwner(One)
        end
        for _ = 1, 30 do RunService.Heartbeat:Wait() end
        local Left = #All
        for Index, It in All do
            task.spawn(function()
                local Large = It.Large
                for Place, Event in It.Events do
                    local Kind, To = Event:sub(1, 1), Event:sub(2)
                    if Place <= 2 then
                        continue
                    elseif Kind == "+" then
                        local Weld = Instance.new("Weld")
                        Weld.C0, Weld.Part0, Weld.Part1, Weld.Parent = CFrame.new(0, 7, 0), It[To], Large, It[To]
                        It[Event] = Weld
                    elseif Kind == "-" then
                        It["+" .. To]:Destroy()
                    elseif Kind == "~" then
                        It["+" .. To].C0 *= CFrame.new(0, 2, 0)
                    elseif Event == "anchored" then
                        Large.Anchored = true
                    elseif Event == "read" then
                        local _ = Large.Position
                    elseif Event == "auto" then
                        pcall(Large.SetNetworkOwnershipAuto, Large)
                    elseif Event == "nobody" or Event == "one" or Event == "two" then
                        pcall(Large.SetNetworkOwner, Large, if Event == "one" then One elseif Event == "two" then Two else nil)
                    else
                        RunService[Event]:Wait()
                    end
                end
                local Read = At(Large)
                for _ = 1, 35 do RunService.Heartbeat:Wait() end
                print(Index, "read", Read, "server", At(Large))
                Left -= 1
            end)
        end
        while Left > 0 do RunService.Heartbeat:Wait() end
        for _ = 1, 10 do RunService.Heartbeat:Wait() end
        workspace:SetAttribute("Done", true)
        for _ = 1, 10 do RunService.Heartbeat:Wait() end
    end,
    Client = function()
        local Mine, All = Players.LocalPlayer.UserId, {}
        workspace.ChildAdded:Connect(function(Made) if Made.Name == "Large" then table.insert(All, Made) end end)
        workspace:GetAttributeChangedSignal("Done"):Connect(function()
            for _, Made in All do print(Made:GetAttribute("Index"), "player", Mine, At(Made)) end
        end)
        while true do
            for _, Made in All do
                if Mine == 41 and Made.AssemblyLinearVelocity.Z < 5 then Made.AssemblyLinearVelocity = Vector3.new(0, 0, 10) end
            end
            RunService.Heartbeat:Wait()
        end
    end,
}
"#);
        let directory = crate::test_harness::scratch(&format!("joint-schedules-{seed}-{latency}"));
        let (file, empty) = (directory.join("joints.luau"), directory.join("empty"));
        std::fs::write(&file, harness).unwrap();
        std::fs::create_dir_all(&empty).unwrap();
        let words: Vec<String> = [
            "--harness", &file.to_string_lossy(), "--roots", &empty.to_string_lossy(), "--run-context", "loopback", "--physics", "on", "--seconds", "3.5",
            "--latency", latency, "--client-profile", r#"[{"identity":{"userId":41}},{"identity":{"userId":93}}]"#,
        ].map(str::to_string).into();
        let (done, pair) = run::execute(&run::parse(&words, false).unwrap(), &Host::default(), false).unwrap();
        let lines = lines(&done.summary);
        let places = |start: &str| -> Option<Vec<Vec<f64>>> {
            let line = lines.iter().find_map(|line| line.split_once("print: ")?.1.strip_prefix(start))?;
            Some(line.split(" server ").map(|place| place.split(' ').map(|number| number.parse().expect("a number")).collect()).collect())
        };
        let mut wrong = Vec::new();
        for (index, events) in schedules.iter().enumerate().map(|(index, events)| (index + 1, events)) {
            let found = [format!("{index} read "), format!("{index} player 41 "), format!("{index} player 93 ")].map(|start| places(&start).unwrap_or_else(|| panic!("no {start}in {lines:#?}"))).concat();
            if found.iter().any(|place| place.iter().zip(&found[0]).any(|(a, b)| (a - b).abs() > 0.3)) { wrong.push((events, found)); }
        }
        assert!(wrong.is_empty(), "latency {latency}, seed {seed}: read, and then on the server and with each player: {wrong:#?}");
        let state = pair.engine.state.borrow();
        assert!(state.ownership.stood.is_empty(), "latency {latency}, seed {seed}: {} parts noted", state.ownership.stood.len());
    }
}

/// Parts that a player has, or nobody, and that joints take elsewhere are made and destroyed in one frame, and noted no longer than it lasts
#[test]
fn nothing_stays_noted_of_parts_that_joints_moved_and_that_are_gone() {
    let harness = r#"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads, workspace.Gravity = false, 0
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local function Part(Size, Anchored)
            local Made = Instance.new("Part")
            Made.Size, Made.Anchored, Made.CanCollide, Made.Parent = Size, Anchored, false, workspace
            return Made
        end
        local Pin, Held, Rope = Part(Vector3.one, true), Part(Vector3.one, false), Instance.new("RopeConstraint")
        Rope.Attachment0, Rope.Attachment1, Rope.Parent = Instance.new("Attachment", Pin), Instance.new("Attachment", Held), Pin
        for Frame = 1, 10 do
            for Index = 1, 100 do
                local Large, Weld = Part(Vector3.one * 4, false), Instance.new("Weld")
                if Index % 2 == 0 then Large:SetNetworkOwner(Player) end
                Weld.C0, Weld.Part0, Weld.Part1, Weld.Parent = CFrame.new(0, 7, 0), Held, Large, Held
                if Index % 3 == 0 then assert(Large.Position.Y > 5) end
                if Index % 4 < 2 then Weld:Destroy() Large:Destroy() else Large:Destroy() Weld:Destroy() end
            end
            RunService.Heartbeat:Wait()
        end
        for _ = 1, 3 do RunService.Heartbeat:Wait() end
        print("done")
    end,
    Client = function() end,
}
"#;
    let directory = crate::test_harness::scratch("joints-gone");
    let (file, empty) = (directory.join("gone.luau"), directory.join("empty"));
    std::fs::write(&file, harness).unwrap();
    std::fs::create_dir_all(&empty).unwrap();
    let words: Vec<String> = ["--harness", &file.to_string_lossy(), "--roots", &empty.to_string_lossy(), "--run-context", "loopback", "--physics", "on", "--seconds", "1"].map(str::to_string).into();
    let (done, pair) = run::execute(&run::parse(&words, false).unwrap(), &Host::default(), false).unwrap();
    assert!(lines(&done.summary).iter().any(|line| line == "server print: done"), "{:#?}", lines(&done.summary));
    let state = pair.engine.state.borrow();
    assert!(state.ownership.stood.is_empty() && state.ownership.corrections.is_empty(), "{} noted, {} corrections", state.ownership.stood.len(), state.ownership.corrections.len());
}

/// How many bodies the players have, held or loose, is nothing to a script's writes to other parts, nor to a frame that they end: anchored
/// platforms moved every frame, one of which holds a player's part, and folders put elsewhere take the same work beside 20 bodies as beside 200.
/// Nor is it anything to the speed written to the motors of a car how many parts that has. A part held and let go in turn, with another shown
/// to clients and hidden from them, has a frame's end go through the bodies once, without a look at what the client has of each held one
#[test]
fn writes_to_other_parts_go_through_no_body() {
    let work = |bodies: usize, car: usize, does: &str| {
        let harness = format!("local BODIES, CAR, DOES = {bodies}, {car}, '{does}'\n{}", r#"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads = false
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local function Make(Position, Anchored)
            local Part = Instance.new("Part")
            Part.Anchored, Part.Position, Part.Parent = Anchored, Position, workspace
            return Part
        end
        local Own = {}
        for Index = 1, BODIES do
            Own[Index] = Make(Vector3.new(Index * 6, .5, 0), false)
            Own[Index]:SetNetworkOwner(Player)
        end
        local Toggled = Make(Vector3.new(-6, .5, 0), false)
        Toggled:SetNetworkOwner(Player)
        local Platforms, Folder, Camera = {}, Instance.new("Folder"), Instance.new("Camera")
        Folder.Parent, Camera.Parent = workspace, workspace
        for Index = 1, 10 do Platforms[Index] = Make(Vector3.new(Index * 6, 20, 40), true) end
        local Floor = Make(Vector3.new(600, -.5, 0), true)
        Floor.Size = Vector3.new(2048, 1, 16)
        local Chassis, Motors = Make(Vector3.new(0, 8, -40), false), {}
        Chassis:SetNetworkOwner(nil)
        for _ = 1, CAR do
            local Part, Weld = Make(Chassis.Position, false), Instance.new("Weld")
            Part.CanCollide, Part.Massless = false, true
            Weld.Part0, Weld.Part1, Weld.Parent = Chassis, Part, Part
        end
        for Index = 1, 4 do
            local Wheel, Motor = Make(Chassis.Position + Vector3.new(Index * 4 - 10, -2, 0), false), Instance.new("HingeConstraint")
            Motor.Attachment0, Motor.Attachment1, Motor.Parent = Instance.new("Attachment", Chassis), Instance.new("Attachment", Wheel), Chassis
            Motor.Attachment0.Position = Wheel.Position - Chassis.Position
            Motors[Index] = Motor
        end
        for _ = 1, 20 do RunService.Heartbeat:Wait() end
        for Index = 2, BODIES, 2 do Own[Index].Anchored = true end
        local Weld = Instance.new("Weld")
        Weld.Part0, Weld.Part1, Weld.Parent = Platforms[1], Own[1], Platforms[1]
        for _ = 1, 20 do RunService.Heartbeat:Wait() end
        for Frame = 1, 40 do
            if DOES == "toggles" then
                Toggled.Anchored = Frame % 2 == 1
                Platforms[10].Parent = if Frame % 2 == 0 then workspace else Camera
            elseif DOES == "writes" then
                for _, Platform in Platforms do Platform.CFrame += Vector3.zAxis end
                for _, Motor in Motors do Motor.AngularVelocity, Motor.MotorMaxTorque = Frame, 1000 + Frame end
                Folder.Parent = if Frame % 2 == 0 then workspace else game:GetService("ServerStorage")
            end
            RunService.Heartbeat:Wait()
        end
        print("done", Own[1]:IsDescendantOf(workspace), Own[2].Anchored)
    end,
    Client = function() end,
}
"#);
        let steps = crate::world::joints::steps;
        let before = steps();
        let summary = run_pair(&format!("work-beside-{bodies}-{car}-{does}"), &harness, None, &["--physics", "on", "--seconds", "3"]);
        assert!(lines(&summary).iter().any(|line| line == "server print: done true true"), "{:#?}", lines(&summary));
        steps() - before
    };
    let [few, many, big] = [(20, 1), (200, 1), (200, 150)].map(|(bodies, car)| {
        let idle = work(bodies, car, "nothing");
        (work(bodies, car, "writes") - idle, idle)
    });
    let toggles = [(20, few.1), (200, many.1)].map(|(bodies, idle)| work(bodies, 1, "toggles") - idle);
    // (what is counted: every update goes through the bodies)
    assert!(many.1 > few.1 + 180 * 40, "{few:?} {many:?}");
    assert!(many.0 <= few.0 + 20, "{} more steps for the writes beside 20 bodies, {} beside 200", few.0, many.0);
    // (fewer parts than the players have bodies: a walk would go through whichever are fewer)
    assert!(big.0 <= many.0 + 20, "{} more steps for the writes to a car of 6 parts, {} to one of 155", many.0, big.0);
    // (180 more bodies, 90 of them held, in 40 frames)
    assert!(toggles[1] <= toggles[0] + (180 + 90) * 40 + 500, "{toggles:?} more steps for a part held and let go beside 20 bodies and beside 200");
}

/// A part with a set owner that hangs on an anchored one keeps it only as long as its mechanism has another assembly. However the last of that
/// one goes, the owner goes with it at once: let go of in the same callback or a frame later, the part is automatic, and the server's once
/// automatic ownership has decided. (The part is A, which hangs on P. Its mechanism is O, on a rope, or B, which hangs on P too and has O)
#[test]
fn a_set_owner_goes_with_the_last_of_its_mechanism_however_that_goes() {
    let harness = r#"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads, workspace.Gravity = false, 0
        local Player, X = Players:GetPlayers()[1] or Players.PlayerAdded:Wait(), 0
        local function Frames(Count) for _ = 1, Count do RunService.Heartbeat:Wait() end end
        local function Weld(Part0, Part1)
            local It = Instance.new("WeldConstraint")
            It.Part0, It.Part1, It.Parent = Part0, Part1, workspace
            return It
        end
        local Ways = {
            {"nothing", "A", function() end},
            {"the other let go later", "B", function() end},
            {"weld destroyed", "B", function(It) It.Weld:Destroy() end},
            {"weld switched off", "B", function(It) It.Weld.Enabled = false end},
            {"weld taken out", "B", function(It) It.Weld.Parent = nil end},
            {"weld without a part", "B", function(It) It.Weld.Part1 = nil end},
            {"part destroyed", "B", function(It) It.B:Destroy() end},
            {"rope destroyed", "A", function(It) It.Rope:Destroy() end},
            {"rope switched off", "A", function(It) It.Rope.Enabled = false end},
            {"rope elsewhere", "A", function(It) It.Rope.Attachment1.Parent = It.P end},
            {"rope elsewhere with what it hangs from", "A", function(It) It.Outer.Parent = It.P end, true},
            {"rope taken out with what it hangs from", "A", function(It) It.Outer.Parent = nil end, true},
            {"other destroyed", "A", function(It) It.Model:Destroy() end},
            {"other on P", "A", function(It) Weld(It.P, It.O) end},
        }
        for _, Way in Ways do
            local Name, Roped, Ends, Inner = table.unpack(Way)
            local Seen = {}
            for Between = 0, 1 do
                X += 100
                local It = {Model = Instance.new("Model")}
                It.Model.Parent = workspace
                for Index, Name in {"P", "A", "B", "O"} do
                    local Part = Instance.new("Part")
                    Part.Anchored, Part.Position, Part.Parent = Name == "P", Vector3.new(X, 100 + Index * 10, 1000), if Name == "O" then It.Model else workspace
                    It[Name] = Part
                end
                It.Rope, It.Outer = Instance.new("RopeConstraint"), Instance.new("Attachment", It.O)
                It.Rope.Attachment0, It.Rope.Attachment1 = Instance.new("Attachment", It[Roped]), if Inner then Instance.new("Attachment", It.Outer) else It.Outer
                It.Rope.Length, It.Rope.Parent = 100, workspace
                It.A:SetNetworkOwner(Player)
                It.B:SetNetworkOwner(Player)
                Frames(1)
                if Roped == "B" then It.Weld = Weld(It.P, It.B) end
                local Holds = Weld(It.P, It.A)
                Frames(5)
                Ends(It)
                Frames(Between)
                Holds:Destroy()
                for _, Count in {0, 1, 30} do
                    Frames(Count)
                    table.insert(Seen, `{if It.A:GetNetworkOwner() == Player then "player" else "server"}{if It.A:GetNetworkOwnershipAuto() then " automatic" else ""}`)
                end
            end
            print(`{Name}: {table.concat(Seen, ", ", 1, 3)}; {table.concat(Seen, ", ", 4)}`)
        end
    end,
    Client = function() end,
}
"#;
    let lines = lines(&run_pair("set-owner-and-mechanism", harness, None, &["--physics", "on", "--seconds", "20"]));
    let automatic = "player automatic, player automatic, server automatic";
    let set = "player, player, player";
    let expected: Vec<String> = [("nothing", set), ("the other let go later", set)].into_iter().chain([
        "weld destroyed", "weld switched off", "weld taken out", "weld without a part", "part destroyed", "rope destroyed", "rope switched off", "rope elsewhere",
        "rope elsewhere with what it hangs from", "rope taken out with what it hangs from",
        "other destroyed", "other on P",
    ].map(|way| (way, automatic))).map(|(way, seen)| format!("server print: {way}: {seen}; {seen}")).collect();
    assert_eq!(lines, expected);
}

/// A part let go of waits for its near player from that frame on, in whatever callback it is let go of, and so does one held still again in
/// between: the pass over the scene's bodies leaves the anchored ones out as they are now, not as they were when the scene took them in.
/// (One made after the simulation is first in the scene a frame later)
#[test]
fn a_part_let_go_waits_for_its_player_from_that_frame_on() {
    let harness = r#"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Root = (Player.Character or Player.CharacterAdded:Wait()):WaitForChild("HumanoidRootPart")
        workspace.Gravity = 0
        Root.Anchored = true
        task.wait(1)
        local function Make(Side, Anchored)
            local Part = Instance.new("Part")
            Part.Size, Part.Anchored, Part.Position, Part.Parent = Vector3.one, Anchored, Root.Position + Vector3.new(Side, 6, 0), workspace
            return Part
        end
        local function Theirs(Part) return Part:GetNetworkOwner() == Player end
        for _, At in {"PreSimulation", "PostSimulation", "Heartbeat"} do
            -- (let go of for good, and for two frames first)
            local Held, Again = Make(-6, true), Make(6, true)
            task.wait(0.5)
            RunService[At]:Wait()
            Held.Anchored, Again.Anchored = false, false
            local Made = Make(0, false)
            local Frames = {}
            for Frame = 1, 30 do
                RunService[At]:Wait()
                if Frame == 2 then Again.Anchored = true end
                for Name, Part in {Held = Held, Made = Made} do
                    if Theirs(Part) then Frames[Name] = Frames[Name] or Frame end
                end
            end
            Again.Anchored = false
            local Back
            for Frame = 1, 30 do
                RunService[At]:Wait()
                if Theirs(Again) then Back = Back or Frame end
            end
            print(At, Frames.Held, Frames.Made, Back)
            Held:Destroy() Again:Destroy() Made:Destroy()
        end
    end,
    Client = function() end,
}
"#;
    let lines = lines(&run_pair("let-go-beside-made", harness, None, &["--physics", "on", "--seconds", "8"]));
    assert_eq!(lines, ["server print: PreSimulation 8 8 8", "server print: PostSimulation 8 9 8", "server print: Heartbeat 8 9 8"]);
}

/// A thousand parts are given owners one by one in one frame with ten times the work of a hundred, not a hundred times, and so are those that
/// hang on one platform anchored and loosened one by one, let go of one by one, or a rope of theirs cut: a call goes through the assembly of its own part and the
/// grants of the bodies it names, a write to a part that hangs through what it can hold or let go of, and a rope through the mechanism it
/// was in, as far as another assembly. (Each of those has another on a second slack rope, so that it keeps its set owner while it hangs. One that hangs elsewhere has one throughout)
#[test]
fn owners_given_one_by_one_in_a_frame_take_work_by_their_number() {
    let work = |parts: usize, does: &str| {
        let harness = format!("local PARTS, DOES, HANGS, ROPED = {parts}, '{does}', {}, {}\n{}", !["loose", "calls"].contains(&does), ["roped", "cut"].contains(&does), r#"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
return {
    Server = function()
        Players.CharacterAutoLoads, workspace.Gravity = false, 0
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Platform, Parts, Ropes = Instance.new("Part"), {}, {}
        Platform.Anchored, Platform.Position, Platform.Parent = true, Vector3.new(0, 20, 0), workspace
        for Index = 1, PARTS do
            local Part = Instance.new("Part")
            Part.Position, Part.Parent = Vector3.new(Index % 32 * 6, 50, Index // 32 * 6), workspace
            Parts[Index] = Part
            if ROPED then
                local Other = Instance.new("Part")
                Other.Position, Other.Parent = Part.Position + Vector3.new(0, 3, 0), workspace
                for _ = 1, 2 do
                    local Rope = Instance.new("RopeConstraint")
                    Rope.Attachment0, Rope.Attachment1 = Instance.new("Attachment", Part), Instance.new("Attachment", Other)
                    Rope.Length, Rope.Parent = 100, Part
                    Ropes[Index] = Rope
                end
            end
        end
        local function Give(Owner) for _, Part in Parts do Part:SetNetworkOwner(Owner) end end
        Give(Player)
        local Elsewhere, Welds = {}, {}
        for Index = 1, 3 do
            local Part = Instance.new("Part")
            Part.Anchored, Part.Position, Part.Parent = Index > 1, Vector3.new(0, 500 + Index * 5, 0), workspace
            Elsewhere[Index] = Part
        end
        Elsewhere[1]:SetNetworkOwner(Player)
        for _ = 1, 5 do RunService.Heartbeat:Wait() end
        local Rope, Weld = Instance.new("RopeConstraint"), Instance.new("WeldConstraint")
        Rope.Attachment0, Rope.Attachment1, Rope.Parent = Instance.new("Attachment", Elsewhere[1]), Instance.new("Attachment", Elsewhere[2]), workspace
        Weld.Part0, Weld.Part1, Weld.Parent = Elsewhere[3], Elsewhere[1], workspace
        if HANGS then
            for Index, Part in Parts do
                local Weld = Instance.new("WeldConstraint")
                Weld.Part0, Weld.Part1, Weld.Parent = Platform, Part, workspace
                Welds[Index] = Weld
            end
        end
        for _ = 1, 5 do RunService.Heartbeat:Wait() end
        if DOES == "calls" then
            Give(nil)
            Give(Player)
            for _, Part in Parts do Part:SetNetworkOwnershipAuto() end
            Give(Player)
        elseif DOES == "anchored" then
            for _, Part in Parts do
                Part.Anchored = true
                Part.Anchored = false
            end
        elseif DOES == "cut" then
            for _, Rope in Ropes do Rope.Enabled = false end
        elseif DOES == "off" then
            for _, Weld in Welds do Weld.Enabled = false end
        elseif DOES == "destroyed" then
            for _, Weld in Welds do Weld:Destroy() end
        end
        if DOES == "gone" or DOES == "off" or DOES == "destroyed" then
            Platform:Destroy()
            for _, Part in Parts do Part.CFrame += Vector3.yAxis end
        end
        for _ = 1, 5 do RunService.Heartbeat:Wait() end
        Platform.CFrame += Vector3.yAxis
        local Theirs = 0
        for _, Part in Parts do
            if Part.Position.Y == (if HANGS then 51 else 50) and (HANGS or Part:GetNetworkOwner() == Player) then Theirs += 1 end
        end
        print("theirs", Theirs)
    end,
    Client = function() end,
}
"#);
        let before = crate::world::joints::steps();
        let lines = lines(&run_pair(&format!("given-one-by-one-{parts}-{does}"), &harness, None, &["--physics", "on", "--seconds", "1"]));
        assert!(lines.contains(&format!("server print: theirs {parts}")), "{does}: {lines:#?}");
        (crate::world::joints::steps() - before) as i64
    };
    for parts in [100, 1000] {
        let more = [("calls", "loose"), ("anchored", "hangs"), ("cut", "roped"), ("off", "gone"), ("destroyed", "gone")].map(|(does, without)| work(parts, does) - work(parts, without));
        let (least, most) = (parts as i64, parts as i64 * 30);
        assert!(more.iter().all(|more| (least..=most).contains(more)), "{more:?} more steps for {parts} parts given an owner, anchored and loosened where they hang, a rope of each cut, and each let go of in two ways, at least {least}, at most {most}");
    }
}

/// What owners add to each change of a platform that many parts hang on, one change for each of them one after another, in a place with as
/// many bodies of each other kind: a few steps, however many there are. Each change is made in four runs, with the owners and without (but for
/// one moving body), and without the change, so the steps that building the place takes and those of the joints themselves don't count. (Not here,
/// as the joints' own work grows there too: a change of the platform itself, which holds or lets go of all of them, and one at a loose part that
/// many others hang on, which can)
#[test]
fn a_change_of_a_crowded_platform_takes_its_owners_a_few_steps() {
    const PARTS: usize = 400;
    let work = |does: &str, mechanism: bool, owners: bool| {
        let harness = format!("local PARTS, DOES, MECHANISM, OWNERS, HANGS = {PARTS}, '{}', {mechanism}, {owners}, {}\n{}", does.trim_start_matches("no "), !["welded", "given"].iter().any(|loose| does.ends_with(loose)), r#"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local function Frames(Count) for _ = 1, Count do RunService.Heartbeat:Wait() end end
local function Part(Index, Y, Anchored)
    local Part = Instance.new("Part")
    Part.Anchored, Part.Position, Part.Parent = Anchored, Vector3.new(Index % 64 * 6, Y, Index // 64 * 6), workspace
    return Part
end
local function Joint(Class, A, B)
    local Joint = Instance.new(Class)
    if Class == "WeldConstraint" then
        Joint.Part0, Joint.Part1 = A, B
    else
        Joint.Attachment0, Joint.Attachment1, Joint.Length = Instance.new("Attachment", A), Instance.new("Attachment", B), 1000
    end
    Joint.Parent = B
    return Joint
end
-- (while anything moves on a side, each change of a joint has that side go through the assembly: in every run one does)
local function Moves()
    local Part = Part(0, 700)
    Part.AssemblyLinearVelocity = Vector3.xAxis
    return Part
end
return {
    Server = function()
        Players.CharacterAutoLoads, workspace.Gravity = false, 0
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local function Give(Part, Owner) if OWNERS then Part:SetNetworkOwner(Owner) end end
        local Platform, Post, Hung, Joints, Automatic = Part(0, 20, true), Part(0, 0, true), {}, {}, {}
        -- (beside it: bodies that a player and the server have, one that a player keeps while it is anchored, and one that keeps its
        -- set owner in a mechanism of its own)
        for Index = 1, PARTS do
            Hung[Index], Automatic[Index] = Part(Index, 50), Part(Index, 200)
            Give(Hung[Index], Player)
            Give(Part(Index, 300), Player)
            Give(Part(Index, 400), nil)
            Give(Automatic[Index], Player)
            local Waits = Part(Index, 500)
            Give(Waits, Player)
            Joint("RopeConstraint", Part(Index, 550, true), Waits)
            Joint("WeldConstraint", Part(Index, 510, true), Waits)
        end
        Moves():SetNetworkOwner(nil)
        Frames(3)
        for _, Part in Automatic do
            if OWNERS then Part:SetNetworkOwnershipAuto() end
            Part.Anchored = true
        end
        if MECHANISM then Joint("RopeConstraint", Post, Platform) end
        if HANGS then for Index, Part in Hung do Joints[Index] = Joint("WeldConstraint", Platform, Part) end end
        Frames(3)
        local Each = {
            welded = function(Index, Part, Back)
                if Back then Joints[Index]:Destroy() else Joints[Index] = Joint("WeldConstraint", Platform, Part) end
            end,
            switched = function(Index, _, Back) Joints[Index].Enabled = Back end,
            roped = function(Index, Part, Back)
                if Back then Joints[-Index].Enabled = false else Joints[-Index] = Joint("RopeConstraint", Post, Part) end
            end,
            anchored = function(_, Part, Back) Part.Anchored = not Back end,
            reparented = function(_, Part, Back) Part.Parent = if Back then workspace else nil end,
            destroyed = function(_, Part, Back) if not Back then Part:Destroy() end end,
            placed = function(_, Part, Back) Part.Position += if Back then -Vector3.yAxis else Vector3.yAxis end,
            given = function(_, Part, Back) Give(Part, if Back then Player else nil) end,
            resized = function(_, Part, Back) Part.Size += if Back then -Vector3.yAxis else Vector3.yAxis end,
        }
        for _, Back in {false, true} do
            if CHANGES then for Index, Part in Hung do Each[DOES](Index, Part, Back) end end
        end
        Frames(3)
        print("done")
    end,
    Client = Moves,
}
"#.replace("CHANGES", if does.starts_with("no ") { "false" } else { "true" }));
        let before = crate::world::joints::steps();
        let lines = lines(&run_pair(&format!("crowded-{}-{mechanism}-{owners}", does.replace(' ', "-")), &harness, None, &["--physics", "on", "--seconds", "1"]));
        assert!(lines.contains(&"server print: done".to_string()), "{does}: {lines:#?}");
        (crate::world::joints::steps() - before) as i64
    };
    let mut steps = Vec::new();
    for mechanism in [false, true] {
        let added = |does: &str| work(does, mechanism, true) - work(does, mechanism, false);
        let (hangs, loose) = (added("no switched"), added("no welded"));
        for does in ["welded", "switched", "roped", "anchored", "reparented", "destroyed", "placed", "given", "resized"] {
            let more = added(does) - if ["welded", "given"].contains(&does) { loose } else { hangs };
            steps.push((does, mechanism, more / PARTS as i64));
        }
    }
    assert!(steps.iter().all(|&(.., more)| more <= 30), "more steps for each part (changed in which way, the platform in a mechanism): {steps:?}");
}

/// What one body of a player adds to changes of parts that all hang on one hub: a few steps for each, however many parts that are. They are let
/// go and anchored again one after another, or given another Size or Name. The body is held beside them from the callback that gave it, so that
/// nothing has been loose (the joints' own work goes through the whole assembly from then on), or is the hub itself.
#[test]
fn a_change_of_resting_parts_takes_an_owner_a_few_steps() {
    let work = |parts: usize, does: &str, owned: bool, changes: bool| {
        let harness = format!("local PARTS, DOES, OWNED, CHANGES = {parts}, '{does}', {owned}, {changes}\n{}", r#"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local function Frames(Count) for _ = 1, Count do RunService.Heartbeat:Wait() end end
local function Part(Index, Y, Anchored)
    local Part = Instance.new("Part")
    Part.Anchored, Part.Position, Part.Parent = Anchored, Vector3.new(Index % 64 * 6, Y, Index // 64 * 6), workspace
    return Part
end
return {
    Server = function()
        Players.CharacterAutoLoads, workspace.Gravity = false, 0
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Loose = DOES == "resized loose"
        local Hub, Beside, Hung = Part(0, 20, not Loose), Part(0, 300, false), {}
        Hub.Size = Vector3.one * 9
        for Index = 1, PARTS do
            Hung[Index] = Part(Index, 50, DOES == "anchored")
            local Weld = Instance.new("WeldConstraint")
            Weld.Part0, Weld.Part1, Weld.Parent = Hub, Hung[Index], Hub
        end
        if OWNED then (if Loose then Hub else Beside):SetNetworkOwner(Player) end
        Beside.Anchored = true
        Frames(5)
        local Root = Hung[1].AssemblyRootPart
        for _, Back in {false, true} do
            if CHANGES then
                for Index, Part in Hung do
                    if DOES == "anchored" then
                        Part.Anchored = Back
                    elseif DOES == "named" then
                        Part.Name = tostring(Back)
                    else
                        Part.Size += if Back then -Vector3.yAxis else Vector3.yAxis
                    end
                end
            end
        end
        Frames(3)
        Beside.Anchored = false
        print(Root == Hub, Hung[1].AssemblyRootPart == Root, not OWNED or (if Loose then Hub else Beside):GetNetworkOwner() == Player)
    end,
    Client = function() end,
}
"#);
        let before = crate::world::joints::steps();
        let lines = lines(&run_pair(&format!("resting-{}-{parts}-{owned}-{changes}", does.replace(' ', "-")), &harness, None, &["--physics", "on", "--seconds", "1"]));
        let root = if does == "anchored" { "server print: false true true" } else { "server print: true true true" };
        assert!(lines.contains(&root.to_string()), "{does}: {lines:#?}");
        (crate::world::joints::steps() - before) as i64
    };
    for does in ["anchored", "named", "resized", "resized loose"] {
        let more = [50, 400].map(|parts| {
            let added = |changes| work(parts, does, true, changes) - work(parts, does, false, changes);
            (added(true) - added(false)) / parts as i64
        });
        assert!(more.iter().all(|&more| more <= 30), "{does}: {more:?} more steps for each part, of 50 and of 400");
    }
}

/// What the owners of other bodies add to a write that links nothing and ends no link, at the hub of a loose assembly of many parts, beside as
/// many bodies a player has: a few steps, however many there are, also after something that has all of them looked at as the frame ends. And so
/// where the hub is held, and its welds or parts go out of the clients' sight one after the other, beside as many held bodies.
/// (As in the grid above each is made in four runs, and something moves in all.)
#[test]
fn a_write_that_links_nothing_takes_others_owners_a_few_steps() {
    const PARTS: usize = 400;
    let work = |does: &str, owners: bool, writes: bool| {
        let harness = format!("local PARTS, DOES, OWNERS, WRITES = {PARTS}, '{does}', {owners}, {writes}\n{}", r#"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local function Frames(Count) for _ = 1, Count do RunService.Heartbeat:Wait() end end
local function Part(Index, Y, Anchored)
    local Part = Instance.new("Part")
    Part.Anchored, Part.Position, Part.Parent = Anchored, Vector3.new(Index % 64 * 6, Y, Index // 64 * 6), workspace
    return Part
end
local function Moves()
    local Part = Part(0, 600)
    Part.AssemblyLinearVelocity = Vector3.xAxis
    return Part
end
return {
    Server = function()
        Players.CharacterAutoLoads, workspace.Gravity = false, 0
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Hub, Hung, Welds, Joints, Other = Part(0, 20), {}, {}, {}, Part(0, 800, true)
        local Held = DOES == "unhung" or DOES == "covered"
        Moves():SetNetworkOwner(nil)
        local Folder, Camera = Instance.new("Folder", workspace), Instance.new("Camera", workspace)
        Hub.Size = Vector3.one * 9
        -- (bodies that their player keeps while they are anchored: what goes out of the clients' sight can let go of such a one)
        local Kept = {Part(0, 700)}
        local Model = Instance.new("Model", workspace)
        Part(0, 900, true).Parent = Model
        for Index = 1, PARTS do
            Hung[Index] = Part(Index, 50)
            local Weld, Loose = Instance.new("WeldConstraint"), Part(Index, 300)
            Weld.Part0, Weld.Part1, Weld.Parent = Hub, Hung[Index], Hub
            Welds[Index] = Weld
            if OWNERS then Loose:SetNetworkOwner(Player) end
            if Held then table.insert(Kept, Loose) end
            local Joint = Instance.new(if DOES == "roped" or DOES == "hidden" then "RopeConstraint" else "WeldConstraint")
            Joints[Index] = Joint
            if DOES == "switched" or DOES == "moved" then
                Joint.Part0, Joint.Parent = Hub, workspace
            elseif Joint:IsA("RopeConstraint") then
                Joint.Attachment0, Joint.Attachment1, Joint.Length = Instance.new("Attachment", Hub), Instance.new("Attachment", Other), 2000
                if DOES == "hidden" then Joint.Parent = workspace end
            end
        end
        if OWNERS then Kept[1]:SetNetworkOwner(Player) end
        Frames(3)
        for _, Part in Kept do
            if OWNERS then Part:SetNetworkOwnershipAuto() end
            Part.Anchored = true
        end
        if Held then
            local Weld = Instance.new("WeldConstraint")
            Weld.Part0, Weld.Part1, Weld.Parent = Other, Hub, Other
        end
        Frames(3)
        local Does = {
            named = function(Joint) Joint.Part0 = Hub end,
            switched = function(Joint) Joint.Enabled = false end,
            moved = function(Joint) Joint.Parent = Folder end,
            roped = function(Joint) Joint.Parent = workspace end,
            hidden = function(Joint) Joint.Parent = Camera end,
            carried = function(_, Part) Part.Parent = Folder end,
            scaled = function(Joint) Joint.Part0 = Hub end,
            unhung = function(_, _, Weld) Weld.Parent = Camera end,
            covered = function(_, Part) Part.Parent = Camera end,
            sized = function(Joint, Part)
                Part.Size += Vector3.yAxis
                Joint.Part0 = Hub
            end,
        }
        if DOES == "scaled" then Model:ScaleTo(2) end
        if WRITES then for Index, Joint in Joints do Does[DOES](Joint, Hung[Index], Welds[Index]) end end
        local Root = if Held then Other else Hub
        print(Hung[1].AssemblyRootPart == Root, Hung[PARTS].AssemblyRootPart == Root)
        Frames(3)
    end,
    Client = Moves,
}
"#);
        let before = crate::world::joints::steps();
        let lines = lines(&run_pair(&format!("links-nothing-{does}-{owners}-{writes}"), &harness, None, &["--physics", "on", "--seconds", "1"]));
        assert!(lines.contains(&"server print: true true".to_string()), "{does}: {lines:#?}");
        (crate::world::joints::steps() - before) as i64
    };
    let more = ["named", "switched", "moved", "roped", "hidden", "carried", "sized", "scaled", "unhung", "covered"].map(|does| {
        let added = |writes| work(does, true, writes) - work(does, false, writes);
        (does, (added(true) - added(false)) / PARTS as i64)
    });
    assert!(more.iter().all(|&(_, more)| more <= 30), "more steps for each write: {more:?}");
}

/// A thousand bodies that a player has are moved and given to them again in one frame, loose or let go of after a hold: each is where it was put
/// last, on both sides, and that takes ten times the work of a hundred, not a hundred times. (Held by a weld to a platform that moves it. Each
/// has another on a slack rope, so that it keeps its set owner while it is held)
#[test]
fn bodies_moved_and_given_again_together_take_work_by_their_number() {
    let work = |bodies: usize, does: &str| {
        let harness = format!("local BODIES, DOES = {bodies}, '{does}'\n{}", r#"
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local function Place(Index, Round) return Vector3.new(Index % 32 * 6, 50 + Index // 32 * 9, Round * 3) end
local ROUNDS = 10
return {
    Server = function()
        Players.CharacterAutoLoads, workspace.Gravity = false, 0
        local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local Own = Instance.new("Folder")
        Own.Name, Own.Parent = "Own", workspace
        local Platforms, Welds = {}, {}
        for Index = 1, BODIES do
            local Part = Instance.new("Part")
            Part.Name, Part.Position, Part.Parent = tostring(Index), Place(Index, 0), Own
            local Other, Rope = Instance.new("Part"), Instance.new("RopeConstraint")
            Other.Position, Other.Parent = Part.Position + Vector3.new(0, 3, 0), workspace
            Rope.Attachment0, Rope.Attachment1 = Instance.new("Attachment", Part), Instance.new("Attachment", Other)
            Rope.Length, Rope.Parent = 100, Part
            local Platform, Weld = Instance.new("Part"), Instance.new("WeldConstraint")
            Platform.Anchored, Platform.Position, Platform.Parent = true, Part.Position - Vector3.new(0, 3, 0), workspace
            Weld.Enabled, Weld.Part0, Weld.Part1, Weld.Parent = false, Platform, Part, workspace
            Platforms[Index], Welds[Index] = Platform, Weld
            Part:SetNetworkOwner(Player)
        end
        local Parts = Own:GetChildren()
        for _ = 1, 20 do RunService.Heartbeat:Wait() end
        for Round = 1, ROUNDS do
            if DOES == "held" then
                for _, Weld in Welds do Weld.Enabled = true end
            end
            for _ = 1, 3 do RunService.Heartbeat:Wait() end
            if DOES == "moved" then
                for Index, Part in Parts do Part.CFrame = CFrame.new(Place(Index, Round)) end
            elseif DOES == "held" then
                for _, Platform in Platforms do Platform.CFrame += Vector3.new(0, 0, 3) end
                for _, Weld in Welds do Weld.Enabled = false end
            end
            RunService.Heartbeat:Wait()
        end
        for _ = 1, 20 do RunService.Heartbeat:Wait() end
        local There, Theirs = 0, 0
        for Index, Part in Parts do
            if (Part.Position - Place(Index, if DOES == "nothing" then 0 else ROUNDS)).Magnitude < .01 then There += 1 end
            if Part:GetNetworkOwner() == Player then Theirs += 1 end
        end
        print("there", There, "theirs", Theirs)
        workspace:SetAttribute("Done", true)
    end,
    Client = function()
        workspace:GetAttributeChangedSignal("Done"):Wait()
        local There = 0
        for _, Part in workspace.Own:GetChildren() do
            if (Part.Position - Place(tonumber(Part.Name), if DOES == "nothing" then 0 else ROUNDS)).Magnitude < .01 then There += 1 end
        end
        print("there", There)
    end,
}
"#);
        let steps = crate::world::joints::steps;
        let before = steps();
        let lines = lines(&run_pair(&format!("given-again-{bodies}-{does}"), &harness, None, &["--physics", "on", "--seconds", "3"]));
        assert!(lines.contains(&format!("server print: there {bodies} theirs {bodies}")) && lines.contains(&format!("client print: there {bodies}")), "{does}: {lines:#?}");
        (steps() - before) as i64
    };
    for bodies in [100, 1000] {
        let idle = work(bodies, "nothing");
        let more = ["moved", "held"].map(|does| work(bodies, does) - idle);
        // (each of the ten rounds goes once through what was moved and what is given again; the other steps of a held body are its weld's)
        let most = [2, 90].map(|each| bodies as i64 * 10 * each);
        let least = bodies as i64 * 10;
        assert!(more[0] >= least && more[0] <= most[0] && more[1] <= most[1], "{more:?} more steps for {bodies} bodies moved ten times, loose and held, at least {least}, at most {most:?}");
    }
}

/// The random orders with two players, half of the grants to the one without a character. (Whether the copies end in one place after a velocity write
/// isn't compared: that of a player who loses the body in that frame can go on for a step.)
#[test]
fn calls_about_other_parts_change_no_owner_in_random_orders_with_two_players() {
    hold([100058, 100117, 100130, 100169, 100268, 100303, 200172].into_iter().chain(100_001..=100_033).collect(), 2, "1");
}
