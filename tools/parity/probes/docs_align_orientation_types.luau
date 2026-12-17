-- parity: physics=on
-- AlignOrientation.AlignType PrimaryAxisParallel, PrimaryAxisPerpendicular and PrimaryAxisLookAt: where Attachment0's
-- primary axis ends up. No gravity.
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
local Other = Block(CFrame.new(30, 100, 0) * CFrame.Angles(0, 0, 0.7), nil, true)
local function Axis(Position, Properties, Second)
	local Made, Body = Drive("AlignOrientation", Position, { MaxTorque = 1e6, Responsiveness = 50 }, Second)
	for Name, Value in Properties do
		Made[Name] = Value
	end
	Simulate(2)
	return Made.Attachment0.WorldAxis, Body
end
local Parallel = Axis(Vector3.new(0, 100, 0), { AlignType = Enum.AlignType.PrimaryAxisParallel }, Other)
-- docs: https://create.roblox.com/docs/reference/engine/enums/AlignType#PrimaryAxisParallel: "Aligns the primary axis to be parallel to the axis given by Constraint.Attachment1."
print("parallel:", math.abs(Parallel:Dot(Other.CFrame.XVector)) > 0.999)
local Perpendicular = Axis(Vector3.new(0, 130, 0), { AlignType = Enum.AlignType.PrimaryAxisPerpendicular }, Other)
-- docs: https://create.roblox.com/docs/reference/engine/enums/AlignType#PrimaryAxisPerpendicular: "Aligns the primary axis to be perpendicular to the axis given by Constraint.Attachment1."
print("perpendicular:", math.abs(Perpendicular:Dot(Other.CFrame.XVector)) < 0.02)
local Look, Body = Axis(Vector3.new(0, 160, 0), { AlignType = Enum.AlignType.PrimaryAxisLookAt }, Other)
-- docs: https://create.roblox.com/docs/reference/engine/enums/AlignType#PrimaryAxisLookAt: "Aligns the primary axis to look at the point given by Constraint.Attachment1 or the AlignOrientation.LookAtPosition."
print("looks at Attachment1:", Look:Dot((Other.Position - Body.Position).Unit) > 0.999)
local Place = Vector3.new(-20, 200, 15)
Look, Body = Axis(Vector3.new(0, 190, 0), { AlignType = Enum.AlignType.PrimaryAxisLookAt, Mode = Enum.OrientationAlignmentMode.OneAttachment, LookAtPosition = Place })
-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignOrientation#LookAtPosition: "world space location toward which the primary axis will attempt to align."
print("looks at LookAtPosition:", Look:Dot((Place - Body.Position).Unit) > 0.999)
