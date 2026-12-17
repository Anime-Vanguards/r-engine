-- parity: physics=on
-- SlidingBallConstraint.MotorMaxAcceleration caps how fast a Motor speeds up, on PrismaticConstraint and
-- CylindricalConstraint, the two that inherit SlidingBallConstraint's properties. No gravity.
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
	local _, Free = Join(Class, Vector3.new(0, 100, Index * 40), { ActuatorType = Enum.ActuatorType.Motor, Velocity = 1000, MotorMaxForce = 1e6, MotorMaxAcceleration = 5 })
	Simulate(0.5)
	local Before = Free.AssemblyLinearVelocity.X
	local Time = Simulate(2)
	local Acceleration = (Free.AssemblyLinearVelocity.X - Before) / Time
	-- docs: https://create.roblox.com/docs/reference/engine/classes/SlidingBallConstraint#MotorMaxAcceleration: "The constraint's maximum acceleration when ActuatorType is set to Motor, as the constraint attempts to reach its desired Velocity."
	print(Class, "speeds up:", Acceleration > 0, "no faster than 5:", Acceleration <= 5.1)
end
