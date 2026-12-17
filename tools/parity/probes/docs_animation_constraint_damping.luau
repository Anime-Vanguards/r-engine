-- parity: physics=on
-- AnimationConstraint.LinearDamping and AngularDamping with a soft Strength (f / 60 = 0.02: 1.2 Hz): 0 oscillates
-- around the target, 1 settles without overshoot. No gravity.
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
for Row, Damping in { 0, 1 } do
	local Place = Vector3.new(0, 70 + Row * 40, 0)
	local _, Free = Join("AnimationConstraint", Place, { IsKinematic = false, MaxForce = 1e6, MaxTorque = 1e6, LinearStrength = 0.02, AngularStrength = 0.02, LinearDamping = Damping, AngularDamping = Damping, Transform = CFrame.new(4, 0, 0) * CFrame.Angles(1, 0, 0) })
	local Farthest, Widest, Late = 0, 0, 0
	for Tick = 1, 180 do
		Simulate(0.01)
		Farthest = math.max(Farthest, Free.Position.X)
		Widest = math.max(Widest, math.deg((math.atan2(Free.CFrame.YVector.Z, Free.CFrame.YVector.Y))))
		if Tick > 100 then
			Late = math.max(Late, math.abs(Free.Position.X - 4))
		end
	end
	-- docs: https://create.roblox.com/docs/reference/engine/classes/AnimationConstraint#LinearDamping: "A value of 0 applies no linear damping, causing the constraint to oscillate."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/AnimationConstraint#AngularDamping: "A value of 0 applies no angular damping, causing the constraint to oscillate."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/AnimationConstraint#LinearDamping: "A value of 1 corresponds to critical damping, where the constraint reaches its target position as fast as possible without overshoot"
	print("Damping", Damping, "passes its position:", Farthest > 4.5, "its angle:", Widest > math.deg(1) + 5, "still moving after two seconds:", Late > 1)
end
