-- parity: physics=on
-- SpringConstraint.FreeLength and CurrentLength: a spring pulls attachments further apart than it together, pushes
-- nearer ones apart, and comes to rest at it. No gravity.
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
for Row, Start in { 14, 4 } do
	local Made, Free = Join("SpringConstraint", Vector3.new(0, 100, Row * 40), { FreeLength = 9, Stiffness = 200, Damping = 40 }, Vector3.new(Start, 100, Row * 40))
	Simulate(0.1)
	-- docs: https://create.roblox.com/docs/physics/constraints/spring: "If the attachments are further apart than the free length, they are forced together; if the attachments are closer together than the free length, they are forced apart."
	print("from", Start, if Free.AssemblyLinearVelocity.X < 0 then "together" else "apart")
	Simulate(6)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/SpringConstraint#FreeLength: "Natural resting length of the spring."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/SpringConstraint#CurrentLength: "The current distance between the constraint's Attachments."
	print("rests at", Near(Made.CurrentLength, 9))
end
