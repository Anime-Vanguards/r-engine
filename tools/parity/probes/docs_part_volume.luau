-- A part's mass and physical properties by its shape and material variant as Roblox's reference states them
-- (expected/docs_part_volume.txt names the pages): "The volume of a part is determined by its BasePart.Size and its Part.Shape",
-- a sphere, box, cylinder, wedge or corner wedge of that size, and Mass is its volume times its density; a MaterialVariant found
-- by the part's MaterialVariant name and Material gives its CustomPhysicalProperties, or while they are not set its base
-- material's, and a part's own come first (the variant keeps the base material it is made with: BaseMaterial is for plugins to
-- write)
-- members: Part.Shape, BasePart.MaterialVariant, MaterialVariant.CustomPhysicalProperties
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Part = Instance.new("Part")
Part.Anchored = true
Part.Size = Vector3.new(4, 4, 4)
Part.CustomPhysicalProperties = PhysicalProperties.new(2, 0.3, 0.5)
Part.Parent = workspace
for _, Shape in { "Block", "Ball", "Cylinder", "Wedge", "CornerWedge" } do
	Show("mass-" .. Shape, function()
		Part.Shape = Enum.PartType[Shape]
		return string.format("%.2f", Part.Mass)
	end)
end
Part.Shape = Enum.PartType.Block

local Variant = Instance.new("MaterialVariant")
Variant.Name = "DocsHeavy"
Variant.Parent = game:GetService("MaterialService")
Part.Material = Variant.BaseMaterial
local function Density()
	local Now = Part.CurrentPhysicalProperties
	return P.f32s(Now.Density, Now.Friction, Now.Elasticity)
end
-- "an unmodified variant inherits its base material's physical properties"
Show("variant-unset", function()
	Part.CustomPhysicalProperties = nil
	Part.MaterialVariant = "DocsHeavy"
	local Base, Now = PhysicalProperties.new(Variant.BaseMaterial), Part.CurrentPhysicalProperties
	return Base.Density == Now.Density and Base.Friction == Now.Friction and Base.Elasticity == Now.Elasticity
end)
Show("variant-set", function()
	Variant.CustomPhysicalProperties = PhysicalProperties.new(5, 0.25, 0.75)
	return `{Density()} mass {string.format("%.2f", Part.Mass)}`
end)
-- "searches the MaterialVariant instance with the specified MaterialVariant name and BasePart.Material type"
Show("variant-other-material", function()
	Part.Material = Enum.Material.Wood
	local Now = Part.CurrentPhysicalProperties.Density == PhysicalProperties.new(Enum.Material.Wood).Density
	Part.Material = Variant.BaseMaterial
	return Now
end)
Show("part-first", function()
	Part.CustomPhysicalProperties = PhysicalProperties.new(1, 0.5, 0.25)
	return Density()
end)
