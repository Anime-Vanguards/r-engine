-- parity: physics=on
-- CylindricalConstraint.InclinationAngle and WorldRotationAxis: the rotation axis leans that many degrees from
-- Attachment0's X axis in its XY plane, the sliding axis stays. No gravity.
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
for Row, Degrees in { 0, 30, 90, -60 } do
	local Made, Free = Join("CylindricalConstraint", Vector3.new(0, 60 + Row * 20, 0), { InclinationAngle = Degrees })
	Free.AssemblyLinearVelocity = Vector3.new(3, 0, 0)
	Simulate(1)
	local Axis = Made.WorldRotationAxis
	-- docs: https://create.roblox.com/docs/reference/engine/classes/CylindricalConstraint#InclinationAngle: "Direction of the rotation axis as an angle from the X axis in the XY plane of Attachment0."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/CylindricalConstraint#WorldRotationAxis: "The unit vector direction of the rotation axis in world coordinates."
	print(Degrees, "unit:", math.abs(Axis.Magnitude - 1) < 0.001, "leans", Near(math.deg(math.atan2(Axis.Y, Axis.X)), Degrees), "Z", Near(Axis.Z, 0))
	-- docs: https://create.roblox.com/docs/physics/constraints/cylindrical: "This lets you tilt the rotating element without changing the sliding axis."
	print("slides along X at", Near(Free.AssemblyLinearVelocity.X, 3))
end
