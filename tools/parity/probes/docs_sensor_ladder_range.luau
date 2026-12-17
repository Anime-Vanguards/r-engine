-- ControllerPartSensor.LadderSearchHeight and LadderSearchOffset: their defaults, the heights they search, and no
-- negative values.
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

local function Truss(Position, Height)
	local Made = Instance.new("TrussPart")
	Made.Size = Vector3.new(2, Height, 2)
	Made.CFrame = CFrame.new(Position)
	Made.Anchored = true
	Made.Parent = workspace
	return Made
end

local Part = Block(Vector3.new(0, 700, 0), nil, true)
local Senses = Sensor(Part, { SearchDistance = 4, SensorMode = Enum.SensorMode.Ladder })
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerPartSensor#LadderSearchHeight: "Defaults to 6; clamped to non-negative values."
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerPartSensor#LadderSearchOffset: "Defaults to 5; clamped to non-negative values."
print("defaults", Senses.LadderSearchHeight, Senses.LadderSearchOffset)
local Climb = Truss(Vector3.new(0, 709, -4), 12)
-- (a frame passes after the parts around the sensor change, before it is read)
task.wait()
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerPartSensor#LadderSearchHeight: "the region extends upward to LadderSearchHeight minus LadderSearchOffset."
print("a truss from 3 studs up, searched to 1:", Senses.SensedPart)
Senses.LadderSearchHeight = 16
print("searched to 11:", Senses.SensedPart == Climb)
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerPartSensor#LadderSearchOffset: "increasing it lowers both the bottom and top of the searched region"
Senses.LadderSearchOffset = 15
print("lowered to 1 again:", Senses.SensedPart)
Senses.LadderSearchHeight, Senses.LadderSearchOffset = -4, -4
print("after -4", Senses.LadderSearchHeight, Senses.LadderSearchOffset)
