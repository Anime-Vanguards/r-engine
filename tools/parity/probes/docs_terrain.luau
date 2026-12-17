-- Terrain as Roblox's reference states it (expected/docs_terrain.txt names the page): MaxExtents' read-only cell bounds,
-- the water defaults, the 4-stud cell grid of CellCornerToWorld, CellCenterToWorld and WorldToCell (and the two
-- edge-preferring variants on a cell boundary), FillRegion's full occupancy read back through ReadVoxels and
-- ReadVoxelChannels (with their Size fields and LiquidOccupancy 0 under a full solid voxel), ReplaceMaterial, WriteVoxels,
-- CopyRegion and PasteRegion, FillCylinder and FillWedge filling a cell well inside them, the region size limit, material
-- colours (Air and Water refused), material slots (their ranges, reserved slots and refused materials) and
-- WriteVoxelChannels with slot indices, and Clear leaving no material anywhere
-- members: Terrain.MaxExtents, Terrain.WaterColor, Terrain.WaterReflectance, Terrain.WaterTransparency
-- members: Terrain:CellCornerToWorld, Terrain:CellCenterToWorld, Terrain:WorldToCell
-- members: Terrain:WorldToCellPreferEmpty, Terrain:WorldToCellPreferSolid, Terrain:FillRegion, Terrain:ReadVoxels
-- members: Terrain:ReadVoxelChannels, Terrain:ReplaceMaterial, Terrain:WriteVoxels, Terrain:CopyRegion, Terrain:PasteRegion
-- members: Terrain:FillCylinder, Terrain:FillWedge, Terrain:GetMaterialColor, Terrain:SetMaterialColor
-- members: Terrain:GetMaterialSlot, Terrain:SetMaterialSlot, Terrain:ResetMaterialSlot, Terrain:WriteVoxelChannels
-- members: Terrain:Clear
-- not counted (only type, existence, no-error or a read-back): Terrain.Decoration, Terrain.GrassLength, Terrain:CountCells
local Terrain = workspace.Terrain
local function V(Vector)
	if typeof(Vector) ~= "Vector3" and typeof(Vector) ~= "Vector3int16" then
		return typeof(Vector)
	end
	return P.nums(Vector.X, Vector.Y, Vector.Z)
end
-- the Region3 of the cells from Min up to (not including) Max, in cell coordinates
local function Cells(MinX, MinY, MinZ, MaxX, MaxY, MaxZ)
	return Region3.new(Vector3.new(MinX, MinY, MinZ) * 4, Vector3.new(MaxX, MaxY, MaxZ) * 4)
end
local function Cell(X, Y, Z)
	local Materials, Occupancies = Terrain:ReadVoxels(Cells(X, Y, Z, X + 1, Y + 1, Z + 1), 4)
	return Materials[1][1][1], Occupancies[1][1][1]
end
local function Fails(Function)
	return tostring(not pcall(Function))
end

print("classname " .. Terrain.ClassName)
print("isa-basepart " .. tostring(Terrain:IsA("BasePart")))
-- "spans from (-32000, -32000, -32000) to (32000, 32000, 32000) in cell coordinates ... The property is read-only."
local Extents = Terrain.MaxExtents
print("max-extents-type " .. typeof(Extents))
print("max-extents-min " .. V(Extents.Min))
print("max-extents-max " .. V(Extents.Max))
print("max-extents-write-fails " .. Fails(function()
	Terrain.MaxExtents = Region3int16.new(Vector3int16.new(0, 0, 0), Vector3int16.new(1, 1, 1))
end))
-- "The default value is [0.05, 0.33, 0.36]"; WaterReflectance "The default value is 1"; WaterTransparency "0.3"
local Water = Terrain.WaterColor
print("water-color " .. string.format("%.2f %.2f %.2f", Water.R, Water.G, Water.B))
print("water-reflectance " .. P.num(Terrain.WaterReflectance))
print("water-transparency " .. string.format("%.5f", Terrain.WaterTransparency))
print("decoration " .. typeof(Terrain.Decoration))
-- GrassLength: "Valid values are between 0.1 and 1"; its write security is None (its capability is Environment)
local GrassLength = Terrain.GrassLength
print("grass-length-write-ok " .. tostring((pcall(function()
	Terrain.GrassLength = 0.5
end))))
print("grass-length " .. P.num(Terrain.GrassLength))
pcall(function()
	Terrain.GrassLength = GrassLength
end)

