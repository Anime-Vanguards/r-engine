-- Vector2int16 as Roblox's reference states it: the constructor's zero defaults, non-integer components rounded down,
-- 32,768 overflowing to -32,768, the bounds -32,768 and 32,767, and the component-wise arithmetic: vector / vector
-- rounded down, vector / number rounded toward zero, vector * number commutative
-- members: Vector2int16.new, Vector2int16.X, Vector2int16.Y
-- members: Vector2int16 + Vector2int16, Vector2int16 - Vector2int16, Vector2int16 * Vector2int16, Vector2int16 / Vector2int16
-- members: Vector2int16 * number, Vector2int16 / number
local function V(X, Y)
	return Vector2int16.new(X, Y)
end
local function Show(Vector)
	return P.nums(Vector.X, Vector.Y)
end

-- x and y default to 0
print("new-defaults " .. Show(Vector2int16.new()))
print("new-one-arg " .. Show(Vector2int16.new(9)))
print("new " .. Show(V(1, 2)))
print("new-negative " .. Show(V(-300, -4)))
-- "Non-integer components are rounded down"
print("new-round-down " .. Show(V(2.7, 3.2)))
print("new-round-down-negative " .. Show(V(-2.5, -0.5)))
-- the bounds: -32,768 and 32,767
print("new-bounds " .. Show(V(-32768, 32767)))
-- "providing 32,768 ... overflows the 16-bit integer, and so the component is -32,768"
print("new-overflow " .. Show(V(32768, 0)))
print("new-overflow-y " .. Show(V(0, 32768)))
-- arithmetic, component by component
print("add " .. Show(V(1, 2) + V(30, -50)))
print("sub " .. Show(V(1, 2) - V(30, -50)))
print("mul " .. Show(V(3, -4) * V(5, 6)))
-- vector / vector: "The results of the division are rounded down"
print("div " .. Show(V(8, 9) / V(2, 3)))
print("div-round-down " .. Show(V(7, -7) / V(2, 2)))
print("div-round-down-2 " .. Show(V(-9, 10) / V(4, -4)))
-- vector * number: "This operation is commutative"
print("mul-number " .. Show(V(3, -4) * 5))
print("mul-number-commutes " .. Show(5 * V(3, -4)))
-- vector / number: "The results of the division are rounded toward zero"
print("div-number " .. Show(V(8, -6) / 2))
print("div-number-toward-zero " .. Show(V(7, -7) / 2))
print("div-number-toward-zero-2 " .. Show(V(-9, 10) / 4))
print("types " .. typeof(V(1, 2) + V(3, 4)) .. " " .. typeof(V(1, 2) * 2) .. " " .. typeof(V(1, 2) / V(1, 1)))
