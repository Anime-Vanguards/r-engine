-- What lighting and effect properties do with values outside the ranges their reference pages give, where the pages
-- name a range but not what happens past it (clamped, kept, or refused): each write's outcome and the value read back
-- members: Lighting.ExposureCompensation, Lighting.AmbientOcclusionIntensity, Atmosphere.StartDistance, Clouds.Cover
-- members: SunRaysEffect.Spread, SunRaysEffect.Intensity, BloomEffect.Threshold, ColorCorrectionEffect.Saturation, Sky.StarCount
-- members: Smoke.Opacity, Smoke.RiseVelocity, Smoke.Size, Smoke.TimeScale, Fire.Size, Fire.TimeScale, Sparkles.TimeScale
-- members: Explosion.BlastRadius, Explosion.DestroyJointRadiusPercent, Explosion.TimeScale, Trail.Lifetime, Trail.Brightness
-- members: Trail.WidthScale, Beam.Brightness, Beam.Segments, Beam.LightEmission, Trail.LightEmission, Highlight.FillTransparency
-- members: Highlight.OutlineTransparency, ParticleEmitter.FlipbookFramerate, ParticleEmitter.LightInfluence
-- members: ParticleEmitter.TimeScale, ParticleEmitter.LightEmission, ParticleEmitter.FlipbookSizeX, Light.Brightness
-- members: SpotLight.Angle, SurfaceLight.Angle
local function Show(Value)
	local Kind = typeof(Value)
	if Kind == "number" then
		return P.f32(Value)
	elseif Kind == "NumberRange" then
		return P.f32(Value.Min) .. " " .. P.f32(Value.Max)
	elseif Kind == "NumberSequence" then
		local Parts = {}
		for _, Key in Value.Keypoints do
			table.insert(Parts, P.f32(Key.Time) .. ":" .. P.f32(Key.Value))
		end
		return table.concat(Parts, " ")
	end
	return tostring(Value)
end
local function Try(Object, Name, Value, Label)
	local Ok, Message = pcall(function()
		(Object :: any)[Name] = Value
	end)
	local Read, Current = pcall(function()
		return (Object :: any)[Name]
	end)
	print(
		Object.ClassName .. "." .. Name .. " " .. Label .. " " .. (if Ok then "ok" else "error " .. P.err(Message)) .. " -> " .. (if Read
			then Show(Current)
			else "unreadable")
	)
end
local Lighting = game:GetService("Lighting")
Try(Lighting, "ExposureCompensation", 10, "10")
Try(Lighting, "ExposureCompensation", -10, "-10")
Try(Lighting, "AmbientOcclusionIntensity", 2, "2")
Try(Lighting, "AmbientOcclusionIntensity", -1, "-1")
Lighting.ExposureCompensation = 0
local Atmosphere = Instance.new("Atmosphere")
Try(Atmosphere, "StartDistance", 200000, "200000")
local Clouds = Instance.new("Clouds")
Try(Clouds, "Cover", 2, "2")
Try(Clouds, "Cover", -1, "-1")
local SunRays = Instance.new("SunRaysEffect")
Try(SunRays, "Spread", 2, "2")
Try(SunRays, "Intensity", 2, "2")
local Bloom = Instance.new("BloomEffect")
Try(Bloom, "Threshold", 2, "2")
local Correction = Instance.new("ColorCorrectionEffect")
Try(Correction, "Saturation", -2, "-2")
local Sky = Instance.new("Sky")
Try(Sky, "StarCount", 100000, "100000")
Try(Sky, "StarCount", -5, "-5")
Try(Sky, "StarCount", 2.7, "2.7")
local Smoke = Instance.new("Smoke")
Try(Smoke, "Opacity", 2, "2")
Try(Smoke, "Opacity", -1, "-1")
Try(Smoke, "RiseVelocity", 30, "30")
Try(Smoke, "RiseVelocity", -30, "-30")
Try(Smoke, "Size", 0, "0")
Try(Smoke, "Size", 200, "200")
Try(Smoke, "TimeScale", 2, "2")
Try(Smoke, "TimeScale", -1, "-1")
local Fire = Instance.new("Fire")
Try(Fire, "Size", 1, "1")
Try(Fire, "Size", 50, "50")
Try(Fire, "TimeScale", 2, "2")
local Sparkles = Instance.new("Sparkles")
Try(Sparkles, "TimeScale", 2, "2")
Try(Sparkles, "TimeScale", -1, "-1")
local Explosion = Instance.new("Explosion")
Try(Explosion, "BlastRadius", 200, "200")
Try(Explosion, "BlastRadius", -1, "-1")
Try(Explosion, "DestroyJointRadiusPercent", 2, "2")
Try(Explosion, "DestroyJointRadiusPercent", -1, "-1")
Try(Explosion, "TimeScale", 2, "2")
local Trail = Instance.new("Trail")
Try(Trail, "Lifetime", 0, "0")
Try(Trail, "Lifetime", 30, "30")
Try(Trail, "Brightness", 20000, "20000")
Try(Trail, "Brightness", -1, "-1")
Try(Trail, "LightEmission", 2, "2")
Try(Trail, "WidthScale", NumberSequence.new(2), "2")
local Beam = Instance.new("Beam")
Try(Beam, "Brightness", 20000, "20000")
Try(Beam, "Brightness", -1, "-1")
Try(Beam, "Segments", 0, "0")
Try(Beam, "Segments", 1000, "1000")
Try(Beam, "Segments", 2.5, "2.5")
Try(Beam, "LightEmission", 2, "2")
local Highlight = Instance.new("Highlight")
Try(Highlight, "FillTransparency", 2, "2")
Try(Highlight, "FillTransparency", -1, "-1")
Try(Highlight, "OutlineTransparency", 2, "2")
local Emitter = Instance.new("ParticleEmitter")
Try(Emitter, "FlipbookFramerate", NumberRange.new(60), "60")
Try(Emitter, "LightInfluence", 2, "2")
Try(Emitter, "LightEmission", 2, "2")
Try(Emitter, "TimeScale", 2, "2")
Try(Emitter, "TimeScale", -1, "-1")
Try(Emitter, "FlipbookSizeX", 2.5, "2.5")
Try(Emitter, "FlipbookSizeX", 0, "0")
local Point = Instance.new("PointLight")
Try(Point, "Brightness", -1, "-1")
Try(Point, "Brightness", 1000, "1000")
local Spot = Instance.new("SpotLight")
Try(Spot, "Angle", 270, "270")
Try(Spot, "Angle", -10, "-10")
local Surface = Instance.new("SurfaceLight")
Try(Surface, "Angle", 270, "270")
