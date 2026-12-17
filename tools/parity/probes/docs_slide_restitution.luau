-- parity: physics=on
-- SlidingBallConstraint.Restitution: its range, and a block that reaches a limit stops at 0 and comes back at 1, on
-- PrismaticConstraint and CylindricalConstraint, the two that inherit SlidingBallConstraint's properties. No gravity.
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
for Index, Class in { "PrismaticConstraint", "CylindricalConstraint" } do
	for Row, Elasticity in { 0, 1 } do
		local _, Free = Join(Class, Vector3.new(0, 80 + Row * 20, Index * 40), { LimitsEnabled = true, LowerLimit = -100, UpperLimit = 3, Restitution = Elasticity })
		Free.AssemblyLinearVelocity = Vector3.new(10, 0, 0)
		Simulate(1)
		-- docs: https://create.roblox.com/docs/reference/engine/classes/SlidingBallConstraint#Restitution: "The elasticity of the constraint's Attachments when they reach the end of the range specified by UpperLimit and LowerLimit, assuming LimitsEnabled is set to true."
		print(Class, "Restitution", Elasticity, "leaves the limit at", Near(Free.AssemblyLinearVelocity.X, if Elasticity == 1 then -10 else 0))
	end
	local Range = Instance.new(Class)
	pcall(function()
		Range.Restitution = 5
	end)
	local High = Range.Restitution
	pcall(function()
		Range.Restitution = -5
	end)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/SlidingBallConstraint#Restitution: "The valid range is between 0–1."
	print(Class, "after 5 in range:", High >= 0 and High <= 1, "after -5 in range:", Range.Restitution >= 0 and Range.Restitution <= 1)
end
