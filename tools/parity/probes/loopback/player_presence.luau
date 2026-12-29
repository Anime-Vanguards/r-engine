-- parity: loopback place=bare
-- Player.Presence while a player joins, as the server and the player's own client read it: at PlayerAdded, each change after, and
-- three seconds on; with DeviceTrustLevel, and the LightingStyle of a place file that saves none
-- (expected/loopback/player_presence.txt names the recording).
-- members: Player.Presence, Player.DeviceTrustLevel, Lighting.LightingStyle
local function Read(Object, Name)
	local Ok, Value = pcall(function()
		return Object[Name]
	end)
	return if Ok then tostring(Value) else "error " .. P.err(Value)
end
local function Watch(Player, Told)
	Player:GetPropertyChangedSignal("Presence"):Connect(function()
		table.insert(Told, Read(Player, "Presence"))
	end)
end
--- server
local Players = game:GetService("Players")
local Told, First = {}, nil
print("already in the game " .. #Players:GetPlayers())
Players.PlayerAdded:Connect(function(Player)
	First = Read(Player, "Presence") .. ", " .. Read(Player, "DeviceTrustLevel")
	Watch(Player, Told)
end)
local Player = P.player()
P.meet("ready")
task.wait(3)
print("at PlayerAdded " .. tostring(First))
print("then " .. (if #Told == 0 then "no change" else table.concat(Told, " ")))
print("three seconds on " .. Read(Player, "Presence") .. ", " .. Read(Player, "DeviceTrustLevel"))
print("lighting style " .. Read(game:GetService("Lighting"), "LightingStyle"))
P.meet("done")
--- client
local Player = P.player()
local First, Told = Read(Player, "Presence"), {}
Watch(Player, Told)
P.meet("ready")
task.wait(3)
print("at the client's first script " .. First)
print("then " .. (if #Told == 0 then "no change" else table.concat(Told, " ")))
print("three seconds on " .. Read(Player, "Presence") .. ", " .. Read(Player, "DeviceTrustLevel"))
print("lighting style " .. Read(game:GetService("Lighting"), "LightingStyle"))
P.meet("done")
