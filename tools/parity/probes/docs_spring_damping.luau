-- parity: physics=on
-- SpringConstraint.Damping: at 0 a spring swings on, and a higher value brings it to rest. No gravity.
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
for Row, Damping in { 0, 30 } do
	local Made = Join("SpringConstraint", Vector3.new(0, 100, Row * 40), { FreeLength = 8, Stiffness = 100, Damping = Damping }, Vector3.new(10, 100, Row * 40))
	Simulate(10)
	local Widest = 0
	for _ = 1, 150 do
		Simulate(0.01)
		Widest = math.max(Widest, math.abs(Made.CurrentLength - 8))
	end
	-- docs: https://create.roblox.com/docs/physics/constraints/spring: "A value of 0 allows the spring to oscillate endlessly, while higher values bring the spring to a rest more quickly."
	print("Damping", Damping, "after ten seconds", if Widest > 1 then "still swings" elseif Widest < 0.1 then "rests" else Widest)
end
