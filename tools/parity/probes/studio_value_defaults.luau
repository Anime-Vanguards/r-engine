-- Defaults and limits of Instance and the value classes that the reference does not state: a new instance's Name and
-- Archivable, each value class's default Value, IntValue beyond 2^63 and with NaN or infinities, NumberValue with NaN and
-- infinities, and whether a value class's Changed fires when Value is set to its current value (no expected file: Studio
-- records it)
-- members: Instance.Name, Instance.Archivable, BoolValue.Value, IntValue.Value, NumberValue.Value, StringValue.Value
-- members: ObjectValue.Value, Vector3Value.Value, Color3Value.Value, CFrameValue.Value, BrickColorValue.Value, RayValue.Value
-- members: IntValue.Changed, StringValue.Changed
local Folder = Instance.new("Folder")
print("name-default " .. Folder.Name)
print("archivable-default " .. tostring(Folder.Archivable))
print("bool-default " .. tostring(Instance.new("BoolValue").Value))
print("int-default " .. P.num(Instance.new("IntValue").Value))
print("number-default " .. P.num(Instance.new("NumberValue").Value))
print("string-default " .. #Instance.new("StringValue").Value)
print("object-default " .. tostring(Instance.new("ObjectValue").Value))
local V3 = Instance.new("Vector3Value").Value
print("vector3-default " .. P.nums(V3.X, V3.Y, V3.Z))
local C3 = Instance.new("Color3Value").Value
print("color3-default " .. P.nums(C3.R, C3.G, C3.B))
print("cframe-default " .. P.nums(Instance.new("CFrameValue").Value:GetComponents()))
print("brickcolor-default " .. Instance.new("BrickColorValue").Value.Name)
local RayDefault = Instance.new("RayValue").Value
print("ray-default " .. P.nums(RayDefault.Origin.X, RayDefault.Origin.Y, RayDefault.Origin.Z, RayDefault.Direction.X, RayDefault.Direction.Y, RayDefault.Direction.Z))

local Int = Instance.new("IntValue")
for _, Case in { 2 ^ 63, -2 ^ 63, 2 ^ 64, 0 / 0, math.huge, -math.huge, 1.5, -1.5 } do
	print("int " .. P.num(Case) .. " " .. P.try(function()
		Int.Value = Case
		return Int.Value
	end))
end
local Number = Instance.new("NumberValue")
for _, Case in { 0 / 0, math.huge, -math.huge, -0 } do
	print("number " .. P.num(Case) .. " " .. P.try(function()
		Number.Value = Case
		return Number.Value
	end))
end

P.sync()
local Fires = 0
Int.Value = 3
local Text = Instance.new("StringValue")
Text.Value = "same"
P.sync()
Int.Changed:Connect(function()
	Fires += 1
end)
Text.Changed:Connect(function()
	Fires += 10
end)
Int.Value = 3
Text.Value = "same"
P.sync()
print("changed-same-value " .. Fires)
