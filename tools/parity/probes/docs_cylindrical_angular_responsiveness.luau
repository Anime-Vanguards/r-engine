-- parity: physics=on
-- CylindricalConstraint.AngularResponsiveness: the angular Servo with the larger value is nearer its target a moment
-- later. No gravity.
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
local function Point(Part, Offset)
	local Made = Instance.new("Attachment")
	Made.CFrame = Offset or CFrame.identity
	Made.Parent = Part
	return Made
end
-- an anchored block and a free one (2 studs a side, density 1: mass 8) at the same place, joined by a constraint
local function Join(Class, Position, Properties, FreeAt)
	local Base, Free = Block(Position, nil, true), Block(FreeAt or Position)
	local Made = Instance.new(Class)
	Made.Attachment0, Made.Attachment1 = Point(Base), Point(Free)
	for Name, Value in Properties or {} do
		Made[Name] = Value
	end
	Made.Parent = Base
	return Made, Free, Base
end
local function Simulate(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += game:GetService("RunService").PostSimulation:Wait()
	end
	return Time
end
workspace.Gravity = 0
local Left = {}
for Row, Sharpness in { 5, 100 } do
	local Made = Join("CylindricalConstraint", Vector3.new(0, 80 + Row * 20, 0), { InclinationAngle = 0, AngularActuatorType = Enum.ActuatorType.Servo, TargetAngle = 60, AngularSpeed = 1e4, ServoMaxTorque = 1e6, AngularResponsiveness = Sharpness })
	Simulate(0.2)
	Left[Row] = math.abs(60 - Made.CurrentAngle)
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/CylindricalConstraint#AngularResponsiveness: "Larger values correspond to a faster response and smaller values results in more damping and a slower response."
print("100 is nearer than 5:", Left[2] < Left[1])
