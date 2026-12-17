-- parity: physics=on
-- RopeConstraint.WinchForce: a winch lifts a hanging block only with a force above its weight (mass 8, Gravity 100:
-- 800).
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
workspace.Gravity = 100
for Row, Force in { 400, 1600 } do
	local Made, Free = Join("RopeConstraint", Vector3.new(0, 100, Row * 40), { Length = 10 }, Vector3.new(0, 90, Row * 40))
	Simulate(1)
	local Before = Free.Position.Y
	Made.WinchForce, Made.WinchSpeed, Made.WinchTarget = Force, 5, 2
	Made.WinchEnabled = true
	Simulate(1)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/RopeConstraint#WinchForce: "The maximum force that the winch motor can apply."
	print("WinchForce", Force, if Free.Position.Y > Before + 1 then "lifts it" else "does not lift it")
end
