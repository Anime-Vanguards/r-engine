-- parity: physics=on
-- BallSocketConstraint.TwistLimitsEnabled, TwistLowerAngle and TwistUpperAngle: a block twisting about the X axis stops
-- within its range, and twists on without it. No gravity.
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
for Row, Case in { { true, 1 }, { true, -1 }, { false, 1 } } do
	local Made, Free = Join("BallSocketConstraint", Vector3.new(0, 60 + Row * 20, 0), { LimitsEnabled = true, UpperAngle = 45, TwistLimitsEnabled = Case[1], TwistLowerAngle = -40, TwistUpperAngle = 40, Restitution = 0 })
	Free.AssemblyAngularVelocity = Vector3.new(Case[2], 0, 0)
	local Widest = 0
	for _ = 1, 100 do
		Simulate(0.01)
		-- docs: https://create.roblox.com/docs/reference/engine/classes/BallSocketConstraint#TwistLimitsEnabled: "The twist angle is defined as the angle between the Y axis of Attachment1 and the Y axis of Attachment0."
		Widest = math.max(Widest, math.deg(Made.Attachment0.WorldSecondaryAxis:Angle(Made.Attachment1.WorldSecondaryAxis)))
	end
	-- docs: https://create.roblox.com/docs/reference/engine/classes/BallSocketConstraint#TwistLowerAngle: "Sets the lower twist rotation limit of the BallSocketConstraint, as long as TwistLimitsEnabled is true."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/BallSocketConstraint#TwistUpperAngle: "Sets the upper twist rotation limit of the BallSocketConstraint, as long as TwistLimitsEnabled is true."
	print("TwistLimitsEnabled", Case[1], "twisting at", Case[2], "reaches 35:", Widest > 35, "passes 40:", Widest > 41)
end
