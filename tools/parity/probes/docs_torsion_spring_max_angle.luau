-- parity: physics=on
-- TorsionSpringConstraint.LimitsEnabled and MaxAngle: the secondary axes part no further than the cone's angle. Held by
-- a hinge; no gravity, no stiffness.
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
-- an anchored block and a free one (2 studs a side, density 1: mass 8) at the same place, joined by a constraint
local function Join(Class, Position, Properties, FreeAt)
	local Base, Free = Block(Position, nil, true), Block(FreeAt or Position)
	local Made = Instance.new(Class)
	Made.Attachment0, Made.Attachment1 = Point(Base), Point(Free)
	for Name, Value in Properties or {} do
		Made[Name] = Value
	end
	Made.Parent = Base
	return Made, Free, Base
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
	local Place = Vector3.new(0, 80 + Row * 20, 0)
	local Hinge, Free, Base = Join("HingeConstraint", Place)
	local Spring = Instance.new("TorsionSpringConstraint")
	Spring.Attachment0, Spring.Attachment1 = Hinge.Attachment0, Hinge.Attachment1
	Spring.Stiffness, Spring.Damping = 0, 0
	Spring.LimitsEnabled, Spring.MaxAngle, Spring.Restitution = Enabled, 35, 0
	Spring.Parent = Base
	Free.AssemblyAngularVelocity = Vector3.new(2, 0, 0)
	local Widest = 0
	for _ = 1, 100 do
		Simulate(0.01)
		Widest = math.max(Widest, math.deg(Hinge.Attachment0.WorldSecondaryAxis:Angle(Hinge.Attachment1.WorldSecondaryAxis)))
	end
	-- docs: https://create.roblox.com/docs/reference/engine/classes/TorsionSpringConstraint#LimitsEnabled: "This property, when enabled, limits the relative angular motion of the secondary axes of attachments through a cone constraint."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/TorsionSpringConstraint#MaxAngle: "This property determines the maximum angle (in degrees) of the torsion spring's limiting cone."
	print("LimitsEnabled", Enabled, "reaches 30:", Widest > 30, "passes 35:", Widest > 36)
end
