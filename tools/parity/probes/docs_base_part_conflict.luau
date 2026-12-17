-- What Roblox's reference states of a TrussPart's ResizeableFaces (expected/docs_base_part_conflict.txt names the
-- page), kept apart from docs_base_part.luau: an older measurement kept by r-engine's tests disagrees, so r-engine
-- stays as it is until Studio is recorded.
-- members: BasePart.ResizeableFaces
local function CountFaces(Faces)
	local Count = 0
	for _, Name in { "Top", "Bottom", "Left", "Right", "Back", "Front" } do
		if Faces[Name] then
			Count += 1
		end
	end
	return Count
end
local Truss = Instance.new("TrussPart")
-- ResizeableFaces: TrussPart "set to only two faces"
print("resizeablefaces-truss-count " .. CountFaces(Truss.ResizeableFaces))
