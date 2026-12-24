-- parity: physics=on project=fluid-forces
-- parity-page: physics group="Documented: aerodynamics"
-- Workspace.FluidForces at Enum.FluidForces.Experimental, set in the place because no script can set it: two alike flat plates fall side by side, and
-- only the one with EnableFluidForces on is held back by the air.
workspace.GlobalWind = Vector3.zero
local function Plate(X, Fluid)
	local Made = Instance.new("Part")
	Made.Size = Vector3.new(16, 0.4, 16)
	Made.CustomPhysicalProperties = PhysicalProperties.new(0.1, 0, 0)
	Made.CFrame = CFrame.new(X, 2000, 0)
	Made.CanCollide = false
	Made.EnableFluidForces = Fluid
	Made.Parent = workspace
	return Made
end
local With, Without, Other = Plate(0, true), Plate(100, false), Plate(200, false)
local Time = 0
while Time < 1 do
	Time += game:GetService("RunService").PostSimulation:Wait()
end
local Free = -workspace.Gravity * Time
local function Falls(Part)
	return math.abs(Part.AssemblyLinearVelocity.Y - Free) < 0.05 * math.abs(Free)
end
-- docs: https://create.roblox.com/docs/reference/engine/enums/FluidForces#Experimental: "Aerodynamic forces will be calculated on BaseParts with EnableFluidForces set to true."
print("EnableFluidForces true falls freely", Falls(With))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Workspace#FluidForces: "the physics engine computes aerodynamic forces on BaseParts whose EnableFluidForces property is true"
print("EnableFluidForces false falls freely", Falls(Without), Falls(Other))
