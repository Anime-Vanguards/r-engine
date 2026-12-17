-- parity: physics=on
-- BallSocketConstraint.Restitution: at 0 a block stops at UpperAngle, at 1 it comes back. No gravity.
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
for Row, Elasticity in { 0, 1 } do
	local _, Free = Join("BallSocketConstraint", Vector3.new(0, 80 + Row * 20, 0), { LimitsEnabled = true, UpperAngle = 30, Restitution = Elasticity })
	Free.AssemblyAngularVelocity = Vector3.new(0, 0, 2)
	local Back = false
	for _ = 1, 60 do
		Simulate(0.01)
		Back = Back or Free.AssemblyAngularVelocity.Z < -0.5
	end
	-- docs: https://create.roblox.com/docs/reference/engine/classes/BallSocketConstraint#Restitution: "How elastic Attachments connected by a BallSocketConstraint will be when they reach the end of the range specified by UpperAngle when LimitsEnabled is true."
	print("Restitution", Elasticity, if Back then "comes back" else "stops")
end
