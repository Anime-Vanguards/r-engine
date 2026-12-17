-- parity: loopback
-- The players' properties the reference says a game script cannot set, each written on the server; UserId is the same number on
-- both sides, and PreferredPlayers is no more than MaxPlayers.
-- members: Player.UserId, Players.MaxPlayers, Players.PreferredPlayers
local Players = game:GetService("Players")
--- server
local function Writes(Item, Name, Value)
	return Name .. " written: " .. (if pcall(function()
		(Item :: any)[Name] = Value
	end) then "ok" else "error")
end
local Player = P.player()
local Report = Instance.new("RemoteFunction")
Report.Name = "DocsUserId"
Report.Parent = game:GetService("ReplicatedStorage")
P.meet("ready")
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#UserId: "This property contains a read-only integer that **uniquely and consistently** identifies the user's account on Roblox."
print(Writes(Player, "UserId", 5) .. ", an integer " .. tostring(Player.UserId % 1 == 0))
print("the client's UserId is the server's: " .. tostring(Report:InvokeClient(Player) == Player.UserId))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#AccountAge: "It is set using the `Class.Player:SetAccountAge()|SetAccountAge()` method, which cannot be accessed by scripts."
print(Writes(Player, "AccountAge", 5))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#MaxPlayers: "This property can only be set through a specific place's settings on the [Creator Dashboard](https://create.roblox.com/dashboard/creations)."
print(Writes(Players, "MaxPlayers", 5) .. ", players in the server over it: " .. tostring(#Players:GetPlayers() > Players.MaxPlayers))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#PreferredPlayers: "This number will be less than the maximum number of players (`Class.Players.MaxPlayers`) supported by the experience."
print(Writes(Players, "PreferredPlayers", 5) .. ", more than MaxPlayers: " .. tostring(Players.PreferredPlayers > Players.MaxPlayers))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#BanningEnabled: "This property cannot be set through developer-facing Luau and must be set in Studio through the Players properties window."
print(Writes(Players, "BanningEnabled", true))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#UseStrafingAnimations: "This property cannot be set through developer-facing Luau and must be set in Studio through the `Class.Players` properties window."
print(Writes(Players, "UseStrafingAnimations", true))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#BubbleChat: "It is set with the `Class.Players:SetChatStyle()` method."
print(Writes(Players, "BubbleChat", true) .. ", " .. Writes(Players, "ClassicChat", true))
P.meet("done")
--- client
game:GetService("ReplicatedStorage"):WaitForChild("DocsUserId").OnClientInvoke = function()
	return Players.LocalPlayer.UserId
end
P.meet("ready")
P.meet("done")
