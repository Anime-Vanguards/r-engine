-- PhysicalProperties as Roblox's reference states it: the three-, five- and six-number constructors keeping values
-- inside their ranges, each value clamped to its stated range (density [0.0001, 100], friction [0, 2], elasticity
-- [0, 1], weights [0, 100], acoustic absorption [0, 1]), and the material constructor's type
-- members: PhysicalProperties.new, PhysicalProperties.Density, PhysicalProperties.Friction, PhysicalProperties.Elasticity
-- members: PhysicalProperties.FrictionWeight, PhysicalProperties.ElasticityWeight, PhysicalProperties.AcousticAbsorption
local function F(Value)
	return string.format("%.5f", Value)
end
local function Base(Properties)
	return F(Properties.Density) .. " " .. F(Properties.Friction) .. " " .. F(Properties.Elasticity)
end
local function Weights(Properties)
	return F(Properties.FrictionWeight) .. " " .. F(Properties.ElasticityWeight)
end

-- density, friction, elasticity as given inside their ranges
print("new-3 " .. Base(PhysicalProperties.new(2, 0.5, 0.25)))
print("new-5 " .. Base(PhysicalProperties.new(4, 1.5, 0.75, 3, 8)) .. " " .. Weights(PhysicalProperties.new(4, 1.5, 0.75, 3, 8)))
local Six = PhysicalProperties.new(4, 1.5, 0.75, 3, 8, 0.5)
print("new-6 " .. Base(Six) .. " " .. Weights(Six) .. " " .. F(Six.AcousticAbsorption))
-- the ends of each range are kept
print("new-range-low " .. Base(PhysicalProperties.new(0.0001, 0, 0)))
print("new-range-high " .. Base(PhysicalProperties.new(100, 2, 1)))
local Ends = PhysicalProperties.new(1, 1, 0.5, 0, 100, 1)
print("weights-ends " .. Weights(Ends) .. " " .. F(Ends.AcousticAbsorption))
-- "values outside this range will be clamped"
print("clamp-high " .. Base(PhysicalProperties.new(200, 3, 2)))
print("clamp-low " .. Base(PhysicalProperties.new(-5, -1, -0.5)))
print("clamp-density-zero " .. F(PhysicalProperties.new(0, 1, 0.5).Density))
local High = PhysicalProperties.new(1, 1, 0.5, 250, 101, 4)
print("clamp-weights-high " .. Weights(High) .. " " .. F(High.AcousticAbsorption))
local Low = PhysicalProperties.new(1, 1, 0.5, -1, -20, -0.5)
print("clamp-weights-low " .. Weights(Low) .. " " .. F(Low.AcousticAbsorption))
-- the material constructor returns a PhysicalProperties container
local Material = PhysicalProperties.new(Enum.Material.Plastic)
print("material-type " .. typeof(Material))
print("material-in-range " .. tostring(
	Material.Density >= 0.0001 and Material.Density <= 100
		and Material.Friction >= 0 and Material.Friction <= 2
		and Material.Elasticity >= 0 and Material.Elasticity <= 1
))
