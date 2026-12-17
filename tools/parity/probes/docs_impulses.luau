-- parity: physics=on
-- BasePart:ApplyImpulse, ApplyImpulseAtPosition and ApplyAngularImpulse: an impulse changes velocity by impulse over
-- mass (mass 8), off the centre it also turns the assembly. No gravity.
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
local A, B, C, D = Block(Vector3.new(0, 100, 0)), Block(Vector3.new(20, 100, 0)), Block(Vector3.new(40, 100, 0)), Block(Vector3.new(60, 100, 0))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#ApplyImpulse: "This function applies an instant force impulse to this part's assembly."
A:ApplyImpulse(Vector3.new(80, 0, 0))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#ApplyImpulseAtPosition: "If the position is not at the assembly's center of mass, the impulse will cause a positional and rotational movement."
B:ApplyImpulseAtPosition(Vector3.new(80, 0, 0), B.Position)
C:ApplyImpulseAtPosition(Vector3.new(80, 0, 0), C.Position + Vector3.yAxis)
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#ApplyAngularImpulse: "Applies an instant angular force impulse to this part's assembly, causing the assembly to spin."
D:ApplyAngularImpulse(Vector3.new(0, 16, 0))
Simulate(0.1)
print("ApplyImpulse", Near(A.AssemblyLinearVelocity.X, 10), "spins:", A.AssemblyAngularVelocity.Magnitude > 0.01)
print("at the centre", Near(B.AssemblyLinearVelocity.X, 10), "spins:", B.AssemblyAngularVelocity.Magnitude > 0.01)
print("above it", Near(C.AssemblyLinearVelocity.X, 10), "spins:", C.AssemblyAngularVelocity.Z < -1)
-- (a moment of inertia of 16/3: 16 of angular impulse is 3 radians/second)
print("ApplyAngularImpulse", Near(D.AssemblyAngularVelocity.Y, 3), "moves:", D.AssemblyLinearVelocity.Magnitude > 0.01)
