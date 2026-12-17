-- parity: physics=on
-- WeldConstraint.Enabled: the same pair moves together only while it is on. No gravity.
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
workspace.Gravity = 0
for Row, Enabled in { true, false } do
	local A, B = Block(Vector3.new(0, 100, Row * 40)), Block(Vector3.new(3, 100, Row * 40))
	local Weld = Instance.new("WeldConstraint")
	Weld.Part0, Weld.Part1 = A, B
	Weld.Enabled = Enabled
	Weld.Parent = A
	A.AssemblyLinearVelocity = Vector3.new(0, 5, 0)
	Simulate(1)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/WeldConstraint#Enabled: "When this property is set to true, if the constraint's WeldConstraint.Part0 and WeldConstraint.Part1 properties are set, then the constraint will ensure that its two connected parts will be locked together."
	print("Enabled", Enabled, "B moves with A:", (B.Position - A.Position - Vector3.new(3, 0, 0)).Magnitude < 0.1)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/WeldConstraint#Active: "True if the WeldConstraint is currently active in the world."
	print("Active", Weld.Active)
end