-- "the corner position is (x * 4, y * 4, z * 4)"; the center is the corner plus (2, 2, 2)
print("corner " .. V(Terrain:CellCornerToWorld(1, 2, 3)))
print("corner-negative " .. V(Terrain:CellCornerToWorld(-3, 0, 5)))
print("center " .. V(Terrain:CellCenterToWorld(1, 2, 3)))
print("center-negative " .. V(Terrain:CellCenterToWorld(-3, 0, 5)))
-- "the grid cell location that contains the point"
print("world-to-cell-type " .. typeof(Terrain:WorldToCell(Vector3.new(5, 1, -3))))
print("world-to-cell " .. V(Terrain:WorldToCell(Vector3.new(5, 1, -3))))
print("world-to-cell-negative " .. V(Terrain:WorldToCell(Vector3.new(-0.5, -7, 13))))

-- FillRegion: "at full occupancy"; ReadVoxels' arrays each have "a Size field, equal to the dimensions of the nested arrays"
Terrain:Clear()
local Region = Cells(0, 100, 0, 2, 101, 1)
Terrain:FillRegion(Region, 4, Enum.Material.Grass)
local Materials, Occupancies = Terrain:ReadVoxels(Region, 4)
print("read-size " .. V(Materials.Size) .. " / " .. V(Occupancies.Size))
print("read-materials " .. Materials[1][1][1].Name .. " " .. Materials[2][1][1].Name)
print("read-occupancies " .. P.nums(Occupancies[1][1][1], Occupancies[2][1][1]))
-- ReadVoxelChannels: a dictionary keyed by channel ID plus Size; LiquidOccupancy "If the SolidOccupancy is 1 and the
-- SolidMaterial is not Air, this will be 0"
local Channels = Terrain:ReadVoxelChannels(Region, 4, { "SolidMaterial", "SolidOccupancy", "LiquidOccupancy" })
print("channels-size " .. V(Channels.Size))
print("channels-material " .. Channels.SolidMaterial[1][1][1].Name)
print("channels-solid " .. P.num(Channels.SolidOccupancy[2][1][1]))
print("channels-liquid " .. P.num(Channels.LiquidOccupancy[1][1][1]))
-- an empty cell next to it
local Empty, EmptyOccupancy = Cell(5, 100, 0)
print("empty-cell " .. Empty.Name .. " " .. P.num(EmptyOccupancy))
-- ReplaceMaterial: a find-and-replace of one material in the region
Terrain:ReplaceMaterial(Region, 4, Enum.Material.Grass, Enum.Material.Sand)
local Replaced = Terrain:ReadVoxels(Region, 4)
print("replaced " .. Replaced[1][1][1].Name .. " " .. Replaced[2][1][1].Name)
-- WriteVoxels: materials and occupancies, read back
Terrain:WriteVoxels(Cells(4, 100, 0, 5, 101, 1), 4, { { { Enum.Material.Rock } } }, { { { 1 } } })
local Written, WrittenOccupancy = Cell(4, 100, 0)
print("written " .. Written.Name .. " " .. P.num(WrittenOccupancy))
-- CopyRegion returns a TerrainRegion; PasteRegion places its lower-left-forward corner at the given cell
local Copy = Terrain:CopyRegion(Region3int16.new(Vector3int16.new(0, 100, 0), Vector3int16.new(1, 100, 0)))
print("copy-class " .. Copy.ClassName)
Terrain:PasteRegion(Copy, Vector3int16.new(10, 100, 0), true)
print("pasted " .. Cell(10, 100, 0).Name)

