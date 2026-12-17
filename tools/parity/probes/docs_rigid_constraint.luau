-- parity: physics=on
-- A RigidConstraint holds two attachments at the same place and orientation while the pair moves. No gravity.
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
-- the documented number when Value is within a tenth, or 2 %, of it, else Value itself
local function Near(Value, Documented)
	return if math.abs(Value - Documented) <= math.max(0.1, math.abs(Documented) * 0.02) then P.num(Documented) else P.num(Value)
end
workspace.Gravity = 0
local A, B = Block(Vector3.new(0, 100, 0)), Block(Vector3.new(4, 100, 0))
local Made = Instance.new("RigidConstraint")
Made.Attachment0 = Point(A, CFrame.new(2, 0, 0) * CFrame.Angles(0, 0.5, 0))
Made.Attachment1 = Point(B, CFrame.new(-2, 0, 0))
Made.Parent = A
Simulate(0.2)
A:ApplyImpulse(Vector3.new(80, 0, 0))
A:ApplyAngularImpulse(Vector3.new(0, 60, 0))
for _ = 1, 2 do
	Simulate(0.5)
	local Offset = Made.Attachment0.WorldCFrame:ToObjectSpace(Made.Attachment1.WorldCFrame)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/RigidConstraint: "connects two Attachments or Bones and ensures they stay in the same relative position/orientation to each other."
	-- docs: https://create.roblox.com/docs/physics/constraints/rigid: "RigidConstraint connects two attachments with zero offset."
	print("apart", Near(Offset.Position.Magnitude, 0), "turned", Near(math.deg(select(2, Offset:ToAxisAngle())), 0))
end
print("moves:", A.AssemblyLinearVelocity.Magnitude > 1, "turns:", A.AssemblyAngularVelocity.Magnitude > 0.1)
