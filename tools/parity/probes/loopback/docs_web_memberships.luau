-- parity: loopback web
-- What a server hears once a player has bought Premium or a subscription in a prompt, as the reference states it. The player is a
-- made-up client profile's (web-profile.json), who says yes to these prompts and no to the last: nothing is bought, and no request made.
-- members: Players.PlayerMembershipChanged, Players.UserSubscriptionStatusChanged, Enum.MembershipType.None, Enum.MembershipType.Premium
local Players = game:GetService("Players")
local Market = game:GetService("MarketplaceService")
local Heard = {}
Players.UserSubscriptionStatusChanged:Connect(function(Player, Id)
	table.insert(Heard, `{Player.Name} {Id}`)
end)
--- server
local Player = P.player()
local Order = {}
Market.PromptPremiumPurchaseFinished:Connect(function()
	table.insert(Order, "prompt closed")
end)
Players.PlayerMembershipChanged:Connect(function(Who)
	table.insert(Order, `membership changed {Who.Name} {Who.MembershipType.Name}`)
end)
P.meet("ready")
-- docs: https://create.roblox.com/docs/reference/engine/enums/MembershipType: "which defaults to `Enum.MembershipType.None`"
print("before: " .. tostring(Player.MembershipType == Enum.MembershipType.None))
Market:PromptPremiumPurchase(Player)
task.wait()
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#PlayerMembershipChanged: "the server will only attempt to check and update the membership **after** the Premium modal has been closed"
print("with the prompt open: " .. Player.MembershipType.Name .. ", events " .. #Order)
task.wait(3)
-- docs: https://create.roblox.com/docs/reference/engine/enums/MembershipType: "All active paid memberships are represented by `Enum.MembershipType.Premium`."
print("after: " .. tostring(Player.MembershipType == Enum.MembershipType.Premium) .. ", " .. table.concat(Order, ", "))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#UserSubscriptionStatusChanged: "Note that the server only attempts to check and update the status **after** the Subscription Purchase modal has been closed."
Market:PromptSubscriptionPurchase(Player, "EXP-900000002")
task.wait()
print("subscription, with its prompt open: " .. #Heard)
task.wait(3)
print("after: " .. table.concat(Heard, ", "))
Market:PromptSubscriptionPurchase(Player, "EXP-900000003")
task.wait(3)
print("after a prompt the player said no to: " .. #Heard)
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#UserSubscriptionStatusChanged: "Note that only server scripts receive this event."
print("heard by the client: " .. #Heard)
