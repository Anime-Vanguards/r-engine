-- parity: physics=on
-- AlignOrientation.MaxAngularVelocity and MaxTorque cap how it turns, and RigidityEnabled disregards them. A cube 2
-- studs a side of mass 8 has a moment of inertia of 16/3, so a torque of 16 turns it at 3 radians/second² at most. No
-- gravity.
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
local Goal = CFrame.Angles(0, 3, 0)
local _, Slow = Drive("AlignOrientation", Vector3.new(0, 100, 0), { Mode = Enum.OrientationAlignmentMode.OneAttachment, CFrame = Goal, MaxTorque = 1e6, MaxAngularVelocity = 1, Responsiveness = 200 })
Simulate(1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignOrientation#MaxAngularVelocity: "Maximum angular velocity the constraint can use to reach its goal."
print("turns at", Near(Slow.AssemblyAngularVelocity.Magnitude, 1))
local _, Weak = Drive("AlignOrientation", Vector3.new(0, 130, 0), { Mode = Enum.OrientationAlignmentMode.OneAttachment, CFrame = Goal, MaxTorque = 16, Responsiveness = 200 })
local Time = Simulate(0.4)
local Spin = Weak.AssemblyAngularVelocity.Magnitude
-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignOrientation#MaxTorque: "Maximum torque the constraint can use to reach its goal."
print("spins up:", Spin > 0, "at most 3 a second:", Spin <= 3 * (Time + 1 / 60) * 1.02)
local _, Rigid = Drive("AlignOrientation", Vector3.new(0, 160, 0), { Mode = Enum.OrientationAlignmentMode.OneAttachment, CFrame = Goal, MaxTorque = 0, MaxAngularVelocity = 0, RigidityEnabled = true })
Simulate(1)
local _, Angle = Rigid.CFrame.Rotation:ToObjectSpace(Goal):ToAxisAngle()
-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignOrientation#RigidityEnabled: "If true, the physics solver reacts as quickly as possible to complete the alignment."
print("rigid, off by", Near(math.deg(Angle), 0))
