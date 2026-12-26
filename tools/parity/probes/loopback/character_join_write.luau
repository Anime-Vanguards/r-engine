-- parity: loopback place=studio clients=3 web=off
-- What becomes of a joining player's own character (Players.CharacterAutoLoads, src/services/players.rs) when a script writes nil over the empty
-- Character in PlayerAdded, or loads one with LoadCharacter: it comes either way, after LoadCharacter as a second one.
-- (a rig of the script's own: character_join_write_rig.luau)
local Players = game:GetService("Players")
--- server
local Cases = {
	{ "nothing written", function() end },
	{ "nil", function(Player) Player.Character = nil end },
	{ "LoadCharacter", function(Player) Player:LoadCharacter() end },
}
local Rows = {}
Players.PlayerAdded:Connect(function(Player)
	Player.CanLoadCharacterAppearance = false
	local Case, Log = Cases[Player.UserId], {}
	local function Note(Text)
		table.insert(Log, Text)
	end
	Player.CharacterAdded:Connect(function() Note("added") end)
	Player.CharacterRemoving:Connect(function() Note("removing") end)
	Case[2](Player)
	Note("the write returned")
	task.wait(3)
	local Held = Player.Character
	Rows[Player.UserId] = `{Case[1]}: {table.concat(Log, ", ")}; after 3 s: {if Held then "a character" else "nil"}`
end)
P.players()
while not (Rows[1] and Rows[2] and Rows[3]) do
	task.wait()
end
P.meet("end")
for _, Row in Rows do
	print(Row)
end
--- client
P.meet("end")
