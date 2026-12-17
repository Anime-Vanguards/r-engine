-- parity: physics=on
-- RopeConstraint.Length and CurrentDistance: the attachments move freely nearer than that and never further apart. No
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
local Made, Free = Join("RopeConstraint", Vector3.new(0, 100, 0), { Length = 10, Restitution = 0 }, Vector3.new(6, 100, 0))
Free.AssemblyLinearVelocity = Vector3.new(-2, 0, 0)
Simulate(1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/RopeConstraint: "The attachments can move closer together than this length and both can freely rotate."
print("nearer at", Near(Free.AssemblyLinearVelocity.X, -2))
Free.AssemblyLinearVelocity = Vector3.new(8, 0, 0)
Simulate(2)
local Apart = (Made.Attachment1.WorldPosition - Made.Attachment0.WorldPosition).Magnitude
-- docs: https://create.roblox.com/docs/reference/engine/classes/RopeConstraint#Length: "The maximum distance apart the two Attachments can be. Measured in studs."
-- docs: https://create.roblox.com/docs/reference/engine/classes/RopeConstraint#CurrentDistance: "The current distance between the constraint's Attachments."
print("apart", Near(Apart, 10), "CurrentDistance reads it:", math.abs(Made.CurrentDistance - Apart) < 0.01)
