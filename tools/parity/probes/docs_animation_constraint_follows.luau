-- parity: physics=on
-- An AnimationConstraint with IsKinematic false brings its part to Transform with forces, and Strength 0 applies none.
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
-- the documented number when Value is within a tenth, or 2 %, of it, else Value itself
local function Near(Value, Documented)
	return if math.abs(Value - Documented) <= math.max(0.1, math.abs(Documented) * 0.02) then P.num(Documented) else P.num(Value)
end
workspace.Gravity = 0
local Target = CFrame.new(3, 2, 0) * CFrame.Angles(0, 0.6, 0)
local Made, Free = Join("AnimationConstraint", Vector3.new(0, 100, 0), { IsKinematic = false, MaxForce = 1e6, MaxTorque = 1e6, Transform = Target })
local None, Still = Join("AnimationConstraint", Vector3.new(0, 130, 0), { IsKinematic = false, LinearStrength = 0, AngularStrength = 0, Transform = Target })
Simulate(1)
local Miss = Made.Attachment0.WorldCFrame * Target
-- docs: https://create.roblox.com/docs/reference/engine/classes/AnimationConstraint#IsKinematic: "When false, the connected parts follow the trajectory using forces and torques limited by MaxForce and MaxTorque."
-- docs: https://create.roblox.com/docs/reference/engine/classes/AnimationConstraint#AngularStrength: "Controls how rigidly the constraint enforces the rotational part of its target Transform."
-- docs: https://create.roblox.com/docs/reference/engine/classes/AnimationConstraint#LinearStrength: "Controls how rigidly the constraint enforces the translational part of its target Transform."
print("off by", Near((Free.Position - Miss.Position).Magnitude, 0), "turned off by", Near(math.deg(select(2, Free.CFrame.Rotation:ToObjectSpace(Miss.Rotation):ToAxisAngle())), 0))
-- docs: https://create.roblox.com/docs/reference/engine/classes/AnimationConstraint#AngularStrength: "A value of 0 applies no torque."
-- docs: https://create.roblox.com/docs/reference/engine/classes/AnimationConstraint#LinearStrength: "A value of 0 applies no force."
print("Strength 0 stays at", Near((Still.Position - Vector3.new(0, 130, 0)).Magnitude, 0), "turned", Near(math.deg(select(2, Still.CFrame:ToAxisAngle())), 0))
