-- Clouds as Roblox's reference states it (expected/docs_clouds.txt names the page): the type each property holds,
-- Cover inside its valid range of 0 to 1, and values written and read back
-- not counted (only type, existence, no-error or a read-back): Clouds.Color, Clouds.Cover, Clouds.Density, Clouds.Enabled
local Clouds = Instance.new("Clouds") :: any
local function F(X)
	return string.format("%.5f", X)
end
local function C(Color)
	return string.format("%d %d %d", math.round(Color.R * 255), math.round(Color.G * 255), math.round(Color.B * 255))
end
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local function Set(Name, Label, Value, Show)
	Line("set-" .. Name .. (if Label then " " .. Label else ""), function()
		Clouds[Name] = Value
		return Show(Clouds[Name])
	end)
end

for _, Name in { "Color", "Cover", "Density", "Enabled" } do
	Line("type-" .. Name, function()
		return typeof(Clouds[Name])
	end)
end
Set("Color", nil, Color3.fromRGB(40, 50, 60), C)
-- "Valid range is from 0 to 1 (sparse cloud cover to full cloud cover)"
for _, Value in { 0, 0.5, 1 } do
	Set("Cover", P.num(Value), Value, F)
end
Set("Density", nil, 0.25, F)
Set("Enabled", "false", false, tostring)
Set("Enabled", "true", true, tostring)
