-- parity: physics=on
-- BallSocketConstraint.LimitsEnabled and UpperAngle: the attachments tilt apart no further than the cone's angle, and
-- freely without limits. No gravity.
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
for Row, Enabled in { true, false } do
	local Made, Free = Join("BallSocketConstraint", Vector3.new(0, 80 + Row * 20, 0), { LimitsEnabled = Enabled, UpperAngle = 30, Restitution = 0 })
	Free.AssemblyAngularVelocity = Vector3.new(0, 0, 2)
	local Widest = 0
	for _ = 1, 100 do
		Simulate(0.01)
		Widest = math.max(Widest, math.deg(Made.Attachment0.WorldAxis:Angle(Made.Attachment1.WorldAxis)))
	end
	Simulate(1)
	-- (how far it swings past the limit before it is stopped depends on the steps taken; where it stops does not)
	local Stops = math.abs(math.deg(Made.Attachment0.WorldAxis:Angle(Made.Attachment1.WorldAxis)) - 30) < 2 and Free.AssemblyAngularVelocity.Magnitude < 0.05
	-- docs: https://create.roblox.com/docs/reference/engine/classes/BallSocketConstraint#LimitsEnabled: "When true, it enforces that its Attachment1 isn't rotated more than a set angle from its Attachment0."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/BallSocketConstraint#UpperAngle: "Sets the upper rotation limit of the BallSocketConstraint, as long as LimitsEnabled is true."
	print("LimitsEnabled", Enabled, "reaches 25:", Widest > 25, "stops within 2 of 30:", Stops)
end
