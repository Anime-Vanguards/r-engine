-- What a Studio play test's client answers for members that ask Roblox's web, write to the Output window or teleport (expected/
-- studio_web_answers.txt names the recording): the TeleportService events in a session no teleport started and after a
-- teleport to a place outside this game ("fires ... when a request to teleport ... fails and the player does not leave the
-- current server"), SetTeleportGui's arguments ("This function should only be used on the client"), each AnalyticsService Log
-- method on a client with good and bad arguments and what it writes to the Output window, and the web methods of
-- MarketplaceService, BadgeService, LocalizationService, AssetService and KeyframeSequenceProvider in an unpublished place.
-- Prints error text, a result's shape (types and key names) and counts; the player's id and names are replaced in every line,
-- so no account value is printed. A call that yields is marked so.
-- members: AnalyticsService:LogEconomyEvent, AnalyticsService:LogFunnelStepEvent, AnalyticsService:LogJourneyEvent
-- members: AnalyticsService:LogOnboardingFunnelStepEvent, AnalyticsService:LogProgressionCompleteEvent
-- members: AnalyticsService:LogProgressionEvent, AnalyticsService:LogProgressionFailEvent, AnalyticsService:LogProgressionStartEvent
-- members: TeleportService.LocalPlayerArrivedFromTeleport, TeleportService.TeleportInitFailed, MarketplaceService:GetRobloxSubscriptionDetailsAsync
-- members: MarketplaceService:GetSubscriptionProductInfoAsync, MarketplaceService:GetUsersPriceLevelsAsync
-- members: MarketplaceService:GetUserSubscriptionDetailsAsync, MarketplaceService:GetUserSubscriptionPaymentHistoryAsync
-- members: MarketplaceService:OpenShop, MarketplaceService:PromptVIPServerPurchase, MarketplaceService:RankProductsAsync
-- members: MarketplaceService:RecommendTopProductsAsync, BadgeService:GetBadgeInfoAsync, KeyframeSequenceProvider:GetAnimationsAsync
-- members: LocalizationService:GetCorescriptLocalizations, LocalizationService:GetCountryRegionForPlayerAsync, AssetService:GetGamePlacesAsync
-- not counted (only no error, or only a generic argument cast): TeleportService:SetTeleportGui, AssetService:SearchAudioAsync
local Side = "client"
local Players = game:GetService("Players")
local Player = Players.LocalPlayer
local Id, Name, Display = tostring(Player.UserId), Player.Name, Player.DisplayName
local function Clean(Text)
	Text = string.sub(tostring(Text), 1, 220)
	if #Id > 1 then
		Text = string.gsub(Text, Id, "<user>")
	end
	-- (whole words only, and not the class name a message may hold: an offline run's player is named Player)
	for _, Word in { Name, Display } do
		if #Word > 2 and Word ~= "Player" then
			Text = string.gsub(Text, "%f[%w_]" .. string.gsub(Word, "%p", "%%%0") .. "%f[^%w_]", "<user>")
		end
	end
	return Text
end
local Heard = {}
game:GetService("LogService").MessageOut:Connect(function(Message, Type)
	-- (a stack's lines name the script that runs the probe, which differs between engines)
	local First = string.split(Message, "\n")[1]
	if Type ~= Enum.MessageType.MessageOutput and First ~= "Stack Begin" and First ~= "Stack End" and string.sub(First, 1, 8) ~= "Script '" then
		table.insert(Heard, Type.Name .. ": " .. Clean(First))
	end
end)
local function Shape(Value)
	if type(Value) == "table" then
		local Keys = {}
		local Count = 0
		for K, V in Value do
			Count += 1
			if type(K) == "string" then
				table.insert(Keys, K .. ":" .. typeof(V))
			end
		end
		table.sort(Keys)
		return "table#" .. Count .. "{" .. table.concat(Keys, ",") .. "}"
	elseif typeof(Value) == "Instance" then
		return "Instance:" .. Value.ClassName
	elseif type(Value) == "number" or type(Value) == "boolean" then
		return typeof(Value) .. ":" .. tostring(Value)
	end
	return typeof(Value)
end
local function Try(Label, Function, ...)
	table.clear(Heard)
	local Text
	local Args = table.pack(...)
	local Thread = task.spawn(function()
		local R = table.pack(pcall(Function, table.unpack(Args, 1, Args.n)))
		if R[1] then
			local Parts = {}
			for I = 2, R.n do
				table.insert(Parts, Shape(R[I]))
			end
			Text = "ok " .. table.concat(Parts, " ; ")
		else
			Text = "err " .. Clean(P.err(R[2]))
		end
	end)
	local Immediate = Text ~= nil
	local Waited = 0
	while not Text and Waited < 160 do
		Waited += 1
		task.wait(0.05)
	end
	if not Text then
		pcall(task.cancel, Thread)
		Text = "waits"
	end
	task.wait(0.1)
	print(`{Side} {Label}: {if Immediate then "" else "(yielded) "}{Text}{if #Heard > 0 then " [" .. table.concat(Heard, " / ") .. "]" else ""}`)
end

-- Teleport: the events, a GUI set, a teleport to a place that is not this game's
local TS = game:GetService("TeleportService")
local Events = {}
TS.LocalPlayerArrivedFromTeleport:Connect(function(Gui, Data)
	table.insert(Events, "arrived " .. typeof(Gui) .. " " .. typeof(Data))
end)
TS.TeleportInitFailed:Connect(function(Who, Result, Message, PlaceId, Options)
	table.insert(Events, `initfailed {if Who == Player then "player" else typeof(Who)} {Result} {typeof(Message)} {PlaceId} {typeof(Options)}`)
end)
Player.OnTeleport:Connect(function(State, PlaceId)
	table.insert(Events, `onteleport {State} {PlaceId}`)
end)
task.wait(1)
print(`{Side} teleport-events-before: {#Events}`)
Try("setteleportgui-screengui", function() return TS:SetTeleportGui(Instance.new("ScreenGui")) end)
Try("setteleportgui-part", function() return TS:SetTeleportGui(Instance.new("Part")) end)
Try("setteleportgui-nil", function() return TS:SetTeleportGui(nil) end)
Try("arriving-gui", function() return TS:GetArrivingTeleportGui() end)
if Side == "client" then
	Try("teleport", function() return TS:Teleport(123) end)
end
task.wait(3)
print(`{Side} teleport-events-after: {table.concat(Events, " ; ")}`)

-- Analytics
local A = game:GetService("AnalyticsService")
local Flow = Enum.AnalyticsEconomyFlowType
Try("economy", function() return A:LogEconomyEvent(Player, Flow.Source, "Coins", 10, 20, "Gameplay") end)
Try("economy-negative", function() return A:LogEconomyEvent(Player, Flow.Source, "Coins", -10, -20, "Gameplay") end)
Try("economy-empty-currency", function() return A:LogEconomyEvent(Player, Flow.Source, "", 10, 20, "Gameplay") end)
Try("economy-nil-player", function() return A:LogEconomyEvent(nil, Flow.Source, "Coins", 10, 20, "Gameplay") end)
Try("economy-6-currencies", function()
	for I = 1, 6 do A:LogEconomyEvent(Player, Flow.Sink, "C" .. I, 1, 0, "Shop") end
	return "done"
end)
Try("funnel", function() return A:LogFunnelStepEvent(Player, "Shop", "s1", 1, "Open") end)
Try("funnel-step0", function() return A:LogFunnelStepEvent(Player, "Shop", "s1", 0, "Open") end)
Try("funnel-step101", function() return A:LogFunnelStepEvent(Player, "Shop", "s1", 101, "Open") end)
Try("funnel-11", function()
	for I = 1, 11 do A:LogFunnelStepEvent(Player, "F" .. I, nil, 1) end
	return "done"
end)
Try("journey", function() return A:LogJourneyEvent(Player, "Journey", "Node") end)
Try("journey-empty", function() return A:LogJourneyEvent(Player, "", "Node") end)
Try("journey-comma", function() return A:LogJourneyEvent(Player, "Journey", "a,b") end)
Try("journey-reserved", function() return A:LogJourneyEvent(Player, "Journey", "__Node") end)
Try("onboarding", function() return A:LogOnboardingFunnelStepEvent(Player, 1, "Start") end)
Try("onboarding-0", function() return A:LogOnboardingFunnelStepEvent(Player, 0) end)
Try("onboarding-101", function() return A:LogOnboardingFunnelStepEvent(Player, 101) end)
Try("progression", function() return A:LogProgressionEvent(Player, "World", Enum.AnalyticsProgressionType.Start, 1, "L1") end)
Try("progression-empty", function() return A:LogProgressionEvent(Player, "", Enum.AnalyticsProgressionType.Start, 1) end)
Try("progression-start", function() return A:LogProgressionStartEvent(Player, "World", 1, "L1") end)
Try("progression-start-empty", function() return A:LogProgressionStartEvent(Player, "", 1) end)
Try("progression-start-quote", function() return A:LogProgressionStartEvent(Player, "a\"b", 1) end)
Try("progression-complete", function() return A:LogProgressionCompleteEvent(Player, "World", 1, "L1") end)
Try("progression-complete-comma", function() return A:LogProgressionCompleteEvent(Player, "a,b", 1) end)
Try("progression-fail", function() return A:LogProgressionFailEvent(Player, "World", 1, "L1") end)
Try("progression-fail-newline", function() return A:LogProgressionFailEvent(Player, "a\nb", 1) end)
Try("progression-fail-nil", function() return A:LogProgressionFailEvent(nil, "World", 1) end)

-- Marketplace (no prompt-opening call: OpenShop and PromptVIPServerPurchase only with arguments that are not a player)
local MS = game:GetService("MarketplaceService")
if Side == "client" then
	Try("roblox-sub-details", function() local R = MS:GetRobloxSubscriptionDetailsAsync(Player) return R end)
end
Try("sub-product-info-empty", function() return MS:GetSubscriptionProductInfoAsync("") end)
Try("price-levels-empty", function() return MS:GetUsersPriceLevelsAsync({}) end)
Try("price-levels-string", function() return MS:GetUsersPriceLevelsAsync({ "x" }) end)
if Side == "client" then
	Try("user-sub-details", function() return MS:GetUserSubscriptionDetailsAsync(Player, "EXP-0") end)
end
Try("user-sub-details-empty", function() return MS:GetUserSubscriptionDetailsAsync(Player, "") end)
if Side == "client" then
	Try("user-sub-history", function() return MS:GetUserSubscriptionPaymentHistoryAsync(Player, "EXP-0") end)
end
Try("user-sub-history-empty", function() return MS:GetUserSubscriptionPaymentHistoryAsync(Player, "") end)
Try("open-shop-nil", function() return MS:OpenShop(nil) end)
Try("open-shop-part", function() return MS:OpenShop(Instance.new("Part")) end)
Try("vip-nil", function() return MS:PromptVIPServerPurchase(nil) end)
Try("vip-part", function() return MS:PromptVIPServerPurchase(Instance.new("Part")) end)
Try("rank-empty", function() return MS:RankProductsAsync({}) end)
Try("rank-asset", function() return MS:RankProductsAsync({ { InfoType = Enum.InfoType.Asset, Id = 1 } }) end)
Try("rank-bad", function() return MS:RankProductsAsync({ 5 }) end)
Try("rank-51", function()
	local List = {}
	for I = 1, 51 do table.insert(List, { InfoType = Enum.InfoType.GamePass, Id = I }) end
	return MS:RankProductsAsync(List)
end)
Try("recommend-empty", function() return MS:RecommendTopProductsAsync({}) end)
Try("recommend-asset", function() return MS:RecommendTopProductsAsync({ Enum.InfoType.Asset }) end)
Try("recommend-bad", function() return MS:RecommendTopProductsAsync({ 5 }) end)

-- Badges, localization, assets, animations (fixed public ids, never the player's own)
Try("badge-info-zero", function() return game:GetService("BadgeService"):GetBadgeInfoAsync(0) end)
Try("badge-info-neg", function() return game:GetService("BadgeService"):GetBadgeInfoAsync(-1) end)
local LS = game:GetService("LocalizationService")
Try("corescript-loc", function()
	local List = LS:GetCorescriptLocalizations()
	local Classes = {}
	for _, T in List do if T:IsA("LocalizationTable") then table.insert(Classes, T) end end
	return #List, #Classes
end)
Try("country-region-nil", function() return LS:GetCountryRegionForPlayerAsync(nil) end)
Try("country-region-part", function() return LS:GetCountryRegionForPlayerAsync(Instance.new("Part")) end)
local AS = game:GetService("AssetService")
Try("game-places", function()
	local Pages = AS:GetGamePlacesAsync()
	return Pages.IsFinished, #Pages:GetCurrentPage()
end)
Try("search-audio-nil", function() return AS:SearchAudioAsync(nil) end)
Try("kfsp-animations-zero", function() return game:GetService("KeyframeSequenceProvider"):GetAnimationsAsync(0) end)
Try("kfsp-animations-neg", function() return game:GetService("KeyframeSequenceProvider"):GetAnimationsAsync(-1) end)
