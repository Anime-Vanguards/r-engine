-- service_access's answers for the two services its Studio recording leaves out: the recorder refuses a script that names them, so
-- nothing recorded in Studio settles these lines yet.
-- not measured (not-recordable): It asks for two services that our recorder refuses to let any script name.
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
for _, Name in { "CoreScriptSyncService", "InsertService" } do
	local Find = Outcome(pcall(game.FindService, game, Name))
	local Get = Outcome(pcall(game.GetService, game, Name))
	local Again = Outcome(pcall(game.FindService, game, Name))
	local Child = Outcome(pcall(game.FindFirstChildOfClass, game, Name))
	local Index = Outcome(pcall(function()
		return (game :: any)[Name]
	end))
	print(Name, "|", Find, "|", Get, "|", Again, "|", Child, "|", Index)
end
