-- The vector library as Roblox's reference states it (expected/docs_vector.txt names the page): the zero and one
-- constants, create's z defaulting to 0, the x/X, y/Y, z/Z fields, type "vector", magnitude's and normalize's formulas with
-- a zero vector's nan, cross's and dot's formulas, angle unsigned and its sign flipping with the axis, floor, ceil, abs and
-- sign per component, clamp per component and its error when a max is below a min, lerp's unclamped alpha, and max and
-- min over one or several vectors with nan in the first or a later vector
-- members: vector.zero, vector.one, vector.create, vector.magnitude, vector.normalize, vector.cross, vector.dot
-- members: vector.angle, vector.floor, vector.ceil, vector.abs, vector.sign, vector.clamp, vector.lerp, vector.max, vector.min
local V = vector.create
local function Show(Vector)
	return P.nums(Vector.x, Vector.y, Vector.z)
end
local Nan = 0 / 0

print("zero " .. Show(vector.zero))
print("one " .. Show(vector.one))
print("zero-equals-create " .. tostring(vector.zero == V(0, 0, 0)) .. " one " .. tostring(vector.one == V(1, 1, 1)))
-- z defaults to 0: vector.create(1, 2) is vector.create(1, 2, 0)
print("create-two " .. Show(V(1, 2)))
print("create " .. Show(V(1, 2, 3)))
print("create-equal " .. tostring(V(1, 2) == V(1, 2, 0)))
print("create-type " .. type(V(1, 2, 3)))
-- the fields x or X, y or Y, z or Z
local Fields = V(4, 5, 6)
print("fields-upper " .. P.nums(Fields.X, Fields.Y, Fields.Z))
-- math.sqrt(x^2 + y^2 + z^2)
print("magnitude " .. P.num(vector.magnitude(V(3, 4, 12))))
print("magnitude-zero " .. P.num(vector.magnitude(vector.zero)))
print("magnitude-negative " .. P.num(vector.magnitude(V(-2, -3, -6))))
-- vec / magnitude(vec); nan components for a zero vector
print("normalize " .. Show(vector.normalize(V(0, 0, 5))))
print("normalize-negative " .. Show(vector.normalize(V(-4, 0, 0))))
print("normalize-magnitude " .. string.format("%.5f", vector.magnitude(vector.normalize(V(1, 2, 3)))))
print("normalize-zero " .. Show(vector.normalize(vector.zero)))
-- (a.y*b.z - a.z*b.y, a.z*b.x - a.x*b.z, a.x*b.y - a.y*b.x)
print("cross " .. Show(vector.cross(V(1, 2, 3), V(4, 5, 6))))
print("cross-xy " .. Show(vector.cross(V(1, 0, 0), V(0, 1, 0))))
print("cross-yx " .. Show(vector.cross(V(0, 1, 0), V(1, 0, 0))))
print("cross-parallel " .. Show(vector.cross(V(1, 2, 3), V(2, 4, 6))))
-- a.x*b.x + a.y*b.y + a.z*b.z
print("dot " .. P.num(vector.dot(V(1, 2, 3), V(4, 5, 6))))
print("dot-perpendicular " .. P.num(vector.dot(V(1, 0, 0), V(0, 1, 0))))
print("dot-negative " .. P.num(vector.dot(V(1, 0, 0), V(-3, 0, 0))))
-- the angle in radians; an axis decides only its sign
print("angle-right " .. string.format("%.5f", vector.angle(V(2, 0, 0), V(0, 3, 0))))
print("angle-opposite " .. string.format("%.5f", vector.angle(V(1, 0, 0), V(-1, 0, 0))))
print("angle-same " .. string.format("%.5f", vector.angle(V(1, 0, 0), V(3, 0, 0))))
local WithAxis = vector.angle(V(1, 0, 0), V(0, 1, 0), V(0, 0, 1))
local WithFlipped = vector.angle(V(1, 0, 0), V(0, 1, 0), V(0, 0, -1))
print("angle-axis-size " .. string.format("%.5f", math.abs(WithAxis)) .. " " .. string.format("%.5f", math.abs(WithFlipped)))
print("angle-axis-flips-sign " .. tostring(WithAxis == -WithFlipped and WithAxis ~= 0))
-- math.floor, math.ceil, math.abs and math.sign of each component
print("floor " .. Show(vector.floor(V(-2.5, 5.25, 8.75))))
print("ceil " .. Show(vector.ceil(V(-2.5, 5.25, 8.75))))
print("abs " .. Show(vector.abs(V(-2, 4, -6))))
print("sign " .. Show(vector.sign(V(-2.5, 5.25, 0))))
-- each component between min's and max's; a max component below its min component raises an error
print("clamp " .. Show(vector.clamp(V(5, -5, 0.5), V(0, 0, 0), V(1, 1, 1))))
print("clamp-equal-bounds " .. Show(vector.clamp(V(5, -5, 0.5), V(2, 2, 2), V(2, 2, 2))))
print("clamp-max-below-min-raises " .. tostring(not pcall(vector.clamp, V(0, 0, 0), V(1, 0, 0), V(0, 1, 1))))
-- alpha 0 gives vec1, 1 gives vec2, and alpha is not limited to [0, 1]
print("lerp-0 " .. Show(vector.lerp(V(0, 0, 0), V(10, 20, 30), 0)))
print("lerp-half " .. Show(vector.lerp(V(0, 0, 0), V(10, 20, 30), 0.5)))
print("lerp-1 " .. Show(vector.lerp(V(2, 4, 6), V(10, 20, 30), 1)))
print("lerp-2 " .. Show(vector.lerp(V(0, 0, 0), V(10, 20, 30), 2)))
print("lerp-negative " .. Show(vector.lerp(V(0, 0, 0), V(10, 20, 30), -1)))
-- the maximum (minimum) of each component over every vector given, at least one
print("max " .. Show(vector.max(V(1, 5, -3), V(4, 2, -8), V(0, 0, 9))))
print("min " .. Show(vector.min(V(1, 5, -3), V(4, 2, -8), V(0, 0, 9))))
print("max-one " .. Show(vector.max(V(1, 2, 3))))
print("min-one " .. Show(vector.min(V(1, 2, 3))))
-- nan in the first vector gives nan; nan only in a later vector gives the valid number
print("max-nan-first " .. Show(vector.max(V(Nan, 1, 1), V(5, 0, 0))))
print("max-nan-later " .. Show(vector.max(V(5, 0, 0), V(Nan, 1, 1))))
print("min-nan-first " .. Show(vector.min(V(Nan, 1, 1), V(5, 0, 0))))
print("min-nan-later " .. Show(vector.min(V(5, 0, 0), V(Nan, 1, 1))))
