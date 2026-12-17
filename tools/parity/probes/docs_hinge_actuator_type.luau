-- parity: physics=on
-- HingeConstraint.ActuatorType None, Motor and Servo, its attachments at the blocks' centres. No gravity.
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
local _, Free = Join("HingeConstraint", Vector3.new(0, 100, 0), { ActuatorType = Enum.ActuatorType.None })
Free.AssemblyAngularVelocity = Vector3.new(3, 0, 0)
local _, Driven = Join("HingeConstraint", Vector3.new(0, 120, 0), { ActuatorType = Enum.ActuatorType.Motor, AngularVelocity = 5, MotorMaxTorque = 1e6, MotorMaxAcceleration = 1e5 })
local Servo, Turned = Join("HingeConstraint", Vector3.new(0, 140, 0), { ActuatorType = Enum.ActuatorType.Servo, TargetAngle = 60, AngularSpeed = 10, ServoMaxTorque = 1e6 })
Simulate(3)
-- docs: https://create.roblox.com/docs/reference/engine/classes/HingeConstraint: "allows two Attachments to rotate about one axis"
print("None still turns:", Free.AssemblyAngularVelocity.Magnitude > 1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/HingeConstraint#ActuatorType: "If ActuatorType is set to Motor, the hinge will attempt to rotate the attachments with the goal of reaching AngularVelocity."
print("Motor spins at", Near(Driven.AssemblyAngularVelocity.Magnitude, 5))
-- docs: https://create.roblox.com/docs/reference/engine/classes/HingeConstraint#ActuatorType: "If ActuatorType is set to Servo, the hinge will attempt to rotate to an angle specified by TargetAngle."
print("Servo holds", Near(Servo.CurrentAngle, 60), "spinning", Near(Turned.AssemblyAngularVelocity.Magnitude, 0))
