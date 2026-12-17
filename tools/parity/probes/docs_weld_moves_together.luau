-- parity: physics=on
-- A WeldConstraint keeps two free parts in the same place and orientation to each other: an impulse on one moves both
-- the same amount, even apart. No gravity.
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
local A, B = Block(Vector3.new(0, 100, 0)), Block(Vector3.new(9, 102, 1))
local Weld = Instance.new("WeldConstraint")
Weld.Part0, Weld.Part1 = A, B
Weld.Parent = A
local Before = A.CFrame:ToObjectSpace(B.CFrame)
A:ApplyImpulse(Vector3.new(160, 0, 0))
A:ApplyAngularImpulse(Vector3.new(0, 900, 0))
Simulate(1)
local After = A.CFrame:ToObjectSpace(B.CFrame)
-- docs: https://create.roblox.com/docs/reference/engine/classes/WeldConstraint: "connects two BaseParts and ensures they stay in the same relative position/orientation to each other, meaning that if one part moves, the other moves the same amount. Even if the two parts are not touching, they can be welded together."
print("moved:", (A.Position - Vector3.new(0, 100, 0)).Magnitude > 1, "turned:", A.AssemblyAngularVelocity.Magnitude > 0.1)
print("offset changed by", Near((After.Position - Before.Position).Magnitude, 0))
-- (two parts of mass 8 each: 160 / 16)
print("one assembly moving at", Near(B.AssemblyLinearVelocity.Magnitude, 10))
