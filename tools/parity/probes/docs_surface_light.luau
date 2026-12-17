-- SurfaceLight as Roblox's reference states it (expected/docs_surface_light.txt names the pages): the type each
-- property holds, Face taking each Enum.NormalId, Angle written and read back, and Range held at 120 above it (Lighting's
-- page: "The maximum Range of PointLight, SpotLight, and SurfaceLight objects is always 120 studs")
-- members: SurfaceLight.Range
-- not counted (only type, existence, no-error or a read-back): SurfaceLight.Angle, SurfaceLight.Face
local Light = Instance.new("SurfaceLight") :: any
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
for _, Name in { "Angle", "Face", "Range" } do
	Line("type-" .. Name, function()
		return typeof(Light[Name])
	end)
end
Line("enum-Face", function()
	return tostring(Light.Face.EnumType == Enum.NormalId)
end)
for _, Name in { "Top", "Bottom", "Left", "Right", "Back", "Front" } do
	Line("set-Face " .. Name, function()
		Light.Face = (Enum.NormalId :: any)[Name]
		return Light.Face.Name
	end)
end
for _, Value in { 0, 45, 90 } do
	Line("set-Angle " .. P.num(Value), function()
		Light.Angle = Value
		return string.format("%.5f", Light.Angle)
	end)
end
for _, Value in { 0, 16, 120, 500 } do
	Line("set-Range " .. P.num(Value), function()
		Light.Range = Value
		return string.format("%.5f", Light.Range)
	end)
end
