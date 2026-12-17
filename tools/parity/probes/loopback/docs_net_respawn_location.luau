-- parity: loopback
-- Player.RespawnLocation as the reference states it: the character spawns at the set SpawnLocation when it is in the Workspace and
-- Neutral or of the player's TeamColor, and elsewhere when it is neither.
-- members: Player.RespawnLocation
local Players = game:GetService("Players")
--- server
Players.CharacterAutoLoads = false
local function Spawn(Name, X)
	local Made = Instance.new("SpawnLocation")
	Made.Name = Name
	Made.Size = Vector3.new(12, 1, 12)
	Made.Position = Vector3.new(X, 50, 0)
	Made.Anchored = true
	Made.Neutral = true
	Made.Parent = workspace
	return Made
end
local Near = Spawn("DocsNear", 300)
local Far = Spawn("DocsFar", 900)
local Player = P.player()
P.meet("ready")
local function Where()
	Player:LoadCharacterAsync()
	task.wait(1)
	local X = if Player.Character then Player.Character:GetPivot().X else 0
	return if math.abs(X - 300) < 20 then "DocsNear" elseif math.abs(X - 900) < 20 then "DocsFar" else "neither"
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#RespawnLocation: "If set, the player will respawn at the given `Class.SpawnLocation`"
Player.RespawnLocation = Far
print("RespawnLocation DocsFar: " .. Where())
Player.RespawnLocation = Near
print("RespawnLocation DocsNear: " .. Where())
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#RespawnLocation: "The `Class.SpawnLocation.TeamColor` property is set to the player's `Class.Player.TeamColor|TeamColor` or the `Class.SpawnLocation.Neutral` property is set to `true`."
Near.Neutral = false
Near.TeamColor = BrickColor.new("Bright red")
print("at DocsNear, neither Neutral nor of the player's TeamColor: " .. tostring(Where() == "DocsNear"))
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
