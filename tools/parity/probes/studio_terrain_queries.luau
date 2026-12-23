-- parity: capture=hand
-- parity-page: physics group="Terrain queries"
-- What the overlap queries and the Region3 queries say of smooth terrain: only IsRegion3Empty and IsRegion3EmptyWithIgnoreList see its
-- cells, by the cell, and GetPartsInPart refuses the Terrain itself. Captured by hand: a Script in ServerScriptService of an empty
-- place, in a Studio play test.
-- members: WorldRoot:GetPartBoundsInBox, WorldRoot:GetPartBoundsInRadius, WorldRoot:GetPartsInPart, WorldRoot:FindPartsInRegion3, WorldRoot:IsRegion3Empty, WorldRoot:IsRegion3EmptyWithIgnoreList
local Terrain = workspace.Terrain
local V, M = Vector3.new, Enum.Material
local function Names(Parts)
	local Read = {}
	for Index, Part in Parts do
		Read[Index] = Part.Name
	end
	return `\{{table.concat(Read, " ")}}`
end
local function Empty(Low, High, ...)
	return workspace:IsRegion3Empty(Region3.new(Low, High), ...)
end
Terrain:Clear()
print("air", Empty(V(33, 1, 33), V(35, 3, 35)))
Terrain:FillBlock(CFrame.new(32, 2, 32), V(64, 4, 64), M.Grass)
print("at once", Empty(V(33, 1, 33), V(35, 3, 35)))
Terrain:FillBlock(CFrame.new(132, 2, 32), V(64, 4, 64), M.Water)
Terrain:WriteVoxels(Region3.new(V(240, 0, 0), V(244, 4, 4)), 4, { { { M.Grass } } }, { { { 0.1 } } })
local Block = Instance.new("Part")
Block.Name, Block.Anchored, Block.Size, Block.Position, Block.Parent = "Block", true, V(4, 4, 4), V(50, 4, 50), workspace
task.wait(1)
local Only = OverlapParams.new()
Only.FilterType, Only.FilterDescendantsInstances = Enum.RaycastFilterType.Include, { Terrain }
for _, Case in { { "in the ground", V(34, 2, 34) }, { "in water", V(134, 2, 34) }, { "at the block", V(50, 4, 50) } } do
	local Key, At = Case[1], Case[2]
	local Region = Region3.new(At - V(1, 1, 1), At + V(1, 1, 1))
	print(Key, "box", Names(workspace:GetPartBoundsInBox(CFrame.new(At), V(3, 3, 3))), Names(workspace:GetPartBoundsInBox(CFrame.new(At), V(3, 3, 3), Only)))
	print(Key, "radius", Names(workspace:GetPartBoundsInRadius(At, 3)), Names(workspace:GetPartBoundsInRadius(At, 3, Only)))
	print(Key, "region", Names(workspace:FindPartsInRegion3(Region)), Names(workspace:FindPartsInRegion3WithIgnoreList(Region, {})), Names(workspace:FindPartsInRegion3WithWhiteList(Region, { Terrain })))
	print(Key, "empty", workspace:IsRegion3Empty(Region), workspace:IsRegion3Empty(Region, Terrain), workspace:IsRegion3Empty(Region, workspace), workspace:IsRegion3EmptyWithIgnoreList(Region, { Terrain, Block }))
end
print("in part", Names(workspace:GetPartsInPart(Block)), Names(workspace:GetPartsInPart(Block, Only)))
print("in Terrain", P.try(function() return workspace:GetPartsInPart(Terrain) end))
-- where a region leaves the cells
for _, Y in { 3, 3.99, 4, 4.5, 6 } do
	print("above", Y, Empty(V(33, Y, 33), V(35, Y + 1, 35)), "over water", Empty(V(133, Y, 33), V(135, Y + 1, 35)))
end
for _, Y in { 0.5, 0, -1 } do
	print("below", Y, Empty(V(33, Y - 1, 33), V(35, Y, 35)))
end
for _, X in { 63.5, 64, 65 } do
	print("beside", X, Empty(V(X, 1, 33), V(X + 1, 2, 35)))
end
print("a faint cell", Empty(V(240.5, 3.5, 0.5), V(241, 3.9, 1)))
-- regions of no width, and upside down
print("point in a cell", Empty(V(33, 2, 33), V(33, 2, 33)))
print("point on a face", Empty(V(32, 2, 33), V(32, 2, 33)))
print("flat in a cell", Empty(V(33, 2, 33), V(35, 2, 35)))
print("flat on a face", Empty(V(32, 1, 33), V(32, 3, 35)))
print("flat over the top", Empty(V(33, 4, 33), V(35, 4, 35)))
print("upside down in a cell", Empty(V(35, 3, 35), V(33, 1, 33)))
print("upside down over cells", Empty(V(45, 3, 45), V(20, 1, 20)))
print("across", Empty(V(-900, -900, -900), V(900, 900, 900)), Empty(V(65, 1, 1), V(99, 2, 2)))
local Model = Instance.new("WorldModel")
Model.Parent = workspace
print("in a WorldModel", Model:IsRegion3Empty(Region3.new(V(33, 1, 33), V(35, 3, 35))))
Model:Destroy()
Terrain:Clear()
print("cleared", Empty(V(33, 1, 33), V(35, 3, 35)))
