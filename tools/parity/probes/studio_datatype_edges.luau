-- Datatype values Roblox's reference leaves open or states in two ways, for a Studio recording: Vector2int16 and
-- Vector3int16 rounding of negative fractions in the constructor and in division (the pages say "rounded down" for
-- the constructor and vector / vector and "toward zero" for vector / number), int16 overflow below -32,768, past
-- 65,535 and by addition, an int16 vector times a fraction, Vector2:Sign of 0, UDim's offset
-- rounding, Random seeds of -0.5 and -1.5 (the page says both "round it down" and "truncated toward zero"),
-- RotationCurveKey's unassigned tangents (the page says both "Defaults to 0" and "Returns nil"), CollisionGroup and
-- the instance lists of blank RaycastParams and OverlapParams, PhysicalProperties.new(material) for a few
-- materials, and the default weights of the three-number PhysicalProperties constructor
-- members: Vector2int16.new, Vector2int16 / Vector2int16, Vector2int16 / number, Vector2int16 * number
-- members: Vector2int16 + Vector2int16, Vector3int16.new
-- members: Vector3int16 / Vector3int16, Vector3int16 / number, Vector2:Sign, UDim.new, Random.new
-- members: RotationCurveKey.LeftTangent, RotationCurveKey.RightTangent, RaycastParams.CollisionGroup
-- members: RaycastParams.ExcludeInstances, RaycastParams.IncludeInstances, RaycastParams.FilterType
-- members: OverlapParams.CollisionGroup, OverlapParams.ExcludeInstances, OverlapParams.IncludeInstances
-- members: OverlapParams.Tolerance, PhysicalProperties.new, PhysicalProperties.FrictionWeight
-- members: PhysicalProperties.ElasticityWeight, PhysicalProperties.AcousticAbsorption
local function F(Value)
	return string.format("%.5f", Value)
end
local function Show2(Vector)
	return P.nums(Vector.X, Vector.Y)
end
local function Show3(Vector)
	return P.nums(Vector.X, Vector.Y, Vector.Z)
end

print("v2i16-new-negative-fraction " .. Show2(Vector2int16.new(-2.5, -0.5)))
print("v2i16-new-positive-fraction " .. Show2(Vector2int16.new(2.5, 0.5)))
print("v2i16-new-overflow-negative " .. Show2(Vector2int16.new(-32769, 65536)))
print("v2i16-div-vector-negative " .. Show2(Vector2int16.new(7, -7) / Vector2int16.new(2, 2)))
print("v2i16-div-number-negative " .. Show2(Vector2int16.new(7, -7) / 2))
print("v2i16-mul-number-fraction " .. Show2(Vector2int16.new(3, -3) * 1.5))
print("v2i16-add-overflow " .. Show2(Vector2int16.new(32767, -32768) + Vector2int16.new(1, -1)))
print("v3i16-new-negative-fraction " .. Show3(Vector3int16.new(-2.5, -0.5, -7.1)))
print("v3i16-div-vector-negative " .. Show3(Vector3int16.new(7, -7, -9) / Vector3int16.new(2, 2, 4)))
print("v3i16-div-number-negative " .. Show3(Vector3int16.new(7, -7, -9) / 2))
print("v2-sign-zero " .. Show2(Vector2.new(0, 0):Sign()))
print("udim-offset-fraction " .. P.num(UDim.new(0, 7.5).Offset) .. " " .. P.num(UDim.new(0, -7.5).Offset))
local function SameAs(SeedA, SeedB)
	local A, B = Random.new(SeedA), Random.new(SeedB)
	for _ = 1, 8 do
		if A:NextNumber() ~= B:NextNumber() then
			return false
		end
	end
	return true
end
print("random-seed-negative-half " .. tostring(SameAs(-0.5, 0)) .. " " .. tostring(SameAs(-0.5, -1)))
print("random-seed-negative-one-half " .. tostring(SameAs(-1.5, -1)) .. " " .. tostring(SameAs(-1.5, -2)))
print("random-seed-max " .. tostring(SameAs(9007199254740991, 0)))
local Rotation = RotationCurveKey.new(0, CFrame.identity)
print("rotation-key-tangents " .. tostring(Rotation.LeftTangent) .. " " .. tostring(Rotation.RightTangent))
local Raycast = RaycastParams.new()
print("raycast-blank " .. Raycast.CollisionGroup .. " " .. tostring(Raycast.ExcludeInstances) .. " " .. tostring(Raycast.IncludeInstances) .. " " .. Raycast.FilterType.Name .. " " .. tostring(Raycast.IgnoreWater) .. " " .. tostring(Raycast.RespectCanCollide) .. " " .. tostring(Raycast.BruteForceAllSlow))
local Overlap = OverlapParams.new()
print("overlap-blank " .. Overlap.CollisionGroup .. " " .. tostring(Overlap.ExcludeInstances) .. " " .. tostring(Overlap.IncludeInstances) .. " " .. Overlap.FilterType.Name .. " " .. F(Overlap.Tolerance) .. " " .. tostring(Overlap.RespectCanCollide) .. " " .. tostring(Overlap.BruteForceAllSlow))
for _, Material in { Enum.Material.Plastic, Enum.Material.Wood, Enum.Material.Ice, Enum.Material.Metal } do
	local Properties = PhysicalProperties.new(Material)
	print("material-" .. Material.Name .. " " .. F(Properties.Density) .. " " .. F(Properties.Friction) .. " " .. F(Properties.Elasticity) .. " " .. F(Properties.FrictionWeight) .. " " .. F(Properties.ElasticityWeight) .. " " .. F(Properties.AcousticAbsorption))
end
local Three = PhysicalProperties.new(1, 0.5, 0.5)
print("physical-three-defaults " .. F(Three.FrictionWeight) .. " " .. F(Three.ElasticityWeight) .. " " .. F(Three.AcousticAbsorption))
