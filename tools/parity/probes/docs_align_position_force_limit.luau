-- parity: physics=on
-- AlignPosition.ForceLimitMode Magnitude and PerAxis, MaxAxesForce and ForceRelativeTo: a force of 16 speeds mass 8 up
-- by 2 studs/second² at most, along the axes ForceRelativeTo names. No gravity.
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
local Goal = Vector3.new(5000, 5000, 5000)
local _, Magnitude = Drive("AlignPosition", Vector3.new(0, 100, 0), { Mode = Enum.PositionAlignmentMode.OneAttachment, Position = Goal, ForceLimitMode = Enum.ForceLimitMode.Magnitude, MaxForce = 16 })
local Speed = Rate(Magnitude).Magnitude
-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignPosition#ForceLimitMode: "When set to Magnitude, the constraint force will be limited such that the magnitude is less than MaxForce."
print("Magnitude 16:", Speed > 0, "at most 2:", Speed <= 2.04)
local _, World = Drive("AlignPosition", Vector3.new(0, 100, 300), { Mode = Enum.PositionAlignmentMode.OneAttachment, Position = Goal, ForceLimitMode = Enum.ForceLimitMode.PerAxis, ForceRelativeTo = Enum.ActuatorRelativeTo.World, MaxAxesForce = Vector3.new(16, 0, 0) })
local Axes = Rate(World)
-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignPosition#ForceRelativeTo: "When set to World, the constraint force is computed in the world reference frame and the force limits specified in MaxAxesForce refer to the axes of the world coordinate system."
print("World X:", Axes.X > 0, "at most 2:", Axes.X <= 2.04, "Y", Near(Axes.Y, 0), "Z", Near(Axes.Z, 0))
-- (Attachment0 turned 90 degrees about Z: its X axis is the world's Y)
local _, Turned = Drive("AlignPosition", Vector3.new(0, 100, 600), { Mode = Enum.PositionAlignmentMode.OneAttachment, Position = Goal, ForceLimitMode = Enum.ForceLimitMode.PerAxis, ForceRelativeTo = Enum.ActuatorRelativeTo.Attachment0, MaxAxesForce = Vector3.new(16, 0, 0) }, nil, CFrame.Angles(0, 0, math.pi / 2))
Axes = Rate(Turned)
-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignPosition#ForceRelativeTo: "When set to Attachment0 or Attachment1, the force limits specified in MaxAxesForce refer to the axes of the specified attachment coordinate system."
print("Attachment0 X", Near(Axes.X, 0), "Y:", Axes.Y > 0, "at most 2:", Axes.Y <= 2.04, "Z", Near(Axes.Z, 0))