-- WorldToCellPreferSolid and WorldToCellPreferEmpty on the boundary between a solid cell and an empty one
Terrain:FillRegion(Cells(60, 100, 0, 61, 101, 1), 4, Enum.Material.Rock)
local Edge = Vector3.new(244, 402, 2)
print("edge-prefer-solid " .. V(Terrain:WorldToCellPreferSolid(Edge)))
print("edge-prefer-empty " .. V(Terrain:WorldToCellPreferEmpty(Edge)))
local Inside = Vector3.new(242, 402, 2)
print("inside " .. V(Terrain:WorldToCell(Inside)) .. " / " .. V(Terrain:WorldToCellPreferSolid(Inside)) .. " / " .. V(Terrain:WorldToCellPreferEmpty(Inside)))

-- FillCylinder (height 12, radius 6) around cell (20, 100, 0)'s center fills that cell; a far cell stays empty
Terrain:FillCylinder(CFrame.new(82, 402, 2), 12, 6, Enum.Material.Rock)
print("cylinder-inside " .. Cell(20, 100, 0).Name)
print("cylinder-outside " .. Cell(30, 100, 0).Name)
-- FillWedge: a 24-stud wedge whose bottom half at its middle depth holds cell (40, 100, 0), whichever way it slopes
Terrain:FillWedge(CFrame.new(162, 410, 2), Vector3.new(24, 24, 24), Enum.Material.Rock)
print("wedge-inside " .. Cell(40, 100, 0).Name)
print("wedge-outside " .. Cell(50, 100, 0).Name)

-- "Will throw an error if region is too large; limit is currently 4194304 voxels" (257 x 128 x 128 here)
print("read-too-large-fails " .. Fails(function()
	Terrain:ReadVoxels(Region3.new(Vector3.zero, Vector3.new(1028, 512, 512)), 4)
end))
print("read-channels-too-large-fails " .. Fails(function()
	Terrain:ReadVoxelChannels(Region3.new(Vector3.zero, Vector3.new(1028, 512, 512)), 4, { "SolidOccupancy" })
end))

-- CountCells returns an int
local Count = Terrain:CountCells()
print("count-cells " .. typeof(Count) .. " " .. tostring(Count == math.floor(Count)))

-- GetMaterialColor returns a Color3; "Passing Air or Water throws an error"; SetMaterialColor sets the current colour
local Original = Terrain:GetMaterialColor(Enum.Material.Grass)
print("material-color-type " .. typeof(Original))
print("material-color-air-fails " .. Fails(function()
	Terrain:GetMaterialColor(Enum.Material.Air)
end))
print("material-color-water-fails " .. Fails(function()
	Terrain:GetMaterialColor(Enum.Material.Water)
end))
Terrain:SetMaterialColor(Enum.Material.Grass, Color3.new(1, 0, 0))
local Set = Terrain:GetMaterialColor(Enum.Material.Grass)
print("material-color-set " .. P.nums(Set.R, Set.G, Set.B))
Terrain:SetMaterialColor(Enum.Material.Grass, Original)

-- GetMaterialSlot: nil for a slot never set; "Throws an error if slotIndex is outside the valid range of 0 to 63"
print("slot-unset " .. tostring(Terrain:GetMaterialSlot(5)))
print("slot-get-negative-fails " .. Fails(function()
	Terrain:GetMaterialSlot(-1)
end))
print("slot-get-64-fails " .. Fails(function()
	Terrain:GetMaterialSlot(64)
end))
-- SetMaterialSlot then GetMaterialSlot: the base material, "" for no MaterialVariant, and the colour
Terrain:SetMaterialSlot(5, Enum.Material.Rock, "", Color3.new(1, 0, 0))
local Base, Variant, Tint = Terrain:GetMaterialSlot(5)
print("slot-set " .. Base.Name .. " [" .. Variant .. "] " .. P.nums(Tint.R, Tint.G, Tint.B))
print("slot-2-ok " .. tostring((pcall(Terrain.SetMaterialSlot, Terrain, 2, Enum.Material.Sand, "", Color3.new(0, 1, 0)))))
print("slot-63-ok " .. tostring((pcall(Terrain.SetMaterialSlot, Terrain, 63, Enum.Material.Sand, "", Color3.new(0, 1, 0)))))
-- "This method throws an error if: slotIndex is 0 or 1 ... or is outside the valid range of 2 to 63; baseMaterial is not
-- a terrain material, or is Air or Water; materialVariant is not empty and no MaterialVariant with that name exists"
for _, Index in { 0, 1, 64, -1 } do
	print("slot-set-" .. Index .. "-fails " .. Fails(function()
		Terrain:SetMaterialSlot(Index, Enum.Material.Rock, "", Color3.new(1, 1, 1))
	end))
