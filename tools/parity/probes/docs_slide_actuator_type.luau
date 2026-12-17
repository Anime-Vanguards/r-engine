-- parity: physics=on
-- SlidingBallConstraint.ActuatorType None, Motor and Servo on PrismaticConstraint and CylindricalConstraint, the two
-- that inherit SlidingBallConstraint's properties. No gravity.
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
	local Z = Index * 40
	local None, Free = Join(Class, Vector3.new(0, 100, Z), { ActuatorType = Enum.ActuatorType.None })
	Free.AssemblyLinearVelocity = Vector3.new(6, 0, 0)
	local Motor, Driven = Join(Class, Vector3.new(0, 120, Z), { ActuatorType = Enum.ActuatorType.Motor, Velocity = 4, MotorMaxForce = 1e6, MotorMaxAcceleration = 1e5 })
	local Servo = Join(Class, Vector3.new(0, 140, Z), { ActuatorType = Enum.ActuatorType.Servo, TargetPosition = 5, Speed = 20, ServoMaxForce = 1e6 })
	Simulate(2)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/SlidingBallConstraint#ActuatorType: "If ActuatorType is set to None, the joint can slide freely."
	print(Class, "None keeps sliding at", Near(Free.AssemblyLinearVelocity.X, 6))
	-- docs: https://create.roblox.com/docs/reference/engine/classes/SlidingBallConstraint#ActuatorType: "If ActuatorType is set to Motor, it attempts to translate the attachments with the goal of reaching Velocity."
	print(Class, "Motor slides at", Near(Driven.AssemblyLinearVelocity.X, 4))
	-- docs: https://create.roblox.com/docs/reference/engine/classes/SlidingBallConstraint#ActuatorType: "If this constraint's ActuatorType is set to Servo, it attempts to translate the attachments to a set separation specified by TargetPosition."
	print(Class, "Servo holds", Near(Servo.CurrentPosition, 5))
end
