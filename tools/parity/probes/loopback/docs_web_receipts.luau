-- parity: loopback web
-- Developer product receipts, as Roblox's reference states them (expected/loopback/docs_web_receipts.txt names the page): ProcessReceipt
-- and BindReceiptHandler get a purchase until it is granted.
-- The answers come from a made-up client profile, web-profile.json (`loopback web`): no real user, group or item, and no request.
-- members: MarketplaceService.ProcessReceipt, MarketplaceService:BindReceiptHandler, MarketplaceService:PromptProductPurchase
-- members: MarketplaceService.PromptProductPurchaseFinished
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
local Decision = Enum.ProductPurchaseDecision
local Calls, Answer = {}, Decision.NotProcessedYet
Market.ProcessReceipt = function(Info)
	table.insert(Calls, Info)
	return Answer
end
local function Buy(ProductId)
	local Wait = Next(Market.PromptProductPurchaseFinished)
	Market:PromptProductPurchase(Player, ProductId)
	local UserId, Shown, Bought = Wait()
	task.wait(0.2)
	return UserId, Shown, Bought
end
local function Called()
	local Products = {}
	for _, Info in Calls do
		table.insert(Products, Info.ProductId)
	end
	table.sort(Products)
	Calls = {}
	return if #Products == 0 then "none" else table.concat(Products, " ")
end
-- "The Player.UserId of the user who received the developer product prompt."; isPurchased "Cancel (false)"
local UserId, Shown, Bought = Buy(990000009)
print("cancelled", UserId == Player.UserId, Shown, Bought, "receipts", #Calls)
UserId, Shown, Bought = Buy(990000001)
print("bought", UserId == Player.UserId, Shown, Bought, "receipts", #Calls)
-- PurchaseId, PlayerId, ProductId, PlaceIdWherePurchased, CurrencySpent, CurrencyType "always Enum.CurrencyType.Robux"
local First = Calls[1]
print("receipt", typeof(First.PurchaseId), First.PlayerId == Player.UserId, First.ProductId, First.PlaceIdWherePurchased == game.PlaceId, First.CurrencySpent, First.CurrencyType)
-- "`ProcessReceipt` has no time-based retry mechanism"; not granted, it "is only called again on the same server if: - The user
-- successfully initiates another developer product purchase."
task.wait(3)
print("after a while", #Calls)
Calls, Answer = {}, Decision.PurchaseGranted
Buy(990000003)
local Again
for _, Info in Calls do
	Again = Again or Info.PurchaseId == First.PurchaseId
end
print("with the next purchase", Called(), "the same purchase", Again)
-- "A purchase is considered resolved when: - The `ProcessReceipt` callback returns [...] PurchaseGranted"
Buy(990000003)
print("once granted", Called())

-- "Pass a `filter` array of developer product IDs so the handler only fires for receipts whose `ProductId` is in that array"; "A bound
-- handler takes precedence; if no bound handler matches a developer product receipt, it falls through to `ProcessReceipt`."
local Handled = {}
local function Handler(Name)
	return function(Info)
		table.insert(Handled, `{Name} {Info.ProductId} {Info.ReceiptType.Name}`)
		return Enum.ReceiptDecision.Processed
	end
end
local function HandledBy()
	local Text = if #Handled == 0 then "none" else table.concat(Handled, ", ")
	Handled = {}
	return Text
end
local Product = Enum.ReceiptType.DeveloperProduct
local Filtered = Market:BindReceiptHandler(Product, Handler("filtered"), { 990000001 })
print("connection", typeof(Filtered))
Buy(990000001)
print("filtered", HandledBy(), "ProcessReceipt", Called())
Buy(990000003)
print("not in the filter", HandledBy(), "ProcessReceipt", Called())
-- "Omit `filter` so the handler fires for any developer product receipt not already claimed by a filtered handler."
Market:BindReceiptHandler(Product, Handler("any"))
Buy(990000003)
print("catch-all", HandledBy(), "ProcessReceipt", Called())
Buy(990000001)
print("claimed", HandledBy(), "ProcessReceipt", Called())
-- "This method throws an error if: - A handler is already registered for the same ReceiptType and product ID combination. - A catch-all
-- handler is already registered for the same ReceiptType."
print("the same product again", (pcall(Market.BindReceiptHandler, Market, Product, Handler("second"), { 990000001 })))
print("a second catch-all", (pcall(Market.BindReceiptHandler, Market, Product, Handler("second"))))
-- "A RBXScriptConnection that can be disconnected to unregister the handler."
Filtered:Disconnect()
Buy(990000001)
print("disconnected", HandledBy(), "ProcessReceipt", Called())
