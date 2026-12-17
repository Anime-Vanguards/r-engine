-- What Instance.new gives for the lighting and effect properties whose reference pages state no default: every such
-- property of a new Atmosphere, Clouds, Sky, post effect, light, ParticleEmitter, Beam, Trail, Fire, Smoke, Sparkles,
-- Explosion and Highlight, one line each
-- members: Atmosphere.Color, Atmosphere.Decay, Atmosphere.Density, Atmosphere.Glare, Atmosphere.Haze, Atmosphere.Offset
-- members: Clouds.Color, Clouds.Cover, Clouds.Density, Clouds.Enabled, Sky.MoonAngularSize, Sky.StarCount, Sky.SkyboxOrientation
-- members: PostEffect.Enabled, BloomEffect.Intensity, BloomEffect.Size, BloomEffect.Threshold, BlurEffect.Size
-- members: ColorCorrectionEffect.Brightness, ColorCorrectionEffect.Contrast, ColorCorrectionEffect.Saturation
-- members: ColorCorrectionEffect.TintColor, ColorGradingEffect.TonemapperPreset, SunRaysEffect.Intensity, SunRaysEffect.Spread
-- members: DepthOfFieldEffect.FarIntensity, DepthOfFieldEffect.FocusDistance, DepthOfFieldEffect.InFocusRadius
-- members: DepthOfFieldEffect.NearIntensity, Light.Color, Light.Enabled, Light.Shadows, PointLight.Range, SpotLight.Angle
-- members: SpotLight.Face, SpotLight.Range, SurfaceLight.Angle, SurfaceLight.Face, SurfaceLight.Range
-- members: ParticleEmitter.Acceleration, ParticleEmitter.Brightness, ParticleEmitter.Color, ParticleEmitter.Drag
-- members: ParticleEmitter.EmissionDirection, ParticleEmitter.Enabled, ParticleEmitter.FlipbookBlendFrames
-- members: ParticleEmitter.FlipbookFramerate, ParticleEmitter.FlipbookIncompatible, ParticleEmitter.FlipbookLayout
-- members: ParticleEmitter.FlipbookMode, ParticleEmitter.FlipbookSizeX, ParticleEmitter.FlipbookSizeY
-- members: ParticleEmitter.FlipbookStartRandom, ParticleEmitter.Lifetime, ParticleEmitter.LightEmission
-- members: ParticleEmitter.LockedToPart, ParticleEmitter.Rate, ParticleEmitter.Rotation, ParticleEmitter.RotSpeed
-- members: ParticleEmitter.Shape, ParticleEmitter.ShapeInOut, ParticleEmitter.ShapePartial, ParticleEmitter.ShapeStyle
-- members: ParticleEmitter.Size, ParticleEmitter.Speed, ParticleEmitter.SpreadAngle, ParticleEmitter.Squash
-- members: ParticleEmitter.Texture, ParticleEmitter.TextureContent, ParticleEmitter.TimeScale, ParticleEmitter.Transparency
-- members: ParticleEmitter.VelocityInheritance, ParticleEmitter.WindAffectsDrag, ParticleEmitter.ZOffset
-- members: Beam.Attachment0, Beam.Attachment1, Beam.Color, Beam.CurveSize0, Beam.CurveSize1, Beam.Enabled, Beam.FaceCamera
-- members: Beam.LightEmission, Beam.LightInfluence, Beam.Texture, Beam.TextureContent, Beam.TextureLength, Beam.TextureMode
-- members: Beam.Transparency, Beam.Width0, Beam.Width1, Beam.ZOffset
-- members: Trail.Attachment0, Trail.Attachment1, Trail.Color, Trail.Enabled, Trail.FaceCamera, Trail.LightEmission
-- members: Trail.LightInfluence, Trail.MinLength, Trail.Texture, Trail.TextureContent, Trail.TextureLength, Trail.TextureMode
-- members: Trail.Transparency, Trail.WidthScale
-- members: Fire.Color, Fire.Enabled, Fire.Heat, Fire.SecondaryColor, Fire.Size, Fire.TimeScale
-- members: Smoke.Color, Smoke.Enabled, Smoke.Opacity, Smoke.RiseVelocity, Smoke.Size, Smoke.TimeScale
-- members: Sparkles.Enabled, Sparkles.SparkleColor, Sparkles.TimeScale
-- members: Explosion.BlastPressure, Explosion.BlastRadius, Explosion.DestroyJointRadiusPercent, Explosion.ExplosionType
-- members: Explosion.Position, Explosion.TimeScale, Explosion.Visible
-- members: Highlight.Adornee, Highlight.DepthMode, Highlight.Enabled, Highlight.FillColor, Highlight.OutlineColor
-- members: Highlight.OutlineTransparency
local function Show(Value)
	local Kind = typeof(Value)
	if Kind == "number" then
		return P.f32(Value)
	elseif Kind == "Color3" then
		return P.f32s(Value.R, Value.G, Value.B)
	elseif Kind == "Vector3" then
		return P.f32s(Value.X, Value.Y, Value.Z)
	elseif Kind == "Vector2" then
		return P.f32s(Value.X, Value.Y)
	elseif Kind == "NumberRange" then
		return P.f32s(Value.Min, Value.Max)
	elseif Kind == "EnumItem" then
		return Value.Name
	elseif Kind == "NumberSequence" then
		local Parts = {}
		for _, Key in Value.Keypoints do
			table.insert(Parts, P.f32(Key.Time) .. ":" .. P.f32(Key.Value) .. ":" .. P.f32(Key.Envelope))
		end
		return table.concat(Parts, " ")
	elseif Kind == "ColorSequence" then
		local Parts = {}
		for _, Key in Value.Keypoints do
			table.insert(Parts, P.f32(Key.Time) .. ":" .. P.f32s(Key.Value.R, Key.Value.G, Key.Value.B))
		end
		return table.concat(Parts, " ")
	elseif Kind == "Content" then
		return Value.SourceType.Name .. " " .. tostring(Value.Uri)
	elseif Kind == "string" then
		return string.format("%q", Value)
	elseif Kind == "boolean" or Kind == "nil" then
		return tostring(Value)
	end
	return Kind .. " " .. tostring(Value)
