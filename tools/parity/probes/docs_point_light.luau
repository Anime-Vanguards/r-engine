-- PointLight as Roblox's reference states it (expected/docs_point_light.txt names the pages): Range holds a number, a
-- value up to 120 is read back, and above that it is held at 120 (Lighting's page: "The maximum Range of PointLight,
-- SpotLight, and SurfaceLight objects is always 120 studs")
-- members: PointLight.Range
local Light = Instance.new("PointLight") :: any
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
Line("type-Range", function()
	return typeof(Light.Range)
end)
for _, Value in { 0, 8, 120, 500 } do
	Line("set-Range " .. P.num(Value), function()
		Light.Range = Value
		return string.format("%.5f", Light.Range)
	end)
end
