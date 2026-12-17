-- ControllerPartSensor with SensorMode.Ladder and ClassicLadder: a truss in front of the part is climbable, a flat wall
-- or a truss behind it is not.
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

local function Truss(Position, Height)
	local Made = Instance.new("TrussPart")
	Made.Size = Vector3.new(2, Height, 2)
	Made.CFrame = CFrame.new(Position)
	Made.Anchored = true
	Made.Parent = workspace
	return Made
end

-- (each sensor is first read once the parts around it are in place)
local function Faces(X)
	local Part = Block(Vector3.new(X, 700, 0), nil, true)
	return Part, Sensor(Part, { SearchDistance = 4, SensorMode = Enum.SensorMode.Ladder })
end
local _, AtWall = Faces(0)
Floor(Vector3.new(0, 700, -4), Vector3.new(12, 30, 2))
print("a flat wall:", AtWall.SensedPart)
local _, Senses = Faces(100)
local Climb = Truss(Vector3.new(100, 700, -4), 30)
-- docs: https://create.roblox.com/docs/reference/engine/enums/SensorMode#Ladder: "Detects ladder surfaces adjacent to the part using the modern piercing-based detection algorithm."
print("Ladder:", Senses.SensedPart == Climb, "facing the part:", Senses.HitNormal:Dot(Vector3.zAxis) > 0.999)
Senses.SensorMode = Enum.SensorMode.ClassicLadder
-- docs: https://create.roblox.com/docs/reference/engine/enums/SensorMode#ClassicLadder: "Detects ladder surfaces adjacent to the part using the legacy ladder detection algorithm."
print("ClassicLadder:", Senses.SensedPart == Climb)
local Turned, Behind = Faces(200)
local Back = Truss(Vector3.new(200, 700, 4), 30)
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerPartSensor#SensorMode: "It currently always senses along the forward vector of its parent BasePart."
print("behind the part:", Behind.SensedPart)
Turned.CFrame *= CFrame.Angles(0, math.pi, 0)
print("turned round:", Behind.SensedPart == Back)
