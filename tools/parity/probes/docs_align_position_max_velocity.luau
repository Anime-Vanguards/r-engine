-- parity: physics=on
-- AlignPosition.MaxVelocity caps how fast it converges, and RigidityEnabled disregards the caps. No gravity.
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
for Row, Rigid in { false, true } do
	local _, Body = Drive("AlignPosition", Vector3.new(0, 60 + Row * 40, 0), { Mode = Enum.PositionAlignmentMode.OneAttachment, Position = Vector3.new(40, 60 + Row * 40, 0), MaxForce = 1e6, MaxVelocity = 4, Responsiveness = 200, RigidityEnabled = Rigid })
	Simulate(1)
	if Rigid then
		-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignPosition#RigidityEnabled: "If false (default), the force is determined by MaxForce, MaxVelocity, and Responsiveness. If true, the physics solver reacts as quickly as possible to complete the alignment."
		print("rigid, faster than MaxVelocity:", Body.Position.X > 8)
		Simulate(4)
		print("at the goal", Near(Body.Position.X, 40))
	else
		-- docs: https://create.roblox.com/docs/reference/engine/classes/AlignPosition#MaxVelocity: "Maximum speed the attachments can move when converging."
		print("converges at", Near(Body.AssemblyLinearVelocity.X, 4))
	end
end
