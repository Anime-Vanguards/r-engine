-- parity: physics=on
-- LinearVelocity.ForceLimitsEnabled: without limits the target is reached whatever MaxForce says, with them MaxForce 0
-- reaches nothing. No gravity.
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
for Row, Enabled in { false, true } do
	local _, Body = Drive("LinearVelocity", Vector3.new(0, 80 + Row * 30, 0), { VectorVelocity = Vector3.new(5, 0, 0), MaxForce = 0, ForceLimitMode = Enum.ForceLimitMode.Magnitude, ForceLimitsEnabled = Enabled })
	Simulate(1)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/LinearVelocity#ForceLimitsEnabled: "When disabled, the physics solver will always apply a force that is large enough to achieve the target velocity."
	print("ForceLimitsEnabled", Enabled, Near(Body.AssemblyLinearVelocity.X, if Enabled then 0 else 5))
end
