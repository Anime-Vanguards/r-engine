--!nocheck
-- Rust engine: the client profile's answers in the service stubs (client_profile.rs). Loaded after services.luau and
-- server.luau (lua/stubs.rs) only in a run whose profile sets a field read here (ClientProfile::read_by_luau), or once a
-- harness's Context.SetClientProfile gives it one, so a run without one keeps every stub as it was. Each member here wraps
-- the stub it replaces (Original): it answers from R.Profile for the profile's player and leaves everything else (another
-- player, an unset field, the argument checks and yields) to the stub.
--
-- R.Profile is the profile's set fields in its JSON format, its player's UserId as the engine gives it (set or not), and where
-- the profile sets its identity its Name, DisplayName and HasVerifiedBadge. It is read at each call: Context.SetClientProfile
-- replaces it. R.Joined holds the same for each player a harness let in with a profile of its own (Context.Join), by UserId:
-- such a player's answers come from its own profile.

local R, Original = ...
local Method = R.Method
local Getter = R.Getter
local RawGet = R.RawGet

-- The profile of the player whose UserId is UserId: the one a harness let it in with, else the run's when it is its player's
local function ProfileOfUser(UserId)
	local Id = R.UserArgument(UserId, 1)
	local Joined = R.Joined and R.Joined[Id]
	if Joined then
		return Joined
	end
	local Profile = R.Profile
	if Profile and Id == Profile.UserId then
		return Profile
	end
	return nil
end

-- The profile of Player (ProfileOfUser)
local function ProfileOf(Player)
	if (R.Profile or R.Joined) and typeof(Player) == "Instance" and Player:IsA("Player") then
		return ProfileOfUser(RawGet(Player, "UserId"))
	end
	return nil
end

-- A section's field of the profile, or nil
local function Field(Profile, Section, Name)
	local Found = Profile and Profile[Section]
	return if Found then Found[Name] else nil
end

-- Whether a list of ids (or "all") holds Id
local function Holds(List, Id)
	if List == "all" then
		return true
	end
	for _, Item in List do
		if Item == Id or Item == tonumber(Id) then
			return true
		end
	end
	return false
end

-- The friend whose UserId is UserId of Profile's player (the run's player's when no profile is given)
local function Friend(UserId, Profile)
	local Id = R.UserArgument(UserId, 1)
	for _, Found in Field(Profile or R.Profile, "social", "friends") or {} do
		if Found.userId == Id then
			return Found
		end
	end
	return nil
end

-- An account of the profile's `web.users` by its user id; with a list of them every other id has no account (the Accounts flag)
local function Account(UserId)
	local Users = R.Profile and R.Profile.web and R.Profile.web.users
	if Users then
		return Users[string.format("%.0f", (R.UserArgument(UserId, 1)))], true
	end
	return nil, false
end

-- `Class`.`Name` answered by Answer(Stub, ...), Stub being the member it replaces
local function Wrap(Class, Name, Answer)
	local Stub = Original(Class, Name)
	Method(Class, Name, function(...)
		return Answer(Stub, ...)
	end)
end

