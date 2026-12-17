-- What Roblox's reference states of CreateDefaultPlayerModule read (expected/docs_starter_player_conflict.txt names the
-- page), kept apart from docs_starter_player.luau: an older measurement found a game script lacks the capability to
-- write it, so r-engine stays as it is until Studio is recorded.
-- members: StarterPlayer.CreateDefaultPlayerModule
local StarterPlayer = game:GetService("StarterPlayer")
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
-- "When set to true (default)"
Show("create-default-player-module", function()
	return tostring(StarterPlayer.CreateDefaultPlayerModule)
end)
