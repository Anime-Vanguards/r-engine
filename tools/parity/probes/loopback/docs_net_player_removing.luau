-- parity: loopback clients=2
-- Players.PlayerRemoving as the reference states it: it fires before ChildRemoved does on Players, with the player who is leaving
-- and why; a player the creator's script kicked left by CreatorKick.
-- members: Players.PlayerRemoving
local Players = game:GetService("Players")
--- server
local Events = {}
local Left, Why
Players.PlayerRemoving:Connect(function(Player, Reason)
	table.insert(Events, "PlayerRemoving")
	Left, Why = Player, Reason
end)
Players.ChildRemoved:Connect(function(Child)
	if Child:IsA("Player") then
		table.insert(Events, "ChildRemoved")
	end
end)
P.meet("ready")
local Second = Players:GetPlayerByUserId(2)
Second:Kick("docs")
local Deadline = time() + 20
repeat
	task.wait()
until #Events == 2 or time() > Deadline
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#PlayerRemoving: "This event fires right before a `Class.Player` leaves the experience, before `Class.Instance.ChildRemoved|ChildRemoved` fires on `Class.Players`"
print("events: " .. table.concat(Events, ", "))
print("the player: " .. tostring(Left == Second))
-- docs: https://create.roblox.com/docs/reference/engine/enums/PlayerExitReason: "Creator called **Player:Kick()**"
print("the reason: " .. tostring(Why))
--- client
P.meet("ready")
