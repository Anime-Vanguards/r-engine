-- InsertService's methods called with nothing and with a last argument its parameter's type refuses, as argument_checks_members.luau
-- calls the other classes': the text each raises. In a probe of its own, as a Studio recording names no InsertService. Nothing runs.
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
local function Text(Method, ...)
	local Ok, Message = pcall(Method, ...)
	return if Ok then "ran" else tostring(Message)
end
-- (class, its methods: the name, how many parameters, the last argument: 0 a table, 1 a number, 2 a string)
for _, Entry in {
	{ "InsertService", { { "ApproveAssetId", 1, 0 }, { "ApproveAssetVersionId", 1, 0 }, { "Insert", 1, 1 }, { "GetCollection", 1, 0 },
		{ "GetFreeDecals", 2, 0 }, { "GetFreeDecalsAsync", 2, 0 }, { "GetFreeModels", 2, 0 }, { "GetFreeModelsAsync", 2, 0 },
		{ "GetLatestAssetVersionAsync", 1, 0 }, { "GetUserCategories", 1, 0 }, { "GetUserSets", 1, 0 }, { "LoadAsset", 1, 0 }, { "LoadAssetVersion", 1, 0 },
		{ "loadAsset", 1, 0 } } },
} do
	local Object = Reach(Entry[1])
	for _, Case in Entry[2] do
		local Method = Object[Case[1]]
		local Arguments = table.create(Case[2])
		Arguments[Case[2]] = if Case[3] == 0 then {} elseif Case[3] == 1 then 5 else "no such item"
		print(Entry[1] .. "." .. Case[1] .. ": " .. Text(Method, Object) .. (if Case[3] then " | " .. Text(Method, Object, table.unpack(Arguments, 1, Case[2])) else ""))
	end
end
