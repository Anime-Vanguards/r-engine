-- InsertService's methods that wait, refused in a thread that cannot yield, as stand_ins.luau asks of the other classes'. In a probe
-- of its own, as a Studio recording names no InsertService.
local function Reach(Class)
	if Class == "Terrain" then
		return workspace.Terrain
	end
	local Ok, Value = pcall(Instance.new, Class)
	if Ok then
		return Value
	end
	Ok, Value = pcall(game.GetService, game, Class)
	return if Ok then Value else nil
end
local function Types(Results)
	if not Results[1] then
		return "raises " .. tostring(Results[2])
	end
	local Found = {}
	for Index = 2, Results.n do
		local Value = Results[Index]
		table.insert(Found, if typeof(Value) == "Instance" then `{Value.ClassName} {Value.Name} {tostring(Value.Parent)}` elseif typeof(Value) == "EnumItem" then tostring(Value.EnumType) else typeof(Value))
	end
	return `{Results.n - 1} {table.concat(Found, ", ")}`
end
local Waits = {
	{ "InsertService", "InsertService", { { "GetFreeDecals", "x", 1 }, { "GetFreeDecalsAsync", "x", 1 }, { "GetFreeModels", "x", 1 },
		{ "GetFreeModelsAsync", "x", 1 }, { "GetLatestAssetVersionAsync", 1 } } },
}
-- (a metamethod's thread cannot yield)
for _, Entry in Waits do
	local Object = Reach(Entry[2])
	for _, Case in Entry[3] do
		local Results = nil
		local _ = setmetatable({}, { __index = function()
			Results = table.pack(pcall(Object[Case[1]], Object, table.unpack(Case, 2)))
			return nil
		end }).Key
		print(`{Entry[1]}.{Case[1]} held: {Types(Results)}`)
	end
end
-- (what a client refuses of it at once, whatever the asset: side_refusals.luau's other classes)
if not game:GetService("RunService"):IsServer() then
	local Inserts = game:GetService("InsertService") :: any
	for _, Name in { "LoadAsset", "LoadAssetVersion", "loadAsset" } do
		print(`InsertService.{Name}: {select(2, pcall(Inserts[Name], Inserts, 1))}`)
	end
end
