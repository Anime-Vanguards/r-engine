-- parity: physics=on
-- SlidingBallConstraint.MotorMaxForce: a Motor lifts a block only with a force above its weight (mass 8, Gravity 100:
-- 800). PrismaticConstraint and CylindricalConstraint with the axis upright.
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
workspace.Gravity = 100
local Up = CFrame.Angles(0, 0, math.pi / 2)
for Index, Class in { "PrismaticConstraint", "CylindricalConstraint" } do
	for Row, Force in { 400, 1600 } do
		local At = CFrame.new(Row * 20, 200, Index * 40) * Up
		local _, Free = Join(Class, At, { ActuatorType = Enum.ActuatorType.Motor, Velocity = 5, MotorMaxForce = Force, MotorMaxAcceleration = 1e5 })
		Simulate(0.5)
		-- docs: https://create.roblox.com/docs/reference/engine/classes/SlidingBallConstraint#MotorMaxForce: "The constraint's maximum force when ActuatorType is set to Motor, as the constraint attempts to reach its desired Velocity."
		print(Class, "with force", Force, if Free.AssemblyLinearVelocity.Y > 0 then "rises" else "falls")
	end
end
