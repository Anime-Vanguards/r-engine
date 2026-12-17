-- parity: physics=on
-- HingeConstraint.LimitsEnabled, LowerAngle and UpperAngle: a spinning block stops at the end of its range, and spins
-- on without limits. No gravity.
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
local Both = {}
for Row, Spin in { 5, -5 } do
	local Made, Free = Join("HingeConstraint", Vector3.new(0, 80 + Row * 20, 0), { LimitsEnabled = true, LowerAngle = -20, UpperAngle = 70, Restitution = 0 })
	Free.AssemblyAngularVelocity = Vector3.new(Spin, 0, 0)
	Simulate(2)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/HingeConstraint#LimitsEnabled: "If the Attachment reach the end of the limited range of rotation then they will stop rotating."
	print("stopped", Near(Free.AssemblyAngularVelocity.Magnitude, 0))
	Both[Row] = Made.CurrentAngle
end
table.sort(Both)
-- docs: https://create.roblox.com/docs/reference/engine/classes/HingeConstraint#LowerAngle: "The minimum rotation angle the HingeConstraint will allow if LimitsEnabled is true. Measured in degrees."
print("lowest", if math.abs(Both[1] + 20) <= 1.5 then -20 else Both[1])
-- docs: https://create.roblox.com/docs/reference/engine/classes/HingeConstraint#UpperAngle: "The maximum rotation angle the HingeConstraint will allow if LimitsEnabled is true. Measured in degrees."
print("highest", if math.abs(Both[2] - 70) <= 1.5 then 70 else Both[2])
local _, Unlimited = Join("HingeConstraint", Vector3.new(0, 140, 0), { LimitsEnabled = false, LowerAngle = -20, UpperAngle = 70 })
Unlimited.AssemblyAngularVelocity = Vector3.new(5, 0, 0)
Simulate(2)
-- docs: https://create.roblox.com/docs/reference/engine/classes/HingeConstraint#LimitsEnabled: "Sets whether the HingeConstraint will limit the range of rotation."
print("without limits still turns:", Unlimited.AssemblyAngularVelocity.Magnitude > 2)
