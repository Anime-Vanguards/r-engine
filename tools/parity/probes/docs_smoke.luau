-- Smoke as Roblox's reference states it (expected/docs_smoke.txt names the page): the type each property holds, values
-- at the ends of and inside the ranges each property states (Opacity [0, 1], RiseVelocity [-25, 25], Size [0.1, 100]),
-- TimeScale's named values, and Color and Enabled written and read back
-- not counted (only type, existence, no-error or a read-back): Smoke.Color, Smoke.Enabled, Smoke.Opacity, Smoke.RiseVelocity, Smoke.Size, Smoke.TimeScale
local E = Instance.new("Smoke") :: any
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
for _, Name in { "Color", "Enabled", "Opacity", "RiseVelocity", "Size", "TimeScale" } do
	Line("type-" .. Name, function()
		return typeof(E[Name])
	end)
end
Set("Color", nil, Color3.fromRGB(255, 255, 255), C)
Set("Enabled", "false", false, tostring)
Set("Enabled", "true", true, tostring)
-- "It must be in the range [0, 1]"
for _, Value in { 0, 0.5, 1 } do
	Set("Opacity", P.num(Value), Value, F)
end
-- "It must be in the range [-25, 25]"; "When using a Smoke effect to create fog, set this property to 0"
for _, Value in { -25, 0, 5, 25 } do
	Set("RiseVelocity", P.num(Value), Value, F)
end
-- "It must be in the range [0.1, 100]"
for _, Value in { 0.1, 5, 100 } do
	Set("Size", P.num(Value), Value, F)
end
-- "At 1 it runs at normal speed, at 0.5 it runs at half speed, and at 0 it freezes time"
for _, Value in { 0, 0.5, 1 } do
	Set("TimeScale", P.num(Value), Value, F)
end
