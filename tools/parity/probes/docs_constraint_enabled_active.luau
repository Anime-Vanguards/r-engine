-- parity: physics=on
-- Constraint.Enabled and Active: a constraint switched off holds nothing, and Active needs it on with both parts in the
-- Workspace. No gravity.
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
local Made, Free = Join("BallSocketConstraint", Vector3.new(0, 100, 0))
Simulate(0.1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Constraint#Active: "This property is true if the constraint and both of its parts are in the Workspace and the constraint's Constraint.Enabled property is true."
print("on", Made.Active)
Free.AssemblyLinearVelocity = Vector3.new(5, 0, 0)
Simulate(0.5)
print("held at", Near(Free.Position.X, 0))
Made.Enabled = false
Simulate(0.1)
print("off", Made.Active)
Free.AssemblyLinearVelocity = Vector3.new(5, 0, 0)
Simulate(1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Constraint#Enabled: "Toggles whether or not the constraint is enabled."
print("moves away:", Free.Position.X > 2)
Made.Enabled = true
Free.Parent = game:GetService("ReplicatedStorage")
print("a part outside the Workspace", Made.Active)
