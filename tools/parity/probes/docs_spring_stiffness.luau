-- parity: physics=on
-- SpringConstraint.Stiffness: a stiffer spring pulls harder, so the block it holds swings through faster. No gravity,
-- no damping.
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
local Speeds = {}
for Row, Strength in { 25, 500 } do
	local _, Free = Join("SpringConstraint", Vector3.new(0, 100, Row * 40), { FreeLength = 6, Stiffness = Strength, Damping = 0 }, Vector3.new(10, 100, Row * 40))
	Simulate(0.1)
	Speeds[Row] = -Free.AssemblyLinearVelocity.X
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/SpringConstraint#Stiffness: "The higher this value the more force will be applied when the attachments are separated a different length than the FreeLength."
print("25 pulls:", Speeds[1] > 0, "500 pulls harder:", Speeds[2] > Speeds[1] * 2)
