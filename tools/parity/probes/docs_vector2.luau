-- Vector2 as Roblox's reference states it (expected/docs_vector2.txt names the pages): the constructor's defaults,
-- the constants, the examples given for Abs, Ceil, Floor and Sign, Magnitude's formula, a zero vector's NaN Unit,
-- Cross's scalar formula and sign, Angle's ranges and sign, Dot's formula, Lerp's unclamped alpha, FuzzyEq's
-- per-component epsilon, Max and Min over several vectors, the component-wise arithmetic, and Vector2.new reading a
-- whole Vector2int16 as 0 without an error (the Vector2int16 page)
-- members: Vector2.new, Vector2.zero, Vector2.one, Vector2.xAxis, Vector2.yAxis, Vector2.X, Vector2.Y
-- members: Vector2.Magnitude, Vector2.Unit, Vector2:Cross, Vector2:Abs, Vector2:Ceil, Vector2:Floor, Vector2:Sign
-- members: Vector2:Angle, Vector2:Dot, Vector2:Lerp, Vector2:Max, Vector2:Min, Vector2:FuzzyEq
-- members: Vector2 + Vector2, Vector2 - Vector2, Vector2 * Vector2, Vector2 / Vector2, Vector2 * number, Vector2 / number
local function V(X, Y)
	return Vector2.new(X, Y)
end
local function Show(Vector)
	return P.nums(Vector.X, Vector.Y)
end

-- x and y default to 0
print("new-defaults " .. Show(Vector2.new()))
print("new-one-arg " .. Show(Vector2.new(7)))
print("new " .. Show(V(1, 2)))
print("new-negative " .. Show(V(-3.5, -0.25)))
print("zero " .. Show(Vector2.zero) .. " magnitude " .. P.num(Vector2.zero.Magnitude))
print("one " .. Show(Vector2.one))
print("x-axis " .. Show(Vector2.xAxis))
print("y-axis " .. Show(Vector2.yAxis))
-- "This property is read-only"
local Fixed = V(1, 2)
print("x-read-only " .. tostring(not pcall(function()
	(Fixed :: any).X = 5
end)) .. " " .. Show(Fixed))
-- math.sqrt(X^2 + Y^2)
print("magnitude " .. P.num(V(3, 4).Magnitude))
print("magnitude-negative " .. P.num(V(-5, 12).Magnitude))
print("unit " .. Show(V(0, 5).Unit))
print("unit-negative " .. Show(V(-8, 0).Unit))
print("unit-length " .. string.format("%.5f", V(3, 4).Unit.Magnitude))
-- "If the vector has zero magnitude the result is undefined (contains nan values)"
print("unit-zero " .. Show(Vector2.zero.Unit))
-- "(-2, 4) returns (2, 4)"; Ceil and Floor of (-2.6, 5.1): (-2, 6) and (-3, 5); Sign of (-2.6, 5.1): (-1, 1)
print("abs " .. Show(V(-2, 4):Abs()))
print("ceil " .. Show(V(-2.6, 5.1):Ceil()))
print("floor " .. Show(V(-2.6, 5.1):Floor()))
print("sign " .. Show(V(-2.6, 5.1):Sign()))
print("sign-zero " .. Show(V(0, -7):Sign()))
-- self.X * other.Y - self.Y * other.X: positive counter-clockwise, negative clockwise, zero parallel
print("cross-xy " .. P.num(Vector2.xAxis:Cross(Vector2.yAxis)))
print("cross-yx " .. P.num(Vector2.yAxis:Cross(Vector2.xAxis)))
print("cross " .. P.num(V(2, 3):Cross(V(4, 5))))
print("cross-parallel " .. P.num(V(1, 2):Cross(V(2, 4))))
print("cross-type " .. type(V(1, 2):Cross(V(3, 4))))
-- [0, pi] by default; with isSigned, negative clockwise (Cross's sense of clockwise), in [-pi, pi]
print("angle-right " .. string.format("%.5f", V(2, 0):Angle(V(0, 3))))
print("angle-clockwise-unsigned " .. string.format("%.5f", Vector2.xAxis:Angle(-Vector2.yAxis)))
print("angle-opposite " .. string.format("%.5f", Vector2.xAxis:Angle(-Vector2.xAxis)))
print("angle-same " .. string.format("%.5f", V(1, 1):Angle(V(2, 2))))
print("angle-signed-ccw " .. string.format("%.5f", Vector2.xAxis:Angle(Vector2.yAxis, true)))
print("angle-signed-cw " .. string.format("%.5f", Vector2.xAxis:Angle(-Vector2.yAxis, true)))
print("angle-signed-false " .. string.format("%.5f", Vector2.xAxis:Angle(-Vector2.yAxis, false)))
-- self.X * v.X + self.Y * v.Y
print("dot " .. P.num(V(1, 2):Dot(V(3, 4))))
print("dot-perpendicular " .. P.num(Vector2.xAxis:Dot(Vector2.yAxis)))
print("dot-opposite " .. P.num(V(2, 0):Dot(V(-3, 0))))
-- self + (v - self) * alpha, not clamped to [0, 1]
print("lerp-0 " .. Show(V(0, 0):Lerp(V(10, 20), 0)))
print("lerp-half " .. Show(V(0, 0):Lerp(V(10, 20), 0.5)))
print("lerp-1 " .. Show(V(0, 0):Lerp(V(10, 20), 1)))
print("lerp-2 " .. Show(V(0, 0):Lerp(V(10, 20), 2)))
print("lerp-negative " .. Show(V(0, 0):Lerp(V(10, 20), -1)))
print("lerp-offset " .. Show(V(2, 4):Lerp(V(6, -4), 0.25)))
-- each component the highest (lowest) among this vector and all the others
print("max " .. Show(V(1, 5):Max(V(4, 2), V(0, 9))))
print("min " .. Show(V(1, 5):Min(V(4, 2), V(0, -9))))
print("max-one " .. Show(V(-1, 3):Max(V(2, -3))))
print("min-one " .. Show(V(-1, 3):Min(V(2, -3))))
-- both differences must be <= epsilon, 1e-5 by default
print("fuzzy-equal " .. tostring(V(1, 2):FuzzyEq(V(1, 2))))
print("fuzzy-far " .. tostring(V(1, 2):FuzzyEq(V(1, 2.5))))
print("fuzzy-at-epsilon " .. tostring(V(1, 2):FuzzyEq(V(1, 2.0625), 0.0625)))
print("fuzzy-past-epsilon " .. tostring(V(1, 2):FuzzyEq(V(1, 2.125), 0.0625)))
print("fuzzy-one-component " .. tostring(V(1, 2):FuzzyEq(V(1.125, 2), 0.0625)))
-- arithmetic, component by component
print("add " .. Show(V(1, 2) + V(3, 5)))
print("sub " .. Show(V(1, 2) - V(3, 5)))
print("mul " .. Show(V(2, 3) * V(4, -5)))
print("div " .. Show(V(8, 6) / V(2, 4)))
print("mul-number " .. Show(V(1, -2) * 3))
print("div-number " .. Show(V(2, 5) / 4))
print("add-type " .. typeof(V(1, 2) + V(3, 4)))
-- the Vector2int16 page: "the constructor interprets a Vector2int16 as a 0 within its parameters without producing an error"
local Ok, FromInt16 = pcall(Vector2.new, Vector2int16.new(1, 2))
print("new-from-vector2int16 " .. tostring(Ok) .. " " .. (if Ok then Show(FromInt16) else ""))
local Int16 = Vector2int16.new(1, 2)
print("new-from-vector2int16-components " .. Show(Vector2.new(Int16.X, Int16.Y)))
