-- SurfaceAppearance as Roblox's reference states it (expected/docs_surface_appearance.txt names the page): ResampleMode
-- defaults to Default; the color, normal, roughness and metalness map contents default to an empty content; every map
-- content refuses a write from a game script (PluginSecurity); AlphaMode takes Enum.AlphaMode's values, and Color,
-- EmissiveStrength and EmissiveTint read back as set
-- members: SurfaceAppearance.ResampleMode, SurfaceAppearance.ColorMapContent, SurfaceAppearance.NormalMapContent
-- members: SurfaceAppearance.RoughnessMapContent, SurfaceAppearance.MetalnessMapContent, SurfaceAppearance.EmissiveMaskContent
-- not counted (only type, existence, no-error or a read-back): SurfaceAppearance.AlphaMode, SurfaceAppearance.Color, SurfaceAppearance.EmissiveStrength, SurfaceAppearance.EmissiveTint
local function Rgb(Color)
	return P.nums(Color.R, Color.G, Color.B)
end

local Surface = Instance.new("SurfaceAppearance")
print("classname " .. Surface.ClassName)

-- "Defaults to Enum.ResamplerMode.Default"
print("resample-default " .. Surface.ResampleMode.Name)
Surface.ResampleMode = Enum.ResamplerMode.Pixelated
print("resample-set " .. Surface.ResampleMode.Name)

-- "It defaults to an empty content, in which case no color map is applied" (and the same for the normal, roughness
-- and metalness maps)
for _, Name in { "ColorMapContent", "NormalMapContent", "RoughnessMapContent", "MetalnessMapContent" } do
	local Value = (Surface :: any)[Name]
	print("map-default " .. Name .. " " .. typeof(Value) .. " " .. Value.SourceType.Name)
end
-- written only at PluginSecurity: "most SurfaceAppearance properties cannot be modified by scripts"
for _, Name in { "ColorMapContent", "NormalMapContent", "RoughnessMapContent", "MetalnessMapContent", "EmissiveMaskContent" } do
	local Ok = pcall(function()
		(Surface :: any)[Name] = Content.fromUri("rbxassetid://1")
	end)
	print("map-write-fails " .. Name .. " " .. tostring(not Ok))
end
print("emissive-mask-type " .. typeof(Surface.EmissiveMaskContent))

-- "Determines how the alpha channel of the ColorMap is used"
print("alpha-mode-type " .. typeof(Surface.AlphaMode) .. " " .. tostring(Surface.AlphaMode.EnumType == Enum.AlphaMode))
for _, Mode in { Enum.AlphaMode.Overlay, Enum.AlphaMode.Transparency, Enum.AlphaMode.TintMask, Enum.AlphaMode.Opaque } do
	Surface.AlphaMode = Mode
	print("alpha-mode " .. Mode.Name .. " " .. Surface.AlphaMode.Name)
end

-- "Applies a tint to your existing colormap ... programmatically with Color3"
Surface.Color = Color3.new(0.5, 0.25, 1)
print("color " .. typeof(Surface.Color) .. " " .. Rgb(Surface.Color))
-- "a multiplier to control how strong the emissive contribution is"
print("emissive-strength-type " .. type(Surface.EmissiveStrength))
Surface.EmissiveStrength = 3
print("emissive-strength-set " .. P.num(Surface.EmissiveStrength))
-- "an RGB color for tinting emissive contribution"
Surface.EmissiveTint = Color3.new(0, 0.5, 1)
print("emissive-tint " .. typeof(Surface.EmissiveTint) .. " " .. Rgb(Surface.EmissiveTint))
