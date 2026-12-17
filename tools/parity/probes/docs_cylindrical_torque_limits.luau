-- parity: physics=on
-- CylindricalConstraint.MotorMaxTorque and ServoMaxTorque, torques in mass x studs²/second²: a cube 2 studs a side of
-- mass 8 has a moment of inertia of 16/3 about its centre (mass x side² / 6), so a torque of 16 turns it at no more
-- than 3 radians/second². No gravity.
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
-- how fast Body speeds up over a second, in studs/second², and how fast it spins up, in radians/second²
local function Rate(Body)
	Simulate(0.1)
	local Linear, Angular = Body.AssemblyLinearVelocity, Body.AssemblyAngularVelocity
	local Time = Simulate(1)
	return (Body.AssemblyLinearVelocity - Linear) / Time, (Body.AssemblyAngularVelocity - Angular) / Time
end
workspace.Gravity = 0
local function Rate(Position, Properties)
	local _, Free = Join("CylindricalConstraint", Position, Properties)
	Simulate(0.25)
	local Before = Free.AssemblyAngularVelocity.Magnitude
	local Time = Simulate(0.5)
	return (Free.AssemblyAngularVelocity.Magnitude - Before) / Time
end
local Motor = Rate(Vector3.new(0, 100, 0), { InclinationAngle = 0, AngularActuatorType = Enum.ActuatorType.Motor, AngularVelocity = 1000, MotorMaxTorque = 16, MotorMaxAngularAcceleration = 1e6 })
-- docs: https://create.roblox.com/docs/reference/engine/classes/CylindricalConstraint#MotorMaxTorque: "The maximum torque the motor can apply to achieve the target angular velocity. Units are mass × studs²/second²."
print("Motor spins up:", Motor > 0, "no faster than 3:", Motor <= 3.06)
local Servo = Rate(Vector3.new(0, 120, 0), { InclinationAngle = 0, AngularActuatorType = Enum.ActuatorType.Servo, TargetAngle = 179, AngularSpeed = 1000, ServoMaxTorque = 16 })
-- docs: https://create.roblox.com/docs/reference/engine/classes/CylindricalConstraint#ServoMaxTorque: "Maximum torque the servo motor can apply. Units are mass × studs²/second²."
print("Servo spins up:", Servo > 0, "no faster than 3:", Servo <= 3.06)
