-- Sky as Roblox's reference states it (expected/docs_sky.txt names the page): the defaults each property states (the
-- celestial bodies shown, the six skybox textures, the sun and moon textures as ContentIds and as Content URIs, the sun's
-- angular size of 21), SunAngularSize clamped to [0, 60], the type each property holds, and values written and read back
-- members: Sky.CelestialBodiesShown, Sky.MoonTextureContent, Sky.MoonTextureId, Sky.SkyboxBackContent
-- members: Sky.SkyboxBk, Sky.SkyboxDn, Sky.SkyboxDownContent, Sky.SkyboxFrontContent, Sky.SkyboxFt, Sky.SkyboxLeftContent
-- members: Sky.SkyboxLf, Sky.SkyboxRightContent, Sky.SkyboxRt, Sky.SkyboxUp, Sky.SkyboxUpContent
-- members: Sky.SunAngularSize, Sky.SunTextureContent, Sky.SunTextureId
-- not counted (only type, existence, no-error or a read-back): Sky.MoonAngularSize, Sky.SkyboxOrientation, Sky.StarCount
local S = Instance.new("Sky") :: any
local function F(X)
	return string.format("%.5f", X)
end
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local function Set(Name, Label, Value, Show)
	Line("set-" .. Name .. (if Label then " " .. Label else ""), function()
		S[Name] = Value
		return Show(S[Name])
	end)
end
local function V(Vector)
	return F(Vector.X) .. " " .. F(Vector.Y) .. " " .. F(Vector.Z)
end

-- "Defaults to true"
Line("default-CelestialBodiesShown", function()
	return tostring(S.CelestialBodiesShown)
end)
-- "Defaults to 21"
Line("default-SunAngularSize", function()
	return F(S.SunAngularSize)
end)
-- "Defaults to rbxasset://..." on each texture property
for _, Name in { "MoonTextureId", "SunTextureId", "SkyboxBk", "SkyboxDn", "SkyboxFt", "SkyboxLf", "SkyboxRt", "SkyboxUp" } do
	Line("default-" .. Name, function()
		return S[Name]
	end)
end
for _, Name in
	{
		"MoonTextureContent",
		"SunTextureContent",
		"SkyboxBackContent",
		"SkyboxDownContent",
		"SkyboxFrontContent",
		"SkyboxLeftContent",
		"SkyboxRightContent",
		"SkyboxUpContent",
	}
do
	Line("default-" .. Name .. " uri", function()
		return tostring(S[Name].Uri)
	end)
end

for _, Name in
	{
		"CelestialBodiesShown",
		"MoonAngularSize",
		"MoonTextureContent",
		"MoonTextureId",
		"SkyboxBackContent",
		"SkyboxBk",
		"SkyboxDn",
		"SkyboxDownContent",
		"SkyboxFrontContent",
		"SkyboxFt",
		"SkyboxLeftContent",
		"SkyboxLf",
		"SkyboxOrientation",
		"SkyboxRightContent",
		"SkyboxRt",
		"SkyboxUp",
		"SkyboxUpContent",
		"StarCount",
		"SunAngularSize",
		"SunTextureContent",
		"SunTextureId",
	}
do
	Line("type-" .. Name, function()
		return typeof(S[Name])
	end)
end

-- "clamped to the range [0, 60]"
for _, Value in { 0, 30, 60, 100, -5 } do
	Set("SunAngularSize", P.num(Value), Value, F)
end
Set("CelestialBodiesShown", "false", false, tostring)
Set("MoonAngularSize", nil, 11, F)
Set("StarCount", nil, 3000, P.num)
Set("SkyboxOrientation", nil, Vector3.new(30, 90, 0), V)
for _, Name in { "MoonTextureId", "SunTextureId", "SkyboxBk", "SkyboxDn", "SkyboxFt", "SkyboxLf", "SkyboxRt", "SkyboxUp" } do
	Set(Name, nil, "rbxassetid://1818", tostring)
end
for _, Name in
	{
		"MoonTextureContent",
		"SunTextureContent",
		"SkyboxBackContent",
		"SkyboxDownContent",
		"SkyboxFrontContent",
		"SkyboxLeftContent",
		"SkyboxRightContent",
		"SkyboxUpContent",
	}
do
	Set(Name, "uri", Content.fromUri("rbxassetid://1919"), function(Value)
		return tostring(Value.Uri)
	end)
end
