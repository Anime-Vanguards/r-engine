-- PhysicalProperties.new(material) for every material in the materials guide's default physical properties table:
-- Density, Elasticity, ElasticityWeight, Friction, FrictionWeight, to the table's four significant digits.
local function G(Value)
	return string.format("%.4g", Value)
end
local Names = {
	"Asphalt", "Basalt", "Brick", "Cardboard", "Carpet", "CeramicTiles", "ClayRoofTiles", "Cobblestone", "Concrete",
	"CorrodedMetal", "CrackedLava", "DiamondPlate", "Fabric", "Foil", "ForceField", "Glacier", "Glass", "Granite", "Grass",
	"Ground", "Ice", "LeafyGrass", "Leather", "Limestone", "Marble", "Metal", "Mud", "Neon", "Pavement", "Pebble",
	"Plaster", "Plastic", "Rock", "RoofShingles", "Rubber", "Salt", "Sand", "Sandstone", "SmoothPlastic", "Slate", "Snow",
	"Wood", "WoodPlanks",
}
for _, Name in Names do
	local Ok, Props = pcall(PhysicalProperties.new, Enum.Material[Name])
	-- docs: https://create.roblox.com/docs/parts/materials#default-physical-properties: "The following table lists each material's default physical properties"
	if Ok then
		print(Name, G(Props.Density), G(Props.Elasticity), G(Props.ElasticityWeight), G(Props.Friction), G(Props.FrictionWeight))
	else
		print(Name, "error")
	end
end
