-- parity: loopback web
-- Purchase prompts, as Roblox's reference states them (expected/loopback/docs_web_purchases.txt names the pages): an event tells when a
-- prompt closes, with whether the player bought, and what was bought is theirs.
-- The answers come from a made-up client profile, web-profile.json (`loopback web`): no real user, group or item, and no request.
-- members: MarketplaceService:PromptPurchase, MarketplaceService.PromptPurchaseFinished, MarketplaceService:PromptGamePassPurchase
-- members: MarketplaceService.PromptGamePassPurchaseFinished, MarketplaceService:PromptBundlePurchase
-- members: MarketplaceService.PromptBundlePurchaseFinished, MarketplaceService:PromptSubscriptionPurchase
-- members: MarketplaceService.PromptSubscriptionPurchaseFinished, MarketplaceService:PromptCancelSubscription
-- members: MarketplaceService:PromptRobloxSubscriptionPurchase, MarketplaceService.PromptRobloxSubscriptionPurchaseFinished
-- members: MarketplaceService.PromptPremiumPurchaseFinished, MarketplaceService:PromptBulkPurchase
-- members: MarketplaceService.PromptBulkPurchaseFinished
local Market = game:GetService("MarketplaceService")
local Player = P.player()
-- the next firing of an event: called after what makes it fire, it gives the arguments (nothing after 5 s)
local function Next(Event)
	local Got
	local Connection = Event:Connect(function(...)
		Got = Got or table.pack(...)
	end)
	return function()
		for _ = 1, 100 do
			if Got then
				break
			end
			task.wait(0.05)
		end
		Connection:Disconnect()
		if Got then
			return table.unpack(Got, 1, Got.n)
		end
		return nil
	end
end
--- server
P.meet("start")
local Assets = 0
Market.PromptPurchaseFinished:Connect(function()
	Assets += 1
end)
-- wasPurchased "Indicates if the user pressed OK (true), Cancel (false) on the purchase prompt"; "When `PromptGamePassPurchaseFinished`
-- fires, it updates the cache used by `UserOwnsGamePassAsync()` to reflect the current ownership state."
for _, Id in { 930000002, 930000003 } do
	local Wait = Next(Market.PromptGamePassPurchaseFinished)
	Market:PromptGamePassPurchase(Player, Id)
	local Who, Shown, Bought = Wait()
	print("pass", Who == Player, Shown, Bought, "owns", Market:UserOwnsGamePassAsync(Player.UserId, Id))
	-- (Active "Matches `UserOwnsGamePassAsync`"; Owned "Whether the player purchased the pass")
	local Pass = Market:GetPassOwnershipAsync(Player, Id)
	print("pass ownership", Pass.Owned, Pass.Active)
end
for _, Id in { 990000001, 990000005 } do
	local Wait = Next(Market.PromptPurchaseFinished)
	Market:PromptPurchase(Player, Id)
	local Who, Shown, Bought = Wait()
	print("asset", Who == Player, Shown, Bought, "owns", Market:PlayerOwnsAssetAsync(Player, Id))
end
-- "Use MarketplaceService:PlayerOwnsBundleAsync() to verify ownership"
for _, Id in { 950000002, 950000003 } do
	local Wait = Next(Market.PromptBundlePurchaseFinished)
	Market:PromptBundlePurchase(Player, Id)
	local Who, Shown, Bought = Wait()
	print("bundle", Who == Player, Shown, Bought, "owns", Market:PlayerOwnsBundleAsync(Player, Id))
