-- Lighting as Roblox's reference states it (expected/docs_lighting.txt names the page): the defaults its properties
-- state, the type each property holds, values written and read back (inside the ranges stated), TimeOfDay, ClockTime and
-- SetMinutesAfterMidnight setting each other, GetMinutesAfterMidnight's day wrap, the sun and moon directions'
-- type and their dependence on time and latitude, and which changes fire LightingChanged with which skyChanged flag
-- members: Lighting.Ambient, Lighting.AmbientOcclusionIntensity, Lighting.Brightness, Lighting.ClockTime
-- members: Lighting.EnvironmentDiffuseScale, Lighting.EnvironmentSpecularScale, Lighting.ExposureCompensation
-- members: Lighting.FogColor, Lighting.FogEnd, Lighting.FogStart, Lighting.GeographicLatitude, Lighting.GlobalShadows
-- members: Lighting.OutdoorAmbient, Lighting.ShadowSoftness, Lighting.TimeOfDay
-- members: Lighting:GetMinutesAfterMidnight, Lighting:GetSunDirection, Lighting:SetMinutesAfterMidnight
-- members: Lighting.LightingChanged
-- not counted (only type, existence, no-error or a read-back): Lighting.ColorShift_Bottom, Lighting.ColorShift_Top, Lighting.LightingStyle, Lighting.PrioritizeLightingQuality, Lighting:GetMoonDirection
local L = game:GetService("Lighting") :: any
local function F(X)
	return string.format("%.5f", X)
end
local function C(Color)
	return string.format("%d %d %d", math.round(Color.R * 255), math.round(Color.G * 255), math.round(Color.B * 255))
end
-- one line per check, so a member r-engine lacks costs only its own lines
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local function Set(Name, Label, Value, Show)
	Line("set-" .. Name .. (if Label then " " .. Label else ""), function()
		L[Name] = Value
		return Show(L[Name])
	end)
end
local function B(X)
	return tostring(X)
end
local function N(X)
	return X.Name
end

-- defaults the page states, read before anything is written
-- "Ambient defaults to [0, 0, 0] (black)"
Line("default-Ambient", function()
	return C(L.Ambient)
end)
-- "OutdoorAmbient defaults to [127, 127, 127]"
Line("default-OutdoorAmbient", function()
	return C(L.OutdoorAmbient)
end)
-- "The range is 0 to 1 with a default of 1"; "with a default of 0" (both environment scales); "Defaults to 0 (no
-- exposure compensation)"; "with a default of 0.2"
for _, Name in { "AmbientOcclusionIntensity", "EnvironmentDiffuseScale", "EnvironmentSpecularScale", "ExposureCompensation", "ShadowSoftness" } do
	Line("default-" .. Name, function()
		return F(L[Name])
	end)
end
-- ColorShift_Bottom: "when GlobalShadows is enabled (default)"
Line("default-GlobalShadows", function()
	return tostring(L.GlobalShadows)
end)

-- the type of each property
for _, Name in
	{
		"Ambient",
		"AmbientOcclusionIntensity",
		"Brightness",
		"ClockTime",
		"ColorShift_Bottom",
		"ColorShift_Top",
		"EnvironmentDiffuseScale",
		"EnvironmentSpecularScale",
		"ExposureCompensation",
		"FogColor",
		"FogEnd",
		"FogStart",
		"GeographicLatitude",
		"GlobalShadows",
		"LightingStyle",
		"OutdoorAmbient",
		"PrioritizeLightingQuality",
		"ShadowSoftness",
		"TimeOfDay",
	}
do
	Line("type-" .. Name, function()
		return typeof(L[Name])
	end)
end
Line("enum-LightingStyle", function()
	return tostring(L.LightingStyle.EnumType == Enum.LightingStyle)
end)

-- values written and read back
Set("Ambient", nil, Color3.fromRGB(10, 20, 30), C)
-- "setting OutdoorAmbient to [255, 255, 255] will make the place appear brighter"
Set("OutdoorAmbient", nil, Color3.fromRGB(255, 255, 255), C)
-- "The range is 0 to 1"
for _, Value in { 0, 0.5, 1 } do
	Set("AmbientOcclusionIntensity", P.num(Value), Value, F)
end
Set("Brightness", nil, 2, F)
Set("ColorShift_Bottom", nil, Color3.fromRGB(0, 0, 255), C)
Set("ColorShift_Top", nil, Color3.fromRGB(255, 128, 0), C)
Set("EnvironmentDiffuseScale", nil, 0.5, F)
Set("EnvironmentSpecularScale", nil, 0.25, F)
-- "has a range from -5 to 5"
for _, Value in { -5, -1, 1, 5 } do
	Set("ExposureCompensation", P.num(Value), Value, F)
end
Set("FogColor", nil, Color3.fromRGB(200, 100, 50), C)
Set("FogStart", nil, 10, F)
Set("FogEnd", nil, 500, F)
Set("GeographicLatitude", nil, 45, F)
Set("GlobalShadows", "false", false, B)
Set("GlobalShadows", "true", true, B)
Set("LightingStyle", "Soft", Enum.LightingStyle.Soft, N)
Set("LightingStyle", "Realistic", Enum.LightingStyle.Realistic, N)
Set("PrioritizeLightingQuality", "true", true, B)
Set("PrioritizeLightingQuality", "false", false, B)
Set("ShadowSoftness", nil, 0.5, F)

