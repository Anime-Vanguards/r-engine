//! Service and instance rules measured on a 0.747 playing client and a server (parity package X2): what Instance.new refuses or
//! makes, the services a game script gets, a TextChannelWindow's children, Faces and Axes casts, the Player members rbx-dom lacks,
//! GuiService.CoreGuiNavigationEnabled and VoiceChatInternal.VoiceChatState, Roblox's top bar (TopbarInset, GetInsetArea) and
//! CollectionService:CreateCollection (tools/parity/probes instance_new_refusals, service_access, parent_rules, player_members,
//! gui_members, topbar_inset, inset_area, collection_*). And when a server has ConfigService's testing values and how long their
//! snapshots' signals live (the rest of them: loopback/config_testing_values).

#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::{
    Options,
    client_rules_tests::{play, server},
    test_script::{run_script, start},
};

/// A playing client with Roblox's top bar: a 58 px inset on a 1280 x 720 screen
fn topbar() -> Options {
    let mut options = play();
    options.profile.device.topbar_inset = Some(58.0);
    options.profile.device.viewport = Some((1280.0, 720.0));
    options
}

/// Runs `source` as a script of a new engine to its end, the clock `seconds` on first: the printed lines. A script error fails
/// the test.
#[inline(never)]
fn printed(options: Options, source: &str, seconds: f64) -> Vec<String> {
    let (lua, engine) = start(options);
    run_script(&lua, &engine, source, seconds).iter().filter_map(|line| line.strip_prefix("print: ")).map(str::to_string).collect()
}

