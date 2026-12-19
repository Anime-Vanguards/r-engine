-- What a playing client and server answer at once for service members that otherwise ask Roblox's web, as a recording of
-- Roblox shows them (expected/world_service_answers.txt and expected/server/ name it): the side that refuses a call ("you can
-- only call this method from a Script with Enum.RunContext.Client", "can only be called from a Script with RunContext of
-- Enum.RunContext.Server"), the arguments each checks before it asks ("must be either Enum.InfoType.GamePass or
-- Enum.InfoType.Product", "up to 50 items", "When called from a LocalScript, player must match the local player"), and
-- LocalizationService:GetCorescriptLocalizations' tables. A call that yields (it asks the web) prints "waits", so no line
-- depends on the web's answer.
-- members: MarketplaceService:GetDeveloperProductsAsync, MarketplaceService:GetRobloxSubscriptionDetailsAsync
-- members: MarketplaceService:GetSubscriptionProductInfoAsync, MarketplaceService:GetUsersPriceLevelsAsync
-- members: MarketplaceService:GetUserSubscriptionDetailsAsync, MarketplaceService:GetUserSubscriptionPaymentHistoryAsync
-- members: MarketplaceService:OpenShop, MarketplaceService:PromptVIPServerPurchase, MarketplaceService:RankProductsAsync
-- members: MarketplaceService:RecommendTopProductsAsync, BadgeService:GetBadgeInfoAsync
-- members: LocalizationService:GetCorescriptLocalizations, LocalizationService:GetCountryRegionForPlayerAsync
-- members: AssetService:CreatePlaceAsync
-- members: AssetService:GetAssetIdsForPackageAsync, AssetService:GetGamePlacesAsync, AssetService:SavePlaceAsync
-- members: AssetService:SearchAudioAsync, ContentProvider:RegisterSessionEncryptedAsset, ContentProvider:UnregisterDefaultEncryptionKey
-- members: InsertService:GetFreeDecalsAsync, InsertService:GetFreeModelsAsync, KeyframeSequenceProvider:GetAnimationsAsync
local Players = game:GetService("Players")
-- (the lines that pass a player are the client's: a server here has none; loopback/studio_web_answers_server has the server's)
local Player = Players.LocalPlayer
local function Show(Value)
	local Kind = typeof(Value)
	if Kind == "number" then
		return P.num(Value)
	elseif Kind == "Instance" then
		return Value.ClassName
	elseif Kind == "table" then
		return "table " .. P.num(#Value)
	end
	return tostring(Value)
end
local function Say(Label, Function, ...)
	local Text
	local Args = table.pack(...)
	local Thread = task.spawn(function()
		local Results = table.pack(pcall(Function, table.unpack(Args, 1, Args.n)))
		if Results[1] then
			local Parts = {}
			for Index = 2, Results.n do
				table.insert(Parts, Show(Results[Index]))
			end
			Text = "ok " .. table.concat(Parts, " ")
		else
			Text = "error " .. P.err(Results[2])
		end
	end)
	if not Text then
		pcall(task.cancel, Thread)
		Text = "waits"
	end
	print(`{Label}: {Text}`)
end

local MS = game:GetService("MarketplaceService")
Say("developer-products", function() return MS:GetDeveloperProductsAsync() end)
if Player then
	Say("roblox-subscription", function() return MS:GetRobloxSubscriptionDetailsAsync(Player) end)
end
Say("roblox-subscription-part", function() return MS:GetRobloxSubscriptionDetailsAsync(Instance.new("Part")) end)
Say("roblox-subscription-none", function() return MS:GetRobloxSubscriptionDetailsAsync() end)
Say("subscription-info", function() return MS:GetSubscriptionProductInfoAsync("EXP-0") end)
Say("subscription-info-not-exp", function() return MS:GetSubscriptionProductInfoAsync("5") end)
Say("subscription-info-none", function() return MS:GetSubscriptionProductInfoAsync() end)
Say("price-levels", function() return MS:GetUsersPriceLevelsAsync({ 1 }) end)
Say("price-levels-empty", function() return MS:GetUsersPriceLevelsAsync({}) end)
Say("price-levels-text", function() return MS:GetUsersPriceLevelsAsync({ "x" }) end)
Say("price-levels-number", function() return MS:GetUsersPriceLevelsAsync(1) end)
if Player then
	Say("user-subscription", function() return MS:GetUserSubscriptionDetailsAsync(Player, "EXP-0") end)
end
if Player then
	Say("user-subscription-not-exp", function() return MS:GetUserSubscriptionDetailsAsync(Player, "5") end)
end
Say("user-subscription-part", function() return MS:GetUserSubscriptionDetailsAsync(Instance.new("Part"), "EXP-0") end)
if Player then
	Say("payment-history", function() return MS:GetUserSubscriptionPaymentHistoryAsync(Player, "EXP-0") end)
end
if Player then
	Say("payment-history-not-exp", function() return MS:GetUserSubscriptionPaymentHistoryAsync(Player, "5") end)
end
Say("payment-history-part", function() return MS:GetUserSubscriptionPaymentHistoryAsync(Instance.new("Part"), "EXP-0") end)
Say("open-shop-nil", function() return MS:OpenShop(nil) end)
Say("open-shop-part", function() return MS:OpenShop(Instance.new("Part")) end)
Say("vip-server-nil", function() return MS:PromptVIPServerPurchase(nil) end)
Say("vip-server-part", function() return MS:PromptVIPServerPurchase(Instance.new("Part")) end)
Say("rank-empty", function() return MS:RankProductsAsync({}) end)
Say("rank-asset", function() return MS:RankProductsAsync({ { InfoType = Enum.InfoType.Asset, Id = 1 } }) end)
Say("rank-no-id", function() return MS:RankProductsAsync({ { InfoType = Enum.InfoType.GamePass } }) end)
Say("rank-number", function() return MS:RankProductsAsync({ 5 }) end)
Say("rank-51", function()
	local List = {}
	for Index = 1, 51 do
		table.insert(List, { InfoType = Enum.InfoType.GamePass, Id = Index })
	end
	return MS:RankProductsAsync(List)
end)
Say("rank-one", function() return MS:RankProductsAsync({ { InfoType = Enum.InfoType.GamePass, Id = 1 } }) end)
Say("recommend-empty", function() return MS:RecommendTopProductsAsync({}) end)
Say("recommend-asset", function() return MS:RecommendTopProductsAsync({ Enum.InfoType.Asset }) end)
Say("recommend-number", function() return MS:RecommendTopProductsAsync({ 5 }) end)
Say("recommend-game-pass", function() return MS:RecommendTopProductsAsync({ Enum.InfoType.GamePass }) end)

local Badges = game:GetService("BadgeService")
Say("badge-info", function() return Badges:GetBadgeInfoAsync(1) end)
Say("badge-info-zero", function() return Badges:GetBadgeInfoAsync(0) end)
Say("badge-info-negative", function() return Badges:GetBadgeInfoAsync(-1) end)
Say("badge-info-text", function() return Badges:GetBadgeInfoAsync("x") end)

local Localization = game:GetService("LocalizationService")
Say("corescript-localizations", function()
	local List = Localization:GetCorescriptLocalizations()
	local Classes = {}
	for _, Table in List do
		Classes[Table.ClassName] = (Classes[Table.ClassName] or 0) + 1
	end
	local Parts = {}
	for Class, Count in Classes do
		table.insert(Parts, Class .. " " .. Count)
	end
	table.sort(Parts)
	return #List, table.concat(Parts, ", ")
end)
Say("country-region-part", function() return Localization:GetCountryRegionForPlayerAsync(Instance.new("Part")) end)
Say("country-region-nil", function() return Localization:GetCountryRegionForPlayerAsync(nil) end)

local Assets = game:GetService("AssetService")
Say("create-place", function() return Assets:CreatePlaceAsync("x", 0) end)
Say("create-place-description", function() return Assets:CreatePlaceAsync("x", 0, "y") end)
Say("package-ids", function() return Assets:GetAssetIdsForPackageAsync(0) end)
Say("game-places", function() return Assets:GetGamePlacesAsync() end)
Say("save-place", function() return Assets:SavePlaceAsync() end)
Say("save-place-params", function() return Assets:SavePlaceAsync({ PlaceId = 0, SaveWithoutPublish = true }) end)
Say("search-audio", function() return Assets:SearchAudioAsync(Instance.new("AudioSearchParams")) end)
Say("search-audio-part", function() return Assets:SearchAudioAsync(Instance.new("Part")) end)
Say("search-audio-nil", function() return Assets:SearchAudioAsync(nil) end)

local Provider = game:GetService("ContentProvider")
Say("session-encrypted", function() return Provider:RegisterSessionEncryptedAsset("rbxassetid://1", "abc") end)
Say("session-encrypted-empty-key", function() return Provider:RegisterSessionEncryptedAsset("rbxassetid://1", "") end)
Say("session-encrypted-text-id", function() return Provider:RegisterSessionEncryptedAsset("abc", "abc") end)
Say("session-encrypted-no-key", function() return Provider:RegisterSessionEncryptedAsset("rbxassetid://1") end)
Say("unregister-default", function() return Provider:UnregisterDefaultEncryptionKey() end)
Say("unregister-default-after-register", function()
	Provider:RegisterDefaultEncryptionKey("0123456789abcdef0123456789abcdef")
	return Provider:UnregisterDefaultEncryptionKey()
end)
Say("unregister-default-part", function() return Provider.UnregisterDefaultEncryptionKey(Instance.new("Part")) end)
Say("unregister-default-none", function() return Provider.UnregisterDefaultEncryptionKey() end)
Say("unregister-default-extra", function() return Provider:UnregisterDefaultEncryptionKey("x") end)
Say("unregister-default-twice", function()
	Provider:UnregisterDefaultEncryptionKey()
	return Provider:UnregisterDefaultEncryptionKey()
end)

local Insert = game:GetService("InsertService")
Say("free-decals", function() return Insert:GetFreeDecalsAsync("tree", 0) end)
Say("free-decals-negative", function() return Insert:GetFreeDecalsAsync("tree", -1) end)
Say("free-decals-text", function() return Insert:GetFreeDecalsAsync("tree", "x") end)
Say("free-decals-none", function() return Insert:GetFreeDecalsAsync() end)
Say("free-models", function() return Insert:GetFreeModelsAsync("tree", 0) end)
Say("free-models-text", function() return Insert:GetFreeModelsAsync("tree", "x") end)
local Sequences = game:GetService("KeyframeSequenceProvider")
Say("animations", function() return Sequences:GetAnimationsAsync(1) end)
Say("animations-text", function() return Sequences:GetAnimationsAsync("x") end)
Say("animations-none", function() return Sequences:GetAnimationsAsync() end)
