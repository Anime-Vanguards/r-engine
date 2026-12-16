-- PhysicalProperties constructors and the ranges the reference clamps each argument to: density [0.0001, 100],
-- friction [0, 2], elasticity [0, 1], the two weights [0, 100], acoustic absorption [0, 1].
local function G(Value)
	return string.format("%.4g", Value)
end
local function Show(Label, Props)
	print(Label, G(Props.Density), G(Props.Friction), G(Props.Elasticity), G(Props.FrictionWeight), G(Props.ElasticityWeight))
end

-- docs: https://create.roblox.com/docs/reference/engine/datatypes/PhysicalProperties#new: "Returns a PhysicalProperties container, with the specified density, friction, and elasticity."
local Three = PhysicalProperties.new(3, 1.5, 0.25)
print("3-arg in range:", G(Three.Density), G(Three.Friction), G(Three.Elasticity))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/PhysicalProperties#new: "Creates a PhysicalProperties container with the specified density, friction, elasticity, weight of friction, and weight of elasticity."
Show("5-arg in range:", PhysicalProperties.new(3, 1.5, 0.25, 7, 9))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/PhysicalProperties#new: "clamped to the range [0.0001, 100]" / "clamped to [0, 2]" / "clamped to [0, 1]" / "clamped to [0, 100]"
Show("5-arg above range:", PhysicalProperties.new(1000, 5, 3, 500, 700))
Show("5-arg below range:", PhysicalProperties.new(-5, -1, -1, -3, -4))
local Six = PhysicalProperties.new(3, 1.5, 0.25, 7, 9, 0.5)
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/PhysicalProperties#new: "How much sound energy the surface absorbs during acoustic simulation, clamped to [0, 1]."
print("6-arg absorption 0.5:", G(Six.AcousticAbsorption))
print("6-arg absorption 2:", G(PhysicalProperties.new(3, 1.5, 0.25, 7, 9, 2).AcousticAbsorption))
print("6-arg absorption -1:", G(PhysicalProperties.new(3, 1.5, 0.25, 7, 9, -1).AcousticAbsorption))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/PhysicalProperties#new: "clamped to the range [0.0001, 100]"
local Low = PhysicalProperties.new(0, 0.5, 0.5)
print("3-arg density 0:", G(Low.Density), Low.Density > 0)
