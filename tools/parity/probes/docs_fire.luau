-- Fire as Roblox's reference states it (expected/docs_fire.txt names the page): the type each property holds, Heat
-- "limited to the range of -25 to 25 inclusive" (its ends accepted, values past them held there), Size at the ends of its
-- range of 2 to 30, TimeScale's named values, and colors and Enabled written and read back
-- members: Fire.Heat
-- not counted (only type, existence, no-error or a read-back): Fire.Color, Fire.Enabled, Fire.SecondaryColor, Fire.Size, Fire.TimeScale
local E = Instance.new("Fire") :: any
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
		E[Name] = Value
		return Show(E[Name])
	end)
end
for _, Name in { "Color", "Enabled", "Heat", "SecondaryColor", "Size", "TimeScale" } do
	Line("type-" .. Name, function()
		return typeof(E[Name])
	end)
end
Set("Color", nil, Color3.fromRGB(255, 85, 0), C)
Set("SecondaryColor", nil, Color3.fromRGB(255, 255, 0), C)
Set("Enabled", "false", false, tostring)
Set("Enabled", "true", true, tostring)
for _, Value in { -25, 0, 10, 25, 40, -40 } do
	Set("Heat", P.num(Value), Value, F)
end
-- "It must be in the range of 2 to 30"
for _, Value in { 2, 5, 30 } do
	Set("Size", P.num(Value), Value, F)
end
-- "1 runs at normal speed, 0.5 runs at half speed, and 0 freezes time"
for _, Value in { 0, 0.5, 1 } do
	Set("TimeScale", P.num(Value), Value, F)
end
