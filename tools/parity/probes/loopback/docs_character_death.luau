-- parity: loopback
-- StarterPlayer's CharacterBreakJointsOnDeath as Roblox's reference states it (expected/loopback/docs_character_death.txt names the
-- pages): it "determines the starting value of Humanoid.BreakJointsOnDeath for a player's Player.Character". What the reference
-- states of ClassicDeath is in docs_character_death_conflict.luau.
-- members: StarterPlayer.CharacterBreakJointsOnDeath
--- server
local Player = P.player()
local StarterPlayer = game:GetService("StarterPlayer")
local function Spawned(BreakJoints, Classic)
	StarterPlayer.CharacterBreakJointsOnDeath = BreakJoints
	StarterPlayer.ClassicDeath = Classic
	Player:LoadCharacterAsync()
	return tostring(Player.Character:WaitForChild("Humanoid", 5).BreakJointsOnDeath)
end
print("break-joints-on classic-on " .. Spawned(true, true))
print("break-joints-off classic-on " .. Spawned(false, true))
P.meet("done")
--- client
P.meet("done")
