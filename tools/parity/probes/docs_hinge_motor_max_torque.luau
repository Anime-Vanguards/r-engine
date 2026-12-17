-- parity: physics=on
-- HingeConstraint.MotorMaxTorque: a Motor raises an arm only with a torque above its weight's (mass 8 held 5 studs out,
-- Gravity 100: 4000).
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
local function Simulate(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += game:GetService("RunService").PostSimulation:Wait()
	end
	return Time
end
workspace.Gravity = 100
for Row, Torque in { 2000, 8000 } do
	local Base, Free = Block(Vector3.new(0, 100, Row * 40), nil, true), Block(Vector3.new(0, 100, Row * 40 + 5))
	local Made = Instance.new("HingeConstraint")
	Made.Attachment0, Made.Attachment1 = Point(Base), Point(Free, CFrame.new(0, 0, -5))
	Made.ActuatorType = Enum.ActuatorType.Motor
	Made.MotorMaxAcceleration = 1e5
	Made.MotorMaxTorque = Torque
	Made.AngularVelocity = -1
	Made.Parent = Base
	Simulate(0.25)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/HingeConstraint#MotorMaxTorque: "The maximum torque a HingeConstraint with ActuatorType set to Motor can apply when trying to reach its desired AngularVelocity."
	print("with torque", Torque, if Free.Position.Y > 100 then "rises" else "falls")
end
