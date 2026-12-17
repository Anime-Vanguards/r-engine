-- parity: physics=on
-- SlidingBallConstraint.LinearResponsiveness: the Servo with the larger value is nearer its target a moment later, on
-- PrismaticConstraint and CylindricalConstraint, the two that inherit SlidingBallConstraint's properties. No gravity.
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
for Index, Class in { "PrismaticConstraint", "CylindricalConstraint" } do
	local Left = {}
	for Row, Sharpness in { 5, 100 } do
		local Made = Join(Class, Vector3.new(0, 80 + Row * 20, Index * 40), { ActuatorType = Enum.ActuatorType.Servo, TargetPosition = 5, Speed = 1e4, ServoMaxForce = 1e6, LinearResponsiveness = Sharpness })
		Simulate(0.2)
		Left[Row] = 5 - Made.CurrentPosition
	end
	-- docs: https://create.roblox.com/docs/reference/engine/classes/SlidingBallConstraint#LinearResponsiveness: "Larger values correspond to faster a response and smaller values results in more damping and a slower response."
	print(Class, "100 is nearer than 5:", math.abs(Left[2]) < math.abs(Left[1]))
end
