-- parity: physics=on
-- LineForce.ApplyAtCenterOfMass: with Attachment0 off the centre the force also turns the block; on, the line starts at
-- the centre of mass and it does not. No gravity.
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
workspace.Gravity = 0
for Row, AtCenter in { false, true } do
	local Other = Block(Vector3.new(60, 100, Row * 60), nil, true)
	local _, Body = Drive("LineForce", Vector3.new(0, 100, Row * 60), { Magnitude = 16, ApplyAtCenterOfMass = AtCenter }, Other, CFrame.new(0, 1, 0))
	Simulate(0.5)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/LineForce#ApplyAtCenterOfMass: "When true, force is applied at the center of mass of the parent assembly of Attachment0, and the line determining the direction of the force will start at the said center of mass."
	print("ApplyAtCenterOfMass", AtCenter, "moves:", Body.AssemblyLinearVelocity.X > 0.5, "turns:", Body.AssemblyAngularVelocity.Magnitude > 0.1)
end
