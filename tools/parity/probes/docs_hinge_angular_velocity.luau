-- parity: physics=on
-- HingeConstraint.AngularVelocity, the speed a Motor reaches; the sign is the way it turns. No gravity.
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
local Ways = {}
for Row, Speed in { 4, -4 } do
	local _, Free = Join("HingeConstraint", Vector3.new(0, 80 + Row * 20, 0), { ActuatorType = Enum.ActuatorType.Motor, AngularVelocity = Speed, MotorMaxTorque = 1e6, MotorMaxAcceleration = 1e5 })
	Simulate(1)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/HingeConstraint#AngularVelocity: "The angular velocity a HingeConstraint with ActuatorType set to Motor will attempt to achieve. Measured in radians/second."
	print(Speed, "spins at", Near(Free.AssemblyAngularVelocity.Magnitude, 4))
	Ways[Row] = Free.AssemblyAngularVelocity.X
end
print("opposite ways:", Ways[1] * Ways[2] < 0)
