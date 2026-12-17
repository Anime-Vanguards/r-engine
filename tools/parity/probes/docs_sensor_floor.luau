-- ControllerPartSensor with SensorMode.Floor: the part under its parent within SearchDistance, where it was hit, its
-- normal and material; nothing further away.
local function Block(Position, Size, Anchored)
	local Made = Instance.new("Part")
	Made.Size = Size or Vector3.new(2, 2, 2)
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0)
	Made.CFrame = if typeof(Position) == "CFrame" then Position else CFrame.new(Position)
	Made.Anchored = Anchored or false
	Made.CanCollide = false
	Made.Parent = workspace
	return Made
end
local function Sensor(Part, Properties)
	local Made = Instance.new("ControllerPartSensor")
	for Name, Value in Properties or {} do
		Made[Name] = Value
	end
	Made.Parent = Part
	return Made
end

local function Floor(Position, Size, Friction)
	local Made = Block(Position, Size, true)
	Made.CanCollide = true
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, Friction or 1, 0, 1, 1)
	return Made
end

local Slab = Floor(Vector3.new(0, 700, 0), Vector3.new(20, 2, 20))
Slab.Material = Enum.Material.Slate
local Part = Block(CFrame.new(3, 706, 2) * CFrame.Angles(0, 0.4, 0.2), nil, true)
local Senses = Sensor(Part, { SearchDistance = 10 })
-- docs: https://create.roblox.com/docs/reference/engine/enums/SensorMode#Floor: "Detects floor surfaces below the part using the modern detection algorithm; the default value of ControllerPartSensor.SensorMode."
print("SensorMode", Senses.SensorMode == Enum.SensorMode.Floor)
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerPartSensor#SensedPart: "A reference to the BasePart hit by the sensor."
print("SensedPart is the slab:", Senses.SensedPart == Slab)
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerPartSensor#HitFrame: "The position in world space where the sensor hit the ControllerPartSensor.SensedPart."
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerPartSensor#HitNormal: "The surface normal at the position where the sensor hit the SensedPart."
print("HitFrame on its top:", math.abs(Senses.HitFrame.Position.Y - 701) < 0.01, "HitNormal up:", Senses.HitNormal:Dot(Vector3.yAxis) > 0.999)
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerPartSensor#SensedMaterial: "Surface Enum.Material of the part the sensor currently detects"
print("SensedMaterial", Senses.SensedMaterial)
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerPartSensor#SearchDistance: "The distance from the sensor's parent BasePart to use when sensing other parts."
Senses.SearchDistance = 2
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerPartSensor#SensedMaterial: "Defaults to Enum.Material.Air."
print("SearchDistance 2:", Senses.SensedPart, Senses.SensedMaterial)
