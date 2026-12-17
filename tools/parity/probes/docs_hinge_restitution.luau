-- parity: physics=on
-- HingeConstraint.Restitution: at 0 a block stops at the end of its range, above 0 it bounces back. No gravity.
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
	local _, Free = Join("HingeConstraint", Vector3.new(0, 80 + Row * 20, 0), { LimitsEnabled = true, LowerAngle = -179, UpperAngle = 30, Restitution = Elasticity })
	Free.AssemblyAngularVelocity = Vector3.new(2, 0, 0)
	local Way = 1
	for _ = 1, 60 do
		Simulate(0.01)
		if Free.AssemblyAngularVelocity.X < -0.5 then
			Way = -1
		end
	end
	-- docs: https://create.roblox.com/docs/reference/engine/classes/HingeConstraint#LimitsEnabled: "If Restitution is greater than 0 then the attachments will bounce when they hit the ends of the limited range."
	print("Restitution", Elasticity, if Way == -1 then "bounces" else "stops")
end
