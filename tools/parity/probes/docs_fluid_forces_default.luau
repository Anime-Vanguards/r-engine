-- parity: physics=on
-- Workspace.FluidForces Default: a broad, light plate with EnableFluidForces falls at gravity, as no aerodynamic force
-- acts on it, whatever the wind.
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
-- docs: https://create.roblox.com/docs/environment/global-wind: "you can edit it directly in Studio, or set it through scripting."
workspace.GlobalWind = Vector3.new(80, 0, 0)
print("GlobalWind", workspace.GlobalWind)
-- (FluidForces, which Studio alone sets, is as a new place has it: Enum.FluidForces.Default)
local Plate = Block(Vector3.new(0, 1500, 0), Vector3.new(40, 1, 40))
Plate.CustomPhysicalProperties = PhysicalProperties.new(0.01, 0, 0)
Plate.EnableFluidForces = true
Simulate(0.2)
local Before = Plate.AssemblyLinearVelocity
local Time = Simulate(1)
local Change = (Plate.AssemblyLinearVelocity - Before) / Time
-- docs: https://create.roblox.com/docs/reference/engine/enums/FluidForces#Default: "Aerodynamic forces will not be calculated on any BaseParts."
print("falls at gravity:", math.abs(-Change.Y - workspace.Gravity) < 4, "sideways", Near(Change.X, 0))
