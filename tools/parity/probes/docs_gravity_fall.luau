-- parity: physics=on
-- Workspace.Gravity: its default, a part's fall at it, and mass making no difference.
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
-- docs: https://create.roblox.com/docs/reference/engine/classes/Workspace#Gravity: "This value is measured in studs per second squared and by default is set to 196.2 studs/second2."
print("Gravity", string.format("%.4g", workspace.Gravity))
local Light, Heavy = Block(Vector3.new(0, 2000, 0)), Block(Vector3.new(20, 2000, 0), Vector3.new(6, 6, 6))
Heavy.CustomPhysicalProperties = PhysicalProperties.new(20, 0, 0)
Simulate(0.2)
local Before = { Light.AssemblyLinearVelocity.Y, Heavy.AssemblyLinearVelocity.Y }
local Time = Simulate(1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Workspace#Gravity: "Determines the acceleration due to gravity applied to falling BaseParts."
print("falls at", Near((Before[1] - Light.AssemblyLinearVelocity.Y) / Time, 196.2) == P.num(196.2), "a heavy one too", Near((Before[2] - Heavy.AssemblyLinearVelocity.Y) / Time, 196.2) == P.num(196.2))
workspace.Gravity = 50
Simulate(0.1)
local Speed = Light.AssemblyLinearVelocity.Y
Time = Simulate(0.5)
print("Gravity 50", Near((Speed - Light.AssemblyLinearVelocity.Y) / Time, 50))
