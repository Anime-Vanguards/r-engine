-- Vector3 as Roblox's reference states it (expected/docs_vector3.txt names the page): the constructors' defaults, the
-- constants, the examples given for Abs, Ceil, Floor and Sign, Magnitude's formula, a zero vector's NaN Unit, Lerp's
-- unclamped alpha, Cross's right-hand rule, Angle's ranges and Dot's formula, Max and Min over several vectors, and the
-- component-wise arithmetic
-- members: Vector3.new, Vector3.FromNormalId, Vector3.FromAxis, Vector3.zero, Vector3.one, Vector3.xAxis, Vector3.yAxis, Vector3.zAxis
-- members: Vector3.X, Vector3.Y, Vector3.Z, Vector3.Magnitude, Vector3.Unit, Vector3:Abs, Vector3:Ceil, Vector3:Floor, Vector3:Sign
-- members: Vector3:Cross, Vector3:Angle, Vector3:Dot, Vector3:FuzzyEq, Vector3:Lerp, Vector3:Max, Vector3:Min
-- members: Vector3 + Vector3, Vector3 - Vector3, Vector3 * Vector3, Vector3 / Vector3, Vector3 // Vector3, Vector3 * number, Vector3 / number, Vector3 // number
local function V(X, Y, Z)
	return Vector3.new(X, Y, Z)
end
local function Show(Vector)
	return P.nums(Vector.X, Vector.Y, Vector.Z)
end

-- the constructor's three components default to 0
print("new-defaults " .. Show(Vector3.new()))
print("new-one-arg " .. Show(Vector3.new(7)))
print("new " .. Show(V(1, 2, 3)))
-- "Enum.NormalId.Top returns (0, 1, 0) and Enum.NormalId.Front returns (0, 0, -1)"
print("normal-top " .. Show(Vector3.FromNormalId(Enum.NormalId.Top)))
print("normal-front " .. Show(Vector3.FromNormalId(Enum.NormalId.Front)))
-- a unit vector for each axis
print("axis-x " .. Show(Vector3.FromAxis(Enum.Axis.X)))
print("axis-y " .. Show(Vector3.FromAxis(Enum.Axis.Y)))
print("axis-z " .. Show(Vector3.FromAxis(Enum.Axis.Z)))
print("zero " .. Show(Vector3.zero) .. " magnitude " .. P.num(Vector3.zero.Magnitude))
print("one " .. Show(Vector3.one))
print("x-axis " .. Show(Vector3.xAxis))
print("y-axis " .. Show(Vector3.yAxis))
print("z-axis " .. Show(Vector3.zAxis))
-- math.sqrt(X^2 + Y^2 + Z^2)
print("magnitude " .. P.num(V(3, 4, 12).Magnitude))
print("unit " .. Show(V(0, 0, 5).Unit))
-- "If the vector has a magnitude of 0 ... the resulting Unit vector will have NaN components"
print("unit-zero " .. Show(Vector3.zero.Unit))
-- "(-2, 4, -6) returns (2, 4, 6)"; Ceil and Floor of (-2.6, 5.1, 8.8): (-2, 6, 9) and (-3, 5, 8); Sign of (-2.6, 5.1, 0): (-1, 1, 0)
print("abs " .. Show(V(-2, 4, -6):Abs()))
print("ceil " .. Show(V(-2.6, 5.1, 8.8):Ceil()))
print("floor " .. Show(V(-2.6, 5.1, 8.8):Floor()))
print("sign " .. Show(V(-2.6, 5.1, 0):Sign()))
-- the right-hand rule: X cross Y is Z, Y cross X is -Z; parallel vectors give the zero vector
print("cross-xy " .. Show(Vector3.xAxis:Cross(Vector3.yAxis)))
print("cross-yx " .. Show(Vector3.yAxis:Cross(Vector3.xAxis)))
print("cross-parallel " .. Show(V(1, 2, 3):Cross(V(2, 4, 6))))
-- unsigned in [0, pi] without an axis (inputs need not be unit vectors); signed by the right-hand rule with one
print("angle-right " .. string.format("%.5f", V(2, 0, 0):Angle(V(0, 3, 0))))
print("angle-opposite " .. string.format("%.5f", Vector3.xAxis:Angle(-Vector3.xAxis)))
print("angle-same " .. string.format("%.5f", V(1, 1, 0):Angle(V(2, 2, 0))))
print("angle-axis-positive " .. string.format("%.5f", Vector3.xAxis:Angle(Vector3.yAxis, Vector3.zAxis)))
print("angle-axis-negative " .. string.format("%.5f", Vector3.xAxis:Angle(Vector3.yAxis, -Vector3.zAxis)))
-- self.X * other.X + self.Y * other.Y + self.Z * other.Z
print("dot " .. P.num(V(1, 2, 3):Dot(V(4, 5, 6))))
print("dot-perpendicular " .. P.num(Vector3.xAxis:Dot(Vector3.yAxis)))
print("dot-opposite " .. P.num(Vector3.xAxis:Dot(-Vector3.xAxis)))
-- approximately equal within epsilon, 1e-5 by default
print("fuzzy-equal " .. tostring(V(1, 2, 3):FuzzyEq(V(1, 2, 3))))
print("fuzzy-far " .. tostring(V(1, 2, 3):FuzzyEq(V(1, 2, 4))))
print("fuzzy-wide " .. tostring(V(1, 2, 3):FuzzyEq(V(1, 2, 3.5), 1)))
-- alpha 0 returns self, 1 the goal, and alpha is not limited to [0, 1]
print("lerp-0 " .. Show(V(0, 0, 0):Lerp(V(10, 20, 30), 0)))
print("lerp-half " .. Show(V(0, 0, 0):Lerp(V(10, 20, 30), 0.5)))
print("lerp-1 " .. Show(V(0, 0, 0):Lerp(V(10, 20, 30), 1)))
print("lerp-2 " .. Show(V(0, 0, 0):Lerp(V(10, 20, 30), 2)))
print("lerp-negative " .. Show(V(0, 0, 0):Lerp(V(10, 20, 30), -1)))
-- each component the highest (lowest) among this vector and all the others
print("max " .. Show(V(1, 5, -3):Max(V(4, 2, -8), V(0, 0, 9))))
print("min " .. Show(V(1, 5, -3):Min(V(4, 2, -8), V(0, 0, 9))))
-- arithmetic, component by component
print("add " .. Show(V(1, 2, 3) + V(4, 5, 6)))
print("sub " .. Show(V(1, 2, 3) - V(4, 5, 6)))
print("mul " .. Show(V(1, 2, 3) * V(4, 5, 6)))
print("div " .. Show(V(8, 6, 3) / V(2, 4, 6)))
print("idiv " .. Show(V(7, -7, 9) // V(2, 2, 4)))
print("mul-number " .. Show(V(1, 2, 3) * 2))
print("div-number " .. Show(V(2, 4, 6) / 4))
print("idiv-number " .. Show(V(7, -7, 9) // 2))
