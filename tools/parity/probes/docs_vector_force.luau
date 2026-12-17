-- parity: physics=on
-- VectorForce.Force and RelativeTo: a force of 16 speeds mass 8 up by 2 studs/second², along the frame's axis.
-- Attachment0 is turned 90 degrees about Z. No gravity.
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
for Row, RelativeTo in { Enum.ActuatorRelativeTo.World, Enum.ActuatorRelativeTo.Attachment0 } do
	local _, Body = Drive("VectorForce", Vector3.new(0, 100, Row * 100), { Force = Vector3.new(16, 0, 0), RelativeTo = RelativeTo, ApplyAtCenterOfMass = true }, nil, CFrame.Angles(0, 0, math.pi / 2))
	local Speed = Rate(Body)
	local World = RelativeTo == Enum.ActuatorRelativeTo.World
	-- docs: https://create.roblox.com/docs/reference/engine/classes/VectorForce: "applies constant force to an assembly. The direction and strength of the force is determined by a Vector3 and can be relative to an attachment on the part, another attachment, or the world coordinate system."
	print(RelativeTo.Name, Near(Speed.X, if World then 2 else 0), Near(Speed.Y, if World then 0 else 2), Near(Speed.Z, 0))
end
