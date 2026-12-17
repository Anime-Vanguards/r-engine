-- parity: physics=on
-- AlignOrientation.Mode and AlignType AllAxes: TwoAttachment takes Attachment1's orientation, OneAttachment the
-- CFrame's, or PrimaryAxis and SecondaryAxis. No gravity.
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
local Wanted = CFrame.Angles(0.4, 0.8, -0.3)
local Other = Block(CFrame.new(20, 60, 0) * Wanted, nil, true)
local Common = { AlignType = Enum.AlignType.AllAxes, MaxTorque = 1e6, Responsiveness = 50 }
local function Aligned(Position, Properties, Second)
	local Made, Body = Drive("AlignOrientation", Position, Common, Second)
	for Name, Value in Properties do
		Made[Name] = Value
	end
	Simulate(2)
	local _, Angle = Body.CFrame.Rotation:ToObjectSpace(Wanted):ToAxisAngle()
	return Near(math.deg(Angle), 0)
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignOrientation#Mode: "By default, this is TwoAttachment, meaning that the constraint attempts to match the orientation of Attachment0 with the orientation of Attachment1"
print("TwoAttachment off by", Aligned(Vector3.new(0, 100, 0), { Mode = Enum.OrientationAlignmentMode.TwoAttachment }, Other))
-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignOrientation#CFrame: "orientation (translation component ignored) with which the constraint will attempt to match the orientation of Attachment0."
print("OneAttachment, CFrame off by", Aligned(Vector3.new(0, 130, 0), { Mode = Enum.OrientationAlignmentMode.OneAttachment, CFrame = Wanted + Vector3.new(9, 9, 9) }))
-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignOrientation#PrimaryAxis: "The direction of the goal's X axis, represented as a unit Vector3."
-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignOrientation#SecondaryAxis: "The direction of the goal's Y axis, represented as a unit Vector3."
print("OneAttachment, axes off by", Aligned(Vector3.new(0, 160, 0), { Mode = Enum.OrientationAlignmentMode.OneAttachment, PrimaryAxis = Wanted.XVector, SecondaryAxis = Wanted.YVector }))
