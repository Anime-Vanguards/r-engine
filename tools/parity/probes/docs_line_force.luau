-- parity: physics=on
-- LineForce.Magnitude: a force along the line from Attachment0 to Attachment1 (a positive one towards it), and
-- ReactionForceEnabled, the opposite one on the other block. No gravity.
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
-- how fast Body speeds up over a second, in studs/second², and how fast it spins up, in radians/second²
local function Rate(Body)
	Simulate(0.1)
	local Linear, Angular = Body.AssemblyLinearVelocity, Body.AssemblyAngularVelocity
	local Time = Simulate(1)
	return (Body.AssemblyLinearVelocity - Linear) / Time, (Body.AssemblyAngularVelocity - Angular) / Time
end
-- the documented number when Value is within a tenth, or 2 %, of it, else Value itself
local function Near(Value, Documented)
	return if math.abs(Value - Documented) <= math.max(0.1, math.abs(Documented) * 0.02) then P.num(Documented) else P.num(Value)
end
workspace.Gravity = 0
for Row, Reaction in { false, true } do
	local Other = Block(Vector3.new(60, 180, Row * 60))
	local _, Body = Drive("LineForce", Vector3.new(0, 100, Row * 60), { Magnitude = 40, ReactionForceEnabled = Reaction }, Other)
	local Speed = Rate(Body)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/LineForce: "applies a force along the theoretical line connecting its two Attachments."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/LineForce#Magnitude: "The magnitude of the force."
	print("towards the other", Near(Speed.X, 3), Near(Speed.Y, 4), Near(Speed.Z, 0))
	-- docs: https://create.roblox.com/docs/reference/engine/classes/LineForce#ReactionForceEnabled: "Enables a reaction force (equal an opposite) to be applied to the parent of Attachment1."
	print("ReactionForceEnabled", Reaction, "the other moves:", Other.AssemblyLinearVelocity.Magnitude > 0.5, "the opposite way:", Other.AssemblyLinearVelocity:Dot(Body.AssemblyLinearVelocity) < -0.5)
end
