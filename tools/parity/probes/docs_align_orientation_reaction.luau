-- parity: physics=on
-- AlignOrientation.ReactionTorqueEnabled: two free blocks turn towards each other when it is on; only Attachment0's
-- turns when it is off. No gravity.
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
for Row, Enabled in { true, false } do
	local Other = Block(CFrame.new(20, 60 + Row * 40, 0) * CFrame.Angles(0, 1, 0))
	local _, Body = Drive("AlignOrientation", Vector3.new(0, 60 + Row * 40, 0), { MaxTorque = 1e6, Responsiveness = 50, ReactionTorqueEnabled = Enabled }, Other)
	Simulate(3)
	local function Turned(Part)
		return math.deg(math.atan2(-Part.CFrame.XVector.Z, Part.CFrame.XVector.X))
	end
	local Documented = if Enabled then math.deg(0.5) else math.deg(1)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignOrientation#ReactionTorqueEnabled: "If false (default), the constraint only applies torque to Attachment0 while Attachment1 remains unaffected. If true, the constraint applies torque to both attachments in equal and opposite directions."
	print("ReactionTorqueEnabled", Enabled, "meet halfway:", math.abs(Turned(Body) - math.deg(0.5)) < 1 and math.abs(Turned(Other) - math.deg(0.5)) < 1, "aligned:", math.abs(Turned(Body) - Turned(Other)) < 1, "as documented:", math.abs(Turned(Other) - Documented) < 1)
end
