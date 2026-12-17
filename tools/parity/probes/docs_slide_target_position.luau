-- parity: physics=on
-- SlidingBallConstraint.TargetPosition, where a Servo comes to rest, on PrismaticConstraint and CylindricalConstraint,
-- the two that inherit SlidingBallConstraint's properties. No gravity.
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
-- the documented number when Value is within a tenth, or 2 %, of it, else Value itself
local function Near(Value, Documented)
	return if math.abs(Value - Documented) <= math.max(0.1, math.abs(Documented) * 0.02) then P.num(Documented) else P.num(Value)
end
workspace.Gravity = 0
for Index, Class in { "PrismaticConstraint", "CylindricalConstraint" } do
	for Row, Target in { 6, -4 } do
		local Made, Free = Join(Class, Vector3.new(0, 80 + Row * 20, Index * 40), { ActuatorType = Enum.ActuatorType.Servo, TargetPosition = Target, Speed = 20, ServoMaxForce = 1e6 })
		Simulate(3)
		-- docs: https://create.roblox.com/docs/reference/engine/classes/SlidingBallConstraint#TargetPosition: "The constraint's attempted target position when ActuatorType is set to Servo Measured in studs."
		print(Class, "at", Near(Made.CurrentPosition, Target), "moving", Near(Free.AssemblyLinearVelocity.Magnitude, 0))
	end
end
