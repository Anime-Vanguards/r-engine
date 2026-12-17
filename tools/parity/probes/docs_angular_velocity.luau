-- parity: physics=on
-- AngularVelocity drives an assembly to its AngularVelocity with at most MaxTorque, its vector read in RelativeTo's
-- frame. No gravity.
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
local function Show(Name, Body, Documented)
	local Spin = Body.AssemblyAngularVelocity
	print(Name, Near(Spin.X, Documented.X), Near(Spin.Y, Documented.Y), Near(Spin.Z, Documented.Z))
end
local _, World = Drive("AngularVelocity", Vector3.new(0, 100, 0), { AngularVelocity = Vector3.new(0, 4, 0), MaxTorque = 1e6 })
local Turned = Block(CFrame.new(0, 60, 0) * CFrame.Angles(0, 0, math.pi / 2), nil, true)
local _, Relative = Drive("AngularVelocity", Vector3.new(0, 130, 0), { AngularVelocity = Vector3.new(4, 0, 0), MaxTorque = 1e6, RelativeTo = Enum.ActuatorRelativeTo.Attachment1 }, Turned)
local _, Weak = Drive("AngularVelocity", Vector3.new(0, 160, 0), { AngularVelocity = Vector3.new(0, 4, 0), MaxTorque = 0 })
Simulate(1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/AngularVelocity: "applies torque on an assembly to maintain a constant angular velocity."
-- docs: https://create.roblox.com/docs/reference/engine/classes/AngularVelocity#RelativeTo: "If set to World, the angular velocity vector is used as is."
Show("World", World, Vector3.new(0, 4, 0))
-- docs: https://create.roblox.com/docs/reference/engine/classes/AngularVelocity#RelativeTo: "If set to Attachment1, the angular velocity is transformed by the CFrame of the assigned attachment."
Show("Attachment1", Relative, Vector3.new(0, 4, 0))
-- docs: https://create.roblox.com/docs/reference/engine/classes/AngularVelocity#MaxTorque: "Magnitude of the maximum torque the constraint can apply."
Show("MaxTorque 0", Weak, Vector3.zero)
