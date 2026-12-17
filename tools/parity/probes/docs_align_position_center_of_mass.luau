-- parity: physics=on
-- AlignPosition.ApplyAtCenterOfMass: a force at an attachment off the centre also turns the block, one at its centre of
-- mass does not. No gravity.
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
	local _, Body = Drive("AlignPosition", Vector3.new(0, 60 + Row * 60, 0), { Mode = Enum.PositionAlignmentMode.OneAttachment, Position = Vector3.new(40, 61 + Row * 60, 0), MaxForce = 100, Responsiveness = 20, ApplyAtCenterOfMass = AtCenter }, nil, CFrame.new(0, 1, 0))
	Simulate(0.5)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignPosition#ApplyAtCenterOfMass: "if the parent's center of mass is not aligned with the direction of the force, torque will be applied as well as force. When true, force is applied at the parents' center of mass."
	print("ApplyAtCenterOfMass", AtCenter, "moves:", Body.AssemblyLinearVelocity.X > 0.5, "turns:", Body.AssemblyAngularVelocity.Magnitude > 0.1)
end
