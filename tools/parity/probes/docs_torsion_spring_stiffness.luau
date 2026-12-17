-- parity: physics=on
-- TorsionSpringConstraint.Stiffness and MaxTorque: more stiffness turns the axes together faster, and MaxTorque caps
-- it. Held by a hinge; no gravity, no damping. A cube 2 studs a side of mass 8 has a moment of inertia of 16/3 about
-- its centre, so a torque of 16 turns it at 3 radians/second² at most.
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
local function Spin(Row, Stiffness, MaxTorque)
	local Place = Vector3.new(0, 60 + Row * 20, 0)
	local Hinge, Free, Base = Join("HingeConstraint", Place, nil, CFrame.new(Place) * CFrame.Angles(math.rad(80), 0, 0))
	local Spring = Instance.new("TorsionSpringConstraint")
	Spring.Attachment0, Spring.Attachment1 = Hinge.Attachment0, Hinge.Attachment1
	Spring.Stiffness, Spring.Damping, Spring.MaxTorque = Stiffness, 0, MaxTorque
	Spring.Parent = Base
	local Time = Simulate(0.2)
	return Free.AssemblyAngularVelocity.Magnitude, Time
end
local Soft, Stiff = Spin(1, 20, 1e6), Spin(2, 80, 1e6)
-- docs: https://create.roblox.com/docs/reference/engine/classes/TorsionSpringConstraint#Stiffness: "higher stiffness results in a larger opposing torque, and smaller stiffness results in a smaller opposing torque."
print("20 turns:", Soft > 0, "80 turns faster:", Stiff > Soft * 2)
local Capped, Time = Spin(3, 1e4, 16)
-- docs: https://create.roblox.com/docs/reference/engine/classes/TorsionSpringConstraint#MaxTorque: "This property determines the maximum torque supported by the torsion spring."
print("capped turns:", Capped > 0, "no faster than 3:", Capped <= 3 * (Time + 1 / 60) * 1.02)