end
for _, Material in { Enum.Material.Air, Enum.Material.Water, Enum.Material.Plastic } do
	print("slot-set-" .. Material.Name .. "-fails " .. Fails(function()
		Terrain:SetMaterialSlot(6, Material, "", Color3.new(1, 1, 1))
	end))
end
print("slot-set-missing-variant-fails " .. Fails(function()
	Terrain:SetMaterialSlot(6, Enum.Material.Rock, "NoMaterialVariantHasThisName", Color3.new(1, 1, 1))
end))
-- WriteVoxelChannels with SolidMaterialIndex, read back through ReadVoxelChannels
local SlotCell = Cells(70, 100, 0, 71, 101, 1)
Terrain:WriteVoxelChannels(SlotCell, 4, { SolidMaterialIndex = { { { 5 } } }, SolidOccupancy = { { { 1 } } } })
local SlotRead = Terrain:ReadVoxelChannels(SlotCell, 4, { "SolidMaterialIndex", "SolidOccupancy" })
print("slot-index-written " .. P.nums(SlotRead.SolidMaterialIndex[1][1][1], SlotRead.SolidOccupancy[1][1][1]))
-- "Writing an out-of-range or unset slot index throws an error"; "Specifying both SolidMaterial and SolidMaterialIndex in
-- the same call throws an error"
print("slot-index-unset-fails " .. Fails(function()
	Terrain:WriteVoxelChannels(SlotCell, 4, { SolidMaterialIndex = { { { 7 } } }, SolidOccupancy = { { { 1 } } } })
end))
print("slot-index-64-fails " .. Fails(function()
	Terrain:WriteVoxelChannels(SlotCell, 4, { SolidMaterialIndex = { { { 64 } } }, SolidOccupancy = { { { 1 } } } })
end))
print("slot-index-and-material-fails " .. Fails(function()
	Terrain:WriteVoxelChannels(SlotCell, 4, {
		SolidMaterial = { { { Enum.Material.Rock } } },
		SolidMaterialIndex = { { { 5 } } },
		SolidOccupancy = { { { 1 } } },
	})
end))
-- ResetMaterialSlot: GetMaterialSlot returns nil afterwards; 0, 1 and anything outside 2 to 63 throw
Terrain:ResetMaterialSlot(5)
print("slot-reset " .. tostring(Terrain:GetMaterialSlot(5)))
for _, Index in { 0, 1, 64 } do
	print("slot-reset-" .. Index .. "-fails " .. Fails(function()
		Terrain:ResetMaterialSlot(Index)
	end))
end
Terrain:ResetMaterialSlot(2)
Terrain:ResetMaterialSlot(63)

-- Clear: "removing all material and occupancy data from every voxel"
Terrain:Clear()
local Cleared, ClearedOccupancies = Terrain:ReadVoxels(Cells(0, 100, 0, 72, 101, 1), 4)
local Solid = 0
for X = 1, 72 do
	if Cleared[X][1][1] ~= Enum.Material.Air or ClearedOccupancies[X][1][1] ~= 0 then
		Solid += 1
	end
end
print("cleared-solid-cells " .. Solid)
