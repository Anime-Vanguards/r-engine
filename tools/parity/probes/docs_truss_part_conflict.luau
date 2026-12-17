-- What Roblox's reference states of a TrussPart's odd size (expected/docs_truss_part_conflict.txt names the page), kept
-- apart from docs_truss_part.luau: an older measurement kept by r-engine's tests disagrees, so r-engine stays as it is
-- until Studio is recorded.
-- not counted (what the page states of the type, no one member's)
local Truss = Instance.new("TrussPart")
local function Check(Label, Size)
	Truss.Size = Size
	local S = Truss.Size
	print(Label .. " x-y " .. P.nums(S.X, S.Y) .. " even-n " .. tostring(S.Z % 2 == 0) .. " within-max " .. tostring(S.Z >= 2 and S.Z <= 512))
end
-- "must be 2*2*n studs where n is a multiple of 2 with a maximum of 512"
Check("size-odd", Vector3.new(2, 2, 7))
