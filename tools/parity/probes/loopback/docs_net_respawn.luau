-- parity: loopback
-- Players.CharacterAutoLoads and RespawnTime as the reference states them: with CharacterAutoLoads a joining player's character
-- loads and a dead one's respawns, RespawnTime setting how long that takes (a change of 3 seconds moves it by 3); without it nothing respawns until LoadCharacterAsync.
-- members: Players.CharacterAutoLoads, Players.RespawnTime
local Players = game:GetService("Players")
--- server
Players.RespawnTime = 1
local Player = P.player()
P.meet("ready")
local Deadline = time() + 20
while Player.Character == nil and time() < Deadline do
	task.wait()
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#Character: "It is automatically loaded when `Class.Players.CharacterAutoLoads` is `true`"
local First = Player.Character
print("a joined player's character with CharacterAutoLoads: " .. tostring(First ~= nil))
task.wait(1)
local Added
Player.CharacterAdded:Connect(function()
	Added = time()
end)
local function Die()
	Added = nil
	local Humanoid = Player.Character and Player.Character:FindFirstChildOfClass("Humanoid")
	if Humanoid then
		Humanoid.Health = 0
	end
	return time()
end
local Died = Die()
task.wait(10)
local Short = if Added then Added - Died else 0
Players.RespawnTime = 4
Died = Die()
task.wait(13)
local Long = if Added then Added - Died else 0
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#RespawnTime: "This property controls the time, in seconds, it takes for a player to respawn when `Class.Players.CharacterAutoLoads` is true."
print("respawned no sooner than a RespawnTime of 1 and of 4: " .. tostring(Short >= 1) .. " " .. tostring(Long >= 4))
print("3 seconds more of it take " .. string.format("%.0f", Long - Short) .. " seconds longer")
Players.CharacterAutoLoads = false
Die()
task.wait(13)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#CharacterAutoLoads: "will not spawn until the `Class.Player:LoadCharacterAsync()` function is called for each `Class.Player`"
print("respawned with CharacterAutoLoads off: " .. tostring(Added ~= nil))
Player:LoadCharacterAsync()
task.wait(0.5)
print("after LoadCharacterAsync: " .. tostring(Added ~= nil))
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
