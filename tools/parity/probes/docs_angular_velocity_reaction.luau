-- parity: physics=on
-- AngularVelocity.ReactionTorqueEnabled with RelativeTo Attachment1: the other block is turned back only when it is on.
-- No gravity.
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
for Row, Enabled in { true, false } do
	local Other = Block(Vector3.new(20, 60 + Row * 40, 0))
	local _, Body = Drive("AngularVelocity", Vector3.new(0, 60 + Row * 40, 0), { AngularVelocity = Vector3.new(0, 6, 0), MaxTorque = 1e6, RelativeTo = Enum.ActuatorRelativeTo.Attachment1, ReactionTorqueEnabled = Enabled }, Other)
	Simulate(0.5)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/AngularVelocity#ReactionTorqueEnabled: "When enabled, the reaction forces cause the constraint to act like an angular motor between the two attachments."
	print("ReactionTorqueEnabled", Enabled, "relative", Near(Body.AssemblyAngularVelocity.Y - Other.AssemblyAngularVelocity.Y, 6))
	-- (equal blocks and opposite torques: each gets half of the relative spin)
	print("the other block", Near(Other.AssemblyAngularVelocity.Y, if Enabled then -3 else 0))
end
