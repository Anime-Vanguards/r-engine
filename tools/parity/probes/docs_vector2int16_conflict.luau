-- What Roblox's reference states of the constructor and vector / vector with a negative fraction (expected/docs_vector2int16_conflict.txt
-- names the page), kept apart from docs_vector2int16.luau: an older measurement kept by r-engine's tests disagrees, so
-- r-engine stays as it is until Studio is recorded.
-- members: Vector2int16.new, Vector2int16 / Vector2int16
local function V(X, Y)
	return Vector2int16.new(X, Y)
end
local function Show(Vector)
	return P.nums(Vector.X, Vector.Y)
end
-- "Non-integer components are rounded down"
print("new-round-down-negative " .. Show(V(-2.5, -0.5)))
-- vector / vector: "The results of the division are rounded down"
print("div-round-down " .. Show(V(7, -7) / V(2, 2)))
print("div-round-down-2 " .. Show(V(-9, 10) / V(4, -4)))