-- A list as pages (Players:GetFriendsAsync's FriendPages): Size items a page
local function ListPages(Items, Size)
	local Page = 1
	local Pages
	Pages = {
		IsFinished = #Items <= Size,
		GetCurrentPage = function()
			return table.move(Items, (Page - 1) * Size + 1, math.min(Page * Size, #Items), 1, {})
		end,
		AdvanceToNextPageAsync = function()
			if not Pages.IsFinished then
				Page += 1
				Pages.IsFinished = Page * Size >= #Items
			end
		end,
	}
	return Pages
end

-- Identity: the player's verified state, and its name and its friends' (the profile's player by its UserId, on a server as on
-- its client, where the local player is the same)
Wrap("Player", "IsVerified", function(Stub, Self, ...)
	-- (the stub first: a client's call raises)
	local Answer = Stub(Self, ...)
	local Verified = Field(ProfileOf(Self), "identity", "verified")
	return if Verified ~= nil then Verified else Answer
end)
Wrap("Players", "GetNameFromUserIdAsync", function(Stub, Self, UserId, ...)
	local Profile = ProfileOfUser(UserId)
	if Profile and Profile.Name then
		return Profile.Name
	end
	local Found, Accounts = Friend(UserId), false
	if not Found then
		Found, Accounts = Account(UserId)
	end
	if Found then
		return Found.name
	end
	-- ("This method errors if no account exists with the given UserId")
	if Accounts then
		error("Players:GetUserIdFromNameAsync() failed: Unknown user", 0)
	end
	return Stub(Self, UserId, ...)
end)
Wrap("UserService", "GetUserInfosByUserIdsAsync", function(Stub, Self, UserIds, ...)
	local Result = {}
	for _, UserId in UserIds or {} do
		local Profile = ProfileOfUser(UserId)
		local Found, Accounts = Friend(UserId), false
		if not Found then
			Found, Accounts = Account(UserId)
		end
		if Profile and Profile.Name then
			table.insert(Result, { Id = UserId, Username = Profile.Name, DisplayName = Profile.DisplayName, HasVerifiedBadge = Profile.HasVerifiedBadge })
		elseif Found then
			table.insert(Result, { Id = UserId, Username = Found.name, DisplayName = Found.displayName or Found.name, HasVerifiedBadge = false })
		elseif not Accounts then
			for _, Info in Stub(Self, { UserId }, ...) do
				table.insert(Result, Info)
			end
		end
	end
	return Result
end)

-- Device: the network ping and VR (UserInputService's inputs are Rust: services/mod.rs)
Wrap("Player", "GetNetworkPing", function(Stub, Self, ...)
	local Ping = Field(ProfileOf(Self), "device", "networkPing")
	if Ping ~= nil then
		return Ping
	end
	return Stub(Self, ...)
end)
Getter("VRService", "VREnabled", function()
	local Inputs = Field(R.Profile, "device", "inputs")
	return Inputs ~= nil and Inputs.vr == true
end)

-- Settings: the camera's vertical multiplier, -1 for a player who inverts it
Wrap("UserGameSettings", "GetCameraYInvertValue", function(Stub, ...)
	if Field(R.Profile, "settings", "cameraYInverted") ~= nil then
		return if Field(R.Profile, "settings", "cameraYInverted") then -1 else 1
	end
	return Stub(...)
end)

-- Policy: the profile's keys over the stub's table (the stub's for any other player)
Wrap("PolicyService", "GetPolicyInfoForPlayerAsync", function(Stub, Self, Player, ...)
	local Answer = Stub(Self, Player, ...)
	local Profile = ProfileOf(Player)
	for Key, Value in if Profile and Profile.policy then Profile.policy else {} do
		Answer[Key] = if type(Value) == "table" then table.clone(Value) else Value
	end
	return Answer
end)

-- Ownership: the profile's lists (ids, or "all") for its player
-- (what a purchase prompt gave or a cancelled subscription took in this run goes first: prompts.luau R.Bought)
local function Owned(Kind, Profile, Id)
	local Bought = Profile and R.Bought and R.Bought[Profile.UserId] and R.Bought[Profile.UserId][Kind]
	local Has = Bought and Bought[if type(Id) == "number" then string.format("%.0f", Id) else tostring(Id)]
	if Has ~= nil then
		return Has
	end
	local List = Field(Profile, "ownership", Kind)
	if List == nil then
		return nil
	end
	return Holds(List, Id)
end
Wrap("MarketplaceService", "UserOwnsGamePassAsync", function(Stub, Self, UserId, GamePassId, ...)
	local Owns = Owned("gamePasses", ProfileOfUser(UserId), GamePassId)
	if Owns ~= nil then
		return Owns
	end
	return Stub(Self, UserId, GamePassId, ...)
end)
-- (a pass the player has is bought: no trial runs, services.luau)
Wrap("MarketplaceService", "GetPassOwnershipAsync", function(Stub, Self, Player, GamePassId, ...)
	local Owns = Owned("gamePasses", ProfileOf(Player), GamePassId)
	if Owns ~= nil then
		return { Owned = Owns, Active = Owns }
	end
	return Stub(Self, Player, GamePassId, ...)
end)
for Name, Kind in { PlayerOwnsAsset = "assets", PlayerOwnsBundle = "bundles" } do
	Wrap("MarketplaceService", Name, function(Stub, Self, Player, Id, ...)
		local Owns = Owned(Kind, ProfileOf(Player), Id)
		if Owns ~= nil then
			return Owns
		end
		return Stub(Self, Player, Id, ...)
	end)
end
-- (a badge awarded in this run, AwardBadgeAsync below, is the player's from then on: Awarded[UserId][BadgeId], when)
local Awarded = {}
local function OwnsBadge(Profile, BadgeId)
	local Given = Profile and Awarded[Profile.UserId]
	if Given and Given[tonumber(BadgeId)] then
		return true
	end
	return Owned("badges", Profile, BadgeId)
end
Wrap("BadgeService", "UserHasBadgeAsync", function(Stub, Self, UserId, BadgeId, ...)
	local Owns = OwnsBadge(ProfileOfUser(UserId), BadgeId)
	if Owns ~= nil then
		return Owns
	end
	return Stub(Self, UserId, BadgeId, ...)
end)

-- Members the stubs leave unemulated that answer once a profile gives what they read: each is added the first time a profile
-- (the run's, or a joined player's) sets its field (now, after Context.SetClientProfile or after Context.Join: R.ProfileMethods).
-- Without its field in any (before, or after a patch removed it) a call is an unemulated method's, as with no profile.
local Added = {}
-- Whether the run's profile or a joined player's gives ownership Kind
local function Gives(Kind)
	local Ownership = R.Profile and R.Profile.ownership
	if Ownership and Ownership[Kind] ~= nil then
		return true
	end
	for _, Joined in R.Joined or {} do
		if Joined.ownership and Joined.ownership[Kind] ~= nil then
			return true
		end
	end
	return false
end
local function Answering(Class, Name, Kind, Answer)
	local Unemulated = R.Unemulated(Class, Name)
	Method(Class, Name, function(...)
		if not Gives(Kind) then
			return Unemulated(...)
		end
		return Answer(...)
	end)
end
R.ProfileMethods = function()
	if Gives("bundles") and not Added.PlayerOwnsBundleAsync then
		Added.PlayerOwnsBundleAsync = true
		Answering("MarketplaceService", "PlayerOwnsBundleAsync", "bundles", function(_, Player, BundleId)
			return Owned("bundles", ProfileOf(Player), BundleId) == true
		end)
	end
	if Gives("assets") and not Added.PlayerOwnsAssetAsync then
		Added.PlayerOwnsAssetAsync = true
		Answering("MarketplaceService", "PlayerOwnsAssetAsync", "assets", function(_, Player, AssetId)
			return Owned("assets", ProfileOf(Player), AssetId) == true
		end)
	end
	-- (an answer as Roblox's documentation gives it: IsSubscribed, IsRenewing; a listed subscription renews)
	if Gives("subscriptions") and not Added.GetUserSubscriptionStatusAsync then
		Added.GetUserSubscriptionStatusAsync = true
		Answering("MarketplaceService", "GetUserSubscriptionStatusAsync", "subscriptions", function(_, Player, SubscriptionId)
			local Subscribed = Owned("subscriptions", ProfileOf(Player), SubscriptionId) == true
			return { IsSubscribed = Subscribed, IsRenewing = Subscribed }
		end)
	end
	-- (the ids of BadgeIds the user has, in their order: Roblox's documentation)
	if Gives("badges") and not Added.CheckUserBadgesAsync then
		Added.CheckUserBadgesAsync = true
		Answering("BadgeService", "CheckUserBadgesAsync", "badges", function(_, UserId, BadgeIds)
			local Profile = ProfileOfUser(UserId)
			local Has = {}
			for _, BadgeId in BadgeIds or {} do
				if OwnsBadge(Profile, BadgeId) then
					table.insert(Has, BadgeId)
				end
			end
			return Has
		end)
		-- (each badge of BadgeIds the user has with "The date and time the badge was awarded to the user": one awarded in this run
		-- its own, one the profile lists its `badgeDates`, the Unix epoch where that has none; "Maximum length of 100", the error's
		-- words ours)
		Answering("BadgeService", "GetUserBadgesAsync", "badges", function(_, UserId, BadgeIds)
			local Profile = ProfileOfUser(UserId)
			local Has = {}
			if #(BadgeIds or {}) > 100 then
				error("BadgeService:GetUserBadgesAsync() takes at most 100 badge ids", 0)
			end
			for _, BadgeId in BadgeIds or {} do
				if OwnsBadge(Profile, BadgeId) then
					local Given = (Awarded[Profile.UserId] or {})[tonumber(BadgeId)]
					local Listed = Field(Profile, "ownership", "badgeDates")
					local Text = Listed and Listed[tostring(BadgeId)]
					table.insert(Has, { BadgeId = BadgeId, AwardedDate = Given or (if Text then DateTime.fromIsoDate(Text) else DateTime.fromUnixTimestamp(0)) })
				end
			end
			return Has
		end)
		-- (Roblox's documentation: "The player must be presently connected to the experience", "must not already have the badge",
		-- and "The badge must be enabled", its `web.badges` info's IsEnabled; true where it was awarded. A client's call is
		-- the stand-in's: lua/sides.rs)
		for _, Name in if game:GetService("RunService"):IsServer() then { "AwardBadge", "AwardBadgeAsync" } else {} do
			Answering("BadgeService", Name, "badges", function(_, UserId, BadgeId)
				local Profile = ProfileOfUser(UserId)
				local Badges = R.Profile and R.Profile.web and R.Profile.web.badges
				local Info = Badges and Badges[tostring(BadgeId)]
				if not Profile or not game:GetService("Players"):GetPlayerByUserId(Profile.UserId) or OwnsBadge(Profile, BadgeId) or (Info and Info.IsEnabled == false) then
					return false
				end
				Awarded[Profile.UserId] = Awarded[Profile.UserId] or {}
				Awarded[Profile.UserId][tonumber(BadgeId)] = DateTime.now()
				return true
			end)
		end
	end
	R.WebMethods(Added)
	if R.PromptMethods then
		R.PromptMethods()
	end
end

-- Social: the player's groups (rank and role), friends and their pages, its group list
local function GroupOf(Profile, Id)
	for _, Found in Field(Profile, "social", "groups") or {} do
		if string.format("%.0f", Found.id) == Id then
			return Found
		end
	end
	return nil
end
-- (a group's `roles`, the highest first, its public ones alone, as GetRolesInGroupAsync lists them; its `rank` and `role` where it
-- has none. GetRankInGroupAsync and GetRoleInGroupAsync "return only the member's highest public role")
local function PublicRoles(Found)
	if not Found.roles then
		return { { Name = Found.role, Rank = Found.rank } }
	end
	local Roles = {}
	for _, Role in Found.roles do
		if Role.public ~= false then
			table.insert(Roles, { Id = Role.id, Name = Role.name, Rank = Role.rank })
		end
	end
	return Roles
end
-- (the player joins group Id in this run, PromptJoinAsync: with its lowest role of the web's info)
local function Join(Player, Id)
	local Profile = ProfileOf(Player)
	-- (a joined player's own web where its server's run has no profile that names the group)
	local Text = string.format("%.0f", Id)
	local Info = (Field(R.Profile, "web", "groups") or {})[Text] or (Field(Profile, "web", "groups") or {})[Text] or {}
	local Lowest = { Name = "Member", Rank = 1 }
	for Index, Role in Info.Roles or {} do
		if Index == 1 or Role.Rank < Lowest.Rank then
			Lowest = Role
		end
	end
	Profile.social = Profile.social or {}
	Profile.social.groups = Profile.social.groups or {}
	table.insert(Profile.social.groups, { id = Id, rank = Lowest.Rank, role = Lowest.Name, name = Info.Name })
end
local function Group(Player, Id)
	local Found = GroupOf(ProfileOf(Player), Id)
	local Highest = Found and Found.roles and PublicRoles(Found)[1]
	return if Highest then { rank = Highest.Rank, role = Highest.Name } else Found
end
for Name, Answer in { IsInGroup = true, IsInGroupAsync = true, GetRankInGroup = "rank", GetRankInGroupAsync = "rank", GetRoleInGroup = "role", GetRoleInGroupAsync = "role" } do
	Wrap("Player", Name, function(Stub, Self, GroupId, ...)
		-- (the stub checks the arguments and yields as a client does the first time a group is named)
		local Stubbed = Stub(Self, GroupId, ...)
		local Found = Group(Self, (R.Int64Argument(GroupId, 1)))
		if Found then
			return if Answer == true then true else Found[Answer]
		end
		return Stubbed
	end)
end
-- Friends: the stub casts the argument, checks the side and waits as a client does for the web's answer (services.luau's
-- friends methods). A guest session with a supplied but empty account directory
-- reaches the web signed out, including when it asks about another player.
local function FriendsFor(Player, Refusal)
	local Friends = Field(ProfileOf(Player), "social", "friends")
	local Users = Field(R.Profile, "web", "users")
	if not Friends and Users and R.Profile.UserId == 0 and next(Users) == nil then
		error(Refusal, 0)
	end
	return Friends
end
for _, Name in { "IsFriendsWith", "IsFriendsWithAsync" } do
	Wrap("Player", Name, function(Stub, Self, UserId, ...)
		local Stubbed = Stub(Self, UserId, ...)
		local Id = R.FriendUser(UserId)
		if Id >= 0 and FriendsFor(Self, "HTTP 403") then
			return Friend(Id, ProfileOf(Self)) ~= nil
		end
		return Stubbed
	end)
end
-- (an entry as Roblox's documentation lists it: VisitorId, UserName, DisplayName, IsOnline, and the keys a friend's
-- `presence` gives: LastLocation, PlaceId, GameId, LocationType, LastOnline; at most maxFriends of them, and 200)
for _, Name in { "GetFriendsOnline", "GetFriendsOnlineAsync" } do
	Wrap("Player", Name, function(Stub, Self, MaxFriends, ...)
		local Stubbed = Stub(Self, MaxFriends, ...)
		local Friends = FriendsFor(Self, "HTTP 401")
		if not Friends then
			return Stubbed
		end
		local Most = R.FriendCount(MaxFriends)
		local Online = {}
		for _, Found in Friends do
			if Found.online and #Online < Most then
				local Entry = { VisitorId = Found.userId, UserName = Found.name, DisplayName = Found.displayName or Found.name, IsOnline = true }
				for Key, Value in Found.presence or {} do
					Entry[Key] = Value
				end
				-- ("`PlaceId` won't be present when `LocationType` is `0` (mobile website)")
				if Entry.LocationType == 0 then
					Entry.PlaceId = nil
				end
				table.insert(Online, Entry)
			end
		end
		return Online
	end)
end
-- (the Players in the server who are the player's friends, in GetPlayers' order, without the player: Roblox's documentation)
Wrap("Player", "GetFriendsInServerAsync", function(Stub, Self, ...)
	local Stubbed = Stub(Self, ...)
	if not FriendsFor(Self, "HTTP 403") then
		return Stubbed
	end
	local InServer = {}
	for _, Player in game:GetService("Players"):GetPlayers() do
		if Player ~= Self and Friend(RawGet(Player, "UserId"), ProfileOf(Self)) then
			table.insert(InServer, Player)
		end
	end
	return InServer
end)
-- (an entry as Roblox's documentation lists it: User, the friend's user id; PlaceId and GameId, the place and the JobId of the
-- server it plays in, from its `presence` (left out where that has none); for each online friend whose universeId is the
-- game's GameId)
Wrap("Player", "GetFriendsInUniverseAsync", function(Stub, Self, ...)
	local Stubbed = Stub(Self, ...)
	local Friends = FriendsFor(Self, "HTTP 401")
	if not Friends then
		return Stubbed
	end
	local Universe = game.GameId
	local InUniverse = {}
	for _, Found in Friends do
		if Found.online and Found.universeId == Universe then
			local Presence = Found.presence or {}
			table.insert(InUniverse, { User = Found.userId, PlaceId = Presence.PlaceId, GameId = Presence.GameId })
		end
	end
	return InUniverse
end)
-- (the user ids of the friends who have `played` the game, Roblox's documentation)
Wrap("Player", "GetFriendsWhoPlayedAsync", function(Stub, Self, ...)
	local Friends = Field(ProfileOf(Self), "social", "friends")
	if not Friends then
		return Stub(Self, ...)
	end
	local Played = {}
	for _, Found in Friends do
		if Found.played then
			table.insert(Played, Found.userId)
		end
	end
	return Played
end)
-- (FriendPages entries: Id, Username, DisplayName, IsOnline, Roblox's documentation)
Wrap("Players", "GetFriendsAsync", function(Stub, Self, UserId, ...)
	local Friends = Field(ProfileOfUser(UserId), "social", "friends")
	if not Friends then
		return Stub(Self, UserId, ...)
	end
	local Items = {}
	for _, Found in Friends do
		table.insert(Items, { Id = Found.userId, Username = Found.name, DisplayName = Found.displayName or Found.name, IsOnline = Found.online == true })
	end
	return ListPages(Items, 50)
end)
-- (an entry as Roblox's documentation lists it: Id, Name, Rank, Role, IsPrimary; no emblem or clan keys, which the profile lacks)
Wrap("GroupService", "GetGroupsAsync", function(Stub, Self, UserId, ...)
	local Groups = Field(ProfileOfUser(UserId), "social", "groups")
	if not Groups then
		return Stub(Self, UserId, ...)
	end
	local List = {}
	for _, Found in Groups do
		table.insert(List, { Id = Found.id, Name = Found.name, Rank = Found.rank, Role = Found.role, IsPrimary = Found.isPrimary == true })
	end
	return List
end)
-- (IsMember and Roles, "ordered from the highest role to the lowest role. Only public roles are included", empty for a user who is
-- no member: Roblox's documentation)
Wrap("GroupService", "GetRolesInGroupAsync", function(Stub, Self, UserId, GroupId, ...)
	local Profile = ProfileOfUser(UserId)
	if not Field(Profile, "social", "groups") then
		return Stub(Self, UserId, GroupId, ...)
	end
	local Found = GroupOf(Profile, (R.Int64Argument(GroupId, 2)))
	return { IsMember = Found ~= nil, Roles = if Found then PublicRoles(Found) else {} }
end)

-- The profile's `web` (client_profile.rs): what Roblox's web answers the client and its server. A request it has no entry for goes
-- to the stub, which fails as a client that cannot reach the web fails (services.luau R.NoWeb); one it answers takes as long as a
-- 0.747 client's request took with the web (0.2 to 0.3 s for a group's info and an avatar).
local WEB_SECONDS = 0.3
local function Web(Name)
	local Found = R.Profile and R.Profile.web
	return if Found then Found[Name] else nil
end
local function Copied(Value)
	if type(Value) ~= "table" then
		return Value
	end
	local Copy = {}
	for Key, Item in Value do
		Copy[Key] = Copied(Item)
	end
	return Copy
end
-- What an avatar wears, by its asset's AssetType: the HumanoidDescription property that holds its id, or the list of ids
-- ("comma-separated", HumanoidDescription's page) an accessory's goes into
local WORN = {
	Head = "Head", Face = "Face", Torso = "Torso", LeftArm = "LeftArm", RightArm = "RightArm", LeftLeg = "LeftLeg", RightLeg = "RightLeg",
	Shirt = "Shirt", Pants = "Pants", TShirt = "GraphicTShirt",
	ClimbAnimation = "ClimbAnimation", FallAnimation = "FallAnimation", IdleAnimation = "IdleAnimation", JumpAnimation = "JumpAnimation",
	MoodAnimation = "MoodAnimation", RunAnimation = "RunAnimation", SwimAnimation = "SwimAnimation", WalkAnimation = "WalkAnimation",
}
local WORN_LISTS = {
	Hat = "HatAccessory", HairAccessory = "HairAccessory", FaceAccessory = "FaceAccessory", NeckAccessory = "NeckAccessory",
	ShoulderAccessory = "ShouldersAccessory", FrontAccessory = "FrontAccessory", BackAccessory = "BackAccessory", WaistAccessory = "WaistAccessory",
}
local function Wear(Description, Assets)
	local Lists, Emotes = {}, {}
	for _, Asset in Assets do
		local List = WORN_LISTS[Asset.type]
		if WORN[Asset.type] then
			Description[WORN[Asset.type]] = Asset.id
		elseif List then
			Lists[List] = if Lists[List] then `{Lists[List]},{string.format("%.0f", Asset.id)}` else string.format("%.0f", Asset.id)
		elseif Asset.type == "EmoteAnimation" then
			Emotes[Asset.name or tostring(Asset.id)] = { Asset.id }
		end
	end
	for Name, Ids in Lists do
		Description[Name] = Ids
	end
	if next(Emotes) then
		Description:SetEmotes(Emotes)
	end
end
-- A HumanoidDescription of an avatar's values: what it wears (`assets`, each an id and its AssetType's name), then each property by
-- its name (a colour as { r, g, b } from 0 to 1, a number, text) and Accessories as SetAccessories takes them (an AccessoryType by
-- its name too). Its `rigType` is no description's value: the rig's own (CreateHumanoidModelFromUserIdAsync)
R.DescriptionOf = function(Values)
	local Description = R.Create("HumanoidDescription")
	Wear(Description, Values.assets or {})
	for Name, Value in Values do
		if Name ~= "Accessories" and Name ~= "assets" and Name ~= "rigType" then
			if type(Value) == "table" and typeof(Description[Name]) == "Color3" then
				Value = Color3.new(Value[1], Value[2], Value[3])
			end
			Description[Name] = Value
		end
	end
	if type(Values.Accessories) == "table" then
		local List = {}
		for _, Item in Values.Accessories do
			local Entry = Copied(Item)
			if type(Entry.AccessoryType) == "string" then
				Entry.AccessoryType = Enum.AccessoryType[Entry.AccessoryType]
			end
			table.insert(List, Entry)
		end
		Description:SetAccessories(List, true)
	end
	return Description
end
-- The avatar the web gives user UserId's player, as the profile has it (its values), or nil (server.luau's character loads)
R.WebAvatarValues = function(Player)
	local Avatars = Web("avatars")
	return if Avatars then Avatars[tostring(RawGet(Player, "UserId"))] else nil
end
for _, Name in { "GetHumanoidDescriptionFromUserId", "GetHumanoidDescriptionFromUserIdAsync" } do
	Wrap("Players", Name, function(Stub, Self, UserId, ...)
		local Avatars = Web("avatars")
		local Values = if Avatars then Avatars[tostring(R.UserArgument(UserId, 1))] else nil
		if Values == nil then
			return Stub(Self, UserId, ...)
		end
		task.wait(WEB_SECONDS)
		return R.DescriptionOf(Values)
	end)
end
for _, Name in { "GetHumanoidDescriptionFromOutfitId", "GetHumanoidDescriptionFromOutfitIdAsync" } do
	Wrap("Players", Name, function(Stub, Self, OutfitId, ...)
		local Outfits = Web("outfits")
		local Values = Outfits and Outfits[string.format("%.0f", (R.Int64Argument(OutfitId, 1)))]
		if Values == nil then
			return Stub(Self, OutfitId, ...)
		end
		task.wait(WEB_SECONDS)
		return R.DescriptionOf(Values)
	end)
end
-- ("a character Model set-up with everything equipped to match the avatar of the user [...] whether that character is currently R6 or R15")
for _, Name in { "CreateHumanoidModelFromUserId", "CreateHumanoidModelFromUserIdAsync" } do
	Wrap("Players", Name, function(Stub, Self, UserId, ...)
		local Avatars = Web("avatars")
		local Values = Avatars and Avatars[string.format("%.0f", (R.UserArgument(UserId, 1)))]
		if Values == nil then
			return Stub(Self, UserId, ...)
		end
		task.wait(WEB_SECONDS)
		return R.Rigs().FromDescription(R.DescriptionOf(Values), Values.rigType == "R6")
	end)
end
-- (a group's info as the web answers it: the profile's table, a new copy each call, its Id the key's)
Wrap("GroupService", "GetGroupInfoAsync", function(Stub, Self, GroupId, ...)
	local Groups = Web("groups")
	local Info = if Groups and type(GroupId) == "number" then Groups[tostring(GroupId)] else nil
	if Info == nil then
		return Stub(Self, GroupId, ...)
	end
	task.wait(WEB_SECONDS)
	local Copy = Copied(Info)
	Copy.Id = GroupId
	return Copy
end)
-- (an item's info by its InfoType and id, an asset's when no type is given: "If an item with the given ID does not exist, this
-- method throws an error"; AssetId is "The asset ID if" the InfoType is Asset and ProductId "The product ID if" it is Product. The
-- error's words are ours)
for _, Name in { "GetProductInfo", "GetProductInfoAsync" } do
	Wrap("MarketplaceService", Name, function(Stub, Self, Id, InfoType, ...)
		local Products = Web("products")
		if Products == nil then
			return Stub(Self, Id, InfoType, ...)
		end
		task.wait(WEB_SECONDS)
		local Kind = if typeof(InfoType) == "EnumItem" then InfoType.Name else tostring(InfoType or "Asset")
		local Info = Products[Kind] and Products[Kind][tostring(Id)]
		if Info == nil then
			error(`MarketplaceService:{Name}() failed: no {Kind} has the id {Id}`, 0)
		end
		local Copy = Copied(Info)
		if Kind == "Asset" then
			Copy.AssetId = Id
		elseif Kind == "Product" then
			Copy.ProductId = Id
		end
		return Copy
	end)
end
Wrap("BadgeService", "GetBadgeInfoAsync", function(Stub, Self, BadgeId, ...)
	local Badges = Web("badges")
	local Info = Badges and Badges[tostring(BadgeId)]
	if Info == nil then
		return Stub(Self, BadgeId, ...)
	end
	task.wait(WEB_SECONDS)
	return Copied(Info)
end)

-- An experience event of the profile's `web.events` as Roblox's documentation lists its fields: its times as the dictionaries
-- DateTime:ToUniversalTime makes, HasStarted and HasEnded by the clock, a Display text the plain one where it has none
local function EventStarts(Event)
	return DateTime.fromIsoDate(Event.StartTime).UnixTimestampMillis
end
local function EventEnds(Event)
	return DateTime.fromIsoDate(Event.EndTime).UnixTimestampMillis
end
local function EventInfo(Event)
	local Now = DateTime.now().UnixTimestampMillis
	return {
		Id = Event.Id,
		Title = Event.Title or "",
		Subtitle = Event.Subtitle or "",
		Description = Event.Description or "",
		DisplayTitle = Event.DisplayTitle or Event.Title or "",
		DisplaySubtitle = Event.DisplaySubtitle or Event.Subtitle or "",
		DisplayDescription = Event.DisplayDescription or Event.Description or "",
		ThumbnailIds = Copied(Event.ThumbnailIds or {}),
		StartTime = DateTime.fromIsoDate(Event.StartTime):ToUniversalTime(),
		EndTime = DateTime.fromIsoDate(Event.EndTime):ToUniversalTime(),
		HasStarted = EventStarts(Event) <= Now,
		HasEnded = EventEnds(Event) <= Now,
		Status = R.GetEnumItem("ExperienceEventStatus", Event.Status or "Active"),
		UserRsvpStatus = if Event.UserRsvpStatus then R.GetEnumItem("RsvpStatus", Event.UserRsvpStatus) else nil,
	}
end
local function EventOf(EventId)
	for _, Event in Web("events") or {} do
		if Event.Id == EventId then
			return Event
		end
	end
	return nil
end
Wrap("SocialService", "GetUpcomingExperienceEventsAsync", function(Stub, Self, ...)
	local Events = Web("events")
	if Events == nil then
		return Stub(Self, ...)
	end
	task.wait(WEB_SECONDS)
	-- ("only events that are currently active or have not yet ended, excluding cancelled, moderated, or unpublished events", "the
	-- soonest start time appears first")
	local Now = DateTime.now().UnixTimestampMillis
	local Upcoming = {}
	for _, Event in Events do
		if (Event.Status or "Active") == "Active" and EventEnds(Event) > Now then
			table.insert(Upcoming, Event)
		end
	end
	table.sort(Upcoming, function(A, B)
		return EventStarts(A) < EventStarts(B)
	end)
	for Index, Event in Upcoming do
		Upcoming[Index] = EventInfo(Event)
	end
	return Upcoming
end)

-- Members no stub has that the profile's `web` answers: each is added once a profile gives its entry, and is unemulated without it
R.WebMethods = function(Added)
	local function Answer(Class, Member, Name, Function)
		if Web(Name) == nil or Added[Member] then
			return
		end
		Added[Member] = true
		local Unemulated = R.Unemulated(Class, Member)
		Method(Class, Member, function(...)
			if Web(Name) == nil then
				return Unemulated(...)
			end
			task.wait(WEB_SECONDS)
			return Function(...)
		end)
	end
	-- IsDisabled checks the badge itself, independently of any player's badges. Only the server asks for that information.
	if R.Side == "server" then
		Answer("BadgeService", "IsDisabled", "badges", function(_, BadgeId)
			local Info = Web("badges")[(R.Int64Argument(BadgeId, 1))]
			if not Info then
				error("badgeId is invalid or does not exist.", 0)
			end
			return Info.IsEnabled == false
		end)
	end
	-- (a user's avatar as Players:GetCharacterAppearanceInfoAsync's page lays it out, made from the same values as its
	-- HumanoidDescription: each asset with its AssetType's number and its name in words ("Face Accessory"), the limbs' BrickColor
	-- numbers, their colours and the six scales. A user the profile gives no avatar raises an error, whose words are ours)
	Answer("Players", "GetCharacterAppearanceInfoAsync", "avatars", function(_, UserId)
		local Values = Web("avatars")[string.format("%.0f", (R.UserArgument(UserId, 1)))]
		if Values == nil then
			error(`Players:GetCharacterAppearanceInfoAsync() failed: no avatar of user {UserId}`, 0)
		end
		local Description = R.DescriptionOf(Values)
		local Assets, Emotes, Numbers, Colors = {}, {}, {}, {}
		for _, Asset in Values.assets or {} do
			if Asset.type == "EmoteAnimation" then
				table.insert(Emotes, { assetId = Asset.id, assetName = Asset.name or "" })
			else
				local Words = string.gsub(Asset.type, "(%l)(%u)", "%1 %2")
				table.insert(Assets, { id = Asset.id, assetType = { name = Words, id = Enum.AssetType[Asset.type].Value }, name = Asset.name or "" })
			end
		end
		for Key, Limb in { head = "Head", torso = "Torso", leftArm = "LeftArm", rightArm = "RightArm", leftLeg = "LeftLeg", rightLeg = "RightLeg" } do
			local Color = Description[Limb .. "Color"]
			Numbers[Key .. "ColorId"] = BrickColor.new(Color).Number
			Colors[Key .. "Color3"] = Color
		end
		return {
			playerAvatarType = Values.rigType or "R15",
			defaultPantsApplied = false,
			defaultShirtApplied = false,
			scales = {
				bodyType = Description.BodyTypeScale,
				head = Description.HeadScale,
				height = Description.HeightScale,
				proportion = Description.ProportionScale,
				depth = Description.DepthScale,
				width = Description.WidthScale,
			},
			bodyColors = Numbers,
			bodyColor3s = Colors,
			assets = Assets,
			emotes = Emotes,
		}
	end)
	-- ("Can only be called from the server", "The dictionary can include a `BackgroundAssetId` field [...] and a `FrameAssetId` field";
	-- the errors' words are ours)
	Answer("Players", "GetProfileConfigurationFromUserIdAsync", "profileConfigurations", function(_, UserId)
		if R.Side ~= "server" then
			error("Players:GetProfileConfigurationFromUserIdAsync() can only be called from the server", 0)
		end
		return Copied(Web("profileConfigurations")[string.format("%.0f", (R.UserArgument(UserId, 1)))] or {})
	end)
	-- (pages of group infos "mirroring the format of those returned by GroupService:GetGroupInfoAsync()": `web.allies` and
	-- `web.enemies` list ids of `web.groups`)
	for Member, Name in { GetAlliesAsync = "allies", GetEnemiesAsync = "enemies" } do
		Answer("GroupService", Member, Name, function(_, GroupId)
			local Infos = {}
			for _, Id in Web(Name)[tostring(GroupId)] or {} do
				local Info = Copied((Web("groups") or {})[tostring(Id)] or {})
				Info.Id = Id
				table.insert(Infos, Info)
			end
			return ListPages(Infos, 50)
		end)
	end
	-- ("If the event cannot be found, belongs to a different experience, or the response is malformed, this method returns `nil`")
	Answer("SocialService", "GetExperienceEventAsync", "events", function(_, EventId)
		local Event = EventOf(EventId)
		return if Event then EventInfo(Event) else nil
	end)
	-- ("If the event has already started, this method will return an error"; "If the player has not RSVP'd to the event, this will
	-- return RsvpStatus.None"; the errors' words are ours)
	Answer("SocialService", "GetEventRsvpStatusAsync", "events", function(_, EventId)
		local Event = EventOf(EventId)
		if Event == nil then
			error(`SocialService:GetEventRsvpStatusAsync() failed: no event of this experience has the id {EventId}`, 0)
		elseif EventStarts(Event) <= DateTime.now().UnixTimestampMillis then
			error(`SocialService:GetEventRsvpStatusAsync() failed: event {EventId} has already started`, 0)
		end
		return R.GetEnumItem("RsvpStatus", Event.UserRsvpStatus or "None")
	end)
	-- ("Array of dictionary tables in the same order as the request", "Max batch size is 30", AssetId a string; an id the web does
	-- not know keeps its place with its AssetId alone: ours)
	Answer("AssetService", "GetAudioMetadataAsync", "audio", function(_, Ids)
		if #Ids > 30 then
			error("AssetService:GetAudioMetadataAsync() takes at most 30 ids", 0)
		end
		local List = {}
		for _, Id in Ids do
			local Key = string.match(tostring(Id), "%d+") or ""
			local Info = Copied(Web("audio")[Key] or {})
			Info.AssetId = Key
			table.insert(List, Info)
		end
		return List
	end)
end
R.ProfileMethods()

-- The experience's config as the web gives a server: a ConfigSnapshot of the profile's `web.config`, typeof "Object", whose
-- GetValue answers a key's value or nil. It comes after the web's other answers' 0.3 s. Nothing but a testing value updates it.
-- A server with no config to reach (an unpublished place) gets none, testing values set or not (services.luau).
--
-- Testing values (Studio 0.751, a play test's server of a published place: config_testing_values.luau): a snapshot keeps the
-- values it was made with. SetTestingValue, and ClearTestingValue of a key that has one, make every snapshot Outdated at once
-- and fire its UpdateAvailable, each call again, outdated already or not; Refresh then takes the values there are, turns
-- Outdated off and fires GetValueChangedSignal with the value for each key whose testing value is another than it held: one set
-- again, to an equal value too, or cleared, but not one set and cleared since. A new snapshot has the testing values from the
-- start. A table is a new copy at each GetValue. A value a config cannot hold (a datatype, an Instance, a function) is dropped
-- without a word. (Only a snapshot whose UpdateAvailable was read is kept, for its event: a server may ask for one every minute.)
local Testing, Writes, Listened = {}, 0, {} -- (Testing: key -> { Value }, a new table for each set)
local function Written(Key, Entry)
	Testing[Key] = Entry
	Writes += 1
	for _, UpdateAvailable in Listened do
		R.FireSignal(UpdateAvailable)
	end
end
local function ConfigSnapshot(Values)
	local Snapshot = newproxy(true)
	local Meta = getmetatable(Snapshot)
	local Changed = {}
	local Held, Seen = table.clone(Testing), Writes
	local function Read(Key)
		local Entry = Held[Key]
		return Copied(if Entry then Entry.Value else Values[Key])
	end
	local Members = {
		Error = Enum.ConfigSnapshotErrorState.None,
		GetValue = function(_, Key)
			return Read(tostring(Key))
		end,
		GetValueChangedSignal = function(_, Key)
			Key = tostring(Key)
			Changed[Key] = Changed[Key] or R.NewSignal("ValueChanged")
			return Changed[Key]
		end,
	}
	Members.Refresh = function()
		local Before = Held
		Held, Seen = table.clone(Testing), Writes
		for Key, Signal in Changed do
			if Held[Key] ~= Before[Key] then
				R.FireSignal(Signal, Read(Key))
			end
		end
	end
	Meta.__index = function(_, Key)
		if Key == "Outdated" then
			return Seen ~= Writes
		elseif Key == "UpdateAvailable" and not Members.UpdateAvailable then
			Members.UpdateAvailable = R.NewSignal("UpdateAvailable")
			table.insert(Listened, Members.UpdateAvailable)
		end
		local Value = Members[Key]
		if Value == nil then
			error(`{Key} is not a valid member of ConfigSnapshot`, 0)
		end
		return Value
	end
	Meta.__newindex = function(_, Key)
		error(`{Key} cannot be assigned to`, 0)
	end
	R.Register(Snapshot, "Object")
	Meta.__tostring = function()
		return "ConfigSnapshot"
	end
	Meta.__metatable = "The metatable is locked"
	return Snapshot
end
if R.Side == "server" then
	local HOLDS = { boolean = true, number = true, string = true, table = true }
	Method("ConfigService", "SetTestingValue", function(_, Key, Value)
		if HOLDS[type(Value)] then
			Written(tostring(Key), { Value = Copied(Value) })
		end
	end)
	Method("ConfigService", "ClearTestingValue", function(_, Key)
		Key = tostring(Key)
		if Testing[Key] then
			Written(Key, nil)
		end
	end)
end
Wrap("ConfigService", "GetConfigAsync", function(Stub, Self, ...)
	local Values = Web("config")
	if Values == nil or R.Side ~= "server" then
		return Stub(Self, ...)
	end
	task.wait(WEB_SECONDS)
	return ConfigSnapshot(Values)
end)

-- A client whose player arrived by a teleport: TeleportService.LocalPlayerArrivedFromTeleport "fires when the Players.LocalPlayer
-- enters the place following a teleport", with the loading screen it brought (none here) and the teleport's data. A frame in, once
-- the scripts of ReplicatedFirst, which its page says connect it, have run.
if R.Side ~= "server" and R.Profile and R.Profile.joinData and (R.Profile.joinData.SourcePlaceId or R.Profile.joinData.TeleportData) then
	task.spawn(function()
		task.wait()
		local Join = R.Profile and R.Profile.joinData
		R.FireEvent(game:GetService("TeleportService"), "LocalPlayerArrivedFromTeleport", nil, Join and Copied(Join.TeleportData))
	end)
end

-- Join data: what the profile's player arrived with (joinData), as a teleport carries it. Its server's Player:GetJoinData
-- answers a copy at each call, unless a harness gave the player join data of its own (Context.SetJoinData); its client's
-- TeleportService:GetLocalPlayerTeleportData a copy of its TeleportData.
Wrap("Player", "GetJoinData", function(Stub, Self, ...)
	local Given = Stub(Self, ...)
	local Join = R.Side == "server" and next(Given) == nil and (ProfileOf(Self) or {}).joinData
	return if Join then Copied(Join) else Given
end)
Wrap("TeleportService", "GetLocalPlayerTeleportData", function(Stub, Self, ...)
	local Join = R.Side ~= "server" and R.Profile and R.Profile.joinData
	if Join then
		return Copied(Join.TeleportData)
	end
	return Stub(Self, ...)
end)

return {
	ProfileOf = ProfileOf,
	Web = Web,
	WEB_SECONDS = WEB_SECONDS,
	Copied = Copied,
	ListPages = ListPages,
	Holds = Holds,
	Owned = Owned,
	GroupOf = GroupOf,
	Join = Join,
	EventOf = EventOf,
	EventStarts = EventStarts,
}
