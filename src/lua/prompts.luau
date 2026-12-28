--!nocheck
-- Rust engine: how a client profile's player answers the prompts Roblox shows (`prompts`, client_profile.rs), and the avatar
-- editor's answers from `web.avatarEditor`. Loaded after profile.luau (lua/stubs.rs load_profile). Nothing is drawn: a prompt is open
-- for SHOWN seconds and closes with the player's answer, yes where `prompts.accepts` names its method ("PromptJoinAsync"), or its
-- method and id ("PromptJoinAsync:970000003"), or is "all"; else the player dismisses it. What a prompt does next is what Roblox's
-- documentation says of it. A run whose profile has no `prompts` keeps every prompt as it was.
--
-- A purchase prompt a server opens shows on its player's client, whose answer comes back (R.SendChat over MarketplaceService, loopback
-- pairs: loopback/remotes.rs); a side alone does both parts itself. What is bought belongs to the player for the rest of the run, on
-- both sides (R.Bought, profile.luau Owned).

local R, Original, Profiles = ...
local Method = R.Method
local ProfileOf, Web, Copied, ListPages, Holds = Profiles.ProfileOf, Profiles.Web, Profiles.Copied, Profiles.ListPages, Profiles.Holds
local SHOWN = 0.5 -- (how long a prompt is open: ours)
local WEB_SECONDS = Profiles.WEB_SECONDS
local Players = game:GetService("Players")
-- (looked up where it is used: a service this script made at load would exist only in runs whose profile loads it, and every
-- instance made after it would take another id; stubs.rs load_profile refuses a load that makes one)
local function Market()
	return game:GetService("MarketplaceService")
end

R.Bought = R.Bought or {}

local function IdText(Id)
	return if type(Id) == "number" then string.format("%.0f", Id) else tostring(Id)
end

-- Whether the profile of Player has the player say yes to the prompt of method Name (for Id), nil without `prompts`
local function Accepts(Player, Name, Id)
	local Prompts = (ProfileOf(Player) or {}).prompts
	if Prompts == nil then
		return nil
	end
	local List = Prompts.accepts or {}
	return List == "all" or table.find(List, Name) ~= nil or (Id ~= nil and table.find(List, `{Name}:{IdText(Id)}`) ~= nil)
end

-- An enum item given as one, by its name or by its value
local function ItemName(EnumName, Value, Default)
	if Value == nil then
		return Default
	elseif typeof(Value) == "EnumItem" then
		return Value.Name
	end
	for _, Item in Enum[EnumName]:GetEnumItems() do
		if Item.Name == Value or Item.Value == Value then
			return Item.Name
		end
	end
	return Default
end

