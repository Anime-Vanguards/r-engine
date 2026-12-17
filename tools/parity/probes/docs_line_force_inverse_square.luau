-- parity: physics=on
-- LineForce.InverseSquareLaw divides the force by the distance squared (Magnitude 800 at 10 studs is 8: 1 stud/second²
-- on mass 8), and MaxForce caps it. No gravity.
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
-- a free block (2 studs a side, density 1: mass 8) with Attachment0 at its centre, or Offset from it; Attachment1 at Second's centre
local function Drive(Class, Position, Properties, Second, Offset)
	local Body = Block(Position)
	local Made = Instance.new(Class)
	Made.Attachment0 = Point(Body, Offset)
	if Second then
		Made.Attachment1 = Point(Second)
	end
	for Name, Value in Properties or {} do
		Made[Name] = Value
	end
	Made.Parent = Body
	return Made, Body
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
local function Start(Row, Distance, MaxForce)
	local Other = Block(Vector3.new(Distance, 100, Row * 60), nil, true)
	local _, Body = Drive("LineForce", Vector3.new(0, 100, Row * 60), { Magnitude = 800, InverseSquareLaw = true, MaxForce = MaxForce }, Other)
	local Time = Simulate(0.3)
	return Body.AssemblyLinearVelocity.X / Time
end
local Far, Farther = Start(1, 10, 1e6), Start(2, 20, 1e6)
-- docs: https://create.roblox.com/docs/reference/engine/classes/LineForce#InverseSquareLaw: "When true, the force magnitude is multiplied by the inverse square of the distance."
print("10 studs", Near(Far, 1), "20 studs", Near(Farther, 0.25), "nearer pulls harder:", Far > Farther * 3)
-- docs: https://create.roblox.com/docs/reference/engine/classes/LineForce#MaxForce: "The maximum absolute force that can be applied."
local Capped = Start(3, 4, 16)
print("capped:", Capped > 0, "at most 2:", Capped <= 2.14)