end
-- didTryPurchasing "Whether the user attempted to purchase the subscription"; the status event "fires when the server recognizes" the change
for _, Id in { "EXP-900000002", "EXP-900000003" } do
	local Changes = {}
	local Connection = game:GetService("Players").UserSubscriptionStatusChanged:Connect(function(Who, Changed)
		table.insert(Changes, `{Who == Player} {Changed}`)
	end)
	local Wait = Next(Market.PromptSubscriptionPurchaseFinished)
	Market:PromptSubscriptionPurchase(Player, Id)
	local Who, Shown, Tried = Wait()
	task.wait(0.1)
	Connection:Disconnect()
	print("subscription", Who == Player, Shown, Tried, "changed", if #Changes == 0 then "none" else table.concat(Changes, ", "), "subscribed", Market:GetUserSubscriptionStatusAsync(Player, Id).IsSubscribed)
end
-- "Once the user successfully cancels the subscription, the Players.UserSubscriptionStatusChanged event fires."
local Cancelled = Next(game:GetService("Players").UserSubscriptionStatusChanged)
Market:PromptCancelSubscription(Player, "EXP-900000001")
local Who, Changed = Cancelled()
print("cancelled", Who == Player, Changed, "subscribed", Market:GetUserSubscriptionStatusAsync(Player, "EXP-900000001").IsSubscribed)
-- "Whether the user attempted to purchase Roblox Plus."
local Plus = Next(Market.PromptRobloxSubscriptionPurchaseFinished)
Market:PromptRobloxSubscriptionPurchase(Player)
local Buyer, Tried = Plus()
print("Roblox Plus", Buyer == Player, Tried)
-- "This event fires when a purchase prompt for Roblox Premium closes [...] when a user receives the purchase prompt and clicks Cancel"
local Closed = false
local Premium = Market.PromptPremiumPurchaseFinished:Connect(function()
	Closed = true
end)
Market:PromptPremiumPurchase(Player)
print("premium open", Closed)
task.wait(2)
Premium:Disconnect()
print("premium closed", Closed)
-- "This event does not fire for developer product or pass prompts."
print("asset prompts closed", Assets)

-- "A maximum of 20 items can be added to a single bulk purchase prompt."; "If more than one option is provided, the API throws an
-- error."; PurchaseOption.TimedOption "is no longer accepted, and passing it throws an error"
local function Line(Id, Options)
	return { Type = Enum.MarketplaceProductType.AvatarAsset, Id = tostring(Id), PurchaseOptions = Options }
end
local Many = {}
for Index = 1, 21 do
	Many[Index] = Line(990000100 + Index)
end
local Permanent, Timed = { Type = Enum.PurchaseOption.Permanent }, { Type = Enum.PurchaseOption.TimedOption, Value = 60 }
print("bulk of 21", (pcall(Market.PromptBulkPurchase, Market, Player, Many, {})))
print("bulk two options", (pcall(Market.PromptBulkPurchase, Market, Player, { Line(990000005, { Permanent, Permanent }) }, {})))
print("bulk timed", (pcall(Market.PromptBulkPurchase, Market, Player, { Line(990000005, { Timed }) }, {})))
-- results: RobuxSpent and each item's type, id and MarketplaceItemPurchaseStatus ("Unable to purchase item because user already owns the
-- item."); "To check if the user owns the items purchased, use MarketplaceService.PlayerOwnsAssetAsync"
local Bulk = Next(Market.PromptBulkPurchaseFinished)
Market:PromptBulkPurchase(Player, { Line(940000001), Line(990000005, { Permanent }) }, {})
local Purchaser, Status, Results = Bulk()
print("bulk", Purchaser == Player, Status, Results.RobuxSpent)
for _, Item in Results.Items do
	print("bulk item", Item.type, typeof(Item.id), Item.id, Item.status)
end
print("bulk owns", Market:PlayerOwnsAssetAsync(Player, 990000005))
P.meet("bought")
-- (a prompt a client opens: the server hears of it too, and of what is owned)
local Heard = Next(Market.PromptGamePassPurchaseFinished)
P.meet("client")
local ClientWho, ClientShown, ClientBought = Heard()
print("from the client", ClientWho == Player, ClientShown, ClientBought, "owns", Market:UserOwnsGamePassAsync(Player.UserId, 930000004))
P.meet("done")
--- client
local Seen = Next(Market.PromptGamePassPurchaseFinished)
P.meet("start")
local SeenWho, SeenShown, SeenBought = Seen()
print("seen here", SeenWho == Player, SeenShown, SeenBought)
P.meet("bought")
print("owns here too", Market:UserOwnsGamePassAsync(Player.UserId, 930000002), Market:GetPassOwnershipAsync(Player, 930000002).Owned)
P.meet("client")
local Own = Next(Market.PromptGamePassPurchaseFinished)
Market:PromptGamePassPurchase(Player, 930000004)
local OwnWho, OwnShown, OwnBought = Own()
print("own prompt", OwnWho == Player, OwnShown, OwnBought, "owns", Market:UserOwnsGamePassAsync(Player.UserId, 930000004))
P.meet("done")
