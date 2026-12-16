-- Ray as Roblox's reference states it: the constructor's zero defaults, Origin and Direction as given, Unit's
-- normalized direction, ClosestPoint's projection (the origin when the point falls behind it) and Distance to it
-- members: Ray.new, Ray.Origin, Ray.Direction, Ray.Unit, Ray:ClosestPoint, Ray:Distance
local function Show(Vector)
	return P.nums(Vector.X, Vector.Y, Vector.Z)
end

-- Origin and Direction default to Vector3.zero
local Empty = Ray.new()
print("new-defaults " .. Show(Empty.Origin) .. " " .. Show(Empty.Direction))
local Given = Ray.new(Vector3.new(1, 2, 3), Vector3.new(0, 0, 5))
print("origin " .. Show(Given.Origin))
-- "Does not need to be a unit vector": kept as given
print("direction " .. Show(Given.Direction))
-- "the direction has a magnitude of 1"
print("unit-origin " .. Show(Given.Unit.Origin))
print("unit-direction " .. Show(Given.Unit.Direction))
print("unit-type " .. typeof(Given.Unit))
print("unit-magnitude " .. string.format("%.5f", Ray.new(Vector3.zero, Vector3.new(3, 4, 12)).Unit.Direction.Magnitude))

-- a unit ray along X from the origin
local Along = Ray.new(Vector3.zero, Vector3.xAxis)
print("closest " .. Show(Along:ClosestPoint(Vector3.new(5, 3, 0))))
print("closest-on-ray " .. Show(Along:ClosestPoint(Vector3.new(2, 0, 0))))
-- "or the ray origin if the projection falls behind it"
print("closest-behind " .. Show(Along:ClosestPoint(Vector3.new(-5, 3, 0))))
local Offset = Ray.new(Vector3.new(1, 1, 1), Vector3.yAxis)
print("closest-offset " .. Show(Offset:ClosestPoint(Vector3.new(4, 6, 5))))
print("closest-offset-behind " .. Show(Offset:ClosestPoint(Vector3.new(4, -6, 5))))
-- the distance from the point to ClosestPoint(point)
print("distance " .. P.num(Along:Distance(Vector3.new(5, 3, 0))))
print("distance-on-ray " .. P.num(Along:Distance(Vector3.new(7, 0, 0))))
print("distance-behind " .. P.num(Along:Distance(Vector3.new(-3, 4, 0))))
print("distance-offset " .. P.num(Offset:Distance(Vector3.new(4, 6, 5))))
