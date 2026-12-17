-- parity: physics=on
-- SpringConstraint.MaxForce caps the spring's pull: on a block of mass 8 a force of 16 speeds it up by 2 studs/second
-- each second at most. No gravity.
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
local _, Free = Join("SpringConstraint", Vector3.new(0, 100, 0), { FreeLength = 1, Stiffness = 1e4, Damping = 0, MaxForce = 16 }, Vector3.new(60, 100, 0))
Simulate(0.5)
local Before = Free.AssemblyLinearVelocity.X
local Time = Simulate(2)
local Pull = -(Free.AssemblyLinearVelocity.X - Before) / Time
-- docs: https://create.roblox.com/docs/reference/engine/classes/SpringConstraint#MaxForce: "The maximum force the SpringConstraint can apply on its Attachments."
print("pulls:", Pull > 0, "no harder than 2:", Pull <= 2.04)
