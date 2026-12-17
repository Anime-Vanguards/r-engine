-- What Roblox's reference states of the defaults of Ambient, OutdoorAmbient, ShadowSoftness and GlobalShadows, and
-- LightingStyle and PrioritizeLightingQuality written (expected/docs_lighting_conflict.txt names the page), kept apart
-- from docs_lighting.luau: rbx-dom's open-source class defaults (MIT), which r-engine reads, or an older measurement of
-- the write's capability disagrees, so r-engine stays as it is until Studio is recorded.
-- members: Lighting.Ambient, Lighting.OutdoorAmbient, Lighting.ShadowSoftness, Lighting.GlobalShadows
-- members: Lighting.LightingStyle, Lighting.PrioritizeLightingQuality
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

-- "Ambient defaults to [0, 0, 0] (black)"
Line("default-Ambient", function()
	return C(L.Ambient)
end)
-- "OutdoorAmbient defaults to [127, 127, 127]"
Line("default-OutdoorAmbient", function()
	return C(L.OutdoorAmbient)
end)
-- "with a default of 0.2"
Line("default-ShadowSoftness", function()
	return F(L.ShadowSoftness)
end)
-- ColorShift_Bottom: "when GlobalShadows is enabled (default)"
Line("default-GlobalShadows", function()
	return tostring(L.GlobalShadows)
end)

Set("LightingStyle", "Soft", Enum.LightingStyle.Soft, N)
Set("LightingStyle", "Realistic", Enum.LightingStyle.Realistic, N)
Set("PrioritizeLightingQuality", "true", true, B)
Set("PrioritizeLightingQuality", "false", false, B)
