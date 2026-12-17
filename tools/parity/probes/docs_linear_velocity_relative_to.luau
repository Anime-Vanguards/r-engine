-- parity: physics=on
-- LinearVelocity.RelativeTo: the same VectorVelocity (5, 0, 0) read in the world, in Attachment0's axes and in
-- Attachment1's. Attachment0 is turned 90 degrees about Z, Attachment1 90 about Y. No gravity.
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
local Other = Block(CFrame.new(0, 60, 0) * CFrame.Angles(0, math.pi / 2, 0), nil, true)
local Documented = { World = Vector3.new(5, 0, 0), Attachment0 = Vector3.new(0, 5, 0), Attachment1 = Vector3.new(0, 0, -5) }
for Row, RelativeTo in { Enum.ActuatorRelativeTo.World, Enum.ActuatorRelativeTo.Attachment0, Enum.ActuatorRelativeTo.Attachment1 } do
	local _, Body = Drive("LinearVelocity", Vector3.new(0, 80 + Row * 40, 0), { VectorVelocity = Vector3.new(5, 0, 0), ForceLimitsEnabled = false, RelativeTo = RelativeTo }, Other, CFrame.Angles(0, 0, math.pi / 2))
	Simulate(1)
	-- docs: https://create.roblox.com/docs/reference/engine/enums/ActuatorRelativeTo#World: "The directional property is interpreted in world-space coordinates, remaining constant regardless of part orientation."
	-- docs: https://create.roblox.com/docs/reference/engine/enums/ActuatorRelativeTo#Attachment0: "The directional property is interpreted in the local coordinate frame of Attachment0, rotating with its parent part."
	-- docs: https://create.roblox.com/docs/reference/engine/enums/ActuatorRelativeTo#Attachment1: "The directional property is interpreted in the local coordinate frame of Attachment1, rotating with its parent part."
	local Velocity, Want = Body.AssemblyLinearVelocity, Documented[RelativeTo.Name]
	print(RelativeTo.Name, Near(Velocity.X, Want.X), Near(Velocity.Y, Want.Y), Near(Velocity.Z, Want.Z))
end
