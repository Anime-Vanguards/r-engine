-- service_access's answers for CoreScriptSyncService, which that probe leaves out. (The service that inserts assets, once asked here too, is one of the
-- services starting_tree lists in the game from its start: getting it there makes nothing.)
local function Outcome(Ok, Value)
	if not Ok then
		return "err " .. (string.gsub(tostring(Value), 'DataModel "[^"]*"', 'DataModel "<game>"'))
	elseif Value == nil then
		return "nil"
	elseif typeof(Value) == "Instance" then
		return "inst " .. Value.ClassName .. "/" .. Value.Name
	end
	return typeof(Value)
end
for _, Name in { "CoreScriptSyncService" } do
	local Find = Outcome(pcall(game.FindService, game, Name))
	local Get = Outcome(pcall(game.GetService, game, Name))
	local Again = Outcome(pcall(game.FindService, game, Name))
	local Child = Outcome(pcall(game.FindFirstChildOfClass, game, Name))
	local Index = Outcome(pcall(function()
		return (game :: any)[Name]
	end))
	print(Name, "|", Find, "|", Get, "|", Again, "|", Child, "|", Index)
end
