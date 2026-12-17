-- ControllerPartSensor with SensorMode.ClassicFloor also finds the floor below; a wall beside the part is no floor, and
-- a floor above it is none.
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

-- (each sensor is first read once the parts around it are in place)
local function Under(X)
	local Part = Block(Vector3.new(X, 706, 0), nil, true)
	Floor(Vector3.new(X, 711, 0), Vector3.new(20, 2, 20))
	Floor(Vector3.new(X + 5, 706, 0), Vector3.new(2, 8, 8))
	return Part, Sensor(Part, { SearchDistance = 10, SensorMode = Enum.SensorMode.ClassicFloor })
end
local _, Alone = Under(0)
print("none below:", Alone.SensedPart)
local Part, Senses = Under(100)
local Slab = Floor(Vector3.new(100, 700, 0), Vector3.new(8, 2, 8))
-- docs: https://create.roblox.com/docs/reference/engine/enums/SensorMode#ClassicFloor: "Detects floor surfaces below the part using the legacy raycast-based algorithm."
print("ClassicFloor:", Senses.SensedPart == Slab, "top:", math.abs(Senses.HitFrame.Position.Y - 701) < 0.01)
Senses.SensorMode = Enum.SensorMode.Floor
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerPartSensor#SensorMode: "It currently always senses along the negative up vector of the world."
Part.CFrame = CFrame.new(100, 706, 0) * CFrame.Angles(0, 0, math.pi)
print("Floor, upside down:", Senses.SensedPart == Slab)
