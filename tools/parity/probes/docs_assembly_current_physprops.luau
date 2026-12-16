-- CurrentPhysicalProperties follows the part's CustomPhysicalProperties when set and its material's defaults (the
-- materials guide's table) when not, and Mass follows the density in effect. A fresh 1x1x1 part, outside the Workspace.
local function G(Value)
	return string.format("%.4g", Value)
end
local function Show(Label, Props)
	print(Label, G(Props.Density), G(Props.Elasticity), G(Props.ElasticityWeight), G(Props.Friction), G(Props.FrictionWeight))
end
local Part = Instance.new("Part")
Part.Size = Vector3.new(1, 1, 1)

-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CurrentPhysicalProperties: "Default physical properties of the part's material"
-- docs: https://create.roblox.com/docs/parts/materials#default-physical-properties: "Wood 0.35 0.2 1 0.48 1"
Part.Material = Enum.Material.Wood
Show("Wood current:", Part.CurrentPhysicalProperties)
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#Mass: "the product of a part's volume and density"
print("Wood Mass:", G(Part.Mass))

-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CurrentPhysicalProperties: "Custom physical properties of the part" (highest priority)
Part.CustomPhysicalProperties = PhysicalProperties.new(3, 1.5, 0.25, 7, 9)
Show("custom current:", Part.CurrentPhysicalProperties)
print("custom Mass:", G(Part.Mass))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CustomPhysicalProperties: "If disabled, these physical properties are determined by the Material of the part."
Part.Material = Enum.Material.Metal
Show("custom kept on material change:", Part.CurrentPhysicalProperties)
Part.CustomPhysicalProperties = nil
Show("Metal current:", Part.CurrentPhysicalProperties)
print("Metal Mass:", G(Part.Mass))
Part.Material = Enum.Material.Ice
Show("Ice current:", Part.CurrentPhysicalProperties)

Part:Destroy()