end
local Classes = {
	{ "Atmosphere", { "Color", "Decay", "Density", "Glare", "Haze", "Offset" } },
	{ "Clouds", { "Color", "Cover", "Density", "Enabled" } },
	{ "Sky", { "MoonAngularSize", "StarCount", "SkyboxOrientation" } },
	{ "BloomEffect", { "Enabled", "Intensity", "Size", "Threshold" } },
	{ "BlurEffect", { "Enabled", "Size" } },
	{ "ColorCorrectionEffect", { "Enabled", "Brightness", "Contrast", "Saturation", "TintColor" } },
	{ "ColorGradingEffect", { "Enabled", "TonemapperPreset" } },
	{ "SunRaysEffect", { "Enabled", "Intensity", "Spread" } },
	{ "DepthOfFieldEffect", { "Enabled", "FarIntensity", "FocusDistance", "InFocusRadius", "NearIntensity" } },
	{ "PointLight", { "Color", "Enabled", "Shadows", "Range" } },
	{ "SpotLight", { "Color", "Enabled", "Shadows", "Angle", "Face", "Range" } },
	{ "SurfaceLight", { "Color", "Enabled", "Shadows", "Angle", "Face", "Range" } },
	{
		"ParticleEmitter",
		{
			"Acceleration",
			"Brightness",
			"Color",
			"Drag",
			"EmissionDirection",
			"Enabled",
			"FlipbookBlendFrames",
			"FlipbookFramerate",
			"FlipbookIncompatible",
			"FlipbookLayout",
			"FlipbookMode",
			"FlipbookSizeX",
			"FlipbookSizeY",
			"FlipbookStartRandom",
			"Lifetime",
			"LightEmission",
			"LockedToPart",
			"Rate",
			"Rotation",
			"RotSpeed",
			"Shape",
			"ShapeInOut",
			"ShapePartial",
			"ShapeStyle",
			"Size",
			"Speed",
			"SpreadAngle",
			"Squash",
			"Texture",
			"TextureContent",
			"TimeScale",
			"Transparency",
			"VelocityInheritance",
			"WindAffectsDrag",
			"ZOffset",
		},
	},
	{
		"Beam",
		{
			"Attachment0",
			"Attachment1",
			"Color",
			"CurveSize0",
			"CurveSize1",
			"Enabled",
			"FaceCamera",
			"LightEmission",
			"LightInfluence",
			"Texture",
			"TextureContent",
			"TextureLength",
			"TextureMode",
			"Transparency",
			"Width0",
			"Width1",
			"ZOffset",
		},
	},
	{
		"Trail",
		{
			"Attachment0",
			"Attachment1",
			"Color",
			"Enabled",
			"FaceCamera",
			"LightEmission",
			"LightInfluence",
			"MinLength",
			"Texture",
			"TextureContent",
			"TextureLength",
			"TextureMode",
			"Transparency",
			"WidthScale",
		},
	},
	{ "Fire", { "Color", "Enabled", "Heat", "SecondaryColor", "Size", "TimeScale" } },
	{ "Smoke", { "Color", "Enabled", "Opacity", "RiseVelocity", "Size", "TimeScale" } },
	{ "Sparkles", { "Enabled", "SparkleColor", "TimeScale" } },
	{
		"Explosion",
		{ "BlastPressure", "BlastRadius", "DestroyJointRadiusPercent", "ExplosionType", "Position", "TimeScale", "Visible" },
	},
	{ "Highlight", { "Adornee", "DepthMode", "Enabled", "FillColor", "OutlineColor", "OutlineTransparency" } },
}
for _, Case in Classes do
	local Ok, Object = pcall(Instance.new, Case[1])
	if not Ok then
		print(Case[1] .. " error " .. P.err(Object))
		continue
	end
	for _, Name in Case[2] do
		local Read, Value = pcall(function()
			return (Object :: any)[Name]
		end)
		print(Case[1] .. "." .. Name .. " " .. (if Read then Show(Value) else "error " .. P.err(Value)))
	end
end
