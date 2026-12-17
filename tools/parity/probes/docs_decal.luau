-- Decal, Texture and FaceInstance as Roblox's reference states them (expected/docs_decal.txt names the pages):
-- FaceInstance cannot be created, Decal is one and Texture a Decal; Face takes each NormalId; a Decal's
-- EmissiveStrength defaults to 1, EmissiveTint to white, its normal, roughness, metalness and emissive maps to an empty
-- content and ResampleMode to Default (inherited by Texture); the other documented properties read back as set
-- members: Decal.EmissiveStrength, Decal.EmissiveTint, Decal.EmissiveMaskContent, Decal.NormalMapContent
-- members: Decal.RoughnessMapContent, Decal.MetalnessMapContent, Decal.ResampleMode
-- not counted (only type, existence, no-error or a read-back): FaceInstance.Face, Decal.Color3, Decal.Transparency, Decal.Rotation, Decal.UVOffset, Decal.UVScale, Decal.ZIndex, Decal.AutoLocalize, Decal.ColorMap, Decal.ColorMapContent, Texture.OffsetStudsU, Texture.OffsetStudsV, Texture.StudsPerTileU, Texture.StudsPerTileV
local function Describe(Value)
	return Value.SourceType.Name .. " " .. tostring(Value.Uri)
end
local function Rgb(Color)
	return P.nums(Color.R, Color.G, Color.B)
end

-- a write a probe line reads back; a refused write leaves the old value, so only that line differs
local function Set(Object, Property, Value)
	pcall(function()
		(Object :: any)[Property] = Value
	end)
end

-- "FaceInstance is an abstract class from which the Decal and Texture classes inherit" (tagged NotCreatable)
print("face-instance-new-fails " .. tostring(not pcall(Instance.new, "FaceInstance")))
local Decal = Instance.new("Decal")
local Texture = Instance.new("Texture")
print("decal-isa " .. Decal.ClassName .. " " .. tostring(Decal:IsA("FaceInstance")))
print("texture-isa " .. Texture.ClassName .. " " .. tostring(Texture:IsA("Decal")) .. " " .. tostring(Texture:IsA("FaceInstance")))

-- "Sets which face of the parent BasePart the object appears on"
print("face-type " .. typeof(Decal.Face) .. " " .. tostring(Decal.Face.EnumType == Enum.NormalId))
for _, Face in { Enum.NormalId.Right, Enum.NormalId.Top, Enum.NormalId.Back, Enum.NormalId.Left, Enum.NormalId.Bottom, Enum.NormalId.Front } do
	Decal.Face = Face
	Texture.Face = Face
	print("face " .. Face.Name .. " " .. Decal.Face.Name .. " " .. Texture.Face.Name)
end

-- "Defaults to 1. Negative values are treated as 0, and a value of 0 turns off the glow"
print("emissive-strength-default " .. P.num(Decal.EmissiveStrength))
Decal.EmissiveStrength = 2.5
print("emissive-strength-set " .. P.num(Decal.EmissiveStrength))
-- "Defaults to white, which leaves the emissive color unchanged"
print("emissive-tint-default " .. Rgb(Decal.EmissiveTint))
Decal.EmissiveTint = Color3.new(1, 0.5, 0)
print("emissive-tint-set " .. Rgb(Decal.EmissiveTint))
-- the emissive mask, normal, roughness and metalness maps each default "to an empty content"
for _, Name in { "EmissiveMaskContent", "NormalMapContent", "RoughnessMapContent", "MetalnessMapContent" } do
	print("map-default " .. Name .. " " .. (Decal :: any)[Name].SourceType.Name)
	Set(Decal, Name, Content.fromUri("rbxassetid://55"))
	print("map-set " .. Name .. " " .. Describe((Decal :: any)[Name]))
end
-- "The default Enum.ResamplerMode.Default uses bilinear filtering"; "also inherited by Texture"
print("resample-default " .. Decal.ResampleMode.Name .. " " .. Texture.ResampleMode.Name)
Decal.ResampleMode = Enum.ResamplerMode.Pixelated
Texture.ResampleMode = Enum.ResamplerMode.Pixelated
print("resample-set " .. Decal.ResampleMode.Name .. " " .. Texture.ResampleMode.Name)

-- "The Color3 tint of the Decal"
Decal.Color3 = Color3.new(0.5, 0.25, 1)
print("color3 " .. typeof(Decal.Color3) .. " " .. Rgb(Decal.Color3))
-- "0 being completely opaque and 1 completely transparent"
for _, Value in { 0, 0.5, 1 } do
	Decal.Transparency = Value
	print("transparency " .. P.num(Decal.Transparency))
end
-- "the rotation angle of the decal texture in degrees"
Decal.Rotation = 45
print("rotation " .. P.num(Decal.Rotation))
-- U and V offset and scale as a Vector2's X and Y
Decal.UVOffset = Vector2.new(0.5, 0.25)
print("uv-offset " .. typeof(Decal.UVOffset) .. " " .. P.nums(Decal.UVOffset.X, Decal.UVOffset.Y))
Decal.UVScale = Vector2.new(2, 4)
print("uv-scale " .. typeof(Decal.UVScale) .. " " .. P.nums(Decal.UVScale.X, Decal.UVScale.Y))
-- an int; "use larger separations between ZIndex values such as 10 or 100"
Decal.ZIndex = 10
print("z-index " .. P.num(Decal.ZIndex))
Decal.ZIndex = 100
print("z-index-100 " .. P.num(Decal.ZIndex))
print("auto-localize-type " .. type(Decal.AutoLocalize))
Decal.AutoLocalize = false
print("auto-localize-off " .. tostring(Decal.AutoLocalize))
Decal.AutoLocalize = true
print("auto-localize-on " .. tostring(Decal.AutoLocalize))
-- ColorMap takes a content ID, ColorMapContent a Content
Decal.ColorMap = "rbxassetid://66"
print("color-map " .. type(Decal.ColorMap) .. " " .. Decal.ColorMap)
Decal.ColorMapContent = Content.fromUri("rbxassetid://77")
print("color-map-content " .. typeof(Decal.ColorMapContent) .. " " .. Describe(Decal.ColorMapContent))

-- offsets and tile sizes in studs, floats
Texture.OffsetStudsU = 0.5
Texture.OffsetStudsV = -1.25
print("offset-studs " .. P.nums(Texture.OffsetStudsU, Texture.OffsetStudsV))
Texture.StudsPerTileU = 4
Texture.StudsPerTileV = 0.25
print("studs-per-tile " .. P.nums(Texture.StudsPerTileU, Texture.StudsPerTileV))
print("texture-types " .. type(Texture.OffsetStudsU) .. " " .. type(Texture.OffsetStudsV) .. " " .. type(Texture.StudsPerTileU) .. " " .. type(Texture.StudsPerTileV))
