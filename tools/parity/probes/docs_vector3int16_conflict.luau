-- What Roblox's reference states of the constructor and vector / vector with a negative fraction (expected/docs_vector3int16_conflict.txt
-- names the page), kept apart from docs_vector3int16.luau: an older measurement kept by r-engine's tests disagrees, so
-- r-engine stays as it is until Studio is recorded.
-- members: Vector3int16.new, Vector3int16 / Vector3int16
local function V(X, Y, Z)
	return Vector3int16.new(X, Y, Z)
end
local function Show(Vector)
	return P.nums(Vector.X, Vector.Y, Vector.Z)
end
-- "Non-integer components are rounded down"
print("new-round-down-negative " .. Show(V(-2.5, -0.5, -7.1)))
-- vector / vector: "The results of the division are rounded down"
print("div-round-down " .. Show(V(7, -7, -9) / V(2, 2, 4)))
