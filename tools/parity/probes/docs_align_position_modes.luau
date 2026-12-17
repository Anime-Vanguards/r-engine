-- parity: physics=on
-- AlignPosition.Mode: TwoAttachment goes to Attachment1 and disregards Position, OneAttachment goes to Position and
-- disregards Attachment1. No gravity.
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
for Row, Mode in { Enum.PositionAlignmentMode.TwoAttachment, Enum.PositionAlignmentMode.OneAttachment } do
	local Other = Block(Vector3.new(10, 60 + Row * 40, 0), nil, true)
	local _, Body = Drive("AlignPosition", Vector3.new(0, 60 + Row * 40, 0), { Mode = Mode, Position = Vector3.new(-8, 60 + Row * 40, 0), MaxForce = 1e6, Responsiveness = 50 }, Other)
	Simulate(2)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignPosition#Mode: "By default, this is TwoAttachment, meaning that the constraint disregards Position and attempts to move Attachment0 to the position of Attachment1."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignPosition#Mode: "If set to OneAttachment, the constraint disregards Attachment1 and attempts to move Attachment0 to Position."
	print(Mode.Name, Near(Body.Position.X, if Mode == Enum.PositionAlignmentMode.TwoAttachment then 10 else -8))
end