-- time of day: 'Lighting.TimeOfDay = "11:00" -- Set time of day to 11:00 AM', '"21:30" -- ... 9:30 PM'; ClockTime is
-- that time in hours
Line("timeofday-11:00 clocktime", function()
	L.TimeOfDay = "11:00"
	return F(L.ClockTime)
end)
Line("timeofday-21:30 clocktime", function()
	L.TimeOfDay = "21:30"
	return F(L.ClockTime)
end)
-- "Changing ClockTime ... will also change this property" (TimeOfDay)
Line("clocktime-changes-timeofday", function()
	local Before = L.TimeOfDay
	L.ClockTime = 14.5
	return tostring(L.TimeOfDay ~= Before)
end)
Line("clocktime", function()
	return F(L.ClockTime)
end)
-- GetMinutesAfterMidnight: "nearly identical to ClockTime multiplied by 60"
Line("get-minutes-type", function()
	return typeof(L:GetMinutesAfterMidnight())
end)
Line("get-minutes 14.5h", function()
	return string.format("%.3f", L:GetMinutesAfterMidnight())
end)
-- SetMinutesAfterMidnight "Sets TimeOfDay and ClockTime to the given number of minutes after midnight"
Line("set-minutes-results", function()
	L.ClockTime = 3
	return select("#", L:SetMinutesAfterMidnight(600))
end)
Line("set-minutes 600 clocktime", function()
	return F(L.ClockTime)
end)
Line("set-minutes-changes-timeofday", function()
	local Before = L.TimeOfDay
	L:SetMinutesAfterMidnight(700)
	return tostring(L.TimeOfDay ~= Before)
end)
Line("get-minutes 700", function()
	return string.format("%.3f", L:GetMinutesAfterMidnight())
end)
Line("set-minutes 90 clocktime", function()
	L:SetMinutesAfterMidnight(90)
	return F(L.ClockTime)
end)
-- "values greater than 24 hours ... correspond to times in the next day"; GetMinutesAfterMidnight "returns minutes after
-- midnight in the current day"
Line("set-minutes 1500 clocktime", function()
	L:SetMinutesAfterMidnight(1500)
	return F(L.ClockTime)
end)
Line("get-minutes 1500", function()
	return string.format("%.3f", L:GetMinutesAfterMidnight())
end)

-- sun and moon: each returns a Vector3; "Changing GeographicLatitude will alter the position of the sun at every
-- TimeOfDay", and the latitude influences "the result of Lighting time on the position of the sun and moon"
Line("sun-type", function()
	return typeof(L:GetSunDirection())
end)
Line("moon-type", function()
	return typeof(L:GetMoonDirection())
end)
Line("sun-latitude-changes", function()
	L.ClockTime = 12
	L.GeographicLatitude = 0
	local SunAt0 = L:GetSunDirection()
	L.GeographicLatitude = 60
	return tostring(L:GetSunDirection() ~= SunAt0)
end)
Line("sun-time-changes", function()
	L.ClockTime = 6
	local SunAt6 = L:GetSunDirection()
	L.ClockTime = 18
	return tostring(L:GetSunDirection() ~= SunAt6)
end)

-- LightingChanged: "fires when a Lighting property is changed or a Sky is added or removed"; skyChanged is true when a
-- Sky is added or removed or a Sky property other than SkyboxOrientation changes, false for Lighting property changes,
-- Atmosphere property changes and SkyboxOrientation changes; GlobalShadows and the fog properties never fire it
local Atmosphere = Instance.new("Atmosphere") :: any
Atmosphere.Parent = L
local Sky = Instance.new("Sky") :: any
P.sync()
local Flags = {}
local Connected = pcall(function()
	L.LightingChanged:Connect(function(SkyChanged)
		table.insert(Flags, tostring(SkyChanged))
	end)
end)
local function Case(Label, Action)
	table.clear(Flags)
	local Ok, Message = pcall(Action)
	P.sync()
	if not Connected then
		print("changed-" .. Label .. " error no LightingChanged")
		return
	elseif not Ok then
		print("changed-" .. Label .. " error " .. P.err(Message))
		return
	end
	local Seen = {}
	local Unique = {}
	for _, Flag in Flags do
		if not Seen[Flag] then
			Seen[Flag] = true
			table.insert(Unique, Flag)
		end
	end
	table.sort(Unique)
	print("changed-" .. Label .. " " .. (if #Unique == 0 then "none" else table.concat(Unique, ",")))
end
Case("Brightness", function()
	L.Brightness = 3
end)
Case("ClockTime", function()
	L.ClockTime = 8
end)
Case("Ambient", function()
	L.Ambient = Color3.fromRGB(1, 2, 3)
end)
Case("GlobalShadows", function()
	L.GlobalShadows = false
end)
Case("FogColor", function()
	L.FogColor = Color3.fromRGB(9, 9, 9)
end)
Case("FogStart", function()
	L.FogStart = 20
end)
Case("FogEnd", function()
	L.FogEnd = 900
end)
Case("Atmosphere.Density", function()
	Atmosphere.Density = 0.5
end)
Case("sky-added", function()
	Sky.Parent = L
end)
Case("Sky.StarCount", function()
	Sky.StarCount = 1234
end)
Case("Sky.SkyboxOrientation", function()
	Sky.SkyboxOrientation = Vector3.new(0, 45, 0)
end)
Case("sky-removed", function()
	Sky.Parent = nil
end)
Atmosphere:Destroy()
