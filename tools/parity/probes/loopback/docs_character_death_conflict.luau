-- parity: loopback
-- What Roblox's reference states of StarterPlayer.ClassicDeath (expected/loopback/docs_character_death_conflict.txt names the pages):
-- with it disabled, "characters spawn with Humanoid.BreakJointsOnDeath = false". Kept apart from docs_character_death.luau: a Studio
-- server recorded through documented APIs spawned its characters with CharacterBreakJointsOnDeath's value whether ClassicDeath was on
-- or off (lua/server.luau names the recording), and r-engine follows the recording.
-- members: StarterPlayer.ClassicDeath
--- server
local Player = P.player()
local StarterPlayer = game:GetService("StarterPlayer")
local function Spawned(BreakJoints, Classic)
	StarterPlayer.CharacterBreakJointsOnDeath = BreakJoints
	StarterPlayer.ClassicDeath = Classic
	Player:LoadCharacterAsync()
	return tostring(Player.Character:WaitForChild("Humanoid", 5).BreakJointsOnDeath)
end
print("break-joints-on classic-off " .. Spawned(true, false))
print("starting-value-only " .. (function()
	local Humanoid = Player.Character.Humanoid
	StarterPlayer.ClassicDeath = true
	return tostring(Humanoid.BreakJointsOnDeath)
end)())
P.meet("done")
--- client
P.meet("done")
