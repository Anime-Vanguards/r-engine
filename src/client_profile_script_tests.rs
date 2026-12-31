//! The client profile (client_profile.rs) through the script API: what every reader answers without a profile (the engine as
//! it was), what each field changes, a server's starting data and its answers for the profile's player, a loopback pair, the
//! harness's Context.ClientProfile / SetClientProfile and the run's summary. Each test runs a harness through `record::run`
//! as `r-engine run` does.


#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use crate::{
    launch::Host,
    loopback_tests::scratch,
    record::run::{self, RecordArgs},
};

/// The arguments of `r-engine run --harness <file> --mount ReplicatedStorage/Empty=<dir> --seconds 2 --mode play` and `extra`
fn words(file: &std::path::Path, empty: &std::path::Path, extra: &[&str]) -> Vec<String> {
    // (2 seconds unless `extra` names its own: the first `--seconds` is the one read)
    let seconds = if extra.contains(&"--seconds") { None } else { Some(["--seconds", "2"]) };
    let mut words: Vec<String> = ["--harness", &file.to_string_lossy(), "--mount", &format!("ReplicatedStorage/Empty={}", empty.display()), "--mode", "play"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    words.extend(seconds.into_iter().flatten().map(|s| s.to_string()));
    words.extend(extra.iter().map(|s| s.to_string()));
    words
}

/// `r-engine run` of `harness` with `extra` arguments: its summary, or the error that kept it from running
#[inline(never)]
fn try_run(name: &str, harness: &str, extra: &[&str]) -> Result<serde_json::Value, String> {
    let dir = scratch(name);
    let file = dir.join(format!("{name}.luau"));
    std::fs::write(&file, harness).unwrap();
    std::fs::create_dir_all(dir.join("empty")).unwrap();
    run::parse(&words(&file, &dir.join("empty"), extra), false).and_then(|args: RecordArgs| run::run_only(&args, &Host::default()))
}

#[inline(never)]
fn run_harness(name: &str, harness: &str, extra: &[&str]) -> serde_json::Value {
    try_run(name, harness, extra).unwrap_or_else(|error| panic!("{error}"))
}

/// Every output line of a summary as `kind message`
#[inline(never)]
fn every_line(summary: &serde_json::Value) -> Vec<String> {
    summary["output"].as_array().unwrap().iter().map(|line| format!("{} {}", line["kind"].as_str().unwrap_or("?"), line["message"].as_str().unwrap_or(""))).collect()
}

/// The printed lines of a summary (a loopback run's as `side: message`)
#[inline(never)]
fn printed(summary: &serde_json::Value) -> Vec<String> {
    summary["output"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|line| line["kind"] == "print")
        .map(|line| match line["side"].as_str() {
            Some(side) => format!("{side}: {}", line["message"].as_str().unwrap_or("")),
            None => line["message"].as_str().unwrap_or("").to_string(),
        })
        .collect()
}

/// `lines` match `expected` line by line: a line whose rest after its first word and label is JSON matches as JSON
/// (JSONEncode writes a table's keys in its own order), any other line as text
#[track_caller]
fn assert_lines(lines: &[String], expected: &[&str]) {
    let json = |line: &str| -> Option<(String, serde_json::Value)> {
        let at = line.find(['{', '['])?;
        let (label, rest) = line.split_at(at);
        serde_json::from_str(rest).ok().map(|value| (label.to_string(), value))
    };
    assert_eq!(lines.len(), expected.len(), "{lines:#?}");
    for (line, wanted) in lines.iter().zip(expected) {
        match (json(line), json(wanted)) {
            (Some(a), Some(b)) => assert_eq!(a, b, "{line}"),
            _ => assert_eq!(line, wanted),
        }
    }
}

/// Every reader of the profile a client's script reaches, one line each (a JSON value on a line of its own)
const CLIENT_READS: &str = include_str!("client_profile_tests/reads.luau");

/// What CLIENT_READS prints without a profile. GuiService.PreferredTransparency and the policy table follow a 0.747 client (measured
/// 2026-11-26), the three unemulated ownership methods answer a value of their type (lua/stand_ins.rs), Player.LocaleId is the
/// client's locale and never an empty string (a Studio 0.751.630 play test, the recording docs_input_play_2), and
/// GetCore("GetBlockedUserIds"), an empty list where nobody is blocked (a 0.751 play test's client, service_answers.luau), and the
/// three modes a player picks in Roblox's menu, read since
const DEFAULT_LINES: [&str; 32] = [
    r#"print player Player Player 1 0 Enum.MembershipType.None false en-us 0"#,
    r#"print inputs true true false false false false false"#,
    r#"print input Enum.PreferredInput.KeyboardAndMouse Enum.UserInputType.MouseMovement"#,
    r#"print gui false 0, 0 0, 0, 0, 0 Enum.PreferredTextSize.Medium 1 false"#,
    r#"print screen 1920, 1080 0, 0, 1920, 1080"#,
    r#"print settings Enum.SavedQualitySetting.Automatic 1 Enum.ControlMode.Classic Enum.TouchMovementMode.Default Enum.ComputerMovementMode.Default"#,
    r#"print vr false"#,
    r#"print locale en-us en-us US"#,
    r#"print game 0 0 0 Enum.CreatorType.User  0  0 false"#,
    r#"print policy {"AllowedExternalLinkReferences":0,"AreAdsAllowed":true,"ArePaidRandomItemsRestricted":false,"IsContentSharingAllowed":true,"IsEligibleToPurchaseCommerceProduct":false,"IsEligibleToPurchaseSubscription":true,"IsEndlessContentAutoplayAllowed":true,"IsEndlessContentLoadAllowed":true,"IsPaidItemTradingAllowed":true,"IsPhotoToAvatarAllowed":false,"IsSubjectToChinaPolicies":false,"IsThirdPartyAccountLinkingAllowed":true}"#,
    r#"print owns false false false false false"#,
    r#"missing MarketplaceService.PlayerOwnsAssetAsync is not emulated"#,
    r#"print owns async false"#,
    // (GetPassOwnershipAsync answered nil then: its fields are Roblox's page on passes')
    r#"print pass 11 false false nil nil"#,
    r#"print pass 12 false false nil nil"#,
    r#"missing MarketplaceService.GetUserSubscriptionStatusAsync is not emulated"#,
    r#"print subscription []"#,
    r#"print badges false false"#,
    r#"missing BadgeService.CheckUserBadgesAsync is not emulated"#,
    r#"print badge list []"#,
    r#"print groups false 0 Guest false 0 Guest"#,
    r#"print group list []"#,
    r#"print friends false false"#,
    r#"print online []"#,
    r#"print friend pages true"#,
    r#"print friend page []"#,
    // (the other name's id is a stand-in: an account's id is the web's)
    "missing Players.GetUserIdFromNameAsync is not emulated",
    r#"print names Player John Doe 1 1"#,
    r#"print infos [{"Id":1,"Username":"Player","HasVerifiedBadge":false,"DisplayName":"Player"},{"Id":2,"Username":"John Doe","HasVerifiedBadge":false,"DisplayName":"John Doe"}]"#,
    r#"print blocked []"#,
    r#"print player calls !isVerified() can only be called by the backend server 0.05"#,
    r#"print @done"#,
];

/// Without a profile every reader answers as DEFAULT_LINES; the `default` preset is that profile
#[test]
fn without_a_profile_every_reader_answers_as_before() {
    let expected = &DEFAULT_LINES;
    let summary = run_harness("default", CLIENT_READS, &[]);
    assert_eq!(summary["status"], "ok", "{summary}");
    assert!(summary.get("clientProfile").is_none(), "no profile layer: no clientProfile");
    assert_lines(&every_line(&summary), expected);
    let preset = run_harness("default-preset", CLIENT_READS, &["--client-profile", "default"]);
    assert_lines(&every_line(&preset), expected);
    assert_eq!(preset["clientProfile"]["sources"], serde_json::json!(["default"]));
}

/// A profile that sets every field a client reads
const FULL: &str = r#"{
	"identity": { "name": "Ada", "displayName": "Ada L", "userId": 5, "accountAge": 400, "membershipType": "Premium", "hasVerifiedBadge": true, "verified": true, "followUserId": 9 },
	"device": { "kind": "phone", "inputs": { "accelerometer": true, "gyroscope": true, "vr": true }, "tenFootInterface": true, "viewport": [844, 390], "topbarInset": 58, "networkPing": 0.12 },
	"settings": { "preferredTextSize": "Large", "preferredTransparency": 0.5, "reducedMotion": true, "savedQualityLevel": "QualityLevel3", "cameraYInverted": true, "controlMode": "MouseLockSwitch", "touchMovementMode": "ClickToMove" },
	"localization": { "localeId": "de-de", "robloxLocaleId": "de-de", "systemLocaleId": "de-de", "countryRegion": "DE" },
	"policy": { "AreAdsAllowed": false, "AllowedExternalLinkReferences": [] },
	"ownership": { "gamePasses": [11], "assets": [21], "bundles": "all", "badges": [41], "subscriptions": ["EXP-1"] },
	"social": {
		"groups": [{ "id": 7, "rank": 200, "role": "Admin", "name": "Seven" }],
		"friends": [{ "userId": 2, "name": "Bo", "displayName": "Bobo", "online": true, "presence": { "PlaceId": 3 } }, { "userId": 3, "name": "Cy" }],
		"blocked": [4, 6]
	},
	"game": { "placeId": 10, "gameId": 11, "creatorId": 12, "creatorType": "User", "jobId": "job-1", "placeVersion": 3, "privateServerId": "ps", "privateServerOwnerId": 13, "streamingTargetRadius": 400 }
}"#;