/// A client run with no server: Kick of its own player returns nothing and takes away what stands for the connection, its
/// ClientReplicator, at the next frame, looked for before or not; the player, its scripts and frames go on, and what it fires reached
/// nobody before either. Another player is refused as in a session (tools/parity/probes/loopback/own_kick.luau, client_kick.luau).
/// Kick reports itself in an edit run only.
#[test]
fn a_client_without_a_server_kicks_itself_and_goes_on() {
    for look in ["print(#game:GetService('NetworkClient'):GetChildren())", "print(1)"] {
        let lines = printed(
            play(),
            &format!(
                "local Me = game:GetService('Players').LocalPlayer
                {look}
                print(select('#', Me:Kick('bye')), pcall(Me.Kick, Me))
                task.wait()
                print(#game:GetService('NetworkClient'):GetChildren(), Me.Parent, #game:GetService('Players'):GetPlayers())
                print(game:GetService('Stats').Network:FindFirstChild('ServerStatsItem'))
                task.wait(0.5)
                print('on')"
            ),
            1.0,
        );
        assert_eq!(lines, ["1", "0 true", "0 Players 1", "nil", "on"]);
    }
}

const TRY: &str = r#"
local function try(f, ...)
    local ok, result = pcall(f, ...)
    if ok then
        return if typeof(result) == "Instance" then "inst " .. result.ClassName .. "/" .. result.Name else "ok " .. tostring(result)
    end
    return "error " .. tostring(result)
end
"#;

/// A class whose New permit needs a capability a game script lacks is refused naming the first it lacks, three with words of their
/// own; five services are made as plain instances, which go under no instance.
#[test]
fn instance_new_refuses_what_a_game_script_may_not_make_and_makes_five_services() {
    let source = format!(
        "{TRY}\nfor _, Name in {{ 'Breakpoint', 'DebuggerWatch', 'PluginAction', 'AnimationPlayer', 'CSGDictionaryService', 'AuroraScript', 'InternalSyncItem', 'ParabolaAdornment', 'TestService', 'Part' }} do print(Name, try(function() return Instance.new(Name).ClassName end)) end\n\
         local Made = Instance.new('MemoryStoreService') print('made', Made.Parent, try(function() Made.Parent = workspace end))"
    );
    let lines = printed(play(), &source, 0.1);
    assert_eq!(
        lines,
        [
            "Breakpoint error The current thread cannot create 'Breakpoint' (lacking capability RobloxScript)",
            "DebuggerWatch error The current thread cannot create 'DebuggerWatch' (lacking capability LocalUser)",
            "PluginAction error The current thread cannot create 'PluginAction' (lacking capability Plugin)",
            "AnimationPlayer ok AnimationPlayer",
            "CSGDictionaryService error The current thread cannot create 'CSGDictionaryService' (lacking capability RobloxEngine)",
            "AuroraScript error This type can not be instantiated",
            "InternalSyncItem error Internal Permission is required for this feature.",
            "ParabolaAdornment error ParabolaAdornment may only be instantiated by CoreScripts at this time",
            "TestService ok TestService",
            "Part ok Part",
            "made nil error Invalid parent for Service. MemoryStoreService cannot be parented to Workspace .",
        ]
    );
    // (a plugin's code, the edit run context, holds Plugin)
    let edit = printed(Options::default(), &format!("{TRY}\nprint(try(function() return Instance.new('PluginAction').ClassName end))"), 0.1);
    assert_eq!(edit, ["ok PluginAction"]);
}

/// A game script cannot make a Player on a client or a server: refused for WritePlayer before the parent argument is looked at,
/// a copy with Instance.fromExisting too, and Clone answers nil (measured in Roblox 0.747, identity 2 and 4:
/// tools/parity/probes/player_new.luau). The edit run context still makes one (Studio's edit mode is not measured).
#[test]
fn a_game_script_cannot_make_a_player() {
    let refused = "error The current thread cannot create 'Player' (lacking capability WritePlayer)";
    let source = format!(
        "{TRY}\nlocal Players = game:GetService('Players')\n\
         print(try(Instance.new, 'Player'), try(Instance.new, 'Player', Players), try(Instance.new, 'Player', 5), try(Instance.new, 'Player', {{}}), try(Instance.new, 'player'))\n\
         local Me = Players.LocalPlayer\n\
         if Me then print(try(Instance.fromExisting, Me), try(Me.Clone, Me)) end"
    );
    assert_eq!(
        printed(play(), &source, 0.1),
        [format!("{refused} {refused} {refused} {refused} error Unable to create an Instance of type \"player\""), format!("{refused} ok nil")]
    );
    assert_eq!(printed(server(), &source, 0.1), [format!("{refused} {refused} {refused} {refused} error Unable to create an Instance of type \"player\"")]);
    let edit = printed(Options::default(), &format!("{TRY}\nprint(try(function() return Instance.new('Player').ClassName end))"), 0.1);
    assert_eq!(edit, ["ok Player"]);
}

/// Studio 0.751, readonly_properties and parent_rules on both sides.
#[test]
fn terrain_has_no_resizeable_faces() {
    let source = "local faces = workspace.Terrain.ResizeableFaces
        assert(typeof(faces) == 'Faces' and faces == Faces.new() and tostring(faces) == '')
        local part = Instance.new('Part')
        print(tostring(part.ResizeableFaces))
        assert(not pcall(function() part.ResizeableFaces = faces end))";
    for options in [play(), server()] {
        assert_eq!(printed(options, source, 0.0), ["Right, Top, Back, Left, Bottom, Front"]);
    }
}

/// Studio 0.751, readonly_properties on both sides. A standalone server has no joined player.
#[test]
fn studio_play_service_defaults_and_player_counts() {
    let source = "local players = game:GetService('Players')
        print(game:GetService('ContentProvider').BaseUrl, players.PreferredPlayers)
        print(players.NumPlayers, players.numPlayers, #players:GetPlayers())";
    assert_eq!(printed(play(), source, 0.1), ["https://www.roblox.com/ 1", "1 1 1"]);
    assert_eq!(printed(server(), source, 0.1), ["https://www.roblox.com/ 1", "0 0 0"]);
    let live = Options { studio: false, ..server() };
    assert_eq!(printed(live, "print(game:GetService('ContentProvider').BaseUrl == '')", 0.1), ["true"]);
}

/// A game script gets nil for the services Roblox keeps for itself, Studio and plugins (nothing made), finds a client's starting
/// services before any GetService, reads a few GetService makes as "Instance", and is refused the network service its side lacks.
#[test]
fn a_game_script_gets_the_services_a_client_gives_it() {
    let source = format!(
        "{TRY}\nfor _, Name in {{ 'StudioService', 'LoginService', 'LuauExpressionService', 'AccountService' }} do print(Name, try(game.GetService, game, Name), try(game.FindService, game, Name), try(game.FindFirstChildOfClass, game, Name)) end\n\
         print('starting', try(game.FindService, game, 'MarketplaceService'), try(function() return (game :: any).PolicyService end))\n\
         print('index', try(function() return (game :: any).CorePackages end), (string.gsub(try(function() return (game :: any).LoginService end), 'DataModel %S+', 'DataModel')))\n\
         print('named', try(game.GetService, game, 'PackageService'))\n\
         print('network', try(game.GetService, game, 'NetworkServer'), try(game.FindService, game, 'NetworkClient'))"
    );
    let lines = printed(play(), &source, 0.1);
    assert_eq!(
        lines,
        [
            "StudioService ok nil ok nil ok nil",
            "LoginService ok nil ok nil ok nil",
            "LuauExpressionService ok nil ok nil ok nil",
            "AccountService ok nil ok nil ok nil",
            "starting inst MarketplaceService/MarketplaceService inst PolicyService/PolicyService",
            "index ok nil error LoginService is not a valid member of DataModel",
            "named inst PackageService/Instance",
            "network error The current thread cannot create 'NetworkServer' (lacking capability RobloxEngine) inst NetworkClient/NetworkClient",
        ]
    );
    let server = printed(server(), &format!("{TRY}\nprint(try(game.GetService, game, 'NetworkClient'), try(game.FindService, game, 'ClusterPacketCache'), try(game.GetService, game, 'SpawnerService'))"), 0.1);
    assert_eq!(server, ["error The current thread cannot create 'NetworkClient' (lacking capability Plugin) inst ClusterPacketCache/ClusterPacketCache ok nil"]);
    // (a plugin's code keeps them: the edit run context)
    let edit = printed(Options::default(), &format!("{TRY}\nprint(try(game.GetService, game, 'StudioService'))"), 0.1);
    assert_eq!(edit, ["inst StudioService/StudioService"]);
}

/// CoreGui is nil to a playing client's and a server's game script every way it can look (GetService, FindService, an index,
/// FindFirstChildOfClass, GetChildren), and a play run makes none; a plugin's code, the edit run context, gets it.
#[test]
fn coregui_is_nil_to_a_game_script_and_there_for_a_plugin() {
    let source = format!(
        "{TRY}\nlocal Listed = false\nfor _, Each in game:GetChildren() do if Each.ClassName == 'CoreGui' then Listed = true end end\n\
         print(try(game.GetService, game, 'CoreGui'), try(game.FindService, game, 'CoreGui'), try(function() return (game :: any).CoreGui end), try(game.FindFirstChildOfClass, game, 'CoreGui'), Listed)"
    );
    for options in [play(), server()] {
        assert_eq!(printed(options, &source, 0.1), ["ok nil ok nil ok nil ok nil false"]);
    }
    assert_eq!(printed(Options::default(), &source, 0.1), ["inst CoreGui/CoreGui inst CoreGui/CoreGui inst CoreGui/CoreGui inst CoreGui/CoreGui true"]);
}

/// A TextChannelWindow takes scripts and three UI objects as children only; a Faces or an Axes property takes its own type only.
#[test]
fn a_text_channel_window_takes_few_children_and_faces_properties_cast() {
    let source = format!(
        "{TRY}\nlocal W = Instance.new('TextChannelWindow')\n\
         for _, Class in {{ 'Folder', 'UICorner', 'LocalScript', 'Frame' }} do print(Class, try(function() Instance.new(Class).Parent = W end)) end\n\
         local H, A = Instance.new('Handles'), Instance.new('ArcHandles')\n\
         print(try(function() H.Faces = Axes.new(Enum.Axis.X) end), try(function() A.Axes = Faces.new(Enum.NormalId.Top) end), try(function() H.Faces = 5 end), try(function() H.Faces = Faces.new(Enum.NormalId.Top) end), tostring(H.Faces))\n\
         print(try(function() (Instance.new('Part') :: any).ResizeableFaces = 5 end))"
    );
    let lines = printed(play(), &source, 0.1);
    let refusal = "TextChannelWindow only accepts Script, LocalScript, ModuleScript, UICorner, UIAspectRatioConstraint, or UISizeConstraint as children";
    assert_eq!(
        lines,
        [
            format!("Folder error {refusal}"),
            "UICorner ok nil".into(),
            "LocalScript ok nil".into(),
            format!("Frame error {refusal}"),
            "error Unable to assign property Faces. Faces expected, got Axes error Unable to assign property Axes. Axes expected, got Faces error Unable to assign property Faces. Faces expected, got number ok nil Top".into(),
            "error Unable to assign property ResizeableFaces. Faces expected, got number".into(),
        ]
    );
}

/// The Player members a game script reads that rbx-dom lacks, CoreGuiNavigationEnabled (true, writes ignored) and VoiceChatState
/// (its own security error).
#[test]
fn players_read_the_members_a_client_gives_them() {
    let source = format!(
        "{TRY}\nlocal P = game:GetService('Players').LocalPlayer\n\
         print(P.AgeChecked, P.DeviceTrustLevel, P.FrustumStreaming, P.HasRobloxSubscription, typeof(P.User), tostring(P.User), P.User.Id, P.User == P.User, rawequal(P.User, P.User))\n\
         print(try(function() (P :: any).AgeChecked = Enum.AgeCheckStatus.Checked end), try(function() (P :: any).DeviceTrustLevel = Enum.PlayerDeviceTrustLevel.Full end), try(function() P.FrustumStreaming = Enum.FrustumStreamingMode.Enabled end), P.FrustumStreaming, P:IsPropertyModified('FrustumStreaming'), try(P.ResetPropertyToDefault, P, 'FrustumStreaming'))\n\
         local G = game:GetService('GuiService')\n\
         print(try(function() (G :: any).CoreGuiNavigationEnabled = false end), (G :: any).CoreGuiNavigationEnabled)\n\
         local V = game:GetService('VoiceChatInternal')\n\
         print(try(function() return (V :: any).VoiceChatState end), try(function() (V :: any).VoiceChatState = Enum.VoiceChatState.Idle end))"
    );
    let lines = printed(play(), &source, 0.1);
    assert_eq!(
        lines,
        [
            "Enum.AgeCheckStatus.Unchecked Enum.PlayerDeviceTrustLevel.Pending Enum.FrustumStreamingMode.Default false User U1.AQAAAAAAAAAAAAAAAAAAAAA 0 true false",
            "error The current thread cannot write 'AgeChecked' (lacking capability RobloxEngine) error Unable to assign property DeviceTrustLevel. Property is read only ok nil Enum.FrustumStreamingMode.Enabled false error Variant cast failed",
            "ok nil true",
            "error VoiceChatInternal API security check failed error Unable to assign property VoiceChatState. Property is read only",
        ]
    );
}

/// With Roblox's top bar the band starts right of the menu and chat buttons (164), at 120 with chat off, moving there in the steps
/// a client's buttons take; GetInsetArea answers in a ScreenGui's coordinates. Without the bar (no inset) both keep their answers.
#[test]
fn the_top_bar_band_follows_chat_in_a_clients_steps() {
    let source = r#"
        local G, SG, RS = game:GetService("GuiService"), game:GetService("StarterGui"), game:GetService("RunService")
        local function rect(r) return `{r.Min.X},{r.Min.Y},{r.Max.X},{r.Max.Y}` end
        RS.Heartbeat:Wait()
        print(rect(G.TopbarInset), rect(G:GetInsetArea(Enum.ScreenInsets.None)), rect(G:GetInsetArea(Enum.ScreenInsets.CoreUISafeInsets)), rect(G:GetInsetArea(Enum.ScreenInsets.TopbarSafeInsets)))
        local Changed = 0
        G:GetPropertyChangedSignal("TopbarInset"):Connect(function() Changed += 1 end)
        local function watch(apply)
            RS.Heartbeat:Wait()
            apply()
            local Seen, Last = {}, rect(G.TopbarInset)
            for Frame = 1, 30 do
                RS.Heartbeat:Wait()
                local Now = rect(G.TopbarInset)
                if Now ~= Last then table.insert(Seen, `+{Frame}={G.TopbarInset.Min.X}`) Last = Now end
            end
            print(table.concat(Seen, " "), Changed)
            Changed = 0
        end
        watch(function() SG:SetCoreGuiEnabled(Enum.CoreGuiType.Chat, false) end)
        print(rect(G:GetInsetArea(Enum.ScreenInsets.TopbarSafeInsets)))
        watch(function() SG:SetCoreGuiEnabled(Enum.CoreGuiType.All, true) end)
        watch(function() SG:SetCoreGuiEnabled(Enum.CoreGuiType.All, false) SG:SetCoreGuiEnabled(Enum.CoreGuiType.Chat, true) end)
    "#;
    let lines = printed(topbar(), source, 2.0);
    assert_eq!(
        lines,
        [
            "164,0,1280,58 0,-58,1280,662 0,0,1280,662 164,-58,1280,0",
            "+2=138 +3=135 +4=128 +5=125 +6=123 +7=122 +8=121 +9=120 8",
            "120,-58,1280,0",
            "+2=145 +3=148 +4=155 +5=158 +6=160 +7=161 +8=162 +9=163 +23=164 9",
            " 0",
        ]
    );
    let plain = printed(play(), "local G = game:GetService('GuiService') print(G.TopbarInset, G:GetInsetArea(Enum.ScreenInsets.TopbarSafeInsets))", 0.1);
    assert_eq!(plain, ["0, 0, 0, 0 0, 0, 1920, 1080"]);
}

/// A gamepad client's bar holds neither the menu button nor the Unibar (TOPBAR-INSET-GAMEPAD, measured in rendered 0.747 clients
/// running their core scripts: tools/parity/probes/topbar_gamepad.luau): its band starts at 0, TopbarSafeInsets with it, and chat
/// moves nothing; a gamepad beside a keyboard and a mouse (the preferred input KeyboardAndMouse) keeps a desktop's bar.
#[test]
fn a_gamepad_clients_top_bar_has_no_buttons() {
    let source = r#"
        local G, SG, RS = game:GetService("GuiService"), game:GetService("StarterGui"), game:GetService("RunService")
        local function rect(r) return `{r.Min.X},{r.Min.Y},{r.Max.X},{r.Max.Y}` end
        RS.Heartbeat:Wait()
        print(rect(G.TopbarInset), rect(G:GetInsetArea(Enum.ScreenInsets.TopbarSafeInsets)), rect(G:GetInsetArea(Enum.ScreenInsets.CoreUISafeInsets)))
        local Changed = 0
        G:GetPropertyChangedSignal("TopbarInset"):Connect(function() Changed += 1 end)
        RS.Heartbeat:Wait()
        SG:SetCoreGuiEnabled(Enum.CoreGuiType.Chat, false)
        for _ = 1, 30 do RS.Heartbeat:Wait() end
        print(rect(G.TopbarInset), Changed)
    "#;
    let mut gamepad = topbar();
    gamepad.profile.device.kind = Some(crate::client_profile::DeviceKind::Gamepad);
    assert_eq!(printed(gamepad, source, 1.0), ["0,0,1280,58 0,-58,1280,0 0,0,1280,662", "0,0,1280,58 0"]);
    let mut beside = topbar();
    beside.profile.device.inputs.gamepad = Some(true);
    assert_eq!(printed(beside, source, 1.0), ["164,0,1280,58 164,-58,1280,0 0,0,1280,662", "120,0,1280,58 8"]);
}

/// A collection counts what its query matched when it was made, takes in what comes to match at the next deferred point (after the
/// change's own signals for a tag), counts what stops matching no more at once, and raises "Collection does not exist" once
/// destroyed; its callbacks run as members come and go.
#[test]
fn a_collection_follows_its_members_at_deferred_points() {
    let source = format!(
        "{TRY}\nlocal CS = game:GetService('CollectionService')\n\
         local Root = Instance.new('Folder') Root.Parent = workspace\n\
         local A = Instance.new('Part') A:AddTag('T') A.Parent = Root\n\
         local H = CS:CreateCollection('.T', Root)\n\
         local Log = {{}}\n\
         H.OnAdded = function(I) table.insert(Log, 'added ' .. I.Name) end\n\
         H.OnRemoved = function(I) table.insert(Log, 'removed ' .. I.Name) end\n\
         print(typeof(H), tostring(H), H.Query, H.Root == Root, H:GetCount())\n\
         local B = Instance.new('Part') B.Name = 'B' B.Parent = Root\n\
         CS:GetInstanceAddedSignal('T'):Connect(function() table.insert(Log, 'signal ' .. H:GetCount()) end)\n\
         B:AddTag('T')\n\
         print('tagged', H:GetCount())\n\
         task.wait()\n\
         print(table.concat(Log, ', '), H:GetCount(), #CS:GetCollections(B))\n\
         table.clear(Log)\n\
         A:RemoveTag('T')\n\
         print('untagged', H:GetCount())\n\
         task.wait()\n\
         print(table.concat(Log, ', '))\n\
         print(try(function() H.OnAdded = function() end end), try(function() (H :: any).OnFoo = function() end end), try(function() (H :: any).Count = 1 end), try(function() return (H :: any).Count end))\n\
         H:Destroy()\n\
         print(try(H.GetCount, H), try(function() return H.Query end), (string.gsub(try(H.GetCount, nil), '^error [^:]*:%d+: ', 'error ')))"
    );
    let lines = printed(play(), &source, 0.5);
    assert_eq!(
        lines,
        [
            "CollectionHandle Collection .T true 1",
            "tagged 1",
            "added Part, signal 1, added B 2 1",
            "untagged 1",
            "removed Part",
            "error Callback OnAdded already assigned error OnFoo cannot be assigned to error Expected function, got number error Count is not a valid member of CollectionHandle",
            "error Collection does not exist error Collection does not exist error invalid argument #1 to 'GetCount' (CollectionHandle expected, got nil)",
        ]
    );
}

/// A member that leaves a collection frees its slot and one that joins takes the lowest free one, which Destroy's OnRemoved calls
/// show. And a subtree of 10,000 members moved out of the root costs its size (each leaver once went through the whole list:
/// 50 million entries).
#[test]
fn a_collections_members_keep_slots_the_next_to_join_take() {
    let source = "local CS = game:GetService('CollectionService')\n\
         local Root = Instance.new('Folder') Root.Parent = workspace\n\
         local Boxes = {}\n\
         for B = 1, 3 do Boxes[B] = Instance.new('Folder') Boxes[B].Name = 'Box' .. B Boxes[B].Parent = Root end\n\
         for I = 1, 9 do local P = Instance.new('Part') P.Name = 'P' .. I P:AddTag('T') P.Parent = Boxes[(I - 1) % 3 + 1] end\n\
         local H = CS:CreateCollection('.T', Root)\n\
         local Log = {}\n\
         H.OnRemoved = function(I) table.insert(Log, I.Name) end\n\
         task.wait()\n\
         Boxes[2].Parent = nil\n\
         print('moved out', H:GetCount())\n\
         task.wait()\n\
         print(table.concat(Log, ' '), H:GetCount())\n\
         table.clear(Log)\n\
         Boxes[2].Parent = Root\n\
         task.wait()\n\
         print('back', H:GetCount())\n\
         Boxes[1].P1:RemoveTag('T')\n\
         task.wait()\n\
         print(table.concat(Log, ' '), H:GetCount())\n\
         table.clear(Log)\n\
         H:Destroy()\n\
         task.wait()\n\
         print(table.concat(Log, ' '))";
    let lines = printed(play(), source, 1.0);
    assert_eq!(lines, ["moved out 6", "P2 P5 P8 6", "back 9", "P1 8", "P4 P7 P2 P5 P8 P3 P6 P9"]);

    let wide = "local CS = game:GetService('CollectionService')\n\
         local Root = Instance.new('Folder') Root.Parent = workspace\n\
         local Box = Instance.new('Folder') Box.Parent = Root\n\
         for I = 1, 10000 do local P = Instance.new('Folder') P:AddTag('T') P.Parent = Box end\n\
         local H = CS:CreateCollection('.T', Root)\n\
         local Removed = 0\n\
         H.OnRemoved = function() Removed += 1 end\n\
         task.wait()\n\
         print(H:GetCount())\n\
         Box.Parent = nil\n\
         task.wait()\n\
         print(H:GetCount(), Removed)\n\
         Box.Parent = Root\n\
         task.wait()\n\
         print(H:GetCount())";
    let started = crate::profiler::cpu::ThreadTime::now();
    let lines = printed(play(), wide, 1.0);
    let took = started.elapsed();
    eprintln!("CollectionService: 10000 members moved out of a collection's root and back, the whole run: {took:?}");
    assert_eq!(lines, ["10000", "0 10000", "10000"]);
    assert!(took < std::time::Duration::from_secs(20), "{took:?}");
}

/// A folder of 10,000 children answers 10,000 finds of its children and 10,000 finds of names it has none of from an
/// index of their names, each find charged what a search of the list costs: where the search compared 150 million names,
/// the run takes what making the children takes.
#[test]
fn ten_thousand_finds_among_ten_thousand_children_are_answered_from_an_index() {
    let source = "local Root = Instance.new('Folder') Root.Parent = workspace\n\
         for I = 1, 10000 do local P = Instance.new('Folder') P.Name = 'Tile' .. I P.Parent = Root end\n\
         local Found, Missed, Indexed = 0, 0, 0\n\
         for I = 1, 10000 do local T = Root:FindFirstChild('Tile' .. I) if T and T.Name == 'Tile' .. I then Found += 1 end end\n\
         for I = 1, 10000 do if not Root:FindFirstChild('None' .. I) then Missed += 1 end end\n\
         for I = 1, 10000, 100 do if (Root :: any)['Tile' .. I] then Indexed += 1 end end\n\
         Root.Tile7.Name = 'Tile9000'\n\
         Root.Tile5000:Destroy()\n\
         print(Found, Missed, Indexed, Root:FindFirstChild('Tile7'), Root:FindFirstChild('Tile9000') == Root:GetChildren()[7], Root:FindFirstChild('Tile5000'), Root:GetChildren()[5000].Name)";
    // (a timed run: its finds are not each checked against a search of the list, as every other test's are)
    let (verified, before) = (super::dom::VERIFY_CHILD_NAMES.with(|verify| verify.replace(false)), super::dom::INDEXED_FINDS.with(std::cell::Cell::get));
    let started = crate::profiler::cpu::ThreadTime::now();
    let lines = printed(play(), source, 0.1);
    let took = started.elapsed();
    super::dom::VERIFY_CHILD_NAMES.with(|verify| verify.set(verified));
    let indexed = super::dom::INDEXED_FINDS.with(std::cell::Cell::get) - before;
    eprintln!("FindFirstChild: 20100 finds among 10000 children, the whole run with making them: {took:?}, {indexed} from the index");
    assert_eq!(lines, ["10000 10000 100 nil true nil Tile10000"]);
    // (the first 200 finds search the list: they compare twice its length, and then the index is built)
    assert!(indexed >= 19_800, "{indexed} finds from the index");
    assert!(took < std::time::Duration::from_secs(20), "{took:?}");
}

/// A server whose experience has a config
fn configured() -> Options {
    Options { profile: config(r#"{"Coins":5}"#), ..server() }
}

/// A client profile whose web answers a server's GetConfigAsync with these values
fn config(values: &str) -> crate::client_profile::ClientProfile {
    crate::client_profile::ClientProfile::parse(&format!(r#"{{"web":{{"config":{values}}}}}"#)).unwrap()
}

/// ConfigService's testing values are a server's with no profile too (lua/server.luau): neither method reports itself, and the values set
/// and cleared before a host gives the experience's config (lua::stubs::set_profile; a harness gives one as the run starts) are in the
/// first snapshot, over the config's own. A key that is no string is its text as any string parameter's, warned about once. Until there is
/// a config GetConfigAsync fails as it does without testing values.
#[test]
fn testing_values_set_before_there_is_a_config_are_in_its_first_snapshot() {
    let (lua, engine) = start(server());
    let lines = run_script(
        &lua,
        &engine,
        r#"
            local Service = game:GetService("ConfigService")
            Service:SetTestingValue("Coins", 7)
            Service:SetTestingValue("Gone", 1)
            Service:ClearTestingValue("Gone")
            Service:SetTestingValue(Enum.Material.Wood, "by item")
            Service:SetTestingValue({}, "by table")
            Service:SetTestingValue(5, "by number")
            print(pcall(Service.GetConfigAsync, Service))
        "#,
        31.0,
    );
    assert_eq!(
        lines,
        [
            "warn: argument #1 expects a string, but EnumItem was passed",
            "warn: argument #1 expects a string, but table was passed",
            "print: false ConfigService: Failed to load config",
        ]
    );
    crate::lua::stubs::set_profile(&lua, &engine, config(r#"{"Coins":5,"Gone":2,"Other":3}"#)).unwrap();
    let after = run_script(
        &lua,
        &engine,
        r#"
            local Service = game:GetService("ConfigService")
            local Snapshot = Service:GetConfigAsync()
            print(Snapshot.Outdated, Snapshot:GetValue("Coins"), Snapshot:GetValue("Gone"), Snapshot:GetValue("Other"))
            print(Snapshot:GetValue("Wood"), Snapshot:GetValue("{}"), Snapshot:GetValue("5"))
            Service:ClearTestingValue("Coins")
            Snapshot:Refresh()
            print(Snapshot:GetValue("Coins"))
        "#,
        1.0,
    );
    assert_eq!(after[lines.len()..], ["print: false 7 2 3", "print: by item by table by number", "print: 5"]);
}

/// A table is converted once as a testing value is set, the value before the key, so the `__tostring` of each key it holds runs once
/// and its answer is the key the config has; a second run of this one raises. It is as any method's argument (lua/bindable.rs).
#[test]
fn a_testing_values_keys_are_named_once() {
    let (lua, engine) = start(configured());
    let lines = run_script(
        &lua,
        &engine,
        r#"
            local Service = game:GetService("ConfigService")
            local Runs = {}
            local function Once(Name)
                return setmetatable({}, { __tostring = function()
                    assert(not table.find(Runs, Name), Name .. " is named again")
                    table.insert(Runs, Name)
                    return Name
                end })
            end
            Service:SetTestingValue({ [Once("key")] = 1 }, { [Once("value")] = { [Once("inner")] = 2 } })
            print(table.concat(Runs, " "))
            table.clear(Runs)
            local Value = Service:GetConfigAsync():GetValue("{}")
            print(Value["<Table> (value)"]["<Table> (inner)"], #Runs)
            Service:ClearTestingValue({ [Once("cleared")] = 1 })
            print(table.concat(Runs, " "), Service:GetConfigAsync():GetValue("{}"))
        "#,
        1.0,
    );
    assert_eq!(
        lines,
        [
            "warn: argument #1 expects a string, but table was passed",
            "print: value inner key",
            "print: 2 0",
            "warn: argument #1 expects a string, but table was passed",
            "print: cleared nil",
        ]
    );
}

/// A key's GetValueChangedSignal is named by the key, whatever it is: one that reads as an event only Studio may listen to
/// (Studio.ThemeChanged) is a game script's to connect to and to wait on, as any other is
#[test]
fn a_config_key_may_be_named_as_a_restricted_event() {
    assert_ne!(crate::signal::in_base::signal_flags(b"Studio.ThemeChanged"), 0, "the event is a restricted one");
    let (lua, engine) = start(configured());
    let lines = run_script(
        &lua,
        &engine,
        r#"
            local Service = game:GetService("ConfigService")
            local Snapshot = Service:GetConfigAsync()
            for _, Key in { "Studio.Theme", "Coins" } do
                local Signal = Snapshot:GetValueChangedSignal(Key)
                Signal:Connect(function(Value) print("connected", Value) end)
                task.spawn(function() print("waited", Signal:Wait()) end)
                print(tostring(Signal) == "Signal " .. Key .. "Changed", Signal == Snapshot:GetValueChangedSignal(Key))
                Service:SetTestingValue(Key, #Key)
                Snapshot:Refresh()
                task.wait()
            end
        "#,
        1.0,
    );
    let heard = |value: usize| ["print: true true".to_string(), format!("print: waited {value}"), format!("print: connected {value}")];
    assert_eq!(lines, [heard(12), heard(5)].concat());
}

/// What the scripts of a config test share: the service, and how often each named handler heard an update
const HEARING: &str = r#"
local Service = game:GetService("ConfigService")
_G.Heard = _G.Heard or {}
local function Hear(Name)
    return function() _G.Heard[Name] = (_G.Heard[Name] or 0) + 1 end
end
local function Write()
    Service:SetTestingValue("Coins", 1)
    task.wait()
    local Names = {}
    for Name, Times in _G.Heard do table.insert(Names, Name .. " " .. Times) end
    table.sort(Names)
    print(table.concat(Names, ", "))
end
"#;

/// A ConfigSnapshot's UpdateAvailable is kept as long as something can hear it, and no longer (lua/stubs.rs SnapshotSignals): a
/// snapshot alone or the signal's value alone, through which a script may still connect, and a connected handler or a waiting thread,
/// once the collector took both. What was disconnected, has fired its once or was only read goes with its value, at the next write.
#[test]
fn a_config_snapshots_update_signal_lives_while_something_can_hear_it() {
    let (lua, engine) = start(configured());
    let run = |source: &str| {
        let from = engine.state.borrow().output.entries.len();
        let lines = run_script(&lua, &engine, &format!("{HEARING}\n{source}"), 5.0);
        // (twice: the first collection may be one that was under way)
        lua.gc_collect().unwrap();
        lua.gc_collect().unwrap();
        lines[from..].to_vec()
    };
    let signals = || engine.state.borrow().signals.counts().0;
    run("Service:GetConfigAsync() Write()");
    run("Write()");
    let before = signals();
    run(r#"
        _G.Snapshot = Service:GetConfigAsync()
        Service:GetConfigAsync().UpdateAvailable:Connect(Hear("connected"))
        _G.Connection = Service:GetConfigAsync().UpdateAvailable:Connect(Hear("held connection"))
        _G.Signal = Service:GetConfigAsync().UpdateAvailable
        Service:GetConfigAsync().UpdateAvailable:Once(Hear("once"))
        task.spawn(function()
            Service:GetConfigAsync().UpdateAvailable:Wait()
            Hear("waited")()
        end)
        Service:GetConfigAsync().UpdateAvailable:Connect(Hear("disconnected")):Disconnect()
        local _ = Service:GetConfigAsync().UpdateAvailable
        Service:GetConfigAsync()
    "#);
    assert_eq!(signals(), before + 9);
    assert_eq!(run("Write()"), ["print: connected 1, held connection 1, once 1, waited 1"]);
    assert_eq!(signals(), before + 6, "the disconnected one, the one only read and the one never read went");
    assert_eq!(run("Write()"), ["print: connected 2, held connection 2, once 1, waited 1"]);
    assert_eq!(signals(), before + 4, "so did those that were heard once");
    assert_eq!(
        run(r#"
            _G.Snapshot.UpdateAvailable:Connect(Hear("from the snapshot"))
            _G.Late = _G.Signal:Connect(Hear("from the signal"))
            _G.Snapshot, _G.Signal = nil, nil
            Write()
        "#),
        ["print: connected 3, from the signal 1, from the snapshot 1, held connection 3, once 1, waited 1"]
    );
    assert_eq!(
        run("_G.Connection:Disconnect() _G.Late:Disconnect() Write()"),
        ["print: connected 4, from the signal 1, from the snapshot 2, held connection 3, once 1, waited 1"]
    );
    assert_eq!(signals(), before + 2, "the two connected handlers are left");
}

/// A key's GetValueChangedSignal lives as long as its snapshot, whose Refresh alone fires it. Then it goes at the next write, whatever
/// held it: a connected handler, a held connection, which reads disconnected from then on, a waiting thread and the signal's value,
/// whose later connections are disconnected ones.
#[test]
fn a_config_keys_signal_goes_with_its_snapshot() {
    let (lua, engine) = start(configured());
    let run = |source: &str| {
        let from = engine.state.borrow().output.entries.len();
        let lines = run_script(&lua, &engine, &format!("{HEARING}\n{source}"), 5.0);
        lua.gc_collect().unwrap();
        lua.gc_collect().unwrap();
        lines[from..].to_vec()
    };
    let counts = || engine.state.borrow().signals.counts();
    run("Service:GetConfigAsync() Write()");
    run("Write()");
    let (signals, connections) = counts();
    run(r#"
        local function Signal() return Service:GetConfigAsync():GetValueChangedSignal("Coins") end
        Signal():Connect(Hear("connected"))
        _G.Connection = Signal():Connect(Hear("held connection"))
        _G.Signal = Signal()
        _G.Signal:Connect(Hear("held signal"))
        task.spawn(function(Waited)
            Waited:Wait()
            Hear("waited")()
        end, Signal())
        _G.Snapshot = Service:GetConfigAsync()
        _G.Snapshot:GetValueChangedSignal("Coins"):Connect(Hear("held snapshot"))
    "#);
    // (each snapshot's UpdateAvailable too)
    assert_eq!(counts(), (signals + 10, connections + 4));
    assert_eq!(run("print(_G.Connection.Connected) Write() print(_G.Connection.Connected) _G.Snapshot:Refresh() task.wait() Write()"), [
        "print: true",
        "print: ",
        "print: false",
        "print: held snapshot 1",
    ]);
    assert_eq!(counts(), (signals + 2, connections + 1), "the held snapshot's two and its handler");
    // (the slots are other signals' now: the value a script held is none of theirs)
    let lines = run(r#"
        local Snapshot = Service:GetConfigAsync()
        for Index = 1, 8 do
            assert(Snapshot:GetValueChangedSignal("Key" .. Index) ~= _G.Signal)
        end
        print(_G.Signal:Connect(Hear("gone")).Connected)
        _G.Snapshot = nil
    "#);
    assert_eq!(lines, ["print: false"]);
    run("Write()");
    assert_eq!(counts(), (signals, connections));
}

/// What a snapshot's last Refresh fired still runs when the snapshot is collected and a value is set before it does
#[test]
fn what_a_collected_snapshot_fired_is_still_heard() {
    let (lua, engine) = start(configured());
    let lines = run_script(
        &lua,
        &engine,
        r#"
            local Service = game:GetService("ConfigService")
            local Left = setmetatable({}, { __mode = "v" })
            local function Refreshed()
                local Snapshot = Service:GetConfigAsync()
                Left[1] = Snapshot
                Snapshot:GetValueChangedSignal("Coins"):Connect(function(Value) print("heard", Value) end)
                Service:SetTestingValue("Coins", 1)
                Snapshot:Refresh()
            end
            Refreshed()
            for _ = 1, 20000 do
                if not Left[1] then break end
                table.create(2000, 0)[1] = {}
            end
            print("collected", Left[1] == nil)
            Service:SetTestingValue("Coins", 2)
        "#,
        1.0,
    );
    assert_eq!(lines, ["print: collected true", "print: heard 1"]);
}

/// A Once that has fired is still its signal's until it runs, though the signal has no handler any more: with its snapshot collected and
/// swept and other events made before its turn, what is said of it (here that it is one too deep) names its own event
#[test]
fn a_fired_once_keeps_its_signal_until_it_runs() {
    let (lua, engine) = start(configured());
    let lines = run_script(
        &lua,
        &engine,
        r#"
            local Service = game:GetService("ConfigService")
            local Left, Events = setmetatable({}, { __mode = "v" }), {}
            local Snapshots = { Key = Service:GetConfigAsync(), Update = Service:GetConfigAsync() }
            local function Fire(Name)
                local Snapshot = Snapshots[Name]
                Snapshots[Name], Left[1] = nil, Snapshot
                local Signal = if Name == "Key" then Snapshot:GetValueChangedSignal("Coins") else Snapshot.UpdateAvailable
                Signal:Once(function() end)
                Service:SetTestingValue("Coins", Name)
                if Name == "Key" then Snapshot:Refresh() end
            end
            local function Deep(Levels, Name)
                if Levels > 0 then
                    task.defer(Deep, Levels - 1, Name)
                    return
                end
                Fire(Name)
                for _ = 1, 20000 do
                    if not Left[1] then break end
                    table.create(2000, 0)[1] = {}
                end
                print(Name, "collected", Left[1] == nil)
                Service:SetTestingValue("Coins", "again")
                for Index = 1, 8 do
                    Events[Index] = Instance.new("BindableEvent")
                    Events[Index].Event:Connect(print)
                end
            end
            for _, Name in { "Key", "Update" } do
                Deep(80, Name)
                task.wait(0.1)
            end
        "#,
        2.0,
    );
    let refused = |event: &str| format!("error: Maximum event re-entrancy depth exceeded for {event} when calling");
    let errors: Vec<&String> = lines.iter().filter(|line| line.starts_with("error")).collect();
    assert_eq!(lines.iter().filter(|line| line.ends_with("collected true")).count(), 2, "{lines:?}");
    assert!(errors.len() == 2 && errors[0].starts_with(&refused("ConfigSnapshot.GetValueChangedSignal")) && errors[1].starts_with(&refused("UpdateAvailable")), "{lines:?}");
}

/// The same where handlers run at once (SignalBehavior Immediate): a write runs the newest snapshot's handler first, and in it another
/// write sweeps while the older snapshot's fired Once, whose snapshot is collected, has yet to run
#[test]
fn a_fired_once_keeps_its_signal_while_another_handler_of_its_event_runs() {
    let (lua, engine) = start(configured());
    engine.state.borrow_mut().sched.signal_mode = crate::scheduler::in_base::SignalMode::Immediate;
    let (at, seen) = (engine.clone(), std::rc::Rc::new(std::cell::RefCell::new(Vec::new())));
    let noted = seen.clone();
    let look = lua
        .create_action(c"", move |_, _| {
            let state = at.state.borrow();
            noted.borrow_mut().push(state.sched.queued_signals().map(|signal| state.signals.get(signal).label.to_str_lossy().into_owned()).collect::<Vec<_>>());
            Ok(())
        })
        .unwrap();
    let env = crate::test_script::environment(&lua, &engine);
    env.put("Look", look).unwrap();
    let lines = crate::test_script::run_script_in(
        &lua,
        &engine,
        r#"
            local Service, Events = game:GetService("ConfigService"), {}
            local Left = setmetatable({}, { __mode = "v" })
            task.spawn(function()
                local Older = Service:GetConfigAsync()
                Left[1] = Older
                Older.UpdateAvailable:Once(function() print("the older one") end)
            end)
            task.wait(1)
            local Newer, Writes = Service:GetConfigAsync(), 0
            Newer.UpdateAvailable:Connect(function()
                Writes += 1
                if Writes > 1 then return end
                for _ = 1, 20000 do
                    if not Left[1] then break end
                    table.create(2000, 0)[1] = {}
                end
                Service:SetTestingValue("Coins", 2)
                for Index = 1, 8 do
                    Events[Index] = Instance.new("BindableEvent")
                    Events[Index].Event:Connect(print)
                end
                Look()
                print("the newer one", Left[1] == nil)
            end)
            Service:SetTestingValue("Coins", 1)
        "#,
        env,
        3.0,
    );
    assert_eq!(lines, ["print: the newer one true", "print: the older one"]);
    assert_eq!(*seen.borrow(), [["UpdateAvailable"]], "what is still to run, by its event");
}

/// What else is queued keeps no signal of a collected snapshot: a script that defers something before each write, and has a handler and a
/// waiting thread on a key of each new snapshot, goes on with those of the last one alone
#[test]
fn other_deferred_work_keeps_no_collected_snapshots_signal() {
    let (lua, engine) = start(configured());
    let counts = || engine.state.borrow().signals.counts();
    let mut seen = Vec::new();
    for _ in 0..12 {
        run_script(
            &lua,
            &engine,
            r#"
                local Service = game:GetService("ConfigService")
                task.defer(function() end)
                Service:SetTestingValue("Coins", 1)
                local function Signal() return Service:GetConfigAsync():GetValueChangedSignal("Coins") end
                Signal():Connect(function() end)
                task.spawn(function(Waited) Waited:Wait() end, Signal())
            "#,
            1.0,
        );
        lua.gc_collect().unwrap();
        lua.gc_collect().unwrap();
        seen.push(counts());
    }
    assert!(seen[1..].iter().all(|counts| *counts == seen[1]), "{seen:?}");
}

/// A snapshot's methods cast a key that is a table at the height of their call, as any method: above self and the key, and above what
/// is passed after it. One slot deeper than the stack has is refused.
#[test]
fn a_config_key_is_cast_at_its_calls_height() {
    let (lua, engine) = start(configured());
    let lines = run_script(
        &lua,
        &engine,
        r#"
            local Snapshot = game:GetService("ConfigService"):GetConfigAsync()
            local function Nested(Depth)
                local Value = {}
                for _ = 2, Depth do Value = { Value } end
                return Value
            end
            for _, Name in { "GetValue", "GetValueChangedSignal" } do
                local Method = Snapshot[Name]
                print(Name, (pcall(Method, Snapshot, Nested(299))), pcall(Method, Snapshot, Nested(300)))
                print(Name, (pcall(Method, Snapshot, Nested(298), 1)), pcall(Method, Snapshot, Nested(299), 1))
            end
        "#,
        1.0,
    );
    let printed: Vec<&String> = lines.iter().filter(|line| line.starts_with("print")).collect();
    let refused = |name: &str| format!("print: {name} true false Max lua stack size reached");
    assert_eq!(printed, [&refused("GetValue"), &refused("GetValue"), &refused("GetValueChangedSignal"), &refused("GetValueChangedSignal")]);
}

/// A server that asks for its config again and again and sets no testing value keeps no signal for each, neither UpdateAvailable nor a
/// key's GetValueChangedSignal: the next snapshots let go of those of the last. A slot let go of is another signal's from then on, whose
/// value no later collection forgets.
#[test]
fn config_snapshots_nothing_holds_leave_no_signals() {
    let (lua, engine) = start(configured());
    let signals = || engine.state.borrow().signals.counts().0;
    run_script(&lua, &engine, "game:GetService('ConfigService'):GetConfigAsync()", 1.0);
    let before = signals();
    for _ in 0..10 {
        run_script(
            &lua,
            &engine,
            "for _ = 1, 20 do
                local Snapshot = game:GetService('ConfigService'):GetConfigAsync()
                local _ = Snapshot.UpdateAvailable, Snapshot:GetValueChangedSignal('Coins')
                Snapshot:GetValueChangedSignal('Gems'):Connect(print)
            end",
            10.0,
        );
        lua.gc_collect().unwrap();
        lua.gc_collect().unwrap();
    }
    // (600 were made; each of the two lists holds at most twice what its last sweep left before it sweeps again)
    assert!(signals() <= before + 120, "{} signals after 200 snapshots, {before} before them", signals());

    let slots = engine.state.borrow().signals.capacity().0;
    run_script(
        &lua,
        &engine,
        "game:GetService('ConfigService'):SetTestingValue('Coins', 1)
        _G.Event = Instance.new('BindableEvent')
        _G.Signal = _G.Event.Event
        Instance.new('Folder')",
        0.0,
    );
    assert_eq!(engine.state.borrow().signals.capacity().0, slots, "the event took a slot that was let go of");
    lua.gc_collect().unwrap();
    assert!(crate::lua::raw::collect(&lua, &engine).unwrap() > 0, "the folder was collected");
    run_script(&lua, &engine, "assert(rawequal(_G.Event.Event, _G.Signal), 'another value of the event')", 0.0);
}

/// A sweep that fails to look one signal up lets go of none (lua/stubs.rs sweep_signals): those looked up before it, collected or not,
/// and those after it are fired and swept again the next time
#[test]
fn a_sweep_that_fails_keeps_every_signal() {
    let (_lua, engine) = start(server());
    let made: Vec<u32> = (0..3).map(|_| engine.state.borrow_mut().signals.create("UpdateAvailable".into())).collect();
    let count = || engine.state.borrow().signals.counts().0;
    let (mut kept, before) = (made.clone(), count());
    let fails = |signal| if signal == made[1] { Err(crate::luau::Error::message("stack overflow")) } else { Ok(true) };
    assert!(crate::lua::stubs::sweep_signals(&engine, &mut kept, fails).is_err());
    assert_eq!((&kept, count()), (&made, before));
    crate::lua::stubs::sweep_signals(&engine, &mut kept, |signal| Ok(signal != made[1])).unwrap();
    assert_eq!((kept, count()), (vec![made[1]], before - 2));
}
