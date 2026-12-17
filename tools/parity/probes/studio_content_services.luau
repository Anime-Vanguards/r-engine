-- AssetService, InsertService, ContentProvider, MaterialService and MaterialVariant cases the reference leaves open, for a
-- Studio recording (none reaches the web): the argument cast errors of the asset-loading methods, the server-only prompts
-- called from a client, GetComposedDecalLayers on a plain Decal and on nil, ComposeDecalAsync with no layers,
-- CreateEditableMeshAsync of an empty mesh, ListEncryptedAssets' item type, a session key that isn't one, MaterialService's
-- override names before any are set, and a new MaterialVariant's property values
-- members: InsertService:LoadAsset, InsertService:LoadAssetVersion, InsertService:GetLatestAssetVersionAsync
-- members: AssetService:LoadAssetAsync, AssetService:GetComposedDecalLayers, AssetService:ComposeDecalAsync
-- members: AssetService:PromptCreatePlatformContentAsync, AssetService:PromptImportAnimationClipFromVideoAsync
-- members: AssetService:CreateEditableMeshAsync, ContentProvider:ListEncryptedAssets, ContentProvider:RegisterDefaultSessionKey
-- members: MaterialService:GetBaseMaterialOverride, MaterialVariant.AlphaMode, MaterialVariant.BaseMaterial
-- members: MaterialVariant.CustomPhysicalProperties, MaterialVariant.EmissiveStrength, MaterialVariant.EmissiveTint
-- members: MaterialVariant.MaterialPattern, MaterialVariant.StudsPerTile
local AssetService = game:GetService("AssetService")
local InsertService = game:GetService("InsertService")
local ContentProvider = game:GetService("ContentProvider")
local MaterialService = game:GetService("MaterialService")
local Players = game:GetService("Players")

local function check(Label, Call)
	local Results = table.pack(pcall(Call))
	if Results[1] then
		local Out = {}
		for Index = 2, Results.n do
			local Value = Results[Index]
			table.insert(Out, if typeof(Value) == "Instance" then Value.ClassName else tostring(Value))
		end
		print(Label .. " ok " .. table.concat(Out, " "))
	else
		print(Label .. " error " .. P.err(Results[2]))
	end
end

-- casts checked before any request
check("insert-load-asset-cast", function()
	return InsertService:LoadAsset("not a number")
end)
check("insert-load-asset-version-cast", function()
	return InsertService:LoadAssetVersion("not a number")
end)
check("insert-latest-version-cast", function()
	return InsertService:GetLatestAssetVersionAsync("not a number")
end)
check("asset-load-asset-async-cast", function()
	return AssetService:LoadAssetAsync("not a number")
end)
-- server-only methods called from a client
check("prompt-create-platform-content-client", function()
	return AssetService:PromptCreatePlatformContentAsync(Players.LocalPlayer, AssetService:CreateEditableImage({ Size = Vector2.new(2, 2) }), Enum.AssetType.Image)
end)
check("prompt-import-animation-client", function()
	return AssetService:PromptImportAnimationClipFromVideoAsync(Players.LocalPlayer, function() end)
end)
-- GetComposedDecalLayers: "returns an empty array if decal isn't composed"; "It throws if decal is nil"
check("composed-layers-plain", function()
	return #AssetService:GetComposedDecalLayers(Instance.new("Decal"))
end)
check("composed-layers-nil", function()
	return AssetService:GetComposedDecalLayers(nil)
end)
-- ComposeDecalAsync with no layers (layers with maps would fetch their assets)
check("compose-empty", function()
	return AssetService:ComposeDecalAsync(Instance.new("Decal"), {})
end)
-- an empty mesh copied
check("mesh-async-empty", function()
	local Copy = AssetService:CreateEditableMeshAsync(Content.fromObject(AssetService:CreateEditableMesh()))
	return Copy.FixedSize, #Copy:GetVertices()
end)
-- the key registry
check("list-encrypted-item", function()
	ContentProvider:RegisterEncryptedAsset("rbxassetid://987654321012348", "probe-key")
	local List = ContentProvider:ListEncryptedAssets()
	local Kinds = {}
	for _, Item in List do
		table.insert(Kinds, typeof(Item) .. ":" .. tostring(Item))
	end
	ContentProvider:UnregisterEncryptedAsset("rbxassetid://987654321012348")
	return table.concat(Kinds, ",")
end)
check("register-default-session-key-garbage", function()
	ContentProvider:RegisterDefaultSessionKey("not a session key")
	ContentProvider:UnregisterDefaultEncryptionKey()
	return "done"
end)
-- override names before any are set
check("material-overrides-default", function()
	return string.format("%q %q %q", MaterialService:GetBaseMaterialOverride(Enum.Material.Plastic), MaterialService:GetBaseMaterialOverride(Enum.Material.Grass), MaterialService:GetBaseMaterialOverride(Enum.Material.Air))
end)
-- a new MaterialVariant
check("material-variant-defaults", function()
	local Variant = Instance.new("MaterialVariant")
	local Tint = Variant.EmissiveTint
	return Variant.Name, Variant.BaseMaterial.Name, Variant.AlphaMode.Name, Variant.MaterialPattern.Name, P.f32(Variant.EmissiveStrength), P.f32s(Tint.R, Tint.G, Tint.B), P.f32(Variant.StudsPerTile)
end)
check("material-variant-physical-default", function()
	local Properties = Instance.new("MaterialVariant").CustomPhysicalProperties
	if Properties == nil then
		return "nil"
	end
	return P.f32s(Properties.Density, Properties.Friction, Properties.Elasticity, Properties.FrictionWeight, Properties.ElasticityWeight)
end)
check("material-variant-studs-per-tile-limits", function()
	local Variant = Instance.new("MaterialVariant")
	Variant.StudsPerTile = 0
	local Zero = Variant.StudsPerTile
	Variant.StudsPerTile = -5
	return P.f32(Zero), P.f32(Variant.StudsPerTile)
end)