/// Each field changes what scripts read, through every API that reads it
#[test]
fn each_field_changes_what_scripts_read() {
    let dir = scratch("full-file");
    let file = dir.join("full.json");
    std::fs::write(&file, FULL).unwrap();
    let summary = run_harness("full", CLIENT_READS, &["--client-profile", &file.to_string_lossy()]);
    assert_eq!(summary["status"], "ok", "{summary}");
    assert_lines(
        &every_line(&summary),
        &[
            r#"print player Ada Ada L 5 400 Enum.MembershipType.Premium true de-de 9"#,
            r#"print inputs false false true false true true true"#,
            r#"print input Enum.PreferredInput.Touch Enum.UserInputType.Touch"#,
            // (Roblox's top bar: its band starts right of the menu and chat buttons, and a CoreUISafeInsets area is the screen below it)
            r#"print gui true 0, 58 164, 0, 844, 58 Enum.PreferredTextSize.Large 0.5 true"#,
            r#"print screen 844, 390 0, 0, 844, 332"#,
            r#"print settings Enum.SavedQualitySetting.QualityLevel3 -1 Enum.ControlMode.MouseLockSwitch Enum.TouchMovementMode.ClickToMove Enum.ComputerMovementMode.Default"#,
            r#"print vr true"#,
            r#"print locale de-de de-de DE"#,
            r#"print game 10 11 12 Enum.CreatorType.User job-1 3 ps 13 true"#,
            r#"print policy {"AllowedExternalLinkReferences":0,"AreAdsAllowed":false,"ArePaidRandomItemsRestricted":false,"IsContentSharingAllowed":true,"IsEligibleToPurchaseCommerceProduct":false,"IsEligibleToPurchaseSubscription":true,"IsEndlessContentAutoplayAllowed":true,"IsEndlessContentLoadAllowed":true,"IsPaidItemTradingAllowed":true,"IsPhotoToAvatarAllowed":false,"IsSubjectToChinaPolicies":false,"IsThirdPartyAccountLinkingAllowed":true}"#,
            r#"print owns true false true false true"#,
            r#"print owns async true"#,
            r#"print pass 11 true true nil nil"#,
            r#"print pass 12 false false nil nil"#,
            r#"print subscription {"IsSubscribed":true,"IsRenewing":true}"#,
            r#"print badges true false"#,
            r#"print badge list [41]"#,
            r#"print groups true 200 Admin false 0 Guest"#,
            r#"print group list [{"Id":7,"Name":"Seven","Rank":200,"Role":"Admin","IsPrimary":false}]"#,
            r#"print friends true true"#,
            r#"print online [{"VisitorId":2,"UserName":"Bo","DisplayName":"Bobo","IsOnline":true,"PlaceId":3}]"#,
            r#"print friend pages true"#,
            r#"print friend page [{"Id":2,"Username":"Bo","DisplayName":"Bobo","IsOnline":true},{"Id":3,"Username":"Cy","DisplayName":"Cy","IsOnline":false}]"#,
            r#"print names Ada Bo 5 2"#,
            r#"print infos [{"Id":5,"Username":"Ada","HasVerifiedBadge":true,"DisplayName":"Ada L"},{"Id":2,"Username":"Bo","HasVerifiedBadge":false,"DisplayName":"Bobo"}]"#,
            r#"print blocked [4,6]"#,
            r#"print player calls !isVerified() can only be called by the backend server 0.12"#,
            r#"print @done"#,
        ],
    );
    // (the summary says which profile: its layer, digest and fields)
    let profile = &summary["clientProfile"];
    assert_eq!(profile["sources"], serde_json::json!([file.to_string_lossy()]));
    assert_eq!(profile["profile"]["identity"]["name"], "Ada");
    assert_eq!(profile["digest"].as_str().unwrap().len(), 16);
}

