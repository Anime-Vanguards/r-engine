-- Light as Roblox's reference states it (expected/docs_light.txt names the pages): on each light class the pages name
-- (PointLight, SpotLight, SurfaceLight inherit Light), Brightness defaults to 1, and each Light property holds its
-- documented type and a value written and read back
-- members: Light.Brightness
-- not counted (only type, existence, no-error or a read-back): Light.Color, Light.Enabled, Light.Shadows
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local function C(Color)
	return string.format("%d %d %d", math.round(Color.R * 255), math.round(Color.G * 255), math.round(Color.B * 255))
end
for _, ClassName in { "PointLight", "SpotLight", "SurfaceLight" } do
	local Light = Instance.new(ClassName) :: any
	print(ClassName .. "-isa-Light " .. tostring(Light:IsA("Light")))
	-- "Sets how bright the emitted light is, defaults to 1"
	Line(ClassName .. "-default-Brightness", function()
		return string.format("%.5f", Light.Brightness)
	end)
	for _, Name in { "Brightness", "Color", "Enabled", "Shadows" } do
		Line(ClassName .. "-type-" .. Name, function()
			return typeof(Light[Name])
		end)
	end
	Line(ClassName .. "-set-Brightness", function()
		Light.Brightness = 2.5
		return string.format("%.5f", Light.Brightness)
	end)
	Line(ClassName .. "-set-Color", function()
		Light.Color = Color3.fromRGB(255, 170, 0)
		return C(Light.Color)
	end)
	for _, Name in { "Enabled", "Shadows" } do
		for _, Value in { false, true } do
			Line(ClassName .. "-set-" .. Name .. " " .. tostring(Value), function()
				Light[Name] = Value
				return tostring(Light[Name])
			end)
		end
	end
end
