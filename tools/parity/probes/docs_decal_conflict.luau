-- What Roblox's reference states of the maps' Content written (expected/docs_decal_conflict.txt names the page), kept
-- apart from docs_decal.luau: an older measurement found a game script lacks the capability to write it, so r-engine
-- stays as it is until Studio is recorded.
-- members: Decal.EmissiveMaskContent, Decal.NormalMapContent, Decal.RoughnessMapContent, Decal.MetalnessMapContent
local function Describe(Value)
	return Value.SourceType.Name .. " " .. tostring(Value.Uri)
end
local function Set(Object, Property, Value)
	pcall(function()
		(Object :: any)[Property] = Value
	end)
end
local Decal = Instance.new("Decal")
for _, Name in { "EmissiveMaskContent", "NormalMapContent", "RoughnessMapContent", "MetalnessMapContent" } do
	Set(Decal, Name, Content.fromUri("rbxassetid://55"))
	print("map-set " .. Name .. " " .. Describe((Decal :: any)[Name]))
end
