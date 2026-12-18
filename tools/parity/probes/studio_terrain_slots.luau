-- Terrain material slots as a script reads them, for a recording: what GetMaterialSlot answers (how many values, and each) for every
-- slot 0 to 63 never set, for a slot set and then reset, and for a slot reset that was never set. docs_terrain.luau found an unset
-- slot 5 reading Enum.Material.Brick (the page: nil) and a reset one answering no value at all, in a Studio 0.751 play test.
-- members: Terrain:GetMaterialSlot, Terrain:SetMaterialSlot, Terrain:ResetMaterialSlot
local Terrain = workspace.Terrain
local function Read(Index)
	local Results = table.pack(pcall(Terrain.GetMaterialSlot, Terrain, Index))
	if not Results[1] then
		return "error " .. P.err(Results[2])
	end
	local Parts = { tostring(Results.n - 1) }
	for At = 2, Results.n do
		local Value = Results[At]
		table.insert(Parts, if typeof(Value) == "Color3" then P.nums(Value.R, Value.G, Value.B) elseif typeof(Value) == "string" then "[" .. Value .. "]" else tostring(Value))
	end
	return table.concat(Parts, " ")
end
local Unset = {}
for Index = 0, 63 do
	table.insert(Unset, Index .. "=" .. Read(Index))
end
print("unset " .. table.concat(Unset, ", "))
print("set " .. P.try(function()
	Terrain:SetMaterialSlot(5, Enum.Material.Rock, "", Color3.new(1, 0, 0))
end) .. " -> " .. Read(5))
print("reset " .. P.try(function()
	Terrain:ResetMaterialSlot(5)
end) .. " -> " .. Read(5))
print("reset-again " .. P.try(function()
	Terrain:ResetMaterialSlot(5)
end) .. " -> " .. Read(5))
print("reset-unset " .. P.try(function()
	Terrain:ResetMaterialSlot(30)
end) .. " -> " .. Read(30))
print("set-again " .. P.try(function()
	Terrain:SetMaterialSlot(5, Enum.Material.Sand, "", Color3.new(0, 1, 0))
end) .. " -> " .. Read(5))
Terrain:ResetMaterialSlot(5)
print("after " .. Read(5) .. " / " .. Read(6) .. " / " .. Read(22) .. " / " .. Read(23))
