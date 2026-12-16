-- Vector3int16 as Roblox's reference states it: the constructor's zero defaults, non-integer components rounded down,
-- 32,768 overflowing to -32,768, the bounds -32,768 and 32,767, the component-wise arithmetic (vector / vector rounded
-- down, vector / number rounded toward zero, vector * number commutative), and Vector3.new reading a whole
-- Vector3int16 as 0 without an error
-- members: Vector3int16.new, Vector3int16.X, Vector3int16.Y, Vector3int16.Z
-- members: Vector3int16 + Vector3int16, Vector3int16 - Vector3int16, Vector3int16 * Vector3int16, Vector3int16 / Vector3int16
-- members: Vector3int16 * number, Vector3int16 / number
local function V(X, Y, Z)
	return Vector3int16.new(X, Y, Z)
end
local function Show(Vector)
	return P.nums(Vector.X, Vector.Y, Vector.Z)
end

-- x, y and z default to 0
print("new-defaults " .. Show(Vector3int16.new()))
print("new-one-arg " .. Show(Vector3int16.new(9)))
print("new " .. Show(V(1, 2, 3)))
print("new-negative " .. Show(V(-300, -4, -1000)))
-- "Non-integer components are rounded down"
print("new-round-down " .. Show(V(2.7, 3.2, 9.99)))
print("new-round-down-negative " .. Show(V(-2.5, -0.5, -7.1)))
-- the bounds: -32,768 and 32,767
print("new-bounds " .. Show(V(-32768, 32767, 0)))
-- "providing 32,768 ... the component will be -32,768"
print("new-overflow " .. Show(V(32768, 1, 32768)))
-- arithmetic, component by component
print("add " .. Show(V(1, 2, 3) + V(30, -50, 7)))
print("sub " .. Show(V(1, 2, 3) - V(30, -50, 7)))
print("mul " .. Show(V(3, -4, 2) * V(5, 6, -7)))
-- vector / vector: "The results of the division are rounded down"
print("div " .. Show(V(8, 9, 10) / V(2, 3, 5)))
print("div-round-down " .. Show(V(7, -7, -9) / V(2, 2, 4)))
-- vector * number: "This operation is commutative"
print("mul-number " .. Show(V(3, -4, 0) * 5))
print("mul-number-commutes " .. Show(5 * V(3, -4, 0)))
-- vector / number: "The results of the division are rounded toward zero"
print("div-number " .. Show(V(8, -6, 4) / 2))
print("div-number-toward-zero " .. Show(V(7, -7, -9) / 2))
print("types " .. typeof(V(1, 2, 3) - V(3, 4, 5)) .. " " .. typeof(V(1, 2, 3) / 2) .. " " .. typeof(V(1, 2, 3) * V(1, 1, 1)))
-- the page's conversion, component by component
local Int16 = Vector3int16.new(1, 2, 3)
local Converted = Vector3.new(Int16.X, Int16.Y, Int16.Z)
print("to-vector3 " .. P.nums(Converted.X, Converted.Y, Converted.Z))
-- "the constructor interprets a Vector3int16 as a 0 within its parameters without producing an error"
local Ok, Whole = pcall(Vector3.new, Int16)
print("vector3-from-whole " .. tostring(Ok) .. " " .. (if Ok then P.nums(Whole.X, Whole.Y, Whole.Z) else ""))
