-- parity: physics=on
-- RodConstraint.Length and CurrentDistance: the attachments stay that far apart however the block moves, and turn
-- freely. No gravity.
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
local Made, Free = Join("RodConstraint", Vector3.new(0, 100, 0), { Length = 10 }, Vector3.new(10, 100, 0))
Free.AssemblyLinearVelocity = Vector3.new(0, 6, 8)
Free.AssemblyAngularVelocity = Vector3.new(0, 3, 0)
for _ = 1, 3 do
	Simulate(0.5)
	local Apart = (Made.Attachment1.WorldPosition - Made.Attachment0.WorldPosition).Magnitude
	-- docs: https://create.roblox.com/docs/reference/engine/classes/RodConstraint#Length: "The distance apart at which the constraint attempts to keep its Attachments. Measured in studs."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/RodConstraint#CurrentDistance: "The current distance between the constraint's Attachments."
	print("apart", Near(Apart, 10), "CurrentDistance reads it:", math.abs(Made.CurrentDistance - Apart) < 0.01, "moved:", (Free.Position - Vector3.new(10, 100, 0)).Magnitude > 1)
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/RodConstraint: "By default, both attachments can rotate freely, although you can enable limits to restrict rotational tilt."
print("turns:", Free.AssemblyAngularVelocity.Magnitude > 1)
