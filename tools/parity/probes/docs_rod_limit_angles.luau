-- parity: physics=on
-- RodConstraint.LimitAngle0, LimitAngle1 and LimitsEnabled: the rod leans no further than each angle from its
-- attachment's axis, and freely without limits. No gravity.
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
for Row, Case in { { true, 30, 179 }, { true, 179, 30 }, { false, 30, 30 } } do
	-- (both attachments' X axes lie along the rod at the start)
	local Made, Free = Join("RodConstraint", Vector3.new(0, 100, Row * 60), { Length = 10, LimitsEnabled = Case[1], LimitAngle0 = Case[2], LimitAngle1 = Case[3] }, Vector3.new(10, 100, Row * 60))
	if Case[2] == 30 then
		Free.AssemblyLinearVelocity = Vector3.new(0, 10, 0)
	else
		Free.AssemblyAngularVelocity = Vector3.new(0, 0, 2)
	end
	local Widest0, Widest1 = 0, 0
	for _ = 1, 100 do
		Simulate(0.01)
		local Along = Made.Attachment1.WorldPosition - Made.Attachment0.WorldPosition
		local function Lean(Attachment)
			local Angle = math.deg(Attachment.WorldAxis:Angle(Along))
			return math.min(Angle, 180 - Angle)
		end
		Widest0, Widest1 = math.max(Widest0, Lean(Made.Attachment0)), math.max(Widest1, Lean(Made.Attachment1))
	end
	-- docs: https://create.roblox.com/docs/reference/engine/classes/RodConstraint#LimitAngle0: "This property determines the maximum angle between the rod and Attachment0 when LimitsEnabled is true."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/RodConstraint#LimitAngle1: "This property determines the maximum angle between the rod and Attachment1 when LimitsEnabled is true."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/RodConstraint#LimitsEnabled: "This property determines whether the LimitAngle0 and LimitAngle1 properties control the angles between the rod and the respective attachments."
	local Widest = if Case[2] == 30 then Widest0 else Widest1
	print("LimitsEnabled", Case[1], "at attachment", if Case[2] == 30 then 0 else 1, "reaches 25:", Widest > 25, "passes 30:", Widest > 31)
end
