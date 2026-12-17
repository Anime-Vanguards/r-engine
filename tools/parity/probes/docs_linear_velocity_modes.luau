-- parity: physics=on
-- LinearVelocity.VelocityConstraintMode Vector, Line and Plane: which parts of the velocity each drives to its value.
-- No gravity.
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
-- a free block (2 studs a side, density 1: mass 8) with Attachment0 at its centre, or Offset from it; Attachment1 at Second's centre
local function Drive(Class, Position, Properties, Second, Offset)
	local Body = Block(Position)
	local Made = Instance.new(Class)
	Made.Attachment0 = Point(Body, Offset)
	if Second then
		Made.Attachment1 = Point(Second)
	end
	for Name, Value in Properties or {} do
		Made[Name] = Value
	end
	Made.Parent = Body
	return Made, Body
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
local _, Vector = Drive("LinearVelocity", Vector3.new(0, 100, 0), { VelocityConstraintMode = Enum.VelocityConstraintMode.Vector, VectorVelocity = Vector3.new(3, 4, -5), ForceLimitsEnabled = false })
local _, Line = Drive("LinearVelocity", Vector3.new(0, 130, 0), { VelocityConstraintMode = Enum.VelocityConstraintMode.Line, LineDirection = Vector3.yAxis, LineVelocity = 6, ForceLimitsEnabled = false })
local _, Plane = Drive("LinearVelocity", Vector3.new(0, 160, 0), { VelocityConstraintMode = Enum.VelocityConstraintMode.Plane, PrimaryTangentAxis = Vector3.xAxis, SecondaryTangentAxis = Vector3.zAxis, PlaneVelocity = Vector2.new(2, 7), ForceLimitsEnabled = false })
for _, Body in { Vector, Line, Plane } do
	Body.AssemblyLinearVelocity = Vector3.new(1, 1, 1)
end
Simulate(1)
local function Show(Name, Body, Documented)
	local Velocity = Body.AssemblyLinearVelocity
	print(Name, Near(Velocity.X, Documented.X), Near(Velocity.Y, Documented.Y), Near(Velocity.Z, Documented.Z))
end
-- docs: https://create.roblox.com/docs/reference/engine/enums/VelocityConstraintMode#Vector: "The velocity components must be equal to the vector components specified."
-- docs: https://create.roblox.com/docs/reference/engine/classes/LinearVelocity#VectorVelocity: "Vector3 velocity value when VelocityConstraintMode is set to Vector."
Show("Vector", Vector, Vector3.new(3, 4, -5))
-- docs: https://create.roblox.com/docs/reference/engine/enums/VelocityConstraintMode#Line: "The velocity component in the direction of the line is constrained to the specified value."
-- docs: https://create.roblox.com/docs/reference/engine/classes/LinearVelocity#LineVelocity: "Float value of the velocity when VelocityConstraintMode is set to Line."
-- docs: https://create.roblox.com/docs/reference/engine/classes/LinearVelocity#LineDirection: "The normalized Vector3 direction for constraining the velocity along a line"
Show("Line", Line, Vector3.new(1, 6, 1))
-- docs: https://create.roblox.com/docs/reference/engine/enums/VelocityConstraintMode#Plane: "The velocity components in the plane are constrained to the specified values."
-- docs: https://create.roblox.com/docs/reference/engine/classes/LinearVelocity#PlaneVelocity: "Vector2 value of the velocity in each tangent direction of the plane"
-- docs: https://create.roblox.com/docs/reference/engine/classes/LinearVelocity#PrimaryTangentAxis: "this value must be specified in the world space."
-- docs: https://create.roblox.com/docs/reference/engine/classes/LinearVelocity#SecondaryTangentAxis: "this value must be specified in the world space."
Show("Plane", Plane, Vector3.new(2, 1, 7))