/// A User in a game (game.GameId set): fromId(id) is one of the game's, Player.User is of the game and carries the player's user id, and
/// a method that takes a user takes either (measured in Roblox 0.747 with a universe id; in a place with none a client's Player.User
/// carries no user id, tools/parity/probes/loopback/user_remotes.luau)
#[test]
fn users_follow_the_games_id() {
    let harness = r#"return function(Context)
	local Players = game:GetService("Players")
	local Player = Players.LocalPlayer
	local OAuth = Enum.DomainType:FromValue(3)
	print("made", pcall(function()
		local Made = User.fromId(156)
		return tostring(Made), Made.Id, Made.DomainId, Made.DomainType.Value, Made == User.fromId(156, Enum.DomainType:FromValue(1), 777)
	end))
	print("player", tostring(Player.User), Player.User.Id, Player.User.DomainId, rawequal(Players:GetPlayerByUserId(Player.User), Player), Players:GetPlayerByUserId(User.fromString(tostring(Player.User))))
	print("name", pcall(Players.GetNameFromUserIdAsync, Players, Player.User))
	print("found", rawequal(Players:GetPlayerByUserId(User.fromId(5, OAuth, 1)), Player), rawequal(Players:GetPlayerByUserId(5.4), Player), Players:GetPlayerByUserId(User.fromId(6, OAuth, 1)))
	print("friends", Player:IsFriendsWithAsync(User.fromId(2, OAuth, 1)), Player:IsFriendsWithAsync(User.fromId(3, OAuth, 1)), Player:IsFriendsWithAsync("2"))
	print("owns", game:GetService("MarketplaceService"):UserOwnsGamePassAsync(Player.User, 11))
	local Chat = game:GetService("TextChatService")
	print("chat", pcall(Chat.CanUserChatAsync, Chat, Player.User))
	print("chat of another", pcall(Chat.CanUserChatAsync, Chat, User.fromId(6, OAuth, 1)))
end"#;
    let run = |game: &str| {
        let profile = format!(r#"{{"identity":{{"userId":5,"name":"Ada"}},"ownership":{{"gamePasses":[11]}},"social":{{"friends":[{{"userId":2,"name":"Bo"}}]}}{game}}}"#);
        printed(&run_harness("users", harness, &["--client-profile", &profile]))
    };
    assert_eq!(
        run(r#","game":{"gameId":777}"#),
        [
            "made true U1.AQAAAAAAAAMJAAAAAAAAAJw 156 777 1 true",
            "player U1.AQAAAAAAAAMJAAAAAAAAAAA 0 777 true nil",
            "name true Ada",
            "found true true nil",
            "friends true false true",
            "owns true",
            "chat true true",
            "chat of another false Must only be called for the local user from local scripts",
        ]
    );
    assert_eq!(
        run(""),
        [
            "made true U1.AQAAAAAAAAAAAAAAAAAAAJw 156 0 1 false",
            "player U1.AQAAAAAAAAAAAAAAAAAAAAA 0 0 false nil",
            // (no user: the name's stand-in, for the id 0)
            "name true User0",
            "found true true nil",
            "friends true false true",
            "owns false",
            "chat false Must only be called for the local user from local scripts",
            "chat of another false Must only be called for the local user from local scripts",
        ]
    );
}

/// Studio 0.751, loopback/player_friends. A reachable service with no
/// signed-in account rejects the request after the usual validation and wait.
#[test]
fn a_guest_with_an_empty_web_directory_has_no_friend_session() {
    let calls = r#"return function(Context)
    local Player = game:GetService("Players").LocalPlayer
    local Other = Context.Join({ identity = { userId = 51 } })
    local function Try(Method, ...)
        local Later = false
        task.defer(function() Later = true end)
        local Ok, Answer = pcall(Method, ...)
        print(Ok, if type(Answer) == "table" then #Answer else Answer, Later)
    end
    Try(Player.IsFriendsWithAsync, Player, -1)
    Try(Player.IsFriendsWithAsync, Player, 51)
    Try(Player.GetFriendsInServerAsync, Player)
    Try(Player.GetFriendsOnlineAsync, Player, 1)
    Try(Player.GetFriendsInUniverseAsync, Player)
    Try(Other.IsFriendsWith, Other, 5)
end"#;
    let profile = r#"{"identity":{"userId":0},"web":{"users":{}}}"#;
    let summary = run_harness("web-guest", calls, &["--client-profile", profile]);
    assert_eq!(summary["status"], "ok", "{summary}");
    assert_lines(&printed(&summary), &[
        "true false false",
        "false HTTP 403 true",
        "false HTTP 403 false",
        "false HTTP 401 true",
        "false HTTP 401 false",
        "false HTTP 403 true",
    ]);
    // An empty directory does not turn a positive player id into a guest.
    // Offline behavior and explicit social data have their own answers.
    let check = r#"return function()
        local Player = game:GetService("Players").LocalPlayer
        print(Player:IsFriendsWith(51), #Player:GetFriendsOnlineAsync(), Player:IsFriendsWith(-1))
    end"#;
    for (profile, answer) in [
        (r#"{"identity":{"userId":0}}"#, "false 0 false"),
        (r#"{"identity":{"userId":5},"web":{"users":{}}}"#, "false 0 false"),
        (r#"{"identity":{"userId":0},"web":{"users":{}},"social":{"friends":[{"userId":51,"name":"Bo","online":true},{"userId":-1,"name":"Local"}]}}"#, "true 1 false"),
    ] {
        let summary = run_harness("guest-control", check, &["--client-profile", profile]);
        assert_eq!(summary["status"], "ok", "{summary}");
        assert_lines(&printed(&summary), &[answer]);
    }
}

/// The friends methods answer from the profile's friends for its player: IsFriendsWithAsync as IsFriendsWith (the id cast as a
/// client casts it), GetFriendsOnlineAsync as GetFriendsOnline (at most maxFriends entries), GetFriendsInServerAsync the
/// friends among the server's players (not the player), GetFriendsInUniverseAsync the online friends whose universeId is the
/// game's GameId, with their presence's PlaceId and GameId; another player's answers stay the offline ones
#[test]
fn friends_methods_answer_from_the_profiles_friends() {
    let profile = r#"{
	"identity": { "userId": 5 },
	"social": {
		"friends": [
			{ "userId": 2, "name": "Bo", "online": true, "universeId": 11, "presence": { "PlaceId": 3, "GameId": "job-2", "LocationType": 4 } },
			{ "userId": 3, "name": "Cy", "displayName": "Cyan", "online": true, "universeId": 12, "presence": { "PlaceId": 30 } },
			{ "userId": 6, "name": "Fi", "universeId": 11 }
		]
	},
	"game": { "gameId": 11 }
}"#;
    let harness = r#"return function(Context)
	local Players = game:GetService("Players")
	local Http = game:GetService("HttpService")
	local P = Players.LocalPlayer
	local Friend = Context.Join({ identity = { userId = 2 } })
	Context.Join({ identity = { userId = 8 } })
	print("is", P:IsFriendsWithAsync(2), P:IsFriendsWithAsync(" 3 "), P:IsFriendsWithAsync(6), P:IsFriendsWithAsync(4), P:IsFriendsWith(2.9), P:IsFriendsWithAsync(-2))
	print("online", Http:JSONEncode(P:GetFriendsOnlineAsync()))
	print("online counts", #P:GetFriendsOnlineAsync(1), #P:GetFriendsOnline(0), #P:GetFriendsOnlineAsync(500))
	local InServer = P:GetFriendsInServerAsync()
	print("server", #InServer, InServer[1] == Friend)
	print("universe", Http:JSONEncode(P:GetFriendsInUniverseAsync()))
	print("other", Friend:IsFriendsWithAsync(5), #Friend:GetFriendsInServerAsync(), pcall(Friend.GetFriendsOnlineAsync, Friend))
end"#;
    let dir = scratch("friends");
    let file = dir.join("friends.json");
    std::fs::write(&file, profile).unwrap();
    let summary = run_harness("friends", harness, &["--client-profile", &file.to_string_lossy()]);
    assert_eq!(summary["status"], "ok", "{summary}");
    assert_lines(
        &printed(&summary),
        &[
            "is true true true false true false",
            r#"online [{"VisitorId":2,"UserName":"Bo","DisplayName":"Bo","IsOnline":true,"PlaceId":3,"GameId":"job-2","LocationType":4},{"VisitorId":3,"UserName":"Cy","DisplayName":"Cyan","IsOnline":true,"PlaceId":30}]"#,
            "online counts 1 0 2",
            "server 1 true",
            r#"universe [{"User":2,"PlaceId":3,"GameId":"job-2"}]"#,
            "other false 0 false GetFriendsOnline must be invoked on the Local Player",
        ],
    );
}

/// A preset changes what it says it does: the phone's inputs and screen, the console's ten-foot interface and gamepad, the
/// locale's ids and country, the China policy, the premium owner's membership and ownership
#[test]
fn presets_change_what_scripts_read() {
    let harness = r#"return function()
	local P = game:GetService("Players").LocalPlayer
	local UIS = game:GetService("UserInputService")
	local LS = game:GetService("LocalizationService")
	local Policy = game:GetService("PolicyService"):GetPolicyInfoForPlayerAsync(P)
	print(UIS.TouchEnabled, UIS.GamepadEnabled, UIS.KeyboardEnabled, UIS.PreferredInput.Name, game:GetService("GuiService"):IsTenFootInterface(), workspace.CurrentCamera.ViewportSize)
	print(P.LocaleId, LS.RobloxLocaleId, LS:GetCountryRegionForPlayerAsync(P), Policy.IsSubjectToChinaPolicies, #Policy.AllowedExternalLinkReferences)
	print(P.MembershipType.Name, P.AccountAge, game:GetService("MarketplaceService"):UserOwnsGamePassAsync(P.UserId, 123), P.Name, P.UserId)
end"#;
    let lines = |preset: &str| printed(&run_harness(preset, harness, &["--client-profile", preset]));
    assert_eq!(lines("phone")[0], "true false false Touch false 844, 390");
    assert_eq!(lines("console")[0], "false true false Gamepad true 1920, 1080");
    assert_eq!(lines("desktop-us")[..2], ["false false true KeyboardAndMouse false 1920, 1080", "en-us en-us US false 0"]);
    assert_eq!(lines("locale-de")[1], "de-de de-de DE false 0");
    assert_eq!(lines("china-policy")[1], "zh-cn zh-cn CN true 0");
    assert_eq!(lines("premium-owner")[2], "Premium 2000 true Player 1");
    assert_eq!(lines("new-account")[2], "None 0 false NewPlayer 9000000001");
}

/// The flags write their fields (and the profile's other fields stay); a flag and a --client-profile that disagree are refused
#[test]
fn flags_write_into_the_profile_and_conflicts_are_refused() {
    let harness = r#"return function()
	local P = game:GetService("Players").LocalPlayer
	print(P.Name, P.UserId, game.PlaceId, game:GetService("UserInputService").TouchEnabled, workspace.CurrentCamera.ViewportSize)
	print("@done")
end"#;
    let summary = run_harness("flags", harness, &["--client-profile", "phone", "--player", "Bob", "--place-id", "77", "--client-profile", r#"{"identity":{"userId":8}}"#]);
    assert_eq!(printed(&summary), ["Bob 8 77 true 844, 390", "@done"]);
    assert_eq!(summary["clientProfile"]["sources"], serde_json::json!(["phone", "inline"]));
    // (the same value is no conflict)
    let same = run_harness("flags-same", harness, &["--client-profile", r#"{"identity":{"name":"Bob"}}"#, "--player", "Bob"]);
    assert_eq!(printed(&same)[0], "Bob 1 0 false 1920, 1080");
    let refused = |extra: &[&str]| try_run("conflict", harness, extra).err().unwrap_or_default();
    assert_eq!(refused(&["--client-profile", r#"{"device":{"kind":"phone"}}"#, "--device", "desktop"]), "--device desktop and --client-profile (which sets device.kind to \"phone\") both set device.kind: pass one");
    // (a preset is a default: the flag goes over it)
    assert_eq!(printed(&run_harness("preset-device", harness, &["--client-profile", "phone", "--device", "desktop"]))[0], "Player 1 0 false 844, 390");
    assert_eq!(printed(&run_harness("preset-viewport", harness, &["--client-profile", "phone", "--viewport", "1170x2532"]))[0], "Player 1 0 true 1170, 2532");
    assert_eq!(refused(&["--client-profile", r#"{"identity":{"name":"Ann"}}"#, "--player", "Bob"]), "--player Bob and --client-profile (which sets identity.name to \"Ann\") both set identity.name: pass one");
    assert!(refused(&["--client-profile", r#"{"identity":{"userId":"x"}}"#]).contains("identity.userId: expected a number, got \"x\""));
    assert!(refused(&["--client-profile", "no-such-preset"]).contains("the presets: default, desktop-us, phone, console"));
}

/// An edit run has a local player when its command line names one, through --player or a --client-profile
#[test]
fn an_edit_run_has_the_player_its_command_line_names() {
    let harness = r#"return function()
	local P = game:GetService("Players").LocalPlayer
	print(if P then P.Name .. " " .. P.UserId else "none")
end"#;
    let edit = |extra: &[&str]| {
        let mut words = vec!["--mode", "edit", "--run-context", "edit"];
        words.extend(extra);
        printed(&run_harness("edit", harness, &words))
    };
    assert_eq!(edit(&[]), ["none"]);
    assert_eq!(edit(&["--client-profile", r#"{"identity":{"userId":4}}"#]), ["none"], "a profile that names no player gives none");
    assert_eq!(edit(&["--client-profile", r#"{"identity":{"name":"Ed","userId":4}}"#]), ["Ed 4"]);
}

/// A server answers for the profile's player (its UserId) from the profile, for any other player as before; its data stores
/// and memory stores start with the profile's data
#[test]
fn a_server_answers_for_the_profiles_player_and_starts_with_its_data() {
    let profile = r#"{
		"identity": { "userId": 5 },
		"ownership": { "gamePasses": [11] },
		"policy": { "AreAdsAllowed": false },
		"social": { "groups": [{ "id": 7, "rank": 9, "role": "Mod" }] },
		"localization": { "countryRegion": "SE" },
		"data": {
			"dataStores": { "PlayerData": { "global": { "Player_5": { "Coins": 120, "Units": ["a", "b"] } }, "beta": { "k": 1 } } },
			"orderedDataStores": { "Wins": { "global": { "5": 30, "6": 10 } } },
			"globalDataStore": { "Motd": "hello" },
			"memoryStores": {
				"hashMaps": { "Lobby": { "open": true } },
				"sortedMaps": { "Ranks": { "a": { "value": 1, "sortKey": 2 }, "b": { "value": 3 } } },
				"queues": { "Jobs": ["x", "y"] }
			}
		}
	}"#;
    let summary = run_harness("server", include_str!("client_profile_tests/server.luau"), &["--run-context", "server", "--client-profile", profile]);
    assert_eq!(summary["status"], "ok", "{summary}");
    assert_eq!(
        printed(&summary),
        ["owns true false", "owns pass true false", "ads false true", "rank 9 0 Mod", "country SE US", "saved 120 2 1 nil", "wins 5 30 6 10", "global hello DataStoreKeyInfo", "lobby true", "ranks a 1 2 b", "jobs x,y", "@done"]
    );
}

/// In a place that is not published every data store and memory structure is refused, as Studio does in one
/// (tools/parity/probes/stores_sync.luau); a place that says it is published, or says nothing, has them
#[test]
fn a_place_that_is_not_published_has_no_stores() {
    let harness = r#"
        local Data, Memory = game:GetService("DataStoreService"), game:GetService("MemoryStoreService")
        local function Try(Label, Work)
            local Good, Text = pcall(Work)
            print(Label, if Good then "made" else Text)
        end
        Try("data", function() return Data:GetDataStore("A") end)
        Try("global", function() return Data:GetGlobalDataStore() end)
        Try("ordered", function() return Data:GetOrderedDataStore("A") end)
        Try("map", function() return Memory:GetSortedMap("A") end)
        Try("hash", function() return Memory:GetHashMap("A") end)
        Try("queue", function() return Memory:GetQueue("A") end)
        return function() end
    "#;
    let lines = |context: &str, profile: &str| printed(&run_harness("unpublished", harness, &["--run-context", context, "--client-profile", profile]));
    let made = ["data made", "global made", "ordered made", "map made", "hash made", "queue made"];
    let data = "You must publish this place to the web to access DataStore.";
    let memory = "You must publish this place to use MemoryStoreService.";
    let refused = [format!("data {data}"), format!("global {data}"), format!("ordered {data}"), format!("map {memory}"), format!("hash {memory}"), format!("queue {memory}")];
    assert_eq!(lines("server", r#"{"game":{"published":false}}"#)[..6], refused);
    assert_eq!(lines("server", r#"{"game":{"published":true}}"#)[..6], made);
    assert_eq!(lines("server", "{}")[..6], made);
    // (a client's data stores are refused for being a client's first)
    let client = lines("client", r#"{"game":{"published":false}}"#);
    assert_eq!(client[0], "data DataStore can't be accessed from client");
    assert_eq!(client[3], format!("map {memory}"));
}

/// A loopback pair: the client is the profile's player, and the server's Player for it has the same identity and answers
/// from the profile, with its data
#[test]
fn a_loopback_server_sees_the_joining_players_profile() {
    let profile = r#"{
		"identity": { "name": "Ada", "displayName": "Ada L", "userId": 5, "accountAge": 40, "membershipType": "Premium" },
		"localization": { "localeId": "fr-fr", "countryRegion": "FR" },
		"device": { "kind": "touch" },
		"ownership": { "gamePasses": [11] },
		"data": { "dataStores": { "PlayerData": { "global": { "Player_5": { "Coins": 7 } } } } }
	}"#;
    let summary = crate::loopback_tests::run_pair("profile", include_str!("client_profile_tests/loopback.luau"), None, &["--client-profile", profile]);
    assert_eq!(summary["status"], "ok", "{summary}");
    let lines = printed(&summary);
    for wanted in [
        "server: server Ada Ada L 5 40 Enum.MembershipType.Premium fr-fr",
        "server: server owns true FR",
        "server: server data 7",
        "client: client Ada Ada L 5 40 Enum.MembershipType.Premium fr-fr true",
    ] {
        assert!(lines.iter().any(|line| line == wanted), "{wanted} not in {lines:#?}");
    }
    assert_eq!(summary["clientProfile"]["sources"], serde_json::json!(["inline"]));
}

/// A harness reads the profile (Context.ClientProfile) and changes what is read at call time (Context.SetClientProfile): the
/// answers follow from then on, members it lets answer appear, and what was set up at the start is refused by name
#[test]
fn a_harness_reads_and_changes_the_profile_through_its_context() {
    let summary = run_harness("context", include_str!("client_profile_tests/context.luau"), &["--player", "Ann"]);
    assert_eq!(summary["status"], "ok", "{summary}");
    assert_eq!(
        printed(&summary),
        [
            r#"read {"identity":{"name":"Ann"}}"#,
            "before false true",
            "after true false true JP",
            r#"json false {"assets":"all"}"#,
            "refused false Context.SetClientProfile: identity is set when the run starts (pass it with --client-profile); a harness changes policy, ownership, social, prompts, localization.countryRegion and a server's data",
            "bad false Context.SetClientProfile: ownership.gamePasses: expected a list of ids or \"all\", got \"some\"",
            "@done",
        ]
    );
    // (a flag alone is no profile layer: the summary names none)
    assert!(summary.get("clientProfile").is_none());
}

/// `--device` alone is in the summary, as the device of a profile is: what reads a recording must know that its client was a touch
/// screen's or a gamepad's, whose own GUI (the top bar, the player list) is another. The other shorthands alone still name no profile.
#[test]
fn a_device_flag_is_in_the_summary() {
    let harness = "return function() print('ran') end";
    let touch = run_harness("device-summary", harness, &["--device", "touch", "--viewport", "844x390"]);
    assert_eq!((&touch["clientProfile"]["sources"], &touch["clientProfile"]["profile"]["device"]["kind"]), (&serde_json::json!(["--device"]), &serde_json::json!("touch")));
    assert_eq!(touch["clientProfile"]["profile"]["device"]["viewport"], serde_json::json!([844.0, 390.0]));
    let over = run_harness("device-summary-preset", harness, &["--client-profile", "phone", "--device", "gamepad"]);
    assert_eq!((&over["clientProfile"]["sources"], &over["clientProfile"]["profile"]["device"]["kind"]), (&serde_json::json!(["phone", "--device"]), &serde_json::json!("gamepad")));
    assert!(run_harness("no-device-summary", harness, &["--viewport", "844x390", "--player", "Bob", "--place-id", "7"]).get("clientProfile").is_none());
}

/// R_ENGINE_CLIENT_PROFILE is the default profile, under the command line's layers; the shorthand variables sit between the two
#[test]
fn the_environment_gives_the_default_profile() {
    // (a child process: the variables are the process's)
    if std::env::var_os("R_ENGINE_CLIENT_PROFILE_TEST_CHILD").is_none() {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child.args(["--exact", "client_profile_script_tests::the_environment_gives_the_default_profile", "--nocapture"]);
        child.env("R_ENGINE_CLIENT_PROFILE_TEST_CHILD", "1").env("R_ENGINE_CLIENT_PROFILE", "console").env("R_INTERFACE_PLAYER", "FromEnv").env("R_INTERFACE_PLAYER_ID", "12");
        child.env_remove("R_ENGINE_DEVICE").env_remove("R_INTERFACE_PLACE_ID").env_remove("R_INTERFACE_CAMERA").env_remove("R_INTERFACE_PLAYER_DISPLAY");
        let output = child.output().unwrap();
        assert!(output.status.success(), "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        return;
    }
    let harness = r#"return function()
	local P = game:GetService("Players").LocalPlayer
	print(P.Name, P.UserId, game:GetService("GuiService"):IsTenFootInterface(), game:GetService("UserInputService").GamepadEnabled)
end"#;
    let summary = run_harness("env", harness, &[]);
    assert_eq!(printed(&summary), ["FromEnv 12 true true"]);
    assert_eq!(summary["clientProfile"]["sources"], serde_json::json!(["console"]));
    // (the command line goes over the environment: its layer, then its flag)
    let over = run_harness("env-over", harness, &["--client-profile", r#"{"identity":{"userId":13},"device":{"tenFootInterface":false}}"#, "--player", "FromFlag"]);
    assert_eq!(printed(&over), ["FromFlag 13 false true"]);
    assert_eq!(over["clientProfile"]["sources"], serde_json::json!(["console", "inline"]));
}

/// A prepared run serves only the jobs with its client profile: the profile is in the key, and a profile file's change is
/// what makes a prepared run stale (it is noted as read)
#[test]
fn prepared_runs_are_keyed_by_the_profile() {
    let args = |profile: &str| -> Vec<String> { ["--harness", "h.luau", "--client-profile", profile, "--out", "o"].iter().map(|s| s.to_string()).collect() };
    let phone = crate::record::prepare::Keys::of(&args("phone"), false);
    let console = crate::record::prepare::Keys::of(&args("console"), false);
    assert_ne!(phone.full, console.full);
    assert!(crate::record::prepare::Key::of(&args("phone"), false, false).serves(&phone));
    assert!(!crate::record::prepare::Key::of(&args("phone"), false, false).serves(&console));
    // (a file layer is noted where a prepared run notes what it read)
    let dir = scratch("noted");
    let file = dir.join("p.json");
    std::fs::write(&file, "{}").unwrap();
    crate::files::start_noting();
    let mut layers = crate::client_profile::Layers::default();
    layers.add_spec(&file.to_string_lossy()).unwrap();
    let noted = crate::files::stop_noting();
    std::fs::write(&file, r#"{"identity":{"userId":2}}"#).unwrap();
    assert!(noted.changed().is_some(), "a changed profile file makes the prepared run stale");
}

/// `--device` (and R_ENGINE_DEVICE) gives PreferredInput what a client of that device reports: Touch on a touch device or a
/// phone, Gamepad on a gamepad (the sim's 0.747 clients read the same); a desktop keeps KeyboardAndMouse
#[test]
fn a_device_flag_gives_its_preferred_input() {
    let harness = r#"return function()
	local UIS = game:GetService("UserInputService")
	print(UIS.PreferredInput.Name, UIS:GetLastInputType().Name, UIS.TouchEnabled, UIS.GamepadEnabled)
end"#;
    let device = |kind: &str| printed(&run_harness("device", harness, &["--device", kind]));
    assert_eq!(device("touch"), ["Touch Touch true false"]);
    assert_eq!(device("phone"), ["Touch Touch true false"]);
    assert_eq!(device("gamepad"), ["Gamepad Gamepad1 false true"]);
    assert_eq!(device("desktop"), ["KeyboardAndMouse MouseMovement false false"]);
}

/// Players:GetUserIdFromNameAsync knows the player's own name when the profile leaves it to the engine's "Player"
#[test]
fn the_players_default_name_finds_its_user_id() {
    let harness = r#"return function()
	local Players = game:GetService("Players")
	print(Players:GetUserIdFromNameAsync(Players.LocalPlayer.Name), Players:GetUserIdFromNameAsync("Someone"))
end"#;
    assert_eq!(printed(&run_harness("own-name", harness, &["--client-profile", r#"{"identity":{"userId":42}}"#])), ["42 1"]);
    assert_eq!(printed(&run_harness("own-name-flag", harness, &["--player", "Bob", "--client-profile", r#"{"identity":{"userId":43}}"#])), ["43 1"]);
}

/// A server answers the name lookups for the profile's player by its UserId, as its client does: a loopback pair whose
/// profile sets only the user id, and one that names the player
#[test]
fn a_server_looks_up_the_profiles_player_by_name() {
    let lines = |profile: &str| printed(&crate::loopback_tests::run_pair("names", include_str!("client_profile_tests/names.luau"), None, &["--client-profile", profile]));
    let id_only = lines(r#"{"identity":{"userId":5}}"#);
    assert!(id_only.contains(&"server: names Player Player Player false 5".to_string()), "{id_only:#?}");
    assert!(id_only.contains(&"client: names Player Player Player false 5".to_string()), "{id_only:#?}");
    let named = lines(r#"{"identity":{"userId":5,"name":"Ada","displayName":"Ada L","hasVerifiedBadge":true}}"#);
    assert!(named.contains(&"server: names Ada Ada Ada L true 5".to_string()), "{named:#?}");
    assert!(named.contains(&"client: names Ada Ada Ada L true 5".to_string()), "{named:#?}");
}

/// Context.SetClientProfile: a null that would remove a field set at the start is refused; removing ownership leaves its
/// members as with no profile, the ones it added reporting themselves again; an empty table is an empty object or list, and
/// Context.Null removes
#[test]
fn a_harness_patch_removes_and_empties_as_json_does() {
    let summary = run_harness("patches", include_str!("client_profile_tests/patches.luau"), &["--client-profile", r#"{"localization":{"localeId":"de-de"},"ownership":{"assets":[3],"gamePasses":[11]}}"#]);
    assert_eq!(summary["status"], "ok", "{summary}");
    let lines = every_line(&summary);
    assert_eq!(
        lines,
        [
            "print null false Context.SetClientProfile: localization.localeId is set when the run starts (pass it with --client-profile); a harness changes policy, ownership, social, prompts, localization.countryRegion and a server's data",
            "print owned true true",
            "missing MarketplaceService.PlayerOwnsAssetAsync is not emulated",
            "print removed false false",
            // (an empty policy sets nothing: the profile has none)
            "print empty true [] null",
            "print listed true 0 []",
            "print @done",
        ]
    );
}

/// The line of `source` (1-based) that holds `call`: the first at or after the line holding `anchor`, which each must name once, so a
/// trace's expected lines follow the code wherever it moves in the file and a trace that names any other line still fails
fn line_of(source: &str, anchor: &str, call: &str) -> usize {
    let lines: Vec<&str> = source.lines().collect();
    let anchors: Vec<usize> = lines.iter().enumerate().filter(|(_, line)| line.contains(anchor)).map(|(index, _)| index).collect();
    assert_eq!(anchors.len(), 1, "`{anchor}` is not on exactly one line");
    let at = lines.iter().enumerate().skip(anchors[0]).find(|(_, line)| line.contains(call)).map(|(index, _)| index + 1);
    at.unwrap_or_else(|| panic!("no `{call}` after `{anchor}`"))
}

/// The engine Luau's lines as warnings' traces name them: a string cast through services.luau's StringParam, from SharedTableRegistry's
/// methods and LogService's, under the prelude's harness call. Each expected line is found in the source by its function and its call
#[test]
fn engine_luau_trace_lines_stay_where_they_were() {
    let services = r_engine::lua::stubs::in_kinds::SERVICES;
    let prelude = r_engine::lua::globals::in_kinds::PRELUDE;
    let read = line_of(services, "function StringParam.Read(", "return CastStringParam(Value, Argument)");
    let name = line_of(services, "local function RegistryName(", "return StringParam.Read(Name, 1)");
    let get = line_of(services, r#"Method("SharedTableRegistry", "GetSharedTable""#, "Name = RegistryName(Name)");
    let set = line_of(services, r#"Method("SharedTableRegistry", "SetSharedTable""#, "SharedTables[RegistryName(Name)] = Value");
    let message = line_of(services, "local function LogLine(", "StringParam.Read(Message, Position - 1)");
    let info = line_of(services, r#"Method("LogService", Member, Priced("#, "LogLine(Kind, Message, Context, 2)");
    let priced = line_of(services, "local function Priced(", "local Results = Pack(pcall(Body, ...))");
    let body = line_of(prelude, "local function CallBody(", "local Packed = table.pack(xpcall(Callback");
    let summary = run_harness("Traces", include_str!("client_profile_tests/traces.luau"), &[]);
    let traces: Vec<&str> = summary["output"].as_array().unwrap().iter().filter_map(|line| line["trace"].as_str()).collect();
    let tail = format!("r-interface.record:1\nr-interface.prelude:{body} function CallBody\n");
    assert_eq!(
        traces,
        [
            format!("r-interface.services:{read} function Read\nr-interface.services:{name} function RegistryName\nr-interface.services:{get}\nReplicatedStorage.RInterfaceFixtures.Traces:3\n{tail}"),
            format!("r-interface.services:{read} function Read\nr-interface.services:{name} function RegistryName\nr-interface.services:{set}\nReplicatedStorage.RInterfaceFixtures.Traces:4\n{tail}"),
            format!("r-interface.services:{read} function Read\nr-interface.services:{message} function LogLine\nr-interface.services:{info}\nr-interface.services:{priced}\nReplicatedStorage.RInterfaceFixtures.Traces:7\nReplicatedStorage.RInterfaceFixtures.Traces:6\n{tail}"),
        ]
    );
}

/// The old server query reads badge definitions, not a player's ownership. An empty catalogue and an absent one are distinct.
#[test]
fn server_badge_status_uses_the_badge_catalogue() {
    let harness = r#"return function(Context)
	local Service = game:GetService("BadgeService")
	local function Check(Id)
		local Start = time()
		local Ok, Value = pcall(function() return Service:IsDisabled(Id) end)
		print(Ok, if Ok then Value elseif Value == "badgeId is invalid or does not exist." then "missing" else "argument", time() > Start)
	end
	Check(712)
	Check("419")
	Check(98)
	Check(nil)
end
"#;
    let read = |profile: &str| run_harness("badge_status", harness, &["--run-context", "server", "--client-profile", profile]);
    let supplied = read(r#"{"ownership":{"badges":[712,98]},"web":{"badges":{"712":{"IsEnabled":true},"419":{"IsEnabled":false}}}}"#);
    assert!(every_line(&supplied).iter().all(|line| !line.starts_with("missing ")), "{supplied}");
    assert_eq!(printed(&supplied), ["true false true", "true true true", "false missing true", "false argument false"]);
    let empty = read(r#"{"web":{"badges":{}}}"#);
    assert!(every_line(&empty).iter().all(|line| !line.starts_with("missing ")), "{empty}");
    assert_eq!(printed(&empty), ["false missing true", "false missing true", "false missing true", "false argument false"]);
    let absent = read(r#"{"ownership":{"badges":[712]},"web":{"groups":{}}}"#);
    assert!(every_line(&absent).iter().any(|line| line.starts_with("missing BadgeService.IsDisabled")), "{absent}");
    assert_eq!(printed(&absent), ["true false false", "true false false", "true false false", "false argument false"]);

    let client = r#"return function(Context)
	local Start = time()
	print(game:GetService("BadgeService"):IsDisabled(712), time() > Start)
end
"#;
    let supplied = r#"{"web":{"badges":{"712":{"IsEnabled":true}}}}"#;
    assert_eq!(printed(&run_harness("badge_status_client", client, &["--run-context", "client", "--client-profile", supplied])), ["true false"]);
}

/// What Roblox's web answers: with no profile `web` a server's GroupService:GetGroupInfoAsync and
/// Players:GetHumanoidDescriptionFromUserIdAsync raise the client's connection failure 2 s on, its ConfigService:GetConfigAsync 30 s on,
/// and a character that takes the avatar's appearance waits 121 frames for it, then is the client's stand-in avatar in the classic
/// colours (measured with the web cut off: character_appearance_offline.luau). A profile's `web` answers in its place, 0.3 s on: a
/// group's info as given (its Id the key's), a user's avatar as a HumanoidDescription, and that avatar is the character's appearance
/// after the web's 11 frames (character_load.luau), and the experience's config as a ConfigSnapshot of the profile's values.
#[test]
fn web_answers_are_the_profiles_or_a_client_without_the_webs() {
    let harness = r#"return function(Context)
	local Players = game:GetService("Players")
	Players.CharacterAutoLoads = false
	local Player = Context.Join()
	local function Timed(Label, F)
		local T = time()
		local Ok, Result = pcall(F)
		local Shown = if typeof(Result) == "Instance" then Result.ClassName .. " " .. tostring(Result.HeadColor) .. " " .. Result.HeightScale elseif type(Result) == "table" then Result.Name .. " " .. Result.Id .. " " .. Result.Owner.Name else tostring(Result)
		print(Label, Ok, Shown, math.round((time() - T) * 10) / 10)
		return Ok, Result
	end
	Timed("group", function() return game:GetService("GroupService"):GetGroupInfoAsync(5) end)
	Timed("avatar", function() return Players:GetHumanoidDescriptionFromUserIdAsync(Player.UserId) end)
	local Frames = 0
	local Counting = game:GetService("RunService").Heartbeat:Connect(function() Frames += 1 end)
	Player:LoadCharacter()
	Counting:Disconnect()
	print("load", Frames, tostring(Player.Character.Head.Color), tostring(Player.Character.UpperTorso.Color), tostring(Player.Character.LeftUpperLeg.Color))
	local Ok, Snapshot = Timed("config", function() return game:GetService("ConfigService"):GetConfigAsync() end)
	if Ok then
		print("config values", typeof(Snapshot), Snapshot:GetValue("Coins"), Snapshot:GetValue("Event").On, Snapshot:GetValue("Missing"), Snapshot.Error.Name, Snapshot.Outdated)
	end
end
"#;
    let offline = run_harness("web_none", harness, &["--run-context", "server", "--seconds", "40"]);
    assert_eq!(
        printed(&offline),
        [
            "group false GroupService:GetGroupInfoAsync() failed because HTTP unknown error (HttpError: ConnectFail) 2",
            "avatar false Players:GetHumanoidDescriptionFromUserId() failed because HTTP unknown error (HttpError: ConnectFail) 2",
            "load 121 0.960784, 0.803922, 0.188235 0.0509804, 0.411765, 0.67451 0.643137, 0.741176, 0.278431",
            "config false ConfigService: Failed to load config 30",
        ],
        "{offline}"
    );
    let profile = r#"{"web":{"groups":{"5":{"Name":"Studio","Owner":{"Name":"Owner","Id":9},"Roles":[]}},"avatars":{"1":{"HeadColor":[1,0,0],"TorsoColor":[0,0,1],"HeightScale":1.05}},"config":{"Coins":5,"Event":{"On":true}}}}"#;
    let answered = run_harness("web_profile", harness, &["--run-context", "server", "--seconds", "40", "--client-profile", profile]);
    let lines = printed(&answered);
    assert_eq!(
        lines,
        [
            "group true Studio 5 Owner 0.3",
            "avatar true HumanoidDescription 1, 0, 0 1.0499999523162842 0.3",
            "load 11 1, 0, 0 0, 0, 1 0, 0, 0",
            "config true ConfigSnapshot 0.3",
            "config values Object 5 true nil None false",
        ],
        "{answered}"
    );
}

/// A side alone shows a prompt and takes its player's answer itself (lua/prompts.luau): a server's purchase prompt closes half a second
/// on with the profile's yes or no, what was bought is owned and a product's receipt comes; a client's avatar editor reads only after
/// the player allowed it. Without `prompts` the prompts stay what they were
#[test]
fn a_profiles_player_answers_prompts() {
    let harness = r#"return function(Context)
	local Market = game:GetService("MarketplaceService")
	local Player = Context.Join()
	local Receipts = {}
	local Start = time()
	Market.ProcessReceipt = function(Info)
		table.insert(Receipts, Info.ProductId)
		return Enum.ProductPurchaseDecision.PurchaseGranted
	end
	Market.PromptGamePassPurchaseFinished:Connect(function(Who, Id, Bought)
		print("pass", Who == Player, Id, Bought, math.round((time() - Start) * 10) / 10, Market:UserOwnsGamePassAsync(Player.UserId, Id))
		local Pass = Market:GetPassOwnershipAsync(Player, Id)
		print("ownership", Id, Pass.Owned, Pass.Active)
	end)
	Market.PromptProductPurchaseFinished:Connect(function(UserId, Id, Bought)
		print("product", UserId == Player.UserId, Id, Bought)
	end)
	Start = time()
	print("prompted", pcall(Market.PromptGamePassPurchase, Market, Player, 11))
	Market:PromptGamePassPurchase(Player, 12)
	Market:PromptProductPurchase(Player, 21)
	task.wait(1)
	print("receipts", table.concat(Receipts, " "))
end
"#;
    let profile = r#"{"prompts":{"accepts":["PromptGamePassPurchase:11","PromptProductPurchase"]}}"#;
    let summary = run_harness("prompts_server", harness, &["--run-context", "server", "--client-profile", profile]);
    assert_eq!(summary["status"], "ok", "{summary}");
    assert_eq!(printed(&summary), ["prompted true", "pass true 11 true 0.5 true", "ownership 11 true true", "pass true 12 false 0.5 false", "ownership 12 false false", "product true 21 true", "receipts 21"], "{summary}");
    let without = run_harness("prompts_none", harness, &["--run-context", "server"]);
    assert!(!printed(&without).iter().any(|line| line.starts_with("pass") || line.starts_with("product")), "{without}");

    let client = r#"return function(Context)
	local Editor = game:GetService("AvatarEditorService")
	print("before", pcall(Editor.GetFavoriteAsync, Editor, 3, Enum.AvatarItemType.Asset))
	Editor.PromptAllowInventoryReadAccessCompleted:Connect(function(Result)
		print("allowed", Result.Name)
	end)
	Editor:PromptAllowInventoryReadAccess()
	task.wait(0.6)
	print("after", Editor:GetFavoriteAsync(3, Enum.AvatarItemType.Asset), Editor:GetFavoriteAsync(4, Enum.AvatarItemType.Asset))
end
"#;
    let profile = r#"{"prompts":{"accepts":"all"},"web":{"avatarEditor":{"favorites":{"Asset":[3]}}}}"#;
    let summary = run_harness("prompts_client", client, &["--client-profile", profile]);
    assert_eq!(summary["status"], "ok", "{summary}");
    assert_eq!(
        printed(&summary),
        ["before false AvatarEditorService:GetFavoriteAsync() needs the player to have accepted PromptAllowInventoryReadAccess", "allowed Success", "after true false"],
        "{summary}"
    );
}

/// A prompt about an outfit closes, refused or accepted, in a profile without an avatar editor; and a receipt handler counts the prompts
/// a harness patches in after the methods were first read
#[test]
fn prompts_answer_without_an_avatar_editor_and_with_prompts_patched_in() {
    let harness = r#"return function(Context)
	local Editor = game:GetService("AvatarEditorService")
	for _, Name in { "PromptRenameOutfit", "PromptDeleteOutfit", "PromptUpdateOutfit" } do
		Editor[`{Name}Completed`]:Connect(function(Result) print(Name, Result.Name) end)
	end
	print(pcall(Editor.PromptRenameOutfit, Editor, 5, Enum.HumanoidRigType.R15))
	print(pcall(Editor.PromptDeleteOutfit, Editor, 5))
	print(pcall(Editor.PromptUpdateOutfit, Editor, 5, Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15))
	task.wait(1)
end
"#;
    let summary = run_harness("prompts_no_editor", harness, &["--client-profile", r#"{"prompts":{"accepts":"all"}}"#]);
    assert_eq!(summary["status"], "ok", "{summary}");
    let lines = printed(&summary);
    assert_eq!(lines[..3], ["true", "true", "true"], "{summary}");
    for name in ["PromptRenameOutfit", "PromptDeleteOutfit", "PromptUpdateOutfit"] {
        assert_eq!(lines.iter().filter(|line| line.starts_with(name)).count(), 1, "{summary}");
    }
}
