-- Sparkles as Roblox's reference states it (expected/docs_sparkles.txt names the page): the type each property holds,
-- SparkleColor and Enabled written and read back, and TimeScale's named values
-- not counted (only type, existence, no-error or a read-back): Sparkles.Enabled, Sparkles.SparkleColor, Sparkles.TimeScale
local E = Instance.new("Sparkles") :: any
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
for _, Name in { "Enabled", "SparkleColor", "TimeScale" } do
	Line("type-" .. Name, function()
		return typeof(E[Name])
	end)
end
Line("set-SparkleColor", function()
	E.SparkleColor = Color3.fromRGB(255, 255, 255)
	local Color = E.SparkleColor
	return string.format("%d %d %d", math.round(Color.R * 255), math.round(Color.G * 255), math.round(Color.B * 255))
end)
for _, Value in { false, true } do
	Line("set-Enabled " .. tostring(Value), function()
		E.Enabled = Value
		return tostring(E.Enabled)
	end)
end
-- "A value of 1 runs the effect at normal speed, 0.5 runs it at half speed, and 0 freezes the effect"
for _, Value in { 0, 0.5, 1 } do
	Line("set-TimeScale " .. P.num(Value), function()
		E.TimeScale = Value
		return string.format("%.5f", E.TimeScale)
	end)
end
