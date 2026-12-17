-- parity: physics=on
-- AnimationConstraint.MaxForce and MaxTorque cap what it does: a force of 16 speeds mass 8 up by 2 studs/second² at
-- most, a torque of 16 a moment of inertia of 16/3 by 3 radians/second². No gravity.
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
local _, Free = Join("AnimationConstraint", Vector3.new(0, 100, 0), { IsKinematic = false, MaxForce = 16, AngularStrength = 0, Transform = CFrame.new(300, 400, 0) })
local _, Turned = Join("AnimationConstraint", Vector3.new(0, 100, 900), { IsKinematic = false, MaxTorque = 16, LinearStrength = 0, Transform = CFrame.Angles(0, 3, 0) })
local Time = Simulate(0.4)
local Speed, Spin = Free.AssemblyLinearVelocity.Magnitude, Turned.AssemblyAngularVelocity.Magnitude
-- docs: https://create.roblox.com/docs/reference/engine/classes/AnimationConstraint#MaxForce: "Maximum force magnitude the constraint can apply to achieve its goal."
print("MaxForce 16 moves it:", Speed > 0, "at most 2 a second:", Speed <= 2 * (Time + 1 / 60) * 1.02)
-- docs: https://create.roblox.com/docs/reference/engine/classes/AnimationConstraint#MaxTorque: "Maximum torque the constraint can use to reach its goal."
print("MaxTorque 16 turns it:", Spin > 0, "at most 3 a second:", Spin <= 3 * (Time + 1 / 60) * 1.02)
