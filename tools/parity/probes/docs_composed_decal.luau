-- AssetService's composed decals as Roblox's reference states them (expected/docs_composed_decal.txt names the page):
-- GetComposedDecalLayers returns "the layer stack that ComposeDecalAsync() composed onto decal, bottom layer first", maps "the layer
-- doesn't have are left out", an empty array for a decal that is not composed, "including after any of its maps has been set, which
-- clears the composition", and throws for nil; ComposeDecalAsync clears the decal's maps, has "a limit of 8 layers", needs a ColorMap
-- "in every layer", and raises for a decal whose call is still pending. The layers' maps are own ids nothing holds: only what the two
-- members answer is compared
-- members: AssetService:ComposeDecalAsync, AssetService:GetComposedDecalLayers
local AssetService = game:GetService("AssetService")
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local function Map(Number)
	return Content.fromUri("rbxassetid://" .. 7000000000000200 + Number)
end
local function Layers(Count)
	local List = {}
	for Index = 1, Count do
		List[Index] = { ColorMap = Map(Index) }
	end
	return List
end
Show("not-composed", function()
	return #AssetService:GetComposedDecalLayers(Instance.new("Decal"))
end)
Show("nil-throws", function()
	return not pcall(AssetService.GetComposedDecalLayers, AssetService, nil)
end)
local Decal = Instance.new("Decal")
Decal.TextureContent = Map(9)
Show("composed", function()
	AssetService:ComposeDecalAsync(Decal, {
		{ ColorMap = Map(1), NormalMap = Map(2) },
		{ ColorMap = Map(3), MetalnessMap = Map(4), RoughnessMap = Map(5) },
	})
	local Read = AssetService:GetComposedDecalLayers(Decal)
	local Parts = {}
	for Index, Layer in Read do
		local Keys = {}
		for Key, Value in Layer do
			table.insert(Keys, `{Key} {string.sub(Value.Uri, -1)}`)
		end
		table.sort(Keys)
		Parts[Index] = table.concat(Keys, ", ")
	end
	return table.concat(Parts, "; ")
end)
Show("map-cleared", function()
	return Decal.TextureContent.SourceType.Name
end)
-- "passing the result back to it composes another decal that looks the same"
Show("passed-back", function()
	local Other = Instance.new("Decal")
	AssetService:ComposeDecalAsync(Other, AssetService:GetComposedDecalLayers(Decal))
	return #AssetService:GetComposedDecalLayers(Other)
end)
Show("map-set-clears", function()
	Decal.TextureContent = Map(6)
	return #AssetService:GetComposedDecalLayers(Decal)
end)
Show("eight-layers", function()
	local Full = Instance.new("Decal")
	AssetService:ComposeDecalAsync(Full, Layers(8))
	return #AssetService:GetComposedDecalLayers(Full)
end)
Show("no-color-map-throws", function()
	return not pcall(AssetService.ComposeDecalAsync, AssetService, Instance.new("Decal"), { { NormalMap = Map(1) } })
end)
Show("pending-throws", function()
	local Busy = Instance.new("Decal")
	task.spawn(function()
		AssetService:ComposeDecalAsync(Busy, Layers(1))
	end)
	return not pcall(AssetService.ComposeDecalAsync, AssetService, Busy, Layers(1))
end)
