-- parity: physics=on
-- LinearVelocity.ForceLimitMode Magnitude with MaxForce, and PerAxis with MaxAxesForce or, for a plane,
-- MaxPlanarAxesForce: a force of 16 speeds mass 8 up by 2 studs/second² at most. No gravity.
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
-- how fast Body speeds up over a second, in studs/second², and how fast it spins up, in radians/second²
local function Rate(Body)
	Simulate(0.1)
	local Linear, Angular = Body.AssemblyLinearVelocity, Body.AssemblyAngularVelocity
	local Time = Simulate(1)
	return (Body.AssemblyLinearVelocity - Linear) / Time, (Body.AssemblyAngularVelocity - Angular) / Time
end
-- the documented number when Value is within a tenth, or 2 %, of it, else Value itself
local function Near(Value, Documented)
	return if math.abs(Value - Documented) <= math.max(0.1, math.abs(Documented) * 0.02) then P.num(Documented) else P.num(Value)
end
workspace.Gravity = 0
local _, Magnitude = Drive("LinearVelocity", Vector3.new(0, 100, 0), { VectorVelocity = Vector3.new(300, 400, 0), ForceLimitMode = Enum.ForceLimitMode.Magnitude, MaxForce = 16 })
local _, PerAxis = Drive("LinearVelocity", Vector3.new(0, 100, 300), { VectorVelocity = Vector3.new(300, 400, 500), ForceLimitMode = Enum.ForceLimitMode.PerAxis, MaxAxesForce = Vector3.new(16, 32, 0) })
local _, Planar = Drive("LinearVelocity", Vector3.new(0, 100, 600), { VelocityConstraintMode = Enum.VelocityConstraintMode.Plane, PrimaryTangentAxis = Vector3.xAxis, SecondaryTangentAxis = Vector3.yAxis, PlaneVelocity = Vector2.new(300, 400), ForceLimitMode = Enum.ForceLimitMode.PerAxis, MaxPlanarAxesForce = Vector2.new(8, 24) })
local Speed = Rate(Magnitude).Magnitude
-- docs: https://create.roblox.com/docs/reference/engine/classes/LinearVelocity#ForceLimitMode: "When set to Magnitude, the constraint force will have a magnitude less than MaxForce."
-- docs: https://create.roblox.com/docs/reference/engine/classes/LinearVelocity#MaxForce: "Maximum magnitude of the force vector the constraint can apply."
print("Magnitude 16:", Speed > 0, "at most 2:", Speed <= 2.04)
local Axes = Rate(PerAxis)
-- docs: https://create.roblox.com/docs/reference/engine/enums/ForceLimitMode#PerAxis: "The constraint will ensure that each component of the force will have an absolute value that's less than the corresponding vector entry."
-- docs: https://create.roblox.com/docs/reference/engine/classes/LinearVelocity#MaxAxesForce: "Maximum force along each axis that the constraint can apply to achieve the target velocity."
print("PerAxis X:", Axes.X > 0, "at most 2:", Axes.X <= 2.04, "Y:", Axes.Y > 0, "at most 4:", Axes.Y <= 4.08, "Z", Near(Axes.Z, 0))
local Plane = Rate(Planar)
-- docs: https://create.roblox.com/docs/reference/engine/classes/LinearVelocity#MaxPlanarAxesForce: "Maximum force along each axis that the constraint can apply to achieve the plane velocity."
print("Planar X:", Plane.X > 0, "at most 1:", Plane.X <= 1.02, "Y:", Plane.Y > 0, "at most 3:", Plane.Y <= 3.06)
