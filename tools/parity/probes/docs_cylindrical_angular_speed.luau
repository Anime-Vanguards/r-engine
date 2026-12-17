-- parity: physics=on
-- CylindricalConstraint.AngularSpeed, how fast an angular Servo turns while its target is still far, whichever way it
-- goes. No gravity.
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
for Row, Target in { 170, -170 } do
	local _, Free = Join("CylindricalConstraint", Vector3.new(0, 80 + Row * 20, 0), { InclinationAngle = 0, AngularActuatorType = Enum.ActuatorType.Servo, TargetAngle = Target, AngularSpeed = 0.5, ServoMaxTorque = 1e6 })
	Simulate(2)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/CylindricalConstraint#AngularSpeed: "Target angular speed. This value is unsigned as the servo will always move toward its target. In radians per second."
	print("towards", Target, "turns at", Near(Free.AssemblyAngularVelocity.Magnitude, 0.5))
end
