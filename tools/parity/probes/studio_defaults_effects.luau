-- What every documented property of a new instance reads, for Studio to record (Roblox's reference states few of these defaults):
-- one line per class and property, its own and those it inherits. A class or property Studio does not have says so.
-- Classes and properties: the reference's, creator-docs 998990ac, without what a game script may not read.
local Properties = {
	Atmosphere = "Color Decay Density Glare Haze Offset StartDistance",
	Beam = "Attachment0 Attachment1 Brightness Color CurveSize0 CurveSize1 Enabled FaceCamera LightEmission LightInfluence"
		.. " Segments Texture TextureContent TextureLength TextureMode TextureSpeed Transparency Width0 Width1 ZOffset",
	BloomEffect = "Intensity Size Threshold",
	BlurEffect = "Size",
	Clouds = "Color Cover Density Enabled",
	ColorCorrectionEffect = "Brightness Contrast Saturation TintColor",
	ColorGradingEffect = "TonemapperPreset",
	Decal = "AutoLocalize Color3 ColorMap ColorMapContent EmissiveMaskContent EmissiveStrength EmissiveTint MetalnessMapContent"
		.. " NormalMapContent ResampleMode Rotation RoughnessMapContent Shiny Specular Texture TextureContent Transparency"
		.. " UVOffset UVScale ZIndex",
	DepthOfFieldEffect = "FarIntensity FocusDistance InFocusRadius NearIntensity",
	Explosion = "BlastPressure BlastRadius DestroyJointRadiusPercent ExplosionType Position TimeScale Visible",
	FaceInstance = "Face",
	Fire = "Color Enabled Heat SecondaryColor Size TimeScale size",
	Highlight = "Adornee DepthMode Enabled FillColor FillTransparency OutlineColor OutlineTransparency",
	Light = "Brightness Color Enabled Shadows",
	MaterialVariant = "AlphaMode BaseMaterial CustomPhysicalProperties EmissiveStrength EmissiveTint MaterialPattern StudsPerTile",
	ParticleEmitter = "Acceleration Brightness Color Drag EmissionDirection Enabled FlipbookBlendFrames FlipbookFramerate"
		.. " FlipbookIncompatible FlipbookLayout FlipbookMode FlipbookSizeX FlipbookSizeY FlipbookStartRandom Lifetime"
		.. " LightEmission LightInfluence LockedToPart Orientation Rate RotSpeed Rotation Shape ShapeInOut ShapePartial"
		.. " ShapeStyle Size Speed SpreadAngle Squash Texture TextureContent TimeScale Transparency VelocityInheritance"
		.. " VelocitySpread WindAffectsDrag ZOffset",
	ParticleEmitter2D = "Acceleration Blend Brightness Color Drag EmissionAngle EmissionMode EmissionOffset EmissionSpread Enabled"
		.. " FlipbookBlendFrames FlipbookFramerate FlipbookLayout FlipbookMode FlipbookSizeX FlipbookSizeY FlipbookStartRandom"
		.. " Lifetime LightInfluence LockedToParent Rate RotSpeed Rotation Size Speed SpreadAngle Squash TextureContent TimeScale"
		.. " Transparency ZIndex",
	PointLight = "Range",
	PostEffect = "Enabled",
	Sky = "CelestialBodiesShown MoonAngularSize MoonTextureContent MoonTextureId SkyboxBackContent SkyboxBk SkyboxDn"
		.. " SkyboxDownContent SkyboxFrontContent SkyboxFt SkyboxLeftContent SkyboxLf SkyboxOrientation SkyboxRightContent"
		.. " SkyboxRt SkyboxUp SkyboxUpContent StarCount SunAngularSize SunTextureContent SunTextureId",
	Smoke = "Color Enabled Opacity RiseVelocity Size TimeScale",
	Sparkles = "Enabled SparkleColor TimeScale",
	SpotLight = "Angle Face Range",
	SunRaysEffect = "Intensity Spread",
	SurfaceAppearance = "AlphaMode Color ColorMapContent EmissiveMaskContent EmissiveStrength EmissiveTint MetalnessMapContent"
		.. " NormalMapContent ResampleMode RoughnessMapContent",
	SurfaceLight = "Angle Face Range",
	TerrainDetail = "EmissiveStrength EmissiveTint Face MaterialPattern StudsPerTile",
	TerrainRegion = "IsSmooth SizeInCells",
	Trail = "Attachment0 Attachment1 Brightness Color Enabled FaceCamera Lifetime LightEmission LightInfluence MaxLength"
		.. " MinLength Texture TextureContent TextureLength TextureMode Transparency WidthScale",
	WrapTextureTransfer = "ReferenceCageMeshContent UVMaxBound UVMinBound",
}
-- { class, the classes its properties are from }
local Classes = {
	{ "Atmosphere", "Atmosphere" },
	{ "Beam", "Beam" },
	{ "BloomEffect", "BloomEffect PostEffect" },
	{ "BlurEffect", "BlurEffect PostEffect" },
	{ "Clouds", "Clouds" },
	{ "ColorCorrectionEffect", "ColorCorrectionEffect PostEffect" },
	{ "ColorGradingEffect", "ColorGradingEffect PostEffect" },
	{ "Decal", "Decal FaceInstance" },
	{ "DepthOfFieldEffect", "DepthOfFieldEffect PostEffect" },
	{ "Explosion", "Explosion" },
	{ "Fire", "Fire" },
	{ "Highlight", "Highlight" },
	{ "MaterialVariant", "MaterialVariant" },
	{ "ParticleEmitter", "ParticleEmitter" },
	{ "ParticleEmitter2D", "ParticleEmitter2D" },
	{ "PointLight", "PointLight Light" },
	{ "Sky", "Sky" },
	{ "Smoke", "Smoke" },
	{ "Sparkles", "Sparkles" },
	{ "SpotLight", "SpotLight Light" },
	{ "SunRaysEffect", "SunRaysEffect PostEffect" },
	{ "SurfaceAppearance", "SurfaceAppearance" },
	{ "SurfaceLight", "SurfaceLight Light" },
	{ "TerrainDetail", "TerrainDetail" },
	{ "TerrainRegion", "TerrainRegion" },
	{ "Trail", "Trail" },
	{ "WrapTextureTransfer", "WrapTextureTransfer" },
}
local function Show(Value)
	local Type = typeof(Value)
	if Type == "number" then
		return string.format("%.6g", Value)
	elseif Type == "string" then
		return string.format("%q", Value)
	elseif Type == "Instance" then
		return Value.ClassName
	elseif Type == "Content" then
		return "Content " .. Value.SourceType.Name .. " " .. tostring(Value.Uri)
	elseif Type == "table" then
		return "table of " .. #Value
	end
	return Type .. " " .. tostring(Value)
end
for _, Class in Classes do
	local Made, Object = pcall(Instance.new, Class[1])
	if not Made then
		print(Class[1] .. " not creatable")
		continue
	end
	for Declaring in string.gmatch(Class[2], "%S+") do
		for Property in string.gmatch(Properties[Declaring], "%S+") do
			local Read, Value = pcall(function()
				return (Object :: any)[Property]
			end)
			print(Class[1] .. "." .. Property .. " " .. (if Read then Show(Value) else "not readable"))
		end
	end
	Object:Destroy()
end
