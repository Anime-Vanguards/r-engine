-- parity: physics=on
-- A PlaneConstraint holds Attachment1 on the plane through Attachment0 whose normal is its X axis, free to move along
-- it and to turn; Attachment1's own orientation does not matter. No gravity.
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
for Row, Turn in { CFrame.identity, CFrame.Angles(0.4, 0.8, 0.2) } do
	local Place = Vector3.new(0, 100, Row * 60)
	local _, Free = Join("PlaneConstraint", Place, nil, CFrame.new(Place) * Turn)
	Free.AssemblyLinearVelocity = Vector3.new(6, 4, 3)
	Free.AssemblyAngularVelocity = Vector3.new(1, 2, 0)
	Simulate(1)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/PlaneConstraint: "moves its Attachment0 and Attachment1 into a position/orientation along a plane whose normal vector is the primary axis of Attachment0."
	print("off the plane by", Near(Free.Position.X, 0))
	-- docs: https://create.roblox.com/docs/reference/engine/classes/PlaneConstraint: "Both parent assemblies remain free to translate and rotate unless otherwise constrained."
	print("moves at", Near(Free.AssemblyLinearVelocity.Y, 4), Near(Free.AssemblyLinearVelocity.Z, 3), "turns:", Free.AssemblyAngularVelocity.Magnitude > 1)
end
