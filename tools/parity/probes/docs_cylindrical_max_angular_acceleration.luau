-- parity: physics=on
-- CylindricalConstraint.MotorMaxAngularAcceleration caps how fast its angular Motor spins up. No gravity.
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
local _, Free = Join("CylindricalConstraint", Vector3.new(0, 100, 0), { InclinationAngle = 0, AngularActuatorType = Enum.ActuatorType.Motor, AngularVelocity = 1000, MotorMaxTorque = 1e6, MotorMaxAngularAcceleration = 4 })
Simulate(0.5)
local Before = Free.AssemblyAngularVelocity.Magnitude
local Time = Simulate(2)
local Acceleration = (Free.AssemblyAngularVelocity.Magnitude - Before) / Time
-- docs: https://create.roblox.com/docs/reference/engine/classes/CylindricalConstraint#MotorMaxAngularAcceleration: "The maximum angular acceleration of the motor in radians per second squared."
print("spins up:", Acceleration > 0, "no faster than 4:", Acceleration <= 4.08)
