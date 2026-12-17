-- MaterialVariant as Roblox's reference states it (expected/docs_material_variant.txt names the pages): the types and enums
-- of its scriptable properties, values written and read back, BaseMaterial refusing a game script's write (plugin
-- security), and an enum property refusing another enum's item
-- members: MaterialVariant.BaseMaterial
-- not counted (only type, existence, no-error or a read-back): MaterialVariant.AlphaMode, MaterialVariant.CustomPhysicalProperties, MaterialVariant.EmissiveStrength, MaterialVariant.EmissiveTint, MaterialVariant.MaterialPattern, MaterialVariant.StudsPerTile
local function check(Label, Call)
	local Ok, Result = pcall(Call)
	print(Label .. " " .. (if Ok then tostring(Result) else "error " .. P.err(Result)))
end
local function throws(Label, Call)
	print(Label .. " " .. tostring(not pcall(Call)))
end

local Variant = Instance.new("MaterialVariant")
check("class", function()
	return Variant.ClassName
end)
-- BaseMaterial: a Material, written only with plugin security
check("base-material-type", function()
	return tostring(Variant.BaseMaterial.EnumType == Enum.Material)
end)
throws("base-material-write-throws", function()
	Variant.BaseMaterial = Enum.Material.Wood
end)
-- AlphaMode: an AlphaMode
check("alpha-mode-type", function()
	return tostring(Variant.AlphaMode.EnumType == Enum.AlphaMode)
end)
check("alpha-mode-set", function()
	Variant.AlphaMode = Enum.AlphaMode.Transparency
	local First = Variant.AlphaMode.Name
	Variant.AlphaMode = Enum.AlphaMode.Overlay
	return First .. " " .. Variant.AlphaMode.Name
end)
throws("alpha-mode-wrong-enum-throws", function()
	Variant.AlphaMode = Enum.MaterialPattern.Organic
end)
-- MaterialPattern: Regular or Organic
check("material-pattern-type", function()
	return tostring(Variant.MaterialPattern.EnumType == Enum.MaterialPattern)
end)
check("material-pattern-set", function()
	Variant.MaterialPattern = Enum.MaterialPattern.Organic
	local First = Variant.MaterialPattern.Name
	Variant.MaterialPattern = Enum.MaterialPattern.Regular
	return First .. " " .. Variant.MaterialPattern.Name
end)
-- EmissiveStrength (a float multiplier), EmissiveTint (an RGB colour), StudsPerTile (a float)
check("emissive-strength", function()
	Variant.EmissiveStrength = 2.5
	return typeof(Variant.EmissiveStrength) .. " " .. P.f32(Variant.EmissiveStrength)
end)
check("emissive-tint", function()
	Variant.EmissiveTint = Color3.new(1, 0.5, 0)
	local Tint = Variant.EmissiveTint
	return typeof(Tint) .. " " .. P.f32s(Tint.R, Tint.G, Tint.B)
end)
check("studs-per-tile", function()
	Variant.StudsPerTile = 4
	return typeof(Variant.StudsPerTile) .. " " .. P.f32(Variant.StudsPerTile)
end)
-- CustomPhysicalProperties: "The assigned PhysicalProperties apply only when that value was constructed with explicit values"
check("custom-physical-properties", function()
	Variant.CustomPhysicalProperties = PhysicalProperties.new(1, 0.5, 0.25)
	local Properties = Variant.CustomPhysicalProperties
	return typeof(Properties) .. " " .. P.f32s(Properties.Density, Properties.Friction, Properties.Elasticity)
end)
Variant:Destroy()