-- Receipts of developer products (a server's): "`ProcessReceipt` has no time-based retry mechanism", a receipt not granted comes again
-- as the user buys another product or joins again, and without a callback it is "auto-acknowledged"
local Unresolved = {}
local Handlers = {}
local function HandlerFor(Receipt)
	local CatchAll
	for _, Handler in Handlers do
		if Handler.Connection.Connected and Handler.Type == Enum.ReceiptType.DeveloperProduct then
			if Handler.Filter == nil then
				CatchAll = Handler
			elseif Handler.Filter[IdText(Receipt.ProductId)] then
				return Handler
			end
		end
	end
	return CatchAll
end
local function Deliver(UserId)
	for _, Receipt in table.clone(Unresolved[UserId] or {}) do
		if not Receipt.Busy then
			Receipt.Busy = true
			task.spawn(function()
				local Info = Copied(Receipt.Info)
				local Handler = HandlerFor(Receipt.Info)
				local Ok, Answer, Granted
				if Handler then
					Info.ReceiptType = Enum.ReceiptType.DeveloperProduct
					Ok, Answer = pcall(Handler.Function, Info)
					Granted = Ok and Answer == Enum.ReceiptDecision.Processed
				else
					local Callback = R.GetCallback(Market(), "ProcessReceipt")
					if Callback then
						Ok, Answer = pcall(Callback, Info)
						Granted = Ok and Answer == Enum.ProductPurchaseDecision.PurchaseGranted
					else
						Ok, Granted = true, true
					end
				end
				Receipt.Busy = nil
				local At = table.find(Unresolved[UserId], Receipt)
				if Granted and At then
					table.remove(Unresolved[UserId], At)
				end
				if not Ok then
					error(Answer, 0)
				end
			end)
		end
	end
end
local function Receive(Player, ProductId)
	local UserId = Player.UserId
	local Known = (Web("products") or {}).Product
	local Info = Known and Known[IdText(ProductId)]
	Unresolved[UserId] = Unresolved[UserId] or {}
	table.insert(Unresolved[UserId], {
		Info = {
			PurchaseId = game:GetService("HttpService"):GenerateGUID(false),
			PlayerId = UserId,
			ProductId = ProductId,
			PlaceIdWherePurchased = game.PlaceId,
			CurrencySpent = if Info then Info.PriceInRobux or 0 else 0,
			CurrencyType = Enum.CurrencyType.Robux,
			ProductPurchaseChannel = Enum.ProductPurchaseChannel.InExperience,
		},
	})
	Deliver(UserId)
end

-- MarketplaceService's purchase prompts: what each sells (its `ownership` list), the event it closes with and that event's arguments
local function OfPlayer(Player, Id, Done)
	return Player, Id, Done
end
local Purchases = {
	PromptPurchase = { Sells = "assets", Event = "PromptPurchaseFinished", Arguments = OfPlayer },
	PromptGamePassPurchase = { Sells = "gamePasses", Event = "PromptGamePassPurchaseFinished", Arguments = OfPlayer },
	PromptBundlePurchase = { Sells = "bundles", Event = "PromptBundlePurchaseFinished", Arguments = OfPlayer },
	PromptProductPurchase = {
		Event = "PromptProductPurchaseFinished",
		Arguments = function(Player, Id, Done)
			return Player.UserId, Id, Done
		end,
	},
	PromptPremiumPurchase = { Event = "PromptPremiumPurchaseFinished", Arguments = function() end },
	PromptSubscriptionPurchase = { Sells = "subscriptions", Status = true, Event = "PromptSubscriptionPurchaseFinished", Arguments = OfPlayer },
	PromptCancelSubscription = { Sells = "subscriptions", Ends = true, Status = true },
	PromptRobloxSubscriptionPurchase = {
		Event = "PromptRobloxSubscriptionPurchaseFinished",
		Arguments = function(Player, _, Done)
			return Player, Done
		end,
	},
	PromptBulkPurchase = { Event = "PromptBulkPurchaseFinished" },
}
local function Give(Player, Kind, Id, Has)
	local UserId = Player.UserId
	R.Bought[UserId] = R.Bought[UserId] or {}
	R.Bought[UserId][Kind] = R.Bought[UserId][Kind] or {}
	R.Bought[UserId][Kind][IdText(Id)] = Has
end
-- (each line item's answer: "The corresponding Enum.MarketplaceProductType", "The ID of the asset or bundle (string)" and its status)
local function Bulk(Player, LineItems, Done)
	local Items, Spent = {}, 0
	for _, Line in LineItems do
		local Kind = if Line.Type == Enum.MarketplaceProductType.AvatarBundle then "bundles" else "assets"
		local Status = Enum.MarketplaceItemPurchaseStatus.Success
		if not Done then
			break
		elseif Profiles.Owned(Kind, ProfileOf(Player), Line.Id) then
			Status = Enum.MarketplaceItemPurchaseStatus.AlreadyOwned
		else
			local Info = ((Web("products") or {})[if Kind == "bundles" then "Bundle" else "Asset"] or {})[IdText(Line.Id)]
			Spent += if Info then Info.PriceInRobux or 0 else 0
			Give(Player, Kind, Line.Id, true)
		end
		table.insert(Items, { type = Line.Type, id = tostring(Line.Id), status = Status })
	end
	local Status = if Done then Enum.MarketplaceBulkPurchasePromptStatus.Completed else Enum.MarketplaceBulkPurchasePromptStatus.Aborted
	R.FireEvent(Market(), "PromptBulkPurchaseFinished", Player, Status, { RobuxSpent = Spent, Items = Items })
end
-- A prompt has closed, on each side: what was bought is the player's before the event tells ("When `PromptGamePassPurchaseFinished`
-- fires, it updates the cache"), then the server's part
local function Closed(Name, Player, Done, Id)
	local Purchase = Purchases[Name]
	if Name == "PromptBulkPurchase" then
		Bulk(Player, Id, Done)
		return
	end
	if Done and Purchase.Sells then
		Give(Player, Purchase.Sells, Id, not Purchase.Ends)
	end
	if Purchase.Event then
		R.FireEvent(Market(), Purchase.Event, Purchase.Arguments(Player, Id, Done))
	end
	if Done and R.Side == "server" then
		if Purchase.Status then
			R.FireEvent(Players, "UserSubscriptionStatusChanged", Player, Id)
		elseif Name == "PromptPremiumPurchase" then
			-- ("once they close the modal, the server will update their membership and trigger this event")
			R.RawSet(Player, "MembershipType", Enum.MembershipType.Premium)
			R.FireEvent(Players, "PlayerMembershipChanged", Player)
		elseif Name == "PromptProductPurchase" then
			Receive(Player, Id)
		end
	end
end
local function Show(Name, Player, Id)
	local Done = Accepts(Player, Name, if Name == "PromptBulkPurchase" then nil else Id) == true
	task.delay(SHOWN, function()
		Closed(Name, Player, Done, Id)
		if R.Side ~= "server" and R.SendChat then
			R.SendChat(Market(), nil, Name, Done, Id)
		end
	end)
end
-- (what came over the link: a server's prompt for this client's player, or a client's closed one, after its player)
R.PromptArrived = function(_, ...)
	if R.Side == "server" then
		local Player, Name, Done, Id = ...
		if Name == "PromptJoinAsync" then
			Profiles.Join(Player, Id)
		else
			Closed(Name, Player, Done, Id)
		end
	else
		local Name, Id = ...
		Show(Name, Players.LocalPlayer, Id)
	end
end

local function Purchase(Name, Player, Id)
	if R.Side == "server" and R.SendChat then
		R.SendChat(Market(), Player, Name, Id)
	else
		Show(Name, Player, Id)
	end
end

-- The player's answer to a prompt that yields for it
local function Ask(Name, Id)
	local Done = Accepts(Players.LocalPlayer, Name, Id)
	task.wait(SHOWN)
	return Done == true
end

-- The avatar editor: what the profile's `web.avatarEditor` gives, changed by the prompts the player says yes to
local Allowed = false
local function Editor(Name)
	local Found = Web("avatarEditor")
	return Found and Found[Name]
end
local function Readable(Name)
	if not Allowed then
		error(`AvatarEditorService:{Name}() needs the player to have accepted PromptAllowInventoryReadAccess`, 0)
	end
end
local function Finished(Name, Done, ...)
	R.FireEvent(game:GetService("AvatarEditorService"), `{Name}Completed`, if Done then Enum.AvatarPromptResult.Success else Enum.AvatarPromptResult.PermissionDenied, ...)
end
-- (none where the profile has no avatar editor: a prompt about one still closes)
local function Outfits()
	local Found = Web("avatarEditor")
	if Found == nil then
		return {}
	end
	Found.outfits = Found.outfits or {}
	return Found.outfits
end
local function OutfitAt(Id)
	for Index, Outfit in Outfits() do
		if Outfit.Id == Id then
			return Index, Outfit
		end
	end
	return nil
end
local function OwnsItem(Kind, Id)
	return Profiles.Owned(if Kind == "Bundle" then "bundles" else "assets", ProfileOf(Players.LocalPlayer), Id) == true
end
local function Items(Kind)
	local List = {}
	for _, Item in Editor("items") or {} do
		if Kind == nil or (Item.ItemType or "Asset") == Kind then
			table.insert(List, Item)
		end
	end
	return List
end
-- (how far two colours lie apart, as CIE 1976 has it, for the rules' MinimumDeltaEBodyColorDifference)
local function Lab(Color)
	local function Linear(Value)
		return if Value <= 0.04045 then Value / 12.92 else ((Value + 0.055) / 1.055) ^ 2.4
	end
	local function Root(Value)
		return if Value > 216 / 24389 then Value ^ (1 / 3) else (24389 / 27 * Value + 16) / 116
	end
	local Red, Green, Blue = Linear(Color.R), Linear(Color.G), Linear(Color.B)
	local X = Root((0.4124 * Red + 0.3576 * Green + 0.1805 * Blue) / 0.95047)
	local Y = Root(0.2126 * Red + 0.7152 * Green + 0.0722 * Blue)
	local Z = Root((0.0193 * Red + 0.1192 * Green + 0.9505 * Blue) / 1.08883)
	return Vector3.new(116 * Y - 16, 500 * (X - Y), 200 * (Y - Z))
end
-- "Default clothing is necessary if the HumanoidDescription does not currently have Shirt and Pants equipped and the body colors are too
-- similar": the torso's and a leg's
local function Clothed(Description, Rules)
	local Least = Rules.MinimumDeltaEBodyColorDifference or 0
	local Torso = Lab(Description.TorsoColor)
	local Similar = (Lab(Description.LeftLegColor) - Torso).Magnitude < Least or (Lab(Description.RightLegColor) - Torso).Magnitude < Least
	if (Description.Shirt ~= 0 and Description.Pants ~= 0) or not Similar then
		return nil
	end
	local Lists = Rules.DefaultClothingAssetLists or {}
	local Given = Description:Clone()
	Given.Shirt = if Given.Shirt ~= 0 then Given.Shirt else (Lists.DefaultShirtAssetIds or {})[1] or 0
	Given.Pants = if Given.Pants ~= 0 then Given.Pants else (Lists.DefaultPantAssetIds or {})[1] or 0
	return Given
end
local SEARCH_LIMITS = { 10, 28, 30, 60, 120 }
local function Search(Params)
	if ItemName("SalesTypeFilter", Params.SalesTypeFilter, "All") == "TimedOptions" then
		return {}
	end
	local CreatorType = ItemName("CreatorTypeFilter", Params.CreatorType, "All")
	if Params.CreatorId ~= 0 and CreatorType == "All" then
		error("HTTP 400 (Bad Request)", 0)
	end
	local function Any(List, Name)
		for _, Item in List do
			if Item.Name == Name then
				return true
			end
		end
		return false
	end
	local Assets, Bundles = Params.AssetTypes, Params.BundleTypes
	local Found = {}
	for _, Item in Items() do
		local Price = Item.Price
		local Typed = #Assets + #Bundles == 0 or (Item.AssetType and Any(Assets, Item.AssetType)) or (Item.BundleType and Any(Bundles, Item.BundleType))
		if
			string.find(string.lower(Item.Name or ""), string.lower(Params.SearchKeyword), 1, true)
			and Typed
			and (if Price == nil then Params.IncludeOffSale else Price >= Params.MinPrice and Price <= Params.MaxPrice)
			and (Params.CreatorName == "" or Item.CreatorName == Params.CreatorName)
			and (Params.CreatorId == 0 or Item.CreatorTargetId == Params.CreatorId)
			and (CreatorType == "All" or Item.CreatorType == CreatorType)
		then
			table.insert(Found, Item)
		end
	end
	local Sort = ItemName("CatalogSortType", Params.SortType, "Relevance")
	local Key = { PriceHighToLow = "Price", PriceLowToHigh = "Price", RecentlyCreated = "Created", MostFavorited = "FavoriteCount", Bestselling = "PurchaseCount" }
	if Key[Sort] then
		local Name, Rising = Key[Sort], Sort == "PriceLowToHigh"
		local Place = {}
		for Index, Item in Found do
			Place[Item] = Index
		end
		table.sort(Found, function(A, B)
			local First, Second = A[Name] or (if Name == "Created" then "" else 0), B[Name] or (if Name == "Created" then "" else 0)
			if First == Second then
				return Place[A] < Place[B]
			elseif Rising then
				return First < Second
			end
			return First > Second
		end)
	end
	return Found
end

-- Whether a player's profile has prompts, now (a harness patches them in, or lets a player in with them)
local function Given()
	if R.Profile and R.Profile.prompts ~= nil then
		return true
	end
	for _, Joined in R.Joined or {} do
		if Joined.prompts ~= nil then
			return true
		end
	end
	return false
end
local Added = false
R.PromptMethods = function()
	if Added or not (Given() or Web("avatarEditor")) then
		return
	end
	Added = true

	-- Class.Name answered by Function while Asked() holds, else as it was without the profile
	local function Answer(Class, Name, Asked, Function)
		local Before = Original(Class, Name) or R.Unemulated(Class, Name)
		Method(Class, Name, function(...)
			if not Asked(...) then
				return Before(...)
			end
			return Function(...)
		end)
	end
	local function ByPlayer(_, Player)
		return Accepts(Player, "") ~= nil
	end
	local function Local()
		return Accepts(Players.LocalPlayer, "") ~= nil
	end
	local function FromWeb(Name)
		return function()
			return Editor(Name) ~= nil
		end
	end

	for Name in Purchases do
		if Name ~= "PromptBulkPurchase" then
			Answer("MarketplaceService", Name, ByPlayer, function(_, Player, Id)
				Purchase(Name, Player, Id)
			end)
		end
	end
	-- ("only allows prompting from server scripts"; "A maximum of 20 items"; "`PurchaseOptions` currently supports only one entry. If
	-- more than one option is provided, the API throws an error"; "`PurchaseOption.TimedOption` is no longer accepted, and passing it
	-- throws an error". The errors' words are ours)
	Answer("MarketplaceService", "PromptBulkPurchase", ByPlayer, function(_, Player, LineItems)
		if R.Side ~= "server" then
			error("MarketplaceService:PromptBulkPurchase() can only be called from the server", 0)
		elseif #LineItems > 20 then
			error("MarketplaceService:PromptBulkPurchase() takes at most 20 items", 0)
		end
		for _, Line in LineItems do
			local Options = Line.PurchaseOptions or {}
			if #Options > 1 then
				error("MarketplaceService:PromptBulkPurchase() takes one purchase option for an item", 0)
			elseif Options[1] and Options[1].Type == Enum.PurchaseOption.TimedOption then
				error("MarketplaceService:PromptBulkPurchase() no longer takes a timed option", 0)
			end
		end
		Purchase("PromptBulkPurchase", Player, LineItems)
	end)
	-- (throws "if: - A handler is already registered for the same ReceiptType and product ID combination. - A catch-all handler is already
	-- registered for the same ReceiptType"; a disconnected one is registered no more. The errors' words are ours)
	if R.Side == "server" then
		Answer("MarketplaceService", "BindReceiptHandler", Given, function(_, ReceiptType, Function, Filter)
			local Only
			if Filter ~= nil then
				Only = {}
				for _, Id in Filter do
					Only[IdText(Id)] = true
				end
			end
			for _, Handler in Handlers do
				if Handler.Connection.Connected and Handler.Type == ReceiptType then
					if Only == nil and Handler.Filter == nil then
						error(`MarketplaceService:BindReceiptHandler() already has a handler of every {ReceiptType.Name} receipt`, 0)
					end
					for Id in Only or {} do
						if Handler.Filter and Handler.Filter[Id] then
							error(`MarketplaceService:BindReceiptHandler() already has a handler of {ReceiptType.Name} receipts for product {Id}`, 0)
						end
					end
				end
			end
			local Handler = { Type = ReceiptType, Function = Function, Filter = Only, Connection = R.NewSignal("ReceiptHandler"):Connect(Function) }
			table.insert(Handlers, Handler)
			return Handler.Connection
		end)
		-- ("A user joins the server": their unresolved purchases come again)
		Players.PlayerAdded:Connect(function(Player)
			Deliver(Player.UserId)
		end)
	end

	if R.Side ~= "server" then
		-- ("GroupMembershipStatus indicating the player's group membership status after the prompt is closed"; "If the player is
		-- ineligible, this method will return GroupMembershipStatus.None", here for a group `web.groups` lacks)
		Answer("GroupService", "PromptJoinAsync", Local, function(_, GroupId)
			local Status = Enum.GroupMembershipStatus
			local Player = Players.LocalPlayer
			if Profiles.GroupOf(ProfileOf(Player), IdText(GroupId)) then
				return Status.AlreadyMember
			end
			local Known = (Web("groups") or {})[IdText(GroupId)] ~= nil
			if not (Ask("PromptJoinAsync", GroupId) and Known) then
				return Status.None
			end
			Profiles.Join(Player, GroupId)
			if R.SendChat then
				R.SendChat(Market(), nil, "PromptJoinAsync", true, GroupId)
			end
			return Status.Joined
		end)

		-- ("the ability to be prompted depends on various factors like [...] whether they've already enabled notifications")
		local Notified = false
		Answer("ExperienceNotificationService", "CanPromptOptInAsync", Local, function()
			task.wait(WEB_SECONDS)
			return not Notified
		end)
		Answer("ExperienceNotificationService", "PromptOptIn", Local, function(Self)
			if Notified then
				return
			end
			task.delay(SHOWN, function()
				Notified = Accepts(Players.LocalPlayer, "PromptOptIn") == true
				R.FireEvent(Self, "OptInPromptClosed")
			end)
		end)

		-- ("Optional Player.UserId of the potential recipient, used to check whether the sender can invite that specific recipient":
		-- `prompts.invites`, every user where it is not given)
		Answer("SocialService", "CanSendGameInviteAsync", ByPlayer, function(_, Player, RecipientId)
			local Invites = (ProfileOf(Player) or {}).prompts.invites or "all"
			task.wait(WEB_SECONDS)
			if RecipientId == nil then
				return Invites == "all" or #Invites > 0
			end
			return Holds(Invites, R.UserArgument(RecipientId, 2))
		end)
		-- ("No longer populated; an empty array": the recipients)
		Answer("SocialService", "PromptGameInvite", ByPlayer, function(Self, Player)
			task.delay(SHOWN, function()
				R.FireEvent(Self, "GameInvitePromptClosed", Player, {})
			end)
		end)
		-- ("If the event has already started, this method will return an error"; closed without a change it returns None "or their old
		-- RsvpStatus". The errors' words are ours)
		Answer("SocialService", "PromptRsvpToEventAsync", function()
			return Local() and Web("events") ~= nil
		end, function(_, EventId)
			local Event = Profiles.EventOf(EventId)
			if Event == nil then
				error(`SocialService:PromptRsvpToEventAsync() failed: no event of this experience has the id {EventId}`, 0)
			elseif Profiles.EventStarts(Event) <= DateTime.now().UnixTimestampMillis then
				error(`SocialService:PromptRsvpToEventAsync() failed: event {EventId} has already started`, 0)
			end
			if Ask("PromptRsvpToEventAsync", EventId) then
				Event.UserRsvpStatus = "Going"
			end
			return R.GetEnumItem("RsvpStatus", Event.UserRsvpStatus or "None")
		end)
		-- (PromptExperienceDetailsResult: the player "dismissed the experience details prompt" or "clicked the Join button")
		Answer("TeleportService", "PromptExperienceDetailsAsync", ByPlayer, function(_, _, UniverseId)
			local Joined = Ask("PromptExperienceDetailsAsync", UniverseId)
			return if Joined then Enum.PromptExperienceDetailsResult.TeleportAttempted else Enum.PromptExperienceDetailsResult.PromptClosed
		end)

		-- AvatarEditorService's prompts
		local function Prompted(Name, Run)
			Answer("AvatarEditorService", Name, Local, function(_, ...)
				local Arguments = table.pack(...)
				task.delay(SHOWN, function()
					Run(Accepts(Players.LocalPlayer, Name, if type(Arguments[1]) == "number" then Arguments[1] else nil) == true, table.unpack(Arguments, 1, Arguments.n))
				end)
			end)
		end
		Prompted("PromptAllowInventoryReadAccess", function(Done)
			Allowed = Allowed or Done
			Finished("PromptAllowInventoryReadAccess", Done)
		end)
		Prompted("PromptSetFavorite", function(Done, Id, ItemType, Should)
			local Found = Web("avatarEditor")
			if Done and Found then
				local Kind = ItemName("AvatarItemType", ItemType, "Asset")
				Found.favorites = Found.favorites or {}
				Found.favorites[Kind] = Found.favorites[Kind] or {}
				local List = Found.favorites[Kind]
				local At = table.find(List, Id)
				if Should and not At then
					table.insert(List, Id)
				elseif not Should and At then
					table.remove(List, At)
				end
			end
			Finished("PromptSetFavorite", Done)
		end)
		Prompted("PromptSaveAvatar", function(Done, Description)
			Finished("PromptSaveAvatar", Done, Description)
		end)
		-- (the name the player types: `prompts.outfitName`)
		local function OutfitName()
			return ((ProfileOf(Players.LocalPlayer) or {}).prompts or {}).outfitName or "Outfit"
		end
		Prompted("PromptCreateOutfit", function(Done, _, _, _, OutfitType)
			if Done and Web("avatarEditor") then
				local Last = 0
				for _, Outfit in Outfits() do
					Last = math.max(Last, Outfit.Id)
				end
				table.insert(Outfits(), { Id = Last + 1, Name = OutfitName(), IsEditable = true, OutfitType = ItemName("OutfitType", OutfitType, "Avatar") })
			end
			Finished("PromptCreateOutfit", Done)
		end)
		Prompted("PromptRenameOutfit", function(Done, Id)
			local _, Outfit = OutfitAt(Id)
			if Done and Outfit then
				Outfit.Name = OutfitName()
			end
			Finished("PromptRenameOutfit", Done)
		end)
		Prompted("PromptDeleteOutfit", function(Done, Id)
			local At = OutfitAt(Id)
			if Done and At then
				table.remove(Outfits(), At)
			end
			Finished("PromptDeleteOutfit", Done)
		end)
		Prompted("PromptUpdateOutfit", function(Done, Id, Description)
			local _, Outfit = OutfitAt(Id)
			if Done and Outfit then
				Outfit.Scale = {
					BodyType = Description.BodyTypeScale,
					Depth = Description.DepthScale,
					Head = Description.HeadScale,
					Height = Description.HeightScale,
					Proportion = Description.ProportionScale,
					Width = Description.WidthScale,
				}
			end
			Finished("PromptUpdateOutfit", Done)
		end)
	end

	-- AvatarEditorService's answers: "The prompt needs to be confirmed by the user for the developer to use GetInventoryAsync(),
	-- GetOutfitsAsync() and GetFavoriteAsync()", and GetHeadShapesAsync
	Answer("AvatarEditorService", "GetInventoryAsync", FromWeb("inventory"), function(_, AssetTypes)
		Readable("GetInventoryAsync")
		task.wait(WEB_SECONDS)
		local Wanted = {}
		for _, Type in AssetTypes do
			Wanted[ItemName("AvatarAssetType", Type, "")] = true
		end
		local List = {}
		for _, Item in Editor("inventory") do
			if Wanted[Item.AssetType] then
				local Entry = Copied(Item)
				Entry.CreatedTime = if Item.Created then DateTime.fromIsoDate(Item.Created) else nil
				table.insert(List, Entry)
			end
		end
		return ListPages(List, 50)
	end)
	-- (Created: "only outfits that the user created themselves (editable outfits)", Purchased the "non-editable outfits")
	Answer("AvatarEditorService", "GetOutfitsAsync", FromWeb("outfits"), function(_, Source, Type)
		Readable("GetOutfitsAsync")
		task.wait(WEB_SECONDS)
		Source, Type = ItemName("OutfitSource", Source, "All"), ItemName("OutfitType", Type, "All")
		local List = {}
		for _, Outfit in Editor("outfits") do
			local Editable = Outfit.IsEditable ~= false
			if (Source == "All" or (Source == "Created") == Editable) and (Type == "All" or (Outfit.OutfitType or "Avatar") == Type) then
				table.insert(List, { Id = Outfit.Id, Name = Outfit.Name, IsEditable = Editable })
			end
		end
		return ListPages(List, 50)
	end)
	Answer("AvatarEditorService", "GetOutfitDetailsAsync", FromWeb("outfits"), function(_, Id)
		task.wait(WEB_SECONDS)
		local _, Outfit = OutfitAt(Id)
		if Outfit == nil then
			error(`AvatarEditorService:GetOutfitDetailsAsync() failed: no outfit has the id {Id}`, 0)
		end
		-- (the reference's example answers BodyColors as Color3s: "HeadColor": Color3(204, 142, 105); the profile keeps [r, g, b])
		local Details = Copied(Outfit)
		if type(Details.BodyColors) == "table" then
			for Name, Color in Details.BodyColors do
				if type(Color) == "table" then
					Details.BodyColors[Name] = Color3.fromRGB(Color[1], Color[2], Color[3])
				end
			end
		end
		return Details
	end)
	Answer("AvatarEditorService", "GetFavoriteAsync", FromWeb("favorites"), function(_, Id, ItemType)
		Readable("GetFavoriteAsync")
		task.wait(WEB_SECONDS)
		return table.find(Editor("favorites")[ItemName("AvatarItemType", ItemType, "Asset")] or {}, Id) ~= nil
	end)
	Answer("AvatarEditorService", "GetHeadShapesAsync", FromWeb("headShapes"), function()
		Readable("GetHeadShapesAsync")
		task.wait(WEB_SECONDS)
		return Copied(Editor("headShapes"))
	end)
	-- (the catalog's items: "Whether the item is owned by the current user"; "If `itemIds` contains more than 100 IDs, this method
	-- raises an error"; "Results are returned in ascending order by date created". The errors' words are ours)
	Answer("AvatarEditorService", "GetItemDetailsAsync", FromWeb("items"), function(_, Id, ItemType)
		task.wait(WEB_SECONDS)
		local Kind = ItemName("AvatarItemType", ItemType, "Asset")
		for _, Item in Items(Kind) do
			if Item.Id == Id then
				local Details = Copied(Item)
				Details.Owned = OwnsItem(Kind, Id)
				return Details
			end
		end
		error(`AvatarEditorService:GetItemDetailsAsync() failed: no {Kind} has the id {Id}`, 0)
	end)
	Answer("AvatarEditorService", "GetBatchItemDetailsAsync", FromWeb("items"), function(_, Ids, ItemType)
		if #Ids > 100 then
			error("AvatarEditorService:GetBatchItemDetailsAsync() takes at most 100 item ids", 0)
		end
		task.wait(WEB_SECONDS)
		local List = {}
		for _, Id in Ids do
			for _, Item in Items(ItemName("AvatarItemType", ItemType, "Asset")) do
				if Item.Id == Id then
					table.insert(List, Copied(Item))
				end
			end
		end
		return List
	end)
	Answer("AvatarEditorService", "GetBundlesByAssetIdAsync", FromWeb("items"), function(_, AssetId, Limit)
		task.wait(WEB_SECONDS)
		local List = {}
		for _, Item in Items("Bundle") do
			for _, Part in Item.BundledItems or {} do
				if (Part.Type or "Asset") == "Asset" and Part.Id == AssetId then
					table.insert(List, Copied(Item))
					break
				end
			end
		end
		table.sort(List, function(A, B)
			return (A.Created or "") < (B.Created or "")
		end)
		return ListPages(List, Limit or 10)
	end)
	Answer("AvatarEditorService", "SearchCatalogAsync", FromWeb("items"), function(_, Params)
		task.wait(WEB_SECONDS)
		local Size = if table.find(SEARCH_LIMITS, Params.Limit) then Params.Limit else 30
		local List = Search(Params)
		for Index, Item in List do
			List[Index] = Copied(Item)
		end
		return ListPages(List, Size)
	end)
	-- (recommendations: GetRecommendedAssetsAsync's assetType "Only affects the response when item based recommendations don't exist
	-- for the given contextAssetId"; contextAssetId "default: 0". A bundle's Items say whether the player owns each, as
	-- GetItemDetailsAsync's Owned does. An id with none answers an empty list: ours)
	Answer("AvatarEditorService", "GetRecommendedAssetsAsync", FromWeb("recommendations"), function(_, AssetType, ContextId)
		task.wait(WEB_SECONDS)
		local By = Editor("recommendations")
		local List = (By.assets or {})[IdText(ContextId or 0)]
		if List == nil or #List == 0 then
			List = (By.assetTypes or {})[ItemName("AvatarAssetType", AssetType, "")] or {}
		end
		return Copied(List)
	end)
	Answer("AvatarEditorService", "GetRecommendedBundlesAsync", FromWeb("recommendations"), function(_, BundleId)
		task.wait(WEB_SECONDS)
		local List = Copied((Editor("recommendations").bundles or {})[IdText(BundleId)] or {})
		for _, Bundle in List do
			for _, Item in Bundle.Items or {} do
				Item.Owned = OwnsItem(if Item.Type == "Bundle" then "Bundle" else "Asset", Item.Id)
			end
		end
		return List
	end)
	-- (the platform's avatar rules)
	Answer("AvatarEditorService", "GetAvatarRulesAsync", FromWeb("rules"), function()
		task.wait(WEB_SECONDS)
		return Copied(Editor("rules"))
	end)
	Answer("AvatarEditorService", "CheckApplyDefaultClothingAsync", FromWeb("rules"), function(_, Description)
		task.wait(WEB_SECONDS)
		return Clothed(Description, Editor("rules"))
	end)
	-- ("adjusts scale values, accessory counts, [...] default clothing [...] to comply with the platform Avatar rules": the rules'
	-- `Scales` by name with a Min and a Max, and WearableAssetTypes' MaxNumber of a type's ids, the first ones kept)
	Answer("AvatarEditorService", "ConformToAvatarRulesAsync", FromWeb("rules"), function(_, Description)
		task.wait(WEB_SECONDS)
		local Rules = Editor("rules")
		local Conformed = Description:Clone()
		for Name, Scale in Rules.Scales or {} do
			Conformed[`{Name}Scale`] = math.clamp(Conformed[`{Name}Scale`], Scale.Min, Scale.Max)
		end
		for _, Type in Rules.WearableAssetTypes or {} do
			local Ok, Ids = pcall(function()
				return Conformed[`{Type.Name}Accessory`]
			end)
			if Ok and type(Ids) == "string" and Ids ~= "" then
				local List = string.split(Ids, ",")
				Conformed[`{Type.Name}Accessory`] = table.concat(List, ",", 1, math.min(#List, Type.MaxNumber))
			end
		end
		return Clothed(Conformed, Rules) or Conformed
	end)
end
R.PromptMethods()

return true
