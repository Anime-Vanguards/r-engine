-- Atmosphere as Roblox's reference states it (expected/docs_atmosphere.txt names the page): the type each property
-- holds, StartDistance's default of 0, its example value and negative values clamped to 0, and values written and read back
-- members: Atmosphere.StartDistance
-- not counted (only type, existence, no-error or a read-back): Atmosphere.Color, Atmosphere.Decay, Atmosphere.Density, Atmosphere.Glare, Atmosphere.Haze, Atmosphere.Offset
local A = Instance.new("Atmosphere") :: any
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
		A[Name] = Value
		return Show(A[Name])
	end)
end

-- "The default of 0 starts the fog at the camera"
Line("default-StartDistance", function()
	return F(A.StartDistance)
end)
for _, Name in { "Color", "Decay", "Density", "Glare", "Haze", "Offset", "StartDistance" } do
	Line("type-" .. Name, function()
		return typeof(A[Name])
	end)
end
Set("Color", nil, Color3.fromRGB(199, 170, 107), C)
Set("Decay", nil, Color3.fromRGB(92, 60, 13), C)
Set("Density", nil, 0.5, F)
Set("Glare", nil, 0.25, F)
Set("Haze", nil, 2, F)
Set("Offset", nil, 0.25, F)
-- the page's example: atmosphere.StartDistance = 250
Set("StartDistance", "250", 250, F)
Set("StartDistance", "0", 0, F)
-- "Negative values are clamped to 0"
Set("StartDistance", "-10", -10, F)
