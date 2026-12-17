-- parity: physics=on
-- Torque.Torque and RelativeTo: a constant torque about the frame's axis, from the centre of mass. A cube 2 studs a
-- side of mass 8 has a moment of inertia of 16/3, so a torque of 8 spins it up by 1.5 radians/second². Attachment0 is
-- turned 90 degrees about Z. No gravity.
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
workspace.Gravity = 0
for Row, RelativeTo in { Enum.ActuatorRelativeTo.World, Enum.ActuatorRelativeTo.Attachment0 } do
	local _, Body = Drive("Torque", Vector3.new(0, 100, Row * 60), { Torque = Vector3.new(8, 0, 0), RelativeTo = RelativeTo }, nil, CFrame.Angles(0, 0, math.pi / 2))
	local Time = Simulate(0.5)
	local Spin = Body.AssemblyAngularVelocity / Time
	local Along = if RelativeTo == Enum.ActuatorRelativeTo.World then Spin.X else Spin.Y
	-- docs: https://create.roblox.com/docs/reference/engine/classes/Torque: "applies constant torque to an assembly from its center of mass."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/Torque#RelativeTo: "The CFrame in which the torque is expressed."
	print(RelativeTo.Name, "about its axis:", Along > 1.35 and Along < 1.6, "only:", math.abs(Spin.Magnitude - Along) < 0.02, "stays in place:", (Body.Position - Vector3.new(0, 100, Row * 60)).Magnitude < 0.01)
end
