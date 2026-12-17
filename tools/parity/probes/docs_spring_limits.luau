-- parity: physics=on
-- SpringConstraint.LimitsEnabled, MinLength and MaxLength: its attachments stop at either length and stay there. No
-- gravity; the spring itself has no stiffness.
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
for Row, Case in { { true, 10 }, { true, -10 }, { false, 10 } } do
	local Made, Free = Join("SpringConstraint", Vector3.new(0, 100, Row * 60), { FreeLength = 10, Stiffness = 0, Damping = 0, LimitsEnabled = Case[1], MinLength = 6, MaxLength = 14 }, Vector3.new(10, 100, Row * 60))
	Free.AssemblyLinearVelocity = Vector3.new(Case[2], 0, 0)
	Simulate(1)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/SpringConstraint#LimitsEnabled: "If the constraint's Attachments reach these limits, they will simply stop moving apart from one another without restitution."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/SpringConstraint#MaxLength: "The maximum separation the SpringConstraint will allow if LimitsEnabled is true."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/SpringConstraint#MinLength: "The minimum separation the SpringConstraint will allow if LimitsEnabled is true."
	print("LimitsEnabled", Case[1], "moving at", Case[2], if Made.CurrentLength > 14.28 then "goes past" else Near(Made.CurrentLength, if Case[2] > 0 then 14 else 6))
end
